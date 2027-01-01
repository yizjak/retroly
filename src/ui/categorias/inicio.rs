//! Página de inicio: álbumes favoritos y selecciones de canciones.

use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnimationExt as _, AnyElement, Bounds, BoxShadow, Context, Div, FontWeight, FocusHandle,
    Hsla, IntoElement, MouseButton, ParentElement, Pixels, Point, SharedString, SpringAnimation,
    Styled, Window, canvas, div, point, svg,
};

use crate::ajustes::CategoriaColeccion;
use crate::coleccion::models::{Album, Pista};
use crate::comps::controles::BotonPixelado;
use crate::comps::scroll::{
    BarraScroll, RuedaSuave, muestreo_scroll, sombra_superior_bajo_barra,
};
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, AUMENTO_BOTON_PLAY, ESPACIO_L, ESPACIO_M, ESPACIO_S, GAP_TITULO_SUBTITULO,
    ICONO_M, INTERLINEADO_FILA, LADO_PORTADA_LISTA, TEXTO_L, TEXTO_M, TEXTO_S, TEXTO_TITULO,
    a_diseno, alto_linea, alto_titulo_h4, familia_titulo, familia_ui, px,
};
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{RUTA_ICONO_PAUSA, RUTA_ICONO_PLAY};
use crate::sesion::OrigenCola;
use crate::tema::LADO_PORTADA;
use crate::ui::caratulas::portada;
use crate::ui::categorias::vistas::{
    ALTO_FILA_ALBUM, ALTO_FILA_LISTA, ALTO_TARJETA_ALBUM, EstiloTarjetaAlbum, MARGEN_GRILLA,
    MUELLE_HOVER_ACCIONES_ALBUM, PlanHuecosFavoritos, SEPARACION_GRILLA,
    construir_tarjeta_album, envolver_muelle_album, estado_vacio, hueco_album,
    plan_huecos_favoritos, umbral_titulo_categoria_barra,
};
use crate::ui::indicador::{
    duracion_fila, indicador_o_reproducir, resalte_fila, subtitulo_fila, titulo_fila,
};
use crate::ui::menus::OrigenCancion;
use crate::ui::raiz::Raiz;
use crate::ui::seleccion::{CursorLista, ZonaLista};
use crate::ui::reproductor::barra_play::espacio_barra_play;
use crate::ui::tema::color;
use crate::utils::formatear::duracion;

const INICIO_MAX_DIA: usize = 10;
const INICIO_MIN_DIA: usize = 5;
const INICIO_MAX_RECIENTES: usize = 5;
const INICIO_MAX_FAVORITOS: usize = 10;
/// Ancho mínimo de una columna de secciones para repartirlas en dos.
const ANCHO_MIN_COLUMNA_INICIO: f32 = 360.0;

/// Si las secciones restantes se reparten en dos columnas.
pub(crate) fn dos_columnas_inicio(ancho_util: f32) -> bool {
    ancho_util >= 2.0 * ANCHO_MIN_COLUMNA_INICIO + ESPACIO_L
}

/// Acciones enfocables de Inicio en su orden visual de arriba a abajo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccionInicio {
    VerAlbumes,
    VerTodo,
    PlayCanciones,
    PlayDia,
    PlayRecientes,
}

/// Parada del recorrido de Inicio: un botón/enlace o una zona de contenido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParadaInicio {
    Accion(AccionInicio),
    Zona(ZonaLista),
}

/// Orden visual de paradas de Inicio: cada acción precede a su contenido.
fn construir_paradas_inicio(
    acciones: &[AccionInicio],
    albumes: bool,
    canciones: bool,
    dia: bool,
    recientes: bool,
) -> Vec<ParadaInicio> {
    let mut paradas = Vec::with_capacity(acciones.len() * 2);
    for accion in acciones {
        paradas.push(ParadaInicio::Accion(*accion));
        let zona = match accion {
            AccionInicio::VerAlbumes if albumes => Some(ZonaLista::InicioAlbumes),
            AccionInicio::PlayCanciones if canciones => Some(ZonaLista::InicioCanciones),
            AccionInicio::PlayDia if dia => Some(ZonaLista::InicioSeleccionDia),
            AccionInicio::PlayRecientes if recientes => Some(ZonaLista::InicioRecientes),
            _ => None,
        };
        if let Some(zona) = zona {
            paradas.push(ParadaInicio::Zona(zona));
        }
    }
    paradas
}

fn parada_vecina_inicio(
    paradas: &[ParadaInicio],
    actual: ParadaInicio,
    adelante: bool,
) -> Option<ParadaInicio> {
    let pos = paradas.iter().position(|parada| *parada == actual)?;
    if adelante {
        paradas.get(pos + 1).copied()
    } else {
        pos.checked_sub(1).and_then(|i| paradas.get(i).copied())
    }
}

/// Índice al bajar una fila en Inicio; `None` si no hay fila debajo y toca
/// salir a la siguiente sección (también desde columnas sin fila inferior).
pub(crate) fn indice_bajada_inicio(
    zona: ZonaLista,
    actual: usize,
    total: usize,
    columnas: usize,
) -> Option<usize> {
    let nuevo = if zona == ZonaLista::InicioAlbumes {
        actual + columnas.max(1)
    } else {
        actual + 1
    };
    (nuevo < total).then_some(nuevo)
}

/// Estado de foco/cursor con el que se pintan cartas y filas de Inicio.
#[derive(Clone)]
struct EstadoCursorInicio {
    cursor: Option<CursorLista>,
    modo_teclado: bool,
    bounds: Rc<RefCell<HashMap<(ZonaLista, usize), Bounds<Pixels>>>>,
    bounds_fila: Rc<Cell<Option<(ZonaLista, usize, Point<Pixels>)>>>,
}

impl EstadoCursorInicio {
    fn es_cursor(&self, zona: ZonaLista, indice: usize) -> bool {
        self.modo_teclado
            && self
                .cursor
                .as_ref()
                .is_some_and(|cursor| cursor.zona == zona && cursor.indice == indice)
    }

