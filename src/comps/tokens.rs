//! Tokens de color, tipografía y medidas para los componentes GPUI.
//!
//! Los valores salen de [`crate::tema`]; aquí solo se traducen a `Hsla` de
//! GPUI y a constantes de estilo. No se fija ningún color propio.

use gpui::{BoxShadow, Hsla, Point, SharedString, rgba};

/// Medida de diseño (en unidades de M) escalada al zoom de interfaz vigente.
pub fn px(valor: f32) -> gpui::Pixels {
    gpui::px(crate::tema::escalar(valor))
}

/// Medida de diseño en `f32` ya escalada, para aritmética previa a `px`.
pub fn fu(valor: f32) -> f32 {
    crate::tema::escalar(valor)
}

/// Devuelve una medida lógica medida en pantalla a unidades de diseño.
pub fn a_diseno(valor: f32) -> f32 {
    valor / crate::tema::escala_ui()
}

#[allow(unused_imports)]
pub use crate::ui::tema::color;
#[allow(unused_imports)]
pub use crate::tema::{
    ALTO_BARRA_TITULO, ALTO_BOTON_MD, ALTO_BOTON_SM, ALTO_BOTON_TEXTO_COMPACTO, ALTO_BUSCADOR,
    ALTO_CAMPO, ALTO_CAMPO_COMPACTO, ALTO_INSIGNIA, ALTO_ISO,
    ALTO_ISO_CREDITOS, ALTO_SEEK, ALTO_TITULO_PARALLAX, ANCHO_CAMPO_PORCENTAJE,
    ANCHO_CARACTER_AVISO, ANCHO_CARACTER_TIEMPO, ANCHO_ISO, ANCHO_ISO_CREDITOS,
    ANCHO_TIEMPO_MINIMO, AUMENTO_BOTON_PLAY, AUMENTO_TITULO_PARALLAX, CAJA_ACCION_FILA,
    DESPLAZAMIENTO_SOMBRA_BOTON, ESPACIO_L, ESPACIO_M, ESPACIO_S, FAMILIA_FUENTE, FAMILIA_UI,
    GAP_TITULO_SUBTITULO, ICONO_L, ICONO_M, ICONO_S, INTERLINEADO_ETIQUETA_CASETE,
    INTERLINEADO_FILA, INTERLINEADO_TEXTO, INTERLINEADO_TITULO, LADO_BOTON_ICONO, LADO_BOTON_ICONO_GRANDE,
    LADO_BOTON_ICONO_PEQUENO, LADO_BOTON_QUITAR, LADO_PORTADA_LISTA,
    MARGEN_ICONO, MARGEN_ICONO_GRANDE, MARGEN_ICONO_PEQUENO, PADDING_BARRA_TITULO,
    RECORTE_BOTON, RECORTE_BOTON_GRANDE, RECORTE_MODAL,
    RELACION_ISO, RELLENO_BOTON_MD, RELLENO_BOTON_SM, SEPARACION_ICONO_TEXTO, TEXTO_BUSCADOR,
    TEXTO_KARAOKE, TEXTO_KARAOKE_ACTIVO, TEXTO_L, TEXTO_M, TEXTO_S, TEXTO_TITULO,
    TEXTO_TITULO_PARALLAX, alto_linea, alto_titulo_h4,
};
#[allow(unused_imports)]
pub use crate::tema::{
    ajustar_a_dispositivo, medidas_marco_en_escala, medidas_pixeladas_en_escala,
};

pub fn fondo() -> Hsla {
    color(crate::tema::fondo())
}

pub fn panel() -> Hsla {
    color(crate::tema::panel())
}

pub fn panel_alt() -> Hsla {
    color(crate::tema::panel_alt())
}

pub fn texto() -> Hsla {
    color(crate::tema::texto())
}

pub fn texto_tenue() -> Hsla {
    color(crate::tema::texto_tenue())
}

pub fn acento() -> Hsla {
    color(crate::tema::acento())
}

pub fn borde() -> Hsla {
    color(crate::tema::borde())
}

pub fn peligro() -> Hsla {
    color(crate::tema::peligro())
}

/// Fondo de hover de opciones y botones peligrosos: [`peligro`] al 10 %.
pub fn peligro_hover() -> Hsla {
    Hsla { a: 0.10, ..peligro() }
}

