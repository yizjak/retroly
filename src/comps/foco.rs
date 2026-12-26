//! Modo teclado y anillo de foco de los componentes GPUI.
//!
//! Solo se pinta el anillo cuando el último evento fue una tecla (`Tab`, flechas
//! o `Enter`); cualquier clic lo apaga. La navegación entre secciones y los
//! atajos globales se gestionan en `ui/raiz.rs`.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{
    App, Bounds, DispatchPhase, FocusHandle, IntoElement, KeyDownEvent, Keystroke, Modifiers,
    MouseDownEvent, Pixels, Point, ScrollEvent, ScrollHandle, Styled, Window, canvas, point, size,
};
use crate::comps::tokens::px;

// Acciones de `Tab`/`Shift+Tab` que sustituyen a las de `gpui-base::Root`.
// En GPUI 0.3 las acciones de teclado se resuelven antes que los listeners de
// tecla; sin este binding propio, `Root` consume `Tab` con su orden lineal y
// nunca llega a la navegación por secciones de la app.
gpui::actions!(retroly, [AreaSiguiente, AreaAnterior]);

/// Evento de teclado sintético para reutilizar `manejar_tecla` desde una acción.
pub fn evento_tab(atras: bool) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: Keystroke {
            modifiers: Modifiers {
                shift: atras,
                ..Default::default()
            },
            key: "tab".to_string(),
            key_char: None,
        },
        is_held: false,
        prefer_character_input: false,
    }
}

static MODO_TECLADO: AtomicBool = AtomicBool::new(false);

/// Margen que se deja entre el control enfocado y el borde del cuerpo.
const MARGEN_FOCO_SCROLL: f32 = crate::tema::ESPACIO_M;

thread_local! {
    /// Último control enfocado observado y sus bounds en la ventana.
    static FOCO_OBSERVADO: RefCell<Option<(FocusHandle, Bounds<Pixels>)>> =
        RefCell::new(None);
}

