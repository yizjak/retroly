//! Modal de ajustes.

use crate::tema::{
    ALTO_DESPLEGABLE, ALTO_ISO_CREDITOS, ALTO_TITULO_PARALLAX, ANCHO_ISO_CREDITOS, ICONO_L,
    ICONO_M, ICONO_S, LADO_BOTON_QUITAR, TEXTO_L, TEXTO_M, TEXTO_S,
};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ClickEvent, Context, CursorStyle, Div,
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
    RUTA_ICONO_TRADUCIR, RUTA_ISO_BRILLO, RUTA_ISO_CINTA, RUTA_ISO_FONDO,
};
use crate::tema::{
    acento as acento_tema, borde as borde_tema, panel as panel_tema, panel_alt as panel_alt_tema,
    peligro as peligro_tema, texto as texto_tema, texto_tenue as texto_tenue_tema,
};

/// Alto de cada tarjeta del grupo de áreas de color y separación entre ellas
/// para que el despliegue mida su alto.
const ALTO_TARJETA_COLOR: f32 = 84.0;
const SEPARACION_TARJETAS: f32 = ESPACIO_S;
const ALTO_TARJETAS: f32 = 4.0 * ALTO_TARJETA_COLOR + 3.0 * SEPARACION_TARJETAS;
/// Duración del despliegue y la contracción del grupo de tarjetas.
const MS_TARJETAS: u64 = 200;

const ENLACE_WEB: &str = "https://yizjak.com";
const ENLACE_PRIVACIDAD: &str = "http://yizjak.com/retroly_doc";

/// Medidas de los desplegables de Ajustes.
const ALTO_OPCION_DESPLEGABLE: f32 = 28.0;
const MARGEN_PANEL_DESPLEGABLE: f32 = ESPACIO_S;
const PADDING_LATERAL_OPCION: f32 = ESPACIO_S;
const PADDING_PANEL_DESPLEGABLE: f32 = ESPACIO_S;
const ANCHO_FLECHA_DESPLEGABLE: f32 = ICONO_M;
const SEPARACION_TRIGGER_DESPLEGABLE: f32 = ESPACIO_S;
const BORDE_DESPLEGABLE: f32 = 2.0;
pub(super) const ETIQUETAS_IDIOMA: [&str; 4] = ["AUTO", "ESPAÑOL", "ENGLISH", "中文"];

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

/// Ancho del disparador: cabe la opción más larga, la flecha y los rellenos.
pub(super) fn ancho_trigger_desplegable(campo: DesplegableAjustes, window: &Window) -> f32 {
    ancho_maximo_opciones(campo, window)
        + PADDING_LATERAL_OPCION * 2.0
        + ANCHO_FLECHA_DESPLEGABLE
        + SEPARACION_TRIGGER_DESPLEGABLE
        + BORDE_DESPLEGABLE
}

