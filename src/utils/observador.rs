//! Observador de cambios en las carpetas de música.
//!
//! El watcher solo avisa de que «algo cambió»: no se interpretan las rutas de
//! los eventos. El escaneo incremental compara las huellas de los archivos y
//! decide qué leer de verdad. Así se evitan los problemas de renombrados,
//! mayúsculas y rutas que dependen de cada backend.
//!
//! Los eventos se agrupan en un hilo propio: tras el último cambio se espera un
//! margen de silencio y se envía un único aviso a la UI. Copiar un álbum entero
//! produce un solo escaneo, no cientos.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

/// Silencio que debe haber tras el último evento para lanzar la comprobación.
const MS_QUIETUD: u64 = 2_200;

enum Mensaje {
    Cambio,
    Error(String),
}

/// Watcher de las carpetas configuradas y su hilo de agrupación.
pub struct ObservadorCarpetas {
    /// Se conserva para que el watcher siga vivo. Si no se pudo crear, el
    /// llamador usa el sondeo de respaldo.
    observador: Option<RecommendedWatcher>,
    /// Canal de los eventos del watcher hacia el hilo de agrupación.
    emisor: Sender<Mensaje>,
    /// Hilo de agrupación. Se deja detached: termina solo cuando el watcher y
    /// el emisor se sueltan. No se hace `join` para no bloquear la UI.
    _hilo: Option<std::thread::JoinHandle<()>>,
    /// Alguna carpeta no entrega eventos de forma fiable (WSL sobre `/mnt`,
    /// unidades de red o error al registrar el watcher).
    requiere_sondeo: bool,
    /// Se pone a `true` si el watcher avisa de un error en marcha: puede haber
    /// dejado de entregar eventos (p. ej. desbordamiento de búfer en Windows).
    /// Compartido con el callback del watcher.
    sondeo_forzado: Arc<AtomicBool>,
}

impl ObservadorCarpetas {
    /// Crea el observador y devuelve también el receptor de avisos para la UI.
    pub fn nuevo(carpetas: &[PathBuf]) -> (Self, Receiver<()>) {
        let (emisor, receptor_eventos) = mpsc::channel();
        let (emisor_avisos, receptor_avisos) = mpsc::channel();

        let hilo = std::thread::Builder::new()
            .name("retroly-observador".to_string())
            .spawn(move || agrupar(receptor_eventos, emisor_avisos))
            .map_err(|error| anotar(&format!("no se pudo crear el hilo del observador: {error}")))
            .ok();

        let fallo_hilo = hilo.is_none();
        let mut observador = Self {
            observador: None,
            emisor,
            _hilo: hilo,
            requiere_sondeo: fallo_hilo,
            sondeo_forzado: Arc::new(AtomicBool::new(false)),
        };
        observador.vigilar(carpetas);

        (observador, receptor_avisos)
    }

    /// Indica si hay que comprobar también por sondeo periódico.
    pub fn requiere_sondeo(&self) -> bool {
        self.requiere_sondeo
            || self.observador.is_none()
            || self.sondeo_forzado.load(Ordering::Relaxed)
    }

