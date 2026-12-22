//! Índice de la colección persistido en caché.
//!
//! Leer los metadatos de toda la carpeta tarda segundos; guardar el resultado
//! permite pintar la colección al instante en el siguiente arranque y dejar el
//! escaneo real para segundo plano.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::coleccion::models::{Coleccion, HuellaArchivo};
use crate::utils::persistencia;

/// Sube cuando cambia la forma de [`Coleccion`] o del índice, para invalidar
/// los guardados por versiones anteriores.
///
/// v6: `Pista` y `Album` guardan los géneros de los tags.
/// v5: una lectura fallida ya no se cachea; los índices viejos pudieron
/// guardar metadatos de reserva, así que se reescanearán una vez.
const VERSION_INDICE: u32 = 6;

/// Distingue los temporales de guardados que se solapan.
static TEMPORAL: AtomicU64 = AtomicU64::new(0);

/// Índice tal como se lee del disco.
#[derive(Deserialize)]
struct Indice {
    version: u32,
    carpetas: Vec<PathBuf>,
    #[serde(default)]
    huellas: BTreeMap<PathBuf, HuellaArchivo>,
    coleccion: Coleccion,
}

/// Índice tal como se escribe: toma la colección prestada para no clonarla.
#[derive(Serialize)]
struct IndiceRef<'a> {
    version: u32,
    carpetas: &'a [PathBuf],
    huellas: &'a BTreeMap<PathBuf, HuellaArchivo>,
    coleccion: &'a Coleccion,
}

fn ruta_archivo() -> Option<PathBuf> {
    persistencia::carpeta_cache().map(|carpeta| carpeta.join("coleccion.json"))
}

/// Carga el índice guardado, si existe y corresponde a `carpetas`.
///
/// Nunca falla: un archivo corrupto o de otra versión equivale a no tenerlo.
pub fn cargar(
    carpetas: &[PathBuf],
) -> Option<(Coleccion, BTreeMap<PathBuf, HuellaArchivo>)> {
    let ruta = ruta_archivo()?;
    let texto = std::fs::read_to_string(ruta).ok()?;
    let indice: Indice = serde_json::from_str(&texto).ok()?;

    if indice.version != VERSION_INDICE || indice.carpetas != carpetas {
        return None;
    }

    Some((indice.coleccion, indice.huellas))
}

/// Guarda la colección escaneada y las huellas de sus archivos.
///
/// También escribe una colección vacía: si el usuario borra todas las pistas,
/// el índice anterior debe desaparecer para no mostrar pistas fantasma en el
/// siguiente arranque. Es el llamador quien no guarda cuando el escaneo se
/// abortó (una carpeta desconectada conserva así su índice bueno).
pub fn guardar(
    carpetas: &[PathBuf],
    coleccion: &Coleccion,
    huellas: &BTreeMap<PathBuf, HuellaArchivo>,
) -> Result<()> {
    let Some(ruta) = ruta_archivo() else {
        return Ok(());
    };

    if let Some(padre) = ruta.parent() {
        std::fs::create_dir_all(padre)?;
    }

    let indice = IndiceRef {
        version: VERSION_INDICE,
        carpetas,
        huellas,
        coleccion,
    };

    // Escritura atómica: un cierre a medias no deja un JSON truncado. Cada
    // guardado usa su propio temporal: dos escaneos pueden terminar seguidos y
    // sus escrituras en segundo plano no deben pisarse.
    let temporal = ruta.with_extension(format!(
        "json.{}.{}.tmp",
        std::process::id(),
        TEMPORAL.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&temporal, serde_json::to_vec(&indice)?)?;
    if let Err(error) = std::fs::rename(&temporal, &ruta) {
        let _ = std::fs::remove_file(&temporal);
        return Err(error.into());
    }

    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_indice_conserva_las_huellas() {
        let carpetas = vec![PathBuf::from("Musica")];
        let mut huellas = BTreeMap::new();
        huellas.insert(
            PathBuf::from("Musica/uno.flac"),
            HuellaArchivo {
                tamano: 1024,
                modificado_ns: Some(1_700_000_000_000_000),
            },
        );

        let indice = IndiceRef {
            version: VERSION_INDICE,
            carpetas: &carpetas,
            huellas: &huellas,
            coleccion: &Coleccion::default(),
        };

        let texto = serde_json::to_string(&indice).expect("serializa el índice");
        let leido: Indice = serde_json::from_str(&texto).expect("deserializa el índice");

        assert_eq!(leido.version, VERSION_INDICE);
        assert_eq!(leido.carpetas, carpetas);
        assert_eq!(leido.huellas, huellas);
    }
}
