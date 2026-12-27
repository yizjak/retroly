//! Monitor del grupo derecho de la barra: dos animaciones de onda que se
//! alternan con el indicador de tres puntos al pulsarlo.
//!
//! - `hilo_frecuenciador`: dos hilos (graves y agudos) con dinámica propia que
//!   se inclinan a su lado y se cruzan un poco.
//! - `onda_amplitud`: banda simétrica rellena que crece con la intensidad.
//!
//! En ambas, la intensidad es la envolvente animada que los pliega al pausar.

use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Hsla, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Pixels,
    Point, StrokeOptions, Window, canvas, div, fill, point, px, size,
};

use crate::comps::tokens::{fu, px as px_diseno};
use crate::play::motor::{BLOQUES_ONDA, OndaBarra};
use crate::tema::{
    ALTURA_ONDA, ALTO_ONDA_BARRA, CURVA_ONDA, GROSOR_HILO_ONDA, PISO_ONDA,
    RADIO_PUNTO_ONDA, SESGO_ONDA,
};

/// Opacidad del monitor completamente plegado: el acento se atenúa en pausa y
/// recupera su color pleno al sonar, con la misma envolvente que la amplitud.
const OPACIDAD_PAUSA: f32 = 0.4;
/// Opacidad de pausa sobre la caja de hover, para que el acento no se pierda
/// contra el fondo del hover.
const OPACIDAD_PAUSA_HOVER: f32 = 0.9;

/// Suaviza entre vecinos y aplica la ventana de Hann (cero en los extremos,
/// máximo en el centro) y el techo común [`ALTURA_ONDA`].
fn suavizar_y_ventanear(base: &[f32; BLOQUES_ONDA]) -> [f32; BLOQUES_ONDA] {
    std::array::from_fn(|i| {
        let t = i as f32 / (BLOQUES_ONDA - 1) as f32;
        let ventana = 0.5 - 0.5 * (std::f32::consts::TAU * t).cos();
        let suave = if i == 0 || i == BLOQUES_ONDA - 1 {
            base[i]
        } else {
            (base[i - 1] + 2.0 * base[i] + base[i + 1]) * 0.25
        };
        suave * ventana * ALTURA_ONDA
    })
}

/// Perfil con signo de cada bloque (`hilo_frecuenciador`): muestra dominante
/// relativa al máximo absoluto de la ventana (con piso para no amplificar el
/// silencio), realzada con una curva y conservando su signo.
pub(crate) fn perfil_onda(picos: &[f32; BLOQUES_ONDA]) -> [f32; BLOQUES_ONDA] {
    let maximo = picos
        .iter()
        .map(|pico| pico.abs())
        .fold(0.0f32, f32::max)
        .max(PISO_ONDA);
    let mut base = [0.0f32; BLOQUES_ONDA];
    for (i, pico) in picos.iter().enumerate() {
        let magnitud = (pico.abs() / maximo).clamp(0.0, 1.0).powf(CURVA_ONDA);
        base[i] = if *pico < 0.0 { -magnitud } else { magnitud };
    }
    suavizar_y_ventanear(&base)
}

/// Perfil sin signo de cada bloque (`onda_amplitud`): magnitud relativa al
/// máximo de la ventana, realzada con la misma curva.
pub(crate) fn perfil_amplitud(picos: &[f32; BLOQUES_ONDA]) -> [f32; BLOQUES_ONDA] {
    let maximo = picos
        .iter()
        .map(|pico| pico.abs())
        .fold(0.0f32, f32::max)
        .max(PISO_ONDA);
    let mut base = [0.0f32; BLOQUES_ONDA];
    for (i, pico) in picos.iter().enumerate() {
        base[i] = (pico.abs() / maximo).clamp(0.0, 1.0).powf(CURVA_ONDA);
    }
    suavizar_y_ventanear(&base)
}

/// Inclina el perfil hacia su lado (`lado`: `1.0` arriba para graves, `-1.0`
/// abajo para agudos) sin dejar de cruzarlo: con el signo a favor alcanza su
/// altura máxima y con el signo en contra invade el otro lado un
/// `1 - 2 * SESGO_ONDA`, nunca una franja plana en el centro.
pub(crate) fn hilo_inclinado(perfil: f32, lado: f32) -> f32 {
    let a_favor = perfil * lado;
    lado * (SESGO_ONDA * perfil.abs() + (1.0 - SESGO_ONDA) * a_favor)
}

