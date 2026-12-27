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
use std::path::PathBuf;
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

/// Consulta la última release y la devuelve solo si supera la versión actual.
pub fn comprobar() -> Result<Option<Release>, ErrorActualizacion> {
    let release = cliente::ultima_release()?;
    if release.version > Version::actual() {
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

/// Descarga y verifica el asset del SO; guarda el estado «lista».
pub fn descargar(release: &Release) -> Result<ListaActualizacion, ErrorActualizacion> {
    let carpeta = carpeta_descargas()
        .ok_or_else(|| ErrorActualizacion::Formato("no hay carpeta de caché".into()))?;
    let asset = release.asset_actual().ok_or(ErrorActualizacion::SinAsset)?;
    let destino = carpeta.join(&asset.nombre);
    descarga::descargar_y_verificar(release, &destino)?;

    let lista = ListaActualizacion {
        version: release.version.to_string(),
        notas: release.notas.clone(),
        archivo: destino,
    };
    if let Some(ruta) = ruta_lista() {
        if let Some(padre) = ruta.parent() {
            let _ = fs::create_dir_all(padre);
        }
        if let Err(error) = fs::write(
            &ruta,
            serde_json::to_vec(&lista).unwrap_or_default(),
        ) {
            crate::utils::diagnostico::anotar(&format!("actualizacion: {error}"));
        }
    }
    Ok(lista)
}

/// Actualización descargada y verificada de una versión más nueva que la
/// actual, si sigue en disco. Se restaura al arrancar sin volver a la red.
pub fn cargar_lista() -> Option<ListaActualizacion> {
    let ruta = ruta_lista()?;
    let contenido = fs::read(&ruta).ok()?;
    let lista: ListaActualizacion = serde_json::from_slice(&contenido).ok()?;
    let version = Version::parse(&lista.version)?;
    if version <= Version::actual() {
        // Ya se instaló (o la versión lista quedó vieja): limpia la caché.
        let _ = fs::remove_file(&lista.archivo);
        let _ = fs::remove_file(&ruta);
        return None;
    }
    if !lista.archivo.is_file() {
        let _ = fs::remove_file(&ruta);
        return None;
    }
    Some(lista)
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
