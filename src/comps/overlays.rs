//! Modales, confirmación, menús contextuales, submenús y desplegables.
//!
//! Son piezas de chrome y composición: los paneles y opciones usan los tokens
//! del tema y la navegación por índice de menú es una función pura con prueba.

use crate::tema::{
    ALTO_TITULO_PARALLAX, AUMENTO_TITULO_PARALLAX, INTERLINEADO_TITULO, TEXTO_L, TEXTO_S,
    TEXTO_TITULO_PARALLAX, alto_linea,
};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, BoxShadow, ClickEvent, Div, Element,
    ElementId, FocusHandle, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    ParentElement, Pixels, SharedString, Stateful, Styled, Window, div, ease_out_quint, point,
    rgba,
};
use crate::comps::tokens::{a_diseno, px};

use crate::comps::controles::{BotonPixelado, BotonRetro, ColoresBoton, TamanoBoton};
use crate::comps::pintura::silueta_pixelada;
use crate::comps::tokens::{
    MS_ANIMACION_MENU, MS_CIERRE_MENU, MS_MARGEN_CIERRE_MENU, RECORTE_MODAL, familia_titulo,
    familia_ui, panel, texto, texto_tenue,
};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{RUTA_ICONO_ELIMINAR, RUTA_ICONO_QUITAR};

/// Duración de la animación de entrada y salida de los modales.
pub const MS_ANIMACION_MODAL: u64 = 160;
/// Escala inicial del modal al abrir y final al cerrar: toda la superficie se
/// escala de forma uniforme (medidas de diseño) desde el centro.
const ESCALA_MODAL_INICIAL: f32 = 0.94;

/// Envoltorio que aplica una escala uniforme de diseño a su hijo en layout,
/// prepaint y paint (para estilos ya construidos y filas virtuales diferidas).
pub struct EscalaUniforme {
    escala: f32,
    hijo: AnyElement,
}

impl EscalaUniforme {
    pub fn nueva(escala: f32, hijo: impl IntoElement) -> Self {
        Self {
            escala: escala.clamp(0.0, 1.0),
            hijo: hijo.into_any_element(),
        }
    }
}

impl Element for EscalaUniforme {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let layout = crate::tema::con_escala_uniforme(self.escala, || {
            self.hijo.request_layout(window, cx)
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        crate::tema::con_escala_uniforme(self.escala, || {
            self.hijo.prepaint(window, cx);
        })
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        crate::tema::con_escala_uniforme(self.escala, || {
            self.hijo.paint(window, cx);
        })
    }
}

/// Escala uniforme (0.94↔1) del modal `id` en el render actual; `id` incluye
/// la generación y cambia al abrir/cerrar, reiniciando el reloj.
pub fn escala_animacion_modal(
    id: impl Into<SharedString>,
    cerrando: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let id: SharedString = id.into();
    let inicio = window
        .use_keyed_state(
            SharedString::from(format!("modal_escala_reloj:{id}")),
            cx,
            |_, _| Rc::new(Cell::new(None::<Instant>)),
        )
        .read(cx)
        .clone();
    if cx.reduce_motion() {
        inicio.set(Some(cx.background_executor().now()));
        return if cerrando { ESCALA_MODAL_INICIAL } else { 1.0 };
    }
    let ahora = cx.background_executor().now();
    let desde = inicio.get().unwrap_or_else(|| {
        inicio.set(Some(ahora));
        ahora
    });
    let duracion = Duration::from_millis(MS_ANIMACION_MODAL).as_secs_f32();
    let t = (ahora.saturating_duration_since(desde).as_secs_f32() / duracion).clamp(0.0, 1.0);
    let ease = ease_out_cubic(t);
    let avance = if cerrando { 1.0 - ease } else { ease };
    ESCALA_MODAL_INICIAL + (1.0 - ESCALA_MODAL_INICIAL) * avance
}

/// Curva de la animación de escala/opacidad de los modales.
fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}
/// Margen entre el panel de un modal y los bordes de la ventana.
pub const MARGEN_MODAL: f32 = ESPACIO_L;
/// Velo estándar de los modales.
pub fn velo_modal() -> gpui::Hsla {
    rgba(0x00000099).into()
}

/// Esquina fija desde la que crece la máscara de un panel desplegable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EsquinaDespliegue {
    ArribaIzquierda,
    ArribaDerecha,
    AbajoIzquierda,
    AbajoDerecha,
}

