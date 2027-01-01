//! Lista de favoritos, guardada como playlist M3U8 (compatible con cualquier
//! reproductor: VLC, foobar2000, Windows Media Player…).
//!
//! El archivo interno es una lista M3U extendida con rutas absolutas: basta
//! con abrirlo en otro reproductor o exportarlo para compartirlo. La escritura
//! es atómica y comparte carpeta, respaldo y log con el resto de datos de
//! usuario (ver `utils::persistencia`).

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, anyhow};

use crate::coleccion::escaner::es_audio;
use crate::coleccion::models::Pista;
use crate::utils::persistencia;

/// Nombre del archivo interno dentro del directorio de configuración.
pub const NOMBRE_ARCHIVO: &str = "favoritos.m3u8";
/// Cabecera estándar de una lista M3U extendida.
const CABECERA: &str = "#EXTM3U";

/// Clave normalizada para comparar rutas (Windows usa `\` y no distingue
/// mayúsculas).
pub fn clave_ruta(ruta: &Path) -> String {
    let normalizada = normalizar_lexica(ruta);
    let texto = normalizada.to_string_lossy().replace('\\', "/");
    if cfg!(windows) {
        texto.to_lowercase()
    } else {
        texto
    }
}

/// Favoritos en orden de adición (el último añadido va al final del archivo).
#[derive(Debug, Default, Clone)]
pub struct Favoritos {
    rutas: Vec<PathBuf>,
    /// Claves normalizadas de `rutas`, para que `contiene` sea O(1): se
    /// consulta al pintar cada fila de la colección.
    claves: HashSet<String>,
    /// Cambia con cada alta o baja para invalidar listados visibles cacheados.
    version: u64,
}

impl Favoritos {
    /// Carga la lista guardada; si no existe o no se puede leer, queda vacía.
    pub fn cargar() -> Self {
        let mut favoritos = Self::default();
        let Some(texto) = persistencia::leer_texto(NOMBRE_ARCHIVO) else {
            return favoritos;
        };

        let base = persistencia::carpeta_datos();

        for linea in texto.lines() {
            let linea = linea.trim().trim_start_matches('\u{feff}');

            // Comentarios y metadatos (`#EXTM3U`, `#EXTINF`…) no son pistas.
            if linea.is_empty() || linea.starts_with('#') {
                continue;
            }

            let ruta = PathBuf::from(linea);
            let ruta = if ruta.is_absolute() {
                ruta
            } else if let Some(base) = &base {
                // Las listas permiten rutas relativas al archivo .m3u8.
                base.join(ruta)
            } else {
                ruta
            };

            favoritos.insertar(ruta);
        }

        favoritos
    }

    /// Escribe la lista en disco de forma atómica.
    pub fn guardar(&self) -> Result<()> {
        let mut texto = String::with_capacity(CABECERA.len() + self.rutas.len() * 64);
        texto.push_str(CABECERA);
        texto.push('\n');
        for ruta in &self.rutas {
            texto.push_str(&sin_saltos(&ruta.to_string_lossy()));
            texto.push('\n');
        }

        persistencia::escribir_texto(NOMBRE_ARCHIVO, &texto)
    }

    /// Rutas en el orden en que se añadieron.
    pub fn rutas(&self) -> &[PathBuf] {
        &self.rutas
    }

    pub fn esta_vacio(&self) -> bool {
        self.rutas.is_empty()
    }

    /// Indica si la pista está en favoritos.
    pub fn contiene(&self, ruta: &Path) -> bool {
        self.claves.contains(&clave_ruta(ruta))
    }

    /// Versión de la lista para invalidar cachés de listados visibles.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Añade o quita una pista. Devuelve `true` si quedó añadida.
    pub fn alternar(&mut self, ruta: &Path) -> bool {
        if self.quitar(ruta) {
            false
        } else {
            self.insertar(ruta.to_path_buf());
            true
        }
    }

    /// Quita una pista de la lista. Devuelve `true` si estaba.
    pub fn quitar(&mut self, ruta: &Path) -> bool {
        let clave = clave_ruta(ruta);
        if !self.claves.remove(&clave) {
            return false;
        }

        self.rutas.retain(|existente| clave_ruta(existente) != clave);
        self.version = self.version.wrapping_add(1);
        true
    }

    /// Añade varias rutas sin duplicar (ni entre sí ni con las que ya estaban).
    ///
    /// Devuelve cuántas quedaron añadidas.
    pub fn importar(&mut self, rutas: &[PathBuf]) -> usize {
        let antes = self.rutas.len();
        for ruta in rutas {
            self.insertar(ruta.clone());
        }
        self.rutas.len() - antes
    }

    /// Añade una ruta si no estaba ya (sin duplicar el archivo).
    fn insertar(&mut self, ruta: PathBuf) {
        if self.claves.insert(clave_ruta(&ruta)) {
            self.rutas.push(ruta);
            self.version = self.version.wrapping_add(1);
        }
    }
}

