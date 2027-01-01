//! Motor de audio basado en rodio.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::Result;
use rodio::{ChannelCount, Sample, SampleRate, Source};

/// Muestras por bloque del vúmetro (≈12 ms a 44,1 kHz).
const MUESTRAS_BLOQUE: u32 = 512;
/// Constante de tiempo del ataque de la envolvente.
const TAU_ATAQUE: f32 = 0.008;
/// Constante de tiempo de la caída de la envolvente.
const TAU_CAIDA: f32 = 0.28;
/// Bloques recientes de pico publicados para el monitor de la barra.
pub const BLOQUES_ONDA: usize = 48;
/// Bandas de frecuencia del espectro que alimentan la animación de barras.
pub const BANDAS_ONDA: usize = 16;
/// Ventana de la transformada (muestras de un canal) para separar bandas.
const MUESTRAS_FFT: usize = 1024;
/// Límites de frecuencia (Hz) de las bandas del monitor, como smooth.exe.
const FRECUENCIA_MIN_BANDAS_HZ: f32 = 50.0;
const FRECUENCIA_MAX_BANDAS_HZ: f32 = 10_000.0;
/// Caída del techo por banda entre bloques (dB) tras ~10 s sin picos.
const TOPE_BANDAS_CAIDA_DB: f32 = 0.035;
/// Piso y rango (dB) con que se normaliza cada banda.
const BANDAS_FAINT_DB: f32 = -38.0;
const BANDAS_SPAN_DB: f32 = 22.0;
/// Seguimiento por bloque de los niveles (equivale al ataque/descenso de
/// smooth.exe a 30 Hz: rápido al subir, suave al bajar).
const BANDAS_ATAQUE: f32 = 0.30;
const BANDAS_CAIDA: f32 = 0.12;
/// Corte del filtro de graves (Hz) que separa los dos hilos del monitor.
const CORTE_GRAVES_HZ: f32 = 180.0;

/// Picos con signo por bloque (muestra dominante de cada banda) separados en
/// graves y agudos, y energía del espectro por banda de frecuencia.
#[derive(Clone, Copy)]
pub struct OndaBarra {
    pub graves: [f32; BLOQUES_ONDA],
    pub agudos: [f32; BLOQUES_ONDA],
    pub bandas: [f32; BANDAS_ONDA],
}

impl OndaBarra {
    pub const VACIA: Self = Self {
        graves: [0.0; BLOQUES_ONDA],
        agudos: [0.0; BLOQUES_ONDA],
        bandas: [0.0; BANDAS_ONDA],
    };
}

/// Anillo sin locks de picos por bloque: el hilo de audio escribe y la UI lee.
struct HistorialOnda {
    graves: [AtomicU32; BLOQUES_ONDA],
    agudos: [AtomicU32; BLOQUES_ONDA],
    bandas: [AtomicU32; BANDAS_ONDA],
    escrito: AtomicUsize,
}

impl HistorialOnda {
    fn nuevo() -> Self {
        Self {
            graves: std::array::from_fn(|_| AtomicU32::new(0)),
            agudos: std::array::from_fn(|_| AtomicU32::new(0)),
            bandas: std::array::from_fn(|_| AtomicU32::new(0)),
            escrito: AtomicUsize::new(0),
        }
    }

    fn registrar(&self, grave: f32, agudo: f32, bandas: &[f32; BANDAS_ONDA]) {
        let escrito = self.escrito.load(Ordering::Relaxed);
        let indice = escrito % BLOQUES_ONDA;
        self.graves[indice].store(grave.to_bits(), Ordering::Relaxed);
        self.agudos[indice].store(agudo.to_bits(), Ordering::Relaxed);
        for (i, banda) in bandas.iter().enumerate() {
            self.bandas[i].store(banda.to_bits(), Ordering::Relaxed);
        }
        self.escrito.store(escrito.wrapping_add(1), Ordering::Release);
    }

