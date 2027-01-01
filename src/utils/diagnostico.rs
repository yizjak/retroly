//! Diagnóstico de arranque y de escritura.
//!
//! En release no hay consola (`windows_subsystem = "windows"`): un fallo al
//! guardar se queda invisible y el usuario solo ve que "no se guardó nada".
//! Este módulo deja el contexto necesario en `Retroly.log`, dentro de la primera
//! carpeta escribible: privilegios del proceso (elevación, integridad y token
//! restringido), rutas resueltas y una prueba real de escritura en cada
//! candidata. También registra el resultado de cada escritura de datos y los
//! pánicos, que en release tampoco tienen dónde mostrarse.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use crate::utils::persistencia;

/// Nombre del log dentro de la carpeta de caché.
const NOMBRE_ARCHIVO: &str = "Retroly.log";
/// El log se reinicia al superar este tamaño para no crecer sin límite.
const MAX_BYTES: u64 = 64 * 1024;

/// Ruta elegida para el log.
///
/// `Some(None)` significa que ya se intentó y no hay ninguna carpeta escribible:
/// así no se repite la búsqueda en cada línea.
static RUTA_LOG: Mutex<Option<Option<PathBuf>>> = Mutex::new(None);

/// Privilegios del proceso, tal como se leen del token.
struct Privilegios {
    elevado: Option<bool>,
    integridad: Option<&'static str>,
    restringido: Option<bool>,
}

/// Registra el arranque completo: proceso, rutas y prueba de escritura.
///
/// Se llama al principio de `main`, antes de leer ajustes, para que quede
/// constancia incluso si el `config.json` es ilegible.
pub fn arranque() {
    let privilegios = estado_privilegios();

    anotar("=== arranque ===");
    anotar(&format!(
        "app {} ({}) pid {}",
        env!("CARGO_PKG_VERSION"),
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        std::process::id()
    ));
    //NoRevisadoLinux
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    anotar(&format!(
        "backend gpui ({})",
        std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "?".to_owned())
    ));
    anotar(&format!("exe {}", ruta_legible(&ruta_exe())));
    anotar(&format!(
        "cwd {}",
        std::env::current_dir()
            .map(|ruta| ruta.display().to_string())
            .unwrap_or_else(|_| "?".to_owned())
    ));
    anotar(&format!(
        "usuario {} elevado={} integridad={} token_restringido={}",
        usuario(),
        describir(privilegios.elevado),
        privilegios.integridad.unwrap_or("?"),
        describir(privilegios.restringido)
    ));

    for (etiqueta, carpeta) in [
        ("datos", persistencia::carpeta_datos()),
        ("cache", persistencia::carpeta_cache()),
    ] {
        match carpeta {
            Some(carpeta) => anotar(&format!(
                "{etiqueta} {} escritura={}",
                carpeta.display(),
                prueba_escritura(&carpeta)
            )),
            None => anotar(&format!("{etiqueta}: sin ruta disponible")),
        }
    }

    let temporal = std::env::temp_dir();
    anotar(&format!(
        "temp {} escritura={}",
        temporal.display(),
        prueba_escritura(&temporal)
    ));

    if let Some(carpeta) = ruta_exe().parent() {
        anotar(&format!(
            "exe_dir {} escritura={}",
            carpeta.display(),
            prueba_escritura(carpeta)
        ));
    }

    for nombre in [
        crate::ajustes::NOMBRE_ARCHIVO,
        crate::sesion::NOMBRE_ARCHIVO,
        "favoritos.m3u8",
        "coleccion.json",
    ] {
        anotar_archivo(nombre);
    }
}