/// Caja final de un panel desplegable y esquina desde la que se abre.
#[derive(Clone, Copy, Debug)]
pub struct CajaDespliegue {
    /// Borde izquierdo final.
    pub izquierda: f32,
    /// Borde superior final de referencia (calculado con `alto_estimado`).
    pub arriba: f32,
    pub ancho: f32,
    /// Alto total de referencia (incluido el borde) mientras no se ha medido
    /// el contenido.
    pub alto_estimado: f32,
    /// Grosor del borde exterior en cada lado.
    pub borde: f32,
    pub esquina: EsquinaDespliegue,
}

/// Fracciones visibles de la máscara para un avance lineal de 0 a 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvanceDespliegue {
    pub ancho: f32,
    pub alto: f32,
    pub opacidad: f32,
}

/// Curva de salida circular: arranca rápido y frena al final.
fn ease_out_circ(progreso: f32) -> f32 {
    let t = progreso.clamp(0.0, 1.0);
    (1.0 - (1.0 - t) * (1.0 - t)).sqrt()
}

/// Avance de la máscara: el ancho abre en el primer 60 % del recorrido, el
/// alto hasta el 90 % y la opacidad en el 30 % inicial.
pub fn avance_despliegue(progreso: f32) -> AvanceDespliegue {
    let t = progreso.clamp(0.0, 1.0);
    let ancho = 0.5 + 0.5 * ease_out_circ((t / 0.6).min(1.0));
    let alto = 0.3 + 0.7 * ease_out_circ((t / 0.9).min(1.0));
    let opacidad = 0.2 + 0.8 * ease_out_circ((t / 0.3).min(1.0));
    AvanceDespliegue {
        ancho,
        alto,
        opacidad,
    }
}

/// Fundido de cierre con arranque suave y final rápido.
fn opacidad_cierre(progreso: f32) -> f32 {
    let t = progreso.clamp(0.0, 1.0);
    1.0 - t * t
}

/// Caja de un panel desplegable solo en vertical (el ancho no se recorta).
#[derive(Clone, Copy, Debug)]
pub struct CajaDespliegueVertical {
    /// Borde izquierdo final.
    pub izquierda: f32,
    /// Borde superior final de referencia (calculado con `alto_estimado`).
    pub arriba: f32,
    pub ancho: f32,
    /// Alto total de referencia (incluido el borde) mientras no se ha medido
    /// el contenido.
    pub alto_estimado: f32,
    /// Grosor del borde exterior en cada lado.
    pub borde: f32,
    /// `true` crece desde abajo hacia arriba; `false`, desde arriba hacia abajo.
    pub desde_abajo: bool,
}

#[derive(Clone, Copy)]
enum ModoDespliegue {
    Esquina(EsquinaDespliegue),
    Vertical { desde_abajo: bool },
}

/// Despliega un panel con una máscara que crece desde `caja.esquina`. El panel
/// lleva su chrome completo y un único hijo de tamaño fijo; la caja exterior
/// recorta, sombrea y usa el alto medido como tope.
#[allow(clippy::too_many_arguments)]
pub fn panel_desplegable(
    panel: Div,
    id: impl Into<SharedString>,
    clave_medida: impl Into<SharedString>,
    generacion: u64,
    cerrando: bool,
    caja: CajaDespliegue,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    panel_desplegable_modo(
        panel,
        id.into(),
        clave_medida.into(),
        generacion,
        cerrando,
        caja.izquierda,
        caja.arriba,
        caja.ancho,
        caja.alto_estimado,
        caja.borde,
        ModoDespliegue::Esquina(caja.esquina),
        window,
        cx,
    )
}