    /// Últimos bloques en orden cronológico, con ceros delante si aún no hay
    /// `BLOQUES_ONDA` escritos.
    fn leer(&self) -> OndaBarra {
        let escrito = self.escrito.load(Ordering::Acquire);
        let disponibles = escrito.min(BLOQUES_ONDA);
        let inicio = escrito.wrapping_sub(disponibles);
        let mut salida = OndaBarra::VACIA;
        for i in 0..disponibles {
            let indice = (inicio + i) % BLOQUES_ONDA;
            let destino = BLOQUES_ONDA - disponibles + i;
            salida.graves[destino] =
                f32::from_bits(self.graves[indice].load(Ordering::Relaxed));
            salida.agudos[destino] =
                f32::from_bits(self.agudos[indice].load(Ordering::Relaxed));
        }
        if disponibles > 0 {
            for (i, banda) in salida.bandas.iter_mut().enumerate() {
                *banda = f32::from_bits(self.bandas[i].load(Ordering::Relaxed));
            }
        }
        salida
    }

    fn limpiar(&self) {
        for pico in self.graves.iter().chain(self.agudos.iter()).chain(self.bandas.iter()) {
            pico.store(0, Ordering::Relaxed);
        }
        self.escrito.store(0, Ordering::Release);
    }
}

/// Dispositivo de salida disponible para elegir en el menú.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispositivoSalida {
    pub id: String,
    pub nombre: String,
}

/// Salida abierta por el motor: dispositivo y formato del sink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SalidaAudio {
    pub id: String,
    pub dispositivo: String,
    pub frecuencia: u32,
    pub canales: u16,
}

fn id_dispositivo(dispositivo: &rodio::Device) -> Option<String> {
    use rodio::cpal::traits::DeviceTrait;

    dispositivo
        .id()
        .ok()
        .map(|id| id.to_string())
        .filter(|id| !id.is_empty())
}

fn nombre_dispositivo(dispositivo: &rodio::Device) -> String {
    use rodio::cpal::traits::DeviceTrait;

    dispositivo
        .description()
        .ok()
        .map(|descripcion| descripcion.name().to_string())
        .filter(|nombre| !nombre.trim().is_empty())
        .unwrap_or_else(|| dispositivo.to_string())
}

/// Dispositivos de salida disponibles ahora mismo, sin duplicados ni el
/// controlador nulo.
pub fn dispositivos_salida() -> Vec<DispositivoSalida> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};

    //NoRevisadoLinux
    let Ok(dispositivos) = rodio::cpal::default_host().output_devices() else {
        return Vec::new();
    };
    let mut lista: Vec<DispositivoSalida> = Vec::new();
    for dispositivo in dispositivos {
        let Some(id) = id_dispositivo(&dispositivo) else {
            continue;
        };
        if lista.iter().any(|existente| existente.id == id) {
            continue;
        }
        let descripcion = dispositivo.description().ok();
        if descripcion
            .as_ref()
            .and_then(|descripcion| descripcion.driver())
            .is_some_and(|driver| driver == "null")
        {
            continue;
        }
        let nombre = descripcion
            .map(|descripcion| descripcion.name().to_string())
            .filter(|nombre| !nombre.trim().is_empty())
            .unwrap_or_else(|| dispositivo.to_string());
        lista.push(DispositivoSalida { id, nombre });
    }
    lista
}

/// Mantiene vivo el dispositivo de audio y expone controles de reproducción.
pub struct MotorAudio {
    _dispositivo: rodio::MixerDeviceSink,
    reproductor: rodio::Player,
    /// Nivel RMS de la fuente en curso, compartido con la UI.
    nivel: Arc<AtomicU32>,
    /// Picos recientes por bloque para el monitor de forma de onda.
    onda: Arc<HistorialOnda>,
    /// Lo marca el callback de audio cuando cambia el dispositivo de salida.
    cambio_salida: Arc<AtomicBool>,
    salida: SalidaAudio,
}

/// Silencia temporalmente `stderr` mientras se abre el dispositivo.
///
/// En WSLg ALSA no encuentra tarjeta y prueba card0, JACK y OSS antes de caer a
/// Pulse; el audio reproduce, pero la terminal se llena de avisos. El error real
/// de apertura se sigue devolviendo como `Result`.
#[cfg(target_os = "linux")]
mod silencio_stderr {
    use std::os::fd::AsRawFd;

    unsafe extern "C" {
        fn dup(fd: i32) -> i32;
        fn dup2(oldfd: i32, newfd: i32) -> i32;
        fn close(fd: i32) -> i32;
    }

    pub(super) struct SilencioStderr {
        guardado: i32,
    }

