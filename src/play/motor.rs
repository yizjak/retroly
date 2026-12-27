//! Motor de audio basado en rodio.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use anyhow::Result;
use rodio::{ChannelCount, Sample, SampleRate, Source};

/// Muestras por bloque del vúmetro (≈12 ms a 44,1 kHz).
const MUESTRAS_BLOQUE: u32 = 512;
/// Constante de tiempo del ataque de la envolvente.
const TAU_ATAQUE: f32 = 0.008;
/// Constante de tiempo de la caída de la envolvente.
const TAU_CAIDA: f32 = 0.28;

/// Mantiene vivo el dispositivo de audio y expone controles de reproducción.
pub struct MotorAudio {
    _dispositivo: rodio::MixerDeviceSink,
    reproductor: rodio::Player,
    /// Nivel RMS de la fuente en curso, compartido con la UI.
    nivel: Arc<AtomicU32>,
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

/// Filtra los avisos de ALSA que WSLg repite en cada cambio de pista sin que el
/// audio falle. El resto de errores del stream se siguen mostrando.
#[cfg(target_os = "linux")]
fn aviso_audio_wslg(error: rodio::CpalError) {
    use rodio::CpalErrorKind;

    if matches!(
        error.kind(),
        CpalErrorKind::Xrun | CpalErrorKind::BackendError
    ) {
        return;
    }

    eprintln!("audio stream error: {error}");
}

/// Abre el sink en WSLg con el callback de errores filtrado.
#[cfg(target_os = "linux")]
fn abrir_sink_wslg() -> Result<rodio::MixerDeviceSink, rodio::DeviceSinkError> {
    rodio::DeviceSinkBuilder::from_default_device()
        .map(|constructor| constructor.with_error_callback(aviso_audio_wslg))
        .and_then(|constructor| constructor.open_sink_or_fallback())
        // Si el dispositivo por defecto o sus configuraciones fallan, se
        // conserva la vía de `open_default_sink` (enumera otros dispositivos).
        .or_else(|_| rodio::DeviceSinkBuilder::open_default_sink())
}

impl MotorAudio {
    /// Abre el dispositivo de audio por defecto.
    pub fn nuevo() -> Result<Self> {
        #[cfg(target_os = "linux")]
        let _silencio = crate::utils::ventana::en_wslg()
            .then(silencio_stderr::SilencioStderr::nuevo)
            .flatten();

        #[cfg(target_os = "linux")]
        let mut dispositivo = if crate::utils::ventana::en_wslg() {
            abrir_sink_wslg()?
        } else {
            rodio::DeviceSinkBuilder::open_default_sink()?
        };

        #[cfg(not(target_os = "linux"))]
        let mut dispositivo = rodio::DeviceSinkBuilder::open_default_sink()?;

        // Silencia el aviso de rodio al soltar el sink (`Dropping DeviceSink…`).
        dispositivo.log_on_drop(false);
        let reproductor = rodio::Player::connect_new(dispositivo.mixer());

        Ok(Self {
            _dispositivo: dispositivo,
            reproductor,
            nivel: Arc::new(AtomicU32::new(0.0f32.to_bits())),
        })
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
        if !reproducir {
            self.reproductor.pause();
        }
        self.reproductor
            .append(MedidorNivel::nuevo(fuente, self.nivel.clone()));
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

    /// Salta a una posición concreta de la pista.
    pub fn buscar(&self, posicion: Duration) -> Result<()> {
        self.reproductor.try_seek(posicion)?;
        Ok(())
    }

    /// Ajusta el volumen del reproductor (`0.0` a `1.0`).
    pub fn fijar_volumen(&self, volumen: f32) {
        self.reproductor.set_volume(volumen.clamp(0.0, 1.0));
    }
}

/// Envoltorio de `Source` que publica el nivel RMS de la fuente.
///
/// Se mantiene por debajo del `amplify` que aplica `Player`, de modo que mide
/// la señal original de la pista. La envolvente tiene ataque rápido y caída
/// lenta, como un vúmetro, y se publica cada `MUESTRAS_BLOQUE` muestras.
struct MedidorNivel<S> {
    interior: S,
    nivel: Arc<AtomicU32>,
    suma_cuadrados: f64,
    muestras: u32,
    envolvente: f32,
}

impl<S: Source> MedidorNivel<S> {
    fn nuevo(interior: S, nivel: Arc<AtomicU32>) -> Self {
        Self {
            interior,
            nivel,
            suma_cuadrados: 0.0,
            muestras: 0,
            envolvente: 0.0,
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
