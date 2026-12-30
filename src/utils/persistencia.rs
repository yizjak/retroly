//! Persistencia en la carpeta del usuario.
//!
//! Punto único para localizar la carpeta de datos, escribir de forma atómica y
//! leer la copia vigente.
//!
//! - **Windows**: los archivos viven en `%APPDATA%\Retroly`; si esa carpeta no
//!   se puede escribir (política de empresa, token restringido, antivirus), se
//!   usa `%LOCALAPPDATA%\Retroly` y el fallo queda en `Retroly.log` (ver
//!   [`crate::utils::diagnostico`]), nunca en silencio: en release no hay
//!   consola donde verlo. La caché (índice de la colección y carátulas) es
//!   prescindible y vive aparte, en `%LOCALAPPDATA%\Retroly`.
//! - **Linux**: todo (ajustes, sesión, listas, favoritos, índice, carátulas,
//!   letras y log) vive en **una sola carpeta** accesible para el usuario,
//!   `$XDG_DATA_HOME/Retroly` (`~/.local/share/Retroly` por defecto). Se puede
//!   cambiar con `RETROLY_DATOS` o usando una carpeta `datos/` junto al
//!   ejecutable (modo portable). Las instalaciones anteriores con las carpetas
//!   XDG separadas se migran una sola vez al arrancar.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::SystemTime;

use crate::utils::diagnostico;

use anyhow::{Context, Result, anyhow};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Nombre de la carpeta de datos. Con mayúscula inicial para que la app figure
/// como `Retroly` en el Explorador.
const NOMBRE_CARPETA: &str = "Retroly";

/// Carpeta única de Retroly en Linux: datos y caché juntos.
///
/// Prioridad:
/// 1. `RETROLY_DATOS`, para que el usuario o el lanzador elijan la ubicación.
/// 2. `datos/` junto al ejecutable (instalación portable).
/// 3. `$XDG_DATA_HOME/Retroly` (`~/.local/share/Retroly`).
///
/// Que exista como única carpeta evita repartir los archivos entre `~/.config`
/// y `~/.cache`, que es lo que hacen las rutas XDG por separado.
#[cfg(target_os = "linux")]
pub fn carpeta_unica() -> Option<PathBuf> {
    if let Some(ruta) = std::env::var_os("RETROLY_DATOS") {
        let ruta = PathBuf::from(ruta);
        if !ruta.as_os_str().is_empty() {
            return Some(ruta);
        }
    }

    if let Ok(ejecutable) = std::env::current_exe() {
        if let Some(carpeta) = ejecutable.parent() {
            let portable = carpeta.join("datos");
            if portable.is_dir() {
                return Some(portable);
            }
        }
    }

    dirs::data_dir().map(|base| base.join(NOMBRE_CARPETA))
}

/// Evita repetir el mismo aviso en cada guardado (el volumen guarda varias
/// veces por segundo mientras se arrastra).
static AVISO_RESPALDO: AtomicBool = AtomicBool::new(false);
static AVISO_FALLO: AtomicBool = AtomicBool::new(false);

/// Carpetas de datos candidatas, de la preferida a la de respaldo.
#[cfg(not(target_os = "linux"))]
fn candidatas() -> std::vec::IntoIter<PathBuf> {
    #[cfg(test)]
    if let Some(base) = carpeta_de_prueba("datos") {
        return vec![base].into_iter();
    }

    [dirs::config_dir(), dirs::data_local_dir()]
        .into_iter()
        .flatten()
        .map(|base| base.join(NOMBRE_CARPETA))
        .collect::<Vec<_>>()
        .into_iter()
}

/// En Linux la carpeta única es la única candidata: no hay respaldo aparte.
#[cfg(target_os = "linux")]
fn candidatas() -> std::vec::IntoIter<PathBuf> {
    #[cfg(test)]
    if let Some(base) = carpeta_de_prueba("datos") {
        return vec![base].into_iter();
    }

    carpeta_unica().into_iter().collect::<Vec<_>>().into_iter()
}

