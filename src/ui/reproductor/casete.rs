//! Casete 2.5D y casetera para la vista inmersiva.

use crate::tema::{
    FAMILIA_FUENTE, ICONO_L, INTERLINEADO_ETIQUETA_CASETE, INTERLINEADO_TEXTO, TEXTO_L,
    TEXTO_M, alto_linea,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, BoxShadow, Corners, DevicePixels,
    FontWeight, Hsla, IntoElement, Point, RenderImage, SvgSize, Transformation, canvas, div,
    ease_out_quint, fill, img, linear_color_stop, linear_gradient, point, radians, size, svg,
};
use crate::comps::tokens::{a_diseno, con_alfa, px};
use std::f32::consts::TAU;

use crate::comps::tokens::mezclar_hsla;
use crate::ui::caratulas::{animacion_fundido, id_fundido};
use crate::ui::tema::color;
use crate::recursos::{
    RUTA_CASETE_ATRAS, RUTA_CASETE_BOBINA, RUTA_CASETE_CINTA, RUTA_CASETE_FRENTE,
    RUTA_CASETE_MEDIO1, RUTA_CASETE_MEDIO2, RUTA_ICONO_CURVAS, RUTA_PUNTEADO, SVG_CASETE_MEDIO1,
    SVG_CASETE_MEDIO2,
};
/// Dimensiones canónicas del casete.
const ANCHO: f32 = 890.0;
const ALTO: f32 = 564.0;

const CENTRO_IZQ_X: f32 = 254.891;
const CENTRO_DER_X: f32 = 635.109;
const CENTRO_Y: f32 = 262.957;

const BOBINA_LADO: f32 = 111.06;

const RADIO_HUB: f32 = 50.0;
const RADIO_LLENADO_MAX: f32 = 210.0;
const DURACION_TOPE: f32 = 210.0;

const CINTA_ANCHO: f32 = 816.27;
const CINTA_ALTO: f32 = 322.747;
const CINTA_MARGEN_ABAJO: f32 = 12.0;

/// Parallax máximo por capa, en píxeles de pantalla.
const MAX_PARALLAX: f32 = 10.0;

/// Margen de la zona fantasma alrededor del casete.
pub(crate) const ZONA_FANTASMA: f32 = 20.0;
/// Duración del retorno suave al estado normal.
pub(crate) const MS_ASENTAR: u64 = 280;
/// Constante de tiempo del suavizado mientras el puntero está en la zona.
pub(crate) const TAU_SUAVIZADO: f32 = 0.070;
/// Diferencia por debajo de la cual la inclinación se da por asentada.
pub(crate) const EPS_ASENTADO: f32 = 0.0015;
/// Inclinación máxima, en grados, aplicada como sesgo.
const MAX_INCLINACION: f32 = 1.6;
/// Giro máximo alrededor del eje Z, en grados.
const MAX_ROTACION: f32 = 0.35;
/// Cuánto crece el casete al acercarse (el «empujón» en Z).
const MAX_ESCALA: f32 = 0.022;
/// Desplazamiento máximo, en píxeles, hacia el puntero.
const MAX_DESPLAZAMIENTO: f32 = 3.0;

/// Cruz retro del brillo: largo como fracción del lado menor del casete.
const CRUZ_LARGO: f32 = 0.22;
/// Grosor de cada barra como fracción de su largo.
const CRUZ_GROSOR: f32 = 0.080;
/// Alfa en el centro de cada barra; las puntas caen a transparente.
const CRUZ_ALFA: f32 = 0.10;
/// Alfa del núcleo central.
const CRUZ_ALFA_NUCLEO: f32 = 0.10;
/// Alfa de cada anillo del halo del destello.
const CRUZ_ALFA_HALO: f32 = 0.025;
/// Anillos concéntricos del halo.
const CRUZ_HALO_CAPAS: u32 = 4;

/// Velocidad de giro de las bobinas: 12 vueltas en 3:30.
pub(crate) const GIRO_VUELTAS_POR_SEGUNDO: f32 = 12.0 / DURACION_TOPE;
const DIRECCION_GIRO: f32 = -1.0;

const ETIQUETA_TOP: f32 = 35.0;
const ETIQUETA_LEFT: f32 = 40.0;
const ETIQUETA_CARATULA: f32 = 70.0;
const ETIQUETA_MARGEN_DERECHO: f32 = ETIQUETA_LEFT;
const ETIQUETA_TITULO_PADDING: f32 = 10.0;
const ETIQUETA_ALFA: u8 = 180;

/// Centro del rótulo `RETROLY` impreso en el frente del casete, en
/// coordenadas de diseño (donde estaba en `frente.png`).
const MARCA_CASETE_X: f32 = 447.5;
const MARCA_CASETE_Y: f32 = 375.0;
/// Tamaño base del rótulo `RETROLY` (algo más de la mitad del alto de la
/// etiqueta), en coordenadas de diseño; se escala con el casete mediante `s`.
const MARCA_CASETE_TAMANO: f32 = ETIQUETA_CARATULA * 0.7;
/// Desplazamiento de la sombra del rótulo, en coordenadas de diseño.
const MARCA_SOMBRA: f32 = 2.0;

const CENTRO_CARRETE: f32 = 8.0 / 64.0;
const CRECIMIENTO_CARRETE: f32 = 0.35;
const LADO_ANILLO_CARRETE: f32 = 58.0 / 64.0;
const GROSOR_ANILLO_PAUSA: f32 = 2.0;
const GROSOR_ANILLO_SONANDO: f32 = 6.0;
const OPACIDAD_CARRETE_BASE: f32 = 0.4;
/// Duración del latido del carrete (punto, anillo y color).
const MS_LATIDO_CARRETE: u64 = 280;

const NIVEL_PISO_DB: f32 = -45.0;
const NIVEL_TECHO_DB: f32 = -3.0;
const ALFA_VIDRIO_CASETERA_BASE: u8 = 160;
const ALFA_VIDRIO_CASETERA: u8 = 210;
/// Radio del panel de la casetera.
pub(crate) const RADIO_CASETERA: f32 = 16.0;
const RELLENO_RELATIVO: f32 = 0.08;
const RELLENO_MIN: f32 = 14.0;
const RELLENO_MAX: f32 = 36.0;
const RELLENO_HORIZONTAL: f32 = 1.5;