/// Ancho del panel abierto: el texto más largo más los rellenos de opción y panel.
fn ancho_panel_desplegable(campo: DesplegableAjustes, window: &Window) -> f32 {
    ancho_maximo_opciones(campo, window)
        + PADDING_LATERAL_OPCION * 2.0
        + PADDING_PANEL_DESPLEGABLE * 2.0
        + BORDE_DESPLEGABLE
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PestanaAjustes {
    General,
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
    Escala,
}

impl DesplegableAjustes {
    /// Número de opciones del desplegable (para la navegación con teclado).
    pub(super) fn opciones(self) -> usize {
        match self {
            Self::Idioma => ETIQUETAS_IDIOMA.len(),
            Self::Categoria => 6,
            Self::Escala => EscalaInterfaz::TODAS.len(),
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
            Self::Escala => EscalaInterfaz::TODAS
                .into_iter()
                .map(|escala| SharedString::from(format!("{}%", escala.porcentaje())))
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
        DesplegableAjustes::Escala => {
            ajustes.escala_ui = EscalaInterfaz::desde_indice(indice)
        }
    }
}

pub(super) struct EstadoAjustes {
    pub pestana: PestanaAjustes,
    pub carpetas_borrador: Vec<PathBuf>,
    pub nivel_colores: ModoColores,
    pub dialogo: Option<DialogoAjustes>,
    pub scroll: gpui::ScrollHandle,
    pub foco_panel: FocusHandle,
    pub foco_cerrar: FocusHandle,
    pub foco_general: FocusHandle,
    pub foco_carpetas: FocusHandle,
    pub foco_app: FocusHandle,
    pub focos_tema: [FocusHandle; 3],
    pub foco_escala: FocusHandle,
    pub focos_escala_opcion: [FocusHandle; 5],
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
    pub foco_movimiento: FocusHandle,
    pub foco_mica: FocusHandle,
    pub foco_asociar_interruptor: FocusHandle,
    pub foco_asociar: FocusHandle,
    pub focos_nivel: [FocusHandle; 3],
    pub focos_areas: [FocusHandle; 4],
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
            dialogo: None,
            scroll: gpui::ScrollHandle::new(),
            foco_panel: cx.focus_handle(),
            foco_cerrar: tab(),
            foco_general: tab(),
            foco_carpetas: tab(),
            foco_app: tab(),
            focos_tema: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            foco_escala: tab(),
            focos_escala_opcion: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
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
            foco_movimiento: tab(),
            foco_mica: tab(),
            foco_asociar_interruptor: tab(),
            foco_asociar: tab(),
            focos_nivel: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            focos_areas: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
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
        let dueno = self.dueno_dialogos(cx);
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
        self.volcar_ajustes_ahora();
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
                let dueno = self.dueno_dialogos(cx);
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
                        DesplegableAjustes::Escala => (
                            modal.foco_escala.clone(),
                            modal.focos_escala_opcion.to_vec(),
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
        } else if modal.foco_escala.is_focused(window) {
            let indice = self.ajustes.escala_ui.indice();
            self.abrir_desplegable_ajustes(DesplegableAjustes::Escala, cx);
            let foco = self
                .ajustes_modal
                .as_ref()
                .and_then(|m| m.focos_escala_opcion.get(indice).cloned());
            if let Some(foco) = foco {
                window.focus(&foco, cx);
            }
        } else if modal.foco_detectar.is_focused(window) {
            let activo = !self.ajustes.detectar_cambios;
            self.alternar_deteccion(activo, cx);
        } else if modal.foco_reindexar.is_focused(window) {
            self.reindexar_completo(cx);
        } else if modal.foco_resplandor.is_focused(window) {
            self.ajustes.efecto_resplandor = !self.ajustes.efecto_resplandor;
            self.persistir_ajustes(cx);
            cx.notify();
        } else if modal.foco_movimiento.is_focused(window) {
            self.ajustes.movimiento_sonidos = !self.ajustes.movimiento_sonidos;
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
                focos.push(modal.foco_resplandor.clone());
                focos.push(modal.foco_movimiento.clone());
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
            } else if modal.pestana == PestanaAjustes::Carpetas {
                focos.push(modal.foco_agregar.clone());
                focos.push(modal.foco_defecto.clone());
                focos.push(modal.foco_cancelar.clone());
                focos.push(modal.foco_aplicar.clone());
                focos.push(modal.foco_detectar.clone());
                focos.push(modal.foco_reindexar.clone());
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
            foco_carpetas,
            foco_app,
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
                modal.foco_carpetas.clone(),
                modal.foco_app.clone(),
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
        let borde_c = color(borde_tema());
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
        let debil_tab_general = debil.clone();
        let debil_tab_carpetas = debil.clone();
        let debil_tab_app = debil.clone();
        let hover_tab = color(paleta.hover());
        let pestana_boton = |id: &'static str,
                             etiqueta: SharedString,
                             activa: bool,
                             foco: FocusHandle,
                             debil: gpui::WeakEntity<Raiz>,
                             destino: PestanaAjustes| {
            let enfocada =
                crate::comps::foco::anillo_visible(Some(&foco), window) && !activa;
            let mut el = div()
                .id(id)
                .track_focus(&foco)
                .relative()
                .px(px(ESPACIO_M))
                .py(px(ESPACIO_S / 2.0))
                .border_b_2()
                .border_color(if activa { acento } else { borde_c })
                .text_size(px(TEXTO_M))
                .text_color(if activa { acento } else { tenue_c })
                .font_weight(gpui::FontWeight::MEDIUM)
                .when(!activa, move |el| {
                    el.hover(move |estilo| estilo.bg(hover_tab))
                })
                .when(enfocada, |el| el.bg(hover_tab))
                .on_click(move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.cambiar_pestana_ajustes(destino, cx))
                        .ok();
                })
                .child(div().child(etiqueta));
            if enfocada {
                el = el.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
            }
            el
        };

        let fila_pestanas = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(ESPACIO_S))
            .w_full()
            .pb(px(ESPACIO_S))
            .child(pestana_boton(
                "ajustes_tab_general",
                cadena(Clave::AjustesPestanaGeneral).into(),
                pestana == PestanaAjustes::General,
                foco_general,
                debil_tab_general,
                PestanaAjustes::General,
            ))
            .child(pestana_boton(
                "ajustes_tab_carpetas",
                cadena(Clave::AjustesPestanaCarpetas).into(),
                pestana == PestanaAjustes::Carpetas,
                foco_carpetas,
                debil_tab_carpetas,
                PestanaAjustes::Carpetas,
            ))
            .child(pestana_boton(
                "ajustes_tab_app",
                cadena(Clave::AjustesPestanaApp).into(),
                pestana == PestanaAjustes::App,
                foco_app,
                debil_tab_app,
                PestanaAjustes::App,
            ));

        let mut cuerpo: AnyElement = match pestana {
            PestanaAjustes::General => {
                self.render_ajustes_general(&debil, window, cx, paleta)
            }
            PestanaAjustes::Carpetas => self.render_ajustes_carpetas(&debil, cx, paleta),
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
                    cadena(Clave::AjustesRespaldoGuardar).to_string(),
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
                    DesplegableAjustes::Escala => self.ajustes.escala_ui.indice(),
                };
                let resaltado = modal.desplegable_resaltado;
                let cerrando = modal.desplegable_cerrando;
                let generacion = modal.desplegable_generacion;
                let bounds = match campo {
                    DesplegableAjustes::Idioma => Rc::clone(&modal.bounds_idioma),
                    DesplegableAjustes::Categoria => Rc::clone(&modal.bounds_categoria),
                    DesplegableAjustes::Escala => Rc::clone(&modal.bounds_escala),
                };
                let trigger = match campo {
                    DesplegableAjustes::Idioma => modal.foco_idioma.clone(),
                    DesplegableAjustes::Categoria => modal.foco_categoria.clone(),
                    DesplegableAjustes::Escala => modal.foco_escala.clone(),
                };
                let focos_opcion: Vec<FocusHandle> = match campo {
                    DesplegableAjustes::Idioma => {
                        modal.focos_idioma_opcion.iter().cloned().collect()
                    }
                    DesplegableAjustes::Categoria => {
                        modal.focos_categoria_opcion.iter().cloned().collect()
                    }
                    DesplegableAjustes::Escala => {
                        modal.focos_escala_opcion.iter().cloned().collect()
                    }
                };
                let rect = bounds.get();
                let viewport = window.viewport_size();
                let ancho_viewport = a_diseno(f32::from(viewport.width));
                let alto_viewport = a_diseno(f32::from(viewport.height));
                let derecha = a_diseno(f32::from(rect.right()));
                let ancho_panel = ancho_panel_desplegable(campo, window)
                    .min((ancho_viewport - 16.0).max(80.0));
                let alto_panel = opciones.len() as f32 * ALTO_OPCION_DESPLEGABLE + 8.0;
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
                    DesplegableAjustes::Escala => "escala",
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
                    let mut fila = div()
                        .id(id_fila.clone())
                        .relative()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(ESPACIO_S))
                        .h(px(ALTO_OPCION_DESPLEGABLE))
                        .px(px(ESPACIO_S))
                        .rounded(px(4.0))
                        .text_size(px(TEXTO_M))
                        .font_weight(if resaltada || seleccionada {
                            gpui::FontWeight::MEDIUM
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(if seleccionada { acento } else { texto_c })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |hovered, _window, cx| {
                            if *hovered {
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
                        })
                        .on_click(move |_, window, cx| {
                            debil_op
                                .update(cx, |this, cx| {
                                    this.elegir_opcion_desplegable(campo, indice, cx)
                                })
                                .ok();
                            window.focus(&foco_trigger_op, cx);
                        })
                        .child(etiqueta);
                    if let Some(foco) = foco {
                        fila = fila.track_focus(&foco);
                    }
                    if enfocada {
                        fila = fila.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
                    }
                    contenido = contenido.child(
                        crate::ui::menus::fondo_hover_menu(
                            fila,
                            id_fila,
                            resaltada || seleccionada,
                            enfocada,
                            color(paleta.hover()),
                        ),
                    );
                }
                let panel = div()
                    .occlude()
                    .absolute()
                    .rounded(px(6.0))
                    .bg(panel_c)
                    .border_1()
                    .border_color(borde_c)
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
                DesplegableAjustes::Escala => self.ajustes.escala_ui.indice(),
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
            DesplegableAjustes::Escala => {
                let escala = EscalaInterfaz::desde_indice(indice);
                self.aplicar_escala_ui(escala, cx);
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
        let tema_actual = self.ajustes.tema;
        let idioma_actual = self.ajustes.idioma;
        let categoria_actual = self.ajustes.categoria_inicial;
        let nivel = modal.nivel_colores;
        let mut tarjetas = Vec::<AnyElement>::new();

        // Tema
        tarjetas.push(render_tarjeta_tema(
            tema_actual,
            modal.focos_tema.clone(),
            debil.clone(),
            false,
            &paleta,
        ));

        let ancho_idioma = ancho_trigger_desplegable(DesplegableAjustes::Idioma, window);
        let ancho_categoria = ancho_trigger_desplegable(DesplegableAjustes::Categoria, window);

        // Idioma
        let abierto_idioma = modal.desplegable_abierto == Some(DesplegableAjustes::Idioma);
        tarjetas.push(render_tarjeta_idioma(
            idioma_actual,
            abierto_idioma,
            ancho_idioma,
            modal.foco_idioma.clone(),
            Rc::clone(&modal.bounds_idioma),
            debil.clone(),
            false,
            window,
            &paleta,
        ));

        // Categoría inicial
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
        tarjetas.push(
            tarjeta_ajuste(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_S))
                    .w_full()
                    .child(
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
                            .child(boton_categoria),
                    )
                    .into_any_element(),
                false,
                borde_c,
                panel_c,
            )
            .into_any_element(),
        );

        let ancho_escala = ancho_trigger_desplegable(DesplegableAjustes::Escala, window);
        let abierto_escala = modal.desplegable_abierto == Some(DesplegableAjustes::Escala);
        tarjetas.push(render_tarjeta_escala(
            self.ajustes.escala_ui,
            abierto_escala,
            ancho_escala,
            modal.foco_escala.clone(),
            Rc::clone(&modal.bounds_escala),
            debil.clone(),
            window,
            &paleta,
        ));

        // Colores de la interfaz: tres tarjetas con
        // check arriba y nombre centrado; la descripción del nivel activo va
        // debajo, centrada en una sola línea.
        let mut bloque_colores = div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_S))
            .w_full()
            .child(
                div()
                    .text_size(px(TEXTO_M))
                    .text_color(tenue_c)
                    .child(cadena(Clave::AjustesColoresInterfaz)),
            );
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
        let mut fila_niveles = div().flex().gap(px(ESPACIO_S)).w_full();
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
                .rounded(px(crate::tema::RADIO_TARJETA))
                .border_2()
                .border_color(if activo { acento } else { borde_c })
                .bg(if activo { tinte_modos } else { panel_c })
                .hover(move |estilo| {
                    estilo.bg(if activo { tinte_modos } else { panel_alt_c })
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
        let descripcion_nivel = match nivel {
            ModoColores::Neutro => Clave::AjustesColoresNeutroAyuda,
            ModoColores::Colorido => Clave::AjustesColoresColoridoAyuda,
            ModoColores::Personalizado => Clave::AjustesColoresPersonalizadoAyuda,
        };
        bloque_colores = bloque_colores
            .child(fila_niveles)
            .child(
                div().w_full().flex().justify_center().child(
                    div()
                        .text_center()
                        .text_size(px(TEXTO_M))
                        .text_color(tenue_c)
                        .child(cadena(descripcion_nivel)),
                ),
            );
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
        let mut areas_col = div()
            .flex()
            .flex_col()
            .gap(px(SEPARACION_TARJETAS))
            .w_full();
        for (indice, (id, titulo, ayuda, activo)) in areas.iter().enumerate() {
            let debil_area = debil.clone();
            let foco = modal.focos_areas[indice].clone();
            let aplicar: Rc<dyn Fn(bool, &mut App)> = Rc::new(move |valor, cx| {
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
            let aplicar_interruptor = aplicar.clone();
            let aplicar_tarjeta = aplicar;
            let foco_interruptor = foco.clone();
            let foco_tarjeta = foco;
            let activo_actual = *activo;
            let tarjeta = tarjeta_ajuste(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(ESPACIO_M))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(ESPACIO_S))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(TEXTO_M))
                                    .text_color(texto_c)
                                    .child(cadena(*titulo)),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXTO_S))
                                    .text_color(tenue_c)
                                    .child(cadena(*ayuda)),
                            ),
                    )
                    .child(
                        Interruptor::nuevo(*id, activo_actual)
                            .colores(paleta.acento, borde_tema(), panel_tema())
                            .etiqueta(cadena(*titulo))
                            .enfocable(personalizado)
                            .foco(foco_interruptor)
                            .on_change(move |valor, _, cx| {
                                aplicar_interruptor(valor, cx);
                            }),
                    )
                    .into_any_element(),
                true,
                borde_c,
                panel_alt_c,
            )
            .id(SharedString::from(format!("tarjeta_{}", id)))
            .h(px(ALTO_TARJETA_COLOR))
            .flex()
            .items_center()
            .on_click(move |_, window, cx| {
                foco_tarjeta.focus(window, cx);
                aplicar_tarjeta(!activo_actual, cx);
            });
            areas_col = areas_col.child(tarjeta.into_any_element());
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
                .child(areas_col)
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
                .child(areas_col)
                .with_animation(
                    SharedString::from(format!("tarjetas_colores_{generacion}")),
                    Animation::new(std::time::Duration::from_millis(MS_TARJETAS))
                        .with_easing(ease_out_quint()),
                    move |el, delta| el.h(px(desde + (hasta - desde) * delta)),
                )
                .into_any_element()
        };
        bloque_colores = bloque_colores.child(tarjetas_areas);
        tarjetas.push(bloque_colores.into_any_element());

        // Interruptores generales
        let interruptor_fila = |id: &'static str,
                                titulo: &'static str,
                                ayuda: Option<&'static str>,
                                activo: bool,
                                foco: FocusHandle,
                                debil: gpui::WeakEntity<Raiz>,
                                accion: usize,
                                borde_c: Hsla,
                                panel_alt_c: Hsla,
                                texto_c: Hsla,
                                tenue_c: Hsla| {
            let debil_c = debil.clone();
            let aplicar: Rc<dyn Fn(bool, &mut Window, &mut App)> = Rc::new(
                move |valor, window, cx| {
                    debil_c
                        .update(cx, |this, cx| {
                            match accion {
                                1 => this.alternar_deteccion(valor, cx),
                                2 => {
                                    this.ajustes.efecto_resplandor = valor;
                                    this.persistir_ajustes(cx);
                                    cx.notify();
                                }
                                3 => {
                                    this.ajustes.efecto_mica = valor;
                                    crate::ui::arranque::fijar_mica_ventana(
                                        window, valor,
                                    );
                                    cx.refresh_windows();
                                    this.persistir_ajustes(cx);
                                    cx.notify();
                                }
                                4 => {
                                    this.ajustes.movimiento_sonidos = valor;
                                    this.persistir_ajustes(cx);
                                    cx.notify();
                                }
                                _ => {}
                            }
                        })
                        .ok();
                },
            );
            let aplicar_interruptor = aplicar.clone();
            let aplicar_tarjeta = aplicar;
            let foco_interruptor = foco.clone();
            let foco_tarjeta = foco;
            let alternar = !activo;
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
                        .text_size(px(TEXTO_S))
                        .text_color(tenue_c)
                        .child(ayuda),
                ),
                None => texto,
            };
            tarjeta_ajuste(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(ESPACIO_M))
                    .w_full()
                    .child(texto)
                    .child(
                        Interruptor::nuevo(id, activo)
                            .colores(paleta.acento, borde_tema(), panel_tema())
                            .etiqueta(titulo)
                            .foco(foco_interruptor)
                            .on_change(move |valor, window, cx| {
                                aplicar_interruptor(valor, window, cx);
                            }),
                    )
                    .into_any_element(),
                true,
                borde_c,
                panel_alt_c,
            )
            .id(SharedString::from(format!("tarjeta_{id}")))
            .on_click(move |_, window, cx| {
                foco_tarjeta.focus(window, cx);
                aplicar_tarjeta(alternar, window, cx);
            })
            .into_any_element()
        };
        tarjetas.push(interruptor_fila(
            "toggle_resplandor",
            cadena(Clave::AjustesResplandor),
            Some(cadena(Clave::AjustesResplandorAyuda)),
            self.ajustes.efecto_resplandor,
            modal.foco_resplandor.clone(),
            debil.clone(),
            2,
            borde_c,
            panel_alt_c,
            texto_c,
            tenue_c,
        ));
        tarjetas.push(interruptor_fila(
            "toggle_movimiento_sonidos",
            cadena(Clave::AjustesPildoraMovimiento),
            None,
            self.ajustes.movimiento_sonidos,
            modal.foco_movimiento.clone(),
            debil.clone(),
            4,
            borde_c,
            panel_alt_c,
            texto_c,
            tenue_c,
        ));
        if cfg!(windows) {
            tarjetas.push(interruptor_fila(
                "toggle_mica",
                cadena(Clave::AjustesEfectoVidrio),
                Some(cadena(Clave::AjustesEfectoVidrioAyuda)),
                self.ajustes.efecto_mica,
                modal.foco_mica.clone(),
                debil.clone(),
                3,
                borde_c,
                panel_alt_c,
                texto_c,
                tenue_c,
            ));
        }

        // Asociaciones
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
        let mut aplicar_asociar: Option<Rc<dyn Fn(bool, &mut App)>> = None;
        let mut tarjeta_asociaciones = div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_S))
            .w_full();
        if empaquetado {
            tarjeta_asociaciones = tarjeta_asociaciones.child(
                div()
                    .text_size(px(TEXTO_M))
                    .text_color(texto_c)
                    .child(cadena(Clave::AjustesAsociar)),
            );
        }
        if !empaquetado {
            let debil_aplicar = debil.clone();
            let aplicar: Rc<dyn Fn(bool, &mut App)> = Rc::new(move |valor, cx| {
                debil_aplicar
                    .update(cx, |this, cx| {
                        this.alternar_asociar_archivos(valor, cx)
                    })
                    .ok();
            });
            let aplicar_interruptor = aplicar.clone();
            aplicar_asociar = Some(aplicar);
            let foco_asoc_toggle = modal.foco_asociar_interruptor.clone();
            tarjeta_asociaciones = tarjeta_asociaciones.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(ESPACIO_M))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(ESPACIO_S))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(TEXTO_M))
                                    .text_color(texto_c)
                                    .child(cadena(Clave::AjustesAsociar)),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXTO_S))
                                    .text_color(tenue_c)
                                    .child(cadena(Clave::AjustesAsociarAyuda)),
                            ),
                    )
                    .child(
                        Interruptor::nuevo(
                            "toggle_asociar_archivos",
                            self.ajustes.asociar_archivos,
                        )
                        .colores(paleta.acento, borde_tema(), panel_tema())
                        .etiqueta(cadena(Clave::AjustesAsociar))
                        .foco(foco_asoc_toggle)
                        .on_change(move |valor, _, cx| {
                            aplicar_interruptor(valor, cx);
                        }),
                    ),
            );
        }
        tarjeta_asociaciones = tarjeta_asociaciones.child(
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
                .child(asociar),
        );
        let mut tarjeta = tarjeta_ajuste(
            tarjeta_asociaciones.into_any_element(),
            false,
            borde_c,
            panel_c,
        )
        .id("tarjeta_asociaciones");
        if let Some(aplicar) = aplicar_asociar {
            let foco_card = modal.foco_asociar_interruptor.clone();
            let alternar = !self.ajustes.asociar_archivos;
            tarjeta = tarjeta.on_click(move |_, window, cx| {
                foco_card.focus(window, cx);
                aplicar(alternar, cx);
            });
        }
        tarjetas.push(tarjeta.into_any_element());

        // Zona de peligro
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
            tarjeta_ajuste(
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
                false,
                borde_c,
                panel_c,
            )
            .into_any_element()
        };
        let zona = div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_M))
            .w_full()
            .child(
                div()
                    .text_size(px(TEXTO_S))
                    .text_color(tenue_c)
                    .child(cadena(Clave::AjustesZonaPeligro)),
            )
            .child(fila_peligro(Clave::AjustesCache, cache.into_any_element()))
            .child(fila_peligro(
                Clave::AjustesRestablecerTitulo,
                restablecer.into_any_element(),
            ))
            .child(fila_peligro(
                Clave::AjustesResetearTitulo,
                resetear.into_any_element(),
            ))
            .into_any_element();
        tarjetas.push(zona);
        div().flex().flex_col().gap(px(ESPACIO_M)).w_full().children(tarjetas).into_any_element()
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
        let panel_c = color(panel_tema());
        let panel_alt_c = color(panel_alt_tema());
        let texto_c = color(texto_tema());
        let tenue_c = color(texto_tenue_tema());
        let peligro_c = color(peligro_tema());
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
                    false,
                    borde_c,
                    panel_c,
                )
                .into_any_element(),
            );
        } else {
            // «Detener actualizaciones» oculta la tarjeta de actualizaciones;
            // solo queda visible su propio interruptor.
            if !self.ajustes.actualizaciones_detenidas {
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
            // Excepción a las tarjetas que alternan al pulsarse: aquí solo el
            // interruptor cambia el ajuste.
            tarjetas.push(
                tarjeta_ajuste(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(ESPACIO_M))
                        .w_full()
                        .child(
                            div()
                                .text_size(px(TEXTO_S))
                                .text_color(tenue_c)
                                .child(cadena(Clave::AjustesActualizacionesTitulo)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(ESPACIO_M))
                                .w_full()
                                .child(
                                    div()
                                        .flex_1()
                                        .text_size(px(TEXTO_M))
                                        .text_color(texto_c)
                                        .child(cadena(
                                            Clave::AjustesInstalacionInmediata,
                                        )),
                                )
                                .child(interruptor),
                        )
                        .child(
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
                                        .text_size(px(TEXTO_S))
                                        .text_color(tenue_c)
                                        .child(estado_texto),
                                )
                                .child(boton),
                        )
                        .into_any_element(),
                    false,
                    borde_c,
                    panel_c,
                )
                .into_any_element(),
            );
            }

            let debil_detener = debil.clone();
            let interruptor_detener = Interruptor::nuevo(
                "toggle_detener_actualizaciones",
                self.ajustes.actualizaciones_detenidas,
            )
            .colores(paleta.acento, borde_tema(), panel_tema())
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
            // Igual que el automático: solo alterna su interruptor, no la
            // tarjeta.
            tarjetas.push(
                tarjeta_ajuste(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(ESPACIO_M))
                        .w_full()
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(TEXTO_M))
                                .text_color(peligro_c)
                                .child(cadena(Clave::AjustesDetenerActualizaciones)),
                        )
                        .child(interruptor_detener)
                        .into_any_element(),
                    false,
                    borde_c,
                    panel_c,
                )
                .into_any_element(),
            );
        }

        div().flex().flex_col().gap(px(ESPACIO_M)).w_full().children(tarjetas).into_any_element()
    }

    fn render_ajustes_carpetas(
        &mut self,
        debil: &gpui::WeakEntity<Raiz>,
        _cx: &mut Context<Self>,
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
        let pestana_carpetas = modal.pestana == PestanaAjustes::Carpetas;

        let mut lista = div().flex().flex_col().gap(px(ESPACIO_S)).w_full();
        for (indice, ruta) in carpetas.iter().enumerate() {
            let debil_fila = debil.clone();
            let debil_x = debil.clone();
            lista = lista.child(
                div()
                    .id(SharedString::from(format!("ajustes_carpeta_{indice}")))
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .w_full()
                    .h(px(36.0))
                    .px(px(ESPACIO_M))
                    .rounded(px(6.0))
                    .bg(panel_alt_c)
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
                    .child(
                        div()
                            .id(SharedString::from(format!("ajustes_carpeta_x_{indice}")))
                            .size(px(LADO_BOTON_QUITAR))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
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
                            ),
                    )
                    .on_click(move |evento, _, cx| {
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
                    }),
            );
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
        let debil_detectar_card = debil.clone();
        let detectar = Interruptor::nuevo("toggle_detectar_cambios_carpetas", self.ajustes.detectar_cambios)
            .colores(paleta.acento, borde_tema(), panel_tema())
            .etiqueta(cadena(Clave::AjustesDeteccion))
            .foco(modal.foco_detectar.clone())
            .on_change(move |valor, _, cx| {
                debil_detectar
                    .update(cx, |this, cx| this.alternar_deteccion(valor, cx))
                    .ok();
            });
        let foco_detectar_card = modal.foco_detectar.clone();
        let alternar_detectar = !self.ajustes.detectar_cambios;
        let _ = pestana_carpetas;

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
                    false,
                    borde_c,
                    panel_c,
                )
                .into_any_element(),
            )
            .child(
                tarjeta_ajuste(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(ESPACIO_M))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(ESPACIO_S))
                                .flex_1()
                                .min_w(px(0.0))
                                .child(
                                    div()
                                        .text_size(px(TEXTO_M))
                                        .text_color(texto_c)
                                        .child(cadena(Clave::AjustesDeteccion)),
                                ),
                        )
                        .child(detectar)
                        .into_any_element(),
                    true,
                    borde_c,
                    panel_alt_c,
                )
                .id("tarjeta_detectar")
                .on_click(move |_, window, cx| {
                    foco_detectar_card.focus(window, cx);
                    debil_detectar_card
                        .update(cx, |this, cx| {
                            this.alternar_deteccion(alternar_detectar, cx)
                        })
                        .ok();
                })
                .into_any_element(),
            )
            .child(
                tarjeta_ajuste(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(ESPACIO_M))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(ESPACIO_S))
                                .flex_1()
                                .min_w(px(0.0))
                                .child(
                                    div()
                                        .text_size(px(TEXTO_M))
                                        .text_color(texto_c)
                                        .child(cadena(Clave::AjustesReindexar)),
                                )
                                .child(
                                    div()
                                        .text_size(px(TEXTO_S))
                                        .text_color(tenue_c)
                                        .child(cadena(Clave::AjustesReindexarAyuda)),
                                ),
                        )
                        .child(reindexar)
                        .into_any_element(),
                    false,
                    borde_c,
                    panel_c,
                )
                .into_any_element(),
            )
            .into_any_element()
    }
}