/// Carpeta de datos y caché de las pruebas.
#[cfg(test)]
static CARPETAS_PRUEBA: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

#[cfg(test)]
fn carpeta_de_prueba(nombre: &str) -> Option<PathBuf> {
    let actual = CARPETAS_PRUEBA.lock().ok()?;
    actual.as_ref().map(|base| base.join(nombre))
}

/// Redirige datos y caché a una carpeta temporal durante las pruebas.
#[cfg(test)]
pub(crate) fn fijar_carpetas_prueba(base: Option<PathBuf>) {
    if let Ok(mut actual) = CARPETAS_PRUEBA.lock() {
        *actual = base;
    }
}

/// Carpeta de datos preferida: resuelve las rutas relativas de una playlist.
pub fn carpeta_datos() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(ruta) = carpeta_de_prueba("datos") {
        return Some(ruta);
    }

    #[cfg(target_os = "linux")]
    {
        carpeta_unica()
    }

    #[cfg(not(target_os = "linux"))]
    {
        dirs::config_dir().map(|base| base.join(NOMBRE_CARPETA))
    }
}

/// Carpeta de caché: índice de la colección y carátulas redimensionadas.
///
/// En Linux es la misma carpeta única que los datos.
pub fn carpeta_cache() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(ruta) = carpeta_de_prueba("cache") {
        return Some(ruta);
    }

    #[cfg(target_os = "linux")]
    {
        carpeta_unica()
    }

    #[cfg(not(target_os = "linux"))]
    {
        dirs::cache_dir().map(|base| base.join(NOMBRE_CARPETA))
    }
}

/// Carpeta de las carátulas redimensionadas (thumbnail y versión grande).
pub fn carpeta_caratulas() -> Option<PathBuf> {
    carpeta_cache().map(|base| base.join("caratulas"))
}

/// Entradas regenerables de una colección: índice, carátulas y metadatos.
///
/// `metadatos` e `index` no son nombres que use esta versión, pero pudieron
/// quedar de instalaciones anteriores; se tratan igual que el índice y las
/// carátulas porque también se regeneran al escanear.
const CACHE_COLECCION: [&str; 4] = ["coleccion.json", "caratulas", "metadatos", "index"];

/// Marca que pide un reseteo total para el próximo arranque.
///
/// Vive fuera de las carpetas que se borran para poder consumirla antes de
/// eliminarlas.
const NOMBRE_MARCA_RESETEO: &str = "Retroly.reset";

fn ruta_marca_reseteo() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let base = carpeta_unica()?;
        let padre = base.parent()?;

        // Una ruta relativa (p. ej. `RETROLY_DATOS=datos`) no tiene padre útil:
        // la marca va a la carpeta temporal del sistema.
        if padre.as_os_str().is_empty() {
            return Some(std::env::temp_dir().join(NOMBRE_MARCA_RESETEO));
        }

        // Al lado de la carpeta única para que sobreviva al borrado.
        Some(padre.join(NOMBRE_MARCA_RESETEO))
    }

    #[cfg(not(target_os = "linux"))]
    {
        dirs::data_local_dir().map(|base| base.join(NOMBRE_MARCA_RESETEO))
    }
}

/// Pide un reseteo total: el siguiente arranque borra datos y caché.
///
/// El borrado no se hace ahora porque Windows no elimina archivos en uso
/// (carátulas, índice) y este proceso sigue vivo. `cx.restart()` espera a que
/// el proceso termine antes de abrir el nuevo, que borra antes de leer nada.
pub fn pedir_reseteo() -> Result<()> {
    let ruta = ruta_marca_reseteo().context("no hay carpeta local disponible")?;

    // Con `RETROLY_DATOS` o una carpeta portable el padre puede no existir
    // todavía; sin él la marca no se escribiría y el reset sería inmediato.
    if let Some(padre) = ruta.parent() {
        let _ = std::fs::create_dir_all(padre);
    }

    if let Err(error) = std::fs::write(&ruta, b"reset") {
        // Sin marca no habría borrado diferido: se intenta en el acto.
        borrar_datos();
        return Err(error).context("no se pudo preparar el reseteo");
    }

    Ok(())
}

