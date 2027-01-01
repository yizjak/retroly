//! Raíz del shell GPUI: estado, reproducción y maquetación base.
//!
//! Las vistas por área viven en módulos hermanos (`sidebar`, `barra_titulo`,
//! `ordenar`, `vistas`) y comparten este estado.

use crate::tema::{TEXTO_S, TEXTO_M};
use crate::tema::{ESPACIO_L, ESPACIO_S};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, Entity, FocusHandle,
    Focusable, Hsla, IntoElement, KeyDownEvent, KeyUpEvent,
    MouseButton, MouseDownEvent, Pixels,
    Point, Render, ScrollHandle, SharedString, Styled, Subscription, UniformListScrollHandle,
    Window, canvas, div, point, };
use crate::comps::tokens::px;
use gpui_base::input::{InputEvent, InputState};

use crate::ajustes::{
    Ajustes, CategoriaColeccion, IdiomaPreferido, OrdenAlbumes, OrdenArtistas,
    OrdenCanciones, OrdenFavoritos, PestanaLetras, TemaAplicacion,
};
use crate::coleccion::escaner;
use crate::coleccion::favoritos::Favoritos;
use crate::coleccion::favoritos_albumes::{FavoritosAlbumes, resolver_indice};
use crate::coleccion::indice;
use crate::coleccion::listas::Listas;
use crate::coleccion::models::{Album, Coleccion, HuellaArchivo, Pista};
use crate::comps::deslizador::volumen_al_paso;
use crate::ui::acciones::DialogoEliminar;
use crate::ui::caratulas::{CacheCaratulas, rotar_grande};
use crate::ui::reproductor::casete::{CachePlacasCasete, ClavePlacasCasete};
use crate::ui::reproductor::pantalla_completa::{EstadoPantalla, TransicionFondo};
use crate::ui::reproductor::letras::{ElegirLetra, EstadoLetras, VistaLetras};
use crate::ui::reproductor::barra_play::EdicionVolumen;
use crate::letras::cache::Pines;
use crate::letras::modelo::ResultadoBusqueda;
use crate::ui::menus::{
    MenuAlbum, MenuCancion, OrigenCancion,
};
use crate::ui::categorias::inicio::{
    AccionInicio, ParadaInicio, dos_columnas_inicio, indice_bajada_inicio,
};
use crate::ui::seleccion::{CursorLista, Seleccion, ZonaLista};
use crate::ui::tema::color;
use crate::idioma::{Clave, texto, texto_con};
use crate::utils::formatear::{duracion_escaneo, plural};
use crate::paleta_album::{PaletaAlbum, PaletasCaratula};
use crate::play::cola::Cola;
use crate::play::motor::{BANDAS_ONDA, DispositivoSalida, MotorAudio, OndaBarra};
use crate::recursos::{RUTA_ICONO_PAUSA, RUTA_ICONO_PLAY};
use crate::sesion::{OrigenCola, Sesion};
use crate::tema::{
    FAMILIA_UI, borde, fondo, panel, texto as texto_color, texto_tenue,
};

/// Botón de acción de una tarjeta de álbum enfocado con el teclado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BotonTarjetaAlbum {
    Favorito,
    Reproducir,
}

/// Destino del vuelo de una carátula desde una tarjeta a su detalle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DestinoTransicion {
    Album(usize),
    Artista(String),
}

/// Transición de vuelo de una carátula de la rejilla a su detalle.
#[derive(Debug, Clone)]
pub(super) struct TransicionCaratula {
    pub destino: DestinoTransicion,
    pub generacion: u64,
    pub origen: Bounds<Pixels>,
    pub rect_destino: Option<Bounds<Pixels>>,
}

/// Fases del pestañeo de la rejilla de álbumes al cambiar el número de columnas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FaseFundidoRejillaAlbumes {
    Estable,
    Saliendo,
    Entrando,
}

/// Apaga la rejilla, cambia las columnas en invisible y la enciende con el
/// layout nuevo.
#[derive(Debug, Clone, Copy)]
pub(super) struct FundidoRejillaAlbumes {
    fase: FaseFundidoRejillaAlbumes,
    columnas_pintadas: usize,
    columnas_destino: usize,
    opacidad: f32,
    progreso: f32,
    opacidad_inicio: f32,
}

fn suavizar_fundido(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl FundidoRejillaAlbumes {
    fn nueva() -> Self {
        Self {
            fase: FaseFundidoRejillaAlbumes::Estable,
            columnas_pintadas: 0,
            columnas_destino: 0,
            opacidad: 1.0,
            progreso: 0.0,
            opacidad_inicio: 1.0,
        }
    }

    fn columnas_pintadas(&self) -> usize {
        self.columnas_pintadas
    }

    fn activa(&self) -> bool {
        self.fase != FaseFundidoRejillaAlbumes::Estable
    }

    fn interactiva(&self) -> bool {
        self.fase == FaseFundidoRejillaAlbumes::Estable
    }

    /// Ajusta el estado a las columnas deseadas. Devuelve `true` cuando arranca
    /// o reinicia un fundido y hay que lanzar el bucle de frames.
    fn sincronizar(&mut self, deseadas: usize, total: usize, reduce_motion: bool) -> bool {
        let deseadas = deseadas.max(1);
        if self.columnas_pintadas == 0 {
            self.columnas_pintadas = deseadas;
            self.columnas_destino = deseadas;
            self.fase = FaseFundidoRejillaAlbumes::Estable;
            self.opacidad = 1.0;
            self.progreso = 0.0;
            self.opacidad_inicio = 1.0;
            return false;
        }
        let filas = |columnas: usize| {
            if total == 0 {
                0
            } else {
                total.div_ceil(columnas.max(1))
            }
        };
        // Cambiar de columnas sin cambiar el número de filas no reacomoda la
        // rejilla: se aplica al instante en vez de apagar y encender todo.
        if deseadas != self.columnas_pintadas
            && filas(deseadas) == filas(self.columnas_pintadas)
        {
            self.saltar_al_final_con(deseadas);
            return false;
        }
        if reduce_motion {
            self.saltar_al_final_con(deseadas);
            return false;
        }
        match self.fase {
            FaseFundidoRejillaAlbumes::Estable => {
                if deseadas != self.columnas_pintadas {
                    self.columnas_destino = deseadas;
                    self.iniciar_salida();
                    return true;
                }
            }
            FaseFundidoRejillaAlbumes::Saliendo => {
                self.columnas_destino = deseadas;
            }
            FaseFundidoRejillaAlbumes::Entrando => {
                if deseadas != self.columnas_pintadas {
                    if self.opacidad <= 0.01 {
                        self.columnas_pintadas = deseadas;
                        self.columnas_destino = deseadas;
                    } else {
                        self.columnas_destino = deseadas;
                        self.iniciar_salida();
                        return true;
                    }
                }
            }
        }
        false
    }

    fn iniciar_salida(&mut self) {
        self.fase = FaseFundidoRejillaAlbumes::Saliendo;
        self.progreso = 0.0;
        self.opacidad_inicio = self.opacidad;
    }

    fn saltar_al_final_con(&mut self, deseadas: usize) {
        self.columnas_pintadas = deseadas;
        self.columnas_destino = deseadas;
        self.fase = FaseFundidoRejillaAlbumes::Estable;
        self.opacidad = 1.0;
        self.progreso = 0.0;
        self.opacidad_inicio = 1.0;
    }

    fn saltar_al_final(&mut self) {
        self.saltar_al_final_con(self.columnas_destino.max(1));
    }

    /// Avanza el fundido `dt` segundos. Devuelve `true` mientras siga activo.
    fn avanzar(&mut self, dt: f32) -> bool {
        match self.fase {
            FaseFundidoRejillaAlbumes::Estable => false,
            FaseFundidoRejillaAlbumes::Saliendo => {
                let duracion =
                    (crate::tema::MS_FUNDIDO_REJILLA_SALIDA as f32 / 1000.0).max(0.001);
                self.progreso = (self.progreso + dt.max(0.0) / duracion).min(1.0);
                self.opacidad =
                    self.opacidad_inicio * (1.0 - suavizar_fundido(self.progreso));
                if self.progreso >= 1.0 {
                    self.columnas_pintadas = self.columnas_destino;
                    self.opacidad = 0.0;
                    self.fase = FaseFundidoRejillaAlbumes::Entrando;
                    self.progreso = 0.0;
                    self.opacidad_inicio = 0.0;
                }
                true
            }
            FaseFundidoRejillaAlbumes::Entrando => {
                let duracion =
                    (crate::tema::MS_FUNDIDO_REJILLA_ENTRADA as f32 / 1000.0).max(0.001);
                self.progreso = (self.progreso + dt.max(0.0) / duracion).min(1.0);
                self.opacidad = suavizar_fundido(self.progreso);
                if self.progreso >= 1.0 {
                    self.opacidad = 1.0;
                    self.fase = FaseFundidoRejillaAlbumes::Estable;
                    self.progreso = 0.0;
                    self.opacidad_inicio = 1.0;
                    return false;
                }
                true
            }
        }
    }
}

/// Tipo de asa de arrastre de filas (cola o lista propia).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TipoArrastreFila {
    Cola,
    Lista,
}

/// Estado del arrastre vivo de una fila.
#[derive(Debug, Clone)]
pub(super) struct ArrastreFilaEstado {
    pub tipo: TipoArrastreFila,
    pub indice: usize,
}

/// Payload de `on_drag` para las asas de filas (cola y listas).
#[derive(Debug, Clone)]
pub(super) struct ArrastreFila {
    pub tipo: TipoArrastreFila,
    pub indice: usize,
}

/// Payload de `on_drag` para arrastrar la tarjeta de un álbum.
#[derive(Debug, Clone)]
pub(super) struct ArrastreAlbum {
    pub album: usize,
    /// Posición guardada en `FavoritosAlbumes` si se arrastra desde el carril.
    pub desde_favoritos: Option<usize>,
}

/// Estado del arrastre de un álbum y su destino actual en el carril.
#[derive(Debug, Clone)]
pub(super) struct ArrastreAlbumEstado {
    pub album: usize,
    pub desde_favoritos: Option<usize>,
    /// El puntero está sobre el carril o la banda de soltado.
    pub sobre_favoritos: bool,
    /// Posición de inserción dentro de los favoritos visibles.
    pub insercion: usize,
}

const MS_RELOJ_SONANDO: u64 = 33;
const MS_RELOJ_PAUSA: u64 = 250;
const MS_GUARDADO: u64 = 400;
/// Margen tras un seek para que el reloj no pise el arrastre del usuario.
const MS_GRACIA_SEEK: u64 = 400;
/// Tope de extrapolación entre dos lecturas del reloj.
const MS_EXTRAPOLACION_POSICION: u64 = 500;

/// Vista activa del shell GPUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Vista {
    Principal,
    Album(usize),
    Artista(String),
    Lista(u64),
}

/// Regiones de la ventana que recorre `Tab` en el shell GPUI, en el mismo
/// orden: sidebar, contenido, barra y reproductor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SeccionFoco {
    Sidebar,
    Contenido,
    BarraTitulo,
    Reproductor,
}

impl SeccionFoco {
    pub(super) const TODAS: [Self; 4] = [
        Self::Sidebar,
        Self::Contenido,
        Self::BarraTitulo,
        Self::Reproductor,
    ];
}

/// Estado del escaneo inicial de la colección.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EstadoCarga {
    Escaneando,
    Listo,
    Vacio,
}

/// Intervalo entre actualizaciones de la colección parcial del escaneo en vivo.
pub(super) const MS_LOTE_ESCANEO: u64 = 150;

pub(super) enum EventoEscaneo {
    Pista(Pista),
    Fin(Box<escaner::ResultadoEscaneo>),
}

/// Categorías del sidebar en su orden visual.
pub(super) const CATEGORIAS_SIDEBAR: [CategoriaColeccion; 6] = [
    CategoriaColeccion::Inicio,
    CategoriaColeccion::Albumes,
    CategoriaColeccion::Canciones,
    CategoriaColeccion::Artistas,
    CategoriaColeccion::Favoritos,
    CategoriaColeccion::Listas,
];

/// Tiempos y desplazamiento de la transición animada entre categorías.
const MS_SALIDA_CATEGORIA: u64 = 130;
const MS_ENTRADA_CATEGORIA: u64 = 165;
const MS_FRAME_CATEGORIA: u64 = 16;
const DESPLAZAMIENTO_CATEGORIA: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FaseTransicionCategoria {
    Estable,
    Salida,
    Entrada,
}

/// Estado de la transición animada al cambiar de categoría en el sidebar.
#[derive(Debug, Clone, Copy)]
pub(super) struct TransicionCategoria {
    /// +1 si el destino está más abajo en el sidebar, -1 si está más arriba.
    direccion: f32,
    /// Categoría pendiente mientras la página actual sale; `None` cuando ya
    /// se mostró el destino (fase de entrada).
    pub(super) destino: Option<CategoriaColeccion>,
    fase: FaseTransicionCategoria,
    inicio: Instant,
    velo_inicio: f32,
    offset_inicio: f32,
    velo: f32,
    offset: f32,
    /// Paleta efectiva al arrancar la transición; la nueva se alcanza con
    /// `mezcla_paleta` durante la entrada.
    paleta_desde: Option<PaletaAlbum>,
    mezcla_paleta: f32,
    /// Si la página de partida tenía el degradado superior de scroll; se
    /// conserva durante toda la transición y solo se decide al aterrizar.
    sombra_desde: bool,
}

/// Curva suave (smoothstep) de la salida.
fn suavizar_salida(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl TransicionCategoria {
    /// Estado en reposo: el envoltorio permanece montado, sin velo ni desplazamiento.
    fn estable() -> Self {
        Self {
            direccion: 1.0,
            destino: None,
            fase: FaseTransicionCategoria::Estable,
            inicio: Instant::now(),
            velo_inicio: 0.0,
            offset_inicio: 0.0,
            velo: 0.0,
            offset: 0.0,
            paleta_desde: None,
            mezcla_paleta: 1.0,
            sombra_desde: false,
        }
    }

    fn activa(&self) -> bool {
        self.fase != FaseTransicionCategoria::Estable
    }

    fn en_salida(&self) -> bool {
        self.fase == FaseTransicionCategoria::Salida
    }

    /// Arranca una salida conservando el velo y el desplazamiento actuales
    /// (así una interrupción durante la entrada no salta de posición).
    #[allow(clippy::too_many_arguments)]
    fn salida_desde(
        &self,
        destino: CategoriaColeccion,
        direccion: f32,
        ahora: Instant,
        paleta_desde: PaletaAlbum,
        sombra_desde: bool,
    ) -> Self {
        Self {
            direccion,
            destino: Some(destino),
            fase: FaseTransicionCategoria::Salida,
            inicio: ahora,
            velo_inicio: self.velo,
            offset_inicio: self.offset,
            velo: self.velo,
            offset: self.offset,
            paleta_desde: Some(paleta_desde),
            mezcla_paleta: 0.0,
            sombra_desde,
        }
    }

    /// Cambia el destino durante una salida sin reiniciar el fundido, salvo
    /// que cambie el sentido (entonces reancla para no saltar de posición).
    fn cambiar_destino(&mut self, destino: CategoriaColeccion, direccion: f32, ahora: Instant) {
        self.destino = Some(destino);
        if (self.direccion - direccion).abs() > f32::EPSILON {
            self.direccion = direccion;
            self.inicio = ahora;
            self.velo_inicio = self.velo;
            self.offset_inicio = self.offset;
        }
    }

    /// Cancela una salida pendiente y vuelve a mostrar la página actual.
    fn cancelar_salida(&mut self, ahora: Instant) {
        self.destino = None;
        self.fase = FaseTransicionCategoria::Entrada;
        self.inicio = ahora;
        self.velo_inicio = self.velo;
        self.offset_inicio = self.offset;
    }

    /// Avanza la fase actual. Devuelve la categoría a aplicar cuando termina
    /// la salida; en ese momento la entrada arranca con su propio reloj.
    fn avanzar(&mut self, ahora: Instant, reduce_motion: bool) -> Option<CategoriaColeccion> {
        if reduce_motion {
            let destino = if self.fase == FaseTransicionCategoria::Salida {
                self.destino
            } else {
                None
            };
            self.terminar();
            return destino;
        }
        match self.fase {
            FaseTransicionCategoria::Estable => None,
            FaseTransicionCategoria::Salida => {
                let duracion = MS_SALIDA_CATEGORIA as f32 / 1000.0;
                let t = (ahora.saturating_duration_since(self.inicio).as_secs_f32() / duracion)
                    .clamp(0.0, 1.0);
                let suave = suavizar_salida(t);
                let objetivo = -DESPLAZAMIENTO_CATEGORIA * self.direccion;
                self.velo = self.velo_inicio + (1.0 - self.velo_inicio) * suave;
                self.offset = self.offset_inicio + (objetivo - self.offset_inicio) * suave;
                if t < 1.0 {
                    return None;
                }
                let destino = self.destino;
                if destino.is_some() {
                    self.velo = 1.0;
                    self.destino = None;
                    self.fase = FaseTransicionCategoria::Entrada;
                    self.inicio = ahora;
                    self.velo_inicio = 1.0;
                    self.offset_inicio = DESPLAZAMIENTO_CATEGORIA * self.direccion;
                    self.offset = self.offset_inicio;
                    self.mezcla_paleta = 0.0;
                } else {
                    self.terminar();
                }
                destino
            }
            FaseTransicionCategoria::Entrada => {
                let duracion = MS_ENTRADA_CATEGORIA as f32 / 1000.0;
                let t = (ahora.saturating_duration_since(self.inicio).as_secs_f32() / duracion)
                    .clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t).powi(3);
                self.velo = self.velo_inicio * (1.0 - ease);
                self.offset = self.offset_inicio * (1.0 - ease);
                self.mezcla_paleta = ease;
                if t >= 1.0 {
                    self.terminar();
                }
                None
            }
        }
    }

    fn terminar(&mut self) {
        self.fase = FaseTransicionCategoria::Estable;
        self.destino = None;
        self.velo = 0.0;
        self.offset = 0.0;
        self.paleta_desde = None;
        self.mezcla_paleta = 1.0;
    }
}