/// Tarjeta de tema idéntica en Ajustes y en la bienvenida.
pub(super) fn render_tarjeta_tema(
    tema_actual: TemaAplicacion,
    focos: [FocusHandle; 3],
    debil: gpui::WeakEntity<Raiz>,
    en_bienvenida: bool,
    paleta: &PaletaAlbum,
) -> AnyElement {
    let borde_c = color(borde_tema());
    let panel_c = color(panel_tema());
    let texto_c = color(texto_tema());

    let chip = |id: &'static str,
                etiqueta: &'static str,
                valor: TemaAplicacion,
                foco: FocusHandle,
                debil: gpui::WeakEntity<Raiz>| {
        let activo = valor == tema_actual;
        BotonRetro::nuevo(id, etiqueta)
            .tamano(TamanoBoton::Sm)
            .colores(if activo {
                ColoresBoton::primario_paleta(paleta)
            } else {
                ColoresBoton::secundario()
            })
            .foco(foco)
            .on_click(move |_, window, cx| {
                debil
                    .update(cx, |this, cx| {
                        if en_bienvenida {
                            this.fijar_tema_bienvenida(valor, window, cx);
                        } else {
                            this.aplicar_tema(valor, window, cx);
                        }
                    })
                    .ok();
            })
    };

    tarjeta_ajuste(
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .gap(px(ESPACIO_L))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_S))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_size(px(TEXTO_M))
                            .text_color(texto_c)
                            .child(cadena(Clave::AjustesTema)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(ESPACIO_S))
                    .child(chip(
                        "tema_claro",
                        cadena(Clave::AjustesTemaClaro),
                        TemaAplicacion::Claro,
                        focos[0].clone(),
                        debil.clone(),
                    ))
                    .child(chip(
                        "tema_oscuro",
                        cadena(Clave::AjustesTemaOscuro),
                        TemaAplicacion::Oscuro,
                        focos[1].clone(),
                        debil.clone(),
                    ))
                    .child(chip(
                        "tema_sistema",
                        cadena(Clave::AjustesTemaSistema),
                        TemaAplicacion::Sistema,
                        focos[2].clone(),
                        debil,
                    )),
            )
            .into_any_element(),
        false,
        borde_c,
        panel_c,
    )
    .into_any_element()
}