/// Rojo de los botones destructivos: el mismo del cerrar de ventana.
pub fn rojo_peligro() -> Hsla {
    color(crate::tema::ROJO_CERRAR_VENTANA)
}

/// Contenido blanco sobre [`rojo_peligro`].
pub fn sobre_rojo_peligro() -> Hsla {
    color(crate::tema::ICONO_CERRAR_HOVER)
}

pub fn sobre_acento() -> Hsla {
    color(crate::tema::sobre_acento())
}

/// Color opaco con alfa explícito (`0..=255`).
pub fn con_alfa(hex: u32, alfa: u8) -> Hsla {
    rgba((hex << 8) | u32::from(alfa)).into()
}

/// Mezcla RGB de dos colores `Hsla`. Interpolar H/S/L directamente atraviesa
/// tonos raros entre colores opuestos.
pub fn mezclar_hsla(desde: Hsla, hacia: Hsla, t: f32) -> Hsla {
    let a = desde.to_rgb();
    let b = hacia.to_rgb();
    let t = t.clamp(0.0, 1.0);
    let mezclar = |x: f32, y: f32| x + (y - x) * t;
    Hsla::from(gpui::Rgba {
        r: mezclar(a.r, b.r),
        g: mezclar(a.g, b.g),
        b: mezclar(a.b, b.b),
        a: mezclar(a.a, b.a),
    })
}

/// Panel del tema traslúcido con el alfa indicado.
pub fn panel_traslucido(alfa: u8) -> Hsla {
    con_alfa(crate::tema::panel(), alfa)
}

pub fn familia_ui() -> SharedString {
    FAMILIA_UI.into()
}

pub fn familia_titulo() -> SharedString {
    FAMILIA_FUENTE.into()
}

/// Duración del fundido del scroll y de las sombras.
pub const MS_SCROLL_SUAVE: u64 = 180;
/// Duración de la entrada y salida de menús y desplegables.
/// Duración del despliegue por máscara de menús, submenús y desplegables.
pub const MS_ANIMACION_MENU: u64 = 200;
/// Duración del fundido de cierre de menús y desplegables.
pub const MS_CIERRE_MENU: u64 = 120;
/// Margen para desmontar un menú al terminar su cierre.
pub const MS_MARGEN_CIERRE_MENU: u64 = 20;

/// Sombra común de menús contextuales, desplegables y menús de opciones.
pub fn sombra_menu() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: con_alfa(0x000000, 0x55),
        offset: Point::new(px(0.0), px(8.0)),
        blur_radius: px(20.0),
        spread_radius: px(0.0),
        inset: false,
    }]
}

/// Sombra de la barra flotante: negra y corta, más marcada en tema oscuro y
/// muy tenue en tema claro.
pub fn sombra_barra_reproductor(oscuro: bool) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: con_alfa(0x000000, if oscuro { 0x99 } else { 0x2e }),
        offset: Point::new(px(0.0), px(0.0)),
        blur_radius: px(8.0),
        spread_radius: px(0.0),
        inset: false,
    }]
}

/// Resplandor de la portada del álbum en curso (rejilla y detalle). Mantiene
/// el mismo alcance que antes pero concentra más intensidad junto al borde.
pub fn sombra_resplandor_album(acento: Hsla, intensidad: f32) -> Vec<BoxShadow> {
    let intensidad = intensidad.clamp(0.0, 1.0);
    vec![
        BoxShadow {
            color: Hsla {
                a: 0.65 * intensidad,
                ..acento
            },
            offset: Point::new(px(0.0), px(0.0)),
            blur_radius: px(4.0),
            spread_radius: px(0.0),
            inset: false,
        },
        BoxShadow {
            color: Hsla {
                a: 0.32 * intensidad,
                ..acento
            },
            offset: Point::new(px(0.0), px(0.0)),
            blur_radius: px(8.0),
            spread_radius: px(1.0),
            inset: false,
        },
    ]
}
/// Fundido de las sombras de scroll y de los degradados.
pub const MS_DEGRADADO: u64 = 220;
/// Alto de la sombra superior e inferior de cualquier scroll.
pub const ALTO_DEGRADADO_SCROLL: f32 = 40.0;
/// Píxeles que avanza el scroll por cada línea de la rueda.
pub const PASO_RUEDA: f32 = 40.0;
/// Margen para considerar que ya se llegó al final.
pub const TOLERANCIA_FIN_SCROLL: f32 = 1.5;
