//! Modal de ajustes.

use crate::tema::{
    ALTO_ISO_CREDITOS, ALTO_TITULO_PARALLAX, ANCHO_ISO_CREDITOS, ANCHO_SELECTOR_BUSQUEDA,
    ICONO_L, ICONO_M, ICONO_S, LADO_BOTON_QUITAR, RADIO_GRUPO_AJUSTES, RADIO_SEGMENTO,
    RADIO_SEGMENTO_ACTIVO, TEXTO_L, TEXTO_M, TEXTO_S,
};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ClickEvent, Context, Div,
    FocusHandle, Font, FontStyle, Hsla, IntoElement, MouseButton, ParentElement, Pixels,
    SharedString, Stateful, Styled, TextRun, Window, canvas, div, ease_out_quint, svg,
};
use crate::comps::tokens::px;
use crate::ajustes::{
    self, Ajustes, CategoriaColeccion, EscalaInterfaz, IdiomaPreferido, ModoColores,
    TemaAplicacion,
};
use crate::coleccion::escaner;
use crate::comps::controles::{BotonRetro, ColoresBoton, Interruptor, TamanoBoton};
use crate::comps::deslizador::Deslizador;
use crate::comps::pestanas::{BarraPestanas, Pestana};
use crate::ui::actualizacion::FaseActualizacion;
use crate::comps::overlays::{
    CajaDespliegue, EsquinaDespliegue, acciones_modal, alto_modal, boton_cancelar,
    boton_cerrar_modal, boton_primario, cabecera_modal, caja_cierre_modal,
    espera_animacion_modal, espera_cierre_menu, modal_animado, mover_seleccion,
    panel_desplegable, panel_modal_con_acento, titulo_modal, TituloParallax,
};
use crate::comps::scroll::{
    BarraScroll, RuedaSuave, muestreo_scroll, sombras_scroll_dinamicas_inset,
};
use crate::comps::tokens::{a_diseno, familia_titulo, familia_ui, sombra_menu};
use crate::ui::raiz::{EstadoCarga, EventoEscaneo, MS_LOTE_ESCANEO, Raiz};
use crate::ui::tema::color;
use crate::idioma::{self, Clave, texto as cadena, texto_con};
use crate::utils::formatear::duracion_escaneo;
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_CARPETA, RUTA_ICONO_CORA, RUTA_ICONO_ENLACE,
    RUTA_ICONO_FLECHA_ABAJO, RUTA_ICONO_GUARDAR, RUTA_ICONO_MAS, RUTA_ICONO_QUITAR,
    RUTA_ICONO_SELECCIONAR_LLENO, RUTA_ICONO_TRADUCIR, RUTA_ISO_BRILLO, RUTA_ISO_CINTA,
    RUTA_ISO_FONDO,
};
use crate::tema::{
    acento as acento_tema, borde as borde_tema, panel as panel_tema, panel_alt as panel_alt_tema,
    peligro as peligro_tema, texto as texto_tema, texto_tenue as texto_tenue_tema,
};

/// Alto de cada fila del grupo de áreas de color (el despliegue mide su alto).
const ALTO_FILA_AREA: f32 = 36.0;
/// Relleno interior de los grupos segmentados de Ajustes.
const RELLENO_GRUPO_AJUSTES: f32 = 3.0;
const ALTO_TARJETAS: f32 = 4.0 * ALTO_FILA_AREA + 4.0;
/// Duración del despliegue y la contracción del grupo de tarjetas.
const MS_TARJETAS: u64 = 200;

const ENLACE_WEB: &str = "https://yizjak.com";
const ENLACE_PRIVACIDAD: &str = "http://yizjak.com/retroly_doc";

/// Medidas de los desplegables de Ajustes.
const MARGEN_PANEL_DESPLEGABLE: f32 = ESPACIO_S;
const PADDING_LATERAL_OPCION: f32 = ESPACIO_S;
const PADDING_PANEL_DESPLEGABLE: f32 = ESPACIO_S;
const PADDING_TRIGGER_DESPLEGABLE: f32 = ESPACIO_M;
const ANCHO_FLECHA_DESPLEGABLE: f32 = ICONO_M;
const SEPARACION_TRIGGER_DESPLEGABLE: f32 = ESPACIO_S;
const BORDE_DESPLEGABLE: f32 = 2.0;
pub(super) const ETIQUETAS_IDIOMA: [&str; 4] = ["Auto", "Español", "English", "中文"];

