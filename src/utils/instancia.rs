//! Instancia única de la aplicación y apertura de archivos.
//!
//! Abrir Retroly otra vez con la ventana ya abierta trae esa ventana al frente
//! en vez de arrancar un segundo reproductor (y una segunda entrada en la barra
//! de tareas). En Windows se resuelve con un mutex con nombre que detecta la
//! instancia viva; la segunda instancia delega el primer plano y avisa a la
//! primera, que decide qué ventana traer al frente. El aviso es un vector de
//! rutas **posiblemente vacío**: sin archivos, la segunda apertura solo pide
//! enfocar la ventana correcta.
//!
//! Si la segunda apertura llega con archivos de audio (`Retroly.exe pista.flac`
//! o un «Abrir con…»), las rutas se reenvían a la instancia viva por un named
//! pipe (`\\.\pipe\Retroly-Abrir`). La primera instancia escucha en un hilo y
//! entrega las rutas por un canal que `App` sondea desde la UI.
//!
//! En Linux el mismo papel lo hace un socket Unix (`retroly-instancia.sock` en
//! `$XDG_RUNTIME_DIR`): si el `connect` funciona hay otra instancia, se reenvían
//! las rutas y esta apertura termina; si no, este proceso crea el servicio. Un
//! socket abandonado por un proceso muerto se descarta al arrancar.
//!
//! Se llama antes de inicializar la UI: la segunda instancia debe terminar sin
//! tocar la colección, el audio ni los archivos de configuración.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

#[cfg(windows)]
use std::sync::mpsc::Sender;
#[cfg(windows)]
use std::time::Duration;

/// Separador entre rutas en el pipe/socket: NUL no puede aparecer en una ruta.
#[cfg(any(windows, target_os = "linux"))]
const SEPARADOR_RUTAS: u8 = 0;

/// Mutex con nombre compartido por todas las aperturas del mismo usuario.
#[cfg(windows)]
const NOMBRE_MUTEX: &str = "Local\\Retroly-Instancia-Unica";
/// Named pipe por el que la segunda instancia reenvía las rutas a la primera.
#[cfg(windows)]
const NOMBRE_PIPE: &str = r"\\.\pipe\Retroly-Abrir";
#[cfg(windows)]
const ERROR_ALREADY_EXISTS: u32 = 183;
/// `AllowSetForegroundWindow(ASFW_ANY)`: permite ceder el primer plano.
#[cfg(windows)]
const ASFW_ANY: u32 = u32::MAX;

/// Nombre del socket de instancia única en Linux (dentro de `$XDG_RUNTIME_DIR`).
#[cfg(target_os = "linux")]
const NOMBRE_SOCKET: &str = "retroly-instancia.sock";

// --- Named pipe --------------------------------------------------------------

/// Valor de `INVALID_HANDLE_VALUE` (el cast de `HANDLE` a entero con signo).
#[cfg(windows)]
const HANDLE_INVALIDO: isize = -1;
/// `PIPE_ACCESS_INBOUND`: el servidor solo lee.
#[cfg(windows)]
const PIPE_ACCESS_INBOUND: u32 = 0x0000_0001;
/// `PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT`: flujo de bytes, bloqueante.
#[cfg(windows)]
const PIPE_TIPO_BYTE: u32 = 0x0000_0000;
#[cfg(windows)]
const PIPE_LECTURA_BYTE: u32 = 0x0000_0000;
#[cfg(windows)]
const PIPE_ESPERA: u32 = 0x0000_0000;
/// `PIPE_UNLIMITED_INSTANCES`.
#[cfg(windows)]
const PIPE_INSTANCIAS: u32 = 255;
/// Tamaño de los búferes del pipe (las rutas son pocas y cortas).
#[cfg(windows)]
const TAMANO_BUFFER: u32 = 4096;
#[cfg(windows)]
const GENERIC_WRITE: u32 = 0x4000_0000;
#[cfg(windows)]
const FILE_SHARE_READ: u32 = 0x0000_0001;
#[cfg(windows)]
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
#[cfg(windows)]
const OPEN_EXISTING: u32 = 3;
#[cfg(windows)]
const ERROR_PIPE_BUSY: u32 = 231;
#[cfg(windows)]
const ERROR_FILE_NOT_FOUND: u32 = 2;
/// `ConnectNamedPipe` devuelve este error si un cliente conectó justo antes.
#[cfg(windows)]
const ERROR_PIPE_CONNECTED: u32 = 535;

