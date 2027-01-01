//! Indicador de reproducción de tres puntos y resaltado de la pista activa.
//!
//! Los puntos se animan con la hora real del render (los refresca el reloj de
//! reproducción), sin pedir frames por su cuenta. En pausa quedan al 25 %.

use crate::tema::{
    CAJA_ACCION_FILA, ICONO_M, INTERLINEADO_FILA, TEXTO_S, TEXTO_M, alto_linea,
};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, Div, Hsla, IntoElement, ParentElement, Pixels, Point, SharedString, Styled,
    canvas, div, svg,
};
use crate::comps::tokens::px;

use crate::comps::tokens::familia_ui;
use crate::ui::seleccion::ZonaLista;
use crate::recursos::{RUTA_ICONO_FAVORITO_LLENO, RUTA_ICONO_PLAY};

const MS_PULSO: u64 = 900;
pub(super) const TAMANO_PUNTO: f32 = 6.0;
/// Separación entre puntos como fracción de su diámetro.
const SEPARACION_PUNTO: f32 = 0.4;
const NUMERO_PUNTOS: usize = 3;
const RELLENO_RESALTE: f32 = crate::tema::ESPACIO_S;

static PULSO_INICIO: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Título de una fila de pista con el resalte ceñido al texto si suena.
pub(super) fn titulo_fila(
    titulo: impl Into<SharedString>,
    es_actual: bool,
    color_texto: Hsla,
    acento: Hsla,
    sobre_acento: Hsla,
) -> AnyElement {
    let titulo = titulo.into();
    if !es_actual || titulo.trim().is_empty() {
        return div()
            .min_w(px(0.0))
            .max_w_full()
            .truncate()
            .text_size(px(TEXTO_M))
            .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_FILA)))
            .text_color(color_texto)
            .font_family(familia_ui())
            .child(titulo)
            .into_any_element();
    }

    div()
        .flex()
        .items_center()
        .min_w(px(0.0))
        .max_w_full()
        .rounded(px(4.0))
        .bg(acento)
        .px(px(RELLENO_RESALTE))
        .child(
            div()
                .min_w(px(0.0))
                .max_w_full()
                .truncate()
                .text_size(px(TEXTO_M))
                .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_FILA)))
                .text_color(sobre_acento)
                .font_family(familia_ui())
                .child(titulo),
        )
        .into_any_element()
}

/// Subtítulo de una fila de pista con el interlineado compacto de fila.
pub(super) fn subtitulo_fila(contenido: impl Into<SharedString>, color: Hsla) -> Div {
    let contenido: SharedString = contenido.into();
    div()
        .truncate()
        .text_size(px(TEXTO_S))
        .line_height(px(alto_linea(TEXTO_S, INTERLINEADO_FILA)))
        .text_color(color)
        .font_family(familia_ui())
        .child(contenido)
}

/// Número de la fila con dos dígitos y el color del contexto.
pub(super) fn numero_fila(numero: usize, color: Hsla) -> Div {
    div()
        .flex_shrink_0()
        .text_size(px(TEXTO_S))
        .text_color(color)
        .font_family(familia_ui())
        .child(format!("{numero:02}"))
}

/// Estrella informativa de pista favorita.
pub(super) fn estrella(color: Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(CAJA_ACCION_FILA))
        .h(px(ICONO_M))
        .flex_shrink_0()
        .child(
            svg()
                .path(RUTA_ICONO_FAVORITO_LLENO)
                .size(px(ICONO_M))
                .text_color(color),
        )
}

/// Casilla de selección múltiple (informativa: el clic de la fila alterna).
pub(super) fn casilla_seleccion(seleccionada: bool, acento: Hsla, tenue: Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(CAJA_ACCION_FILA))
        .flex_shrink_0()
        .child(
            svg()
                .path(if seleccionada {
                    crate::recursos::RUTA_ICONO_SELECCIONAR_LLENO
                } else {
                    crate::recursos::RUTA_ICONO_SELECCIONAR
                })
                .size(px(ICONO_M))
                .text_color(if seleccionada { acento } else { tenue }),
        )
}

/// Resalte de hover/selección de una fila: inset y redondeado para no tocar
/// las esquinas redondeadas de la tarjeta. Se pinta detrás del contenido
/// (primer hijo de la fila, que debe llevar `.group(id)`).
pub(super) fn resalte_fila(id: SharedString, fondo: Hsla, visible: bool) -> AnyElement {
    let capa = div()
        .absolute()
        .left(px(4.0))
        .right(px(4.0))
        .top(px(4.0))
        .bottom(px(4.0))
        .rounded(px(8.0))
        .bg(fondo);
    if visible {
        capa.opacity(1.0).into_any_element()
    } else {
        capa.opacity(0.0)
            .group_hover(id, |estilo| estilo.opacity(1.0))
            .into_any_element()
    }
}