fn marco_onda(
    ancho: f32,
    animando: bool,
    pintar: impl Fn(&mut Window, Bounds<Pixels>) + 'static,
) -> AnyElement {
    div()
        .flex_shrink_0()
        .w(px_diseno(ancho))
        .h(px_diseno(ALTO_ONDA_BARRA))
        .child(
            canvas(
                move |_, window, _| {
                    if animando {
                        window.request_animation_frame();
                    }
                },
                move |bounds, _, window, _| pintar(window, bounds),
            )
            .size_full(),
        )
        .into_any_element()
}

/// Monitor de dos hilos (`hilo_frecuenciador`). `intensidad` (`0.0..=1.0`)
/// pliega los hilos hacia el centro; el color es siempre el acento opaco
/// recibido. `animando` pide el siguiente frame mientras la envolvente aún no
/// ha asentado.
pub(crate) fn indicador_onda(
    onda: OndaBarra,
    color: Hsla,
    intensidad: f32,
    animando: bool,
    en_hover: bool,
    ancho: f32,
) -> AnyElement {
    let intensidad = intensidad.clamp(0.0, 1.0);
    let alfa_pausa = if en_hover {
        OPACIDAD_PAUSA_HOVER
    } else {
        OPACIDAD_PAUSA
    };
    let color = color.opacity(alfa_pausa + (1.0 - alfa_pausa) * intensidad);
    let perfil_graves =
        perfil_onda(&onda.graves).map(|perfil| hilo_inclinado(perfil, 1.0) * intensidad);
    let perfil_agudos =
        perfil_onda(&onda.agudos).map(|perfil| hilo_inclinado(perfil, -1.0) * intensidad);
    let grosor_hilo = fu(GROSOR_HILO_ONDA);
    let radio = fu(RADIO_PUNTO_ONDA);
    marco_onda(ancho, animando, move |window, bounds| {
        pintar_onda(
            window,
            bounds,
            &perfil_graves,
            &perfil_agudos,
            color,
            grosor_hilo,
            radio,
        );
    })
}

/// Monitor de banda rellena (`onda_amplitud`) a partir del pico combinado de
/// ambas bandas.
pub(crate) fn indicador_onda_amplitud(
    onda: OndaBarra,
    color: Hsla,
    intensidad: f32,
    animando: bool,
    en_hover: bool,
    ancho: f32,
) -> AnyElement {
    let intensidad = intensidad.clamp(0.0, 1.0);
    let alfa_pausa = if en_hover {
        OPACIDAD_PAUSA_HOVER
    } else {
        OPACIDAD_PAUSA
    };
    let color = color.opacity(alfa_pausa + (1.0 - alfa_pausa) * intensidad);
    let picos: [f32; BLOQUES_ONDA] =
        std::array::from_fn(|i| onda.graves[i].abs().max(onda.agudos[i].abs()));
    let perfil = perfil_amplitud(&picos).map(|valor| valor * intensidad);
    let grosor = fu(GROSOR_HILO_ONDA);
    let radio = fu(RADIO_PUNTO_ONDA);
    marco_onda(ancho, animando, move |window, bounds| {
        pintar_amplitud(window, bounds, &perfil, color, grosor, radio);
    })
}

