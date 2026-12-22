//! Modelo de una letra y de la consulta que la identifica.

use serde::{Deserialize, Serialize};

use crate::coleccion::escaner::ARTISTA_DESCONOCIDO;
use crate::coleccion::models::Pista;

/// Sincronía disponible en una letra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sincronia {
    /// Tiene marcas de tiempo por línea: se puede resaltar y seguir.
    Linea,
    /// Solo texto plano: se muestra sin resaltado.
    Ninguna,
}

/// Una línea de la letra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineaLetra {
    /// Instante en el que empieza la línea, en milisegundos.
    pub inicio_ms: u64,
    /// Texto visible. Las líneas instrumentales usan `♪`.
    pub texto: String,
    /// La línea no tiene texto (o es un hueco instrumental).
    #[serde(default)]
    pub instrumental: bool,
}

/// Letra normalizada, lista para mostrar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letra {
    /// Identificador de LRCLib: es el que se fija como elección del usuario.
    pub id: u64,
    pub titulo: String,
    pub artista: String,
    #[serde(default)]
    pub album: String,
    pub duracion_ms: u64,
    pub sincronia: Sincronia,
    pub lineas: Vec<LineaLetra>,
    /// Enlace de atribución.
    #[serde(default)]
    pub enlace: String,
    /// Fecha de creación del registro en LRCLib (0 si no se conoce).
    #[serde(default)]
    pub creada: u64,
}

/// Un resultado de búsqueda, ya normalizado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultadoBusqueda {
    pub letra: Letra,
    /// LRCLib marca el registro como instrumental (no se ofrece normalmente).
    #[serde(default)]
    pub instrumental: bool,
}

/// Metadatos con los que se consulta LRCLib y se calcula la clave de caché.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consulta {
    pub titulo: String,
    pub artista: String,
    pub album: String,
    /// Duración real de la pista en milisegundos (0 si se desconoce).
    pub duracion_ms: u64,
    /// Nombre del archivo sin extensión. Se usa como respaldo cuando la pista
    /// no tiene título o el artista es desconocido.
    pub nombre_archivo: Option<String>,
    /// Texto libre escrito por el usuario en el modal; `None` usa los metadatos.
    pub texto_libre: Option<String>,
}

impl Consulta {
    /// Construye la consulta automática a partir de la pista.
    pub fn desde_pista(pista: &Pista) -> Self {
        let artista = pista.artista.trim();
        let artista = if artista == ARTISTA_DESCONOCIDO {
            ""
        } else {
            artista
        };

        let nombre_archivo = pista
            .ruta
            .file_stem()
            .map(|tallo| tallo.to_string_lossy().replace('_', " "))
            .map(|nombre| nombre.trim().to_string())
            .filter(|nombre| !nombre.is_empty());

        Self {
            titulo: pista.titulo.trim().to_string(),
            artista: artista.to_string(),
            album: pista.album.trim().to_string(),
            duracion_ms: u64::try_from(pista.duracion.as_millis()).unwrap_or(u64::MAX),
            nombre_archivo,
            texto_libre: None,
        }
    }

    /// Copia la consulta con un texto libre para el refresco manual.
    pub fn con_texto(mut self, texto: String) -> Self {
        let texto = texto.trim().to_string();
        self.texto_libre = (!texto.is_empty()).then_some(texto);
        self
    }

    /// La pista no trae título: hay que buscar por el nombre del archivo.
    pub fn sin_titulo(&self) -> bool {
        self.titulo.trim().is_empty()
    }
}