/// Como [`panel_desplegable`], pero la máscara solo crece en alto (sin recorte
/// horizontal): desde abajo hacia arriba o desde arriba hacia abajo.
#[allow(clippy::too_many_arguments)]
pub fn panel_desplegable_vertical(
    panel: Div,
    id: impl Into<SharedString>,
    clave_medida: impl Into<SharedString>,
    generacion: u64,
    cerrando: bool,
    caja: CajaDespliegueVertical,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    panel_desplegable_modo(
        panel,
        id.into(),
        clave_medida.into(),
        generacion,
        cerrando,
        caja.izquierda,
        caja.arriba,
        caja.ancho,
        caja.alto_estimado,
        caja.borde,
        ModoDespliegue::Vertical {
            desde_abajo: caja.desde_abajo,
        },
        window,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn panel_desplegable_modo(
    panel: Div,
    id: SharedString,
    clave: SharedString,
    generacion: u64,
    cerrando: bool,
    izquierda_base: f32,
    arriba_base: f32,
    ancho: f32,
    alto_estimado: f32,
    borde: f32,
    modo: ModoDespliegue,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let medicion = window
        .use_keyed_state(
            SharedString::from(format!("medida_panel_desplegable_{clave}")),
            cx,
            |_, _| Rc::new(Cell::new(None::<f32>)),
        )
        .read(cx)
        .clone();
    let medicion_prepintado = Rc::clone(&medicion);
    let panel = match modo {
        ModoDespliegue::Esquina(EsquinaDespliegue::ArribaIzquierda) => {
            panel.flex().items_start().justify_start()
        }
        ModoDespliegue::Esquina(EsquinaDespliegue::ArribaDerecha) => {
            panel.flex().items_start().justify_end()
        }
        ModoDespliegue::Esquina(EsquinaDespliegue::AbajoIzquierda) => {
            panel.flex().items_end().justify_start()
        }
        ModoDespliegue::Esquina(EsquinaDespliegue::AbajoDerecha) => {
            panel.flex().items_end().justify_end()
        }
        ModoDespliegue::Vertical { desde_abajo: true } => {
            panel.flex().items_end().justify_center()
        }
        ModoDespliegue::Vertical { desde_abajo: false } => {
            panel.flex().items_start().justify_center()
        }
    }
    .overflow_hidden()
    .on_children_prepainted(move |bounds, _, app| {
        let Some(bounds) = bounds.first() else {
            return;
        };
        let alto = a_diseno(f32::from(bounds.size.height));
        if alto <= 0.5 {
            return;
        }
        let cambio = medicion_prepintado
            .get()
            .is_none_or(|anterior| (anterior - alto).abs() > 0.5);
        if cambio {
            medicion_prepintado.set(Some(alto));
            app.refresh_windows();
        }
    });
    let duracion = if cerrando {
        Duration::from_millis(MS_CIERRE_MENU)
    } else {
        Duration::from_millis(MS_ANIMACION_MENU)
    };
    panel
        .with_animation(
            SharedString::from(format!("{id}_{generacion}")),
            Animation::new(duracion),
            move |el, progreso| {
                let alto = medicion
                    .get()
                    .map_or(alto_estimado, |alto| alto + 2.0 * borde)
                    .max(0.0);
                let (ancho_visible, alto_visible, opacidad) = if cerrando {
                    (ancho, alto, opacidad_cierre(progreso))
                } else {
                    let avance = avance_despliegue(progreso);
                    let ancho_visible = match modo {
                        ModoDespliegue::Esquina(_) => ancho * avance.ancho,
                        ModoDespliegue::Vertical { .. } => ancho,
                    };
                    (ancho_visible, alto * avance.alto, avance.opacidad)
                };
                let (izquierda, arriba) = match modo {
                    ModoDespliegue::Esquina(esquina) => {
                        let desde_derecha = matches!(
                            esquina,
                            EsquinaDespliegue::ArribaDerecha | EsquinaDespliegue::AbajoDerecha
                        );
                        let desde_abajo = matches!(
                            esquina,
                            EsquinaDespliegue::AbajoIzquierda | EsquinaDespliegue::AbajoDerecha
                        );
                        let izquierda = if desde_derecha {
                            izquierda_base + ancho - ancho_visible
                        } else {
                            izquierda_base
                        };
                        let arriba = if desde_abajo {
                            arriba_base + alto_estimado - alto_visible
                        } else {
                            arriba_base
                        };
                        (izquierda, arriba)
                    }
                    ModoDespliegue::Vertical { desde_abajo } => {
                        let arriba = if desde_abajo {
                            arriba_base + alto_estimado - alto_visible
                        } else {
                            arriba_base
                        };
                        (izquierda_base, arriba)
                    }
                };
                el.left(px(izquierda))
                    .top(px(arriba))
                    .w(px(ancho_visible))
                    .h(px(alto_visible))
                    .opacity(opacidad)
            },
        )
        .into_any_element()
}

/// Avance del scroll en el que el título grande termina de ocultarse.
const LIMITE_TITULO_PARALLAX: f32 = 64.0;
/// Fracción del scroll que acompaña al título (efecto parallax).
const FACTOR_PARALLAX: f32 = 0.5;
/// Fundido del rótulo de la cabecera al aparecer o retirarse.
const MS_ROTULO: u64 = 220;

/// Título con parallax de un modal.
///
/// El título grande va centrado sobre el cuerpo y, al desplazarlo, sube, se
/// agranda y se desvanece; entonces aparece su rótulo en la cabecera. GPUI 0.3
/// no expone `transform`/`scale` en `Styled`, así que el tamaño se aproxima
/// cambiando el tamaño de fuente dentro de la franja fija de 64 px.
#[derive(Clone, Default)]
pub struct TituloParallax {
    avance: f32,
    rotulo: bool,
    generacion: u64,
}

impl TituloParallax {
    /// Registra el desplazamiento del cuerpo y devuelve `true` si cambió algo de
    /// lo que depende el título: solo se repinta mientras cambia.
    pub fn registrar(&mut self, offset_y: f32) -> bool {
        let avance = (-offset_y).clamp(0.0, LIMITE_TITULO_PARALLAX);
        let rotulo = avance >= LIMITE_TITULO_PARALLAX - 0.5;
        let cambio = (avance - self.avance).abs() > 0.01 || rotulo != self.rotulo;

        self.avance = avance;
        if self.rotulo != rotulo {
            self.rotulo = rotulo;
            self.generacion = self.generacion.wrapping_add(1);
        }
        cambio
    }

    /// Reinicia el estado al abrir/cambiar de pestaña.
    pub fn reiniciar(&mut self) {
        *self = Self::default();
    }

    /// Título grande centrado, recortado en el borde superior del cuerpo.
    pub fn grande(&self, etiqueta: impl Into<SharedString>, color: gpui::Hsla) -> AnyElement {
        let progreso = (self.avance / LIMITE_TITULO_PARALLAX).clamp(0.0, 1.0);
        let tamano = TEXTO_TITULO_PARALLAX * (1.0 + AUMENTO_TITULO_PARALLAX * progreso);
        let texto: SharedString = etiqueta.into();
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(ALTO_TITULO_PARALLAX))
            .overflow_hidden()
            .child(
                div()
                    .relative()
                    .top(px(-self.avance * FACTOR_PARALLAX))
                    .w_full()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(0.85 * (1.0 - progreso))
                    .child(
                        div()
                            .w_full()
                            .px(px(ESPACIO_L))
                            .font_family(familia_titulo())
                            .text_size(px(tamano))
                            .line_height(px(alto_linea(tamano, INTERLINEADO_TITULO)))
                            .text_color(color)
                            .text_center()
                            .line_clamp(2)
                            .child(texto),
                    ),
            )
            .into_any_element()
    }

    /// Rótulo de la cabecera que sustituye al título grande al desplazar.
    pub fn rotulo(
        &self,
        id: &str,
        etiqueta: impl Into<SharedString>,
        color: gpui::Hsla,
        tamano: f32,
    ) -> AnyElement {
        let rotulo = div()
            .font_family(familia_titulo())
            .text_size(px(tamano))
            .line_height(px(alto_linea(tamano, INTERLINEADO_TITULO)))
            .text_color(color)
            .line_clamp(2)
            .child(etiqueta.into());
        if self.generacion == 0 {
            return rotulo.opacity(0.0).into_any_element();
        }
        let (estado, inicial) = if self.rotulo {
            ("visible", 0.0f32)
        } else {
            ("oculto", 1.0f32)
        };
        rotulo
            .with_animation(
                SharedString::from(format!("titulo_{id}_{estado}_{}", self.generacion)),
                Animation::new(Duration::from_millis(MS_ROTULO)).with_easing(ease_out_quint()),
                move |el, progreso| el.opacity(inicial + (1.0 - 2.0 * inicial) * progreso),
            )
            .into_any_element()
    }
}

/// Panel modal, con el alto limitado al hueco útil de la ventana
/// (`max_h_full`), así el panel se encoge con la ventana en vez de desbordarla;
/// cada vista con un tope menor lo acota con [`alto_modal`].
pub fn panel_modal_con_acento(_acento_color: gpui::Hsla) -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .w(px(560.0))
        .max_w_full()
        .max_h_full()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .overflow_hidden()
        .child(silueta_pixelada(panel(), RECORTE_MODAL))
        .text_color(texto())
        .font_family(familia_ui())
        .shadow(vec![BoxShadow {
            color: {
                let mut sombra = crate::comps::tokens::fondo();
                sombra.a = 0.45;
                sombra
            },
            offset: point(px(0.0), px(12.0)),
            blur_radius: px(32.0),
            spread_radius: px(0.0),
            inset: false,
        }])
}