#[allow(clippy::too_many_arguments)]
fn pintar_onda(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    perfil_graves: &[f32; BLOQUES_ONDA],
    perfil_agudos: &[f32; BLOQUES_ONDA],
    color: Hsla,
    grosor_hilo: f32,
    radio: f32,
) {
    let ancho = f32::from(bounds.size.width);
    let alto = f32::from(bounds.size.height);
    if ancho <= 0.0 || alto <= 0.0 {
        return;
    }
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let centro = y0 + alto * 0.5;
    let mitad = ((alto - radio * 2.0) * 0.5).max(0.0);
    let inicio_x = x0 + radio;
    let ancho_util = (ancho - radio * 2.0).max(0.0);

    // Sin línea base: al estar calmados, los dos hilos plegados sobre el
    // centro forman por sí solos la línea central. Cada hilo llega a su
    // altura máxima con el signo a favor e invade un poco el otro lado con el
    // signo en contra, así se cruzan sin mezclarse del todo.
    pintar_hilo(
        window,
        perfil_graves,
        inicio_x,
        ancho_util,
        centro,
        mitad,
        grosor_hilo,
        color,
    );
    pintar_hilo(
        window,
        perfil_agudos,
        inicio_x,
        ancho_util,
        centro,
        mitad,
        grosor_hilo,
        color,
    );
    pintar_puntos(window, inicio_x, x0 + ancho - radio, centro, radio, color);
}

