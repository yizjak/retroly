//! Deslizadores de seek y volumen con arrastre global y rueda.
//!
//! La rueda discreta sube/adelanta con muesca positiva; el trackpad (gesto
//! continuo en píxeles) llega con signo contrario y se invierte en
//! `lineas_rueda` para que dos dedos arriba retroceda y abajo avance.
//!
//! El arrastre lo sigue el propio carril mediante `on_drag_move` de GPUI, que
//! entrega los movimientos aunque el puntero salga del control. Los bounds se
//! guardan en una celda compartida que actualiza el `canvas` de prepaint.

use crate::tema::TEXTO_M;
use crate::tema::{ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Bounds, DispatchPhase, Div, FocusHandle, Hsla, IntoElement, MouseButton, ParentElement,
    Pixels, Render, RenderOnce, Rgba, ScrollDelta, ScrollEvent, Styled, Window, div,
    linear_color_stop, linear_gradient, relative,
};
use crate::comps::tokens::px;

use crate::comps::pintura::{franja_brillo, silueta_pixelada};
use crate::comps::tokens::{
    acento, borde as borde_tema, familia_ui, panel as panel_tema, panel_alt,
    texto as texto_tema,
};
/// Alto del globo de atajo y separación respecto al carril.
const ALTO_AYUDA: f32 = 26.0;
const SEPARACION_AYUDA: f32 = ESPACIO_S;

