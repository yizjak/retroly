//! MPRIS 2 sobre D-Bus para los controles multimedia de Linux.
//!
//! Publica `org.mpris.MediaPlayer2.Retroly` en el bus de sesión: panel
//! multimedia de GNOME/KDE, teclas multimedia y `playerctl`. Es el equivalente
//! Linux de los *System Media Transport Controls* de Windows.
//!
//! `zbus` ya forma parte del árbol de dependencias en Linux (lo usan `accesskit_unix`,
//! `ashpd` y `ksni`), así que declararlo no añade dependencias nuevas. La UI
//! nunca espera al bus: publica el estado por un `Mutex` y las posiciones se
//! filtran a 200 ms.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use zbus::blocking::Connection;
use zbus::zvariant::{Array, ObjectPath, OwnedObjectPath, OwnedValue, Str};

use crate::utils::controles_media::{EventoMedia, InfoPista};

/// Nombre del reproductor en el bus. `DesktopEntry` lo ata al `.desktop`.
const NOMBRE: &str = "org.mpris.MediaPlayer2.Retroly";
/// Objeto raíz de MPRIS.
const CAMINO: &str = "/org/mpris/MediaPlayer2";
const IFACE_JUGADOR: &str = "org.mpris.MediaPlayer2.Player";
const IFACE_PROPIEDADES: &str = "org.freedesktop.DBus.Properties";

/// Pista publicada en el bus.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pista {
    ruta: PathBuf,
    titulo: String,
    artista: String,
    album: String,
    caratula: Option<PathBuf>,
    duracion: Duration,
    /// Identificador incremental de la pista (`mpris:trackid`).
    numero: u64,
}

impl Pista {
    fn desde(info: &InfoPista<'_>) -> Self {
        Self {
            ruta: info.ruta.to_path_buf(),
            titulo: info.titulo.to_owned(),
            artista: info.artista.to_owned(),
            album: info.album.to_owned(),
            caratula: info.caratula.map(Path::to_path_buf),
            duracion: info.duracion,
            numero: 0,
        }
    }
}

/// Estado compartido con las interfaces del bus.
struct Estado {
    info: Option<Pista>,
    reproduciendo: bool,
    terminada: bool,
    anterior: bool,
    siguiente: bool,
    posicion: Duration,
    /// Instante en el que se fijó `posicion`, para extrapolarla mientras suena.
    instante: Instant,
    contador: u64,
}

impl Estado {
    fn nuevo() -> Self {
        Self {
            info: None,
            reproduciendo: false,
            terminada: false,
            anterior: false,
            siguiente: false,
            posicion: Duration::ZERO,
            instante: Instant::now(),
            contador: 0,
        }
    }

    fn playback(&self) -> &'static str {
        if self.info.is_none() || self.terminada {
            "Stopped"
        } else if self.reproduciendo {
            "Playing"
        } else {
            "Paused"
        }
    }

    fn posicion_actual(&self) -> Duration {
        if self.info.is_none() {
            return Duration::ZERO;
        }
        if !self.reproduciendo || self.terminada {
            return self.posicion;
        }

        let candidata = self.posicion.saturating_add(self.instante.elapsed());
        match self.info.as_ref().map(|pista| pista.duracion) {
            Some(total) if !total.is_zero() => candidata.min(total),
            _ => candidata,
        }
    }

    /// Firma del contenido visible: si no cambia, no se emiten propiedades.
    fn firma(&self) -> (Option<Pista>, bool, bool, bool, bool) {
        (
            self.info.clone(),
            self.reproduciendo,
            self.terminada,
            self.anterior,
            self.siguiente,
        )
    }
}

/// Controles MPRIS activos.
pub struct Mpris {
    conexion: Connection,
    estado: Arc<Mutex<Estado>>,
    firma: Mutex<Option<(Option<Pista>, bool, bool, bool, bool)>>,
    ultima_posicion: Mutex<Duration>,
}

