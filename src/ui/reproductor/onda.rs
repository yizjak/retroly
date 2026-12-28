//! Monitor del grupo derecho de la barra: dos animaciones de onda que se
//! alternan con el indicador de tres puntos al pulsarlo.
//!
//! - `hilo_frecuenciador`: dos hilos (graves y agudos) con dinámica propia que
//!   se inclinan a su lado y se cruzan un poco.
//! - `onda_amplitud`: banda simétrica rellena que crece con la intensidad.
//!
//! En ambas, la intensidad es la envolvente animada que los pliega al pausar.

use std::sync::LazyLock;

use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, FillOptions, FillRule, Hsla, IntoElement, PathBuilder, PathStyle, Pixels,
    Point, Window, canvas, div, fill, point, px, size,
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
/// Puntos que se pintan por curva: 25 en la barra y 45 en la casetera (más
/// ancha). Evita dibujar los 48 bloques sobre 48 px.
const PUNTOS_BARRA: usize = 25;
const PUNTOS_CASETERA: usize = 45;
/// Resolución de la tabla de la curva relativa (`powf` una sola vez).
const PASOS_CURVA: usize = 256;

/// Ventana de Hann precalculada (cero en los extremos, máximo en el centro).
static VENTANA_HANN: LazyLock<[f32; BLOQUES_ONDA]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let t = i as f32 / (BLOQUES_ONDA - 1) as f32;
        0.5 - 0.5 * (std::f32::consts::TAU * t).cos()
    })
});

/// Tabla de `x.powf(CURVA_ONDA)` para no llamar a `powf` en cada bloque.
static CURVA_LUT: LazyLock<[f32; PASOS_CURVA + 1]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let x = i as f32 / PASOS_CURVA as f32;
        x.powf(CURVA_ONDA)
    })
});

/// Curva relativa con interpolación lineal sobre la tabla.
#[inline]
fn curva_relativa(x: f32) -> f32 {
    let pos = x.clamp(0.0, 1.0) * PASOS_CURVA as f32;
    let i = pos as usize;
    if i >= PASOS_CURVA {
        return 1.0;
    }
    let a = CURVA_LUT[i];
    a + (CURVA_LUT[i + 1] - a) * (pos - i as f32)
}