/// Marca de arrastre propia de un carril.
#[derive(Clone)]
pub struct ArrastreDeslizador(pub &'static str);

/// Vista vacía que GPUI usa como fantasma del arrastre.
pub struct FantasmaDeslizador;

impl Render for FantasmaDeslizador {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Ancho de la columna de un carril vertical.
pub const ANCHO_CARRIL_VERTICAL: f32 = 24.0;
/// Alto por defecto de un carril vertical.
pub const LARGO_CARRIL_VERTICAL: f32 = 84.0;
/// Recorte pixelado del thumb.
const RECORTE_THUMB: f32 = 4.0;
/// Crecimiento al pasar el puntero sobre el carril.
const ESCALA_HOVER_THUMB: f32 = 1.15;
/// Alfa del arranque del relleno (`0x66`).
const ALFA_LLENADO_INICIO: f32 = 0x66 as f32 / 255.0;

/// Tamaños de carril/thumb.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TamanoDeslizador {
    Sm,
    Md,
}

impl TamanoDeslizador {
    fn alto_pista(self) -> f32 {
        match self {
            Self::Sm => 3.0,
            Self::Md => 4.0,
        }
    }

    fn ancho_thumb(self) -> f32 {
        match self {
            Self::Sm => 20.0,
            Self::Md => 24.0,
        }
    }

    fn alto_thumb(self) -> f32 {
        (self.ancho_thumb() * 0.62).round()
    }
}
/// Cuánto sobresale por debajo el thumb vertical pequeño (mitad de su alto).
pub(crate) fn desborde_thumb_vertical() -> f32 {
    TamanoDeslizador::Sm.alto_thumb() * 0.5
}

/// Píxeles de trackpad que representa una línea de rueda.
pub const PIXELES_POR_LINEA_RUEDA: f32 = 50.0;

/// Líneas equivalentes de un delta de scroll: la rueda llega en líneas y el
/// trackpad en píxeles o fracciones de línea.
pub fn lineas_desde_delta(delta: &ScrollDelta) -> f32 {
    match delta {
        ScrollDelta::Lines(lineas) => lineas.y,
        ScrollDelta::Pixels(pixeles) => f32::from(pixeles.y) / PIXELES_POR_LINEA_RUEDA,
    }
}

/// Líneas de rueda de un evento de scroll completo.
///
/// El trackpad entrega `Pixels` con el signo invertido respecto a la rueda
/// (dos dedos arriba = y positivo), así que solo se invierte el gesto continuo.
pub fn lineas_rueda(evento: &ScrollEvent) -> f32 {
    let lineas = lineas_desde_delta(&evento.delta);
    if rueda_discreta(&evento.delta) {
        lineas
    } else {
        -lineas
    }
}

/// Distingue una rueda discreta (líneas enteras) de un gesto de trackpad.
pub fn rueda_discreta(delta: &ScrollDelta) -> bool {
    matches!(delta, ScrollDelta::Lines(lineas) if lineas.y.abs() >= 1.0 && lineas.y.fract().abs() <= 0.001)
}

/// Avance del seek por rueda o trackpad, en segundos (positivo = adelante).
pub fn delta_progreso_rueda(lineas: f32, discreta: bool) -> f32 {
    if discreta {
        lineas.signum() * 5.0
    } else {
        lineas * 5.0
    }
}

/// Acumula fracciones de línea del trackpad y devuelve los pasos enteros.
///
/// La rueda discreta no exige pasos: cada muesca es un paso de signo. Así el
/// trackpad avanza proporcionalmente sin perder los deltas pequeños.
pub fn pasos_rueda_acumulados(acumulador: &mut f32, lineas: f32) -> f32 {
    *acumulador += lineas;
    let pasos = acumulador.trunc();
    if pasos != 0.0 {
        *acumulador -= pasos;
    }
    pasos
}

/// Cuantiza una fracción `0..=1` a pasos de 1 % (el volumen de Retroly).
pub fn volumen_al_paso(fraccion: f32) -> f32 {
    (fraccion.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

/// Fracción horizontal del puntero dentro del carril.
pub fn fraccion_desde_x(x: f32, izquierda: f32, ancho: f32) -> f32 {
    if ancho <= 0.0 {
        return 0.0;
    }
    ((x - izquierda) / ancho).clamp(0.0, 1.0)
}

/// Fracción vertical (arriba = 1, abajo = 0) del puntero dentro del carril.
pub fn fraccion_desde_y(y: f32, arriba: f32, alto: f32) -> f32 {
    if alto <= 0.0 {
        return 0.0;
    }
    (1.0 - (y - arriba) / alto).clamp(0.0, 1.0)
}

/// Fracción horizontal de una posición de ventana respecto a `bounds`.
fn fraccion_en(bounds: Bounds<Pixels>, posicion_x: f32) -> f32 {
    fraccion_desde_x(
        posicion_x,
        f32::from(bounds.left()),
        f32::from(bounds.size.width),
    )
}

/// Fracción vertical de una posición de ventana respecto a `bounds`.
fn fraccion_vertical_en(bounds: Bounds<Pixels>, posicion_y: f32) -> f32 {
    fraccion_desde_y(
        posicion_y,
        f32::from(bounds.top()),
        f32::from(bounds.size.height),
    )
}

/// Mezcla RGB de dos colores opacos.
fn mezclar_rgb(desde: Hsla, hacia: Hsla, t: f32) -> Hsla {
    let a = desde.to_rgb();
    let b = hacia.to_rgb();
    let t = t.clamp(0.0, 1.0);
    let mezclar = |x: f32, y: f32| x + (y - x) * t;
    Hsla::from(Rgba {
        r: mezclar(a.r, b.r),
        g: mezclar(a.g, b.g),
        b: mezclar(a.b, b.b),
        a: mezclar(a.a, b.a),
    })
}

/// Colores del carril con la paleta de la vista: el relleno nace con el 40 %
/// del acento sobre `panel_alt` y llega al acento pleno; el tramo vacío usa el
/// `panel_alt` de la paleta en oscuro y ese arranque en claro.
fn colores_carril(acento: Hsla, panel_alt_paleta: Option<Hsla>) -> (Hsla, Hsla) {
    let base = panel_alt_paleta.unwrap_or_else(panel_alt);
    let inicio = mezclar_rgb(base, acento, ALFA_LLENADO_INICIO);
    let vacio = if crate::tema::oscuro_activo() {
        base
    } else {
        inicio
    };
    (inicio, vacio)
}

/// Deslizador con arrastre en toda la ventana.
#[derive(IntoElement)]
pub struct Deslizador {
    id: &'static str,
    fraccion: f32,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    al_iniciar: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    al_cambiar: Rc<dyn Fn(f32, &mut Window, &mut App)>,
    al_soltar: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    al_rueda: Option<Rc<dyn Fn(&ScrollEvent, &mut Window, &mut App)>>,
    vertical: Option<f32>,
    foco: Option<FocusHandle>,
    relleno: Option<Hsla>,
    panel_alt: Option<Hsla>,
    resalte_foco: Option<Hsla>,
    tamano: TamanoDeslizador,
    pasos: usize,
    centrado: bool,
    marcas_colores: Option<(Hsla, Hsla)>,
    etiqueta: Option<&'static str>,
    ayuda_derecha: bool,
}

impl Deslizador {
    pub fn nuevo(
        id: &'static str,
        fraccion: f32,
        bounds: Rc<Cell<Bounds<Pixels>>>,
        al_cambiar: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id,
            fraccion,
            bounds,
            al_iniciar: None,
            al_cambiar: Rc::new(al_cambiar),
            al_soltar: None,
            al_rueda: None,
            vertical: None,
            foco: None,
            relleno: None,
            panel_alt: None,
            resalte_foco: None,
            tamano: TamanoDeslizador::Sm,
            pasos: 0,
            centrado: false,
            marcas_colores: None,
            etiqueta: None,
            ayuda_derecha: false,
        }
    }

    pub fn al_soltar(mut self, al_soltar: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.al_soltar = Some(Rc::new(al_soltar));
        self
    }

    /// Se llama al pulsar el carril (antes del primer cambio), para marcar el
    /// arrastre en curso aunque un popup con `occlude()` corte el evento a la raíz.
    pub fn al_iniciar(mut self, al_iniciar: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.al_iniciar = Some(Rc::new(al_iniciar));
        self
    }

    pub fn al_rueda(
        mut self,
        al_rueda: impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.al_rueda = Some(Rc::new(al_rueda));
        self
    }

    /// Convierte el carril en vertical con el alto indicado.
    pub fn vertical(mut self, largo: f32) -> Self {
        self.vertical = Some(largo);
        self
    }

    /// Hace el carril enfocable con su anillo.
    pub fn foco(mut self, foco: FocusHandle) -> Self {
        self.foco = Some(foco);
        self
    }

    /// Color del tramo lleno (por defecto el acento del tema).
    pub fn relleno(mut self, color: Hsla) -> Self {
        self.relleno = Some(color);
        self
    }

    /// Fondo de la paleta de la vista para el carril (el tramo vacío y el
    /// arranque del degradado); sin él se usa el `panel_alt` del tema.
    pub fn carril_paleta(mut self, panel_alt: Hsla) -> Self {
        self.panel_alt = Some(panel_alt);
        self
    }

    /// Carril mediano (seek inmersivo): 4 px de pista y thumb 24×15.
    pub fn mediano(mut self) -> Self {
        self.tamano = TamanoDeslizador::Md;
        self
    }

    /// Convierte el carril en un deslizador de pasos discretos con marcas.
    pub fn pasos(mut self, pasos: usize) -> Self {
        self.pasos = pasos;
        self
    }

    /// Rellena desde el centro (valor neutro) hacia el thumb, en ambos sentidos.
    pub fn centrado(mut self) -> Self {
        self.centrado = true;
        self
    }

    /// Colores de las marcas de pasos: `(rellenas, vacías)`. Sin ellos usa
    /// `sobre_acento()` y `texto_tenue()` del tema.
    pub fn marcas_colores(mut self, rellenas: Hsla, vacias: Hsla) -> Self {
        self.marcas_colores = Some((rellenas, vacias));
        self
    }

    /// Fondo opaco del carril enfocado con el teclado (`PaletaAlbum::hover()`
    /// de la vista); sin él cae al `panel_alt` del tema.
    pub fn resalte_foco(mut self, color: Hsla) -> Self {
        self.resalte_foco = Some(color);
        self
    }

    pub fn etiqueta(mut self, etiqueta: &'static str) -> Self {
        self.etiqueta = Some(etiqueta);
        self
    }

    /// Coloca la ayuda de teclado a la derecha del carril vertical (útil
    /// cuando a la izquierda no hay hueco, como en la mini).
    pub fn ayuda_a_la_derecha(mut self) -> Self {
        self.ayuda_derecha = true;
        self
    }
}

impl RenderOnce for Deslizador {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let fraccion = self.fraccion.clamp(0.0, 1.0);
        let bounds_pintura = Rc::clone(&self.bounds);
        let bounds_inicio = Rc::clone(&self.bounds);
        let bounds_mover = Rc::clone(&self.bounds);
        let al_iniciar = self.al_iniciar.clone();
        let al_cambiar_inicio = Rc::clone(&self.al_cambiar);
        let al_cambiar_mover = Rc::clone(&self.al_cambiar);
        let al_soltar = self.al_soltar.clone();
        let al_soltar_fuera = self.al_soltar.clone();
        let id_carril = self.id;
        let vertical = self.vertical;
        let ayuda_derecha = self.ayuda_derecha;
        let relleno = self.relleno.unwrap_or_else(acento);
        let (inicio, carril_vacio) = colores_carril(relleno, self.panel_alt);
        let tamano = self.tamano;
        let alto_pista = tamano.alto_pista();
        let ancho_thumb = tamano.ancho_thumb();
        let alto_thumb = tamano.alto_thumb();
        // El globo del atajo y el resalte son solo del modo teclado explícito:
        // al pulsar con el ratón se apaga el modo y se repinta en la raíz.
        let enfocado = crate::comps::foco::modo_teclado()
            && self.foco.as_ref().is_some_and(|foco| foco.is_focused(window));
        // Resalte `paleta.hover()`, sin borde ni
        // desplazamiento del carril.
        let resalte_foco = self.resalte_foco.unwrap_or_else(panel_alt);
        let alto_carril = if vertical.is_some() {
            self.vertical.unwrap_or(0.0)
        } else {
            (alto_thumb + 8.0).max(20.0)
        };

        let mut carril = div()
            .group(self.id)
            .id(gpui::ElementId::Name(self.id.into()))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.0))
            .when(enfocado, |el| el.bg(resalte_foco))
            .when_some(vertical, |el, largo| {
                el.w(px(ANCHO_CARRIL_VERTICAL)).h(px(largo))
            })
            .when(vertical.is_none(), |el| el.w_full().h(px(alto_carril)))
            .on_mouse_down(MouseButton::Left, move |evento, window, cx| {
                if let Some(al_iniciar) = al_iniciar.as_ref() {
                    al_iniciar(window, cx);
                }
                let fraccion = if vertical.is_some() {
                    fraccion_vertical_en(bounds_inicio.get(), f32::from(evento.position.y))
                } else {
                    fraccion_en(bounds_inicio.get(), f32::from(evento.position.x))
                };
                al_cambiar_inicio(fraccion, window, cx);
            })
            .on_drag(ArrastreDeslizador(self.id), |_, _, _, cx| {
                cx.new(|_| FantasmaDeslizador)
            })
            .on_drag_move::<ArrastreDeslizador>(move |evento, window, cx| {
                let ArrastreDeslizador(id) = evento.drag(cx);
                if *id != id_carril {
                    return;
                }
                let fraccion = if vertical.is_some() {
                    fraccion_vertical_en(bounds_mover.get(), f32::from(evento.event.position.y))
                } else {
                    fraccion_en(bounds_mover.get(), f32::from(evento.event.position.x))
                };
                al_cambiar_mover(fraccion, window, cx);
            });

        if let Some(al_soltar) = al_soltar {
            carril = carril.on_mouse_up(MouseButton::Left, move |_, window, cx| {
                al_soltar(window, cx);
            });
        }
        if let Some(al_soltar_fuera) = al_soltar_fuera {
            carril = carril.on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                al_soltar_fuera(window, cx);
            });
        }
        if let Some(al_rueda) = self.al_rueda {
            let bounds_rueda = Rc::clone(&self.bounds);
            carril = carril.child(
                gpui::canvas(
                    move |bounds, _, _| bounds_pintura.set(bounds),
                    move |_, _, window, _| {
                        window.on_mouse_event(move |evento: &ScrollEvent, fase, window, cx| {
                            if fase != DispatchPhase::Capture
                                || !bounds_rueda.get().contains(&evento.position)
                            {
                                return;
                            }
                            // Con un modal/menú/orden encima la rueda no debe
                            // mover el carril de detrás; los overlays deciden si
                            // la consumen o la reenvían a su propio scroll.
                            if crate::comps::scroll::rueda_bloqueada() {
                                return;
                            }
                            crate::comps::foco::marcar_raton();
                            cx.stop_propagation();
                            al_rueda(evento, window, cx);
                        });
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        } else {
            carril = carril.child(
                gpui::canvas(
                    move |bounds, _, _| bounds_pintura.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        }

        let pista = if vertical.is_some() {
            div()
                .relative()
                .w(px(alto_pista))
                .h_full()
                .rounded(px(alto_pista / 2.0))
                .bg(carril_vacio)
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(relative(fraccion))
                        .rounded(px(alto_pista / 2.0))
                        .bg(linear_gradient(
                            0.0,
                            linear_color_stop(inicio, 0.0),
                            linear_color_stop(relleno, 1.0),
                        )),
                )
                .child(thumb_pixelado(
                    self.id,
                    true,
                    fraccion,
                    relleno,
                    alto_pista,
                    ancho_thumb,
                    alto_thumb,
                ))
        } else {
            let mut pista_h = div()
                .relative()
                .w_full()
                .h(px(alto_pista))
                .rounded(px(alto_pista / 2.0))
                .bg(carril_vacio);
            if self.centrado {
                let (desde, largo) = rango_relleno_centrado(fraccion);
                pista_h = pista_h.child(
                    div()
                        .absolute()
                        .left(relative(desde))
                        .h_full()
                        .w(relative(largo))
                        .rounded(px(alto_pista / 2.0))
                        .bg(relleno),
                );
            } else {
                pista_h = pista_h.child(
                    div()
                        .h_full()
                        .w(relative(fraccion))
                        .rounded(px(alto_pista / 2.0))
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(inicio, 0.0),
                            linear_color_stop(relleno, 1.0),
                        )),
                );
            }
            let (marca_rellena, marca_vacia) = self.marcas_colores.unwrap_or_else(|| {
                (
                    crate::comps::tokens::sobre_acento(),
                    crate::comps::tokens::texto_tenue(),
                )
            });
            pista_h
                .children(marcas_pasos(
                    self.pasos,
                    fraccion,
                    alto_pista,
                    self.centrado,
                    marca_rellena,
                    marca_vacia,
                ))
                .child(thumb_pixelado(
                    self.id,
                    false,
                    fraccion,
                    relleno,
                    alto_pista,
                    ancho_thumb,
                    alto_thumb,
                ))
        };
        carril = carril.child(pista);

        let etiqueta_atajo = self.etiqueta;
        if let Some(foco) = self.foco.as_ref() {
            carril = carril.track_focus(foco);
        }
        if let Some(etiqueta) = etiqueta_atajo {
            carril = carril.aria_label(etiqueta);
            if enfocado {
                let burbuja = div()
                    .h(px(ALTO_AYUDA))
                    .px(px(ESPACIO_M))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(borde_tema())
                    .bg(panel_tema())
                    .font_family(familia_ui())
                    .text_size(px(TEXTO_M))
                    .text_color(texto_tema())
                    .child(etiqueta);
                let ayuda = if vertical.is_some() {
                    let lateral = if ayuda_derecha {
                        div()
                            .left(px(ANCHO_CARRIL_VERTICAL + SEPARACION_AYUDA))
                    } else {
                        div()
                            .right(px(ANCHO_CARRIL_VERTICAL + SEPARACION_AYUDA))
                    };
                    lateral
                        .absolute()
                        .top_0()
                        .h(px(alto_carril))
                        .flex()
                        .items_center()
                        .child(burbuja)
                        .into_any_element()
                } else {
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(alto_carril + SEPARACION_AYUDA))
                        .flex()
                        .justify_center()
                        .child(burbuja)
                        .into_any_element()
                };
                carril = carril.child(gpui::deferred(ayuda).into_any_element());
            }
        }
        carril
    }
}

