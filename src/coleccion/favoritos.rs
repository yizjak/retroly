//! Lista de favoritos, guardada como playlist M3U8 (compatible con cualquier
//! reproductor: VLC, foobar2000, Windows Media Player…).
//!
//! El archivo interno es una lista M3U extendida con rutas absolutas: basta
//! con abrirlo en otro reproductor o exportarlo para compartirlo. La escritura
//! es atómica y comparte carpeta, respaldo y log con el resto de datos de
//! usuario (ver `utils::persistencia`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::Result;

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
    let texto = ruta.to_string_lossy().replace('\\', "/");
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
    let texto = String::from_utf8_lossy(&bytes);
    let base = archivo.parent();

    let mut rutas = Vec::new();
    let mut vistas = HashSet::new();

    for linea in texto.lines() {
        let linea = linea.trim().trim_start_matches('\u{feff}');

        if linea.is_empty() || linea.starts_with('#') {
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

        if !es_audio(&ruta) {
            continue;
        }

        if vistas.insert(clave_ruta(&ruta)) {
            rutas.push(ruta);
        }
    }

    Ok(rutas)
}

/// Exporta un respaldo M3U8 con solo las rutas, sin metadatos.
///
/// Se usa antes de resetear la app: conserva favoritos y listas aunque sus
/// pistas ya no estén en la colección actual.
pub fn exportar_rutas_m3u8(destino: &Path, rutas: &[PathBuf]) -> Result<()> {
    if let Some(padre) = destino.parent() {
        if !padre.as_os_str().is_empty() {
            std::fs::create_dir_all(padre)?;
        }
    }

    let mut texto = String::from(CABECERA);
    texto.push('\n');
    for ruta in rutas {
        texto.push_str(&sin_saltos(&ruta.to_string_lossy()));
        texto.push('\n');
    }

    std::fs::write(destino, texto)?;
    Ok(())
}

/// Exporta `pistas` como playlist M3U8 con metadatos (`#EXTINF`).
///
/// El destino lo elige el usuario con el diálogo nativo, así que se escribe
/// directamente allí y no en la carpeta de datos.
pub fn exportar_m3u8(destino: &Path, pistas: &[Pista]) -> Result<()> {
    if let Some(padre) = destino.parent() {
        if !padre.as_os_str().is_empty() {
            std::fs::create_dir_all(padre)?;
        }
    }

    let mut texto = String::from(CABECERA);
    texto.push('\n');

    for pista in pistas {
        let etiqueta = format!("{} - {}", pista.artista, pista.titulo);
        texto.push_str(&format!(
            "#EXTINF:{},{}\n{}\n",
            pista.duracion.as_secs(),
            sin_saltos(&etiqueta),
            sin_saltos(&pista.ruta.to_string_lossy()),
        ));
    }

    std::fs::write(destino, texto)?;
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
}