#[allow(clippy::too_many_arguments)]
fn pintar_amplitud(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    perfil: &[f32; BLOQUES_ONDA],
    color: Hsla,
    grosor: f32,
    radio: f32,
) {
    let ancho = f32::from(bounds.size.width);
    let alto = f32::from(bounds.size.height);
    if ancho <= 0.0 || alto <= 0.0 {
        return;
    }
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let centro = y0 + alto * 0.5;
    let mitad = ((alto - radio * 2.0) * 0.5).max(0.0);
    let inicio_x = x0 + radio;
    let ancho_util = (ancho - radio * 2.0).max(0.0);

    // Línea base como en el monitor original.
    let base = Bounds::new(
        point(px(x0), px(centro - grosor * 0.5)),
        size(px(ancho), px(grosor)),
    );
    window.paint_quad(fill(base, color));

    // Banda simétrica rellena: borde superior izquierda→derecha y vuelta abajo.
    let puntos: Vec<(f32, f32)> = perfil
        .iter()
        .enumerate()
        .map(|(i, &amplitud)| {
            let t = i as f32 / (BLOQUES_ONDA - 1) as f32;
            (inicio_x + t * ancho_util, centro - amplitud * mitad)
        })
        .collect();
    let mut builder = PathBuilder::fill();
    for (i, &(x, y)) in puntos.iter().enumerate() {
        let p = Point::new(px(x), px(y));
        if i == 0 {
            builder.move_to(p);
        } else {
            builder.line_to(p);
        }
    }
    for &(x, y) in puntos.iter().rev() {
        builder.line_to(Point::new(px(x), px(centro + (centro - y))));
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
    pintar_puntos(window, inicio_x, x0 + ancho - radio, centro, radio, color);
}

fn pintar_hilo(
    window: &mut Window,
    perfil: &[f32; BLOQUES_ONDA],
    inicio_x: f32,
    ancho_util: f32,
    centro: f32,
    mitad: f32,
    grosor: f32,
    color: Hsla,
) {
    let mut builder = PathBuilder::stroke(px(grosor)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: grosor,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    for (i, &amplitud) in perfil.iter().enumerate() {
        let t = i as f32 / (BLOQUES_ONDA - 1) as f32;
        let p = Point::new(
            px(inicio_x + t * ancho_util),
            px(centro - amplitud * mitad),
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

fn pintar_puntos(
    window: &mut Window,
    x_izq: f32,
    x_der: f32,
    centro: f32,
    radio: f32,
    color: Hsla,
) {
    for x in [x_izq, x_der] {
        let punto = Bounds::new(
            point(px(x - radio), px(centro - radio)),
            size(px(radio * 2.0), px(radio * 2.0)),
        );
        window.paint_quad(fill(punto, color).corner_radii(px(radio)));
    }
}

#[cfg(test)]
mod pruebas {
    use super::{BLOQUES_ONDA, hilo_inclinado, perfil_amplitud, perfil_onda};
    use crate::tema::{ALTURA_ONDA, SESGO_ONDA};

    #[test]
    fn cada_hilo_alcanza_su_maximo_y_cruza_solo_un_poco() {
        let invasion = 1.0 - 2.0 * SESGO_ONDA;
        for lado in [1.0f32, -1.0] {
            // Con el signo a favor llega a su altura máxima.
            assert!((hilo_inclinado(0.8 * lado, lado) - 0.8 * lado).abs() < 1e-6);
            // Con el signo en contra cruza al otro lado sin llegar al máximo.
            let cruzado = hilo_inclinado(-0.8 * lado, lado);
            assert!(cruzado * lado < 0.0);
            assert!((cruzado * lado + 0.8 * invasion).abs() < 1e-6);
            assert!(cruzado.abs() < 0.8);
            // Cerca del perfil también cruza: no hay franja plana en el centro.
            assert!(hilo_inclinado(-0.05 * lado, lado) * lado < 0.0);
        }
        assert!(hilo_inclinado(0.0, 1.0).abs() < 1e-6);
    }

    #[test]
    fn el_perfil_muere_en_los_extremos_y_crece_al_centro() {
        let perfil = perfil_onda(&[0.5; BLOQUES_ONDA]);
        assert!(perfil[0].abs() < 1e-6);
        assert!(perfil[BLOQUES_ONDA - 1].abs() < 1e-6);
        assert!((perfil[BLOQUES_ONDA / 2 - 1] - ALTURA_ONDA).abs() < 0.02);
        assert!((perfil[BLOQUES_ONDA / 2] - ALTURA_ONDA).abs() < 0.02);
        for i in 1..=BLOQUES_ONDA / 2 - 1 {
            assert!(perfil[i] >= perfil[i - 1]);
        }
    }

    #[test]
    fn el_silencio_queda_plano_y_el_perfil_se_acota() {
        assert!(perfil_onda(&[0.0; BLOQUES_ONDA]).iter().all(|&v| v == 0.0));
        for paso in [0.01, 0.25, 0.7, 1.0, 10.0] {
            let perfil = perfil_onda(&[paso; BLOQUES_ONDA]);
            assert!(
                perfil
                    .iter()
                    .all(|&v| (-ALTURA_ONDA - 1e-5..=ALTURA_ONDA + 1e-5).contains(&v))
            );
        }
    }

    #[test]
    fn el_perfil_de_amplitud_es_positivo_y_acotado() {
        assert!(
            perfil_amplitud(&[0.0; BLOQUES_ONDA])
                .iter()
                .all(|&v| v == 0.0)
        );
        for picos in [[0.5; BLOQUES_ONDA], [-0.9; BLOQUES_ONDA]] {
            let perfil = perfil_amplitud(&picos);
            assert!(perfil[0].abs() < 1e-6);
            assert!(perfil[BLOQUES_ONDA - 1].abs() < 1e-6);
            assert!(
                perfil
                    .iter()
                    .all(|&v| (0.0..=ALTURA_ONDA + 1e-5).contains(&v))
            );
        }
    }

    #[test]
    fn el_perfil_conserva_el_signo_para_que_los_hilos_se_crucen() {
        let positivos = perfil_onda(&[0.6; BLOQUES_ONDA]);
        let negativos = perfil_onda(&[-0.6; BLOQUES_ONDA]);
        for i in 0..BLOQUES_ONDA {
            assert!((positivos[i] + negativos[i]).abs() < 1e-6);
        }
        assert!(negativos[BLOQUES_ONDA / 2] < -ALTURA_ONDA + 0.02);
    }

    #[test]
    fn el_perfil_no_depende_del_volumen_de_la_pista() {
        let mut picos = [0.9f32; BLOQUES_ONDA];
        for i in 10..16 {
            picos[i] = 0.25;
        }
        let fuerte = perfil_onda(&picos);
        let suave = perfil_onda(&picos.map(|pico| pico * 0.2));
        for i in 0..BLOQUES_ONDA {
            assert!((fuerte[i] - suave[i]).abs() < 1e-5);
        }
    }

    #[test]
    fn los_valles_se_notan_con_la_musica_al_maximo() {
        let mut picos = [0.9f32; BLOQUES_ONDA];
        for i in 18..24 {
            picos[i] = 0.15;
        }
        let perfil = perfil_onda(&picos);
        // En el centro de la ventana (índice 20) el valle se hunde frente a
        // un bloque lleno a la misma altura de ventana (índice 10 y 36).
        assert!(perfil[20] < perfil[10] * 0.5);
        assert!(perfil[20] < perfil[36] * 0.5);
    }
}
