//! Modales, confirmación, menús contextuales, submenús y desplegables.
//!
//! Son piezas de chrome y composición: los paneles y opciones usan los tokens
//! del tema y la navegación por índice de menú es una función pura con prueba.

use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, ClickEvent, Div, FocusHandle,
    IntoElement, ParentElement, SharedString, Stateful, Styled, Window, div, ease_out_quint,
    point, px, rgba,
};

use crate::comps::controles::{BotonPixelado, BotonRetro, ColoresBoton, TamanoBoton};
use crate::comps::pintura::silueta_pixelada;
use crate::comps::tokens::{
    RECORTE_MODAL, acento, familia_titulo, familia_ui, panel, texto, texto_tenue,
};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{RUTA_ICONO_ELIMINAR, RUTA_ICONO_QUITAR};

/// Duración de la animación de entrada y salida de los modales.
pub const MS_ANIMACION_MODAL: u64 = 160;
/// Escala inicial del cuadro modal al abrir y al terminar de cerrar.
const ESCALA_MODAL_INICIAL: f32 = 0.8;
/// Margen entre el panel de un modal y los bordes de la ventana.
pub const MARGEN_MODAL: f32 = ESPACIO_L;
/// Grosor del resalte superior del panel modal.
const GROSOR_RESALTE_MODAL: f32 = 2.0;

/// Velo estándar de los modales.
pub fn velo_modal() -> gpui::Hsla {
    rgba(0x00000099).into()
}

/// Resalte superior del panel modal, apartado de los escalones de la silueta.
fn resalte_modal(acento_color: gpui::Hsla) -> Div {
    div()
        .absolute()
        .top_0()
        .left(px(RECORTE_MODAL))
        .right(px(RECORTE_MODAL))
        .h(px(GROSOR_RESALTE_MODAL))
        .rounded_full()
        .bg(acento_color)
        .opacity(0.5)
}

/// Alto de la franja del título grande con parallax de un modal.
pub const ALTO_TITULO_PARALLAX: f32 = 64.0;
/// Avance del scroll en el que el título grande termina de ocultarse.
const LIMITE_TITULO_PARALLAX: f32 = 64.0;
/// Fracción del scroll que acompaña al título (efecto parallax).
const FACTOR_PARALLAX: f32 = 0.5;
/// Fundido del rótulo de la cabecera al aparecer o retirarse.
const MS_ROTULO: u64 = 220;

/// Título con parallax de un modal (port de `modal::TituloParallax` de Kael).
///
/// El título grande va centrado sobre el cuerpo y, al desplazarlo, sube, se
/// agranda y se desvanece; entonces aparece su rótulo en la cabecera. GPUI 0.3
/// no expone `transform`/`scale` en `Styled`, así que el tamaño se aproxima
/// cambiando el tamaño de fuente dentro de la franja fija de 64 px.
#[derive(Clone, Default)]
pub struct TituloParallaxGpui {
    avance: f32,
    rotulo: bool,
    generacion: u64,
}

impl TituloParallaxGpui {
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
        let tamano = 24.0 * (1.0 + 0.5 * progreso);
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

/// Panel base de un modal: silueta pixelada del tema, resalte de acento y sombra.
///
/// El resalte usa el acento del tema; las vistas con paleta propia usan
/// [`panel_modal_con_acento`].
pub fn panel_modal() -> Div {
    panel_modal_con_acento(acento())
}

/// Panel modal con el resalte teñido con el acento de la vista que lo abre.
///
/// El alto se limita al hueco útil de la ventana (`max_h_full`), así el panel
/// se encoge con la ventana en vez de desbordarla; cada vista con un tope menor
/// lo acota con [`alto_modal`].
pub fn panel_modal_con_acento(acento_color: gpui::Hsla) -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .w(px(560.0))
        .max_w_full()
        .max_h_full()
        .min_h(px(0.0))
        .overflow_hidden()
        .child(silueta_pixelada(panel(), RECORTE_MODAL))
        .child(resalte_modal(acento_color))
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
    let disponible =
        (f32::from(window.viewport_size().height) - MARGEN_MODAL * 2.0).max(0.0);
    px(disponible.min(tope))
}