/// Registra las carpetas de música resueltas y si se pueden leer.
///
/// Si una carpeta está desconectada o sin permiso, el escaneo no puede
/// actualizar nada y la app se queda mostrando el índice guardado: exactamente
/// el síntoma de "veo cosas viejas".
pub fn ajustes(ajustes: &crate::ajustes::Ajustes) {
    for musica in ajustes.carpetas() {
        let mut entradas = fs::read_dir(&musica).ok();
        let listable = entradas.is_some();
        let no_vacia = entradas.as_mut().and_then(|entradas| entradas.next()).is_some();

        anotar(&format!(
            "musica {} existe={} listable={} no_vacia={} tema={:?}",
            musica.display(),
            si(musica.is_dir()),
            si(listable),
            si(no_vacia),
            ajustes.tema
        ));
    }
}

/// Deja un pánico en el log antes de que el hook por defecto imprima.
///
/// En release no hay consola: sin esto, un pánico cierra la app sin rastro.
pub fn instalar_panico() {
    let anterior = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        anotar(&format!("PANICO: {info}"));
        if let Some(lugar) = info.location() {
            anotar(&format!(
                "PANICO en {}:{}:{}",
                lugar.file(),
                lugar.line(),
                lugar.column()
            ));
        }
        anterior(info);
    }));
}

/// Añade una línea con hora local al log de diagnóstico.
///
/// Ignora cualquier fallo: el log nunca debe tumbar la aplicación ni recursar.
pub fn anotar(mensaje: &str) {
    let Some(ruta) = ruta_log() else {
        return;
    };
    if fs::metadata(&ruta).is_ok_and(|meta| meta.len() > MAX_BYTES) {
        let _ = fs::remove_file(&ruta);
    }
    if let Ok(mut archivo) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&ruta)
    {
        let _ = writeln!(archivo, "{} {mensaje}", hora_local());
    }
}

/// Candidatas para el log: caché de la app y, si falla, `%TEMP%` y el `.exe`.
fn candidatas_log() -> Vec<PathBuf> {
    let mut rutas = Vec::new();

    if let Some(carpeta) = persistencia::carpeta_cache() {
        rutas.push(carpeta.join(NOMBRE_ARCHIVO));
    }
    rutas.push(std::env::temp_dir().join(NOMBRE_ARCHIVO));
    if let Some(carpeta) = ruta_exe().parent() {
        rutas.push(carpeta.join(NOMBRE_ARCHIVO));
    }

    rutas
}

/// Ruta del log, resolviéndola una sola vez (la usa también el actualizador).
pub fn ruta_log() -> Option<PathBuf> {
    if let Ok(guardado) = RUTA_LOG.lock() {
        if let Some(elegida) = guardado.as_ref() {
            return elegida.clone();
        }
    }

    let elegida = candidatas_log()
        .into_iter()
        .find(|ruta| preparar_log(ruta).is_ok());

    if let Ok(mut guardado) = RUTA_LOG.lock() {
        *guardado = Some(elegida.clone());
    }

    elegida
}

/// Crea la carpeta del log y comprueba que se puede abrir.
fn preparar_log(ruta: &Path) -> std::io::Result<()> {
    if let Some(padre) = ruta.parent() {
        fs::create_dir_all(padre)?;
    }
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ruta)
        .map(|_| ())
}

/// Prueba real de escritura en una carpeta: crear, escribir y borrar.
fn prueba_escritura(carpeta: &Path) -> String {
    let temporal = carpeta.join(".Retroly-diagnostico.tmp");

    let resultado = fs::create_dir_all(carpeta)
        .and_then(|()| fs::write(&temporal, b"diagnostico"))
        .and_then(|()| fs::remove_file(&temporal));

    match resultado {
        Ok(()) => "ok".to_owned(),
        Err(error) => format!("fallo ({error})"),
    }
}

/// Deja constancia de un archivo de datos: tamaño y antigüedad.
fn anotar_archivo(nombre: &str) {
    let mut encontrado = false;

    for carpeta in [persistencia::carpeta_datos(), persistencia::carpeta_cache()]
        .into_iter()
        .flatten()
    {
        let ruta = carpeta.join(nombre);
        let Ok(meta) = fs::metadata(&ruta) else {
            continue;
        };

        encontrado = true;
        let edad = meta
            .modified()
            .map(hace)
            .unwrap_or_else(|_| "sin fecha".to_owned());
        anotar(&format!(
            "{nombre}: {} B en {}, {edad}",
            meta.len(),
            ruta.display()
        ));
    }

    if !encontrado {
        anotar(&format!("{nombre}: falta en datos y caché"));
    }
}

