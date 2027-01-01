//! Scroll de Retroly en GPUI: lista virtual, rueda suave, barra homologada y
//! sombras superior/inferior.
//!
//! La lista virtual y el offset los pone `gpui::uniform_list`; aquí se añade la
//! rueda animada, la barra de 2/6 px y los
//! degradados del color de fondo.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, CursorStyle, DispatchPhase, Div, Entity,
    Hitbox, HitboxBehavior, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, RenderOnce, ScrollDelta, ScrollEvent, ScrollHandle,
    SharedString, Styled, UniformListDecoration, UniformListScrollHandle, Window, canvas, div,
    ease_out_quint, fill, linear_color_stop, linear_gradient, point, size, uniform_list,
};
use crate::comps::tokens::{fu, px};
use crate::comps::foco::marcar_raton;
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, ALTO_DEGRADADO_SCROLL, MS_SCROLL_SUAVE, PASO_RUEDA, acento,
};
pub use crate::comps::tokens::TOLERANCIA_FIN_SCROLL;

/// Indica si hay un modal, menú o cuadro de orden abierto encima de las
/// listas de fondo (lo fija el render de la raíz).
static RUEDA_BLOQUEADA: AtomicBool = AtomicBool::new(false);

/// Fija si las listas de fondo deben ignorar la rueda.
pub fn fijar_bloqueo_rueda(bloqueada: bool) {
    RUEDA_BLOQUEADA.store(bloqueada, Ordering::Relaxed);
}

/// Si las listas de fondo deben ignorar la rueda.
pub fn rueda_bloqueada() -> bool {
    RUEDA_BLOQUEADA.load(Ordering::Relaxed)
}

/// Resolución de un paso de rueda contra la animación vigente.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PasoRueda {
    /// El tick no anima: objetivo repetido en el tope o paso sin recorrido.
    Ignorar,
    /// Anima desde el offset actual hasta el objetivo devuelto.
    Animar(f32),
    /// El offset cambió por fuera: cancela la vigente y anima al objetivo.
    Reiniciar(f32),
}

/// Tolerancia al comparar offsets de la rueda (centésimas de píxel).
pub const TOLERANCIA_RUEDA: f32 = 0.01;