/// Borra datos y caché si el arranque anterior pidió un reseteo.
///
/// Se llama al inicio de `main`, antes de leer ajustes, sesión o índice.
/// Devuelve `true` si se aplicó un reset; en ese caso no hay que migrar datos
/// heredados, ni siquiera si alguna carpeta antigua no se pudo borrar.
pub fn aplicar_reseteo() -> bool {
    let Some(marca) = ruta_marca_reseteo() else {
        return false;
    };
    if !marca.is_file() {
        return false;
    }

    borrar_datos();
    // Elimina también las claves de asociación de archivos que dejó la app.
    crate::utils::asociaciones::quitar();
    // La marca se consume solo después de borrar: si el borrado se interrumpe,
    // se reintenta en el siguiente arranque en lugar de quedar a medias.
    let _ = std::fs::remove_file(&marca);
    true
}

/// Borra las carpetas de datos y caché de la app.
///
/// En Linux elimina la carpeta única y, por si quedaron de una versión anterior,
/// las carpetas XDG separadas. Solo se toca la grafía `Retroly`: la minúscula
/// no es de Retroly y no se debe borrar.
pub fn borrar_datos() {
    #[cfg(target_os = "linux")]
    {
        if let Some(base) = carpeta_unica() {
            let _ = std::fs::remove_dir_all(base);
        }

        for base in [dirs::config_dir(), dirs::cache_dir()].into_iter().flatten() {
            let _ = std::fs::remove_dir_all(base.join(NOMBRE_CARPETA));
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        for base in [dirs::config_dir(), dirs::data_local_dir(), dirs::cache_dir()]
            .into_iter()
            .flatten()
        {
            for nombre in [NOMBRE_CARPETA, "retroly"] {
                let _ = std::fs::remove_dir_all(base.join(nombre));
            }
        }
    }
}

/// Borra el contenido de la carpeta de caché (índice, carátulas y letras).
///
/// No toca los datos del usuario. Los archivos que Windows mantiene abiertos
/// (por ejemplo, el propio `Retroly.log`) se saltan y quedan anotados: el resto
/// de la caché sí se elimina.
pub fn limpiar_cache() {
    #[cfg(target_os = "linux")]
    {
        limpiar_cache_linux();
    }

    #[cfg(not(target_os = "linux"))]
    {
        limpiar_cache_windows();
    }
}

/// Descarta el índice, las carátulas y los metadatos de una colección anterior
/// al abrir la bienvenida.
///
/// La bienvenida aparece cuando no queda ninguna carpeta válida: esos datos ya
/// no representan nada y `Aplicar` los regenera al escanear la carpeta elegida.
/// No toca `config.json`, listas, favoritos, pines de letras ni la caché de
/// letras; la sesión de reproducción la vacía `App::detener`.
pub fn descartar_datos_coleccion_anterior() {
    #[cfg(target_os = "linux")]
    {
        if let Some(base) = carpeta_unica() {
            descartar_coleccion_en(&base);
        }

        // Restos de instalaciones anteriores con las carpetas XDG separadas.
        for legado in [dirs::config_dir(), dirs::cache_dir()].into_iter().flatten() {
            descartar_coleccion_en(&legado.join(NOMBRE_CARPETA));
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        // La caché vive en `data_local_dir`, pero el índice o los metadatos de
        // una versión anterior pudieron quedar en la carpeta de datos.
        for base in [
            dirs::config_dir(),
            dirs::data_local_dir(),
            dirs::cache_dir(),
        ]
        .into_iter()
        .flatten()
        {
            for nombre in [NOMBRE_CARPETA, "retroly"] {
                descartar_coleccion_en(&base.join(nombre));
            }
        }
    }
}

/// Borra índice, carátulas y metadatos dentro de `base`, además de los `.tmp`
/// huérfanos de una escritura interrumpida.
fn descartar_coleccion_en(base: &std::path::Path) {
    for nombre in CACHE_COLECCION {
        borrar_elemento(&base.join(nombre));
    }
    borrar_temporales(base);
}

#[cfg(not(target_os = "linux"))]
fn limpiar_cache_windows() {
    let Some(base) = dirs::cache_dir() else {
        return;
    };

    // La caché puede compartir carpeta con los datos (respaldo en
    // `%LOCALAPPDATA%`): solo se borra lo regenerable.
    for nombre in [NOMBRE_CARPETA, "retroly"] {
        limpiar_cache_en(&base.join(nombre));
    }
}

/// En la carpeta única solo se borran los elementos prescindibles: el índice,
/// las carátulas, la caché de letras y cualquier `.tmp` de una escritura
/// interrumpida. Ajustes, sesión, listas, favoritos, pines y el log se quedan.
#[cfg(target_os = "linux")]
fn limpiar_cache_linux() {
    if let Some(base) = carpeta_unica() {
        limpiar_cache_en(&base);
    }

    // Instalaciones anteriores guardaban la caché en `~/.cache/Retroly`.
    if let Some(legado) = dirs::cache_dir() {
        let _ = std::fs::remove_dir_all(legado.join(NOMBRE_CARPETA));
    }
}

/// Borra los elementos prescindibles de `base`: índice, carátulas, caché de
/// letras y `.tmp` huérfanos. Conserva ajustes, sesión, listas, favoritos,
/// pines de letras y el log.
fn limpiar_cache_en(base: &std::path::Path) {
    for nombre in CACHE_COLECCION {
        borrar_elemento(&base.join(nombre));
    }
    borrar_elemento(&base.join("letras"));
    borrar_temporales(base);
}

/// Borra los `.tmp` que dejó una escritura atómica interrumpida.
fn borrar_temporales(base: &std::path::Path) {
    let Ok(entradas) = std::fs::read_dir(base) else {
        return;
    };

    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if ruta.extension().is_some_and(|extension| extension == "tmp") {
            borrar_elemento(&ruta);
        }
    }
}

fn borrar_elemento(ruta: &std::path::Path) {
    let resultado = if ruta.is_dir() {
        std::fs::remove_dir_all(ruta)
    } else {
        std::fs::remove_file(ruta)
    };

    if let Err(error) = resultado {
        if error.kind() != std::io::ErrorKind::NotFound {
            diagnostico::anotar(&format!(
                "cache: no se pudo borrar {}: {error}",
                ruta.display()
            ));
        }
    }
}

/// Migra los datos de versiones anteriores de Linux a la carpeta única.
///
/// Las versiones previas guardaban los datos en `~/.config/Retroly` y la caché
/// en `~/.cache/Retroly`. Se llama al arrancar, solo si `aplicar_reseteo` no
/// borró nada, y antes de leer los ajustes; si la carpeta única ya tiene
/// contenido tampoco se toca.
#[cfg(target_os = "linux")]
pub fn migrar_datos_anteriores() {
    let Some(destino) = carpeta_unica() else {
        return;
    };

    let ya_tiene_contenido = std::fs::read_dir(&destino)
        .map(|mut entradas| entradas.next().is_some())
        .unwrap_or(false);
    if ya_tiene_contenido {
        return;
    }

    let origenes: Vec<PathBuf> = [dirs::config_dir(), dirs::cache_dir()]
        .into_iter()
        .flatten()
        .map(|base| base.join(NOMBRE_CARPETA))
        .filter(|carpeta| carpeta.is_dir())
        .collect();
    if origenes.is_empty() {
        return;
    }

    if std::fs::create_dir_all(&destino).is_err() {
        return;
    }

    for origen in origenes {
        let Ok(entradas) = std::fs::read_dir(&origen) else {
            continue;
        };

        for entrada in entradas.flatten() {
            let objetivo = destino.join(entrada.file_name());
            if objetivo.exists() {
                continue;
            }

            mover_o_copiar(&entrada.path(), &objetivo);
        }

        // Si quedó vacía, se retira la carpeta heredada.
        let _ = std::fs::remove_dir(&origen);
    }
}

/// En otros sistemas no hay carpetas heredadas que migrar.
#[cfg(not(target_os = "linux"))]
pub fn migrar_datos_anteriores() {}

/// Mueve una entrada; si el renombrado cruza sistemas de archivos, copia y
/// elimina el original.
#[cfg(target_os = "linux")]
fn mover_o_copiar(origen: &std::path::Path, destino: &std::path::Path) {
    if std::fs::rename(origen, destino).is_ok() {
        return;
    }

    if origen.is_dir() {
        if copiar_carpeta(origen, destino).is_ok() {
            let _ = std::fs::remove_dir_all(origen);
        }
    } else if std::fs::copy(origen, destino).is_ok() {
        let _ = std::fs::remove_file(origen);
    }
}

#[cfg(target_os = "linux")]
fn copiar_carpeta(origen: &std::path::Path, destino: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destino)?;

    for entrada in std::fs::read_dir(origen)?.flatten() {
        let ruta = entrada.path();
        let objetivo = destino.join(entrada.file_name());
        if ruta.is_dir() {
            copiar_carpeta(&ruta, &objetivo)?;
        } else {
            std::fs::copy(&ruta, &objetivo)?;
        }
    }

    Ok(())
}

