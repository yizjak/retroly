//! Idioma de la interfaz y catálogo de cadenas.
//!
//! El idioma activo es global (igual que el tema en `ui/tema.rs`): toda la UI lo
//! consulta con [`texto`] durante el render, así que cambiarlo solo requiere
//! repintar. El idioma preferido se guarda en `config.json`; `Auto` se resuelve
//! con el idioma del sistema (al arrancar y al volver a elegirlo) y, si no es
//! español, inglés ni chino, la interfaz queda en español.

mod cadenas;
mod deteccion;

#[allow(unused_imports)]
pub use cadenas::{Clave, texto, texto_con, texto_con_en, texto_en};

use std::sync::atomic::{AtomicU8, Ordering};

use crate::ajustes::IdiomaPreferido;
use crate::coleccion::escaner::ARTISTA_DESCONOCIDO;

/// Idioma efectivo de la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idioma {
    Espanol = 0,
    Ingles = 1,
    Chino = 2,
}

impl Idioma {
    fn desde_u8(valor: u8) -> Self {
        match valor {
            x if x == Self::Ingles as u8 => Self::Ingles,
            x if x == Self::Chino as u8 => Self::Chino,
            _ => Self::Espanol,
        }
    }
}

impl IdiomaPreferido {
    /// Idioma con el que se pinta la interfaz.
    ///
    /// `Auto` consulta el sistema; cualquier idioma no soportado cae a español.
    pub fn resolver(self) -> Idioma {
        match self {
            Self::Auto => deteccion::sistema().unwrap_or(Idioma::Espanol),
            Self::Espanol => Idioma::Espanol,
            Self::Ingles => Idioma::Ingles,
            Self::Chino => Idioma::Chino,
        }
    }
}

/// Idioma activo. Empieza en español para que cualquier uso anterior al
/// arranque (pruebas incluidas) tenga un catálogo válido.
static ACTUAL: AtomicU8 = AtomicU8::new(Idioma::Espanol as u8);

/// Idioma activo ahora mismo.
pub fn actual() -> Idioma {
    Idioma::desde_u8(ACTUAL.load(Ordering::Relaxed))
}

/// Cambia el idioma activo. El llamador debe repintar las ventanas abiertas.
pub fn fijar(idioma: Idioma) {
    ACTUAL.store(idioma as u8, Ordering::Relaxed);
}

/// Deja los tooltips en caja de frase: si el texto está todo en mayúsculas,
/// pasa el resto a minúsculas salvo la primera letra.
///
/// Los textos mixtos (`Ctrl + ↑ / ↓ para el volumen`) se conservan tal cual.
pub fn normalizar_tooltip(texto: &str) -> String {
    let mut hay_letra = false;
    let mut todo_mayus = true;
    for c in texto.chars().filter(|c| c.is_alphabetic()) {
        hay_letra = true;
        if !c.is_uppercase() {
            todo_mayus = false;
            break;
        }
    }
    if !hay_letra || !todo_mayus {
        return texto.to_string();
    }

    let mut salida = String::with_capacity(texto.len());
    let mut primera = true;
    for c in texto.chars() {
        if c.is_alphabetic() {
            if primera {
                salida.extend(c.to_uppercase());
                primera = false;
            } else {
                salida.extend(c.to_lowercase());
            }
        } else {
            salida.push(c);
        }
    }
    salida
}

/// Nombre de artista listo para mostrar.
///
/// El valor interno `ARTISTA_DESCONOCIDO` se guarda en la colección y se usa
/// para ordenar y filtrar; aquí solo se sustituye en pantalla por su etiqueta
/// traducida. Nunca debe usarse para comparar ni para escribir metadatos.
pub fn artista_visible(nombre: &str) -> &str {
    artista_visible_en(nombre, actual())
}

/// Variante de [`artista_visible`] con el idioma explícito, para pruebas.
pub fn artista_visible_en(nombre: &str, idioma: Idioma) -> &str {
    if nombre == ARTISTA_DESCONOCIDO {
        texto_en(Clave::ArtistaDesconocido, idioma)
    } else {
        nombre
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_fallback_de_artista_solo_cambia_al_mostrar() {
        assert_eq!(
            artista_visible_en(ARTISTA_DESCONOCIDO, Idioma::Espanol),
            "Desconocido"
        );
        assert_eq!(
            artista_visible_en(ARTISTA_DESCONOCIDO, Idioma::Ingles),
            "Unknown"
        );
        assert_eq!(
            artista_visible_en(ARTISTA_DESCONOCIDO, Idioma::Chino),
            "未知艺术家"
        );
        assert_eq!(
            artista_visible_en("Daft Punk", Idioma::Ingles),
            "Daft Punk"
        );
    }

    #[test]
    fn los_idiomas_explicitos_no_consultan_el_sistema() {
        assert_eq!(IdiomaPreferido::Espanol.resolver(), Idioma::Espanol);
        assert_eq!(IdiomaPreferido::Ingles.resolver(), Idioma::Ingles);
        assert_eq!(IdiomaPreferido::Chino.resolver(), Idioma::Chino);
    }

    #[test]
    fn los_tooltips_en_mayusculas_pasan_a_caja_de_frase() {
        assert_eq!(normalizar_tooltip("INFORMACIÓN"), "Información");
        assert_eq!(normalizar_tooltip("BUCLE"), "Bucle");
        assert_eq!(normalizar_tooltip("BUSCANDO…"), "Buscando…");
        assert_eq!(
            normalizar_tooltip("Ctrl + ↑ / ↓ para el volumen"),
            "Ctrl + ↑ / ↓ para el volumen"
        );
        assert_eq!(normalizar_tooltip("Siempre arriba"), "Siempre arriba");
    }
}
