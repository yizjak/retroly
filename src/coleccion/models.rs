//! Modelos de datos de la colección musical.

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Una pista de audio dentro de un álbum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pista {
    pub ruta: PathBuf,
    pub titulo: String,
    pub artista: String,
    pub album: String,
    /// Artista que firma el álbum. `metadata` lo deja vacío cuando falta el
    /// tag `AlbumArtist`; `escaner` lo resuelve antes de exponer la colección.
    pub album_artista: String,
    /// `AlbumArtist` tal cual viene del archivo, vacío si falta.
    ///
    /// El escaneo incremental reutiliza pistas ya resueltas y necesitar el
    /// valor crudo para agrupar igual que un escaneo completo: si solo mirase
    /// `album_artista`, una pista nueva sin tag partiría el álbum en dos.
    #[serde(default)]
    pub album_artista_tag: String,
    pub numero: u32,
    pub duracion: Duration,
    /// Fecha de creación del archivo en disco (segundos desde la época Unix).
    ///
    /// Alimenta el orden «FECHA AÑADIDO». `0` cuando el sistema operativo no
    /// expone la fecha de creación ni la de modificación.
    #[serde(default)]
    pub agregado: u64,
    /// Año de grabación/lanzamiento leído de los tags, si existe.
    #[serde(default)]
    pub anio: Option<u32>,
    /// Géneros del tag, sin repetir y en el orden en que aparecen.
    #[serde(default)]
    pub generos: Vec<String>,
    /// Formato de archivo en mayúsculas (`FLAC`, `MP3`, `WAV`, `M4A`, `AAC`).
    pub formato: String,
    /// Bitrate de audio en kbps, si el formato lo expone.
    pub tasa: Option<u32>,
    /// Frecuencia de muestreo en Hz, si el formato la expone.
    pub frecuencia: Option<u32>,
    /// Thumbnail de 192 px para la cuadrícula, la barra y la cabecera del álbum.
    pub caratula: Option<PathBuf>,
    /// Carátula grande (480 px) para la vista inmersiva.
    pub caratula_grande: Option<PathBuf>,
    /// Si los tags traen letras. El texto completo se lee bajo demanda
    /// (`metadata::leer_letra`) para no inflar el índice de la colección.
    #[serde(default)]
    pub tiene_letra: bool,
}

/// Huella barata de un archivo para detectar cambios sin abrirlo.
///
/// Se compara tamaño y fecha de modificación: un escaneo incremental solo
/// relee los archivos cuya huella cambió. La fecha es `None` cuando el sistema
/// de archivos no la expone; en ese caso el archivo se vuelve a leer siempre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HuellaArchivo {
    pub tamano: u64,
    /// Nanosegundos desde la época Unix.
    pub modificado_ns: Option<u64>,
}

impl HuellaArchivo {
    pub fn de_metadatos(metadatos: &std::fs::Metadata) -> Self {
        let modificado_ns = metadatos
            .modified()
            .ok()
            .and_then(|fecha| fecha.duration_since(UNIX_EPOCH).ok())
            .map(|transcurrido| transcurrido.as_nanos() as u64);

        Self {
            tamano: metadatos.len(),
            modificado_ns,
        }
    }

    /// Lee la huella actual del archivo, si se puede consultar.
    pub fn leer(ruta: &Path) -> Option<Self> {
        std::fs::metadata(ruta)
            .ok()
            .map(|metadatos| Self::de_metadatos(&metadatos))
    }
}

/// Un álbum agrupa varias pistas y comparte una carátula.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub titulo: String,
    /// Artista resuelto del álbum: `AlbumArtist` o, si falta, el artista
    /// mayoritario de sus pistas.
    pub artista: String,
    pub caratula: Option<PathBuf>,
    /// Fecha del archivo más reciente del álbum (segundos Unix), para el
    /// orden «FECHA AÑADIDO».
    #[serde(default)]
    pub agregado: u64,
    /// Año del álbum: el de la primera pista que lo expone.
    #[serde(default)]
    pub anio: Option<u32>,
    /// Géneros del álbum: la unión de los de sus pistas, sin repetir y en el
    /// orden en que aparecen.
    #[serde(default)]
    pub generos: Vec<String>,
    pub pistas: Vec<Pista>,
}

impl Album {
    /// Duración total del álbum.
    pub fn duracion_total(&self) -> Duration {
        self.pistas.iter().map(|p| p.duracion).sum()
    }
}

/// Colección completa, ya ordenada y lista para mostrar.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Coleccion {
    /// Álbumes ordenados por número de pistas (descendente).
    pub albums: Vec<Album>,
    /// Artistas únicos con su número de álbumes. El artista `Desconocido` se
    /// ordena siempre al final.
    pub artistas: Vec<(String, usize)>,
    pub total_pistas: usize,
}