/// Marca invisible que recuerda el rectángulo de la fila del cursor para
/// anclar el menú contextual de teclado (`Menú`/`Shift+F10`).
pub(super) fn marca_cursor_fila(
    celda: Rc<Cell<Option<(ZonaLista, usize, Point<Pixels>)>>>,
    zona: ZonaLista,
    indice: usize,
) -> AnyElement {
    canvas(
        move |bounds, _, _| {
            celda.set(Some((zona, indice, bounds.origin)));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// Duración tenue de una fila.
pub(super) fn duracion_fila(texto: String, color: Hsla) -> Div {
    div()
        .flex_shrink_0()
        .text_size(px(TEXTO_S))
        .text_color(color)
        .font_family(familia_ui())
        .child(texto)
}

/// Indicador de tres puntos con color explícito y pulso triangular por punto.
pub(super) fn indicador_reproduccion(activo: bool, color: Hsla) -> AnyElement {
    indicador_reproduccion_lado(activo, color, TAMANO_PUNTO)
}

/// Brillo triangular (`0..=1`) de un punto para su fase dentro del pulso.
pub(super) fn brillo_pulso(indice: usize, fase_base: f32) -> f32 {
    let desfase = indice as f32 / NUMERO_PUNTOS as f32;
    let fase = (fase_base + desfase).fract();
    1.0 - (2.0 * fase - 1.0).abs()
}

/// Variante de tamaño para la cabecera inmersiva.
pub(super) fn indicador_reproduccion_lado(activo: bool, color: Hsla, lado: f32) -> AnyElement {
    indicador_reproduccion_alfa(activo, color, lado, 0.25)
}

/// Variante con opacidad de pausa explícita, para reforzar los puntos sobre el
/// hover del monitor de la barra.
pub(super) fn indicador_reproduccion_con_alfa(
    activo: bool,
    color: Hsla,
    lado: f32,
    alfa_pausa: f32,
) -> AnyElement {
    indicador_reproduccion_alfa(activo, color, lado, alfa_pausa)
}

fn indicador_reproduccion_alfa(
    activo: bool,
    color: Hsla,
    lado: f32,
    alfa_pausa: f32,
) -> AnyElement {
    let fase_base = if activo {
        PULSO_INICIO.elapsed().as_secs_f32() * 1000.0 / MS_PULSO as f32
    } else {
        0.0
    };
    let mut puntos = Vec::with_capacity(NUMERO_PUNTOS);
    for i in 0..NUMERO_PUNTOS {
        let punto = div().size(px(lado)).rounded_full().bg(color);
        if activo {
            let brillo = brillo_pulso(i, fase_base);
            puntos.push(
                punto
                    .opacity(0.25 + 0.75 * brillo)
                    .into_any_element(),
            );
        } else {
            puntos.push(punto.opacity(alfa_pausa).into_any_element());
        }
    }
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap(px(lado * SEPARACION_PUNTO))
        .children(puntos)
        .into_any_element()
}

/// Indicador animado si es la pista actual, glifo de reproducir si la fila
/// está en hover o enfocada por teclado (`visible`), o `None` para no ocupar
/// hueco cuando no se muestra.
pub(super) fn indicador_o_reproducir(
    es_actual: bool,
    reproduciendo: bool,
    visible: bool,
    color: Hsla,
) -> Option<AnyElement> {
    if es_actual {
        Some(indicador_reproduccion(reproduciendo, color))
    } else if visible {
        Some(
            div()
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .child(svg().path(RUTA_ICONO_PLAY).size(px(ICONO_M)).text_color(color))
                .into_any_element(),
        )
    } else {
        None
    }
}

#[cfg(test)]
mod pruebas {
    use super::brillo_pulso;

    #[test]
    fn el_pulso_triangular_desfasa_los_puntos() {
        assert!((brillo_pulso(0, 0.0) - 0.0).abs() < 1e-5);
        assert!((brillo_pulso(0, 0.5) - 1.0).abs() < 1e-5);
        // El segundo punto va un tercio del ciclo por delante.
        assert!((brillo_pulso(1, 0.0) - 2.0 / 3.0).abs() < 1e-5);
        for i in 0..3 {
            for paso in 0..20 {
                let brillo = brillo_pulso(i, paso as f32 / 20.0);
                assert!((0.0..=1.0).contains(&brillo));
            }
        }
    }
}