/// Tramo `(inicio, largo)` del relleno que nace en el centro (0.5) y llega al
/// thumb, hacia cualquiera de los dos lados.
fn rango_relleno_centrado(fraccion: f32) -> (f32, f32) {
    let fraccion = fraccion.clamp(0.0, 1.0);
    if fraccion >= 0.5 {
        (0.5, fraccion - 0.5)
    } else {
        (fraccion, 0.5 - fraccion)
    }
}

/// Puntos de los pasos de un deslizador discreto, centrados sobre el carril.
fn marcas_pasos(
    pasos: usize,
    fraccion: f32,
    alto_pista: f32,
    centrado: bool,
    color_rellena: Hsla,
    color_vacia: Hsla,
) -> Vec<gpui::Div> {
    if pasos < 2 {
        return Vec::new();
    }
    const DIAMETRO: f32 = 4.0;
    let fraccion = fraccion.clamp(0.0, 1.0);
    let actual = (fraccion * (pasos - 1) as f32).round() as usize;
    (0..pasos)
        .map(|indice| {
            let posicion = indice as f32 / (pasos - 1) as f32;
            let relleno = if centrado {
                if fraccion > 0.5 {
                    posicion > 0.5 && posicion <= fraccion
                } else if fraccion < 0.5 {
                    posicion < 0.5 && posicion >= fraccion
                } else {
                    false
                }
            } else {
                indice <= actual
            };
            let color = if relleno { color_rellena } else { color_vacia };
            div()
                .absolute()
                .left(relative(posicion))
                .ml(px(-DIAMETRO / 2.0))
                .top(px((alto_pista - DIAMETRO) / 2.0))
                .w(px(DIAMETRO))
                .h(px(DIAMETRO))
                .rounded(px(DIAMETRO / 2.0))
                .bg(color)
                .opacity(0.7)
        })
        .collect()
}