/// Alto máximo de un modal dentro de la ventana, con tope opcional.
pub fn alto_modal(window: &Window, tope: f32) -> gpui::Pixels {
    let disponible = (a_diseno(f32::from(window.viewport_size().height)) - MARGEN_MODAL * 2.0)
        .max(0.0);
    px(disponible.min(tope))
}

/// Comportamiento del velo de un modal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FondoModal {
    /// Fundido de entrada y salida junto al panel.
    Animado,
    /// Velo a plena opacidad: permite relevar un modal por otro sin que el
    /// fondo parpadee ni se oscurezca dos veces.
    Fijo,
}

/// Overlay absoluto de un modal con velo y panel fundidos y escalados de forma
/// uniforme en `MS_ANIMACION_MODAL`.
///
/// `id` debe incluir la generación de la animación para que GPUI la reinicie
/// en cada apertura y cierre; el panel debe construirse con la misma escala
/// (`escala_animacion_modal`). Con movimiento reducido GPUI salta al estado
/// final.
pub fn modal_animado(
    id: impl Into<SharedString>,
    cerrando: bool,
    panel: impl IntoElement + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    modal_animado_con_fondo(id, cerrando, FondoModal::Animado, panel, window, cx)
}

/// Como [`modal_animado`], con control del velo para encadenar modales.
pub fn modal_animado_con_fondo(
    id: impl Into<SharedString>,
    cerrando: bool,
    fondo: FondoModal,
    panel: impl IntoElement + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let escala = escala_animacion_modal(id.clone(), cerrando, window, cx);
    let duracion = Animation::new(Duration::from_millis(MS_ANIMACION_MODAL))
        .with_easing(ease_out_cubic);
    let velo: AnyElement = match fondo {
        FondoModal::Animado => div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(velo_modal())
            .with_animation(
                SharedString::from(format!("{id}:velo")),
                duracion.clone(),
                move |el, progreso| {
                    let factor = if cerrando { 1.0 - progreso } else { progreso };
                    el.opacity(factor)
                },
            )
            .into_any_element(),
        FondoModal::Fijo => div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(velo_modal())
            .into_any_element(),
    };
    let cuadro = div()
        .size_full()
        .min_h(px(0.0))
        .flex()
        .items_center()
        .justify_center()
        .p(px(MARGEN_MODAL))
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .max_w_full()
                .max_h_full()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(EscalaUniforme::nueva(escala, panel)),
        )
        .with_animation(
            SharedString::from(format!("{id}:cuadro")),
            duracion,
            move |el, progreso| {
                let factor = if cerrando { 1.0 - progreso } else { progreso };
                el.opacity(factor)
            },
        );
    div()
        .id(SharedString::from(format!("{id}:overlay")))
        .occlude()
        .absolute()
        .inset_0()
        .child(velo)
        .child(cuadro)
}