/// Placas apiladas (ruta, ancho, alto, offset x/y, profundidad).
const CAPAS: [(&str, f32, f32, f32, f32, f32); 4] = [
    (RUTA_CASETE_ATRAS, 890.0, 565.0, 0.0, 0.753, 0.15),
    (RUTA_CASETE_MEDIO1, 893.0, 577.0, 0.0, 5.713, 0.30),
    (RUTA_CASETE_MEDIO2, 905.0, 576.0, 7.531, 7.05, 0.70),
    (RUTA_CASETE_FRENTE, 890.0, 564.0, 0.0, 0.0, 1.0),
];

/// Inclinación suavizada del casete.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Inclinacion {
    pub x: f32,
    pub y: f32,
    pub cercania: f32,
}

/// Datos de la etiqueta pegada al casete.
pub(crate) struct EtiquetaCasete<'a> {
    pub caratula: Option<&'a PathBuf>,
    pub artista: String,
    pub titulo: String,
    pub album: String,
    pub acento: Hsla,
    pub texto: Hsla,
}

/// Relleno vertical de la casetera para un casete dado.
pub(crate) fn relleno_casetera(alto_casete: f32) -> f32 {
    (alto_casete * RELLENO_RELATIVO).clamp(RELLENO_MIN, RELLENO_MAX)
}

pub(crate) fn relleno_horizontal_casetera(alto_casete: f32) -> f32 {
    relleno_casetera(alto_casete) * RELLENO_HORIZONTAL
}

/// Intensidad del vúmetro a partir del nivel RMS.
pub(crate) fn intensidad_vu(nivel: f32) -> f32 {
    if !(nivel > 0.0) {
        return 0.0;
    }
    let db = 20.0 * nivel.log10();
    ((db - NIVEL_PISO_DB) / (NIVEL_TECHO_DB - NIVEL_PISO_DB)).clamp(0.0, 1.0)
}

/// Resplandor del vúmetro con el acento de la paleta.
pub(crate) fn sombra_audio(intensidad: f32, acento: Hsla) -> Vec<BoxShadow> {
    let intensidad = intensidad.clamp(0.0, 1.0);
    if intensidad <= 0.0 {
        return Vec::new();
    }
    vec![
        BoxShadow {
            color: Hsla {
                a: 0.50 * intensidad,
                ..acento
            },
            offset: point(px(0.0), px(5.0)),
            blur_radius: px(15.0),
            spread_radius: px(1.0),
            inset: false,
        },
        BoxShadow {
            color: Hsla {
                a: 0.30 * intensidad,
                ..acento
            },
            offset: point(px(0.0), px(10.0)),
            blur_radius: px(30.0),
            spread_radius: px(6.0),
            inset: false,
        },
    ]
}

/// Inclinación objetivo a partir del rectángulo del casete y el puntero.
///
/// `x`/`y` van de -1 a 1 dentro del casete y `cercania` cae de 1 a 0 en la zona fantasma de
/// `ZONA_FANTASMA` píxeles que lo rodea.
pub(crate) fn inclinacion_desde_puntero(
    rect: Bounds<gpui::Pixels>,
    posicion: Point<gpui::Pixels>,
) -> Inclinacion {
    let ancho = f32::from(rect.size.width);
    let alto = f32::from(rect.size.height);
    if ancho <= 0.0 || alto <= 0.0 {
        return Inclinacion::default();
    }
    let centro = rect.center();
    let mitad_ancho = ancho * 0.5;
    let mitad_alto = alto * 0.5;
    let dx = f32::from(posicion.x) - f32::from(centro.x);
    let dy = f32::from(posicion.y) - f32::from(centro.y);
    let x = (dx / mitad_ancho).clamp(-1.0, 1.0);
    let y = (dy / mitad_alto).clamp(-1.0, 1.0);
    let fuera_x = (dx.abs() - mitad_ancho).max(0.0);
    let fuera_y = (dy.abs() - mitad_alto).max(0.0);
    let distancia = (fuera_x * fuera_x + fuera_y * fuera_y).sqrt();
    let cercania = (1.0 - distancia / crate::tema::escalar(ZONA_FANTASMA)).clamp(0.0, 1.0);
    Inclinacion { x, y, cercania }
}

fn parallax(profundidad: f32, inclinacion: Inclinacion) -> (f32, f32) {
    let fuerza = inclinacion.cercania.clamp(0.0, 1.0);
    // 0 (atrás) → -1, 1 (frente) → +1: el interior se mueve al revés que el frente.
    let factor = profundidad * 2.0 - 1.0;
    (
        -inclinacion.x * fuerza * MAX_PARALLAX * factor,
        -inclinacion.y * fuerza * MAX_PARALLAX * factor,
    )
}

/// Transformación afín de la caja del casete (traslación, escala, sesgo y giro)
/// para recolocar y escalar cada capa sin transformar el bitmap.
#[derive(Debug, Clone, Copy)]
struct Caja {
    origen_x: f32,
    origen_y: f32,
    escala: f32,
    tx: f32,
    ty: f32,
    rotacion: f32,
    skew_x: f32,
    skew_y: f32,
}

impl Caja {
    fn nueva(ancho: f32, alto: f32, inclinacion: Inclinacion) -> Self {
        let fuerza = inclinacion.cercania.clamp(0.0, 1.0);
        let nx = inclinacion.x * fuerza;
        let ny = inclinacion.y * fuerza;
        Self {
            origen_x: ancho * 0.5,
            origen_y: alto * 0.65,
            escala: 1.0 + MAX_ESCALA * fuerza,
            tx: -nx * MAX_DESPLAZAMIENTO,
            ty: -ny * MAX_DESPLAZAMIENTO * 0.75,
            rotacion: (nx * MAX_ROTACION).to_radians(),
            skew_x: (ny * MAX_INCLINACION).to_radians(),
            skew_y: (-nx * MAX_INCLINACION).to_radians(),
        }
    }