/// Overlay absoluto de un modal con velo y panel fundidos en 160 ms.
///
/// `id` debe incluir la generación de la animación para que GPUI la reinicie
/// en cada apertura y cierre. Con movimiento reducido GPUI salta al estado
/// final, igual que Kael. GPUI 0.3 no expone `scale`/transformaciones en
/// `Styled`: la escala 0.8→1 de Kael se documenta como limitación y aquí solo
/// se anima la opacidad; no se simula con cambios de layout por frame.
pub fn modal_animado(
    id: impl Into<SharedString>,
    cerrando: bool,
    panel: impl IntoElement + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    // GPUI 0.3 no expone transformaciones de escala en `div`: se aproxima
    // escalando el hueco que ocupa el panel (tamaño natural × factor) y
    // animando también la opacidad, como el `scale(0.8 → 1)` de Kael.
    let natural = window
        .use_keyed_state(
            SharedString::from(format!("modal_escala:{id}")),
            cx,
            |_, _| Rc::new(Cell::new(None::<gpui::Size<gpui::Pixels>>)),
        )
        .read(cx)
        .clone();
    let natural_medida = Rc::clone(&natural);
    let natural_escala = Rc::clone(&natural);
    let duracion = Animation::new(Duration::from_millis(MS_ANIMACION_MODAL))
        .with_easing(ease_out_quint());
    let duracion_escala = duracion.clone();
    let velo = div()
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
        );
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
                .on_children_prepainted(move |bounds, _, _| {
                    if natural_medida.get().is_none()
                        && let Some(bounds) = bounds.first()
                        && f32::from(bounds.size.width) > 0.5
                        && f32::from(bounds.size.height) > 0.5
                    {
                        natural_medida.set(Some(bounds.size));
                    }
                })
                .child(panel)
                .with_animation(
                    SharedString::from(format!("{id}:escala")),
                    duracion_escala,
                    move |el, progreso| {
                        let avance = if cerrando { 1.0 - progreso } else { progreso };
                        // Al terminar la apertura se devuelve el tamaño natural
                        // actual: conservar el medido al montar impedía que el
                        // panel encogiera con la ventana y respetara el margen.
                        if !cerrando && avance >= 1.0 - 1e-4 {
                            return el;
                        }
                        let escala =
                            ESCALA_MODAL_INICIAL + (1.0 - ESCALA_MODAL_INICIAL) * avance;
                        if let Some(size) = natural_escala.get() {
                            el.w(px(f32::from(size.width) * escala))
                                .h(px(f32::from(size.height) * escala))
                        } else {
                            el
                        }
                    },
                ),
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
/// acto, como `should_reduce_work()` en Kael.
pub fn espera_animacion_modal(reduce_motion: bool) -> Duration {
    if reduce_motion {
        Duration::ZERO
    } else {
        Duration::from_millis(MS_ANIMACION_MODAL)
    }
}

/// Pista «Esc» junto a la X de un modal, como la cabecera de Kael.
pub fn caja_cierre_modal(cierre: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap(px(ESPACIO_S))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(texto_tenue())
                .child("Esc"),
        )
        .child(cierre.into_any_element())
}


///
/// Sin tooltip, como en Kael: la X es inequívoca y la etiqueta accesible se
/// conserva para el lector de pantalla. Sigue la paleta de la vista del modal
/// (glifo y hover); Ajustes le pasa la paleta del tema por defecto.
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

/// Cabecera común de un modal: contenido flexible, pista «Esc» y X.
///
/// Sin borde inferior, como en Kael. El contenido se limita con `flex_1` y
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

/// Título de cabecera de un modal (dot-matrix, 18 px, como máximo 2 líneas).
pub fn titulo_modal(contenido: impl IntoElement, color: gpui::Hsla) -> Div {
    div()
        .font_family(familia_titulo())
        .text_size(px(18.0))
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
    use super::{mover_seleccion, TituloParallaxGpui};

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
        let mut titulo = TituloParallaxGpui::default();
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