/// Suaviza entre vecinos y aplica la ventana de Hann (cero en los extremos,
/// máximo en el centro) y el techo común [`ALTURA_ONDA`].
fn suavizar_y_ventanear(base: &[f32; BLOQUES_ONDA]) -> [f32; BLOQUES_ONDA] {
    std::array::from_fn(|i| {
        let ventana = VENTANA_HANN[i];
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
        let magnitud = curva_relativa(pico.abs() / maximo);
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
        base[i] = curva_relativa(pico.abs() / maximo);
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

/// Cuántos puntos de la curva se pintan según el ancho útil del monitor.
fn puntos_dibujo(ancho_util: f32) -> usize {
    if ancho_util < 80.0 {
        PUNTOS_BARRA
    } else {
        PUNTOS_CASETERA
    }
}

/// Índice del bloque fuente que corresponde al punto `j` de `n`.
#[inline]
fn indice_muestra(j: usize, n: usize) -> usize {
    j * (BLOQUES_ONDA - 1) / (n - 1)
}

/// Polígono de la banda de amplitud (sin reservas intermedias).
fn poligono_amplitud(
    builder: &mut PathBuilder,
    perfil: &[f32; BLOQUES_ONDA],
    inicio_x: f32,
    ancho_util: f32,
    centro: f32,
    mitad: f32,
    n: usize,
) {
    let paso_x = ancho_util / (n - 1) as f32;
    for j in 0..n {
        let i = indice_muestra(j, n);
        let p = Point::new(
            px(inicio_x + j as f32 * paso_x),
            px(centro - perfil[i] * mitad),
        );
        if j == 0 {
            builder.move_to(p);
        } else {
            builder.line_to(p);
        }
    }
    for j in (0..n).rev() {
        let i = indice_muestra(j, n);
        builder.line_to(Point::new(
            px(inicio_x + j as f32 * paso_x),
            px(centro + perfil[i] * mitad),
        ));
    }
    builder.close();
}

/// Añade un hilo como cinta rellena de ancho constante con normal media por
/// vértice: evita el trazado de `PathBuilder::stroke` (tiny-skia) por frame.
#[allow(clippy::too_many_arguments)]
fn anadir_hilo(
    builder: &mut PathBuilder,
    perfil: &[f32; BLOQUES_ONDA],
    inicio_x: f32,
    ancho_util: f32,
    centro: f32,
    mitad: f32,
    grosor: f32,
    n: usize,
) {
    let mut ys = [0.0f32; PUNTOS_CASETERA];
    for j in 0..n {
        ys[j] = centro - perfil[indice_muestra(j, n)] * mitad;
    }
    let mitad_grosor = grosor * 0.5;
    let paso_x = ancho_util / (n - 1) as f32;
    let mut nxs = [0.0f32; PUNTOS_CASETERA];
    let mut nys = [0.0f32; PUNTOS_CASETERA];
    for j in 0..n {
        let dx = if j == 0 || j + 1 == n {
            paso_x
        } else {
            2.0 * paso_x
        };
        let dy = if j == 0 {
            ys[1] - ys[0]
        } else if j + 1 == n {
            ys[n - 1] - ys[n - 2]
        } else {
            ys[j + 1] - ys[j - 1]
        };
        let inv = mitad_grosor / (dx * dx + dy * dy).sqrt();
        nxs[j] = -dy * inv;
        nys[j] = dx * inv;
    }
    for j in 0..n {
        let x = inicio_x + j as f32 * paso_x;
        let p = Point::new(px(x + nxs[j]), px(ys[j] + nys[j]));
        if j == 0 {
            builder.move_to(p);
        } else {
            builder.line_to(p);
        }
    }
    for j in (0..n).rev() {
        let x = inicio_x + j as f32 * paso_x;
        builder.line_to(Point::new(px(x - nxs[j]), px(ys[j] - nys[j])));
    }
    builder.close();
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
    let n = puntos_dibujo(ancho_util);

    // Sin línea base: al estar calmados, los dos hilos plegados sobre el
    // centro forman por sí solos la línea central. Cada hilo llega a su
    // altura máxima con el signo a favor e invade un poco el otro lado con el
    // signo en contra, así se cruzan sin mezclarse del todo. Ambos van en un
    // solo relleno `NonZero` para una única ruta por frame.
    let mut builder = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
        fill_rule: FillRule::NonZero,
    }));
    anadir_hilo(
        &mut builder,
        perfil_graves,
        inicio_x,
        ancho_util,
        centro,
        mitad,
        grosor_hilo,
        n,
    );
    anadir_hilo(
        &mut builder,
        perfil_agudos,
        inicio_x,
        ancho_util,
        centro,
        mitad,
        grosor_hilo,
        n,
    );
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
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
    let n = puntos_dibujo(ancho_util);

    // Línea base como en el monitor original.
    let base = Bounds::new(
        point(px(x0), px(centro - grosor * 0.5)),
        size(px(ancho), px(grosor)),
    );
    window.paint_quad(fill(base, color));

    // Banda simétrica rellena: borde superior izquierda→derecha y vuelta abajo.
    let mut builder = PathBuilder::fill();
    poligono_amplitud(
        &mut builder,
        perfil,
        inicio_x,
        ancho_util,
        centro,
        mitad,
        n,
    );
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
    pintar_puntos(window, inicio_x, x0 + ancho - radio, centro, radio, color);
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
    use super::{
        BLOQUES_ONDA, curva_relativa, hilo_inclinado, perfil_amplitud, perfil_onda,
    };
    use crate::tema::{ALTURA_ONDA, CURVA_ONDA, SESGO_ONDA};

    #[test]
    fn la_tabla_aproxima_la_curva() {
        for i in 0..=64 {
            let x = i as f32 / 64.0;
            let exacto = x.powf(CURVA_ONDA);
            assert!((curva_relativa(x) - exacto).abs() < 1e-3);
        }
        assert_eq!(curva_relativa(0.0), 0.0);
        assert_eq!(curva_relativa(1.0), 1.0);
    }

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