impl Mpris {
    /// Registra el nombre MPRIS en el bus de sesión.
    ///
    /// Devuelve `None` si no hay bus de sesión (por ejemplo, una sesión sin
    /// D-Bus) o si el nombre ya está tomado por otro reproductor.
    pub fn nuevo(eventos: Sender<EventoMedia>) -> Option<Self> {
        let estado = Arc::new(Mutex::new(Estado::nuevo()));

        let raiz = Raiz {
            eventos: Mutex::new(eventos.clone()),
        };
        let jugador = Jugador {
            estado: Arc::clone(&estado),
            eventos: Mutex::new(eventos),
        };

        let conexion = match zbus::blocking::connection::Builder::session()
            .ok()?
            .name(NOMBRE)
            .ok()?
            .serve_at(CAMINO, raiz)
            .ok()?
            .serve_at(CAMINO, jugador)
            .ok()?
            .build()
        {
            Ok(conexion) => conexion,
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!("mpris: {error}"));
                return None;
            }
        };

        Some(Self {
            conexion,
            estado,
            firma: Mutex::new(None),
            ultima_posicion: Mutex::new(Duration::ZERO),
        })
    }

    /// Publica la pista en curso y el estado de reproducción.
    pub fn publicar(
        &self,
        info: Option<InfoPista<'_>>,
        reproduciendo: bool,
        terminada: bool,
        anterior: bool,
        siguiente: bool,
        posicion: Duration,
    ) {
        let nueva = info.map(|info| Pista::desde(&info));

        let cambiadas = {
            let Ok(mut estado) = self.estado.lock() else {
                return;
            };

            let mut nueva_pista = nueva;
            if let Some(pista) = nueva_pista.as_mut() {
                let mismo_archivo = estado
                    .info
                    .as_ref()
                    .is_some_and(|actual| actual.ruta == pista.ruta);
                if !mismo_archivo {
                    estado.contador = estado.contador.wrapping_add(1);
                }
                pista.numero = estado.contador;
            }

            estado.info = nueva_pista;
            estado.reproduciendo = reproduciendo;
            estado.terminada = terminada;
            estado.anterior = anterior;
            estado.siguiente = siguiente;
            estado.posicion = posicion;
            estado.instante = Instant::now();

            let actual = estado.firma();
            let Ok(mut firma) = self.firma.lock() else {
                return;
            };
            if firma.as_ref() == Some(&actual) {
                None
            } else {
                *firma = Some(actual);
                Some(cambiadas(&estado))
            }
        };

        let Some(cambiadas) = cambiadas else {
            return;
        };

        // El `Mutex` de `estado` ya está libre: `emit_signal` bombea el
        // ejecutor de zbus y podría despachar una consulta de propiedades.
        let _ = self.conexion.emit_signal(
            Option::<&str>::None,
            CAMINO,
            IFACE_PROPIEDADES,
            "PropertiesChanged",
            &(IFACE_JUGADOR, cambiadas, Vec::<String>::new()),
        );
    }

    /// Actualiza la posición visible para los clientes del bus.
    ///
    /// La UI la refresca a menudo; se filtra a 200 ms para no inundar el bus.
    pub fn posicion(&self, posicion: Duration) {
        let Ok(mut ultima) = self.ultima_posicion.lock() else {
            return;
        };

        let diferencia = if posicion > *ultima {
            posicion - *ultima
        } else {
            *ultima - posicion
        };
        if diferencia < Duration::from_millis(200) {
            return;
        }
        *ultima = posicion;
        drop(ultima);

        if let Ok(mut estado) = self.estado.lock() {
            estado.posicion = posicion;
            estado.instante = Instant::now();
        }
    }
}

/// Propiedades cambiadas que se anuncian al bus.
fn cambiadas(estado: &Estado) -> HashMap<String, OwnedValue> {
    let mut propiedades = HashMap::new();

    propiedades.insert(
        "PlaybackStatus".into(),
        OwnedValue::from(Str::from(estado.playback())),
    );
    propiedades.insert("Metadata".into(), OwnedValue::from(metadatos(estado)));
    propiedades.insert("CanGoNext".into(), OwnedValue::from(estado.siguiente));
    propiedades.insert("CanGoPrevious".into(), OwnedValue::from(estado.anterior));
    propiedades.insert(
        "CanPlay".into(),
        OwnedValue::from(estado.info.is_some()),
    );
    propiedades.insert(
        "CanPause".into(),
        OwnedValue::from(estado.info.is_some()),
    );

    propiedades
}

/// Metadatos MPRIS de la pista en curso.
fn metadatos(estado: &Estado) -> HashMap<String, OwnedValue> {
    let mut campos = HashMap::new();

    let Some(pista) = estado.info.as_ref() else {
        return campos;
    };

    if let Ok(camino) = ObjectPath::try_from(id_pista(pista.numero).as_str()) {
        campos.insert("mpris:trackid".into(), OwnedValue::from(camino));
    }

    campos.insert(
        "mpris:length".into(),
        OwnedValue::from(pista.duracion.as_micros() as i64),
    );
    campos.insert(
        "xesam:title".into(),
        OwnedValue::from(Str::from(pista.titulo.as_str())),
    );
    campos.insert(
        "xesam:album".into(),
        OwnedValue::from(Str::from(pista.album.as_str())),
    );
    campos.insert(
        "xesam:url".into(),
        OwnedValue::from(Str::from(url_archivo(&pista.ruta))),
    );

    let artistas = Array::from(vec![Str::from(pista.artista.as_str())]);
    if let Ok(valor) = OwnedValue::try_from(artistas) {
        campos.insert("xesam:artist".into(), valor);
    }

    if let Some(caratula) = &pista.caratula {
        campos.insert(
            "mpris:artUrl".into(),
            OwnedValue::from(Str::from(url_archivo(caratula))),
        );
    }

    campos
}

fn id_pista(numero: u64) -> String {
    format!("/org/retroly/track/{numero}")
}

/// Convierte una ruta en `file://` con los bytes no seguros escapados.
fn url_archivo(ruta: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;

    let mut url = String::from("file://");

    for &byte in ruta.as_os_str().as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                url.push(byte as char);
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }

    url
}