/// Describe la antigüedad de una fecha sin conversiones de zona horaria.
fn hace(hora: SystemTime) -> String {
    let Ok(edad) = SystemTime::now().duration_since(hora) else {
        return "con fecha futura".to_owned();
    };

    let segundos = edad.as_secs();
    if segundos < 60 {
        return "hace menos de 1 min".to_owned();
    }

    let minutos = segundos / 60;
    if minutos < 60 {
        return format!("hace {minutos} min");
    }

    let horas = minutos / 60;
    if horas < 24 {
        return format!("hace {horas} h");
    }

    format!("hace {} d", horas / 24)
}

fn si(valor: bool) -> &'static str {
    if valor { "sí" } else { "no" }
}

fn describir(valor: Option<bool>) -> &'static str {
    match valor {
        Some(true) => "sí",
        Some(false) => "no",
        None => "?",
    }
}

fn usuario() -> String {
    match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
        (Ok(dominio), Ok(nombre)) => format!("{dominio}\\{nombre}"),
        (_, Ok(nombre)) => nombre,
        _ => "?".to_owned(),
    }
}

fn ruta_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

fn ruta_legible(ruta: &Path) -> String {
    if ruta.as_os_str().is_empty() {
        "?".to_owned()
    } else {
        ruta.display().to_string()
    }
}

/// Hora local con formato `AAAA-MM-DD HH:MM:SS`.
#[cfg(windows)]
fn hora_local() -> String {
    let mut tiempo = TiempoSistema::default();
    // SAFETY: `GetLocalTime` escribe una `SYSTEMTIME` válida en el puntero.
    unsafe { GetLocalTime(&mut tiempo) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        tiempo.anio, tiempo.mes, tiempo.dia, tiempo.hora, tiempo.minuto, tiempo.segundo
    )
}

#[cfg(not(windows))]
fn hora_local() -> String {
    use std::time::UNIX_EPOCH;

    let segundos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|edad| edad.as_secs())
        .unwrap_or(0);
    format!("t+{segundos}s")
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
#[allow(dead_code)] // Réplica exacta de SYSTEMTIME: no todos los campos se usan.
struct TiempoSistema {
    anio: u16,
    mes: u16,
    dia_semana: u16,
    dia: u16,
    hora: u16,
    minuto: u16,
    segundo: u16,
    milisegundo: u16,
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLocalTime(tiempo: *mut TiempoSistema);
}

#[cfg(windows)]
fn estado_privilegios() -> Privilegios {
    privilegios::estado()
}

#[cfg(not(windows))]
fn estado_privilegios() -> Privilegios {
    Privilegios {
        elevado: None,
        integridad: None,
        restringido: None,
    }
}

/// Lectura del token del proceso con la API de Windows, sin dependencias nuevas.
#[cfg(windows)]
mod privilegios {
    use std::ffi::c_void;

    use super::Privilegios;

    /// `HANDLE`: se declara como entero para poder usar el pseudo-handle `-1`
    /// de `GetCurrentProcess` sin punteros inválidos.
    type Manejador = isize;

    const TOKEN_QUERY: u32 = 0x0008;
    /// `TOKEN_INFORMATION_CLASS::TokenElevation`.
    const TOKEN_ELEVACION: u32 = 20;
    /// `TOKEN_INFORMATION_CLASS::TokenIntegrityLevel`.
    const TOKEN_INTEGRIDAD: u32 = 25;

    #[repr(C)]
    struct Elevacion {
        elevado: u32,
    }

    #[repr(C)]
    #[allow(dead_code)] // `atributos` forma parte de SID_AND_ATTRIBUTES.
    struct SidYAtributos {
        sid: *mut c_void,
        atributos: u32,
    }