/// Devuelve las rutas de audio recibidas por línea de comandos, ya filtradas
/// por extensión soportada y existencia en disco.
pub fn rutas_de_argv() -> Vec<PathBuf> {
    std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|ruta| extension_soportada(ruta) && ruta.is_file())
        .collect()
}

/// Indica si `ruta` tiene una extensión de audio que Retroly puede reproducir.
pub fn extension_soportada(ruta: &Path) -> bool {
    crate::coleccion::escaner::es_audio(ruta)
}

/// Devuelve `true` si ya había una instancia abierta.
///
/// En ese caso la segunda instancia delega el primer plano
/// (`AllowSetForegroundWindow`), avisa a la primera por el named pipe (con las
/// rutas, si las hay) y termina de inmediato; la ventana correcta la activa
/// después la propia `App` (mini si existe, si no la principal), restaurándola
/// si está minimizada y trayéndola al escritorio virtual actual. En el primer
/// arranque el mutex se deja abierto a propósito: existe mientras viva la app y
/// es la señal que ven las siguientes aperturas; Windows lo libera al terminar
/// el proceso.
#[cfg(windows)]
pub fn ceder_a_instancia_existente(rutas: &[PathBuf]) -> bool {
    unsafe {
        let mutex = CreateMutexW(std::ptr::null(), 0, ancha(NOMBRE_MUTEX).as_ptr());
        if mutex.is_null() {
            // Sin mutex no se puede garantizar la exclusividad: se sigue como
            // si fuera la primera instancia.
            return false;
        }

        if GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }

        // Segunda instancia: se libera su propio handle, se delega el primer
        // plano y se avisa a la instancia viva (aunque no haya rutas). La
        // activación real la decide `App`.
        let _ = CloseHandle(mutex as isize);
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let _ = enviar_rutas(rutas);
        true
    }
}

/// ¿Hay una instancia de la app abierta en esta sesión? (mismo mutex que usa
/// la instancia única; lo consultan el instalador y el desinstalador).
#[cfg(windows)]
pub fn en_ejecucion() -> bool {
    unsafe {
        let mutex = CreateMutexW(std::ptr::null(), 0, ancha(NOMBRE_MUTEX).as_ptr());
        if mutex.is_null() {
            return false;
        }
        let existe = GetLastError() == ERROR_ALREADY_EXISTS;
        let _ = CloseHandle(mutex as isize);
        existe
    }
}

/// En Linux la instancia viva se detecta conectando al socket Unix. Si
/// responde, se avisa (con las rutas, si las hay) y esta apertura termina; la
/// ventana correcta la activa después la propia `App`.
#[cfg(target_os = "linux")]
pub fn ceder_a_instancia_existente(rutas: &[PathBuf]) -> bool {
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    let Some(socket) = ruta_socket() else {
        return false;
    };

    // Sin socket (o con el de un proceso muerto) esta es la primera instancia.
    let Ok(mut flujo) = UnixStream::connect(&socket) else {
        return false;
    };

    if !rutas.is_empty() {
        let _ = flujo.write_all(&codificar_rutas(rutas));
    }

    // El cierre de escritura marca el final del mensaje (también vacío, que
    // significa «trae la ventana al frente»): el servidor lee hasta EOF.
    let _ = flujo.shutdown(std::net::Shutdown::Write);
    true
}

/// En otros sistemas no se aplica: la app arranca normalmente.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn ceder_a_instancia_existente(_rutas: &[PathBuf]) -> bool {
    false
}