    /// Sesgo → giro → escala → traslación, alrededor del origen.
    fn punto(&self, x: f32, y: f32) -> (f32, f32) {
        let dx = x - self.origen_x;
        let dy = y - self.origen_y;
        let sesgada_x = dx + self.skew_x.tan() * dy;
        let sesgada_y = dy + self.skew_y.tan() * dx;
        let rotada_x = sesgada_x * self.rotacion.cos() - sesgada_y * self.rotacion.sin();
        let rotada_y = sesgada_x * self.rotacion.sin() + sesgada_y * self.rotacion.cos();
        (
            self.origen_x + self.tx + rotada_x * self.escala,
            self.origen_y + self.ty + rotada_y * self.escala,
        )
    }

    fn caja(
        &self,
        centro_x: f32,
        centro_y: f32,
        ancho: f32,
        alto: f32,
    ) -> (f32, f32, f32, f32) {
        let (x, y) = self.punto(centro_x, centro_y);
        let ancho = ancho * self.escala;
        let alto = alto * self.escala;
        (x - ancho * 0.5, y - alto * 0.5, ancho, alto)
    }
}

fn placa(
    capa: &(&str, f32, f32, f32, f32, f32),
    s: f32,
    inclinacion: Inclinacion,
    caja: Caja,
    opacidad: f32,
) -> AnyElement {
    let (ruta, ancho, alto, off_x, off_y, profundidad) = *capa;
    let (dx, dy) = parallax(profundidad, inclinacion);
    let (left, top, ancho, alto) = caja.caja(
        (-off_x + ancho * 0.5) * s + dx,
        (-off_y + alto * 0.5) * s + dy,
        ancho * s,
        alto * s,
    );
    img(ruta)
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(ancho))
        .h(px(alto))
        .opacity(opacidad)
        .into_any_element()
}

/// Ancho natural de las placas SVG (`medio1`, `medio2` y `cinta`).
const MEDIO1_ANCHO: f32 = 893.173;
const MEDIO2_ANCHO: f32 = 905.061;

/// Ancho físico de la casete (base `ANCHO`) al que se rasterizan las placas:
/// cuantizado a 64 px, mínimo 320 y tope 1792 (el anterior 2× natural).
const PASO_ANCHO_PLACAS: u32 = 64;
const ANCHO_PLACAS_MIN: u32 = 320;
const ANCHO_PLACAS_MAX: u32 = 1792;
/// Margen para la escala de hover (`1.022`) y redondeos de medida.
const MARGEN_ANCHO_PLACAS: f32 = 1.03;
/// Juegos de placas conservados: el actual y el anterior.
const MAX_JUEGOS_PLACAS: usize = 2;

/// Identidad de un juego de placas: acento y ancho físico de la casete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClavePlacasCasete {
    pub(crate) acento: u32,
    pub(crate) ancho_fisico: u32,
}

impl ClavePlacasCasete {
    /// Clave para una casete de `ancho` px lógicos en una ventana de escala
    /// `escala`. Rasterizar al tamaño mostrado evita gastar ~20 MB por juego
    /// cuando la casete ocupa ~660 px y el SVG se iba a 1786 px.
    pub(crate) fn nueva(acento: u32, ancho: f32, escala: f32) -> Self {
        let fisico = (ancho * escala * MARGEN_ANCHO_PLACAS).ceil().max(0.0) as u32;
        let pasos = fisico
            .div_ceil(PASO_ANCHO_PLACAS)
            .max(ANCHO_PLACAS_MIN / PASO_ANCHO_PLACAS);
        let ancho_fisico = (pasos * PASO_ANCHO_PLACAS).min(ANCHO_PLACAS_MAX);
        Self {
            acento,
            ancho_fisico,
        }
    }
}

pub(crate) type ImagenesCasete = (Arc<RenderImage>, Arc<RenderImage>, Arc<RenderImage>);

pub(crate) struct PlacasCasete {
    pub(crate) clave: ClavePlacasCasete,
    pub(crate) imagenes: ImagenesCasete,
}

/// Caché de placas por acento y tamaño: actual y anterior (LRU de 2). La
/// antepasada se devuelve para soltarla con `soltar_imagenes_casete`.
#[derive(Default)]
pub(crate) struct CachePlacasCasete {
    juegos: Vec<PlacasCasete>,
}

impl CachePlacasCasete {
    /// Juego exacto para `clave` (lo marca como el más reciente); si aún no
    /// existe, devuelve el último como respaldo visual mientras se rasteriza
    /// el nuevo. El booleano indica si el juego es exacto.
    pub(crate) fn para_render(&mut self, clave: ClavePlacasCasete) -> (Option<ImagenesCasete>, bool) {
        if let Some(pos) = self.juegos.iter().position(|j| j.clave == clave) {
            let juego = self.juegos.remove(pos);
            let imagenes = juego.imagenes.clone();
            self.juegos.push(juego);
            return (Some(imagenes), true);
        }
        (self.juegos.last().map(|j| j.imagenes.clone()), false)
    }

    /// Guarda un juego y devuelve los que salen del tope para liberarlos.
    pub(crate) fn guardar(
        &mut self,
        clave: ClavePlacasCasete,
        imagenes: ImagenesCasete,
    ) -> Vec<ImagenesCasete> {
        let mut salen = Vec::new();
        if let Some(pos) = self.juegos.iter().position(|j| j.clave == clave) {
            salen.push(self.juegos.remove(pos).imagenes);
        }
        self.juegos.push(PlacasCasete { clave, imagenes });
        while self.juegos.len() > MAX_JUEGOS_PLACAS {
            salen.push(self.juegos.remove(0).imagenes);
        }
        salen
    }
}

/// Suelta RGBA y tiles de atlas de un juego de placas.
pub(crate) fn soltar_imagenes_casete(imagenes: ImagenesCasete, cx: &mut App) {
    let (medio1, medio2, cinta) = imagenes;
    cx.drop_image(medio1, None);
    cx.drop_image(medio2, None);
    cx.drop_image(cinta, None);
}

