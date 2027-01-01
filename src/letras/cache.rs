//! Caché en disco de las búsquedas de letras y pines del usuario.
//!
//! - `<cache>/letras/<clave>.json`: resultados normalizados.
//! - `<cache>/letras/<clave>.neg.json`: sin resultados (TTL de una semana).
//! - `<datos>/letras.json`: clave de metadatos → id de LRCLib elegido.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::lrc;
use super::modelo::{Consulta, ResultadoBusqueda, Sincronia};
use crate::utils::{diagnostico, persistencia};

/// Subcarpeta de la caché.
const CARPETA: &str = "letras";
/// Archivo del pin del usuario dentro de la carpeta de datos.
const NOMBRE_PINES: &str = "letras.json";
/// Un resultado negativo se reintenta sola una vez por semana.
const TTL_NEGATIVO: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Versión del formato de resultados negativos.
///
/// Los negativos escritos antes de corregir la lectura de `duration: null`
/// podían ser falsos (la búsqueda parecía vacía por un error de formato): se
/// ignoran una sola vez al cambiar esta versión.
const VERSION_NEGATIVO: u8 = 1;
/// Presupuesto total de la caché de letras.
const PRESUPUESTO_BYTES: u64 = 25 * 1024 * 1024;
/// Cada cuántas escrituras se poda la caché (recorrer la carpeta es caro).
const ESCRITURAS_POR_PODA: u64 = 16;
static ESCRITURAS: AtomicU64 = AtomicU64::new(0);

/// Entrada positiva del disco.
#[derive(Debug, Serialize, Deserialize)]
struct EntradaCache {
    #[serde(default)]
    obtenida: u64,
    resultados: Vec<ResultadoBusqueda>,
}

/// Entrada negativa del disco.
#[derive(Debug, Serialize, Deserialize)]
struct EntradaNegativa {
    #[serde(default)]
    version: u8,
    #[serde(default)]
    obtenida: u64,
}

/// Clave estable de una pista según sus metadatos (FNV-1a de 64 bits).
pub fn clave(consulta: &Consulta) -> String {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIMA: u64 = 0x0000_0100_0000_01b3;

    let mut datos = String::with_capacity(128);
    for parte in [&consulta.artista, &consulta.titulo, &consulta.album] {
        datos.push_str(&parte.trim().to_lowercase());
        datos.push('\0');
    }
    // Sin título, la identidad de la pista es el nombre del archivo.
    if consulta.titulo.trim().is_empty() {
        datos.push_str(
            &consulta
                .nombre_archivo
                .as_deref()
                .unwrap_or_default()
                .trim()
                .to_lowercase(),
        );
        datos.push('\0');
    }
    datos.push_str(&consulta.duracion_ms.to_string());

    let mut hash = OFFSET;
    for byte in datos.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIMA);
    }

    format!("{hash:016x}")
}

/// Lee los resultados cacheados de una pista.
pub fn leer(clave: &str) -> Option<Vec<ResultadoBusqueda>> {
    let ruta = ruta_positiva(clave)?;
    let contenido = std::fs::read(ruta).ok()?;
    let entrada: EntradaCache = serde_json::from_slice(&contenido).ok()?;

    if entrada.resultados.is_empty() {
        return None;
    }

    let mut resultados = entrada.resultados;
    // Las entradas antiguas pueden no traer el `♪` de introducción ni haber
    // limpiado las marcas inline o las etiquetas de voz de una letra.
    for resultado in &mut resultados {
        if resultado.letra.sincronia == Sincronia::Linea {
            lrc::preparar_entrada(&mut resultado.letra.lineas);
        }
        for linea in &mut resultado.letra.lineas {
            linea.texto = lrc::limpiar_marcas(&linea.texto);
        }
    }

    Some(resultados)
}

/// Guarda los resultados de una pista. Devuelve `false` si no se pudo escribir.
pub fn escribir(clave: &str, resultados: &[ResultadoBusqueda]) -> bool {
    if resultados.is_empty() {
        return false;
    }

    let Some(ruta) = ruta_positiva(clave) else {
        return false;
    };

    let entrada = EntradaCache {
        obtenida: ahora(),
        resultados: resultados.to_vec(),
    };

    let Ok(contenido) = serde_json::to_vec(&entrada) else {
        return false;
    };

    // Un resultado positivo invalida el negativo anterior.
    if let Some(negativa) = ruta_negativa(clave) {
        let _ = std::fs::remove_file(negativa);
    }

    let escrito = escribir_atomico(&ruta, &contenido);
    if escrito {
        let escrituras = ESCRITURAS.fetch_add(1, Ordering::Relaxed) + 1;
        if escrituras % ESCRITURAS_POR_PODA == 0 {
            purgar_presupuesto();
        }
    }
    escrito
}

