//! Pintura pixelada sobre lienzos GPUI: siluetas de 8 bits, marcos, anillo de
//! foco, sombra plástica y brillo. Replica la geometría de Retroly alineada a
//! la rejilla del dispositivo.

use gpui::{
    Bounds, Div, Hsla, Pixels, Point, Window, canvas, div, fill, point, size,
};
use crate::comps::tokens::px;
use gpui::prelude::*;

use crate::tema::{anillo_foco, medidas_pixeladas_en_escala};

/// Rectángulos de la silueta pixelada de 5 franjas.
///
/// Devuelve `(x, y, ancho, alto)` relativos al lienzo. Las bandas no solapan a
/// propósito para que un color translúcido no deje costuras.
pub(crate) fn franjas_silueta(
    ancho: f32,
    alto: f32,
    paso: f32,
    mitad: f32,
) -> Vec<(f32, f32, f32, f32)> {
    vec![
        (paso, 0.0, ancho - 2.0 * paso, mitad),
        (mitad, mitad, ancho - 2.0 * mitad, paso - mitad),
        (0.0, paso, ancho, alto - 2.0 * paso),
        (mitad, alto - paso, ancho - 2.0 * mitad, paso - mitad),
        (paso, alto - mitad, ancho - 2.0 * paso, mitad),
    ]
}

/// Rectángulos del contorno pixelado de `silueta_pixelada`.
pub(crate) fn bordes_marco(
    ancho: f32,
    alto: f32,
    paso: f32,
    mitad: f32,
    grosor: f32,
) -> Vec<(f32, f32, f32, f32)> {
    vec![
        // Laterales izquierdos.
        (paso, 0.0, grosor, mitad),
        (mitad, mitad, grosor, mitad),
        (0.0, paso, grosor, alto - 2.0 * paso),
        (mitad, alto - paso, grosor, mitad),
        (paso, alto - mitad, grosor, mitad),
        // Laterales derechos.
        (ancho - paso - grosor, 0.0, grosor, mitad),
        (ancho - mitad - grosor, mitad, grosor, mitad),
        (ancho - grosor, paso, grosor, alto - 2.0 * paso),
        (ancho - mitad - grosor, alto - paso, grosor, mitad),
        (ancho - paso - grosor, alto - mitad, grosor, mitad),
        // Arriba y abajo.
        (paso, 0.0, ancho - 2.0 * paso, grosor),
        (paso, alto - grosor, ancho - 2.0 * paso, grosor),
        // Escalones de las esquinas.
        (mitad, mitad, paso - mitad, grosor),
        (0.0, paso, mitad, grosor),
        (ancho - paso, mitad, paso - mitad, grosor),
        (ancho - mitad, paso, mitad, grosor),
        (0.0, alto - paso - grosor, mitad, grosor),
        (mitad, alto - mitad - grosor, paso - mitad, grosor),
        (ancho - paso, alto - mitad - grosor, paso - mitad, grosor),
        (ancho - mitad, alto - paso - grosor, mitad, grosor),
    ]
}

/// Ajusta el paso y el grosor del pixel art a la rejilla del dispositivo.
pub fn medidas_pixeladas(window: &Window, paso: f32, grosor: f32) -> (f32, f32, f32) {
    let zoom = crate::tema::escala_ui();
    medidas_pixeladas_en_escala(paso * zoom, grosor * zoom, window.scale_factor())
}

/// Origen alineado a la rejilla de píxeles del dispositivo.
pub fn origen_dispositivo(window: &Window, origen: Point<Pixels>) -> Point<Pixels> {
    let escala = window.scale_factor();
    let ajustar = |valor: Pixels| gpui::px((f32::from(valor) * escala).round() / escala);
    point(ajustar(origen.x), ajustar(origen.y))
}

fn pintar_rect(
    window: &mut Window,
    origen: Point<Pixels>,
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
    color: Hsla,
) {
    if ancho <= 0.0 || alto <= 0.0 {
        return;
    }
    let area = Bounds::new(
        point(origen.x + gpui::px(x), origen.y + gpui::px(y)),
        size(gpui::px(ancho), gpui::px(alto)),
    );
    window.paint_quad(fill(area, color));
}

