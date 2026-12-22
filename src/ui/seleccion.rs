//! Cursor de teclado y selección múltiple compartidos por las vistas GPUI.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui::{Context, Window};

use crate::coleccion::models::Album;
use crate::ui::raiz::{Raiz, VistaGpui};
use crate::ajustes::CategoriaColeccion;

/// Zona de una lista o cuadrícula con cursor de teclado propio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ZonaLista {
    Albumes,
    Artistas,
    PistasAlbum,
    ArtistaCanciones,
    Canciones,
    Favoritos,
    Lista,
    Listas,
    Cola,
}

/// Posición del cursor de teclado dentro de una zona.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CursorListaGpui {
    pub zona: ZonaLista,
    pub indice: usize,
}

/// Listado del que salió una selección múltiple.
///
/// Se identifica por datos estables (título/artista, nombre o id) para que un
/// reindexado no cambie la selección de lista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AmbitoGpui {
    Album { titulo: String, artista: String },
    Artista(String),
    Favoritos,
    Canciones,
    Lista(u64),
    Cola,
}

impl AmbitoGpui {
    pub(super) fn de_album(album: &Album) -> Self {
        Self::Album {
            titulo: album.titulo.clone(),
            artista: album.artista.clone(),
        }
    }
}

/// Selección múltiple activa: orden de marcado y ancla para `Shift+clic`.
#[derive(Debug, Clone)]
pub(super) struct SeleccionGpui {
    pub ambito: AmbitoGpui,
    pub rutas: Vec<PathBuf>,
    pub ancla: Option<PathBuf>,
}

impl SeleccionGpui {
    pub(super) fn nueva(ambito: AmbitoGpui, ruta: &Path) -> Self {
        let ruta = ruta.to_path_buf();
        Self {
            ambito,
            ancla: Some(ruta.clone()),
            rutas: vec![ruta],
        }
    }

    pub(super) fn contiene(&self, ruta: &Path) -> bool {
        self.rutas.iter().any(|guardada| guardada == ruta)
    }

    /// Alterna una ruta conservando el orden de marcado.
    pub(super) fn alternar(&mut self, ruta: &Path) {
        if let Some(posicion) = self.rutas.iter().position(|guardada| guardada == ruta) {
            self.rutas.remove(posicion);
            if self.ancla.as_deref() == Some(ruta) {
                self.ancla = self.rutas.last().cloned();
            }
        } else {
            self.rutas.push(ruta.to_path_buf());
            if self.ancla.is_none() {
                self.ancla = Some(ruta.to_path_buf());
            }
        }
    }

    /// Marca el rango entre el ancla y `hasta` dentro del orden visible.
    pub(super) fn fijar_rango(&mut self, orden: &[PathBuf], hasta: &Path) {
        let Some(ancla) = self.ancla.as_ref() else {
            self.alternar(hasta);
            self.ancla = Some(hasta.to_path_buf());
            return;
        };
        let Some(desde) = orden.iter().position(|ruta| ruta == ancla) else {
            self.alternar(hasta);
            return;
        };
        let Some(hasta_indice) = orden.iter().position(|ruta| ruta == hasta) else {
            self.alternar(hasta);
            return;
        };
        let (inicio, fin) = if desde <= hasta_indice {
            (desde, hasta_indice)
        } else {
            (hasta_indice, desde)
        };
        for ruta in &orden[inicio..=fin] {
            if !self.contiene(ruta) {
                self.rutas.push(ruta.clone());
            }
        }
    }

    /// Descarta rutas que ya no existen en la colección.
    pub(super) fn retener(&mut self, validas: &HashSet<PathBuf>) {
        self.rutas.retain(|ruta| validas.contains(ruta));
        if self
            .ancla
            .as_ref()
            .is_some_and(|ancla| !validas.contains(ancla))
        {
            self.ancla = self.rutas.last().cloned();
        }
    }
}