    #[repr(C)]
    struct EtiquetaObligatoria {
        etiqueta: SidYAtributos,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> Manejador;
        fn CloseHandle(objeto: Manejador) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(proceso: Manejador, acceso: u32, token: *mut Manejador) -> i32;
        fn GetTokenInformation(
            token: Manejador,
            clase: u32,
            informacion: *mut c_void,
            longitud: u32,
            devuelto: *mut u32,
        ) -> i32;
        fn IsTokenRestricted(token: Manejador) -> i32;
        fn GetSidSubAuthorityCount(sid: *mut c_void) -> *mut u8;
        fn GetSidSubAuthority(sid: *mut c_void, indice: u32) -> *mut u32;
    }

    /// Lee elevación, integridad y restricción del token actual.
    pub fn estado() -> Privilegios {
        let mut token: Manejador = 0;

        // SAFETY: `GetCurrentProcess` devuelve un pseudo-handle del propio
        // proceso; el token se cierra antes de salir de la función.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            return Privilegios {
                elevado: None,
                integridad: None,
                restringido: None,
            };
        }

        let elevado = consultar(token, TOKEN_ELEVACION).map(|buffer| {
            // SAFETY: el buffer está alineado a `usize` y `GetTokenInformation`
            // escribió al menos una `TOKEN_ELEVATION`.
            unsafe { (buffer.as_ptr() as *const Elevacion).read().elevado != 0 }
        });
        let integridad = consultar(token, TOKEN_INTEGRIDAD)
            .and_then(|buffer| unsafe { describir_integridad(&buffer) });
        let restringido = Some(unsafe { IsTokenRestricted(token) != 0 });

        // SAFETY: se cierra el token que abrió `OpenProcessToken`.
        unsafe { CloseHandle(token) };

        Privilegios {
            elevado,
            integridad,
            restringido,
        }
    }

    /// Pide una clase de información del token en un buffer alineado.
    fn consultar(token: Manejador, clase: u32) -> Option<Vec<usize>> {
        let mut necesario = 0u32;

        // SAFETY: con buffer nulo la llamada solo devuelve el tamaño necesario.
        unsafe {
            GetTokenInformation(
                token,
                clase,
                std::ptr::null_mut(),
                0,
                &mut necesario,
            );
        }
        if necesario == 0 {
            return None;
        }

        let palabras = (necesario as usize).div_ceil(std::mem::size_of::<usize>());
        let mut buffer = vec![0usize; palabras];
        let mut escrito = 0u32;

        // SAFETY: el buffer tiene al menos `necesario` bytes y está alineado.
        let ok = unsafe {
            GetTokenInformation(
                token,
                clase,
                buffer.as_mut_ptr().cast(),
                necesario,
                &mut escrito,
            )
        };
        (ok != 0).then_some(buffer)
    }

    /// Traduce el RID final del SID de integridad.
    ///
    /// # Safety
    ///
    /// `buffer` debe contener una `TOKEN_MANDATORY_LABEL` escrita por
    /// `GetTokenInformation`.
    unsafe fn describir_integridad(buffer: &[usize]) -> Option<&'static str> {
        let etiqueta = unsafe { &*(buffer.as_ptr() as *const EtiquetaObligatoria) };
        let sid = etiqueta.etiqueta.sid;
        if sid.is_null() {
            return None;
        }

        let cantidad = unsafe { *GetSidSubAuthorityCount(sid) };
        if cantidad == 0 {
            return None;
        }

        let sub = unsafe { GetSidSubAuthority(sid, u32::from(cantidad - 1)) };
        if sub.is_null() {
            return None;
        }

        Some(match unsafe { *sub } {
            0x0000 => "no confiable",
            0x1000 => "bajo",
            0x2000 => "medio",
            0x3000 => "alto",
            0x4000 => "sistema",
            _ => "desconocido",
        })
    }
}