/// Tarjeta del tamaño global de la interfaz con desplegable de porcentajes.
#[allow(clippy::too_many_arguments)]
fn render_tarjeta_escala(
    escala_actual: EscalaInterfaz,
    abierto: bool,
    ancho: f32,
    foco: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    debil: gpui::WeakEntity<Raiz>,
    window: &Window,
    paleta: &PaletaAlbum,
) -> AnyElement {
    let borde_c = color(borde_tema());
    let panel_c = color(panel_tema());
    let texto_c = color(texto_tema());
    let debil_clic = debil.clone();
    let foco_clic = foco.clone();
    let boton = trigger_desplegable(
        "desplegable_escala",
        SharedString::from(format!("{}%", escala_actual.porcentaje())),
        ancho,
        abierto,
        foco,
        bounds,
        move |_, window, cx| {
            let foco_trigger = foco_clic.clone();
            debil_clic
                .update(cx, |this, cx| {
                    let ya_abierto = this.ajustes_modal.as_ref().is_some_and(|m| {
                        m.desplegable_abierto == Some(DesplegableAjustes::Escala)
                            && !m.desplegable_cerrando
                    });
                    if ya_abierto {
                        this.cerrar_desplegable_ajustes(cx);
                    } else {
                        this.abrir_desplegable_ajustes(DesplegableAjustes::Escala, cx);
                    }
                })
                .ok();
            window.focus(&foco_trigger, cx);
        },
        window,
        paleta,
    );
    tarjeta_ajuste(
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
                    .child(cadena(Clave::AjustesZoom)),
            )
            .child(boton)
            .into_any_element(),
        false,
        borde_c,
        panel_c,
    )
    .into_any_element()
}