/// Ancho real del texto de una opción del desplegable (fuente UI, `TEXTO_M`).
fn ancho_texto_desplegable(texto: &str, window: &Window) -> f32 {
    let run = TextRun {
        len: texto.len(),
        font: Font {
            family: familia_ui(),
            features: Default::default(),
            fallbacks: None,
            weight: gpui::FontWeight::MEDIUM,
            style: FontStyle::default(),
        },
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let layout = window.text_system().layout_line(
        texto,
        px(TEXTO_M),
        std::slice::from_ref(&run),
        None,
    );
    a_diseno(f32::from(layout.width))
}

/// Texto más ancho entre las opciones del desplegable.
fn ancho_maximo_opciones(campo: DesplegableAjustes, window: &Window) -> f32 {
    campo
        .etiquetas()
        .iter()
        .map(|etiqueta| ancho_texto_desplegable(etiqueta, window))
        .fold(0.0f32, f32::max)
}

/// Ancho común de los disparadores: cabe la opción más larga de cualquiera
/// de los desplegables, la flecha y los rellenos.
pub(super) fn ancho_trigger_desplegable(window: &Window) -> f32 {
    let texto = [DesplegableAjustes::Idioma, DesplegableAjustes::Categoria]
        .into_iter()
        .map(|campo| ancho_maximo_opciones(campo, window))
        .fold(0.0f32, f32::max);
    texto
        + PADDING_TRIGGER_DESPLEGABLE * 2.0
        + ANCHO_FLECHA_DESPLEGABLE
        + SEPARACION_TRIGGER_DESPLEGABLE
        + BORDE_DESPLEGABLE
}

/// Ancho del panel abierto: lo que necesita el texto más largo más el check,
/// con el mínimo de la caja de búsqueda.
fn ancho_panel_desplegable(campo: DesplegableAjustes, window: &Window) -> f32 {
    let necesario = ancho_maximo_opciones(campo, window)
        + PADDING_LATERAL_OPCION * 2.0
        + ANCHO_FLECHA_DESPLEGABLE
        + SEPARACION_TRIGGER_DESPLEGABLE
        + PADDING_PANEL_DESPLEGABLE * 2.0
        + BORDE_DESPLEGABLE * 3.0
        + ESPACIO_S;
    necesario.max(ANCHO_SELECTOR_BUSQUEDA)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PestanaAjustes {
    General,
    Reproductor,
    Carpetas,
    App,
}

#[derive(Debug, Clone)]
pub(super) enum SiguienteDialogoAjustes {
    Resetear,
    SinCarpetas,
}

#[derive(Debug, Clone)]
pub(super) enum DialogoAjustes {
    Respaldo {
        respaldos: Vec<(String, Vec<PathBuf>)>,
        siguiente: SiguienteDialogoAjustes,
    },
    ConfirmarReset {
        con_riesgo: bool,
    },
    ConfirmarSinCarpetas,
    ConfirmarCache,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum FaseCintaIso {
    #[default]
    Visible,
    Ocultando,
    Oculta,
    Mostrando,
}

/// Duración del fundido de la cinta del isotipo (ida y vuelta).
pub(super) const MS_FUNDIDO_CINTA_ISO: u64 = 250;
/// Tiempo que la cinta permanece oculta entre el fundido de salida y el de entrada.
pub(super) const MS_CINTA_ISO_OCULTA: u64 = 1000;
/// Margen para que la animación termine antes de cambiar de fase.
pub(super) const MS_MARGEN_FASE_CINTA_ISO: u64 = 30;

/// Siguiente paso de la máquina de estados de la cinta: fase y espera en ms.
pub(super) fn siguiente_fase_cinta_iso(
    fase: FaseCintaIso,
) -> Option<(FaseCintaIso, u64)> {
    match fase {
        FaseCintaIso::Visible => None,
        FaseCintaIso::Ocultando => {
            Some((FaseCintaIso::Oculta, MS_FUNDIDO_CINTA_ISO + MS_MARGEN_FASE_CINTA_ISO))
        }
        FaseCintaIso::Oculta => Some((FaseCintaIso::Mostrando, MS_CINTA_ISO_OCULTA)),
        FaseCintaIso::Mostrando => {
            Some((FaseCintaIso::Visible, MS_FUNDIDO_CINTA_ISO + MS_MARGEN_FASE_CINTA_ISO))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DesplegableAjustes {
    Idioma,
    Categoria,
}

impl DesplegableAjustes {
    /// Número de opciones del desplegable (para la navegación con teclado).
    pub(super) fn opciones(self) -> usize {
        match self {
            Self::Idioma => ETIQUETAS_IDIOMA.len(),
            Self::Categoria => 6,
        }
    }

    /// Etiquetas visibles de las opciones, en el orden del índice.
    fn etiquetas(self) -> Vec<SharedString> {
        match self {
            Self::Idioma => ETIQUETAS_IDIOMA
                .into_iter()
                .map(SharedString::from)
                .collect(),
            Self::Categoria => [
                Clave::CategoriaInicio,
                Clave::CategoriaAlbumes,
                Clave::CategoriaCanciones,
                Clave::CategoriaArtistas,
                Clave::CategoriaFavoritos,
                Clave::CategoriaListas,
            ]
            .into_iter()
            .map(|clave| SharedString::from(cadena(clave)))
            .collect(),
        }
    }
}

/// Índice de la opción que corresponde al idioma guardado.
pub(super) fn indice_idioma(valor: IdiomaPreferido) -> usize {
    match valor {
        IdiomaPreferido::Auto => 0,
        IdiomaPreferido::Espanol => 1,
        IdiomaPreferido::Ingles => 2,
        IdiomaPreferido::Chino => 3,
    }
}

/// Idioma correspondiente a una opción del desplegable (acotado al rango).
pub(super) fn idioma_desde_indice(indice: usize) -> IdiomaPreferido {
    [
        IdiomaPreferido::Auto,
        IdiomaPreferido::Espanol,
        IdiomaPreferido::Ingles,
        IdiomaPreferido::Chino,
    ][indice.min(ETIQUETAS_IDIOMA.len() - 1)]
}

/// Índice de la opción que corresponde a la categoría inicial guardada.
fn indice_categoria(valor: CategoriaColeccion) -> usize {
    match valor {
        CategoriaColeccion::Inicio => 0,
        CategoriaColeccion::Albumes => 1,
        CategoriaColeccion::Canciones => 2,
        CategoriaColeccion::Artistas => 3,
        CategoriaColeccion::Favoritos => 4,
        CategoriaColeccion::Listas => 5,
        CategoriaColeccion::ColaActual => 0,
    }
}

/// Categoría correspondiente a una opción del desplegable (acotada al rango).
fn categoria_desde_indice(indice: usize) -> CategoriaColeccion {
    [
        CategoriaColeccion::Inicio,
        CategoriaColeccion::Albumes,
        CategoriaColeccion::Canciones,
        CategoriaColeccion::Artistas,
        CategoriaColeccion::Favoritos,
        CategoriaColeccion::Listas,
    ][indice.min(5)]
}

/// Aplica la opción elegida a los ajustes en memoria.
fn aplicar_opcion_desplegable(
    ajustes: &mut Ajustes,
    campo: DesplegableAjustes,
    indice: usize,
) {
    match campo {
        DesplegableAjustes::Idioma => ajustes.idioma = idioma_desde_indice(indice),
        DesplegableAjustes::Categoria => {
            ajustes.categoria_inicial = categoria_desde_indice(indice)
        }
    }
}

/// Escala correspondiente al paso más cercano a una fracción `0..=1`.
fn escala_desde_fraccion(fraccion: f32) -> EscalaInterfaz {
    let pasos = EscalaInterfaz::TODAS.len();
    let indice = (fraccion.clamp(0.0, 1.0) * (pasos - 1) as f32).round() as usize;
    EscalaInterfaz::desde_indice(indice)
}

pub(super) struct EstadoAjustes {
    pub pestana: PestanaAjustes,
    pub carpetas_borrador: Vec<PathBuf>,
    pub nivel_colores: ModoColores,
    pub escala_previa: Option<EscalaInterfaz>,
    pub dialogo: Option<DialogoAjustes>,
    pub scroll: gpui::ScrollHandle,
    pub scroll_pestanas: gpui::ScrollHandle,
    pub foco_panel: FocusHandle,
    pub foco_cerrar: FocusHandle,
    pub foco_general: FocusHandle,
    pub foco_reproductor: FocusHandle,
    pub foco_carpetas: FocusHandle,
    pub foco_app: FocusHandle,
    pub focos_tema: [FocusHandle; 3],
    pub foco_escala: FocusHandle,
    pub foco_idioma: FocusHandle,
    pub focos_idioma_opcion: [FocusHandle; 4],
    pub foco_categoria: FocusHandle,
    pub focos_categoria_opcion: [FocusHandle; 6],
    pub bounds_idioma: Rc<Cell<Bounds<Pixels>>>,
    pub bounds_categoria: Rc<Cell<Bounds<Pixels>>>,
    pub bounds_escala: Rc<Cell<Bounds<Pixels>>>,
    pub desplegable_abierto: Option<DesplegableAjustes>,
    pub desplegable_resaltado: usize,
    pub desplegable_cerrando: bool,
    pub desplegable_generacion: u64,
    pub foco_detectar: FocusHandle,
    pub foco_reindexar: FocusHandle,
    pub foco_resplandor: FocusHandle,
    pub foco_pildora_barra: FocusHandle,
    pub foco_pildora_casetera: FocusHandle,
    pub foco_desenfoque: FocusHandle,
    pub foco_bobinas: FocusHandle,
    pub foco_mica: FocusHandle,
    pub foco_asociar_interruptor: FocusHandle,
    pub foco_asociar: FocusHandle,
    pub focos_nivel: [FocusHandle; 3],
    pub focos_areas: [FocusHandle; 4],
    pub focos_carpetas: [FocusHandle; ajustes::MAX_CARPETAS],
    pub focos_carpeta_quitar: [FocusHandle; ajustes::MAX_CARPETAS],
    pub foco_cache: FocusHandle,
    pub foco_restablecer: FocusHandle,
    pub foco_resetear: FocusHandle,
    pub foco_autoactualizar: FocusHandle,
    pub foco_buscar_actualizacion: FocusHandle,
    pub foco_detener_actualizaciones: FocusHandle,
    pub foco_agregar: FocusHandle,
    pub foco_defecto: FocusHandle,
    pub foco_aplicar: FocusHandle,
    pub foco_cancelar: FocusHandle,
    pub foco_enlaces: [FocusHandle; 2],
    pub foco_dialogo_cancelar: FocusHandle,
    pub foco_dialogo_confirmar: FocusHandle,
    pub foco_dialogo_cerrar: FocusHandle,
    pub titulo_parallax: TituloParallax,
    /// Generación de la animación de alto de las tarjetas de áreas; 0 = sin animar.
    pub generacion_tarjetas: u64,
    pub foco_inicial_pendiente: bool,
    pub foco_previo: Option<FocusHandle>,
    pub escaneando: bool,
    pub cerrando: bool,
    pub generacion: u64,
}

impl EstadoAjustes {
    fn nuevo(ajustes: &Ajustes, generacion: u64, cx: &mut Context<Raiz>) -> Self {
        let tab = || cx.focus_handle().tab_stop(true);
        Self {
            pestana: PestanaAjustes::General,
            carpetas_borrador: ajustes.carpetas(),
            nivel_colores: ajustes.modo_colores(),
            escala_previa: None,
            dialogo: None,
            scroll: gpui::ScrollHandle::new(),
            scroll_pestanas: gpui::ScrollHandle::new(),
            foco_panel: cx.focus_handle(),
            foco_cerrar: tab(),
            foco_general: tab(),
            foco_reproductor: tab(),
            foco_carpetas: tab(),
            foco_app: tab(),
            focos_tema: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            foco_escala: tab(),
            foco_idioma: tab(),
            focos_idioma_opcion: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            foco_categoria: tab(),
            focos_categoria_opcion: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            bounds_idioma: Rc::new(Cell::new(Bounds::default())),
            bounds_categoria: Rc::new(Cell::new(Bounds::default())),
            bounds_escala: Rc::new(Cell::new(Bounds::default())),
            desplegable_abierto: None,
            desplegable_resaltado: 0,
            desplegable_cerrando: false,
            desplegable_generacion: 0,
            foco_detectar: tab(),
            foco_reindexar: tab(),
            foco_resplandor: tab(),
            foco_pildora_barra: tab(),
            foco_pildora_casetera: tab(),
            foco_desenfoque: tab(),
            foco_bobinas: tab(),
            foco_mica: tab(),
            foco_asociar_interruptor: tab(),
            foco_asociar: tab(),
            focos_nivel: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            focos_areas: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            focos_carpetas: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            focos_carpeta_quitar: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            foco_cache: tab(),
            foco_restablecer: tab(),
            foco_resetear: tab(),
            foco_autoactualizar: tab(),
            foco_buscar_actualizacion: tab(),
            foco_detener_actualizaciones: tab(),
            foco_agregar: tab(),
            foco_defecto: tab(),
            foco_aplicar: tab(),
            foco_cancelar: tab(),
            foco_enlaces: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            foco_dialogo_cancelar: tab(),
            foco_dialogo_confirmar: tab(),
            foco_dialogo_cerrar: tab(),
            titulo_parallax: TituloParallax::default(),
            generacion_tarjetas: 0,
            foco_inicial_pendiente: true,
            foco_previo: None,
            escaneando: false,
            cerrando: false,
            generacion,
        }
    }
}

impl Raiz {
    pub(super) fn abrir_ajustes(&mut self, cx: &mut Context<Self>) {
        if self.ajustes_modal.is_some() {
            return;
        }
        let estado = EstadoAjustes::nuevo(
            &self.ajustes,
            self.generacion_menu_cancion.wrapping_add(1),
            cx,
        );
        self.ajustes_modal = Some(estado);
        self.atajos_modal = None;
        self.info_pista_modal = None;
        self.cerrar_cola_sin_animacion();
        self.cerrar_menu_cancion_sin_animacion(cx);
        self.cerrar_menu_album(cx);
        cx.notify();
    }

    pub(super) fn cerrar_ajustes(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.ajustes_modal.as_mut() else {
            return;
        };
        if modal.cerrando || modal.dialogo.is_some() {
            return;
        }
        modal.cerrando = true;
        modal.generacion = modal.generacion.wrapping_add(1);
        self.cinta_iso = FaseCintaIso::Visible;
        self.generacion_cinta_iso = self.generacion_cinta_iso.wrapping_add(1);
        let generacion = modal.generacion;
        let espera = espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this
                    .ajustes_modal
                    .as_ref()
                    .is_some_and(|m| m.cerrando && m.generacion == generacion)
                {
                    this.ajustes_modal = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn aplicar_tema(
        &mut self,
        tema: TemaAplicacion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ajustes.tema = tema;
        let oscuro = matches!(
            cx.window_appearance(),
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
        );
        crate::tema::aplicar_tema(tema, oscuro);
        crate::ui::tema::instalar_tema_base(cx);
        crate::ui::arranque::fijar_mica_ventana(window, self.ajustes.efecto_mica);
        self.persistir_ajustes(cx);
        cx.refresh_windows();
        cx.notify();
    }

    pub(super) fn aplicar_escala_ui(
        &mut self,
        escala: EscalaInterfaz,
        cx: &mut Context<Self>,
    ) {
        if let Some(modal) = self.ajustes_modal.as_mut() {
            modal.escala_previa = None;
        }
        if self.ajustes.escala_ui == escala {
            return;
        }
        self.ajustes.escala_ui = escala;
        crate::tema::aplicar_escala(escala);
        crate::ui::tema::instalar_tema_base(cx);
        self.persistir_ajustes(cx);
        self.redimensionar_mini_para_escala(cx);
        cx.refresh_windows();
        cx.notify();
    }

    fn redimensionar_mini_para_escala(&mut self, cx: &mut Context<Self>) {
        let Some(manejador) = self.mini_handle else {
            return;
        };
        let ancho = crate::tema::escalar(crate::ui::reproductor::mini::ANCHO_MINI);
        let alto = crate::tema::escalar(crate::ui::reproductor::mini::ALTO_MINI);
        //NoRevisadoLinux: redimensionar la mini en caliente y el `WM_NORMAL_HINTS` de X11.
        let _ = manejador.update(cx, |_, window, _| {
            window.resize(gpui::size(gpui::px(ancho), gpui::px(alto)));
            crate::utils::ventana::fijar_tamano_fijo(window, ancho, alto);
        });
    }

    fn cambiar_pestana_ajustes(&mut self, pestana: PestanaAjustes, cx: &mut Context<Self>) {
        if let Some(modal) = &mut self.ajustes_modal {
            if modal.pestana != pestana {
                modal.pestana = pestana;
                modal.scroll.set_offset(gpui::Point::default());
                modal.titulo_parallax.reiniciar();
            }
        }
        cx.notify();
    }

    fn anadir_carpeta_ajustes(&mut self, indice: Option<usize>, cx: &mut Context<Self>) {
        if self.eligiendo_carpeta {
            return;
        }
        let actual = self.ajustes.carpeta_musica.clone();
        let dueno = self.dueno_dialogos();
        self.eligiendo_carpeta = true;
        cx.spawn(async move |this, cx| {
            let elegida = cx
                .background_spawn(async move {
                    crate::utils::carpeta::elegir_carpeta(&actual, dueno)
                })
                .await;
            this.update(cx, |this, cx| {
                this.eligiendo_carpeta = false;
                let mut rechazada = false;
                if let Some(ruta) = elegida {
                    if let Some(modal) = &mut this.ajustes_modal {
                        match indice {
                            Some(indice) => {
                                let misma = modal.carpetas_borrador.get(indice) == Some(&ruta);
                                let cambio = ajustes::reemplazar_carpeta_borrador(
                                    &mut modal.carpetas_borrador,
                                    indice,
                                    ruta,
                                );
                                rechazada = !cambio && !misma;
                            }
                            None => {
                                rechazada = !ajustes::agregar_carpeta_borrador(
                                    &mut modal.carpetas_borrador,
                                    ruta,
                                );
                            }
                        }
                    }
                }
                if rechazada {
                    this.mostrar_aviso(cadena(Clave::AvisoCarpetaNoValida), true, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn aplicar_carpetas_ajustes(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.ajustes_modal.as_ref() else {
            return;
        };
        if modal.carpetas_borrador == self.ajustes.carpetas() {
            return;
        }
        let nuevas = modal.carpetas_borrador.clone();
        if nuevas.is_empty() {
            let respaldos = self.respaldos_de_favoritos_y_listas();
            if respaldos.is_empty() {
                if let Some(modal) = self.ajustes_modal.as_mut() {
                    modal.dialogo = Some(DialogoAjustes::ConfirmarSinCarpetas);
                }
            } else if let Some(modal) = self.ajustes_modal.as_mut() {
                modal.dialogo = Some(DialogoAjustes::Respaldo {
                    respaldos,
                    siguiente: SiguienteDialogoAjustes::SinCarpetas,
                });
            }
            cx.notify();
            return;
        }
        let anteriores = self.ajustes.carpetas();
        self.ajustes.reemplazar_carpetas(nuevas);
        self.persistir_ajustes(cx);
        self.actualizar_carpetas_coleccion(&anteriores, cx);
        cx.notify();
    }

    /// Aplica un cambio de carpetas: con una colección ya cargada solo recorre
    /// las carpetas agregadas y retira las pistas de las quitadas; si no hay
    /// colección utilizable, cae al reinicio completo.
    fn actualizar_carpetas_coleccion(
        &mut self,
        anteriores: &[PathBuf],
        cx: &mut Context<Self>,
    ) {
        let nuevas = self.ajustes.carpetas();
        let incremental = !anteriores.is_empty()
            && !nuevas.is_empty()
            && !self.escaneando
            && self.estado != EstadoCarga::Escaneando;
        if !incremental {
            self.reiniciar_coleccion_y_escanear(cx);
            return;
        }

        if nuevas.len() <= 1
            || self
                .carpeta_filtro
                .as_ref()
                .is_some_and(|filtro| !nuevas.contains(filtro))
        {
            self.carpeta_filtro = None;
        }
        if nuevas.len() <= 1 && self.popup_carpetas {
            self.cerrar_ordenar_sin_foco(cx);
        }

        let raices_nuevas: Vec<PathBuf> = nuevas
            .iter()
            .filter(|carpeta| !anteriores.contains(carpeta))
            .cloned()
            .collect();
        // Quitar carpetas solo descarta sus pistas en memoria: sin escaneo real
        // no se muestra el estado de escaneo ni el aviso «Terminado en Xs».
        let escanea_nuevas = !raices_nuevas.is_empty();
        self.tarea_escaneo = None;
        self.generacion_escaneo = self.generacion_escaneo.wrapping_add(1);
        let generacion = self.generacion_escaneo;
        self.escaneando = true;
        if escanea_nuevas {
            self.estado = EstadoCarga::Escaneando;
        }
        self.comprobacion_pendiente = false;
        self.escaneo_segundo_plano = false;
        self.ultima_comprobacion = Some(Instant::now());

        let previa = std::sync::Arc::clone(&self.coleccion);
        let huellas = std::sync::Arc::clone(&self.huellas);
        let inicio_escaneo = Instant::now();
        let (tx, rx) = std::sync::mpsc::channel::<EventoEscaneo>();
        cx.notify();
        self.tarea_escaneo = Some(cx.spawn(async move |this, cx| {
            let previa_tarea = std::sync::Arc::clone(&previa);
            let huellas_tarea = std::sync::Arc::clone(&huellas);
            let tx_pistas = tx.clone();
            let _tarea = cx.background_spawn(async move {
                let resultado = escaner::escanear_raices_con_progreso(
                    &nuevas,
                    &raices_nuevas,
                    &previa_tarea,
                    &huellas_tarea,
                    |pista| {
                        let _ = tx_pistas.send(EventoEscaneo::Pista(pista.clone()));
                    },
                );
                let _ = tx.send(EventoEscaneo::Fin(Box::new(resultado)));
            });
            let mut agrupador =
                escaner::AgrupadorProgresivo::desde_coleccion(previa.as_ref());
            let mut lote: Vec<crate::coleccion::models::Pista> = Vec::new();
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
                    let aviso_terminado = (escanea_nuevas && !resultado.abortado).then(|| {
                        texto_con(
                            Clave::AvisoEscaneoTerminado,
                            &[("{tiempo}", &duracion_escaneo(inicio_escaneo.elapsed()))],
                        )
                    });
                    let previa_restaurar = std::sync::Arc::clone(&previa);
                    let _ = this.update(cx, move |this, cx| {
                        if this.generacion_escaneo != generacion {
                            return;
                        }
                        if resultado.abortado {
                            this.reemplazar_coleccion(previa_restaurar, cx);
                        } else {
                            this.huellas = std::sync::Arc::new(resultado.huellas);
                            if resultado.cambios > 0 {
                                this.reemplazar_coleccion(
                                    std::sync::Arc::new(resultado.coleccion),
                                    cx,
                                );
                                this.reconciliar_cola(cx);
                            }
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
                    let previa_restaurar = std::sync::Arc::clone(&previa);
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
        }));
        self.reiniciar_observador(cx);
        cx.notify();
    }

    pub(super) fn reiniciar_coleccion_y_escanear(&mut self, cx: &mut Context<Self>) {
        self.detener_audio_conservando_cola(cx);
        self.tarea_escaneo = None;
        self.generacion_escaneo = self.generacion_escaneo.wrapping_add(1);
        self.escaneando = true;
        self.estado = crate::ui::raiz::EstadoCarga::Escaneando;
        self.coleccion = std::sync::Arc::new(crate::coleccion::models::Coleccion::default());
        self.canciones = Rc::new(Vec::new());
        self.huellas = std::sync::Arc::new(std::collections::BTreeMap::new());
        self.paletas_album.clear();
        self.paletas_pendientes.clear();
        self.ultima_paleta_interfaz = None;
        self.iniciar_carga(cx);
        self.reiniciar_observador(cx);
    }

    fn reindexar_completo(&mut self, cx: &mut Context<Self>) {
        if self.escaneando {
            return;
        }
        let carpetas = self.ajustes.carpetas();
        if carpetas.is_empty() {
            return;
        }
        if let Some(modal) = &mut self.ajustes_modal {
            modal.escaneando = true;
        }
        self.escaneando = true;
        self.comprobacion_pendiente = false;
        self.ultima_comprobacion = Some(std::time::Instant::now());
        self.generacion_escaneo = self.generacion_escaneo.wrapping_add(1);
        let generacion = self.generacion_escaneo;
        self.escaneo_segundo_plano = true;
        let previa = std::sync::Arc::clone(&self.coleccion);
        let huellas = std::sync::Arc::clone(&self.huellas);
        cx.notify();
        self.tarea_escaneo = Some(cx.spawn(async move |this, cx| {
            let resultado = cx
                .background_spawn(async move {
                    escaner::escanear(&carpetas, previa.as_ref(), huellas.as_ref())
                })
                .await;
            this.update(cx, |this, cx| {
                if this.generacion_escaneo != generacion {
                    return;
                }
                if !resultado.abortado {
                    let coleccion = std::sync::Arc::new(resultado.coleccion);
                    this.huellas = std::sync::Arc::new(resultado.huellas);
                    this.reemplazar_coleccion(coleccion, cx);
                    this.reconciliar_cola(cx);
                    this.guardar_indice(cx);
                }
                this.estado = if this.coleccion.albums.is_empty() {
                    crate::ui::raiz::EstadoCarga::Vacio
                } else {
                    crate::ui::raiz::EstadoCarga::Listo
                };
                this.terminar_escaneo(cx);
            })
            .ok();
        }));
    }

    fn alternar_deteccion(&mut self, activo: bool, cx: &mut Context<Self>) {
        self.ajustes.detectar_cambios = activo;
        self.persistir_ajustes(cx);
        if activo {
            self.reindexar_completo(cx);
        }
        self.reiniciar_observador(cx);
        cx.notify();
    }

    fn cambiar_idioma(&mut self, pref: IdiomaPreferido, cx: &mut Context<Self>) {
        if self.ajustes.idioma == pref {
            return;
        }
        self.ajustes.idioma = pref;
        idioma::fijar(pref.resolver());
        self.barra_tareas
            .refrescar_textos(self.cola.actual().is_some(), self.reproduciendo);
        if self.ajustes.asociar_archivos && !crate::utils::asociaciones::empaquetado() {
            if let Err(error) = crate::utils::asociaciones::registrar() {
                crate::utils::diagnostico::anotar(&format!("asociaciones: {error:#}"));
            }
        }
        self.persistir_ajustes(cx);
    }

    fn alternar_asociar_archivos(&mut self, activo: bool, cx: &mut Context<Self>) {
        self.ajustes.asociar_archivos = activo;
        if activo {
            if let Err(error) = crate::utils::asociaciones::registrar() {
                crate::utils::diagnostico::anotar(&format!("asociaciones: {error:#}"));
            }
        } else {
            crate::utils::asociaciones::quitar();
        }
        self.persistir_ajustes(cx);
        cx.notify();
    }

    fn asociar_archivos(&mut self, cx: &mut Context<Self>) {
        match crate::utils::asociaciones::registrar() {
            Ok(()) => {
                crate::utils::asociaciones::notificar_cambio();
                crate::utils::asociaciones::abrir_predeterminadas();
                self.mostrar_aviso(cadena(Clave::AvisoHecho), false, cx);
            }
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!("asociaciones: {error:#}"));
                self.mostrar_aviso(texto_con(Clave::AvisoGuardadoError, &[("{error}", &format!("{error:#}"))]), true, cx);
            }
        }
        cx.notify();
    }

    fn fijar_nivel_colores(&mut self, nivel: ModoColores, cx: &mut Context<Self>) {
        if let Some(modal) = &mut self.ajustes_modal {
            if modal.nivel_colores == nivel {
                return;
            }
            if (modal.nivel_colores == ModoColores::Personalizado)
                != (nivel == ModoColores::Personalizado)
            {
                modal.generacion_tarjetas = modal.generacion_tarjetas.wrapping_add(1);
            }
            modal.nivel_colores = nivel;
        }
        let activo = match nivel {
            ModoColores::Neutro => false,
            ModoColores::Colorido | ModoColores::Personalizado => true,
        };
        if nivel != ModoColores::Personalizado {
            self.ajustes.interfaz_colorida = activo;
            self.ajustes.colores_reproduccion = activo;
            self.ajustes.colores_album = activo;
            self.ajustes.fondos_color = activo;
        }
        self.persistir_ajustes(cx);
        cx.notify();
    }

    fn restablecer_ajustes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let anteriores = self.ajustes.clone();
        let mut nuevos = Ajustes::default();
        nuevos.tamano_ventana = anteriores.tamano_ventana;
        nuevos.ventana_posicion = anteriores.ventana_posicion;
        nuevos.ventana_pantalla = anteriores.ventana_pantalla.clone();
        nuevos.ventana_maximizada = anteriores.ventana_maximizada;
        nuevos.reemplazar_carpetas(anteriores.carpetas());
        let cambio_tema = anteriores.tema != nuevos.tema;
        let cambio_idioma = anteriores.idioma != nuevos.idioma;
        let cambio_mica = anteriores.efecto_mica != nuevos.efecto_mica;
        let cambio_deteccion = anteriores.detectar_cambios != nuevos.detectar_cambios;
        let cambio_escala = anteriores.escala_ui != nuevos.escala_ui;
        let categoria = nuevos.categoria_inicial;
        self.ajustes = nuevos;
        self.vista_casete_suelto = self.ajustes.casete_clasico;
        self.letras_visibles = self.ajustes.letras_visibles;
        self.pestana_letras = self.ajustes.pestana_letras;
        let volumen = self.ajustes.volumen;
        self.fijar_volumen(volumen, cx);
        if cambio_tema {
            let tema = self.ajustes.tema;
            self.aplicar_tema(tema, window, cx);
        } else if cambio_mica {
            crate::ui::arranque::fijar_mica_ventana(window, self.ajustes.efecto_mica);
            cx.refresh_windows();
        }
        if cambio_idioma {
            let idioma = self.ajustes.idioma;
            self.cambiar_idioma(idioma, cx);
        }
        if cambio_escala {
            crate::tema::aplicar_escala(self.ajustes.escala_ui);
            self.redimensionar_mini_para_escala(cx);
            cx.refresh_windows();
        }
        self.categoria = categoria;
        self.vista = crate::ui::raiz::Vista::Principal;
        self.reiniciar_scroll_categorias_sin_memoria();
        self.fila_hover = None;
        self.portada_album_hover = false;
        self.barra_lateral_contraida = self.ajustes.barra_lateral_contraida;
        self.ancho_lateral = if self.barra_lateral_contraida {
            crate::tema::ANCHO_LATERAL_CONTRAIDO
        } else {
            crate::tema::ANCHO_LATERAL
        };
        self.opacidad_textos_lateral = if self.barra_lateral_contraida { 0.0 } else { 1.0 };
        self.persistir_ajustes(cx);
        if let Some(modal) = &mut self.ajustes_modal {
            let era_personalizado = modal.nivel_colores == ModoColores::Personalizado;
            let nuevo = self.ajustes.modo_colores();
            if era_personalizado != (nuevo == ModoColores::Personalizado) {
                modal.generacion_tarjetas = modal.generacion_tarjetas.wrapping_add(1);
            }
            modal.nivel_colores = nuevo;
            modal.carpetas_borrador = self.ajustes.carpetas();
        }
        if cambio_deteccion {
            self.reiniciar_observador(cx);
            if self.ajustes.detectar_cambios {
                self.reindexar_completo(cx);
            }
        }
        self.volcar_ajustes_ahora();
        if self.ajustes.carpetas().is_empty() {
            self.ajustes_modal = None;
            self.abrir_bienvenida(cx);
        }
        cx.notify();
    }

    fn limpiar_cache_letras(&mut self, cx: &mut Context<Self>) {
        self.detener_audio_conservando_cola(cx);
        self.cola = crate::play::cola::Cola::default();
        self.origen_cola = crate::sesion::OrigenCola::Ninguno;
        self.guardar_sesion_actual();
        self.letras_memoria.clear();
        self.letra_archivo_cache = None;
        self.letras_vista = None;
        self.letras_estado = Default::default();
        self.letras_pista = None;
        self.letras_generacion = self.letras_generacion.wrapping_add(1);
        self.modal_elegir_letra = None;
        self.pines_letras = crate::letras::cache::Pines::default();
        if let Err(error) = self.pines_letras.guardar() {
            let aviso = texto_con(
                Clave::AjustesErrorBorrarPines,
                &[("{error}", &error.to_string())],
            );
            self.mostrar_aviso(aviso, true, cx);
        }
        self.paletas_album.clear();
        self.paletas_pendientes.clear();
        self.ultima_paleta_interfaz = None;
        self.ultima_paleta_pantalla = None;
        crate::utils::persistencia::limpiar_cache();
        self.volcar_datos_ahora();
        self.ajustes_modal = None;
        cx.restart();
    }

    fn resetear_aplicacion(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = crate::utils::persistencia::pedir_reseteo() {
            crate::utils::diagnostico::anotar(&format!("reset: {error:#}"));
        }
        cx.restart();
    }

    fn iniciar_resetear_ajustes(&mut self, cx: &mut Context<Self>) {
        let respaldos = self.respaldos_de_favoritos_y_listas();
        if let Some(modal) = self.ajustes_modal.as_mut() {
            if respaldos.is_empty() {
                modal.dialogo = Some(DialogoAjustes::ConfirmarReset { con_riesgo: false });
            } else {
                modal.dialogo = Some(DialogoAjustes::Respaldo {
                    respaldos,
                    siguiente: SiguienteDialogoAjustes::Resetear,
                });
            }
        }
        cx.notify();
    }

    fn aceptar_dialogo_ajustes(&mut self, cx: &mut Context<Self>) {
        let Some(dialogo) = self.ajustes_modal.as_ref().and_then(|m| m.dialogo.clone()) else {
            return;
        };
        match dialogo {
            DialogoAjustes::Respaldo {
                respaldos,
                siguiente,
            } => {
                let carpeta = self.ajustes.carpeta_musica.clone();
                let dueno = self.dueno_dialogos();
                let respaldos_dialogo = respaldos.clone();
                let siguiente_dialogo = siguiente.clone();
                cx.spawn(async move |this, cx| {
                    let destino = cx
                        .background_spawn(async move {
                            crate::utils::carpeta::elegir_carpeta(&carpeta, dueno)
                        })
                        .await;
                    let Some(destino) = destino else {
                        return;
                    };
                    let resultado = cx
                        .background_spawn(async move {
                            let mut error = None;
                            for (nombre, rutas) in respaldos {
                                let ruta = destino.join(nombre);
                                if let Err(e) =
                                    crate::coleccion::favoritos::exportar_rutas_m3u8(&ruta, &rutas)
                                {
                                    error = Some(format!("{e:#}"));
                                    break;
                                }
                            }
                            error
                        })
                        .await;
                    this.update(cx, |this, cx| {
                        if let Some(error) = resultado {
                            let aviso =
                                texto_con(Clave::AjustesRespaldoError, &[("{error}", &error)]);
                            this.mostrar_aviso(aviso, true, cx);
                            // Sin respaldo no se avanza a la acción destructiva;
                            // el usuario puede reintentar o cancelar.
                            if let Some(modal) = &mut this.ajustes_modal {
                                modal.dialogo = Some(DialogoAjustes::Respaldo {
                                    respaldos: respaldos_dialogo,
                                    siguiente: siguiente_dialogo,
                                });
                            }
                            cx.notify();
                            return;
                        }
                        if let Some(modal) = &mut this.ajustes_modal {
                            modal.dialogo = Some(match siguiente {
                                SiguienteDialogoAjustes::Resetear => {
                                    DialogoAjustes::ConfirmarReset { con_riesgo: true }
                                }
                                SiguienteDialogoAjustes::SinCarpetas => {
                                    DialogoAjustes::ConfirmarSinCarpetas
                                }
                            });
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            }
            DialogoAjustes::ConfirmarReset { .. } => {
                self.resetear_aplicacion(cx);
            }
            DialogoAjustes::ConfirmarSinCarpetas => {
                self.ajustes.reemplazar_carpetas(Vec::new());
                self.persistir_ajustes(cx);
                self.ajustes_modal = None;
                self.abrir_bienvenida(cx);
                cx.notify();
            }
            DialogoAjustes::ConfirmarCache => {
                self.limpiar_cache_letras(cx);
            }
        }
    }

    fn cancelar_dialogo_ajustes(&mut self, cx: &mut Context<Self>) {
        let Some(dialogo) = self.ajustes_modal.as_ref().and_then(|m| m.dialogo.clone()) else {
            return;
        };
        if let Some(modal) = &mut self.ajustes_modal {
            match dialogo {
                DialogoAjustes::Respaldo { siguiente, .. } => {
                    modal.dialogo = Some(match siguiente {
                        SiguienteDialogoAjustes::Resetear => {
                            DialogoAjustes::ConfirmarReset { con_riesgo: true }
                        }
                        SiguienteDialogoAjustes::SinCarpetas => {
                            DialogoAjustes::ConfirmarSinCarpetas
                        }
                    });
                }
                _ => modal.dialogo = None,
            }
        }
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Teclado del modal de ajustes
    // -----------------------------------------------------------------

    pub(super) fn manejar_tecla_ajustes(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((campo, resaltado, opciones, foco_trigger, focos_opcion)) =
            self.ajustes_modal.as_ref().and_then(|modal| {
                if modal.desplegable_cerrando {
                    return None;
                }
                modal.desplegable_abierto.map(|campo| {
                    let opciones = campo.opciones();
                    let (foco_trigger, focos_opcion) = match campo {
                        DesplegableAjustes::Idioma => (
                            modal.foco_idioma.clone(),
                            modal.focos_idioma_opcion.to_vec(),
                        ),
                        DesplegableAjustes::Categoria => (
                            modal.foco_categoria.clone(),
                            modal.focos_categoria_opcion.to_vec(),
                        ),
                    };
                    (
                        campo,
                        modal.desplegable_resaltado,
                        opciones,
                        foco_trigger,
                        focos_opcion,
                    )
                })
            })
        {
            let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
            if clave == "escape" {
                self.cerrar_desplegable_ajustes(cx);
                window.focus(&foco_trigger, cx);
                cx.notify();
                return;
            }
            if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
                // Sale del desplegable recorriendo el panel en lugar de ciclar
                // dentro de sus opciones.
                self.cerrar_desplegable_ajustes(cx);
                window.focus(&foco_trigger, cx);
                self.mover_foco_ajustes(mods.shift, window, cx);
                cx.notify();
                return;
            }
            if (clave == "up" || clave == "down") && sin_mods {
                let delta = if clave == "up" { -1 } else { 1 };
                let nuevo = mover_seleccion(resaltado, opciones, delta);
                self.fijar_resaltado_desplegable(nuevo, cx);
                if let Some(foco) = focos_opcion.get(nuevo) {
                    window.focus(foco, cx);
                }
                cx.notify();
                return;
            }
            if (clave == "home" || clave == "end") && sin_mods {
                let nuevo = if clave == "home" {
                    0
                } else {
                    opciones.saturating_sub(1)
                };
                self.fijar_resaltado_desplegable(nuevo, cx);
                if let Some(foco) = focos_opcion.get(nuevo) {
                    window.focus(foco, cx);
                }
                cx.notify();
                return;
            }
            if (clave == "enter" || clave == "space") && sin_mods {
                self.elegir_opcion_desplegable(campo, resaltado, cx);
                window.focus(&foco_trigger, cx);
                cx.notify();
                return;
            }
            return;
        }
        if clave == "escape" {
            if self
                .ajustes_modal
                .as_ref()
                .is_some_and(|m| m.dialogo.is_some())
            {
                let foco_panel = self
                    .ajustes_modal
                    .as_ref()
                    .map(|modal| modal.foco_panel.clone());
                if let Some(modal) = self.ajustes_modal.as_mut() {
                    modal.dialogo = None;
                }
                if let Some(foco) = foco_panel {
                    window.focus(&foco, cx);
                }
                cx.notify();
            } else {
                self.cerrar_ajustes(cx);
            }
            return;
        }
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
            self.mover_foco_ajustes(mods.shift, window, cx);
            return;
        }
        if sin_mods
            && matches!(clave, "left" | "right" | "home" | "end")
            && self
                .ajustes_modal
                .as_ref()
                .is_some_and(|modal| modal.foco_escala.is_focused(window))
        {
            let escala = match clave {
                "left" => self.ajustes.escala_ui.anterior(),
                "right" => self.ajustes.escala_ui.siguiente(),
                "home" => EscalaInterfaz::desde_indice(0),
                _ => EscalaInterfaz::desde_indice(EscalaInterfaz::TODAS.len() - 1),
            };
            if let Some(modal) = self.ajustes_modal.as_mut() {
                modal.escala_previa = None;
            }
            self.aplicar_escala_ui(escala, cx);
            return;
        }
        if matches!(clave, "up" | "down" | "left" | "right") && sin_mods {
            self.mover_foco_ajustes(matches!(clave, "up" | "left"), window, cx);
            return;
        }
        if !sin_mods {
            return;
        }
        let Some(modal) = self.ajustes_modal.as_ref() else {
            return;
        };
        if modal.dialogo.is_some() {
            if (clave == "enter" || clave == "space")
                && modal.foco_dialogo_confirmar.is_focused(window)
            {
                self.aceptar_dialogo_ajustes(cx);
            } else if (clave == "enter" || clave == "space")
                && (modal.foco_dialogo_cancelar.is_focused(window)
                    || modal.foco_dialogo_cerrar.is_focused(window))
            {
                self.cancelar_dialogo_ajustes(cx);
            }
            return;
        }
        if clave != "enter" && clave != "space" {
            return;
        }
        // Activa el control enfocado.
        if modal.foco_general.is_focused(window) {
            self.cambiar_pestana_ajustes(PestanaAjustes::General, cx);
        } else if modal.foco_reproductor.is_focused(window) {
            self.cambiar_pestana_ajustes(PestanaAjustes::Reproductor, cx);
        } else if modal.foco_carpetas.is_focused(window) {
            self.cambiar_pestana_ajustes(PestanaAjustes::Carpetas, cx);
        } else if modal.foco_app.is_focused(window) {
            self.cambiar_pestana_ajustes(PestanaAjustes::App, cx);
        } else if let Some(indice) = modal.focos_tema.iter().position(|f| f.is_focused(window)) {
            let tema = [TemaAplicacion::Claro, TemaAplicacion::Oscuro, TemaAplicacion::Sistema][indice];
            self.aplicar_tema(tema, window, cx);
        } else if modal.foco_idioma.is_focused(window) {
            let indice = indice_idioma(self.ajustes.idioma);
            self.abrir_desplegable_ajustes(DesplegableAjustes::Idioma, cx);
            let foco = self
                .ajustes_modal
                .as_ref()
                .and_then(|m| m.focos_idioma_opcion.get(indice).cloned());
            if let Some(foco) = foco {
                window.focus(&foco, cx);
            }
        } else if modal.foco_categoria.is_focused(window) {
            let indice = indice_categoria(self.ajustes.categoria_inicial);
            self.abrir_desplegable_ajustes(DesplegableAjustes::Categoria, cx);
            let foco = self
                .ajustes_modal
                .as_ref()
                .and_then(|m| m.focos_categoria_opcion.get(indice).cloned());
            if let Some(foco) = foco {
                window.focus(&foco, cx);
            }
        } else if let Some(indice) = modal.focos_carpetas.iter().position(|f| f.is_focused(window)) {
            self.anadir_carpeta_ajustes(Some(indice), cx);
        } else if let Some(indice) = modal
            .focos_carpeta_quitar
            .iter()
            .position(|f| f.is_focused(window))
        {
            let mut quitada = false;
            if let Some(modal) = self.ajustes_modal.as_mut() {
                quitada = ajustes::quitar_carpeta_borrador(&mut modal.carpetas_borrador, indice);
            }
            if quitada {
                let foco = self
                    .ajustes_modal
                    .as_ref()
                    .map(|modal| modal.foco_agregar.clone());
                if let Some(foco) = foco {
                    window.focus(&foco, cx);
                }
            }
            cx.notify();
        } else if modal.foco_detectar.is_focused(window) {
            let activo = !self.ajustes.detectar_cambios;
            self.alternar_deteccion(activo, cx);
        } else if modal.foco_reindexar.is_focused(window) {
            self.reindexar_completo(cx);
        } else if modal.foco_resplandor.is_focused(window) {
            self.ajustes.efecto_resplandor = !self.ajustes.efecto_resplandor;
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_pildora_barra.is_focused(window) {
            self.ajustes.pildora_barra = !self.ajustes.pildora_barra;
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_pildora_casetera.is_focused(window) {
            self.ajustes.pildora_casetera = !self.ajustes.pildora_casetera;
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_desenfoque.is_focused(window) {
            self.ajustes.desenfoque_barra = !self.ajustes.desenfoque_barra;
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_bobinas.is_focused(window) {
            self.ajustes.bobinas = !self.ajustes.bobinas;
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_mica.is_focused(window) {
            let activo = !self.ajustes.efecto_mica;
            self.ajustes.efecto_mica = activo;
            crate::ui::arranque::fijar_mica_ventana(window, activo);
            cx.refresh_windows();
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_asociar_interruptor.is_focused(window) {
            let activo = !self.ajustes.asociar_archivos;
            self.alternar_asociar_archivos(activo, cx);
        } else if modal.foco_asociar.is_focused(window) {
            self.asociar_archivos(cx);
        } else if let Some(indice) = modal.focos_nivel.iter().position(|f| f.is_focused(window)) {
            let nivel = [ModoColores::Neutro, ModoColores::Colorido, ModoColores::Personalizado][indice];
            self.fijar_nivel_colores(nivel, cx);
        } else if let Some(indice) = modal.focos_areas.iter().position(|f| f.is_focused(window)) {
            match indice {
                0 => self.ajustes.interfaz_colorida = !self.ajustes.interfaz_colorida,
                1 => self.ajustes.colores_reproduccion = !self.ajustes.colores_reproduccion,
                2 => self.ajustes.colores_album = !self.ajustes.colores_album,
                3 => self.ajustes.fondos_color = !self.ajustes.fondos_color,
                _ => {}
            }
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_cache.is_focused(window) {
            if let Some(modal) = self.ajustes_modal.as_mut() {
                modal.dialogo = Some(DialogoAjustes::ConfirmarCache);
            }
            cx.notify();
        } else if modal.foco_restablecer.is_focused(window) {
            self.restablecer_ajustes(window, cx);
        } else if modal.foco_resetear.is_focused(window) {
            self.iniciar_resetear_ajustes(cx);
        } else if modal.foco_autoactualizar.is_focused(window) {
            self.ajustes.actualizacion_automatica = !self.ajustes.actualizacion_automatica;
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_buscar_actualizacion.is_focused(window) {
            self.activar_actualizacion_manual(cx);
        } else if modal.foco_detener_actualizaciones.is_focused(window) {
            self.ajustes.actualizaciones_detenidas = !self.ajustes.actualizaciones_detenidas;
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_agregar.is_focused(window) {
            self.anadir_carpeta_ajustes(None, cx);
        } else if modal.foco_defecto.is_focused(window) {
            let ruta = ajustes::carpeta_musica_por_defecto();
            let anadida = if let Some(modal) = &mut self.ajustes_modal {
                ajustes::agregar_carpeta_borrador(&mut modal.carpetas_borrador, ruta)
            } else {
                true
            };
            if !anadida {
                self.mostrar_aviso(cadena(Clave::AvisoCarpetaNoValida), true, cx);
            }
            cx.notify();
        } else if modal.foco_aplicar.is_focused(window) {
            self.aplicar_carpetas_ajustes(cx);
        } else if modal.foco_cancelar.is_focused(window) {
            let carpetas = self.ajustes.carpetas();
            if let Some(modal) = self.ajustes_modal.as_mut() {
                modal.carpetas_borrador = carpetas;
            }
            cx.notify();
        } else if modal.foco_enlaces[0].is_focused(window) {
            crate::utils::enlace::abrir(ENLACE_WEB);
        } else if modal.foco_enlaces[1].is_focused(window) {
            crate::utils::enlace::abrir(ENLACE_PRIVACIDAD);
        } else if modal.foco_cerrar.is_focused(window) {
            self.cerrar_ajustes(cx);
        }
    }

    fn mover_foco_ajustes(&mut self, hacia_atras: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = self.ajustes_modal.as_ref() else {
            return;
        };
        let mut focos: Vec<FocusHandle> = Vec::new();
        if modal.dialogo.is_some() {
            focos.push(modal.foco_dialogo_cancelar.clone());
            focos.push(modal.foco_dialogo_confirmar.clone());
            focos.push(modal.foco_dialogo_cerrar.clone());
        } else {
            focos.push(modal.foco_general.clone());
            focos.push(modal.foco_reproductor.clone());
            focos.push(modal.foco_carpetas.clone());
            focos.push(modal.foco_app.clone());
            if modal.pestana == PestanaAjustes::General {
                focos.extend(modal.focos_tema.iter().cloned());
                focos.push(modal.foco_idioma.clone());
                focos.push(modal.foco_categoria.clone());
                focos.push(modal.foco_escala.clone());
                focos.extend(modal.focos_nivel.iter().cloned());
                if modal.nivel_colores == ModoColores::Personalizado {
                    focos.extend(modal.focos_areas.iter().cloned());
                }
                if cfg!(windows) {
                    focos.push(modal.foco_mica.clone());
                }
                if !crate::utils::asociaciones::empaquetado() {
                    focos.push(modal.foco_asociar_interruptor.clone());
                }
                focos.push(modal.foco_asociar.clone());
                focos.push(modal.foco_cache.clone());
                focos.push(modal.foco_restablecer.clone());
                focos.push(modal.foco_resetear.clone());
            } else if modal.pestana == PestanaAjustes::Reproductor {
                focos.push(modal.foco_pildora_barra.clone());
                focos.push(modal.foco_desenfoque.clone());
                focos.push(modal.foco_pildora_casetera.clone());
                focos.push(modal.foco_resplandor.clone());
                focos.push(modal.foco_bobinas.clone());
            } else if modal.pestana == PestanaAjustes::Carpetas {
                let carpetas = &modal.carpetas_borrador;
                let eligiendo = self.eligiendo_carpeta;
                let hay_cambios = *carpetas != self.ajustes.carpetas();
                let puede_agregar = carpetas.len() < ajustes::MAX_CARPETAS;
                let por_defecto = ajustes::carpeta_musica_por_defecto();
                let por_defecto_disponible =
                    por_defecto.is_dir() && !carpetas.contains(&por_defecto) && puede_agregar;
                for indice in 0..carpetas.len() {
                    if let Some(foco) = modal.focos_carpetas.get(indice) {
                        focos.push(foco.clone());
                    }
                    if let Some(foco) = modal.focos_carpeta_quitar.get(indice) {
                        focos.push(foco.clone());
                    }
                }
                if puede_agregar && !eligiendo {
                    focos.push(modal.foco_agregar.clone());
                }
                if por_defecto_disponible && !eligiendo {
                    focos.push(modal.foco_defecto.clone());
                }
                if hay_cambios && !eligiendo {
                    focos.push(modal.foco_cancelar.clone());
                    focos.push(modal.foco_aplicar.clone());
                }
                focos.push(modal.foco_detectar.clone());
                if !modal.escaneando && !hay_cambios {
                    focos.push(modal.foco_reindexar.clone());
                }
            } else {
                focos.extend(modal.foco_enlaces.iter().cloned());
                if !crate::utils::actualizacion::es_tienda() {
                    if !self.ajustes.actualizaciones_detenidas {
                        focos.push(modal.foco_autoactualizar.clone());
                        focos.push(modal.foco_buscar_actualizacion.clone());
                    }
                    focos.push(modal.foco_detener_actualizaciones.clone());
                }
            }
            focos.push(modal.foco_cerrar.clone());
        }
        if focos.is_empty() {
            return;
        }
        let actual = focos.iter().position(|f| f.is_focused(window));
        let nuevo = match actual {
            Some(indice) if hacia_atras => (indice + focos.len() - 1) % focos.len(),
            Some(indice) => (indice + 1) % focos.len(),
            None => 0,
        };
        window.focus(&focos[nuevo], cx);
        if let Some(scroll) = self.ajustes_modal.as_ref().map(|modal| modal.scroll.clone()) {
            crate::comps::foco::seguir_foco_modal(window, scroll);
        }
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Render
    // -----------------------------------------------------------------

    pub(super) fn render_ajustes(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(modal) = self.ajustes_modal.as_mut() {
            if modal.foco_inicial_pendiente {
                modal.foco_previo = window.focused(cx);
                modal.foco_inicial_pendiente = false;
                let foco = modal.foco_panel.clone();
                window.focus(&foco, cx);
            }
        }
        let (
            pestana,
            foco_panel,
            foco_cerrar,
            foco_general,
            foco_reproductor,
            foco_carpetas,
            foco_app,
            scroll_pestanas,
            scroll_handle,
            dialogo_actual,
            foco_dialogo_cancelar,
            foco_dialogo_confirmar,
            foco_dialogo_cerrar,
            titulo_parallax,
            foco_previo,
            cerrando,
            generacion,
        ) = {
            let modal = self.ajustes_modal.as_ref()?;
            (
                modal.pestana,
                modal.foco_panel.clone(),
                modal.foco_cerrar.clone(),
                modal.foco_general.clone(),
                modal.foco_reproductor.clone(),
                modal.foco_carpetas.clone(),
                modal.foco_app.clone(),
                modal.scroll_pestanas.clone(),
                modal.scroll.clone(),
                modal.dialogo.clone(),
                modal.foco_dialogo_cancelar.clone(),
                modal.foco_dialogo_confirmar.clone(),
                modal.foco_dialogo_cerrar.clone(),
                modal.titulo_parallax.clone(),
                modal.foco_previo.clone(),
                modal.cerrando,
                modal.generacion,
            )
        };
        if dialogo_actual.is_some()
            && !foco_dialogo_cancelar.is_focused(window)
            && !foco_dialogo_confirmar.is_focused(window)
            && !foco_dialogo_cerrar.is_focused(window)
        {
            window.focus(&foco_dialogo_cancelar, cx);
        }
        let id = SharedString::from(format!("ajustes_{generacion}"));
        let escala = crate::comps::overlays::escala_animacion_modal(
            id.clone(),
            cerrando,
            window,
            cx,
        );
        crate::tema::con_escala_uniforme(escala, || {
        let paleta = self.paleta_modal(cx);
        let acento = color(paleta.acento);
        let panel_c = color(panel_tema());
        let texto_c = color(texto_tema());
        let tenue_c = color(texto_tenue_tema());
        let peligro_c = color(peligro_tema());
        let debil = cx.entity().downgrade();
        let debil_cerrar = debil.clone();
        let foco_raiz = self.foco_raiz.clone();
        let cerrar = boton_cerrar_modal(
            "ajustes_cerrar",
            cadena(Clave::ComunCerrar),
            &paleta,
            Some(foco_cerrar),
            move |_, window, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.cerrar_ajustes(cx))
                    .ok();
                let destino = foco_previo.as_ref().unwrap_or(&foco_raiz);
                window.focus(destino, cx);
            },
        );
        let hover_tab = color(paleta.hover());
        let pestana_boton = |id: SharedString,
                             etiqueta: SharedString,
                             activa: bool,
                             foco: FocusHandle,
                             debil: gpui::WeakEntity<Raiz>,
                             destino: PestanaAjustes| {
            Pestana::nueva(
                id,
                etiqueta,
                activa,
                true,
                foco,
                Rc::new(move |_, cx| {
                    debil
                        .update(cx, |this, cx| this.cambiar_pestana_ajustes(destino, cx))
                        .ok();
                }),
            )
        };
        let pestanas = vec![
            pestana_boton(
                "ajustes_tab_general".into(),
                cadena(Clave::AjustesPestanaGeneral).into(),
                pestana == PestanaAjustes::General,
                foco_general,
                debil.clone(),
                PestanaAjustes::General,
            ),
            pestana_boton(
                "ajustes_tab_reproductor".into(),
                cadena(Clave::AjustesPestanaReproductor).into(),
                pestana == PestanaAjustes::Reproductor,
                foco_reproductor,
                debil.clone(),
                PestanaAjustes::Reproductor,
            ),
            pestana_boton(
                "ajustes_tab_carpetas".into(),
                cadena(Clave::AjustesPestanaCarpetas).into(),
                pestana == PestanaAjustes::Carpetas,
                foco_carpetas,
                debil.clone(),
                PestanaAjustes::Carpetas,
            ),
            pestana_boton(
                "ajustes_tab_app".into(),
                cadena(Clave::AjustesPestanaApp).into(),
                pestana == PestanaAjustes::App,
                foco_app,
                debil.clone(),
                PestanaAjustes::App,
            ),
        ];
        let fila_pestanas = BarraPestanas::nueva(
            format!("ajustes_{generacion}"),
            scroll_pestanas,
            acento,
            color(paleta.sobre_acento),
            hover_tab,
            tenue_c,
            panel_c,
            color(panel_alt_tema()),
            color(borde_tema()),
        )
        .pestanas(pestanas);

        let mut cuerpo: AnyElement = match pestana {
            PestanaAjustes::General => {
                self.render_ajustes_general(&debil, window, cx, paleta)
            }
            PestanaAjustes::Reproductor => {
                self.render_ajustes_reproductor(&debil, cx, paleta)
            }
            PestanaAjustes::Carpetas => self.render_ajustes_carpetas(&debil, cx, window, paleta),
            PestanaAjustes::App => self.render_ajustes_app(&debil, cx, paleta),
        };
        let _ = &mut cuerpo;

        let grande = titulo_parallax.grande(cadena(Clave::AjustesTitulo), acento);
        let rotulo = titulo_parallax.rotulo("ajustes", cadena(Clave::AjustesTitulo), acento, TEXTO_L);
        let scroll = div()
            .id("ajustes_scroll")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(&scroll_handle)
            .child(
                div()
                    .w_full()
                    .pt(px(ALTO_TITULO_PARALLAX))
                    .px(px(ESPACIO_L))
                    .pb(px(ESPACIO_L))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(ESPACIO_L))
                            .w_full()
                            .child(fila_pestanas)
                            .child(cuerpo),
                    ),
            );
        let debil_muestreo = debil.clone();
        let handle_muestreo = scroll_handle.clone();
        let muestreo = muestreo_scroll(handle_muestreo, move |offset, _window, app| {
            debil_muestreo
                .update(app, |this, cx| this.registrar_scroll_ajustes(offset.y, cx))
                .ok();
        });
        let sombras = sombras_scroll_dinamicas_inset(
            scroll_handle.clone(),
            color(panel_tema()),
            crate::tema::RECORTE_MODAL,
        );
        let panel = panel_modal_con_acento(acento)
            .w(px(660.0))
            .max_h(alto_modal(window, 680.0))
            .track_focus(&foco_panel)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(ESPACIO_M))
                    .flex_shrink_0()
                    .px(px(ESPACIO_L))
                    .pt(px(ESPACIO_M))
                    .child(div().flex_1().min_w(px(0.0)).child(rotulo))
                    .child(caja_cierre_modal(cerrar)),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(grande)
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.0))
                            .w_full()
                            .child(scroll)
                            .child(sombras),
                    )
                    .child(RuedaSuave::nueva("ajustes_rueda", scroll_handle.clone()))
                    .child(BarraScroll::vertical_con_acento(
                        "ajustes_barra",
                        scroll_handle,
                        acento,
                    ))
                    .child(muestreo),
            );

        let mut overlay = modal_animado(id, cerrando, panel, window, cx);

        if let Some(dialogo) = dialogo_actual {
            let id_dialogo = SharedString::from(format!("ajustes_dialogo_{generacion}"));
            let escala_dialogo = crate::comps::overlays::escala_animacion_modal(
                id_dialogo.clone(),
                false,
                window,
                cx,
            );
            let dialogo_overlay = crate::tema::con_escala_uniforme(escala_dialogo, || {
            let debil_cancelar = debil.clone();
            let debil_aceptar = debil.clone();
            let debil_cerrar_dialogo = debil.clone();
            let cerrar_dialogo = boton_cerrar_modal(
                "ajustes_dialogo_cerrar",
                cadena(Clave::ComunCerrar),
                &paleta,
                Some(foco_dialogo_cerrar),
                move |_, _, cx| {
                    debil_cerrar_dialogo
                        .update(cx, |this, cx| this.cancelar_dialogo_ajustes(cx))
                        .ok();
                },
            );
            let (titulo, descripcion, extra, cancelar_txt, confirmar_txt) = match &dialogo {
                DialogoAjustes::Respaldo { .. } => (
                    cadena(Clave::AjustesRespaldo).to_string(),
                    cadena(Clave::AjustesRespaldoTitulo).to_string(),
                    Some(cadena(Clave::AjustesRespaldoDetalle).to_string()),
                    cadena(Clave::AjustesRespaldoQuitar).to_string(),
                    cadena(Clave::ComunGuardar).to_string(),
                ),
                DialogoAjustes::ConfirmarReset { con_riesgo } => (
                    cadena(Clave::AjustesConfirmarReset).to_string(),
                    cadena(Clave::AjustesConfirmarResetDetalle).to_string(),
                    con_riesgo.then(|| cadena(Clave::AjustesConfirmarResetRiesgo).to_string()),
                    cadena(Clave::ComunNo).to_string(),
                    cadena(Clave::ComunSi).to_string(),
                ),
                DialogoAjustes::ConfirmarSinCarpetas => (
                    cadena(Clave::AjustesConfirmarSinCarpetas).to_string(),
                    cadena(Clave::AjustesConfirmarSinCarpetasDetalle).to_string(),
                    None,
                    cadena(Clave::ComunNo).to_string(),
                    cadena(Clave::ComunSi).to_string(),
                ),
                DialogoAjustes::ConfirmarCache => (
                    cadena(Clave::AjustesConfirmarCache).to_string(),
                    cadena(Clave::AjustesConfirmarCacheDetalle).to_string(),
                    None,
                    cadena(Clave::ComunNo).to_string(),
                    cadena(Clave::ComunSi).to_string(),
                ),
            };
            let cancelar = boton_cancelar(
                "ajustes_dialogo_cancelar",
                cancelar_txt,
                Some(foco_dialogo_cancelar),
                move |_, _, cx| {
                    debil_cancelar
                        .update(cx, |this, cx| this.cancelar_dialogo_ajustes(cx))
                        .ok();
                },
            );
            let confirmar = boton_primario(
                "ajustes_dialogo_confirmar",
                confirmar_txt,
                !matches!(dialogo, DialogoAjustes::Respaldo { .. }),
                &paleta,
                Some(foco_dialogo_confirmar),
                move |_, _, cx| {
                    debil_aceptar
                        .update(cx, |this, cx| this.aceptar_dialogo_ajustes(cx))
                        .ok();
                },
            );
            let mut mensaje = div()
                .px(px(ESPACIO_L))
                .pb(px(ESPACIO_L))
                .flex()
                .flex_col()
                .gap(px(ESPACIO_S))
                .text_size(px(TEXTO_M))
                .text_color(tenue_c)
                .child(descripcion);
            if let Some(extra) = extra {
                mensaje = mensaje.child(
                    div()
                        .text_size(px(TEXTO_S))
                        .text_color(tenue_c)
                        .child(extra),
                );
            }
            let dialogo_panel = panel_modal_con_acento(acento)
                .w(px(430.0))
                .child(cabecera_modal(
                    titulo_modal(
                        titulo,
                        if matches!(dialogo, DialogoAjustes::Respaldo { .. }) {
                            acento
                        } else {
                            peligro_c
                        },
                    ),
                    cerrar_dialogo,
                ))
                .child(mensaje)
                .child(acciones_modal().child(cancelar).child(confirmar));
            modal_animado(
                id_dialogo,
                false,
                dialogo_panel,
                window,
                cx,
            )
            });
            overlay = overlay.child(dialogo_overlay);
        }

        if let Some(modal) = self.ajustes_modal.as_ref() {
            if modal.desplegable_abierto == Some(DesplegableAjustes::Idioma)
                && let Some(el) =
                    self.render_desplegable_idioma_overlay(
                        false,
                        debil.clone(),
                        window,
                        cx,
                        &paleta,
                    )
            {
                overlay = overlay.child(el);
            }
            if let Some(campo) = modal
                .desplegable_abierto
                .filter(|campo| *campo != DesplegableAjustes::Idioma)
            {
                let opciones = campo.etiquetas();
                let seleccionado = match campo {
                    DesplegableAjustes::Idioma => indice_idioma(self.ajustes.idioma),
                    DesplegableAjustes::Categoria => {
                        indice_categoria(self.ajustes.categoria_inicial)
                    }
                };
                let resaltado = modal.desplegable_resaltado;
                let cerrando = modal.desplegable_cerrando;
                let generacion = modal.desplegable_generacion;
                let bounds = match campo {
                    DesplegableAjustes::Idioma => Rc::clone(&modal.bounds_idioma),
                    DesplegableAjustes::Categoria => Rc::clone(&modal.bounds_categoria),
                };
                let trigger = match campo {
                    DesplegableAjustes::Idioma => modal.foco_idioma.clone(),
                    DesplegableAjustes::Categoria => modal.foco_categoria.clone(),
                };
                let focos_opcion: Vec<FocusHandle> = match campo {
                    DesplegableAjustes::Idioma => {
                        modal.focos_idioma_opcion.iter().cloned().collect()
                    }
                    DesplegableAjustes::Categoria => {
                        modal.focos_categoria_opcion.iter().cloned().collect()
                    }
                };
                let rect = bounds.get();
                let viewport = window.viewport_size();
                let ancho_viewport = a_diseno(f32::from(viewport.width));
                let alto_viewport = a_diseno(f32::from(viewport.height));
                let derecha = a_diseno(f32::from(rect.right()));
                let ancho_panel = ancho_panel_desplegable(campo, window)
                    .min((ancho_viewport - 16.0).max(80.0));
                let alto_panel = opciones.len() as f32 * crate::ui::menus::ALTO_ITEM_MENU
                    + PADDING_PANEL_DESPLEGABLE * 2.0
                    + BORDE_DESPLEGABLE;
                let izquierda = if f32::from(rect.size.width) > 0.5 {
                    (derecha - ancho_panel)
                        .min(ancho_viewport - ancho_panel - 8.0)
                        .max(8.0)
                } else {
                    (ancho_viewport - ancho_panel) / 2.0
                };
                let direccion_arriba = f32::from(rect.size.width) > 0.5
                    && a_diseno(f32::from(rect.bottom())) + alto_panel + MARGEN_PANEL_DESPLEGABLE
                        > alto_viewport - 8.0;
                let arriba = if direccion_arriba {
                    (a_diseno(f32::from(rect.top())) - alto_panel - MARGEN_PANEL_DESPLEGABLE)
                        .max(8.0)
                } else if f32::from(rect.size.width) > 0.5 {
                    a_diseno(f32::from(rect.bottom())) + MARGEN_PANEL_DESPLEGABLE
                } else {
                    120.0
                };
                let debil_fondo = debil.clone();
                let foco_fondo = trigger.clone();
                let fondo = div()
                    .id("desplegable_ajustes_fondo")
                    .occlude()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        debil_fondo
                            .update(cx, |this, cx| this.cerrar_desplegable_ajustes(cx))
                            .ok();
                        window.focus(&foco_fondo, cx);
                    });
                let letra_campo = match campo {
                    DesplegableAjustes::Idioma => "idioma",
                    DesplegableAjustes::Categoria => "categoria",
                };
                let mut contenido = div()
                    .id(SharedString::from(format!(
                        "desplegable_ajustes_panel_{}_{}",
                        letra_campo, generacion
                    )))
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .w(px(ancho_panel - 2.0))
                    .p(px(ESPACIO_S));
                for (indice, etiqueta) in opciones.into_iter().enumerate() {
                    let seleccionada = indice == seleccionado;
                    let resaltada = indice == resaltado;
                    let foco = focos_opcion.get(indice).cloned();
                    let enfocada = foco.as_ref().is_some_and(|foco| {
                        crate::comps::foco::modo_teclado() && foco.is_focused(window)
                    });
                    let debil_op = debil.clone();
                    let debil_hover_op = debil.clone();
                    let foco_trigger_op = trigger.clone();
                    let id_fila = SharedString::from(format!(
                        "desplegable_ajustes_opcion_{}_{}_{}",
                        letra_campo, generacion, indice
                    ));
                    contenido = contenido.child(opcion_desplegable(
                        id_fila,
                        etiqueta,
                        seleccionada,
                        resaltada,
                        enfocada,
                        foco,
                        acento,
                        texto_c,
                        color(paleta.hover()),
                        move |_, window, cx| {
                            debil_op
                                .update(cx, |this, cx| {
                                    this.elegir_opcion_desplegable(campo, indice, cx)
                                })
                                .ok();
                            window.focus(&foco_trigger_op, cx);
                        },
                        move |hovered, _window, cx| {
                            if hovered {
                                debil_hover_op
                                    .update(cx, |this, cx| {
                                        if let Some(modal) = this.ajustes_modal.as_mut()
                                            && modal.desplegable_resaltado != indice
                                        {
                                            modal.desplegable_resaltado = indice;
                                            cx.notify();
                                        }
                                    })
                                    .ok();
                            }
                        },
                    ));
                }
                let panel = div()
                    .occlude()
                    .absolute()
                    .rounded(px(6.0))
                    .bg(color(paleta.panel_menu()))
                    .border_1()
                    .border_color(color(paleta.borde))
                    .shadow(sombra_menu())
                    .font_family(familia_ui())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(contenido);
                let desde_derecha = f32::from(rect.size.width) > 0.5
                    && (izquierda + ancho_panel - derecha).abs() < 0.5;
                let esquina = match (desde_derecha, direccion_arriba) {
                    (false, false) => EsquinaDespliegue::ArribaIzquierda,
                    (true, false) => EsquinaDespliegue::ArribaDerecha,
                    (false, true) => EsquinaDespliegue::AbajoIzquierda,
                    (true, true) => EsquinaDespliegue::AbajoDerecha,
                };
                let animado = panel_desplegable(
                    panel,
                    format!("desplegable_ajustes_anim_{letra_campo}"),
                    format!("desplegable_ajustes_{letra_campo}"),
                    generacion,
                    cerrando,
                    CajaDespliegue {
                        izquierda,
                        arriba,
                        ancho: ancho_panel,
                        alto_estimado: alto_panel,
                        borde: 1.0,
                        esquina,
                    },
                    window,
                    cx,
                );
                overlay = overlay.child(fondo).child(animado);
            }
        }

        Some(overlay.into_any_element())
        })
    }

    pub(super) fn clic_cinta_iso(&mut self, cx: &mut Context<Self>) {
        if self.cinta_iso != FaseCintaIso::Visible {
            return;
        }
        self.cinta_iso = FaseCintaIso::Ocultando;
        self.generacion_cinta_iso = self.generacion_cinta_iso.wrapping_add(1);
        let generacion = self.generacion_cinta_iso;
        cx.notify();
        cx.spawn(async move |this, cx| loop {
            let Some(fase) = this.update(cx, |this, _cx| this.cinta_iso).ok() else {
                break;
            };
            let Some((siguiente, espera)) = siguiente_fase_cinta_iso(fase) else {
                break;
            };
            cx.background_executor()
                .timer(std::time::Duration::from_millis(espera))
                .await;
            let sigue = this
                .update(cx, |this, cx| {
                    if this.generacion_cinta_iso != generacion || this.cinta_iso != fase {
                        return false;
                    }
                    this.cinta_iso = siguiente;
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !sigue || siguiente == FaseCintaIso::Visible {
                break;
            }
        })
        .detach();
    }

    fn registrar_scroll_ajustes(&mut self, offset_y: gpui::Pixels, cx: &mut Context<Self>) {
        if let Some(modal) = self.ajustes_modal.as_mut() {
            if modal.titulo_parallax.registrar(f32::from(offset_y)) {
                cx.notify();
            }
        }
    }

    fn abrir_desplegable_ajustes(&mut self, campo: DesplegableAjustes, cx: &mut Context<Self>) {
        if let Some(modal) = self.ajustes_modal.as_mut() {
            let resaltado = match campo {
                DesplegableAjustes::Idioma => indice_idioma(self.ajustes.idioma),
                DesplegableAjustes::Categoria => indice_categoria(self.ajustes.categoria_inicial),
            };
            modal.desplegable_abierto = Some(campo);
            modal.desplegable_resaltado = resaltado;
            modal.desplegable_cerrando = false;
            modal.desplegable_generacion = modal.desplegable_generacion.wrapping_add(1);
            cx.notify();
        }
    }

    fn fijar_resaltado_desplegable(&mut self, indice: usize, cx: &mut Context<Self>) {
        if let Some(modal) = self.ajustes_modal.as_mut() {
            modal.desplegable_resaltado = indice;
            cx.notify();
        }
    }

    fn cerrar_desplegable_ajustes(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.ajustes_modal.as_mut() else {
            return;
        };
        if modal.desplegable_abierto.is_none() || modal.desplegable_cerrando {
            return;
        }
        modal.desplegable_cerrando = true;
        modal.desplegable_generacion = modal.desplegable_generacion.wrapping_add(1);
        let generacion = modal.desplegable_generacion;
        let espera = espera_cierre_menu(cx.reduce_motion());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if let Some(modal) = this.ajustes_modal.as_mut()
                    && modal.desplegable_generacion == generacion
                    && modal.desplegable_cerrando
                {
                    modal.desplegable_abierto = None;
                    modal.desplegable_cerrando = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn elegir_opcion_desplegable(
        &mut self,
        campo: DesplegableAjustes,
        indice: usize,
        cx: &mut Context<Self>,
    ) {
        match campo {
            DesplegableAjustes::Idioma => {
                let idioma = idioma_desde_indice(indice);
                self.cambiar_idioma(idioma, cx);
            }
            DesplegableAjustes::Categoria => {
                aplicar_opcion_desplegable(&mut self.ajustes, campo, indice);
                self.persistir_ajustes(cx);
            }
        }
        self.cerrar_desplegable_ajustes(cx);
        cx.notify();
    }

    fn render_ajustes_general(
        &mut self,
        debil: &gpui::WeakEntity<Raiz>,
        window: &mut Window,
        _cx: &mut Context<Self>,
        paleta: PaletaAlbum,
    ) -> AnyElement {
        let Some(modal) = self.ajustes_modal.as_ref() else {
            return div().into_any_element();
        };
        let acento = color(paleta.acento);
        let borde_c = color(borde_tema());
        let panel_c = color(panel_tema());
        let panel_alt_c = color(panel_alt_tema());
        let texto_c = color(texto_tema());
        let tenue_c = color(texto_tenue_tema());
        let hover_c = color(paleta.hover());
        let tema_actual = self.ajustes.tema;
        let idioma_actual = self.ajustes.idioma;
        let categoria_actual = self.ajustes.categoria_inicial;
        let nivel = modal.nivel_colores;
        let mut secciones = Vec::<AnyElement>::new();

        // Interfaz: tema, idioma, categoría inicial y escala.
        let fila_tema_el = fila_ajuste(
            fila_tema(
                tema_actual,
                modal.focos_tema.clone(),
                debil.clone(),
                false,
                &paleta,
                window,
            )
            .into_any_element(),
        )
        .into_any_element();

        let ancho_idioma = ancho_trigger_desplegable(window);
        let ancho_categoria = ancho_trigger_desplegable(window);
        let abierto_idioma = modal.desplegable_abierto == Some(DesplegableAjustes::Idioma);
        let fila_idioma_el = fila_ajuste(
            fila_idioma(
                idioma_actual,
                abierto_idioma,
                ancho_idioma,
                modal.foco_idioma.clone(),
                Rc::clone(&modal.bounds_idioma),
                debil.clone(),
                false,
                window,
                &paleta,
            )
            .into_any_element(),
        )
        .into_any_element();

        let claves_categoria = [
            Clave::CategoriaInicio,
            Clave::CategoriaAlbumes,
            Clave::CategoriaCanciones,
            Clave::CategoriaArtistas,
            Clave::CategoriaFavoritos,
            Clave::CategoriaListas,
        ];
        let categoria_indice = indice_categoria(categoria_actual);
        let abierto_categoria =
            modal.desplegable_abierto == Some(DesplegableAjustes::Categoria);
        let debil_categoria = debil.clone();
        let foco_categoria_clic = modal.foco_categoria.clone();
        let boton_categoria = trigger_desplegable(
            "desplegable_categoria",
            cadena(claves_categoria[categoria_indice]).into(),
            ancho_categoria,
            abierto_categoria,
            modal.foco_categoria.clone(),
            Rc::clone(&modal.bounds_categoria),
            move |_, window, cx| {
                let foco_trigger = foco_categoria_clic.clone();
                debil_categoria
                    .update(cx, |this, cx| {
                        let ya_abierto = this.ajustes_modal.as_ref().is_some_and(|m| {
                            m.desplegable_abierto == Some(DesplegableAjustes::Categoria)
                                && !m.desplegable_cerrando
                        });
                        if ya_abierto {
                            this.cerrar_desplegable_ajustes(cx);
                        } else {
                            this.abrir_desplegable_ajustes(DesplegableAjustes::Categoria, cx);
                        }
                    })
                    .ok();
                window.focus(&foco_trigger, cx);
            },
            window,
            &paleta,
        );
        let fila_categoria_el = fila_ajuste(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .gap(px(ESPACIO_L))
                .child(
                    div()
                        .text_size(px(TEXTO_M))
                        .text_color(texto_c)
                        .child(cadena(Clave::AjustesCategoria)),
                )
                .child(boton_categoria)
                .into_any_element(),
        )
        .into_any_element();

        let escala_visible = modal.escala_previa.unwrap_or(self.ajustes.escala_ui);
        let fila_escala_el = fila_ajuste(
            render_fila_escala(
                escala_visible,
                modal.foco_escala.clone(),
                Rc::clone(&modal.bounds_escala),
                debil.clone(),
                &paleta,
            )
            .into_any_element(),
        )
        .into_any_element();

        // Niveles de color: tres tarjetas con check arriba y nombre centrado.
        let niveles = [
            (
                ModoColores::Neutro,
                "nivel_neutro",
                Clave::AjustesColoresNeutro,
                Clave::AjustesColoresNeutroAyuda,
            ),
            (
                ModoColores::Colorido,
                "nivel_colorido",
                Clave::AjustesColoresColorido,
                Clave::AjustesColoresColoridoAyuda,
            ),
            (
                ModoColores::Personalizado,
                "nivel_personalizado",
                Clave::AjustesColoresPersonalizado,
                Clave::AjustesColoresPersonalizadoAyuda,
            ),
        ];
        let tinte_modos = color(paleta.hover());
        let mut fila_niveles = div()
            .flex()
            .gap(px(2.0))
            .p(px(RELLENO_GRUPO_AJUSTES))
            .w_full()
            .rounded(px(RADIO_GRUPO_AJUSTES))
            .bg(panel_c)
            .border_1()
            .border_color(borde_c);
        for (indice, (valor, id, titulo, _ayuda)) in niveles.iter().enumerate() {
            let activo = nivel == *valor;
            let debil_nivel = debil.clone();
            let foco_nivel = modal.focos_nivel[indice].clone();
            let foco_clic = foco_nivel.clone();
            let enfocada = crate::comps::foco::anillo_visible(Some(&foco_nivel), window);
            let valor_copia = *valor;
            let mut tarjeta = div()
                .id(SharedString::from(*id))
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(ESPACIO_S))
                .p(px(ESPACIO_S))
                .flex_1()
                .min_w(px(0.0))
                .rounded(px(if activo { RADIO_SEGMENTO_ACTIVO } else { RADIO_SEGMENTO }))
                .border_2()
                .border_color(if activo {
                    acento
                } else {
                    Hsla { a: 0.0, ..borde_c }
                })
                .bg(if activo {
                    tinte_modos
                } else {
                    Hsla { a: 0.0, ..panel_c }
                })
                .hover(move |estilo| {
                    estilo.bg(if activo {
                        tinte_modos
                    } else {
                        hover_c
                    })
                })
                .track_focus(&foco_nivel)
                .focusable()
                .on_click(move |_, window, cx| {
                    foco_clic.focus(window, cx);
                    debil_nivel
                        .update(cx, |this, cx| this.fijar_nivel_colores(valor_copia, cx))
                        .ok();
                })
                .child(
                    svg()
                        .path(if activo {
                            crate::recursos::RUTA_ICONO_SELECCIONAR_LLENO
                        } else {
                            crate::recursos::RUTA_ICONO_SELECCIONAR
                        })
                        .size(px(ICONO_L))
                        .text_color(if activo { acento } else { tenue_c }),
                )
                .child(
                    div()
                        .text_size(px(TEXTO_M))
                        .text_color(if activo { acento } else { texto_c })
                        .child(cadena(*titulo)),
                );
            if enfocada {
                tarjeta = tarjeta.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
            }
            tarjeta = tarjeta.child(crate::comps::foco::observar_foco(foco_nivel));
            fila_niveles = fila_niveles.child(tarjeta);
        }
        let fila_colores = fila_ajuste(
            div()
                .flex()
                .flex_col()
                .gap(px(ESPACIO_S))
                .w_full()
                .child(
                    div()
                        .text_size(px(TEXTO_M))
                        .text_color(texto_c)
                        .child(cadena(Clave::AjustesColoresInterfaz)),
                )
                .child(fila_niveles)
                .into_any_element(),
        )
        .into_any_element();
        let personalizado = nivel == ModoColores::Personalizado;
        let areas = [
            (
                "area_interfaz",
                Clave::AjustesInterfazColorida,
                Clave::AjustesInterfazColoridaAyuda,
                self.ajustes.interfaz_colorida,
            ),
            (
                "area_reproduccion",
                Clave::AjustesColoresReproduccion,
                Clave::AjustesColoresReproduccionAyuda,
                self.ajustes.colores_reproduccion,
            ),
            (
                "area_album",
                Clave::AjustesColoresAlbumActual,
                Clave::AjustesColoresAlbumActualAyuda,
                self.ajustes.colores_album,
            ),
            (
                "area_fondos",
                Clave::AjustesFondosColor,
                Clave::AjustesFondosColorAyuda,
                self.ajustes.fondos_color,
            ),
        ];
        let mut filas_areas = Vec::<AnyElement>::new();
        for (indice, (id, titulo, _ayuda, activo)) in areas.iter().enumerate() {
            let debil_area = debil.clone();
            let foco = modal.focos_areas[indice].clone();
            let aplicar: Rc<dyn Fn(bool, &mut Window, &mut App)> =
                Rc::new(move |valor, _window, cx| {
                    debil_area
                        .update(cx, |this, cx| {
                            match indice {
                                0 => this.ajustes.interfaz_colorida = valor,
                                1 => this.ajustes.colores_reproduccion = valor,
                                2 => this.ajustes.colores_album = valor,
                                3 => this.ajustes.fondos_color = valor,
                                _ => {}
                            }
                            this.persistir_ajustes(cx);
                            cx.notify();
                        })
                        .ok();
                });
            filas_areas.push(
                esquinas_grupo(
                    fila_interruptor_ajuste(
                        *id,
                        SharedString::from(cadena(*titulo)),
                        None,
                        *activo,
                        foco,
                        paleta.acento,
                        texto_c,
                        tenue_c,
                        hover_c,
                        Some(ALTO_FILA_AREA),
                        aplicar,
                    ),
                    false,
                    indice + 1 == areas.len(),
                )
                .into_any_element(),
            );
        }
        let mut bloque_areas = div()
            .w_full()
            .flex()
            .flex_col()
            .child(div().w_full().h(px(1.0)).bg(borde_c));
        for (indice, fila) in filas_areas.into_iter().enumerate() {
            if indice > 0 {
                bloque_areas = bloque_areas.child(div().w_full().h(px(1.0)).bg(borde_c));
            }
            bloque_areas = bloque_areas.child(fila);
        }
        // El grupo de áreas siempre está montado: al entrar o salir de
        // Personalizado se despliega con la animación de alto de 200 ms;
        // la primera vez se monta en su estado.
        let generacion = modal.generacion_tarjetas;
        let tarjetas_areas: AnyElement = if generacion == 0 {
            let alto = if personalizado { ALTO_TARJETAS } else { 0.0 };
            div()
                .w_full()
                .overflow_hidden()
                .h(px(alto))
                .child(bloque_areas)
                .into_any_element()
        } else {
            let (desde, hasta) = if personalizado {
                (0.0, ALTO_TARJETAS)
            } else {
                (ALTO_TARJETAS, 0.0)
            };
            div()
                .w_full()
                .overflow_hidden()
                .child(bloque_areas)
                .with_animation(
                    SharedString::from(format!("tarjetas_colores_{generacion}")),
                    Animation::new(std::time::Duration::from_millis(MS_TARJETAS))
                        .with_easing(ease_out_quint()),
                    move |el, delta| el.h(px(desde + (hasta - desde) * delta)),
                )
                .into_any_element()
        };
        let divisor = || div().w_full().h(px(1.0)).bg(borde_c);
        let grupo_interfaz = div()
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(RADIO_GRUPO_AJUSTES))
            .border_1()
            .border_color(borde_c)
            .bg(panel_alt_c)
            .overflow_hidden()
            .child(fila_tema_el)
            .child(divisor())
            .child(fila_idioma_el)
            .child(divisor())
            .child(fila_categoria_el)
            .child(divisor())
            .child(fila_escala_el)
            .child(divisor())
            .child(fila_colores)
            .child(tarjetas_areas);
        secciones.push(
            seccion_ajustes(
                Clave::AjustesSeccionInterfaz,
                grupo_interfaz.into_any_element(),
                acento,
            )
            .into_any_element(),
        );

        // Sistema: vidrio, asociar archivos y aplicación predeterminada.
        let mut filas_sistema = Vec::<AnyElement>::new();
        if cfg!(windows) {
            let debil_mica = debil.clone();
            let aplicar_mica: Rc<dyn Fn(bool, &mut Window, &mut App)> =
                Rc::new(move |valor, window, cx| {
                    debil_mica
                        .update(cx, |this, cx| {
                            this.ajustes.efecto_mica = valor;
                            crate::ui::arranque::fijar_mica_ventana(window, valor);
                            cx.refresh_windows();
                            this.persistir_ajustes(cx);
                            cx.notify();
                        })
                        .ok();
                });
            filas_sistema.push(
                esquinas_grupo(
                    fila_interruptor_ajuste(
                        "toggle_mica",
                        SharedString::from(cadena(Clave::AjustesEfectoVidrio)),
                        Some(SharedString::from(cadena(Clave::AjustesEfectoVidrioAyuda))),
                        self.ajustes.efecto_mica,
                        modal.foco_mica.clone(),
                        paleta.acento,
                        texto_c,
                        tenue_c,
                        hover_c,
                        None,
                        aplicar_mica,
                    ),
                    true,
                    false,
                )
                .into_any_element(),
            );
        }

        let debil_asoc = debil.clone();
        let asociar = BotonRetro::nuevo("ajustes_asociar", cadena(Clave::AjustesHacerPredeterminada))
            .tamano(TamanoBoton::Sm)
            .colores(ColoresBoton::secundario())
            .foco(modal.foco_asociar.clone())
            .on_click(move |_, _, cx| {
                debil_asoc
                    .update(cx, |this, cx| this.asociar_archivos(cx))
                    .ok();
            });
        let asociar = div()
            .id("ajustes_asociar_wrap")
            .flex()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(asociar);
        let empaquetado = crate::utils::asociaciones::empaquetado();
        if empaquetado {
            filas_sistema.push(
                fila_ajuste(
                    div()
                        .text_size(px(TEXTO_M))
                        .text_color(texto_c)
                        .child(cadena(Clave::AjustesAsociar))
                        .into_any_element(),
                )
                .into_any_element(),
            );
        } else {
            let debil_aplicar = debil.clone();
            let aplicar: Rc<dyn Fn(bool, &mut Window, &mut App)> =
                Rc::new(move |valor, _window, cx| {
                    debil_aplicar
                        .update(cx, |this, cx| {
                            this.alternar_asociar_archivos(valor, cx)
                        })
                        .ok();
                });
            filas_sistema.push(
                esquinas_grupo(
                    fila_interruptor_ajuste(
                        "toggle_asociar_archivos",
                        SharedString::from(cadena(Clave::AjustesAsociar)),
                        Some(SharedString::from(cadena(Clave::AjustesAsociarAyuda))),
                        self.ajustes.asociar_archivos,
                        modal.foco_asociar_interruptor.clone(),
                        paleta.acento,
                        texto_c,
                        tenue_c,
                        hover_c,
                        None,
                        aplicar,
                    ),
                    !cfg!(windows),
                    false,
                )
                .into_any_element(),
            );
        }
        filas_sistema.push(
            fila_ajuste(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(ESPACIO_L))
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(TEXTO_S))
                            .text_color(tenue_c)
                            .child(if cfg!(windows) {
                                cadena(Clave::AjustesPredeterminadaAyuda)
                            } else {
                                cadena(Clave::AjustesPredeterminadaAyudaLinux)
                            }),
                    )
                    .child(asociar)
                    .into_any_element(),
            )
            .into_any_element(),
        );
        if !filas_sistema.is_empty() {
            secciones.push(
                seccion_ajustes(
                    Clave::AjustesSeccionSistema,
                    grupo_ajustes(filas_sistema, borde_c, panel_alt_c)
                        .into_any_element(),
                    acento,
                )
                .into_any_element(),
            );
        }

        // Zona de peligro.
        let debil_cache = debil.clone();
        let debil_rest = debil.clone();
        let debil_reset = debil.clone();
        let cache = BotonRetro::nuevo("limpiar_cache_letras", cadena(Clave::AjustesBorrarCache))
            .tamano(TamanoBoton::Sm)
            .colores(ColoresBoton::destructivo())
            .foco(modal.foco_cache.clone())
            .on_click(move |_, _, cx| {
                debil_cache
                    .update(cx, |this, cx| {
                        if let Some(modal) = this.ajustes_modal.as_mut() {
                            modal.dialogo = Some(DialogoAjustes::ConfirmarCache);
                        }
                        cx.notify();
                    })
                    .ok();
            });
        let restablecer =
            BotonRetro::nuevo("restablecer_ajustes", cadena(Clave::AjustesRestablecer))
                .tamano(TamanoBoton::Sm)
                .colores(ColoresBoton::destructivo())
                .foco(modal.foco_restablecer.clone())
                .on_click(move |_, window, cx| {
                    debil_rest
                        .update(cx, |this, cx| this.restablecer_ajustes(window, cx))
                        .ok();
                });
        let resetear = BotonRetro::nuevo("resetear_aplicacion", cadena(Clave::AjustesResetear))
            .tamano(TamanoBoton::Sm)
            .colores(ColoresBoton::destructivo())
            .foco(modal.foco_resetear.clone())
            .on_click(move |_, _, cx| {
                debil_reset
                    .update(cx, |this, cx| this.iniciar_resetear_ajustes(cx))
                    .ok();
            });
        let fila_peligro = |titulo: Clave, boton: AnyElement| {
            fila_ajuste(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(ESPACIO_M))
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(TEXTO_M))
                            .text_color(texto_c)
                            .child(cadena(titulo)),
                    )
                    .child(boton)
                    .into_any_element(),
            )
            .into_any_element()
        };
        secciones.push(
            seccion_ajustes(
                Clave::AjustesZonaPeligro,
                grupo_ajustes(
                    vec![
                        fila_peligro(Clave::AjustesCache, cache.into_any_element()),
                        fila_peligro(
                            Clave::AjustesRestablecerTitulo,
                            restablecer.into_any_element(),
                        ),
                        fila_peligro(
                            Clave::AjustesResetearTitulo,
                            resetear.into_any_element(),
                        ),
                    ],
                    borde_c,
                    panel_alt_c,
                )
                .into_any_element(),
                acento,
            )
            .into_any_element(),
        );

        div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_L))
            .w_full()
            .children(secciones)
            .into_any_element()
    }

    fn render_ajustes_reproductor(
        &mut self,
        debil: &gpui::WeakEntity<Raiz>,
        _cx: &mut Context<Self>,
        paleta: PaletaAlbum,
    ) -> AnyElement {
        let Some(modal) = self.ajustes_modal.as_ref() else {
            return div().into_any_element();
        };
        let borde_c = color(borde_tema());
        let panel_alt_c = color(panel_alt_tema());
        let texto_c = color(texto_tema());
        let tenue_c = color(texto_tenue_tema());
        let acento_c = color(paleta.acento);
        let hover_c = color(paleta.hover());
        let acento = paleta.acento;
        let mut secciones = Vec::<AnyElement>::new();

        let interruptor = |id: &'static str,
                           titulo: Clave,
                           activo: bool,
                           foco: FocusHandle,
                           aplicar_campo: fn(&mut Ajustes, bool),
                           primera: bool,
                           ultima: bool| {
            let debil_c = debil.clone();
            let aplicar: Rc<dyn Fn(bool, &mut Window, &mut App)> =
                Rc::new(move |valor, _window, cx| {
                    debil_c
                        .update(cx, |this, cx| {
                            aplicar_campo(&mut this.ajustes, valor);
                            this.persistir_ajustes(cx);
                            cx.notify();
                        })
                        .ok();
                });
            esquinas_grupo(
                fila_interruptor_ajuste(
                    id,
                    SharedString::from(cadena(titulo)),
                    None,
                    activo,
                    foco,
                    acento,
                    texto_c,
                    tenue_c,
                    hover_c,
                    None,
                    aplicar,
                ),
                primera,
                ultima,
            )
            .into_any_element()
        };
        let seccion = |titulo: Clave, filas: Vec<AnyElement>| {
            seccion_ajustes(
                titulo,
                grupo_ajustes(filas, borde_c, panel_alt_c).into_any_element(),
                acento_c,
            )
            .into_any_element()
        };

        secciones.push(seccion(
            Clave::AjustesBarraReproduccion,
            vec![
                interruptor(
                    "toggle_pildora_barra",
                    Clave::AjustesPildoraSonora,
                    self.ajustes.pildora_barra,
                    modal.foco_pildora_barra.clone(),
                    |ajustes, valor| ajustes.pildora_barra = valor,
                    true,
                    false,
                ),
                interruptor(
                    "toggle_desenfoque_barra",
                    Clave::AjustesDesenfoqueBarra,
                    self.ajustes.desenfoque_barra,
                    modal.foco_desenfoque.clone(),
                    |ajustes, valor| ajustes.desenfoque_barra = valor,
                    false,
                    true,
                ),
            ],
        ));
        secciones.push(seccion(
            Clave::AjustesCasetera,
            vec![
                interruptor(
                    "toggle_pildora_casetera",
                    Clave::AjustesPildoraSonora,
                    self.ajustes.pildora_casetera,
                    modal.foco_pildora_casetera.clone(),
                    |ajustes, valor| ajustes.pildora_casetera = valor,
                    true,
                    false,
                ),
                interruptor(
                    "toggle_resplandor",
                    Clave::AjustesResplandor,
                    self.ajustes.efecto_resplandor,
                    modal.foco_resplandor.clone(),
                    |ajustes, valor| ajustes.efecto_resplandor = valor,
                    false,
                    false,
                ),
                interruptor(
                    "toggle_bobinas",
                    Clave::AjustesBobinas,
                    self.ajustes.bobinas,
                    modal.foco_bobinas.clone(),
                    |ajustes, valor| ajustes.bobinas = valor,
                    false,
                    true,
                ),
            ],
        ));
        div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_L))
            .w_full()
            .children(secciones)
            .into_any_element()
    }

    fn render_ajustes_app(
        &mut self,
        debil: &gpui::WeakEntity<Raiz>,
        _cx: &mut Context<Self>,
        paleta: PaletaAlbum,
    ) -> AnyElement {
        let Some(modal) = self.ajustes_modal.as_ref() else {
            return div().into_any_element();
        };
        let acento_creditos = color(acento_tema());
        let borde_c = color(borde_tema());
        let panel_alt_c = color(panel_alt_tema());
        let texto_c = color(texto_tema());
        let tenue_c = color(texto_tenue_tema());
        let peligro_c = color(peligro_tema());
        let hover_c = color(paleta.hover());
        let mut tarjetas = Vec::<AnyElement>::new();

        // Créditos
        let debil_dev = debil.clone();
        let debil_priv = debil.clone();
        let debil_iso = debil.clone();
        let paleta_iso = PaletaAlbum::del_tema();
        let (fondo_iso, cinta_iso) = crate::ui::barra_titulo::colores_iso(&paleta_iso);
        let brillo_iso = crate::ui::barra_titulo::oscurecido(fondo_iso);
        let fase_cinta = self.cinta_iso;
        let generacion_cinta = self.generacion_cinta_iso;
        let cinta: Option<AnyElement> = match fase_cinta {
            FaseCintaIso::Visible => Some(
                svg()
                    .path(RUTA_ISO_CINTA)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .text_color(color(cinta_iso))
                    .into_any_element(),
            ),
            FaseCintaIso::Ocultando => Some(
                svg()
                    .path(RUTA_ISO_CINTA)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .text_color(color(cinta_iso))
                    .with_animation(
                        SharedString::from(format!("iso_cinta_sale_{generacion_cinta}")),
                        Animation::new(std::time::Duration::from_millis(MS_FUNDIDO_CINTA_ISO))
                            .with_easing(ease_out_quint()),
                        |el, progreso| el.opacity(1.0 - progreso),
                    )
                    .into_any_element(),
            ),
            FaseCintaIso::Oculta => None,
            FaseCintaIso::Mostrando => Some(
                svg()
                    .path(RUTA_ISO_CINTA)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .text_color(color(cinta_iso))
                    .with_animation(
                        SharedString::from(format!("iso_cinta_entra_{generacion_cinta}")),
                        Animation::new(std::time::Duration::from_millis(MS_FUNDIDO_CINTA_ISO))
                            .with_easing(ease_out_quint()),
                        |el, progreso| el.opacity(progreso),
                    )
                    .into_any_element(),
            ),
        };
        let mut isotipo_el = div()
            .id("creditos_isotipo")
            .relative()
            .flex_shrink_0()
            .h(px(ALTO_ISO_CREDITOS))
            .w(px(ANCHO_ISO_CREDITOS))
            .child(
                svg()
                    .path(RUTA_ISO_FONDO)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .text_color(color(fondo_iso)),
            )
            .child(
                svg()
                    .path(RUTA_ISO_BRILLO)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .text_color(color(brillo_iso)),
            );
        if let Some(cinta) = cinta {
            isotipo_el = isotipo_el.child(div().absolute().inset_0().child(cinta));
        }
        isotipo_el = isotipo_el.on_click(move |_, _, cx| {
            debil_iso
                .update(cx, |this, cx| this.clic_cinta_iso(cx))
                .ok();
        });
        let dev = BotonRetro::nuevo("creditos_desarrollador", cadena(Clave::AjustesDesarrollador))
            .tamano(TamanoBoton::Sm)
            .mano()
            .icono_derecha(RUTA_ICONO_ENLACE)
            .colores(ColoresBoton {
                background: Hsla { a: 0.0, ..texto_c },
                foreground: acento_creditos,
                hover_background: panel_alt_c,
                border: None,
            })
            .foco(modal.foco_enlaces[0].clone())
            .on_click(move |_, _, cx| {
                let _ = &debil_dev;
                crate::utils::enlace::abrir(ENLACE_WEB);
                let _ = cx;
            });
        let privacidad = BotonRetro::nuevo(
            "creditos_privacidad",
            cadena(Clave::AjustesPrivacidad),
        )
        .tamano(TamanoBoton::Sm)
        .mano()
        .icono_derecha(RUTA_ICONO_ENLACE)
        .colores(ColoresBoton {
            background: Hsla { a: 0.0, ..texto_c },
            foreground: acento_creditos,
            hover_background: panel_alt_c,
            border: None,
        })
        .foco(modal.foco_enlaces[1].clone())
        .on_click(move |_, _, cx| {
            let _ = &debil_priv;
            crate::utils::enlace::abrir(ENLACE_PRIVACIDAD);
            let _ = cx;
        });
        let creditos = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(ESPACIO_S))
            .w_full()
            .pt(px(ESPACIO_S))
            .child(isotipo_el)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .pt(px(ESPACIO_S))
                    .child(
                        div()
                            .font_family(familia_titulo())
                            .text_size(px(TEXTO_L))
                            .text_color(acento_creditos)
                            .child(cadena(Clave::SidebarMarca)),
                    )
                    .child(
                        div()
                            .font_family(familia_titulo())
                            .text_size(px(TEXTO_L))
                            .text_color(tenue_c)
                            .child(env!("CARGO_PKG_VERSION")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .child(
                        div()
                            .text_size(px(TEXTO_S))
                            .text_color(tenue_c)
                            .child(cadena(Clave::AjustesHechoEn)),
                    )
                    .child(
                        svg()
                            .path(RUTA_ICONO_CORA)
                            .size(px(ICONO_S))
                            .text_color(acento_creditos),
                    )
                    .child(
                        div()
                            .text_size(px(TEXTO_S))
                            .text_color(tenue_c)
                            .child(cadena(Clave::AjustesPor)),
                    )
                    .child(dev),
            )
            .child(
                div()
                    .text_size(px(TEXTO_S))
                    .text_color(tenue_c)
                    .child(cadena(Clave::AjustesLicencia)),
            )
            .child(privacidad);
        tarjetas.push(creditos.into_any_element());

        // Actualizaciones. La versión MSIX de Microsoft Store no tiene
        // controles: se actualiza desde la Store.
        if crate::utils::actualizacion::es_tienda() {
            tarjetas.push(
                tarjeta_ajuste(
                    div()
                        .w_full()
                        .text_size(px(TEXTO_M))
                        .text_color(tenue_c)
                        .child(cadena(Clave::AjustesActualizacionesTienda))
                        .into_any_element(),
                    borde_c,
                    panel_alt_c,
                )
                .into_any_element(),
            );
        } else {
            let detenidas = self.ajustes.actualizaciones_detenidas;
            let mut filas_actualizacion = Vec::<AnyElement>::new();

            // «Detener actualizaciones» va primero; al activarlo solo queda su
            // fila.
            let debil_detener = debil.clone();
            let interruptor_detener = Interruptor::nuevo(
                "toggle_detener_actualizaciones",
                detenidas,
            )
            .colores(peligro_tema(), borde_tema(), panel_tema())
            .etiqueta(cadena(Clave::AjustesDetenerActualizaciones))
            .foco(modal.foco_detener_actualizaciones.clone())
            .on_change(move |valor, _, cx| {
                debil_detener
                    .update(cx, |this, cx| {
                        this.ajustes.actualizaciones_detenidas = valor;
                        this.persistir_ajustes(cx);
                        cx.notify();
                    })
                    .ok();
            });
            let debil_fila_detener = debil.clone();
            let foco_detener_clic = modal.foco_detener_actualizaciones.clone();
            let alternar_detener = !detenidas;
            let hover_rojo = crate::comps::tokens::peligro_hover();
            let fila_detener = div()
                .id("fila_detener_actualizaciones")
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(ESPACIO_S))
                .px(px(ESPACIO_L))
                .py(px(ESPACIO_M))
                .text_size(px(TEXTO_M))
                .text_color(peligro_c)
                .hover(move |estilo| estilo.bg(hover_rojo))
                .on_click(move |_, window, cx| {
                    foco_detener_clic.focus(window, cx);
                    debil_fila_detener
                        .update(cx, |this, cx| {
                            this.ajustes.actualizaciones_detenidas = alternar_detener;
                            this.persistir_ajustes(cx);
                            cx.notify();
                        })
                        .ok();
                })
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(cadena(Clave::AjustesDetenerActualizaciones)),
                )
                .child(interruptor_detener);
            filas_actualizacion.push(
                esquinas_grupo(fila_detener, false, detenidas).into_any_element(),
            );

            if !detenidas {
                let debil_auto = debil.clone();
                let debil_buscar = debil.clone();
                let fase = self.actualizacion.fase.clone();
                let (etiqueta_boton, boton_deshabilitado): (SharedString, bool) = match &fase {
                    FaseActualizacion::Buscando => {
                        (cadena(Clave::AjustesActualizacionBuscando).into(), true)
                    }
                    FaseActualizacion::Descargando => {
                        (cadena(Clave::AjustesActualizacionDescargando).into(), true)
                    }
                    FaseActualizacion::Lista { .. } => {
                        (cadena(Clave::AjustesActualizacionInstalar).into(), false)
                    }
                    FaseActualizacion::Instalando => {
                        (cadena(Clave::AjustesActualizacionInstalando).into(), true)
                    }
                    _ => (cadena(Clave::AjustesBuscarActualizacion).into(), false),
                };
                let estado_texto: SharedString = match &fase {
                    FaseActualizacion::AlDia => {
                        cadena(Clave::AjustesActualizacionAlDia).into()
                    }
                    FaseActualizacion::Error => {
                        cadena(Clave::AjustesActualizacionError).into()
                    }
                    FaseActualizacion::Lista { version, .. } => texto_con(
                        Clave::AjustesActualizacionDisponible,
                        &[("{version}", version)],
                    )
                    .into(),
                    _ => SharedString::from(""),
                };
                let interruptor = Interruptor::nuevo(
                    "toggle_actualizacion_automatica",
                    self.ajustes.actualizacion_automatica,
                )
                .colores(paleta.acento, borde_tema(), panel_tema())
                .etiqueta(cadena(Clave::AjustesInstalacionInmediata))
                .foco(modal.foco_autoactualizar.clone())
                .on_change(move |valor, _, cx| {
                    debil_auto
                        .update(cx, |this, cx| {
                            this.ajustes.actualizacion_automatica = valor;
                            this.persistir_ajustes(cx);
                            cx.notify();
                        })
                        .ok();
                });
                let boton = BotonRetro::nuevo("buscar_actualizacion", etiqueta_boton)
                    .tamano(TamanoBoton::Sm)
                    .foco(modal.foco_buscar_actualizacion.clone())
                    .deshabilitado(boton_deshabilitado)
                    .on_click(move |_, _, cx| {
                        debil_buscar
                            .update(cx, |this, cx| this.activar_actualizacion_manual(cx))
                            .ok();
                    });
                let boton = div()
                    .id("buscar_actualizacion_wrap")
                    .flex()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(boton);
                let debil_fila_auto = debil.clone();
                let foco_auto_clic = modal.foco_autoactualizar.clone();
                let alternar_auto = !self.ajustes.actualizacion_automatica;
                let fila_interruptor = div()
                    .id("fila_actualizacion_automatica")
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(ESPACIO_S))
                    .px(px(ESPACIO_L))
                    .py(px(ESPACIO_S))
                    .hover(move |estilo| estilo.bg(hover_c))
                    .on_click(move |_, window, cx| {
                        foco_auto_clic.focus(window, cx);
                        debil_fila_auto
                            .update(cx, |this, cx| {
                                this.ajustes.actualizacion_automatica = alternar_auto;
                                this.persistir_ajustes(cx);
                                cx.notify();
                            })
                            .ok();
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(TEXTO_M))
                            .text_color(texto_c)
                            .child(cadena(Clave::AjustesInstalacionInmediata)),
                    )
                    .child(interruptor);
                let fila_estado = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(ESPACIO_M))
                    .w_full()
                    .px(px(ESPACIO_L))
                    .py(px(ESPACIO_M))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(TEXTO_S))
                            .text_color(tenue_c)
                            .child(estado_texto),
                    )
                    .child(boton);
                filas_actualizacion.push(fila_interruptor.into_any_element());
                filas_actualizacion.push(fila_estado.into_any_element());
            }

            let mut tarjeta = div()
                .w_full()
                .flex()
                .flex_col()
                .rounded(px(RADIO_GRUPO_AJUSTES))
                .border_1()
                .border_color(borde_c)
                .bg(panel_alt_c)
                .overflow_hidden()
                .child(
                    div()
                        .px(px(ESPACIO_L))
                        .pt(px(ESPACIO_M))
                        .pb(px(ESPACIO_S))
                        .text_size(px(TEXTO_S))
                        .text_color(tenue_c)
                        .child(cadena(Clave::AjustesActualizacionesTitulo)),
                );
            for (indice, fila) in filas_actualizacion.into_iter().enumerate() {
                if indice > 0 {
                    tarjeta = tarjeta.child(div().w_full().h(px(1.0)).bg(borde_c));
                }
                tarjeta = tarjeta.child(fila);
            }
            tarjetas.push(tarjeta.into_any_element());
        }

        div().flex().flex_col().gap(px(ESPACIO_M)).w_full().children(tarjetas).into_any_element()
    }

    fn render_ajustes_carpetas(
        &mut self,
        debil: &gpui::WeakEntity<Raiz>,
        _cx: &mut Context<Self>,
        window: &Window,
        paleta: PaletaAlbum,
    ) -> AnyElement {
        let Some(modal) = self.ajustes_modal.as_ref() else {
            return div().into_any_element();
        };
        let borde_c = color(borde_tema());
        let panel_c = color(panel_tema());
        let panel_alt_c = color(panel_alt_tema());
        let texto_c = color(texto_tema());
        let tenue_c = color(texto_tenue_tema());
        let acento_c = color(paleta.acento);
        let carpetas = modal.carpetas_borrador.clone();
        let puede_agregar = carpetas.len() < ajustes::MAX_CARPETAS;
        let eligiendo = self.eligiendo_carpeta;
        let por_defecto = ajustes::carpeta_musica_por_defecto();
        let por_defecto_disponible =
            por_defecto.is_dir() && !carpetas.contains(&por_defecto) && puede_agregar;

        let mut lista = div().flex().flex_col().gap(px(ESPACIO_S)).w_full();
        for (indice, ruta) in carpetas.iter().enumerate() {
            let debil_fila = debil.clone();
            let debil_x = debil.clone();
            let foco_fila = modal
                .focos_carpetas
                .get(indice)
                .cloned()
                .unwrap_or_else(|| modal.foco_panel.clone());
            let foco_quitar = modal
                .focos_carpeta_quitar
                .get(indice)
                .cloned()
                .unwrap_or_else(|| modal.foco_panel.clone());
            let foco_fila_clic = foco_fila.clone();
            let foco_quitar_clic = foco_quitar.clone();
            let enfocado_fila = crate::comps::foco::anillo_visible(Some(&foco_fila), window);
            let enfocado_x = crate::comps::foco::anillo_visible(Some(&foco_quitar), window);
            let mut boton_x = div()
                .id(SharedString::from(format!("ajustes_carpeta_x_{indice}")))
                .relative()
                .size(px(LADO_BOTON_QUITAR))
                .flex()
                .items_center()
                .justify_center()
                .child(crate::comps::foco::observar_foco(foco_quitar.clone()))
                .track_focus(&foco_quitar)
                .focusable()
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    foco_quitar_clic.focus(window, cx);
                    debil_x
                        .update(cx, |this, cx| {
                            if let Some(modal) = this.ajustes_modal.as_mut() {
                                ajustes::quitar_carpeta_borrador(
                                    &mut modal.carpetas_borrador,
                                    indice,
                                );
                            }
                            cx.notify();
                        })
                        .ok();
                })
                .child(
                    svg()
                        .path(RUTA_ICONO_QUITAR)
                        .size(px(ICONO_S))
                        .text_color(tenue_c),
                );
            if enfocado_x {
                boton_x = boton_x.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
            }
            let fila = div()
                .id(SharedString::from(format!("ajustes_carpeta_{indice}")))
                .relative()
                .flex()
                .items_center()
                .gap(px(ESPACIO_S))
                .w_full()
                .h(px(40.0))
                .px(px(ESPACIO_M))
                .rounded(px(10.0))
                .bg(panel_c)
                .when(enfocado_fila, |el| {
                    el.child(crate::comps::pintura::anillo_foco_pixelado(2.0))
                })
                .child(crate::comps::foco::observar_foco(foco_fila.clone()))
                .track_focus(&foco_fila)
                .focusable()
                .on_click(move |evento, window, cx| {
                    foco_fila_clic.focus(window, cx);
                    let doble = matches!(
                        evento,
                        gpui::ClickEvent::Mouse(mouse) if mouse.down.click_count >= 2
                    );
                    if doble {
                        debil_fila
                            .update(cx, |this, cx| {
                                this.anadir_carpeta_ajustes(Some(indice), cx)
                            })
                            .ok();
                    }
                })
                .child(
                    svg()
                        .path(RUTA_ICONO_CARPETA)
                        .size(px(ICONO_M))
                        .flex_shrink_0()
                        .text_color(tenue_c),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(TEXTO_M))
                        .text_color(acento_c)
                        .child(ruta.display().to_string()),
                )
                .child(boton_x);
            lista = lista.child(fila);
        }
        if carpetas.is_empty() {
            lista = lista.child(
                div()
                    .text_size(px(TEXTO_S))
                    .text_color(tenue_c)
                    .child(cadena(Clave::BienvenidaSinCarpetas)),
            );
        }

        let debil_agregar = debil.clone();
        let debil_defecto = debil.clone();
        let agregar = BotonRetro::nuevo("ajustes_agregar", cadena(Clave::AjustesAgregarCarpeta))
            .tamano(TamanoBoton::Sm)
            .icono(RUTA_ICONO_MAS)
            .colores(ColoresBoton::secundario())
            .foco(modal.foco_agregar.clone())
            .deshabilitado(!puede_agregar || eligiendo)
            .on_click(move |_, _, cx| {
                debil_agregar
                    .update(cx, |this, cx| this.anadir_carpeta_ajustes(None, cx))
                    .ok();
            });
        let defecto = BotonRetro::nuevo(
            "ajustes_por_defecto",
            cadena(Clave::BienvenidaUsarPorDefecto),
        )
        .tamano(TamanoBoton::Sm)
        .icono(RUTA_ICONO_CARPETA)
        .colores(ColoresBoton::secundario())
        .foco(modal.foco_defecto.clone())
        .deshabilitado(!por_defecto_disponible || eligiendo)
        .on_click(move |_, _, cx| {
            debil_defecto
                .update(cx, |this, cx| {
                    let anadida = if let Some(modal) = this.ajustes_modal.as_mut() {
                        ajustes::agregar_carpeta_borrador(
                            &mut modal.carpetas_borrador,
                            ajustes::carpeta_musica_por_defecto(),
                        )
                    } else {
                        true
                    };
                    if !anadida {
                        this.mostrar_aviso(cadena(Clave::AvisoCarpetaNoValida), true, cx);
                    }
                    cx.notify();
                })
                .ok();
        });
        let hay_cambios = modal.carpetas_borrador != self.ajustes.carpetas();
        let debil_aplicar = debil.clone();
        let debil_cancelar = debil.clone();
        let aplicar = BotonRetro::nuevo("ajustes_aplicar_carpetas", cadena(Clave::BienvenidaAceptar))
            .tamano(TamanoBoton::Sm)
            .icono(RUTA_ICONO_GUARDAR)
            .colores(ColoresBoton::primario_paleta(&paleta))
            .foco(modal.foco_aplicar.clone())
            .deshabilitado(!hay_cambios || eligiendo)
            .on_click(move |_, _, cx| {
                debil_aplicar
                    .update(cx, |this, cx| this.aplicar_carpetas_ajustes(cx))
                    .ok();
            });
        let cancelar =
            BotonRetro::nuevo("ajustes_cancelar_carpetas", cadena(Clave::ComunCancelar))
                .tamano(TamanoBoton::Sm)
                .colores(ColoresBoton::secundario())
                .foco(modal.foco_cancelar.clone())
                .deshabilitado(!hay_cambios || eligiendo)
                .on_click(move |_, _, cx| {
                    debil_cancelar
                        .update(cx, |this, cx| {
                            if let Some(modal) = this.ajustes_modal.as_mut() {
                                modal.carpetas_borrador = this.ajustes.carpetas();
                            }
                            cx.notify();
                        })
                        .ok();
                });

        let ayuda = div()
            .w_full()
            .text_size(px(TEXTO_S))
            .text_color(tenue_c)
            .child(if eligiendo {
                cadena(Clave::AjustesAbriendoExplorador)
            } else if !puede_agregar {
                cadena(Clave::AjustesMaximoCarpetas)
            } else {
                cadena(Clave::AjustesDobleClicRuta)
            });
        let acciones_carpetas = div()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .w_full()
            .child(agregar)
            .child(defecto);
        let pie_carpetas = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(ESPACIO_S))
            .w_full()
            .child(cancelar)
            .child(aplicar);

        let seccion_carpetas = div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_M))
            .w_full()
            .child(lista)
            .child(acciones_carpetas)
            .child(ayuda)
            .child(pie_carpetas);

        let debil_reindex = debil.clone();
        let reindexar = BotonRetro::nuevo(
            "reescanear_coleccion",
            if modal.escaneando {
                cadena(Clave::AjustesReescaneando)
            } else {
                cadena(Clave::AjustesReescanear)
            },
        )
        .tamano(TamanoBoton::Sm)
        .colores(ColoresBoton::secundario())
        .foco(modal.foco_reindexar.clone())
        .deshabilitado(modal.escaneando || hay_cambios)
        .on_click(move |_, _, cx| {
            debil_reindex
                .update(cx, |this, cx| this.reindexar_completo(cx))
                .ok();
        });
        let debil_detectar = debil.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_M))
            .w_full()
            .child(
                tarjeta_ajuste(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(ESPACIO_M))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(ESPACIO_S))
                                .text_size(px(TEXTO_M))
                                .text_color(texto_c)
                                .child(
                                    svg()
                                        .path(RUTA_ICONO_CARPETA)
                                        .size(px(ICONO_M))
                                        .text_color(tenue_c),
                                )
                                .child(cadena(Clave::AjustesPestanaCarpetas)),
                        )
                        .child(seccion_carpetas)
                        .into_any_element(),
                    borde_c,
                    panel_alt_c,
                )
                .into_any_element(),
            )
            .child(
                grupo_ajustes(
                    vec![
                        esquinas_grupo(
                            fila_interruptor_ajuste(
                                "toggle_detectar_cambios_carpetas",
                                SharedString::from(cadena(Clave::AjustesDeteccion)),
                                None,
                                self.ajustes.detectar_cambios,
                                modal.foco_detectar.clone(),
                                paleta.acento,
                                texto_c,
                                tenue_c,
                                color(paleta.hover()),
                                None,
                                Rc::new(move |valor, _window, cx| {
                                    debil_detectar
                                        .update(cx, |this, cx| this.alternar_deteccion(valor, cx))
                                        .ok();
                                }),
                            ),
                            true,
                            false,
                        )
                        .into_any_element(),
                        fila_ajuste(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(ESPACIO_M))
                                .w_full()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .text_size(px(TEXTO_M))
                                        .text_color(texto_c)
                                        .child(cadena(Clave::AjustesReindexar)),
                                )
                                .child(reindexar)
                                .into_any_element(),
                        )
                        .into_any_element(),
                    ],
                    borde_c,
                    panel_alt_c,
                )
                .into_any_element(),
            )
            .into_any_element()
    }
}