/// Thumb del deslizador: tecla achatada y alargada en el acento, silueta
/// pixelada y brillo superior (sin borde ni sombra), con
/// crecimiento al hover centrado sobre el carril sin mover el layout.
#[allow(clippy::too_many_arguments)]
fn thumb_pixelado(
    grupo: &'static str,
    vertical: bool,
    fraccion: f32,
    relleno: Hsla,
    alto_pista: f32,
    ancho_thumb: f32,
    alto_thumb: f32,
) -> gpui::Stateful<Div> {
    let brillo = mezclar_rgb(relleno, Hsla::white(), 0.3);
    let ancho_hover = ancho_thumb * ESCALA_HOVER_THUMB;
    let alto_hover = alto_thumb * ESCALA_HOVER_THUMB;
    let (izq_base, izq_hover) = if vertical {
        (
            -(ancho_thumb - alto_pista) / 2.0,
            -(ancho_hover - alto_pista) / 2.0,
        )
    } else {
        (-ancho_thumb / 2.0, -ancho_hover / 2.0)
    };
    let mut thumb = div()
        .id(gpui::SharedString::from(format!("{grupo}:thumb")))
        .absolute()
        .w(px(ancho_thumb))
        .h(px(alto_thumb))
        // `group_hover` actualiza su estado en el elemento con `id`; sin él el
        // evento de grupo no llega y el thumb no crecía al pasar el puntero.
        .group_hover(grupo, move |estilo| {
            let mut estilo = estilo.w(px(ancho_hover)).h(px(alto_hover));
            estilo = if vertical {
                estilo.left(px(izq_hover)).mb(px(-alto_hover / 2.0))
            } else {
                estilo
                    .ml(px(izq_hover))
                    .top(px((alto_pista - alto_hover) / 2.0))
            };
            estilo
        })
        .child(silueta_pixelada(relleno, RECORTE_THUMB))
        .child(franja_brillo(brillo, RECORTE_THUMB));
    if vertical {
        thumb = thumb
            .bottom(relative(fraccion))
            .left(px(izq_base))
            .mb(px(-alto_thumb / 2.0));
    } else {
        thumb = thumb
            .left(relative(fraccion))
            .ml(px(izq_base))
            .top(px((alto_pista - alto_thumb) / 2.0));
    }
    thumb
}

