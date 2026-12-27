//! Actualizaciones desde GitHub Releases, sin UI.
//!
//! - [`comprobar`] consulta `releases/latest` y devuelve la release solo si es
//!   más nueva que `CARGO_PKG_VERSION`.
//! - [`descargar`] baja el asset del SO (`retroly_<versión>.exe`, o
//!   `retroly.msi` si falta, / `retroly.appimage`), verifica su SHA-256 contra
//!   `SHA256SUMS.txt` y lo deja en la caché junto a un `lista.json` para
//!   restaurar el estado «lista» tras reiniciar.
//! - [`leer_pendiente`] / [`guardar_pendiente`] / [`borrar_pendiente`] y
//!   [`toca_comprobar`] / [`marcar_chequeo`] persisten la marca del modal
//!   «Actualizado» y la última comprobación automática en `actualizacion.json`.

pub mod cliente;
pub mod descarga;
pub mod modelo;
pub mod notas;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use modelo::{Release, Version};

/// Intervalo mínimo entre comprobaciones automáticas.
pub const INTERVALO_COMPROBACION: u64 = 12 * 60 * 60;

/// Archivo de estado en la carpeta de datos.
const ARCHIVO_ESTADO: &str = "actualizacion.json";
/// Metadatos de la actualización descargada dentro de la caché.
const ARCHIVO_LISTO: &str = "lista.json";
/// Carpeta de descargas dentro de la caché.
const CARPETA_DESCARGAS: &str = "actualizaciones";

#[derive(Debug, Error)]
pub enum ErrorActualizacion {
    #[error("error de red: {0}")]
    Red(String),
    #[error("respuesta no válida: {0}")]
    Formato(String),
    #[error("el release no tiene asset para este sistema")]
    SinAsset,
    #[error("falta el SHA-256 del asset")]
    SinHash,
    #[error("el SHA-256 no coincide")]
    HashNoCoincide,
    #[error("error de archivo: {0}")]
    Io(#[from] std::io::Error),
}

/// Actualización ya descargada y verificada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListaActualizacion {
    pub version: String,
    pub notas: String,
    pub archivo: PathBuf,
    /// SHA-256 verificado del archivo (hex en minúsculas).
    #[serde(default)]
    pub sha256: String,
}

/// Marca del modal «Actualizado» que se muestra al reiniciar tras instalar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendienteActualizacion {
    pub version: String,
    pub notas: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct EstadoPersistido {
    #[serde(default)]
    ultimo_chequeo: Option<u64>,
    #[serde(default)]
    pendiente: Option<PendienteActualizacion>,
}

fn ahora_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn leer_estado() -> EstadoPersistido {
    crate::utils::persistencia::leer_json(ARCHIVO_ESTADO).unwrap_or_default()
}

fn guardar_estado(estado: &EstadoPersistido) {
    if let Err(error) =
        crate::utils::persistencia::escribir_json(ARCHIVO_ESTADO, estado)
    {
        crate::utils::diagnostico::anotar(&format!("actualizacion: {error:#}"));
    }
}

/// ¿Toca comprobar según el último intento guardado? (12 h; un fallo también
/// cuenta porque la marca se guarda al iniciar la comprobación).
pub fn toca_comprobar(ultimo_chequeo: Option<u64>, ahora: u64) -> bool {
    match ultimo_chequeo {
        None => true,
        Some(ultimo) => ahora.saturating_sub(ultimo) >= INTERVALO_COMPROBACION,
    }
}

/// Último intento de comprobación guardado (segundos UNIX).
pub fn ultimo_chequeo() -> Option<u64> {
    leer_estado().ultimo_chequeo
}

/// ¿Toca comprobar ahora según la marca guardada?
pub fn toca_comprobar_ahora() -> bool {
    toca_comprobar(ultimo_chequeo(), ahora_secs())
}

/// Guarda que se ha intentado comprobar ahora.
pub fn marcar_chequeo() -> Option<u64> {
    let ahora = ahora_secs();
    let mut estado = leer_estado();
    estado.ultimo_chequeo = Some(ahora);
    guardar_estado(&estado);
    Some(ahora)
}

/// Marca pendiente del modal «Actualizado» (se guarda antes de instalar).
pub fn pendiente() -> Option<PendienteActualizacion> {
    leer_estado().pendiente
}

pub fn guardar_pendiente(version: &str, notas: &str) {
    let mut estado = leer_estado();
    estado.pendiente = Some(PendienteActualizacion {
        version: version.to_string(),
        notas: notas.to_string(),
    });
    guardar_estado(&estado);
}

pub fn borrar_pendiente() {
    let mut estado = leer_estado();
    if estado.pendiente.take().is_some() {
        guardar_estado(&estado);
    }
}