    impl SilencioStderr {
        pub(super) fn nuevo() -> Option<Self> {
            let devnull = std::fs::File::open("/dev/null").ok()?;
            // SAFETY: `dup`, `dup2` y `close` son POSIX; no hay memoria que
            // liberar y el descriptor guardado se restaura en `Drop`.
            unsafe {
                let guardado = dup(2);
                if guardado < 0 {
                    return None;
                }
                if dup2(devnull.as_raw_fd(), 2) < 0 {
                    close(guardado);
                    return None;
                }
                Some(Self { guardado })
            }
        }
    }

    impl Drop for SilencioStderr {
        fn drop(&mut self) {
            // SAFETY: `guardado` es el descriptor original de `stderr`.
            unsafe {
                dup2(self.guardado, 2);
                close(self.guardado);
            }
        }
    }
}

/// Atiende los errores del hilo de audio: los cambios de salida se marcan para
/// reabrir el sink en la UI y, en WSLg, se silencian los avisos de ALSA.
fn aviso_audio(error: rodio::CpalError, cambio_salida: &AtomicBool, silenciar_wslg: bool) {
    use rodio::CpalErrorKind;

    match error.kind() {
        // cpal avisa del cambio de dispositivo o de su desconexión; la UI lo
        // reabre en la siguiente lectura del reloj.
        CpalErrorKind::StreamInvalidated
        | CpalErrorKind::DeviceChanged
        | CpalErrorKind::DeviceNotAvailable => {
            cambio_salida.store(true, Ordering::Release);
        }
        CpalErrorKind::Xrun | CpalErrorKind::BackendError if silenciar_wslg => {}
        _ => eprintln!("audio stream error: {error}"),
    }
}

fn abrir_dispositivo(
    dispositivo: rodio::Device,
    cambio_salida: Arc<AtomicBool>,
    silenciar_wslg: bool,
) -> Result<rodio::MixerDeviceSink, rodio::DeviceSinkError> {
    let manejar = move |error: rodio::CpalError| {
        aviso_audio(error, &cambio_salida, silenciar_wslg);
    };
    rodio::DeviceSinkBuilder::from_device(dispositivo)
        .map(|constructor| constructor.with_error_callback(manejar))
        .and_then(|constructor| constructor.open_sink_or_fallback())
}

/// Abre el dispositivo preferido; si no está disponible o falla, cae al
/// dispositivo por defecto y luego a cualquier otro de salida.
fn abrir_sink(
    preferido: Option<&str>,
    cambio_salida: Arc<AtomicBool>,
    silenciar_wslg: bool,
) -> Result<(rodio::MixerDeviceSink, SalidaAudio), rodio::DeviceSinkError> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};

    let mut ultimo_error = None;
    let mut probar = |dispositivo: rodio::Device| -> Option<(rodio::MixerDeviceSink, SalidaAudio)> {
        let id = id_dispositivo(&dispositivo).unwrap_or_default();
        let nombre = nombre_dispositivo(&dispositivo);
        match abrir_dispositivo(dispositivo, cambio_salida.clone(), silenciar_wslg) {
            Ok(sink) => {
                let config = *sink.config();
                Some((
                    sink,
                    SalidaAudio {
                        id,
                        dispositivo: nombre,
                        frecuencia: config.sample_rate().get(),
                        canales: config.channel_count().get(),
                    },
                ))
            }
            Err(error) => {
                ultimo_error = Some(error);
                None
            }
        }
    };

    let host = rodio::cpal::default_host();
    let mut probados: Vec<String> = Vec::new();
    let mut abierto = None;

    if let Some(id_texto) = preferido
        && let Ok(id) = id_texto.parse::<rodio::cpal::DeviceId>()
        && let Some(dispositivo) = host.device_by_id(&id)
    {
        probados.push(id.to_string());
        abierto = probar(dispositivo);
    }
    if abierto.is_none()
        && let Some(dispositivo) = host.default_output_device()
    {
        let id = id_dispositivo(&dispositivo).unwrap_or_default();
        if id.is_empty() || !probados.contains(&id) {
            if !id.is_empty() {
                probados.push(id);
            }
            abierto = probar(dispositivo);
        }
    }
    if abierto.is_none()
        && let Ok(dispositivos) = host.output_devices()
    {
        for dispositivo in dispositivos {
            let id = id_dispositivo(&dispositivo).unwrap_or_default();
            if !id.is_empty() && probados.contains(&id) {
                continue;
            }
            if dispositivo
                .description()
                .ok()
                .is_some_and(|descripcion| {
                    descripcion.driver().is_some_and(|driver| driver == "null")
                })
            {
                continue;
            }
            if let Some(encontrado) = probar(dispositivo) {
                abierto = Some(encontrado);
                break;
            }
        }
    }

    abierto.ok_or_else(|| ultimo_error.unwrap_or(rodio::DeviceSinkError::NoDevice))
}