/// Disparador de desplegable de Ajustes y Bienvenida: caja con etiqueta,
/// flecha que gira, foco y canvas de anclaje.
#[allow(clippy::too_many_arguments)]
fn trigger_desplegable(
    id: &'static str,
    etiqueta: SharedString,
    ancho: f32,
    abierto: bool,
    foco: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    al_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &Window,
    paleta: &PaletaAlbum,
) -> Stateful<Div> {
    let acento = color(paleta.acento);
    let borde_c = color(borde_tema());
    let panel_alt_c = color(panel_alt_tema());
    let hover_desplegable = color(paleta.hover());
    let texto_c = color(texto_tema());
    let tenue_c = color(texto_tenue_tema());
    let enfocado = crate::comps::foco::anillo_visible(Some(&foco), window);
    let mut boton = div()
        .id(id)
        .relative()
        .track_focus(&foco)
        .focusable()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(ESPACIO_S))
        .h(px(ALTO_DESPLEGABLE))
        .w(px(ancho))
        .px(px(ESPACIO_S))
        .rounded(px(6.0))
        .bg(panel_alt_c)
        .border_1()
        .border_color(if abierto { acento } else { borde_c })
        .text_size(px(TEXTO_M))
        .text_color(texto_c)
        .cursor(CursorStyle::PointingHand)
        .hover(|estilo| estilo.bg(hover_desplegable))
        .on_click(al_click)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .child(etiqueta),
        );
    let flecha = svg()
        .path(RUTA_ICONO_FLECHA_ABAJO)
        .size(px(ICONO_M))
        .text_color(tenue_c);
    boton = boton.child(if abierto {
        flecha
            .with_transformation(gpui::Transformation::rotate(gpui::radians(
                std::f32::consts::PI,
            )))
            .into_any_element()
    } else {
        flecha.into_any_element()
    });
    if enfocado {
        boton = boton.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
    }
    boton
        .child(
            canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
        .child(crate::comps::foco::observar_foco(foco))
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
    let panel_c = color(panel_tema());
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

    tarjeta_ajuste(
        div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_S))
            .w_full()
            .child(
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
                    .child(boton),
            )
            .into_any_element(),
        false,
        borde_c,
        panel_c,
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
        let borde_c = color(borde_tema());
        let panel_c = color(panel_tema());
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
        let alto_panel = opciones.len() as f32 * ALTO_OPCION_DESPLEGABLE + 8.0;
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
            let mut fila = div()
                .id(id_fila.clone())
                .relative()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(ESPACIO_S))
                .h(px(ALTO_OPCION_DESPLEGABLE))
                .px(px(ESPACIO_S))
                .rounded(px(4.0))
                .text_size(px(TEXTO_M))
                .font_weight(if resaltada || seleccionada {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(if seleccionada { acento } else { texto_c })
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |hovered, _window, cx| {
                    if *hovered {
                        debil_hover_op
                            .update(cx, |this, cx| {
                                this.fijar_resaltado_idioma_contexto(en_bienvenida, indice, cx);
                            })
                            .ok();
                    }
                })
                .on_click(move |_, window, cx| {
                    debil_op
                        .update(cx, |this, cx| {
                            this.elegir_idioma_contexto(en_bienvenida, indice, cx)
                        })
                        .ok();
                    window.focus(&foco_trigger_op, cx);
                })
                .child(etiqueta);
            if let Some(foco) = foco {
                fila = fila.track_focus(&foco);
            }
            if enfocada {
                fila = fila.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
            }
            contenido = contenido.child(crate::ui::menus::fondo_hover_menu(
                fila,
                id_fila,
                resaltada || seleccionada,
                enfocada,
                color(paleta.hover()),
            ));
        }
        let panel = div()
            .occlude()
            .absolute()
            .rounded(px(6.0))
            .bg(panel_c)
            .border_1()
            .border_color(borde_c)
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