/// Consulta la última release y la devuelve solo si supera la versión actual
/// y trae asset para este sistema.
pub fn comprobar() -> Result<Option<Release>, ErrorActualizacion> {
    let release = cliente::ultima_release()?;
    if release.version > Version::actual() && release.asset_actual().is_some() {
        Ok(Some(release))
    } else {
        Ok(None)
    }
}

/// Carpeta de descargas de la caché (`cache/actualizaciones`).
pub fn carpeta_descargas() -> Option<PathBuf> {
    crate::utils::persistencia::carpeta_cache().map(|cache| cache.join(CARPETA_DESCARGAS))
}

fn ruta_lista() -> Option<PathBuf> {
    carpeta_descargas().map(|carpeta| carpeta.join(ARCHIVO_LISTO))
}

/// Descarga y verifica el asset del SO; guarda el estado «lista» con su hash.
pub fn descargar(release: &Release) -> Result<ListaActualizacion, ErrorActualizacion> {
    let carpeta = carpeta_descargas()
        .ok_or_else(|| ErrorActualizacion::Formato("no hay carpeta de caché".into()))?;
    let asset = release.asset_actual().ok_or(ErrorActualizacion::SinAsset)?;
    let destino = carpeta.join(&asset.nombre);
    let sha256 = descarga::descargar_y_verificar(release, &destino)?;

    // Solo queda el asset vigente; se retiran instaladores de versiones viejas.
    limpiar_descargas_anteriores(&carpeta, &asset.nombre);

    let lista = ListaActualizacion {
        version: release.version.to_string(),
        notas: release.notas.clone(),
        archivo: destino,
        sha256,
    };
    match serde_json::to_vec(&lista) {
        Ok(contenido) => {
            if let Err(error) =
                crate::utils::persistencia::escribir_en(&carpeta, ARCHIVO_LISTO, &contenido)
            {
                crate::utils::diagnostico::anotar(&format!("actualizacion: {error:#}"));
            }
        }
        Err(error) => {
            crate::utils::diagnostico::anotar(&format!("actualizacion: {error}"));
        }
    }
    Ok(lista)
}

fn limpiar_descargas_anteriores(carpeta: &Path, conservar: &str) {
    let Ok(entradas) = fs::read_dir(carpeta) else {
        return;
    };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if !ruta.is_file() {
            continue;
        }
        let nombre = entrada.file_name();
        let nombre = nombre.to_string_lossy();
        if nombre == conservar || nombre == ARCHIVO_LISTO || nombre == "lista.json.bak" {
            continue;
        }
        let _ = fs::remove_file(&ruta);
    }
}

/// Actualización descargada y verificada de una versión más nueva que la
/// actual, si sigue en disco y conserva su SHA-256. Se restaura al arrancar
/// sin volver a la red.
pub fn cargar_lista() -> Option<ListaActualizacion> {
    let ruta = ruta_lista()?;
    let contenido = fs::read(&ruta).ok()?;
    let lista: ListaActualizacion = match serde_json::from_slice(&contenido) {
        Ok(lista) => lista,
        Err(error) => {
            crate::utils::diagnostico::anotar(&format!(
                "actualizacion: lista.json ilegible: {error}"
            ));
            let _ = fs::remove_file(&ruta);
            return None;
        }
    };
    let Some(version) = Version::parse(&lista.version) else {
        let _ = fs::remove_file(&ruta);
        return None;
    };
    if version <= Version::actual() {
        // Ya se instaló (o la versión lista quedó vieja): limpia la caché.
        let _ = fs::remove_file(&lista.archivo);
        let _ = fs::remove_file(&ruta);
        return None;
    }
    if lista.sha256.len() != 64
        || !lista.archivo.is_file()
        || !descarga::verificar_archivo(&lista.archivo, &lista.sha256)
    {
        crate::utils::diagnostico::anotar(
            "actualizacion: descarga pendiente no supera la verificación SHA-256; se descarta",
        );
        let _ = fs::remove_file(&lista.archivo);
        let _ = fs::remove_file(&ruta);
        return None;
    }
    Some(lista)
}

/// Borra la descarga pendiente y su `lista.json` (p. ej. si el hash deja de
/// coincidir justo antes de instalar).
pub fn descartar_lista() {
    let Some(ruta) = ruta_lista() else {
        return;
    };
    if let Ok(contenido) = fs::read(&ruta) {
        if let Ok(lista) = serde_json::from_slice::<ListaActualizacion>(&contenido) {
            let _ = fs::remove_file(&lista.archivo);
        }
    }
    let _ = fs::remove_file(&ruta);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn comprobacion_periodica() {
        assert!(toca_comprobar(None, 1000));
        assert!(!toca_comprobar(Some(1000), 1000 + INTERVALO_COMPROBACION - 1));
        assert!(toca_comprobar(Some(1000), 1000 + INTERVALO_COMPROBACION));
        // Un reloj hacia atrás no dispara comprobaciones en bucle.
        assert!(!toca_comprobar(Some(5000), 1000));
    }
}