/// Contenido de la fila de tema: etiqueta y selector segmentado unido.
pub(super) fn fila_tema(
    tema_actual: TemaAplicacion,
    focos: [FocusHandle; 3],
    debil: gpui::WeakEntity<Raiz>,
    en_bienvenida: bool,
    paleta: &PaletaAlbum,
    window: &Window,
) -> Div {
    let panel_c = color(panel_tema());
    let borde_c = color(borde_tema());
    let texto_c = color(texto_tema());
    let acento = color(paleta.acento);
    let tinte = color(paleta.hover());
    let hover_c = color(paleta.hover());
    let opciones = [
        ("tema_claro", Clave::AjustesTemaClaro, TemaAplicacion::Claro),
        ("tema_oscuro", Clave::AjustesTemaOscuro, TemaAplicacion::Oscuro),
        ("tema_sistema", Clave::AjustesTemaSistema, TemaAplicacion::Sistema),
    ];
    let mut grupo = div()
        .flex()
        .items_center()
        .gap(px(2.0))
        .p(px(RELLENO_GRUPO_AJUSTES))
        .rounded(px(RADIO_GRUPO_AJUSTES))
        .bg(panel_c)
        .border_1()
        .border_color(borde_c);
    for (indice, (id, etiqueta, valor)) in opciones.into_iter().enumerate() {
        let activo = valor == tema_actual;
        let foco = focos[indice].clone();
        let foco_clic = foco.clone();
        let debil_chip = debil.clone();
        let mut segmento = div()
            .id(SharedString::from(id))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .h(px(28.0))
            .min_w(px(72.0))
            .px(px(ESPACIO_S))
            .rounded(px(if activo { RADIO_SEGMENTO_ACTIVO } else { RADIO_SEGMENTO }))
            .border_2()
            .border_color(if activo {
                acento
            } else {
                Hsla { a: 0.0, ..borde_c }
            })
            .bg(if activo {
                tinte
            } else {
                Hsla { a: 0.0, ..panel_c }
            })
            .text_size(px(TEXTO_M))
            .text_color(if activo { acento } else { texto_c })
            .hover(move |estilo| {
                if activo {
                    estilo
                } else {
                    estilo.bg(hover_c).text_color(acento)
                }
            })
            .track_focus(&foco)
            .focusable()
            .on_click(move |_, window, cx| {
                foco_clic.focus(window, cx);
                debil_chip
                    .update(cx, |this, cx| {
                        if en_bienvenida {
                            this.fijar_tema_bienvenida(valor, window, cx);
                        } else {
                            this.aplicar_tema(valor, window, cx);
                        }
                    })
                    .ok();
            })
            .child(cadena(etiqueta));
        if crate::comps::foco::anillo_visible(Some(&foco), window) {
            segmento = segmento.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
        }
        segmento = segmento.child(crate::comps::foco::observar_foco(foco));
        grupo = grupo.child(segmento);
    }
    div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .gap(px(ESPACIO_L))
        .child(
            div()
                .text_size(px(TEXTO_M))
                .text_color(texto_c)
                .child(cadena(Clave::AjustesTema)),
        )
        .child(grupo)
}