/// Escribe `contenido` de forma atómica (`.tmp` + renombrado).
///
/// Prueba la carpeta principal y, si falla, la de respaldo. Al escribir en la
/// principal elimina las copias de respaldo antiguas: así nunca quedan dos
/// versiones del mismo archivo compitiendo por ser la más reciente.
pub fn escribir(nombre: &str, contenido: &[u8]) -> Result<()> {
    let candidatas: Vec<PathBuf> = candidatas().collect();
    let Some(principal) = candidatas.first() else {
        return Err(anyhow!("no hay carpeta de configuración disponible"));
    };

    let mut ultimo_error = None;
    for (indice, carpeta) in candidatas.iter().enumerate() {
        match escribir_en(carpeta, nombre, contenido) {
            Ok(()) => {
                anotar_escritura(nombre, true, &format!("en {}", carpeta.display()));
                if indice > 0 && !AVISO_RESPALDO.swap(true, Ordering::Relaxed) {
                    registrar_aviso(&format!(
                        "no se pudo escribir en {}; se guarda en {}",
                        principal.display(),
                        carpeta.display()
                    ));
                }

                for otra in candidatas.iter().skip(indice + 1) {
                    let _ = std::fs::remove_file(otra.join(nombre));
                }
                return Ok(());
            }
            Err(error) => ultimo_error = Some(error),
        }
    }

    let error = ultimo_error.unwrap_or_else(|| anyhow!("no se pudo escribir {nombre}"));
    anotar_escritura(nombre, false, &format!("{error:#}"));
    if !AVISO_FALLO.swap(true, Ordering::Relaxed) {
        registrar_aviso(&format!("no se pudo guardar {nombre}: {error:#}"));
    }
    Err(error)
}

