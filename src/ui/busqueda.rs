//! Búsqueda global con alcance de la vista, caja morfada en el topbar y
//! página de resultados superpuesta sobre el contenedor derecho.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, Context, CursorStyle, Focusable,
    FontWeight, IntoElement, MouseButton, ParentElement, Pixels, Point, SharedString, Styled,
    Window, canvas, div, ease_out_quint, svg, uniform_list,
};
use gpui_base::input::{Input, InputBase};

use crate::ajustes::{OrdenAlbumes, OrdenArtistas, OrdenCanciones, OrdenFavoritos};
use crate::coleccion::models::{Album, Pista};
use crate::comps::controles::BotonPixelado;
use crate::comps::overlays::{
    CajaDespliegue, CajaDespliegueVertical, EsquinaDespliegue, panel_desplegable,
    panel_desplegable_vertical,
};
use crate::comps::pintura::{marco_pixelado, silueta_pixelada};
use crate::comps::scroll::{BarraScroll, RuedaSuave, sombras_scroll_dinamicas_inset};
use crate::comps::tokens::{
    GAP_TITULO_SUBTITULO, INTERLINEADO_FILA, a_diseno, alto_linea, con_alfa, familia_ui,
    panel_traslucido, px, sombra_menu,
};
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_ARTISTAS, RUTA_ICONO_BORRAR_LETRAS, RUTA_ICONO_BUSCAR, RUTA_ICONO_FLECHA_ABAJO,
    RUTA_ICONO_LISTA_REP, RUTA_ICONO_QUITAR, RUTA_ICONO_SELECCIONAR_LLENO,
};
use crate::sesion::OrigenCola;
use crate::tema::{
    ALFA_BARRA_FLOTANTE, ALFA_ICONO_BUSQUEDA, ALTO_BARRA_TITULO,
    ALTO_BUSCADOR, ALTO_INSIGNIA, ALTO_OPCION_SELECTOR_BUSQUEDA, ANCHO_CAJA_BUSQUEDA,
    ANCHO_MAX_LISTA_PISTAS, ANCHO_SELECTOR_BUSQUEDA, DESENFOQUE_BARRA_FLOTANTE,
    DESPLAZAMIENTO_SOMBRA_BUSQUEDA, ESPACIO_L, ESPACIO_M, ESPACIO_S, ICONO_M, ICONO_S,
    LADO_PORTADA_LISTA, MARGEN_RESULTADOS_SOBRE_BARRA, RECORTE_BUSQUEDA, RECORTE_BOTON,
    RADIO_TARJETA, TEXTO_BUSCADOR, TEXTO_M, TEXTO_S,
};
use crate::ui::barra_titulo::texto_categoria;
use crate::ui::caratulas::portada;
use crate::ui::indicador::{
    casilla_seleccion, duracion_fila, estrella, indicador_o_reproducir, marca_cursor_fila,
    resalte_fila, titulo_fila,
};
use crate::ui::menus::OrigenCancion;
use crate::ui::raiz::{Raiz, Vista};
use crate::ui::seleccion::{Ambito, ZonaLista};
use crate::ui::tema::color;
use crate::utils::formatear::duracion;

/// Duración del morph entre el botón de buscar y la caja centrada.
pub(super) const MS_MORPH_BUSQUEDA: u64 = 240;
/// Alto uniforme de las filas de la página de resultados (cabeceras incluidas).
const ALTO_FILA_RESULTADO: f32 = 52.0;
/// Mínimo de caracteres escritos para calcular y mostrar resultados.
const MIN_CARACTERES_RESULTADOS: usize = 2;

pub(super) fn consulta_suficiente_busqueda(consulta: &str) -> bool {
    consulta.trim().chars().count() >= MIN_CARACTERES_RESULTADOS
}