pub(super) fn tarjeta_ajuste(
    contenido: AnyElement,
    con_fondo_alt: bool,
    borde_c: Hsla,
    panel_c: Hsla,
) -> Div {
    let _ = panel_c;
    div()
        .w_full()
        .px(px(ESPACIO_M))
        .py(px(ESPACIO_S))
        .rounded(px(6.0))
        .border_1()
        .border_color(borde_c)
        .when(con_fondo_alt, |el| el.bg(panel_c))
        .child(contenido)
}

#[cfg(test)]
mod pruebas {
    use super::{
        aplicar_opcion_desplegable, categoria_desde_indice, idioma_desde_indice,
        indice_categoria, indice_idioma, DesplegableAjustes, FaseCintaIso,
        MS_CINTA_ISO_OCULTA, MS_FUNDIDO_CINTA_ISO, MS_MARGEN_FASE_CINTA_ISO,
        siguiente_fase_cinta_iso,
    };
    use crate::ajustes::{Ajustes, CategoriaColeccion, EscalaInterfaz, IdiomaPreferido};
    use crate::comps::overlays::mover_seleccion;

    #[test]
    fn los_desplegables_de_ajustes_mapean_opciones_y_persisten() {
        assert_eq!(DesplegableAjustes::Idioma.opciones(), 4);
        assert_eq!(DesplegableAjustes::Categoria.opciones(), 6);
        assert_eq!(DesplegableAjustes::Escala.opciones(), 5);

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
        aplicar_opcion_desplegable(&mut ajustes, DesplegableAjustes::Escala, 3);
        assert_eq!(ajustes.idioma, IdiomaPreferido::Ingles);
        assert_eq!(ajustes.categoria_inicial, CategoriaColeccion::Favoritos);
        assert_eq!(ajustes.escala_ui, EscalaInterfaz::P110);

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