/// Serializa `valor` como JSON compacto y lo escribe.
pub fn escribir_json<T: Serialize>(nombre: &str, valor: &T) -> Result<()> {
    let contenido =
        serde_json::to_vec(valor).with_context(|| format!("no se pudo serializar {nombre}"))?;
    escribir(nombre, &contenido)
}

/// Escribe un archivo de texto (playlist) de forma atómica.
pub fn escribir_texto(nombre: &str, texto: &str) -> Result<()> {
    escribir(nombre, texto.as_bytes())
}

/// Lee y deserializa la copia válida más reciente del archivo.
///
/// Manda la fecha de modificación, no el orden de las rutas: si se guardó en la
/// carpeta de respaldo después de la última vez que la principal funcionó, esa
/// es la versión real. Una copia corrupta no invalida la siguiente candidata.
pub fn leer_json<T: DeserializeOwned>(nombre: &str) -> Option<T> {
    leer_json_en(nombre, &existentes(nombre))
}

/// Lee la copia válida más reciente de `nombre` y, si fallan todas, prueba
/// `<nombre>.bak`. `Ok(None)` si no existe ninguna copia; `Err` si existe algo
/// pero no se pudo leer, para no confundirlo con un primer arranque.
pub fn leer_json_validado<T: DeserializeOwned>(nombre: &str) -> Result<Option<T>> {
    let rutas = existentes(nombre);
    if let Some(valor) = leer_json_en(nombre, &rutas) {
        return Ok(Some(valor));
    }

    let nombre_respaldo = format!("{nombre}.bak");
    let respaldos = existentes(&nombre_respaldo);
    if let Some(valor) = leer_json_en(&nombre_respaldo, &respaldos) {
        registrar_aviso(&format!("{nombre} recuperado de {nombre_respaldo}"));
        return Ok(Some(valor));
    }

    if rutas.is_empty() && respaldos.is_empty() {
        Ok(None)
    } else {
        Err(anyhow!("{nombre} existe pero no se pudo leer"))
    }
}