/// Espera para desmontar un modal tras iniciar su cierre.
///
/// Con movimiento reducido no hay animación que esperar y se desmonta en el
/// acto.
pub fn espera_animacion_modal(reduce_motion: bool) -> Duration {
    if reduce_motion {
        Duration::ZERO
    } else {
        Duration::from_millis(MS_ANIMACION_MODAL)
    }
}

/// Espera para desmontar un menú o popup tras iniciar su cierre. Con
/// movimiento reducido se desmonta en el acto, igual que los modales.
pub fn espera_cierre_menu(reduce_motion: bool) -> Duration {
    if reduce_motion {
        Duration::ZERO
    } else {
        Duration::from_millis(MS_CIERRE_MENU + MS_MARGEN_CIERRE_MENU)
    }
}

/// Caja del botón de cierre de un modal.
pub fn caja_cierre_modal(cierre: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .child(cierre.into_any_element())
}


///
/// Sin tooltip: la X es inequívoca y la etiqueta accesible se
/// conserva para el lector de pantalla. Sigue la paleta de la vista del modal
/// (glifo y hover).
pub fn boton_cerrar_modal(
    id: impl Into<SharedString>,
    etiqueta: impl Into<SharedString>,
    paleta: &PaletaAlbum,
    foco: Option<FocusHandle>,
    al_cerrar: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> BotonPixelado {
    let mut boton = BotonPixelado::nuevo(id, RUTA_ICONO_QUITAR, false, al_cerrar)
        .etiqueta(etiqueta)
        .paleta(*paleta)
        .fondo_hover(paleta.hover());
    if let Some(foco) = foco {
        boton = boton.foco(foco);
    }
    boton
}

/// Cabecera común de un modal: contenido flexible y X.
///
/// Sin borde inferior. El contenido se limita con `flex_1` y
/// `min_w(0)` para que un título largo no empuje la X.
pub fn cabecera_modal(
    contenido: impl IntoElement,
    cierre: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(ESPACIO_M))
        .w_full()
        .flex_shrink_0()
        .px(px(ESPACIO_L))
        .pt(px(ESPACIO_L))
        .child(div().flex_1().min_w(px(0.0)).child(contenido))
        .child(caja_cierre_modal(cierre))
}

