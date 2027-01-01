//! Campo de texto de Retroly: marco propio sobre el `Input` de `gpui-base`.
//!
//! La edición, el IME, la selección y el caret los aporta `gpui-base`; aquí
//! solo se pinta el marco del tema y se ofrece el helper para abrir un editor
//! con el caret al final.

use crate::tema::{ALTO_CAMPO, RADIO_CAMPO, TEXTO_M};
use crate::tema::{ESPACIO_M, ESPACIO_S};
use gpui::{App, Div, Entity, FocusHandle, Hsla, IntoElement, Window, div};
use crate::comps::tokens::px;
use gpui::prelude::*;
use gpui_base::input::{Input, InputBase, InputEditorStyle, InputState};
pub use gpui_base::input::Position;

use crate::comps::tokens::{borde, familia_ui, panel, panel_alt, texto};

/// Crea un estado de entrada de una línea con valor y placeholder.
pub fn nuevo_estado(
    window: &mut Window,
    cx: &mut App,
    valor: impl Into<gpui::SharedString>,
    placeholder: impl Into<gpui::SharedString>,
) -> Entity<InputState> {
    let valor = valor.into();
    let placeholder = placeholder.into();
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(valor)
    })
}

/// Posición del caret al final de un texto de una línea.
pub fn fin_de_texto(texto: &str) -> Position {
    Position::new(0, texto.chars().count() as u32)
}

/// Coloca el caret al final y enfoca el campo.
pub fn enfocar_al_final(
    estado: &Entity<InputState>,
    texto: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let posicion = fin_de_texto(texto);
    estado.update(cx, |estado, cx| {
        estado.set_cursor_position(posicion, window, cx);
        estado.focus(window, cx);
    });
}

/// Aplica el color de selección de texto de la paleta activa al campo.
pub fn fijar_seleccion_input(estado: &Entity<InputState>, acento: Hsla, cx: &mut App) {
    let selection = Hsla { a: 0.25, ..acento };
    estado.update(cx, |estado, _| {
        estado.set_editor_style(InputEditorStyle {
            selection,
            ..Default::default()
        });
    });
}

fn campo_base(
    id: impl Into<gpui::ElementId>,
    estado: &Entity<InputState>,
    acento: Hsla,
    cx: &mut App,
) -> InputBase {
    fijar_seleccion_input(estado, acento, cx);
    InputBase::new(id)
        .flex()
        .items_center()
        .h(px(ALTO_CAMPO))
        .w_full()
        .text_color(texto())
        .font_family(familia_ui())
        .text_size(px(TEXTO_M))
        .child(Input::new(estado))
}

/// Campo de texto sin marco propio para envoltorios que ya pintan borde y fondo.
pub fn campo_texto_sin_marco(
    id: impl Into<gpui::ElementId>,
    estado: &Entity<InputState>,
    acento: Hsla,
    cx: &mut App,
) -> impl IntoElement {
    campo_base(id, estado, acento, cx)
}

/// Campo de texto con el marco Retroly alrededor de `InputState`.
pub fn campo_texto(
    id: impl Into<gpui::ElementId>,
    estado: &Entity<InputState>,
    acento: Hsla,
    cx: &mut App,
) -> impl IntoElement {
    campo_base(id, estado, acento, cx)
        .px(px(ESPACIO_M))
        .rounded(px(RADIO_CAMPO))
        .border_2()
        .border_color(borde())
        .bg(panel_alt())
}

/// Campo de texto de formulario: fondo del panel y borde de 2 px que se tiñe
/// con el acento al recibir el foco.
pub fn campo_formulario(
    id: impl Into<gpui::ElementId>,
    estado: &Entity<InputState>,
    foco: FocusHandle,
    enfocado: bool,
    acento: Hsla,
    cx: &mut App,
) -> impl IntoElement {
    div()
        .relative()
        .w_full()
        .px(px(ESPACIO_M))
        .rounded(px(RADIO_CAMPO))
        .border_2()
        .border_color(if enfocado { acento } else { borde() })
        .bg(panel())
        .child(campo_base(id, estado, acento, cx))
        .child(crate::comps::foco::observar_foco(foco))
}

/// Fila de formulario al estilo de Ajustes: etiqueta a la izquierda y control
/// a la derecha dentro de una tarjeta agrupada.
pub fn fila_campo(etiqueta: impl IntoElement, control: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(ESPACIO_M))
        .px(px(ESPACIO_S))
        .py(px(ESPACIO_S))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(TEXTO_M))
                .text_color(texto())
                .child(etiqueta),
        )
        .child(control)
}

#[cfg(test)]
mod pruebas {
    use super::fin_de_texto;
    use gpui_base::input::Position;

    #[test]
    fn el_caret_queda_al_final_contando_caracteres() {
        assert_eq!(fin_de_texto(""), Position::new(0, 0));
        assert_eq!(fin_de_texto("hola"), Position::new(0, 4));
        assert_eq!(fin_de_texto("canción"), Position::new(0, 7));
    }
}