    fn vigilar(&mut self, carpetas: &[PathBuf]) {
        let emisor = self.emisor.clone();
        let sondeo_forzado = Arc::clone(&self.sondeo_forzado);
        let callback = move |resultado: Result<notify::Event, notify::Error>| match resultado {
            Ok(evento) => {
                // En Linux, notify emite `Access(Open)` al abrir un archivo. El
                // propio escaneo abre los archivos al leer tags y el reproductor
                // al sonar, así que reaccionar a esos eventos provocaría
                // escaneos en cadena. Se descartan los accesos de lectura y las
                // aperturas; se conserva `Access(Close(Write))` como red de
                // seguridad para escrituras que no emitan `Modify`.
                let solo_lectura = match evento.kind {
                    notify::EventKind::Access(notify::event::AccessKind::Close(
                        notify::event::AccessMode::Write,
                    )) => false,
                    notify::EventKind::Access(_) => true,
                    _ => false,
                };

                if solo_lectura {
                    return;
                }

                let _ = emisor.send(Mensaje::Cambio);
            }
            Err(error) => {
                // Un error puede marcar que el watcher dejó de entregar eventos:
                // se activa el sondeo de respaldo aunque se creara bien.
                sondeo_forzado.store(true, Ordering::Relaxed);
                let _ = emisor.send(Mensaje::Error(error.to_string()));
            }
        };

        let mut watcher = match notify::recommended_watcher(callback) {
            Ok(watcher) => watcher,
            Err(error) => {
                self.requiere_sondeo = true;
                anotar(&format!("no se pudo crear el watcher: {error}"));
                return;
            }
        };

        for carpeta in carpetas {
            if !carpeta.is_dir() {
                self.requiere_sondeo = true;
                anotar(&format!(
                    "carpeta no disponible para el observador: {}",
                    carpeta.display()
                ));
                continue;
            }

            // Los enlaces simbólicos se resuelven para vigilar el destino real
            // y para consultar el montaje que lo contiene.
            let destino = std::fs::canonicalize(carpeta).unwrap_or_else(|_| carpeta.clone());

            if montaje_requiere_sondeo(&destino) {
                self.requiere_sondeo = true;
            }

            if let Err(error) = watcher.watch(&destino, RecursiveMode::Recursive) {
                self.requiere_sondeo = true;
                anotar(&format!(
                    "no se pudo vigilar {}: {error}",
                    destino.display()
                ));
            }
        }

        self.observador = Some(watcher);
    }
}