/// Índice de fila bajo el puntero durante un arrastre de filas.
///
/// `y_relativo` es la coordenada del puntero respecto al borde superior del
/// área visible de la lista y `offset_y` el desplazamiento actual (negativo al
/// bajar). El resultado queda acotado a `0..total`.
pub(super) fn indice_destino_arrastre(
    y_relativo: f32,
    offset_y: f32,
    alto_fila: f32,
    total: usize,
) -> usize {
    if total <= 1 || alto_fila <= 0.0 || !y_relativo.is_finite() || !offset_y.is_finite() {
        return 0;
    }
    let y = y_relativo - offset_y;
    let fila = (y / alto_fila).floor().max(0.0) as usize;
    fila.min(total - 1)
}

/// Posición nueva del cursor para una tecla de movimiento.
///
/// `columnas` es 1 en listas y el ancho de la cuadrícula en rejillas;
/// `extremo_total` (`Ctrl+Home`/`Ctrl+End`) lleva a los extremos de la zona.
pub(super) fn mover_cursor(
    clave: &str,
    actual: Option<usize>,
    total: usize,
    columnas: usize,
    extremo_total: bool,
) -> Option<usize> {
    const SALTO_PAGINA: usize = 8;
    let columnas = columnas.max(1);
    if total == 0 {
        return None;
    }
    let desde = actual.map_or(0, |indice| indice.min(total - 1));
    if extremo_total {
        return Some(if clave == "home" { 0 } else { total - 1 });
    }
    match clave {
        "down" => Some((desde + columnas).min(total - 1)),
        "up" => Some(if desde >= columnas { desde - columnas } else { desde }),
        "left" => Some(if desde % columnas > 0 { desde - 1 } else { desde }),
        "right" => Some(if desde + 1 < total && (desde + 1) % columnas != 0 {
            desde + 1
        } else {
            desde
        }),
        "home" => Some(if columnas > 1 { desde - desde % columnas } else { 0 }),
        "end" => Some(if columnas > 1 {
            (desde - desde % columnas + columnas - 1).min(total - 1)
        } else {
            total - 1
        }),
        "pagedown" => Some((desde + columnas * SALTO_PAGINA).min(total - 1)),
        "pageup" => Some(desde.saturating_sub(columnas * SALTO_PAGINA)),
        _ => None,
    }
}

impl Raiz {
    pub(super) fn es_cursor(&self, zona: ZonaLista, indice: usize) -> bool {
        self.modo_teclado
            && self
                .cursor_lista
                .as_ref()
                .is_some_and(|cursor| cursor.zona == zona && cursor.indice == indice)
    }

    pub(super) fn cursor_de(&self, zona: ZonaLista) -> Option<usize> {
        self.cursor_lista
            .as_ref()
            .filter(|cursor| cursor.zona == zona)
            .map(|cursor| cursor.indice)
    }

    pub(super) fn hay_seleccion(&self, ambito: &AmbitoGpui) -> bool {
        self.seleccion_lista
            .as_ref()
            .is_some_and(|seleccion| &seleccion.ambito == ambito)
    }

    pub(super) fn esta_seleccionada(&self, ambito: &AmbitoGpui, ruta: &Path) -> bool {
        self.seleccion_lista.as_ref().is_some_and(|seleccion| {
            &seleccion.ambito == ambito && seleccion.contiene(ruta)
        })
    }

    pub(super) fn iniciar_seleccion(
        &mut self,
        ambito: &AmbitoGpui,
        ruta: &Path,
        cx: &mut Context<Self>,
    ) {
        self.seleccion_lista = Some(SeleccionGpui::nueva(ambito.clone(), ruta));
        cx.notify();
    }