/// Rasteriza una vez las placas `medio1`/`medio2` teñidas con el acento, al
/// ancho físico `ancho_fisico` de la casete (no al natural ×2 de GPUI).
/// Replicar el SVG en cada frame obligaba a resvg a rasterizarlo a cada alto
/// nuevo de la ventana (filtros y degradados incluidos) al redimensionar.
pub(crate) fn preparar_placas_casete(
    acento: u32,
    ancho_fisico: u32,
    svg_renderer: &gpui::SvgRenderer,
) -> Option<ImagenesCasete> {
    let preparar = |bytes: &[u8], color_original: &str, ancho_natural: f32| -> Option<Arc<RenderImage>> {
        let svg = std::str::from_utf8(bytes).ok()?;
        let tintado = svg.replace(color_original, &format!("#{acento:06x}"));
        let analizado = svg_renderer.parse_svg(tintado.as_bytes()).ok()?;
        let ancho = (ancho_natural * (ancho_fisico as f32 / ANCHO)).ceil() as i32;
        let destino = size(DevicePixels(ancho.max(1)), DevicePixels(0));
        svg_renderer
            .render_parsed(&analizado, SvgSize::Size(destino))
            .ok()
    };
    let cinta = crate::recursos::cargar(RUTA_CASETE_CINTA).ok().flatten()?;
    Some((
        preparar(SVG_CASETE_MEDIO1, "#ffffff", MEDIO1_ANCHO)?,
        preparar(SVG_CASETE_MEDIO2, "#ffffff", MEDIO2_ANCHO)?,
        preparar(cinta.as_ref(), "#452a2a", CINTA_ANCHO)?,
    ))
}

/// Placa interior ya teñida y rasterizada (sin SVG en vivo).
fn placa_imagen(
    capa: &(&str, f32, f32, f32, f32, f32),
    s: f32,
    inclinacion: Inclinacion,
    caja: Caja,
    imagen: Arc<RenderImage>,
) -> AnyElement {
    let (_ruta, ancho, alto, off_x, off_y, profundidad) = *capa;
    let (dx, dy) = parallax(profundidad, inclinacion);
    let (left, top, ancho, alto) = caja.caja(
        (-off_x + ancho * 0.5) * s + dx,
        (-off_y + alto * 0.5) * s + dy,
        ancho * s,
        alto * s,
    );
    img(imagen)
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(ancho))
        .h(px(alto))
        .into_any_element()
}

/// Respaldo mientras se rasterizan las placas teñidas (sin SVG en vivo).
fn placa_respaldo(
    capa: &(&str, f32, f32, f32, f32, f32),
    s: f32,
    inclinacion: Inclinacion,
    caja: Caja,
    opacidad: f32,
) -> AnyElement {
    placa(capa, s, inclinacion, caja, opacidad)
}

/// Geometría de un anillo de cinta en píxeles de pantalla.
#[derive(Clone, Copy)]
struct Anillo {
    cx: f32,
    cy: f32,
    d_hub: f32,
    d_out: f32,
}

fn anillo(cx: f32, cy: f32, s: f32, llenado: f32) -> Anillo {
    let llenado = llenado.clamp(0.0, 1.0);
    let r_out = RADIO_HUB + (RADIO_LLENADO_MAX - RADIO_HUB) * llenado;
    Anillo {
        cx: cx * s,
        cy: cy * s,
        d_hub: RADIO_HUB * 2.0 * s,
        d_out: r_out * 2.0 * s,
    }
}

/// Pinta un anillo (hub fijo, grosor variable) como el borde de un círculo.
fn pintar_anillo(
    window: &mut gpui::Window,
    bounds: Bounds<gpui::Pixels>,
    caja: Caja,
    anillo: Anillo,
    color: Hsla,
) {
    if anillo.d_out <= anillo.d_hub {
        return;
    }
    let (cx, cy) = caja.punto(anillo.cx, anillo.cy);
    let cx = f32::from(bounds.origin.x) + crate::tema::escalar(cx);
    let cy = f32::from(bounds.origin.y) + crate::tema::escalar(cy);
    let lado = crate::tema::escalar(anillo.d_out * caja.escala);
    let d_hub = crate::tema::escalar(anillo.d_hub * caja.escala);
    let grosor = (lado - d_hub) * 0.5;
    let area = Bounds::new(
        point(gpui::px(cx - lado * 0.5), gpui::px(cy - lado * 0.5)),
        size(gpui::px(lado), gpui::px(lado)),
    );
    window.paint_quad(
        fill(area, Hsla::transparent_black())
            .corner_radii(gpui::px(lado * 0.5))
            .border_widths(gpui::px(grosor))
            .border_color(color),
    );
}