/// ¿Hay un resultado negativo todavía vigente?
pub fn negativo_vigente(clave: &str) -> bool {
    let Some(ruta) = ruta_negativa(clave) else {
        return false;
    };
    let Ok(contenido) = std::fs::read(ruta) else {
        return false;
    };
    let Ok(entrada) = serde_json::from_slice::<EntradaNegativa>(&contenido) else {
        return false;
    };

    entrada.version == VERSION_NEGATIVO && negativo_vigente_en(entrada.obtenida, ahora())
}

/// Guarda un resultado negativo. Devuelve `false` si no se pudo escribir.
pub fn escribir_negativo(clave: &str) -> bool {
    let Some(ruta) = ruta_negativa(clave) else {
        return false;
    };

    let entrada = EntradaNegativa {
        version: VERSION_NEGATIVO,
        obtenida: ahora(),
    };
    let Ok(contenido) = serde_json::to_vec(&entrada) else {
        return false;
    };

    // Sin resultados: el positivo anterior ya no sirve.
    if let Some(positiva) = ruta_positiva(clave) {
        let _ = std::fs::remove_file(positiva);
    }

    escribir_atomico(&ruta, &contenido)
}

/// Borra las entradas positiva y negativa de una pista eliminada.
pub fn olvidar(clave: &str) {
    for ruta in [ruta_positiva(clave), ruta_negativa(clave)].into_iter().flatten() {
        let _ = std::fs::remove_file(ruta);
    }
}

/// Poda la caché por presupuesto, empezando por los archivos más antiguos.
pub fn purgar_presupuesto() {
    let Some(carpeta) = carpeta() else {
        return;
    };
    let Ok(entradas) = std::fs::read_dir(&carpeta) else {
        return;
    };

    let mut archivos: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    let mut total = 0u64;

    for entrada in entradas.flatten() {
        let Ok(metadatos) = entrada.metadata() else {
            continue;
        };
        if !metadatos.is_file() {
            continue;
        }
        let modificado = metadatos.modified().unwrap_or(UNIX_EPOCH);
        total = total.saturating_add(metadatos.len());
        archivos.push((modificado, metadatos.len(), entrada.path()));
    }

    if total <= PRESUPUESTO_BYTES {
        return;
    }

    archivos.sort_by_key(|(modificado, _, _)| *modificado);

    for (_, tamano, ruta) in archivos {
        if total <= PRESUPUESTO_BYTES {
            break;
        }
        if std::fs::remove_file(&ruta).is_ok() {
            total = total.saturating_sub(tamano);
        }
    }
}

/// Elección del usuario por clave de metadatos.
#[derive(Debug, Clone, Default)]
pub struct Pines {
    mapa: HashMap<String, u64>,
}

impl Pines {
    /// Carga los pines guardados; si el archivo no existe, empieza vacío.
    pub fn cargar() -> Self {
        let mapa = persistencia::leer_json::<HashMap<String, u64>>(NOMBRE_PINES).unwrap_or_default();
        Self { mapa }
    }

    /// Guarda el archivo de pines.
    pub fn guardar(&self) -> anyhow::Result<()> {
        persistencia::escribir_json(NOMBRE_PINES, &self.mapa)
    }

    /// Id elegido para una clave, si existe.
    pub fn obtener(&self, clave: &str) -> Option<u64> {
        self.mapa.get(clave).copied()
    }

    /// Fija la elección de una pista.
    pub fn fijar(&mut self, clave: String, id: u64) {
        self.mapa.insert(clave, id);
    }

    /// Olvida la elección de una pista eliminada. Devuelve si había una.
    pub fn eliminar(&mut self, clave: &str) -> bool {
        self.mapa.remove(clave).is_some()
    }
}

fn ahora() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duracion| duracion.as_secs())
        .unwrap_or(0)
}

fn negativo_vigente_en(obtenida: u64, ahora: u64) -> bool {
    // Una fecha futura (reloj que retrocede) se trata como caducada: si no, el
    // negativo quedaría vigente hasta que el reloj recuperase esa fecha.
    obtenida <= ahora && ahora - obtenida <= TTL_NEGATIVO.as_secs()
}

fn carpeta() -> Option<PathBuf> {
    persistencia::carpeta_cache().map(|base| base.join(CARPETA))
}