/// Aparta las copias ilegibles de `nombre` (y su `.bak`) como `.bad` para
/// conservarlas antes de escribir ajustes nuevos.
pub fn apartar_corrupto(nombre: &str) {
    let respaldo = format!("{nombre}.bak");
    for copia in [nombre.to_owned(), respaldo] {
        for ruta in existentes(&copia) {
            let destino = ruta.with_file_name(format!("{copia}.bad"));
            let _ = std::fs::remove_file(&destino);
            match std::fs::rename(&ruta, &destino) {
                Ok(()) => registrar_aviso(&format!(
                    "{} apartado como {}",
                    ruta.display(),
                    destino.display()
                )),
                Err(error) => registrar_aviso(&format!(
                    "no se pudo apartar {}: {error}",
                    ruta.display()
                )),
            }
        }
    }
}

/// Lee y deserializa la primera copia válida de `rutas` (de la más reciente a
/// la más antigua). Una copia corrupta no invalida la siguiente.
fn leer_json_en<T: DeserializeOwned>(nombre: &str, rutas: &[PathBuf]) -> Option<T> {
    for ruta in rutas {
        match std::fs::read(ruta) {
            Ok(contenido) => match serde_json::from_slice(&contenido) {
                Ok(valor) => return Some(valor),
                Err(error) => {
                    registrar_aviso(&format!("{nombre} inválido en {}: {error}", ruta.display()))
                }
            },
            Err(error) => registrar_aviso(&format!("no se pudo leer {}: {error}", ruta.display())),
        }
    }
    None
}

/// Lee la copia válida más reciente de un archivo de texto.
pub fn leer_texto(nombre: &str) -> Option<String> {
    for ruta in existentes(nombre) {
        match std::fs::read(&ruta) {
            Ok(contenido) => match String::from_utf8(contenido) {
                Ok(texto) => return Some(texto),
                Err(error) => {
                    registrar_aviso(&format!("{} no es UTF-8 válido: {error}", ruta.display()))
                }
            },
            Err(error) => registrar_aviso(&format!("no se pudo leer {}: {error}", ruta.display())),
        }
    }
    None
}

/// Copias existentes, de la más reciente a la más antigua.
fn existentes(nombre: &str) -> Vec<PathBuf> {
    existentes_en(candidatas(), nombre)
}

/// Copias existentes dentro de las carpetas dadas, de la más reciente a la más
/// antigua.
fn existentes_en(carpetas: impl Iterator<Item = PathBuf>, nombre: &str) -> Vec<PathBuf> {
    let mut rutas: Vec<(SystemTime, PathBuf)> = carpetas
        .map(|carpeta| carpeta.join(nombre))
        .filter_map(|ruta| {
            let modificado = std::fs::metadata(&ruta).ok()?.modified().ok()?;
            Some((modificado, ruta))
        })
        .collect();
    rutas.sort_by(|a, b| b.0.cmp(&a.0));
    rutas.into_iter().map(|(_, ruta)| ruta).collect()
}