fn desplazar(desde: Duration, micros: i64, total: Duration) -> Duration {
    let objetivo = (desde.as_micros() as i64).saturating_add(micros).max(0) as u64;
    let destino = Duration::from_micros(objetivo);

    if !total.is_zero() && destino > total {
        total
    } else {
        destino
    }
}

// --- Interfaces --------------------------------------------------------------

/// `org.mpris.MediaPlayer2`: identidad y «traer al frente».
struct Raiz {
    eventos: Mutex<Sender<EventoMedia>>,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Raiz {
    /// Trae la ventana del reproductor al frente.
    fn raise(&self) {
        if let Ok(eventos) = self.eventos.lock() {
            let _ = eventos.send(EventoMedia::Activar);
        }
    }

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> String {
        String::from("Retroly")
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> String {
        String::from("Retroly")
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

/// `org.mpris.MediaPlayer2.Player`: transporte, estado y metadatos.
struct Jugador {
    estado: Arc<Mutex<Estado>>,
    eventos: Mutex<Sender<EventoMedia>>,
}

impl Jugador {
    fn enviar(&self, evento: EventoMedia) {
        if let Ok(eventos) = self.eventos.lock() {
            let _ = eventos.send(evento);
        }
    }

    fn buscar(&self, posicion: Duration) {
        self.enviar(EventoMedia::Buscar(posicion));
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Jugador {
    fn play(&self) {
        self.enviar(EventoMedia::Reproducir);
    }

    fn pause(&self) {
        self.enviar(EventoMedia::Pausar);
    }

    fn play_pause(&self) {
        let reproduciendo = self
            .estado
            .lock()
            .map(|estado| estado.reproduciendo)
            .unwrap_or(false);

        self.enviar(if reproduciendo {
            EventoMedia::Pausar
        } else {
            EventoMedia::Reproducir
        });
    }

    fn stop(&self) {
        self.enviar(EventoMedia::Pausar);
        self.buscar(Duration::ZERO);
    }

    fn next(&self) {
        self.enviar(EventoMedia::Siguiente);
    }

    fn previous(&self) {
        self.enviar(EventoMedia::Anterior);
    }

    /// Desplazamiento relativo en microsegundos.
    fn seek(&self, offset: i64) {
        let Ok(estado) = self.estado.lock() else {
            return;
        };
        let total = estado
            .info
            .as_ref()
            .map(|pista| pista.duracion)
            .unwrap_or_default();
        let destino = desplazar(estado.posicion_actual(), offset, total);
        drop(estado);

        self.buscar(destino);
    }

    /// Posición absoluta en microsegundos para una pista concreta.
    fn set_position(&self, track_id: OwnedObjectPath, position: i64) {
        let Ok(estado) = self.estado.lock() else {
            return;
        };

        let Some(pista) = estado.info.as_ref() else {
            return;
        };

        // Fuera de rango o de otra pista: la especificación pide ignorarlo.
        if track_id.as_str() != id_pista(pista.numero)
            || position < 0
            || (!pista.duracion.is_zero()
                && Duration::from_micros(position as u64) > pista.duracion)
        {
            return;
        }

        let destino = Duration::from_micros(position as u64);
        drop(estado);

        self.buscar(destino);
    }

    fn open_uri(&self, _uri: String) -> zbus::fdo::Result<()> {
        Err(zbus::fdo::Error::NotSupported(
            String::from("Retroly no abre URIs de audio"),
        ))
    }

    #[zbus(property)]
    fn playback_status(&self) -> String {
        let estado = self.estado.lock().unwrap_or_else(|error| error.into_inner());
        String::from(estado.playback())
    }

    #[zbus(property)]
    fn loop_status(&self) -> String {
        String::from("None")
    }

    #[zbus(property)]
    fn set_loop_status(&self, _valor: String) {}

    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn set_rate(&self, _valor: f64) {}

    #[zbus(property)]
    fn shuffle(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn set_shuffle(&self, _valor: bool) {}

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let estado = self.estado.lock().unwrap_or_else(|error| error.into_inner());
        metadatos(&estado)
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn set_volume(&self, _valor: f64) {}

    /// Posición en microsegundos; los clientes la consultan periódicamente.
    #[zbus(property)]
    fn position(&self) -> i64 {
        let estado = self.estado.lock().unwrap_or_else(|error| error.into_inner());
        estado.posicion_actual().as_micros() as i64
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        let estado = self.estado.lock().unwrap_or_else(|error| error.into_inner());
        estado.siguiente
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        let estado = self.estado.lock().unwrap_or_else(|error| error.into_inner());
        estado.anterior
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        let estado = self.estado.lock().unwrap_or_else(|error| error.into_inner());
        estado.info.is_some()
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        let estado = self.estado.lock().unwrap_or_else(|error| error.into_inner());
        estado.info.is_some()
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        let estado = self.estado.lock().unwrap_or_else(|error| error.into_inner());
        estado.info.is_some()
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}