/// Tarjeta de tema idéntica en Ajustes y en la bienvenida.
pub(super) fn render_tarjeta_tema(
    tema_actual: TemaAplicacion,
    focos: [FocusHandle; 3],
    debil: gpui::WeakEntity<Raiz>,
    en_bienvenida: bool,
    paleta: &PaletaAlbum,
    window: &Window,
) -> AnyElement {
    let borde_c = color(borde_tema());
    let fondo_c = color(panel_alt_tema());
    tarjeta_ajuste(
        fila_tema(tema_actual, focos, debil, en_bienvenida, paleta, window).into_any_element(),
        borde_c,
        fondo_c,
    )
    .into_any_element()
}

/// Fila del tamaño global de la interfaz: porcentaje y deslizador de pasos.
fn render_fila_escala(
    escala_actual: EscalaInterfaz,
    foco: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    debil: gpui::WeakEntity<Raiz>,
    paleta: &PaletaAlbum,
) -> Div {
    let texto_c = color(texto_tema());
    let tenue_c = color(texto_tenue_tema());
    let acento = color(paleta.acento);
    let tinte = color(paleta.hover());
    let panel_c = color(panel_tema());
    let pasos = EscalaInterfaz::TODAS.len();
    let fraccion = escala_actual.indice() as f32 / (pasos - 1) as f32;
    let foco_inicio = foco.clone();
    let foco_observado = foco.clone();
    let debil_cambio = debil.clone();
    let debil_soltar = debil;
    let deslizador = Deslizador::nuevo("escala_interfaz", fraccion, bounds, move |valor, _, cx| {
        let escala = escala_desde_fraccion(valor);
        debil_cambio
            .update(cx, |this, cx| {
                if let Some(modal) = this.ajustes_modal.as_mut()
                    && modal.escala_previa != Some(escala)
                {
                    modal.escala_previa = Some(escala);
                    cx.notify();
                }
            })
            .ok();
    })
    .foco(foco)
    .mediano()
    .pasos(pasos)
    .centrado()
    .marcas_colores(color(paleta.sobre_acento), tenue_c)
    .relleno(acento)
    .carril_paleta(panel_c)
    .resalte_foco(tinte)
    .al_iniciar(move |window, cx| {
        foco_inicio.focus(window, cx);
    })
    .al_soltar(move |_window, cx| {
        debil_soltar
            .update(cx, |this, cx| {
                let escala = this
                    .ajustes_modal
                    .as_mut()
                    .and_then(|modal| modal.escala_previa.take());
                if let Some(escala) = escala {
                    this.aplicar_escala_ui(escala, cx);
                }
                cx.notify();
            })
            .ok();
    });
    div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(ESPACIO_M))
        .w_full()
        .child(crate::comps::foco::observar_foco(foco_observado))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(ESPACIO_L))
                .w_full()
                .child(
                    div()
                        .text_size(px(TEXTO_M))
                        .text_color(texto_c)
                        .child(cadena(Clave::AjustesZoom)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(28.0))
                        .px(px(ESPACIO_M))
                        .rounded(px(RADIO_GRUPO_AJUSTES))
                        .bg(tinte)
                        .text_size(px(TEXTO_M))
                        .text_color(acento)
                        .child(format!("{}%", escala_actual.porcentaje())),
                ),
        )
        .child(
            div()
                .w_full()
                .px(px(ESPACIO_M))
                .child(deslizador),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .text_size(px(TEXTO_S))
                .text_color(tenue_c)
                .child(cadena(Clave::AjustesEscalaMenor))
                .child(cadena(Clave::AjustesEscalaMayor)),
        )
}