/// Alcance de los resultados según la vista desde la que se abrió la búsqueda.
/// `None` es la búsqueda global (sin chip).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AlcanceBusqueda {
    Albumes,
    Canciones,
    Artistas,
    Listas,
    Favoritos,
    Album(usize),
    Artista(String),
    Lista(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CategoriaResultado {
    Albumes,
    Canciones,
    Artistas,
    Listas,
}

impl CategoriaResultado {
    fn etiqueta(self) -> &'static str {
        match self {
            Self::Albumes => cadena(Clave::CategoriaAlbumes),
            Self::Canciones => cadena(Clave::CategoriaCanciones),
            Self::Artistas => cadena(Clave::CategoriaArtistas),
            Self::Listas => cadena(Clave::CategoriaListas),
        }
    }

    fn indice(self) -> usize {
        match self {
            Self::Albumes => 0,
            Self::Canciones => 1,
            Self::Artistas => 2,
            Self::Listas => 3,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum FilaResultado {
    Cabecera {
        categoria: CategoriaResultado,
        cantidad: usize,
    },
    Album {
        indice: usize,
        titulo: String,
        artista: String,
        caratula: Option<PathBuf>,
    },
    Cancion {
        pista: Pista,
        indice_cancion: usize,
        subresultado: bool,
    },
    Artista {
        nombre: String,
        albumes: usize,
    },
    Lista {
        id: u64,
        nombre: String,
        caratula: Option<PathBuf>,
        cantidad: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClaveResultados {
    consulta: String,
    alcance: Option<AlcanceBusqueda>,
    coleccion: u64,
    favoritos: u64,
    favoritos_albumes: u64,
    idioma: crate::idioma::Idioma,
    carpeta: Option<PathBuf>,
    orden_albumes: OrdenAlbumes,
    invertir_albumes: bool,
    orden_artistas: OrdenArtistas,
    invertir_artistas: bool,
    orden_canciones: OrdenCanciones,
    invertir_canciones: bool,
    orden_favoritos: OrdenFavoritos,
    invertir_favoritos: bool,
}

pub(super) struct CacheResultados {
    clave: ClaveResultados,
    filas: Rc<Vec<FilaResultado>>,
    visibles: RefCell<Option<([bool; 4], Rc<Vec<FilaResultado>>)>>,
    orden_rutas: Rc<Vec<PathBuf>>,
    favoritas: Rc<HashSet<PathBuf>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RectBusqueda {
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CajaMorph {
    pub izquierda: f32,
    pub arriba: f32,
    pub ancho: f32,
    pub alto: f32,
    pub opacidad: f32,
    pub opacidad_caja: f32,
}

fn interpolar(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Aparece desde el centro del topbar (sin elemento de origen) y se recoge
/// de vuelta al centro al cerrar.
fn morph_busqueda(destino: RectBusqueda, progreso: f32, cerrando: bool) -> CajaMorph {
    let t = progreso.clamp(0.0, 1.0);
    let avance = if cerrando { 1.0 - t } else { t };
    let ancho_inicial = (destino.ancho * 0.25).max(1.0);
    let alto_inicial = (destino.alto * 0.6).max(1.0);
    let ancho = interpolar(ancho_inicial, destino.ancho, avance);
    let alto = interpolar(alto_inicial, destino.alto, avance);
    CajaMorph {
        izquierda: destino.x + (destino.ancho - ancho) / 2.0,
        arriba: destino.y + (destino.alto - alto) / 2.0,
        ancho,
        alto,
        opacidad: ((avance - 0.25) / 0.75).clamp(0.0, 1.0),
        opacidad_caja: avance,
    }
}

impl Raiz {
    /// Alcance que corresponde a la vista actual al abrir el buscador.
    pub(super) fn alcance_de_vista_actual(&self) -> Option<AlcanceBusqueda> {
        match &self.vista {
            Vista::Album(indice) => Some(AlcanceBusqueda::Album(*indice)),
            Vista::Artista(nombre) => Some(AlcanceBusqueda::Artista(nombre.clone())),
            Vista::Lista(id) => Some(AlcanceBusqueda::Lista(*id)),
            Vista::Principal => match self.categoria {
                crate::ajustes::CategoriaColeccion::Inicio => None,
                crate::ajustes::CategoriaColeccion::Albumes => Some(AlcanceBusqueda::Albumes),
                crate::ajustes::CategoriaColeccion::Canciones => Some(AlcanceBusqueda::Canciones),
                crate::ajustes::CategoriaColeccion::Artistas => Some(AlcanceBusqueda::Artistas),
                crate::ajustes::CategoriaColeccion::Listas => Some(AlcanceBusqueda::Listas),
                crate::ajustes::CategoriaColeccion::Favoritos => Some(AlcanceBusqueda::Favoritos),
                _ => None,
            },
        }
    }

    pub(super) fn etiqueta_alcance(&self) -> &'static str {
        etiqueta_para_alcance(self.alcance_busqueda.as_ref())
    }

    fn opciones_alcance_busqueda(&self) -> Vec<Option<AlcanceBusqueda>> {
        let mut opciones = vec![None];
        let actual = self.alcance_de_vista_actual();
        if let Some(actual) = actual {
            let opcion = Some(actual);
            if !opciones.contains(&opcion) {
                opciones.push(opcion);
            }
        }
        for categoria in [
            AlcanceBusqueda::Albumes,
            AlcanceBusqueda::Canciones,
            AlcanceBusqueda::Artistas,
            AlcanceBusqueda::Listas,
        ] {
            let opcion = Some(categoria);
            if !opciones.contains(&opcion) {
                opciones.push(opcion);
            }
        }
        opciones
    }

    pub(super) fn alternar_selector_busqueda(&mut self, cx: &mut Context<Self>) {
        if !self.buscador_abierto {
            return;
        }
        self.selector_busqueda_abierto = !self.selector_busqueda_abierto;
        if self.selector_busqueda_abierto {
            let opciones = self.opciones_alcance_busqueda();
            self.indice_selector_busqueda = opciones
                .iter()
                .position(|opcion| *opcion == self.alcance_busqueda)
                .unwrap_or(0);
        }
        self.generacion_selector_busqueda =
            self.generacion_selector_busqueda.wrapping_add(1);
        cx.notify();
    }

    pub(super) fn cerrar_selector_busqueda(&mut self, cx: &mut Context<Self>) {
        if self.selector_busqueda_abierto {
            self.selector_busqueda_abierto = false;
            self.indice_selector_busqueda = 0;
            self.generacion_selector_busqueda =
                self.generacion_selector_busqueda.wrapping_add(1);
            cx.notify();
        }
    }

    pub(super) fn mover_foco_selector_busqueda(
        &mut self,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        let total = self.opciones_alcance_busqueda().len();
        if total == 0 {
            return;
        }
        let actual = self.indice_selector_busqueda.min(total - 1) as isize;
        self.indice_selector_busqueda =
            (actual + delta).rem_euclid(total as isize) as usize;
        cx.notify();
    }

    pub(super) fn confirmar_selector_busqueda(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opciones = self.opciones_alcance_busqueda();
        if let Some(opcion) = opciones
            .get(self.indice_selector_busqueda.min(opciones.len().saturating_sub(1)))
            .cloned()
        {
            self.seleccionar_alcance_busqueda(opcion, window, cx);
        }
    }

    pub(super) fn seleccionar_alcance_busqueda(
        &mut self,
        opcion: Option<AlcanceBusqueda>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selector_busqueda_abierto = false;
        self.indice_selector_busqueda = 0;
        self.generacion_selector_busqueda =
            self.generacion_selector_busqueda.wrapping_add(1);
        if self.alcance_busqueda != opcion {
            self.alcance_busqueda = opcion;
            self.cache_resultados.borrow_mut().take();
            self.resultados_expandidos = [false; 4];
            if self.seleccion_lista.as_ref().is_some_and(|seleccion| {
                seleccion.ambito == Ambito::Resultados
            }) {
                self.seleccion_lista = None;
            }
            self.reiniciar_cursor_resultados();
            self.reiniciar_scroll_resultados();
        }
        self.input_busqueda
            .update(cx, |estado, cx| estado.focus(window, cx));
        cx.notify();
    }

    /// El cursor de teclado sobre resultados pertenece a la capa de búsqueda:
    /// al cambiar consulta/alcance/plegado se abandona para no quedar colgado.
    pub(super) fn reiniciar_cursor_resultados(&mut self) {
        if self
            .cursor_lista
            .as_ref()
            .is_some_and(|cursor| cursor.zona == ZonaLista::Resultados)
        {
            self.cursor_lista = None;
        }
    }

    /// Mantiene la búsqueda abierta al cambiar de vista (p. ej. Atrás en la
    /// barra de título): hereda el alcance de la nueva vista y recalcula.
    pub(super) fn sincronizar_busqueda_con_vista(&mut self, cx: &mut Context<Self>) {
        if !self.buscador_abierto {
            return;
        }
        let nuevo = self.alcance_de_vista_actual();
        if self.alcance_busqueda != nuevo {
            self.alcance_busqueda = nuevo;
            self.cache_resultados.borrow_mut().take();
            self.resultados_expandidos = [false; 4];
            if self.seleccion_lista.as_ref().is_some_and(|seleccion| {
                seleccion.ambito == Ambito::Resultados
            }) {
                self.seleccion_lista = None;
            }
            self.reiniciar_cursor_resultados();
            self.reiniciar_scroll_resultados();
        }
        self.selector_busqueda_abierto = false;
        self.indice_selector_busqueda = 0;
        self.generacion_selector_busqueda =
            self.generacion_selector_busqueda.wrapping_add(1);
        cx.notify();
    }

    pub(super) fn alternar_categoria_resultados(
        &mut self,
        categoria: CategoriaResultado,
        cx: &mut Context<Self>,
    ) {
        let indice = categoria.indice();
        self.resultados_expandidos[indice] = !self.resultados_expandidos[indice];
        self.ajustar_cursor_valido();
        self.reiniciar_scroll_resultados();
        cx.notify();
    }

    pub(super) fn filas_resultados_visibles(&self) -> Rc<Vec<FilaResultado>> {
        let filas = self.resultados_busqueda();
        let expandidas = self.resultados_expandidos;
        if let Some(entrada) = self.cache_resultados.borrow().as_ref()
            && Rc::ptr_eq(&entrada.filas, &filas)
            && let Some((guardadas, visibles)) = entrada.visibles.borrow().as_ref()
            && *guardadas == expandidas
        {
            return Rc::clone(visibles);
        }
        let visibles = Rc::new(filtrar_filas_resultados(&filas, &expandidas));
        if let Some(entrada) = self.cache_resultados.borrow().as_ref()
            && Rc::ptr_eq(&entrada.filas, &filas)
        {
            *entrada.visibles.borrow_mut() = Some((expandidas, Rc::clone(&visibles)));
        }
        visibles
    }

    /// Aplica un cambio del campo de búsqueda. Vaciar el campo nunca cierra
    /// la vista ni cambia el alcance; solo deja la consulta vacía.
    pub(super) fn aplicar_cambio_busqueda(
        &mut self,
        valor: String,
        cx: &mut Context<Self>,
    ) {
        if self.consulta_busqueda == valor {
            return;
        }
        self.consulta_busqueda = valor;
        self.cache_resultados.borrow_mut().take();
        self.resultados_expandidos = [false; 4];
        self.selector_busqueda_abierto = false;
        self.indice_selector_busqueda = 0;
        if self.seleccion_lista.as_ref().is_some_and(|seleccion| {
            seleccion.ambito == Ambito::Resultados
        }) {
            self.seleccion_lista = None;
        }
        self.reiniciar_cursor_resultados();
        self.reiniciar_scroll_resultados();
        cx.notify();
    }

    /// Botón de borrar todo: limpia el texto y deja la vista abierta con el
    /// mismo alcance.
    pub(super) fn limpiar_busqueda_boton(&mut self, cx: &mut Context<Self>) {
        self.consulta_busqueda.clear();
        self.cache_resultados.borrow_mut().take();
        self.resultados_expandidos = [false; 4];
        self.selector_busqueda_abierto = false;
        self.indice_selector_busqueda = 0;
        if self.seleccion_lista.as_ref().is_some_and(|seleccion| {
            seleccion.ambito == Ambito::Resultados
        }) {
            self.seleccion_lista = None;
        }
        self.reiniciar_cursor_resultados();
        self.reiniciar_scroll_resultados();
        cx.notify();
    }

    pub(super) fn reiniciar_scroll_resultados(&self) {
        let base = self.handle_resultados.0.borrow().base_handle.clone();
        base.set_offset(gpui::point(gpui::px(0.0), gpui::px(0.0)));
    }

    fn calcular_resultados(
        &self,
        consulta: &str,
        alcance: Option<&AlcanceBusqueda>,
    ) -> Vec<FilaResultado> {
        if !consulta_suficiente_busqueda(consulta) {
            return Vec::new();
        }
        let mostrar_albumes = matches!(alcance, None | Some(AlcanceBusqueda::Albumes));
        let mostrar_canciones = matches!(
            alcance,
            None | Some(
                AlcanceBusqueda::Canciones
                    | AlcanceBusqueda::Favoritos
                    | AlcanceBusqueda::Album(_)
                    | AlcanceBusqueda::Artista(_)
                    | AlcanceBusqueda::Lista(_)
            )
        );
        let mostrar_artistas = matches!(alcance, None | Some(AlcanceBusqueda::Artistas));
        let mostrar_listas = matches!(alcance, None | Some(AlcanceBusqueda::Listas));
        // Con el alcance dedicado a una sola categoría de entidades, cada
        // álbum/artista/lista muestra además las canciones que coinciden dentro.
        let subresultados = matches!(
            alcance,
            Some(
                AlcanceBusqueda::Albumes
                    | AlcanceBusqueda::Artistas
                    | AlcanceBusqueda::Listas
            )
        );
        let necesita_rutas = matches!(alcance, Some(AlcanceBusqueda::Lista(_)))
            || (mostrar_listas && !self.listas.listas.is_empty());
        let por_ruta: HashMap<&Path, &Pista> = if necesita_rutas {
            self.coleccion
                .albums
                .iter()
                .flat_map(|album| album.pistas.iter())
                .map(|pista| (pista.ruta.as_path(), pista))
                .collect()
        } else {
            HashMap::new()
        };
        let mut siguiente_indice_cancion = 0usize;

        let mut filas = Vec::new();

        if mostrar_albumes {
            let mut indices = Vec::new();
            let mut vistos = HashSet::new();
            for (_, indice) in self.albumes_favoritos_visibles().iter() {
                if vistos.insert(*indice)
                    && let Some(album) = self.coleccion.albums.get(*indice)
                    && album_coincide(album, consulta, |ruta| self.en_carpeta_filtro(ruta))
                {
                    indices.push(*indice);
                }
            }
            for indice in self.indices_visibles().iter() {
                if vistos.insert(*indice)
                    && let Some(album) = self.coleccion.albums.get(*indice)
                    && album_coincide(album, consulta, |ruta| self.en_carpeta_filtro(ruta))
                {
                    indices.push(*indice);
                }
            }
            let mut items = Vec::new();
            let mut cantidad_padres = 0;
            for indice in indices {
                let Some(album) = self.coleccion.albums.get(indice) else {
                    continue;
                };
                items.push(FilaResultado::Album {
                    indice,
                    titulo: album.titulo.clone(),
                    artista: album.artista.clone(),
                    caratula: album.caratula.clone(),
                });
                cantidad_padres += 1;
                if subresultados {
                    for indice_pista in self.indices_pistas_album(album) {
                        let Some(pista) = album.pistas.get(indice_pista) else {
                            continue;
                        };
                        // Solo canciones cuyo propio título coincide: buscar el
                        // nombre del álbum no despliega todas sus pistas.
                        if !coincide_texto(&pista.titulo, consulta) {
                            continue;
                        }
                        let indice_cancion = siguiente_indice_cancion;
                        siguiente_indice_cancion += 1;
                        items.push(FilaResultado::Cancion {
                            pista: pista.clone(),
                            indice_cancion,
                            subresultado: true,
                        });
                    }
                }
            }
            if !items.is_empty() {
                filas.push(FilaResultado::Cabecera {
                    categoria: CategoriaResultado::Albumes,
                    cantidad: cantidad_padres,
                });
                filas.extend(items);
            }
        }

        if mostrar_canciones {
            let mut items: Vec<FilaResultado> = Vec::new();
            let mut agregar = |pista: &Pista| {
                let indice_cancion = siguiente_indice_cancion;
                siguiente_indice_cancion += 1;
                items.push(FilaResultado::Cancion {
                    pista: pista.clone(),
                    indice_cancion,
                    subresultado: false,
                });
            };
            match alcance {
                Some(AlcanceBusqueda::Favoritos) => {
                    let base = self.favoritos_visibles();
                    for pista in base.iter() {
                        if self.en_carpeta_filtro(&pista.ruta)
                            && pista_coincide(pista, consulta)
                        {
                            agregar(pista);
                        }
                    }
                }
                Some(AlcanceBusqueda::Album(indice)) => {
                    if let Some(album) = self.coleccion.albums.get(*indice) {
                        for indice_pista in self.indices_pistas_album(album) {
                            let Some(pista) = album.pistas.get(indice_pista) else {
                                continue;
                            };
                            if self.en_carpeta_filtro(&pista.ruta)
                                && pista_coincide(pista, consulta)
                            {
                                agregar(pista);
                            }
                        }
                    }
                }
                Some(AlcanceBusqueda::Artista(nombre)) => {
                    let base = self.canciones_de_artista(nombre);
                    for pista in &base {
                        if self.en_carpeta_filtro(&pista.ruta)
                            && pista_coincide(pista, consulta)
                        {
                            agregar(pista);
                        }
                    }
                }
                Some(AlcanceBusqueda::Lista(id)) => {
                    if let Some(lista) = self.listas.obtener(*id) {
                        for ruta in &lista.pistas {
                            let Some(pista) = por_ruta.get(ruta.as_path()).copied() else {
                                continue;
                            };
                            if self.en_carpeta_filtro(&pista.ruta)
                                && pista_coincide(pista, consulta)
                            {
                                agregar(pista);
                            }
                        }
                    }
                }
                _ => {
                    let base = self.canciones_visibles();
                    for pista in base.iter() {
                        if self.en_carpeta_filtro(&pista.ruta)
                            && pista_coincide(pista, consulta)
                        {
                            agregar(pista);
                        }
                    }
                }
            }
            drop(agregar);
            if !items.is_empty() {
                filas.push(FilaResultado::Cabecera {
                    categoria: CategoriaResultado::Canciones,
                    cantidad: items.len(),
                });
                filas.extend(items);
            }
        }

        if mostrar_artistas {
            let artistas: Vec<(String, usize)> = self
                .artistas_visibles()
                .iter()
                .filter(|(nombre, _, _)| artista_coincide(nombre, consulta))
                .map(|(nombre, pistas, _)| (nombre.clone(), *pistas))
                .collect();
            let mut items = Vec::new();
            let mut cantidad_padres = 0;
            for (nombre, albumes) in artistas {
                items.push(FilaResultado::Artista {
                    nombre: nombre.clone(),
                    albumes,
                });
                cantidad_padres += 1;
                if subresultados {
                    for pista in self.canciones_de_artista(&nombre) {
                        if !self.en_carpeta_filtro(&pista.ruta)
                            || !coincide_texto(&pista.titulo, consulta)
                        {
                            continue;
                        }
                        let indice_cancion = siguiente_indice_cancion;
                        siguiente_indice_cancion += 1;
                        items.push(FilaResultado::Cancion {
                            pista,
                            indice_cancion,
                            subresultado: true,
                        });
                    }
                }
            }
            if !items.is_empty() {
                filas.push(FilaResultado::Cabecera {
                    categoria: CategoriaResultado::Artistas,
                    cantidad: cantidad_padres,
                });
                filas.extend(items);
            }
        }

        if mostrar_listas {
            let mut items = Vec::new();
            let mut cantidad_padres = 0;
            for lista in &self.listas.listas {
                if self.carpeta_filtro.is_some()
                    && !lista
                        .pistas
                        .iter()
                        .any(|ruta| self.en_carpeta_filtro(ruta))
                {
                    continue;
                }
                if !coincide_texto(&lista.nombre, consulta) {
                    continue;
                }
                let cantidad = lista
                    .pistas
                    .iter()
                    .filter(|ruta| {
                        por_ruta.contains_key(ruta.as_path())
                            && self.en_carpeta_filtro(ruta)
                    })
                    .count();
                items.push(FilaResultado::Lista {
                    id: lista.id,
                    nombre: lista.nombre.clone(),
                    caratula: lista.caratula_ruta(),
                    cantidad,
                });
                cantidad_padres += 1;
                if subresultados {
                    for ruta in &lista.pistas {
                        let Some(pista) = por_ruta.get(ruta.as_path()).copied() else {
                            continue;
                        };
                        if !self.en_carpeta_filtro(&pista.ruta)
                            || !pista_coincide(pista, consulta)
                        {
                            continue;
                        }
                        let indice_cancion = siguiente_indice_cancion;
                        siguiente_indice_cancion += 1;
                        items.push(FilaResultado::Cancion {
                            pista: pista.clone(),
                            indice_cancion,
                            subresultado: true,
                        });
                    }
                }
            }
            if !items.is_empty() {
                filas.push(FilaResultado::Cabecera {
                    categoria: CategoriaResultado::Listas,
                    cantidad: cantidad_padres,
                });
                filas.extend(items);
            }
        }

        filas
    }

    pub(super) fn resultados_busqueda(&self) -> Rc<Vec<FilaResultado>> {
        let consulta = self.consulta_busqueda.trim().to_lowercase();
        let clave = ClaveResultados {
            consulta: consulta.clone(),
            alcance: self.alcance_busqueda.clone(),
            coleccion: self.revision_coleccion,
            favoritos: self.favoritos.version(),
            favoritos_albumes: self.favoritos_albumes.version(),
            idioma: crate::idioma::actual(),
            carpeta: self.carpeta_filtro.clone(),
            orden_albumes: self.ajustes.orden_albumes,
            invertir_albumes: self.ajustes.invertir_albumes,
            orden_artistas: self.ajustes.orden_artistas,
            invertir_artistas: self.ajustes.invertir_artistas,
            orden_canciones: self.ajustes.orden_canciones,
            invertir_canciones: self.ajustes.invertir_canciones,
            orden_favoritos: self.ajustes.orden_favoritos,
            invertir_favoritos: self.ajustes.invertir_favoritos,
        };
        if let Some(entrada) = self.cache_resultados.borrow().as_ref()
            && entrada.clave == clave
        {
            return Rc::clone(&entrada.filas);
        }
        let filas = Rc::new(self.calcular_resultados(&consulta, self.alcance_busqueda.as_ref()));
        let orden_rutas = Rc::new(
            filas
                .iter()
                .filter_map(|fila| match fila {
                    FilaResultado::Cancion { pista, .. } => Some(pista.ruta.clone()),
                    _ => None,
                })
                .collect(),
        );
        let favoritas = Rc::new(self.favoritos.rutas().iter().cloned().collect());
        *self.cache_resultados.borrow_mut() = Some(CacheResultados {
            clave,
            filas: Rc::clone(&filas),
            visibles: RefCell::new(None),
            orden_rutas,
            favoritas,
        });
        filas
    }

    pub(super) fn datos_cache_resultados(
        &self,
    ) -> (Rc<Vec<PathBuf>>, Rc<HashSet<PathBuf>>) {
        let _ = self.resultados_busqueda();
        let cache = self.cache_resultados.borrow();
        if let Some(entrada) = cache.as_ref() {
            (Rc::clone(&entrada.orden_rutas), Rc::clone(&entrada.favoritas))
        } else {
            (Rc::new(Vec::new()), Rc::new(HashSet::new()))
        }
    }

    pub(super) fn activar_resultado_album(
        &mut self,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.abrir_album_sin_transicion(indice, cx);
        self.cerrar_buscador(window, cx);
    }

    pub(super) fn activar_resultado_artista(
        &mut self,
        nombre: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.abrir_artista(nombre, cx);
        self.cerrar_buscador(window, cx);
    }

    pub(super) fn activar_resultado_lista(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.abrir_lista(id, cx);
        self.cerrar_buscador(window, cx);
    }

    pub(super) fn activar_resultado_cancion(
        &mut self,
        indice_cancion: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        let todas: Vec<Pista> = self
            .resultados_busqueda()
            .iter()
            .filter_map(|fila| match fila {
                FilaResultado::Cancion { pista, .. } => Some(pista.clone()),
                _ => None,
            })
            .collect();
        let Some(elegida) = todas.get(indice_cancion).map(|pista| pista.ruta.clone())
        else {
            return;
        };
        // La cola de resultados no repite canciones aunque el listado tenga
        // rutas duplicadas; se conserva el orden de la página.
        let mut vistas = HashSet::new();
        let mut pistas = Vec::with_capacity(todas.len());
        let mut posicion = None;
        for pista in todas {
            if !vistas.insert(pista.ruta.clone()) {
                continue;
            }
            if pista.ruta == elegida {
                posicion = Some(pistas.len());
            }
            pistas.push(pista);
        }
        let Some(posicion) = posicion else {
            return;
        };
        self.origen_cola = OrigenCola::Busqueda;
        self.cola = crate::play::cola::Cola::nueva(pistas);
        self.cola.ir_a(posicion);
        self.reproducir_cola_actual(cx);
        self.cerrar_buscador(window, cx);
    }

    fn rects_busqueda(&self, window: &Window) -> (RectBusqueda, f32, f32) {
        let bounds = self.bounds_contenedor_derecha.get();
        let (ancho, alto) = if bounds.size.width > px(0.0)
            && bounds.size.height > px(0.0)
        {
            (
                a_diseno(f32::from(bounds.size.width)),
                a_diseno(f32::from(bounds.size.height)),
            )
        } else {
            let vw = a_diseno(f32::from(window.viewport_size().width));
            let vh = a_diseno(f32::from(window.viewport_size().height));
            ((vw - self.ancho_lateral).max(1.0), vh)
        };
        let ancho_caja = ANCHO_CAJA_BUSQUEDA
            .min((ancho - 2.0 * ESPACIO_L).max(120.0))
            .max(120.0);
        let alto_caja = ALTO_BUSCADOR;
        let destino = RectBusqueda {
            x: (ancho - ancho_caja) / 2.0,
            y: (ALTO_BARRA_TITULO - alto_caja) / 2.0,
            ancho: ancho_caja,
            alto: alto_caja,
        };
        (destino, ancho, alto)
    }

    pub(super) fn render_busqueda(
        &mut self,
        paleta: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let captura = Rc::clone(&self.bounds_contenedor_derecha);
        let capa_bounds = div().absolute().top_0().left_0().size_full().child(
            canvas(
                move |bounds, _, _| captura.set(bounds),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        );
        if !self.buscador_abierto && !self.buscador_cerrando {
            return capa_bounds.into_any_element();
        }

        crate::comps::campo::fijar_seleccion_input(
            &self.input_busqueda,
            color(paleta.acento),
            cx,
        );
        let (destino, ancho, alto) = self.rects_busqueda(window);
        let generacion = self.generacion_buscador;
        let cerrando = self.buscador_cerrando;
        let duracion = if cx.reduce_motion() {
            Duration::from_millis(1)
        } else {
            Duration::from_millis(MS_MORPH_BUSQUEDA)
        };
        let debil = cx.entity().downgrade();
        let contenido = self.render_caja_contenido(paleta, debil, window, cx);
        let fondo_caja = con_alfa(paleta.panel, ALFA_BARRA_FLOTANTE);
        let borde_caja = color(paleta.acento);
        let sombra_caja = con_alfa(0x000000, if crate::tema::oscuro_activo() { 0x88 } else { 0x40 });

        let contenido_animado = div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(contenido)
            .with_animation(
                SharedString::from(format!("contenido_busqueda_{generacion}")),
                Animation::new(duracion).with_easing(ease_out_quint()),
                move |el, progreso| {
                    let caja = morph_busqueda(destino, progreso, cerrando);
                    el.opacity(caja.opacidad)
                },
            );

        let bounds_caja = Rc::clone(&self.bounds_caja_busqueda);
        let caja = div()
            .absolute()
            .occlude()
            .with_animation(
                SharedString::from(format!("morph_busqueda_{generacion}")),
                Animation::new(duracion).with_easing(ease_out_quint()),
                move |el, progreso| {
                    let caja = morph_busqueda(destino, progreso, cerrando);
                    el.left(px(caja.izquierda))
                        .top(px(caja.arriba))
                        .w(px(caja.ancho))
                        .h(px(caja.alto))
                        .opacity(caja.opacidad_caja)
                },
            )
            .child(
                div()
                    .absolute()
                    .top(px(DESPLAZAMIENTO_SOMBRA_BUSQUEDA))
                    .left(px(DESPLAZAMIENTO_SOMBRA_BUSQUEDA))
                    .w_full()
                    .h_full()
                    .child(silueta_pixelada(sombra_caja, RECORTE_BUSQUEDA)),
            )
            .child(silueta_pixelada(fondo_caja, RECORTE_BUSQUEDA))
            .child(marco_pixelado(borde_caja, RECORTE_BUSQUEDA, 1.0))
            .child(contenido_animado)
            .child(
                canvas(
                    move |rect, _, _| bounds_caja.set(rect),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );

        let panel = if consulta_suficiente_busqueda(&self.consulta_busqueda) {
            let panel_ancho = (ancho - 2.0 * ESPACIO_L)
                .max(120.0)
                .min(ANCHO_MAX_LISTA_PISTAS);
            let panel_x = (ancho - panel_ancho) / 2.0;
            let panel_arriba = ALTO_BARRA_TITULO + ESPACIO_S;
            let reserva = crate::ui::reproductor::barra_play::espacio_barra_play(
                self.factor_seek.get(),
            ) + MARGEN_RESULTADOS_SOBRE_BARRA;
            let panel_max = (alto - panel_arriba - reserva)
                .max(ALTO_FILA_RESULTADO + 2.0);
            let filas = self.filas_resultados_visibles().len();
            let alto_contenido = if filas == 0 {
                ALTO_FILA_RESULTADO * 2.0
            } else {
                filas as f32 * ALTO_FILA_RESULTADO + 2.0
            };
            let panel_alto = alto_contenido.min(panel_max);
            Some(self.render_panel_resultados(
                paleta,
                generacion,
                cerrando,
                panel_x,
                panel_arriba,
                panel_ancho,
                panel_alto,
                window,
                cx,
            ))
        } else {
            None
        };

        // Sin velo que tape la vista: el clic fuera cierra en captura y sigue
        // hasta el elemento de debajo (hover, clic y rueda normales).
        let selector = self.render_selector_alcance(paleta, ancho, window, cx);
        let mut capa = capa_bounds.child(caja);
        if let Some(panel) = panel {
            capa = capa.child(panel);
        }
        if let Some(selector) = selector {
            capa = capa.child(selector);
        }
        capa.into_any_element()
    }

    fn render_selector_alcance(
        &self,
        paleta: PaletaAlbum,
        ancho: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.selector_busqueda_abierto || !self.buscador_abierto {
            return None;
        }
        let opciones = self.opciones_alcance_busqueda();
        let actual = self.alcance_busqueda.clone();
        let bounds = self.bounds_chip_busqueda.get();
        let contenedor = self.bounds_contenedor_derecha.get();
        let (cx0, cy0) = if contenedor.size.width > px(0.0)
            && contenedor.size.height > px(0.0)
        {
            (
                a_diseno(f32::from(contenedor.origin.x)),
                a_diseno(f32::from(contenedor.origin.y)),
            )
        } else {
            (self.ancho_lateral, 0.0)
        };
        let (izquierda, arriba) = if bounds.size.width > px(0.0)
            && bounds.size.height > px(0.0)
        {
            (
                a_diseno(f32::from(bounds.origin.x)) - cx0,
                a_diseno(f32::from(bounds.origin.y + bounds.size.height)) - cy0
                    + ESPACIO_S / 2.0,
            )
        } else {
            (
                (ancho - ANCHO_SELECTOR_BUSQUEDA) / 2.0,
                ALTO_BARRA_TITULO - ESPACIO_S,
            )
        };
        let izquierda = izquierda.clamp(
            ESPACIO_S,
            (ancho - ANCHO_SELECTOR_BUSQUEDA - ESPACIO_S).max(ESPACIO_S),
        );
        let acento = color(paleta.acento);
        let color_texto = color(paleta.texto);
        let hover = color(paleta.hover());
        let debil = cx.entity().downgrade();
        let filas: Vec<AnyElement> = opciones
            .iter()
            .enumerate()
            .map(|(indice, opcion)| {
                let activa = &actual == opcion;
                let etiqueta = etiqueta_para_alcance(opcion.as_ref());
                let debil_click = debil.clone();
                let opcion_click = opcion.clone();
                let mut fila = div()
                    .id(SharedString::from(format!("selector_alcance_{indice}")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .flex_shrink_0()
                    .h(px(ALTO_OPCION_SELECTOR_BUSQUEDA))
                    .px(px(ESPACIO_S))
                    .gap(px(ESPACIO_S))
                    .rounded(px(4.0))
                    .text_size(px(TEXTO_M))
                    .font_family(familia_ui())
                    .text_color(if activa { acento } else { color_texto })
                    .hover(move |estilo| estilo.bg(hover))
                    .child(div().min_w(px(0.0)).truncate().child(etiqueta));
                if activa {
                    fila = fila.child(
                        svg()
                            .path(RUTA_ICONO_SELECCIONAR_LLENO)
                            .size(px(ICONO_M))
                            .text_color(acento),
                    );
                }
                fila.on_click(move |_, window, cx| {
                    debil_click
                        .update(cx, |this, cx| {
                            this.seleccionar_alcance_busqueda(
                                opcion_click.clone(),
                                window,
                                cx,
                            );
                        })
                        .ok();
                })
                .into_any_element()
            })
            .collect();
        let alto_estimado = opciones.len() as f32 * ALTO_OPCION_SELECTOR_BUSQUEDA
            + 2.0 * ESPACIO_S
            + 2.0;
        let contenido = div()
            .id("selector_alcance_panel")
            .flex()
            .flex_col()
            .w(px(ANCHO_SELECTOR_BUSQUEDA - 2.0))
            .px(px(ESPACIO_S))
            .py(px(ESPACIO_S))
            .children(filas);
        let bounds_selector = Rc::clone(&self.bounds_selector_busqueda);
        let panel = div()
            .occlude()
            .absolute()
            .rounded(px(6.0))
            .border_1()
            .border_color(color(paleta.borde))
            .bg(color(paleta.panel_menu()))
            .shadow(sombra_menu())
            .child(contenido)
            .child(
                canvas(
                    move |rect, _, _| bounds_selector.set(rect),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        Some(panel_desplegable(
            panel,
            "selector_alcance_busqueda",
            "selector_alcance_busqueda",
            self.generacion_selector_busqueda,
            false,
            CajaDespliegue {
                izquierda,
                arriba,
                ancho: ANCHO_SELECTOR_BUSQUEDA,
                alto_estimado,
                borde: 1.0,
                esquina: EsquinaDespliegue::ArribaIzquierda,
            },
            window,
            cx,
        ))
    }

    fn render_caja_contenido(
        &mut self,
        paleta: PaletaAlbum,
        debil: gpui::WeakEntity<Raiz>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let input_clic = self.input_busqueda.clone();
        let debil_limpiar = debil.clone();
        let input_limpiar = self.input_busqueda.clone();
        let busqueda_vacia = self.consulta_busqueda.is_empty();
        let color_lupa = con_alfa(
            crate::tema::anillo_foco(),
            ALFA_ICONO_BUSQUEDA,
        );
        let color_texto = color(if busqueda_vacia {
            paleta.texto
        } else {
            paleta.acento
        });
        let debil_cerrar = debil.clone();
        let foco_chip = self.foco_chip_busqueda.clone();
        let foco_limpiar = self.foco_limpiar_busqueda.clone();
        let foco_cerrar = self.foco_cerrar_busqueda.clone();
        let chip_enfocado =
            crate::comps::foco::anillo_visible(Some(&self.foco_chip_busqueda), window);
        let bounds_chip = Rc::clone(&self.bounds_chip_busqueda);
        let mut chip = div()
            .id("chip_alcance_busqueda")
            .relative()
            .occlude()
            .track_focus(&self.foco_chip_busqueda)
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .h(px(ALTO_INSIGNIA))
            .px(px(ESPACIO_S))
            .gap(px(ESPACIO_S / 2.0))
            .text_color(color(paleta.sobre_acento))
            .text_size(px(TEXTO_S))
            .font_family(familia_ui())
            .font_weight(FontWeight::MEDIUM)
            .child(silueta_pixelada(color(paleta.acento), RECORTE_BOTON))
            .child(self.etiqueta_alcance())
            .child(
                svg()
                    .path(RUTA_ICONO_FLECHA_ABAJO)
                    .size(px(ICONO_S))
                    .text_color(color(paleta.sobre_acento)),
            )
            .on_click({
                let debil_click = debil.clone();
                move |_, window, cx| {
                    foco_chip.focus(window, cx);
                    debil_click
                        .update(cx, |this, cx| this.alternar_selector_busqueda(cx))
                        .ok();
                }
            });
        if chip_enfocado {
            chip = chip.child(crate::comps::pintura::anillo_foco_pixelado(RECORTE_BOTON));
        }

        let mut campo = div()
            .relative()
            .flex()
            .items_center()
            .h_full()
            .w_full()
            .min_w(px(0.0))
            .px(px(ESPACIO_S))
            .gap(px(ESPACIO_S))
            .child(
                svg()
                    .path(RUTA_ICONO_BUSCAR)
                    .size(px(ICONO_M))
                    .flex_shrink_0()
                    .text_color(color_lupa),
            )
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .on_children_prepainted(move |bounds, _, _| {
                        if let Some(bounds) = bounds.first() {
                            bounds_chip.set(*bounds);
                        }
                    })
                    .child(chip),
            );
        let mut zona_texto = div()
            .relative()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .cursor(CursorStyle::IBeam)
            .text_size(px(TEXTO_BUSCADOR))
            .text_color(color_texto);
        if busqueda_vacia {
            zona_texto = zona_texto.child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .text_size(px(TEXTO_BUSCADOR))
                    .text_color(color_lupa)
                    .font_family(familia_ui())
                    .child(cadena(Clave::BuscarAqui)),
            );
        }
        zona_texto = zona_texto.child(
            InputBase::new("buscador-campo")
                .flex()
                .items_center()
                .flex_1()
                .min_w(px(0.0))
                .h(px(ALTO_BUSCADOR))
                .text_size(px(TEXTO_BUSCADOR))
                .text_color(color_texto)
                .font_family(familia_ui())
                .aria_label(cadena(Clave::BuscarAqui))
                .child(Input::new(&self.input_busqueda)),
        );
        campo = campo.child(zona_texto);
        if !busqueda_vacia {
            let boton_x = BotonPixelado::nuevo(
                "limpiar_busqueda",
                RUTA_ICONO_BORRAR_LETRAS,
                false,
                move |_, window, cx| {
                    input_limpiar.update(cx, |estado, cx| {
                        estado.set_value("", window, cx);
                        estado.focus(window, cx);
                    });
                    debil_limpiar
                        .update(cx, |this, cx| this.limpiar_busqueda_boton(cx))
                        .ok();
                },
            )
            .pequeno()
            .glifo(ICONO_M)
            .paleta(paleta)
            .foco(foco_limpiar)
            .etiqueta(cadena(Clave::ComunQuitarBusqueda));
            campo = campo.child(boton_x);
        }
        let boton_cerrar = BotonPixelado::nuevo(
            "cerrar_busqueda",
            RUTA_ICONO_QUITAR,
            false,
            move |_, window, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.cerrar_buscador(window, cx))
                    .ok();
            },
        )
        .pequeno()
        .glifo(ICONO_M)
        .paleta(paleta)
        .foco(foco_cerrar)
        .etiqueta(cadena(Clave::ComunCerrar));
        campo = campo.child(boton_cerrar);
        campo = campo.on_mouse_down(MouseButton::Left, move |_, window, cx| {
            input_clic.update(cx, |estado, cx| estado.focus(window, cx));
        });
        campo.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_panel_resultados(
        &mut self,
        paleta: PaletaAlbum,
        generacion: u64,
        cerrando: bool,
        izquierda: f32,
        arriba: f32,
        ancho: f32,
        alto: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filas_visibles = self.filas_resultados_visibles();
        let expandidas = self.resultados_expandidos;
        let total = filas_visibles.len();
        let filas: Rc<Vec<FilaResultado>> = filas_visibles;
        let (orden_rutas, favoritas) = self.datos_cache_resultados();
        let modo_seleccion = self.hay_seleccion(&Ambito::Resultados);
        let seleccionadas: Arc<HashSet<PathBuf>> = Arc::new(
            self.seleccion_lista
                .as_ref()
                .filter(|seleccion| seleccion.ambito == Ambito::Resultados)
                .map(|seleccion| seleccion.rutas.iter().cloned().collect())
                .unwrap_or_default(),
        );
        let actual = self.cola.actual().map(|pista| pista.ruta.clone());
        let reproduciendo = self.reproduciendo;
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let hover_fila = color(paleta.hover_fila());
        let panel_alt = color(paleta.panel_alt);
        let debil = cx.entity().downgrade();
        let base_scroll = self.handle_resultados.0.borrow().base_handle.clone();
        let cursor_filas = self.cursor_lista.clone();
        let celda_cursor = Rc::clone(&self.bounds_fila_cursor);
        let varias_categorias = hay_varias_categorias_resultados(filas.as_slice());
        let fondo_panel = panel_traslucido(ALFA_BARRA_FLOTANTE);

        let contenido: AnyElement = if total == 0 {
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .w_full()
                .text_size(px(TEXTO_M))
                .text_color(color_tenue)
                .font_family(familia_ui())
                .child(cadena(Clave::ComunSinResultados))
                .into_any_element()
        } else {
            let debil_filas = debil.clone();
            let filas_filas = Rc::clone(&filas);
            let seleccionadas_filas = Arc::clone(&seleccionadas);
            let favoritas_filas = Rc::clone(&favoritas);
            let orden_filas = Rc::clone(&orden_rutas);
            let lista = uniform_list(
                "resultados-busqueda",
                total,
                move |rango, _, _| {
                    rango
                        .map(|indice| {
                            let fila = &filas_filas[indice];
                            let es_cursor = cursor_filas.as_ref().is_some_and(|cursor| {
                                cursor.zona == ZonaLista::Resultados
                                    && cursor.indice == indice
                            });
                            match fila {
                                FilaResultado::Cabecera { categoria, cantidad } => {
                                    let categoria = *categoria;
                                    let cantidad = *cantidad;
                                    let acordeon = varias_categorias && cantidad > 6;
                                    let expandida = expandidas[categoria.indice()];
                                    let debil_cabecera = debil_filas.clone();
                                    let id_cabecera = SharedString::from(format!(
                                        "resultado-cabecera-{indice}"
                                    ));
                                    let mut cabecera = div()
                                        .group(id_cabecera.clone())
                                        .id(id_cabecera.clone())
                                        .relative()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .w_full()
                                        .h(px(ALTO_FILA_RESULTADO))
                                        .px(px(ESPACIO_M))
                                        .gap(px(ESPACIO_S))
                                        .text_size(px(TEXTO_S))
                                        .font_family(familia_ui())
                                        .child(resalte_fila(
                                            id_cabecera,
                                            hover_fila,
                                            es_cursor,
                                        ))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .min_w(px(0.0))
                                                .gap(px(ESPACIO_S))
                                                .when(acordeon, |el| {
                                                    let flecha = svg()
                                                        .path(RUTA_ICONO_FLECHA_ABAJO)
                                                        .size(px(ICONO_S))
                                                        .text_color(acento);
                                                    let flecha = if expandida {
                                                        flecha.into_any_element()
                                                    } else {
                                                        flecha
                                                            .with_transformation(
                                                                gpui::Transformation::rotate(
                                                                    gpui::radians(
                                                                        -std::f32::consts::FRAC_PI_2,
                                                                    ),
                                                                ),
                                                            )
                                                            .into_any_element()
                                                    };
                                                    el.child(flecha)
                                                })
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(acento)
                                                        .child(categoria.etiqueta()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_color(color_tenue)
                                                .child(cantidad.to_string()),
                                        );
                                    if acordeon {
                                        cabecera = cabecera.on_click(move |_, _, cx| {
                                            debil_cabecera
                                                .update(cx, |this, cx| {
                                                    this.alternar_categoria_resultados(
                                                        categoria,
                                                        cx,
                                                    );
                                                })
                                                .ok();
                                        });
                                    }
                                    envolver_fila(cabecera)
                                }
                                FilaResultado::Album {
                                    indice: indice_album,
                                    titulo,
                                    artista,
                                    caratula,
                                } => {
                                    let id = SharedString::from(format!(
                                        "resultado-album-{indice}"
                                    ));
                                    let debil_click = debil_filas.clone();
                                    let indice_album = *indice_album;
                                    let fila = div()
                                        .group(id.clone())
                                        .id(id.clone())
                                        .relative()
                                        .flex()
                                        .items_center()
                                        .w_full()
                                        .h(px(ALTO_FILA_RESULTADO))
                                        .px(px(ESPACIO_M))
                                        .gap(px(ESPACIO_M))
                                        .child(resalte_fila(id, hover_fila, es_cursor))
                                        .child(portada(
                                            caratula.as_ref(),
                                            LADO_PORTADA_LISTA,
                                            panel_alt,
                                        ))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .gap(px(GAP_TITULO_SUBTITULO))
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(px(TEXTO_M))
                                                        .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_FILA)))
                                                        .text_color(color_texto)
                                                        .font_family(familia_ui())
                                                        .child(titulo.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(px(TEXTO_S))
                                                        .line_height(px(alto_linea(TEXTO_S, INTERLINEADO_FILA)))
                                                        .text_color(color_tenue)
                                                        .font_family(familia_ui())
                                                        .child(artista_visible(artista).to_string()),
                                                ),
                                        )
                                        .on_click(move |_, window, cx| {
                                            debil_click
                                                .update(cx, |this, cx| {
                                                    this.activar_resultado_album(
                                                        indice_album, window, cx,
                                                    );
                                                })
                                                .ok();
                                        });
                                    envolver_fila(fila)
                                }
                                FilaResultado::Artista { nombre, albumes } => {
                                    let id = SharedString::from(format!(
                                        "resultado-artista-{indice}"
                                    ));
                                    let debil_click = debil_filas.clone();
                                    let nombre_click = nombre.clone();
                                    let fila = div()
                                        .group(id.clone())
                                        .id(id.clone())
                                        .relative()
                                        .flex()
                                        .items_center()
                                        .w_full()
                                        .h(px(ALTO_FILA_RESULTADO))
                                        .px(px(ESPACIO_M))
                                        .gap(px(ESPACIO_M))
                                        .child(resalte_fila(id, hover_fila, es_cursor))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .flex_shrink_0()
                                                .size(px(LADO_PORTADA_LISTA))
                                                .rounded(px(6.0))
                                                .bg(panel_alt)
                                                .child(
                                                    svg()
                                                        .path(RUTA_ICONO_ARTISTAS)
                                                        .size(px(ICONO_M))
                                                        .text_color(color_tenue),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .gap(px(GAP_TITULO_SUBTITULO))
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(px(TEXTO_M))
                                                        .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_FILA)))
                                                        .text_color(color_texto)
                                                        .font_family(familia_ui())
                                                        .child(artista_visible(nombre).to_string()),
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(px(TEXTO_S))
                                                        .line_height(px(alto_linea(TEXTO_S, INTERLINEADO_FILA)))
                                                        .text_color(color_tenue)
                                                        .font_family(familia_ui())
                                                        .child(texto_categoria(
                                                            *albumes,
                                                            cadena(Clave::TituloAlbumSingular),
                                                            cadena(Clave::CategoriaAlbumes),
                                                        )),
                                                ),
                                        )
                                        .on_click(move |_, window, cx| {
                                            debil_click
                                                .update(cx, |this, cx| {
                                                    this.activar_resultado_artista(
                                                        nombre_click.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                })
                                                .ok();
                                        });
                                    envolver_fila(fila)
                                }
                                FilaResultado::Lista {
                                    id: id_lista,
                                    nombre,
                                    caratula,
                                    cantidad,
                                } => {
                                    let id = SharedString::from(format!(
                                        "resultado-lista-{indice}"
                                    ));
                                    let debil_click = debil_filas.clone();
                                    let id_lista = *id_lista;
                                    let portada_lista = match caratula.as_ref() {
                                        Some(ruta) => portada(
                                            Some(ruta),
                                            LADO_PORTADA_LISTA,
                                            panel_alt,
                                        )
                                        .into_any_element(),
                                        None => div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .flex_shrink_0()
                                            .size(px(LADO_PORTADA_LISTA))
                                            .rounded(px(6.0))
                                            .bg(panel_alt)
                                            .child(
                                                svg()
                                                    .path(RUTA_ICONO_LISTA_REP)
                                                    .size(px(ICONO_M))
                                                    .text_color(color_tenue),
                                            )
                                            .into_any_element(),
                                    };
                                    let fila = div()
                                        .group(id.clone())
                                        .id(id.clone())
                                        .relative()
                                        .flex()
                                        .items_center()
                                        .w_full()
                                        .h(px(ALTO_FILA_RESULTADO))
                                        .px(px(ESPACIO_M))
                                        .gap(px(ESPACIO_M))
                                        .child(resalte_fila(id, hover_fila, es_cursor))
                                        .child(portada_lista)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .gap(px(GAP_TITULO_SUBTITULO))
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(px(TEXTO_M))
                                                        .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_FILA)))
                                                        .text_color(color_texto)
                                                        .font_family(familia_ui())
                                                        .child(nombre.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(px(TEXTO_S))
                                                        .line_height(px(alto_linea(TEXTO_S, INTERLINEADO_FILA)))
                                                        .text_color(color_tenue)
                                                        .font_family(familia_ui())
                                                        .child(texto_categoria(
                                                            *cantidad,
                                                            cadena(Clave::TituloPistaSingular),
                                                            cadena(Clave::TituloPistaPlural),
                                                        )),
                                                ),
                                        )
                                        .on_click(move |_, window, cx| {
                                            debil_click
                                                .update(cx, |this, cx| {
                                                    this.activar_resultado_lista(
                                                        id_lista, window, cx,
                                                    );
                                                })
                                                .ok();
                                        });
                                    envolver_fila(fila)
                                }
                                FilaResultado::Cancion {
                                    pista,
                                    indice_cancion,
                                    subresultado,
                                } => {
                                    let es_actual = actual
                                        .as_deref()
                                        .is_some_and(|ruta| ruta == pista.ruta.as_path());
                                    let marcada = modo_seleccion
                                        && seleccionadas_filas.contains(&pista.ruta);
                                    let es_favorita = favoritas_filas.contains(&pista.ruta);
                                    let id = SharedString::from(format!(
                                        "resultado-cancion-{indice}-{}",
                                        indice_cancion
                                    ));
                                    let debil_click = debil_filas.clone();
                                    let debil_menu = debil_filas.clone();
                                    let ruta_click = pista.ruta.clone();
                                    let orden_click = Rc::clone(&orden_filas);
                                    let ruta_menu = pista.ruta.clone();
                                    let titulo_menu = pista.titulo.clone();
                                    let indice_play = *indice_cancion;
                                    let padding_izq = if *subresultado {
                                        LADO_PORTADA_LISTA + ESPACIO_M * 2.0
                                    } else {
                                        ESPACIO_M
                                    };
                                    let mut fila = div()
                                        .group(id.clone())
                                        .id(id.clone())
                                        .relative()
                                        .flex()
                                        .items_center()
                                        .w_full()
                                        .h(px(ALTO_FILA_RESULTADO))
                                        .pr(px(ESPACIO_M))
                                        .pl(px(padding_izq))
                                        .gap(px(ESPACIO_M))
                                        .child(resalte_fila(id, hover_fila, marcada || es_cursor));
                                    if modo_seleccion {
                                        fila = fila.child(casilla_seleccion(
                                            marcada,
                                            acento,
                                            color_tenue,
                                        ));
                                    }
                                    if es_favorita {
                                        fila = fila.child(estrella(acento));
                                    }
                                    fila = fila
                                        .child(
                                            div()
                                                .flex()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .child(titulo_fila(
                                                    pista.titulo.clone(),
                                                    es_actual,
                                                    color_texto,
                                                    acento,
                                                    sobre_acento,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .max_w(px(180.0))
                                                .truncate()
                                                .text_size(px(TEXTO_S))
                                                .text_color(color_tenue)
                                                .font_family(familia_ui())
                                                .child(
                                                    artista_visible(&pista.artista).to_string(),
                                                ),
                                        )
                                        .children(indicador_o_reproducir(
                                            es_actual,
                                            reproduciendo,
                                            es_cursor,
                                            acento,
                                        ))
                                        .child(duracion_fila(
                                            duracion(pista.duracion),
                                            color_tenue,
                                        ));
                                    if es_cursor {
                                        fila = fila.child(marca_cursor_fila(
                                            celda_cursor.clone(),
                                            ZonaLista::Resultados,
                                            indice,
                                        ));
                                    }
                                    fila = fila
                                        .on_click(move |evento, window, cx| {
                                            let shift = evento.modifiers().shift;
                                            debil_click
                                                .update(cx, |this, cx| {
                                                    if this.clic_seleccion(
                                                        &Ambito::Resultados,
                                                        &ruta_click,
                                                        &orden_click,
                                                        shift,
                                                        cx,
                                                    ) {
                                                        return;
                                                    }
                                                    this.activar_resultado_cancion(
                                                        indice_play, window, cx,
                                                    );
                                                })
                                                .ok();
                                        })
                                        .on_mouse_down(MouseButton::Right, move |evento, _window, cx| {
                                            debil_menu
                                                .update(cx, |this, cx| {
                                                    if this.hay_seleccion(&Ambito::Resultados)
                                                    {
                                                        this.abrir_menu_seleccion(
                                                            evento.position,
                                                            cx,
                                                        );
                                                    } else {
                                                        this.abrir_menu_cancion(
                                                            ruta_menu.clone(),
                                                            titulo_menu.clone(),
                                                            OrigenCancion::General,
                                                            None,
                                                            None,
                                                            None,
                                                            evento.position,
                                                            cx,
                                                        );
                                                    }
                                                })
                                                .ok();
                                            cx.stop_propagation();
                                        });
                                    envolver_fila(fila)
                                }
                            }
                        })
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.handle_resultados)
            .flex_1()
            .min_h(px(0.0))
            .w_full();
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .child(lista)
                .child(sombras_scroll_dinamicas_inset(
                    base_scroll.clone(),
                    fondo_panel,
                    RADIO_TARJETA,
                ))
                .child(RuedaSuave::nueva(
                    SharedString::from(format!("rueda_resultados_{generacion}")),
                    base_scroll.clone(),
                ))
                .child(BarraScroll::vertical_con_acento(
                    SharedString::from(format!("barra_resultados_{generacion}")),
                    base_scroll,
                    acento,
                ))
                .into_any_element()
        };

        let contenido = div()
            .flex()
            .flex_col()
            .w_full()
            .h(px((alto - 2.0).max(1.0)))
            .min_w(px(0.0))
            .child(contenido);
        let bounds_panel = Rc::clone(&self.bounds_panel_busqueda);
        let panel = div()
            .occlude()
            .absolute()
            .rounded(px(RADIO_TARJETA))
            .overflow_hidden()
            .border_1()
            .border_color(color(paleta.borde))
            .bg(fondo_panel)
            .backdrop_blur(px(DESENFOQUE_BARRA_FLOTANTE))
            .child(contenido)
            .child(
                canvas(
                    move |rect, _, _| bounds_panel.set(rect),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        panel_desplegable_vertical(
            panel,
            SharedString::from("resultados_busqueda"),
            "resultados_busqueda",
            generacion,
            cerrando,
            CajaDespliegueVertical {
                izquierda,
                arriba,
                ancho,
                alto_estimado: alto,
                borde: 1.0,
                desde_abajo: false,
            },
            window,
            cx,
        )
    }

    /// Clic en captura: cierra la búsqueda fuera de su caja/resultados, salvo
    /// topbar (solo Ordenar la cierra al abrir su cuadro), barra del reproductor
    /// y vista inmersiva; rueda y modales quedan intactos.
    pub(super) fn procesar_clic_busqueda(
        &mut self,
        posicion: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.hay_modal_o_menu_abierto() {
            return;
        }
        if self.selector_busqueda_abierto {
            let en_chip = en_bounds(self.bounds_chip_busqueda.get(), posicion);
            let en_selector = en_bounds(self.bounds_selector_busqueda.get(), posicion);
            if !en_chip && !en_selector {
                self.cerrar_selector_busqueda(cx);
            }
        }
        if !self.buscador_abierto || self.buscador_cerrando {
            return;
        }
        if self.estado_pantalla != crate::ui::reproductor::pantalla_completa::EstadoPantalla::Cerrada
        {
            return;
        }
        if en_bounds(self.bounds_barra_reproductor.get(), posicion)
            || en_bounds(self.bounds_popup_volumen.get(), posicion)
            || en_bounds(self.bounds_bocina_barra.get(), posicion)
        {
            return;
        }
        let contenedor = self.bounds_contenedor_derecha.get();
        let en_topbar = contenedor.size.width > px(0.0)
            && contenedor.size.height > px(0.0)
            && posicion.x >= contenedor.left()
            && posicion.x <= contenedor.right()
            && posicion.y >= contenedor.top()
            && posicion.y < contenedor.top() + px(ALTO_BARRA_TITULO);
        if en_topbar {
            return;
        }
        let en_caja = en_bounds(self.bounds_caja_busqueda.get(), posicion);
        let en_panel = consulta_suficiente_busqueda(&self.consulta_busqueda)
            && en_bounds(self.bounds_panel_busqueda.get(), posicion);
        let en_selector = self.selector_busqueda_abierto
            && en_bounds(self.bounds_selector_busqueda.get(), posicion);
        if en_caja || en_panel || en_selector {
            return;
        }
        self.iniciar_cierre_buscador(cx);
        let foco_en_busqueda = self
            .input_busqueda
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
            || self.foco_chip_busqueda.is_focused(window)
            || self.foco_limpiar_busqueda.is_focused(window)
            || self.foco_cerrar_busqueda.is_focused(window);
        if foco_en_busqueda {
            window.focus(&self.foco_raiz, cx);
        }
        cx.notify();
    }

    pub(super) fn foco_en_controles_busqueda(&self, window: &Window, cx: &App) -> bool {
        if !self.buscador_abierto || self.buscador_cerrando {
            return false;
        }
        self.input_busqueda.read(cx).focus_handle(cx).is_focused(window)
            || self.foco_chip_busqueda.is_focused(window)
            || self.foco_limpiar_busqueda.is_focused(window)
            || self.foco_cerrar_busqueda.is_focused(window)
            || (self.modo_teclado
                && self.cursor_lista.as_ref().is_some_and(|cursor| {
                    cursor.zona == ZonaLista::Resultados
                }))
    }

    pub(super) fn mover_foco_busqueda(
        &mut self,
        atras: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input_foco = self.input_busqueda.read(cx).focus_handle(cx);
        let mut focos = vec![self.foco_chip_busqueda.clone()];
        focos.push(input_foco.clone());
        if !self.consulta_busqueda.is_empty() {
            focos.push(self.foco_limpiar_busqueda.clone());
        }
        focos.push(self.foco_cerrar_busqueda.clone());
        let en_resultados = self
            .cursor_lista
            .as_ref()
            .is_some_and(|cursor| cursor.zona == ZonaLista::Resultados)
            && !input_foco.is_focused(window);
        let actual = if en_resultados {
            Some(1)
        } else {
            focos.iter().position(|foco| foco.is_focused(window))
        };
        let total = focos.len();
        let nuevo = match actual {
            Some(indice) if atras => (indice + total - 1) % total,
            Some(indice) => (indice + 1) % total,
            None if atras => total - 1,
            None => 0,
        };
        self.cerrar_selector_busqueda(cx);
        if nuevo == 1 {
            self.reiniciar_cursor_resultados();
            self.input_busqueda
                .update(cx, |estado, cx| estado.focus(window, cx));
        } else {
            self.reiniciar_cursor_resultados();
            window.focus(&focos[nuevo], cx);
        }
        cx.notify();
    }

    pub(super) fn enfocar_input_busqueda(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reiniciar_cursor_resultados();
        self.input_busqueda
            .update(cx, |estado, cx| estado.focus(window, cx));
        cx.notify();
    }
}

fn en_bounds(bounds: Bounds<Pixels>, posicion: Point<Pixels>) -> bool {
    bounds.size.width > gpui::px(0.0)
        && bounds.size.height > gpui::px(0.0)
        && bounds.contains(&posicion)
}

pub(super) fn hay_varias_categorias_resultados(filas: &[FilaResultado]) -> bool {
    filas
        .iter()
        .filter(|fila| matches!(fila, FilaResultado::Cabecera { .. }))
        .count()
        > 1
}

fn envolver_fila(fila: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .justify_center()
        .w_full()
        .h(px(ALTO_FILA_RESULTADO))
        .flex_shrink_0()
        .child(fila)
        .into_any_element()
}

fn etiqueta_para_alcance(alcance: Option<&AlcanceBusqueda>) -> &'static str {
    match alcance {
        None => cadena(Clave::ComunTodo),
        Some(AlcanceBusqueda::Albumes) => cadena(Clave::CategoriaAlbumes),
        Some(AlcanceBusqueda::Canciones) => cadena(Clave::CategoriaCanciones),
        Some(AlcanceBusqueda::Artistas) => cadena(Clave::CategoriaArtistas),
        Some(AlcanceBusqueda::Listas) => cadena(Clave::CategoriaListas),
        Some(AlcanceBusqueda::Favoritos) => cadena(Clave::CategoriaFavoritos),
        Some(AlcanceBusqueda::Album(_)) => cadena(Clave::TituloAlbumSingular),
        Some(AlcanceBusqueda::Artista(_)) => cadena(Clave::TituloArtistaSingular),
        Some(AlcanceBusqueda::Lista(_)) => cadena(Clave::TituloListaSingular),
    }
}

fn filtrar_filas_resultados(
    filas: &[FilaResultado],
    expandidas: &[bool; 4],
) -> Vec<FilaResultado> {
    let varias_categorias = hay_varias_categorias_resultados(filas);
    let mut visibles = Vec::with_capacity(filas.len());
    let mut ocultar = false;
    for fila in filas {
        match fila {
            FilaResultado::Cabecera { categoria, cantidad } => {
                ocultar = varias_categorias
                    && *cantidad > 6
                    && !expandidas[categoria.indice()];
                visibles.push(fila.clone());
            }
            _ => {
                if !ocultar {
                    visibles.push(fila.clone());
                }
            }
        }
    }
    visibles
}

fn coincide_texto(texto: &str, consulta: &str) -> bool {
    texto.to_lowercase().contains(consulta)
}

fn artista_coincide_con(artista: &str, visible: &str, consulta: &str) -> bool {
    coincide_texto(artista, consulta)
        || (visible != artista && coincide_texto(visible, consulta))
}

fn artista_coincide(artista: &str, consulta: &str) -> bool {
    artista_coincide_con(artista, artista_visible(artista), consulta)
}

fn album_coincide(
    album: &Album,
    consulta: &str,
    en_carpeta: impl Fn(&Path) -> bool,
) -> bool {
    coincide_texto(&album.titulo, consulta)
        || artista_coincide(&album.artista, consulta)
        || album
            .pistas
            .iter()
            .filter(|pista| en_carpeta(&pista.ruta))
            .any(|pista| coincide_texto(&pista.titulo, consulta))
}

fn pista_coincide(pista: &Pista, consulta: &str) -> bool {
    coincide_texto(&pista.titulo, consulta)
        || artista_coincide(&pista.artista, consulta)
        || coincide_texto(&pista.album, consulta)
}

#[cfg(test)]
mod pruebas {
    use super::{
        CategoriaResultado, FilaResultado, RectBusqueda, album_coincide,
        artista_coincide_con, en_bounds, filtrar_filas_resultados,
        hay_varias_categorias_resultados, morph_busqueda, pista_coincide,
    };
    use crate::coleccion::escaner::ARTISTA_DESCONOCIDO;
    use crate::coleccion::models::{Album, Pista};
    use gpui::{Bounds, point, px, size};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    fn rect(x: f32, y: f32, ancho: f32, alto: f32) -> RectBusqueda {
        RectBusqueda {
            x,
            y,
            ancho,
            alto,
        }
    }

    #[test]
    fn la_caja_de_busqueda_aparece_y_se_recoge_desde_el_centro() {
        let caja = rect(40.0, 5.0, 420.0, 32.0);
        let inicio = morph_busqueda(caja, 0.0, false);
        let fin = morph_busqueda(caja, 1.0, false);
        assert_eq!(inicio.opacidad, 0.0);
        assert!(((inicio.izquierda + inicio.ancho / 2.0) - 250.0).abs() < 0.001);
        assert!(((inicio.arriba + inicio.alto / 2.0) - 21.0).abs() < 0.001);
        assert!(inicio.ancho < fin.ancho);
        assert_eq!(inicio.opacidad_caja, 0.0);
        assert_eq!(fin.izquierda, 40.0);
        assert_eq!(fin.arriba, 5.0);
        assert_eq!(fin.ancho, 420.0);
        assert_eq!(fin.alto, 32.0);
        assert_eq!(fin.opacidad, 1.0);
        assert_eq!(fin.opacidad_caja, 1.0);
        let medio = morph_busqueda(caja, 0.5, false);
        assert!(medio.ancho > inicio.ancho && medio.ancho < fin.ancho);
        assert!(((medio.izquierda + medio.ancho / 2.0) - 250.0).abs() < 0.001);

        // Al cerrar, el progreso 0 parte de la caja y el 1 vuelve al centro.
        let cierre_inicio = morph_busqueda(caja, 0.0, true);
        let cierre_fin = morph_busqueda(caja, 1.0, true);
        assert_eq!(cierre_inicio.ancho, 420.0);
        assert_eq!(cierre_fin.ancho, inicio.ancho);
        assert_eq!(cierre_fin.opacidad, 0.0);
        assert_eq!(cierre_fin.opacidad_caja, 0.0);
    }

    #[test]
    fn solo_hay_acordeon_con_varias_categorias_de_resultados() {
        let cabecera = |categoria| FilaResultado::Cabecera {
            categoria,
            cantidad: 9,
        };
        assert!(!hay_varias_categorias_resultados(&[]));
        assert!(!hay_varias_categorias_resultados(&[cabecera(
            CategoriaResultado::Canciones,
        )]));
        assert!(hay_varias_categorias_resultados(&[
            cabecera(CategoriaResultado::Canciones),
            cabecera(CategoriaResultado::Albumes),
        ]));
    }

    #[test]
    fn la_caja_de_busqueda_solo_contiene_clics_si_tiene_tamano() {
        let vacia = Bounds::default();
        assert!(!en_bounds(vacia, point(px(0.0), px(0.0))));
        let caja = Bounds::new(point(px(10.0), px(20.0)), size(px(100.0), px(30.0)));
        assert!(en_bounds(caja, point(px(10.0), px(20.0))));
        assert!(en_bounds(caja, point(px(50.0), px(35.0))));
        assert!(!en_bounds(caja, point(px(111.0), px(35.0))));
        assert!(!en_bounds(caja, point(px(50.0), px(51.0))));
    }

    fn pista(ruta: &str, titulo: &str, artista: &str, album: &str) -> Pista {
        Pista {
            ruta: PathBuf::from(ruta),
            titulo: titulo.to_string(),
            artista: artista.to_string(),
            album: album.to_string(),
            album_artista: artista.to_string(),
            album_artista_tag: String::new(),
            numero: 1,
            duracion: Duration::from_secs(1),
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
    fn el_album_solo_coincide_con_pistas_de_la_carpeta_visible() {
        let album = album(
            "Recopilatorio",
            vec![
                pista("/a/uno.flac", "Uno", "Artista", "Recopilatorio"),
                pista("/b/aguja.flac", "Aguja", "Artista", "Recopilatorio"),
            ],
        );
        let en_a = |ruta: &Path| ruta.starts_with("/a");
        assert!(!album_coincide(&album, "aguja", en_a));
        assert!(album_coincide(&album, "recopilatorio", en_a));
        assert!(album_coincide(&album, "uno", en_a));
        assert!(album_coincide(&album, "aguja", |_| true));
    }

    #[test]
    fn la_pista_coincide_por_titulo_artista_o_album() {
        let pista = pista("/a/uno.flac", "Aguja", "Artista", "Recopilatorio");
        assert!(pista_coincide(&pista, "aguja"));
        assert!(pista_coincide(&pista, "artista"));
        assert!(pista_coincide(&pista, "recopilatorio"));
        assert!(!pista_coincide(&pista, "otra"));
    }

    #[test]
    fn el_artista_desconocido_se_busca_por_su_etiqueta_visible() {
        assert!(artista_coincide_con(
            ARTISTA_DESCONOCIDO,
            "Unknown",
            "unknown"
        ));
        assert!(artista_coincide_con(
            ARTISTA_DESCONOCIDO,
            "未知艺术家",
            "未知"
        ));
        assert!(!artista_coincide_con("Daft Punk", "Daft Punk", "unknown"));
    }

    #[test]
    fn el_acordeon_oculta_y_muestra_las_filas_de_una_categoria() {
        let cabecera = |categoria, cantidad| FilaResultado::Cabecera {
            categoria,
            cantidad,
        };
        let filas = vec![
            cabecera(CategoriaResultado::Canciones, 9),
            FilaResultado::Cancion {
                pista: pista("/a/uno.flac", "Uno", "Artista", "Album"),
                indice_cancion: 0,
                subresultado: false,
            },
            cabecera(CategoriaResultado::Albumes, 1),
            FilaResultado::Album {
                indice: 0,
                titulo: "Album".to_string(),
                artista: "Artista".to_string(),
                caratula: None,
            },
        ];
        let plegado = filtrar_filas_resultados(&filas, &[false; 4]);
        assert_eq!(plegado.len(), 3);
        assert!(matches!(
            plegado[1],
            FilaResultado::Cabecera {
                categoria: CategoriaResultado::Albumes,
                ..
            }
        ));
        let desplegado = filtrar_filas_resultados(&filas, &[false, true, false, false]);
        assert_eq!(desplegado.len(), 4);
    }
}
