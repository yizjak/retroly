//! Álbumes fijados arriba de la grilla de Álbumes, en orden manual.
//!
//! Se guardan en `favoritos_albumes.json` dentro de la carpeta de datos con la
//! escritura atómica de [`crate::utils::persistencia`]. La identidad de cada
//! entrada es la pista ancla del álbum, con título y artista de respaldo para
//! sobrevivir a reindexados y ediciones de metadatos.

use std::collections::HashSet;
use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::coleccion::favoritos::clave_ruta;
use crate::coleccion::models::Album;
use crate::utils::persistencia;

/// Nombre del archivo dentro de la carpeta de datos.
pub const NOMBRE_ARCHIVO: &str = "favoritos_albumes.json";

/// Un álbum fijado, con datos suficientes para resolverlo tras reindexar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumFavorito {
    pub titulo: String,
    pub artista: String,
    pub ruta_ancla: PathBuf,
}

impl AlbumFavorito {
    fn desde_album(album: &Album) -> Option<Self> {
        let pista = album.pistas.first()?;
        Some(Self {
            titulo: album.titulo.clone(),
            artista: album.artista.clone(),
            ruta_ancla: pista.ruta.clone(),
        })
    }
}

/// Devuelve el índice del álbum actual al que apunta una entrada.
///
/// Primero busca el álbum que contiene la pista ancla (soporta editar título o
/// artista del álbum); si esa pista ya no está, cae a título y artista.
pub fn resolver_indice(entrada: &AlbumFavorito, albums: &[Album]) -> Option<usize> {
    let clave = clave_ruta(&entrada.ruta_ancla);
    albums
        .iter()
        .position(|album| {
            album
                .pistas
                .iter()
                .any(|pista| clave_ruta(&pista.ruta) == clave)
        })
        .or_else(|| {
            albums
                .iter()
                .position(|album| album.titulo == entrada.titulo && album.artista == entrada.artista)
        })
}

/// Lista ordenada de álbumes favoritos.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct FavoritosAlbumes {
    #[serde(default)]
    entradas: Vec<AlbumFavorito>,
    /// Cambia con cada alta, baja o reordenación para invalidar cachés.
    #[serde(skip)]
    version: u64,
}

impl FavoritosAlbumes {
    /// Carga la lista guardada; si no existe o no se puede leer, queda vacía.
    pub fn cargar() -> Self {
        persistencia::leer_json(NOMBRE_ARCHIVO).unwrap_or_default()
    }

    /// Escribe la lista en disco de forma atómica.
    pub fn guardar(&self) -> Result<()> {
        persistencia::escribir_json(NOMBRE_ARCHIVO, self)
    }

    pub fn entradas(&self) -> &[AlbumFavorito] {
        &self.entradas
    }

    pub fn len(&self) -> usize {
        self.entradas.len()
    }

    /// Versión de la lista para invalidar cachés de listados visibles.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Fija un álbum en la posición `indice` si no estaba ya fijado.
    pub fn fijar(&mut self, album: &Album, albums: &[Album], indice: usize) -> bool {
        let Some(nuevo) = AlbumFavorito::desde_album(album) else {
            return false;
        };
        let Some(album_indice) = album_indice_en(albums, album) else {
            return false;
        };
        let ya_esta = self
            .entradas
            .iter()
            .any(|entrada| resolver_indice(entrada, albums) == Some(album_indice));
        if ya_esta {
            return false;
        }
        let indice = indice.min(self.entradas.len());
        self.entradas.insert(indice, nuevo);
        self.version = self.version.wrapping_add(1);
        true
    }

    /// Quita la entrada en `indice`. Devuelve `true` si existía.
    pub fn quitar(&mut self, indice: usize) -> bool {
        if indice >= self.entradas.len() {
            return false;
        }
        self.entradas.remove(indice);
        self.version = self.version.wrapping_add(1);
        true
    }

    /// Mueve una entrada a la posición de inserción `hasta` del orden actual
    /// (`0..=len`). Devuelve `true` si el orden cambió.
    pub fn mover(&mut self, desde: usize, hasta: usize) -> bool {
        let total = self.entradas.len();
        if desde >= total || hasta > total || hasta == desde || hasta == desde + 1 {
            return false;
        }
        let entrada = self.entradas.remove(desde);
        let destino = if hasta > desde { hasta - 1 } else { hasta };
        self.entradas.insert(destino.min(self.entradas.len()), entrada);
        self.version = self.version.wrapping_add(1);
        true
    }