/// Casete por capas con bobinas giratorias, cinta y etiqueta opcional.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_casete(
    progreso: f32,
    duracion: Duration,
    ancho: f32,
    inclinacion: Inclinacion,
    inclinacion_caja: Inclinacion,
    acento: Hsla,
    etiqueta: Option<EtiquetaCasete<'_>>,
    etiqueta_enfocada: bool,
    cruz: bool,
    placas: Option<(Arc<RenderImage>, Arc<RenderImage>, Arc<RenderImage>)>,
) -> AnyElement {
    let s = ancho / ANCHO;
    let alto = ALTO * s;
    let caja = Caja::nueva(ancho, alto, inclinacion_caja);
    let mut contenedor = div().relative().w(px(ancho)).h(px(alto));

    let medio1 = placas.as_ref().map(|(m1, _, _)| m1.clone());
    let medio2 = placas.as_ref().map(|(_, m2, _)| m2.clone());
    let cinta_imagen = placas.map(|(_, _, cinta)| cinta);
    contenedor = contenedor
        .child(placa(&CAPAS[0], s, inclinacion, caja, 1.0))
        .child(match medio1 {
            Some(imagen) => placa_imagen(&CAPAS[1], s, inclinacion, caja, imagen),
            None => placa_respaldo(&CAPAS[1], s, inclinacion, caja, 0.32),
        });

    let llenado_max = (duracion.as_secs_f32() / DURACION_TOPE).clamp(0.0, 1.0);
    let progreso = progreso.clamp(0.0, 1.0);
    let anillo_izq = anillo(
        CENTRO_IZQ_X,
        CENTRO_Y,
        s,
        (1.0 - progreso) * llenado_max,
    );
    let anillo_der = anillo(CENTRO_DER_X, CENTRO_Y, s, progreso * llenado_max);
    let anillos = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            pintar_anillo(window, bounds, caja, anillo_izq, acento);
            pintar_anillo(window, bounds, caja, anillo_der, acento);
        },
    )
    .absolute()
    .inset_0();
    contenedor = contenedor.child(anillos);

    // Los rodillos interiores giran en radianes crudos (GPUI no convierte
    // grados): -vueltas.fract() * TAU, igual que los carretes de la casetera.
    let vueltas = progreso * duracion.as_secs_f32() * GIRO_VUELTAS_POR_SEGUNDO;
    let angulo = -vueltas.fract() * TAU + caja.rotacion;
    let bobina_tinta = color(crate::tema::texto());
    let (bobina_dx, bobina_dy) = parallax(0.45, inclinacion);
    let bobina = |centro_x: f32| {
        let (left, top, lado, _) = caja.caja(
            centro_x * s + bobina_dx,
            CENTRO_Y * s + bobina_dy,
            BOBINA_LADO * s,
            BOBINA_LADO * s,
        );
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(lado))
            .h(px(lado))
            .child(
                svg()
                    .path(RUTA_CASETE_BOBINA)
                    .size(px(lado))
                    .text_color(bobina_tinta)
                    .with_transformation(Transformation::rotate(radians(angulo))),
            )
    };
    contenedor = contenedor
        .child(bobina(CENTRO_IZQ_X))
        .child(bobina(CENTRO_DER_X));

    let (cinta_left, cinta_top, cinta_ancho, cinta_alto) = caja.caja(
        ANCHO * 0.5 * s + bobina_dx,
        ((ALTO - CINTA_ALTO - CINTA_MARGEN_ABAJO) + CINTA_ALTO * 0.5) * s + bobina_dy,
        CINTA_ANCHO * s,
        CINTA_ALTO * s,
    );
    contenedor = contenedor.child(match cinta_imagen {
        Some(imagen) => img(imagen)
            .absolute()
            .left(px(cinta_left))
            .top(px(cinta_top))
            .w(px(cinta_ancho))
            .h(px(cinta_alto))
            .into_any_element(),
        None => svg()
            .path(RUTA_CASETE_CINTA)
            .absolute()
            .left(px(cinta_left))
            .top(px(cinta_top))
            .w(px(cinta_ancho))
            .h(px(cinta_alto))
            .text_color(acento)
            .into_any_element(),
    });

    contenedor = contenedor.child(match medio2 {
        Some(imagen) => placa_imagen(&CAPAS[2], s, inclinacion, caja, imagen),
        None => placa_respaldo(&CAPAS[2], s, inclinacion, caja, 0.22),
    });
    if cruz {
        let luz = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                pintar_cruz(window, bounds, caja, inclinacion, acento);
            },
        )
        .absolute()
        .inset_0();
        contenedor = contenedor.child(luz);
    }
    contenedor = contenedor.child(placa(&CAPAS[3], s, inclinacion, caja, 1.0));

    if let Some(datos) = etiqueta {
        // La etiqueta se mide en píxeles fijos (no por `s`),
        // solo la escala de la caja la agranda o encoge al inclinarse.
        let (frente_dx, frente_dy) = parallax(1.0, inclinacion);
        let k = caja.escala;
        // Rótulo del frente dibujado con DotMatrix, a media altura de la
        // etiqueta y escalado con el casete; vive con la etiqueta para
        // desaparecer dentro de la casetera.
        let tamano_marca = MARCA_CASETE_TAMANO * s * k;
        let ancho_marca = ancho * k;
        let (marca_cx, marca_cy) = caja.punto(
            MARCA_CASETE_X * s + frente_dx,
            MARCA_CASETE_Y * s + frente_dy,
        );
        let marca = |color: Hsla, dx: f32, dy: f32| {
            div()
                .absolute()
                .left(px(marca_cx - ancho_marca * 0.5 + dx))
                .top(px(marca_cy - tamano_marca * 0.5 + dy))
                .w(px(ancho_marca))
                .h(px(tamano_marca))
                .flex()
                .items_center()
                .justify_center()
                .font_family(FAMILIA_FUENTE)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(tamano_marca))
                .line_height(px(tamano_marca))
                .whitespace_nowrap()
                .text_color(color)
                .child("RETROLY")
        };
        contenedor = contenedor
            .child(marca(
                con_alfa(0x000000, 0x66),
                MARCA_SOMBRA * s * k,
                MARCA_SOMBRA * s * k,
            ))
            .child(marca(datos.acento, 0.0, 0.0));
        let ancho_etiqueta = (ancho - ETIQUETA_LEFT - ETIQUETA_MARGEN_DERECHO).max(0.0);
        let alto_etiqueta = ETIQUETA_CARATULA;
        let (etiqueta_left, etiqueta_top, etiqueta_ancho, etiqueta_alto) = caja.caja(
            ETIQUETA_LEFT + ancho_etiqueta * 0.5 + frente_dx,
            ETIQUETA_TOP + alto_etiqueta * 0.5 + frente_dy,
            ancho_etiqueta,
            alto_etiqueta,
        );
        let lado_caratula = ETIQUETA_CARATULA * k;
        let mut etiqueta_div = div()
            .absolute()
            .left(px(etiqueta_left))
            .top(px(etiqueta_top))
            .w(px(etiqueta_ancho))
            .h(px(etiqueta_alto))
            .flex()
            .items_center()
            .bg(Hsla {
                a: f32::from(ETIQUETA_ALFA) / 255.0,
                ..datos.acento
            })
            .child(match datos.caratula {
                Some(ruta) => div()
                    .size(px(lado_caratula))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .child(
                        img(ruta.clone())
                            .size_full()
                            .object_fit(gpui::ObjectFit::Cover)
                            .with_animation(id_fundido(ruta), animacion_fundido(), |el, progreso| {
                                el.opacity(progreso)
                            }),
                    )
                    .into_any_element(),
                None => div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(lado_caratula))
                    .flex_shrink_0()
                    .child(
                        svg()
                            .path(RUTA_ICONO_CURVAS)
                            .size(px(ICONO_L * k))
                            .text_color(datos.texto),
                    )
                    .into_any_element(),
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .justify_center()
                    .min_w(px(0.0))
                    .px(px(ETIQUETA_TITULO_PADDING * k))
                    .child(
                        div()
                            .text_size(px(TEXTO_M * k))
                            .line_height(px(alto_linea(TEXTO_M * k, INTERLINEADO_TEXTO)))
                            .text_color(datos.texto)
                            .truncate()
                            .child(datos.artista),
                    )
                    .child(
                        div()
                            .font_family(FAMILIA_FUENTE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(TEXTO_L * k))
                            .line_height(px(alto_linea(
                                TEXTO_L * k,
                                INTERLINEADO_ETIQUETA_CASETE,
                            )))
                            .text_color(datos.texto)
                            .truncate()
                            .child(datos.titulo),
                    )
                    .child(
                        div()
                            .text_size(px(TEXTO_M * k))
                            .line_height(px(alto_linea(TEXTO_M * k, INTERLINEADO_TEXTO)))
                            .text_color(datos.texto)
                            .truncate()
                            .child(datos.album),
                    ),
            );
        if etiqueta_enfocada {
            etiqueta_div = etiqueta_div
                .border_2()
                .border_color(color(crate::tema::anillo_foco()));
        }
        contenedor = contenedor.child(etiqueta_div);
    }

    contenedor.into_any_element()
}