/// Disparador de desplegable de Ajustes y Bienvenida: botón pixelado con
/// flecha giratoria y canvas de anclaje.
#[allow(clippy::too_many_arguments)]
fn trigger_desplegable(
    id: &'static str,
    etiqueta: SharedString,
    ancho: f32,
    abierto: bool,
    foco: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    al_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    _window: &Window,
    paleta: &PaletaAlbum,
) -> Div {
    let colores = if abierto {
        ColoresBoton {
            background: color(paleta.hover()),
            foreground: color(paleta.acento),
            hover_background: color(paleta.hover()),
            border: None,
        }
    } else {
        ColoresBoton::secundario()
    };
    let boton = BotonRetro::nuevo(id, etiqueta)
        .tamano(TamanoBoton::Sm)
        .icono_derecha(RUTA_ICONO_FLECHA_ABAJO)
        .icono_derecha_girado(abierto)
        .ancho(ancho)
        .justificar_entre(true)
        .colores(colores)
        .foco(foco)
        .on_click(al_click);
    div()
        .relative()
        .w(px(ancho))
        .child(
            canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
        .child(boton)
}

/// Opción de desplegable con la apariencia de los menús contextuales: check
/// para la activa, borde de foco y hover animado.
#[allow(clippy::too_many_arguments)]
fn opcion_desplegable(
    id_fila: SharedString,
    etiqueta: SharedString,
    seleccionada: bool,
    resaltada: bool,
    enfocada: bool,
    foco: Option<FocusHandle>,
    acento: Hsla,
    texto_c: Hsla,
    hover_c: Hsla,
    al_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    al_hover: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let borde_item = if enfocada {
        color(crate::tema::anillo_foco())
    } else {
        Hsla { a: 0.0, ..texto_c }
    };
    let mut fila = div()
        .id(id_fila.clone())
        .relative()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(SEPARACION_TRIGGER_DESPLEGABLE))
        .h(px(crate::ui::menus::ALTO_ITEM_MENU))
        .w_full()
        .flex_shrink_0()
        .px(px(ESPACIO_S))
        .border_2()
        .border_color(borde_item)
        .rounded(px(4.0))
        .text_size(px(TEXTO_M))
        .text_color(if seleccionada { acento } else { texto_c })
        .child(div().min_w(px(0.0)).truncate().child(etiqueta));
    if seleccionada {
        fila = fila.child(
            svg()
                .path(RUTA_ICONO_SELECCIONAR_LLENO)
                .size(px(ICONO_M))
                .flex_shrink_0()
                .text_color(acento),
        );
    }
    fila = fila
        .on_hover(move |hovered, window, cx| al_hover(*hovered, window, cx))
        .on_click(move |evento, window, cx| al_click(evento, window, cx));
    if let Some(foco) = foco {
        fila = fila.track_focus(&foco);
    }
    crate::ui::menus::fondo_hover_menu(
        fila,
        id_fila,
        (resaltada && !seleccionada) || enfocada,
        enfocada,
        hover_c,
    )
}