/// Cabecera de formulario: título a la izquierda con subtítulo opcional y la X
/// centrada verticalmente contra el bloque.
pub fn cabecera_modal_formulario(
    titulo: impl IntoElement,
    subtitulo: Option<SharedString>,
    color: gpui::Hsla,
    cierre: impl IntoElement,
) -> Div {
    let mut textos = div()
        .flex()
        .flex_col()
        .gap(px(ESPACIO_S))
        .flex_1()
        .min_w(px(0.0))
        .child(titulo_modal(titulo, color));
    if let Some(subtitulo) = subtitulo {
        textos = textos.child(
            div()
                .w_full()
                .truncate()
                .text_size(px(TEXTO_S))
                .text_color(texto_tenue())
                .child(subtitulo),
        );
    }
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(ESPACIO_M))
        .w_full()
        .flex_shrink_0()
        .px(px(ESPACIO_L))
        .pt(px(ESPACIO_L))
        .pb(px(ESPACIO_S))
        .child(textos)
        .child(caja_cierre_modal(cierre))
}

/// Título de cabecera de un modal (dot-matrix, `TEXTO_L`, como máximo 2 líneas).
pub fn titulo_modal(contenido: impl IntoElement, color: gpui::Hsla) -> Div {
    div()
        .font_family(familia_titulo())
        .text_size(px(TEXTO_L))
        .line_height(px(alto_linea(TEXTO_L, INTERLINEADO_TITULO)))
        .text_color(color)
        .line_clamp(2)
        .child(contenido)
}

/// Pie de acciones de un modal.
pub fn acciones_modal() -> Div {
    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(ESPACIO_S))
        .px(px(ESPACIO_L))
        .py(px(ESPACIO_M))
        .flex_shrink_0()
}