impl MotorAudio {
    /// Abre el dispositivo de salida preferido o, si no está disponible, el
    /// dispositivo por defecto o cualquier otro disponible.
    pub fn nuevo(preferido: Option<&str>) -> Result<Self> {
        #[cfg(target_os = "linux")]
        let en_wslg = crate::utils::ventana::en_wslg();
        #[cfg(not(target_os = "linux"))]
        let en_wslg = false;

        #[cfg(target_os = "linux")]
        let _silencio = en_wslg
            .then(silencio_stderr::SilencioStderr::nuevo)
            .flatten();

        let cambio_salida = Arc::new(AtomicBool::new(false));
        let (mut dispositivo, salida) =
            abrir_sink(preferido, cambio_salida.clone(), en_wslg)?;

        // Silencia el aviso de rodio al soltar el sink (`Dropping DeviceSink…`).
        dispositivo.log_on_drop(false);
        let reproductor = rodio::Player::connect_new(dispositivo.mixer());

        Ok(Self {
            _dispositivo: dispositivo,
            reproductor,
            nivel: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            onda: Arc::new(HistorialOnda::nuevo()),
            cambio_salida,
            salida,
        })
    }

    /// Consume el aviso de cambio de dispositivo de salida.
    pub fn tomar_cambio_salida(&self) -> bool {
        self.cambio_salida.swap(false, Ordering::AcqRel)
    }

    /// Dispositivo y configuración con los que se reproduce actualmente.
    pub fn salida(&self) -> SalidaAudio {
        self.salida.clone()
    }

    /// Reproduce un archivo de audio desde el principio.
    pub fn reproducir(&self, ruta: &Path) -> Result<()> {
        self.cargar(ruta, true)
    }

    /// Carga un archivo de audio dejando la reproducción en pausa.
    pub fn cargar_en_pausa(&self, ruta: &Path) -> Result<()> {
        self.cargar(ruta, false)
    }

    fn cargar(&self, ruta: &Path, reproducir: bool) -> Result<()> {
        let archivo = std::fs::File::open(ruta)?;
        let fuente = rodio::Decoder::try_from(archivo)?;

        self.reproductor.stop();
        self.nivel.store(0.0f32.to_bits(), Ordering::Relaxed);
        self.onda.limpiar();
        if !reproducir {
            self.reproductor.pause();
        }
        self.reproductor
            .append(MedidorNivel::nuevo(fuente, self.nivel.clone(), self.onda.clone()));
        if reproducir {
            self.reproductor.play();
        }

        Ok(())
    }

    /// Alterna entre pausa y reproducción.
    pub fn alternar(&self) {
        if self.reproductor.is_paused() {
            self.reproductor.play();
        } else {
            self.reproductor.pause();
        }
    }

    /// Detiene la reproducción y vacía la cola interna de fuentes.
    pub fn detener(&self) {
        self.reproductor.stop();
        self.nivel.store(0.0f32.to_bits(), Ordering::Relaxed);
        self.onda.limpiar();
    }

    /// Indica si la reproducción está pausada.
    pub fn esta_pausado(&self) -> bool {
        self.reproductor.is_paused()
    }

    /// Indica si la cola interna se quedó sin fuentes (pista terminada).
    pub fn esta_vacia(&self) -> bool {
        self.reproductor.empty()
    }

    /// Posición actual dentro de la pista.
    pub fn posicion(&self) -> Duration {
        self.reproductor.get_pos()
    }

    /// Nivel RMS de la fuente en curso (`0.0` a `1.0`).
    ///
    /// Se mide antes del volumen del reproductor, así que no lo altera
    /// `fijar_volumen`: el resplandor de la casetera sigue a la canción, no al
    /// volumen de la app.
    pub fn nivel(&self) -> f32 {
        f32::from_bits(self.nivel.load(Ordering::Relaxed))
    }