/// Contenido de la fila de idioma.
#[allow(clippy::too_many_arguments)]
pub(super) fn fila_idioma(
    idioma_actual: IdiomaPreferido,
    abierto: bool,
    ancho: f32,
    foco: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    debil: gpui::WeakEntity<Raiz>,
    en_bienvenida: bool,
    window: &Window,
    paleta: &PaletaAlbum,
) -> Div {
    let texto_c = color(texto_tema());
    let tenue_c = color(texto_tenue_tema());
    let idioma_indice = indice_idioma(idioma_actual);
    let debil_clic = debil.clone();
    let foco_clic = foco.clone();
    let boton = trigger_desplegable(
        "desplegable_idioma",
        SharedString::from(ETIQUETAS_IDIOMA[idioma_indice]),
        ancho,
        abierto,
        foco,
        bounds,
        move |_, window, cx| {
            let foco_trigger = foco_clic.clone();
            debil_clic
                .update(cx, |this, cx| this.alternar_desplegable_idioma(en_bienvenida, cx))
                .ok();
            window.focus(&foco_trigger, cx);
        },
        window,
        paleta,
    );
    div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .gap(px(ESPACIO_L))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(ESPACIO_S))
                .text_size(px(TEXTO_M))
                .text_color(texto_c)
                .child(
                    svg()
                        .path(RUTA_ICONO_TRADUCIR)
                        .size(px(ICONO_M))
                        .text_color(tenue_c),
                )
                .child(cadena(Clave::AjustesIdioma)),
        )
        .child(boton)
}