/// Pinta las cinco franjas de la silueta de 8 bits.
pub fn pintar_silueta(window: &mut Window, bounds: Bounds<Pixels>, paso: f32, color: Hsla) {
    let (paso, mitad, _) = medidas_pixeladas(window, paso, 1.0);
    let ancho = f32::from(bounds.size.width);
    let alto = f32::from(bounds.size.height);
    let origen = origen_dispositivo(window, bounds.origin);

    for (x, y, w, h) in franjas_silueta(ancho, alto, paso, mitad) {
        pintar_rect(window, origen, x, y, w, h, color);
    }
}

/// Pinta el contorno de la silueta pixelada con el grosor indicado.
pub fn pintar_marco(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    paso: f32,
    color: Hsla,
    grosor: f32,
) {
    let (paso, mitad, grosor) = medidas_pixeladas(window, paso, grosor);
    let ancho = f32::from(bounds.size.width);
    let alto = f32::from(bounds.size.height);
    let origen = origen_dispositivo(window, bounds.origin);

    for (x, y, w, h) in bordes_marco(ancho, alto, paso, mitad, grosor) {
        pintar_rect(window, origen, x, y, w, h, color);
    }
}

/// Silueta de 8 bits como elemento absoluto que ocupa todo su contenedor.
pub fn silueta_pixelada(color: Hsla, paso: f32) -> Div {
    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .w_full()
        .h_full()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| pintar_silueta(window, bounds, paso, color),
            )
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .w_full()
            .h_full(),
        )
}

/// Marco pixelado absoluto que ocupa todo su contenedor.
pub fn marco_pixelado(color: Hsla, paso: f32, grosor: f32) -> Div {
    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .w_full()
        .h_full()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| pintar_marco(window, bounds, paso, color, grosor),
            )
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .w_full()
            .h_full(),
        )
}

/// Anillo de foco del teclado: contorno pixelado de 2 px del color de contraste.
pub fn anillo_foco_pixelado(paso: f32) -> Div {
    marco_pixelado(crate::ui::tema::color(anillo_foco()), paso, 2.0)
}

/// Sombra plástica que asoma bajo la cara de un botón relleno.
pub fn sombra_plastica(color: Hsla, paso: f32) -> Div {
    div()
        .absolute()
        .top(px(crate::tema::DESPLAZAMIENTO_SOMBRA_BOTON))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(-crate::tema::DESPLAZAMIENTO_SOMBRA_BOTON))
        .child(silueta_pixelada(color, paso))
}

/// Línea de brillo superior dentro de la silueta de un botón relleno.
pub fn franja_brillo(color: Hsla, paso: f32) -> Div {
    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .w_full()
        .h_full()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let (paso_ajustado, _, _) = medidas_pixeladas(window, paso, 1.0);
                    let origen = origen_dispositivo(window, bounds.origin);
                    let ancho = f32::from(bounds.size.width);
                    let izq = paso_ajustado;
                    let der = (ancho - paso_ajustado).max(izq);
                    pintar_rect(
                        window,
                        origen,
                        izq,
                        1.0,
                        der - izq,
                        2.0,
                        color,
                    );
                },
            )
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .w_full()
            .h_full(),
        )
}

#[cfg(test)]
mod pruebas {
    use super::{bordes_marco, franjas_silueta};

    #[test]
    fn las_franjas_de_la_silueta_no_se_salen_del_lienzo() {
        for escala in [1.0_f32, 1.25, 1.5, 2.0] {
            let (paso, mitad, _) = crate::tema::medidas_pixeladas_en_escala(2.0, 1.0, escala);
            for (ancho, alto) in [(30.0, 15.0), (41.6, 41.6), (16.0, 16.0)] {
                for (x, y, w, h) in franjas_silueta(ancho, alto, paso, mitad) {
                    assert!(x >= 0.0 && y >= 0.0, "escala {escala}: origen {x},{y}");
                    assert!(
                        x + w <= ancho + 1e-3 && y + h <= alto + 1e-3,
                        "escala {escala}: {x},{y} {w}x{h} excede {ancho}x{alto}"
                    );
                }
            }
        }
    }

    #[test]
    fn el_marco_pixelado_rodea_sin_salirse() {
        let (paso, mitad, grosor) = crate::tema::medidas_pixeladas_en_escala(4.0, 2.0, 1.5);
        let ancho = 120.0;
        let alto = 40.0;
        for (x, y, w, h) in bordes_marco(ancho, alto, paso, mitad, grosor) {
            assert!(x >= 0.0 && y >= 0.0);
            assert!(x + w <= ancho + 1e-3 && y + h <= alto + 1e-3);
        }
    }
}