    /// Reancla las entradas, las deduplica y elimina las que ya no tienen
    /// álbum. Se usa tras un borrado explícito de pistas o álbumes.
    pub fn depurar(&mut self, albums: &[Album]) -> bool {
        let antes = self.entradas.clone();
        let mut vistos = HashSet::new();
        let mut nuevas = Vec::with_capacity(self.entradas.len());
        for entrada in &self.entradas {
            let Some(indice) = resolver_indice(entrada, albums) else {
                continue;
            };
            if !vistos.insert(indice) {
                continue;
            }
            if let Some(actualizada) = AlbumFavorito::desde_album(&albums[indice]) {
                nuevas.push(actualizada);
            }
        }
        if nuevas == antes {
            return false;
        }
        self.entradas = nuevas;
        self.version = self.version.wrapping_add(1);
        true
    }
}

fn album_indice_en(albums: &[Album], album: &Album) -> Option<usize> {
    albums
        .iter()
        .position(|otro| std::ptr::eq(otro, album))
        .or_else(|| {
            albums.iter().position(|otro| {
                album
                    .pistas
                    .first()
                    .zip(otro.pistas.first())
                    .is_some_and(|(a, b)| clave_ruta(&a.ruta) == clave_ruta(&b.ruta))
            })
        })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::coleccion::models::Pista;
    use std::time::Duration;

    fn pista(ruta: &str, titulo: &str, album: &str) -> Pista {
        Pista {
            ruta: PathBuf::from(ruta),
            titulo: titulo.to_string(),
            artista: "Artista".to_string(),
            album: album.to_string(),
            album_artista: "Artista".to_string(),
            album_artista_tag: "Artista".to_string(),
            numero: 1,
            duracion: Duration::from_secs(60),
            agregado: 0,
            anio: None,
            generos: Vec::new(),
            formato: "FLAC".to_string(),
            tasa: None,
            frecuencia: None,
            caratula: None,
            caratula_grande: None,
            tiene_letra: false,
        }
    }

    fn album(titulo: &str, pistas: Vec<Pista>) -> Album {
        Album {
            titulo: titulo.to_string(),
            artista: "Artista".to_string(),
            caratula: None,
            agregado: 0,
            anio: None,
            generos: Vec::new(),
            pistas,
        }
    }

    #[test]
    fn fijar_no_duplica_y_conserva_el_orden_manual() {
        let a = album("A", vec![pista("/m/a.flac", "a", "A")]);
        let b = album("B", vec![pista("/m/b.flac", "b", "B")]);
        let albumes = vec![a.clone(), b.clone()];
        let mut favoritos = FavoritosAlbumes::default();

        assert!(favoritos.fijar(&a, &albumes, 0));
        assert!(!favoritos.fijar(&a, &albumes, 0));
        assert!(favoritos.fijar(&b, &albumes, 0));
        assert_eq!(
            favoritos.entradas().iter().map(|e| e.titulo.as_str()).collect::<Vec<_>>(),
            ["B", "A"]
        );
        assert!(favoritos.mover(0, 2));
        assert_eq!(
            favoritos.entradas().iter().map(|e| e.titulo.as_str()).collect::<Vec<_>>(),
            ["A", "B"]
        );
        assert!(!favoritos.mover(0, 1));
        assert!(favoritos.quitar(0));
        assert_eq!(favoritos.len(), 1);
    }

    #[test]
    fn resolver_sigue_al_ancla_aunque_cambie_el_titulo() {
        let mut a = album("A", vec![pista("/m/a.flac", "a", "A")]);
        let mut favoritos = FavoritosAlbumes::default();
        assert!(favoritos.fijar(&a, std::slice::from_ref(&a), 0));
        a.titulo = "A renombrado".to_string();
        assert_eq!(resolver_indice(&favoritos.entradas()[0], std::slice::from_ref(&a)), Some(0));
    }

    #[test]
    fn depurar_reancla_deduplica_y_quita_huerfanas() {
        let a = album("A", vec![pista("/m/a1.flac", "a1", "A")]);
        let b = album("B", vec![pista("/m/b1.flac", "b1", "B")]);
        let albumes = vec![a.clone(), b.clone()];
        let mut favoritos = FavoritosAlbumes::default();
        assert!(favoritos.fijar(&a, &albumes, 0));
        assert!(favoritos.fijar(&b, &albumes, 1));
        // Una edición de metadatos fusiona ambos en un solo álbum con las dos pistas.
        let fusionado = album(
            "Junto",
            vec![pista("/m/a1.flac", "a1", "Junto"), pista("/m/b1.flac", "b1", "Junto")],
        );
        assert!(favoritos.depurar(std::slice::from_ref(&fusionado)));
        assert_eq!(favoritos.len(), 1);
        assert_eq!(favoritos.entradas()[0].ruta_ancla, PathBuf::from("/m/a1.flac"));
        assert_eq!(favoritos.entradas()[0].titulo, "Junto");
        assert!(favoritos.depurar(&[]));
        assert!(favoritos.entradas().is_empty());
    }
}