/// Lee una playlist M3U/M3U8 y devuelve sus rutas sin duplicados.
///
/// Acepta rutas absolutas y relativas al propio archivo (estándar M3U) y
/// descarta cabeceras, metadatos (`#EXTINF`…) y líneas vacías. Solo conserva
/// audio soportado (`flac`, `mp3`, `wav`, `m4a`, `aac`): una lista con basura o
/// rutas ajenas no engorda los favoritos ni las listas. Es el inverso de
/// [`exportar_m3u8`], así que una lista exportada por Retroly se puede volver a
/// importar aquí o en cualquier otro reproductor.
pub fn leer_m3u8(archivo: &Path) -> Result<Vec<PathBuf>> {
    let bytes = std::fs::read(archivo)?;
    let texto = decodificar_m3u8(&bytes)?;
    let base = archivo.parent();

    let mut rutas = Vec::new();
    let mut vistas = HashSet::new();

    for linea in texto.lines() {
        let linea = linea.trim().trim_start_matches('\u{feff}');

        if linea.is_empty() || linea.starts_with('#') || linea.contains("://") {
            continue;
        }

        let ruta = PathBuf::from(linea);
        let ruta = if ruta.is_absolute() {
            ruta
        } else if let Some(base) = base {
            base.join(ruta)
        } else {
            ruta
        };
        let ruta = normalizar_lexica(&ruta);

        if !es_audio(&ruta) {
            continue;
        }

        if vistas.insert(clave_ruta(&ruta)) {
            rutas.push(ruta);
        }
    }

    Ok(rutas)
}

/// Decodifica una playlist M3U8: UTF-8 (con o sin BOM) o UTF-16 con BOM.
/// Devuelve error si el texto no es válido en vez de corromper las rutas.
fn decodificar_m3u8(bytes: &[u8]) -> Result<String> {
    if let Some(resto) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return desde_utf16(resto, u16::from_le_bytes);
    }
    if let Some(resto) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return desde_utf16(resto, u16::from_be_bytes);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8(bytes.to_vec())
        .map_err(|_| anyhow!("la playlist no está en UTF-8 válido"))
}

fn desde_utf16(resto: &[u8], leer: fn([u8; 2]) -> u16) -> Result<String> {
    if resto.len() % 2 != 0 {
        return Err(anyhow!("la playlist no está en UTF-16 válido"));
    }
    let mut unidades = Vec::with_capacity(resto.len() / 2);
    for par in resto.chunks_exact(2) {
        unidades.push(leer([par[0], par[1]]));
    }
    String::from_utf16(&unidades)
        .map_err(|_| anyhow!("la playlist no está en UTF-16 válido"))
}

/// Quita `.` y resuelve `..` sin tocar el disco, para que una ruta relativa
/// de una playlist coincida con la ruta guardada por el escáner.
fn normalizar_lexica(ruta: &Path) -> PathBuf {
    let mut salida = PathBuf::new();
    for componente in ruta.components() {
        match componente {
            Component::CurDir => {}
            Component::ParentDir => match salida.components().next_back() {
                Some(Component::Normal(_)) => {
                    salida.pop();
                }
                Some(Component::CurDir | Component::ParentDir) | None => {
                    salida.push("..");
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
            },
            otro => salida.push(otro.as_os_str()),
        }
    }
    salida
}

/// Exporta un respaldo M3U8 con solo las rutas, sin metadatos.
///
/// Se usa antes de resetear la app: conserva favoritos y listas aunque sus
/// pistas ya no estén en la colección actual.
pub fn exportar_rutas_m3u8(destino: &Path, rutas: &[PathBuf]) -> Result<()> {
    let mut texto = String::from(CABECERA);
    texto.push('\n');
    for ruta in rutas {
        let ruta = ruta
            .to_str()
            .ok_or_else(|| anyhow!("ruta no UTF-8: {}", ruta.display()))?;
        texto.push_str(&sin_saltos(ruta));
        texto.push('\n');
    }

    escribir_playlist(destino, &texto)
}

/// Exporta `pistas` como playlist M3U8 con metadatos (`#EXTINF`).
///
/// El destino lo elige el usuario con el diálogo nativo, así que se escribe
/// directamente allí y no en la carpeta de datos.
pub fn exportar_m3u8(destino: &Path, pistas: &[Pista]) -> Result<()> {
    let mut texto = String::from(CABECERA);
    texto.push('\n');

    for pista in pistas {
        let ruta = pista
            .ruta
            .to_str()
            .ok_or_else(|| anyhow!("ruta no UTF-8: {}", pista.ruta.display()))?;
        let etiqueta = format!("{} - {}", pista.artista, pista.titulo);
        texto.push_str(&format!(
            "#EXTINF:{},{}\n{}\n",
            pista.duracion.as_secs(),
            sin_saltos(&etiqueta),
            sin_saltos(ruta),
        ));
    }

    escribir_playlist(destino, &texto)
}

/// Escribe la playlist en un temporal junto al destino y la renombra al final.
fn escribir_playlist(destino: &Path, texto: &str) -> Result<()> {
    if let Some(padre) = destino.parent() {
        if !padre.as_os_str().is_empty() {
            std::fs::create_dir_all(padre)?;
        }
    }
    static SECUENCIA: AtomicU64 = AtomicU64::new(0);
    let nombre = destino
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "playlist.m3u8".to_string());
    let temporal = destino.with_file_name(format!(
        ".{nombre}.{}.{}.tmp",
        std::process::id(),
        SECUENCIA.fetch_add(1, Ordering::Relaxed)
    ));
    if let Err(error) = std::fs::write(&temporal, texto) {
        let _ = std::fs::remove_file(&temporal);
        return Err(error)
            .with_context(|| format!("no se pudo escribir {}", temporal.display()));
    }
    if let Err(error) = std::fs::rename(&temporal, destino) {
        let _ = std::fs::remove_file(&temporal);
        return Err(error)
            .with_context(|| format!("no se pudo escribir {}", destino.display()));
    }
    Ok(())
}