/// Arranca el hilo que escucha el named pipe y devuelve el receptor que `App`
/// sondea desde la UI. Cada mensaje es un aviso de segunda apertura; el vector
/// de rutas puede estar vacío. En otros sistemas no hay pipe y devuelve `None`.
#[cfg(windows)]
pub fn iniciar_servidor_archivos() -> Option<Receiver<Vec<PathBuf>>> {
    let (emisor, receptor) = std::sync::mpsc::channel();
    std::thread::spawn(move || servir_archivos(emisor));
    Some(receptor)
}

/// Arranca el hilo que escucha el socket y devuelve el receptor que `App`
/// sondea desde la UI. Si el socket no se puede crear, la app arranca igual
/// pero sin instancia única.
#[cfg(target_os = "linux")]
pub fn iniciar_servidor_archivos() -> Option<Receiver<Vec<PathBuf>>> {
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;

    let socket = ruta_socket()?;
    let escucha = crear_escucha(&socket)?;

    // `$XDG_RUNTIME_DIR` ya es privado del usuario; en la carpeta temporal el
    // permiso del propio socket evita que otros usuarios conecten.
    let _ = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600));

    let (emisor, receptor) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for conexion in escucha.incoming() {
            let Ok(mut flujo) = conexion else {
                // Error del sistema (p. ej. sin descriptores): no girar en vacío.
                std::thread::sleep(std::time::Duration::from_millis(100));
                continue;
            };

            let mut datos = Vec::new();
            if flujo.read_to_end(&mut datos).is_err() {
                continue;
            }

            let rutas = analizar_rutas(&datos);
            // También un mensaje vacío es válido: significa «enfoca la ventana».
            let _ = emisor.send(rutas);
        }
    });

    Some(receptor)
}

/// En otros sistemas no hay segunda instancia ni socket.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn iniciar_servidor_archivos() -> Option<Receiver<Vec<PathBuf>>> {
    None
}

/// Ruta del socket de instancia única.
///
/// `$XDG_RUNTIME_DIR` es el sitio correcto (privado del usuario y se borra al
/// cerrar sesión); si no existe se cae a la carpeta temporal con el uid en el
/// nombre para no chocar con otros usuarios.
#[cfg(target_os = "linux")]
fn ruta_socket() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        let dir = PathBuf::from(dir);
        if !dir.as_os_str().is_empty() {
            return Some(dir.join(NOMBRE_SOCKET));
        }
    }

    Some(std::env::temp_dir().join(format!("retroly-instancia-{}.sock", uid())))
}

/// Uid del usuario sin añadir `libc`: es el dueño de su carpeta personal.
#[cfg(target_os = "linux")]
fn uid() -> u32 {
    use std::os::unix::fs::MetadataExt;

    std::env::var_os("HOME")
        .map(PathBuf::from)
        .and_then(|home| std::fs::metadata(home).ok())
        .map(|meta| meta.uid())
        .unwrap_or(0)
}

/// Crea el listener descartando el socket de una instancia anterior muerta.
#[cfg(target_os = "linux")]
fn crear_escucha(socket: &Path) -> Option<std::os::unix::net::UnixListener> {
    use std::os::unix::net::{UnixListener, UnixStream};

    match UnixListener::bind(socket) {
        Ok(escucha) => Some(escucha),
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
            // Si alguien responde, otra instancia acaba de crear el socket:
            // no se toca. Si no, el archivo quedó de un proceso que no cerró
            // limpio (o que abortó) y se puede reemplazar.
            if UnixStream::connect(socket).is_ok() {
                return None;
            }

            std::fs::remove_file(socket).ok()?;
            UnixListener::bind(socket).ok()
        }
        Err(error) => {
            crate::utils::diagnostico::anotar(&format!("socket de instancia: {error}"));
            None
        }
    }
}