/// Sentido del desplazamiento entre dos categorías según su orden en el
/// sidebar: bajar (+1) hace salir la página hacia arriba y entrar la nueva
/// desde abajo; subir (-1), al revés.
fn direccion_categoria(actual: CategoriaColeccion, destino: CategoriaColeccion) -> f32 {
    let posicion = |categoria| {
        CATEGORIAS_SIDEBAR
            .iter()
            .position(|c| *c == categoria)
            .unwrap_or(0)
    };
    if posicion(destino) >= posicion(actual) {
        1.0
    } else {
        -1.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClaveVisibles {
    coleccion: u64,
    favoritos: u64,
    favoritos_albumes: u64,
    orden: u8,
    invertir: bool,
    carpeta: Option<PathBuf>,
}

struct EntradaVisibles<T> {
    clave: ClaveVisibles,
    valor: Rc<T>,
}

#[derive(Default)]
pub(super) struct CacheVisibles {
    albumes: Option<EntradaVisibles<Vec<usize>>>,
    albumes_favoritos: Option<EntradaVisibles<Vec<(usize, usize)>>>,
    artistas: Option<EntradaVisibles<Vec<(String, usize, Option<PathBuf>)>>>,
    canciones: Option<EntradaVisibles<Vec<Pista>>>,
    favoritos: Option<EntradaVisibles<Vec<Pista>>>,
    favoritos_todos: Option<EntradaVisibles<Vec<Pista>>>,
}

/// Datos de la lista de cola que no dependen del modo teclado ni del scroll.
pub(super) struct CacheColaModal {
    pub(super) version_cola: u64,
    pub(super) version_favoritos: u64,
    pub(super) pistas: Arc<Vec<Pista>>,
    pub(super) orden_rutas: Arc<Vec<PathBuf>>,
    pub(super) favoritos_actuales: Arc<Vec<bool>>,
}

impl Default for CacheColaModal {
    fn default() -> Self {
        Self {
            version_cola: u64::MAX,
            version_favoritos: u64::MAX,
            pistas: Arc::new(Vec::new()),
            orden_rutas: Arc::new(Vec::new()),
            favoritos_actuales: Arc::new(Vec::new()),
        }
    }
}

pub struct Raiz {
    pub(super) ajustes: Ajustes,
    /// Rutas de `argv` pendientes de abrir cuando termine la carga del índice.
    pub(super) rutas_iniciales_pendientes: Vec<PathBuf>,
    pub(super) coleccion: Arc<Coleccion>,
    pub(super) huellas: Arc<BTreeMap<PathBuf, HuellaArchivo>>,
    pub(super) canciones: Rc<Vec<Pista>>,
    pub(super) estado: EstadoCarga,
    pub(super) favoritos: Favoritos,
    pub(super) favoritos_albumes: FavoritosAlbumes,
    pub(super) listas: Listas,

    pub(super) categoria: CategoriaColeccion,
    /// Transición animada entre categorías del sidebar (`None` hasta el
    /// primer cambio; después queda en fase de entrada estable).
    pub(super) transicion_categoria: Option<TransicionCategoria>,
    pub(super) vista: Vista,
    /// Texto actual del campo de búsqueda (se conserva al cerrar).
    pub(super) consulta_busqueda: String,
    /// Alcance heredado de la vista actual; `None` = búsqueda global.
    pub(super) alcance_busqueda: Option<crate::ui::busqueda::AlcanceBusqueda>,
    pub(super) cache_resultados:
        RefCell<Option<crate::ui::busqueda::CacheResultados>>,
    pub(super) bounds_contenedor_derecha: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_chip_busqueda: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_caja_busqueda: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_panel_busqueda: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_selector_busqueda: Rc<Cell<Bounds<Pixels>>>,
    pub(super) selector_busqueda_abierto: bool,
    pub(super) generacion_selector_busqueda: u64,
    pub(super) indice_selector_busqueda: usize,
    pub(super) resultados_expandidos: [bool; 4],
    pub(super) buscador_abierto: bool,
    pub(super) buscador_cerrando: bool,
    /// Tras el fundido de salida el botón de buscar sale del layout para que
    /// la zona de arrastre de la topbar ocupe su hueco.
    pub(super) boton_buscar_retirado: bool,
    pub(super) generacion_buscador: u64,
    pub(super) foco_chip_busqueda: FocusHandle,
    pub(super) foco_limpiar_busqueda: FocusHandle,
    pub(super) foco_cerrar_busqueda: FocusHandle,
    pub(super) foco_raiz: FocusHandle,
    /// Contenedor de cada sección para la navegación por áreas (`Tab`).
    pub(super) foco_area_sidebar: FocusHandle,
    pub(super) foco_area_contenido: FocusHandle,
    pub(super) foco_area_barra: FocusHandle,
    pub(super) foco_area_reproductor: FocusHandle,
    /// Focos estables de los botones de acción de la cabecera del contenido
    /// (álbum, artista, lista, canciones, favoritos y listas).
    pub(super) focos_accion_contenido: [FocusHandle; 6],
    /// Foco pendiente en la primera acción al entrar en una vista.
    pub(super) foco_accion_contenido_pendiente: Option<usize>,
    pub(super) ultima_accion_contenido: usize,
    pub(super) input_busqueda: Entity<InputState>,
    _suscripcion_busqueda: Subscription,
    pub(super) barra_lateral_contraida: bool,
    pub(super) ancho_lateral: f32,
    pub(super) opacidad_textos_lateral: f32,
    /// Fila del sidebar bajo el puntero (para teñir texto y recuento con el acento).
    pub(super) sidebar_hover: Option<&'static str>,
    pub(super) generacion_lateral: u64,
    pub(super) orden_abierto: bool,
    pub(super) orden_cerrando: bool,
    /// Si el panel abierto de la barra es el de carpetas (si no, el de orden).
    pub(super) popup_carpetas: bool,
    pub(super) generacion_orden: u64,
    pub(super) indice_foco_orden: Option<usize>,
    pub(super) bounds_orden: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_carpetas: Rc<Cell<Bounds<Pixels>>>,
    pub(super) clic_en_orden: bool,
    /// Carpeta raíz por la que filtran las vistas de la colección; `None` = todas.
    pub(super) carpeta_filtro: Option<PathBuf>,
    pub(super) salida_atras: bool,
    pub(super) generacion_salida_atras: u64,
    pub(super) foco_boton_atras: FocusHandle,
    pub(super) foco_boton_buscar: FocusHandle,
    pub(super) foco_boton_ordenar: FocusHandle,
    pub(super) foco_boton_carpetas: FocusHandle,
    pub(super) foco_bucle_modal: FocusHandle,
    //NoRevisadoLinux: botones propios de ventana solo en Windows; en Linux
    //quedan fuera de la lista de foco de la barra.
    pub(super) foco_minimizar_barra: FocusHandle,
    pub(super) foco_maximizar_barra: FocusHandle,
    pub(super) foco_cerrar_barra: FocusHandle,
    pub(super) foco_sidebar_alternar: FocusHandle,
    pub(super) foco_sidebar_actualizar: FocusHandle,
    pub(super) foco_sidebar_atajos: FocusHandle,
    pub(super) foco_sidebar_ajustes: FocusHandle,
    pub(super) focos_categoria: [FocusHandle; 6],
    pub(super) paletas_album: HashMap<PathBuf, Option<PaletasCaratula>>,
    pub(super) paletas_pendientes: HashSet<PathBuf>,
    pub(super) cache_caratulas: Entity<CacheCaratulas>,
    caratulas_fijadas: Vec<PathBuf>,
    /// Portada grande de la pista en curso y de la anterior: la antepasada
    /// se libera al cambiar de pista.
    caratula_grande_actual: Option<PathBuf>,
    caratula_grande_anterior: Option<PathBuf>,
    pub(super) ultima_paleta_interfaz: Option<PaletaAlbum>,
    cache_visibles: RefCell<CacheVisibles>,
    pub(super) cache_inicio: RefCell<crate::ui::categorias::inicio::CacheInicio>,
    pub(super) cache_cola_modal: CacheColaModal,
    pub(super) revision_coleccion: u64,
    pista_en_coleccion_cache: Option<(u64, PathBuf, bool)>,
    ajustes_sucios: bool,
    guardado_programado: bool,

    pub(super) motor: Option<MotorAudio>,
    /// Dispositivos de salida disponibles, refrescados al abrir el menú.
    pub(super) dispositivos_salida: Vec<DispositivoSalida>,
    pub(super) cola: Cola,
    pub(super) origen_cola: OrigenCola,
    pub(super) bucle: bool,
    pub(super) repetir_actual: bool,
    pub(super) reproduciendo: bool,
    pub(super) posicion: Duration,
    /// Instante de la última lectura del motor que fijó `posicion`.
    pub(super) instante_posicion: Instant,
    pub(super) pendiente_reanudar: Option<Duration>,
    pub(super) volumen: f32,

    pub(super) restauracion_pendiente: Option<Sesion>,
    pub(super) sesion_guardada: Sesion,

    pub(super) bounds_progreso: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_volumen: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_popup_volumen: Rc<Cell<Bounds<Pixels>>>,
    pub(super) ultimo_seek: Option<Instant>,
    pub(super) handle_canciones: UniformListScrollHandle,
    pub(super) handle_favoritos: UniformListScrollHandle,
    pub(super) handle_listas: UniformListScrollHandle,
    pub(super) handle_albumes: ScrollHandle,
    pub(super) handle_inicio: ScrollHandle,
    pub(super) handle_artistas: UniformListScrollHandle,
    pub(super) handle_detalle: UniformListScrollHandle,
    pub(super) handle_cola: UniformListScrollHandle,
    pub(super) handle_resultados: UniformListScrollHandle,
    pub(super) aviso: Option<SharedString>,
    pub(super) aviso_error: bool,
    pub(super) aviso_generacion: u64,

    pub(super) scroll_unificado: gpui::ScrollHandle,
    pub(super) alto_titulo_detalle: f32,
    pub(super) bounds_detalle: Rc<Cell<Bounds<Pixels>>>,
    pub(super) transicion_caratula: Option<TransicionCaratula>,
    pub(super) generacion_transicion_caratula: u64,
    pub(super) album_tarjeta_hover: Option<usize>,
    /// Portada del detalle de álbum bajo el puntero.
    pub(super) portada_album_hover: bool,
    /// Tarjeta principal de Inicio bajo el puntero: `(id de sección, índice)`.
    pub(super) inicio_principal_hover: Option<(&'static str, usize)>,
    /// Fila de pista bajo el ratón; su botón de reproducir solo ocupa hueco
    /// mientras está visible.
    pub(super) fila_hover: Option<(ZonaLista, usize)>,
    /// Álbum y botón de su tarjeta enfocados desde el cursor de teclado.
    pub(super) album_foco_accion: Option<(usize, BotonTarjetaAlbum)>,
    pub(super) arrastre_album: Option<ArrastreAlbumEstado>,
    /// Rectángulo visible de la grilla de Álbumes.
    pub(super) bounds_lista_albumes: Rc<Cell<Bounds<Pixels>>>,
    /// Rectángulo de la grilla de álbumes favoritos de Inicio.
    pub(super) bounds_inicio_favoritos: Rc<Cell<Bounds<Pixels>>>,
    /// Bounds de cada elemento con cursor de Inicio para desplazarlo al enfocar.
    pub(super) bounds_inicio_items:
        Rc<std::cell::RefCell<HashMap<(crate::ui::seleccion::ZonaLista, usize), Bounds<Pixels>>>>,
    /// Bounds de cada tarjeta de álbum de la página de artista para el scroll.
    pub(super) bounds_albumes_artista: Rc<std::cell::RefCell<HashMap<usize, Bounds<Pixels>>>>,
    /// Columnas con las que se pintó por última vez la lista de Álbumes o los
    /// favoritos de Inicio.
    pub(super) columnas_albumes: usize,
    /// Y del contenido donde empiezan las filas de la grilla de Álbumes.
    pub(super) inicio_filas_grilla_albumes: f32,
    /// Día calendario local visto por última vez; el reloj lo compara para
    /// renovar la selección del día sin esperar a otra interacción.
    pub(super) dia_local_actual: u64,
    /// Álbum recién soltado y generación para animar su llegada a la lista.
    pub(super) album_soltado: Option<(usize, u64)>,
    /// Álbumes cuya portada se mantiene sin fundido tras soltarlos para que no
    /// parpadee al remontar la tarjeta; se limpia al salir de la vista.
    ///
    /// Es un conjunto y no solo el último soltado porque, si se reemplazara por
    /// cada nuevo soltado, los anteriores volverían a montar el fundido de
    /// entrada y parpadearían.
    pub(super) albumes_sin_fundido_portada: HashSet<usize>,
    pub(super) generacion_album_soltado: u64,
    pub(super) resplandor_album: f32,
    pub(super) resplandor_reproduciendo: bool,
    pub(super) generacion_resplandor: u64,
    pub(super) fundido_rejilla_albumes: FundidoRejillaAlbumes,
    pub(super) generacion_fundido_rejilla_albumes: u64,

    pub(super) modo_teclado: bool,
    pub(super) cursor_lista: Option<CursorLista>,
    pub(super) seleccion_lista: Option<Seleccion>,
    pub(super) bounds_fila_cursor: Rc<Cell<Option<(ZonaLista, usize, Point<Pixels>)>>>,
    pub(super) bounds_cursor_lista: Rc<Cell<Bounds<Pixels>>>,

    pub(super) menu_cancion: Option<MenuCancion>,
    pub(super) menu_album: Option<MenuAlbum>,
    pub(super) generacion_menu_cancion: u64,
    pub(super) generacion_menu_album: u64,
    pub(super) generacion_submenu_menu: u64,
    pub(super) scroll_menu: gpui::ScrollHandle,
    pub(super) scroll_submenu_listas: gpui::ScrollHandle,
    pub(super) scroll_submenu_cola: gpui::ScrollHandle,
    pub(super) bounds_opciones_album: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_opciones_lista: Rc<Cell<Bounds<Pixels>>>,
    pub(super) dialogo_eliminar: Option<DialogoEliminar>,
    pub(super) generacion_confirmacion: u64,
    pub(super) eligiendo_archivo: bool,
    pub(super) eligiendo_carpeta: bool,

    pub(super) menu_lista: Option<crate::ui::menus::MenuLista>,
    pub(super) generacion_menu_lista: u64,
    pub(super) formulario_lista: Option<crate::ui::formulario::FormularioLista>,
    pub(super) editor_metadatos: Option<crate::ui::edicion::Editor>,
    pub(super) fusion: Option<crate::ui::edicion::Fusion>,
    pub(super) fusion_guardando: bool,
    pub(super) atajos_modal: Option<crate::ui::modales::ModalSimple>,
    pub(super) info_pista_modal: Option<crate::ui::modales::ModalSimple>,
    pub(super) cola_modal: Option<crate::ui::modales::ModalSimple>,
    pub(super) origen_panel_cola: crate::ui::modales::OrigenColaPanel,
    pub(super) estado_cola: crate::ui::modales::EstadoCola,
    pub(super) progreso_cola: f32,
    pub(super) progreso_cierre_cola: f32,
    pub(super) generacion_cola: u64,
    pub(super) inicio_cola: Option<Instant>,
    pub(super) cola_frame_activo: bool,
    pub(super) cola_scroll_actual_pendiente: bool,
    pub(super) ajustes_modal: Option<crate::ui::ajustes_modal::EstadoAjustes>,
    pub(super) actualizacion: crate::ui::actualizacion::EstadoActualizacion,
    pub(super) bienvenida_abierta: bool,
    pub(super) bienvenida_carpetas: Vec<PathBuf>,
    pub(super) bienvenida_carpetas_previas: Vec<PathBuf>,
    pub(super) bienvenida_tema: TemaAplicacion,
    pub(super) bienvenida_idioma: IdiomaPreferido,
    pub(super) foco_bienvenida_panel: FocusHandle,
    pub(super) focos_bienvenida_tema: [FocusHandle; 3],
    pub(super) foco_bienvenida_idioma: FocusHandle,
    pub(super) focos_bienvenida_idioma_opcion: [FocusHandle; 4],
    pub(super) bounds_bienvenida_idioma: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bienvenida_desplegable_abierto: bool,
    pub(super) bienvenida_desplegable_resaltado: usize,
    pub(super) bienvenida_desplegable_cerrando: bool,
    pub(super) bienvenida_desplegable_generacion: u64,
    pub(super) foco_bienvenida_agregar: FocusHandle,
    pub(super) foco_bienvenida_defecto: FocusHandle,
    pub(super) foco_bienvenida_salir: FocusHandle,
    pub(super) foco_bienvenida_aceptar: FocusHandle,
    pub(super) cinta_iso: crate::ui::ajustes_modal::FaseCintaIso,
    pub(super) generacion_cinta_iso: u64,

    pub(super) arrastre_fila: Option<ArrastreFilaEstado>,
    pub(super) bounds_lista_arrastre: Rc<Cell<Bounds<Pixels>>>,
    pub(super) indice_fantasma_arrastre: Rc<Cell<usize>>,
    pub(super) fantasma_fila: Rc<
        RefCell<Option<gpui::WeakEntity<crate::ui::categorias::vistas::FantasmaFila>>>,
    >,

    // Reproductor, barra, volumen, inmersiva, letras y mini.
    pub(super) ventana_principal: gpui::AnyWindowHandle,
    pub(super) ventana_visible: bool,
    /// Hay una apertura de mini en curso (`open_window` aún no resolvió).
    pub(super) mini_abriendo: bool,
    /// Invalida aperturas, ocultados diferidos y vueltas pendientes de la mini.
    pub(super) generacion_mini: u64,
    pub(super) hover_info_barra: bool,
    pub(super) hover_monitor_barra: bool,
    /// Última onda leída del motor para que el monitor caiga sin cortes.
    pub(super) onda_picos: OndaBarra,
    /// Envolvente animada del monitor (`0.0` plegado, `1.0` abierto).
    pub(super) onda_intensidad: f32,
    /// Instante del último paso de la envolvente del monitor.
    pub(super) onda_instante: Option<Instant>,
    /// Niveles mostrados de las barras de `barras_onda` (suavizado por frame).
    pub(super) barras_sonido: [f32; BANDAS_ONDA],
    /// Instante del último paso del suavizado de las barras.
    pub(super) barras_instante: Option<Instant>,
    /// El sistema está en ahorro de batería: el monitor se fuerza a los puntos.
    pub(super) ahorro_bateria: bool,
    pub(super) volumen_popup_abierto: bool,
    pub(super) volumen_popup_teclado: bool,
    pub(super) bounds_bocina_barra: Rc<Cell<Bounds<Pixels>>>,
    pub(super) arrastrando_volumen: bool,
    pub(super) hover_bocina: bool,
    pub(super) hover_panel_volumen: bool,
    pub(super) volumen_popup_cerrando: bool,
    pub(super) volumen_popup_animacion: u64,
    pub(super) volumen_popup_generacion: u64,
    pub(super) volumen_editando: Option<EdicionVolumen>,
    pub(super) volumen_previo: f32,
    pub(super) seek_desde: f32,
    pub(super) seek_hacia: f32,
    pub(super) generacion_seek: u64,
    pub(super) factor_seek: Rc<Cell<f32>>,
    pub(super) foco_boton_info_barra: FocusHandle,
    pub(super) foco_cerrar_cola: FocusHandle,
    pub(super) foco_seek_barra: FocusHandle,
    pub(super) foco_repetir_barra: FocusHandle,
    pub(super) foco_abrir_inmersiva: FocusHandle,
    pub(super) foco_cola_barra: FocusHandle,
    pub(super) foco_pista_barra: FocusHandle,
    pub(super) foco_menu_pista_barra: FocusHandle,
    pub(super) foco_monitor_barra: FocusHandle,
    pub(super) foco_bocina_barra: FocusHandle,
    pub(super) foco_volumen_carril_barra: FocusHandle,
    pub(super) foco_porcentaje_volumen: FocusHandle,
    pub(super) foco_mini_barra: FocusHandle,
    pub(super) foco_anterior_barra: FocusHandle,
    pub(super) foco_play_barra: FocusHandle,
    pub(super) foco_siguiente_barra: FocusHandle,
    pub(super) bounds_menu_pista_barra: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_progreso_inmersiva: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_volumen_inmersiva: Rc<Cell<Bounds<Pixels>>>,
    pub(super) bounds_bocina_pantalla: Rc<Cell<Bounds<Pixels>>>,
    /// Caja bordeada de la barra flotante: origen del morph hacia la inmersiva.
    pub(super) bounds_barra_reproductor: Rc<Cell<Bounds<Pixels>>>,
    pub(super) ancho_info_barra: Rc<Cell<f32>>,
    pub(super) acumulador_rueda_volumen: f32,

    pub(super) estado_pantalla: EstadoPantalla,
    pub(super) progreso_pantalla: f32,
    /// Progreso desde el que arranca la animación en curso al abrir o cerrar.
    pub(super) progreso_inicio_pantalla: f32,
    pub(super) generacion_pantalla: u64,
    pub(super) inicio_pantalla: Option<Instant>,
    pub(super) pantalla_frame_activo: bool,
    pub(super) pantalla_inicio_diferido: bool,
    pub(super) vista_casete_suelto: bool,
    pub(super) inclinacion_x: f32,
    pub(super) inclinacion_y: f32,
    pub(super) inclinacion_cercania: f32,
    pub(super) objetivo_inclinacion_x: f32,
    pub(super) objetivo_inclinacion_y: f32,
    pub(super) objetivo_inclinacion_cercania: f32,
    pub(super) inclinacion_salida: Option<(f32, f32, f32)>,
    pub(super) inclinacion_salida_inicio: Option<Instant>,
    pub(super) inclinacion_ultimo_frame: Option<Instant>,
    pub(super) inclinacion_animando: bool,
    pub(super) sacudida_inicio: Option<Instant>,
    pub(super) sacudida_direccion: f32,
    pub(super) sacudida_frame_activo: bool,
    pub(super) foco_pantalla: FocusHandle,
    pub(super) foco_cerrar_pantalla: FocusHandle,
    pub(super) foco_info_pantalla: FocusHandle,
    pub(super) foco_letras_pantalla: FocusHandle,
    pub(super) foco_cola_pantalla: FocusHandle,
    pub(super) foco_menu_pantalla: FocusHandle,
    pub(super) foco_minimizar_pantalla: FocusHandle,
    pub(super) foco_bajar_pantalla: FocusHandle,
    pub(super) foco_casetera: FocusHandle,
    pub(super) foco_monitor_casetera: FocusHandle,
    pub(super) foco_etiqueta_casete: FocusHandle,
    pub(super) foco_mini_pantalla: FocusHandle,
    pub(super) foco_anterior_pantalla: FocusHandle,
    pub(super) foco_play_pantalla: FocusHandle,
    pub(super) foco_siguiente_pantalla: FocusHandle,
    pub(super) foco_repetir_pantalla: FocusHandle,
    pub(super) foco_seek_pantalla: FocusHandle,
    pub(super) foco_bocina_pantalla: FocusHandle,
    pub(super) foco_volumen_pantalla: FocusHandle,
    pub(super) foco_porcentaje_pantalla: FocusHandle,
    pub(super) ultima_paleta_pantalla: Option<PaletaAlbum>,
    /// Paleta asentada de la vista inmersiva: espera a que paren los saltos
    /// rápidos de pista antes de aplicar color de fondo y acento nuevos.
    pub(super) paleta_pantalla_aplicada: Option<PaletaAlbum>,
    pub(super) paleta_pantalla_objetivo: Option<PaletaAlbum>,
    pub(super) generacion_paleta_pantalla: u64,
    pub(super) transicion_fondo: Option<TransicionFondo>,
    pub(super) fondo_pantalla: Option<gpui::Hsla>,
    pub(super) generacion_fondo_pantalla: u64,
    pub(super) resplandor_casetera: Rc<Cell<f32>>,
    pub(super) resplandor_ultimo_frame: Rc<Cell<Option<Instant>>>,
    /// Última intensidad de audio de los carretes: al pausar guía el fundido
    /// de opacidad desde ese valor hasta la base.
    pub(super) ultima_intensidad_carretes: f32,
    /// Velo de hover de la carátula de la casetera (estado explícito).
    pub(super) hover_portada_casetera: bool,
    pub(super) opacidad_velo_casetera: f32,
    pub(super) generacion_velo_casetera: u64,
    /// Placas `medio1`/`medio2` y cinta ya teñidas y rasterizadas al tamaño
    /// mostrado: actual y anterior. La antepasada se suelta al guardar otra.
    pub(super) placas_casete: CachePlacasCasete,
    /// Juego en rasterización y clave que pide ahora mismo el render.
    pub(super) placas_casete_preparando: Option<ClavePlacasCasete>,
    pub(super) placas_casete_deseada: Option<ClavePlacasCasete>,
    pub(super) placas_casete_fallo: Option<ClavePlacasCasete>,
    pub(super) generacion_placas_casete: u64,

    pub(super) letras_visibles: bool,
    pub(super) pestana_letras: PestanaLetras,
    pub(super) letras_estado: EstadoLetras,
    pub(super) letras_generacion: u64,
    pub(super) letras_memoria: HashMap<String, Vec<ResultadoBusqueda>>,
    pub(super) pines_letras: Pines,
    pub(super) letra_archivo_cache: Option<(PathBuf, Option<SharedString>)>,
    pub(super) letras_vista: Option<VistaLetras>,
    pub(super) scroll_letra_archivo: gpui::ScrollHandle,
    pub(super) scroll_letra_sinc: gpui::ScrollHandle,
    pub(super) letras_pausa_seguir: bool,
    pub(super) letras_pausa_hasta: Option<Instant>,
    pub(super) letras_offset_auto: Point<Pixels>,
    pub(super) letras_offset_esperado: Option<Point<Pixels>>,
    pub(super) letras_cursor: Option<usize>,
    pub(super) modal_elegir_letra: Option<ElegirLetra>,
    pub(super) foco_tab_archivo: FocusHandle,
    pub(super) foco_tab_sinc: FocusHandle,
    pub(super) foco_buscar_letras: FocusHandle,
    pub(super) foco_subir_letras: FocusHandle,
    pub(super) foco_letras_scroll: FocusHandle,
    pub(super) letras_pista: Option<PathBuf>,
    pub(super) letras_medidas: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    pub(super) letras_indice_activo: Option<usize>,
    pub(super) letras_intentos_centrado: u8,
    pub(super) letras_frame_previo: Option<Instant>,

    pub(super) mini_handle: Option<gpui::AnyWindowHandle>,
    pub(super) mini_entity: Option<Entity<crate::ui::reproductor::mini::Mini>>,
    pub(super) cola_temporal: bool,
    pub(super) sesion_temporal: Option<Sesion>,

    // Integración de escritorio.
    pub(super) receptor_archivos: Option<std::sync::mpsc::Receiver<Vec<PathBuf>>>,
    pub(super) observador_carpetas: Option<crate::utils::observador::ObservadorCarpetas>,
    pub(super) generacion_observador: u64,
    pub(super) ultima_comprobacion: Option<Instant>,
    pub(super) escaneo_segundo_plano: bool,
    pub(super) generacion_escaneo: u64,
    pub(super) escaneando: bool,
    pub(super) tarea_escaneo: Option<gpui::Task<()>>,
    pub(super) comprobacion_pendiente: bool,
    pub(super) barra_tareas: crate::utils::barra_tareas::BarraTareas,
    pub(super) controles_media: crate::utils::controles_media::ControlesMedia,
    pub(super) vigilancia_energia: Option<crate::utils::energia::VigilanciaEnergia>,
    pub(super) receptor_barra:
        Option<std::sync::mpsc::Receiver<crate::utils::barra_tareas::EventoBarra>>,
    pub(super) receptor_media:
        Option<std::sync::mpsc::Receiver<crate::utils::controles_media::EventoMedia>>,
    pub(super) emisor_barra:
        Option<std::sync::mpsc::Sender<crate::utils::barra_tareas::EventoBarra>>,
    pub(super) emisor_media:
        Option<std::sync::mpsc::Sender<crate::utils::controles_media::EventoMedia>>,
    pub(super) hwnd_intento_barra: Option<isize>,
    pub(super) hwnd_intento_media: Option<isize>,
    pub(super) firma_sistemas: u64,
    pub(super) sistemas_sincronizados: bool,
    pub(super) _obs_ventana: Option<Subscription>,
}

impl Raiz {
    pub fn nueva(
        ajustes: Ajustes,
        receptor_archivos: Option<std::sync::mpsc::Receiver<Vec<PathBuf>>>,
        rutas: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let ventana_visible = rutas.is_empty();
        let volumen = volumen_al_paso(ajustes.volumen);
        let sesion = Sesion::cargar();
        let bucle = sesion.bucle;
        let repetir_actual = sesion.repetir_actual;
        let restauracion_pendiente = if sesion.vacia() {
            None
        } else {
            Some(sesion.clone())
        };
        let barra_lateral_contraida = ajustes.barra_lateral_contraida;
        let ancho_lateral = if barra_lateral_contraida {
            crate::tema::ANCHO_LATERAL_CONTRAIDO
        } else {
            crate::tema::ANCHO_LATERAL
        };
        let opacidad_textos_lateral = if barra_lateral_contraida { 0.0 } else { 1.0 };
        let categoria = ajustes.categoria_inicial;
        let favoritos = Favoritos::cargar();
        let favoritos_albumes = FavoritosAlbumes::cargar();
        let listas = Listas::cargar();
        let bienvenida_carpetas = ajustes.carpetas();
        let bienvenida_carpetas_previas = bienvenida_carpetas.clone();
        let bienvenida_abierta = bienvenida_carpetas.is_empty()
            || !bienvenida_carpetas.iter().any(|ruta| ruta.is_dir());
        let bienvenida_tema = ajustes.tema;
        let bienvenida_idioma = ajustes.idioma;
        let vista_casete_suelto = ajustes.casete_clasico;

        let foco_raiz = cx.focus_handle();
        let foco_area_sidebar = cx.focus_handle();
        let foco_area_contenido = cx.focus_handle();
        let foco_area_barra = cx.focus_handle();
        let foco_area_reproductor = cx.focus_handle();
        let foco_tab = || cx.focus_handle().tab_stop(true);
        let focos_accion_contenido = std::array::from_fn(|_| foco_tab());
        let foco_boton_atras = foco_tab();
        let foco_boton_buscar = foco_tab();
        let foco_boton_ordenar = foco_tab();
        let foco_boton_carpetas = foco_tab();
        let foco_bucle_modal = foco_tab();
        //NoRevisadoLinux: los botones de ventana son de Windows.
        let foco_minimizar_barra = foco_tab();
        let foco_maximizar_barra = foco_tab();
        let foco_cerrar_barra = foco_tab();
        let foco_sidebar_alternar = foco_tab();
        let foco_sidebar_actualizar = foco_tab();
        let foco_sidebar_atajos = foco_tab();
        let foco_sidebar_ajustes = foco_tab();
        let focos_categoria = std::array::from_fn(|_| foco_tab());
        let ventana_principal = window.window_handle();
        let foco_boton_info_barra = foco_tab();
        let foco_cerrar_cola = foco_tab();
        let foco_seek_barra = foco_tab();
        let foco_repetir_barra = foco_tab();
        let foco_abrir_inmersiva = foco_tab();
        let foco_cola_barra = foco_tab();
        let foco_pista_barra = foco_tab();
        let foco_menu_pista_barra = foco_tab();
        let foco_monitor_barra = foco_tab();
        let foco_bocina_barra = foco_tab();
        let foco_volumen_carril_barra = foco_tab();
        let foco_porcentaje_volumen = foco_tab();
        let foco_mini_barra = foco_tab();
        let foco_anterior_barra = foco_tab();
        let foco_play_barra = foco_tab();
        let foco_siguiente_barra = foco_tab();
        let foco_pantalla = cx.focus_handle();
        let foco_cerrar_pantalla = foco_tab();
        let foco_info_pantalla = foco_tab();
        let foco_letras_pantalla = foco_tab();
        let foco_cola_pantalla = foco_tab();
        let foco_menu_pantalla = foco_tab();
        let foco_minimizar_pantalla = foco_tab();
        let foco_bajar_pantalla = foco_tab();
        let foco_casetera = foco_tab();
        let foco_monitor_casetera = foco_tab();
        let foco_etiqueta_casete = foco_tab();
        let foco_mini_pantalla = foco_tab();
        let foco_anterior_pantalla = foco_tab();
        let foco_play_pantalla = foco_tab();
        let foco_siguiente_pantalla = foco_tab();
        let foco_repetir_pantalla = foco_tab();
        let foco_seek_pantalla = foco_tab();
        let foco_bocina_pantalla = foco_tab();
        let foco_volumen_pantalla = foco_tab();
        let foco_porcentaje_pantalla = foco_tab();
        let foco_tab_archivo = foco_tab();
        let foco_tab_sinc = foco_tab();
        let foco_buscar_letras = foco_tab();
        let foco_subir_letras = foco_tab();
        let foco_letras_scroll = foco_tab();
        let foco_chip_busqueda = foco_tab();
        let foco_limpiar_busqueda = foco_tab();
        let foco_cerrar_busqueda = foco_tab();
        let foco_bienvenida_panel = cx.focus_handle();
        let focos_bienvenida_tema = std::array::from_fn(|_| foco_tab());
        let foco_bienvenida_idioma = foco_tab();
        let focos_bienvenida_idioma_opcion = std::array::from_fn(|_| foco_tab());
        let foco_bienvenida_agregar = foco_tab();
        let foco_bienvenida_defecto = foco_tab();
        let foco_bienvenida_salir = foco_tab();
        let foco_bienvenida_aceptar = foco_tab();
        let letras_visibles = ajustes.letras_visibles;
        let pestana_letras = ajustes.pestana_letras;
        let pines_letras = Pines::cargar();
        let (emisor_barra, receptor_barra) = std::sync::mpsc::channel();
        let (emisor_media, receptor_media) = std::sync::mpsc::channel();
        let input_busqueda = cx.new(|cx| {
            InputState::new(window, cx).validate(|valor, _| valor.chars().count() <= 40)
        });
        let suscripcion_busqueda = cx.subscribe(
            &input_busqueda,
            |this, input, evento: &InputEvent, cx| {
                if matches!(evento, InputEvent::Change) {
                    let valor = input.read(cx).value().to_string();
                    this.aplicar_cambio_busqueda(valor, cx);
                }
            },
        );

        let cache_caratulas = CacheCaratulas::nueva(cx);
        let mut raiz = Self {
            ajustes,
            rutas_iniciales_pendientes: rutas,
            coleccion: Arc::new(Coleccion::default()),
            huellas: Arc::new(BTreeMap::new()),
            canciones: Rc::new(Vec::new()),
            estado: EstadoCarga::Escaneando,
            favoritos,
            favoritos_albumes,
            listas,
            categoria,
            transicion_categoria: None,
            vista: Vista::Principal,
            consulta_busqueda: String::new(),
            alcance_busqueda: None,
            cache_resultados: RefCell::new(None),
            bounds_contenedor_derecha: Rc::new(Cell::new(Bounds::default())),
            bounds_chip_busqueda: Rc::new(Cell::new(Bounds::default())),
            bounds_caja_busqueda: Rc::new(Cell::new(Bounds::default())),
            bounds_panel_busqueda: Rc::new(Cell::new(Bounds::default())),
            bounds_selector_busqueda: Rc::new(Cell::new(Bounds::default())),
            selector_busqueda_abierto: false,
            generacion_selector_busqueda: 0,
            indice_selector_busqueda: 0,
            resultados_expandidos: [false; 4],
            buscador_abierto: false,
            buscador_cerrando: false,
            boton_buscar_retirado: false,
            generacion_buscador: 0,
            foco_chip_busqueda,
            foco_limpiar_busqueda,
            foco_cerrar_busqueda,
            foco_raiz,
            foco_area_sidebar,
            foco_area_contenido,
            foco_area_barra,
            foco_area_reproductor,
            focos_accion_contenido,
            foco_accion_contenido_pendiente: None,
            ultima_accion_contenido: 0,
            input_busqueda,
            _suscripcion_busqueda: suscripcion_busqueda,
            barra_lateral_contraida,
            ancho_lateral,
            opacidad_textos_lateral,
            sidebar_hover: None,
            generacion_lateral: 0,
            orden_abierto: false,
            orden_cerrando: false,
            popup_carpetas: false,
            generacion_orden: 0,
            indice_foco_orden: None,
            bounds_orden: Rc::new(Cell::new(Bounds::default())),
            bounds_carpetas: Rc::new(Cell::new(Bounds::default())),
            clic_en_orden: false,
            carpeta_filtro: None,
            salida_atras: false,
            generacion_salida_atras: 0,
            foco_boton_atras,
            foco_boton_buscar,
            foco_boton_ordenar,
            foco_boton_carpetas,
            foco_bucle_modal,
            //NoRevisadoLinux: botones propios de ventana solo en Windows.
            foco_minimizar_barra,
            foco_maximizar_barra,
            foco_cerrar_barra,
            foco_sidebar_alternar,
            foco_sidebar_actualizar,
            foco_sidebar_atajos,
            foco_sidebar_ajustes,
            focos_categoria,
            paletas_album: HashMap::new(),
            paletas_pendientes: HashSet::new(),
            cache_caratulas,
            caratulas_fijadas: Vec::new(),
            caratula_grande_actual: None,
            caratula_grande_anterior: None,
            ultima_paleta_interfaz: None,
            cache_visibles: RefCell::new(CacheVisibles::default()),
            cache_inicio: RefCell::new(Default::default()),
            cache_cola_modal: CacheColaModal::default(),
            revision_coleccion: 0,
            pista_en_coleccion_cache: None,
            ajustes_sucios: false,
            guardado_programado: false,
            motor: None,
            cola: Cola::default(),
            origen_cola: OrigenCola::Ninguno,
            bucle,
            repetir_actual,
            reproduciendo: false,
            posicion: Duration::ZERO,
            instante_posicion: Instant::now(),
            pendiente_reanudar: None,
            volumen,
            restauracion_pendiente,
            sesion_guardada: sesion,
            bounds_progreso: Rc::new(Cell::new(Bounds::default())),
            bounds_volumen: Rc::new(Cell::new(Bounds::default())),
            bounds_popup_volumen: Rc::new(Cell::new(Bounds::default())),
            ultimo_seek: None,
            handle_canciones: UniformListScrollHandle::new(),
            handle_favoritos: UniformListScrollHandle::new(),
            handle_listas: UniformListScrollHandle::new(),
            handle_albumes: ScrollHandle::new(),
            handle_inicio: ScrollHandle::new(),
            handle_artistas: UniformListScrollHandle::new(),
            handle_detalle: UniformListScrollHandle::new(),
            handle_cola: UniformListScrollHandle::new(),
            handle_resultados: UniformListScrollHandle::new(),
            aviso: None,
            aviso_error: false,
            aviso_generacion: 0,
            scroll_unificado: gpui::ScrollHandle::new(),
            alto_titulo_detalle: crate::tema::alto_titulo_h4(),
            bounds_detalle: Rc::new(Cell::new(Bounds::default())),
            transicion_caratula: None,
            generacion_transicion_caratula: 0,
            album_tarjeta_hover: None,
            portada_album_hover: false,
            inicio_principal_hover: None,
            fila_hover: None,
            album_foco_accion: None,
            arrastre_album: None,
            bounds_lista_albumes: Rc::new(Cell::new(Bounds::default())),
            bounds_inicio_favoritos: Rc::new(Cell::new(Bounds::default())),
            bounds_inicio_items: Rc::new(std::cell::RefCell::new(HashMap::new())),
            bounds_albumes_artista: Rc::new(std::cell::RefCell::new(HashMap::new())),
            columnas_albumes: 0,
            inicio_filas_grilla_albumes: 0.0,
            dia_local_actual: crate::utils::formatear::dia_local(),
            album_soltado: None,
            albumes_sin_fundido_portada: HashSet::new(),
            generacion_album_soltado: 0,
            resplandor_album: 0.0,
            resplandor_reproduciendo: false,
            generacion_resplandor: 0,
            fundido_rejilla_albumes: FundidoRejillaAlbumes::nueva(),
            generacion_fundido_rejilla_albumes: 0,
            modo_teclado: false,
            cursor_lista: None,
            seleccion_lista: None,
            bounds_fila_cursor: Rc::new(Cell::new(None)),
            bounds_cursor_lista: Rc::new(Cell::new(Bounds::default())),
            menu_cancion: None,
            menu_album: None,
            generacion_menu_cancion: 0,
            generacion_menu_album: 0,
            generacion_submenu_menu: 0,
            dispositivos_salida: Vec::new(),
            scroll_menu: gpui::ScrollHandle::new(),
            scroll_submenu_listas: gpui::ScrollHandle::new(),
            scroll_submenu_cola: gpui::ScrollHandle::new(),
            bounds_opciones_album: Rc::new(Cell::new(Bounds::default())),
            bounds_opciones_lista: Rc::new(Cell::new(Bounds::default())),
            dialogo_eliminar: None,
            generacion_confirmacion: 0,
            eligiendo_archivo: false,
            eligiendo_carpeta: false,
            menu_lista: None,
            generacion_menu_lista: 0,
            formulario_lista: None,
            editor_metadatos: None,
            fusion: None,
            fusion_guardando: false,
            atajos_modal: None,
            info_pista_modal: None,
            cola_modal: None,
            origen_panel_cola: crate::ui::modales::OrigenColaPanel::Barra,
            estado_cola: crate::ui::modales::EstadoCola::Cerrada,
            progreso_cola: 0.0,
            progreso_cierre_cola: 0.0,
            generacion_cola: 0,
            inicio_cola: None,
            cola_frame_activo: false,
            cola_scroll_actual_pendiente: false,
            ajustes_modal: None,
            actualizacion: crate::ui::actualizacion::EstadoActualizacion::nueva(),
            bienvenida_abierta,
            bienvenida_carpetas,
            bienvenida_carpetas_previas,
            bienvenida_tema,
            bienvenida_idioma,
            foco_bienvenida_panel,
            focos_bienvenida_tema,
            foco_bienvenida_idioma,
            focos_bienvenida_idioma_opcion,
            bounds_bienvenida_idioma: Rc::new(Cell::new(Bounds::default())),
            bienvenida_desplegable_abierto: false,
            bienvenida_desplegable_resaltado: 0,
            bienvenida_desplegable_cerrando: false,
            bienvenida_desplegable_generacion: 0,
            foco_bienvenida_agregar,
            foco_bienvenida_defecto,
            foco_bienvenida_salir,
            foco_bienvenida_aceptar,
            cinta_iso: crate::ui::ajustes_modal::FaseCintaIso::Visible,
            generacion_cinta_iso: 0,
            arrastre_fila: None,
            bounds_lista_arrastre: Rc::new(Cell::new(Bounds::default())),
            indice_fantasma_arrastre: Rc::new(Cell::new(0)),
            fantasma_fila: Rc::new(RefCell::new(None)),
            ventana_principal,
            ventana_visible,
            mini_abriendo: false,
            generacion_mini: 0,
            hover_info_barra: false,
            hover_monitor_barra: false,
            onda_picos: OndaBarra::VACIA,
            onda_intensidad: 0.0,
            onda_instante: None,
            barras_sonido: [0.0; BANDAS_ONDA],
            barras_instante: None,
            ahorro_bateria: false,
            volumen_popup_abierto: false,
            volumen_popup_teclado: false,
            bounds_bocina_barra: Rc::new(Cell::new(Bounds::default())),
            arrastrando_volumen: false,
            hover_bocina: false,
            hover_panel_volumen: false,
            volumen_popup_cerrando: false,
            volumen_popup_animacion: 0,
            volumen_popup_generacion: 0,
            volumen_editando: None,
            volumen_previo: if volumen > 0.0 { volumen } else { 0.5 },
            seek_desde: 0.0,
            seek_hacia: 0.0,
            generacion_seek: 0,
            factor_seek: Rc::new(Cell::new(0.0)),
            foco_boton_info_barra,
            foco_cerrar_cola,
            foco_seek_barra,
            foco_repetir_barra,
            foco_abrir_inmersiva,
            foco_cola_barra,
            foco_pista_barra,
            foco_menu_pista_barra,
            foco_monitor_barra,
            foco_bocina_barra,
            foco_volumen_carril_barra,
            foco_porcentaje_volumen,
            foco_mini_barra,
            foco_anterior_barra,
            foco_play_barra,
            foco_siguiente_barra,
            bounds_menu_pista_barra: Rc::new(Cell::new(Bounds::default())),
            bounds_progreso_inmersiva: Rc::new(Cell::new(Bounds::default())),
            bounds_volumen_inmersiva: Rc::new(Cell::new(Bounds::default())),
            bounds_bocina_pantalla: Rc::new(Cell::new(Bounds::default())),
            bounds_barra_reproductor: Rc::new(Cell::new(Bounds::default())),
            ancho_info_barra: Rc::new(Cell::new(0.0)),
            acumulador_rueda_volumen: 0.0,
            estado_pantalla: EstadoPantalla::Cerrada,
            progreso_pantalla: 0.0,
            progreso_inicio_pantalla: 0.0,
            generacion_pantalla: 0,
            inicio_pantalla: None,
            pantalla_frame_activo: false,
            pantalla_inicio_diferido: false,
            vista_casete_suelto,
            inclinacion_x: 0.0,
            inclinacion_y: 0.0,
            inclinacion_cercania: 0.0,
            objetivo_inclinacion_x: 0.0,
            objetivo_inclinacion_y: 0.0,
            objetivo_inclinacion_cercania: 0.0,
            inclinacion_salida: None,
            inclinacion_salida_inicio: None,
            inclinacion_ultimo_frame: None,
            inclinacion_animando: false,
            sacudida_inicio: None,
            sacudida_direccion: 1.0,
            sacudida_frame_activo: false,
            foco_pantalla,
            foco_cerrar_pantalla,
            foco_info_pantalla,
            foco_letras_pantalla,
            foco_cola_pantalla,
            foco_menu_pantalla,
            foco_minimizar_pantalla,
            foco_bajar_pantalla,
            foco_casetera,
            foco_monitor_casetera,
            foco_etiqueta_casete,
            foco_mini_pantalla,
            foco_anterior_pantalla,
            foco_play_pantalla,
            foco_siguiente_pantalla,
            foco_repetir_pantalla,
            foco_seek_pantalla,
            foco_bocina_pantalla,
            foco_volumen_pantalla,
            foco_porcentaje_pantalla,
            ultima_paleta_pantalla: None,
            paleta_pantalla_aplicada: None,
            paleta_pantalla_objetivo: None,
            generacion_paleta_pantalla: 0,
            transicion_fondo: None,
            fondo_pantalla: None,
            generacion_fondo_pantalla: 0,
            resplandor_casetera: Rc::new(Cell::new(0.0)),
            resplandor_ultimo_frame: Rc::new(Cell::new(None)),
            ultima_intensidad_carretes: 0.0,
            hover_portada_casetera: false,
            opacidad_velo_casetera: 0.0,
            generacion_velo_casetera: 0,
            placas_casete: CachePlacasCasete::default(),
            placas_casete_preparando: None,
            placas_casete_deseada: None,
            placas_casete_fallo: None,
            generacion_placas_casete: 0,
            letras_visibles,
            pestana_letras,
            letras_estado: EstadoLetras::default(),
            letras_generacion: 0,
            letras_memoria: HashMap::new(),
            pines_letras,
            letra_archivo_cache: None,
            letras_vista: None,
            scroll_letra_archivo: gpui::ScrollHandle::new(),
            scroll_letra_sinc: gpui::ScrollHandle::new(),
            letras_pausa_seguir: false,
            letras_pausa_hasta: None,
            letras_offset_auto: Point::default(),
            letras_offset_esperado: None,
            letras_cursor: None,
            modal_elegir_letra: None,
            foco_tab_archivo,
            foco_tab_sinc,
            foco_buscar_letras,
            foco_subir_letras,
            foco_letras_scroll,
            letras_pista: None,
            letras_medidas: Rc::new(RefCell::new(Vec::new())),
            letras_indice_activo: None,
            letras_intentos_centrado: 0,
            letras_frame_previo: None,
            mini_handle: None,
            mini_entity: None,
            cola_temporal: false,
            sesion_temporal: None,
            receptor_archivos,
            observador_carpetas: None,
            generacion_observador: 0,
            ultima_comprobacion: None,
            escaneo_segundo_plano: false,
            generacion_escaneo: 0,
            escaneando: false,
            tarea_escaneo: None,
            comprobacion_pendiente: false,
            barra_tareas: crate::utils::barra_tareas::BarraTareas::vacia(),
            controles_media: crate::utils::controles_media::ControlesMedia::vacia(),
            vigilancia_energia: None,
            receptor_barra: Some(receptor_barra),
            receptor_media: Some(receptor_media),
            emisor_barra: Some(emisor_barra),
            emisor_media: Some(emisor_media),
            hwnd_intento_barra: None,
            hwnd_intento_media: None,
            firma_sistemas: 0,
            sistemas_sincronizados: false,
            _obs_ventana: None,
        };
        raiz.ajustes.volumen = volumen;
        if !raiz.bienvenida_abierta {
            raiz.iniciar_carga(cx);
            raiz.reiniciar_observador(cx);
        }
        raiz.iniciar_reloj(cx);
        raiz.iniciar_sondeo_archivos(cx);
        raiz.iniciar_vigilancia_energia(cx);
        raiz.iniciar_actualizacion(cx);
        raiz._obs_ventana = Some(cx.observe_window_bounds(
            window,
            |this, window, cx| this.registrar_tamano_ventana(window, cx),
        ));
        if raiz.bienvenida_abierta {
            let foco = raiz.focos_bienvenida_tema[0].clone();
            window.focus(&foco, cx);
        } else {
            window.focus(&raiz.foco_raiz, cx);
        }
        raiz
    }

    pub(super) fn iniciar_carga(&mut self, cx: &mut Context<Self>) {
        // Soltar la tarea anterior cancela cualquier escaneo o carga en curso.
        self.tarea_escaneo = None;
        self.cache_caratulas
            .update(cx, |cache, cx| cache.limpiar(cx));
        self.caratulas_fijadas.clear();
        self.caratula_grande_actual = None;
        self.caratula_grande_anterior = None;
        let carpetas = self.ajustes.carpetas();
        if carpetas.len() <= 1
            || self
                .carpeta_filtro
                .as_ref()
                .is_some_and(|filtro| !carpetas.contains(filtro))
        {
            self.carpeta_filtro = None;
        }
        if carpetas.len() <= 1 && self.popup_carpetas {
            self.cerrar_ordenar_sin_foco(cx);
        }
        if carpetas.is_empty() {
            self.generacion_escaneo = self.generacion_escaneo.wrapping_add(1);
            self.escaneando = false;
            self.comprobacion_pendiente = false;
            self.escaneo_segundo_plano = false;
            self.estado = EstadoCarga::Vacio;
            let pendientes = std::mem::take(&mut self.rutas_iniciales_pendientes);
            if !pendientes.is_empty() {
                self.abrir_archivos(pendientes, cx);
            }
            cx.notify();
            return;
        }

        self.estado = EstadoCarga::Escaneando;
        self.escaneando = true;
        self.comprobacion_pendiente = false;
        self.escaneo_segundo_plano = false;
        self.ultima_comprobacion = Some(Instant::now());
        self.generacion_escaneo = self.generacion_escaneo.wrapping_add(1);
        let generacion = self.generacion_escaneo;
        let detectar = self.ajustes.detectar_cambios;

        let tarea = cx.spawn(async move |this, cx| {
            let guardada = cx
                .background_spawn({
                    let carpetas = carpetas.clone();
                    async move { indice::cargar(&carpetas) }
                })
                .await;

            let mut previa = Arc::new(Coleccion::default());
            let mut huellas_previas = Arc::new(BTreeMap::new());
            let mut habia_indice = false;

            if let Some((coleccion, huellas)) = guardada {
                // Un índice con la colección vacía equivale a no tener índice:
                // el primer escaneo que traiga música se hace en vivo.
                let vacia = coleccion.albums.is_empty();
                let coleccion = Arc::new(coleccion);
                let huellas = Arc::new(huellas);
                habia_indice = !vacia;
                previa = Arc::clone(&coleccion);
                huellas_previas = Arc::clone(&huellas);

                let sigue = this
                    .update(cx, |this, cx| {
                        if this.generacion_escaneo != generacion {
                            return false;
                        }
                        this.huellas = huellas;
                        this.reemplazar_coleccion(coleccion, cx);
                        // Con índice la colección ya está en pantalla: el escaneo
                        // incremental que siga es silencioso.
                        if !this.coleccion.albums.is_empty() {
                            this.estado = EstadoCarga::Listo;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !sigue {
                    return;
                }
            }

            // Las rutas de `argv` esperan al índice: con la colección (o su
            // ausencia) ya resuelta, un archivo indexado se reproduce como
            // local y solo los externos crean cola temporal.
            let sigue = this
                .update(cx, |this, cx| {
                    if this.generacion_escaneo != generacion {
                        return false;
                    }
                    let pendientes = std::mem::take(&mut this.rutas_iniciales_pendientes);
                    if !pendientes.is_empty() {
                        this.abrir_archivos(pendientes, cx);
                    }
                    true
                })
                .unwrap_or(false);
            if !sigue {
                return;
            }

            if !habia_indice {
                // Primer escaneo (colección vacía): progreso en vivo por lotes.
                let inicio_escaneo = Instant::now();
                let (tx, rx) = std::sync::mpsc::channel::<EventoEscaneo>();
                let tx_pistas = tx.clone();
                let carpetas_tarea = carpetas.clone();
                let previa_tarea = Arc::clone(&previa);
                let huellas_tarea = Arc::clone(&huellas_previas);
                let _tarea = cx.background_spawn(async move {
                    let resultado = escaner::escanear_incremental_con_progreso(
                        &carpetas_tarea,
                        &previa_tarea,
                        &huellas_tarea,
                        |pista| {
                            let _ = tx_pistas.send(EventoEscaneo::Pista(pista.clone()));
                        },
                    );
                    let _ = tx.send(EventoEscaneo::Fin(Box::new(resultado)));
                });
                let mut agrupador = escaner::AgrupadorProgresivo::nuevo();
                let mut lote: Vec<Pista> = Vec::new();
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(MS_LOTE_ESCANEO))
                        .await;
                    let vigente = this
                        .update(cx, |this, _| this.generacion_escaneo == generacion)
                        .unwrap_or(false);
                    if !vigente {
                        break;
                    }
                    let mut llegaron = false;
                    let mut fin: Option<escaner::ResultadoEscaneo> = None;
                    let mut desconectado = false;
                    loop {
                        match rx.try_recv() {
                            Ok(EventoEscaneo::Pista(pista)) => {
                                lote.push(pista);
                                llegaron = true;
                            }
                            Ok(EventoEscaneo::Fin(resultado)) => fin = Some(*resultado),
                            Err(std::sync::mpsc::TryRecvError::Empty) => break,
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                desconectado = true;
                                break;
                            }
                        }
                    }
                    if let Some(resultado) = fin {
                        let aviso_terminado = (!resultado.abortado).then(|| {
                            texto_con(
                                Clave::AvisoEscaneoTerminado,
                                &[("{tiempo}", &duracion_escaneo(inicio_escaneo.elapsed()))],
                            )
                        });
                        let previa_restaurar = Arc::clone(&previa);
                        let _ = this.update(cx, move |this, cx| {
                            if this.generacion_escaneo != generacion {
                                return;
                            }
                            if resultado.abortado {
                                this.reemplazar_coleccion(previa_restaurar, cx);
                            } else if resultado.cambios > 0 {
                                this.huellas = Arc::new(resultado.huellas);
                                this.reemplazar_coleccion(
                                    Arc::new(resultado.coleccion),
                                    cx,
                                );
                                this.reconciliar_cola(cx);
                                this.guardar_indice(cx);
                            }
                            this.estado = if this.coleccion.albums.is_empty() {
                                EstadoCarga::Vacio
                            } else {
                                EstadoCarga::Listo
                            };
                            this.terminar_escaneo(cx);
                            if let Some(aviso) = aviso_terminado {
                                this.mostrar_aviso(aviso, false, cx);
                            }
                        });
                        break;
                    }
                    if llegaron {
                        let lote = std::mem::take(&mut lote);
                        let _ = this.update(cx, |this, cx| {
                            if this.generacion_escaneo != generacion {
                                return;
                            }
                            this.actualizar_coleccion_progresiva(lote, &mut agrupador, cx);
                        });
                    }
                    if desconectado {
                        let previa_restaurar = Arc::clone(&previa);
                        let _ = this.update(cx, move |this, cx| {
                            if this.generacion_escaneo != generacion {
                                return;
                            }
                            this.reemplazar_coleccion(previa_restaurar, cx);
                            this.estado = if this.coleccion.albums.is_empty() {
                                EstadoCarga::Vacio
                            } else {
                                EstadoCarga::Listo
                            };
                            this.terminar_escaneo(cx);
                        });
                        break;
                    }
                }
                drop(_tarea);
                return;
            }

            if !detectar {
                let _ = this.update(cx, |this, cx| {
                    if this.generacion_escaneo != generacion {
                        return;
                    }
                    this.estado = if this.coleccion.albums.is_empty() {
                        EstadoCarga::Vacio
                    } else {
                        EstadoCarga::Listo
                    };
                    this.terminar_escaneo(cx);
                });
                return;
            }

            let resultado = cx
                .background_spawn(async move {
                    escaner::escanear_incremental(&carpetas, &previa, &huellas_previas)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                if this.generacion_escaneo != generacion {
                    return;
                }
                if resultado.abortado {
                    this.estado = if this.coleccion.albums.is_empty() {
                        EstadoCarga::Vacio
                    } else {
                        EstadoCarga::Listo
                    };
                } else {
                    if resultado.cambios > 0 {
                        this.huellas = Arc::new(resultado.huellas);
                        this.reemplazar_coleccion(Arc::new(resultado.coleccion), cx);
                        this.reconciliar_cola(cx);
                        this.guardar_indice(cx);
                    }
                    this.estado = if this.coleccion.albums.is_empty() {
                        EstadoCarga::Vacio
                    } else {
                        EstadoCarga::Listo
                    };
                }
                this.terminar_escaneo(cx);
            });
        });
        self.tarea_escaneo = Some(tarea);
    }

    /// Texto del indicador de carga con el recuento parcial del escaneo.
    pub(super) fn texto_escaneo(&self) -> String {
        let albumes = plural(
            self.coleccion.albums.len(),
            Clave::TituloAlbumSingular,
            Clave::TituloAlbumPlural,
        );
        let pistas = plural(
            self.coleccion.total_pistas,
            Clave::PistaSingular,
            Clave::PistaPlural,
        );
        texto_con(
            Clave::ComunEscaneandoProgreso,
            &[("{albumes}", &albumes), ("{pistas}", &pistas)],
        )
    }

    /// Categorías disponibles en el sidebar mientras dura el escaneo en vivo.
    pub(super) fn categoria_visible(&self, categoria: CategoriaColeccion) -> bool {
        self.estado != EstadoCarga::Escaneando
            || matches!(
                categoria,
                CategoriaColeccion::Inicio
                    | CategoriaColeccion::Albumes
                    | CategoriaColeccion::Canciones
                    | CategoriaColeccion::Listas
            )
    }

    /// Añade un lote al acumulador y actualiza la colección viva en el sitio:
    /// no clona todas las pistas acumuladas en cada lote.
    pub(super) fn actualizar_coleccion_progresiva(
        &mut self,
        lote: Vec<Pista>,
        agrupador: &mut escaner::AgrupadorProgresivo,
        cx: &mut Context<Self>,
    ) {
        let canciones_nuevas = lote.clone();
        let coleccion = Arc::make_mut(&mut self.coleccion);
        agrupador.agregar(coleccion, lote);
        Rc::make_mut(&mut self.canciones).extend(canciones_nuevas);
        self.revision_coleccion = self.revision_coleccion.wrapping_add(1);
        self.retener_seleccion_valida();
        cx.notify();
    }

    pub(super) fn guardar_indice(&self, cx: &mut Context<Self>) {
        let carpetas = self.ajustes.carpetas();
        let coleccion = Arc::clone(&self.coleccion);
        let huellas = Arc::clone(&self.huellas);

        cx.spawn(async move |_this, cx| {
            cx.background_spawn(async move {
                let _ = indice::guardar(&carpetas, &coleccion, &huellas);
            })
            .await;
        })
        .detach();
    }

    pub(super) fn reemplazar_coleccion(&mut self, coleccion: Arc<Coleccion>, cx: &mut Context<Self>) {
        self.revision_coleccion = self.revision_coleccion.wrapping_add(1);
        let vista_previa = self.vista.clone();
        let album_previo = match &vista_previa {
            Vista::Album(indice) => self.coleccion.albums.get(*indice).map(|album| {
                (
                    album.titulo.clone(),
                    album.artista.clone(),
                    album.pistas.first().map(|pista| pista.ruta.clone()),
                )
            }),
            _ => None,
        };
        self.canciones = Rc::new(
            coleccion
                .albums
                .iter()
                .flat_map(|album| album.pistas.iter().cloned())
                .collect(),
        );
        self.coleccion = coleccion;

        // Conserva la vista abierta si su identidad sigue existiendo; si el
        // álbum o artista desapareció, vuelve a principal sin pánico.
        match vista_previa {
            Vista::Principal => {}
            Vista::Album(_) => {
                let nueva = album_previo.and_then(|(titulo, artista, ruta_clave)| {
                    self.coleccion
                        .albums
                        .iter()
                        .position(|album| {
                            album.titulo == titulo && album.artista == artista
                        })
                        .or_else(|| {
                            let ruta_clave = ruta_clave?;
                            self.coleccion.albums.iter().position(|album| {
                                album
                                    .pistas
                                    .iter()
                                    .any(|pista| pista.ruta == ruta_clave)
                            })
                        })
                });
                if let Some(indice) = nueva {
                    self.vista = Vista::Album(indice);
                    self.fila_hover = None;
                    self.portada_album_hover = false;
        self.portada_album_hover = false;
                } else {
                    self.volver_principal_tras_reindexar(cx);
                }
            }
            Vista::Artista(artista) => {
                let sigue = self
                    .coleccion
                    .artistas
                    .iter()
                    .any(|(nombre, _)| *nombre == artista);
                if !sigue {
                    self.volver_principal_tras_reindexar(cx);
                }
            }
            Vista::Lista(id) => {
                if self.listas.obtener(id).is_none() {
                    self.volver_principal_tras_reindexar(cx);
                }
            }
        }
        self.sincronizar_busqueda_con_vista(cx);
        self.restaurar_cola(cx);
        self.retener_seleccion_valida();
    }

    fn volver_principal_tras_reindexar(&mut self, cx: &mut Context<Self>) {
        self.vista = Vista::Principal;
        self.reiniciar_scroll_categorias_sin_memoria();
        self.fila_hover = None;
        self.portada_album_hover = false;
        self.salida_atras = false;
        self.seleccion_lista = None;
        self.transicion_caratula = None;
        self.foco_accion_contenido_pendiente = None;
        self.ultima_accion_contenido = 0;
        cx.notify();
    }

    pub(super) fn pistas_planas(&self) -> Vec<Pista> {
        self.coleccion
            .albums
            .iter()
            .flat_map(|album| album.pistas.iter().cloned())
            .collect()
    }

    /// Detiene el audio conservando la cola (pista actual en pausa e inicio).
    pub(super) fn detener_audio_conservando_cola(&mut self, cx: &mut Context<Self>) {
        if let Some(motor) = &self.motor {
            motor.detener();
        }
        self.reproduciendo = false;
        self.posicion = Duration::ZERO;
        self.instante_posicion = Instant::now();
        self.pendiente_reanudar = None;
        self.sincronizar_resplandor(cx);
        self.sincronizar_sistemas();
        cx.notify();
    }

    pub(super) fn restaurar_cola(&mut self, cx: &mut Context<Self>) {
        // Mientras hay una cola temporal, la restauración normal no debe pisar
        // la reproducción del archivo recién abierto.
        if self.cola_temporal {
            return;
        }
        let Some(restauracion) = self.restauracion_pendiente.clone() else {
            return;
        };
        if self.cola.actual().is_some() {
            self.restauracion_pendiente = None;
            return;
        }

        if !restauracion.cola.is_empty() {
            let mut pistas = Vec::with_capacity(restauracion.cola.len());
            let mut indice_actual = None;

            {
                let mut por_ruta: HashMap<&Path, &Pista> = HashMap::new();
                for album in &self.coleccion.albums {
                    for pista in &album.pistas {
                        por_ruta.insert(pista.ruta.as_path(), pista);
                    }
                }

                for (original, ruta) in restauracion.cola.iter().enumerate() {
                    let Some(pista) = por_ruta.get(ruta.as_path()) else {
                        continue;
                    };
                    if original == restauracion.indice {
                        indice_actual = Some(pistas.len());
                    }
                    pistas.push((*pista).clone());
                }
            }

            if !pistas.is_empty() {
                let indice = indice_actual
                    .or_else(|| {
                        restauracion
                            .pista
                            .as_ref()
                            .and_then(|ruta| pistas.iter().position(|pista| &pista.ruta == ruta))
                    })
                    .unwrap_or_else(|| restauracion.indice.min(pistas.len() - 1));

                self.origen_cola = restauracion.origen.clone();
                self.cola = Cola::nueva(pistas);
                self.cola.ir_a(indice);
                self.restaurar_pista(indice, cx);
                return;
            }
        }

        let Some(ruta) = restauracion.pista.as_ref() else {
            self.restauracion_pendiente = None;
            return;
        };

        let encontrada = self
            .coleccion
            .albums
            .iter()
            .enumerate()
            .find_map(|(album, datos)| {
                datos
                    .pistas
                    .iter()
                    .position(|pista| &pista.ruta == ruta)
                    .map(|indice| (album, indice))
            });

        let Some((album, pista)) = encontrada else {
            return;
        };

        self.origen_cola = self.coleccion.albums[album]
            .pistas
            .first()
            .map(|pista| OrigenCola::Album(pista.ruta.clone()))
            .unwrap_or(OrigenCola::Ninguno);
        self.cola = Cola::nueva(self.coleccion.albums[album].pistas.clone());
        self.cola.ir_a(pista);
        self.restaurar_pista(pista, cx);
    }

    fn restaurar_pista(&mut self, _indice: usize, cx: &mut Context<Self>) {
        self.restauracion_pendiente = None;
        self.reproduciendo = false;
        self.posicion = Duration::ZERO;
        self.instante_posicion = Instant::now();
        self.pendiente_reanudar = None;
        self.mantener_caratula_actual(cx);
        self.guardar_sesion_actual();
        cx.notify();
    }

    pub(super) fn reconciliar_cola(&mut self, cx: &mut Context<Self>) {
        if self.cola.pistas().is_empty() {
            return;
        }

        let (era_actual, continuar_con_siguiente) = if self.cola_temporal {
            // En la cola temporal las pistas externas no están en la colección:
            // sobreviven mientras su archivo siga existiendo.
            let continuar =
                super::acciones::siguiente_que_sobrevive(&self.cola, |pista| pista.ruta.exists());
            let era_actual = self.cola.reconciliar(|_| None, |pista| pista.ruta.exists());
            (era_actual, continuar)
        } else {
            let mut por_ruta: HashMap<&Path, &Pista> =
                HashMap::with_capacity(self.coleccion.total_pistas);
            for album in &self.coleccion.albums {
                for pista in &album.pistas {
                    por_ruta.insert(pista.ruta.as_path(), pista);
                }
            }
            let continuar = super::acciones::siguiente_que_sobrevive(&self.cola, |pista| {
                por_ruta.contains_key(pista.ruta.as_path())
            });
            let era_actual = self.cola.reconciliar(
                |pista| match por_ruta.get(pista.ruta.as_path()) {
                    Some(actual) if **actual != *pista => Some((*actual).clone()),
                    _ => None,
                },
                |pista| por_ruta.contains_key(pista.ruta.as_path()),
            );
            (era_actual, continuar)
        };

        if era_actual {
            if continuar_con_siguiente && self.cola.actual().is_some() {
                self.reproducir_cola_actual(cx);
            } else {
                self.detener_audio_conservando_cola(cx);
            }
        }
        if self.cola.pistas().is_empty() {
            self.restauracion_pendiente = None;
        }
        self.guardar_sesion_actual();
        self.sincronizar_sistemas();
    }

    pub(super) fn guardar_sesion_actual(&mut self) {
        // La cola temporal no se persiste: la sesión anterior se conserva
        // intacta en `sesion_guardada`.
        if self.cola_temporal {
            return;
        }
        // Mientras la sesión guardada no se ha resuelto, la cola visible está
        // vacía: cerrar la app no debe sobrescribir con ese vacío lo que aún
        // hay en disco.
        if self.restauracion_pendiente.is_some() && self.cola.actual().is_none() {
            return;
        }
        let sesion = Sesion {
            cola: self.cola.pistas().iter().map(|p| p.ruta.clone()).collect(),
            indice: self.cola.indice_actual().unwrap_or(0),
            pista: self.cola.actual().map(|p| p.ruta.clone()),
            bucle: self.bucle,
            repetir_actual: self.repetir_actual,
            origen: self.origen_cola.clone(),
        };
        if sesion == self.sesion_guardada {
            return;
        }
        self.sesion_guardada = sesion;
        if let Err(error) = self.sesion_guardada.guardar() {
            crate::utils::diagnostico::anotar(&format!("sesion: {error:#}"));
        }
    }

    /// Marca los ajustes como pendientes y agenda un guardado agrupado.
    pub(super) fn persistir_ajustes(&mut self, cx: &mut Context<Self>) {
        self.ajustes_sucios = true;
        if self.guardado_programado {
            return;
        }
        self.guardado_programado = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(MS_GUARDADO))
                .await;
            this.update(cx, |this, _cx| {
                this.guardado_programado = false;
                this.volcar_ajustes();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn volcar_ajustes_ahora(&mut self) {
        self.ajustes_sucios = true;
        self.volcar_ajustes();
    }

    fn volcar_ajustes(&mut self) {
        if !self.ajustes_sucios {
            return;
        }
        self.ajustes_sucios = false;
        if let Err(error) = crate::ajustes::guardar(&self.ajustes) {
            crate::utils::diagnostico::anotar(&format!("ajustes: {error:#}"));
        }
    }

    pub(super) fn salir(&mut self, cx: &mut Context<Self>) {
        self.volcar_ajustes_ahora();
        cx.quit();
    }

    /// Reabre el dispositivo de salida tras un cambio del sistema o al elegir
    /// otro en el menú, conservando pista, posición, volumen y pausa.
    fn reabrir_salida(&mut self, cx: &mut Context<Self>) {
        let Some(anterior) = self.motor.as_ref() else {
            return;
        };
        let vacia = anterior.esta_vacia();
        let pausada = anterior.esta_pausado();
        let posicion = anterior.posicion();
        let ruta = self.cola.actual().map(|pista| pista.ruta.clone());
        self.dispositivos_salida = crate::play::motor::dispositivos_salida();
        let motor = match MotorAudio::nuevo(self.ajustes.salida_audio.as_deref()) {
            Ok(motor) => motor,
            Err(_) => {
                cx.notify();
                return;
            }
        };
        motor.fijar_volumen(self.volumen);
        if !vacia && let Some(ruta) = ruta {
            let resultado = if pausada {
                motor.cargar_en_pausa(&ruta)
            } else {
                motor.reproducir(&ruta)
            };
            if resultado.is_err() {
                self.motor = Some(motor);
                self.aviso = Some(texto(Clave::AvisoAudioError).into());
                self.reproduciendo = false;
                self.posicion = Duration::ZERO;
                self.instante_posicion = Instant::now();
                self.pendiente_reanudar = None;
                self.sincronizar_sistemas();
                cx.notify();
                return;
            }
            if !posicion.is_zero() {
                let _ = motor.buscar(posicion);
            }
            self.posicion = posicion;
            self.instante_posicion = Instant::now();
        }
        self.motor = Some(motor);
        cx.notify();
    }

    /// Fija el dispositivo preferido y reabre la salida si hace falta.
    pub(super) fn elegir_salida_audio(&mut self, id: String, cx: &mut Context<Self>) {
        let ya_activa = self
            .motor
            .as_ref()
            .is_some_and(|motor| motor.salida().id == id);
        self.ajustes.salida_audio = Some(id);
        self.persistir_ajustes(cx);
        if !ya_activa {
            self.reabrir_salida(cx);
        }
        cx.notify();
    }

    fn iniciar_reloj(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let (sonando, visible) = this
                    .read_with(cx, |this, _cx| {
                        // Con la mini abierta la principal está oculta pero el
                        // reloj debe seguir avanzando (posición, fin de pista y
                        // controles del sistema).
                        (
                            this.reproduciendo,
                            this.ventana_visible || this.mini_handle.is_some(),
                        )
                    })
                    .unwrap_or((false, true));
                let periodo = periodo_reloj(sonando, visible);
                cx.background_executor()
                    .timer(Duration::from_millis(periodo))
                    .await;

                let vivo = this
                    .update(cx, |this, cx| {
                        let dia = crate::utils::formatear::dia_local();
                        if this.dia_local_actual != dia {
                            this.dia_local_actual = dia;
                            if this.categoria == CategoriaColeccion::Inicio
                                && this.vista == Vista::Principal
                            {
                                cx.notify();
                            }
                        }
                        if this
                            .motor
                            .as_ref()
                            .is_some_and(MotorAudio::tomar_cambio_salida)
                        {
                            this.reabrir_salida(cx);
                        }
                        let visible = this.ventana_visible || this.mini_handle.is_some();
                        if !this.reproduciendo || !visible {
                            return;
                        }
                        let Some((posicion, vacia)) = this
                            .motor
                            .as_ref()
                            .map(|motor| (motor.posicion(), motor.esta_vacia()))
                        else {
                            return;
                        };

                        let en_gracia = this.ultimo_seek.is_some_and(|instante| {
                            instante.elapsed() < Duration::from_millis(MS_GRACIA_SEEK)
                        });
                        if en_gracia {
                            this.instante_posicion = Instant::now();
                            cx.notify();
                            return;
                        }

                        if vacia {
                            match decidir_final_pista(
                                this.repetir_actual,
                                this.bucle,
                                this.cola.hay_siguiente(),
                                this.cola.pistas().len() > 1,
                            ) {
                                FinalPista::Repetir => this.reproducir_cola_actual(cx),
                                FinalPista::Avanzar => this.siguiente(cx),
                                FinalPista::Detener => {
                                    if this.cola_temporal {
                                        this.terminar_cola_temporal(cx);
                                    } else {
                                        this.reproduciendo = false;
                                        this.posicion = this
                                            .cola
                                            .actual()
                                            .map(|pista| pista.duracion)
                                            .unwrap_or_default();
                                        this.instante_posicion = Instant::now();
                                        this.sincronizar_sistemas();
                                        cx.notify();
                                    }
                                }
                            }
                            return;
                        }

                        this.posicion = posicion;
                        this.instante_posicion = Instant::now();
                        this.controles_media.actualizar_posicion(posicion);
                        cx.notify();
                    })
                    .is_ok();

                if !vivo {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn reproducir_en_cola(&mut self, indice: usize, cx: &mut Context<Self>) {
        self.cola.ir_a(indice);
        self.reproducir_cola_actual(cx);
    }

    /// Fija y precarga las carátulas de la pista en curso (mini y grande) para
    /// que abrir la vista inmersiva no las vuelva a decodificar.
    fn mantener_caratula_actual(&mut self, cx: &mut Context<Self>) {
        let (nuevas, grande) = match self.cola.actual() {
            Some(pista) => {
                let mut rutas = Vec::new();
                if let Some(ruta) = &pista.caratula {
                    rutas.push(ruta.clone());
                }
                if let Some(ruta) = &pista.caratula_grande {
                    if !rutas.contains(ruta) {
                        rutas.push(ruta.clone());
                    }
                }
                (rutas, pista.caratula_grande.clone())
            }
            None => (Vec::new(), None),
        };
        let anteriores: Vec<PathBuf> = self
            .caratulas_fijadas
            .iter()
            .filter(|ruta| !nuevas.contains(ruta))
            .cloned()
            .collect();
        self.caratulas_fijadas = nuevas.clone();
        // La grande conserva actual y anterior; la antepasada se suelta.
        let (actual, anterior, a_liberar) = rotar_grande(
            self.caratula_grande_actual.take(),
            self.caratula_grande_anterior.take(),
            grande.clone(),
        );
        self.caratula_grande_actual = actual;
        self.caratula_grande_anterior = anterior;
        // La grande solo se precarga si hay quien pueda mostrarla (principal
        // visible o inmersiva abierta); en modo mini-only es un decodificado
        // de ~0,9 MB por pista que nadie pinta.
        let precargar_grande = self.ventana_visible
            || (self.estado_pantalla != EstadoPantalla::Cerrada
                && self.mini_handle.is_none());
        let cache = self.cache_caratulas.clone();
        cache.update(cx, |cache, cx| {
            for ruta in &anteriores {
                cache.desfijar(ruta);
            }
            for ruta in &nuevas {
                cache.fijar(ruta);
            }
            if let Some(ruta) = &grande
                && precargar_grande
            {
                cache.precargar(ruta, cx);
            }
            if let Some(ruta) = &a_liberar {
                cache.eliminar(ruta, cx);
            }
        });
    }

    pub(super) fn reproducir_cola_actual(&mut self, cx: &mut Context<Self>) {
        self.poner_cola_actual(true, cx);
    }

    /// Carga la pista actual en el motor. Con `reproducir` en falso la deja en
    /// pausa (siguiente/anterior cuando la cola está en pausa).
    fn poner_cola_actual(&mut self, reproducir: bool, cx: &mut Context<Self>) {
        let Some(ruta) = self.cola.actual().map(|p| p.ruta.clone()) else {
            self.mantener_caratula_actual(cx);
            return;
        };
        self.mantener_caratula_actual(cx);
        self.restauracion_pendiente = None;

        if self.motor.is_none() {
            match MotorAudio::nuevo(self.ajustes.salida_audio.as_deref()) {
                Ok(motor) => self.motor = Some(motor),
                Err(_) => {
                    self.aviso = Some(texto(Clave::AvisoAudioError).into());
                    cx.notify();
                    return;
                }
            }
        }

        let fallo = {
            let Some(motor) = self.motor.as_ref() else {
                return;
            };
            motor.fijar_volumen(self.volumen);
            let resultado = if reproducir {
                motor.reproducir(&ruta)
            } else {
                motor.cargar_en_pausa(&ruta)
            };
            if resultado.is_err() {
                // No dejar sonando la pista anterior con la nueva en pantalla.
                motor.detener();
                true
            } else {
                false
            }
        };
        if fallo {
            self.aviso = Some(texto(Clave::AvisoAudioError).into());
            self.reproduciendo = false;
            self.posicion = Duration::ZERO;
            self.instante_posicion = Instant::now();
            self.pendiente_reanudar = None;
            self.sincronizar_sistemas();
            cx.notify();
            return;
        }

        self.aviso = None;
        self.reproduciendo = reproducir;
        self.posicion = Duration::ZERO;
        self.instante_posicion = Instant::now();
        self.pendiente_reanudar = None;
        self.ultimo_seek = None;
        self.guardar_sesion_actual();
        // Publica el estado de inmediato aunque la principal esté oculta (mini):
        // el panel multimedia necesita saber cuándo puede ofrecer Reproducir.
        self.sincronizar_sistemas();
        self.reiniciar_letras_pista(cx);
        cx.notify();
    }

    fn reanudar_posicion(&mut self, posicion: Duration) {
        let Some(total) = self.cola.actual().map(|pista| pista.duracion) else {
            return;
        };
        if total.is_zero() {
            return;
        }
        let destino = posicion.min(total);
        if let Some(motor) = &self.motor {
            if motor.buscar(destino).is_ok() {
                self.posicion = destino;
                self.instante_posicion = Instant::now();
                self.controles_media.actualizar_posicion(destino);
            }
        }
    }

    /// Pistas para la cola aleatoria que arranca el botón de reproducción sin
    /// pista en curso: respeta la carpeta elegida si hay varias, y usa toda la
    /// colección con «Todas» o con una sola carpeta.
    fn canciones_para_aleatorio_sin_cola(&self) -> Vec<Pista> {
        let filtrar = self.ajustes.carpetas().len() > 1;
        match self.carpeta_filtro.as_deref() {
            Some(carpeta) if filtrar => self
                .canciones
                .iter()
                .filter(|pista| pista.ruta.starts_with(carpeta))
                .cloned()
                .collect(),
            _ => (*self.canciones).clone(),
        }
    }

    pub(super) fn alternar_reproduccion(&mut self, cx: &mut Context<Self>) {
        if self.cola.actual().is_none() {
            let pistas = self.canciones_para_aleatorio_sin_cola();
            if pistas.is_empty() {
                return;
            }
            self.origen_cola = OrigenCola::Canciones;
            self.cola = Cola::aleatoria(pistas);
            self.reproducir_cola_actual(cx);
            cx.notify();
            return;
        }

        let vacia = self
            .motor
            .as_ref()
            .map(|motor| motor.esta_vacia())
            .unwrap_or(true);

        if vacia {
            let reanudar = self.pendiente_reanudar.take();
            self.reproducir_cola_actual(cx);
            if let Some(posicion) = reanudar {
                self.reanudar_posicion(posicion);
            }
            cx.notify();
            return;
        }

        if let Some(motor) = &self.motor {
            motor.alternar();
            self.reproduciendo = !motor.esta_pausado();
        }
        self.sincronizar_sistemas();
        cx.notify();
    }

    pub(super) fn puede_siguiente(&self) -> bool {
        self.cola.actual().is_some()
            && self.cola.pistas().len() > 1
            && (self.bucle || self.cola.hay_siguiente())
    }

    pub(super) fn puede_anterior(&self) -> bool {
        self.cola.actual().is_some()
            && self.cola.pistas().len() > 1
            && (self.bucle || self.cola.hay_anterior())
    }

    /// `true` si el motor está pausado; siguiente/anterior conservan ese estado.
    fn en_pausa(&self) -> bool {
        !self.reproduciendo
            && self.motor.as_ref().is_some_and(|motor| motor.esta_pausado())
    }

    pub(super) fn siguiente(&mut self, cx: &mut Context<Self>) {
        if !self.puede_siguiente() {
            return;
        }
        let reproducir = !self.en_pausa();
        if self.cola.siguiente().is_none() {
            return;
        }
        self.sacudir_casete(-1.0, cx);
        self.poner_cola_actual(reproducir, cx);
    }

    pub(super) fn anterior(&mut self, cx: &mut Context<Self>) {
        if !self.puede_anterior() {
            return;
        }
        let reproducir = !self.en_pausa();
        if self.cola.anterior().is_none() {
            return;
        }
        self.sacudir_casete(1.0, cx);
        self.poner_cola_actual(reproducir, cx);
    }

    pub(super) fn buscar_fraccion(&mut self, fraccion: f32, cx: &mut Context<Self>) {
        let fraccion = fraccion.clamp(0.0, 1.0);
        self.ultimo_seek = Some(Instant::now());
        let Some(total) = self.cola.actual().map(|pista| pista.duracion) else {
            return;
        };
        if total.is_zero() {
            return;
        }
        let destino = total.mul_f32(fraccion);
        match &self.motor {
            Some(motor) => {
                let _ = motor.buscar(destino);
                self.posicion = destino;
            }
            None => {
                self.posicion = destino;
                self.pendiente_reanudar = Some(destino);
            }
        }
        self.instante_posicion = Instant::now();
        self.controles_media.actualizar_posicion(self.posicion);
        cx.notify();
    }

    pub(super) fn fijar_volumen(&mut self, fraccion: f32, cx: &mut Context<Self>) {
        let volumen = volumen_al_paso(fraccion);
        if (self.volumen - volumen).abs() < f32::EPSILON {
            return;
        }
        self.volumen = volumen;
        self.ajustes.volumen = volumen;
        if let Some(motor) = &self.motor {
            motor.fijar_volumen(volumen);
        }
        cx.notify();
    }

    pub(super) fn guardar_volumen(&mut self, cx: &mut Context<Self>) {
        self.persistir_ajustes(cx);
    }

    pub(super) fn alternar_bucle(&mut self, cx: &mut Context<Self>) {
        if self.cola_temporal {
            return;
        }
        self.bucle = !self.bucle;
        self.guardar_sesion_actual();
        cx.notify();
    }

    pub(super) fn fraccion_progreso(&self) -> f32 {
        let total = self.cola.actual().map(|p| p.duracion).unwrap_or_default();
        if total.is_zero() {
            0.0
        } else {
            (self.posicion.as_secs_f32() / total.as_secs_f32()).clamp(0.0, 1.0)
        }
    }

    /// Segundos transcurridos desde la última lectura del reloj, para que las
    /// ruedas giren de forma continua entre ticks (como `App::desfase_reloj`).
    pub(super) fn desfase_reloj(&self) -> f32 {
        if self
            .ultimo_seek
            .is_some_and(|instante| instante.elapsed() < Duration::from_millis(MS_GRACIA_SEEK))
        {
            return 0.0;
        }
        let transcurrido = self.instante_posicion.elapsed();
        if transcurrido <= Duration::from_millis(MS_EXTRAPOLACION_POSICION) {
            transcurrido.as_secs_f32()
        } else {
            0.0
        }
    }

    // -----------------------------------------------------------------
    // Datos visibles según búsqueda y orden
    // -----------------------------------------------------------------

    pub(super) fn pagina_con_paleta_adaptada(&self) -> bool {
        if !self.ajustes.usa_colores_album() {
            return false;
        }
        match &self.vista {
            Vista::Album(_) => true,
            Vista::Lista(id) => self
                .listas
                .obtener(*id)
                .is_some_and(|lista| lista.caratula_ruta().is_some()),
            _ => false,
        }
    }

    pub(super) fn paleta_interfaz(&mut self, cx: &mut Context<Self>) -> PaletaAlbum {
        let base = self.paleta_interfaz_base(cx);
        if let Some(t) = self.transicion_categoria.as_ref()
            && let Some(desde) = t.paleta_desde
        {
            return desde.mezclar(base, t.mezcla_paleta);
        }
        base
    }

    fn paleta_interfaz_base(&mut self, cx: &mut Context<Self>) -> PaletaAlbum {
        if self.pagina_con_paleta_adaptada() {
            let caratula = match &self.vista {
                Vista::Album(indice) => self
                    .coleccion
                    .albums
                    .get(*indice)
                    .and_then(|album| album.caratula.clone()),
                Vista::Lista(id) => self
                    .listas
                    .obtener(*id)
                    .and_then(|lista| lista.caratula_ruta()),
                _ => None,
            };
            return caratula
                .as_ref()
                .and_then(|ruta| self.paleta_caratula(ruta, cx))
                .unwrap_or_else(PaletaAlbum::del_tema);
        }

        if self.ajustes.usa_colores_interfaz() {
            let ruta = self.cola.actual().and_then(|pista| pista.caratula.clone());
            if let Some(ruta) = ruta {
                if let Some(paleta) = self.paleta_caratula(&ruta, cx) {
                    let con_superficies = PaletaAlbum::del_tema_con_superficies(
                        paleta.panel,
                        paleta.panel_alt,
                        paleta.acento,
                        paleta.sobre_acento,
                        paleta.borde,
                    );
                    self.ultima_paleta_interfaz = Some(con_superficies);
                    return con_superficies;
                }
                if self.paletas_pendientes.contains(&ruta) {
                    if let Some(anterior) = self.ultima_paleta_interfaz {
                        return anterior;
                    }
                }
            }
            self.ultima_paleta_interfaz = None;
        }

        PaletaAlbum::del_tema()
    }

    /// Paleta de los modales: con la vista inmersiva abierta siguen la paleta
    /// de la pista en curso (la misma que la inmersiva); si no, la de la
    /// interfaz.
    pub(super) fn paleta_modal(&mut self, cx: &mut Context<Self>) -> PaletaAlbum {
        if self.estado_pantalla == EstadoPantalla::Cerrada {
            return self.paleta_interfaz(cx);
        }
        let mut paleta = if self.ajustes.usa_colores_reproduccion() {
            let caratula = self.cola.actual().and_then(|pista| {
                pista
                    .caratula
                    .clone()
                    .or_else(|| pista.caratula_grande.clone())
            });
            if caratula.is_some() {
                self.paleta_pantalla(caratula.as_ref(), cx)
            } else {
                PaletaAlbum::del_tema()
            }
        } else {
            PaletaAlbum::del_tema()
        };
        if !self.ajustes.usa_fondos_color() {
            paleta.fondo = crate::tema::fondo();
        }
        paleta
    }

    pub(super) fn paleta_caratula(&mut self, ruta: &PathBuf, cx: &mut Context<Self>) -> Option<PaletaAlbum> {
        if let Some(paletas) = self.paletas_album.get(ruta).copied() {
            return paletas.map(|paletas| paletas.segun_tema());
        }
        self.solicitar_paleta(ruta.clone(), cx);
        None
    }

    fn solicitar_paleta(&mut self, ruta: PathBuf, cx: &mut Context<Self>) {
        if self.paletas_album.contains_key(&ruta) || !self.paletas_pendientes.insert(ruta.clone())
        {
            return;
        }
        cx.spawn(async move |this, cx| {
            let tarea = ruta.clone();
            let paleta = cx
                .background_spawn(async move { PaletasCaratula::desde_imagen(&tarea) })
                .await;
            this.update(cx, |this, cx| {
                this.paletas_pendientes.remove(&ruta);
                this.paletas_album.insert(ruta, paleta);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn clave_visibles(&self, orden: u8, invertir: bool) -> ClaveVisibles {
        ClaveVisibles {
            coleccion: self.revision_coleccion,
            favoritos: self.favoritos.version(),
            favoritos_albumes: self.favoritos_albumes.version(),
            orden,
            invertir,
            carpeta: self.carpeta_filtro.clone(),
        }
    }

    /// Si la ruta cae en la carpeta raíz elegida en el menú de carpetas.
    pub(super) fn en_carpeta_filtro(&self, ruta: &Path) -> bool {
        self.carpeta_filtro
            .as_deref()
            .is_none_or(|carpeta| ruta.starts_with(carpeta))
    }

    pub(super) fn puede_reordenar_favoritos(&self) -> bool {
        self.carpeta_filtro.is_none()
    }

    fn album_en_carpeta_filtro(&self, album: &Album) -> bool {
        self.carpeta_filtro.is_none()
            || album
                .pistas
                .iter()
                .any(|pista| self.en_carpeta_filtro(&pista.ruta))
    }

    /// Índices de los álbumes fijados en «Álbumes favoritos».
    pub(super) fn albumes_fijados(&self) -> HashSet<usize> {
        self.favoritos_albumes
            .entradas()
            .iter()
            .filter_map(|entrada| resolver_indice(entrada, &self.coleccion.albums))
            .collect()
    }

    pub(super) fn indices_visibles(&self) -> Rc<Vec<usize>> {
        let orden = match self.ajustes.orden_albumes {
            OrdenAlbumes::Pistas => 0,
            OrdenAlbumes::Nombre => 1,
            OrdenAlbumes::Anio => 2,
            OrdenAlbumes::Agregado => 3,
        };
        if self.estado == EstadoCarga::Escaneando {
            return Rc::new(
                self.coleccion
                    .albums
                    .iter()
                    .enumerate()
                    .filter(|(_, album)| self.album_en_carpeta_filtro(album))
                    .map(|(i, _)| i)
                    .collect(),
            );
        }
        let clave = self.clave_visibles(orden, self.ajustes.invertir_albumes);
        if let Some(valor) = self
            .cache_visibles
            .borrow()
            .albumes
            .as_ref()
            .filter(|entrada| entrada.clave == clave)
            .map(|entrada| Rc::clone(&entrada.valor))
        {
            return valor;
        }

        let mut indices: Vec<usize> = self
            .coleccion
            .albums
            .iter()
            .enumerate()
            .filter(|(_, album)| self.album_en_carpeta_filtro(album))
            .map(|(i, _)| i)
            .collect();

        let invertir = self.ajustes.invertir_albumes;
        indices.sort_by(|&a, &b| {
            let album_a = &self.coleccion.albums[a];
            let album_b = &self.coleccion.albums[b];
            let orden = match self.ajustes.orden_albumes {
                OrdenAlbumes::Pistas => album_b
                    .pistas
                    .len()
                    .cmp(&album_a.pistas.len())
                    .then_with(|| {
                        album_a
                            .titulo
                            .to_lowercase()
                            .cmp(&album_b.titulo.to_lowercase())
                    }),
                OrdenAlbumes::Nombre => album_a
                    .titulo
                    .to_lowercase()
                    .cmp(&album_b.titulo.to_lowercase())
                    .then_with(|| {
                        album_a
                            .artista
                            .to_lowercase()
                            .cmp(&album_b.artista.to_lowercase())
                    }),
                OrdenAlbumes::Anio => album_b
                    .anio
                    .unwrap_or(0)
                    .cmp(&album_a.anio.unwrap_or(0))
                    .then_with(|| {
                        album_a
                            .titulo
                            .to_lowercase()
                            .cmp(&album_b.titulo.to_lowercase())
                    }),
                OrdenAlbumes::Agregado => album_b
                    .agregado
                    .cmp(&album_a.agregado)
                    .then_with(|| {
                        album_a
                            .titulo
                            .to_lowercase()
                            .cmp(&album_b.titulo.to_lowercase())
                    }),
            };
            if invertir { orden.reverse() } else { orden }
        });
        let resultado = Rc::new(indices);
        self.cache_visibles.borrow_mut().albumes = Some(EntradaVisibles {
            clave,
            valor: Rc::clone(&resultado),
        });
        resultado
    }

    /// Total de álbumes recorribles con el cursor de teclado en la grilla.
    pub(super) fn total_albumes_cursor(&self) -> usize {
        self.indices_visibles().len()
    }

    /// Índice de colección del álbum en la posición del cursor.
    pub(super) fn album_en_cursor(&self, indice: usize) -> Option<usize> {
        self.indices_visibles().get(indice).copied()
    }

    /// Álbumes favoritos visibles como `(posición guardada, índice de álbum)`,
    /// en el orden manual del usuario. La búsqueda y la carpeta filtran, pero
    /// el orden de la grilla no los toca.
    pub(super) fn albumes_favoritos_visibles(&self) -> Rc<Vec<(usize, usize)>> {
        let clave = self.clave_visibles(0, false);
        if let Some(valor) = self
            .cache_visibles
            .borrow()
            .albumes_favoritos
            .as_ref()
            .filter(|entrada| entrada.clave == clave)
            .map(|entrada| Rc::clone(&entrada.valor))
        {
            return valor;
        }

        let mut visibles = Vec::new();
        let mut vistos = HashSet::new();
        for (posicion, entrada) in self.favoritos_albumes.entradas().iter().enumerate() {
            let Some(indice) =
                crate::coleccion::favoritos_albumes::resolver_indice(entrada, &self.coleccion.albums)
            else {
                continue;
            };
            if !vistos.insert(indice) {
                continue;
            }
            let album = &self.coleccion.albums[indice];
            if self.album_en_carpeta_filtro(album) {
                visibles.push((posicion, indice));
            }
        }
        let resultado = Rc::new(visibles);
        self.cache_visibles.borrow_mut().albumes_favoritos = Some(EntradaVisibles {
            clave,
            valor: Rc::clone(&resultado),
        });
        resultado
    }

    pub(super) fn artistas_visibles(&self) -> Rc<Vec<(String, usize, Option<PathBuf>)>> {
        let orden = match self.ajustes.orden_artistas {
            OrdenArtistas::Nombre => 0,
            OrdenArtistas::Pistas => 1,
            OrdenArtistas::Albumes => 2,
            OrdenArtistas::Agregado => 3,
        };
        let clave = self.clave_visibles(orden, self.ajustes.invertir_artistas);
        if let Some(valor) = self
            .cache_visibles
            .borrow()
            .artistas
            .as_ref()
            .filter(|entrada| entrada.clave == clave)
            .map(|entrada| Rc::clone(&entrada.valor))
        {
            return valor;
        }

        let filtrando_carpeta = self.carpeta_filtro.is_some();
        let mut por_artista: HashMap<&str, (usize, usize, u64, Option<PathBuf>)> =
            HashMap::new();
        for album in &self.coleccion.albums {
            let pistas_en_carpeta = if filtrando_carpeta {
                album
                    .pistas
                    .iter()
                    .filter(|pista| self.en_carpeta_filtro(&pista.ruta))
                    .count()
            } else {
                album.pistas.len()
            };
            if filtrando_carpeta && pistas_en_carpeta == 0 {
                continue;
            }
            let entrada = por_artista
                .entry(album.artista.as_str())
                .or_insert((0, 0, 0, None));
            entrada.0 += 1;
            entrada.1 += pistas_en_carpeta;
            entrada.2 = entrada.2.max(album.agregado);
            if entrada.3.is_none() {
                entrada.3 = album.caratula.clone();
            }
        }
        let mut artistas: Vec<(String, usize, usize, u64, Option<PathBuf>)> = self
            .coleccion
            .artistas
            .iter()
            .filter(|(nombre, _)| {
                !filtrando_carpeta || por_artista.contains_key(nombre.as_str())
            })
            .map(|(nombre, albumes)| {
                let (albumes_carpeta, pistas, agregado, caratula) = por_artista
                    .get(nombre.as_str())
                    .cloned()
                    .unwrap_or((0, 0, 0, None));
                let albumes = if filtrando_carpeta {
                    albumes_carpeta
                } else {
                    *albumes
                };
                (nombre.clone(), albumes, pistas, agregado, caratula)
            })
            .collect();

        let invertir = self.ajustes.invertir_artistas;
        artistas.sort_by(
            |(nombre_a, albumes_a, pistas_a, agregado_a, _),
             (nombre_b, albumes_b, pistas_b, agregado_b, _)| {
                let por_nombre = |a: &str, b: &str| {
                    let a_desc = a == escaner::ARTISTA_DESCONOCIDO;
                    let b_desc = b == escaner::ARTISTA_DESCONOCIDO;
                    a_desc
                        .cmp(&b_desc)
                        .then_with(|| a.to_lowercase().cmp(&b.to_lowercase()))
                };
                let orden = match self.ajustes.orden_artistas {
                    OrdenArtistas::Nombre => por_nombre(nombre_a, nombre_b),
                    OrdenArtistas::Pistas => pistas_b
                        .cmp(pistas_a)
                        .then_with(|| por_nombre(nombre_a, nombre_b)),
                    OrdenArtistas::Albumes => albumes_b
                        .cmp(albumes_a)
                        .then_with(|| por_nombre(nombre_a, nombre_b)),
                    OrdenArtistas::Agregado => agregado_b
                        .cmp(agregado_a)
                        .then_with(|| por_nombre(nombre_a, nombre_b)),
                };
                if invertir { orden.reverse() } else { orden }
            },
        );
        let resultado = Rc::new(
            artistas
                .into_iter()
                .map(|(nombre, _, pistas, _, caratula)| (nombre, pistas, caratula))
                .collect(),
        );
        self.cache_visibles.borrow_mut().artistas = Some(EntradaVisibles {
            clave,
            valor: Rc::clone(&resultado),
        });
        resultado
    }

    pub(super) fn pista_por_ruta_ref(&self, ruta: &Path) -> Option<&Pista> {
        self.coleccion
            .albums
            .iter()
            .flat_map(|album| album.pistas.iter())
            .find(|pista| pista.ruta == ruta)
    }

    /// Si la pista en curso existe en la colección. Se guarda por revisión y
    /// ruta para no recorrer todos los álbumes en cada repintado de la inmersiva.
    pub(super) fn pista_actual_en_coleccion(&mut self) -> bool {
        let Some(ruta) = self.cola.actual().map(|pista| pista.ruta.clone()) else {
            return false;
        };
        let revision = self.revision_coleccion;
        if let Some((rev, cache_ruta, valor)) = &self.pista_en_coleccion_cache
            && *rev == revision
            && cache_ruta == &ruta
        {
            return *valor;
        }
        let valor = self.pista_por_ruta_ref(&ruta).is_some();
        self.pista_en_coleccion_cache = Some((revision, ruta, valor));
        valor
    }

    pub(super) fn es_favorito(&self, ruta: &Path) -> bool {
        self.favoritos.contiene(ruta)
    }

    pub(super) fn favoritos_visibles(&self) -> Rc<Vec<Pista>> {
        self.favoritos_ordenados(true)
    }

    /// Favoritos ordenados; con `aplicar_busqueda` a `false` es la lista
    /// completa para exportar (no los resultados visibles).
    pub(super) fn favoritos_ordenados(&self, aplicar_busqueda: bool) -> Rc<Vec<Pista>> {
        let orden = match self.ajustes.orden_favoritos {
            OrdenFavoritos::Anadido => 0,
            OrdenFavoritos::Duracion => 1,
            OrdenFavoritos::Artista => 2,
            OrdenFavoritos::Album => 3,
        };
        let clave = self.clave_visibles(orden, self.ajustes.invertir_favoritos);
        let cacheado = {
            let cache = self.cache_visibles.borrow();
            let entrada = if aplicar_busqueda {
                cache.favoritos.as_ref()
            } else {
                cache.favoritos_todos.as_ref()
            };
            entrada
                .filter(|entrada| entrada.clave == clave)
                .map(|entrada| Rc::clone(&entrada.valor))
        };
        if let Some(valor) = cacheado {
            return valor;
        }

        let mut por_ruta: HashMap<&Path, &Pista> = HashMap::new();
        for album in &self.coleccion.albums {
            for pista in &album.pistas {
                por_ruta.insert(pista.ruta.as_path(), pista);
            }
        }
        let mut entradas: Vec<(usize, &Pista)> = self
            .favoritos
            .rutas()
            .iter()
            .enumerate()
            .filter_map(|(indice, ruta)| {
                por_ruta
                    .get(ruta.as_path())
                    .map(|pista| (indice, *pista))
            })
            .filter(|(_, pista)| {
                !aplicar_busqueda || self.en_carpeta_filtro(&pista.ruta)
            })
            .collect();

        let invertir = self.ajustes.invertir_favoritos;
        entradas.sort_by(|(indice_a, a), (indice_b, b)| {
            let por_titulo = |a: &Pista, b: &Pista| {
                a.titulo
                    .to_lowercase()
                    .cmp(&b.titulo.to_lowercase())
                    .then_with(|| a.ruta.cmp(&b.ruta))
            };
            let orden = match self.ajustes.orden_favoritos {
                OrdenFavoritos::Anadido => indice_b.cmp(indice_a).then_with(|| por_titulo(a, b)),
                OrdenFavoritos::Duracion => b.duracion
                    .cmp(&a.duracion)
                    .then_with(|| por_titulo(a, b)),
                OrdenFavoritos::Artista => a
                    .artista
                    .to_lowercase()
                    .cmp(&b.artista.to_lowercase())
                    .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
                    .then_with(|| a.numero.cmp(&b.numero))
                    .then_with(|| por_titulo(a, b)),
                OrdenFavoritos::Album => a
                    .album
                    .to_lowercase()
                    .cmp(&b.album.to_lowercase())
                    .then_with(|| a.numero.cmp(&b.numero))
                    .then_with(|| por_titulo(a, b)),
            };
            if invertir { orden.reverse() } else { orden }
        });
        let resultado = Rc::new(
            entradas
                .into_iter()
                .map(|(_, pista)| pista.clone())
                .collect::<Vec<_>>(),
        );
        let mut cache = self.cache_visibles.borrow_mut();
        let entrada = EntradaVisibles {
            clave,
            valor: Rc::clone(&resultado),
        };
        if aplicar_busqueda {
            cache.favoritos = Some(entrada);
        } else {
            cache.favoritos_todos = Some(entrada);
        }
        drop(cache);
        resultado
    }

    pub(super) fn canciones_visibles(&self) -> Rc<Vec<Pista>> {
        let escaneando = self.estado == EstadoCarga::Escaneando;
        let orden = if escaneando {
            0
        } else {
            match self.ajustes.orden_canciones {
                OrdenCanciones::Nombre => 0,
                OrdenCanciones::Artista => 1,
                OrdenCanciones::Album => 2,
                OrdenCanciones::Duracion => 3,
                OrdenCanciones::Agregado => 4,
            }
        };
        let invertir = !escaneando && self.ajustes.invertir_canciones;
        let clave = self.clave_visibles(orden, invertir);
        if let Some(valor) = self
            .cache_visibles
            .borrow()
            .canciones
            .as_ref()
            .filter(|entrada| entrada.clave == clave)
            .map(|entrada| Rc::clone(&entrada.valor))
        {
            return valor;
        }

        let mut pistas: Vec<&Pista> = if escaneando {
            self.canciones.iter().collect()
        } else {
            self.coleccion
                .albums
                .iter()
                .flat_map(|album| album.pistas.iter())
                .collect()
        };
        pistas.retain(|pista| self.en_carpeta_filtro(&pista.ruta));

        if escaneando {
            let resultado = Rc::new(pistas.into_iter().cloned().collect::<Vec<_>>());
            self.cache_visibles.borrow_mut().canciones = Some(EntradaVisibles {
                clave,
                valor: Rc::clone(&resultado),
            });
            return resultado;
        }
        pistas.sort_by(|a, b| {
            let por_titulo = |a: &Pista, b: &Pista| {
                a.titulo
                    .to_lowercase()
                    .cmp(&b.titulo.to_lowercase())
                    .then_with(|| a.ruta.cmp(&b.ruta))
            };
            let orden = match self.ajustes.orden_canciones {
                OrdenCanciones::Nombre => por_titulo(a, b).then_with(|| {
                    a.artista.to_lowercase().cmp(&b.artista.to_lowercase())
                }),
                OrdenCanciones::Artista => a
                    .artista
                    .to_lowercase()
                    .cmp(&b.artista.to_lowercase())
                    .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
                    .then_with(|| a.numero.cmp(&b.numero))
                    .then_with(|| por_titulo(a, b)),
                OrdenCanciones::Album => a
                    .album
                    .to_lowercase()
                    .cmp(&b.album.to_lowercase())
                    .then_with(|| a.numero.cmp(&b.numero))
                    .then_with(|| por_titulo(a, b))
                    .then_with(|| {
                        a.artista.to_lowercase().cmp(&b.artista.to_lowercase())
                    }),
                OrdenCanciones::Duracion => {
                    b.duracion.cmp(&a.duracion).then_with(|| por_titulo(a, b))
                }
                OrdenCanciones::Agregado => {
                    b.agregado.cmp(&a.agregado).then_with(|| por_titulo(a, b))
                }
            };
            if invertir { orden.reverse() } else { orden }
        });
        let resultado = Rc::new(
            pistas
                .into_iter()
                .cloned()
                .collect::<Vec<_>>(),
        );
        self.cache_visibles.borrow_mut().canciones = Some(EntradaVisibles {
            clave,
            valor: Rc::clone(&resultado),
        });
        resultado
    }

    pub(super) fn canciones_de_artista(&self, artista: &str) -> Vec<Pista> {
        let mut pistas: Vec<&Pista> = self
            .coleccion
            .albums
            .iter()
            .filter(|album| album.artista == artista)
            .flat_map(|album| album.pistas.iter())
            .filter(|pista| self.en_carpeta_filtro(&pista.ruta))
            .collect();
        pistas.sort_by(|a, b| {
            a.album
                .to_lowercase()
                .cmp(&b.album.to_lowercase())
                .then_with(|| a.numero.cmp(&b.numero))
                .then_with(|| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase()))
                .then_with(|| a.ruta.cmp(&b.ruta))
        });
        pistas.into_iter().cloned().collect()
    }

    pub(super) fn albumes_de_artista(&self, artista: &str) -> Vec<usize> {
        self.coleccion
            .albums
            .iter()
            .enumerate()
            .filter(|(_, album)| {
                album.artista == artista
                    && (self.carpeta_filtro.is_none()
                        || album.pistas.iter().any(|pista| self.en_carpeta_filtro(&pista.ruta)))
            })
            .map(|(indice, _)| indice)
            .collect()
    }

    pub(super) fn indices_pistas_album(&self, album: &Album) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..album.pistas.len()).collect();
        if self.carpeta_filtro.is_some() {
            indices.retain(|&indice| {
                album
                    .pistas
                    .get(indice)
                    .is_some_and(|pista| self.en_carpeta_filtro(&pista.ruta))
            });
        }
        indices
    }

    pub(super) fn titulo_categoria_actual(
        &self,
    ) -> Option<(usize, &'static str, &'static str)> {
        if self.vista != Vista::Principal {
            return None;
        }
        Some(match self.categoria {
            CategoriaColeccion::Inicio => return None,
            CategoriaColeccion::Albumes => (
                self.indices_visibles().len(),
                texto(Clave::TituloAlbumSingular),
                texto(Clave::TituloAlbumPlural),
            ),
            CategoriaColeccion::Canciones => (
                self.canciones_visibles().len(),
                texto(Clave::TituloCancionSingular),
                texto(Clave::TituloCancionPlural),
            ),
            CategoriaColeccion::Artistas => (
                self.artistas_visibles().len(),
                texto(Clave::TituloArtistaSingular),
                texto(Clave::TituloArtistaPlural),
            ),
            CategoriaColeccion::Favoritos => (
                self.favoritos_visibles().len(),
                texto(Clave::TituloFavoritoSingular),
                texto(Clave::TituloFavoritoPlural),
            ),
            CategoriaColeccion::Listas => (
                self.listas.listas.len(),
                texto(Clave::TituloListaSingular),
                texto(Clave::TituloListaPlural),
            ),
            CategoriaColeccion::ColaActual => (
                self.cola.pistas().len(),
                if self.cola_temporal {
                    texto(Clave::TituloColaTemporal)
                } else {
                    texto(Clave::TituloColaSingular)
                },
                if self.cola_temporal {
                    texto(Clave::TituloColaTemporal)
                } else {
                    texto(Clave::TituloColaPlural)
                },
            ),
        })
    }

    pub(super) fn permite_ordenar(&self) -> bool {
        self.estado != EstadoCarga::Escaneando
            && self.vista == Vista::Principal
            && !matches!(
                self.categoria,
                CategoriaColeccion::Listas | CategoriaColeccion::Inicio
            )
    }

    /// El filtro por carpetas raíz sigue disponible en Inicio aunque esa
    /// categoría no tenga orden.
    pub(super) fn permite_filtrar_carpetas(&self) -> bool {
        self.permite_ordenar()
            || (self.estado != EstadoCarga::Escaneando
                && self.vista == Vista::Principal
                && self.categoria == CategoriaColeccion::Inicio)
    }

    /// Vistas cuyo contenido viaja por debajo de la barra translúcida y pinta
    /// en ella el degradado opaco→`ALFA_BARRA_TITULO`.
    pub(super) fn vista_sin_cabecera(&self) -> bool {
        match &self.vista {
            Vista::Album(_) | Vista::Lista(_) | Vista::Artista(_) => true,
            Vista::Principal => true,
        }
    }

    // -----------------------------------------------------------------
    // Navegación y acciones de vista
    // -----------------------------------------------------------------

    /// Si la página principal está desplazada y pide el degradado superior.
    fn necesita_sombra_superior_principal(&self) -> bool {
        if !matches!(self.vista, Vista::Principal) {
            return false;
        }
        let desplazada = |y: Pixels| y < px(-0.5);
        match self.categoria {
            CategoriaColeccion::Inicio => desplazada(self.handle_inicio.offset().y),
            CategoriaColeccion::Albumes | CategoriaColeccion::ColaActual => {
                desplazada(self.handle_albumes.offset().y)
            }
            CategoriaColeccion::Canciones => {
                desplazada(self.handle_canciones.0.borrow().base_handle.offset().y)
            }
            CategoriaColeccion::Favoritos => {
                desplazada(self.handle_favoritos.0.borrow().base_handle.offset().y)
            }
            CategoriaColeccion::Artistas => {
                desplazada(self.handle_artistas.0.borrow().base_handle.offset().y)
            }
            CategoriaColeccion::Listas => {
                desplazada(self.handle_listas.0.borrow().base_handle.offset().y)
            }
        }
    }

    /// Canciones, Favoritos y Listas no conservan scroll: sus acciones van al
    /// inicio del contenido y deben verse al entrar.
    pub(super) fn reiniciar_scroll_categorias_sin_memoria(&mut self) {
        let cero = point(gpui::px(0.0), gpui::px(0.0));
        for handle in [
            &self.handle_canciones,
            &self.handle_favoritos,
            &self.handle_listas,
        ] {
            handle.0.borrow().base_handle.set_offset(cero);
        }
    }

    /// Visibilidad del degradado superior de la raíz: durante la transición
    /// se conserva la de la página que sale; al terminar manda la categoría
    /// activa (el cambio de id de la animación hace el fundido).
    fn sombra_superior_visible_actual(&self) -> bool {
        match self.transicion_categoria.as_ref() {
            Some(t) if t.activa() => t.sombra_desde,
            _ => self.necesita_sombra_superior_principal(),
        }
    }

    /// Cambia de categoría con la transición del sidebar: la página actual se
    /// funde con el velo 130 ms y la nueva emerge 165 ms con un desplazamiento
    /// vertical de 8 px (ver `pagina_con_transicion_categoria`).
    pub(super) fn fijar_categoria(
        &mut self,
        categoria: CategoriaColeccion,
        cx: &mut Context<Self>,
    ) {
        if !self.categoria_visible(categoria) {
            return;
        }
        let en_salida = self
            .transicion_categoria
            .as_ref()
            .is_some_and(|t| t.en_salida());
        if categoria == self.categoria {
            if en_salida {
                // Cancelar un salto pendiente: se queda la página actual y el
                // velo se retira suavemente.
                if let Some(t) = self.transicion_categoria.as_mut() {
                    t.cancelar_salida(Instant::now());
                }
                cx.notify();
            }
            self.aplicar_categoria(categoria, cx);
            return;
        }
        if self.transicion_categoria.as_ref().is_some_and(|t| {
            t.en_salida() && t.destino == Some(categoria)
        }) {
            return;
        }
        let ahora = Instant::now();
        if cx.reduce_motion() {
            self.aplicar_categoria(categoria, cx);
            self.transicion_categoria = Some(TransicionCategoria::estable());
            cx.notify();
            return;
        }
        let actual = self
            .transicion_categoria
            .as_ref()
            .and_then(|t| t.destino)
            .unwrap_or(self.categoria);
        let direccion = direccion_categoria(actual, categoria);
        let ya_activa = self
            .transicion_categoria
            .as_ref()
            .is_some_and(|t| t.activa());
        if en_salida {
            // Clic rápido en otra categoría: se conserva la salida en curso y
            // solo cambia el destino.
            if let Some(t) = self.transicion_categoria.as_mut() {
                t.cambiar_destino(categoria, direccion, ahora);
            }
        } else {
            let paleta_desde = self.paleta_interfaz(cx);
            let sombra_desde = self.sombra_superior_visible_actual();
            let base = self
                .transicion_categoria
                .unwrap_or_else(TransicionCategoria::estable);
            self.transicion_categoria = Some(base.salida_desde(
                categoria,
                direccion,
                ahora,
                paleta_desde,
                sombra_desde,
            ));
        }
        if !ya_activa {
            self.iniciar_bucle_transicion_categoria(cx);
        }
        cx.notify();
    }

    fn iniciar_bucle_transicion_categoria(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(MS_FRAME_CATEGORIA))
                    .await;
                let seguir = this
                    .update(cx, |this, cx| this.avanzar_transicion_categoria(cx))
                    .unwrap_or(false);
                if !seguir {
                    break;
                }
            }
        })
        .detach();
    }

    /// Avanza la transición en cada frame. El cambio de categoría ocurre cuando
    /// la salida llega al velo opaco, nunca antes; devuelve si sigue activa.
    fn avanzar_transicion_categoria(&mut self, cx: &mut Context<Self>) -> bool {
        let reduce = cx.reduce_motion();
        let Some(mut transicion) = self.transicion_categoria else {
            return false;
        };
        let destino = transicion.avanzar(Instant::now(), reduce);
        self.transicion_categoria = Some(transicion);
        if let Some(destino) = destino {
            self.aplicar_categoria(destino, cx);
        }
        let activa = transicion.activa();
        cx.notify();
        activa
    }

    fn aplicar_categoria(&mut self, categoria: CategoriaColeccion, cx: &mut Context<Self>) {
        self.categoria = categoria;
        self.vista = Vista::Principal;
        self.reiniciar_scroll_categorias_sin_memoria();
        self.fila_hover = None;
        self.portada_album_hover = false;
        self.inicio_principal_hover = None;
        self.cerrar_buscador_sin_foco(cx);
        self.salida_atras = false;
        self.seleccion_lista = None;
        self.cursor_lista = None;
        self.transicion_caratula = None;
        self.foco_accion_contenido_pendiente = None;
        self.ultima_accion_contenido = 0;
        self.arrastre_album = None;
        self.album_soltado = None;
        self.albumes_sin_fundido_portada.clear();
        self.olvidar_fundido_rejilla_albumes();
        self.cerrar_ordenar_sin_foco(cx);
        self.cerrar_menu_cancion_sin_animacion(cx);
        self.cerrar_menu_album_sin_animacion(cx);
        self.cerrar_menu_lista_sin_animacion(cx);
        cx.notify();
    }

    pub(super) fn abrir_album_animado(
        &mut self,
        indice: usize,
        origen: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.abrir_album_interno(indice, Some(origen), cx);
    }

    pub(super) fn abrir_album_sin_transicion(&mut self, indice: usize, cx: &mut Context<Self>) {
        self.abrir_album_interno(indice, None, cx);
    }

    fn abrir_album_interno(
        &mut self,
        indice: usize,
        origen: Option<Bounds<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        if indice >= self.coleccion.albums.len() {
            return;
        }
        self.vista = Vista::Album(indice);
        self.cerrar_buscador_sin_foco(cx);
        self.salida_atras = false;
        self.album_tarjeta_hover = None;
        self.fila_hover = None;
        self.portada_album_hover = false;
        self.seleccion_lista = None;
        self.cerrar_ordenar_sin_foco(cx);
        self.cerrar_menu_cancion_sin_animacion(cx);
        self.cerrar_menu_album_sin_animacion(cx);
        self.cerrar_menu_lista_sin_animacion(cx);
        self.arrastre_fila = None;
        self.arrastre_album = None;
        self.album_soltado = None;
        self.albumes_sin_fundido_portada.clear();
        self.scroll_unificado
            .set_offset(gpui::point(px(0.0), px(0.0)));
        self.handle_detalle
            .0
            .borrow()
            .base_handle
            .set_offset(gpui::point(px(0.0), px(0.0)));
        self.iniciar_transicion_caratula(
            DestinoTransicion::Album(indice),
            origen,
            cx,
        );
        self.preparar_entrada_acciones();
        if self.modo_teclado && self.foco_accion_contenido_pendiente.is_none() {
            self.cursor_lista = Some(CursorLista {
                zona: ZonaLista::PistasAlbum,
                indice: 0,
            });
        } else if !self.modo_teclado {
            self.cursor_lista = None;
        }
        cx.notify();
    }

    fn iniciar_transicion_caratula(
        &mut self,
        destino: DestinoTransicion,
        origen: Option<Bounds<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        self.generacion_transicion_caratula =
            self.generacion_transicion_caratula.wrapping_add(1);
        let generacion = self.generacion_transicion_caratula;
        self.transicion_caratula = origen
            .filter(|rect| rect.size.width > px(0.0) && rect.size.height > px(0.0))
            .map(|origen| TransicionCaratula {
                destino: destino.clone(),
                generacion,
                origen,
                rect_destino: None,
            });
        if self.transicion_caratula.is_none() {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(340))
                .await;
            this.update(cx, |this, cx| {
                let sigue = this.generacion_transicion_caratula == generacion
                    && this
                        .transicion_caratula
                        .as_ref()
                        .is_some_and(|transicion| transicion.destino == destino);
                if sigue {
                    this.transicion_caratula = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn abrir_artista(&mut self, artista: String, cx: &mut Context<Self>) {
        self.abrir_artista_interno(artista, None, cx);
    }

    pub(super) fn abrir_artista_animado(
        &mut self,
        artista: String,
        origen: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.abrir_artista_interno(artista, Some(origen), cx);
    }

    fn abrir_artista_interno(
        &mut self,
        artista: String,
        origen: Option<Bounds<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        self.vista = Vista::Artista(artista.clone());
        self.fila_hover = None;
        self.portada_album_hover = false;
        self.cerrar_buscador_sin_foco(cx);
        self.salida_atras = false;
        self.seleccion_lista = None;
        self.transicion_caratula = None;
        self.cerrar_ordenar_sin_foco(cx);
        self.cerrar_menu_cancion_sin_animacion(cx);
        self.cerrar_menu_album_sin_animacion(cx);
        self.cerrar_menu_lista_sin_animacion(cx);
        self.arrastre_fila = None;
        self.arrastre_album = None;
        self.album_soltado = None;
        self.albumes_sin_fundido_portada.clear();
        self.scroll_unificado
            .set_offset(gpui::point(px(0.0), px(0.0)));
        self.handle_detalle
            .0
            .borrow()
            .base_handle
            .set_offset(gpui::point(px(0.0), px(0.0)));
        self.olvidar_fundido_rejilla_albumes();
        let zona_inicial = if self.albumes_de_artista(&artista).is_empty() {
            ZonaLista::ArtistaCanciones
        } else {
            ZonaLista::ArtistaAlbumes
        };
        self.iniciar_transicion_caratula(
            DestinoTransicion::Artista(artista),
            origen,
            cx,
        );
        self.preparar_entrada_acciones();
        if self.modo_teclado && self.foco_accion_contenido_pendiente.is_none() {
            self.cursor_lista = Some(CursorLista {
                zona: zona_inicial,
                indice: 0,
            });
        } else if !self.modo_teclado {
            self.cursor_lista = None;
        }
        cx.notify();
    }

    pub(super) fn abrir_lista(&mut self, id: u64, cx: &mut Context<Self>) {
        self.vista = Vista::Lista(id);
        self.fila_hover = None;
        self.portada_album_hover = false;
        self.cerrar_buscador_sin_foco(cx);
        self.salida_atras = false;
        self.seleccion_lista = None;
        self.transicion_caratula = None;
        self.cerrar_ordenar_sin_foco(cx);
        self.cerrar_menu_cancion_sin_animacion(cx);
        self.cerrar_menu_album_sin_animacion(cx);
        self.cerrar_menu_lista_sin_animacion(cx);
        self.arrastre_fila = None;
        self.fantasma_fila.borrow_mut().take();
        self.scroll_unificado
            .set_offset(gpui::point(gpui::px(0.0), gpui::px(0.0)));
        self.preparar_entrada_acciones();
        if self.modo_teclado && self.foco_accion_contenido_pendiente.is_none() {
            self.cursor_lista = Some(CursorLista {
                zona: ZonaLista::Lista,
                indice: 0,
            });
        } else if !self.modo_teclado {
            self.cursor_lista = None;
        }
        cx.notify();
    }

    pub(super) fn retroceder_vista(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.orden_abierto {
            self.orden_abierto = false;
            self.orden_cerrando = false;
            self.popup_carpetas = false;
            self.indice_foco_orden = None;
            cx.notify();
            return true;
        }
        let (zona_vuelta, indice_vuelta) = match &self.vista {
            Vista::Principal => return false,
            Vista::Album(indice) => (
                Some(ZonaLista::Albumes),
                self.indices_visibles().iter().position(|otro| otro == indice),
            ),
            Vista::Artista(artista) => (
                Some(ZonaLista::Artistas),
                self.artistas_visibles()
                    .iter()
                    .position(|(nombre, _, _)| nombre == artista),
            ),
            Vista::Lista(id) => (
                Some(ZonaLista::Listas),
                self.listas.listas.iter().position(|lista| lista.id == *id),
            ),
        };
        let en_accion = self
            .focos_accion_contenido
            .iter()
            .any(|foco| foco.is_focused(window));
        self.vista = Vista::Principal;
        self.reiniciar_scroll_categorias_sin_memoria();
        self.fila_hover = None;
        self.portada_album_hover = false;
        self.sincronizar_busqueda_con_vista(cx);
        self.salida_atras = true;
        self.generacion_salida_atras = self.generacion_salida_atras.wrapping_add(1);
        let generacion = self.generacion_salida_atras;
        self.transicion_caratula = None;
        self.seleccion_lista = None;
        self.cursor_lista = None;
        self.foco_accion_contenido_pendiente = None;
        self.ultima_accion_contenido = 0;
        if self.buscador_abierto {
            self.enfocar_input_busqueda(window, cx);
        } else {
            if self.modo_teclado || en_accion {
                let foco = self.foco_area_contenido.clone();
                window.focus(&foco, cx);
            }
            if self.modo_teclado
                && let (Some(zona), Some(indice)) = (zona_vuelta, indice_vuelta)
            {
                self.cursor_lista = Some(CursorLista { zona, indice });
            }
        }
        self.arrastre_fila = None;
        self.arrastre_album = None;
        self.album_soltado = None;
        self.albumes_sin_fundido_portada.clear();
        self.fantasma_fila.borrow_mut().take();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(
                    crate::ui::barra_titulo::MS_ABRIR_ATRAS + 40,
                ))
                .await;
            this.update(cx, |this, cx| {
                if this.generacion_salida_atras == generacion && this.salida_atras {
                    this.salida_atras = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
        true
    }

    /// Botón «atrás» del ratón: cierra la capa de letras/inmersiva o vuelve de
    /// un detalle, sin robar el foco al teclado.
    pub(super) fn retroceder_con_raton(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.cola_modal.is_some()
            && self.origen_panel_cola == crate::ui::modales::OrigenColaPanel::Barra
        {
            self.cerrar_cola_modal(window, cx);
            return;
        }
        if self.bienvenida_abierta
            || self.dialogo_eliminar.is_some()
            || self.actualizacion.modal_actualizado.is_some()
            || self.modal_elegir_letra.is_some()
            || self.atajos_modal.is_some()
            || self.info_pista_modal.is_some()
            || self.cola_modal.is_some()
            || self.ajustes_modal.is_some()
            || self.formulario_lista.is_some()
            || self.editor_metadatos.is_some()
            || self.fusion.is_some()
            || self.menu_cancion.is_some()
            || self.menu_album.is_some()
            || self.menu_lista.is_some()
            || self.orden_abierto
        {
            return;
        }

        if self.estado_pantalla != EstadoPantalla::Cerrada {
            if self.letras_visibles {
                self.alternar_letras(window, cx);
            } else {
                self.cerrar_pantalla(cx);
            }
            return;
        }

        if matches!(self.vista, Vista::Principal) {
            return;
        }
        self.vista = Vista::Principal;
        self.reiniciar_scroll_categorias_sin_memoria();
        self.fila_hover = None;
        self.portada_album_hover = false;
        self.sincronizar_busqueda_con_vista(cx);
        self.salida_atras = true;
        self.generacion_salida_atras = self.generacion_salida_atras.wrapping_add(1);
        let generacion = self.generacion_salida_atras;
        self.transicion_caratula = None;
        self.seleccion_lista = None;
        self.cursor_lista = None;
        self.foco_accion_contenido_pendiente = None;
        self.ultima_accion_contenido = 0;
        self.arrastre_fila = None;
        self.arrastre_album = None;
        self.album_soltado = None;
        self.albumes_sin_fundido_portada.clear();
        self.fantasma_fila.borrow_mut().take();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(
                    crate::ui::barra_titulo::MS_ABRIR_ATRAS + 40,
                ))
                .await;
            this.update(cx, |this, cx| {
                if this.generacion_salida_atras == generacion && this.salida_atras {
                    this.salida_atras = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Registra el rectángulo destino de la carátula del detalle para animar
    /// el vuelo desde la rejilla.
    pub(super) fn registrar_destino_caratula(
        &mut self,
        destino_vista: DestinoTransicion,
        destino: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(transicion) = self.transicion_caratula.as_mut() else {
            return;
        };
        if transicion.destino != destino_vista || transicion.rect_destino == Some(destino) {
            return;
        }
        transicion.rect_destino = Some(destino);
        cx.notify();
    }

    /// Funde el resplandor de la tarjeta del álbum en curso al cambiar el
    /// estado de reproducción. El valor vive en `Raiz` para no reiniciarse al
    /// remontarse filas de la grid virtualizada.
    pub(super) fn sincronizar_resplandor(&mut self, cx: &mut Context<Self>) {
        if self.resplandor_reproduciendo == self.reproduciendo {
            return;
        }
        self.resplandor_reproduciendo = self.reproduciendo;
        let desde = self.resplandor_album;
        let hasta = if self.reproduciendo { 1.0 } else { 0.0 };
        self.generacion_resplandor = self.generacion_resplandor.wrapping_add(1);
        if cx.reduce_motion() {
            self.resplandor_album = hasta;
            cx.notify();
            return;
        }
        let generacion = self.generacion_resplandor;
        let duracion = (crate::tema::MS_RESPLANDOR as f32 / 1000.0).max(0.001);
        cx.spawn(async move |this, cx| {
            let inicio = Instant::now();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let avance = (inicio.elapsed().as_secs_f32() / duracion).clamp(0.0, 1.0);
                let suave = avance * avance * (3.0 - 2.0 * avance);
                let valor = desde + (hasta - desde) * suave;
                let seguir = this
                    .update(cx, |this, cx| {
                        if this.generacion_resplandor != generacion {
                            return false;
                        }
                        this.resplandor_album = valor;
                        cx.notify();
                        avance < 1.0
                    })
                    .unwrap_or(false);
                if !seguir {
                    break;
                }
            }
        })
        .detach();
    }

    /// Sincroniza el pestañeo de la rejilla de álbumes con las columnas que
    /// caben ahora. Devuelve `(columnas a pintar, opacidad, interactiva)`.
    pub(super) fn preparar_fundido_rejilla_albumes(
        &mut self,
        columnas_deseadas: usize,
        total: usize,
        cx: &mut Context<Self>,
    ) -> (usize, f32, bool) {
        let iniciar = self
            .fundido_rejilla_albumes
            .sincronizar(columnas_deseadas, total, cx.reduce_motion());
        if iniciar {
            self.generacion_fundido_rejilla_albumes = self
                .generacion_fundido_rejilla_albumes
                .wrapping_add(1);
            let generacion = self.generacion_fundido_rejilla_albumes;
            cx.spawn(async move |this, cx| {
                let mut anterior = Instant::now();
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                    let ahora = Instant::now();
                    let dt = ahora
                        .duration_since(anterior)
                        .as_secs_f32()
                        .clamp(0.0, 0.1);
                    anterior = ahora;
                    let seguir = this
                        .update(cx, |this, cx| {
                            if this.generacion_fundido_rejilla_albumes != generacion {
                                return false;
                            }
                            if cx.reduce_motion() {
                                this.fundido_rejilla_albumes.saltar_al_final();
                            } else {
                                this.fundido_rejilla_albumes.avanzar(dt);
                            }
                            cx.notify();
                            this.fundido_rejilla_albumes.activa()
                        })
                        .unwrap_or(false);
                    if !seguir {
                        break;
                    }
                }
            })
            .detach();
        }
        (
            self.fundido_rejilla_albumes.columnas_pintadas(),
            self.fundido_rejilla_albumes.opacidad,
            self.fundido_rejilla_albumes.interactiva(),
        )
    }

    /// Cancela el pestañeo al salir de la rejilla de álbumes para que al
    /// volver no se reproduzca un fundido por un resize ocurrido fuera.
    pub(super) fn olvidar_fundido_rejilla_albumes(&mut self) {
        if self.fundido_rejilla_albumes.activa() {
            self.generacion_fundido_rejilla_albumes = self
                .generacion_fundido_rejilla_albumes
                .wrapping_add(1);
        }
        self.fundido_rejilla_albumes = FundidoRejillaAlbumes::nueva();
        self.albumes_sin_fundido_portada.clear();
    }

    pub(super) fn alternar_buscador(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.buscador_abierto {
            // `Ctrl+F` con la búsqueda abierta la reinicia sin animación ni
            // cierre: limpia el texto y vuelve al alcance de la vista actual.
            self.input_busqueda.update(cx, |estado, cx| {
                estado.set_value("", window, cx);
            });
            self.consulta_busqueda.clear();
            self.cache_resultados.borrow_mut().take();
            self.resultados_expandidos = [false; 4];
            self.alcance_busqueda = self.alcance_de_vista_actual();
            self.selector_busqueda_abierto = false;
            self.indice_selector_busqueda = 0;
            self.generacion_selector_busqueda =
                self.generacion_selector_busqueda.wrapping_add(1);
            if self.seleccion_lista.as_ref().is_some_and(|seleccion| {
                seleccion.ambito == crate::ui::seleccion::Ambito::Resultados
            }) {
                self.seleccion_lista = None;
            }
            self.cursor_lista = None;
            self.reiniciar_scroll_resultados();
            crate::comps::campo::enfocar_al_final(
                &self.input_busqueda,
                "",
                window,
                cx,
            );
            cx.notify();
            return;
        }
        crate::comps::controles::ocultar_tooltips(window, cx);
        // Abrir el buscador recoge de inmediato el cuadro de orden si estaba
        // abierto: las dos capas no pueden quedar montadas a la vez.
        self.cerrar_ordenar_sin_foco(cx);
        self.clic_en_orden = false;
        self.buscador_abierto = true;
        self.buscador_cerrando = false;
        self.generacion_buscador = self.generacion_buscador.wrapping_add(1);
        self.boton_buscar_retirado = cx.reduce_motion();
        if !self.boton_buscar_retirado {
            let generacion = self.generacion_buscador;
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(
                        crate::ui::barra_titulo::MS_OCULTAR_BOTON_BUSCAR,
                    ))
                    .await;
                this.update(cx, |this, cx| {
                    if this.buscador_abierto
                        && !this.buscador_cerrando
                        && this.generacion_buscador == generacion
                    {
                        this.boton_buscar_retirado = true;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        self.selector_busqueda_abierto = false;
        self.indice_selector_busqueda = 0;
        self.generacion_selector_busqueda =
            self.generacion_selector_busqueda.wrapping_add(1);
        self.alcance_busqueda = self.alcance_de_vista_actual();
        self.resultados_expandidos = [false; 4];
        if self.seleccion_lista.as_ref().is_some_and(|seleccion| {
            seleccion.ambito == crate::ui::seleccion::Ambito::Resultados
        }) {
            self.seleccion_lista = None;
        }
        self.cursor_lista = None;
        self.reiniciar_scroll_resultados();
        crate::comps::campo::enfocar_al_final(
            &self.input_busqueda,
            &self.consulta_busqueda,
            window,
            cx,
        );
        cx.notify();
    }

    pub(super) fn cerrar_buscador_sin_foco(&mut self, cx: &mut Context<Self>) {
        if self.buscador_abierto {
            self.iniciar_cierre_buscador(cx);
        }
    }

    pub(super) fn iniciar_cierre_buscador(&mut self, cx: &mut Context<Self>) {
        if !self.buscador_abierto {
            return;
        }
        self.buscador_abierto = false;
        self.buscador_cerrando = true;
        self.boton_buscar_retirado = false;
        self.selector_busqueda_abierto = false;
        self.indice_selector_busqueda = 0;
        self.generacion_selector_busqueda =
            self.generacion_selector_busqueda.wrapping_add(1);
        self.generacion_buscador = self.generacion_buscador.wrapping_add(1);
        if self.seleccion_lista.as_ref().is_some_and(|seleccion| {
            seleccion.ambito == crate::ui::seleccion::Ambito::Resultados
        }) {
            self.seleccion_lista = None;
        }
        self.reiniciar_cursor_resultados();
        let generacion = self.generacion_buscador;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(
                    crate::ui::busqueda::MS_MORPH_BUSQUEDA + 40,
                ))
                .await;
            this.update(cx, |this, cx| {
                if this.generacion_buscador == generacion && this.buscador_cerrando {
                    this.buscador_cerrando = false;
                    this.alcance_busqueda = None;
                    this.cache_resultados.borrow_mut().take();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn cerrar_buscador(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.buscador_abierto {
            self.iniciar_cierre_buscador(cx);
        }
        window.focus(&self.foco_boton_buscar, cx);
        cx.notify();
    }

    pub(super) fn alternar_barra_lateral(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.barra_lateral_contraida = !self.barra_lateral_contraida;
        self.ajustes.barra_lateral_contraida = self.barra_lateral_contraida;
        self.persistir_ajustes(cx);
        let opacidad_inicio = if self.barra_lateral_contraida {
            self.opacidad_textos_lateral
        } else {
            self.opacidad_textos_lateral = 0.0;
            0.0
        };
        self.generacion_lateral = self.generacion_lateral.wrapping_add(1);
        let desde = self.ancho_lateral;
        let hasta = if self.barra_lateral_contraida {
            crate::tema::ANCHO_LATERAL_CONTRAIDO
        } else {
            crate::tema::ANCHO_LATERAL
        };
        let generacion = self.generacion_lateral;
        if cx.reduce_motion() {
            self.ancho_lateral = hasta;
            self.opacidad_textos_lateral = if self.barra_lateral_contraida { 0.0 } else { 1.0 };
            cx.notify();
            return;
        }
        self.animar_lateral(
            desde,
            hasta,
            opacidad_inicio,
            generacion,
            Instant::now(),
            window,
            cx,
        );
        cx.notify();
    }

    #[allow(clippy::too_many_arguments)]
    fn animar_lateral(
        &mut self,
        desde: f32,
        hasta: f32,
        opacidad_inicio: f32,
        generacion: u64,
        inicio: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let duracion = crate::tema::MS_LATERAL as f32 / 1000.0;
        cx.on_next_frame(window, move |this, window, cx| {
            if this.generacion_lateral != generacion {
                return;
            }
            if cx.reduce_motion() {
                this.ancho_lateral = hasta;
                this.opacidad_textos_lateral = if this.barra_lateral_contraida { 0.0 } else { 1.0 };
                cx.notify();
                return;
            }
            let avance = (inicio.elapsed().as_secs_f32() / duracion).clamp(0.0, 1.0);
            let suave = avance * avance * (3.0 - 2.0 * avance);
            let ancho = (desde + (hasta - desde) * suave).round();
            this.ancho_lateral = ancho;
            if this.barra_lateral_contraida {
                let rango = (crate::tema::ANCHO_LATERAL
                    - crate::ui::sidebar::ANCHO_MIN_TEXTO)
                    .max(0.001);
                let factor = ((ancho - crate::ui::sidebar::ANCHO_MIN_TEXTO) / rango)
                    .clamp(0.0, 1.0);
                this.opacidad_textos_lateral = opacidad_inicio * factor;
            }
            cx.notify();
            if avance < 1.0 {
                this.animar_lateral(
                    desde,
                    hasta,
                    opacidad_inicio,
                    generacion,
                    inicio,
                    window,
                    cx,
                );
            } else if !this.barra_lateral_contraida {
                this.fundir_textos_lateral(generacion, Instant::now(), window, cx);
            }
        });
    }

    fn fundir_textos_lateral(
        &mut self,
        generacion: u64,
        inicio: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let duracion = crate::tema::MS_TEXTO_LATERAL as f32 / 1000.0;
        cx.on_next_frame(window, move |this, window, cx| {
            if this.generacion_lateral != generacion {
                return;
            }
            if cx.reduce_motion() {
                this.opacidad_textos_lateral = 1.0;
                cx.notify();
                return;
            }
            let avance = (inicio.elapsed().as_secs_f32() / duracion).clamp(0.0, 1.0);
            this.opacidad_textos_lateral = avance;
            cx.notify();
            if avance < 1.0 {
                this.fundir_textos_lateral(generacion, inicio, window, cx);
            }
        });
    }

    pub(super) fn reproducir_canciones(&mut self, cx: &mut Context<Self>) {
        self.salir_cola_temporal();
        let pistas = self.canciones_visibles();
        if pistas.is_empty() {
            return;
        }
        self.origen_cola = OrigenCola::Canciones;
        self.cola = Cola::nueva((*pistas).clone());
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reproducir_canciones_aleatorio(&mut self, cx: &mut Context<Self>) {
        self.salir_cola_temporal();
        let pistas = self.canciones_visibles();
        if pistas.is_empty() {
            return;
        }
        self.origen_cola = OrigenCola::Canciones;
        self.cola = Cola::aleatoria((*pistas).clone());
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reproducir_cancion(
        &mut self,
        indice: usize,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        let pistas = self.canciones_visibles();
        if indice >= pistas.len() {
            return;
        }
        self.origen_cola = OrigenCola::Canciones;
        self.cola = Cola::nueva((*pistas).clone());
        self.cola.ir_a(indice);
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reproducir_favoritos(&mut self, cx: &mut Context<Self>) {
        self.salir_cola_temporal();
        let pistas = self.favoritos_visibles();
        if pistas.is_empty() {
            return;
        }
        self.origen_cola = OrigenCola::Favoritos;
        self.cola = Cola::nueva((*pistas).clone());
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reproducir_favoritos_aleatorio(&mut self, cx: &mut Context<Self>) {
        self.salir_cola_temporal();
        let pistas = self.favoritos_visibles();
        if pistas.is_empty() {
            return;
        }
        self.origen_cola = OrigenCola::Favoritos;
        self.cola = Cola::aleatoria((*pistas).clone());
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reproducir_favorito(&mut self, indice: usize, cx: &mut Context<Self>) {
        self.salir_cola_temporal();
        let pistas = self.favoritos_visibles();
        if indice >= pistas.len() {
            return;
        }
        self.origen_cola = OrigenCola::Favoritos;
        self.cola = Cola::nueva((*pistas).clone());
        self.cola.ir_a(indice);
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reproducir_pista(
        &mut self,
        album_indice: usize,
        pista_indice: usize,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        let Some(album) = self.coleccion.albums.get(album_indice).cloned() else {
            return;
        };
        let Some(primera) = album.pistas.first().map(|p| p.ruta.clone()) else {
            return;
        };
        self.origen_cola = OrigenCola::Album(primera);
        self.cola = Cola::nueva(album.pistas);
        self.cola.ir_a(pista_indice);
        self.reproducir_cola_actual(cx);
    }

    /// Reproduce el álbum desde su primera pista o alterna pausa/reanudar si
    /// su cola es la actual.
    pub(super) fn alternar_reproduccion_album(
        &mut self,
        album_indice: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(primera) = self
            .coleccion
            .albums
            .get(album_indice)
            .and_then(|album| album.pistas.first())
            .map(|pista| pista.ruta.clone())
        else {
            return;
        };
        let origen = OrigenCola::Album(primera);
        if self.es_misma_cola(&origen) {
            self.alternar_reproduccion(cx);
        } else {
            self.reproducir_pista(album_indice, 0, cx);
        }
    }

    pub(super) fn reproducir_album_aleatorio(
        &mut self,
        album_indice: usize,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        let Some(album) = self.coleccion.albums.get(album_indice).cloned() else {
            return;
        };
        let Some(primera) = album.pistas.first().map(|p| p.ruta.clone()) else {
            return;
        };
        self.origen_cola = OrigenCola::Album(primera);
        self.cola = Cola::aleatoria(album.pistas);
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reproducir_artista(
        &mut self,
        artista: &str,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        let pistas = self.canciones_de_artista(artista);
        if pistas.is_empty() {
            return;
        }
        self.origen_cola = OrigenCola::Artista(artista.to_string());
        self.cola = Cola::nueva(pistas);
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reproducir_artista_aleatorio(
        &mut self,
        artista: &str,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        let pistas = self.canciones_de_artista(artista);
        if pistas.is_empty() {
            return;
        }
        self.origen_cola = OrigenCola::Artista(artista.to_string());
        self.cola = Cola::aleatoria(pistas);
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reproducir_cancion_artista(
        &mut self,
        artista: &str,
        indice: usize,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        let pistas = self.canciones_de_artista(artista);
        if indice >= pistas.len() {
            return;
        }
        self.origen_cola = OrigenCola::Artista(artista.to_string());
        self.cola = Cola::nueva(pistas);
        self.cola.ir_a(indice);
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn sonando_desde(&self, origen: OrigenCola) -> bool {
        self.reproduciendo && self.origen_cola == origen
    }

    pub(super) fn fijar_hover_fila(
        &mut self,
        zona: ZonaLista,
        indice: usize,
        dentro: bool,
        cx: &mut Context<Self>,
    ) {
        let nuevo = if dentro {
            Some((zona, indice))
        } else if self.fila_hover == Some((zona, indice)) {
            None
        } else {
            self.fila_hover
        };
        if self.fila_hover != nuevo {
            self.fila_hover = nuevo;
            cx.notify();
        }
    }

    /// `true` si la cola actual sigue viniendo de `origen`, aunque esté en
    /// pausa: el botón de la vista debe reanudar esa cola, no recrearla desde
    /// la primera pista.
    pub(super) fn es_misma_cola(&self, origen: &OrigenCola) -> bool {
        self.cola.actual().is_some() && self.origen_cola == *origen
    }

    pub(super) fn etiqueta_reproducir(
        &self,
        sonando: bool,
        etiqueta_normal: &'static str,
    ) -> (&'static str, &'static str, &'static str) {
        let pausa = texto(Clave::ComunPausa);
        let reservada = if etiqueta_normal.chars().count() >= pausa.chars().count() {
            etiqueta_normal
        } else {
            pausa
        };
        if sonando {
            (pausa, RUTA_ICONO_PAUSA, reservada)
        } else {
            (etiqueta_normal, RUTA_ICONO_PLAY, reservada)
        }
    }

    // -----------------------------------------------------------------
    // Teclado: áreas y atajos globales
    // -----------------------------------------------------------------

    /// Acción de `Tab`: reutiliza el manejador de teclado con el evento
    /// sintético para respetar modales, menús, orden y buscador.
    pub(super) fn accion_area_siguiente(
        &mut self,
        _: &crate::comps::foco::AreaSiguiente,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let evento = crate::comps::foco::evento_tab(false);
        self.manejar_tecla(&evento, window, cx);
    }

    pub(super) fn accion_area_anterior(
        &mut self,
        _: &crate::comps::foco::AreaAnterior,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let evento = crate::comps::foco::evento_tab(true);
        self.manejar_tecla(&evento, window, cx);
    }

    /// Sección que contiene el foco actual, si alguna.
    fn seccion_de_foco(&self, window: &Window, cx: &App) -> Option<SeccionFoco> {
        if self.foco_area_sidebar.contains_focused(window, cx) {
            Some(SeccionFoco::Sidebar)
        } else if self.foco_area_contenido.contains_focused(window, cx) {
            Some(SeccionFoco::Contenido)
        } else if self.foco_area_barra.contains_focused(window, cx) {
            Some(SeccionFoco::BarraTitulo)
        } else if self.foco_area_reproductor.contains_focused(window, cx) {
            Some(SeccionFoco::Reproductor)
        } else {
            None
        }
    }

    /// Controles enfocables visibles de una sección, en orden de recorrido.
    fn handles_seccion(&self, seccion: SeccionFoco, cx: &App) -> Vec<FocusHandle> {
        match seccion {
            SeccionFoco::Sidebar => {
                let mut handles = Vec::with_capacity(9);
                handles.push(self.foco_sidebar_alternar.clone());
                for (posicion, categoria) in CATEGORIAS_SIDEBAR.iter().enumerate() {
                    if self.categoria_visible(*categoria) {
                        handles.push(self.focos_categoria[posicion].clone());
                    }
                }
                if self.actualizacion.fase.lista()
                    && crate::utils::actualizacion::soportada()
                    && !self.ajustes.actualizaciones_detenidas
                {
                    handles.push(self.foco_sidebar_actualizar.clone());
                }
                handles.push(self.foco_sidebar_atajos.clone());
                handles.push(self.foco_sidebar_ajustes.clone());
                handles
            }
            SeccionFoco::Contenido => vec![self.foco_area_contenido.clone()],
            SeccionFoco::BarraTitulo => {
                let mut handles = Vec::new();
                if !matches!(self.vista, Vista::Principal) || self.salida_atras {
                    handles.push(self.foco_boton_atras.clone());
                }
                if self.buscador_abierto && !self.buscador_cerrando {
                    handles.push(self.foco_chip_busqueda.clone());
                    handles.push(self.input_busqueda.read(cx).focus_handle(cx));
                    if !self.consulta_busqueda.is_empty() {
                        handles.push(self.foco_limpiar_busqueda.clone());
                    }
                    handles.push(self.foco_cerrar_busqueda.clone());
                } else {
                    handles.push(self.foco_boton_buscar.clone());
                }
                if self.permite_ordenar() {
                    handles.push(self.foco_boton_ordenar.clone());
                }
                if self.permite_filtrar_carpetas() && self.ajustes.carpetas().len() > 1 {
                    handles.push(self.foco_boton_carpetas.clone());
                }
                if !cfg!(target_os = "linux") {
                    //NoRevisadoLinux: en Linux los controles de ventana son del
                    //gestor y no existen en la barra.
                    handles.push(self.foco_minimizar_barra.clone());
                    handles.push(self.foco_maximizar_barra.clone());
                    handles.push(self.foco_cerrar_barra.clone());
                }
                handles
            }
            SeccionFoco::Reproductor => {
                let actual = self.cola.actual();
                let hay_pista = actual.is_some();
                let hay_contenido = !self.canciones.is_empty() || !self.cola.pistas().is_empty();
                let mut handles = Vec::new();
                if hay_pista {
                    handles.push(self.foco_cerrar_cola.clone());
                    handles.push(self.foco_boton_info_barra.clone());
                    handles.push(self.foco_seek_barra.clone());
                    handles.push(self.foco_repetir_barra.clone());
                    handles.push(self.foco_abrir_inmersiva.clone());
                    handles.push(self.foco_pista_barra.clone());
                }
                if hay_contenido {
                    handles.push(self.foco_anterior_barra.clone());
                    handles.push(self.foco_play_barra.clone());
                    handles.push(self.foco_siguiente_barra.clone());
                    // Los transportes deshabilitados no son paradas visibles.
                    if !self.puede_anterior() {
                        handles.retain(|foco| foco != &self.foco_anterior_barra);
                    }
                    if !self.puede_siguiente() {
                        handles.retain(|foco| foco != &self.foco_siguiente_barra);
                    }
                }
                if hay_pista && self.ajustes.movimiento_sonidos {
                    handles.push(self.foco_monitor_barra.clone());
                }
                if hay_contenido {
                    handles.push(self.foco_cola_barra.clone());
                }
                if hay_pista
                    && actual
                        .as_ref()
                        .is_some_and(|pista| self.pista_por_ruta_ref(&pista.ruta).is_some())
                {
                    handles.push(self.foco_menu_pista_barra.clone());
                }
                if hay_contenido {
                    handles.push(self.foco_bocina_barra.clone());
                    if self.volumen_popup_abierto {
                        handles.push(self.foco_porcentaje_volumen.clone());
                        handles.push(self.foco_volumen_carril_barra.clone());
                    }
                    handles.push(self.foco_mini_barra.clone());
                }
                handles
            }
        }
    }

    /// Número de botones de acción de la cabecera del contenido visibles ahora.
    ///
    /// El orden de los handles (`focos_accion_contenido[0..n]`) coincide con
    /// el orden en que las vistas montan los botones.
    fn cantidad_acciones_contenido(&self) -> usize {
        match &self.vista {
            Vista::Album(indice) => {
                let Some(album) = self.coleccion.albums.get(*indice) else {
                    return 0;
                };
                acciones_album_detalle(album.pistas.len(), album.caratula.is_some())
            }
            Vista::Artista(artista) => {
                if self.canciones_de_artista(artista).is_empty() {
                    0
                } else {
                    2
                }
            }
            Vista::Lista(id) => {
                let Some(lista) = self.listas.obtener(*id) else {
                    return 0;
                };
                if !lista
                    .pistas
                    .iter()
                    .any(|ruta| self.pista_por_ruta_ref(ruta).is_some())
                {
                    1
                } else {
                    3
                }
            }
            Vista::Principal => match self.categoria {
                CategoriaColeccion::Inicio => self.cantidad_acciones_inicio(),
                CategoriaColeccion::Canciones => {
                    if self.canciones_visibles().is_empty() {
                        0
                    } else {
                        2
                    }
                }
                CategoriaColeccion::Favoritos => {
                    if self.favoritos_visibles().is_empty() {
                        if self.favoritos.esta_vacio() { 1 } else { 0 }
                    } else {
                        4
                    }
                }
                CategoriaColeccion::Listas => 2,
                _ => 0,
            },
        }
    }

    /// Prepara la entrada en una vista con acciones: deja pendiente enfocar
    /// el primer botón de la cabecera antes que la lista de pistas.
    fn preparar_entrada_acciones(&mut self) -> bool {
        self.ultima_accion_contenido = 0;
        self.foco_accion_contenido_pendiente = None;
        if self.modo_teclado && self.cantidad_acciones_contenido() > 0 {
            self.foco_accion_contenido_pendiente = Some(0);
            self.cursor_lista = None;
            true
        } else {
            false
        }
    }

    /// Desplaza el scroll de la vista principal para dejar visible la acción
    /// enfocada (las cabeceras de Inicio, Canciones, Favoritos y Listas viven
    /// dentro del contenido desplazable).
    fn seguir_foco_accion_contenido(&self, window: &mut Window) {
        if !matches!(self.vista, Vista::Principal) {
            return;
        }
        let handle = match self.categoria {
            CategoriaColeccion::Inicio => self.handle_inicio.clone(),
            CategoriaColeccion::Canciones => {
                self.handle_canciones.0.borrow().base_handle.clone()
            }
            CategoriaColeccion::Favoritos => {
                self.handle_favoritos.0.borrow().base_handle.clone()
            }
            CategoriaColeccion::Listas => self.handle_listas.0.borrow().base_handle.clone(),
            _ => return,
        };
        crate::comps::foco::seguir_foco_modal(window, handle);
    }

    /// Enfoca directamente un botón de acción del contenido.
    fn enfocar_accion_contenido(
        &mut self,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if indice >= self.cantidad_acciones_contenido() {
            return false;
        }
        let foco = self.focos_accion_contenido[indice].clone();
        window.focus(&foco, cx);
        self.seguir_foco_accion_contenido(window);
        self.ultima_accion_contenido = indice;
        self.cursor_lista = None;
        self.foco_accion_contenido_pendiente = None;
        cx.notify();
        true
    }

    /// Aplica el foco inicial de acciones pendiente y corrige un foco de
    /// acción que haya quedado fuera de la vista actual.
    fn aplicar_foco_acciones_contenido(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(indice) = self.foco_accion_contenido_pendiente.take() {
            if self.modo_teclado && indice < self.cantidad_acciones_contenido() {
                let foco = self.focos_accion_contenido[indice].clone();
                self.ultima_accion_contenido = indice;
                window.focus(&foco, cx);
                self.seguir_foco_accion_contenido(window);
            }
        }
        if !self.modo_teclado {
            return;
        }
        let cantidad = self.cantidad_acciones_contenido();
        if let Some(indice) = self
            .focos_accion_contenido
            .iter()
            .position(|foco| foco.is_focused(window))
        {
            if indice >= cantidad {
                if cantidad > 0 {
                    let foco = self.focos_accion_contenido[0].clone();
                    self.ultima_accion_contenido = 0;
                    self.cursor_lista = None;
                    window.focus(&foco, cx);
                    self.seguir_foco_accion_contenido(window);
                } else {
                    let foco = self.foco_area_contenido.clone();
                    window.focus(&foco, cx);
                }
            }
        }
    }

    /// Flechas desde los botones de acción del contenido o de vuelta desde la
    /// primera fila de la lista. Devuelve `true` si consumió la tecla.
    fn mover_foco_contenido(
        &mut self,
        clave: &str,
        extremo_total: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.buscador_abierto {
            return false;
        }
        let cantidad = self.cantidad_acciones_contenido();
        if cantidad == 0 {
            return false;
        }
        let Some(actual) = self
            .focos_accion_contenido
            .iter()
            .take(cantidad)
            .position(|foco| foco.is_focused(window))
        else {
            if matches!(clave, "up" | "pageup") {
                let Some((zona, total, columnas)) = self.contexto_cursor(window) else {
                    return false;
                };
                let es_primera_zona = match &self.vista {
                    Vista::Artista(artista) => {
                        zona != ZonaLista::ArtistaCanciones
                            || self.albumes_de_artista(artista).is_empty()
                    }
                    _ => true,
                };
                if total > 0
                    && es_primera_zona
                    && self.cursor_lista.as_ref().is_some_and(|cursor| {
                        cursor.zona == zona && cursor.indice < columnas.max(1)
                    })
                {
                    if self.vista == Vista::Principal
                        && self.categoria == CategoriaColeccion::Inicio
                    {
                        if let Some(accion) = self.accion_de_zona_inicio(zona) {
                            return self.enfocar_accion_contenido(accion, window, cx);
                        }
                    }
                    let destino = self.ultima_accion_contenido.min(cantidad - 1);
                    return self.enfocar_accion_contenido(destino, window, cx);
                }
            }
            return false;
        };

        if self.vista == Vista::Principal && self.categoria == CategoriaColeccion::Inicio {
            return self.mover_foco_inicio(actual, clave, extremo_total, window, cx);
        }

        // La barra de acciones es horizontal: izquierda/derecha la recorren,
        // abajo entra en la lista y arriba no sale de ella.
        if let Some(nuevo) = mover_indice_accion(actual, cantidad, clave) {
            if nuevo != actual {
                let _ = self.enfocar_accion_contenido(nuevo, window, cx);
            } else {
                self.ultima_accion_contenido = actual;
            }
            return true;
        }
        if !matches!(clave, "down" | "pagedown") {
            return false;
        }
        let Some((zona, total, columnas)) = self.contexto_cursor(window) else {
            return true;
        };
        if total == 0 {
            return true;
        }
        self.ultima_accion_contenido = actual;
        let foco = self.foco_area_contenido.clone();
        window.focus(&foco, cx);
        self.cursor_lista = Some(CursorLista { zona, indice: 0 });
        self.desplazar_cursor(zona, 0, columnas);
        self.foco_accion_contenido_pendiente = None;
        cx.notify();
        true
    }

    /// Flechas sobre una acción de Inicio respetando su posición visual: en
    /// horizontal solo entre botones de la misma fila; arriba/abajo cruzan a la
    /// parada anterior/siguiente del recorrido.
    fn mover_foco_inicio(
        &mut self,
        actual: usize,
        clave: &str,
        _extremo_total: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(accion) = self.acciones_inicio().get(actual).copied() else {
            return false;
        };
        match clave {
            "left" | "right" => {
                let ancho_contenido = (crate::comps::tokens::a_diseno(f32::from(
                    window.viewport_size().width,
                )) - self.ancho_lateral)
                    .max(1.0);
                let ancho_util =
                    (ancho_contenido - 2.0 * crate::ui::categorias::vistas::MARGEN_GRILLA).max(1.0);
                let dos_columnas = dos_columnas_inicio(ancho_util);
                if let Some(vecina) = self.accion_vecina_inicio(accion, clave, dos_columnas)
                    && let Some(indice) = self.indice_accion_inicio(vecina)
                {
                    let _ = self.enfocar_accion_contenido(indice, window, cx);
                } else {
                    self.ultima_accion_contenido = actual;
                }
                true
            }
            "up" | "pageup" => {
                if let Some(parada) =
                    self.parada_anterior_inicio(ParadaInicio::Accion(accion))
                {
                    self.ir_a_parada_inicio(parada, false, window, cx);
                } else {
                    self.ultima_accion_contenido = actual;
                }
                true
            }
            "down" | "pagedown" => {
                let mut parada =
                    self.parada_siguiente_inicio(ParadaInicio::Accion(accion));
                if accion == AccionInicio::VerTodo
                    && parada == Some(ParadaInicio::Accion(AccionInicio::PlayCanciones))
                {
                    parada = parada
                        .and_then(|actual| self.parada_siguiente_inicio(actual));
                }
                if let Some(parada) = parada {
                    self.ir_a_parada_inicio(parada, true, window, cx);
                } else {
                    self.ultima_accion_contenido = actual;
                }
                true
            }
            "home" | "end" => {
                let cantidad = self.acciones_inicio().len();
                let indice = if clave == "home" {
                    0
                } else {
                    cantidad.saturating_sub(1)
                };
                let _ = self.enfocar_accion_contenido(indice, window, cx);
                true
            }
            _ => false,
        }
    }

    /// Foco o cursor a una parada del recorrido visual de Inicio.
    fn ir_a_parada_inicio(
        &mut self,
        parada: ParadaInicio,
        adelante: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match parada {
            ParadaInicio::Accion(accion) => {
                if let Some(indice) = self.indice_accion_inicio(accion) {
                    let _ = self.enfocar_accion_contenido(indice, window, cx);
                }
            }
            ParadaInicio::Zona(zona) => {
                let Some((total, _)) = self.datos_zona_inicio(zona) else {
                    return;
                };
                if total == 0 {
                    return;
                }
                let indice = if adelante { 0 } else { total - 1 };
                self.entrar_zona_inicio(zona, indice, window, cx);
            }
        }
    }

    /// Pasa el foco del contenido al cursor de una zona de Inicio.
    fn entrar_zona_inicio(
        &mut self,
        zona: ZonaLista,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((total, columnas)) = self.datos_zona_inicio(zona) else {
            return;
        };
        if total == 0 {
            return;
        }
        let indice = indice.min(total - 1);
        let foco = self.foco_area_contenido.clone();
        window.focus(&foco, cx);
        self.cursor_lista = Some(CursorLista { zona, indice });
        self.foco_accion_contenido_pendiente = None;
        self.album_foco_accion = None;
        self.desplazar_cursor(zona, indice, columnas);
        cx.notify();
    }

    /// `Tab`/`Shift+Tab`: entra por el primer control de la sección siguiente
    /// o anterior; en contenido deja el cursor en su primera fila.
    fn alternar_area(&mut self, atras: bool, window: &mut Window, cx: &mut Context<Self>) {
        let actual = self
            .seccion_de_foco(window, cx)
            .and_then(|seccion| SeccionFoco::TODAS.iter().position(|s| *s == seccion));
        let indice = alternar_indice_seccion(actual, atras);
        self.ir_a_seccion(SeccionFoco::TODAS[indice], window, cx);
    }

    /// Lleva el foco al primer control de la vista de contenido actual.
    pub(super) fn enfocar_primer_elemento_contenido(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ir_a_seccion(SeccionFoco::Contenido, window, cx);
    }

    fn ir_a_seccion(
        &mut self,
        seccion: SeccionFoco,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if seccion != SeccionFoco::Contenido {
            self.foco_accion_contenido_pendiente = None;
        }
        if seccion == SeccionFoco::Contenido {
            if self.cantidad_acciones_contenido() > 0 {
                let foco = self.focos_accion_contenido[0].clone();
                self.ultima_accion_contenido = 0;
                self.cursor_lista = None;
                self.foco_accion_contenido_pendiente = None;
                window.focus(&foco, cx);
                self.seguir_foco_accion_contenido(window);
                cx.notify();
                return;
            }
            let foco = self.foco_area_contenido.clone();
            window.focus(&foco, cx);
            if let Some((zona, total, columnas)) = self.contexto_cursor(window) {
                if total > 0 {
                    self.cursor_lista = Some(CursorLista { zona, indice: 0 });
                    self.desplazar_cursor(zona, 0, columnas);
                }
            }
            cx.notify();
            return;
        }
        let handles = self.handles_seccion(seccion, cx);
        if let Some(primero) = handles.first() {
            window.focus(primero, cx);
            cx.notify();
        }
    }

    /// Flechas dentro de la sección activa: recorren sus controles en ciclo.
    fn mover_foco_seccion(
        &mut self,
        atras: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(seccion) = self.seccion_de_foco(window, cx) else {
            return false;
        };
        if seccion == SeccionFoco::Contenido {
            return false;
        }
        let handles = self.handles_seccion(seccion, cx);
        if handles.is_empty() {
            return false;
        }
        let actual = handles.iter().position(|foco| foco.is_focused(window));
        let nuevo = mover_indice_seccion(actual, handles.len(), atras);
        window.focus(&handles[nuevo], cx);
        cx.notify();
        true
    }

    /// `↑`/`↓` en el porcentaje de volumen editable (barra o inmersiva) en modo
    /// teclado: confirma el valor y pasa al control anterior/siguiente.
    fn mover_foco_desde_volumen_edicion(
        &mut self,
        atras: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(en_pantalla) = self.volumen_editando.as_ref().map(|ed| ed.en_pantalla) else {
            return false;
        };
        self.confirmar_edicion_volumen(cx);
        let (focos, indice) = if en_pantalla {
            let focos = self.focos_pantalla();
            let indice = focos
                .iter()
                .position(|foco| foco == &self.foco_porcentaje_pantalla);
            (focos, indice)
        } else {
            let focos = self.handles_seccion(SeccionFoco::Reproductor, cx);
            let indice = focos
                .iter()
                .position(|foco| foco == &self.foco_porcentaje_volumen);
            (focos, indice)
        };
        let Some(actual) = indice else {
            return false;
        };
        if focos.is_empty() {
            return false;
        }
        let total = focos.len();
        let nuevo = if atras {
            (actual + total - 1) % total
        } else {
            (actual + 1) % total
        };
        window.focus(&focos[nuevo], cx);
        cx.notify();
        true
    }

    /// `true` si el foco está en un campo de texto editable (buscador,
    /// porcentaje de volumen, editores, formulario, fusión o búsqueda de
    /// letras): ahí `Tab` pasa al siguiente control sin encender el modo.
    fn en_campo_texto(&self, window: &Window, cx: &App) -> bool {
        let enfocado = |input: &Entity<InputState>| {
            input.read(cx).focus_handle(cx).is_focused(window)
        };
        enfocado(&self.input_busqueda)
            || self
                .volumen_editando
                .as_ref()
                .is_some_and(|edicion| enfocado(&edicion.input))
            || self
                .formulario_lista
                .as_ref()
                .is_some_and(|form| enfocado(&form.input))
            || self.fusion.as_ref().is_some_and(|fusion| enfocado(&fusion.input))
            || self
                .modal_elegir_letra
                .as_ref()
                .is_some_and(|modal| enfocado(&modal.input))
            || self.editor_metadatos.as_ref().is_some_and(|editor| match editor {
                crate::ui::edicion::Editor::Pista(pista) => {
                    pista.campos.iter().any(|campo| enfocado(campo))
                }
                crate::ui::edicion::Editor::Album(album) => {
                    album.campos.iter().any(|campo| enfocado(campo))
                }
            })
    }

    /// Cualquier clic o rueda del ratón apaga el modo teclado sin aviso.
    pub(super) fn apagar_modo_teclado_por_raton(&mut self, cx: &mut Context<Self>) {
        crate::comps::foco::marcar_raton();
        self.foco_accion_contenido_pendiente = None;
        if self.modo_teclado {
            self.modo_teclado = false;
            self.album_foco_accion = None;
            self.cursor_lista = None;
            cx.notify();
        }
    }

    pub(super) fn manejar_tecla(
        &mut self,
        evento: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let clave = evento.keystroke.key.as_str();
        let mods = evento.keystroke.modifiers;
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        crate::comps::controles::ocultar_tooltips(window, cx);

        // Botones de la tarjeta de álbum enfocados desde el cursor con
        // `Shift + Enter`: `↑`/`↓` recorren favorito y reproducir/pausa.
        if self.modo_teclado
            && self.estado_pantalla == EstadoPantalla::Cerrada
            && let Some((album, boton)) = self.album_foco_accion
        {
            if clave == "enter" && sin_mods {
                match boton {
                    BotonTarjetaAlbum::Favorito => {
                        self.album_foco_accion = None;
                        self.alternar_favorito_album(album, cx);
                    }
                    BotonTarjetaAlbum::Reproducir => {
                        self.alternar_reproduccion_album(album, cx);
                        cx.notify();
                    }
                }
                cx.stop_propagation();
                return;
            }
            if clave == "escape" {
                self.album_foco_accion = None;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            if sin_mods && matches!(clave, "up" | "down") {
                let nuevo = match (boton, clave) {
                    (BotonTarjetaAlbum::Favorito, "down") => {
                        Some(BotonTarjetaAlbum::Reproducir)
                    }
                    (BotonTarjetaAlbum::Reproducir, "up") => {
                        Some(BotonTarjetaAlbum::Favorito)
                    }
                    _ => None,
                };
                if let Some(boton) = nuevo {
                    self.album_foco_accion = Some((album, boton));
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
            }
            if matches!(
                clave,
                "tab" | "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
            ) {
                self.album_foco_accion = None;
                cx.notify();
            }
        }

        // Zoom de interfaz global: `Ctrl +` agranda y `Ctrl -` reduce.
        if mods.control && !mods.alt && !mods.platform {
            if matches!(clave, "+" | "=") {
                let escala = self.ajustes.escala_ui.siguiente();
                self.aplicar_escala_ui(escala, cx);
                cx.stop_propagation();
                return;
            }
            if matches!(clave, "-" | "_") {
                let escala = self.ajustes.escala_ui.anterior();
                self.aplicar_escala_ui(escala, cx);
                cx.stop_propagation();
                return;
            }
        }

        // Primer `Tab` puro en la app: enciende el modo teclado, muestra el
        // aviso y pinta el cursor. En campos de texto solo salta al siguiente
        // control; las combinaciones (`Ctrl+Tab`, `Alt+Tab`...) no cuentan.
        if debe_activar_modo_teclado(clave, mods, self.modo_teclado, self.en_campo_texto(window, cx)) {
            self.activar_modo_teclado(cx);
        }

        if self.bienvenida_abierta {
            self.manejar_tecla_bienvenida(clave, mods, window, cx);
            cx.stop_propagation();
            return;
        }

        // Modal «Actualizado»: Esc lo cierra (y Enter/Espacio sobre la X);
        // consume el resto de teclas mientras está abierto.
        if let Some(modal) = self.actualizacion.modal_actualizado.as_ref() {
            let sobre_cerrar = modal.foco_cerrar.is_focused(window);
            if sin_mods
                && (clave == "escape"
                    || (sobre_cerrar && matches!(clave, "enter" | "space")))
            {
                self.cerrar_modal_actualizado(cx);
            }
            cx.stop_propagation();
            return;
        }

        // El resto de teclas no encienden el modo teclado: `Tab` lo hace y
        // cualquier clic o rueda lo apaga.

        // `F1` abre o cierra Atajos solo en la app principal, sin otro modal
        // encima y fuera de la vista inmersiva.
        if clave == "f1" && sin_mods {
            if self.atajos_modal.is_some() {
                let foco_previo = self
                    .atajos_modal
                    .as_ref()
                    .and_then(|modal| modal.foco_previo.clone());
                self.cerrar_atajos(cx);
                let destino = foco_previo.as_ref().unwrap_or(&self.foco_raiz);
                window.focus(destino, cx);
            } else if self.estado_pantalla == EstadoPantalla::Cerrada
                && self.ajustes_modal.is_none()
                && self.info_pista_modal.is_none()
                && !(self.cola_modal.is_some()
                    && self.origen_panel_cola
                        == crate::ui::modales::OrigenColaPanel::Reproductor)
                && self.dialogo_eliminar.is_none()
                && self.formulario_lista.is_none()
                && self.editor_metadatos.is_none()
                && self.fusion.is_none()
                && self.modal_elegir_letra.is_none()
                && !self.bienvenida_abierta
                && self.menu_cancion.is_none()
                && self.menu_album.is_none()
                && self.menu_lista.is_none()
                && !self.orden_abierto
            {
                self.abrir_atajos(cx);
            }
            cx.stop_propagation();
            return;
        }

        // La confirmación es modal: Esc cancela, Tab alterna y Enter/Espacio
        // activan el botón enfocado (el foco inicial está en Cancelar).
        if let Some(dialogo) = self.dialogo_eliminar.as_ref() {
            let con_checkbox =
                matches!(&dialogo.accion, crate::ui::acciones::AccionConfirmacion::BorrarArchivos(_));
            let mut focos = vec![
                dialogo.foco_cancelar.clone(),
                dialogo.foco_confirmar.clone(),
                dialogo.foco_cerrar.clone(),
            ];
            if con_checkbox {
                focos.insert(1, dialogo.foco_checkbox.clone());
            }
            if clave == "escape" && sin_mods {
                self.cancelar_confirmacion(cx);
                window.focus(&self.foco_raiz, cx);
            } else if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
                let total = focos.len();
                let siguiente = match focos.iter().position(|foco| foco.is_focused(window)) {
                    Some(indice) if mods.shift => (indice + total - 1) % total,
                    Some(indice) => (indice + 1) % total,
                    None => 0,
                };
                window.focus(&focos[siguiente], cx);
            } else if matches!(clave, "up" | "down" | "left" | "right") && sin_mods {
                let atras = matches!(clave, "up" | "left");
                if let Some(foco) =
                    crate::comps::foco::foco_circular(&focos, window, atras)
                {
                    window.focus(&foco, cx);
                    cx.notify();
                }
            } else if (clave == "enter" || clave == "space") && sin_mods {
                if dialogo.foco_confirmar.is_focused(window) {
                    self.confirmar_confirmacion(cx);
                    window.focus(&self.foco_raiz, cx);
                } else if con_checkbox && dialogo.foco_checkbox.is_focused(window) {
                    self.alternar_borrado_permanente(cx);
                } else if dialogo.foco_cancelar.is_focused(window)
                    || dialogo.foco_cerrar.is_focused(window)
                {
                    self.cancelar_confirmacion(cx);
                    window.focus(&self.foco_raiz, cx);
                }
            }
            cx.stop_propagation();
            return;
        }

        if self.modal_elegir_letra.is_some() {
            if self.manejar_tecla_elegir_letra(clave, mods, window, cx) {
                cx.stop_propagation();
            }
            return;
        }

        if self.cola_modal.is_some()
            && self.origen_panel_cola == crate::ui::modales::OrigenColaPanel::Barra
            && clave == "escape"
            && sin_mods
        {
            self.cerrar_cola_modal(window, cx);
            cx.stop_propagation();
            return;
        }

        let cola_en_reproductor = self.cola_modal.is_some()
            && self.origen_panel_cola
                == crate::ui::modales::OrigenColaPanel::Reproductor;
        let cola_en_barra_enfocada = self.cola_modal.is_some()
            && self.origen_panel_cola == crate::ui::modales::OrigenColaPanel::Barra
            && (self.foco_bucle_modal.is_focused(window)
                || self.cola_modal.as_ref().is_some_and(|modal| {
                    modal.foco_panel.is_focused(window)
                        || modal.foco_cerrar.is_focused(window)
                }));

        // Modales: cada uno consume el teclado mientras está abierto.
        if self.atajos_modal.is_some()
            || self.info_pista_modal.is_some()
            || cola_en_reproductor
            || cola_en_barra_enfocada
        {
            let es_atajos = self.atajos_modal.is_some();
            let es_cola = !es_atajos
                && self.info_pista_modal.is_none()
                && self.cola_modal.is_some();
            let datos = if let Some(modal) = self.atajos_modal.as_ref() {
                Some((
                    modal.foco_panel.clone(),
                    modal.foco_cerrar.clone(),
                    modal.scroll.clone(),
                    modal.foco_previo.clone(),
                ))
            } else if let Some(modal) = self.info_pista_modal.as_ref() {
                Some((
                    modal.foco_panel.clone(),
                    modal.foco_cerrar.clone(),
                    modal.scroll.clone(),
                    modal.foco_previo.clone(),
                ))
            } else {
                self.cola_modal.as_ref().map(|modal| {
                    (
                        modal.foco_panel.clone(),
                        modal.foco_cerrar.clone(),
                        modal.scroll.clone(),
                        modal.foco_previo.clone(),
                    )
                })
            };
            let Some((foco_panel, foco_cerrar, scroll, foco_previo)) = datos else {
                cx.stop_propagation();
                return;
            };
            if clave == "escape" && sin_mods {
                if es_cola {
                    self.cerrar_cola_modal(window, cx);
                } else {
                    if es_atajos {
                        self.cerrar_atajos(cx);
                    } else {
                        self.cerrar_info_pista(cx);
                    }
                    let destino = foco_previo.as_ref().unwrap_or(&self.foco_raiz);
                    window.focus(destino, cx);
                }
            } else {
                let mut cerrar_por_tecla = false;
                if clave == "tab"
                    && !mods.control
                    && !mods.alt
                    && !mods.platform
                {
                    if es_cola {
                        let focos = [
                            foco_panel.clone(),
                            self.foco_bucle_modal.clone(),
                            foco_cerrar.clone(),
                        ];
                        let actual = focos.iter().position(|foco| foco.is_focused(window));
                        let delta = if mods.shift { -1isize } else { 1 };
                        let siguiente = match actual {
                            Some(indice) => {
                                (indice as isize + delta).rem_euclid(focos.len() as isize)
                                    as usize
                            }
                            None => 0,
                        };
                        window.focus(&focos[siguiente], cx);
                    } else {
                        let destino = if foco_panel.is_focused(window) {
                            foco_cerrar.clone()
                        } else {
                            foco_panel.clone()
                        };
                        window.focus(&destino, cx);
                    }
                } else if (clave == "enter" || clave == "space") && sin_mods {
                    if es_cola && self.foco_bucle_modal.is_focused(window) {
                        self.alternar_bucle(cx);
                    } else if foco_cerrar.is_focused(window) {
                        cerrar_por_tecla = true;
                    } else if es_cola
                        && clave == "enter"
                        && self.modo_teclado
                        && foco_panel.is_focused(window)
                        && self
                            .cursor_lista
                            .as_ref()
                            .is_some_and(|cursor| cursor.zona == ZonaLista::Cola)
                    {
                        self.activar_cursor_actual(window, cx);
                    }
                } else if matches!(clave, "up" | "down" | "left" | "right") && sin_mods {
                    if es_cola {
                        if matches!(clave, "up" | "down")
                            && self.modo_teclado
                            && foco_panel.is_focused(window)
                        {
                            self.mover_cursor_cola_modal(clave, cx);
                        } else {
                            let focos = vec![
                                foco_panel.clone(),
                                self.foco_bucle_modal.clone(),
                                foco_cerrar.clone(),
                            ];
                            let atras = matches!(clave, "up" | "left");
                            if let Some(foco) =
                                crate::comps::foco::foco_circular(&focos, window, atras)
                            {
                                window.focus(&foco, cx);
                                cx.notify();
                            }
                        }
                    } else if foco_panel.is_focused(window) {
                        // El único control tabulable es la X; desde el panel
                        // las flechas entran por ella.
                        window.focus(&foco_cerrar, cx);
                        cx.notify();
                    }
                } else if es_cola
                    && self.modo_teclado
                    && foco_panel.is_focused(window)
                    && matches!(clave, "pageup" | "pagedown" | "home" | "end")
                    && sin_mods
                {
                    self.mover_cursor_cola_modal(clave, cx);
                } else if !es_cola
                    && matches!(clave, "pageup" | "pagedown" | "home" | "end")
                    && sin_mods
                {
                    let offset = scroll.offset();
                    let maximo = f32::from(scroll.max_offset().y).max(0.0);
                    let actual = f32::from(offset.y);
                    let nuevo = match clave {
                        "pageup" => actual + 200.0,
                        "pagedown" => actual - 200.0,
                        "home" => 0.0,
                        "end" => -maximo,
                        _ => actual,
                    };
                    scroll.set_offset(gpui::point(
                        offset.x,
                        gpui::px(nuevo.clamp(-maximo, 0.0)),
                    ));
                    window.refresh();
                }
                if cerrar_por_tecla {
                    if es_cola {
                        self.cerrar_cola_modal(window, cx);
                    } else {
                        if es_atajos {
                            self.cerrar_atajos(cx);
                        } else {
                            self.cerrar_info_pista(cx);
                        }
                        let destino = foco_previo.as_ref().unwrap_or(&self.foco_raiz);
                        window.focus(destino, cx);
                    }
                }
            }
            cx.stop_propagation();
            return;
        }
        if self.ajustes_modal.is_some() {
            self.manejar_tecla_ajustes(clave, mods, window, cx);
            if clave == "escape"
                && self
                    .ajustes_modal
                    .as_ref()
                    .is_none_or(|modal| modal.cerrando)
            {
                window.focus(&self.foco_raiz, cx);
            }
            cx.stop_propagation();
            return;
        }
        if self.formulario_lista.is_some() {
            if self.manejar_tecla_formulario_lista(clave, mods, window, cx) {
                if clave == "escape" {
                    window.focus(&self.foco_raiz, cx);
                }
                cx.stop_propagation();
            }
            return;
        }
        if self.editor_metadatos.is_some() {
            if self.manejar_tecla_editor(clave, mods, window, cx) {
                if clave == "escape"
                    && self
                        .editor_metadatos
                        .as_ref()
                        .is_none_or(|editor| editor.cerrando())
                {
                    window.focus(&self.foco_raiz, cx);
                }
                cx.stop_propagation();
            }
            return;
        }
        if self.fusion.is_some() {
            if self.manejar_tecla_fusion(clave, mods, window, cx) {
                if clave == "escape" && self.fusion.is_none() {
                    window.focus(&self.foco_raiz, cx);
                }
                cx.stop_propagation();
            }
            return;
        }

        // Los menús flotantes consumen todas las teclas mientras están abiertos.
        if self.menu_cancion.is_some() {
            self.manejar_tecla_menu_cancion(clave, mods, window, cx);
            cx.stop_propagation();
            return;
        }
        if self.menu_album.is_some() {
            self.manejar_tecla_menu_album(clave, mods, window, cx);
            cx.stop_propagation();
            return;
        }
        if self.menu_lista.is_some() {
            self.manejar_tecla_menu_lista(clave, mods, window, cx);
            cx.stop_propagation();
            return;
        }

        // `Ctrl+F`/`Ctrl+O` están activos también con el buscador enfocado o
        // el cuadro de orden abierto (se cierran/turnan para que el elemento
        // desplegado siempre quede visible y reciba el teclado).
        if mods.control && !mods.shift && !mods.alt && !mods.platform {
            if clave == "f" && self.estado_pantalla == EstadoPantalla::Cerrada {
                if self.orden_abierto || self.orden_cerrando {
                    self.cerrar_ordenar_sin_foco(cx);
                }
                self.alternar_buscador(window, cx);
                cx.stop_propagation();
                return;
            }
            if clave == "o" && self.estado_pantalla == EstadoPantalla::Cerrada {
                self.alternar_ordenar(window, cx);
                cx.stop_propagation();
                return;
            }
        }

        let en_buscador = self
            .input_busqueda
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);

        if self.orden_abierto {
            match clave {
                "escape" => {
                    self.cerrar_ordenar(cx);
                    let foco = if self.popup_carpetas {
                        self.foco_boton_carpetas.clone()
                    } else {
                        self.foco_boton_ordenar.clone()
                    };
                    window.focus(&foco, cx);
                    cx.stop_propagation();
                    return;
                }
                "up" if sin_mods => {
                    self.mover_foco_orden(-1, cx);
                    cx.stop_propagation();
                    return;
                }
                "down" if sin_mods => {
                    self.mover_foco_orden(1, cx);
                    cx.stop_propagation();
                    return;
                }
                "tab" if !mods.control && !mods.alt && !mods.platform => {
                    self.mover_foco_orden(if mods.shift { -1 } else { 1 }, cx);
                    cx.stop_propagation();
                    return;
                }
                "enter" | "space" if !mods.control && !mods.alt && !mods.platform => {
                    self.activar_foco_orden(window, cx);
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
            cx.stop_propagation();
            return;
        }

        if self.buscador_abierto
            && !self.buscador_cerrando
            && self.selector_busqueda_abierto
        {
            match clave {
                "escape" if sin_mods => {
                    self.cerrar_selector_busqueda(cx);
                    cx.stop_propagation();
                    return;
                }
                "up" if sin_mods => {
                    self.mover_foco_selector_busqueda(-1, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "down" if sin_mods => {
                    self.mover_foco_selector_busqueda(1, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "enter" | "space" if sin_mods => {
                    self.confirmar_selector_busqueda(window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "tab" if !mods.control && !mods.alt && !mods.platform => {
                    self.cerrar_selector_busqueda(cx);
                }
                _ => {}
            }
        }

        // La búsqueda es una capa con prioridad propia: `Tab` recorre sus
        // controles y `Esc` la cierra devolviendo el foco al botón del topbar.
        if clave == "tab"
            && !mods.control
            && !mods.alt
            && !mods.platform
            && self.foco_en_controles_busqueda(window, cx)
        {
            self.mover_foco_busqueda(mods.shift, window, cx);
            window.prevent_default();
            cx.stop_propagation();
            return;
        }

        if en_buscador {
            if clave == "backspace"
                && sin_mods
                && self.consulta_busqueda.trim().is_empty()
                && self.alcance_busqueda.is_some()
            {
                self.alcance_busqueda = None;
                self.cache_resultados.borrow_mut().take();
                self.reiniciar_cursor_resultados();
                self.reiniciar_scroll_resultados();
                cx.notify();
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
            if clave == "escape" {
                self.cerrar_buscador(window, cx);
                cx.stop_propagation();
            } else if matches!(clave, "up" | "down") && sin_mods && self.modo_teclado {
                if clave == "down"
                    && crate::ui::busqueda::consulta_suficiente_busqueda(
                        &self.consulta_busqueda,
                    )
                {
                    let total = self.filas_resultados_visibles().len();
                    if total > 0 {
                        self.cursor_lista = Some(CursorLista {
                            zona: ZonaLista::Resultados,
                            indice: 0,
                        });
                        self.desplazar_cursor(ZonaLista::Resultados, 0, 1);
                        window.focus(&self.foco_raiz, cx);
                        cx.notify();
                        window.prevent_default();
                        cx.stop_propagation();
                        return;
                    }
                }
                // En un campo de una línea, ↑/↓ salen al control anterior o
                // siguiente de la barra de título cuando el modo teclado está
                // activo; ←/→ siguen moviendo el caret.
                let handles = self.handles_seccion(SeccionFoco::BarraTitulo, cx);
                if let Some(foco) =
                    crate::comps::foco::foco_circular(&handles, window, clave == "up")
                {
                    window.focus(&foco, cx);
                    cx.notify();
                }
                window.prevent_default();
                cx.stop_propagation();
            } else if matches!(clave, "up" | "down") && sin_mods && !self.modo_teclado {
                if self.mover_cursor_resultados_busqueda(clave, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
            } else if clave == "enter"
                && sin_mods
                && !self.modo_teclado
                && self
                    .cursor_lista
                    .as_ref()
                    .is_some_and(|cursor| cursor.zona == ZonaLista::Resultados)
            {
                self.activar_cursor_actual(window, cx);
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
            return;
        }

        if self.volumen_editando.is_some() {
            if self.modo_teclado
                && sin_mods
                && matches!(clave, "up" | "down")
                && self.mover_foco_desde_volumen_edicion(clave == "up", window, cx)
            {
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
            if self.manejar_tecla_volumen(clave, window, cx) {
                cx.stop_propagation();
            }
            return;
        }

        if clave == "escape"
            && sin_mods
            && self.volumen_popup_abierto
            && !self.volumen_popup_cerrando
            && self.estado_pantalla != EstadoPantalla::Cerrada
        {
            self.cerrar_popup_volumen_animado(cx);
            self.volumen_popup_teclado = false;
            self.hover_panel_volumen = false;
            self.hover_bocina = false;
            let foco = self.foco_bocina_pantalla.clone();
            window.focus(&foco, cx);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if self.estado_pantalla != EstadoPantalla::Cerrada
            && self.manejar_tecla_pantalla(clave, mods, window, cx)
        {
            cx.stop_propagation();
            return;
        }

        // Atajos globales de la vista inmersiva y de controles.
        if clave == "enter"
            && mods.control
            && !mods.shift
            && !mods.alt
            && !mods.platform
        {
            // `Ctrl+Enter` alterna la vista inmersiva sin encender por sí solo
            // el modo teclado; si ya estaba activo, el foco entra por el primer
            // elemento de la vista de destino.
            let modo_teclado = self.modo_teclado;
            if matches!(
                self.estado_pantalla,
                EstadoPantalla::Abriendo | EstadoPantalla::Abierta
            ) {
                self.cerrar_pantalla(cx);
            } else {
                self.abrir_pantalla(window, cx);
                if modo_teclado
                    && let Some(foco) = self.focos_pantalla().first()
                {
                    window.focus(foco, cx);
                    cx.notify();
                }
            }
            cx.stop_propagation();
            return;
        }
        if clave == "escape"
            && sin_mods
            && self.volumen_popup_abierto
            && !self.volumen_popup_cerrando
            && self.estado_pantalla == EstadoPantalla::Cerrada
        {
            self.cerrar_popup_volumen_animado(cx);
            self.volumen_popup_teclado = false;
            self.hover_panel_volumen = false;
            self.hover_bocina = false;
            let foco = self.foco_bocina_barra.clone();
            window.focus(&foco, cx);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if clave == "enter" && sin_mods && self.foco_bocina_barra.is_focused(window) {
            if self.volumen_popup_abierto && !self.volumen_popup_cerrando {
                self.cerrar_popup_volumen_animado(cx);
                self.volumen_popup_teclado = false;
                self.hover_panel_volumen = false;
            } else {
                self.abrir_popup_volumen(cx);
                self.volumen_popup_teclado = true;
                let foco = self.foco_porcentaje_volumen.clone();
                window.focus(&foco, cx);
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if clave == "enter"
            && sin_mods
            && self.ajustes.movimiento_sonidos
            && self.estado_pantalla == EstadoPantalla::Cerrada
            && self.foco_monitor_barra.is_focused(window)
        {
            self.ciclar_monitor_onda(cx);
            cx.stop_propagation();
            return;
        }
        if clave == "enter" && sin_mods && self.foco_porcentaje_volumen.is_focused(window) {
            self.abrir_edicion_volumen(false, window, cx);
            cx.stop_propagation();
            return;
        }
        if clave == "left"
            && mods.shift
            && !mods.control
            && !mods.alt
            && !mods.platform
        {
            self.anterior(cx);
            cx.stop_propagation();
            return;
        }
        if clave == "right"
            && mods.shift
            && !mods.control
            && !mods.alt
            && !mods.platform
        {
            self.siguiente(cx);
            cx.stop_propagation();
            return;
        }
        if clave == "left"
            && mods.control
            && !mods.shift
            && !mods.alt
            && !mods.platform
        {
            self.cambiar_tiempo(-10.0, cx);
            cx.stop_propagation();
            return;
        }
        if clave == "right"
            && mods.control
            && !mods.shift
            && !mods.alt
            && !mods.platform
        {
            self.cambiar_tiempo(10.0, cx);
            cx.stop_propagation();
            return;
        }
        if clave == "up"
            && mods.control
            && !mods.shift
            && !mods.alt
            && !mods.platform
        {
            self.ajustar_volumen(0.10, true, cx);
            cx.stop_propagation();
            return;
        }
        if clave == "down"
            && mods.control
            && !mods.shift
            && !mods.alt
            && !mods.platform
        {
            self.ajustar_volumen(-0.10, true, cx);
            cx.stop_propagation();
            return;
        }

        if clave == "escape" {
            if self.selector_busqueda_abierto {
                self.cerrar_selector_busqueda(cx);
                cx.stop_propagation();
                return;
            }
            if self.buscador_abierto || self.buscador_cerrando {
                self.cerrar_buscador(window, cx);
                cx.stop_propagation();
                return;
            }
            if self.seleccion_lista.is_some() {
                self.seleccion_lista = None;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            if self.cursor_lista.is_some() || self.modo_teclado {
                self.cursor_lista = None;
                self.foco_accion_contenido_pendiente = None;
                if self.modo_teclado {
                    self.modo_teclado = false;
                    crate::comps::foco::marcar_raton();
                }
                cx.notify();
                cx.stop_propagation();
                return;
            }
        }

        if clave == "f2" && sin_mods && self.estado_pantalla == EstadoPantalla::Cerrada {
            self.abrir_ajustes(cx);
            cx.stop_propagation();
            return;
        }

        // `Retroceso` vuelve de una subvista al listado que la abrió.
        if clave == "backspace" && sin_mods && self.retroceder_vista(window, cx) {
            cx.stop_propagation();
            return;
        }

        // `Tab`/`Shift+Tab` saltan de sección en sección (sidebar, contenido,
        // barra de título y reproductor) entrando por su primer control; dentro
        // de cada sección las flechas recorren sus controles.
        if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
            self.alternar_area(mods.shift, window, cx);
            window.prevent_default();
            cx.stop_propagation();
            return;
        }

        // `Menú`, `Shift+F10` y `Shift+Enter` abren el menú de la fila del
        // cursor o el del grupo si hay selección múltiple.
        let menu_f10 = clave == "f10"
            && mods.shift
            && !mods.control
            && !mods.alt
            && !mods.platform;
        let menu_enter = clave == "enter"
            && mods.shift
            && !mods.control
            && !mods.alt
            && !mods.platform;
        if (clave == "menu" || clave == "contextmenu" || menu_f10 || menu_enter)
            && !mods.control
            && !mods.alt
            && !mods.platform
            && self.estado_pantalla == EstadoPantalla::Cerrada
        {
            self.activar_modo_teclado(cx);
            if self.abrir_menu_en_cursor(window, cx) {
                cx.stop_propagation();
            }
            return;
        }

        // Flechas y navegación de la lista o cuadrícula con cursor de teclado.
        let es_flecha = matches!(
            clave,
            "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
        );
        if es_flecha {
            let extremo_total = mods.control
                && !mods.shift
                && !mods.alt
                && !mods.platform
                && matches!(clave, "home" | "end");
            if (sin_mods || extremo_total) && !self.modo_teclado {
                // Sin modo teclado las flechas no navegan listas ni mueven el
                // foco: solo las usa el teclado dentro de controles propios.
                cx.stop_propagation();
                return;
            }
            if sin_mods || extremo_total {
                if clave == "up"
                    && sin_mods
                    && self.buscador_abierto
                    && self.modo_teclado
                    && self.cursor_lista.as_ref().is_some_and(|cursor| {
                        cursor.zona == ZonaLista::Resultados && cursor.indice == 0
                    })
                {
                    self.enfocar_input_busqueda(window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                match self.seccion_de_foco(window, cx) {
                    Some(SeccionFoco::Contenido) | None => {
                        if self.mover_foco_contenido(
                            clave,
                            extremo_total,
                            window,
                            cx,
                        ) {
                            cx.stop_propagation();
                        } else if self.mover_cursor_lista(
                            clave,
                            extremo_total,
                            window,
                            cx,
                        ) {
                            cx.stop_propagation();
                        }
                    }
                    Some(_) => {
                        if sin_mods && matches!(clave, "up" | "down" | "left" | "right") {
                            let atras = matches!(clave, "up" | "left");
                            self.mover_foco_seccion(atras, window, cx);
                        }
                        cx.stop_propagation();
                    }
                }
                return;
            }
        }

        // La activación del cursor de la lista pertenece solo a la vista
        // principal: en la inmersiva el `Enter` debe llegar al control enfocado
        // (y GPUI sintetiza su clic al soltar).
        // Los botones de acción de la cabecera son paradas propias: al
        // enfocar uno, `Enter` debe llegarle para que GPUI sintetice su clic.
        let en_accion = {
            let cantidad = self.cantidad_acciones_contenido();
            self.focos_accion_contenido
                .iter()
                .take(cantidad)
                .any(|foco| foco.is_focused(window))
        };
        if clave == "enter"
            && sin_mods
            && self.estado_pantalla == EstadoPantalla::Cerrada
            && !en_accion
        {
            match self.seccion_de_foco(window, cx) {
                Some(SeccionFoco::Contenido) => {
                    self.activar_cursor_actual(window, cx);
                    cx.stop_propagation();
                    return;
                }
                // En sidebar, barra y reproductor el control enfocado recibe
                // el `Enter` y GPUI sintetiza su clic al soltar.
                Some(_) => {}
                None => {
                    if self.modo_teclado && self.activar_cursor_actual(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                }
            }
        }

        if clave == "space" && sin_mods {
            self.alternar_reproduccion(cx);
            cx.stop_propagation();
            return;
        }
    }

    /// Navega la lista de la cola abierta con el cursor de modo teclado: la
    /// primera vez entra por la pista en curso en vez de por la primera fila.
    fn mover_cursor_cola_modal(
        &mut self,
        clave: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let total = self.cola.pistas().len();
        if total == 0 {
            return false;
        }
        let actual = self
            .cursor_lista
            .as_ref()
            .filter(|cursor| cursor.zona == ZonaLista::Cola)
            .map(|cursor| cursor.indice);
        let Some(nuevo) =
            mover_cursor_cola(clave, actual, self.cola.indice_actual(), total)
        else {
            return false;
        };
        if actual != Some(nuevo) {
            self.cursor_lista = Some(CursorLista {
                zona: ZonaLista::Cola,
                indice: nuevo,
            });
            self.desplazar_cursor(ZonaLista::Cola, nuevo, 1);
            cx.notify();
        }
        true
    }

    /// Flechas sobre los resultados de búsqueda sin modo teclado: entra por el
    /// primer/último resultado y salta las cabeceras de sección.
    fn mover_cursor_resultados_busqueda(
        &mut self,
        clave: &str,
        _window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !crate::ui::busqueda::consulta_suficiente_busqueda(
            &self.consulta_busqueda,
        ) {
            return false;
        }
        let filas = self.filas_resultados_visibles();
        let total = filas.len();
        if total == 0 {
            return false;
        }
        let es_resultado = |indice: usize| {
            !matches!(
                filas.get(indice),
                Some(crate::ui::busqueda::FilaResultado::Cabecera { .. })
            )
        };
        let actual = self
            .cursor_lista
            .as_ref()
            .filter(|cursor| cursor.zona == ZonaLista::Resultados)
            .map(|cursor| cursor.indice);
        let nuevo = match (clave, actual) {
            ("down", None) => (0..total).find(|indice| es_resultado(*indice)),
            ("up", None) => (0..total)
                .rev()
                .find(|indice| es_resultado(*indice)),
            ("down", Some(indice)) => {
                ((indice + 1)..total).find(|i| es_resultado(*i))
            }
            ("up", Some(indice)) => (0..indice).rev().find(|i| es_resultado(*i)),
            _ => None,
        };
        let Some(nuevo) = nuevo else {
            return actual.is_some();
        };
        self.cursor_lista = Some(CursorLista {
            zona: ZonaLista::Resultados,
            indice: nuevo,
        });
        self.desplazar_cursor(ZonaLista::Resultados, nuevo, 1);
        cx.notify();
        true
    }

    /// Mueve el cursor de la lista/cuadrícula visible con una flecha o salto.
    fn mover_cursor_lista(
        &mut self,
        clave: &str,
        extremo_total: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((zona, total, columnas)) = self.contexto_cursor(window) else {
            return false;
        };
        if total == 0 {
            return false;
        }
        if matches!(self.vista, Vista::Artista(_)) {
            return self.mover_cursor_lista_artista(
                zona,
                total,
                columnas,
                clave,
                extremo_total,
                window,
                cx,
            );
        }
        if self.vista == Vista::Principal && self.categoria == CategoriaColeccion::Inicio {
            return self.mover_cursor_lista_inicio(
                zona,
                total,
                columnas,
                clave,
                extremo_total,
                window,
                cx,
            );
        }
        let actual = self.cursor_de(zona);
        if actual.is_none() {
            // Primer acercamiento al listado: el cursor aparece en la primera
            // fila en vez de saltar dos posiciones.
            self.cursor_lista = Some(CursorLista { zona, indice: 0 });
            self.desplazar_cursor(zona, 0, columnas);
            if matches!(zona, ZonaLista::PistasAlbum | ZonaLista::ArtistaCanciones) {
                let debil = cx.entity().downgrade();
                window.on_next_frame(move |_window, cx| {
                    debil
                        .update(cx, |_this, cx| cx.notify())
                        .ok();
                });
            }
            cx.notify();
            return true;
        }
        let Some(nuevo) =
            crate::ui::seleccion::mover_cursor(clave, actual, total, columnas, extremo_total)
        else {
            return false;
        };
        if Some(nuevo) == actual {
            return false;
        }
        self.cursor_lista = Some(CursorLista { zona, indice: nuevo });
        let cambio_fila =
            actual.map_or(true, |indice| indice / columnas.max(1) != nuevo / columnas.max(1));
        if cambio_fila {
            self.desplazar_cursor(zona, nuevo, columnas);
            if matches!(zona, ZonaLista::PistasAlbum | ZonaLista::ArtistaCanciones) {
                let debil = cx.entity().downgrade();
                window.on_next_frame(move |_window, cx| {
                    debil
                        .update(cx, |_this, cx| cx.notify())
                        .ok();
                });
            }
        }
        cx.notify();
        true
    }

    /// Cursor de la página de artista: rejilla de álbumes arriba y lista de
    /// canciones abajo, con cruce entre ambas zonas.
    #[allow(clippy::too_many_arguments)]
    fn mover_cursor_lista_artista(
        &mut self,
        zona: ZonaLista,
        total: usize,
        columnas: usize,
        clave: &str,
        extremo_total: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Vista::Artista(artista) = &self.vista else {
            return false;
        };
        let artista = artista.clone();
        let albumes = self.albumes_de_artista(&artista).len();
        let canciones = self.canciones_de_artista(&artista).len();
        let columnas_album = self.layout_artista(window).columnas_album.max(1);
        let Some(actual) = self.cursor_de(zona) else {
            self.cursor_lista = Some(CursorLista { zona, indice: 0 });
            self.desplazar_cursor(zona, 0, columnas);
            if zona == ZonaLista::ArtistaCanciones {
                let debil = cx.entity().downgrade();
                window.on_next_frame(move |_window, cx| {
                    debil
                        .update(cx, |_this, cx| cx.notify())
                        .ok();
                });
            }
            cx.notify();
            return true;
        };
        let destino = match zona {
            ZonaLista::ArtistaAlbumes => {
                match crate::ui::seleccion::mover_cursor(
                    clave,
                    Some(actual),
                    albumes,
                    columnas_album,
                    extremo_total,
                ) {
                    Some(nuevo) if nuevo != actual => {
                        Some((ZonaLista::ArtistaAlbumes, nuevo, columnas_album))
                    }
                    Some(_)
                        if matches!(clave, "down" | "pagedown") && canciones > 0 =>
                    {
                        Some((ZonaLista::ArtistaCanciones, 0, 1))
                    }
                    _ => None,
                }
            }
            ZonaLista::ArtistaCanciones => {
                if matches!(clave, "up" | "pageup") && actual == 0 && albumes > 0 {
                    Some((ZonaLista::ArtistaAlbumes, albumes - 1, columnas_album))
                } else {
                    crate::ui::seleccion::mover_cursor(
                        clave,
                        Some(actual),
                        total,
                        1,
                        extremo_total,
                    )
                    .filter(|nuevo| *nuevo != actual)
                    .map(|nuevo| (ZonaLista::ArtistaCanciones, nuevo, 1))
                }
            }
            _ => None,
        };
        let Some((zona_nueva, indice_nuevo, columnas_nueva)) = destino else {
            return false;
        };
        let cambio_zona = zona_nueva != zona;
        let cambio_fila = cambio_zona
            || actual / columnas.max(1) != indice_nuevo / columnas_nueva.max(1);
        self.cursor_lista = Some(CursorLista {
            zona: zona_nueva,
            indice: indice_nuevo,
        });
        if cambio_fila {
            self.desplazar_cursor(zona_nueva, indice_nuevo, columnas_nueva);
            if zona_nueva == ZonaLista::ArtistaCanciones || zona == ZonaLista::ArtistaCanciones
            {
                let debil = cx.entity().downgrade();
                window.on_next_frame(move |_window, cx| {
                    debil
                        .update(cx, |_this, cx| cx.notify())
                        .ok();
                });
            }
        }
        cx.notify();
        true
    }

    /// Cursor de Inicio: la rejilla se recorre por filas y al salir por abajo
    /// pasa a la siguiente parada; las listas avanzan en orden de lectura y
    /// cruzan igualmente a la sección siguiente.
    #[allow(clippy::too_many_arguments)]
    fn mover_cursor_lista_inicio(
        &mut self,
        zona: ZonaLista,
        total: usize,
        columnas: usize,
        clave: &str,
        extremo_total: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let columnas = columnas.max(1);
        let Some(actual) = self.cursor_de(zona) else {
            self.entrar_zona_inicio(zona, 0, window, cx);
            return true;
        };
        match clave {
            "down" | "pagedown" => {
                let nuevo = if clave == "pagedown" {
                    let destino = (actual + columnas.saturating_mul(8)).min(total - 1);
                    (destino > actual).then_some(destino)
                } else {
                    indice_bajada_inicio(zona, actual, total, columnas)
                };
                if let Some(nuevo) = nuevo {
                    self.mover_cursor_inicio_a(zona, nuevo, columnas, cx);
                    return true;
                }
                if let Some(parada) =
                    self.parada_siguiente_inicio(ParadaInicio::Zona(zona))
                {
                    self.ir_a_parada_inicio(parada, true, window, cx);
                }
                true
            }
            "up" | "pageup" => {
                let nuevo = if clave == "pageup" {
                    actual.saturating_sub(columnas.saturating_mul(8))
                } else if zona == ZonaLista::InicioAlbumes {
                    actual.saturating_sub(columnas)
                } else {
                    actual.saturating_sub(1)
                };
                if nuevo < actual {
                    self.mover_cursor_inicio_a(zona, nuevo, columnas, cx);
                    return true;
                }
                if let Some(indice) = self.accion_de_zona_inicio(zona) {
                    let _ = self.enfocar_accion_contenido(indice, window, cx);
                }
                true
            }
            "left" | "right" => {
                let nuevo = if zona == ZonaLista::InicioAlbumes {
                    if clave == "left" {
                        actual.checked_sub(1).filter(|nuevo| {
                            nuevo / columnas == actual / columnas
                        })
                    } else {
                        let nuevo = actual + 1;
                        (nuevo < total && nuevo / columnas == actual / columnas)
                            .then_some(nuevo)
                    }
                } else if matches!(
                    zona,
                    ZonaLista::InicioCanciones | ZonaLista::InicioSeleccionDia
                ) {
                    match (clave, actual) {
                        ("right", 0) => (total > 1).then_some(1),
                        ("left", 1) => Some(0),
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(nuevo) = nuevo
                    && nuevo < total
                {
                    self.mover_cursor_inicio_a(zona, nuevo, columnas, cx);
                }
                true
            }
            "home" | "end" => {
                if let Some(nuevo) = crate::ui::seleccion::mover_cursor(
                    clave,
                    Some(actual),
                    total,
                    columnas,
                    extremo_total,
                ) && nuevo != actual
                {
                    self.mover_cursor_inicio_a(zona, nuevo, columnas, cx);
                }
                true
            }
            _ => false,
        }
    }

    fn mover_cursor_inicio_a(
        &mut self,
        zona: ZonaLista,
        indice: usize,
        columnas: usize,
        cx: &mut Context<Self>,
    ) {
        let columnas = columnas.max(1);
        let anterior = self
            .cursor_lista
            .as_ref()
            .filter(|cursor| cursor.zona == zona)
            .map(|cursor| cursor.indice);
        self.cursor_lista = Some(CursorLista { zona, indice });
        let cambio_fila =
            anterior.map_or(true, |previo| previo / columnas != indice / columnas);
        if cambio_fila {
            self.desplazar_cursor(zona, indice, columnas);
        }
        cx.notify();
    }

    fn desplazar_cursor(&self, zona: ZonaLista, indice: usize, columnas: usize) {
        use gpui::ScrollStrategy;
        match zona {
            ZonaLista::Albumes => {
                let fila = indice / columnas.max(1);
                let y = self.inicio_filas_grilla_albumes
                    + fila as f32 * crate::ui::categorias::vistas::ALTO_FILA_ALBUM;
                let bounds = self.bounds_lista_albumes.get();
                let alto = crate::comps::tokens::a_diseno(f32::from(bounds.size.height));
                let maximo = crate::comps::tokens::a_diseno(f32::from(
                    self.handle_albumes.max_offset().y,
                ));
                let centro = if alto > 0.0 {
                    y + crate::ui::categorias::vistas::ALTO_FILA_ALBUM / 2.0 - alto / 2.0
                } else {
                    y
                };
                let destino = centro.clamp(0.0, maximo.max(0.0));
                self.handle_albumes
                    .set_offset(Point::new(px(0.0), px(-destino)));
            }
            ZonaLista::Artistas => {
                self.handle_artistas
                    .scroll_to_item(indice / columnas.max(1), ScrollStrategy::Center);
            }
            ZonaLista::Listas => {
                self.handle_listas
                    .scroll_to_item(indice / columnas.max(1), ScrollStrategy::Center);
            }
            ZonaLista::Canciones => {
                self.handle_canciones.scroll_to_item(indice, ScrollStrategy::Top);
            }
            ZonaLista::Favoritos => {
                self.handle_favoritos.scroll_to_item(indice, ScrollStrategy::Top);
            }
            ZonaLista::Cola => {
                self.handle_cola.scroll_to_item(indice, ScrollStrategy::Top);
            }
            ZonaLista::Lista => {
                self.handle_detalle.scroll_to_item(indice, ScrollStrategy::Top);
            }
            ZonaLista::PistasAlbum | ZonaLista::ArtistaCanciones => {
                self.scroll_unificado.scroll_to_item(indice + 1);
            }
            ZonaLista::ArtistaAlbumes => {
                let bounds = self
                    .bounds_albumes_artista
                    .borrow()
                    .get(&indice)
                    .copied();
                if let Some(bounds) = bounds {
                    let vista = self.scroll_unificado.bounds();
                    if vista.size.width > px(0.0) {
                        let maximo = self.scroll_unificado.max_offset().y;
                        let offset = self.scroll_unificado.offset();
                        if let Some(nuevo) = crate::comps::foco::desplazamiento_a_visible(
                            vista, bounds, offset, maximo,
                        ) {
                            self.scroll_unificado.set_offset(nuevo);
                        }
                    }
                }
            }
            ZonaLista::Resultados => {
                self.handle_resultados
                    .scroll_to_item(indice, ScrollStrategy::Top);
            }
            ZonaLista::InicioAlbumes
            | ZonaLista::InicioCanciones
            | ZonaLista::InicioSeleccionDia
            | ZonaLista::InicioRecientes => {
                let bounds = self
                    .bounds_inicio_items
                    .borrow()
                    .get(&(zona, indice))
                    .copied();
                if let Some(bounds) = bounds {
                    let vista = self.handle_inicio.bounds();
                    if vista.size.width > px(0.0) {
                        let maximo = self.handle_inicio.max_offset().y;
                        let offset = self.handle_inicio.offset();
                        if let Some(nuevo) = crate::comps::foco::desplazamiento_a_visible(
                            vista, bounds, offset, maximo,
                        ) {
                            self.handle_inicio.set_offset(nuevo);
                        }
                    }
                }
            }
        }
    }

    fn ruta_en_cursor(&self, zona: ZonaLista, indice: usize) -> Option<PathBuf> {
        match zona {
            ZonaLista::Resultados => match self.filas_resultados_visibles().get(indice)? {
                crate::ui::busqueda::FilaResultado::Cancion { pista, .. } => {
                    Some(pista.ruta.clone())
                }
                _ => None,
            },
            ZonaLista::Canciones => self
                .canciones_visibles()
                .get(indice)
                .map(|pista| pista.ruta.clone()),
            ZonaLista::Favoritos => self
                .favoritos_visibles()
                .get(indice)
                .map(|pista| pista.ruta.clone()),
            ZonaLista::PistasAlbum => {
                let Vista::Album(indice_album) = &self.vista else {
                    return None;
                };
                let album = self.coleccion.albums.get(*indice_album)?;
                let pista = *self.indices_pistas_album(album).get(indice)?;
                album.pistas.get(pista).map(|pista| pista.ruta.clone())
            }
            ZonaLista::ArtistaCanciones => {
                let Vista::Artista(artista) = &self.vista else {
                    return None;
                };
                self.canciones_de_artista(artista)
                    .get(indice)
                    .map(|pista| pista.ruta.clone())
            }
            ZonaLista::Lista => {
                let Vista::Lista(id) = &self.vista else {
                    return None;
                };
                self.pistas_lista_con_indices(*id)
                    .get(indice)
                    .map(|(_, pista)| pista.ruta.clone())
            }
            ZonaLista::Cola => self
                .cola
                .pistas()
                .get(indice)
                .map(|pista| pista.ruta.clone()),
            ZonaLista::InicioCanciones
            | ZonaLista::InicioSeleccionDia
            | ZonaLista::InicioRecientes => self.pista_en_cursor_inicio(zona, indice),
            ZonaLista::Albumes
            | ZonaLista::Artistas
            | ZonaLista::ArtistaAlbumes
            | ZonaLista::Listas
            | ZonaLista::InicioAlbumes => None,
        }
    }

    /// Clic o `Enter` sobre una fila de pista: si ya es la pista
    /// en curso abre la vista inmersiva; si no, la reproduce.
    pub(super) fn activar_pista_o_abrir(
        &mut self,
        ruta: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
        reproducir: impl FnOnce(&mut Self, &mut Context<Self>),
    ) {
        if self.cola.actual().is_some_and(|pista| pista.ruta == ruta) {
            self.abrir_pantalla(window, cx);
        } else {
            reproducir(self, cx);
        }
    }

    fn activar_cursor_actual(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(cursor) = self.cursor_lista.clone() else {
            return false;
        };
        if let Some(ambito) = self.ambito_seleccion_actual() {
            if self.hay_seleccion(&ambito) {
                if let Some(ruta) = self.ruta_en_cursor(cursor.zona, cursor.indice) {
                    self.alternar_seleccion(&ambito, &ruta, cx);
                    return true;
                }
            }
        }
        match cursor.zona {
            ZonaLista::Albumes => {
                let Some(indice) = self.album_en_cursor(cursor.indice) else {
                    return false;
                };
                self.abrir_album_sin_transicion(indice, cx);
                true
            }
            ZonaLista::ArtistaAlbumes => {
                let Vista::Artista(artista) = &self.vista else {
                    return false;
                };
                let Some(indice) = self
                    .albumes_de_artista(artista)
                    .get(cursor.indice)
                    .copied()
                else {
                    return false;
                };
                self.abrir_album_sin_transicion(indice, cx);
                true
            }
            ZonaLista::Artistas => {
                let Some((nombre, _, _)) = self
                    .artistas_visibles()
                    .get(cursor.indice)
                    .cloned()
                else {
                    return false;
                };
                self.abrir_artista(nombre, cx);
                true
            }
            ZonaLista::Listas => {
                let Some(id) = self.listas.listas.get(cursor.indice).map(|l| l.id) else {
                    return false;
                };
                self.abrir_lista(id, cx);
                true
            }
            ZonaLista::PistasAlbum => {
                let Some(ruta) = self.ruta_en_cursor(cursor.zona, cursor.indice) else {
                    return false;
                };
                let Vista::Album(indice_album) = &self.vista else {
                    return false;
                };
                let indice_album = *indice_album;
                let Some(album) = self.coleccion.albums.get(indice_album) else {
                    return false;
                };
                let Some(indice_pista) =
                    self.indices_pistas_album(album).get(cursor.indice).copied()
                else {
                    return false;
                };
                self.activar_pista_o_abrir(&ruta, window, cx, |this, cx| {
                    this.reproducir_pista_album(indice_album, indice_pista, cx)
                });
                true
            }
            ZonaLista::ArtistaCanciones => {
                let Some(ruta) = self.ruta_en_cursor(cursor.zona, cursor.indice) else {
                    return false;
                };
                let Vista::Artista(artista) = &self.vista else {
                    return false;
                };
                let artista = artista.clone();
                self.activar_pista_o_abrir(&ruta, window, cx, |this, cx| {
                    this.reproducir_cancion_artista(&artista, cursor.indice, cx)
                });
                true
            }
            ZonaLista::Canciones => {
                let Some(ruta) = self.ruta_en_cursor(cursor.zona, cursor.indice) else {
                    return false;
                };
                self.activar_pista_o_abrir(&ruta, window, cx, |this, cx| {
                    this.reproducir_cancion(cursor.indice, cx)
                });
                true
            }
            ZonaLista::Favoritos => {
                let Some(ruta) = self.ruta_en_cursor(cursor.zona, cursor.indice) else {
                    return false;
                };
                self.activar_pista_o_abrir(&ruta, window, cx, |this, cx| {
                    this.reproducir_favorito(cursor.indice, cx)
                });
                true
            }
            ZonaLista::Lista => {
                let Some(ruta) = self.ruta_en_cursor(cursor.zona, cursor.indice) else {
                    return false;
                };
                let Vista::Lista(id) = &self.vista else {
                    return false;
                };
                let id = *id;
                self.activar_pista_o_abrir(&ruta, window, cx, |this, cx| {
                    this.reproducir_pista_lista(id, cursor.indice, cx)
                });
                true
            }
            ZonaLista::Cola => {
                let Some(ruta) = self.ruta_en_cursor(cursor.zona, cursor.indice) else {
                    return false;
                };
                self.activar_pista_o_abrir(&ruta, window, cx, |this, cx| {
                    this.reproducir_en_cola(cursor.indice, cx)
                });
                true
            }
            ZonaLista::InicioAlbumes
            | ZonaLista::InicioCanciones
            | ZonaLista::InicioSeleccionDia
            | ZonaLista::InicioRecientes => {
                self.activar_cursor_inicio(cursor.zona, cursor.indice, window, cx)
            }
            ZonaLista::Resultados => {
                let Some(fila) = self.filas_resultados_visibles().get(cursor.indice).cloned()
                else {
                    return false;
                };
                match fila {
                    crate::ui::busqueda::FilaResultado::Cabecera { categoria, cantidad } => {
                        let varias_categorias =
                            crate::ui::busqueda::hay_varias_categorias_resultados(
                                self.filas_resultados_visibles().as_slice(),
                            );
                        if varias_categorias && cantidad > 6 {
                            self.alternar_categoria_resultados(categoria, cx);
                            true
                        } else {
                            false
                        }
                    }
                    crate::ui::busqueda::FilaResultado::Album { indice, .. } => {
                        self.activar_resultado_album(indice, window, cx);
                        true
                    }
                    crate::ui::busqueda::FilaResultado::Artista { nombre, .. } => {
                        self.activar_resultado_artista(nombre, window, cx);
                        true
                    }
                    crate::ui::busqueda::FilaResultado::Lista { id, .. } => {
                        self.activar_resultado_lista(id, window, cx);
                        true
                    }
                    crate::ui::busqueda::FilaResultado::Cancion { indice_cancion, .. } => {
                        self.activar_resultado_cancion(indice_cancion, window, cx);
                        true
                    }
                }
            }
        }
    }

    fn abrir_menu_en_cursor(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        let Some((zona, total, _)) = self.contexto_cursor(window) else {
            return false;
        };
        if total == 0 {
            return false;
        }
        let indice = match self.cursor_de(zona) {
            Some(indice) => indice,
            None => {
                self.cursor_lista = Some(CursorLista { zona, indice: 0 });
                0
            }
        };
        if indice >= total {
            return false;
        }
        let posicion = self
            .bounds_fila_cursor
            .get()
            .filter(|(zona_fila, indice_fila, _)| *zona_fila == zona && *indice_fila == indice)
            .map(|(_, _, origen)| origen)
            .unwrap_or_else(|| self.bounds_cursor_lista.get().origin);
        if let Some(ambito) = self.ambito_seleccion_actual() {
            if self.hay_seleccion(&ambito) {
                self.abrir_menu_seleccion(posicion, cx);
                return true;
            }
        }
        if zona == ZonaLista::Albumes {
            let Some(album) = self.album_en_cursor(indice) else {
                return false;
            };
            self.album_foco_accion = Some((album, BotonTarjetaAlbum::Favorito));
            cx.notify();
            return true;
        }
        if zona == ZonaLista::ArtistaAlbumes {
            let Vista::Artista(artista) = &self.vista else {
                return false;
            };
            let Some(album) = self.albumes_de_artista(artista).get(indice).copied() else {
                return false;
            };
            self.album_foco_accion = Some((album, BotonTarjetaAlbum::Favorito));
            cx.notify();
            return true;
        }
        if zona == ZonaLista::InicioAlbumes {
            let Some(album) = self.album_en_cursor_inicio(indice) else {
                return false;
            };
            self.album_foco_accion = Some((album, BotonTarjetaAlbum::Favorito));
            cx.notify();
            return true;
        }
        if matches!(zona, ZonaLista::Artistas | ZonaLista::Listas) {
            return false;
        }
        let Some(ruta) = self.ruta_en_cursor(zona, indice) else {
            return false;
        };
        let Some(pista) = self.pista_por_ruta_ref(&ruta).cloned() else {
            return false;
        };
        match zona {
            ZonaLista::PistasAlbum
            | ZonaLista::ArtistaCanciones
            | ZonaLista::Canciones
            | ZonaLista::InicioCanciones
            | ZonaLista::InicioSeleccionDia
            | ZonaLista::InicioRecientes
            | ZonaLista::Resultados => {
                self.abrir_menu_cancion(
                    pista.ruta,
                    pista.titulo,
                    OrigenCancion::General,
                    None,
                    None,
                    None,
                    posicion,
                    cx,
                );
            }
            ZonaLista::Favoritos => {
                self.abrir_menu_cancion(
                    pista.ruta,
                    pista.titulo,
                    OrigenCancion::Favoritos,
                    None,
                    None,
                    None,
                    posicion,
                    cx,
                );
            }
            ZonaLista::Cola => {
                self.abrir_menu_cancion(
                    pista.ruta,
                    pista.titulo,
                    OrigenCancion::Cola,
                    Some(indice),
                    None,
                    None,
                    posicion,
                    cx,
                );
            }
            ZonaLista::Lista => {
                let Vista::Lista(id) = &self.vista else {
                    return false;
                };
                let id = *id;
                self.abrir_menu_cancion(
                    pista.ruta,
                    pista.titulo,
                    OrigenCancion::Lista,
                    None,
                    Some(id),
                    Some(indice),
                    posicion,
                    cx,
                );
            }
            _ => return false,
        }
        true
    }

    /// Si el puntero está en la grilla de favoritos de Inicio y qué posición de
    /// inserción le corresponde en el orden visible.
    fn destino_arrastre_album(
        &self,
        visibles: &[(usize, usize)],
        plan_previo: &crate::ui::categorias::vistas::PlanHuecosFavoritos,
        posicion: Point<Pixels>,
    ) -> (bool, usize) {
        if !(self.vista == Vista::Principal && self.categoria == CategoriaColeccion::Inicio) {
            return (false, 0);
        }
        let bounds = self.bounds_inicio_favoritos.get();
        if bounds.size.width <= px(0.0)
            || bounds.size.height <= px(0.0)
            || !bounds.contains(&posicion)
        {
            return (false, 0);
        }
        let columnas = self.columnas_albumes.max(1);
        let ancho_lista = crate::comps::tokens::a_diseno(f32::from(bounds.size.width));
        let x = crate::comps::tokens::a_diseno(f32::from(posicion.x - bounds.left()));
        let y_contenido = crate::comps::tokens::a_diseno(f32::from(posicion.y - bounds.top()));
        if visibles.is_empty() {
            return (false, 0);
        }
        let visual = crate::ui::categorias::vistas::indice_insercion_grilla(
            x,
            y_contenido,
            ancho_lista,
            columnas,
            plan_previo.slots,
            0.0,
        );
        let total = visibles.len();
        let insercion = if let Some(origen) = plan_previo.hueco_origen {
            let hueco = plan_previo.hueco_destino.unwrap_or(origen);
            let destino = if visual > hueco {
                visual.saturating_sub(1)
            } else {
                visual
            };
            let destino = destino.min(total.saturating_sub(1));
            if destino >= origen {
                destino + 1
            } else {
                destino
            }
        } else {
            match plan_previo.hueco_destino {
                Some(hueco) if visual > hueco => visual - 1,
                _ => visual,
            }
        };
        (true, insercion.min(total))
    }

    /// Sigue el puntero durante el arrastre de una tarjeta de álbum.
    pub(super) fn mover_arrastre_album(
        &mut self,
        arrastre: ArrastreAlbum,
        posicion: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let visibles = self.albumes_favoritos_visibles();
        let columnas = self.columnas_albumes.max(1);
        let permite = self.puede_reordenar_favoritos();
        let plan_previo = match self.arrastre_album.as_ref() {
            Some(estado) => crate::ui::categorias::vistas::plan_huecos_favoritos(
                &visibles,
                columnas,
                estado.desde_favoritos,
                estado.sobre_favoritos,
                estado.insercion,
                permite,
            ),
            None => crate::ui::categorias::vistas::plan_huecos_favoritos(
                &visibles,
                columnas,
                arrastre.desde_favoritos,
                false,
                if arrastre.desde_favoritos.is_none() {
                    visibles.len()
                } else {
                    0
                },
                permite,
            ),
        };
        let (sobre_favoritos, mut insercion) =
            self.destino_arrastre_album(&visibles, &plan_previo, posicion);
        if !sobre_favoritos {
            insercion = 0;
        }
        let estado = ArrastreAlbumEstado {
            album: arrastre.album,
            desde_favoritos: arrastre.desde_favoritos,
            sobre_favoritos,
            insercion,
        };
        let cambio = self.arrastre_album.as_ref().is_none_or(|actual| {
            actual.album != estado.album
                || actual.desde_favoritos != estado.desde_favoritos
                || actual.sobre_favoritos != estado.sobre_favoritos
                || actual.insercion != estado.insercion
        });
        self.arrastre_album = Some(estado);
        if cambio {
            cx.notify();
        }
    }

    /// Aplica el arrastre de un favorito al soltar: reordena dentro de la
    /// sección o cancela si se suelta fuera.
    pub(super) fn soltar_arrastre_album(&mut self, cx: &mut Context<Self>) {
        let Some(estado) = self.arrastre_album.take() else {
            return;
        };
        self.albumes_sin_fundido_portada.insert(estado.album);
        for (_, indice) in self.albumes_favoritos_visibles().iter() {
            self.albumes_sin_fundido_portada.insert(*indice);
        }
        let mut cambiado = false;
        if estado.sobre_favoritos {
            let visibles = self.albumes_favoritos_visibles();
            let destino = visibles
                .get(estado.insercion)
                .map(|(posicion, _)| *posicion)
                .unwrap_or_else(|| self.favoritos_albumes.len());
            if let Some(desde) = estado.desde_favoritos
                && self.puede_reordenar_favoritos()
            {
                cambiado = self.favoritos_albumes.mover(desde, destino);
            }
        }
        if cambiado {
            self.generacion_album_soltado =
                self.generacion_album_soltado.wrapping_add(1);
            let generacion = self.generacion_album_soltado;
            self.album_soltado = Some((estado.album, generacion));
            self.guardar_favoritos_albumes(cx);
            // La animación de llegada se consume una sola vez: si la tarjeta se
            // remonta al volver de un detalle, no debe repetirse.
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(360))
                    .await;
                this.update(cx, |this, cx| {
                    if this.album_soltado.is_some_and(|(_, actual)| actual == generacion) {
                        this.album_soltado = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
    }

    /// Reordena la cola o la lista visible siguiendo el puntero durante el
    /// arrastre de un asa. La fila arrastrada deja su hueco y el índice
    /// vivo se actualiza en cada paso.
    pub(super) fn mover_arrastre_fila(
        &mut self,
        arrastre: ArrastreFila,
        posicion: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let bounds = self.bounds_lista_arrastre.get();
        if bounds.size.height <= px(0.0) {
            return;
        }
        if self.arrastre_fila.is_none() {
            self.arrastre_fila = Some(ArrastreFilaEstado {
                tipo: arrastre.tipo,
                indice: arrastre.indice,
            });
        }
        let total = match arrastre.tipo {
            TipoArrastreFila::Cola => self.cola.pistas().len(),
            TipoArrastreFila::Lista => match &self.vista {
                Vista::Lista(id) => self.pistas_lista_con_indices(*id).len(),
                _ => 0,
            },
        };
        if total < 2 {
            return;
        }
        let actual = self
            .arrastre_fila
            .as_ref()
            .filter(|estado| estado.tipo == arrastre.tipo)
            .map(|estado| estado.indice)
            .unwrap_or(arrastre.indice)
            .min(total - 1);
        let offset_y = match arrastre.tipo {
            TipoArrastreFila::Cola => crate::comps::tokens::a_diseno(f32::from(
                self.handle_cola.0.borrow().base_handle.offset().y,
            )),
            TipoArrastreFila::Lista => 0.0,
        };
        let y = crate::comps::tokens::a_diseno(f32::from(posicion.y - bounds.top()));
        let destino = crate::ui::seleccion::indice_destino_arrastre(
            y,
            offset_y,
            52.0,
            total,
        );
        if destino == actual {
            self.indice_fantasma_arrastre.set(actual);
            self.arrastre_fila = Some(ArrastreFilaEstado {
                tipo: arrastre.tipo,
                indice: actual,
            });
            cx.notify();
            return;
        }
        match arrastre.tipo {
            TipoArrastreFila::Cola => {
                self.reordenar_cola(actual, destino, cx);
            }
            TipoArrastreFila::Lista => {
                let id = match &self.vista {
                    Vista::Lista(id) => Some(*id),
                    _ => None,
                };
                if let Some(id) = id {
                    let entradas = self.pistas_lista_con_indices(id);
                    if let (Some((desde, _)), Some((hacia, _))) =
                        (entradas.get(actual), entradas.get(destino))
                    {
                        let desde = *desde;
                        let hacia = *hacia;
                        self.reordenar_lista(id, desde, hacia, cx);
                    }
                }
            }
        }
        self.arrastre_fila = Some(ArrastreFilaEstado {
            tipo: arrastre.tipo,
            indice: destino,
        });
        self.indice_fantasma_arrastre.set(destino);
        if let Some(fantasma) = self.fantasma_fila.borrow().clone() {
            fantasma.update(cx, |_this, cx| cx.notify()).ok();
        }
        cx.notify();
    }

    /// Reproduce una pista visible del detalle de una lista.
    pub(super) fn reproducir_pista_lista(
        &mut self,
        id: u64,
        indice: usize,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        let pistas = self.pistas_lista_visibles(id);
        if indice >= pistas.len() {
            return;
        }
        self.origen_cola = OrigenCola::Lista(id);
        self.cola = Cola::nueva(pistas);
        self.cola.ir_a(indice);
        self.reproducir_cola_actual(cx);
    }

    /// `Ctrl+Tab` se aplica al soltar las teclas (documentado §5.11).
    pub(super) fn manejar_tecla_soltar(&mut self, evento: &KeyUpEvent, cx: &mut Context<Self>) {
        let clave = evento.keystroke.key.as_str();
        let mods = evento.keystroke.modifiers;
        // `Espacio` es solo play/pausa (también con el ratón): se corta su
        // KeyUp para que el control enfocado no sintetice además su clic.
        if clave == "space" && !mods.modified() {
            cx.stop_propagation();
            return;
        }
        if clave == "tab"
            && mods.control
            && !mods.shift
            && !mods.alt
            && !mods.platform
        {
            if self.dialogo_eliminar.is_some()
                || self.actualizacion.modal_actualizado.is_some()
                || self.menu_cancion.is_some()
                || self.menu_album.is_some()
                || self.menu_lista.is_some()
                || self.modal_elegir_letra.is_some()
                || self.ajustes_modal.is_some()
                || self.atajos_modal.is_some()
                || self.info_pista_modal.is_some()
                || (self.cola_modal.is_some()
                    && self.origen_panel_cola
                        == crate::ui::modales::OrigenColaPanel::Reproductor)
                || self.formulario_lista.is_some()
                || self.editor_metadatos.is_some()
                || self.fusion.is_some()
                || self.estado_pantalla != EstadoPantalla::Cerrada
                || self.orden_abierto
            {
                return;
            }
            let base = self
                .transicion_categoria
                .as_ref()
                .and_then(|t| t.destino)
                .unwrap_or(self.categoria);
            self.arrastre_fila = None;
        self.arrastre_album = None;
        self.album_soltado = None;
        self.albumes_sin_fundido_portada.clear();
            self.fantasma_fila.borrow_mut().take();
            self.fijar_categoria(base.siguiente(), cx);
            cx.stop_propagation();
        }
    }

    // -----------------------------------------------------------------
    // Layout
    // -----------------------------------------------------------------


    /// Envuelve el contenido en la animación de cambio de categoría: el
    /// contenido se desplaza 8 px hacia arriba/abajo mientras un velo del
    /// fondo del tema lo funde como un todo (sin opacidad por elemento). Sin
    /// transición previa devuelve el contenido tal cual; tras la primera, el
    /// envoltorio permanece montado en reposo para no remontar la vista.
    fn pagina_con_transicion_categoria(&self, contenido: AnyElement) -> AnyElement {
        let Some(transicion) = self.transicion_categoria.as_ref() else {
            return contenido;
        };
        let velo = transicion.velo.clamp(0.0, 1.0);
        let offset = transicion.offset;
        let pagina = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .min_w(px(0.0))
            .w_full()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .min_w(px(0.0))
                    .w_full()
                    .top(px(offset))
                    .child(contenido),
            )
            .when(velo > 0.0, |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(color(crate::tema::fondo()))
                        .opacity(velo),
                )
            });
        pagina.into_any_element()
    }

    /// Modal, menú, diálogo o cuadro de orden que tapa la interacción base.
    pub(super) fn hay_modal_o_menu_abierto(&self) -> bool {
        self.dialogo_eliminar.is_some()
            || self.actualizacion.modal_actualizado.is_some()
            || self.menu_cancion.is_some()
            || self.menu_album.is_some()
            || self.menu_lista.is_some()
            || self.formulario_lista.is_some()
            || self.editor_metadatos.is_some()
            || self.fusion.is_some()
            || self.modal_elegir_letra.is_some()
            || self.atajos_modal.is_some()
            || self.info_pista_modal.is_some()
            || (self.cola_modal.is_some()
                && self.origen_panel_cola
                    == crate::ui::modales::OrigenColaPanel::Reproductor)
            || self.ajustes_modal.is_some()
            || self.bienvenida_abierta
    }

    fn vista(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let debil = cx.entity().downgrade();
        let debil_raiz = debil.clone();
        let transicionando = self
            .transicion_categoria
            .as_ref()
            .is_some_and(|t| t.activa());
        let principal = matches!(self.vista, Vista::Principal);
        let contenido = if principal || transicionando {
            crate::comps::scroll::con_sombra_superior_oculta(|| {
                self.render_vista(window, cx)
            })
        } else {
            self.render_vista(window, cx)
        };
        let contenido = self.pagina_con_transicion_categoria(contenido);
        let sombra_principal = if principal || transicionando {
            Some(crate::comps::scroll::sombra_superior_principal(
                color(crate::tema::fondo()),
                self.sombra_superior_visible_actual(),
            ))
        } else {
            None
        };
        let paleta = self.paleta_interfaz(cx);
        let usa_mica = cfg!(windows) && self.ajustes.efecto_mica;
        let fondo_cuerpo = if usa_mica {
            crate::comps::tokens::panel_traslucido(crate::tema::ALFA_VIDRIO)
        } else {
            color(panel())
        };
        let borde_tarjeta = if self.pagina_con_paleta_adaptada() {
            color(paleta.borde)
        } else {
            color(borde())
        };
        let radio = crate::tema::ajustar_a_dispositivo(
            crate::tema::RADIO_TARJETA,
            window.scale_factor() * crate::tema::escala_ui(),
        );

        let sidebar = self.render_sidebar(window, cx);
        let barra = self.render_barra_titulo(paleta, window, cx);
        let busqueda = self.render_busqueda(paleta, window, cx);
        let reproductor = self.render_barra_reproductor(window, cx);
        let foco_contenido = self.foco_area_contenido.clone();
        let foco_barra = self.foco_area_barra.clone();
        let contenido_enfocado = crate::comps::foco::modo_teclado()
            && self.foco_area_contenido.contains_focused(window, cx);

        let cuerpo = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .bg(fondo_cuerpo)
            .child(sidebar)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .min_h(px(0.0))
                    .bg(color(fondo()))
                    .rounded_tl(px(radio))
                    .rounded_bl(px(radio))
                    .overflow_hidden()
                    .border_l_1()
                    .border_color(borde_tarjeta)
                    .child(
                        div()
                            .id("area_contenido")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(0.0))
                            .track_focus(&foco_contenido)
                            .child(contenido),
                    )
                    .when_some(sombra_principal, |el, sombra| el.child(sombra))
                    .child(
                        div()
                            .id("area_barra_titulo")
                            .track_focus(&foco_barra)
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .child(barra),
                    )
                    // GPUI 0.3 solo recorta con máscaras rectangulares: las
                    // esquinas izquierdas se rematan en una capa superior con
                    // el fondo del cuerpo opaco para que ningún hijo (sombras,
                    // filas en hover, cabeceras) pinte sobre la silueta
                    // redondeada. Con Mica el cuerpo es translúcido: la máscara
                    // opaca se notaría como un cuadrado, así que se omite y las
                    // vistas evitan fondos opacos propios en la cuña.
                    .when(!usa_mica, |el| {
                        el.child(mascara_esquinas_tarjeta(radio, color(panel())))
                    })
                    // Reborde del contenido con el teclado dentro: repasa el
                    // borde izquierdo que ya tiene sin mover nada y siguiendo
                    // la curva de las esquinas izquierdas.
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded_tl(px(radio))
                            .rounded_bl(px(radio))
                            .border_l_2()
                            .border_color(color(paleta.acento))
                            .when(!contenido_enfocado, |el| el.opacity(0.0)),
                    )
                    .child(busqueda)
                    .child(reproductor),
            );

        let debil_raton_raiz = cx.entity().downgrade();
        let guarda_raiz = crate::comps::foco::guarda_raton(move |_window, cx| {
            debil_raton_raiz
                .update(cx, |this, cx| this.apagar_modo_teclado_por_raton(cx))
                .ok();
        });
        let debil_clic_busqueda = cx.entity().downgrade();
        let guarda_clic_busqueda = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let debil = debil_clic_busqueda.clone();
                window.on_mouse_event(move |evento: &MouseDownEvent, fase, window, cx| {
                    if fase == DispatchPhase::Capture
                        && matches!(evento.button, MouseButton::Left | MouseButton::Right)
                    {
                        let izquierdo = evento.button == MouseButton::Left;
                        let posicion = evento.position;
                        debil
                            .update(cx, |this, cx| {
                                this.procesar_clic_cola(posicion, window, cx);
                                if izquierdo {
                                    this.procesar_clic_busqueda(posicion, window, cx);
                                }
                            })
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .w(px(1.0))
        .h(px(1.0));
        let mut raiz = div()
            .id("raiz")
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .track_focus(&self.foco_raiz)
            .on_action(cx.listener(Self::accion_area_siguiente))
            .on_action(cx.listener(Self::accion_area_anterior))
            // Con Mica Alt el fondo de la ventana debe quedar transparente en
            // la raíz: el vidrio se pinta en el cuerpo (sidebar y barra) y el
            // renderer limpia con alfa 0, así se ve el material de Windows.
            .when(!usa_mica, |el| el.bg(color(fondo())))
            .text_color(color(texto_color()))
            .font_family(FAMILIA_UI)
            .child(guarda_raiz)
            .child(guarda_clic_busqueda)
            .child(cuerpo);

        raiz = raiz.capture_key_down(move |evento, window, cx| {
            debil_raiz
                .update(cx, |this, cx| this.manejar_tecla(evento, window, cx))
                .ok();
        });
        let debil_soltar = debil.clone();
        raiz = raiz.capture_key_up(move |evento, _window, cx| {
            debil_soltar
                .update(cx, |this, cx| this.manejar_tecla_soltar(evento, cx))
                .ok();
        });
        let debil_clic = debil.clone();
        raiz = raiz.on_mouse_down(MouseButton::Left, move |evento, window, cx| {
            let salia_teclado = crate::comps::foco::modo_teclado();
            crate::comps::foco::marcar_raton();
            crate::comps::controles::ocultar_tooltips(window, cx);
            let posicion = evento.position;
            debil_clic
                .update(cx, |this, cx| {
                    let dentro_orden = this.clic_en_orden;
                    let popup = this.bounds_popup_volumen.get();
                    let bocina = if this.estado_pantalla != EstadoPantalla::Cerrada {
                        this.bounds_bocina_pantalla.get()
                    } else {
                        this.bounds_bocina_barra.get()
                    };
                    let dentro_popup = popup.size.width > px(0.0)
                        && popup.size.height > px(0.0)
                        && popup.contains(&posicion);
                    let dentro_volumen = dentro_popup
                        || (bocina.size.width > px(0.0)
                            && bocina.size.height > px(0.0)
                            && bocina.contains(&posicion));
                    this.clic_en_orden = false;
                    this.arrastrando_volumen = dentro_popup;
                    let salir_modo = this.modo_teclado || salia_teclado;
                    this.modo_teclado = false;
                    this.volumen_popup_teclado = false;
                    if salir_modo {
                        cx.notify();
                    }
                    if this.volumen_popup_abierto && !dentro_volumen {
                        this.cerrar_popup_volumen_animado(cx);
                        this.volumen_popup_teclado = false;
                        this.arrastrando_volumen = false;
                        this.hover_panel_volumen = false;
                        this.hover_bocina = false;
                        if this.foco_volumen_carril_barra.is_focused(window)
                            || this.foco_porcentaje_volumen.is_focused(window)
                        {
                            window.focus(&this.foco_bocina_barra, cx);
                        } else if this.foco_volumen_pantalla.is_focused(window)
                            || this.foco_porcentaje_pantalla.is_focused(window)
                        {
                            window.focus(&this.foco_bocina_pantalla, cx);
                        }
                        cx.notify();
                    }
                    if this.hay_modal_o_menu_abierto() {
                        return;
                    }
                    if this.orden_abierto && !dentro_orden {
                        this.cerrar_ordenar(cx);
                        cx.notify();
                    }
                })
                .ok();
        });
        let debil_der = debil.clone();
        raiz = raiz.on_mouse_down(MouseButton::Right, move |_, window, cx| {
            crate::comps::foco::marcar_raton();
            crate::comps::controles::ocultar_tooltips(window, cx);
            debil_der
                .update(cx, |this, cx| {
                    if this.modo_teclado {
                        this.modo_teclado = false;
                        cx.notify();
                    }
                })
                .ok();
        });
        let debil_medio = debil.clone();
        raiz = raiz.on_mouse_down(MouseButton::Middle, move |_, window, cx| {
            crate::comps::foco::marcar_raton();
            crate::comps::controles::ocultar_tooltips(window, cx);
            debil_medio
                .update(cx, |this, cx| {
                    if this.modo_teclado {
                        this.modo_teclado = false;
                        cx.notify();
                    }
                })
                .ok();
        });
        let debil_atras = debil.clone();
        raiz = raiz.on_mouse_down(
            MouseButton::Navigate(gpui::NavigationDirection::Back),
            move |_, window, cx| {
                crate::comps::foco::marcar_raton();
                crate::comps::controles::ocultar_tooltips(window, cx);
                debil_atras
                    .update(cx, |this, cx| this.retroceder_con_raton(window, cx))
                    .ok();
                cx.stop_propagation();
            },
        );
        let debil_soltar_raton = debil.clone();
        raiz = raiz.on_mouse_up(MouseButton::Left, move |evento, _window, cx| {
            let posicion = evento.position;
            debil_soltar_raton
                .update(cx, |this, cx| {
                    this.arrastre_fila.take();
                    this.fantasma_fila.borrow_mut().take();
                    this.soltar_arrastre_album(cx);
                    if this.arrastrando_volumen {
                        this.arrastrando_volumen = false;
                        let popup = this.bounds_popup_volumen.get();
                        let bocina = if this.estado_pantalla != EstadoPantalla::Cerrada {
                            this.bounds_bocina_pantalla.get()
                        } else {
                            this.bounds_bocina_barra.get()
                        };
                        let dentro = popup.contains(&posicion) || bocina.contains(&posicion);
                        if this.volumen_popup_abierto
                            && !dentro
                            && this.volumen_editando.is_none()
                            && !this.volumen_popup_teclado
                        {
                            this.programar_cierre_volumen(cx);
                        }
                    }
                    cx.notify();
                })
                .ok();
        });
        let debil_arrastre = debil.clone();
        raiz = raiz.on_drag_move::<ArrastreFila>(move |evento, _window, cx| {
            let arrastre = evento.drag(cx).clone();
            let posicion = evento.event.position;
            debil_arrastre
                .update(cx, |this, cx| {
                    this.mover_arrastre_fila(arrastre, posicion, cx)
                })
                .ok();
        });
        let debil_arrastre_album = debil.clone();
        raiz = raiz.on_drag_move::<ArrastreAlbum>(move |evento, _window, cx| {
            let arrastre = evento.drag(cx).clone();
            let posicion = evento.event.position;
            debil_arrastre_album
                .update(cx, |this, cx| {
                    this.mover_arrastre_album(arrastre, posicion, cx)
                })
                .ok();
        });

        if let Some(pantalla) = self.render_pantalla_completa(window, cx) {
            raiz = raiz.child(pantalla);
        }
        if let Some(popup) = self.render_popup_ordenar(window, cx) {
            raiz = raiz.child(popup);
        }
        if let Some(menu) = self.render_menu_cancion(window, cx) {
            raiz = raiz.child(menu);
        }
        if let Some(menu) = self.render_menu_album(window, cx) {
            raiz = raiz.child(menu);
        }
        if let Some(menu) = self.render_menu_lista(window, cx) {
            raiz = raiz.child(menu);
        }
        if self
            .dialogo_eliminar
            .as_ref()
            .is_some_and(|dialogo| dialogo.foco_inicial_pendiente)
        {
            if let Some(dialogo) = self.dialogo_eliminar.as_mut() {
                let foco = dialogo.foco_cancelar.clone();
                window.focus(&foco, cx);
                dialogo.foco_inicial_pendiente = false;
            }
        }
        if let Some(dialogo) = self.dialogo_eliminar.clone() {
            let id = SharedString::from(format!("confirmacion_{}", dialogo.generacion));
            let escala = crate::comps::overlays::escala_animacion_modal(
                id.clone(),
                dialogo.cerrando,
                window,
                cx,
            );
            raiz = raiz.child(crate::tema::con_escala_uniforme(escala, || {
            let paleta = self.paleta_modal(cx);
            let scroll_confirmacion = window
                .use_keyed_state(
                    SharedString::from(format!("confirmacion_scroll_{}", dialogo.generacion)),
                    cx,
                    |_, _| gpui::ScrollHandle::new(),
                )
                .read(cx)
                .clone();
            let con_checkbox = matches!(
                &dialogo.accion,
                crate::ui::acciones::AccionConfirmacion::BorrarArchivos(_)
            );
            let debil_cancelar = debil.clone();
            let debil_confirmar = debil.clone();
            let debil_cerrar = debil.clone();
            let al_cancelar = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
                debil_cancelar
                    .update(cx, |this, cx| this.cancelar_confirmacion(cx))
                    .ok();
            };
            let al_confirmar = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
                debil_confirmar
                    .update(cx, |this, cx| this.confirmar_confirmacion(cx))
                    .ok();
            };
            let al_cerrar = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
                debil_cerrar
                    .update(cx, |this, cx| this.cancelar_confirmacion(cx))
                    .ok();
            };
            let cancelar = crate::comps::overlays::boton_cancelar(
                "confirmar_cancelar",
                dialogo.cancelar.clone(),
                Some(dialogo.foco_cancelar.clone()),
                al_cancelar,
            );
            let confirmar = crate::comps::overlays::boton_primario(
                "confirmar_aceptar",
                dialogo.confirmar.clone(),
                dialogo.destructivo,
                &paleta,
                Some(dialogo.foco_confirmar.clone()),
                al_confirmar,
            );
            let cerrar = crate::comps::overlays::boton_cerrar_modal(
                "confirmar_cerrar",
                texto(Clave::ComunCerrar),
                &paleta,
                Some(dialogo.foco_cerrar.clone()),
                al_cerrar,
            );
            let color_titulo = color(if dialogo.destructivo {
                crate::tema::peligro()
            } else {
                paleta.acento
            });
            let mut mensaje = div()
                .px(px(ESPACIO_L))
                .pb(px(ESPACIO_L))
                .flex()
                .flex_col()
                .gap(px(ESPACIO_S))
                .text_size(px(TEXTO_M))
                .text_color(color(texto_tenue()))
                .child(dialogo.descripcion.clone());
            if let Some(extra) = dialogo.extra.clone() {
                mensaje = mensaje.child(
                    div()
                        .text_size(px(TEXTO_S))
                        .text_color(color(texto_tenue()))
                        .child(extra),
                );
            }
            if con_checkbox {
                let debil_checkbox = debil.clone();
                let foco_checkbox = dialogo.foco_checkbox.clone();
                let foco_clic = foco_checkbox.clone();
                let enfocada =
                    crate::comps::foco::anillo_visible(Some(&foco_checkbox), window);
                let peligro = color(crate::tema::peligro());
                let tenue = color(texto_tenue());
                let mut fila = div()
                    .id("confirmar_borrar_permanente")
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .track_focus(&foco_checkbox)
                    .focusable()
                    .on_click(move |_, window, cx| {
                        foco_clic.focus(window, cx);
                        debil_checkbox
                            .update(cx, |this, cx| this.alternar_borrado_permanente(cx))
                            .ok();
                    })
                    .child(crate::ui::indicador::casilla_seleccion(
                        dialogo.permanente,
                        peligro,
                        tenue,
                    ))
                    .child(
                        div()
                            .text_size(px(TEXTO_M))
                            .text_color(if dialogo.permanente { peligro } else { tenue })
                            .child(texto(Clave::ConfirmarBorrarDefinitivamente)),
                    );
                if enfocada {
                    fila = fila.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
                }
                fila = fila.child(crate::comps::foco::observar_foco(foco_checkbox));
                mensaje = mensaje.child(fila);
            }
            let panel = crate::comps::overlays::panel_modal_con_acento(color_titulo)
                .w(px(430.0))
                .max_h(crate::comps::overlays::alto_modal(window, 680.0))
                .child(crate::comps::overlays::cabecera_modal(
                    crate::comps::overlays::titulo_modal(
                        dialogo.titulo.clone(),
                        color_titulo,
                    ),
                    cerrar,
                ))
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .child(
                            div()
                                .id(SharedString::from(format!(
                                    "confirmacion_scroll_{}",
                                    dialogo.generacion
                                )))
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_h(px(0.0))
                                .overflow_y_scroll()
                                .track_scroll(&scroll_confirmacion)
                                .child(mensaje),
                        )
                        .child(crate::comps::scroll::sombras_scroll_dinamicas_inset(
                            scroll_confirmacion.clone(),
                            color(panel()),
                            crate::tema::RECORTE_MODAL,
                        ))
                        .child(crate::comps::scroll::RuedaSuave::nueva(
                            SharedString::from(format!(
                                "confirmacion_rueda_{}",
                                dialogo.generacion
                            )),
                            scroll_confirmacion.clone(),
                        ))
                        .child(crate::comps::scroll::BarraScroll::vertical_con_acento(
                            SharedString::from(format!(
                                "confirmacion_barra_{}",
                                dialogo.generacion
                            )),
                            scroll_confirmacion,
                            color_titulo,
                        )),
                )
                .child(
                    crate::comps::overlays::acciones_modal()
                        .child(cancelar)
                        .child(confirmar),
                );
            crate::comps::overlays::modal_animado(
                id,
                dialogo.cerrando,
                panel,
                window,
                cx,
            )
            }));
        }
        if let Some(form) = self.render_formulario_lista(window, cx) {
            raiz = raiz.child(form);
        }
        if let Some(editor) = self.render_editor_metadatos(window, cx) {
            raiz = raiz.child(editor);
        }
        if let Some(fusion) = self.render_fusion(window, cx) {
            raiz = raiz.child(fusion);
        }
        if let Some(atajos) = self.render_atajos(window, cx) {
            raiz = raiz.child(atajos);
        }
        if let Some(info) = self.render_info_pista(window, cx) {
            raiz = raiz.child(info);
        }
        if let Some(cola) = self.render_cola_modal(window, cx) {
            raiz = raiz.child(cola);
        }
        if let Some(ajustes) = self.render_ajustes(window, cx) {
            raiz = raiz.child(ajustes);
        }
        if let Some(actualizado) = self.render_modal_actualizado(window, cx) {
            raiz = raiz.child(actualizado);
        }
        if let Some(elegir) = self.render_modal_elegir_letra(window, cx) {
            raiz = raiz.child(elegir);
        }
        for aviso in self.render_avisos(paleta, debil.clone()) {
            raiz = raiz.child(aviso);
        }
        raiz.into_any_element()
    }
}

impl Render for Raiz {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Si un control apagó el modo teclado con `marcar_raton` (rueda,
        // sliders, botones), la ventana lo refleja en este frame.
        if self.modo_teclado && !crate::comps::foco::modo_teclado() {
            self.modo_teclado = false;
            self.album_foco_accion = None;
            self.cursor_lista = None;
        }
        if !self.modo_teclado {
            self.album_foco_accion = None;
        }
        crate::comps::foco::fijar_modo(self.modo_teclado);
        self.aplicar_foco_acciones_contenido(window, cx);
        // Sin modo teclado el ratón sigue a la vista aunque se pulse `Espacio`
        // (o se escriba): GPUI no debe ocultar el puntero por teclear.
        cx.set_cursor_hide_mode(crate::comps::foco::modo_cursor_teclado(self.modo_teclado));
        let bloqueo_rueda = self.bienvenida_abierta
            || self.dialogo_eliminar.is_some()
            || self.actualizacion.modal_actualizado.is_some()
            || self.modal_elegir_letra.is_some()
            || self.atajos_modal.is_some()
            || self.info_pista_modal.is_some()
            || (self.cola_modal.is_some()
                && self.origen_panel_cola
                    == crate::ui::modales::OrigenColaPanel::Reproductor)
            || self.ajustes_modal.is_some()
            || self.formulario_lista.is_some()
            || self.editor_metadatos.is_some()
            || self.fusion.is_some()
            || self.menu_cancion.is_some()
            || self.menu_album.is_some()
            || self.menu_lista.is_some()
            || self.orden_abierto;
        let excluida = if self.volumen_popup_abierto {
            let rail = self.bounds_volumen.get();
            let popup = self.bounds_popup_volumen.get();
            let rail_valido = rail.size.width > px(0.0) && rail.size.height > px(0.0);
            let popup_valido = popup.size.width > px(0.0) && popup.size.height > px(0.0);
            if popup_valido {
                Some(popup)
            } else if rail_valido {
                Some(rail)
            } else {
                None
            }
        } else {
            None
        };
        crate::comps::scroll::fijar_rueda_excluida(excluida);
        crate::comps::scroll::fijar_bloqueo_rueda(bloqueo_rueda);
        self.ventana_visible = window.is_visible();
        if self.bienvenida_abierta {
            let barra =
                self.render_barra_titulo(crate::paleta_album::PaletaAlbum::del_tema(), window, cx);
            let contenido = self.render_bienvenida(window, cx);
            let mut raiz = div()
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .bg(color(fondo()))
                .text_color(color(texto_color()))
                .font_family(FAMILIA_UI)
                .child(barra)
                .child(
                    div()
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(contenido),
                );
            if let Some(overlay) =
                self.render_desplegable_idioma_overlay(
                    true,
                    cx.entity().downgrade(),
                    window,
                    cx,
                    &crate::paleta_album::PaletaAlbum::del_tema(),
                )
            {
                raiz = raiz.child(overlay);
            }
            return gpui::image_cache(self.cache_caratulas.clone())
                .size_full()
                .child(raiz)
                .into_any_element();
        }
        let hwnd = if window.is_visible() && self.mini_handle.is_none() {
            crate::utils::ventana::identificador_nativo(window)
        } else {
            None
        };
        self.asegurar_sistemas(hwnd, true, cx);
        let contenido = self.vista(window, cx);
        gpui::image_cache(self.cache_caratulas.clone())
            .size_full()
            .child(contenido)
            .into_any_element()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FinalPista {
    Repetir,
    Avanzar,
    Detener,
}

/// Periodo del reloj de reproducción: ~30 fps solo si suena y la ventana se ve.
fn periodo_reloj(sonando: bool, visible: bool) -> u64 {
    if sonando && visible {
        MS_RELOJ_SONANDO
    } else {
        MS_RELOJ_PAUSA
    }
}

fn decidir_final_pista(
    repetir_actual: bool,
    bucle: bool,
    hay_siguiente: bool,
    varias_pistas: bool,
) -> FinalPista {
    if repetir_actual {
        FinalPista::Repetir
    } else if varias_pistas && (hay_siguiente || bucle) {
        FinalPista::Avanzar
    } else {
        FinalPista::Detener
    }
}

/// Índice de la sección siguiente/anterior con ciclo. Sin sección activa,
/// `Tab` empieza por el sidebar y `Shift+Tab` por el reproductor.
fn alternar_indice_seccion(actual: Option<usize>, atras: bool) -> usize {
    let total = SeccionFoco::TODAS.len();
    let base = actual.unwrap_or(if atras { 0 } else { total - 1 });
    if atras {
        (base + total - 1) % total
    } else {
        (base + 1) % total
    }
}

/// `Tab` puro enciende el modo teclado: no cuentan las combinaciones con
/// `Ctrl`/`Alt`/Windows, ni dentro de un campo de texto, ni si ya está activo.
fn debe_activar_modo_teclado(
    clave: &str,
    mods: gpui::Modifiers,
    ya_activo: bool,
    en_campo_texto: bool,
) -> bool {
    clave == "tab"
        && !mods.control
        && !mods.alt
        && !mods.platform
        && !ya_activo
        && !en_campo_texto
}

/// Índice siguiente/anterior dentro de una sección con ciclo.
fn mover_indice_seccion(actual: Option<usize>, total: usize, atras: bool) -> usize {
    if total == 0 {
        return 0;
    }
    match actual {
        Some(indice) if atras => (indice + total - 1) % total,
        Some(indice) => (indice + 1) % total,
        None if atras => total - 1,
        None => 0,
    }
}

/// Botones de acción del detalle de álbum: la estrella sobre la carátula solo
/// cuenta cuando hay carátula.
fn acciones_album_detalle(pistas: usize, tiene_caratula: bool) -> usize {
    let base = if pistas > 2 { 3 } else { 2 };
    base + usize::from(tiene_caratula)
}

fn mover_indice_accion(actual: usize, cantidad: usize, clave: &str) -> Option<usize> {
    if cantidad == 0 {
        return None;
    }
    let actual = actual.min(cantidad - 1);
    match clave {
        "left" => Some(actual.saturating_sub(1)),
        "right" => Some((actual + 1).min(cantidad - 1)),
        "up" | "pageup" => Some(actual),
        "home" => Some(0),
        "end" => Some(cantidad - 1),
        _ => None,
    }
}

/// Remata las esquinas izquierdas de la tarjeta con el fondo del cuerpo.
///
/// Cada cuña es el cuadrado de la esquina menos el cuarto de círculo del
/// radio; se pinta encima del contenido para que las sombras, filas o
/// cabeceras no dejen esquinas rectas al cambiar de vista.
fn mascara_esquinas_tarjeta(radio: f32, fondo: Hsla) -> AnyElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ox = bounds.origin.x;
            let oy = bounds.origin.y;
            let oy_b = bounds.origin.y + bounds.size.height;
            let r = px(radio);
            let k = px(radio * 0.552_284_75);
            // Superior izquierda: (0,0) → (r,0) → arco → (0,r).
            let mut sup = gpui::PathBuilder::fill();
            sup.move_to(point(ox, oy));
            sup.line_to(point(ox + r, oy));
            sup.cubic_bezier_to(
                point(ox, oy + r),
                point(ox + r - k, oy),
                point(ox, oy + r - k),
            );
            sup.line_to(point(ox, oy));
            // Inferior izquierda: (0,abajo) → (r,abajo) → arco → (0,abajo-r).
            let mut inf = gpui::PathBuilder::fill();
            inf.move_to(point(ox, oy_b));
            inf.line_to(point(ox + r, oy_b));
            inf.cubic_bezier_to(
                point(ox, oy_b - r),
                point(ox + r - k, oy_b),
                point(ox, oy_b - r + k),
            );
            inf.line_to(point(ox, oy_b));
            if let Ok(path) = sup.build() {
                window.paint_path(path, fondo);
            }
            if let Ok(path) = inf.build() {
                window.paint_path(path, fondo);
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// Siguiente posición del cursor de la cola; al entrar por primera vez lo pone
/// en la pista en curso.
fn mover_cursor_cola(
    clave: &str,
    cursor: Option<usize>,
    indice_actual: Option<usize>,
    total: usize,
) -> Option<usize> {
    if total == 0 {
        return None;
    }
    let Some(actual) = cursor else {
        return Some(indice_actual.unwrap_or(0).min(total - 1));
    };
    if !matches!(
        clave,
        "up" | "down" | "home" | "end" | "pageup" | "pagedown"
    ) {
        return None;
    }
    let actual = actual.min(total - 1);
    crate::ui::seleccion::mover_cursor(clave, Some(actual), total, 1, false)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_cursor_de_la_cola_entra_por_la_pista_actual_y_se_acota() {
        assert_eq!(mover_cursor_cola("down", None, Some(3), 5), Some(3));
        assert_eq!(mover_cursor_cola("down", None, None, 5), Some(0));
        assert_eq!(mover_cursor_cola("down", Some(3), Some(3), 5), Some(4));
        assert_eq!(mover_cursor_cola("end", Some(0), Some(0), 5), Some(4));
        assert_eq!(mover_cursor_cola("down", None, Some(0), 0), None);
        assert_eq!(mover_cursor_cola("tab", Some(1), Some(1), 5), None);
    }

    #[test]
    fn la_direccion_de_categoria_sigue_el_orden_del_sidebar() {
        assert_eq!(
            direccion_categoria(CategoriaColeccion::Albumes, CategoriaColeccion::Canciones),
            1.0
        );
        assert_eq!(
            direccion_categoria(CategoriaColeccion::Listas, CategoriaColeccion::Artistas),
            -1.0
        );
        assert_eq!(
            direccion_categoria(CategoriaColeccion::Favoritos, CategoriaColeccion::Favoritos),
            1.0
        );
    }

    #[test]
    fn la_salida_de_categoria_termina_el_velo_antes_de_cambiar_de_pagina() {
        let t0 = Instant::now();
        let tema = PaletaAlbum::del_tema();
        let mut t = TransicionCategoria::estable().salida_desde(
            CategoriaColeccion::Canciones,
            1.0,
            t0,
            tema,
            true,
        );
        let mitad = t0 + Duration::from_millis(MS_SALIDA_CATEGORIA / 2);
        assert_eq!(t.avanzar(mitad, false), None);
        assert!(t.en_salida());
        assert!(t.velo > 0.0 && t.velo < 1.0);
        assert!(t.offset < 0.0 && t.offset > -DESPLAZAMIENTO_CATEGORIA);
        assert_eq!(t.destino, Some(CategoriaColeccion::Canciones));
        assert_eq!(t.mezcla_paleta, 0.0);

        let fin = t0 + Duration::from_millis(MS_SALIDA_CATEGORIA);
        assert_eq!(t.avanzar(fin, false), Some(CategoriaColeccion::Canciones));
        assert_eq!(t.destino, None);
        assert_eq!(t.velo, 1.0);
        assert_eq!(t.offset, DESPLAZAMIENTO_CATEGORIA);
        assert_eq!(t.mezcla_paleta, 0.0);

        let media_entrada = fin + Duration::from_millis(MS_ENTRADA_CATEGORIA / 2);
        assert_eq!(t.avanzar(media_entrada, false), None);
        assert!(t.mezcla_paleta > 0.0 && t.mezcla_paleta < 1.0);
        assert!(t.offset > 0.0 && t.offset < DESPLAZAMIENTO_CATEGORIA);

        let fin_entrada = fin + Duration::from_millis(MS_ENTRADA_CATEGORIA);
        assert_eq!(t.avanzar(fin_entrada, false), None);
        assert!(!t.activa());
        assert_eq!(t.velo, 0.0);
        assert_eq!(t.offset, 0.0);
        assert_eq!(t.mezcla_paleta, 1.0);
        assert!(t.paleta_desde.is_none());
    }

    #[test]
    fn la_transicion_de_categoria_conserva_el_velo_al_interrumpirse() {
        let t0 = Instant::now();
        let tema = PaletaAlbum::del_tema();
        let mut t = TransicionCategoria::estable().salida_desde(
            CategoriaColeccion::Canciones,
            1.0,
            t0,
            tema,
            true,
        );
        let mitad = t0 + Duration::from_millis(MS_SALIDA_CATEGORIA / 2);
        t.avanzar(mitad, false);
        let velo = t.velo;
        let offset = t.offset;
        let mut inversa = t.salida_desde(
            CategoriaColeccion::Artistas,
            -1.0,
            mitad,
            tema,
            true,
        );
        assert_eq!(inversa.velo, velo);
        assert_eq!(inversa.offset, offset);
        assert!(inversa.sombra_desde);
        assert_eq!(
            inversa.avanzar(mitad, true),
            Some(CategoriaColeccion::Artistas)
        );
        assert!(!inversa.activa());
        assert_eq!(inversa.velo, 0.0);
        assert_eq!(inversa.offset, 0.0);
    }

    #[test]
    fn el_reloj_no_pide_frames_en_pausa_ni_oculta() {
        assert_eq!(periodo_reloj(true, true), MS_RELOJ_SONANDO);
        assert_eq!(periodo_reloj(true, false), MS_RELOJ_PAUSA);
        assert_eq!(periodo_reloj(false, true), MS_RELOJ_PAUSA);
        assert_eq!(periodo_reloj(false, false), MS_RELOJ_PAUSA);
    }

    #[test]
    fn el_fundido_de_albumes_cambia_columnas_solo_en_opacidad_cero() {
        let salida = crate::tema::MS_FUNDIDO_REJILLA_SALIDA as f32 / 1000.0;
        let entrada = crate::tema::MS_FUNDIDO_REJILLA_ENTRADA as f32 / 1000.0;
        let mut fundido = FundidoRejillaAlbumes::nueva();
        assert!(!fundido.sincronizar(3, 100, false));
        assert_eq!(fundido.columnas_pintadas(), 3);
        assert!(fundido.interactiva());
        assert_eq!(fundido.opacidad, 1.0);

        assert!(fundido.sincronizar(4, 100, false));
        assert!(!fundido.interactiva());
        assert_eq!(fundido.columnas_pintadas(), 3);
        assert!(fundido.avanzar(salida * 0.5));
        assert_eq!(fundido.columnas_pintadas(), 3);
        assert!(fundido.opacidad > 0.0 && fundido.opacidad < 1.0);
        assert!(fundido.avanzar(salida * 0.5));
        assert_eq!(fundido.columnas_pintadas(), 4);
        assert_eq!(fundido.opacidad, 0.0);
        assert_eq!(fundido.fase, FaseFundidoRejillaAlbumes::Entrando);

        assert!(fundido.avanzar(entrada * 0.5));
        assert!(fundido.opacidad > 0.0 && fundido.opacidad < 1.0);
        assert!(!fundido.avanzar(entrada * 0.5));
        assert_eq!(fundido.opacidad, 1.0);
        assert!(fundido.interactiva());
    }

    #[test]
    fn el_fundido_de_albumes_coalesce_resize_rapido() {
        let salida = crate::tema::MS_FUNDIDO_REJILLA_SALIDA as f32 / 1000.0;
        let mut fundido = FundidoRejillaAlbumes::nueva();
        assert!(!fundido.sincronizar(3, 100, false));
        assert!(fundido.sincronizar(4, 100, false));
        assert!(fundido.avanzar(salida * 0.25));
        assert!(!fundido.sincronizar(5, 100, false));
        assert_eq!(fundido.columnas_pintadas(), 3);
        assert!(fundido.avanzar(salida));
        assert_eq!(fundido.columnas_pintadas(), 5);
        assert_eq!(fundido.fase, FaseFundidoRejillaAlbumes::Entrando);
    }

    #[test]
    fn el_fundido_de_albumes_reinicia_salida_si_cambia_al_entrar() {
        let salida = crate::tema::MS_FUNDIDO_REJILLA_SALIDA as f32 / 1000.0;
        let entrada = crate::tema::MS_FUNDIDO_REJILLA_ENTRADA as f32 / 1000.0;
        let mut fundido = FundidoRejillaAlbumes::nueva();
        assert!(!fundido.sincronizar(3, 100, false));
        assert!(fundido.sincronizar(4, 100, false));
        assert!(fundido.avanzar(salida));
        assert!(fundido.avanzar(entrada * 0.5));
        let opacidad_media = fundido.opacidad;
        assert!(opacidad_media > 0.0);
        assert!(fundido.sincronizar(5, 100, false));
        assert_eq!(fundido.fase, FaseFundidoRejillaAlbumes::Saliendo);
        assert_eq!(fundido.columnas_pintadas(), 4);
        assert_eq!(fundido.opacidad, opacidad_media);
        assert!(fundido.avanzar(salida));
        assert_eq!(fundido.columnas_pintadas(), 5);
        assert_eq!(fundido.opacidad, 0.0);
    }

    #[test]
    fn el_fundido_de_albumes_respeta_movimiento_reducido() {
        let mut fundido = FundidoRejillaAlbumes::nueva();
        assert!(!fundido.sincronizar(3, 100, false));
        assert!(!fundido.sincronizar(4, 100, true));
        assert_eq!(fundido.columnas_pintadas(), 4);
        assert_eq!(fundido.opacidad, 1.0);
        assert!(fundido.interactiva());
    }

    #[test]
    fn el_fundido_de_albumes_no_parpadea_si_no_cambian_las_filas() {
        let mut fundido = FundidoRejillaAlbumes::nueva();
        assert!(!fundido.sincronizar(3, 3, false));
        assert!(!fundido.sincronizar(4, 3, false));
        assert_eq!(fundido.columnas_pintadas(), 4);
        assert_eq!(fundido.opacidad, 1.0);
        assert!(fundido.interactiva());
        assert!(!fundido.sincronizar(6, 3, false));
        assert_eq!(fundido.columnas_pintadas(), 6);
        assert!(fundido.sincronizar(2, 5, false));
        assert!(!fundido.interactiva());
    }

    #[test]
    fn decide_el_final_de_la_pista() {
        assert_eq!(
            decidir_final_pista(true, false, false, false),
            FinalPista::Repetir
        );
        assert_eq!(
            decidir_final_pista(false, true, false, true),
            FinalPista::Avanzar
        );
        assert_eq!(
            decidir_final_pista(false, false, false, true),
            FinalPista::Detener
        );
        assert_eq!(
            decidir_final_pista(false, true, false, false),
            FinalPista::Detener
        );
    }

    #[test]
    fn el_primer_tab_puro_activa_el_modo_teclado() {
        use gpui::Modifiers;
        let base = Modifiers::default();
        assert!(debe_activar_modo_teclado("tab", base, false, false));
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        assert!(debe_activar_modo_teclado("tab", shift, false, false));
        for mods in [
            Modifiers {
                control: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                platform: true,
                ..Default::default()
            },
        ] {
            assert!(!debe_activar_modo_teclado("tab", mods, false, false));
        }
        assert!(!debe_activar_modo_teclado("tab", base, false, true));
        assert!(!debe_activar_modo_teclado("tab", base, true, false));
        assert!(!debe_activar_modo_teclado("enter", base, false, false));
    }

    #[test]
    fn tab_recorre_las_secciones_y_las_flechas_su_seccion() {
        // Sin foco, adelante entra por el sidebar y atrás por el reproductor.
        assert_eq!(alternar_indice_seccion(None, false), 0);
        assert_eq!(alternar_indice_seccion(None, true), 3);
        assert_eq!(alternar_indice_seccion(Some(0), false), 1);
        assert_eq!(alternar_indice_seccion(Some(0), true), 3);
        assert_eq!(alternar_indice_seccion(Some(3), false), 0);

        // Dentro de una sección se recorre en ciclo.
        assert_eq!(mover_indice_seccion(None, 4, false), 0);
        assert_eq!(mover_indice_seccion(None, 4, true), 3);
        assert_eq!(mover_indice_seccion(Some(3), 4, false), 0);
        assert_eq!(mover_indice_seccion(Some(0), 4, true), 3);
        assert_eq!(mover_indice_seccion(Some(0), 0, false), 0);
    }

    #[test]
    fn el_detalle_de_album_suma_la_estrella_solo_con_caratula() {
        assert_eq!(acciones_album_detalle(5, true), 4);
        assert_eq!(acciones_album_detalle(2, true), 3);
        assert_eq!(acciones_album_detalle(5, false), 3);
        assert_eq!(acciones_album_detalle(2, false), 2);
    }

    #[test]
    fn las_acciones_del_contenido_se_recorren_en_horizontal() {
        assert_eq!(mover_indice_accion(0, 3, "left"), Some(0));
        assert_eq!(mover_indice_accion(0, 3, "right"), Some(1));
        assert_eq!(mover_indice_accion(1, 3, "right"), Some(2));
        assert_eq!(mover_indice_accion(2, 3, "right"), Some(2));
        assert_eq!(mover_indice_accion(2, 3, "left"), Some(1));
        assert_eq!(mover_indice_accion(1, 4, "home"), Some(0));
        assert_eq!(mover_indice_accion(1, 4, "end"), Some(3));
        assert_eq!(mover_indice_accion(1, 4, "up"), Some(1));
        assert_eq!(mover_indice_accion(1, 4, "down"), None);
        assert_eq!(mover_indice_accion(0, 0, "right"), None);
    }
}