/// Curva de suavizado compartida por la rueda (arranque rápido y frenada).
pub fn progreso_rueda(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// Distingue la rueda (líneas enteras) del trackpad (deltas fraccionarios).
pub fn es_paso_de_rueda(lineas_y: f32) -> bool {
    lineas_y.abs() >= 1.0 && lineas_y.fract().abs() <= 0.001
}

/// Resuelve un paso de rueda contra el estado de la animación vigente.
///
/// `actual` es el offset del handle (negativo), `objetivo` el destino
/// acumulado vigente, `ultimo` el último offset escrito por la animación,
/// `animando` si sigue activa y `maximo` el rango positivo (`max_offset`).
pub fn paso_de_rueda(
    actual: f32,
    objetivo: f32,
    ultimo: f32,
    animando: bool,
    maximo: f32,
    delta: f32,
) -> PasoRueda {
    let desfasada = animando && (actual - ultimo).abs() > TOLERANCIA_RUEDA;
    let viva = animando && !desfasada;
    let base = if viva { objetivo } else { actual };
    let hasta = (base + delta).clamp(-maximo.max(0.0), 0.0);

    if viva && (hasta - objetivo).abs() <= TOLERANCIA_RUEDA {
        return PasoRueda::Ignorar;
    }
    if (hasta - actual).abs() < TOLERANCIA_RUEDA {
        return PasoRueda::Ignorar;
    }
    if desfasada {
        PasoRueda::Reiniciar(hasta)
    } else {
        PasoRueda::Animar(hasta)
    }
}

/// Tiempo durante el que se ignoran los deltas de inercia del trackpad que
/// quedan en cola justo después de girar la rueda (Windows DirectManipulation
/// sigue emitiendo `Pixels` mientras la inercia se frena). Sin esto, la
/// inercia cancelaba la animación de la rueda y parecía que la rueda no
/// respondía hasta que el trackpad terminaba.
const MS_BLOQUEO_INERCIA: u64 = 250;

#[derive(Clone, Copy, Default)]
struct EstadoRueda {
    objetivo: f32,
    ultimo: f32,
    animando: bool,
    generacion: u64,
    bloqueo_inercia_hasta: Option<Instant>,
}

/// Convierte un delta de scroll en píxeles lógicos para el desplazamiento
/// inmediato (trackpad). La rueda discreta se trata aparte con animación.
pub(crate) fn delta_inmediato(delta: &ScrollDelta) -> f32 {
    match delta {
        ScrollDelta::Pixels(pixeles) => f32::from(pixeles.y),
        ScrollDelta::Lines(lineas) => lineas.y * fu(PASO_RUEDA),
    }
}

/// Aplica un delta al offset actual acotado al rango `[-maximo, 0]`.
pub(crate) fn offset_con_delta(actual: f32, maximo: f32, delta: f32) -> f32 {
    (actual + delta).clamp(-maximo.max(0.0), 0.0)
}

fn offset_rueda(handle: &ScrollHandle, horizontal: bool) -> f32 {
    if horizontal {
        f32::from(handle.offset().x)
    } else {
        f32::from(handle.offset().y)
    }
}

fn max_rueda(handle: &ScrollHandle, horizontal: bool) -> f32 {
    if horizontal {
        f32::from(handle.max_offset().x)
    } else {
        f32::from(handle.max_offset().y)
    }
}

fn poner_offset_rueda(handle: &ScrollHandle, horizontal: bool, valor: f32) {
    let actual = handle.offset();
    if horizontal {
        handle.set_offset(point(gpui::px(valor), actual.y));
    } else {
        handle.set_offset(point(actual.x, gpui::px(valor)));
    }
}

fn linea_rueda(lineas: Point<f32>, horizontal: bool) -> f32 {
    if horizontal && lineas.x.abs() > 0.0 {
        lineas.x
    } else {
        lineas.y
    }
}

fn pixeles_rueda(pixeles: Point<Pixels>, horizontal: bool) -> f32 {
    if horizontal && f32::from(pixeles.x).abs() > 0.0 {
        f32::from(pixeles.x)
    } else {
        f32::from(pixeles.y)
    }
}

/// Lienzo invisible que suaviza la rueda del ratón sobre un `ScrollHandle`.
#[derive(IntoElement)]
pub struct RuedaSuave {
    id: SharedString,
    handle: ScrollHandle,
    horizontal: bool,
    respetar_bloqueo: bool,
}

impl RuedaSuave {
    pub fn nueva(id: impl Into<SharedString>, handle: ScrollHandle) -> Self {
        Self {
            id: id.into(),
            handle,
            horizontal: false,
            respetar_bloqueo: false,
        }
    }

    /// Desplaza el eje horizontal con la rueda vertical o el trackpad.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// Ignora la rueda mientras haya un modal/menú/orden encima.
    pub fn respetar_bloqueo(mut self) -> Self {
        self.respetar_bloqueo = true;
        self
    }
}

fn programar_frame(
    handle: ScrollHandle,
    estado: Entity<EstadoRueda>,
    horizontal: bool,
    actual: f32,
    hasta: f32,
    generacion: u64,
    inicio: Instant,
    window: &mut Window,
) {
    window.on_next_frame(move |window, cx| {
        let snapshot = *estado.read(cx);
        if snapshot.generacion != generacion || !snapshot.animando {
            return;
        }
        let actual_ahora = offset_rueda(&handle, horizontal);
        if (actual_ahora - snapshot.ultimo).abs() > TOLERANCIA_RUEDA {
            estado.update(cx, |estado, _| {
                estado.animando = false;
                estado.generacion = estado.generacion.wrapping_add(1);
            });
            return;
        }

        let maximo = max_rueda(&handle, horizontal).max(0.0);
        let destino = hasta.clamp(-maximo, 0.0);
        if cx.reduce_motion() {
            poner_offset_rueda(&handle, horizontal, destino);
            estado.update(cx, |estado, _| {
                estado.ultimo = destino;
                estado.animando = false;
            });
            window.refresh();
            return;
        }
        let duracion = MS_SCROLL_SUAVE as f32 / 1000.0;
        let t = (inicio.elapsed().as_secs_f32() / duracion).clamp(0.0, 1.0);
        let y = actual + (destino - actual) * progreso_rueda(t);
        poner_offset_rueda(&handle, horizontal, y);
        estado.update(cx, |estado, _| {
            estado.ultimo = y;
            if t >= 1.0 {
                estado.animando = false;
            }
        });
        window.refresh();

        if t < 1.0 {
            programar_frame(
                handle.clone(),
                estado.clone(),
                horizontal,
                actual,
                hasta,
                generacion,
                inicio,
                window,
            );
        }
    });
}

impl RenderOnce for RuedaSuave {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let estado = window.use_keyed_state(
            SharedString::from(format!("rueda:{}", self.id)),
            cx,
            |_, _| EstadoRueda::default(),
        );
        let handle = self.handle;
        let horizontal = self.horizontal;
        let respetar_bloqueo = self.respetar_bloqueo;
        let estado_pintura = estado.clone();

        div().absolute().top_0().left_0().size_full().child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _cx| {
                    let hitbox_id = hitbox.id;
                    let handle_evento = handle.clone();
                    let estado_evento = estado_pintura.clone();
                    window.on_mouse_event(
                        move |evento: &ScrollEvent, fase, window, cx| {
                            if fase != DispatchPhase::Capture {
                                return;
                            }
                            if rueda_excluida(evento.position)
                                || !hitbox_id.should_handle_scroll(window)
                                || !handle_evento.bounds().contains(&evento.position)
                            {
                                return;
                            }
                            if respetar_bloqueo && rueda_bloqueada() {
                                return;
                            }
                            if horizontal && max_rueda(&handle_evento, true) <= 0.0 {
                                return;
                            }
                            marcar_raton();
                            let ahora = Instant::now();

                            // Rueda discreta: un tick anima el offset con su
                            // curva; cada tick nuevo parte del offset actual,
                            // así interrumpe de inmediato una animación previa.
                            if let ScrollDelta::Lines(lineas) = &evento.delta
                                && es_paso_de_rueda(linea_rueda(*lineas, horizontal))
                            {
                                cx.stop_propagation();
                                estado_evento.update(cx, |estado, _| {
                                    estado.bloqueo_inercia_hasta = Some(
                                        ahora + Duration::from_millis(MS_BLOQUEO_INERCIA),
                                    );
                                });
                                let maximo = max_rueda(&handle_evento, horizontal).max(0.0);
                                let actual = offset_rueda(&handle_evento, horizontal);
                                let delta = linea_rueda(*lineas, horizontal) * fu(PASO_RUEDA);
                                if delta < 0.0 && maximo + actual <= TOLERANCIA_FIN_SCROLL {
                                    return;
                                }
                                let snapshot = *estado_evento.read(cx);
                                let hasta = match paso_de_rueda(
                                    actual,
                                    snapshot.objetivo,
                                    snapshot.ultimo,
                                    snapshot.animando,
                                    maximo,
                                    delta,
                                ) {
                                    PasoRueda::Ignorar => return,
                                    PasoRueda::Reiniciar(hasta) | PasoRueda::Animar(hasta) => {
                                        hasta
                                    }
                                };
                                let generacion = snapshot.generacion.wrapping_add(1);
                                estado_evento.update(cx, |estado, _| {
                                    estado.objetivo = hasta;
                                    estado.animando = true;
                                    estado.ultimo = actual;
                                    estado.generacion = generacion;
                                    estado.bloqueo_inercia_hasta = Some(
                                        ahora + Duration::from_millis(MS_BLOQUEO_INERCIA),
                                    );
                                });
                                programar_frame(
                                    handle_evento.clone(),
                                    estado_evento.clone(),
                                    horizontal,
                                    actual,
                                    hasta,
                                    generacion,
                                    ahora,
                                    window,
                                );
                                return;
                            }

                            // Trackpad: se aplica 1:1 en píxeles al offset,
                            // sin esperar animación ni soltar los dedos. Durante
                            // el breve bloqueo tras girar la rueda se descartan
                            // los deltas de inercia pendientes del sistema; un
                            // gesto nuevo del trackpad los desbloquea.
                            cx.stop_propagation();
                            let snapshot = *estado_evento.read(cx);
                            let bloqueado = snapshot
                                .bloqueo_inercia_hasta
                                .is_some_and(|hasta| ahora < hasta);
                            let gesto_nuevo =
                                matches!(evento.touch_phase, gpui::TouchPhase::Started);
                            if bloqueado && !gesto_nuevo {
                                return;
                            }
                            let maximo = max_rueda(&handle_evento, horizontal).max(0.0);
                            let actual = offset_rueda(&handle_evento, horizontal);
                            let delta = if horizontal {
                                match &evento.delta {
                                    ScrollDelta::Pixels(pixeles) => {
                                        pixeles_rueda(*pixeles, true)
                                    }
                                    ScrollDelta::Lines(lineas) => {
                                        linea_rueda(*lineas, true) * fu(PASO_RUEDA)
                                    }
                                }
                            } else {
                                delta_inmediato(&evento.delta)
                            };
                            let nuevo = offset_con_delta(actual, maximo, delta);
                            let generacion = snapshot.generacion.wrapping_add(1);
                            estado_evento.update(cx, |estado, _| {
                                estado.animando = false;
                                estado.generacion = generacion;
                                estado.ultimo = nuevo;
                                estado.objetivo = nuevo;
                                estado.bloqueo_inercia_hasta = None;
                            });
                            if (nuevo - actual).abs() > 0.001 {
                                poner_offset_rueda(&handle_evento, horizontal, nuevo);
                                window.refresh();
                            }
                        },
                    );
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }
}

thread_local! {
    /// Rectángulo de un popup que captura la rueda por encima de las listas
    /// (la bandeja vertical del volumen): las ruedas suaves de detrás no deben
    /// consumir el evento que maneja su carril.
    static RUEDA_EXCLUIDA: RefCell<Option<Bounds<Pixels>>> = RefCell::new(None);
}

/// Registra (o limpia) el rectángulo que tiene prioridad sobre la rueda suave
/// de las listas.
pub fn fijar_rueda_excluida(bounds: Option<Bounds<Pixels>>) {
    RUEDA_EXCLUIDA.with(|celda| *celda.borrow_mut() = bounds);
}

fn rueda_excluida(posicion: Point<Pixels>) -> bool {
    RUEDA_EXCLUIDA.with(|celda| {
        celda
            .borrow()
            .is_some_and(|bounds| bounds.contains(&posicion))
    })
}

/// Bloquea la rueda del ratón sobre su rectángulo (menús y popups flotantes).
///
/// Se pinta después de las listas y registra su captura en último lugar, así
/// corre antes que la rueda suave de las listas de detrás y la detiene.
pub fn bloqueo_rueda(_id: &'static str) -> AnyElement {
    canvas(
        |bounds, _window, _cx| bounds,
        move |_bounds, bounds, window, _cx| {
            window.on_mouse_event(move |evento: &ScrollEvent, fase, _window, cx| {
                if fase == DispatchPhase::Capture && bounds.contains(&evento.position)
                {
                    marcar_raton();
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Lienzo mínimo que entrega el offset del scroll en el prepaint mediante
/// `window.defer`, para que el dueño repinte solo cuando el cuerpo se mueve.
pub fn muestreo_scroll(
    handle: ScrollHandle,
    al_muestrear: impl FnOnce(Point<Pixels>, &mut Window, &mut App) + 'static,
) -> AnyElement {
    canvas(
        move |_bounds, window, app| {
            let offset = handle.offset();
            window.defer(app, move |window, app| al_muestrear(offset, window, app));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .w(px(1.0))
    .h(px(1.0))
    .into_any_element()
}

// ---------------------------------------------------------------------------
// Barra de scroll homologada.
// ---------------------------------------------------------------------------

/// Ancho del rodillo en reposo: solo una línea pintada.
const ANCHO_REPOSO: f32 = 2.0;
/// Ancho del rodillo con el cursor encima.
const ANCHO_ACTIVO: f32 = 6.0;
/// Margen entre el rodillo y el borde del contenedor.
const MARGEN_BORDE: f32 = 3.0;
/// Franja sensible al mouse donde la barra se ensancha o aparece.
pub const ANCHO_FRANJA: f32 = 16.0;
/// Largo mínimo del rodillo.
const LARGO_MINIMO: f32 = 48.0;
/// Duración de la transición de grosor.
pub const MS_GROSOR: u64 = 140;
/// Duración del fundido de aparición/desaparición.
pub const MS_FUNDIDO: u64 = 180;
/// Opacidad del rodillo en reposo.
const ALFA_REPOSO: f32 = 0.6;
/// Opacidad del rodillo con el cursor en la franja de la barra o arrastrando.
const ALFA_ACTIVO: f32 = 1.0;

/// Modo de visibilidad de la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisibilidadBarra {
    /// Visible mientras el mouse está sobre el contenedor desplazable.
    AlPasar,
    /// Totalmente oculta hasta que el cursor entra en su franja.
    AlAcercarse,
}

#[derive(Debug, Clone, Copy)]
struct EstadoBarraInner {
    /// El cursor está sobre el contenedor desplazable.
    hover_contenido: bool,
    /// El cursor está sobre la franja de la barra.
    hover_franja: bool,
    /// El cursor está sobre el rodillo.
    hover_rodillo: bool,
    /// Se está arrastrando el rodillo.
    arrastrando: bool,
    /// Posición y offset lógicos al empezar el arrastre.
    inicio_arrastre: Point<Pixels>,
    offset_inicio: f32,
    /// Generación y valores de la animación de grosor.
    generacion_grosor: u64,
    grosor: f32,
    grosor_desde: f32,
    grosor_hacia: f32,
    /// Generación y valores de la animación de opacidad.
    generacion_alfa: u64,
    alfa: f32,
    alfa_desde: f32,
    alfa_hacia: f32,
}

/// Estado persistente de una barra de scroll.
#[derive(Debug, Clone)]
struct EstadoBarraScroll(Rc<Cell<EstadoBarraInner>>);

impl EstadoBarraScroll {
    /// Barra oculta hasta que el cursor se acerca o entra en el contenedor.
    fn oculta() -> Self {
        Self::nueva(0.0)
    }

    fn nueva(alfa_inicial: f32) -> Self {
        Self(Rc::new(Cell::new(EstadoBarraInner {
            hover_contenido: false,
            hover_franja: false,
            hover_rodillo: false,
            arrastrando: false,
            inicio_arrastre: Point::default(),
            offset_inicio: 0.0,
            generacion_grosor: 0,
            grosor: ANCHO_REPOSO,
            grosor_desde: ANCHO_REPOSO,
            grosor_hacia: ANCHO_REPOSO,
            generacion_alfa: 0,
            alfa: alfa_inicial,
            alfa_desde: alfa_inicial,
            alfa_hacia: alfa_inicial,
        })))
    }

    fn get(&self) -> EstadoBarraInner {
        self.0.get()
    }

    fn set(&self, inner: EstadoBarraInner) {
        self.0.set(inner);
    }
}

/// Métricas del scroll necesarias para situar y arrastrar el rodillo.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Metricas {
    maximo: f32,
    largo_pista: f32,
    largo_rodillo: f32,
    avance: f32,
    offset_logico: f32,
}

impl Metricas {
    fn calcular(bounds: Bounds<Pixels>, handle: &ScrollHandle) -> Self {
        let offset = handle.offset();
        let maximo = handle.max_offset();
        let vista = handle.bounds().size;

        let offset_axis = f32::from(offset.y);
        let maximo_axis = f32::from(maximo.y);
        let vista_axis = f32::from(vista.height);
        let largo_total = f32::from(bounds.size.height);
        let largo_pista = (largo_total - 2.0 * fu(MARGEN_BORDE)).max(0.0);
        let contenido = vista_axis + maximo_axis;

        let largo_rodillo = if contenido > 0.0 {
            (largo_pista * vista_axis / contenido)
                .clamp(fu(LARGO_MINIMO).min(largo_pista), largo_pista)
        } else {
            largo_pista
        };

        let offset_logico = (-offset_axis).max(0.0);
        let avance = if maximo_axis > 0.0 {
            (offset_logico / maximo_axis).clamp(0.0, 1.0)
        } else {
            0.0
        };

        Self {
            maximo: maximo_axis.max(0.0),
            largo_pista,
            largo_rodillo,
            avance,
            offset_logico,
        }
    }

    fn hay_desbordamiento(&self) -> bool {
        self.maximo > 0.5 && self.largo_pista > 0.0
    }

    fn disponible(&self) -> f32 {
        (self.largo_pista - self.largo_rodillo).max(1.0)
    }
}

/// Rectángulo del rodillo para un grosor dado.
fn recto_rodillo(bounds: Bounds<Pixels>, metricas: &Metricas, grosor: f32) -> Bounds<Pixels> {
    let grosor_px = fu(grosor);
    let margen = fu(MARGEN_BORDE);
    let avance = (metricas.largo_pista - metricas.largo_rodillo) * metricas.avance;
    let x = f32::from(bounds.right()) - margen - grosor_px;
    let y = f32::from(bounds.top()) + margen + avance;
    Bounds::new(
        point(gpui::px(x), gpui::px(y)),
        size(gpui::px(grosor_px), gpui::px(metricas.largo_rodillo)),
    )
}

/// Franja sensible de la barra dentro del área desplazable.
fn bounds_franja(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    let ancho = fu(ANCHO_FRANJA);
    Bounds::new(
        point(gpui::px(f32::from(bounds.right()) - ancho), bounds.top()),
        size(gpui::px(ancho), bounds.size.height),
    )
}

/// Hitboxes del lienzo: el área completa detecta el hover sobre el contenedor y
/// la franja separa la interacción de la barra y fija el cursor de flecha.
struct HitboxesBarra {
    contenido: Hitbox,
    franja: Hitbox,
}

/// Offset lógico al pulsar el carril para centrar el rodillo en el puntero.
fn offset_para_posicion(
    posicion: Point<Pixels>,
    bounds: Bounds<Pixels>,
    metricas: &Metricas,
) -> f32 {
    let inicio = f32::from(bounds.top()) + fu(MARGEN_BORDE);
    let puntero = f32::from(posicion.y) - inicio;
    let ancla = puntero - metricas.largo_rodillo / 2.0;
    let fraccion = (ancla / metricas.disponible()).clamp(0.0, 1.0);
    metricas.maximo * fraccion
}

/// Offset lógico durante el arrastre, a partir del desplazamiento del mouse.
fn offset_para_arrastre(
    posicion: Point<Pixels>,
    inicio: Point<Pixels>,
    offset_inicio: f32,
    metricas: &Metricas,
) -> f32 {
    let delta = f32::from(posicion.y) - f32::from(inicio.y);
    let objetivo = offset_inicio + metricas.maximo * (delta / metricas.disponible());
    objetivo.clamp(0.0, metricas.maximo)
}

fn aplicar_offset(handle: &ScrollHandle, offset_logico: f32) {
    let mut offset = handle.offset();
    offset.y = gpui::px(-offset_logico);
    handle.set_offset(offset);
}

fn visible_ahora(inner: &EstadoBarraInner, modo: VisibilidadBarra) -> bool {
    match modo {
        VisibilidadBarra::AlPasar => inner.hover_contenido || inner.arrastrando,
        VisibilidadBarra::AlAcercarse => inner.hover_franja || inner.arrastrando,
    }
}

/// Grosor objetivo (reposo/activo) de la barra según su estado.
fn grosor_objetivo(activo: bool) -> f32 {
    if activo { ANCHO_ACTIVO } else { ANCHO_REPOSO }
}

/// Barra de scroll vertical homologada: 2 px en reposo que se ensancha a 6 px
/// al pasar el cursor por su franja, con fundido de entrada/salida y arrastre
/// del rodillo. El clic en el carril salta centrando el rodillo en el puntero.
#[derive(IntoElement)]
pub struct BarraScroll {
    id: SharedString,
    handle: ScrollHandle,
    modo: VisibilidadBarra,
    acento: Option<Hsla>,
    respetar_bloqueo: bool,
    inset_superior: f32,
    inset_inferior: f32,
}

impl BarraScroll {
    pub fn vertical_con_acento(
        id: impl Into<SharedString>,
        handle: ScrollHandle,
        acento: Hsla,
    ) -> Self {
        Self {
            id: id.into(),
            handle,
            modo: VisibilidadBarra::AlPasar,
            acento: Some(acento),
            respetar_bloqueo: false,
            inset_superior: 0.0,
            inset_inferior: 0.0,
        }
    }

    pub fn modo(mut self, modo: VisibilidadBarra) -> Self {
        self.modo = modo;
        self
    }

    /// Ignora la rueda/arrastre mientras haya un modal/menú/orden encima.
    pub fn respetar_bloqueo(mut self) -> Self {
        self.respetar_bloqueo = true;
        self
    }

    /// Reserva el alto de la topbar: el carril y el rodillo empiezan debajo de
    /// ella y no se pintan por detrás ni chocan con su borde.
    pub fn con_inset_superior(mut self, inset: f32) -> Self {
        self.inset_superior = inset;
        self
    }

    /// Reserva el alto de la barra flotante del reproductor: el carril y el
    /// rodillo terminan justo encima de ella y no se pintan por detrás.
    pub fn con_inset_inferior(mut self, inset: f32) -> Self {
        self.inset_inferior = inset;
        self
    }
}

impl RenderOnce for BarraScroll {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let estado_entity = window.use_keyed_state(
            SharedString::from(format!("barra-estado:{}", self.id)),
            cx,
            |_, _| EstadoBarraScroll::oculta(),
        );
        let estado = estado_entity.read(cx).clone();
        let acento_barra = self.acento.unwrap_or_else(acento);
        let modo = self.modo;

        let inner = estado.get();
        let visible = visible_ahora(&inner, modo);
        let activo = inner.hover_franja || inner.hover_rodillo || inner.arrastrando;
        let alfa_objetivo = if visible { 1.0 } else { 0.0 };

        // Al desvanecerse se fuerza el grosor delgado para que la barra se vaya
        // como una línea y no se engorde en el último frame de hover. Lo mismo
        // al aparecer desde oculta si el cursor no está sobre la franja.
        let apareciendo_fina = visible && inner.alfa_hacia < 0.001 && !activo;
        let forzar_reposo = !visible || apareciendo_fina;

        let mut siguiente = inner;
        let mut cambio = false;

        if forzar_reposo {
            if (siguiente.grosor - ANCHO_REPOSO).abs() > 0.01
                || (siguiente.grosor_hacia - ANCHO_REPOSO).abs() > 0.01
            {
                siguiente.generacion_grosor = siguiente.generacion_grosor.wrapping_add(1);
                siguiente.grosor = ANCHO_REPOSO;
                siguiente.grosor_desde = ANCHO_REPOSO;
                siguiente.grosor_hacia = ANCHO_REPOSO;
                cambio = true;
            }
        } else {
            let objetivo = grosor_objetivo(activo);
            if (siguiente.grosor_hacia - objetivo).abs() > 0.01 {
                siguiente.generacion_grosor = siguiente.generacion_grosor.wrapping_add(1);
                siguiente.grosor_desde = siguiente.grosor;
                siguiente.grosor_hacia = objetivo;
                cambio = true;
            }
        }

        if (siguiente.alfa_hacia - alfa_objetivo).abs() > 0.001 {
            siguiente.generacion_alfa = siguiente.generacion_alfa.wrapping_add(1);
            siguiente.alfa_desde = siguiente.alfa;
            siguiente.alfa_hacia = alfa_objetivo;
            cambio = true;
        }

        let generacion_grosor = siguiente.generacion_grosor;
        let generacion_alfa = siguiente.generacion_alfa;
        if cambio {
            estado.set(siguiente);
        }

        let estado_pintura = estado.clone();
        let handle_pintura = self.handle.clone();
        let respetar_bloqueo = self.respetar_bloqueo;
        let lienzo = canvas(
            move |bounds, window, _cx| HitboxesBarra {
                contenido: window.insert_hitbox(bounds, HitboxBehavior::Normal),
                franja: window.insert_hitbox(
                    bounds_franja(bounds),
                    HitboxBehavior::Normal,
                ),
            },
            move |bounds, hitboxes, window, cx| {
                pintar_barra(
                    bounds,
                    &hitboxes,
                    &estado_pintura,
                    &handle_pintura,
                    acento_barra,
                    respetar_bloqueo,
                    window,
                    cx,
                );
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let estado_grosor = estado.clone();
        let lienzo = lienzo.with_animation(
            SharedString::from(format!(
                "barra:{}:grosor:{}",
                self.id, generacion_grosor
            )),
            Animation::new(Duration::from_millis(MS_GROSOR)).with_easing(ease_out_quint()),
            move |el, progreso| {
                let mut inner = estado_grosor.get();
                inner.grosor =
                    inner.grosor_desde + (inner.grosor_hacia - inner.grosor_desde) * progreso;
                estado_grosor.set(inner);
                el
            },
        );

        // La opacidad va en un contenedor con estilos: `AnimationElement` no la
        // admite directamente al envolver otra animación.
        let estado_alfa = estado.clone();
        let capa = div()
            .absolute()
            .top(px(self.inset_superior))
            .left_0()
            .right_0()
            .bottom(px(self.inset_inferior))
            .child(lienzo);
        let capa = capa.with_animation(
            SharedString::from(format!("barra:{}:alfa:{}", self.id, generacion_alfa)),
            Animation::new(Duration::from_millis(MS_FUNDIDO)).with_easing(ease_out_quint()),
            move |el, progreso| {
                let mut inner = estado_alfa.get();
                inner.alfa = inner.alfa_desde + (inner.alfa_hacia - inner.alfa_desde) * progreso;
                estado_alfa.set(inner);
                el.opacity(inner.alfa)
            },
        );
        capa
    }
}

fn pintar_barra(
    bounds: Bounds<Pixels>,
    hitboxes: &HitboxesBarra,
    estado: &EstadoBarraScroll,
    handle: &ScrollHandle,
    acento: Hsla,
    respetar_bloqueo: bool,
    window: &mut Window,
    _cx: &mut App,
) {
    let vista = window.current_view();
    let metricas = Metricas::calcular(bounds, handle);

    if !metricas.hay_desbordamiento() {
        return;
    }

    if respetar_bloqueo && rueda_bloqueada() {
        return;
    }

    // La flecha del sistema sustituye al cursor de mano en la
    // barra automática de `overflow_scroll`.
    window.set_cursor_style(CursorStyle::Arrow, &hitboxes.franja);

    let inner = estado.get();
    let sobre_franja = inner.hover_franja || inner.arrastrando;

    if inner.alfa > 0.001 {
        let opacidad = if sobre_franja { ALFA_ACTIVO } else { ALFA_REPOSO };
        let color = acento.opacity(opacidad);
        let recto = recto_rodillo(bounds, &metricas, inner.grosor);
        window.paint_quad(fill(recto, color).corner_radii(px(inner.grosor / 2.0)));
    }

    // Movimiento del mouse: hover del contenedor, de la franja y arrastre.
    let estado_movimiento = estado.clone();
    let handle_movimiento = handle.clone();
    let hitbox_contenido = hitboxes.contenido.clone();
    let hitbox_franja = hitboxes.franja.clone();
    window.on_mouse_event(
        move |evento: &MouseMoveEvent, fase, window, cx| {
            if fase != DispatchPhase::Bubble {
                return;
            }

            let sobre_contenido = hitbox_contenido.is_hovered(window);
            let sobre_franja = hitbox_franja.is_hovered(window);
            let metricas = Metricas::calcular(bounds, &handle_movimiento);
            let zona_rodillo = recto_rodillo(bounds, &metricas, ANCHO_ACTIVO);
            let sobre_rodillo = sobre_franja && zona_rodillo.contains(&evento.position);

            let mut inner = estado_movimiento.get();
            let mut cambio = false;

            if inner.hover_contenido != sobre_contenido {
                inner.hover_contenido = sobre_contenido;
                cambio = true;
            }

            if inner.hover_franja != sobre_franja {
                inner.hover_franja = sobre_franja;
                cambio = true;
            }

            if inner.hover_rodillo != sobre_rodillo {
                inner.hover_rodillo = sobre_rodillo;
                cambio = true;
            }

            if cambio {
                estado_movimiento.set(inner);
                cx.notify(vista);
            }

            if inner.arrastrando && evento.dragging() {
                let metricas = Metricas::calcular(bounds, &handle_movimiento);
                let objetivo = offset_para_arrastre(
                    evento.position,
                    inner.inicio_arrastre,
                    inner.offset_inicio,
                    &metricas,
                );
                aplicar_offset(&handle_movimiento, objetivo);
                cx.notify(vista);
            }
        },
    );

    // Pulsar la franja: salta al punto y empieza el arrastre.
    let estado_pulsar = estado.clone();
    let handle_pulsar = handle.clone();
    let hitbox_pulsar = hitboxes.franja.clone();
    window.on_mouse_event(
        move |evento: &MouseDownEvent, fase, window, cx| {
            if fase != DispatchPhase::Bubble
                || evento.button != MouseButton::Left
                || !hitbox_pulsar.is_hovered(window)
            {
                return;
            }

            let metricas = Metricas::calcular(bounds, &handle_pulsar);
            let zona_rodillo = recto_rodillo(bounds, &metricas, ANCHO_ACTIVO);
            let objetivo = if zona_rodillo.contains(&evento.position) {
                metricas.offset_logico
            } else {
                offset_para_posicion(evento.position, bounds, &metricas)
            };

            aplicar_offset(&handle_pulsar, objetivo);

            let mut inner = estado_pulsar.get();
            inner.arrastrando = true;
            inner.hover_franja = true;
            inner.inicio_arrastre = evento.position;
            inner.offset_inicio = objetivo;
            estado_pulsar.set(inner);

            cx.stop_propagation();
            cx.notify(vista);
        },
    );

    // Soltar el mouse termina el arrastre.
    let estado_soltar = estado.clone();
    window.on_mouse_event(move |evento: &MouseUpEvent, fase, _window, cx| {
        if fase != DispatchPhase::Bubble || evento.button != MouseButton::Left {
            return;
        }

        let mut inner = estado_soltar.get();
        if inner.arrastrando {
            inner.arrastrando = false;
            estado_soltar.set(inner);
            cx.notify(vista);
        }
    });
}

/// Sombra inferior del scroll: del transparente al color de fondo cuando queda
/// contenido por debajo del área visible.
fn sombra_inferior_dinamica(handle: ScrollHandle, fondo: gpui::Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let offset = handle.offset();
            let maximo = handle.max_offset().y;
            let restante = f32::from(maximo + offset.y);
            if restante <= 0.5 {
                return;
            }
            let alfa = alfa_sombra(restante);
            let alto_sombra = fu(ALTO_DEGRADADO_SCROLL);
            let ancho = f32::from(bounds.size.width);
            if ancho <= 0.0 {
                return;
            }
            let region = Bounds::new(
                point(
                    bounds.origin.x,
                    gpui::px(f32::from(bounds.origin.y + bounds.size.height) - alto_sombra),
                ),
                size(gpui::px(ancho), gpui::px(alto_sombra)),
            );
            window.paint_quad(fill(
                region,
                linear_gradient(
                    180.0,
                    linear_color_stop(fondo.opacity(0.0), 0.0),
                    linear_color_stop(fondo.opacity(alfa), 1.0),
                ),
            ));
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

thread_local! {
    /// Oculta las sombras superiores mientras se repinta una página en
    /// transición: la escala desalinearía el degradado de la barra de título.
    static SOMBRA_SUPERIOR_OCULTA: Cell<bool> = const { Cell::new(false) };
}

/// Ejecuta `f` con las sombras superiores de scroll ocultas (transición de
/// página en curso); se recalculan al terminar.
pub fn con_sombra_superior_oculta<R>(f: impl FnOnce() -> R) -> R {
    SOMBRA_SUPERIOR_OCULTA.with(|celda| {
        let anterior = celda.replace(true);
        let resultado = f();
        celda.set(anterior);
        resultado
    })
}

fn sombra_superior_oculta() -> bool {
    SOMBRA_SUPERIOR_OCULTA.with(Cell::get)
}

fn sombra_superior_ausente() -> AnyElement {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size(px(0.0))
        .into_any_element()
}

/// Sombra superior del scroll: del color de fondo al transparente.
pub fn sombra_superior(id: &'static str, fondo: gpui::Hsla, visible: bool) -> AnyElement {
    if sombra_superior_oculta() {
        return sombra_superior_ausente();
    }
    let capa = div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(px(ALTO_DEGRADADO_SCROLL))
        .bg(linear_gradient(
            180.0,
            linear_color_stop(fondo, 0.0),
            linear_color_stop(fondo.opacity(0.0), 1.0),
        ));
    animar_sombra(capa, format!("{id}:sup:{visible}"), visible)
}

/// Opacidad de una sombra de scroll según el tramo restante/desplazado.
fn alfa_sombra(tramo: f32) -> f32 {
    (tramo / fu(ALTO_DEGRADADO_SCROLL)).clamp(0.0, 1.0)
}

/// Sombras superior e inferior de un scroll propio que leen el offset y el
/// máximo en cada pintura: se funden de forma continua al desplazarse (no
/// binarias). No consume eventos ni pide un
/// repintado extra: `ScrollHandle` ya refresca la ventana al cambiar.
/// `inset` deja sin pintar los escalones de los paneles con silueta pixelada.
pub fn sombras_scroll_dinamicas_inset(
    handle: ScrollHandle,
    fondo: Hsla,
    inset: f32,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let offset = handle.offset();
            let maximo = handle.max_offset().y;
            let inset = fu(inset);
            let alto_sombra = fu(ALTO_DEGRADADO_SCROLL);
            let ancho = (f32::from(bounds.size.width) - 2.0 * inset).max(0.0);
            let izquierda = f32::from(bounds.origin.x) + inset;
            let abajo = f32::from(bounds.origin.y + bounds.size.height);
            let arriba = f32::from(bounds.origin.y);
            let restante = f32::from(maximo + offset.y);
            if restante > 0.5 {
                let alfa = alfa_sombra(restante);
                let region = Bounds::new(
                    point(
                        gpui::px(izquierda),
                        gpui::px(abajo - alto_sombra),
                    ),
                    size(gpui::px(ancho), gpui::px(alto_sombra)),
                );
                window.paint_quad(fill(
                    region,
                    linear_gradient(
                        180.0,
                        linear_color_stop(fondo.opacity(0.0), 0.0),
                        linear_color_stop(fondo.opacity(alfa), 1.0),
                    ),
                ));
            }
            let desplazado = f32::from(-offset.y);
            if desplazado > 0.5 {
                let alfa = alfa_sombra(desplazado);
                let region = Bounds::new(
                    point(gpui::px(izquierda), gpui::px(arriba)),
                    size(gpui::px(ancho), gpui::px(alto_sombra)),
                );
                window.paint_quad(fill(
                    region,
                    linear_gradient(
                        180.0,
                        linear_color_stop(fondo.opacity(alfa), 0.0),
                        linear_color_stop(fondo.opacity(0.0), 1.0),
                    ),
                ));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Sombras laterales del scroll horizontal: funde al color de fondo el
/// contenido escondido a izquierda y derecha, como las verticales.
pub fn sombras_scroll_horizontales(handle: ScrollHandle, fondo: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let offset = handle.offset();
            let maximo = handle.max_offset().x;
            let ancho_sombra = fu(ALTO_DEGRADADO_SCROLL);
            let alto = f32::from(bounds.size.height);
            let izquierda = f32::from(bounds.origin.x);
            let derecha = izquierda + f32::from(bounds.size.width);
            let arriba = f32::from(bounds.origin.y);
            if alto <= 0.0 || ancho_sombra <= 0.0 {
                return;
            }
            let desplazado = f32::from(-offset.x);
            if desplazado > 0.5 {
                let alfa = alfa_sombra(desplazado);
                let region = Bounds::new(
                    point(gpui::px(izquierda), gpui::px(arriba)),
                    size(gpui::px(ancho_sombra), gpui::px(alto)),
                );
                window.paint_quad(fill(
                    region,
                    linear_gradient(
                        90.0,
                        linear_color_stop(fondo.opacity(alfa), 0.0),
                        linear_color_stop(fondo.opacity(0.0), 1.0),
                    ),
                ));
            }
            let restante = f32::from(maximo + offset.x);
            if restante > 0.5 {
                let alfa = alfa_sombra(restante);
                let region = Bounds::new(
                    point(
                        gpui::px(derecha - ancho_sombra),
                        gpui::px(arriba),
                    ),
                    size(gpui::px(ancho_sombra), gpui::px(alto)),
                );
                window.paint_quad(fill(
                    region,
                    linear_gradient(
                        90.0,
                        linear_color_stop(fondo.opacity(0.0), 0.0),
                        linear_color_stop(fondo.opacity(alfa), 1.0),
                    ),
                ));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Color de arranque de la sombra superior bajo la barra de título: el mismo
/// tinte con el que termina la barra, para que el degradado continúe sin corte.
fn color_sombra_bajo_barra(fondo: Hsla) -> Hsla {
    fondo.opacity(f32::from(crate::tema::ALFA_BARRA_TITULO) / 255.0)
}

/// Capa del degradado que continúa la barra de título hacia el contenido.
fn capa_sombra_bajo_barra(fondo: gpui::Hsla) -> Div {
    let color_barra = color_sombra_bajo_barra(fondo);
    div()
        .absolute()
        .top(px(ALTO_BARRA_TITULO))
        .left_0()
        .w_full()
        .h(px(ALTO_DEGRADADO_SCROLL))
        .bg(linear_gradient(
            180.0,
            linear_color_stop(color_barra, 0.0),
            linear_color_stop(color_barra.opacity(0.0), 1.0),
        ))
}

/// Sombra superior para listas cuyo contenido pasa por debajo de la barra de
/// título: el degradado empieza justo en el borde inferior de la barra con su
/// mismo color y se funde a transparente.
pub fn sombra_superior_bajo_barra(
    id: &'static str,
    fondo: gpui::Hsla,
    visible: bool,
) -> AnyElement {
    if sombra_superior_oculta() {
        return sombra_superior_ausente();
    }
    animar_sombra(capa_sombra_bajo_barra(fondo), format!("{id}:sup:{visible}"), visible)
}

/// Degradado superior de la vista principal, fuera de la página escalada: se
/// mantiene fijo bajo la barra de título y solo funde al cambiar su visibilidad
/// (al terminar una transición o al hacer scroll).
pub fn sombra_superior_principal(fondo: gpui::Hsla, visible: bool) -> AnyElement {
    animar_sombra(
        capa_sombra_bajo_barra(fondo),
        format!("sombra_principal:sup:{visible}"),
        visible,
    )
}

fn animar_sombra(capa: Div, id: String, visible: bool) -> AnyElement {
    let inicial = if visible { 0.0 } else { 1.0 };
    let final_opacidad = if visible { 1.0 } else { 0.0 };
    capa.with_animation(
        SharedString::from(id),
        Animation::new(Duration::from_millis(crate::comps::tokens::MS_DEGRADADO))
            .with_easing(ease_out_quint()),
        move |el, progreso| el.opacity(inicial + (final_opacidad - inicial) * progreso),
    )
    .into_any_element()
}

/// Lista virtualizada envuelta con sombras, rueda suave y barra de scroll.
///
/// La sombra superior va delante del contenido y detrás del rodillo.
/// `reserva_inferior` añade un relleno inferior desplazable y recorta el final
/// de la barra para que la última fila quede encima de la barra flotante.
/// Fábrica del encabezado que viaja dentro del contenido desplazable de una
/// lista virtual (se reconstruye en cada prepaint).
pub type FabricaEncabezado = Rc<dyn Fn() -> AnyElement>;

/// Decoración que pinta un encabezado justo encima de la primera fila del
/// contenido desplazable, a la altura de `tope_superior`.
struct EncabezadoLista {
    alto: Pixels,
    construir: FabricaEncabezado,
}

impl UniformListDecoration for EncabezadoLista {
    fn compute(
        &self,
        _visible_range: std::ops::Range<usize>,
        _bounds: Bounds<Pixels>,
        _scroll_offset: Point<Pixels>,
        _item_height: Pixels,
        _item_count: usize,
        _window: &mut Window,
        _cx: &mut App,
    ) -> AnyElement {
        div()
            .relative()
            .w_full()
            .h(gpui::px(0.0))
            .child(
                div()
                    .absolute()
                    .top(gpui::px(-f32::from(self.alto)))
                    .left_0()
                    .right_0()
                    .h(self.alto)
                    .child((self.construir)()),
            )
            .into_any_element()
    }
}

/// Lista virtual con un encabezado que se desplaza con las filas: aparece
/// bajo `tope_superior` y por encima de la primera fila al inicio del scroll.
pub fn lista_virtual_con_encabezado<R>(
    id: &'static str,
    total: usize,
    handle: &UniformListScrollHandle,
    tope_superior: f32,
    alto_encabezado: f32,
    reserva_inferior: f32,
    acento: Hsla,
    fondo: Hsla,
    encabezado: impl Fn() -> AnyElement + 'static,
    filas: impl Fn(std::ops::Range<usize>, &mut Window, &mut App) -> Vec<R> + 'static,
) -> Div
where
    R: IntoElement + 'static,
{
    lista_virtual_con_tope_y_bloqueo(
        id,
        total,
        handle,
        tope_superior,
        reserva_inferior,
        0.0,
        false,
        acento,
        fondo,
        true,
        Some((alto_encabezado, Rc::new(encabezado))),
        filas,
    )
}

/// Lista virtualizada para un modal: sin insets y con la rueda activa aunque
/// el bloqueo global esté puesto por el propio modal.
pub fn lista_virtual_en_modal<R>(
    id: &'static str,
    total: usize,
    handle: &UniformListScrollHandle,
    padding_h: f32,
    acento: Hsla,
    fondo: Hsla,
    filas: impl Fn(std::ops::Range<usize>, &mut Window, &mut App) -> Vec<R> + 'static,
) -> Div
where
    R: IntoElement + 'static,
{
    lista_virtual_con_tope_y_bloqueo(
        id,
        total,
        handle,
        0.0,
        0.0,
        padding_h,
        true,
        acento,
        fondo,
        false,
        None,
        filas,
    )
}

#[allow(clippy::too_many_arguments)]
fn lista_virtual_con_tope_y_bloqueo<R>(
    id: &'static str,
    total: usize,
    handle: &UniformListScrollHandle,
    tope_superior: f32,
    reserva_inferior: f32,
    padding_h: f32,
    sombra_inferior: bool,
    acento: Hsla,
    fondo: Hsla,
    respetar_bloqueo: bool,
    encabezado: Option<(f32, FabricaEncabezado)>,
    filas: impl Fn(std::ops::Range<usize>, &mut Window, &mut App) -> Vec<R> + 'static,
) -> Div
where
    R: IntoElement + 'static,
{
    let base = handle.0.borrow().base_handle.clone();
    let base_sombra = base.clone();
    let offset = base.offset();
    let sombra_sup = offset.y < gpui::px(-0.5);
    let bajo_barra = tope_superior >= ALTO_BARRA_TITULO - 0.5;
    let tope_lista = tope_superior
        + encabezado
            .as_ref()
            .map_or(0.0, |(alto_encabezado, _)| *alto_encabezado);
    let mut lista = uniform_list(id, total, filas)
        .track_scroll(handle)
        .flex_1()
        .min_h(px(0.0))
        .w_full();
    if tope_lista > 0.0 {
        lista = lista.pt(px(tope_lista));
    }
    if let Some((alto, construir)) = encabezado {
        lista = lista.with_decoration(EncabezadoLista {
            alto: px(alto),
            construir,
        });
    }
    if reserva_inferior > 0.0 {
        lista = lista.with_bottom_inset(px(reserva_inferior));
    }
    let sombra_sup_el = if bajo_barra {
        sombra_superior_bajo_barra(id, fondo, sombra_sup)
    } else {
        sombra_superior(id, fondo, sombra_sup)
    };
    let mut barra = BarraScroll::vertical_con_acento(format!("barra:{id}"), base.clone(), acento)
        .con_inset_superior(if bajo_barra { ALTO_BARRA_TITULO } else { 0.0 })
        .con_inset_inferior(reserva_inferior);
    let mut rueda = RuedaSuave::nueva(format!("rueda:{id}"), base);
    if respetar_bloqueo {
        barra = barra.respetar_bloqueo();
        rueda = rueda.respetar_bloqueo();
    }
    let mut contenido = div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full();
    if padding_h > 0.0 {
        contenido = contenido.px(px(padding_h));
    }
    contenido = contenido.child(lista).child(sombra_sup_el);
    if sombra_inferior {
        contenido = contenido.child(sombra_inferior_dinamica(base_sombra, fondo));
    }
    let contenido = contenido.child(rueda);
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .child(contenido)
        .child(barra)
}

#[cfg(test)]
mod pruebas {
    use super::{
        EstadoBarraInner, Metricas, VisibilidadBarra, alfa_sombra, color_sombra_bajo_barra,
        offset_con_delta, offset_para_arrastre, offset_para_posicion, PasoRueda,
        delta_inmediato, es_paso_de_rueda, grosor_objetivo, linea_rueda, paso_de_rueda,
        pixeles_rueda, progreso_rueda, recto_rodillo, visible_ahora, ANCHO_ACTIVO,
        ANCHO_REPOSO, MARGEN_BORDE,
    };
    use gpui::{Bounds, Point, ScrollDelta, point, px, size};

    #[test]
    fn la_rueda_horizontal_prefiere_x_y_cae_a_y() {
        assert_eq!(linea_rueda(point(2.0, -3.0), true), 2.0);
        assert_eq!(linea_rueda(point(0.0, -3.0), true), -3.0);
        assert_eq!(linea_rueda(point(2.0, -3.0), false), -3.0);
        let diagonal = point(px(10.0), px(-4.0));
        assert_eq!(pixeles_rueda(diagonal, true), 10.0);
        assert_eq!(pixeles_rueda(point(px(0.0), px(-4.0)), true), -4.0);
        assert_eq!(pixeles_rueda(diagonal, false), -4.0);
    }

    #[test]
    fn la_sombra_dinamica_crece_con_el_tramo() {
        let alto = crate::comps::tokens::ALTO_DEGRADADO_SCROLL;
        assert_eq!(alfa_sombra(0.0), 0.0);
        assert!((alfa_sombra(alto / 2.0) - 0.5).abs() < 1e-6);
        assert_eq!(alfa_sombra(alto * 2.0), 1.0);
    }

    #[test]
    fn la_sombra_bajo_barra_arranca_con_el_alfa_de_la_barra() {
        let fondo = crate::comps::tokens::fondo();
        let color = color_sombra_bajo_barra(fondo);
        let esperado = f32::from(crate::tema::ALFA_BARRA_TITULO) / 255.0;
        assert!((color.a - esperado).abs() < 0.001);
        assert_eq!(color.h, fondo.h);
        assert_eq!(color.s, fondo.s);
        assert_eq!(color.l, fondo.l);
    }

    fn metricas() -> Metricas {
        Metricas {
            maximo: 400.0,
            largo_pista: 200.0,
            largo_rodillo: 50.0,
            avance: 0.0,
            offset_logico: 0.0,
        }
    }

    fn area() -> Bounds<gpui::Pixels> {
        Bounds::new(point(px(0.0), px(0.0)), size(px(10.0), px(206.0)))
    }

    #[test]
    fn la_rueda_suaviza_solo_pasos_enteros() {
        assert!(es_paso_de_rueda(1.0));
        assert!(es_paso_de_rueda(-3.0));
        assert!(!es_paso_de_rueda(0.5));
        assert!(!es_paso_de_rueda(1.2));
        assert!(!es_paso_de_rueda(0.0));
        assert_eq!(progreso_rueda(0.0), 0.0);
        assert_eq!(progreso_rueda(1.0), 1.0);
        assert!(progreso_rueda(0.5) > 0.5);
    }

    #[test]
    fn un_paso_de_rueda_acumula_y_se_acota_al_maximo() {
        // Primer tick desde reposo: anima hacia -40.
        assert_eq!(
            paso_de_rueda(0.0, 0.0, 0.0, false, 200.0, -40.0),
            PasoRueda::Animar(-40.0)
        );
        // Segundo tick mientras vive la animación: acumula.
        assert_eq!(
            paso_de_rueda(-10.0, -40.0, -10.0, true, 200.0, -40.0),
            PasoRueda::Animar(-80.0)
        );
        // Empujar más allá del tope una vez alcanzado no reinicia.
        assert_eq!(
            paso_de_rueda(-200.0, -200.0, -200.0, true, 200.0, -40.0),
            PasoRueda::Ignorar
        );
        // Si el offset cambió por fuera, se reinicia.
        assert_eq!(
            paso_de_rueda(-90.0, -40.0, -10.0, true, 200.0, -40.0),
            PasoRueda::Reiniciar(-130.0)
        );
        // Sin desbordamiento no hay recorrido.
        assert_eq!(
            paso_de_rueda(0.0, 0.0, 0.0, false, 0.0, -40.0),
            PasoRueda::Ignorar
        );
    }

    #[test]
    fn el_rodillo_es_proporcional_y_no_sale_de_la_pista() {
        let sin_overflow = Metricas {
            maximo: 0.0,
            ..metricas()
        };
        assert!(!sin_overflow.hay_desbordamiento());
        let mut m = metricas();
        m.avance = 0.5;
        let recto = recto_rodillo(area(), &m, 6.0);
        assert_eq!(f32::from(recto.origin.y), MARGEN_BORDE + 75.0);
        assert_eq!(f32::from(recto.size.height), 50.0);
        assert_eq!(f32::from(recto.size.width), 6.0);
        // El rodillo no sale del borde inferior.
        m.avance = 1.0;
        let abajo = recto_rodillo(area(), &m, 6.0);
        assert!(f32::from(abajo.origin.y) + 50.0 <= 206.0 - MARGEN_BORDE + 1e-3);
    }

    #[test]
    fn el_trackpad_aplica_los_pixeles_sin_animacion() {
        let delta = ScrollDelta::Pixels(point(px(0.0), px(-12.5)));
        assert_eq!(delta_inmediato(&delta), -12.5);
        assert_eq!(offset_con_delta(-40.0, 200.0, -12.5), -52.5);
        assert_eq!(offset_con_delta(-190.0, 200.0, -30.0), -200.0);
        assert_eq!(offset_con_delta(-5.0, 200.0, 30.0), 0.0);
        assert_eq!(offset_con_delta(0.0, 0.0, -10.0), 0.0);
        // Líneas fraccionarias del trackpad también se escalan a píxeles.
        let fraccion = ScrollDelta::Lines(point(0.0, -0.25));
        assert_eq!(delta_inmediato(&fraccion), -0.25 * 40.0);
    }

    #[test]
    fn pulsar_el_carril_centra_el_rodillo_en_el_puntero() {
        let m = metricas();
        let centro_arriba: Point<gpui::Pixels> = point(px(5.0), px(MARGEN_BORDE + 25.0));
        assert_eq!(offset_para_posicion(centro_arriba, area(), &m), 0.0);
        let centro_abajo = point(px(5.0), px(MARGEN_BORDE + 150.0 + 25.0));
        assert_eq!(offset_para_posicion(centro_abajo, area(), &m), m.maximo);
    }

    #[test]
    fn arrastrar_reparte_el_rango_y_recorta() {
        let m = metricas();
        let inicio: Point<gpui::Pixels> = point(px(5.0), px(0.0));
        let medio = offset_para_arrastre(point(px(5.0), px(75.0)), inicio, 0.0, &m);
        assert_eq!(medio, 200.0);
        let pasado = offset_para_arrastre(point(px(5.0), px(75.0)), inicio, 300.0, &m);
        assert_eq!(pasado, m.maximo);
        let antes = offset_para_arrastre(point(px(5.0), px(-75.0)), inicio, 0.0, &m);
        assert_eq!(antes, 0.0);
    }

    #[test]
    fn visibilidad_y_grosor_por_estado() {
        let mut inner = EstadoBarraInner {
            hover_contenido: false,
            hover_franja: false,
            hover_rodillo: false,
            arrastrando: false,
            inicio_arrastre: Point::default(),
            offset_inicio: 0.0,
            generacion_grosor: 0,
            grosor: ANCHO_REPOSO,
            grosor_desde: ANCHO_REPOSO,
            grosor_hacia: ANCHO_REPOSO,
            generacion_alfa: 0,
            alfa: 0.0,
            alfa_desde: 0.0,
            alfa_hacia: 0.0,
        };
        assert!(!visible_ahora(&inner, VisibilidadBarra::AlPasar));
        assert!(!visible_ahora(&inner, VisibilidadBarra::AlAcercarse));
        inner.hover_contenido = true;
        assert!(visible_ahora(&inner, VisibilidadBarra::AlPasar));
        assert!(!visible_ahora(&inner, VisibilidadBarra::AlAcercarse));
        inner.hover_franja = true;
        assert!(visible_ahora(&inner, VisibilidadBarra::AlAcercarse));
        inner.hover_contenido = false;
        inner.arrastrando = true;
        assert!(visible_ahora(&inner, VisibilidadBarra::AlPasar));
        assert!(visible_ahora(&inner, VisibilidadBarra::AlAcercarse));
        assert_eq!(grosor_objetivo(false), ANCHO_REPOSO);
        assert_eq!(grosor_objetivo(true), ANCHO_ACTIVO);
    }
}