/// Cruz retro de brillo que sigue al puntero sobre el casete suelto.
fn pintar_cruz(
    window: &mut gpui::Window,
    bounds: Bounds<gpui::Pixels>,
    caja: Caja,
    inclinacion: Inclinacion,
    acento: Hsla,
) {
    let cercania = inclinacion.cercania.clamp(0.0, 1.0);
    if cercania <= 0.001 {
        return;
    }
    let ancho = a_diseno(f32::from(bounds.size.width));
    let alto = a_diseno(f32::from(bounds.size.height));
    let lado = ancho.min(alto);
    if lado <= 0.0 {
        return;
    }
    let base = Hsla {
        // Un brillo, no una mancha: se aclara el acento y se desatura.
        s: acento.s * 0.25,
        l: 0.55 + acento.l * 0.45,
        ..acento
    };
    let (cx, cy) = caja.punto(
        (inclinacion.x * 0.5 + 0.5) * ancho,
        (inclinacion.y * 0.5 + 0.5) * alto,
    );
    let cx = f32::from(bounds.origin.x) + crate::tema::escalar(cx);
    let cy = f32::from(bounds.origin.y) + crate::tema::escalar(cy);
    let largo = crate::tema::escalar(lado * CRUZ_LARGO * caja.escala);
    let grosor = (largo * CRUZ_GROSOR).max(1.0);
    let nucleo = (grosor * 2.4).max(3.0);
    let transparente = base.opacity(0.0);

    // Halo del destello: anillos concéntricos que se suman en el centro.
    for capa in 0..CRUZ_HALO_CAPAS {
        let t = (capa + 1) as f32 / CRUZ_HALO_CAPAS as f32;
        let radio = nucleo * (0.9 + 2.1 * t);
        let area = Bounds::new(
            point(gpui::px(cx - radio), gpui::px(cy - radio)),
            size(gpui::px(radio * 2.0), gpui::px(radio * 2.0)),
        );
        window.paint_quad(
            fill(
                area,
                Hsla {
                    a: CRUZ_ALFA_HALO * cercania,
                    ..base
                },
            )
            .corner_radii(gpui::px(radio)),
        );
    }

    let brillo = Hsla {
        a: CRUZ_ALFA * cercania,
        ..base
    };
    let mitad = largo * 0.5;
    let radio = gpui::px(grosor * 0.5);
    let cero = gpui::px(0.0);

    // Barra vertical: dos mitades con la caída a transparente en las puntas.
    window.paint_quad(
        fill(
            Bounds::new(
                point(gpui::px(cx - grosor * 0.5), gpui::px(cy - largo * 0.5)),
                size(gpui::px(grosor), gpui::px(mitad)),
            ),
            linear_gradient(
                180.0,
                linear_color_stop(transparente, 0.0),
                linear_color_stop(brillo, 1.0),
            ),
        )
        .corner_radii(Corners {
            top_left: radio,
            top_right: radio,
            bottom_right: cero,
            bottom_left: cero,
        }),
    );
    window.paint_quad(
        fill(
            Bounds::new(
                point(gpui::px(cx - grosor * 0.5), gpui::px(cy)),
                size(gpui::px(grosor), gpui::px(mitad)),
            ),
            linear_gradient(
                180.0,
                linear_color_stop(brillo, 0.0),
                linear_color_stop(transparente, 1.0),
            ),
        )
        .corner_radii(Corners {
            top_left: cero,
            top_right: cero,
            bottom_right: radio,
            bottom_left: radio,
        }),
    );

    // Barra horizontal con la misma caída.
    window.paint_quad(
        fill(
            Bounds::new(
                point(gpui::px(cx - largo * 0.5), gpui::px(cy - grosor * 0.5)),
                size(gpui::px(mitad), gpui::px(grosor)),
            ),
            linear_gradient(
                90.0,
                linear_color_stop(transparente, 0.0),
                linear_color_stop(brillo, 1.0),
            ),
        )
        .corner_radii(Corners {
            top_left: radio,
            top_right: cero,
            bottom_right: cero,
            bottom_left: radio,
        }),
    );
    window.paint_quad(
        fill(
            Bounds::new(
                point(gpui::px(cx), gpui::px(cy - grosor * 0.5)),
                size(gpui::px(mitad), gpui::px(grosor)),
            ),
            linear_gradient(
                90.0,
                linear_color_stop(brillo, 0.0),
                linear_color_stop(transparente, 1.0),
            ),
        )
        .corner_radii(Corners {
            top_left: cero,
            top_right: radio,
            bottom_right: radio,
            bottom_left: cero,
        }),
    );

    // Núcleo brillante.
    let centro = Bounds::new(
        point(gpui::px(cx - nucleo * 0.5), gpui::px(cy - nucleo * 0.5)),
        size(gpui::px(nucleo), gpui::px(nucleo)),
    );
    window.paint_quad(
        fill(
            centro,
            Hsla {
                a: CRUZ_ALFA_NUCLEO * cercania,
                ..base
            },
        )
        .corner_radii(gpui::px(nucleo * 0.5)),
    );
}

