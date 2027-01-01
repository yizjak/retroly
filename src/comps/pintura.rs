//! Pintura pixelada sobre lienzos GPUI: siluetas de 8 bits, marcos, anillo de
//! foco, sombra plástica y brillo. Replica la geometría de Retroly alineada a
//! la rejilla del dispositivo.

use gpui::{
    Bounds, BoxShadow, ContentMask, Corners, Div, Hsla, LineCap, LineJoin, PathBuilder, PathStyle,
    Pixels, Point, StrokeOptions, Window, canvas, div, fill, point, size,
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

/// Rectángulos de las esquinas que quedan fuera de `franjas_silueta`.
pub(crate) fn rects_esquinas_fuera(
    ancho: f32,
    alto: f32,
    paso: f32,
    mitad: f32,
) -> Vec<(f32, f32, f32, f32)> {
    let escalon = paso - mitad;
    vec![
        (0.0, 0.0, paso, mitad),
        (0.0, mitad, mitad, escalon),
        (ancho - paso, 0.0, paso, mitad),
        (ancho - mitad, mitad, mitad, escalon),
        (0.0, alto - paso, mitad, escalon),
        (0.0, alto - mitad, paso, mitad),
        (ancho - mitad, alto - paso, mitad, escalon),
        (ancho - paso, alto - mitad, paso, mitad),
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
    let zoom = crate::tema::escalar(1.0);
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

/// Recorta las esquinas pixeladas de una caja pintando `color` en lo que queda
/// fuera de `silueta_pixelada` (p. ej. para una carátula cuadrada).
pub fn recorte_esquinas_pixeladas(color: Hsla, paso: f32) -> Div {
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
                    let (paso, mitad, _) = medidas_pixeladas(window, paso, 1.0);
                    let ancho = f32::from(bounds.size.width);
                    let alto = f32::from(bounds.size.height);
                    let origen = origen_dispositivo(window, bounds.origin);
                    for (x, y, w, h) in rects_esquinas_fuera(ancho, alto, paso, mitad) {
                        pintar_rect(window, origen, x, y, w, h, color);
                    }
                },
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

/// Bandas `(desde arriba, alto, ancho del hueco)` que aproximan la esquina
/// exterior de un rectángulo redondeado: sirven para recortar la sombra en las
/// esquinas sin pisar su interior.
pub(crate) fn bandas_esquina(radio: f32, paso: f32) -> Vec<(f32, f32, f32)> {
    let mut bandas = Vec::new();
    if radio <= 0.5 || paso <= 0.0 {
        return bandas;
    }
    let mut d = 0.0_f32;
    while d < radio {
        let sig = (d + paso).min(radio);
        let desde = radio - sig;
        let ancho = radio - (radio * radio - desde * desde).max(0.0).sqrt();
        if ancho > 0.05 {
            bandas.push((d, sig - d, ancho));
        }
        d = sig;
    }
    bandas
}

/// Pinta la sombra exterior de una caja redondeada fuera de su silueta: la
/// sombra propia se dibujaría antes del `backdrop_blur` y taparía el contenido
/// que este debe desenfocar.
pub fn pintar_sombra_caja_redondeada(
    window: &mut Window,
    caja: Bounds<Pixels>,
    radio: f32,
    sombras: &[BoxShadow],
) {
    let ancho = f32::from(caja.size.width);
    let alto = f32::from(caja.size.height);
    if ancho <= 0.5 || alto <= 0.5 || sombras.is_empty() {
        return;
    }
    let radio = radio.min(ancho / 2.0).min(alto / 2.0);
    let corners = Corners {
        top_left: gpui::px(radio),
        top_right: gpui::px(radio),
        bottom_right: gpui::px(radio),
        bottom_left: gpui::px(radio),
    };
    let halo = px(8.0) * 3.0;
    let region = caja.dilate(halo);
    let x0 = f32::from(region.origin.x);
    let y0 = f32::from(region.origin.y);
    let x1 = x0 + f32::from(region.size.width);
    let y1 = y0 + f32::from(region.size.height);
    let bx0 = f32::from(caja.origin.x);
    let by0 = f32::from(caja.origin.y);
    let bx1 = bx0 + ancho;
    let by1 = by0 + alto;
    let mut bandas: Vec<[f32; 4]> = vec![
        [x0, y0, x1 - x0, by0 - y0],
        [x0, by1, x1 - x0, y1 - by1],
        [x0, by0, bx0 - x0, by1 - by0],
        [bx1, by0, x1 - bx1, by1 - by0],
    ];
    for (d, alto, ancho) in bandas_esquina(radio, 1.0) {
        bandas.push([bx0, by0 + d, ancho, alto]);
        bandas.push([bx1 - ancho, by0 + d, ancho, alto]);
        bandas.push([bx0, by1 - d - alto, ancho, alto]);
        bandas.push([bx1 - ancho, by1 - d - alto, ancho, alto]);
    }
    for [x, y, w, h] in bandas {
        if w <= 0.0 || h <= 0.0 {
            continue;
        }
        let clip = ContentMask {
            bounds: Bounds::new(
                point(gpui::px(x), gpui::px(y)),
                size(gpui::px(w), gpui::px(h)),
            ),
        };
        window.with_content_mask(Some(clip), |window| {
            window.paint_drop_shadows(caja, corners, sombras);
        });
    }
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

/// Puntos del contorno de un botón relleno que pasa de la silueta pixelada
/// (`redondez = 0`) a un círculo (`redondez = 1`), en coordenadas locales.
///
/// La esquina se interpola entre sus 9 puntos de la escalera de píxeles y los
/// 9 del cuarto de círculo, así las esquinas pixeladas se transforman sin saltos.
pub(crate) fn puntos_forma_boton(
    ancho: f32,
    alto: f32,
    paso: f32,
    redondez: f32,
) -> Vec<(f32, f32)> {
    let t = redondez.clamp(0.0, 1.0);
    let paso = paso.min(ancho.min(alto) / 2.0).max(0.0);
    let mitad = paso / 2.0;
    let rx = ancho / 2.0;
    let ry = alto / 2.0;
    let mut esquina = Vec::with_capacity(9);
    for j in 0..=8 {
        let p = match j {
            0 => (0.0, paso),
            1 => (mitad / 2.0, paso),
            2 => (mitad, paso),
            3 => (mitad, paso - mitad / 2.0),
            4 => (mitad, mitad),
            5 => (mitad + mitad / 2.0, mitad),
            6 => (paso, mitad),
            7 => (paso, mitad / 2.0),
            _ => (paso, 0.0),
        };
        let angulo = (j as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
        let c = (rx * (1.0 - angulo.cos()), ry * (1.0 - angulo.sin()));
        esquina.push((p.0 + (c.0 - p.0) * t, p.1 + (c.1 - p.1) * t));
    }
    let mut puntos = Vec::with_capacity(36);
    for q in esquina.iter().rev() {
        puntos.push((ancho - q.0, q.1));
    }
    for q in &esquina {
        puntos.push((ancho - q.0, alto - q.1));
    }
    for q in esquina.iter().rev() {
        puntos.push((q.0, alto - q.1));
    }
    for q in &esquina {
        puntos.push((q.0, q.1));
    }
    puntos
}

/// Pinta la cara rellena con la forma que interpola escalera pixelada y círculo.
pub fn pintar_forma_boton(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    paso: f32,
    redondez: f32,
    color: Hsla,
) {
    let (paso, _, _) = medidas_pixeladas(window, paso, 1.0);
    let origen = origen_dispositivo(window, bounds.origin);
    let ancho = f32::from(bounds.size.width);
    let alto = f32::from(bounds.size.height);
    let puntos = puntos_forma_boton(ancho, alto, paso, redondez);
    let mut builder = PathBuilder::fill();
    for (i, &(x, y)) in puntos.iter().enumerate() {
        let p = point(origen.x + gpui::px(x), origen.y + gpui::px(y));
        if i == 0 {
            builder.move_to(p);
        } else {
            builder.line_to(p);
        }
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

/// Contorno de foco de un botón relleno siguiendo su forma animada.
pub fn pintar_contorno_forma(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    paso: f32,
    redondez: f32,
    grosor: Pixels,
    color: Hsla,
) {
    let (paso, _, _) = medidas_pixeladas(window, paso, 1.0);
    let origen = origen_dispositivo(window, bounds.origin);
    let inset = f32::from(grosor) * 0.5;
    let ancho = f32::from(bounds.size.width) - 2.0 * inset;
    let alto = f32::from(bounds.size.height) - 2.0 * inset;
    if ancho <= 0.0 || alto <= 0.0 {
        return;
    }
    let puntos = puntos_forma_boton(ancho, alto, paso, redondez);
    let mut builder = PathBuilder::stroke(grosor).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: f32::from(grosor),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    for (i, &(x, y)) in puntos.iter().enumerate() {
        let p = point(
            origen.x + gpui::px(inset + x),
            origen.y + gpui::px(inset + y),
        );
        if i == 0 {
            builder.move_to(p);
        } else {
            builder.line_to(p);
        }
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

/// Puntos del brillo superior: sigue el borde interior del botón desde la
/// diagonal de una esquina hasta la otra (recto en cuadrado, arqueado en círculo).
pub(crate) fn puntos_brillo_redondeado(
    ancho: f32,
    alto: f32,
    radio: f32,
    margen: f32,
) -> Vec<(f32, f32)> {
    let r = (radio - margen)
        .max(0.0)
        .min((ancho - 2.0 * margen).max(0.0) / 2.0)
        .min((alto - 2.0 * margen).max(0.0) / 2.0);
    if r <= 0.01 {
        return vec![(margen, margen), (ancho - margen, margen)];
    }
    const PASOS: usize = 8;
    let mut puntos = Vec::with_capacity(PASOS * 2 + 2);
    let (cx_izq, cx_der, cy) = (margen + r, ancho - margen - r, margen + r);
    for (centro_x, desde_grados) in [(cx_izq, 225.0_f32), (cx_der, 270.0_f32)] {
        for i in 0..=PASOS {
            let angulo = (desde_grados + 45.0 * i as f32 / PASOS as f32).to_radians();
            puntos.push((centro_x + r * angulo.cos(), cy + r * angulo.sin()));
        }
    }
    puntos
}

/// Pinta el brillo superior siguiendo la curva del botón redondeado.
pub fn pintar_brillo_redondeado(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    radio: Pixels,
    margen: Pixels,
    grosor: Pixels,
    color: Hsla,
) {
    let ancho = f32::from(bounds.size.width);
    let alto = f32::from(bounds.size.height);
    let puntos = puntos_brillo_redondeado(ancho, alto, f32::from(radio), f32::from(margen));
    let mut builder = PathBuilder::stroke(grosor).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: f32::from(grosor),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    for (i, &(x, y)) in puntos.iter().enumerate() {
        let p = point(
            bounds.origin.x + gpui::px(x),
            bounds.origin.y + gpui::px(y),
        );
        if i == 0 {
            builder.move_to(p);
        } else {
            builder.line_to(p);
        }
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

#[cfg(test)]
mod pruebas {
    use super::{
        bordes_marco, franjas_silueta, puntos_brillo_redondeado, puntos_forma_boton,
        rects_esquinas_fuera,
    };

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
    fn las_esquinas_fuera_cubren_solo_el_recorte() {
        let (paso, mitad, _) = crate::tema::medidas_pixeladas_en_escala(4.0, 1.0, 1.5);
        let ancho = 120.0;
        let alto = 120.0;
        let afuera = rects_esquinas_fuera(ancho, alto, paso, mitad);
        for &(x, y, w, h) in &afuera {
            assert!(x >= 0.0 && y >= 0.0);
            assert!(x + w <= ancho + 1e-3 && y + h <= alto + 1e-3);
        }
        // (0, 0) queda fuera de la silueta y el centro dentro.
        assert!(afuera.iter().any(|&(x, y, _, _)| x == 0.0 && y == 0.0));
        let centro_x = ancho / 2.0;
        let centro_y = alto / 2.0;
        assert!(!afuera.iter().any(|&(x, y, w, h)| {
            centro_x >= x && centro_x < x + w && centro_y >= y && centro_y < y + h
        }));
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

    #[test]
    fn la_forma_del_boton_morph_de_escalera_a_circulo() {
        let lado = 40.0;
        let paso = 4.0;
        let mitad = paso / 2.0;
        let cuadrado = puntos_forma_boton(lado, lado, paso, 0.0);
        // En t = 0 la esquina es la escalera de píxeles: nada por dentro de
        // (mitad, mitad) en la esquina superior izquierda.
        assert!(cuadrado.iter().all(|&(x, y)| x >= mitad - 1e-4 || y >= mitad - 1e-4));
        assert!(cuadrado.iter().any(|&(x, y)| x.abs() < 1e-4 && (y - paso).abs() < 1e-4));
        assert!(cuadrado.iter().any(|&(x, y)| (x - paso).abs() < 1e-4 && y.abs() < 1e-4));
        // En t = 1 todos los puntos están en la circunferencia.
        let circulo = puntos_forma_boton(lado, lado, paso, 1.0);
        for &(x, y) in &circulo {
            let radio = (x - lado / 2.0).hypot(y - lado / 2.0);
            assert!((radio - lado / 2.0).abs() < 1e-3, "radio {radio}");
        }
        // En todo el recorrido la forma cabe en la caja y no hay saltos.
        for t in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            for (x, y) in puntos_forma_boton(lado, lado, paso, t) {
                assert!(x >= -1e-4 && x <= lado + 1e-4);
                assert!(y >= -1e-4 && y <= lado + 1e-4);
            }
        }
        assert_eq!(puntos_forma_boton(lado, lado, paso, -1.0), cuadrado);
        assert_eq!(puntos_forma_boton(lado, lado, paso, 2.0), circulo);
    }

    #[test]
    fn el_brillo_sigue_la_curva_y_queda_dentro() {
        // Cuadrado redondeado: el centro del tramo es recto a `margen` del borde.
        let cuadrado = puntos_brillo_redondeado(40.0, 40.0, 4.0, 2.0);
        let max_y = cuadrado.iter().map(|&(_, y)| y).fold(0.0_f32, f32::max);
        let esperado = 2.0 + (4.0 - 2.0) * (1.0 - 0.5_f32.sqrt());
        assert!((max_y - esperado).abs() < 1e-3);
        assert!(cuadrado.iter().all(|&(x, y)| x >= 2.0 && x <= 38.0 && y >= 2.0));
        // Círculo: todos los puntos equidistan del centro (radio - margen).
        let circulo = puntos_brillo_redondeado(44.0, 44.0, 22.0, 2.0);
        for (x, y) in circulo {
            let radio = (x - 22.0).hypot(y - 22.0);
            assert!((radio - 20.0).abs() < 1e-3);
            assert!(y < 22.0);
        }
    }
}