    /// Picos de los últimos bloques en orden cronológico, separados en graves
    /// y agudos (`0.0` a `1.0`).
    pub fn onda(&self) -> OndaBarra {
        self.onda.leer()
    }

    /// Salta a una posición concreta de la pista.
    pub fn buscar(&self, posicion: Duration) -> Result<()> {
        self.reproductor.try_seek(posicion)?;
        self.onda.limpiar();
        Ok(())
    }

    /// Ajusta el volumen del reproductor (`0.0` a `1.0`).
    pub fn fijar_volumen(&self, volumen: f32) {
        self.reproductor.set_volume(volumen.clamp(0.0, 1.0));
    }
}

/// Energía por banda logarítmica de un bloque enventanado con Hann, usando
/// una FFT radix-2 propia (sin reservas por frame en el hilo de audio).
fn bandas_espectro(muestras: &[f32; MUESTRAS_FFT], tasa: f32) -> [f32; BANDAS_ONDA] {
    const N: usize = MUESTRAS_FFT;
    let mut re = [0.0f32; N];
    let mut im = [0.0f32; N];
    let paso = std::f32::consts::TAU / (N - 1) as f32;
    for i in 0..N {
        let ventana = 0.5 - 0.5 * (paso * i as f32).cos();
        re[i] = muestras[i] * ventana;
    }
    let mut j = 0usize;
    for i in 1..N {
        let mut bit = N >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut tramo = 2usize;
    while tramo <= N {
        let angulo = -std::f32::consts::TAU / tramo as f32;
        let (w_re, w_im) = (angulo.cos(), angulo.sin());
        let mitad = tramo / 2;
        let mut inicio = 0usize;
        while inicio < N {
            let mut cur_re = 1.0f32;
            let mut cur_im = 0.0f32;
            for m in 0..mitad {
                let a = inicio + m;
                let b = a + mitad;
                let v_re = re[b] * cur_re - im[b] * cur_im;
                let v_im = re[b] * cur_im + im[b] * cur_re;
                let u_re = re[a];
                let u_im = im[a];
                re[a] = u_re + v_re;
                im[a] = u_im + v_im;
                re[b] = u_re - v_re;
                im[b] = u_im - v_im;
                let siguiente = cur_re * w_re - cur_im * w_im;
                cur_im = cur_re * w_im + cur_im * w_re;
                cur_re = siguiente;
            }
            inicio += tramo;
        }
        tramo <<= 1;
    }

    let mut salida = [BANDAS_FAINT_DB; BANDAS_ONDA];
    let nyquist = tasa * 0.5;
    let alto = FRECUENCIA_MAX_BANDAS_HZ.min(nyquist * 0.9);
    if alto <= FRECUENCIA_MIN_BANDAS_HZ || nyquist <= 0.0 {
        return salida;
    }
    let rango = (alto / FRECUENCIA_MIN_BANDAS_HZ).ln();
    let hz_por_bin = tasa / N as f32;
    let mut picos = [0.0f32; BANDAS_ONDA];
    for k in 1..=N / 2 {
        let frecuencia = k as f32 * hz_por_bin;
        if frecuencia < FRECUENCIA_MIN_BANDAS_HZ || frecuencia > alto {
            continue;
        }
        let fraccion = (frecuencia / FRECUENCIA_MIN_BANDAS_HZ).ln() / rango;
        let banda = ((fraccion * BANDAS_ONDA as f32) as usize).min(BANDAS_ONDA - 1);
        let magnitud = (re[k] * re[k] + im[k] * im[k]).sqrt();
        if magnitud > picos[banda] {
            picos[banda] = magnitud;
        }
    }
    for (b, pico) in picos.iter().enumerate() {
        // La música cae hacia los agudos: se realzan para que todas las
        // barras bailen, con la misma ganancia que smooth.exe.
        let ganancia = 1.0 + b as f32 * 0.28;
        let amplitud = (pico / (N as f32 / 4.0)) * ganancia;
        salida[b] = 20.0 * amplitud.max(1e-6).log10();
    }
    salida
}

/// Envoltorio de `Source` que publica el nivel RMS de la fuente.
///
/// Se mantiene por debajo del `amplify` que aplica `Player`, de modo que mide
/// la señal original de la pista. La envolvente tiene ataque rápido y caída
/// lenta, como un vúmetro, y se publica cada `MUESTRAS_BLOQUE` muestras.
struct MedidorNivel<S> {
    interior: S,
    nivel: Arc<AtomicU32>,
    onda: Arc<HistorialOnda>,
    suma_cuadrados: f64,
    muestras: u32,
    envolvente: f32,
    coef_grave: f32,
    grave_filtrado: f32,
    pico_grave: f32,
    pico_agudo: f32,
    canales: u16,
    canal: u16,
    historial: [f32; MUESTRAS_FFT],
    historial_pos: usize,
    tasa: f32,
    bandas_tope: [f32; BANDAS_ONDA],
    bandas_nivel: [f32; BANDAS_ONDA],
}

impl<S: Source> MedidorNivel<S> {
    fn nuevo(interior: S, nivel: Arc<AtomicU32>, onda: Arc<HistorialOnda>) -> Self {
        let frecuencia = interior.sample_rate().get() as f32;
        let canales = interior.channels().get();
        let coef_grave = 1.0 - (-std::f32::consts::TAU * CORTE_GRAVES_HZ / frecuencia).exp();
        Self {
            interior,
            nivel,
            onda,
            suma_cuadrados: 0.0,
            muestras: 0,
            envolvente: 0.0,
            coef_grave,
            grave_filtrado: 0.0,
            pico_grave: 0.0,
            pico_agudo: 0.0,
            canales,
            canal: 0,
            historial: [0.0; MUESTRAS_FFT],
            historial_pos: 0,
            tasa: frecuencia,
            bandas_tope: [BANDAS_FAINT_DB; BANDAS_ONDA],
            bandas_nivel: [0.0; BANDAS_ONDA],
        }
    }

    fn cerrar_bloque(&mut self) {
        let rms = (self.suma_cuadrados / f64::from(self.muestras)).sqrt() as f32;
        let segundos = self.muestras as f32 / self.interior.sample_rate().get() as f32;
        let tau = if rms > self.envolvente {
            TAU_ATAQUE
        } else {
            TAU_CAIDA
        };
        let factor = 1.0 - (-segundos / tau).exp();

        self.envolvente += (rms - self.envolvente) * factor;
        self.nivel
            .store(self.envolvente.to_bits(), Ordering::Relaxed);
        let mut muestras_fft = [0.0f32; MUESTRAS_FFT];
        for (i, muestra) in muestras_fft.iter_mut().enumerate() {
            *muestra =
                self.historial[(self.historial_pos + i) % MUESTRAS_FFT];
        }
        let db = bandas_espectro(&muestras_fft, self.tasa);
        for (tope, valor) in self.bandas_tope.iter_mut().zip(db) {
            *tope = (*tope - TOPE_BANDAS_CAIDA_DB).max(valor).max(BANDAS_FAINT_DB);
        }
        let mas_fuerte = self
            .bandas_tope
            .iter()
            .copied()
            .fold(BANDAS_FAINT_DB, f32::max);
        for ((nivel, valor), tope) in self
            .bandas_nivel
            .iter_mut()
            .zip(db)
            .zip(self.bandas_tope)
        {
            let techo = tope * 0.8 + mas_fuerte * 0.2;
            let objetivo = ((valor - techo) / BANDAS_SPAN_DB + 1.0).clamp(0.0, 1.0);
            let factor = if objetivo > *nivel {
                BANDAS_ATAQUE
            } else {
                BANDAS_CAIDA
            };
            *nivel += (objetivo - *nivel) * factor;
            if objetivo < 0.01 && *nivel < 0.01 {
                *nivel = 0.0;
            }
        }
        self.onda
            .registrar(self.pico_grave, self.pico_agudo, &self.bandas_nivel);
        self.pico_grave = 0.0;
        self.pico_agudo = 0.0;
        self.suma_cuadrados = 0.0;
        self.muestras = 0;
    }
}

impl<S: Source> Iterator for MedidorNivel<S> {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let muestra = self.interior.next()?;
        let valor = muestra as f64;

        self.suma_cuadrados += valor * valor;
        // Paso bajo de un polo: lo filtrado son los graves y el resto agudos.
        // Se guarda la muestra dominante con su signo para que los hilos
        // oscilen a ambos lados del centro y puedan cruzarse.
        let muestra_f = muestra as f32;
        self.grave_filtrado += (muestra_f - self.grave_filtrado) * self.coef_grave;
        let grave = self.grave_filtrado;
        if grave.abs() > self.pico_grave.abs() {
            self.pico_grave = grave;
        }
        let agudo = muestra_f - self.grave_filtrado;
        if agudo.abs() > self.pico_agudo.abs() {
            self.pico_agudo = agudo;
        }
        if self.canal == 0 {
            self.historial[self.historial_pos] = muestra_f;
            self.historial_pos = (self.historial_pos + 1) % MUESTRAS_FFT;
        }
        self.canal += 1;
        if self.canal >= self.canales {
            self.canal = 0;
        }
        self.muestras += 1;
        if self.muestras >= MUESTRAS_BLOQUE {
            self.cerrar_bloque();
        }

        Some(muestra)
    }
}