/// Opacidad del carrete: base en pausa y sube con la intensidad de la pista
/// mientras suena.
fn opacidad_carrete(intensidad: f32) -> f32 {
    OPACIDAD_CARRETE_BASE
        + (1.0 - OPACIDAD_CARRETE_BASE) * intensidad.clamp(0.0, 1.0)
}

/// Factor `0..=1` del latido: al reproducir sube hasta 1; al pausar vuelve
/// desde el estado sonando (1) hasta el reposo (0).
fn factor_latido(reproduciendo: bool, progreso: f32) -> f32 {
    let progreso = progreso.clamp(0.0, 1.0);
    if reproduciendo {
        progreso
    } else {
        1.0 - progreso
    }
}

/// Carrete giratorio de la casetera.
pub(crate) fn render_carrete(
    progreso: f32,
    duracion: Duration,
    reproduciendo: bool,
    intensidad: f32,
    acento: Hsla,
    tenue: Hsla,
    tamano: f32,
    id: &'static str,
) -> AnyElement {
    let vueltas = progreso.clamp(0.0, 1.0) * duracion.as_secs_f32() * GIRO_VUELTAS_POR_SEGUNDO;
    let angulo = DIRECCION_GIRO * vueltas.fract() * std::f32::consts::TAU;
    let opacidad_activa = opacidad_carrete(intensidad);
    let latido = || {
        Animation::new(Duration::from_millis(MS_LATIDO_CARRETE)).with_easing(ease_out_quint())
    };

    // Anillo exterior: borde de un tamaño fijo que engrosa hacia dentro.
    let anillo = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .flex_shrink_0()
                .size(px(tamano * LADO_ANILLO_CARRETE))
                .rounded_full()
                .with_animation(
                    (id, reproduciendo as usize + 2),
                    latido(),
                    move |el, progreso| {
                        let factor = factor_latido(reproduciendo, progreso);
                        let color = mezclar_hsla(tenue, acento, factor);
                        let grosor = GROSOR_ANILLO_PAUSA
                            + (GROSOR_ANILLO_SONANDO - GROSOR_ANILLO_PAUSA) * factor;
                        el.border(px(grosor)).border_color(color)
                    },
                ),
        );

    // Punteado interior (tres puntos): el color acompaña al latido.
    let punteado = svg()
        .path(RUTA_PUNTEADO)
        .size(px(tamano))
        .with_transformation(Transformation::rotate(radians(angulo)))
        .with_animation(
            (id, reproduciendo as usize + 4),
            latido(),
            move |el, progreso| {
                let factor = factor_latido(reproduciendo, progreso);
                let color = mezclar_hsla(tenue, acento, factor);
                el.text_color(color)
            },
        );

    // Punto central: crece/decrece con el mismo tiempo y easing.
    let punto = div()
        .flex_shrink_0()
        .rounded_full()
        .with_animation(
            (id, reproduciendo as usize),
            latido(),
            move |el, progreso| {
                let factor = factor_latido(reproduciendo, progreso);
                let color = mezclar_hsla(tenue, acento, factor);
                let lado = tamano * CENTRO_CARRETE * (1.0 + CRECIMIENTO_CARRETE * factor);
                el.size(px(lado)).bg(color)
            },
        );

    // Opacidad compartida sobre el conjunto:
    // sigue la intensidad de la canción y se funde al pausar.
    div()
        .relative()
        .size(px(tamano))
        .flex_shrink_0()
        .child(anillo)
        .child(punteado)
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(punto),
        )
        .with_animation(
            (id, reproduciendo as usize + 6),
            latido(),
            move |el, progreso| {
                let factor = factor_latido(reproduciendo, progreso);
                let opacidad = OPACIDAD_CARRETE_BASE
                    + (opacidad_activa - OPACIDAD_CARRETE_BASE) * factor;
                el.opacity(opacidad)
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_parallax_separa_las_capas_y_usa_la_cercania() {
        let inclinacion = Inclinacion {
            x: 1.0,
            y: -1.0,
            cercania: 1.0,
        };
        let (frente_x, frente_y) = parallax(1.0, inclinacion);
        assert!((frente_x + MAX_PARALLAX).abs() < 1e-4);
        assert!((frente_y - MAX_PARALLAX).abs() < 1e-4);
        let (atras_x, atras_y) = parallax(0.15, inclinacion);
        assert!(atras_x > 0.0 && atras_y < 0.0);
        let (sin_cercania_x, sin_cercania_y) = parallax(
            1.0,
            Inclinacion {
                cercania: 0.0,
                ..inclinacion
            },
        );
        assert_eq!((sin_cercania_x, sin_cercania_y), (0.0, 0.0));
    }

    #[test]
    fn el_objetivo_usa_la_zona_fantasma() {
        let rect = Bounds::new(point(px(100.0), px(100.0)), size(px(200.0), px(100.0)));
        let centro = inclinacion_desde_puntero(rect, point(px(200.0), px(150.0)));
        assert_eq!((centro.x, centro.y, centro.cercania), (0.0, 0.0, 1.0));
        let arriba = inclinacion_desde_puntero(rect, point(px(200.0), px(90.0)));
        assert_eq!(arriba.y, -1.0);
        assert!((arriba.cercania - 0.5).abs() < 1e-4);
        let lejos = inclinacion_desde_puntero(rect, point(px(50.0), px(150.0)));
        assert_eq!(lejos.x, -1.0);
        assert_eq!(lejos.cercania, 0.0);
    }

    #[test]
    fn el_latido_del_carrete_va_y_vuelve() {
        assert_eq!(factor_latido(true, 0.0), 0.0);
        assert_eq!(factor_latido(true, 1.0), 1.0);
        assert_eq!(factor_latido(false, 0.0), 1.0);
        assert_eq!(factor_latido(false, 1.0), 0.0);
        assert_eq!(factor_latido(true, -1.0), 0.0);
        assert_eq!(factor_latido(false, 2.0), 0.0);
        assert!((opacidad_carrete(0.0) - OPACIDAD_CARRETE_BASE).abs() < 1e-6);
        assert!((opacidad_carrete(1.0) - 1.0).abs() < 1e-6);
        assert!(opacidad_carrete(0.5) > OPACIDAD_CARRETE_BASE);
        assert!((opacidad_carrete(2.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn el_anillo_crece_desde_el_hub() {
        let vacio = anillo(0.0, 0.0, 1.0, 0.0);
        assert_eq!(vacio.d_out, vacio.d_hub);
        let lleno = anillo(0.0, 0.0, 1.0, 1.0);
        assert!((lleno.d_out - RADIO_LLENADO_MAX * 2.0).abs() < 1e-4);
        assert!((lleno.d_hub - RADIO_HUB * 2.0).abs() < 1e-4);
    }

    #[test]
    fn la_caja_mantiene_el_origen_y_aplica_sesgo_y_escala() {
        let ancho = 890.0;
        let alto = 564.0;
        let caja = Caja::nueva(
            ancho,
            alto,
            Inclinacion {
                x: 1.0,
                y: 0.0,
                cercania: 1.0,
            },
        );
        let (ox, oy) = (ancho * 0.5, alto * 0.65);
        let (cx, cy) = caja.punto(ox, oy);
        assert!((cx - (ox - MAX_DESPLAZAMIENTO)).abs() < 1e-3);
        assert!((cy - oy).abs() < 1e-3);
        let (dx, dy) = caja.punto(ox + 100.0, oy);
        assert!(dy < cy, "con el puntero a la derecha el lado derecho sube");
        assert!(((dx - cx) - 100.0 * caja.escala).abs() < 1.0);
    }

    fn juego() -> ImagenesCasete {
        let imagen = || {
            let frame = image::Frame::new(image::RgbaImage::from_pixel(
                1,
                1,
                image::Rgba([0, 0, 0, 0]),
            ));
            Arc::new(RenderImage::new(vec![frame]))
        };
        (imagen(), imagen(), imagen())
    }

    #[test]
    fn la_clave_de_placas_cuantiza_el_ancho_mostrado() {
        // 660 lógicos a escala 1: 660 × 1.03 = 680 → siguiente múltiplo de 64 = 704.
        let normal = ClavePlacasCasete::nueva(0x112233, 660.0, 1.0);
        assert_eq!(normal.ancho_fisico, 704);
        assert!(normal.ancho_fisico < 1786, "mucho menor que el 2× natural anterior");
        // Escala 2×: ocupa el doble de píxeles físicos, sin pasar el tope.
        assert_eq!(ClavePlacasCasete::nueva(0x112233, 660.0, 2.0).ancho_fisico, 1408);
        assert_eq!(ClavePlacasCasete::nueva(1, 10.0, 1.0).ancho_fisico, ANCHO_PLACAS_MIN);
        assert_eq!(ClavePlacasCasete::nueva(1, 5000.0, 1.0).ancho_fisico, ANCHO_PLACAS_MAX);
    }

    #[test]
    fn el_cache_de_placas_conserva_actual_y_anterior_y_devuelve_las_que_salen() {
        let mut cache = CachePlacasCasete::default();
        let clave = |acento| ClavePlacasCasete {
            acento,
            ancho_fisico: 704,
        };
        let a = juego();
        assert!(cache.para_render(clave(1)).0.is_none());
        assert!(cache.guardar(clave(1), a.clone()).is_empty());
        let (visto, exacto) = cache.para_render(clave(1));
        assert!(exacto);
        assert!(Arc::ptr_eq(&visto.unwrap().0, &a.0));

        // Mientras el nuevo se rasteriza, el render usa el anterior como respaldo.
        let (respaldo, exacto) = cache.para_render(clave(2));
        assert!(!exacto);
        assert!(Arc::ptr_eq(&respaldo.unwrap().0, &a.0));

        let b = juego();
        assert!(cache.guardar(clave(2), b.clone()).is_empty());
        let c = juego();
        let salen = cache.guardar(clave(3), c.clone());
        assert_eq!(salen.len(), 1);
        assert!(Arc::ptr_eq(&salen[0].0, &a.0));

        // Volver a la anterior la reutiliza sin rasterizar ni liberar nada.
        let (vuelto, exacto) = cache.para_render(clave(2));
        assert!(exacto);
        assert!(Arc::ptr_eq(&vuelto.unwrap().0, &b.0));
        let d = juego();
        let salen = cache.guardar(clave(4), d);
        assert_eq!(salen.len(), 1);
        assert!(Arc::ptr_eq(&salen[0].0, &c.0));
    }
}

/// Panel de la casetera: casete detrás del vidrio y contenido delantero.
pub(crate) fn render_panel_casetera(
    ancho: f32,
    alto: f32,
    borde: Hsla,
    panel_alt: Hsla,
    casete: AnyElement,
    contenido: AnyElement,
) -> gpui::Div {
    div()
        .relative()
        .rounded(px(RADIO_CASETERA))
        .w(px(ancho))
        .h(px(alto))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(casete),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(RADIO_CASETERA))
                .bg(Hsla {
                    a: f32::from(ALFA_VIDRIO_CASETERA_BASE) / 255.0,
                    ..panel_alt
                }),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(alto * 0.5))
                .bottom_0()
                .rounded_bl(px(RADIO_CASETERA))
                .rounded_br(px(RADIO_CASETERA))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(
                        Hsla {
                            a: 0.0,
                            ..panel_alt
                        },
                        0.0,
                    ),
                    linear_color_stop(
                        Hsla {
                            a: f32::from(ALFA_VIDRIO_CASETERA) / 255.0,
                            ..panel_alt
                        },
                        1.0,
                    ),
                )),
        )
        .child(
            div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RADIO_CASETERA))
                .border_1()
                .border_t_4()
                .border_color(borde)
                .child(contenido),
        )
}