fn ruta_positiva(clave: &str) -> Option<PathBuf> {
    carpeta().map(|carpeta| carpeta.join(format!("{clave}.json")))
}

fn ruta_negativa(clave: &str) -> Option<PathBuf> {
    carpeta().map(|carpeta| carpeta.join(format!("{clave}.neg.json")))
}

/// Escritura atómica (`.tmp` + renombrado) dentro de la carpeta de caché.
fn escribir_atomico(ruta: &Path, contenido: &[u8]) -> bool {
    let Some(carpeta) = ruta.parent() else {
        return false;
    };

    if let Err(error) = std::fs::create_dir_all(carpeta) {
        diagnostico::anotar(&format!(
            "letras: no se pudo crear {}: {error}",
            carpeta.display()
        ));
        return false;
    }

    static SECUENCIA_TEMPORAL: AtomicU64 = AtomicU64::new(0);
    let secuencia = SECUENCIA_TEMPORAL.fetch_add(1, Ordering::Relaxed);
    let temporal = ruta.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        secuencia
    ));

    if let Err(error) = std::fs::write(&temporal, contenido) {
        let _ = std::fs::remove_file(&temporal);
        diagnostico::anotar(&format!(
            "letras: no se pudo escribir {}: {error}",
            temporal.display()
        ));
        return false;
    }

    if let Err(error) = std::fs::rename(&temporal, ruta) {
        let _ = std::fs::remove_file(&temporal);
        diagnostico::anotar(&format!(
            "letras: no se pudo renombrar {}: {error}",
            ruta.display()
        ));
        return false;
    }

    true
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn consulta() -> Consulta {
        Consulta {
            titulo: "Canción".to_string(),
            artista: "Artista".to_string(),
            album: "Álbum".to_string(),
            duracion_ms: 123_000,
            nombre_archivo: None,
            texto_libre: None,
        }
    }

    #[test]
    fn clave_estable_y_sensible_a_los_metadatos() {
        let mut otra = consulta();
        otra.duracion_ms += 1;

        assert_eq!(clave(&consulta()), clave(&consulta()));
        assert_ne!(clave(&consulta()), clave(&otra));
    }

    #[test]
    fn clave_ignora_mayusculas_y_espacios() {
        let mut otra = consulta();
        otra.artista = "  ARTISTA ".to_string();
        otra.titulo = "canción".to_string();

        assert_eq!(clave(&consulta()), clave(&otra));
    }

    #[test]
    fn los_pines_olvidan_solo_la_clave_eliminada() {
        let mut pines = Pines::default();
        pines.fijar("uno".to_string(), 1);
        pines.fijar("dos".to_string(), 2);

        assert!(pines.eliminar("uno"));
        assert!(!pines.eliminar("uno"));
        assert_eq!(pines.obtener("uno"), None);
        assert_eq!(pines.obtener("dos"), Some(2));
    }

    #[test]
    fn sin_titulo_usa_el_nombre_del_archivo() {
        let mut una = consulta();
        una.titulo = String::new();
        una.artista = String::new();
        una.album = String::new();
        una.nombre_archivo = Some("01 - Mi canción".to_string());

        let mut otra = una.clone();
        otra.nombre_archivo = Some("Otra canción".to_string());

        assert_eq!(clave(&una), clave(&una.clone()));
        assert_ne!(clave(&una), clave(&otra));
    }

    #[test]
    fn negativo_vigente_por_ttl() {
        let ahora = 1_000_000;
        assert!(negativo_vigente_en(ahora - 10, ahora));
        assert!(negativo_vigente_en(ahora - TTL_NEGATIVO.as_secs(), ahora));
        assert!(!negativo_vigente_en(
            ahora - TTL_NEGATIVO.as_secs() - 1,
            ahora
        ));
        assert!(!negativo_vigente_en(ahora + 1, ahora));
    }

    #[test]
    fn escritura_atomica_crea_y_reemplaza() {
        let carpeta = std::env::temp_dir().join(format!(
            "retroly-letras-prueba-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&carpeta).unwrap();
        let ruta = carpeta.join("entrada.json");

        assert!(escribir_atomico(&ruta, b"uno"));
        assert_eq!(std::fs::read(&ruta).unwrap(), b"uno");

        assert!(escribir_atomico(&ruta, b"dos"));
        assert_eq!(std::fs::read(&ruta).unwrap(), b"dos");

        let _ = std::fs::remove_dir_all(&carpeta);
    }
}