/// Agrupa los eventos: espera a que el árbol quede quieto y avisa una vez.
fn agrupar(receptor: Receiver<Mensaje>, emisor: Sender<()>) {
    while let Ok(mensaje) = receptor.recv() {
        registrar(mensaje);

        loop {
            match receptor.recv_timeout(Duration::from_millis(MS_QUIETUD)) {
                Ok(mensaje) => registrar(mensaje),
                Err(RecvTimeoutError::Timeout) => {
                    if emisor.send(()).is_err() {
                        return;
                    }
                    break;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

fn registrar(mensaje: Mensaje) {
    if let Mensaje::Error(error) = mensaje {
        anotar(&error);
    }
}

fn anotar(mensaje: &str) {
    #[cfg(not(test))]
    crate::utils::diagnostico::anotar(&format!("observador: {mensaje}"));

    #[cfg(test)]
    let _ = mensaje;
}

/// Indica si la carpeta vive en un montaje cuyos cambios no llegan por inotify
/// de forma fiable (WSL sobre los discos de Windows, SMB, NFS...).
#[cfg(target_os = "linux")]
fn montaje_requiere_sondeo(ruta: &Path) -> bool {
    let Ok(montajes) = std::fs::read_to_string("/proc/mounts") else {
        return false;
    };

    let ruta = ruta.to_string_lossy();
    let mut mejor: Option<(String, String)> = None;

    for linea in montajes.lines() {
        let mut partes = linea.split_whitespace();
        let Some(_dispositivo) = partes.next() else {
            continue;
        };
        let Some(punto) = partes.next() else {
            continue;
        };
        let Some(tipo) = partes.next() else {
            continue;
        };

        let punto = desescapar(punto);
        if es_prefijo(&ruta, &punto)
            && mejor
                .as_ref()
                .map_or(true, |(actual, _)| punto.len() > actual.len())
        {
            mejor = Some((punto, tipo.to_string()));
        }
    }

    mejor.is_some_and(|(_, tipo)| {
        matches!(
            tipo.as_str(),
            "9p"
                | "drvfs"
                | "virtiofs"
                | "cifs"
                | "smb3"
                | "nfs"
                | "nfs4"
                | "fuse.sshfs"
                | "fuse.rclone"
        )
    })
}

#[cfg(windows)]
fn montaje_requiere_sondeo(ruta: &Path) -> bool {
    // Una ruta UNC (\\servidor\recurso) puede no entregar notificaciones de
    // cambio de forma fiable. Las unidades de red mapeadas (`Z:\`) también se
    // marcan: algunas aceptan el watcher pero nunca entregan eventos.
    // `canonicalize` devuelve las rutas locales como `\\?\C:\...` y las UNC
    // como `\\?\UNC\...`.
    let texto = ruta.to_string_lossy().to_ascii_uppercase();
    if texto.starts_with("\\\\?\\UNC\\")
        || (texto.starts_with("\\\\") && !texto.starts_with("\\\\?\\"))
    {
        return true;
    }

    let mut caracteres = texto.chars();
    let Some(unidad) = caracteres.next() else {
        return false;
    };
    if !unidad.is_ascii_alphabetic() || caracteres.next() != Some(':') {
        return false;
    }

    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows::Win32::System::WindowsProgramming::DRIVE_REMOTE;
    use windows::core::PCWSTR;

    let raiz: Vec<u16> = format!("{unidad}:\\")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `raiz` termina en NUL y sigue viva durante la llamada.
    let tipo = unsafe { GetDriveTypeW(PCWSTR(raiz.as_ptr())) };
    tipo == DRIVE_REMOTE
}

#[cfg(not(any(target_os = "linux", windows)))]
fn montaje_requiere_sondeo(_ruta: &Path) -> bool {
    false
}

/// Compara una ruta con un punto de montaje respetando el límite del nombre.
#[cfg(any(target_os = "linux", test))]
fn es_prefijo(ruta: &str, punto: &str) -> bool {
    punto == "/" || ruta == punto || ruta.starts_with(&format!("{punto}/"))
}

/// Deshace los escapes octales que `/proc/mounts` usa en los puntos de montaje.
#[cfg(any(target_os = "linux", test))]
fn desescapar(texto: &str) -> String {
    texto
        .replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_prefijos_de_montaje() {
        assert!(es_prefijo("/mnt/c/Music", "/mnt/c"));
        assert!(es_prefijo("/mnt/c", "/mnt/c"));
        assert!(es_prefijo("/cualquiera", "/"));
        assert!(!es_prefijo("/mnt/casa", "/mnt/c"));
    }

    #[test]
    fn desescapa_los_espacios_de_mounts() {
        assert_eq!(
            desescapar("/mnt/c/My\\040Music"),
            "/mnt/c/My Music".to_string()
        );
    }

    #[cfg(windows)]
    #[test]
    fn reconoce_las_rutas_de_red_en_windows() {
        assert!(montaje_requiere_sondeo(Path::new(r"\\servidor\recurso")));
        assert!(montaje_requiere_sondeo(Path::new(
            r"\\?\UNC\servidor\recurso"
        )));
        assert!(!montaje_requiere_sondeo(Path::new(r"C:\Musica")));
    }

    #[test]
    fn avisa_de_un_cambio_real() {
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::{Instant, UNIX_EPOCH};

        static CONTADOR: AtomicU64 = AtomicU64::new(0);
        let secuencia = CONTADOR.fetch_add(1, Ordering::Relaxed);
        let ahora = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("reloj después de 1970")
            .as_nanos();
        let carpeta = std::env::temp_dir().join(format!(
            "retroly-observador-{}-{ahora}-{secuencia}",
            std::process::id()
        ));

        std::fs::create_dir_all(&carpeta).expect("crea la carpeta temporal");
        let (observador, receptor) = ObservadorCarpetas::nuevo(std::slice::from_ref(&carpeta));

        // En contenedores o sistemas donde el watcher no está disponible no
        // tiene sentido esperar un evento: el respaldo por sondeo lo cubre.
        if observador.requiere_sondeo() {
            let _ = std::fs::remove_dir_all(&carpeta);
            return;
        }

        // Margen para que el watcher quede registrado antes de escribir.
        std::thread::sleep(Duration::from_millis(200));
        let inicio = Instant::now();
        std::fs::write(carpeta.join("nuevo.mp3"), b"x").expect("escribe el archivo");

        assert!(
            receptor.recv_timeout(Duration::from_secs(10)).is_ok(),
            "el observador no avisó del cambio"
        );
        assert!(inicio.elapsed() >= Duration::from_millis(MS_QUIETUD));

        drop(observador);
        let _ = std::fs::remove_dir_all(&carpeta);
    }
}