/// Tarjeta de idioma idéntica en Ajustes y en la bienvenida.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_tarjeta_idioma(
    idioma_actual: IdiomaPreferido,
    abierto: bool,
    ancho: f32,
    foco: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    debil: gpui::WeakEntity<Raiz>,
    en_bienvenida: bool,
    window: &Window,
    paleta: &PaletaAlbum,
) -> AnyElement {
    let borde_c = color(borde_tema());
    let fondo_c = color(panel_alt_tema());
    tarjeta_ajuste(
        fila_idioma(
            idioma_actual,
            abierto,
            ancho,
            foco,
            bounds,
            debil,
            en_bienvenida,
            window,
            paleta,
        )
        .into_any_element(),
        borde_c,
        fondo_c,
    )
    .into_any_element()
}

impl Raiz {
    fn desplegable_idioma_activo(&self, en_bienvenida: bool) -> bool {
        if en_bienvenida {
            self.bienvenida_desplegable_abierto && !self.bienvenida_desplegable_cerrando
        } else {
            self.ajustes_modal.as_ref().is_some_and(|modal| {
                modal.desplegable_abierto == Some(DesplegableAjustes::Idioma)
                    && !modal.desplegable_cerrando
            })
        }
    }

    pub(super) fn alternar_desplegable_idioma(
        &mut self,
        en_bienvenida: bool,
        cx: &mut Context<Self>,
    ) {
        if self.desplegable_idioma_activo(en_bienvenida) {
            self.cerrar_desplegable_idioma_contexto(en_bienvenida, cx);
        } else {
            self.abrir_desplegable_idioma_contexto(en_bienvenida, cx);
        }
    }