    /// Clic en una fila: con selección activa o `Shift` alterna/rango y devuelve
    /// `true` si el clic ya se atendió (no debe reproducir).
    pub(super) fn clic_seleccion(
        &mut self,
        ambito: &AmbitoGpui,
        ruta: &Path,
        orden: &[PathBuf],
        shift: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.busqueda_activa() || !(self.hay_seleccion(ambito) || shift) {
            return false;
        }
        if !self.hay_seleccion(ambito) {
            self.iniciar_seleccion(ambito, ruta, cx);
            return true;
        }
        if shift {
            if let Some(seleccion) = self.seleccion_lista.as_mut() {
                if seleccion.ambito == *ambito {
                    seleccion.fijar_rango(orden, ruta);
                }
            }
        } else {
            self.alternar_seleccion(ambito, ruta, cx);
        }
        if self
            .seleccion_lista
            .as_ref()
            .is_some_and(|seleccion| seleccion.rutas.is_empty())
        {
            self.seleccion_lista = None;
        }
        cx.notify();
        true
    }

    pub(super) fn alternar_seleccion(
        &mut self,
        ambito: &AmbitoGpui,
        ruta: &Path,
        cx: &mut Context<Self>,
    ) {
        let vacia = {
            let Some(seleccion) = self
                .seleccion_lista
                .as_mut()
                .filter(|seleccion| &seleccion.ambito == ambito)
            else {
                return;
            };
            seleccion.alternar(ruta);
            seleccion.rutas.is_empty()
        };
        if vacia {
            self.seleccion_lista = None;
        }
        cx.notify();
    }

    /// Ámbito del listado visible (detalle o categoría principal).
    pub(super) fn ambito_seleccion_actual(&self) -> Option<AmbitoGpui> {
        match &self.vista {
            VistaGpui::Album(indice) => self
                .coleccion
                .albums
                .get(*indice)
                .map(AmbitoGpui::de_album),
            VistaGpui::Artista(artista) => Some(AmbitoGpui::Artista(artista.clone())),
            VistaGpui::Lista(id) => Some(AmbitoGpui::Lista(*id)),
            VistaGpui::Principal => match self.categoria {
                CategoriaColeccion::Favoritos => Some(AmbitoGpui::Favoritos),
                CategoriaColeccion::Canciones => Some(AmbitoGpui::Canciones),
                CategoriaColeccion::ColaActual => Some(AmbitoGpui::Cola),
                _ => None,
            },
        }
    }

    /// Descarta de la selección las rutas que desaparecieron de la colección.
    pub(super) fn retener_seleccion_valida(&mut self) {
        let validas: HashSet<PathBuf> = self
            .coleccion
            .albums
            .iter()
            .flat_map(|album| album.pistas.iter())
            .map(|pista| pista.ruta.clone())
            .collect();
        let vacia = if let Some(seleccion) = self.seleccion_lista.as_mut() {
            seleccion.retener(&validas);
            seleccion.rutas.is_empty()
        } else {
            false
        };
        if vacia {
            self.seleccion_lista = None;
        }
    }

    /// Mantiene el cursor dentro del total visible tras filtrar u ordenar.
    pub(super) fn ajustar_cursor_valido(&mut self) {
        let Some(cursor) = self.cursor_lista.clone() else {
            return;
        };
        let total = match (&self.vista, cursor.zona) {
            (VistaGpui::Principal, ZonaLista::Albumes)
                if self.categoria == CategoriaColeccion::Albumes =>
            {
                Some(self.indices_visibles().len())
            }
            (VistaGpui::Principal, ZonaLista::Artistas)
                if self.categoria == CategoriaColeccion::Artistas =>
            {
                Some(self.artistas_visibles().len())
            }
            (VistaGpui::Principal, ZonaLista::Canciones)
                if self.categoria == CategoriaColeccion::Canciones =>
            {
                Some(self.canciones_visibles().len())
            }
            (VistaGpui::Principal, ZonaLista::Favoritos)
                if self.categoria == CategoriaColeccion::Favoritos =>
            {
                Some(self.favoritos_visibles().len())
            }
            (VistaGpui::Principal, ZonaLista::Cola)
                if self.categoria == CategoriaColeccion::ColaActual =>
            {
                Some(self.cola.pistas().len())
            }
            (VistaGpui::Principal, ZonaLista::Listas)
                if self.categoria == CategoriaColeccion::Listas =>
            {
                Some(self.listas.listas.len())
            }
            (VistaGpui::Album(indice), ZonaLista::PistasAlbum) => self
                .coleccion
                .albums
                .get(*indice)
                .map(|album| self.indices_pistas_album(album).len()),
            (VistaGpui::Artista(artista), ZonaLista::ArtistaCanciones) => {
                Some(self.canciones_de_artista(artista).len())
            }
            (VistaGpui::Lista(id), ZonaLista::Lista) => {
                Some(self.pistas_lista_visibles(*id).len())
            }
            _ => None,
        };
        let Some(total) = total else {
            return;
        };
        if total == 0 {
            self.cursor_lista = None;
        } else if cursor.indice >= total {
            self.cursor_lista = Some(CursorListaGpui {
                zona: cursor.zona,
                indice: 0,
            });
        }
    }