    fn registrar(&self, zona: ZonaLista, indice: usize, es_cursor: bool) -> AnyElement {
        let bounds = Rc::clone(&self.bounds);
        let bounds_fila = Rc::clone(&self.bounds_fila);
        canvas(
            move |rect, _, _| {
                bounds.borrow_mut().insert((zona, indice), rect);
                if es_cursor {
                    bounds_fila.set(Some((zona, indice, rect.origin)));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }
}

/// Selecciones cacheadas de la página de inicio.
pub(crate) struct DatosInicio {
    pub dia: Rc<Vec<Pista>>,
    pub recientes: Rc<Vec<Pista>>,
    pub favoritos: Rc<Vec<Pista>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClaveDia {
    revision: u64,
    dia: u64,
    carpeta: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClaveRecientes {
    revision: u64,
    carpeta: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClaveFavoritos {
    revision: u64,
    favoritos: u64,
    orden: crate::ajustes::OrdenFavoritos,
    invertir: bool,
    carpeta: Option<PathBuf>,
}

#[derive(Default)]
pub(crate) struct CacheInicio {
    dia: Option<(ClaveDia, Rc<Vec<Pista>>)>,
    recientes: Option<(ClaveRecientes, Rc<Vec<Pista>>)>,
    favoritos: Option<(ClaveFavoritos, Rc<Vec<Pista>>)>,
}

/// Generador pseudoaleatorio determinista para la selección diaria.
struct Azar {
    estado: u64,
}

impl Azar {
    fn nuevo(semilla: u64) -> Self {
        Self {
            estado: if semilla == 0 { 0x9E37_79B9_7F4A_7C15 } else { semilla },
        }
    }

    fn siguiente(&mut self) -> u64 {
        self.estado = self.estado.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.estado;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn indice(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.siguiente() % n as u64) as usize }
    }

    fn mezclar<T>(&mut self, elementos: &mut [T]) {
        for i in (1..elementos.len()).rev() {
            let j = self.indice(i + 1);
            elementos.swap(i, j);
        }
    }
}

fn semilla_inicio(dia: u64, carpeta: Option<&PathBuf>) -> u64 {
    let mut hasher = DefaultHasher::new();
    dia.hash(&mut hasher);
    carpeta.hash(&mut hasher);
    hasher.finish() ^ 0xA5A5_5A5A_C3C3_3C3C
}

/// Selección del día: una canción por álbum, prefiriendo álbumes de una sola
/// pista; si no alcanzan 10, completa con pistas restantes aunque repitan
/// álbum. Con menos de 5 disponibles la sección no se muestra.
fn seleccion_del_dia(
    albums: &[Album],
    incluir: impl Fn(&Path) -> bool,
    semilla: u64,
) -> Vec<Pista> {
    let grupos: Vec<Vec<&Pista>> = albums
        .iter()
        .filter_map(|album| {
            let pistas: Vec<&Pista> = album
                .pistas
                .iter()
                .filter(|pista| incluir(&pista.ruta))
                .collect();
            (!pistas.is_empty()).then_some(pistas)
        })
        .collect();
    if grupos.is_empty() {
        return Vec::new();
    }

    let mut azar = Azar::nuevo(semilla);
    let mut orden: Vec<usize> = (0..grupos.len()).collect();
    azar.mezclar(&mut orden);
    let (individuales, albumes): (Vec<usize>, Vec<usize>) =
        orden.into_iter().partition(|&i| grupos[i].len() == 1);
    let mut usadas: Vec<Option<usize>> = vec![None; grupos.len()];
    let mut elegidas: Vec<&Pista> = Vec::with_capacity(INICIO_MAX_DIA);

    for grupo in individuales.into_iter().chain(albumes) {
        if grupos[grupo].is_empty() {
            continue;
        }
        let pista = azar.indice(grupos[grupo].len());
        usadas[grupo] = Some(pista);
        elegidas.push(grupos[grupo][pista]);
        if elegidas.len() == INICIO_MAX_DIA {
            break;
        }
    }

    if elegidas.len() < INICIO_MAX_DIA {
        let mut restantes: Vec<(usize, usize)> = usadas
            .iter()
            .enumerate()
            .flat_map(|(grupo, elegida)| {
                let elegida = *elegida;
                (0..grupos[grupo].len())
                    .filter(move |pista| Some(*pista) != elegida)
                    .map(move |pista| (grupo, pista))
            })
            .collect();
        azar.mezclar(&mut restantes);
        for (grupo, pista) in restantes {
            elegidas.push(grupos[grupo][pista]);
            if elegidas.len() == INICIO_MAX_DIA {
                break;
            }
        }
    }

    if elegidas.len() < INICIO_MIN_DIA {
        return Vec::new();
    }
    let mut pistas: Vec<Pista> = elegidas.into_iter().cloned().collect();
    azar.mezclar(&mut pistas);
    pistas
}

fn comparar_reciente(a: &Pista, b: &Pista) -> std::cmp::Ordering {
    b.agregado
        .cmp(&a.agregado)
        .then_with(|| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase()))
        .then_with(|| a.ruta.cmp(&b.ruta))
}

fn seleccionar_recientes(albums: &[Album], incluir: impl Fn(&Path) -> bool) -> Vec<Pista> {
    let mut elegidas: Vec<&Pista> = Vec::with_capacity(INICIO_MAX_RECIENTES);
    for pista in albums
        .iter()
        .flat_map(|album| album.pistas.iter())
        .filter(|pista| incluir(&pista.ruta))
    {
        if elegidas.len() < INICIO_MAX_RECIENTES {
            elegidas.push(pista);
            elegidas.sort_by(|a, b| comparar_reciente(a, b));
        } else if comparar_reciente(pista, elegidas[INICIO_MAX_RECIENTES - 1])
            == std::cmp::Ordering::Less
        {
            elegidas[INICIO_MAX_RECIENTES - 1] = pista;
            elegidas.sort_by(|a, b| comparar_reciente(a, b));
        }
    }
    elegidas.into_iter().cloned().collect()
}

impl Raiz {
    pub(super) fn datos_inicio(&self) -> DatosInicio {
        let dia_actual = self.dia_local_actual;
        let carpeta = self.carpeta_filtro.clone();
        // Durante el escaneo progresivo la revisión cambia cada lote; clave
        // estable para no reordenar toda la colección varias veces por segundo.
        let revision = if self.estado == crate::ui::raiz::EstadoCarga::Escaneando {
            0
        } else {
            self.revision_coleccion
        };

        let clave_dia = ClaveDia {
            revision,
            dia: dia_actual,
            carpeta: carpeta.clone(),
        };
        // Ocultar mientras se escanea evita que la selección cambie con cada lote.
        let dia = if self.estado == crate::ui::raiz::EstadoCarga::Escaneando {
            Rc::new(Vec::new())
        } else {
            let mut cache = self.cache_inicio.borrow_mut();
            match &cache.dia {
                Some((guardada, datos)) if *guardada == clave_dia => Rc::clone(datos),
                _ => {
                    let semilla = semilla_inicio(dia_actual, self.carpeta_filtro.as_ref());
                    let datos = Rc::new(seleccion_del_dia(
                        &self.coleccion.albums,
                        |ruta| self.en_carpeta_filtro(ruta),
                        semilla,
                    ));
                    cache.dia = Some((clave_dia, Rc::clone(&datos)));
                    datos
                }
            }
        };

        let clave_recientes = ClaveRecientes {
            revision,
            carpeta: carpeta.clone(),
        };
        let recientes = {
            let mut cache = self.cache_inicio.borrow_mut();
            match &cache.recientes {
                Some((guardada, datos)) if *guardada == clave_recientes => Rc::clone(datos),
                _ => {
                    let datos = Rc::new(seleccionar_recientes(&self.coleccion.albums, |ruta| {
                        self.en_carpeta_filtro(ruta)
                    }));
                    cache.recientes = Some((clave_recientes, Rc::clone(&datos)));
                    datos
                }
            }
        };

        let clave_favoritos = ClaveFavoritos {
            revision,
            favoritos: self.favoritos.version(),
            orden: self.ajustes.orden_favoritos,
            invertir: self.ajustes.invertir_favoritos,
            carpeta,
        };
        let favoritos = {
            let mut cache = self.cache_inicio.borrow_mut();
            match &cache.favoritos {
                Some((guardada, datos)) if *guardada == clave_favoritos => Rc::clone(datos),
                _ => {
                    let favoritos = self.favoritos_ordenados(true);
                    let datos = Rc::new(if favoritos.len() < 2 {
                        Vec::new()
                    } else {
                        favoritos
                            .iter()
                            .take(INICIO_MAX_FAVORITOS)
                            .cloned()
                            .collect()
                    });
                    cache.favoritos = Some((clave_favoritos, Rc::clone(&datos)));
                    datos
                }
            }
        };

        DatosInicio {
            dia,
            recientes,
            favoritos,
        }
    }

    fn acciones_inicio_con(&self, datos: &DatosInicio) -> Vec<AccionInicio> {
        let albumes = !self.albumes_favoritos_visibles().is_empty();
        let canciones = !datos.favoritos.is_empty();
        let mut acciones = Vec::with_capacity(5);
        if albumes || canciones {
            acciones.push(AccionInicio::VerAlbumes);
        }
        if canciones {
            acciones.push(AccionInicio::VerTodo);
            acciones.push(AccionInicio::PlayCanciones);
        }
        if !datos.dia.is_empty() {
            acciones.push(AccionInicio::PlayDia);
        }
        if !datos.recientes.is_empty() {
            acciones.push(AccionInicio::PlayRecientes);
        }
        acciones
    }

    pub(crate) fn acciones_inicio(&self) -> Vec<AccionInicio> {
        self.acciones_inicio_con(&self.datos_inicio())
    }

    pub(crate) fn cantidad_acciones_inicio(&self) -> usize {
        self.acciones_inicio().len()
    }

    pub(crate) fn indice_accion_inicio(&self, accion: AccionInicio) -> Option<usize> {
        self.acciones_inicio()
            .iter()
            .position(|otra| *otra == accion)
    }

    fn paradas_inicio(&self) -> Vec<ParadaInicio> {
        let datos = self.datos_inicio();
        construir_paradas_inicio(
            &self.acciones_inicio_con(&datos),
            !self.albumes_favoritos_visibles().is_empty(),
            !datos.favoritos.is_empty(),
            !datos.dia.is_empty(),
            !datos.recientes.is_empty(),
        )
    }

    pub(crate) fn parada_siguiente_inicio(
        &self,
        parada: ParadaInicio,
    ) -> Option<ParadaInicio> {
        parada_vecina_inicio(&self.paradas_inicio(), parada, true)
    }

    pub(crate) fn parada_anterior_inicio(
        &self,
        parada: ParadaInicio,
    ) -> Option<ParadaInicio> {
        parada_vecina_inicio(&self.paradas_inicio(), parada, false)
    }

    pub(crate) fn accion_vecina_inicio(
        &self,
        accion: AccionInicio,
        clave: &str,
        dos_columnas: bool,
    ) -> Option<AccionInicio> {
        match (accion, clave) {
            (AccionInicio::VerTodo, "right") => Some(AccionInicio::PlayCanciones),
            (AccionInicio::PlayCanciones, "left") => Some(AccionInicio::VerTodo),
            (AccionInicio::PlayDia, "right") if dos_columnas => Some(AccionInicio::PlayRecientes),
            (AccionInicio::PlayRecientes, "left") if dos_columnas => Some(AccionInicio::PlayDia),
            _ => None,
        }
    }

    pub(crate) fn accion_de_zona_inicio(&self, zona: ZonaLista) -> Option<usize> {
        let accion = match zona {
            ZonaLista::InicioAlbumes => AccionInicio::VerAlbumes,
            ZonaLista::InicioCanciones => AccionInicio::PlayCanciones,
            ZonaLista::InicioSeleccionDia => AccionInicio::PlayDia,
            ZonaLista::InicioRecientes => AccionInicio::PlayRecientes,
            _ => return None,
        };
        self.acciones_inicio()
            .iter()
            .position(|otra| *otra == accion)
    }

    pub(crate) fn zonas_inicio(&self) -> Vec<ZonaLista> {
        let datos = self.datos_inicio();
        let mut zonas = Vec::with_capacity(4);
        if !self.albumes_favoritos_visibles().is_empty() {
            zonas.push(ZonaLista::InicioAlbumes);
        }
        if !datos.favoritos.is_empty() {
            zonas.push(ZonaLista::InicioCanciones);
        }
        if !datos.dia.is_empty() {
            zonas.push(ZonaLista::InicioSeleccionDia);
        }
        if !datos.recientes.is_empty() {
            zonas.push(ZonaLista::InicioRecientes);
        }
        zonas
    }

    pub(crate) fn datos_zona_inicio(&self, zona: ZonaLista) -> Option<(usize, usize)> {
        let datos = self.datos_inicio();
        match zona {
            ZonaLista::InicioAlbumes => {
                let total = self.albumes_favoritos_visibles().len();
                (total > 0).then_some((total, self.columnas_albumes.max(1)))
            }
            ZonaLista::InicioCanciones => {
                let total = datos.favoritos.len();
                (total > 0).then_some((total, 1))
            }
            ZonaLista::InicioSeleccionDia => {
                let total = datos.dia.len();
                (total > 0).then_some((total, 1))
            }
            ZonaLista::InicioRecientes => {
                let total = datos.recientes.len();
                (total > 0).then_some((total, 1))
            }
            _ => None,
        }
    }

    pub(crate) fn album_en_cursor_inicio(&self, indice: usize) -> Option<usize> {
        self.albumes_favoritos_visibles()
            .get(indice)
            .map(|(_, album)| *album)
    }

    pub(crate) fn pista_en_cursor_inicio(
        &self,
        zona: ZonaLista,
        indice: usize,
    ) -> Option<PathBuf> {
        let datos = self.datos_inicio();
        match zona {
            ZonaLista::InicioCanciones => datos.favoritos.get(indice),
            ZonaLista::InicioSeleccionDia => datos.dia.get(indice),
            ZonaLista::InicioRecientes => datos.recientes.get(indice),
            _ => None,
        }
        .map(|pista| pista.ruta.clone())
    }

    pub(crate) fn activar_cursor_inicio(
        &mut self,
        zona: ZonaLista,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match zona {
            ZonaLista::InicioAlbumes => {
                let Some(album) = self.album_en_cursor_inicio(indice) else {
                    return false;
                };
                self.abrir_album_sin_transicion(album, cx);
                true
            }
            ZonaLista::InicioCanciones
            | ZonaLista::InicioSeleccionDia
            | ZonaLista::InicioRecientes => {
                let datos = self.datos_inicio();
                let (origen, pistas) = match zona {
                    ZonaLista::InicioCanciones => {
                        (OrigenCola::InicioFavoritos, Rc::clone(&datos.favoritos))
                    }
                    ZonaLista::InicioSeleccionDia => {
                        (OrigenCola::InicioSeleccionDia, Rc::clone(&datos.dia))
                    }
                    _ => (OrigenCola::InicioRecientes, Rc::clone(&datos.recientes)),
                };
                let Some(pista) = pistas.get(indice) else {
                    return false;
                };
                let ruta = pista.ruta.clone();
                self.activar_pista_o_abrir(&ruta, window, cx, |this, cx| {
                    this.reproducir_inicio(origen, &pistas, Some(indice), cx);
                });
                true
            }
            _ => false,
        }
    }

    pub(super) fn reproducir_inicio(
        &mut self,
        origen: OrigenCola,
        pistas: &[Pista],
        indice: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        if pistas.is_empty() {
            return;
        }
        self.origen_cola = origen;
        self.cola = crate::play::cola::Cola::nueva(pistas.to_vec());
        if let Some(indice) = indice {
            self.cola.ir_a(indice);
        }
        self.reproducir_cola_actual(cx);
    }

    fn alternar_seccion_inicio(
        &mut self,
        origen: OrigenCola,
        pistas: &[Pista],
        cx: &mut Context<Self>,
    ) {
        if self.es_misma_cola(&origen) {
            self.alternar_reproduccion(cx);
        } else {
            self.reproducir_inicio(origen, pistas, None, cx);
        }
    }

    pub(super) fn render_inicio(
        &mut self,
        paleta: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.estado {
            crate::ui::raiz::EstadoCarga::Escaneando if self.coleccion.albums.is_empty() => {
                return estado_vacio(self.texto_escaneo(), None);
            }
            crate::ui::raiz::EstadoCarga::Vacio => {
                return estado_vacio(cadena(Clave::AlbumesSinMusica), None);
            }
            _ => {}
        }

        if self.arrastre_album.is_some() && !cx.has_active_drag() {
            self.soltar_arrastre_album(cx);
        }
        self.sincronizar_resplandor(cx);
        let datos = self.datos_inicio();
        let albumes_favoritos = self.albumes_favoritos_visibles();
        if albumes_favoritos.is_empty()
            && datos.dia.is_empty()
            && datos.recientes.is_empty()
            && datos.favoritos.is_empty()
        {
            if self.estado == crate::ui::raiz::EstadoCarga::Escaneando {
                return estado_vacio(self.texto_escaneo(), None);
            }
            if self.coleccion.total_pistas == 0 {
                return estado_vacio(cadena(Clave::AlbumesSinMusica), None);
            }
            return estado_vacio(cadena(Clave::ComunSinResultados), None);
        }

        self.bounds_inicio_items.borrow_mut().clear();
        let estado_cursor = EstadoCursorInicio {
            cursor: self.cursor_lista.clone(),
            modo_teclado: self.modo_teclado,
            bounds: Rc::clone(&self.bounds_inicio_items),
            bounds_fila: Rc::clone(&self.bounds_fila_cursor),
        };
        let acciones = self.acciones_inicio_con(&datos);
        let foco_accion = |accion: AccionInicio| -> FocusHandle {
            acciones
                .iter()
                .position(|otra| *otra == accion)
                .and_then(|indice| self.focos_accion_contenido.get(indice).cloned())
                .unwrap_or_else(|| cx.focus_handle())
        };
        let foco_ver_albumes = foco_accion(AccionInicio::VerAlbumes);
        let foco_ver_todo = foco_accion(AccionInicio::VerTodo);
        let foco_play_canciones = foco_accion(AccionInicio::PlayCanciones);
        let foco_play_dia = foco_accion(AccionInicio::PlayDia);
        let foco_play_recientes = foco_accion(AccionInicio::PlayRecientes);

        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let hover_fila = color(paleta.hover_fila());
        let actual = self.cola.actual().map(|pista| pista.ruta.clone());
        let reproduciendo = self.reproduciendo;
        let debil = cx.entity().downgrade();
        let ancho_contenido =
            (a_diseno(f32::from(window.viewport_size().width)) - self.ancho_lateral).max(1.0);
        let mut caratulas_visibles: Vec<PathBuf> = Vec::new();
        let mut bloques: Vec<AnyElement> = Vec::new();

        let ancho_util = ancho_contenido;
        bloques.push(
            div()
                .w_full()
                .px(px(ESPACIO_M))
                .child(titulo_seccion(cadena(Clave::CategoriaInicio), acento))
                .into_any_element(),
        );
        if !albumes_favoritos.is_empty() || !datos.favoritos.is_empty() {
            let mut ver_albumes = Some(enlace_categoria_inicio(
                "inicio_ver_albumes",
                cadena(Clave::InicioVerAlbumes),
                CategoriaColeccion::Albumes,
                paleta,
                foco_ver_albumes,
                window,
                debil.clone(),
            ));
            let mut hijos_favoritos: Vec<AnyElement> = Vec::new();
            let mut fila_subtitulo = div()
                .w_full()
                .px(px(ESPACIO_M))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(ESPACIO_M))
                .child(subtitulo_seccion(cadena(Clave::InicioMisAlbumes), acento));
            if let Some(enlace) = ver_albumes.take() {
                fila_subtitulo = fila_subtitulo.child(enlace);
            }
            hijos_favoritos.push(fila_subtitulo.into_any_element());
            if !albumes_favoritos.is_empty() {
            let ancho_grid =
                (ancho_contenido + 2.0 * MARGEN_GRILLA - 2.0 * ESPACIO_M).max(1.0);
            let columnas =
                crate::ui::categorias::vistas::columnas_albumes_sin_tope(ancho_grid).max(1);
            self.columnas_albumes = columnas;
            let ancho_fila = columnas as f32 * LADO_PORTADA
                + columnas.saturating_sub(1) as f32 * SEPARACION_GRILLA;
            let permite_reordenar = self.puede_reordenar_favoritos();
            // Tras soltar se mantiene el muelle hasta que la llegada asienta.
            let animar_muelles =
                self.arrastre_album.is_some() || self.album_soltado.is_some();
            let plan = match self.arrastre_album.as_ref() {
                Some(estado) => plan_huecos_favoritos(
                    &albumes_favoritos,
                    columnas,
                    estado.desde_favoritos,
                    estado.sobre_favoritos,
                    estado.insercion,
                    permite_reordenar,
                ),
                None => PlanHuecosFavoritos::sin_arrastre(albumes_favoritos.len(), columnas),
            };
            let albumes_favoritos_set: HashSet<usize> = albumes_favoritos
                .iter()
                .map(|(_, indice)| *indice)
                .collect();
            let estilo = EstiloTarjetaAlbum {
                paleta,
                acento,
                pista_actual: actual.clone(),
                origen_cola: self.origen_cola.clone(),
                reproduciendo,
                resplandor: self.resplandor_album,
                hover: self.album_tarjeta_hover,
                cursor: self.cursor_lista.clone(),
                modo_teclado: self.modo_teclado,
                debil: debil.clone(),
                recien_soltado: self.album_soltado,
                portada_sin_fundido: self.albumes_sin_fundido_portada.clone(),
                album_con_boton_foco: if self.modo_teclado {
                    self.album_foco_accion
                } else {
                    None
                },
                permitir_arrastre: true,
                albumes_favoritos: albumes_favoritos_set,
            };
            let mut posiciones: Vec<Option<usize>> = vec![None; albumes_favoritos.len()];
            for slot in 0..plan.slots {
                if plan.hueco_destino == Some(slot) {
                    continue;
                }
                let compacto =
                    plan.hueco_origen.is_some() && plan.hueco_destino.is_some();
                let subyacente = if compacto {
                    let origen = plan.hueco_origen.unwrap_or(0);
                    let destino = plan.hueco_destino.unwrap_or(0);
                    let mut restante = if slot < destino {
                        slot
                    } else {
                        slot.saturating_sub(1)
                    };
                    if restante >= origen {
                        restante += 1;
                    }
                    restante
                } else {
                    match plan.hueco_destino {
                        Some(hueco) if slot > hueco => slot - 1,
                        _ => slot,
                    }
                };
                if plan.hueco_origen == Some(subyacente) {
                    continue;
                }
                if let Some(posicion) = posiciones.get_mut(subyacente) {
                    *posicion = Some(slot);
                }
            }
            let desplazamiento_inicio =
                a_diseno(f32::from(-self.handle_inicio.offset().y).max(0.0));
            let alto_vista = a_diseno(f32::from(window.viewport_size().height));
            let inicio_grid = self.inicio_favoritos_top.get();
            let virtualizar = !animar_muelles && inicio_grid.is_finite() && plan.filas > 8;
            let (fila_ini, fila_fin) = if virtualizar {
                let primera =
                    ((desplazamiento_inicio - inicio_grid).max(0.0) / ALTO_FILA_ALBUM).floor()
                        as usize;
                let ultima =
                    ((desplazamiento_inicio + alto_vista - inicio_grid).max(0.0) / ALTO_FILA_ALBUM)
                        .ceil() as usize;
                (primera.saturating_sub(2), (ultima + 3).min(plan.filas))
            } else {
                (0, plan.filas)
            };
            let mut grid = div()
                .relative()
                .w(px(ancho_fila))
                .h(px(plan.filas as f32 * ALTO_FILA_ALBUM));
            for (indice_visible, (posicion_guardada, album_indice)) in
                albumes_favoritos.iter().enumerate()
            {
                let Some(slot) = posiciones.get(indice_visible).copied().flatten() else {
                    grid = grid.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .w(px(0.0))
                            .h(px(0.0)),
                    );
                    continue;
                };
                let izquierda =
                    (slot % columnas) as f32 * (LADO_PORTADA + SEPARACION_GRILLA);
                let fila = slot / columnas;
                let arriba = fila as f32 * ALTO_FILA_ALBUM;
                let es_cursor =
                    estado_cursor.es_cursor(ZonaLista::InicioAlbumes, indice_visible);
                if virtualizar
                    && (fila < fila_ini || fila >= fila_fin)
                    && !es_cursor
                    && self.album_tarjeta_hover != Some(*album_indice)
                {
                    continue;
                }
                let Some(album) = self.coleccion.albums.get(*album_indice) else {
                    continue;
                };
                if let Some(ruta) = &album.caratula {
                    caratulas_visibles.push(ruta.clone());
                }
                let tarjeta = construir_tarjeta_album(
                    *album_indice,
                    album,
                    Some(indice_visible),
                    Some(*posicion_guardada),
                    false,
                    &estilo,
                );
                grid = grid.child(envolver_muelle_album(
                    &format!("inicio-fav-{album_indice}"),
                    izquierda,
                    arriba,
                    animar_muelles,
                    tarjeta,
                ));
                let bounds_map = Rc::clone(&self.bounds_inicio_items);
                let bounds_fila = Rc::clone(&self.bounds_fila_cursor);
                grid = grid.child(
                    canvas(
                        move |rect, _, _| {
                            bounds_map.borrow_mut().insert(
                                (ZonaLista::InicioAlbumes, indice_visible),
                                rect,
                            );
                            if es_cursor {
                                bounds_fila.set(Some((
                                    ZonaLista::InicioAlbumes,
                                    indice_visible,
                                    rect.origin,
                                )));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top(px(arriba))
                    .left(px(izquierda))
                    .w(px(LADO_PORTADA))
                    .h(px(ALTO_TARJETA_ALBUM)),
                );
            }
            if let Some(slot) = plan.hueco_destino {
                let izquierda =
                    (slot % columnas) as f32 * (LADO_PORTADA + SEPARACION_GRILLA);
                let arriba = (slot / columnas) as f32 * ALTO_FILA_ALBUM;
                let hueco = hueco_album(paleta, acento, "inicio-hueco-destino", slot);
                grid = grid.child(envolver_muelle_album(
                    "inicio-fav-hueco-destino",
                    izquierda,
                    arriba,
                    true,
                    hueco,
                ));
            }
            let bounds_grid = self.bounds_inicio_favoritos.clone();
            let inicio_cell = self.inicio_favoritos_top.clone();
            let handle_canvas = self.handle_inicio.clone();
            grid = grid.child(
                canvas(
                    move |rect, _, _| {
                        bounds_grid.set(rect);
                        let vista = handle_canvas.bounds();
                        if vista.size.width > px(0.0) {
                            let offset_y = f32::from(handle_canvas.offset().y);
                            inicio_cell.set(a_diseno(
                                f32::from(rect.origin.y)
                                    - f32::from(vista.origin.y)
                                    - offset_y,
                            ));
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
            hijos_favoritos.push(
                div()
                    .w_full()
                    .flex()
                    .justify_start()
                    .pl(px(ESPACIO_M))
                    .child(grid)
                    .into_any_element(),
            );
            }
            if !datos.favoritos.is_empty() {
                for pista in datos.favoritos.iter() {
                    if let Some(ruta) = &pista.caratula {
                        caratulas_visibles.push(ruta.clone());
                    }
                }
                let sonando = self.sonando_desde(OrigenCola::InicioFavoritos);
                let primera_hover =
                    self.inicio_principal_hover == Some(("inicio_favoritos", 0));
                let seccion = seccion_inicio(
                    "inicio_favoritos",
                    cadena(Clave::InicioCancionesFavoritas),
                    Rc::clone(&datos.favoritos),
                    OrigenCola::InicioFavoritos,
                    paleta,
                    ancho_util,
                    actual.as_deref(),
                    reproduciendo,
                    sonando,
                    primera_hover,
                    true,
                    true,
                    Some(foco_ver_todo),
                    ZonaLista::InicioCanciones,
                    &estado_cursor,
                    window,
                    hover_fila,
                    color_texto,
                    color_tenue,
                    sobre_acento,
                    acento,
                    debil.clone(),
                    foco_play_canciones,
                );
                hijos_favoritos.push(
                    div()
                        .w_full()
                        .pt(px(ESPACIO_L))
                        .child(seccion)
                        .into_any_element(),
                );
            }
            bloques.push(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .w_full()
                    .children(hijos_favoritos)
                    .into_any_element(),
            );
        }

        let mut secciones: Vec<(
            &'static str,
            &'static str,
            OrigenCola,
            Rc<Vec<Pista>>,
            bool,
        )> = Vec::new();
        if !datos.dia.is_empty() {
            secciones.push((
                "inicio_dia",
                cadena(Clave::InicioSeleccionDia),
                OrigenCola::InicioSeleccionDia,
                Rc::clone(&datos.dia),
                true,
            ));
        }
        if !datos.recientes.is_empty() {
            secciones.push((
                "inicio_recientes",
                cadena(Clave::InicioRecienAnadido),
                OrigenCola::InicioRecientes,
                Rc::clone(&datos.recientes),
                false,
            ));
        }
        let dos_columnas = dos_columnas_inicio(ancho_util);
        let ancho_columna = if dos_columnas {
            (ancho_util - ESPACIO_L) / 2.0 - 0.01
        } else {
            ancho_util
        };
        let columnas_secciones = if dos_columnas { 2 } else { 1 };
        let mut filas_secciones: Vec<AnyElement> = Vec::new();
        let mut fila_actual = div().flex().gap(px(ESPACIO_L)).w_full();
        let mut en_fila = 0usize;
        for (id, titulo, origen, pistas, destacada) in secciones {
            let (foco, zona) = if origen == OrigenCola::InicioSeleccionDia {
                (foco_play_dia.clone(), ZonaLista::InicioSeleccionDia)
            } else {
                (foco_play_recientes.clone(), ZonaLista::InicioRecientes)
            };
            for pista in pistas.iter() {
                if let Some(ruta) = &pista.caratula {
                    caratulas_visibles.push(ruta.clone());
                }
            }
            let sonando = self.sonando_desde(origen.clone());
            let primera_hover = self.inicio_principal_hover == Some((id, 0));
            let seccion = seccion_inicio(
                id,
                titulo,
                pistas,
                origen,
                paleta,
                ancho_columna,
                actual.as_deref(),
                reproduciendo,
                sonando,
                primera_hover,
                destacada,
                false,
                None,
                zona,
                &estado_cursor,
                window,
                hover_fila,
                color_texto,
                color_tenue,
                sobre_acento,
                acento,
                debil.clone(),
                foco,
            );
            fila_actual = fila_actual.child(
                div()
                    .w(px(ancho_columna))
                    .flex_shrink_0()
                    .child(seccion),
            );
            en_fila += 1;
            if en_fila == columnas_secciones {
                filas_secciones.push(fila_actual.into_any_element());
                fila_actual = div().flex().gap(px(ESPACIO_L)).w_full();
                en_fila = 0;
            }
        }
        if en_fila > 0 {
            filas_secciones.push(fila_actual.into_any_element());
        }
        if !filas_secciones.is_empty() {
            let rejilla = div()
                .flex()
                .flex_col()
                .gap(px(ESPACIO_L))
                .w_full()
                .children(filas_secciones);
            bloques.push(rejilla.into_any_element());
        }

        self.cache_caratulas
            .update(cx, |cache, _| cache.marcar_visibles(&caratulas_visibles));

        let alto_barra = espacio_barra_play(self.factor_seek.get());
        let fondo_pagina = color(paleta.fondo);
        let contenido = div()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .gap(px(ESPACIO_L))
            .pt(px(ALTO_BARRA_TITULO + MARGEN_GRILLA))
            .pb(px(alto_barra + ESPACIO_L))
            .children(bloques)
            .into_any_element();

        let offset = self.handle_inicio.offset();
        let desplazamiento = a_diseno(f32::from(-offset.y).max(0.0));
        self.titulo_categoria_barra =
            Some(desplazamiento >= umbral_titulo_categoria_barra());
        let sombra_sup = offset.y < px(-0.5);
        let handle_scroll = self.handle_inicio.clone();
        let handle_rueda = self.handle_inicio.clone();
        let handle_barra = self.handle_inicio.clone();
        let handle_muestreo = self.handle_inicio.clone();
        let offset_pintado = a_diseno(f32::from(offset.y));
        let entidad_muestreo = cx.entity().downgrade();
        let muestreo = muestreo_scroll(handle_muestreo, move |offset, _window, app| {
            let nuevo = a_diseno(f32::from(offset.y));
            if (nuevo - offset_pintado).abs() > 0.5 {
                entidad_muestreo
                    .update(app, |_this, cx| cx.notify())
                    .ok();
            }
        });

        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .child(
                div()
                    .id("inicio-scroll")
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&handle_scroll)
                    .child(contenido),
            )
            .child(muestreo)
            .child(sombra_superior_bajo_barra(
                "inicio-sup",
                fondo_pagina,
                sombra_sup,
            ))
            .child(RuedaSuave::nueva("rueda_inicio", handle_rueda).respetar_bloqueo())
            .child(
                BarraScroll::vertical_con_acento("barra_inicio", handle_barra, acento)
                    .respetar_bloqueo()
                    .con_inset_superior(ALTO_BARRA_TITULO)
                    .con_inset_inferior(alto_barra),
            )
            .into_any_element()
    }
}

fn titulo_seccion(texto: &'static str, color_texto: Hsla) -> Div {
    div()
        .font_family(familia_titulo())
        .text_size(px(TEXTO_TITULO))
        .line_height(px(alto_titulo_h4()))
        .font_weight(FontWeight::BOLD)
        .text_color(color_texto)
        .child(texto)
}

fn subtitulo_seccion(texto: &'static str, color_texto: Hsla) -> Div {
    div()
        .font_family(familia_titulo())
        .text_size(px(TEXTO_L))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color_texto)
        .child(texto)
}

fn enlace_categoria_inicio(
    id: &'static str,
    texto: &'static str,
    categoria: CategoriaColeccion,
    paleta: PaletaAlbum,
    foco: FocusHandle,
    window: &Window,
    debil: gpui::WeakEntity<Raiz>,
) -> AnyElement {
    let mut enlace = div()
        .id(id)
        .relative()
        .track_focus(&foco)
        .font_family(familia_ui())
        .text_size(px(TEXTO_M))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color(paleta.acento))
        .px(px(ESPACIO_S))
        .py(px(ESPACIO_S / 2.0))
        .rounded(px(4.0))
        .hover(|estilo| estilo.bg(color(paleta.hover())))
        .child(texto);
    if crate::comps::foco::anillo_visible(Some(&foco), window) {
        enlace = enlace.child(
            div()
                .absolute()
                .top(px(-2.0))
                .left(px(-2.0))
                .right(px(-2.0))
                .bottom(px(-2.0))
                .rounded(px(6.0))
                .border_2()
                .border_color(color(crate::tema::anillo_foco())),
        );
    }
    enlace = enlace.child(crate::comps::foco::observar_foco(foco));
    enlace
        .on_click(move |_, _, cx| {
            debil
                .update(cx, |this, cx| this.fijar_categoria(categoria, cx))
                .ok();
        })
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn fila_cancion_inicio(
    id: &'static str,
    indice: usize,
    pista: &Pista,
    pistas: &Rc<Vec<Pista>>,
    origen: &OrigenCola,
    debil: &gpui::WeakEntity<Raiz>,
    actual: Option<&Path>,
    reproduciendo: bool,
    con_duracion: bool,
    paleta: PaletaAlbum,
    color_texto: Hsla,
    color_tenue: Hsla,
    sobre_acento: Hsla,
    acento: Hsla,
    hover_fila: Hsla,
    zona: ZonaLista,
    estado_cursor: &EstadoCursorInicio,
) -> AnyElement {
    let es_actual = actual == Some(pista.ruta.as_path());
    let es_cursor = estado_cursor.es_cursor(zona, indice);
    let id_fila = SharedString::from(format!("inicio-{id}-{indice}"));
    let ruta_click = pista.ruta.clone();
    let ruta_menu = pista.ruta.clone();
    let titulo_menu = pista.titulo.clone();
    let pistas_click = Rc::clone(pistas);
    let origen_click = origen.clone();
    let debil_click = debil.clone();
    let debil_menu = debil.clone();
    let titulo_pista = pista.titulo.clone();
    let artista = artista_visible(&pista.artista).to_string();
    let duracion_pista = con_duracion.then(|| duracion(pista.duracion));
    let caratula = pista.caratula.clone();
    let indicador = if es_actual {
        indicador_o_reproducir(true, reproduciendo, false, acento)
            .unwrap_or_else(|| div().into_any_element())
    } else {
        div()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .opacity(if es_cursor { 1.0 } else { 0.0 })
            .group_hover(id_fila.clone(), |estilo| estilo.opacity(1.0))
            .child(
                svg()
                    .path(RUTA_ICONO_PLAY)
                    .size(px(ICONO_M))
                    .text_color(acento),
            )
            .into_any_element()
    };
    div()
        .group(id_fila.clone())
        .id(id_fila.clone())
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .w_full()
        .h(px(ALTO_FILA_LISTA))
        .px(px(ESPACIO_M))
        .gap(px(ESPACIO_M))
        .child(resalte_fila(id_fila, hover_fila, es_actual || es_cursor))
        .child(portada(
            caratula.as_ref(),
            LADO_PORTADA_LISTA,
            color(paleta.panel_alt),
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(GAP_TITULO_SUBTITULO))
                .child(div().flex().min_w(px(0.0)).child(titulo_fila(
                    titulo_pista,
                    es_actual,
                    color_texto,
                    acento,
                    sobre_acento,
                )))
                .child(subtitulo_fila(artista, color_tenue)),
        )
        .child(indicador)
        .when_some(duracion_pista, |elemento, duracion_pista| {
            elemento.child(duracion_fila(duracion_pista, color_tenue))
        })
        .child(estado_cursor.registrar(zona, indice, es_cursor))
        .on_mouse_down(MouseButton::Right, move |evento, _window, cx| {
            debil_menu
                .update(cx, |this, cx| {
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
                })
                .ok();
            cx.stop_propagation();
        })
        .on_click(move |_, window, cx| {
            debil_click
                .update(cx, |this, cx| {
                    this.activar_pista_o_abrir(&ruta_click, window, cx, |this, cx| {
                        this.reproducir_inicio(
                            origen_click.clone(),
                            &pistas_click,
                            Some(indice),
                            cx,
                        );
                    });
                })
                .ok();
        })
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn tarjeta_primera_inicio(
    id: &'static str,
    indice: usize,
    pista: &Pista,
    pistas: &Rc<Vec<Pista>>,
    origen: &OrigenCola,
    debil: &gpui::WeakEntity<Raiz>,
    actual: Option<&Path>,
    paleta: PaletaAlbum,
    color_texto: Hsla,
    color_tenue: Hsla,
    acento: Hsla,
    hovered: bool,
    sonando_primera: bool,
    zona: ZonaLista,
    estado_cursor: &EstadoCursorInicio,
) -> AnyElement {
    let es_actual = actual == Some(pista.ruta.as_path());
    let es_cursor = estado_cursor.es_cursor(zona, indice);
    let mostrar_boton = hovered || es_cursor;
    let titulo_pista = pista.titulo.clone();
    let artista = artista_visible(&pista.artista).to_string();
    let caratula = pista.caratula.clone();
    let id_grupo = SharedString::from(format!("inicio-{id}-primera-{indice}"));
    let ruta_play = pista.ruta.clone();
    let ruta_menu = pista.ruta.clone();
    let titulo_menu = pista.titulo.clone();
    let pistas_play = Rc::clone(pistas);
    let origen_play = origen.clone();
    let debil_play = debil.clone();
    let debil_menu = debil.clone();
    let icono_play = if sonando_primera {
        RUTA_ICONO_PAUSA
    } else {
        RUTA_ICONO_PLAY
    };
    let id_boton = SharedString::from(format!("inicio-{id}-primera-play-{indice}"));
    let mut boton_play = div()
        .id(id_boton)
        .size(px(crate::tema::LADO_BOTON_ICONO))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(color(crate::tema::panel_alt()))
        .shadow(vec![BoxShadow {
            color: crate::comps::tokens::con_alfa(0x000000, 0x66),
            offset: point(px(0.0), px(2.0)),
            blur_radius: px(6.0),
            spread_radius: px(0.0),
            inset: false,
        }])
        .child(
            svg()
                .path(icono_play)
                .size(px(ICONO_M))
                .text_color(color(crate::tema::texto())),
        );
    if mostrar_boton {
        boton_play = boton_play.on_click(move |_, _, cx| {
            debil_play
                .update(cx, |this, cx| {
                    if this.es_misma_cola(&origen_play)
                        && this.cola.actual().is_some_and(|p| p.ruta == ruta_play)
                    {
                        this.alternar_reproduccion(cx);
                    } else {
                        this.reproducir_inicio(origen_play.clone(), &pistas_play, Some(0), cx);
                    }
                })
                .ok();
        });
    }
    let boton_play = div()
        .absolute()
        .right(px(ESPACIO_S / 2.0))
        .child(boton_play)
        .with_spring(
            SharedString::from(format!("inicio-{id}-primera-play-hover-{indice}")),
            SpringAnimation::new(MUELLE_HOVER_ACCIONES_ALBUM)
                .to(if mostrar_boton { 1.0f32 } else { 0.0 })
                .from(0.0)
                .with_epsilon(0.01),
            move |el, progreso| {
                let progreso = progreso.clamp(0.0, 1.0);
                el.top(px(ESPACIO_S / 2.0 * progreso)).opacity(progreso)
            },
        );
    let mut cubierta = div()
        .relative()
        .flex_shrink_0()
        .child(portada(
            caratula.as_ref(),
            LADO_PORTADA,
            color(paleta.panel_alt),
        ));
    if es_actual {
        cubierta = cubierta.child(
            div()
                .absolute()
                .inset(px(-2.0))
                .rounded(px(8.0))
                .border_2()
                .border_color(acento),
        );
    }
    cubierta = cubierta.child(boton_play);
    let debil_hover = debil.clone();
    let id_estatica = id;
    let mut tarjeta = div()
        .group(id_grupo.clone())
        .id(id_grupo)
        .relative()
        .on_hover(move |dentro, _window, cx| {
            debil_hover
                .update(cx, |this, cx| {
                    let nuevo = if *dentro {
                        Some((id_estatica, indice))
                    } else if this.inicio_principal_hover == Some((id_estatica, indice)) {
                        None
                    } else {
                        this.inicio_principal_hover
                    };
                    if this.inicio_principal_hover != nuevo {
                        this.inicio_principal_hover = nuevo;
                        cx.notify();
                    }
                })
                .ok();
        })
        .flex()
        .flex_col()
        .items_center()
        .flex_shrink_0()
        .gap(px(GAP_TITULO_SUBTITULO))
        .w(px(LADO_PORTADA))
        .child(cubierta)
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .text_center()
                .truncate()
                .text_size(px(TEXTO_M))
                .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_FILA)))
                .font_family(familia_ui())
                .text_color(if es_actual { acento } else { color_texto })
                .child(titulo_pista),
        )
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .text_center()
                .truncate()
                .text_size(px(TEXTO_S))
                .line_height(px(alto_linea(TEXTO_S, INTERLINEADO_FILA)))
                .font_family(familia_ui())
                .text_color(color_tenue)
                .child(artista),
        );
    if es_cursor {
        tarjeta = tarjeta.child(
            div()
                .absolute()
                .inset(px(-4.0))
                .rounded(px(8.0))
                .border_2()
                .border_color(color(crate::tema::anillo_foco())),
        );
    }
    tarjeta
        .on_mouse_down(MouseButton::Right, move |evento, _window, cx| {
            debil_menu
                .update(cx, |this, cx| {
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
                })
                .ok();
            cx.stop_propagation();
        })
        .child(estado_cursor.registrar(zona, indice, es_cursor))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn seccion_inicio(
    id: &'static str,
    titulo: &'static str,
    pistas: Rc<Vec<Pista>>,
    origen: OrigenCola,
    paleta: PaletaAlbum,
    ancho: f32,
    actual: Option<&Path>,
    reproduciendo: bool,
    sonando: bool,
    primera_hover: bool,
    destacada: bool,
    es_subtitulo: bool,
    ver_todo: Option<FocusHandle>,
    zona: ZonaLista,
    estado_cursor: &EstadoCursorInicio,
    window: &Window,
    hover_fila: Hsla,
    color_texto: Hsla,
    color_tenue: Hsla,
    sobre_acento: Hsla,
    acento: Hsla,
    debil: gpui::WeakEntity<Raiz>,
    foco: FocusHandle,
) -> AnyElement {
    let pistas_play = Rc::clone(&pistas);
    let origen_play = origen.clone();
    let debil_play = debil.clone();
    let id_play = SharedString::from(format!("{id}_play"));
    let (icono, etiqueta) = if sonando {
        (RUTA_ICONO_PAUSA, cadena(Clave::ComunPausa))
    } else {
        (RUTA_ICONO_PLAY, cadena(Clave::InicioReproducirTodo))
    };
    let boton = BotonPixelado::nuevo(id_play, icono, true, move |_, _, cx| {
        debil_play
            .update(cx, |this, cx| {
                this.alternar_seccion_inicio(origen_play.clone(), &pistas_play, cx)
            })
            .ok();
    })
    .grande()
    .ampliar(AUMENTO_BOTON_PLAY)
    .redondo(true)
    .paleta(paleta)
    .foco(foco)
    .etiqueta(etiqueta);

    let mut cuerpo = div().flex().flex_col().gap(px(ESPACIO_S)).w_full();
    if !destacada {
        for (indice, pista) in pistas.iter().enumerate() {
            cuerpo = cuerpo.child(fila_cancion_inicio(
                id,
                indice,
                pista,
                &pistas,
                &origen,
                &debil,
                actual,
                reproduciendo,
                true,
                paleta,
                color_texto,
                color_tenue,
                sobre_acento,
                acento,
                hover_fila,
                zona,
                estado_cursor,
            ));
        }
    } else if let Some(primera) = pistas.first() {
        let max_derecha = (LADO_PORTADA / ALTO_FILA_LISTA).floor() as usize;
        let derecha = (pistas.len().saturating_sub(1)).min(max_derecha);
        let sonando_primera =
            sonando && actual == Some(primera.ruta.as_path());
        let mut bloque = div()
            .flex()
            .items_start()
            .w_full()
            .px(px(ESPACIO_M))
            .child(tarjeta_primera_inicio(
                id,
                0,
                primera,
                &pistas,
                &origen,
                &debil,
                actual,
                paleta,
                color_texto,
                color_tenue,
                acento,
                primera_hover,
                sonando_primera,
                zona,
                estado_cursor,
            ));
        if derecha > 0 {
            let mut columna = div().flex().flex_col().flex_1().min_w(px(0.0));
            for indice in 1..=derecha {
                let Some(pista) = pistas.get(indice) else {
                    continue;
                };
                columna = columna.child(fila_cancion_inicio(
                    id,
                    indice,
                    pista,
                    &pistas,
                    &origen,
                    &debil,
                    actual,
                    reproduciendo,
                    false,
                    paleta,
                    color_texto,
                    color_tenue,
                    sobre_acento,
                    acento,
                    hover_fila,
                    zona,
                    estado_cursor,
                ));
            }
            bloque = bloque.child(columna);
        }
        cuerpo = cuerpo.child(bloque);
        let inicio_abajo = 1 + derecha;
        if inicio_abajo < pistas.len() {
            let mut abajo = div().flex().flex_col().w_full();
            for indice in inicio_abajo..pistas.len() {
                let Some(pista) = pistas.get(indice) else {
                    continue;
                };
                abajo = abajo.child(fila_cancion_inicio(
                    id,
                    indice,
                    pista,
                    &pistas,
                    &origen,
                    &debil,
                    actual,
                    reproduciendo,
                    true,
                    paleta,
                    color_texto,
                    color_tenue,
                    sobre_acento,
                    acento,
                    hover_fila,
                    zona,
                    estado_cursor,
                ));
            }
            cuerpo = cuerpo.child(abajo);
        }
    }

    let titulo_el: AnyElement = if es_subtitulo {
        subtitulo_seccion(titulo, acento).into_any_element()
    } else {
        titulo_seccion(titulo, acento).into_any_element()
    };
    let mut acciones = div().flex().items_center().gap(px(ESPACIO_S));
    if let Some(foco_ver_todo) = ver_todo {
        acciones = acciones.child(enlace_categoria_inicio(
            "inicio_canciones_ver_todo",
            cadena(Clave::InicioVerTodo),
            CategoriaColeccion::Favoritos,
            paleta,
            foco_ver_todo,
            window,
            debil.clone(),
        ));
    }
    acciones = acciones.child(boton);
    div()
        .flex()
        .flex_col()
        .gap(px(ESPACIO_S))
        .w(px(ancho))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(ESPACIO_M))
                .w_full()
                .px(px(ESPACIO_M))
                .child(titulo_el)
                .child(acciones),
        )
        .child(cuerpo)
        .into_any_element()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::Duration;

    fn pista(ruta: &str, album: &str, agregado: u64) -> Pista {
        Pista {
            ruta: PathBuf::from(ruta),
            titulo: ruta.to_string(),
            artista: "Artista".to_string(),
            album: album.to_string(),
            album_artista: "Artista".to_string(),
            album_artista_tag: "Artista".to_string(),
            numero: 1,
            duracion: Duration::from_secs(60),
            agregado,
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
    fn la_seleccion_del_dia_prefiere_individuales_y_no_repite_album() {
        let mut albums = Vec::new();
        for i in 0..12 {
            albums.push(album(
                &format!("Single {i}"),
                vec![pista(&format!("/m/s{i}.flac"), &format!("Single {i}"), 0)],
            ));
        }
        albums.push(album(
            "Lleno",
            (0..20)
                .map(|i| pista(&format!("/m/l{i}.flac"), "Lleno", 0))
                .collect(),
        ));
        let elegidas = seleccion_del_dia(&albums, |_| true, 42);
        assert_eq!(elegidas.len(), 10);
        assert!(elegidas.iter().all(|p| p.album != "Lleno"));
    }

    #[test]
    fn la_seleccion_del_dia_completa_replicando_album_si_hacen_falta() {
        let albums = vec![
            album(
                "A",
                (0..8)
                    .map(|i| pista(&format!("/m/a{i}.flac"), "A", 0))
                    .collect(),
            ),
            album(
                "B",
                (0..8)
                    .map(|i| pista(&format!("/m/b{i}.flac"), "B", 0))
                    .collect(),
            ),
        ];
        let elegidas = seleccion_del_dia(&albums, |_| true, 7);
        assert_eq!(elegidas.len(), 10);
        let distintas: HashSet<&Path> = elegidas.iter().map(|p| p.ruta.as_path()).collect();
        assert_eq!(distintas.len(), 10);
        assert!(elegidas.iter().any(|p| p.album == "A"));
        assert!(elegidas.iter().any(|p| p.album == "B"));
    }

    #[test]
    fn la_seleccion_del_dia_se_oculta_con_menos_de_cinco() {
        let albums = vec![album(
            "A",
            (0..4)
                .map(|i| pista(&format!("/m/a{i}.flac"), "A", 0))
                .collect(),
        )];
        assert!(seleccion_del_dia(&albums, |_| true, 1).is_empty());
        let cinco = vec![album(
            "A",
            (0..5)
                .map(|i| pista(&format!("/m/a{i}.flac"), "A", 0))
                .collect(),
        )];
        assert_eq!(seleccion_del_dia(&cinco, |_| true, 1).len(), 5);
    }

    #[test]
    fn las_paradas_de_inicio_siguen_el_orden_visual() {
        let acciones = [
            AccionInicio::VerAlbumes,
            AccionInicio::VerTodo,
            AccionInicio::PlayCanciones,
            AccionInicio::PlayDia,
            AccionInicio::PlayRecientes,
        ];
        let paradas =
            construir_paradas_inicio(&acciones, true, true, true, true);
        use ParadaInicio::{Accion, Zona};
        assert_eq!(
            paradas,
            vec![
                Accion(AccionInicio::VerAlbumes),
                Zona(ZonaLista::InicioAlbumes),
                Accion(AccionInicio::VerTodo),
                Accion(AccionInicio::PlayCanciones),
                Zona(ZonaLista::InicioCanciones),
                Accion(AccionInicio::PlayDia),
                Zona(ZonaLista::InicioSeleccionDia),
                Accion(AccionInicio::PlayRecientes),
                Zona(ZonaLista::InicioRecientes),
            ]
        );
        assert_eq!(
            parada_vecina_inicio(&paradas, Zona(ZonaLista::InicioAlbumes), true),
            Some(Accion(AccionInicio::VerTodo))
        );
        assert_eq!(
            parada_vecina_inicio(&paradas, Zona(ZonaLista::InicioRecientes), true),
            None
        );
        let sin_albumes = construir_paradas_inicio(&acciones, false, true, true, true);
        assert_eq!(
            parada_vecina_inicio(
                &sin_albumes,
                Accion(AccionInicio::VerAlbumes),
                true
            ),
            Some(Accion(AccionInicio::VerTodo))
        );
    }

    #[test]
    fn bajar_en_la_rejilla_sale_de_la_seccion_sin_saltar_columnas() {
        use ZonaLista::InicioAlbumes;
        assert_eq!(indice_bajada_inicio(InicioAlbumes, 0, 5, 7), None);
        assert_eq!(indice_bajada_inicio(InicioAlbumes, 4, 5, 7), None);
        assert_eq!(indice_bajada_inicio(InicioAlbumes, 0, 10, 7), Some(7));
        assert_eq!(indice_bajada_inicio(InicioAlbumes, 3, 10, 7), None);
        assert_eq!(
            indice_bajada_inicio(ZonaLista::InicioRecientes, 0, 5, 1),
            Some(1)
        );
        assert_eq!(
            indice_bajada_inicio(ZonaLista::InicioRecientes, 4, 5, 1),
            None
        );
    }

    #[test]
    fn los_recientes_toman_cinco_por_fecha_y_respetan_el_filtro() {
        let albums = vec![album(
            "A",
            (0..8)
                .map(|i| pista(&format!("/m/a{i}.flac"), "A", i as u64))
                .collect(),
        )];
        let recientes = seleccionar_recientes(&albums, |ruta| {
            ruta != Path::new("/m/a7.flac")
        });
        assert_eq!(recientes.len(), 5);
        assert_eq!(recientes[0].ruta, PathBuf::from("/m/a6.flac"));
        assert!(recientes.iter().all(|p| p.ruta != PathBuf::from("/m/a7.flac")));
    }
}