    pub(super) fn abrir_desplegable_idioma_contexto(
        &mut self,
        en_bienvenida: bool,
        cx: &mut Context<Self>,
    ) {
        if en_bienvenida {
            let resaltado = indice_idioma(self.bienvenida_idioma);
            self.bienvenida_desplegable_abierto = true;
            self.bienvenida_desplegable_resaltado = resaltado;
            self.bienvenida_desplegable_cerrando = false;
            self.bienvenida_desplegable_generacion =
                self.bienvenida_desplegable_generacion.wrapping_add(1);
            cx.notify();
        } else {
            self.abrir_desplegable_ajustes(DesplegableAjustes::Idioma, cx);
        }
    }

    pub(super) fn cerrar_desplegable_idioma_contexto(
        &mut self,
        en_bienvenida: bool,
        cx: &mut Context<Self>,
    ) {
        if !en_bienvenida {
            self.cerrar_desplegable_ajustes(cx);
            return;
        }
        if !self.bienvenida_desplegable_abierto || self.bienvenida_desplegable_cerrando {
            return;
        }
        self.bienvenida_desplegable_cerrando = true;
        self.bienvenida_desplegable_generacion =
            self.bienvenida_desplegable_generacion.wrapping_add(1);
        let generacion = self.bienvenida_desplegable_generacion;
        let espera = espera_cierre_menu(cx.reduce_motion());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this.bienvenida_desplegable_generacion == generacion
                    && this.bienvenida_desplegable_cerrando
                {
                    this.bienvenida_desplegable_abierto = false;
                    this.bienvenida_desplegable_cerrando = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn fijar_resaltado_idioma_contexto(
        &mut self,
        en_bienvenida: bool,
        indice: usize,
        cx: &mut Context<Self>,
    ) {
        if en_bienvenida {
            if self.bienvenida_desplegable_resaltado != indice {
                self.bienvenida_desplegable_resaltado = indice;
                cx.notify();
            }
        } else {
            self.fijar_resaltado_desplegable(indice, cx);
        }
    }

    fn elegir_idioma_contexto(
        &mut self,
        en_bienvenida: bool,
        indice: usize,
        cx: &mut Context<Self>,
    ) {
        if en_bienvenida {
            let idioma = idioma_desde_indice(indice);
            self.fijar_idioma_bienvenida(idioma, cx);
            self.cerrar_desplegable_idioma_contexto(true, cx);
            cx.notify();
        } else {
            self.elegir_opcion_desplegable(DesplegableAjustes::Idioma, indice, cx);
        }
    }

    pub(super) fn render_desplegable_idioma_overlay(
        &self,
        en_bienvenida: bool,
        debil: gpui::WeakEntity<Raiz>,
        window: &mut Window,
        cx: &mut App,
        paleta: &PaletaAlbum,
    ) -> Option<AnyElement> {
        let (resaltado, cerrando, generacion, bounds, trigger, focos_opcion) = if en_bienvenida {
            if !self.bienvenida_desplegable_abierto {
                return None;
            }
            (
                self.bienvenida_desplegable_resaltado,
                self.bienvenida_desplegable_cerrando,
                self.bienvenida_desplegable_generacion,
                Rc::clone(&self.bounds_bienvenida_idioma),
                self.foco_bienvenida_idioma.clone(),
                self.focos_bienvenida_idioma_opcion.to_vec(),
            )
        } else {
            let modal = self.ajustes_modal.as_ref()?;
            if modal.desplegable_abierto != Some(DesplegableAjustes::Idioma) {
                return None;
            }
            (
                modal.desplegable_resaltado,
                modal.desplegable_cerrando,
                modal.desplegable_generacion,
                Rc::clone(&modal.bounds_idioma),
                modal.foco_idioma.clone(),
                modal.focos_idioma_opcion.to_vec(),
            )
        };
        let acento = color(paleta.acento);
        let texto_c = color(texto_tema());
        let opciones: Vec<SharedString> = ETIQUETAS_IDIOMA
            .into_iter()
            .map(SharedString::from)
            .collect();
        let idioma_actual = if en_bienvenida {
            self.bienvenida_idioma
        } else {
            self.ajustes.idioma
        };
        let seleccionado = indice_idioma(idioma_actual);
        let rect = bounds.get();
        let viewport = window.viewport_size();
        let ancho_viewport = a_diseno(f32::from(viewport.width));
        let alto_viewport = a_diseno(f32::from(viewport.height));
        let derecha = a_diseno(f32::from(rect.right()));
        let ancho_panel = ancho_panel_desplegable(DesplegableAjustes::Idioma, window)
            .min((ancho_viewport - 16.0).max(80.0));
        let alto_panel = opciones.len() as f32 * crate::ui::menus::ALTO_ITEM_MENU
            + PADDING_PANEL_DESPLEGABLE * 2.0
            + BORDE_DESPLEGABLE;
        let izquierda = if f32::from(rect.size.width) > 0.5 {
            (derecha - ancho_panel)
                .min(ancho_viewport - ancho_panel - 8.0)
                .max(8.0)
        } else {
            (ancho_viewport - ancho_panel) / 2.0
        };
        let direccion_arriba = f32::from(rect.size.width) > 0.5
            && a_diseno(f32::from(rect.bottom())) + alto_panel + MARGEN_PANEL_DESPLEGABLE
                > alto_viewport - 8.0;
        let arriba = if direccion_arriba {
            (a_diseno(f32::from(rect.top())) - alto_panel - MARGEN_PANEL_DESPLEGABLE).max(8.0)
        } else if f32::from(rect.size.width) > 0.5 {
            a_diseno(f32::from(rect.bottom())) + MARGEN_PANEL_DESPLEGABLE
        } else {
            120.0
        };
        let debil_fondo = debil.clone();
        let foco_fondo = trigger.clone();
        let fondo = div()
            .id("desplegable_ajustes_fondo")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                debil_fondo
                    .update(cx, |this, cx| {
                        this.cerrar_desplegable_idioma_contexto(en_bienvenida, cx)
                    })
                    .ok();
                window.focus(&foco_fondo, cx);
            });
        let mut contenido = div()
            .id(SharedString::from(format!(
                "desplegable_ajustes_panel_idioma_{generacion}"
            )))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(ancho_panel - 2.0))
            .p(px(ESPACIO_S));
        for (indice, etiqueta) in opciones.into_iter().enumerate() {
            let seleccionada = indice == seleccionado;
            let resaltada = indice == resaltado;
            let foco = focos_opcion.get(indice).cloned();
            let enfocada = foco.as_ref().is_some_and(|foco| {
                crate::comps::foco::modo_teclado() && foco.is_focused(window)
            });
            let debil_op = debil.clone();
            let debil_hover_op = debil.clone();
            let foco_trigger_op = trigger.clone();
            let id_fila = SharedString::from(format!(
                "desplegable_ajustes_opcion_idioma_{generacion}_{indice}"
            ));
            contenido = contenido.child(opcion_desplegable(
                id_fila,
                etiqueta,
                seleccionada,
                resaltada,
                enfocada,
                foco,
                acento,
                texto_c,
                color(paleta.hover()),
                move |_, window, cx| {
                    debil_op
                        .update(cx, |this, cx| {
                            this.elegir_idioma_contexto(en_bienvenida, indice, cx)
                        })
                        .ok();
                    window.focus(&foco_trigger_op, cx);
                },
                move |hovered, _window, cx| {
                    if hovered {
                        debil_hover_op
                            .update(cx, |this, cx| {
                                this.fijar_resaltado_idioma_contexto(en_bienvenida, indice, cx);
                            })
                            .ok();
                    }
                },
            ));
        }
        let panel = div()
            .occlude()
            .absolute()
            .rounded(px(6.0))
            .bg(color(paleta.panel_menu()))
            .border_1()
            .border_color(color(paleta.borde))
            .shadow(sombra_menu())
            .font_family(familia_ui())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(contenido);
        let desde_derecha = f32::from(rect.size.width) > 0.5
            && (izquierda + ancho_panel - derecha).abs() < 0.5;
        let esquina = match (desde_derecha, direccion_arriba) {
            (false, false) => EsquinaDespliegue::ArribaIzquierda,
            (true, false) => EsquinaDespliegue::ArribaDerecha,
            (false, true) => EsquinaDespliegue::AbajoIzquierda,
            (true, true) => EsquinaDespliegue::AbajoDerecha,
        };
        let animado = panel_desplegable(
            panel,
            "desplegable_ajustes_anim_idioma",
            "desplegable_ajustes_idioma",
            generacion,
            cerrando,
            CajaDespliegue {
                izquierda,
                arriba,
                ancho: ancho_panel,
                alto_estimado: alto_panel,
                borde: 1.0,
                esquina,
            },
            window,
            cx,
        );
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(fondo)
                .child(animado)
                .into_any_element(),
        )
    }
}

/// Fila de ajuste con interruptor: toda la fila alterna y enfoca el control.
#[allow(clippy::too_many_arguments)]
fn fila_interruptor_ajuste(
    id: &'static str,
    titulo: SharedString,
    ayuda: Option<SharedString>,
    activo: bool,
    foco: FocusHandle,
    acento: u32,
    texto_c: Hsla,
    tenue_c: Hsla,
    hover_c: Hsla,
    alto: Option<f32>,
    aplicar: Rc<dyn Fn(bool, &mut Window, &mut App)>,
) -> Stateful<Div> {
    let aplicar_interruptor = Rc::clone(&aplicar);
    let foco_interruptor = foco.clone();
    let foco_tarjeta = foco;
    let alternar = !activo;
    let etiqueta_interruptor = titulo.clone();
    let texto = div()
        .flex()
        .flex_col()
        .gap(px(ESPACIO_S))
        .flex_1()
        .min_w(px(0.0))
        .child(
            div()
                .text_size(px(TEXTO_M))
                .text_color(texto_c)
                .child(titulo),
        );
    let texto = match ayuda {
        Some(ayuda) => texto.child(
            div()
                .w_full()
                .text_size(px(TEXTO_S))
                .text_color(tenue_c)
                .child(ayuda),
        ),
        None => texto,
    };
    let fila = div()
        .id(SharedString::from(format!("tarjeta_{id}")))
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(ESPACIO_S))
        .px(px(ESPACIO_S))
        .hover(move |estilo| estilo.bg(hover_c))
        .on_click(move |_, window, cx| {
            foco_tarjeta.focus(window, cx);
            aplicar(alternar, window, cx);
        })
        .child(texto)
        .child(
            Interruptor::nuevo(id, activo)
                .colores(acento, borde_tema(), panel_tema())
                .etiqueta(etiqueta_interruptor)
                .foco(foco_interruptor)
                .on_change(move |valor, window, cx| {
                    aplicar_interruptor(valor, window, cx);
                }),
        );
    match alto {
        Some(alto) => fila.h(px(alto)),
        None => fila.py(px(ESPACIO_S)),
    }
}

/// Ajusta el hover de una fila a las esquinas del grupo cuando toca su borde.
fn esquinas_grupo(mut fila: Stateful<Div>, primera: bool, ultima: bool) -> Stateful<Div> {
    let radio = px(RADIO_GRUPO_AJUSTES - 1.0);
    if primera {
        fila = fila.rounded_tl(radio).rounded_tr(radio);
    }
    if ultima {
        fila = fila.rounded_bl(radio).rounded_br(radio);
    }
    fila
}

fn fila_ajuste(contenido: AnyElement) -> Div {
    div()
        .w_full()
        .px(px(ESPACIO_S))
        .py(px(ESPACIO_S))
        .child(contenido)
}

/// Tarjeta redondeada que agrupa filas separadas por líneas divisorias.
pub(super) fn grupo_ajustes(filas: Vec<AnyElement>, borde_c: Hsla, fondo_c: Hsla) -> Div {
    let mut grupo = div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(RADIO_GRUPO_AJUSTES))
        .border_1()
        .border_color(borde_c)
        .bg(fondo_c)
        .overflow_hidden();
    for (indice, fila) in filas.into_iter().enumerate() {
        if indice > 0 {
            grupo = grupo.child(div().w_full().h(px(1.0)).bg(borde_c));
        }
        grupo = grupo.child(fila);
    }
    grupo
}

fn seccion_ajustes(titulo: Clave, contenido: AnyElement, acento_c: Hsla) -> Div {
    seccion_con_titulo(cadena(titulo).into(), contenido, acento_c)
}

pub(super) fn seccion_con_titulo(
    titulo: SharedString,
    contenido: AnyElement,
    acento_c: Hsla,
) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(ESPACIO_S))
        .child(
            div()
                .text_size(px(TEXTO_M))
                .text_color(acento_c)
                .child(titulo),
        )
        .child(contenido)
}

pub(super) fn tarjeta_ajuste(contenido: AnyElement, borde_c: Hsla, fondo_c: Hsla) -> Div {
    div()
        .w_full()
        .px(px(ESPACIO_L))
        .py(px(ESPACIO_M))
        .rounded(px(RADIO_GRUPO_AJUSTES))
        .border_1()
        .border_color(borde_c)
        .bg(fondo_c)
        .child(contenido)
}

#[cfg(test)]
mod pruebas {
    use super::{
        aplicar_opcion_desplegable, categoria_desde_indice, escala_desde_fraccion,
        idioma_desde_indice, indice_categoria, indice_idioma, DesplegableAjustes,
        FaseCintaIso, MS_CINTA_ISO_OCULTA, MS_FUNDIDO_CINTA_ISO,
        MS_MARGEN_FASE_CINTA_ISO, siguiente_fase_cinta_iso,
    };
    use crate::ajustes::{Ajustes, CategoriaColeccion, EscalaInterfaz, IdiomaPreferido};
    use crate::comps::overlays::mover_seleccion;

    #[test]
    fn los_desplegables_de_ajustes_mapean_opciones_y_persisten() {
        assert_eq!(DesplegableAjustes::Idioma.opciones(), 4);
        assert_eq!(DesplegableAjustes::Categoria.opciones(), 6);

        // Navegación con envoltura y límites del índice resaltado.
        assert_eq!(mover_seleccion(0, 4, -1), 3);
        assert_eq!(mover_seleccion(3, 4, 1), 0);
        assert_eq!(mover_seleccion(0, 5, 1), 1);
        assert_eq!(mover_seleccion(4, 5, 1), 0);

        assert_eq!(idioma_desde_indice(0), IdiomaPreferido::Auto);
        assert_eq!(idioma_desde_indice(2), IdiomaPreferido::Ingles);
        assert_eq!(idioma_desde_indice(3), IdiomaPreferido::Chino);
        assert_eq!(idioma_desde_indice(99), IdiomaPreferido::Chino);
        assert_eq!(indice_idioma(IdiomaPreferido::Espanol), 1);
        assert_eq!(indice_idioma(IdiomaPreferido::Chino), 3);
        assert_eq!(categoria_desde_indice(0), CategoriaColeccion::Inicio);
        assert_eq!(categoria_desde_indice(5), CategoriaColeccion::Listas);
        assert_eq!(
            categoria_desde_indice(99),
            CategoriaColeccion::Listas
        );
        assert_eq!(indice_categoria(CategoriaColeccion::Favoritos), 4);

        let mut ajustes = Ajustes::default();
        aplicar_opcion_desplegable(&mut ajustes, DesplegableAjustes::Idioma, 2);
        aplicar_opcion_desplegable(&mut ajustes, DesplegableAjustes::Categoria, 4);
        assert_eq!(ajustes.idioma, IdiomaPreferido::Ingles);
        assert_eq!(ajustes.categoria_inicial, CategoriaColeccion::Favoritos);

        // El deslizador de escala elige siempre el paso más cercano.
        assert_eq!(escala_desde_fraccion(0.0), EscalaInterfaz::P80);
        assert_eq!(escala_desde_fraccion(0.24), EscalaInterfaz::P90);
        assert_eq!(escala_desde_fraccion(0.5), EscalaInterfaz::P100);
        assert_eq!(escala_desde_fraccion(0.76), EscalaInterfaz::P110);
        assert_eq!(escala_desde_fraccion(1.0), EscalaInterfaz::P125);
        assert_eq!(escala_desde_fraccion(2.0), EscalaInterfaz::P125);

        let json = serde_json::to_string(&ajustes).expect("serializa los ajustes");
        let leido: Ajustes = serde_json::from_str(&json).expect("lee los ajustes");
        assert_eq!(leido.idioma, IdiomaPreferido::Ingles);
        assert_eq!(leido.categoria_inicial, CategoriaColeccion::Favoritos);

        aplicar_opcion_desplegable(&mut ajustes, DesplegableAjustes::Idioma, 3);
        let json = serde_json::to_string(&ajustes).expect("serializa los ajustes");
        let leido: Ajustes = serde_json::from_str(&json).expect("lee los ajustes");
        assert_eq!(leido.idioma, IdiomaPreferido::Chino);
    }

    #[test]
    fn la_cinta_del_isotipo_recorre_sus_fases_con_los_tiempos() {
        assert_eq!(siguiente_fase_cinta_iso(FaseCintaIso::Visible), None);
        assert_eq!(
            siguiente_fase_cinta_iso(FaseCintaIso::Ocultando),
            Some((
                FaseCintaIso::Oculta,
                MS_FUNDIDO_CINTA_ISO + MS_MARGEN_FASE_CINTA_ISO
            ))
        );
        assert_eq!(
            siguiente_fase_cinta_iso(FaseCintaIso::Oculta),
            Some((FaseCintaIso::Mostrando, MS_CINTA_ISO_OCULTA))
        );
        assert_eq!(
            siguiente_fase_cinta_iso(FaseCintaIso::Mostrando),
            Some((
                FaseCintaIso::Visible,
                MS_FUNDIDO_CINTA_ISO + MS_MARGEN_FASE_CINTA_ISO
            ))
        );
    }
}