#[cfg(test)]
mod pruebas {
    use super::{
        TamanoDeslizador, colores_carril, delta_progreso_rueda, fraccion_desde_x,
        fraccion_desde_y, lineas_desde_delta, lineas_rueda, mezclar_rgb,
        pasos_rueda_acumulados, rango_relleno_centrado, volumen_al_paso,
    };
    use gpui::{Hsla, ScrollDelta, ScrollEvent, point, px};

    #[test]
    fn el_relleno_centrado_sale_del_centro_en_ambos_sentidos() {
        assert_eq!(rango_relleno_centrado(0.5), (0.5, 0.0));
        assert_eq!(rango_relleno_centrado(0.75), (0.5, 0.25));
        assert_eq!(rango_relleno_centrado(0.25), (0.25, 0.25));
        assert_eq!(rango_relleno_centrado(0.0), (0.0, 0.5));
        assert_eq!(rango_relleno_centrado(2.0), (0.5, 0.5));
    }

    #[test]
    fn el_carril_usa_la_paleta_y_el_relleno_nace_mezclado() {
        let acento = Hsla {
            h: 0.6,
            s: 0.8,
            l: 0.6,
            a: 1.0,
        };
        let panel = Hsla {
            h: 0.6,
            s: 0.3,
            l: 0.2,
            a: 1.0,
        };
        let (inicio, _) = colores_carril(acento, Some(panel));
        let cerca = |a: Hsla, b: Hsla| {
            let (a, b) = (a.to_rgb(), b.to_rgb());
            (a.r - b.r).abs() < 1e-4
                && (a.g - b.g).abs() < 1e-4
                && (a.b - b.b).abs() < 1e-4
        };
        assert!(cerca(mezclar_rgb(panel, acento, 0.0), panel));
        assert!(cerca(mezclar_rgb(panel, acento, 1.0), acento));
        assert!(cerca(
            inicio,
            mezclar_rgb(panel, acento, 0x66 as f32 / 255.0)
        ));
        assert_eq!(TamanoDeslizador::Sm.alto_pista(), 3.0);
        assert_eq!(TamanoDeslizador::Md.ancho_thumb(), 24.0);
        assert_eq!(TamanoDeslizador::Md.alto_thumb(), 15.0);
    }