/// Escritura atómica dentro de una carpeta concreta.
pub(crate) fn escribir_en(
    carpeta: &std::path::Path,
    nombre: &str,
    contenido: &[u8],
) -> Result<()> {
    std::fs::create_dir_all(carpeta)
        .with_context(|| format!("no se pudo crear la carpeta {}", carpeta.display()))?;

    static SECUENCIA_TEMPORAL: AtomicU64 = AtomicU64::new(0);

    let ruta = carpeta.join(nombre);
    let temporal = carpeta.join(format!(
        "{nombre}.{}.{}.tmp",
        std::process::id(),
        SECUENCIA_TEMPORAL.fetch_add(1, Ordering::Relaxed)
    ));

    if let Err(error) = std::fs::write(&temporal, contenido) {
        let _ = std::fs::remove_file(&temporal);
        return Err(error).with_context(|| format!("no se pudo escribir {}", temporal.display()));
    }

    if ruta.is_file() {
        let _ = std::fs::copy(&ruta, carpeta.join(format!("{nombre}.bak")));
    }

    if let Err(error) = std::fs::rename(&temporal, &ruta) {
        let _ = std::fs::remove_file(&temporal);
        return Err(error).with_context(|| {
            format!(
                "no se pudo renombrar {} a {}",
                temporal.display(),
                ruta.display()
            )
        });
    }

    Ok(())
}

/// Deja el aviso en el log de diagnóstico compartido.
fn registrar_aviso(mensaje: &str) {
    #[cfg(not(test))]
    diagnostico::anotar(mensaje);

    #[cfg(test)]
    let _ = mensaje;
}