impl<S: Source> Source for MedidorNivel<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.interior.current_span_len()
    }

    fn channels(&self) -> ChannelCount {
        self.interior.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.interior.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.interior.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        // Sin reenviar el seek, `Player::try_seek` fallaría en el envoltorio.
        self.interior.try_seek(pos)
    }
}

#[cfg(test)]
mod pruebas {
    use super::{BANDAS_ONDA, BLOQUES_ONDA, HistorialOnda, bandas_espectro, MUESTRAS_FFT};

    #[test]
    fn el_anillo_guarda_los_ultimos_bloques_en_orden() {
        let anillo = HistorialOnda::nuevo();
        let vacia = anillo.leer();
        assert!(vacia.graves.iter().all(|&pico| pico == 0.0));
        assert!(vacia.agudos.iter().all(|&pico| pico == 0.0));

        let signo = |i: usize| if i % 2 == 0 { 1.0 } else { -1.0 };
        for i in 0..(BLOQUES_ONDA + 7) {
            let valor = i as f32 / 100.0 * signo(i);
            let valor_agudo = i as f32 / 200.0 * signo(i);
            anillo.registrar(valor, valor_agudo, &[i as f32; BANDAS_ONDA]);
        }
        let leidos = anillo.leer();
        for i in 0..BLOQUES_ONDA {
            let bloque = i + 7;
            let esperado = bloque as f32 / 100.0 * signo(bloque);
            let esperado_agudo = bloque as f32 / 200.0 * signo(bloque);
            assert!((leidos.graves[i] - esperado).abs() < 1e-6);
            assert!((leidos.agudos[i] - esperado_agudo).abs() < 1e-6);
        }

        for banda in leidos.bandas.iter() {
            assert!((*banda - (BLOQUES_ONDA + 6) as f32).abs() < 1e-6);
        }
        anillo.limpiar();
        let vacia = anillo.leer();
        assert!(vacia.graves.iter().all(|&pico| pico == 0.0));
        assert!(vacia.agudos.iter().all(|&pico| pico == 0.0));
        assert!(vacia.bandas.iter().all(|&banda| banda == 0.0));
    }

    #[test]
    fn el_espectro_separa_un_tono_en_su_banda() {
        let tasa = 48_000.0f32;
        for frecuencia in [90.0f32, 250.0, 700.0, 2_000.0, 6_000.0] {
            let muestras: [f32; MUESTRAS_FFT] = std::array::from_fn(|i| {
                (std::f32::consts::TAU * frecuencia * i as f32 / tasa).sin() * 0.5
            });
            let bandas = bandas_espectro(&muestras, tasa);
            let pico = bandas
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(i, _)| i)
                .unwrap_or(0);
            let esperada = ((frecuencia / 50.0f32).ln() / (10_000.0f32 / 50.0).ln()
                * BANDAS_ONDA as f32) as usize;
            let esperada = esperada.min(BANDAS_ONDA - 1);
            assert!(
                pico == esperada || pico + 1 == esperada || esperada + 1 == pico,
                "frecuencia {frecuencia} Hz: pico {pico}, esperado {esperada}"
            );
        }
        assert!(bandas_espectro(&[0.0; MUESTRAS_FFT], tasa)
            .iter()
            .all(|&b| b < super::BANDAS_FAINT_DB));
    }
}