    #[test]
    fn la_rueda_avanza_hacia_delante_y_el_trackpad_es_proporcional() {
        // Rueda hacia arriba (líneas positivas) = adelante; hacia abajo, atrás.
        assert_eq!(delta_progreso_rueda(1.0, true), 5.0);
        assert_eq!(delta_progreso_rueda(-1.0, true), -5.0);
        assert_eq!(delta_progreso_rueda(0.5, false), 2.5);
        assert_eq!(delta_progreso_rueda(-0.5, false), -2.5);
        assert_eq!(
            lineas_desde_delta(&ScrollDelta::Pixels(point(px(0.0), px(25.0)))),
            0.5
        );
        assert_eq!(
            lineas_desde_delta(&ScrollDelta::Lines(point(0.0, -2.0))),
            -2.0
        );

        // El trackpad fraccionario se acumula sin perder los pasos pequeños.
        let mut acumulador = 0.0;
        assert_eq!(pasos_rueda_acumulados(&mut acumulador, 0.4), 0.0);
        assert_eq!(pasos_rueda_acumulados(&mut acumulador, 0.4), 0.0);
        assert_eq!(pasos_rueda_acumulados(&mut acumulador, 0.4), 1.0);
        assert!((acumulador - 0.2).abs() < 1e-5);
    }