/// Registra el resultado de una escritura cuando cambia respecto a la anterior.
///
/// Arrastrar el volumen o redimensionar la ventana guarda decenas de veces por
/// segundo: con la primera escritura de cada archivo y los cambios de estado
/// basta para saber si el guardado funciona.
fn anotar_escritura(nombre: &str, ok: bool, detalle: &str) {
    static ESTADOS: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());

    let Ok(mut estados) = ESTADOS.lock() else {
        return;
    };

    match estados.iter().position(|(archivo, _)| archivo == nombre) {
        Some(indice) if estados[indice].1 == ok => return,
        Some(indice) => estados[indice].1 = ok,
        None => estados.push((nombre.to_owned(), ok)),
    }
    drop(estados);

    diagnostico::anotar(&format!(
        "escritura {}: {nombre} {detalle}",
        if ok { "ok" } else { "FALLO" }
    ));
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::Duration;

    fn carpeta_temporal(nombre: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "retroly-persistencia-{}-{nombre}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    fn fijar_fecha(ruta: &std::path::Path, hace_segundos: u64) {
        use std::fs::FileTimes;

        let cuando = SystemTime::now() - Duration::from_secs(hace_segundos);
        std::fs::File::options()
            .write(true)
            .open(ruta)
            .unwrap()
            .set_times(FileTimes::new().set_modified(cuando))
            .unwrap();
    }

    #[test]
    fn prefiere_la_copia_valida_mas_reciente() {
        let principal = carpeta_temporal("principal");
        let respaldo = carpeta_temporal("respaldo");
        let archivo_principal = principal.join("config.json");
        let archivo_respaldo = respaldo.join("config.json");

        // La principal es más nueva pero está corrupta: debe ganar la de respaldo.
        std::fs::write(&archivo_principal, b"{ roto").unwrap();
        std::fs::write(&archivo_respaldo, br#"{"valor":"respaldo"}"#).unwrap();
        fijar_fecha(&archivo_principal, 10);
        fijar_fecha(&archivo_respaldo, 1_000);

        let rutas = existentes_en(
            vec![principal.clone(), respaldo.clone()].into_iter(),
            "config.json",
        );
        let valor: Option<serde_json::Value> = leer_json_en("config.json", &rutas);

        assert_eq!(valor.unwrap()["valor"], "respaldo");

        let _ = std::fs::remove_dir_all(&principal);
        let _ = std::fs::remove_dir_all(&respaldo);
    }

    #[test]
    fn usa_la_copia_mas_reciente_cuando_todas_son_validas() {
        let vieja = carpeta_temporal("vieja");
        let nueva = carpeta_temporal("nueva");
        let archivo_viejo = vieja.join("listas.json");
        let archivo_nuevo = nueva.join("listas.json");

        std::fs::write(&archivo_viejo, br#"{"valor":"vieja"}"#).unwrap();
        std::fs::write(&archivo_nuevo, br#"{"valor":"nueva"}"#).unwrap();
        fijar_fecha(&archivo_viejo, 1_000);
        fijar_fecha(&archivo_nuevo, 10);

        let rutas = existentes_en(
            vec![vieja.clone(), nueva.clone()].into_iter(),
            "listas.json",
        );
        let valor: Option<serde_json::Value> = leer_json_en("listas.json", &rutas);

        assert_eq!(valor.unwrap()["valor"], "nueva");

        let _ = std::fs::remove_dir_all(&vieja);
        let _ = std::fs::remove_dir_all(&nueva);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod pruebas_linux {
    use super::*;

    fn carpeta_temporal(nombre: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "retroly-{nombre}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn limpiar_cache_borra_lo_prescindible_y_conserva_los_datos() {
        let base = carpeta_temporal("limpiar-cache");

        for nombre in [
            "config.json",
            "sesion.json",
            "listas.json",
            "favoritos.m3u8",
            "letras.json",
        ] {
            std::fs::write(base.join(nombre), b"dato").unwrap();
        }
        std::fs::write(base.join("coleccion.json"), b"indice").unwrap();
        std::fs::write(base.join("resto.tmp"), b"temporal").unwrap();
        for carpeta in ["caratulas", "letras"] {
            let ruta = base.join(carpeta);
            std::fs::create_dir_all(&ruta).unwrap();
            std::fs::write(ruta.join("entrada.json"), b"cache").unwrap();
        }

        limpiar_cache_en(&base);

        for nombre in [
            "config.json",
            "sesion.json",
            "listas.json",
            "favoritos.m3u8",
            "letras.json",
        ] {
            assert!(
                base.join(nombre).is_file(),
                "{nombre} debe conservarse al limpiar la caché"
            );
        }
        assert!(!base.join("coleccion.json").exists());
        assert!(!base.join("resto.tmp").exists());
        assert!(!base.join("caratulas").exists());
        assert!(!base.join("letras").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn descartar_coleccion_anterior_borra_solo_lo_regenerable() {
        let base = carpeta_temporal("descartar-coleccion");

        for nombre in [
            "config.json",
            "sesion.json",
            "listas.json",
            "favoritos.m3u8",
            "letras.json",
        ] {
            std::fs::write(base.join(nombre), b"dato").unwrap();
        }
        std::fs::write(base.join("coleccion.json"), b"indice").unwrap();
        std::fs::write(base.join("resto.tmp"), b"temporal").unwrap();
        for carpeta in ["caratulas", "metadatos", "index", "letras"] {
            let ruta = base.join(carpeta);
            std::fs::create_dir_all(&ruta).unwrap();
            std::fs::write(ruta.join("entrada.json"), b"cache").unwrap();
        }

        descartar_coleccion_en(&base);

        for nombre in [
            "config.json",
            "sesion.json",
            "listas.json",
            "favoritos.m3u8",
            "letras.json",
        ] {
            assert!(
                base.join(nombre).is_file(),
                "{nombre} debe conservarse al abrir la bienvenida"
            );
        }
        for carpeta in ["caratulas", "metadatos", "index"] {
            assert!(
                !base.join(carpeta).exists(),
                "{carpeta} debe borrarse al abrir la bienvenida"
            );
        }
        assert!(!base.join("coleccion.json").exists());
        assert!(!base.join("resto.tmp").exists());
        assert!(
            base.join("letras").is_dir(),
            "la caché de letras no se toca en la bienvenida"
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