    /// Zona, total y columnas de la lista visible para el teclado.
    pub(super) fn contexto_cursor(&self, window: &Window) -> Option<(ZonaLista, usize, usize)> {
        let ancho_contenido =
            (f32::from(window.viewport_size().width) - self.ancho_lateral).max(1.0);
        match &self.vista {
            VistaGpui::Principal => match self.categoria {
                CategoriaColeccion::Albumes => {
                    let total = self.indices_visibles().len();
                    let ancho = (ancho_contenido - 28.0).max(crate::tema::LADO_PORTADA);
                    let columnas = (((ancho + 14.0)
                        / (crate::tema::LADO_PORTADA + 14.0))
                        .floor() as usize)
                        .max(1);
                    Some((ZonaLista::Albumes, total, columnas))
                }
                CategoriaColeccion::Artistas => {
                    let total = self.artistas_visibles().len();
                    let ancho = (ancho_contenido - 32.0).max(200.0);
                    let columnas = (((ancho + 16.0) / 216.0).floor() as usize).clamp(1, 3);
                    Some((ZonaLista::Artistas, total, columnas))
                }
                CategoriaColeccion::Canciones => {
                    Some((ZonaLista::Canciones, self.canciones_visibles().len(), 1))
                }
                CategoriaColeccion::Favoritos => {
                    Some((ZonaLista::Favoritos, self.favoritos_visibles().len(), 1))
                }
                CategoriaColeccion::ColaActual => {
                    Some((ZonaLista::Cola, self.cola.pistas().len(), 1))
                }
                CategoriaColeccion::Listas => {
                    let total = self.listas.listas.len();
                    let ancho = (ancho_contenido - 32.0).max(200.0);
                    let columnas = (((ancho + 16.0) / 216.0).floor() as usize).clamp(1, 3);
                    Some((ZonaLista::Listas, total, columnas))
                }
            },
            VistaGpui::Album(indice) => {
                let album = self.coleccion.albums.get(*indice)?;
                Some((
                    ZonaLista::PistasAlbum,
                    self.indices_pistas_album(album).len(),
                    1,
                ))
            }
            VistaGpui::Artista(artista) => Some((
                ZonaLista::ArtistaCanciones,
                self.canciones_de_artista(artista).len(),
                1,
            )),
            VistaGpui::Lista(id) => Some((
                ZonaLista::Lista,
                self.pistas_lista_visibles(*id).len(),
                1,
            )),
        }
    }

    /// Pistas visibles de una lista con su índice guardado en `listas.json`.
    pub(super) fn pistas_lista_con_indices(&self, id: u64) -> Vec<(usize, crate::coleccion::models::Pista)> {
        let consulta = self.busqueda.trim().to_lowercase();
        let Some(lista) = self.listas.obtener(id) else {
            return Vec::new();
        };
        lista
            .pistas
            .iter()
            .enumerate()
            .filter_map(|(indice, ruta)| {
                let pista = self.pista_por_ruta_ref(ruta)?;
                let visible = consulta.is_empty()
                    || pista.titulo.to_lowercase().contains(&consulta)
                    || pista.artista.to_lowercase().contains(&consulta)
                    || pista.album.to_lowercase().contains(&consulta);
                visible.then(|| (indice, pista.clone()))
            })
            .collect()
    }

