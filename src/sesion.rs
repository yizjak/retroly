//! Sesión de reproducción persistente.
//!
//! Guarda la cola completa y la pista en curso, sin la posición: al reabrir la
//! app la pista vuelve a empezar en 0. Vive en `sesion.json`, separada de
//! `config.json`: la cola cambia mucho más que las preferencias y no debe
//! reescribirlas.

use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::ajustes;
use crate::utils::persistencia;

/// Nombre del archivo dentro de la carpeta de datos.
pub const NOMBRE_ARCHIVO: &str = "sesion.json";

/// Fuente desde la que se construyó la cola actual.
///
/// Permite que el botón «Reproducir» de esa vista se convierta en «Pausa»
/// mientras suene desde ahí. Se guarda con la sesión para conservarlo al
/// reabrir la app.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrigenCola {
    #[default]
    Ninguno,
    /// Álbum identificado por la ruta de su primera pista.
    Album(PathBuf),
    Artista(String),
    Lista(u64),
    Favoritos,
    Canciones,
    /// Secciones de la página de inicio.
    InicioSeleccionDia,
    InicioRecientes,
    InicioFavoritos,
    /// Cola construida desde unos resultados de búsqueda.
    Busqueda,
}

/// Estado de reproducción de la sesión anterior.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sesion {
    /// Cola completa en su orden (rutas de pista).
    #[serde(default)]
    pub cola: Vec<PathBuf>,
    /// Índice de la pista en curso dentro de `cola`.
    #[serde(default)]
    pub indice: usize,
    /// Pista en curso como respaldo: se usa si la cola entera desapareció.
    #[serde(default)]
    pub pista: Option<PathBuf>,
    /// Si al terminar la última pista la cola vuelve a la primera.
    ///
    /// Es un ajuste de la cola actual: viaja en este archivo para que el
    /// interruptor `BUCLE` conserve su estado al reabrir la app.
    #[serde(default)]
    pub bucle: bool,
    /// Si la pista en curso se repite indefinidamente.
    ///
    /// Manda sobre el auto-avance y sobre la secuencia de la cola: mientras
    /// esté activo, al terminar la pista vuelve a empezar la misma. Viaja en
    /// este archivo para conservarse al reabrir la app.
    #[serde(default)]
    pub repetir_actual: bool,
    /// Fuente desde la que se construyó la cola.
    #[serde(default)]
    pub origen: OrigenCola,
}

impl Sesion {
    /// Carga la sesión guardada o, en su defecto, la que vivía dentro del
    /// `config.json` de versiones anteriores.
    pub fn cargar() -> Self {
        if let Some(sesion) = persistencia::leer_json(NOMBRE_ARCHIVO) {
            return sesion;
        }

        let heredada = persistencia::leer_json::<SesionHeredada>(ajustes::NOMBRE_ARCHIVO)
            .map(Sesion::from)
            .unwrap_or_default();

        // Migración de una sola vez: deja la sesión en su archivo para que el
        // siguiente arranque no dependa de los campos antiguos del config.
        if !heredada.vacia() {
            let _ = heredada.guardar();
        }

        heredada
    }

    /// Indica si no hay nada que restaurar.
    pub fn vacia(&self) -> bool {
        self.cola.is_empty() && self.pista.is_none()
    }

    /// Persiste la sesión; los errores quedan en el log de diagnóstico.
    pub fn guardar(&self) -> Result<()> {
        persistencia::escribir_json(NOMBRE_ARCHIVO, self)
    }
}

/// Campos de sesión que guardaba el `config.json` antiguo.
#[derive(Deserialize, Default)]
struct SesionHeredada {
    #[serde(default)]
    cola_guardada: Vec<PathBuf>,
    #[serde(default)]
    indice_cola: usize,
    #[serde(default)]
    ultima_pista: Option<PathBuf>,
}

impl From<SesionHeredada> for Sesion {
    fn from(heredada: SesionHeredada) -> Self {
        Self {
            cola: heredada.cola_guardada,
            indice: heredada.indice_cola,
            pista: heredada.ultima_pista,
            bucle: false,
            repetir_actual: false,
            origen: OrigenCola::Ninguno,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_sesion_sin_origen_se_lee_como_ninguno() {
        let sesion: Sesion =
            serde_json::from_str(r#"{"cola":[],"indice":0,"pista":null}"#).unwrap();
        assert_eq!(sesion.origen, OrigenCola::Ninguno);
    }

    #[test]
    fn el_origen_sobrevive_a_la_serializacion() {
        let sesion = Sesion {
            origen: OrigenCola::Album(PathBuf::from("/musica/pista.flac")),
            ..Sesion::default()
        };
        let json = serde_json::to_string(&sesion).unwrap();
        let leida: Sesion = serde_json::from_str(&json).unwrap();
        assert_eq!(leida.origen, sesion.origen);
    }
}