    #[test]
    fn el_trackpad_invierte_el_gesto_y_la_rueda_no() {
        let evento = |delta| ScrollEvent {
            position: point(px(0.0), px(0.0)),
            delta,
            modifiers: Default::default(),
            touch_phase: Default::default(),
            source: Default::default(),
        };
        // Dos dedos hacia arriba (y positivo) retrocede; la muesca de rueda
        // positiva sigue adelantando.
        assert_eq!(
            lineas_rueda(&evento(ScrollDelta::Pixels(point(px(0.0), px(25.0))))),
            -0.5
        );
        assert_eq!(
            lineas_rueda(&evento(ScrollDelta::Lines(point(0.0, 1.0)))),
            1.0
        );
    }

    #[test]
    fn el_volumen_se_cuantiza_a_pasos_de_uno_por_ciento() {
        assert_eq!(volumen_al_paso(0.456), 0.46);
        assert_eq!(volumen_al_paso(-1.0), 0.0);
        assert_eq!(volumen_al_paso(2.0), 1.0);
    }

    #[test]
    fn la_fraccion_del_carril_queda_acotada() {
        assert_eq!(fraccion_desde_x(0.0, 10.0, 100.0), 0.0);
        assert_eq!(fraccion_desde_x(60.0, 10.0, 100.0), 0.5);
        assert_eq!(fraccion_desde_x(200.0, 10.0, 100.0), 1.0);
        assert_eq!(fraccion_desde_x(10.0, 0.0, 0.0), 0.0);
    }

    #[test]
    fn la_fraccion_vertical_invierte_el_sentido() {
        assert_eq!(fraccion_desde_y(10.0, 10.0, 100.0), 1.0);
        assert_eq!(fraccion_desde_y(60.0, 10.0, 100.0), 0.5);
        assert_eq!(fraccion_desde_y(200.0, 10.0, 100.0), 0.0);
        assert_eq!(fraccion_desde_y(60.0, 10.0, 0.0), 0.0);
    }
}