/// Una pista de M3U ocupa una línea: los saltos de línea se vuelven espacios.
fn sin_saltos(texto: &str) -> String {
    texto.replace('\r', " ").replace('\n', " ")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta_temporal(nombre: &str) -> PathBuf {
        let carpeta = std::env::temp_dir().join(format!(
            "retroly-m3u-{nombre}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&carpeta);
        std::fs::create_dir_all(&carpeta).expect("crea la carpeta temporal");
        carpeta
    }

    #[test]
    fn exportacion_m3u_no_parte_rutas_con_saltos_de_linea() {
        let carpeta = carpeta_temporal("saltos");
        let destino = carpeta.join("lista.m3u8");

        exportar_rutas_m3u8(&destino, &[PathBuf::from("/musica/A\nB.flac")]).unwrap();

        let texto = std::fs::read_to_string(&destino).unwrap();
        // Cabecera más una única línea de ruta.
        assert_eq!(texto.lines().count(), 2);

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn leer_m3u8_resuelve_relativas_y_descarta_metadatos() {
        let carpeta = carpeta_temporal("lectura");
        let archivo = carpeta.join("lista.m3u8");
        let absoluta = carpeta.join("absoluta.flac");

        let texto = format!(
            "#EXTM3U\n#EXTINF:123,Artista - Tema\nuno.mp3\n{}\nuno.mp3\n\n",
            absoluta.display()
        );
        std::fs::write(&archivo, texto).unwrap();

        let rutas = leer_m3u8(&archivo).unwrap();

        // La relativa se resuelve contra el M3U; la repetida se descarta.
        assert_eq!(rutas, [carpeta.join("uno.mp3"), absoluta]);

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn leer_m3u8_ignora_urls_y_normaliza_puntos() {
        let carpeta = carpeta_temporal("rutas");
        let archivo = carpeta.join("lista.m3u8");
        let texto =
            "#EXTM3U\nhttps://ejemplo.com/tema.mp3\nsub/../uno.mp3\n./dos.flac\n";
        std::fs::write(&archivo, texto).unwrap();

        let rutas = leer_m3u8(&archivo).unwrap();

        assert_eq!(rutas, [carpeta.join("uno.mp3"), carpeta.join("dos.flac")]);

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn leer_m3u8_rechaza_utf8_invalido() {
        let carpeta = carpeta_temporal("utf8-invalido");
        let archivo = carpeta.join("lista.m3u8");
        std::fs::write(&archivo, b"#EXTM3U\nuno\xff.mp3\n").unwrap();

        assert!(leer_m3u8(&archivo).is_err());

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn leer_m3u8_acepta_utf16_con_bom() {
        let carpeta = carpeta_temporal("utf16");
        let archivo = carpeta.join("lista.m3u8");
        let pista = carpeta.join("tema.flac");
        let texto = format!("#EXTM3U\n{}\n", pista.display());
        let mut bytes = vec![0xFF, 0xFE];
        for unidad in texto.encode_utf16() {
            bytes.extend_from_slice(&unidad.to_le_bytes());
        }
        std::fs::write(&archivo, bytes).unwrap();

        assert_eq!(leer_m3u8(&archivo).unwrap(), [pista]);

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn exportar_m3u8_reemplaza_sin_dejar_temporales() {
        let carpeta = carpeta_temporal("reemplazo");
        let destino = carpeta.join("lista.m3u8");

        exportar_rutas_m3u8(&destino, &[PathBuf::from("/musica/uno.mp3")]).unwrap();
        exportar_rutas_m3u8(&destino, &[PathBuf::from("/musica/dos.mp3")]).unwrap();

        let texto = std::fs::read_to_string(&destino).unwrap();
        assert!(texto.contains("dos.mp3"));
        assert!(!texto.contains("uno.mp3"));
        let restantes: Vec<_> = std::fs::read_dir(&carpeta)
            .unwrap()
            .flatten()
            .map(|entrada| entrada.file_name())
            .collect();
        assert_eq!(restantes.len(), 1);

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn clave_ruta_normaliza_puntos() {
        assert_eq!(
            clave_ruta(Path::new("musica/sub/../tema.mp3")),
            clave_ruta(Path::new("musica/tema.mp3"))
        );
        #[cfg(windows)]
        assert_eq!(
            clave_ruta(Path::new("C:/MUSICA/TEMA.MP3")),
            clave_ruta(Path::new("c:\\musica\\tema.mp3"))
        );
    }
}