/// Botón «Cancelar» de un modal (texto normal, nunca tenue).
pub fn boton_cancelar(
    id: impl Into<SharedString>,
    etiqueta: impl Into<SharedString>,
    foco: Option<FocusHandle>,
    al_pulsar: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> BotonRetro {
    let mut boton = BotonRetro::nuevo(id, etiqueta)
        .tamano(TamanoBoton::Sm)
        .icono(RUTA_ICONO_QUITAR)
        .colores(ColoresBoton {
            foreground: texto(),
            ..ColoresBoton::secundario()
        })
        .on_click(al_pulsar);
    if let Some(foco) = foco {
        boton = boton.foco(foco);
    }
    boton
}

/// Botón primario de un modal; usa el acento de la paleta del modal y las
/// confirmaciones destructivas lo pintan en rojo.
pub fn boton_primario(
    id: impl Into<SharedString>,
    etiqueta: impl Into<SharedString>,
    destructivo: bool,
    paleta: &PaletaAlbum,
    foco: Option<FocusHandle>,
    al_pulsar: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> BotonRetro {
    let colores = if destructivo {
        ColoresBoton::destructivo()
    } else {
        ColoresBoton::primario_paleta(paleta)
    };
    let mut boton = BotonRetro::nuevo(id, etiqueta)
        .tamano(TamanoBoton::Sm)
        .colores(colores)
        .on_click(al_pulsar);
    if destructivo {
        boton = boton.icono(RUTA_ICONO_ELIMINAR);
    }
    if let Some(foco) = foco {
        boton = boton.foco(foco);
    }
    boton
}

/// Mueve un índice de selección dentro de `0..total` con envoltura.
pub fn mover_seleccion(actual: usize, total: usize, delta: isize) -> usize {
    if total == 0 {
        return 0;
    }
    let actual = actual.min(total - 1) as isize;
    (actual + delta).rem_euclid(total as isize) as usize
}

#[cfg(test)]
mod pruebas {
    use super::{mover_seleccion, TituloParallax};

    #[test]
    fn el_despliegue_abre_ancho_luego_alto_y_opacidad_temprana() {
        use super::{avance_despliegue, opacidad_cierre};

        let inicio = avance_despliegue(0.0);
        assert!((inicio.ancho - 0.5).abs() < 1e-5);
        assert!((inicio.alto - 0.3).abs() < 1e-5);
        assert!((inicio.opacidad - 0.2).abs() < 1e-5);

        // Al 30 % la opacidad ya llegó al máximo y el ancho casi también;
        // el alto sigue creciendo.
        let temprano = avance_despliegue(0.3);
        assert!((temprano.opacidad - 1.0).abs() < 1e-5);
        assert!(temprano.ancho > 0.93 && temprano.alto < 1.0);

        // Al 60 % el ancho terminó y el alto todavía no.
        let medio = avance_despliegue(0.6);
        assert!((medio.ancho - 1.0).abs() < 1e-5);
        assert!(medio.alto < 1.0);

        let final_ = avance_despliegue(1.0);
        assert!((final_.ancho - 1.0).abs() < 1e-5);
        assert!((final_.alto - 1.0).abs() < 1e-5);
        assert!((final_.opacidad - 1.0).abs() < 1e-5);

        // La opacidad de cierre va de 1 a 0.
        assert!((opacidad_cierre(0.0) - 1.0).abs() < 1e-5);
        assert!((opacidad_cierre(1.0)).abs() < 1e-5);
    }

    #[test]
    fn la_seleccion_de_menu_rodea_por_los_extremos() {
        assert_eq!(mover_seleccion(0, 4, 1), 1);
        assert_eq!(mover_seleccion(3, 4, 1), 0);
        assert_eq!(mover_seleccion(0, 4, -1), 3);
        assert_eq!(mover_seleccion(2, 0, 1), 0);
        assert_eq!(mover_seleccion(9, 4, 0), 3);
    }

    #[test]
    fn el_titulo_parallax_avanza_acotado_y_reinicia() {
        let mut titulo = TituloParallax::default();
        assert!(!titulo.registrar(0.0));
        assert_eq!(titulo.avance, 0.0);
        assert!(!titulo.rotulo);

        // El desplazamiento avanza con el scroll y solo repinta si cambia.
        assert!(titulo.registrar(-32.0));
        assert_eq!(titulo.avance, 32.0);
        assert!(!titulo.registrar(-32.001));

        // Al llegar al límite aparece el rótulo y se acota el avance.
        assert!(titulo.registrar(-100.0));
        assert_eq!(titulo.avance, 64.0);
        assert!(titulo.rotulo);
        let generacion = titulo.generacion;
        assert!(!titulo.registrar(-120.0));
        assert_eq!(titulo.generacion, generacion);

        // Al volver al tope se invierte y el siguiente registro reinicia.
        assert!(titulo.registrar(0.0));
        assert!(!titulo.rotulo);
        assert!(titulo.generacion > generacion);
        titulo.reiniciar();
        assert_eq!(titulo.avance, 0.0);
        assert_eq!(titulo.generacion, 0);
        assert!(!titulo.rotulo);
    }

    #[test]
    fn el_cierre_modal_espera_solo_sin_movimiento_reducido() {
        use super::{MS_ANIMACION_MODAL, espera_animacion_modal};
        use std::time::Duration;
        assert_eq!(
            espera_animacion_modal(false),
            Duration::from_millis(MS_ANIMACION_MODAL)
        );
        assert_eq!(espera_animacion_modal(true), Duration::ZERO);
    }
}