    pub(super) fn pistas_lista_visibles(&self, id: u64) -> Vec<crate::coleccion::models::Pista> {
        self.pistas_lista_con_indices(id)
            .into_iter()
            .map(|(_, pista)| pista)
            .collect()
    }

}

#[cfg(test)]
mod pruebas {
    use super::{AmbitoGpui, SeleccionGpui, indice_destino_arrastre, mover_cursor};
    use std::collections::HashSet;
    use std::path::PathBuf;

    #[test]
    fn el_cursor_recorre_listas_y_cuadriculas() {
        assert_eq!(mover_cursor("down", Some(0), 3, 1, false), Some(1));
        assert_eq!(mover_cursor("up", Some(0), 3, 1, false), Some(0));
        assert_eq!(mover_cursor("home", Some(2), 3, 1, false), Some(0));
        assert_eq!(mover_cursor("end", Some(0), 3, 1, false), Some(2));
        assert_eq!(mover_cursor("right", Some(1), 3, 1, false), Some(1));
        assert_eq!(mover_cursor("right", Some(1), 10, 3, false), Some(2));
        assert_eq!(mover_cursor("right", Some(2), 10, 3, false), Some(2));
        assert_eq!(mover_cursor("down", Some(1), 10, 3, false), Some(4));
        assert_eq!(mover_cursor("down", Some(8), 10, 3, false), Some(9));
        assert_eq!(mover_cursor("end", Some(3), 10, 3, false), Some(5));
        assert_eq!(mover_cursor("home", Some(7), 10, 3, true), Some(0));
        assert_eq!(mover_cursor("end", Some(1), 10, 3, true), Some(9));
        assert_eq!(mover_cursor("down", None, 0, 1, false), None);
        assert_eq!(mover_cursor("a", Some(0), 3, 1, false), None);
        assert_eq!(mover_cursor("pagedown", Some(0), 40, 1, false), Some(8));
    }

    #[test]
    fn la_seleccion_alterna_hace_rango_y_descarta_rutas() {
        let ruta = |n: &str| PathBuf::from(n);
        let ambito = AmbitoGpui::Canciones;
        let mut sel = SeleccionGpui::nueva(ambito.clone(), &ruta("b"));
        assert!(sel.contiene(&ruta("b")));
        sel.fijar_rango(
            &[ruta("a"), ruta("b"), ruta("c"), ruta("d")],
            &ruta("d"),
        );
        assert_eq!(sel.rutas.len(), 3);
        assert!(!sel.contiene(&ruta("a")));
        assert!(sel.contiene(&ruta("d")));
        sel.alternar(&ruta("c"));
        assert!(!sel.contiene(&ruta("c")));
        let validas: HashSet<PathBuf> = [ruta("b"), ruta("d")].into_iter().collect();
        sel.retener(&validas);
        assert_eq!(sel.rutas.len(), 2);
        assert!(sel.contiene(&ruta("b")));
    }

    #[test]
    fn el_destino_del_arrastre_se_acota_por_filas() {
        assert_eq!(indice_destino_arrastre(0.0, 0.0, 52.0, 3), 0);
        assert_eq!(indice_destino_arrastre(-40.0, 0.0, 52.0, 3), 0);
        assert_eq!(indice_destino_arrastre(60.0, 0.0, 52.0, 3), 1);
        assert_eq!(indice_destino_arrastre(130.0, 0.0, 52.0, 3), 2);
        assert_eq!(indice_destino_arrastre(999.0, 0.0, 52.0, 3), 2);
        // Desplazado 52 px: el contenido sube y la fila 60 relativa es la 2.
        assert_eq!(indice_destino_arrastre(60.0, -52.0, 52.0, 5), 2);
        assert_eq!(indice_destino_arrastre(10.0, -52.0, 52.0, 5), 1);
        assert_eq!(indice_destino_arrastre(10.0, 0.0, 52.0, 1), 0);
    }
}