/// Lienzo absoluto que anota los bounds del control cuando tiene el foco.
pub fn observar_foco(foco: FocusHandle) -> impl IntoElement {
    canvas(
        move |rect, window, _| {
            if foco.is_focused(window) {
                FOCO_OBSERVADO.with(|celda| {
                    *celda.borrow_mut() = Some((foco.clone(), rect));
                });
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Desplaza el scroll del modal en el cuadro siguiente para que el control
/// enfocado quede visible con margen.
pub fn seguir_foco_modal(window: &mut Window, scroll: ScrollHandle) {
    let siguiente = scroll.clone();
    window.on_next_frame(move |window, _cx| {
        let siguiente = siguiente.clone();
        window.on_next_frame(move |window, cx| {
            ajustar_scroll_al_foco(window, &siguiente, cx);
        });
    });
}

fn ajustar_scroll_al_foco(window: &mut Window, scroll: &ScrollHandle, cx: &mut App) {
    let Some((foco, enfocado)) = FOCO_OBSERVADO.with(|celda| celda.borrow().clone()) else {
        return;
    };
    if window.focused(cx).as_ref() != Some(&foco) {
        return;
    }
    let limite = scroll.max_offset().y;
    if limite <= px(0.0) {
        return;
    }
    let vista = scroll.bounds();
    let offset = scroll.offset();
    let contenido = Bounds::new(
        point(vista.origin.x, vista.origin.y + offset.y),
        size(vista.size.width, vista.size.height + limite),
    );
    let Some(nuevo) = desplazamiento_al_foco(vista, contenido, enfocado, offset, limite) else {
        return;
    };
    if nuevo != offset {
        scroll.set_offset(nuevo);
        window.refresh();
    }
}

/// Offset que deja el control dentro de la vista con su margen, o `None` si
/// el foco no está dentro del contenido desplazable o ya se ve.
fn desplazamiento_al_foco(
    vista: Bounds<Pixels>,
    contenido: Bounds<Pixels>,
    enfocado: Bounds<Pixels>,
    offset: Point<Pixels>,
    limite: Pixels,
) -> Option<Point<Pixels>> {
    if enfocado.top() < contenido.top() || enfocado.bottom() > contenido.bottom() {
        return None;
    }
    let Some(nuevo) =
        desplazamiento_a_visible(vista, enfocado, offset, limite)
    else {
        return None;
    };
    Some(nuevo)
}

/// Offset que deja `elemento` dentro de `vista` con margen, si hace falta.
pub fn desplazamiento_a_visible(
    vista: Bounds<Pixels>,
    elemento: Bounds<Pixels>,
    offset: Point<Pixels>,
    limite: Pixels,
) -> Option<Point<Pixels>> {
    let margen = px(MARGEN_FOCO_SCROLL);
    let mut nuevo = offset;
    if elemento.top() < vista.top() + margen {
        nuevo.y += vista.top() + margen - elemento.top();
    } else if elemento.bottom() > vista.bottom() - margen {
        nuevo.y -= elemento.bottom() - (vista.bottom() - margen);
    } else {
        return None;
    }
    nuevo.y = nuevo.y.clamp(-limite, px(0.0));
    Some(nuevo)
}

/// Indica si la navegación por teclado está activa (anillo de foco visible).
pub fn modo_teclado() -> bool {
    MODO_TECLADO.load(Ordering::Relaxed)
}

/// Fija el flag de pintura del modo teclado al estado real de la ventana.
pub fn fijar_modo(encendido: bool) {
    MODO_TECLADO.store(encendido, Ordering::Relaxed);
}

/// Política de autoocultado del puntero de GPUI: solo con modo teclado
/// activo; con el ratón en uso, `Espacio` o escribir no deben ocultar el mouse.
pub fn modo_cursor_teclado(encendido: bool) -> gpui::CursorHideMode {
    if encendido {
        gpui::CursorHideMode::OnTypingAndAction
    } else {
        gpui::CursorHideMode::Never
    }
}

/// Enciende el modo teclado (el foco pinta su anillo).
pub fn marcar_teclado() {
    MODO_TECLADO.store(true, Ordering::Relaxed);
}

/// Apaga el modo teclado (el último evento fue el ratón).
pub fn marcar_raton() {
    MODO_TECLADO.store(false, Ordering::Relaxed);
}

/// Lienzo 1×1 que llama a `al_interactuar` en captura ante un clic o rueda.
///
/// Se pinta al final de la raíz para que su captura corra antes que las del
/// contenido (las listas detienen la rueda al consumirla). El hover no cuenta
/// como interacción plena.
pub fn guarda_raton(
    al_interactuar: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let al_interactuar = std::rc::Rc::new(al_interactuar);
    canvas(
        |_: Bounds<Pixels>, _: &mut Window, _: &mut App| {},
        move |_: Bounds<Pixels>, _: (), window: &mut Window, _cx: &mut App| {
            let al_pulsar = std::rc::Rc::clone(&al_interactuar);
            window.on_mouse_event(move |_: &MouseDownEvent, fase, window, cx| {
                if fase == DispatchPhase::Capture {
                    al_pulsar(window, cx);
                }
            });
            let al_rueda = std::rc::Rc::clone(&al_interactuar);
            window.on_mouse_event(move |_: &ScrollEvent, fase, window, cx| {
                if fase == DispatchPhase::Capture {
                    al_rueda(window, cx);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .w(px(1.0))
    .h(px(1.0))
}

/// Siguiente foco en ciclo de una lista de controles (flechas dentro de un
/// modal). Sin foco en la lista entra por el primero o el último.
pub fn foco_circular(
    focos: &[FocusHandle],
    window: &Window,
    atras: bool,
) -> Option<FocusHandle> {
    if focos.is_empty() {
        return None;
    }
    let actual = focos.iter().position(|foco| foco.is_focused(window));
    let indice = match (actual, atras) {
        (Some(i), true) => (i + focos.len() - 1) % focos.len(),
        (Some(i), false) => (i + 1) % focos.len(),
        (None, true) => focos.len() - 1,
        (None, false) => 0,
    };
    Some(focos[indice].clone())
}

/// El anillo se pinta si el control tiene el foco y el modo teclado está activo.
pub fn anillo_visible(foco: Option<&FocusHandle>, window: &Window) -> bool {
    modo_teclado() && foco.map(|foco| foco.is_focused(window)).unwrap_or(false)
}

#[cfg(test)]
mod pruebas {
    use gpui::{Bounds, point, px, size};

    use super::{
        desplazamiento_al_foco, fijar_modo, marcar_raton, marcar_teclado, modo_cursor_teclado,
        modo_teclado,
    };

    #[test]
    fn marcar_teclado_y_raton_alternan_el_anillo() {
        marcar_raton();
        assert!(!modo_teclado());
        marcar_teclado();
        assert!(modo_teclado());
        fijar_modo(false);
        assert!(!modo_teclado());
        fijar_modo(true);
        assert!(modo_teclado());
        marcar_raton();
        assert!(!modo_teclado());
    }

    #[test]
    fn el_puntero_solo_se_oculta_con_el_modo_teclado() {
        assert_eq!(
            modo_cursor_teclado(false),
            gpui::CursorHideMode::Never
        );
        assert_eq!(
            modo_cursor_teclado(true),
            gpui::CursorHideMode::OnTypingAndAction
        );
    }

    #[test]
    fn el_foco_se_mantiene_dentro_de_la_vista_con_margen() {
        let vista = Bounds::new(point(px(0.0), px(100.0)), size(px(400.0), px(200.0)));
        let contenido =
            Bounds::new(point(px(0.0), px(100.0)), size(px(400.0), px(700.0)));
        let offset = point(px(0.0), px(0.0));

        // Ya visible y con margen: no se mueve.
        let dentro = Bounds::new(point(px(0.0), px(150.0)), size(px(100.0), px(30.0)));
        assert_eq!(
            desplazamiento_al_foco(vista, contenido, dentro, offset, px(500.0)),
            None
        );

        // Por encima del margen superior: baja el contenido (acerca el offset a 0).
        let arriba = Bounds::new(point(px(0.0), px(102.0)), size(px(100.0), px(20.0)));
        let offset_arriba = point(px(0.0), px(-20.0));
        let nuevo =
            desplazamiento_al_foco(vista, contenido, arriba, offset_arriba, px(500.0)).unwrap();
        assert_eq!(nuevo.y, px(-10.0));

        // Por debajo del margen inferior: sube el contenido.
        let abajo = Bounds::new(point(px(0.0), px(280.0)), size(px(100.0), px(20.0)));
        let nuevo =
            desplazamiento_al_foco(vista, contenido, abajo, offset, px(500.0)).unwrap();
        assert_eq!(nuevo.y, px(-12.0));

        // Fuera del contenido desplazable (cabecera o pie): no toca el scroll.
        let pie = Bounds::new(point(px(0.0), px(850.0)), size(px(100.0), px(20.0)));
        assert_eq!(
            desplazamiento_al_foco(vista, contenido, pie, offset, px(500.0)),
            None
        );
    }
}