/// Bucle del servidor: acepta conexiones sucesivas y reenvía las rutas leídas
/// (posiblemente vacías, cuando la segunda apertura solo pide enfocar).
#[cfg(windows)]
fn servir_archivos(emisor: Sender<Vec<PathBuf>>) {
    loop {
        match atender_conexion() {
            Some(rutas) => {
                let _ = emisor.send(rutas);
            }
            None => {
                // Pausa breve antes de reintentar crear el pipe.
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// Acepta una conexión, lee las rutas y las devuelve. `None` si no se pudo
/// crear o conectar el pipe (se reintenta desde el bucle).
#[cfg(windows)]
fn atender_conexion() -> Option<Vec<PathBuf>> {
    let nombre = ancha(NOMBRE_PIPE);

    let pipe = unsafe {
        CreateNamedPipeW(
            nombre.as_ptr(),
            PIPE_ACCESS_INBOUND,
            PIPE_TIPO_BYTE | PIPE_LECTURA_BYTE | PIPE_ESPERA,
            PIPE_INSTANCIAS,
            TAMANO_BUFFER,
            TAMANO_BUFFER,
            0,
            std::ptr::null(),
        )
    };

    if pipe as isize == HANDLE_INVALIDO {
        crate::utils::diagnostico::anotar("pipe: no se pudo crear el servidor");
        return None;
    }

    // `ConnectNamedPipe` bloquea hasta que llega un cliente. Si un cliente ya
    // conectó entre `CreateNamedPipeW` y `ConnectNamedPipe`, devuelve
    // `ERROR_PIPE_CONNECTED` y la conexión también es válida.
    let conectado = unsafe { ConnectNamedPipe(pipe, std::ptr::null_mut()) };
    if conectado == 0 {
        let error = unsafe { GetLastError() };
        if error != ERROR_PIPE_CONNECTED {
            unsafe { CloseHandle(pipe as isize) };
            return None;
        }
    }

    let mut datos = Vec::new();
    let mut buffer = [0u8; TAMANO_BUFFER as usize];
    loop {
        let mut leidos = 0u32;
        let ok = unsafe {
            ReadFile(
                pipe,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                &mut leidos,
                std::ptr::null_mut(),
            )
        };

        // El cliente cierra el pipe al terminar de escribir: `ReadFile` acaba
        // en `0` (o en `ERROR_BROKEN_PIPE`) y se da la lectura por completa.
        if ok == 0 || leidos == 0 {
            break;
        }
        datos.extend_from_slice(&buffer[..leidos as usize]);
    }

    unsafe { CloseHandle(pipe as isize) };

    Some(analizar_rutas(&datos))
}

/// Envía las rutas por el named pipe, reintentando mientras la primera
/// instancia termina de crear el pipe (hasta ~2 s).
#[cfg(windows)]
fn enviar_rutas(rutas: &[PathBuf]) -> bool {
    let nombre = ancha(NOMBRE_PIPE);

    for _ in 0..40 {
        let pipe = unsafe {
            CreateFileW(
                nombre.as_ptr(),
                GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };

        if pipe as isize == HANDLE_INVALIDO {
            let error = unsafe { GetLastError() };
            if error != ERROR_PIPE_BUSY && error != ERROR_FILE_NOT_FOUND {
                crate::utils::diagnostico::anotar(&format!(
                    "pipe: no se pudo abrir para reenviar (error {error})"
                ));
                return false;
            }

            // El pipe aún no está listo: reintentar.
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }

        let datos = codificar_rutas(rutas);

        let mut escritos = 0u32;
        let ok = unsafe {
            WriteFile(
                pipe,
                datos.as_ptr(),
                datos.len() as u32,
                &mut escritos,
                std::ptr::null_mut(),
            )
        };

        unsafe { CloseHandle(pipe as isize) };
        return ok != 0;
    }

    false
}

/// Codifica las rutas para el pipe/socket como bytes nativos separados por NUL,
/// sin perder nombres no UTF-8 ni partir rutas con saltos de línea.
#[cfg(any(windows, target_os = "linux"))]
fn codificar_rutas(rutas: &[PathBuf]) -> Vec<u8> {
    let mut datos = Vec::new();
    for ruta in rutas {
        datos.extend_from_slice(ruta.as_os_str().as_encoded_bytes());
        datos.push(SEPARADOR_RUTAS);
    }
    datos
}

/// Decodifica las rutas que envía el cliente, descartando las que no son
/// archivos de audio existentes.
#[cfg(any(windows, target_os = "linux"))]
fn analizar_rutas(datos: &[u8]) -> Vec<PathBuf> {
    datos
        .split(|byte| *byte == SEPARADOR_RUTAS)
        .filter(|linea| !linea.is_empty())
        // SAFETY: los bytes vienen de `OsStr::as_encoded_bytes` del mismo SO.
        .map(|linea| PathBuf::from(unsafe {
            std::ffi::OsStr::from_encoded_bytes_unchecked(linea)
        }))
        .filter(|ruta| extension_soportada(ruta) && ruta.is_file())
        .collect()
}

/// Cadena UTF-16 terminada en cero para las APIs de Windows.
#[cfg(windows)]
fn ancha(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(
        atributos: *const core::ffi::c_void,
        propietario: i32,
        nombre: *const u16,
    ) -> *mut core::ffi::c_void;
    fn GetLastError() -> u32;
    fn CloseHandle(objeto: isize) -> i32;
    fn CreateNamedPipeW(
        nombre: *const u16,
        modo_apertura: u32,
        modo_pipe: u32,
        instancias_max: u32,
        tamano_salida: u32,
        tamano_entrada: u32,
        tiempo_espera: u32,
        atributos: *const core::ffi::c_void,
    ) -> *mut core::ffi::c_void;
    fn ConnectNamedPipe(pipe: *mut core::ffi::c_void, solapada: *mut core::ffi::c_void) -> i32;
    fn CreateFileW(
        nombre: *const u16,
        acceso: u32,
        compartir: u32,
        atributos: *const core::ffi::c_void,
        creacion: u32,
        banderas: u32,
        plantilla: *mut core::ffi::c_void,
    ) -> *mut core::ffi::c_void;
    fn ReadFile(
        archivo: *mut core::ffi::c_void,
        buffer: *mut u8,
        tamano: u32,
        leidos: *mut u32,
        solapada: *mut core::ffi::c_void,
    ) -> i32;
    fn WriteFile(
        archivo: *mut core::ffi::c_void,
        buffer: *const u8,
        tamano: u32,
        escritos: *mut u32,
        solapada: *mut core::ffi::c_void,
    ) -> i32;
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn AllowSetForegroundWindow(proceso: u32) -> i32;
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_rutas_sobreviven_al_reenvio() {
        let carpeta = std::env::temp_dir().join(format!(
            "retroly-instancia-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&carpeta).expect("crea la carpeta temporal");
        let ruta = carpeta.join("uno.flac");
        std::fs::write(&ruta, b"x").expect("escribe el archivo");

        let rutas = analizar_rutas(&codificar_rutas(std::slice::from_ref(&ruta)));
        assert_eq!(rutas, vec![ruta]);

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[cfg(unix)]
    #[test]
    fn las_rutas_con_salto_de_linea_no_se_parten() {
        let carpeta = std::env::temp_dir().join(format!(
            "retroly-instancia-salto-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&carpeta).expect("crea la carpeta temporal");
        let ruta = carpeta.join("uno\ndos.flac");
        std::fs::write(&ruta, b"x").expect("escribe el archivo");

        let rutas = analizar_rutas(&codificar_rutas(std::slice::from_ref(&ruta)));
        assert_eq!(rutas, vec![ruta]);

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[cfg(unix)]
    #[test]
    fn las_rutas_no_utf8_sobreviven_al_reenvio() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let carpeta = std::env::temp_dir().join(format!(
            "retroly-instancia-utf8-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&carpeta).expect("crea la carpeta temporal");
        let ruta = carpeta.join(OsString::from_vec(b"canci\xf3n.flac".to_vec()));
        std::fs::write(&ruta, b"x").expect("escribe el archivo");

        let rutas = analizar_rutas(&codificar_rutas(std::slice::from_ref(&ruta)));
        assert_eq!(rutas, vec![ruta]);

        let _ = std::fs::remove_dir_all(&carpeta);
    }
}
