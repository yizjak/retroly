//! Vista inmersiva: overlay animado, fondo con paleta de la pista, casetera /
//! casete y controles.

use crate::tema::{
    ALFA_BARRA_FLOTANTE, ANCHO_MAX_BARRA_FLOTANTE, AUMENTO_BOTON_PLAY,
    DESENFOQUE_BARRA_FLOTANTE, EXTRA_ALTO_MONITOR_CASETERA,
    FACTOR_ANCHO_MONITOR_CASETERA, ICONO_M, INTERLINEADO_TEXTO, LADO_BOTON_ICONO,
    LADO_BOTON_ICONO_GRANDE, MARGEN_ICONO, RADIO_TARJETA, TEXTO_L, TEXTO_M,
    TEXTO_TITULO, alto_linea,
};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Bounds, Context, FocusHandle, Hsla, IntoElement,
    ParentElement, Point, SharedString, Styled, Window, WindowControlArea,
    canvas, div, img, svg,
};
use crate::comps::tokens::{a_diseno, panel_traslucido, px};

use crate::ajustes::PestanaLetras;
use crate::comps::controles::BotonPixelado;
use crate::comps::deslizador::Deslizador as CarrilDeslizador;
use crate::comps::interaccion::Marquesina;
use crate::comps::tokens::mezclar_hsla;
use crate::ui::caratulas::{animacion_fundido, id_fundido};
use crate::ui::reproductor::casete::{
    ClavePlacasCasete, EPS_ASENTADO, EtiquetaCasete, ImagenesCasete, Inclinacion,
    MS_ASENTAR, TAU_SUAVIZADO, ZONA_FANTASMA, inclinacion_desde_puntero, intensidad_vu,
    preparar_placas_casete, render_carrete, render_casete, render_panel_casetera,
    relleno_casetera, relleno_horizontal_casetera, sombra_audio, soltar_imagenes_casete,
};
use crate::ui::modales::OrigenColaPanel;
use crate::ui::raiz::Raiz;
use crate::ui::reproductor::barra_play::{
    ancho_tiempo, con_tooltip, panel_popup_volumen, porcentaje_editable,
};
use crate::ui::tema::color;
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_ANTERIOR, RUTA_ICONO_COLA, RUTA_ICONO_CURVAS, RUTA_ICONO_FLECHA_ABAJO,
    RUTA_ICONO_INFO, RUTA_ICONO_LETRAS, RUTA_ICONO_MENU, RUTA_ICONO_MEZCLAR, RUTA_ICONO_MINI,
    RUTA_ICONO_MINIMIZAR, RUTA_ICONO_MUTE, RUTA_ICONO_OJO, RUTA_ICONO_PAUSA, RUTA_ICONO_PLAY,
    RUTA_ICONO_QUITAR, RUTA_ICONO_REPETIR, RUTA_ICONO_SIGUIENTE, RUTA_ICONO_VOLUMEN,
};
use crate::tema::{FAMILIA_FUENTE, FAMILIA_UI, fondo};

pub(crate) const MS_ABRIR_PANTALLA: u64 = 280;
pub(crate) const MS_CERRAR_PANTALLA: u64 = 220;
const MS_FUNDIDO_FONDO: u64 = 360;
/// Espera tras el último cambio de pista antes de aplicar el color nuevo de
/// la inmersiva: con «Siguiente» rápido no se encadenan fondos ni placas.
const MS_ESPERA_PALETA_PANTALLA: u64 = 260;
const MS_VELO_CASETERA: u64 = 200;
/// Duración de la sacudida del casete al cambiar de pista.
const MS_SACUDIDA_CASETE: u64 = 520;
/// Fracción de la altura de la casetera/casete que baja al empezar a abrir.
const FRACCION_DESPLAZAMIENTO_ENTRADA_CASETE: f32 = 0.20;
/// Amplitud máxima de la inclinación ficticia durante la sacudida.
const AMPLITUD_SACUDIDA: f32 = 2.0;
const ESCALA_CASETE: f32 = 1.05;
const FACTOR_TAMANO_CARRETE: f32 = 1.1;
const ALTO_CABECERA: f32 = 26.0;
const SEGUNDOS_ENTRADA_RESPLANDOR: f32 = 3.0;
const SEGUNDOS_SALIDA_RESPLANDOR: f32 = 3.0;
/// Constantes del suavizado frame a frame del resplandor de la casetera.
const TAU_SUBIDA_RESPLANDOR: f32 = 0.04;
const TAU_BAJADA_RESPLANDOR: f32 = 0.18;
const UMBRAL_RESPLANDOR: f32 = 0.010;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum EstadoPantalla {
    #[default]
    Cerrada,
    Abriendo,
    Abierta,
    Cerrando,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TransicionFondo {
    pub desde: Hsla,
    pub hacia: Hsla,
    pub generacion: u64,
    inicio: Instant,
}

impl TransicionFondo {
    /// Color visible de la transición en `ahora`; sirve de origen si otra
    /// paleta la interrumpe antes de terminar.
    fn color_en(&self, ahora: Instant) -> Hsla {
        let duracion = MS_FUNDIDO_FONDO as f32 / 1000.0;
        let avance = (ahora
            .saturating_duration_since(self.inicio)
            .as_secs_f32()
            / duracion)
            .clamp(0.0, 1.0);
        mezclar_hsla(self.desde, self.hacia, ease_in_out(avance))
    }
}

/// Curva de subida del reproductor inmersivo.
pub(crate) fn ease_out_quint(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(5)
}

/// Curva de bajada del reproductor inmersivo.
pub(crate) fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

/// Progreso visual a partir del estado y del tiempo transcurrido.
pub(crate) fn progreso_pantalla(
    abriendo: bool,
    transcurrido: Duration,
) -> f32 {
    let duracion = if abriendo {
        MS_ABRIR_PANTALLA
    } else {
        MS_CERRAR_PANTALLA
    } as f32
        / 1000.0;
    let avance = (transcurrido.as_secs_f32() / duracion).clamp(0.0, 1.0);
    if abriendo {
        ease_out_quint(avance)
    } else {
        1.0 - ease_in_out(avance)
    }
}

/// Como `progreso_pantalla`, pero arrancando en `desde`: cerrar a medio abrir
/// no salta al tamaño completo y reabrir a medio cerrar continúa desde ahí.
pub(crate) fn progreso_animacion_pantalla(
    abriendo: bool,
    desde: f32,
    transcurrido: Duration,
) -> f32 {
    let desde = desde.clamp(0.0, 1.0);
    let avance = progreso_pantalla(abriendo, transcurrido);
    if abriendo {
        desde + (1.0 - desde) * avance
    } else {
        desde * avance
    }
}

fn alto_casete_pantalla(alto_ventana: f32) -> f32 {
    (alto_ventana * 0.45).clamp(120.0, 400.0) * ESCALA_CASETE
}

/// Alto del bloque de info de la casetera (título, álbum y artista).
fn alto_info_casetera() -> f32 {
    TEXTO_TITULO * 1.65
        + 2.0 * ESPACIO_S
        + 2.0 * alto_linea(TEXTO_M, INTERLINEADO_TEXTO)
}

/// Lado de la portada para llenar el alto libre del panel respetando el
/// monitor, el bloque de info y los márgenes.
fn lado_portada_casetera(
    alto_panel: f32,
    margen_superior: f32,
    margen_inferior: f32,
    alto_fila: f32,
    alto_monitor: Option<f32>,
) -> f32 {
    let extras = match alto_monitor {
        Some(alto) => alto + 2.0 * ESPACIO_S,
        None => ESPACIO_S,
    };
    (alto_panel - margen_superior - margen_inferior - alto_fila - extras).max(40.0)
}

/// Anchos de los grupos laterales de la barra inferior (transporte y acciones).
fn anchos_barra_inferior() -> (f32, f32) {
    let izquierdo = LADO_BOTON_ICONO_GRANDE
        + AUMENTO_BOTON_PLAY
        + 2.0 * LADO_BOTON_ICONO_GRANDE
        + 2.0 * ESPACIO_S;
    let derecho = 4.0 * LADO_BOTON_ICONO + 3.0 * ESPACIO_S;
    (izquierdo, derecho)
}

/// El seek cabe centrado si a cada lado sobra al menos lo que ocupa el grupo
/// lateral más ancho; si no, pasa a `flex_1` entre los grupos reales.
fn seek_centrado(disponible: f32, ancho_izq: f32, ancho_der: f32) -> bool {
    let ancho_centro_max = ANCHO_MAX_BARRA_FLOTANTE + 2.0 * ESPACIO_S;
    disponible >= ancho_centro_max + 2.0 * ancho_izq.max(ancho_der)
}

fn ancho_casete_pantalla(alto_casete: f32, ancho_ventana: f32) -> f32 {
    let relleno_h = relleno_horizontal_casetera(alto_casete);
    (alto_casete * (890.0 / 564.0)).min((ancho_ventana - 40.0 - 2.0 * relleno_h).max(1.0))
}

/// Altura visible (en unidades de diseño) de la casetera o del casete suelto,
/// la misma que usan `render_casete`/`render_panel_casetera`.
fn altura_casete_pantalla(alto_ventana: f32, ancho_ventana: f32, casete_suelto: bool) -> f32 {
    let alto_casete = alto_casete_pantalla(alto_ventana);
    if casete_suelto {
        ancho_casete_pantalla(alto_casete, ancho_ventana) * (564.0 / 890.0)
    } else {
        alto_casete + 2.0 * relleno_casetera(alto_casete)
    }
}

/// Deslizamiento de la casetera/casete al abrir la inmersiva: empieza un 20 %
/// de su altura más abajo y sube a su sitio con ease-out cúbico. Solo al abrir
/// y sin letras; al cerrar no hay animación inversa.
pub(crate) fn desplazamiento_entrada_casete(
    estado: EstadoPantalla,
    letras_visibles: bool,
    transcurrido: Duration,
    altura: f32,
) -> f32 {
    if estado != EstadoPantalla::Abriendo || letras_visibles {
        return 0.0;
    }
    let duracion = MS_ABRIR_PANTALLA as f32 / 1000.0;
    let avance = (transcurrido.as_secs_f32() / duracion).clamp(0.0, 1.0);
    let suave = 1.0 - (1.0 - avance).powi(3);
    (1.0 - suave) * altura * FRACCION_DESPLAZAMIENTO_ENTRADA_CASETE
}

/// Fundido del contenido de la barra al empezar a expandirse hacia la vista
/// inmersiva: desaparece en el primer 30 % del recorrido (como la píldora de
/// Mensajes que se abre en panel).
pub(crate) fn opacidad_pildora_morph(progreso: f32) -> f32 {
    (1.0 - progreso.clamp(0.0, 1.0) / 0.3).clamp(0.0, 1.0)
}

/// Caja, radio y fundidos del morph de un panel que crece desde otra caja.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MorphCaja {
    pub izquierda: f32,
    pub arriba: f32,
    pub ancho: f32,
    pub alto: f32,
    pub radio: f32,
    pub opacidad_panel: f32,
    pub fondo: f32,
    pub borde: f32,
    pub desenfoque: bool,
}

/// Interpola caja, radio y fundidos desde `origen` hasta `destino`.
pub(crate) fn morph_caja(
    origen: Bounds<gpui::Pixels>,
    destino: Bounds<gpui::Pixels>,
    progreso: f32,
    radio_origen: f32,
    radio_destino: f32,
) -> MorphCaja {
    let t = progreso.clamp(0.0, 1.0);
    let ox = f32::from(origen.origin.x);
    let oy = f32::from(origen.origin.y);
    let ow = f32::from(origen.size.width);
    let oh = f32::from(origen.size.height);
    let dx = f32::from(destino.origin.x);
    let dy = f32::from(destino.origin.y);
    let dw = f32::from(destino.size.width);
    let dh = f32::from(destino.size.height);
    let fondo = (t / 0.35).clamp(0.0, 1.0);
    MorphCaja {
        izquierda: ox + (dx - ox) * t,
        arriba: oy + (dy - oy) * t,
        ancho: ow + (dw - ow) * t,
        alto: oh + (dh - oh) * t,
        radio: radio_origen + (radio_destino - radio_origen) * t,
        opacidad_panel: ((t - 0.4) / 0.6).clamp(0.0, 1.0),
        fondo,
        borde: (1.0 - t / 0.5).clamp(0.0, 1.0),
        desenfoque: t < 0.35,
    }
}

/// Caja, radio y fundidos del morph entre la barra flotante y la inmersiva.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MorphPantalla {
    pub izquierda: f32,
    pub arriba: f32,
    pub ancho: f32,
    pub alto: f32,
    pub radio: f32,
    pub opacidad_panel: f32,
    pub fondo: f32,
    pub borde: f32,
    pub desenfoque: bool,
}

/// Expande la caja de la barra (`origen`) hasta toda la ventana: el borde y el
/// radio se asientan mientras el contenido del panel entra entre el 40 % y el
/// 100 % del recorrido.
pub(crate) fn morph_pantalla(
    origen: Bounds<gpui::Pixels>,
    destino_ancho: f32,
    destino_alto: f32,
    progreso: f32,
    radio_barra: f32,
) -> MorphPantalla {
    let caja = morph_caja(
        origen,
        Bounds::new(
            Point::new(gpui::px(0.0), gpui::px(0.0)),
            gpui::size(gpui::px(destino_ancho), gpui::px(destino_alto)),
        ),
        progreso,
        radio_barra,
        0.0,
    );
    MorphPantalla {
        izquierda: caja.izquierda,
        arriba: caja.arriba,
        ancho: caja.ancho,
        alto: caja.alto,
        radio: caja.radio,
        opacidad_panel: caja.opacidad_panel,
        fondo: caja.fondo,
        borde: caja.borde,
        desenfoque: caja.desenfoque,
    }
}

fn envolvente_resplandor(segundos: f32, duracion: Duration) -> f32 {
    let total = duracion.as_secs_f32();
    if total <= 0.0 {
        return 0.0;
    }
    let entrada = (segundos / SEGUNDOS_ENTRADA_RESPLANDOR).clamp(0.0, 1.0);
    let salida = ((total - segundos) / SEGUNDOS_SALIDA_RESPLANDOR).clamp(0.0, 1.0);
    entrada.min(salida)
}

impl Raiz {
    pub(crate) fn abrir_pantalla(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.orden_abierto = false;
        self.cerrar_popup_volumen_sin_animacion();
        if self.cola_modal.is_some()
            && self.origen_panel_cola == crate::ui::modales::OrigenColaPanel::Barra
        {
            self.cerrar_cola_sin_animacion();
        }
        if matches!(
            self.estado_pantalla,
            EstadoPantalla::Abriendo | EstadoPantalla::Abierta
        ) {
            return;
        }
        if self.cola.actual().is_none() {
            return;
        }
        self.letras_visibles = self.ajustes.letras_visibles;
        self.pestana_letras = self.ajustes.pestana_letras;
        self.soltar_velo_casetera();
        if self.letras_visibles {
            self.asegurar_letras(cx);
        }
        self.inclinacion_x = 0.0;
        self.inclinacion_y = 0.0;
        self.inclinacion_cercania = 0.0;
        self.objetivo_inclinacion_x = 0.0;
        self.objetivo_inclinacion_y = 0.0;
        self.objetivo_inclinacion_cercania = 0.0;
        self.inclinacion_salida = None;
        self.inclinacion_salida_inicio = None;
        self.inclinacion_ultimo_frame = None;
        self.inclinacion_animando = false;
        self.generacion_pantalla = self.generacion_pantalla.wrapping_add(1);
        let reduce = cx.reduce_motion();
        let desde = if matches!(self.estado_pantalla, EstadoPantalla::Cerrando) {
            self.progreso_pantalla.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.estado_pantalla = if reduce {
            EstadoPantalla::Abierta
        } else {
            EstadoPantalla::Abriendo
        };
        self.progreso_pantalla = if reduce { 1.0 } else { desde };
        self.progreso_inicio_pantalla = if reduce { 1.0 } else { desde };
        // Arranca en el primer frame real: medir desde el clic salta la curva
        // si el primer repintado llega tarde.
        self.inicio_pantalla = None;
        self.pantalla_inicio_diferido = false;
        self.pantalla_frame_activo = false;
        self.transicion_fondo = None;
        self.fondo_pantalla = None;
        self.paleta_pantalla_aplicada = None;
        self.paleta_pantalla_objetivo = None;
        self.generacion_paleta_pantalla = self.generacion_paleta_pantalla.wrapping_add(1);
        let foco = self.foco_pantalla.clone();
        window.focus(&foco, cx);
        cx.notify();
        if !reduce {
            self.programar_frame_pantalla(window, cx);
        }
    }

    fn programar_frame_pantalla(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pantalla_frame_activo {
            return;
        }
        self.pantalla_frame_activo = true;
        self.encolar_frame_pantalla(window, cx);
    }

    fn encolar_frame_pantalla(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let generacion = self.generacion_pantalla;
        let debil = cx.entity().downgrade();
        window.on_next_frame(move |window, cx| {
            debil
                .update(cx, |this, cx| {
                    if this.generacion_pantalla != generacion {
                        return;
                    }
                    let Some(inicio) = this.inicio_pantalla.or_else(|| {
                        matches!(
                            this.estado_pantalla,
                            EstadoPantalla::Abriendo | EstadoPantalla::Cerrando
                        )
                        .then(Instant::now)
                    }) else {
                        this.pantalla_frame_activo = false;
                        return;
                    };
                    if this.inicio_pantalla.is_none() {
                        if !this.pantalla_inicio_diferido {
                            this.pantalla_inicio_diferido = true;
                            this.encolar_frame_pantalla(window, cx);
                            cx.notify();
                            return;
                        }
                        this.inicio_pantalla = Some(inicio);
                        this.encolar_frame_pantalla(window, cx);
                        cx.notify();
                        return;
                    }
                    let reduce = cx.reduce_motion();
                    match this.estado_pantalla {
                        EstadoPantalla::Abriendo => {
                            let progreso = if reduce {
                                1.0
                            } else {
                                progreso_animacion_pantalla(
                                    true,
                                    this.progreso_inicio_pantalla,
                                    inicio.elapsed(),
                                )
                            };
                            this.progreso_pantalla = progreso;
                            cx.notify();
                            if progreso >= 1.0 {
                                this.estado_pantalla = EstadoPantalla::Abierta;
                                this.inicio_pantalla = None;
                                this.pantalla_frame_activo = false;
                                cx.notify();
                            } else {
                                this.encolar_frame_pantalla(window, cx);
                            }
                        }
                        EstadoPantalla::Cerrando => {
                            let progreso = if reduce {
                                0.0
                            } else {
                                progreso_animacion_pantalla(
                                    false,
                                    this.progreso_inicio_pantalla,
                                    inicio.elapsed(),
                                )
                            };
                            this.progreso_pantalla = progreso;
                            cx.notify();
                            if progreso <= 0.0 {
                                this.estado_pantalla = EstadoPantalla::Cerrada;
                                this.inicio_pantalla = None;
                                this.pantalla_frame_activo = false;
                                this.progreso_pantalla = 0.0;
                                this.inclinacion_animando = false;
                                this.modal_elegir_letra = None;
                                if this.modo_teclado {
                                    this.enfocar_primer_elemento_contenido(window, cx);
                                } else {
                                    let foco = this.foco_raiz.clone();
                                    window.focus(&foco, cx);
                                }
                                cx.notify();
                            } else {
                                this.encolar_frame_pantalla(window, cx);
                            }
                        }
                        _ => {
                            this.inicio_pantalla = None;
                            this.pantalla_frame_activo = false;
                        }
                    }
                })
                .ok();
        });
    }

    pub(crate) fn cerrar_pantalla(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.estado_pantalla,
            EstadoPantalla::Cerrada | EstadoPantalla::Cerrando
        ) {
            return;
        }
        self.generacion_pantalla = self.generacion_pantalla.wrapping_add(1);
        self.progreso_inicio_pantalla = self.progreso_pantalla.clamp(0.0, 1.0);
        self.estado_pantalla = EstadoPantalla::Cerrando;
        self.inicio_pantalla = Some(Instant::now());
        self.pantalla_frame_activo = false;
        self.modal_elegir_letra = None;
        self.inclinacion_animando = false;
        self.inclinacion_salida = None;
        self.inclinacion_salida_inicio = None;
        self.sacudida_inicio = None;
        self.sacudida_frame_activo = false;
        self.soltar_velo_casetera();
        self.cerrar_popup_volumen_sin_animacion();
        cx.notify();
    }

    /// Apaga el velo de hover de la carátula de la casetera sin fundido.
    pub(crate) fn soltar_velo_casetera(&mut self) {
        self.hover_portada_casetera = false;
        self.opacidad_velo_casetera = 0.0;
        self.generacion_velo_casetera = self.generacion_velo_casetera.wrapping_add(1);
    }

    /// Registra el hover de la carátula de la casetera y funde su velo (200 ms):
    /// así pausar/reproducir no reinicia una animación de entrada.
    pub(crate) fn fijar_hover_portada_casetera(
        &mut self,
        dentro: bool,
        cx: &mut Context<Self>,
    ) {
        if self.hover_portada_casetera == dentro {
            return;
        }
        self.hover_portada_casetera = dentro;
        self.generacion_velo_casetera = self.generacion_velo_casetera.wrapping_add(1);
        if cx.reduce_motion() {
            self.opacidad_velo_casetera = if dentro { 1.0 } else { 0.0 };
            cx.notify();
            return;
        }
        let generacion = self.generacion_velo_casetera;
        let desde = self.opacidad_velo_casetera;
        let hasta = if dentro { 1.0 } else { 0.0 };
        let duracion = MS_VELO_CASETERA as f32 / 1000.0;
        cx.spawn(async move |this, cx| {
            let inicio = Instant::now();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let avance = (inicio.elapsed().as_secs_f32() / duracion).clamp(0.0, 1.0);
                let suave = 1.0 - (1.0 - avance).powi(3);
                let valor = desde + (hasta - desde) * suave;
                let seguir = this
                    .update(cx, |this, cx| {
                        if this.generacion_velo_casetera != generacion {
                            return false;
                        }
                        this.opacidad_velo_casetera = valor;
                        cx.notify();
                        avance < 1.0
                    })
                    .unwrap_or(false);
                if !seguir {
                    break;
                }
            }
        })
        .detach();
    }

    /// Arranca la sacudida del casete al cambiar de pista.
    ///
    /// Solo con la casetera visible: en el casete suelto el parallax lo
    /// gobierna el puntero.
    pub(crate) fn sacudir_casete(&mut self, direccion: f32, cx: &mut Context<Self>) {
        if self.estado_pantalla != EstadoPantalla::Abierta
            || self.vista_casete_suelto
            || self.letras_visibles
            || cx.reduce_motion()
        {
            return;
        }
        self.sacudida_inicio = Some(Instant::now());
        self.sacudida_direccion = if direccion < 0.0 { -1.0 } else { 1.0 };
        cx.notify();
    }

    /// Pulso horizontal de la sacudida del casete.
    fn pulso_sacudida(&self) -> f32 {
        let Some(inicio) = self.sacudida_inicio else {
            return 0.0;
        };
        let duracion = MS_SACUDIDA_CASETE as f32 / 1000.0;
        let t = inicio.elapsed().as_secs_f32() / duracion;
        if t >= 1.0 {
            return 0.0;
        }
        pulso_sacudida_en(t, self.sacudida_direccion)
    }

    fn asegurar_frame_sacudida(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let activa = self
            .sacudida_inicio
            .is_some_and(|inicio| inicio.elapsed() < Duration::from_millis(MS_SACUDIDA_CASETE));
        if activa && !self.sacudida_frame_activo {
            self.sacudida_frame_activo = true;
            let debil = cx.entity().downgrade();
            window.on_next_frame(move |window, cx| {
                debil
                    .update(cx, |this, cx| this.paso_sacudida(window, cx))
                    .ok();
            });
        }
    }

    fn paso_sacudida(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sigue = self
            .sacudida_inicio
            .is_some_and(|inicio| inicio.elapsed() < Duration::from_millis(MS_SACUDIDA_CASETE));
        if sigue {
            cx.notify();
            let debil = cx.entity().downgrade();
            window.on_next_frame(move |window, cx| {
                debil
                    .update(cx, |this, cx| this.paso_sacudida(window, cx))
                    .ok();
            });
        } else {
            self.sacudida_inicio = None;
            self.sacudida_frame_activo = false;
            cx.notify();
        }
    }

    pub(crate) fn alternar_casete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.soltar_velo_casetera();
        self.sacudida_inicio = None;
        self.vista_casete_suelto = !self.vista_casete_suelto;
        self.ajustes.casete_clasico = self.vista_casete_suelto;
        self.persistir_ajustes(cx);
        self.objetivo_inclinacion_x = 0.0;
        self.objetivo_inclinacion_y = 0.0;
        self.objetivo_inclinacion_cercania = 0.0;
        self.inclinacion_salida = None;
        self.inclinacion_salida_inicio = None;
        self.inclinacion_ultimo_frame = None;
        self.inclinacion_animando = false;
        if cx.reduce_motion() {
            self.inclinacion_x = 0.0;
            self.inclinacion_y = 0.0;
            self.inclinacion_cercania = 0.0;
        } else if !self.vista_casete_suelto {
            // Al volver a la casetera el casete se asienta desde su última
            // inclinación en vez de saltar a plano.
            self.asentar_inclinacion(window, cx);
        }
        let foco = if self.vista_casete_suelto {
            self.foco_etiqueta_casete.clone()
        } else {
            self.foco_casetera.clone()
        };
        window.focus(&foco, cx);
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Inclinación del casete suelto
    // -----------------------------------------------------------------

    fn iniciar_bucle_inclinacion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.inclinacion_animando {
            return;
        }
        self.inclinacion_animando = true;
        self.inclinacion_ultimo_frame = None;
        let debil = cx.entity().downgrade();
        window.on_next_frame(move |window, cx| {
            debil
                .update(cx, |this, cx| this.paso_inclinacion(window, cx))
                .ok();
        });
    }

    pub(crate) fn fijar_objetivo_inclinacion(
        &mut self,
        objetivo: Inclinacion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cx.reduce_motion() || self.estado_pantalla != EstadoPantalla::Abierta {
            return;
        }
        if self.vista_casete_suelto {
            self.objetivo_inclinacion_x = objetivo.x.clamp(-1.0, 1.0);
            self.objetivo_inclinacion_y = objetivo.y.clamp(-1.0, 1.0);
            self.objetivo_inclinacion_cercania = objetivo.cercania.clamp(0.0, 1.0);
            self.inclinacion_salida = None;
            self.inclinacion_salida_inicio = None;
            self.iniciar_bucle_inclinacion(window, cx);
        }
    }

    /// Retorno suave de 280 ms con ease-out-quint desde la inclinación actual
    /// hasta plano.
    fn asentar_inclinacion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let en_reposo = self.inclinacion_x.abs() < 0.0005
            && self.inclinacion_y.abs() < 0.0005
            && self.inclinacion_cercania.abs() < 0.0005;
        if en_reposo {
            self.inclinacion_x = 0.0;
            self.inclinacion_y = 0.0;
            self.inclinacion_cercania = 0.0;
            self.inclinacion_salida = None;
            self.inclinacion_salida_inicio = None;
            self.inclinacion_animando = false;
            return;
        }
        self.inclinacion_salida =
            Some((self.inclinacion_x, self.inclinacion_y, self.inclinacion_cercania));
        self.inclinacion_salida_inicio = Some(Instant::now());
        self.inclinacion_animando = false;
        self.iniciar_bucle_inclinacion(window, cx);
    }

    pub(crate) fn reposar_inclinacion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.inclinacion_x = 0.0;
            self.inclinacion_y = 0.0;
            self.inclinacion_cercania = 0.0;
            self.inclinacion_salida = None;
            self.inclinacion_salida_inicio = None;
            self.inclinacion_animando = false;
            return;
        }
        if self.vista_casete_suelto {
            self.objetivo_inclinacion_x = 0.0;
            self.objetivo_inclinacion_y = 0.0;
            self.objetivo_inclinacion_cercania = 0.0;
            self.asentar_inclinacion(window, cx);
        }
    }

    fn paso_inclinacion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.estado_pantalla == EstadoPantalla::Cerrada
            || (!self.vista_casete_suelto && self.inclinacion_salida.is_none())
        {
            self.inclinacion_animando = false;
            return;
        }
        let mut pedir = true;
        if let (Some(inicio), Some((x0, y0, c0))) =
            (self.inclinacion_salida_inicio, self.inclinacion_salida)
        {
            let duracion = MS_ASENTAR as f32 / 1000.0;
            let avance = (inicio.elapsed().as_secs_f32() / duracion).clamp(0.0, 1.0);
            let factor = 1.0 - ease_out_quint(avance);
            self.inclinacion_x = x0 * factor;
            self.inclinacion_y = y0 * factor;
            self.inclinacion_cercania = c0 * factor;
            if avance >= 1.0 {
                self.inclinacion_x = 0.0;
                self.inclinacion_y = 0.0;
                self.inclinacion_cercania = 0.0;
                self.inclinacion_salida = None;
                self.inclinacion_salida_inicio = None;
                self.inclinacion_animando = false;
                pedir = false;
            }
        } else {
            let ahora = Instant::now();
            let dt = self
                .inclinacion_ultimo_frame
                .take()
                .map(|anterior| ahora.saturating_duration_since(anterior).as_secs_f32())
                .unwrap_or(1.0 / 60.0)
                .clamp(0.001, 0.05);
            self.inclinacion_ultimo_frame = Some(ahora);
            let factor = 1.0 - (-dt / TAU_SUAVIZADO).exp();
            self.inclinacion_x += (self.objetivo_inclinacion_x - self.inclinacion_x) * factor;
            self.inclinacion_y += (self.objetivo_inclinacion_y - self.inclinacion_y) * factor;
            self.inclinacion_cercania +=
                (self.objetivo_inclinacion_cercania - self.inclinacion_cercania) * factor;
            let distancia = (self.inclinacion_x - self.objetivo_inclinacion_x)
                .abs()
                .max((self.inclinacion_y - self.objetivo_inclinacion_y).abs())
                .max((self.inclinacion_cercania - self.objetivo_inclinacion_cercania).abs());
            if distancia <= EPS_ASENTADO {
                self.inclinacion_x = self.objetivo_inclinacion_x;
                self.inclinacion_y = self.objetivo_inclinacion_y;
                self.inclinacion_cercania = self.objetivo_inclinacion_cercania;
                self.inclinacion_animando = false;
                pedir = false;
            }
        }
        cx.notify();
        if pedir && self.inclinacion_animando {
            let debil = cx.entity().downgrade();
            window.on_next_frame(move |window, cx| {
                debil
                    .update(cx, |this, cx| this.paso_inclinacion(window, cx))
                    .ok();
            });
        }
    }

    // -----------------------------------------------------------------
    // Teclado y foco de la vista inmersiva
    // -----------------------------------------------------------------

    pub(crate) fn focos_pantalla(&mut self) -> Vec<FocusHandle> {
        let mut focos = Vec::new();
        // Orden visual de arriba abajo: topbar, contenido, seek, transporte y
        // volumen; dentro de cada fila, de izquierda a derecha.
        focos.push(self.foco_cerrar_pantalla.clone());
        focos.push(self.foco_info_pantalla.clone());
        focos.push(self.foco_letras_pantalla.clone());
        let hay_pista = self.cola.actual().is_some();
        if hay_pista && self.pista_actual_en_coleccion() {
            focos.push(self.foco_menu_pantalla.clone());
        }
        if !cfg!(target_os = "linux") {
            //NoRevisadoLinux: en Linux con barra nativa el botón no existe.
            focos.push(self.foco_minimizar_pantalla.clone());
        }
        focos.push(self.foco_bajar_pantalla.clone());
        if self.letras_visibles {
            let vista = self.letras_visibles_actuales();
            let sincronizada = vista.sincronizada;
            let muestra_scroll = !vista.lineas.is_empty()
                && !(self.pestana_letras == PestanaLetras::DelArchivo && sincronizada);
            let muestra_recentrar = self.pestana_letras == PestanaLetras::Sincronizadas
                && self
                    .direccion_recentrar_letras(&vista.lineas, sincronizada)
                    .is_some();
            focos.push(self.foco_tab_sinc.clone());
            focos.push(self.foco_tab_archivo.clone());
            focos.push(self.foco_buscar_letras.clone());
            if muestra_scroll {
                focos.push(self.foco_letras_scroll.clone());
            }
            if muestra_recentrar {
                focos.push(self.foco_subir_letras.clone());
            }
        } else if self.vista_casete_suelto {
            focos.push(self.foco_etiqueta_casete.clone());
        } else {
            if self.cola.actual().is_some() && self.ajustes.pildora_casetera {
                focos.push(self.foco_monitor_casetera.clone());
            }
            focos.push(self.foco_casetera.clone());
        }
        focos.push(self.foco_play_pantalla.clone());
        focos.push(self.foco_anterior_pantalla.clone());
        focos.push(self.foco_siguiente_pantalla.clone());
        focos.push(self.foco_seek_pantalla.clone());
        focos.push(self.foco_repetir_pantalla.clone());
        focos.push(self.foco_cola_pantalla.clone());
        focos.push(self.foco_bocina_pantalla.clone());
        if self.volumen_popup_abierto {
            focos.push(self.foco_porcentaje_pantalla.clone());
            focos.push(self.foco_volumen_pantalla.clone());
        }
        focos.push(self.foco_mini_pantalla.clone());
        focos
    }

    /// Devuelve `true` si la tecla la consumió la vista inmersiva.
    pub(crate) fn manejar_tecla_pantalla(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if matches!(
            self.estado_pantalla,
            EstadoPantalla::Cerrada | EstadoPantalla::Cerrando
        ) {
            return false;
        }
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        if self.foco_subir_letras.is_focused(window)
            && clave == "enter"
            && sin_mods
        {
            self.reanudar_letras(cx);
            window.focus(&self.foco_letras_scroll, cx);
            return true;
        }
        if self.foco_letras_scroll.is_focused(window)
            && matches!(
                clave,
                "enter" | "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
            )
            && self.teclado_letras(clave, mods, window, cx)
        {
            return true;
        }
        match clave {
            "escape" => {
                if self.modal_elegir_letra.is_some() {
                    self.cerrar_modal_letras(cx);
                } else if self.letras_visibles {
                    self.alternar_letras(window, cx);
                } else {
                    self.cerrar_pantalla(cx);
                }
                true
            }
            "tab" if !mods.alt && !mods.platform && !mods.control => {
                let focos = self.focos_pantalla();
                if focos.is_empty() {
                    return true;
                }
                let actual = focos.iter().position(|foco| foco.is_focused(window));
                let siguiente = match (actual, mods.shift) {
                    (Some(i), true) => (i + focos.len() - 1) % focos.len(),
                    (Some(i), false) => (i + 1) % focos.len(),
                    (None, _) => 0,
                };
                self.activar_modo_teclado(cx);
                window.focus(&focos[siguiente], cx);
                cx.notify();
                true
            }
            "enter" if sin_mods => {
                if self.ajustes.pildora_casetera
                    && self.foco_monitor_casetera.is_focused(window)
                {
                    self.ciclar_monitor_onda(cx);
                    return true;
                }
                if self.foco_casetera.is_focused(window)
                    || self.foco_etiqueta_casete.is_focused(window)
                {
                    self.alternar_casete(window, cx);
                    return true;
                }
                if self.foco_minimizar_pantalla.is_focused(window) {
                    window.minimize_window();
                    return true;
                }
                if self.foco_bajar_pantalla.is_focused(window) {
                    self.cerrar_pantalla(cx);
                    return true;
                }
                if self.foco_bocina_pantalla.is_focused(window) {
                    if self.volumen_popup_abierto && !self.volumen_popup_cerrando {
                        self.cerrar_popup_volumen_animado(cx);
                        self.volumen_popup_teclado = false;
                        self.hover_panel_volumen = false;
                    } else {
                        self.abrir_popup_volumen(cx);
                        self.volumen_popup_teclado = true;
                        let foco = self.foco_porcentaje_pantalla.clone();
                        window.focus(&foco, cx);
                    }
                    cx.notify();
                    return true;
                }
                if self.foco_porcentaje_pantalla.is_focused(window) {
                    self.abrir_edicion_volumen(true, window, cx);
                    return true;
                }
                if self.foco_buscar_letras.is_focused(window) {
                    self.abrir_modal_letras(window, cx);
                    return true;
                }
                if self.foco_tab_archivo.is_focused(window) {
                    self.elegir_pestana_letras(PestanaLetras::DelArchivo, cx);
                    return true;
                }
                if self.foco_tab_sinc.is_focused(window) {
                    self.elegir_pestana_letras(PestanaLetras::Sincronizadas, cx);
                    return true;
                }
                false
            }
            "up" | "down" | "left" | "right" if sin_mods => {
                // Con la vista abierta las flechas mueven el foco entre sus
                // controles en lugar de navegar listas de detrás.
                if self.modo_teclado {
                    let atras = matches!(clave, "up" | "left");
                    let focos = self.focos_pantalla();
                    if let Some(i) = focos.iter().position(|foco| foco.is_focused(window)) {
                        let siguiente = if atras {
                            (i + focos.len() - 1) % focos.len()
                        } else {
                            (i + 1) % focos.len()
                        };
                        window.focus(&focos[siguiente], cx);
                        cx.notify();
                    }
                }
                true
            }
            _ => false,
        }
    }

    // -----------------------------------------------------------------
    // Render
    // -----------------------------------------------------------------

    pub(crate) fn render_pantalla_completa(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if matches!(
            self.estado_pantalla,
            EstadoPantalla::Cerrada
        ) {
            return None;
        }
        // Si la animación quedó pendiente de ventana, se rearma aquí.
        if matches!(
            self.estado_pantalla,
            EstadoPantalla::Abriendo | EstadoPantalla::Cerrando
        ) && self.inicio_pantalla.is_some()
        {
            self.programar_frame_pantalla(window, cx);
        }
        let pista = self.cola.actual().cloned();
        let mut paleta_deseada = if self.ajustes.usa_colores_reproduccion() {
            if let Some(pista) = &pista {
                let caratula = pista.caratula.as_ref().or(pista.caratula_grande.as_ref());
                self.paleta_pantalla(caratula, cx)
            } else {
                PaletaAlbum::del_tema()
            }
        } else {
            PaletaAlbum::del_tema()
        };
        if !self.ajustes.usa_fondos_color() {
            paleta_deseada.fondo = fondo();
        }
        // La paleta se asienta: en saltos rápidos de pista se mantiene la
        // última aplicada hasta que pasan MS_ESPERA_PALETA_PANTALLA sin otro
        // cambio; así fondo, acento y placas cambian una sola vez.
        if self.paleta_pantalla_aplicada.is_none() {
            self.paleta_pantalla_aplicada = Some(paleta_deseada);
            self.paleta_pantalla_objetivo = Some(paleta_deseada);
        } else if self.paleta_pantalla_aplicada != Some(paleta_deseada) {
            if self.paleta_pantalla_objetivo != Some(paleta_deseada) {
                self.paleta_pantalla_objetivo = Some(paleta_deseada);
                self.generacion_paleta_pantalla =
                    self.generacion_paleta_pantalla.wrapping_add(1);
                let generacion = self.generacion_paleta_pantalla;
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(MS_ESPERA_PALETA_PANTALLA))
                        .await;
                    this.update(cx, |this, cx| {
                        if this.generacion_paleta_pantalla == generacion
                            && this.paleta_pantalla_objetivo == Some(paleta_deseada)
                        {
                            this.paleta_pantalla_aplicada = Some(paleta_deseada);
                            cx.notify();
                        }
                    })
                    .ok();
                })
                .detach();
            }
        } else {
            self.paleta_pantalla_objetivo = Some(paleta_deseada);
        }
        let paleta = self.paleta_pantalla_aplicada.unwrap_or(paleta_deseada);
        let usa_fondo_color = self.ajustes.usa_colores_reproduccion()
            && self.ajustes.usa_fondos_color();
        let fondo_deseado = if usa_fondo_color {
            color(paleta.fondo)
        } else {
            color(fondo())
        };
        if usa_fondo_color {
            if self.fondo_pantalla.is_none() {
                self.fondo_pantalla = Some(fondo_deseado);
                self.transicion_fondo = None;
            } else if let Some(actual) = self.fondo_pantalla {
                let distinto = (actual.h - fondo_deseado.h).abs() > 0.001
                    || (actual.s - fondo_deseado.s).abs() > 0.001
                    || (actual.l - fondo_deseado.l).abs() > 0.001
                    || (actual.a - fondo_deseado.a).abs() > 0.001;
                if distinto {
                    let ahora = Instant::now();
                    let desde = self
                        .transicion_fondo
                        .filter(|t| t.desde != t.hacia)
                        .map_or(actual, |t| t.color_en(ahora));
                    self.generacion_fondo_pantalla =
                        self.generacion_fondo_pantalla.wrapping_add(1);
                    self.fondo_pantalla = Some(fondo_deseado);
                    self.transicion_fondo = if cx.reduce_motion() {
                        None
                    } else {
                        Some(TransicionFondo {
                            desde,
                            hacia: fondo_deseado,
                            generacion: self.generacion_fondo_pantalla,
                            inicio: ahora,
                        })
                    };
                }
            }
        } else {
            self.fondo_pantalla = None;
            self.transicion_fondo = None;
        }
        let transicion_fondo_actual = self.transicion_fondo;
        let fondo_base = self
            .fondo_pantalla
            .unwrap_or_else(|| color(fondo()));
        let fondo_inicial = transicion_fondo_actual.map_or(fondo_base, |t| t.desde);
        let acento = color(paleta.acento);
        let texto_c = color(paleta.texto);
        let tenue_c = color(paleta.texto_tenue);
        let panel_alt_c = color(paleta.panel_alt);
        let borde_c = color(paleta.borde);
        let debil = cx.entity().downgrade();

        let menu_fallback_x =
            f32::from(window.viewport_size().width) - crate::tema::escalar(8.0);
        let reproduciendo = self.reproduciendo;
        let repetir_actual = self.repetir_actual;
        let porcentaje_volumen = (self.volumen * 100.0).round() as i32;
        let silenciado = self.volumen <= 0.0;
        let fraccion_progreso = self.fraccion_progreso();
        let tiempo_actual = crate::utils::formatear::duracion(self.posicion);
        let total = pista.as_ref().map(|p| p.duracion).unwrap_or_default();
        let tiempo_total = crate::utils::formatear::duracion(total);
        let ancho_tiempo = ancho_tiempo(&tiempo_actual, &tiempo_total);
        let puede_anterior = self.puede_anterior();
        let puede_siguiente = self.puede_siguiente();
        let en_coleccion = pista.is_some() && self.pista_actual_en_coleccion();

        // --- Cabecera ---
        let debil_cerrar = debil.clone();
        let boton_cerrar = BotonPixelado::nuevo(
            "pantalla_quitar",
            RUTA_ICONO_QUITAR,
            false,
            move |_, window, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.quitar_cola(window, cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .glifo(ICONO_M)
        .etiqueta(cadena(Clave::ComunQuitarCola))
        .foco(self.foco_cerrar_pantalla.clone());
        let debil_info = debil.clone();
        let boton_info = BotonPixelado::nuevo(
            "pantalla_info",
            RUTA_ICONO_INFO,
            false,
            move |_, _, cx| {
                debil_info
                    .update(cx, |this, cx| this.abrir_info_pista(cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .glifo(ICONO_M)
        .etiqueta(cadena(Clave::InfoTitulo))
        .foco(self.foco_info_pantalla.clone());
        let debil_letras = debil.clone();
        let boton_letras = BotonPixelado::nuevo(
            "pantalla_letras",
            RUTA_ICONO_LETRAS,
            self.letras_visibles,
            move |_, window, cx| {
                debil_letras
                    .update(cx, |this, cx| this.alternar_letras(window, cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .glifo(ICONO_M)
        .etiqueta(cadena(Clave::LetrasPestanaLetras))
        .foco(self.foco_letras_pantalla.clone());
        let debil_cola = debil.clone();
        let boton_cola = BotonPixelado::nuevo(
            "pantalla_cola",
            RUTA_ICONO_COLA,
            false,
            move |_, window, cx| {
                debil_cola
                    .update(cx, |this, cx| {
                        this.alternar_cola_modal(OrigenColaPanel::Reproductor, window, cx)
                    })
                    .ok();
            },
        )
        .paleta(paleta)
        .glifo(ICONO_M)
        .etiqueta(cadena(Clave::CategoriaCola))
        .foco(self.foco_cola_pantalla.clone());
        let bounds_menu = Rc::new(Cell::new(Bounds::<gpui::Pixels>::default()));
        let bounds_menu_pintura = Rc::clone(&bounds_menu);
        let boton_menu = if let Some(pista) = pista.as_ref().filter(|_| en_coleccion) {
            let debil_menu = debil.clone();
            let ruta_menu = pista.ruta.clone();
            let titulo_menu = pista.titulo.clone();
            let ancla = div()
                .relative()
                .child(
                    BotonPixelado::nuevo(
                        "pantalla_menu_pista",
                        RUTA_ICONO_MENU,
                        false,
                        move |_, _, cx| {
                            let rect = bounds_menu.get();
                            let posicion = if f32::from(rect.size.width) > 0.5 {
                                // El borde derecho del botón es el ancla: el
                                // menú queda alineado a la derecha y su máscara
                                // crece desde esa esquina.
                                Point::new(
                                    gpui::px(f32::from(rect.right())),
                                    gpui::px(f32::from(rect.bottom()) + crate::tema::escalar(4.0)),
                                )
                            } else {
                                Point::new(
                                    gpui::px(menu_fallback_x),
                                    gpui::px(crate::tema::escalar(48.0)),
                                )
                            };
                            debil_menu
                                .update(cx, |this, cx| {
                                    this.abrir_menu_cancion(
                                        ruta_menu.clone(),
                                        titulo_menu.clone(),
                                        crate::ui::menus::OrigenCancion::Reproductor,
                                        None,
                                        None,
                                        None,
                                        posicion,
                                        cx,
                                    );
                                    if let Some(menu) = this.menu_cancion.as_mut() {
                                        menu.anclar_derecha = true;
                                    }
                                })
                                .ok();
                        },
                    )
                    .paleta(paleta)
                    .glifo(ICONO_M)
                    .etiqueta(cadena(Clave::ComunOpciones))
                    .foco(self.foco_menu_pantalla.clone()),
                )
                .child(
                    canvas(
                        move |bounds, _, _| bounds_menu_pintura.set(bounds),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                );
            con_tooltip(
                SharedString::from("tip-pantalla-menu"),
                cadena(Clave::ComunOpciones),
                ancla,
            )
            .into_any_element()
        } else {
            div().into_any_element()
        };
        let boton_minimizar = if !crate::utils::ventana::barra_nativa(window) {
            //NoRevisadoLinux: en Linux con barra nativa no se pinta.
            Some(
                con_tooltip(
                    SharedString::from("tip-pantalla-minimizar"),
                    cadena(Clave::ComunMinimizar),
                    BotonPixelado::nuevo(
                        "pantalla_minimizar",
                        RUTA_ICONO_MINIMIZAR,
                        false,
                        move |_, window, _cx| {
                            window.minimize_window();
                        },
                    )
                    .paleta(paleta)
                    .glifo(ICONO_M)
                    .etiqueta(cadena(Clave::ComunMinimizar))
                    .foco(self.foco_minimizar_pantalla.clone()),
                )
                .into_any_element(),
            )
        } else {
            None
        };
        let debil_bajar = debil.clone();
        let boton_bajar = con_tooltip(
            SharedString::from("tip-pantalla-bajar"),
            cadena(Clave::VistaMinimizar),
            BotonPixelado::nuevo(
                "pantalla_bajar",
                RUTA_ICONO_FLECHA_ABAJO,
                false,
                move |_, _, cx| {
                    debil_bajar
                        .update(cx, |this, cx| this.cerrar_pantalla(cx))
                        .ok();
                },
            )
            .glifo(ICONO_M)
            .paleta(paleta)
            .etiqueta(cadena(Clave::VistaMinimizar))
            .foco(self.foco_bajar_pantalla.clone()),
        );

        let titulo_pagina = if self.letras_visibles {
            cadena(Clave::LetrasPestanaLetras)
        } else {
            cadena(Clave::LetrasPestanaCasete)
        };
        let cabecera = div()
            .relative()
            .flex()
            .items_center()
            .w_full()
            .px(px(ESPACIO_S))
            .pt(px(ESPACIO_S))
            // Franja superior de arrastre: con la ventana maximizada Windows
            // pide HTCAPTION hasta el borde; el relleno de 6 px dejaba un hueco
            // muerto entre el borde y los botones/zonas de arrastre.
            .child(
                div()
                    .id("pantalla_cabecera_arrastre")
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(6.0))
                    .occlude()
                    //NoRevisadoLinux: en Linux el arrastre lo lleva el gestor.
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .flex_1()
                    .h_full()
                    .child(con_tooltip(
                        SharedString::from("tip-pantalla-cerrar"),
                        cadena(Clave::ComunQuitarCola),
                        boton_cerrar,
                    ))
                    .child(con_tooltip(
                        SharedString::from("tip-pantalla-info"),
                        cadena(Clave::InfoTitulo),
                        boton_info,
                    ))
                    // Hueco libre de la columna izquierda: también arrastra.
                    //NoRevisadoLinux: en Linux el arrastre lo lleva el gestor.
                    .child(
                        div()
                            .id("pantalla_acciones_izquierda")
                            .flex_1()
                            .h(px(ALTO_CABECERA))
                            .occlude()
                            .window_control_area(WindowControlArea::Drag),
                    ),
            )
            .child(
                div()
                    .id("pantalla_titulo")
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(ESPACIO_S))
                    .h(px(ALTO_CABECERA))
                    .flex_shrink_0()
                    // Título central: zona de arrastre sin envolver botones.
                    //NoRevisadoLinux: en Linux el arrastre lo lleva el gestor.
                    .occlude()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .font_family(FAMILIA_FUENTE)
                            .text_size(px(TEXTO_L))
                            .text_color(acento)
                            .child(titulo_pagina),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(ESPACIO_S))
                    .flex_1()
                    .h_full()
                    // Hueco libre de la columna derecha: también arrastra.
                    //NoRevisadoLinux: en Linux el arrastre lo lleva el gestor.
                    .child(
                        div()
                            .id("pantalla_acciones_derecha")
                            .flex_1()
                            .h(px(ALTO_CABECERA))
                            .occlude()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(con_tooltip(
                        SharedString::from("tip-pantalla-letras"),
                        cadena(Clave::LetrasPestanaLetras),
                        boton_letras,
                    ))
                    .child(boton_menu)
                    .children(boton_minimizar)
                    .child(boton_bajar),
            );

        // --- Contenido central ---
        let contenido: AnyElement = if self.letras_visibles {
            self.render_lector_letras(paleta, window, cx)
        } else {
            self.render_casete(paleta, pista.as_ref(), window, cx)
        };
        if self.sacudida_inicio.is_some() && !self.letras_visibles {
            self.asegurar_frame_sacudida(window, cx);
        }

        // --- Controles inferiores ---
        let debil_mini = debil.clone();
        let boton_mini = BotonPixelado::nuevo(
            "pantalla_mini",
            RUTA_ICONO_MINI,
            false,
            move |_, window, cx| {
                debil_mini
                    .update(cx, |this, cx| this.abrir_mini(window, cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .etiqueta(cadena(Clave::MiniAbrir))
        .foco(self.foco_mini_pantalla.clone());
        let debil_anterior = debil.clone();
        let boton_anterior = BotonPixelado::nuevo(
            "pantalla_anterior",
            RUTA_ICONO_ANTERIOR,
            false,
            move |_, _, cx| {
                debil_anterior
                    .update(cx, |this, cx| this.anterior(cx))
                    .ok();
            },
        )
        .grande()
        .paleta(paleta)
        .etiqueta(cadena(Clave::SistemaAnterior))
        .foco(self.foco_anterior_pantalla.clone())
        .atenuar_deshabilitado()
        .deshabilitado(!puede_anterior);
        let icono_play = if reproduciendo {
            RUTA_ICONO_PAUSA
        } else if pista.is_none() && !self.canciones.is_empty() {
            RUTA_ICONO_MEZCLAR
        } else {
            RUTA_ICONO_PLAY
        };
        let debil_play = debil.clone();
        let boton_play = BotonPixelado::nuevo(
            "pantalla_play",
            icono_play,
            true,
            move |_, _, cx| {
                debil_play
                    .update(cx, |this, cx| this.alternar_reproduccion(cx))
                    .ok();
            },
        )
        .grande()
        .ampliar(AUMENTO_BOTON_PLAY)
        .paleta(paleta)
        .etiqueta(if reproduciendo {
            cadena(Clave::ComunPausa)
        } else {
            cadena(Clave::ComunReproducir)
        })
        .foco(self.foco_play_pantalla.clone())
        .redondo(!reproduciendo);
        let debil_siguiente = debil.clone();
        let boton_siguiente = BotonPixelado::nuevo(
            "pantalla_siguiente",
            RUTA_ICONO_SIGUIENTE,
            false,
            move |_, _, cx| {
                debil_siguiente
                    .update(cx, |this, cx| this.siguiente(cx))
                    .ok();
            },
        )
        .grande()
        .paleta(paleta)
        .etiqueta(cadena(Clave::SistemaSiguiente))
        .foco(self.foco_siguiente_pantalla.clone())
        .atenuar_deshabilitado()
        .deshabilitado(!puede_siguiente);
        let debil_repetir = debil.clone();
        let boton_repetir = BotonPixelado::nuevo(
            "pantalla_repetir",
            RUTA_ICONO_REPETIR,
            repetir_actual,
            move |_, _, cx| {
                debil_repetir
                    .update(cx, |this, cx| this.alternar_repetir(cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .etiqueta(cadena(Clave::ComunRepetir))
        .foco(self.foco_repetir_pantalla.clone());
        // Fila de seek + volumen.
        let foco_seek = self.foco_seek_pantalla.clone();
        let debil_seek = debil.clone();
        let debil_rueda_seek = debil.clone();
        let bounds_seek = Rc::clone(&self.bounds_progreso_inmersiva);
        let carril_seek = CarrilDeslizador::nuevo(
            "progreso-pantalla",
            fraccion_progreso,
            bounds_seek,
            move |fraccion, _window, cx| {
                debil_seek
                    .update(cx, |this, cx| this.buscar_fraccion(fraccion, cx))
                    .ok();
            },
        )
        .foco(foco_seek.clone())
        .mediano()
        .relleno(acento)
        .carril_paleta(panel_alt_c)
        .resalte_foco(color(paleta.hover()))
        .etiqueta(cadena(Clave::CarrilProgreso))
        .al_rueda(move |evento, _window, cx| {
            debil_rueda_seek
                .update(cx, |this, cx| this.rueda_progreso(evento, cx))
                .ok();
            cx.stop_propagation();
        });
        let bloque_seek = div()
            .relative()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .w_full()
            .child(
                div()
                    .w(px(ancho_tiempo))
                    .flex_shrink_0()
                    .flex()
                    .justify_end()
                    .text_size(px(TEXTO_M))
                    .text_color(tenue_c)
                    .child(tiempo_actual),
            )
            .child(div().flex_1().min_w(px(0.0)).child(carril_seek))
            .child(
                div()
                    .w(px(ancho_tiempo))
                    .flex_shrink_0()
                    .flex()
                    .justify_start()
                    .text_size(px(TEXTO_M))
                    .text_color(tenue_c)
                    .child(tiempo_total),
            );

        // Volumen: bocina + mismo popup vertical que la barra.
        let debil_bocina = debil.clone();
        let debil_bocina_hover = debil.clone();
        let debil_carril_vol = debil.clone();
        let debil_rueda_vol = debil.clone();
        let debil_iniciar_vol = debil.clone();
        let debil_soltar_vol = debil.clone();
        let bounds_vol = Rc::clone(&self.bounds_volumen_inmersiva);
        let foco_vol = self.foco_volumen_pantalla.clone();
        let boton_bocina = BotonPixelado::nuevo(
            "pantalla_bocina",
            if silenciado {
                RUTA_ICONO_MUTE
            } else {
                RUTA_ICONO_VOLUMEN
            },
            false,
            move |_, _, cx| {
                debil_bocina
                    .update(cx, |this, cx| this.alternar_silencio(cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .etiqueta(cadena(Clave::CarrilVolumen))
        .foco(self.foco_bocina_pantalla.clone());
        let carril_vol = CarrilDeslizador::nuevo(
            "volumen-pantalla",
            self.volumen,
            bounds_vol,
            move |fraccion, _window, cx| {
                debil_carril_vol
                    .update(cx, |this, cx| this.fijar_volumen(fraccion, cx))
                    .ok();
            },
        )
        .vertical(crate::comps::deslizador::LARGO_CARRIL_VERTICAL)
        .foco(foco_vol.clone())
        .relleno(acento)
        .carril_paleta(panel_alt_c)
        .resalte_foco(color(paleta.hover()))
        .etiqueta(cadena(Clave::CarrilVolumen))
        .al_iniciar(move |_window, cx| {
            debil_iniciar_vol
                .update(cx, |this, cx| {
                    this.arrastrando_volumen = true;
                    this.volumen_popup_generacion =
                        this.volumen_popup_generacion.wrapping_add(1);
                    cx.notify();
                })
                .ok();
        })
        .al_soltar(move |window, cx| {
            let posicion = window.mouse_position();
            debil_soltar_vol
                .update(cx, |this, cx| {
                    this.soltar_carril_volumen(posicion, cx);
                    cx.notify();
                })
                .ok();
        })
        .al_rueda(move |evento, _window, cx| {
            debil_rueda_vol
                .update(cx, |this, cx| this.rueda_volumen(evento, cx))
                .ok();
            cx.stop_propagation();
        });
        let porcentaje = porcentaje_editable(
            "porcentaje-pantalla",
            porcentaje_volumen,
            true,
            self.volumen_editando.as_ref().filter(|ed| ed.en_pantalla),
            &self.foco_porcentaje_pantalla,
            texto_c,
            acento,
            debil.clone(),
            window,
            cx,
        );
        let popup_volumen = if self.volumen_popup_abierto {
            panel_popup_volumen(
                "popup_volumen_pantalla",
                porcentaje,
                carril_vol.into_any_element(),
                Rc::clone(&self.bounds_popup_volumen),
                debil.clone(),
                self.volumen_popup_animacion,
                self.volumen_popup_cerrando,
                borde_c,
                window,
                cx,
            )
        } else {
            div().into_any_element()
        };
        let bounds_bocina_pintura = Rc::clone(&self.bounds_bocina_pantalla);
        let bloque_bocina = div()
            .relative()
            .flex()
            .items_center()
            .child(
                div()
                    .id("bocina-pantalla-zona")
                    .relative()
                    .child(
                        canvas(
                            move |bounds, _, _| bounds_bocina_pintura.set(bounds),
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                    .on_hover(move |hovered, _window, cx| {
                        debil_bocina_hover
                            .update(cx, |this, cx| {
                                if *hovered {
                                    this.abrir_popup_volumen(cx);
                                } else {
                                    this.cerrar_popup_volumen_si_lejos(cx);
                                }
                            })
                            .ok();
                    })
                    .child(boton_bocina),
            )
            .child(gpui::deferred(popup_volumen));

        let grupo_transporte = div()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .flex_shrink_0()
            .child(boton_play)
            .child(boton_anterior)
            .child(boton_siguiente);
        let (ancho_izq, ancho_der) = anchos_barra_inferior();
        let ancho_ventana_diseno = a_diseno(f32::from(window.viewport_size().width));
        let disponible = (ancho_ventana_diseno - 2.0 * ESPACIO_M).max(0.0);
        let ancho_centro_max = ANCHO_MAX_BARRA_FLOTANTE + 2.0 * ESPACIO_S;
        let centrado = seek_centrado(disponible, ancho_izq, ancho_der);
        let barra_inferior = div()
            .flex()
            .items_center()
            .w_full()
            .px(px(ESPACIO_M))
            .pb(px(ESPACIO_M))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_start()
                    .when(centrado, |el| el.flex_1().min_w(px(0.0)))
                    .when(!centrado, |el| el.flex_shrink_0())
                    .child(grupo_transporte),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(ESPACIO_S))
                    .when(centrado, |el| {
                        el.flex_shrink_0().w(px(ancho_centro_max))
                    })
                    .when(!centrado, |el| el.flex_1().min_w(px(0.0)))
                    .child(
                        div()
                            .w_full()
                            .when(centrado, |el| {
                                el.max_w(px(ANCHO_MAX_BARRA_FLOTANTE))
                            })
                            .child(bloque_seek),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .when(centrado, |el| el.flex_1().min_w(px(0.0)))
                    .when(!centrado, |el| el.flex_shrink_0())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_shrink_0()
                            .gap(px(ESPACIO_S))
                            .child(con_tooltip(
                                SharedString::from("tip-pantalla-repetir"),
                                cadena(Clave::ComunRepetir),
                                boton_repetir,
                            ))
                            .child(con_tooltip(
                                SharedString::from("tip-pantalla-cola"),
                                cadena(Clave::CategoriaCola),
                                boton_cola,
                            ))
                            .child(bloque_bocina)
                            .child(con_tooltip(
                                SharedString::from("tip-pantalla-mini"),
                                cadena(Clave::MiniAbrir),
                                boton_mini,
                            )),
                    ),
            );

        let progreso = self.progreso_pantalla.clamp(0.0, 1.0);
        let tamano_ventana = window.viewport_size();
        let ancho_ventana_px = f32::from(tamano_ventana.width);
        let alto_ventana_px = f32::from(tamano_ventana.height);
        let bounds_barra = self.bounds_barra_reproductor.get();
        let origen = if f32::from(bounds_barra.size.width) > 0.5
            && f32::from(bounds_barra.size.height) > 0.5
        {
            bounds_barra
        } else {
            Bounds::new(
                Point::new(gpui::px(0.0), gpui::px(0.0)),
                gpui::size(gpui::px(ancho_ventana_px), gpui::px(alto_ventana_px)),
            )
        };
        let caja = morph_pantalla(
            origen,
            ancho_ventana_px,
            alto_ventana_px,
            progreso,
            f32::from(px(RADIO_TARJETA)),
        );
        let fondo_mezcla = mezclar_hsla(
            panel_traslucido(ALFA_BARRA_FLOTANTE),
            fondo_inicial,
            caja.fondo,
        );
        let fondo_caja = Hsla {
            a: fondo_mezcla.a * caja.fondo,
            ..fondo_mezcla
        };
        let mut caja_morph = div()
            .absolute()
            .left(gpui::px(caja.izquierda))
            .top(gpui::px(caja.arriba))
            .w(gpui::px(caja.ancho))
            .h(gpui::px(caja.alto))
            .rounded(gpui::px(caja.radio))
            .overflow_hidden()
            .bg(fondo_caja);
        let borde_interior = if caja.borde > 0.001 {
            caja_morph = caja_morph.border_1().border_color(Hsla {
                a: caja.borde,
                ..color(crate::tema::borde())
            });
            1.0
        } else {
            0.0
        };
        if caja.desenfoque {
            caja_morph =
                caja_morph.backdrop_blur(px(DESENFOQUE_BARRA_FLOTANTE));
        }
        // El contenido se queda fijo a tamaño de ventana y la caja lo recorta:
        // así no se recompone mientras crece (mismo truco que los menús).
        // El fundido de fondo va en una capa hija propia: envolver toda la
        // inmersiva en un `with_animation` con id por generación cambiaba el
        // id global de sus descendientes y reiniciaba sus estados (el fundido
        // de la carátula de la casetera volvía a empezar: parpadeo).
        let mut capa_contenido = div()
            .absolute()
            .left(gpui::px(-(caja.izquierda + borde_interior)))
            .top(gpui::px(-(caja.arriba + borde_interior)))
            .w(gpui::px(ancho_ventana_px))
            .h(gpui::px(alto_ventana_px))
            .flex()
            .flex_col()
            .opacity(caja.opacidad_panel);
        if let Some(transicion) = transicion_fondo_actual
            && transicion.desde != transicion.hacia
        {
            capa_contenido = capa_contenido.child(
                div()
                    .absolute()
                    .inset_0()
                    .with_animation(
                        SharedString::from(format!(
                            "fondo_pantalla_{}",
                            transicion.generacion
                        )),
                        Animation::new(Duration::from_millis(MS_FUNDIDO_FONDO)),
                        move |el, progreso| {
                            el.bg(mezclar_hsla(
                                transicion.desde,
                                transicion.hacia,
                                ease_in_out(progreso),
                            ))
                        },
                    ),
            );
        }
        let altura_casete = altura_casete_pantalla(
            a_diseno(alto_ventana_px),
            a_diseno(ancho_ventana_px),
            self.vista_casete_suelto,
        );
        let desplazamiento_casete = desplazamiento_entrada_casete(
            self.estado_pantalla,
            self.letras_visibles,
            self.inicio_pantalla
                .map(|inicio| inicio.elapsed())
                .unwrap_or_default(),
            altura_casete,
        );
        let capa_contenido = capa_contenido
            .child(cabecera)
            .child(
                div()
                    .relative()
                    .top(px(desplazamiento_casete))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .justify_center()
                    .child(contenido),
            )
            .child(barra_inferior);
        let overlay = div()
            .id("pantalla-inmersiva")
            .occlude()
            .track_focus(&self.foco_pantalla)
            .absolute()
            .inset_0()
            .text_color(texto_c)
            .font_family(FAMILIA_UI)
            .child(caja_morph.child(capa_contenido))
            .into_any_element();
        Some(overlay)
    }

    /// Placas a pintar para `clave`: el juego exacto si está en caché; si no,
    /// el anterior como respaldo visual mientras se rasteriza uno nuevo (un
    /// solo trabajo en vuelo; si la pista cambia antes, el resultado se
    /// descarta y se lanza el de la clave vigente).
    fn placas_casete_para_render(
        &mut self,
        clave: ClavePlacasCasete,
        cx: &mut Context<Self>,
    ) -> Option<ImagenesCasete> {
        let (imagenes, exacta) = self.placas_casete.para_render(clave);
        self.placas_casete_deseada = Some(clave);
        if !exacta
            && self.placas_casete_preparando.is_none()
            && self.placas_casete_fallo != Some(clave)
        {
            self.lanzar_placas_casete(clave, cx);
        }
        imagenes
    }

    fn lanzar_placas_casete(&mut self, clave: ClavePlacasCasete, cx: &mut Context<Self>) {
        self.placas_casete_preparando = Some(clave);
        self.placas_casete_fallo = None;
        self.generacion_placas_casete = self.generacion_placas_casete.wrapping_add(1);
        let generacion = self.generacion_placas_casete;
        let renderizador = cx.svg_renderer();
        cx.spawn(async move |this, cx| {
            let imagenes = cx
                .background_spawn(async move {
                    let renderizador = renderizador.clone();
                    preparar_placas_casete(clave.acento, clave.ancho_fisico, &renderizador)
                })
                .await;
            this.update(cx, |this, cx| {
                if this.generacion_placas_casete != generacion {
                    if let Some(imagenes) = imagenes {
                        soltar_imagenes_casete(imagenes, cx);
                    }
                    return;
                }
                this.placas_casete_preparando = None;
                let deseada = this.placas_casete_deseada;
                match imagenes {
                    Some(imagenes) if deseada == Some(clave) => {
                        let salen = this.placas_casete.guardar(clave, imagenes);
                        for juego in salen {
                            soltar_imagenes_casete(juego, cx);
                        }
                        cx.notify();
                    }
                    Some(imagenes) => {
                        // La pista o el tamaño cambiaron mientras se rasterizaba.
                        soltar_imagenes_casete(imagenes, cx);
                        if let Some(nueva) = deseada {
                            this.lanzar_placas_casete(nueva, cx);
                        }
                    }
                    None => {
                        // Fallo de resvg: no reintentar en bucle con la misma clave.
                        if deseada == Some(clave) {
                            this.placas_casete_fallo = Some(clave);
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn render_casete(
        &mut self,
        paleta: PaletaAlbum,
        pista: Option<&crate::coleccion::models::Pista>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let tenue_c = color(paleta.texto_tenue);
        let borde_c = color(paleta.borde);
        let panel_alt_c = color(paleta.panel_alt);
        let debil = cx.entity().downgrade();
        let ancho_ventana = a_diseno(f32::from(window.viewport_size().width));
        let alto_ventana = a_diseno(f32::from(window.viewport_size().height));
        let reproduciendo = self.reproduciendo;
        let total = pista.map(|p| p.duracion).unwrap_or_default();
        let avance = self.posicion.as_secs_f32()
            + if reproduciendo {
                self.desfase_reloj()
            } else {
                0.0
            };
        let progreso = if total.is_zero() {
            0.0
        } else {
            (avance / total.as_secs_f32()).clamp(0.0, 1.0)
        };
        let inclinacion = if cx.reduce_motion() {
            Inclinacion::default()
        } else {
            Inclinacion {
                x: self.inclinacion_x,
                y: self.inclinacion_y,
                cercania: self.inclinacion_cercania,
            }
        };

        // Nivel del vúmetro y resplandor.
        let nivel_pista = if reproduciendo {
            let nivel = self
                .motor
                .as_ref()
                .map_or(0.0, |motor| intensidad_vu(motor.nivel()));
            nivel * envolvente_resplandor(avance, total)
        } else {
            0.0
        };
        let intensidad_resplandor = if self.ajustes.efecto_resplandor {
            nivel_pista
        } else {
            0.0
        };
        let intensidad_carretes = if reproduciendo {
            let nivel = nivel_pista.clamp(0.0, 1.0);
            self.ultima_intensidad_carretes = nivel;
            nivel
        } else {
            self.ultima_intensidad_carretes
        };

        let alto_casete = alto_casete_pantalla(alto_ventana);
        let relleno = relleno_casetera(alto_casete);
        let relleno_h = relleno_horizontal_casetera(alto_casete);
        let ancho_casete = ancho_casete_pantalla(alto_casete, ancho_ventana);
        let clave_placas = ClavePlacasCasete::nueva(
            paleta.acento,
            ancho_casete,
            window.scale_factor() * crate::tema::escala_ui(),
        );
        let placas_casete = self.placas_casete_para_render(clave_placas, cx);

        if self.vista_casete_suelto {
            // --- Casete suelto (responde al puntero) ---
            let ancho = ancho_casete;
            let caratula = pista
                .and_then(|p| p.caratula.as_ref().or(p.caratula_grande.as_ref()));
            let etiqueta = pista.map(|pista| EtiquetaCasete {
                caratula,
                artista: artista_visible(&pista.artista).to_string(),
                titulo: pista.titulo.clone(),
                album: pista.album.clone(),
                acento,
                texto: sobre_acento,
            });
            let enfocada = self.modo_teclado
                && self.foco_etiqueta_casete.is_focused(window);
            let casete = render_casete(
                progreso,
                total,
                ancho,
                inclinacion,
                inclinacion,
                acento,
                etiqueta,
                enfocada,
                true,
                placas_casete,
            );
            let bounds = Rc::new(std::cell::Cell::new(Bounds::default()));
            let bounds_pintura = Rc::clone(&bounds);
            let bounds_mover = Rc::clone(&bounds);
            let bounds_hover = Rc::clone(&bounds);
            let debil_mover = debil.clone();
            let debil_entrar = debil.clone();
            let debil_salir = debil.clone();
            let debil_clic = debil.clone();
            let debil_foco = self.foco_etiqueta_casete.clone();
            let caja = div()
                .id("casete-suelto")
                .relative()
                .p(px(ZONA_FANTASMA))
                .track_focus(&debil_foco)
                .on_click(move |_, window, cx| {
                    debil_clic
                        .update(cx, |this, cx| {
                            this.alternar_casete(window, cx);
                        })
                        .ok();
                })
                .on_mouse_move(move |evento, window, cx| {
                    let objetivo = inclinacion_desde_puntero(bounds_mover.get(), evento.position);
                    debil_mover
                        .update(cx, |this, cx| {
                            this.fijar_objetivo_inclinacion(objetivo, window, cx)
                        })
                        .ok();
                })
                .on_hover(move |hovered, window, cx| {
                    if *hovered {
                        let objetivo = inclinacion_desde_puntero(
                            bounds_hover.get(),
                            window.mouse_position(),
                        );
                        debil_entrar
                            .update(cx, |this, cx| {
                                this.fijar_objetivo_inclinacion(objetivo, window, cx)
                            })
                            .ok();
                    } else {
                        debil_salir
                            .update(cx, |this, cx| this.reposar_inclinacion(window, cx))
                            .ok();
                    }
                })
                .child(
                    div().relative().child(
                        gpui::canvas(
                            move |b, _, _| bounds_pintura.set(b),
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(casete),
                );
            return div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .h_full()
                .child(caja)
                .into_any_element();
        }

        // --- Casetera: panel con el casete detrás del vidrio ---
        let caratula = pista
            .and_then(|p| p.caratula_grande.as_ref().or(p.caratula.as_ref()));
        let pulso = if cx.reduce_motion() {
            0.0
        } else {
            self.pulso_sacudida()
        };
        let (inclinacion_fondo, inclinacion_caja) = if pulso == 0.0 {
            (inclinacion, inclinacion)
        } else {
            (
                Inclinacion {
                    x: pulso.clamp(-1.0, 1.0),
                    y: 0.0,
                    cercania: 1.0,
                },
                Inclinacion::default(),
            )
        };
        let casete_detras = render_casete(
            progreso,
            total,
            ancho_casete,
            inclinacion_fondo,
            inclinacion_caja,
            acento,
            None,
            false,
            false,
            placas_casete,
        );
        let debil_hover = debil.clone();
        let debil_clic = debil.clone();
        let debil_foco = self.foco_casetera.clone();
        let enfocada = self.modo_teclado && debil_foco.is_focused(window);
        let (marco, radio_interior, radio_exterior) =
            crate::tema::medidas_marco_en_escala(
                10.0,
                3.0,
                window.scale_factor() * crate::tema::escala_ui(),
            );
        // La portada llena el alto libre del panel entre la píldora y la fila
        // inferior; los carretes miden lo mismo que el bloque de info.
        let alto_panel = alto_casete + 2.0 * relleno;
        let margen_superior = ESPACIO_M;
        let margen_lateral = 2.0 * ESPACIO_L;
        let alto_info = alto_info_casetera();
        let hay_monitor = pista.is_some() && self.ajustes.pildora_casetera;
        let alto_monitor = LADO_BOTON_ICONO + EXTRA_ALTO_MONITOR_CASETERA;
        let ancho_casetera = ancho_casete + 2.0 * relleno_h;
        let ancho_max_portada = (ancho_casetera - 2.0 * margen_lateral).max(40.0);
        let lado_portada = lado_portada_casetera(
            alto_panel,
            margen_superior,
            margen_lateral,
            alto_info,
            hay_monitor.then_some(alto_monitor),
        )
        .min(ancho_max_portada);
        let lado_carrete = alto_info * FACTOR_TAMANO_CARRETE;
        let opacidad_velo = self.opacidad_velo_casetera;
        // Con el foco de teclado sobre la carátula se muestra el mismo ojo que
        // el hover, para que Enter/abrirlo sea evidente.
        let opacidad_velo = if enfocada {
            opacidad_velo.max(1.0)
        } else {
            opacidad_velo
        };
        let interior_portada: AnyElement = if let Some(ruta) = caratula {
            let velo = if crate::tema::oscuro_activo() {
                Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 0.0,
                    a: 0.5,
                }
            } else {
                Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 1.0,
                    a: 0.5,
                }
            };
            let lado_icono = (lado_portada * 0.3).clamp(32.0, 84.0);
            div()
                .relative()
                .rounded(px(radio_interior))
                .overflow_hidden()
                .size(px(lado_portada))
                .child(
                    img(ruta.clone())
                        .size_full()
                        .rounded(px(radio_interior))
                        .object_fit(gpui::ObjectFit::Cover)
                        .with_animation(id_fundido(ruta), animacion_fundido(), |el, progreso| {
                            el.opacity(progreso)
                        }),
                )
                .when(opacidad_velo > 0.0, |el| {
                    el.child(
                        div()
                            .absolute()
                            .inset(px(0.0))
                            .rounded(px(radio_interior))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(velo)
                            .opacity(opacidad_velo)
                            .child(
                                svg()
                                    .path(RUTA_ICONO_OJO)
                                    .size(px(lado_icono))
                                    .text_color(acento),
                            ),
                    )
                })
                .into_any_element()
        } else {
            div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .size(px(lado_portada))
                .rounded(px(radio_interior))
                .bg(panel_alt_c)
                .child(
                    svg()
                        .path(RUTA_ICONO_CURVAS)
                        .size(px(lado_portada * 0.3))
                        .text_color(tenue_c),
                )
                .into_any_element()
        };
        let portada = div()
            .id("casetera-portada")
            .relative()
            .p(px(marco))
            .rounded(px(radio_exterior))
            .bg(acento)
            .track_focus(&debil_foco)
            .on_hover(move |hovered, _, cx| {
                debil_hover
                    .update(cx, |this, cx| {
                        this.fijar_hover_portada_casetera(*hovered, cx);
                    })
                    .ok();
            })
            .on_click(move |_, window, cx| {
                debil_clic
                    .update(cx, |this, cx| this.alternar_casete(window, cx))
                    .ok();
            })
            .child(interior_portada)
            .when(enfocada, |el| {
                el.child(
                    div()
                        .absolute()
                        .inset(px(-2.0))
                        .rounded(px(radio_exterior + 2.0))
                        .border_2()
                        .border_color(acento),
                )
            });

        let carrete_izq = render_carrete(
            progreso,
            total,
            reproduciendo,
            intensidad_carretes,
            acento,
            tenue_c,
            lado_carrete,
            "carrete_izq",
        );
        let carrete_der = render_carrete(
            progreso,
            total,
            reproduciendo,
            intensidad_carretes,
            acento,
            tenue_c,
            lado_carrete,
            "carrete_der",
        );
        let ancho_info = lado_portada * FACTOR_ANCHO_MONITOR_CASETERA;
        let foco_monitor = self.foco_monitor_casetera.clone();
        let monitor = self.render_monitor_onda(
            "monitor-casetera",
            ancho_info,
            lado_portada - 2.0 * MARGEN_ICONO,
            LADO_BOTON_ICONO + EXTRA_ALTO_MONITOR_CASETERA,
            ICONO_M * 0.75,
            &foco_monitor,
            &paleta,
            window,
            cx,
        );
        let ancho_textos = (ancho_casetera - 2.0 * margen_lateral).max(80.0);
        let linea_texto = |texto: String| {
            div()
                .max_w(px(ancho_textos))
                .truncate()
                .text_size(px(TEXTO_M))
                .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_TEXTO)))
                .text_color(tenue_c)
                .child(texto)
        };
        let textos = match pista {
            Some(pista) => div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(ESPACIO_S))
                .min_w(px(0.0))
                .child(
                    Marquesina::nueva(pista.titulo.clone(), acento)
                        .tamano(TEXTO_TITULO)
                        .titulo()
                        .centrada()
                        .hasta(ancho_textos),
                )
                .child(linea_texto(pista.album.clone()))
                .child(linea_texto(artista_visible(&pista.artista).to_string()))
                .into_any_element(),
            None => div()
                .text_size(px(TEXTO_M))
                .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_TEXTO)))
                .text_color(tenue_c)
                .child(cadena(Clave::ComunSinReproduccion))
                .into_any_element(),
        };
        let fila_info = div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w_full()
            .child(textos);
        let top_carretes = ((alto_panel - lado_carrete) / 2.0).max(0.0);
        let mut contenido = div()
            .relative()
            .w_full()
            .h_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .h_full()
                    .px(px(margen_lateral))
                    .pt(px(margen_superior))
                    .pb(px(margen_lateral))
                    .gap(px(ESPACIO_S))
                    .when(hay_monitor, |el| el.child(monitor))
                    .child(portada)
                    .child(fila_info),
            );
        if self.ajustes.bobinas {
            contenido = contenido
                .child(
                    div()
                        .absolute()
                        .left(px(margen_lateral))
                        .top(px(top_carretes))
                        .child(carrete_izq),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(margen_lateral))
                        .top(px(top_carretes))
                        .child(carrete_der),
                );
        }
        let contenido = contenido.into_any_element();

        // Suavizado del resplandor sin cambiar la estructura del árbol: así
        // pausar/reproducir no desmonta la casetera ni reinicia animaciones
        // (era lo que hacía parpadear el ojo de la carátula).
        let mut intensidad_visible = intensidad_resplandor;
        if cx.reduce_motion() {
            self.resplandor_casetera.set(intensidad_resplandor);
            self.resplandor_ultimo_frame.set(None);
        } else {
            let ahora = Instant::now();
            let previo = self.resplandor_casetera.get();
            let dt = self
                .resplandor_ultimo_frame
                .get()
                .map(|ultimo| ahora.saturating_duration_since(ultimo).as_secs_f32())
                .unwrap_or(1.0 / 60.0)
                .clamp(0.001, 0.05);
            let tau = if intensidad_resplandor > previo {
                TAU_SUBIDA_RESPLANDOR
            } else {
                TAU_BAJADA_RESPLANDOR
            };
            let factor = 1.0 - (-dt / tau).exp();
            let mut nuevo = previo + (intensidad_resplandor - previo) * factor;
            if intensidad_resplandor <= 0.0 && nuevo < UMBRAL_RESPLANDOR {
                nuevo = 0.0;
            }
            self.resplandor_casetera.set(nuevo);
            intensidad_visible = nuevo;
            if nuevo == 0.0 && intensidad_resplandor <= 0.0 {
                self.resplandor_ultimo_frame.set(None);
            } else {
                self.resplandor_ultimo_frame.set(Some(ahora));
                // Sonando, el reloj principal ya repinta a ~30 fps; solo hace
                // falta pedir frames durante el decaimiento en pausa.
                if !self.reproduciendo {
                    window.request_animation_frame();
                }
            }
        }
        let panel = render_panel_casetera(
            ancho_casetera,
            alto_casete + 2.0 * relleno,
            borde_c,
            color(paleta.panel_alt),
            casete_detras,
            contenido,
        )
        .shadow(sombra_audio(intensidad_visible, acento));
        div()
            .flex()
            .items_center()
            .justify_center()
            .flex_1()
            .w_full()
            .min_h(px(0.0))
            .child(panel)
            .into_any_element()
    }
}

/// Pulso de la sacudida del casete para un avance `0..=1`:
/// 1,5 ciclos con caída cuadrática y dirección.
pub(crate) fn pulso_sacudida_en(t: f32, direccion: f32) -> f32 {
    if !(0.0..1.0).contains(&t) {
        return 0.0;
    }
    let oscilacion = (t * std::f32::consts::TAU * 1.5).sin() * (1.0 - t) * (1.0 - t);
    direccion * AMPLITUD_SACUDIDA * oscilacion
}

#[cfg(test)]
mod pruebas {
    use super::{
        alto_info_casetera, anchos_barra_inferior, ease_in_out, ease_out_quint,
        lado_portada_casetera, progreso_animacion_pantalla, progreso_pantalla,
        seek_centrado, TransicionFondo, MS_ABRIR_PANTALLA, MS_CERRAR_PANTALLA,
        MS_FUNDIDO_FONDO,
    };
    use crate::comps::tokens::mezclar_hsla;
    use gpui::Hsla;
    use std::time::{Duration, Instant};

    #[test]
    fn la_portada_llena_el_alto_libre_del_panel() {
        let (panel, arriba, abajo, monitor) = (487.2, 12.0, 32.0, 36.0);
        let fila = alto_info_casetera();
        let lado = lado_portada_casetera(panel, arriba, abajo, fila, Some(monitor));
        let total = lado + fila + monitor + arriba + abajo + 2.0 * crate::tema::ESPACIO_S;
        assert!((total - panel).abs() < 1e-3);
        let sin_monitor = lado_portada_casetera(panel, arriba, abajo, fila, None);
        assert!(sin_monitor > lado);
    }

    #[test]
    fn el_seek_se_centra_mientras_hay_espacio_y_cambia_a_flexible_al_chocar() {
        let (izq, der) = anchos_barra_inferior();
        let centro = crate::tema::ANCHO_MAX_BARRA_FLOTANTE + 2.0 * crate::tema::ESPACIO_S;
        let lateral = izq.max(der);
        assert!(seek_centrado(centro + 2.0 * lateral, izq, der));
        assert!(!seek_centrado(centro + 2.0 * lateral - 0.5, izq, der));
        assert!(centro + 2.0 * lateral >= centro + izq + der);
    }

    #[test]
    fn la_sacudida_empieza_y_termina_en_reposo() {
        use super::{pulso_sacudida_en, AMPLITUD_SACUDIDA};
        assert_eq!(pulso_sacudida_en(0.0, 1.0), 0.0);
        assert_eq!(pulso_sacudida_en(1.0, 1.0), 0.0);
        assert_eq!(pulso_sacudida_en(-0.2, 1.0), 0.0);
        assert_eq!(pulso_sacudida_en(1.5, 1.0), 0.0);
        let pulso = pulso_sacudida_en(0.1, 1.0);
        assert!(pulso > 1.0 && pulso <= AMPLITUD_SACUDIDA);
        assert!((pulso_sacudida_en(0.1, -1.0) + pulso).abs() < 1e-5);
        assert!(pulso_sacudida_en(0.5, 1.0) < 0.0);
    }

    #[test]
    fn las_curvas_de_pantalla_van_de_cero_a_uno() {
        assert_eq!(ease_out_quint(0.0), 0.0);
        assert_eq!(ease_out_quint(1.0), 1.0);
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert!(ease_out_quint(0.5) > 0.5);
    }

    #[test]
    fn el_progreso_de_pantalla_respeta_las_duraciones() {
        assert_eq!(progreso_pantalla(true, Duration::ZERO), 0.0);
        assert_eq!(
            progreso_pantalla(true, Duration::from_millis(MS_ABRIR_PANTALLA)),
            1.0
        );
        assert_eq!(progreso_pantalla(false, Duration::ZERO), 1.0);
        assert_eq!(
            progreso_pantalla(false, Duration::from_millis(MS_CERRAR_PANTALLA)),
            0.0
        );
    }

    #[test]
    fn cerrar_la_pantalla_a_medio_abrir_no_salta_al_tamano_completo() {
        assert_eq!(progreso_animacion_pantalla(false, 0.3, Duration::ZERO), 0.3);
        let medio = progreso_animacion_pantalla(
            false,
            0.3,
            Duration::from_millis(MS_CERRAR_PANTALLA / 2),
        );
        assert!(medio < 0.3 && medio > 0.0);
        assert_eq!(
            progreso_animacion_pantalla(false, 0.3, Duration::from_millis(MS_CERRAR_PANTALLA)),
            0.0
        );
        assert_eq!(progreso_animacion_pantalla(true, 0.3, Duration::ZERO), 0.3);
        assert_eq!(
            progreso_animacion_pantalla(true, 0.3, Duration::from_millis(MS_ABRIR_PANTALLA)),
            1.0
        );
    }

    #[test]
    fn la_transicion_de_fondo_retoma_el_color_visible() {
        let a = Hsla {
            h: 0.0,
            s: 0.5,
            l: 0.2,
            a: 1.0,
        };
        let b = Hsla {
            h: 0.5,
            s: 1.0,
            l: 0.8,
            a: 1.0,
        };
        let inicio = Instant::now();
        let transicion = TransicionFondo {
            desde: a,
            hacia: b,
            generacion: 1,
            inicio,
        };
        let rgb = |color: Hsla| {
            let color = color.to_rgb();
            (color.r, color.g, color.b, color.a)
        };
        let cerca = |x: Hsla, y: Hsla| {
            let (x, y) = (rgb(x), rgb(y));
            (x.0 - y.0).abs() < 1e-4
                && (x.1 - y.1).abs() < 1e-4
                && (x.2 - y.2).abs() < 1e-4
                && (x.3 - y.3).abs() < 1e-4
        };
        assert!(cerca(transicion.color_en(inicio), a));
        assert!(cerca(
            transicion.color_en(inicio + Duration::from_millis(MS_FUNDIDO_FONDO)),
            b
        ));
        let medio = transicion.color_en(inicio + Duration::from_millis(MS_FUNDIDO_FONDO / 2));
        assert!(!cerca(medio, a) && !cerca(medio, b));
    }

    #[test]
    fn la_casetera_entra_desde_abajo_solo_al_abrir() {
        use super::{
            desplazamiento_entrada_casete, EstadoPantalla,
            FRACCION_DESPLAZAMIENTO_ENTRADA_CASETE,
        };
        let altura = 400.0;
        let inicio = altura * FRACCION_DESPLAZAMIENTO_ENTRADA_CASETE;
        assert_eq!(
            desplazamiento_entrada_casete(EstadoPantalla::Abriendo, false, Duration::ZERO, altura),
            inicio
        );
        let medio = desplazamiento_entrada_casete(
            EstadoPantalla::Abriendo,
            false,
            Duration::from_millis(MS_ABRIR_PANTALLA / 2),
            altura,
        );
        assert!(medio > 0.0 && medio < inicio);
        assert_eq!(
            desplazamiento_entrada_casete(
                EstadoPantalla::Abriendo,
                false,
                Duration::from_millis(MS_ABRIR_PANTALLA),
                altura
            ),
            0.0
        );
        assert_eq!(
            desplazamiento_entrada_casete(
                EstadoPantalla::Abriendo,
                true,
                Duration::ZERO,
                altura
            ),
            0.0
        );
        assert_eq!(
            desplazamiento_entrada_casete(
                EstadoPantalla::Abierta,
                false,
                Duration::ZERO,
                altura
            ),
            0.0
        );
        assert_eq!(
            desplazamiento_entrada_casete(
                EstadoPantalla::Cerrando,
                false,
                Duration::ZERO,
                altura
            ),
            0.0
        );
    }

    #[test]
    fn el_morph_expande_la_barra_y_funde_contenidos() {
        use super::{morph_pantalla, opacidad_pildora_morph};
        let origen = gpui::Bounds::new(
            gpui::Point::new(gpui::px(100.0), gpui::px(500.0)),
            gpui::size(gpui::px(400.0), gpui::px(96.0)),
        );
        let inicio = morph_pantalla(origen, 1000.0, 700.0, 0.0, 12.0);
        assert_eq!(inicio.izquierda, 100.0);
        assert_eq!(inicio.arriba, 500.0);
        assert_eq!(inicio.ancho, 400.0);
        assert_eq!(inicio.alto, 96.0);
        assert_eq!(inicio.radio, 12.0);
        assert_eq!(inicio.opacidad_panel, 0.0);
        assert_eq!(inicio.fondo, 0.0);
        assert_eq!(inicio.borde, 1.0);
        assert!(inicio.desenfoque);
        assert_eq!(opacidad_pildora_morph(0.0), 1.0);
        assert!((opacidad_pildora_morph(0.15) - 0.5).abs() < 1e-4);
        assert_eq!(opacidad_pildora_morph(0.3), 0.0);

        let mitad = morph_pantalla(origen, 1000.0, 700.0, 0.5, 12.0);
        assert!((mitad.izquierda - 50.0).abs() < 1e-4);
        assert!((mitad.arriba - 250.0).abs() < 1e-4);
        assert!((mitad.ancho - 700.0).abs() < 1e-4);
        assert!((mitad.alto - 398.0).abs() < 1e-4);
        assert!((mitad.radio - 6.0).abs() < 1e-4);
        assert!((mitad.opacidad_panel - 1.0 / 6.0).abs() < 1e-4);
        assert_eq!(mitad.fondo, 1.0);
        assert_eq!(mitad.borde, 0.0);
        assert!(!mitad.desenfoque);

        let fin = morph_pantalla(origen, 1000.0, 700.0, 1.0, 12.0);
        assert_eq!(fin.izquierda, 0.0);
        assert_eq!(fin.arriba, 0.0);
        assert_eq!(fin.ancho, 1000.0);
        assert_eq!(fin.alto, 700.0);
        assert_eq!(fin.radio, 0.0);
        assert_eq!(fin.opacidad_panel, 1.0);
        assert_eq!(fin.fondo, 1.0);
        assert_eq!(fin.borde, 0.0);
        assert!(!fin.desenfoque);

        use super::morph_caja;
        let destino = gpui::Bounds::new(
            gpui::Point::new(gpui::px(200.0), gpui::px(100.0)),
            gpui::size(gpui::px(600.0), gpui::px(400.0)),
        );
        let caja = morph_caja(origen, destino, 0.5, 12.0, 12.0);
        assert!((caja.izquierda - 150.0).abs() < 1e-4);
        assert!((caja.arriba - 300.0).abs() < 1e-4);
        assert!((caja.ancho - 500.0).abs() < 1e-4);
        assert!((caja.alto - 248.0).abs() < 1e-4);
    }

    #[test]
    fn la_mezcla_de_color_interpola_sus_componentes_en_rgb() {
        let a = Hsla {
            h: 0.0,
            s: 0.5,
            l: 0.2,
            a: 1.0,
        };
        let b = Hsla {
            h: 0.5,
            s: 1.0,
            l: 0.8,
            a: 1.0,
        };
        let cerca = |x: Hsla, y: Hsla| {
            let (x, y) = (x.to_rgb(), y.to_rgb());
            (x.r - y.r).abs() < 1e-4
                && (x.g - y.g).abs() < 1e-4
                && (x.b - y.b).abs() < 1e-4
                && (x.a - y.a).abs() < 1e-4
        };
        let medio = mezclar_hsla(a, b, 0.5);
        let (ra, rb, rm) = (a.to_rgb(), b.to_rgb(), medio.to_rgb());
        assert!((rm.r - (ra.r + rb.r) * 0.5).abs() < 1e-5);
        assert!((rm.g - (ra.g + rb.g) * 0.5).abs() < 1e-5);
        assert!((rm.b - (ra.b + rb.b) * 0.5).abs() < 1e-5);
        assert!(cerca(mezclar_hsla(a, b, 0.0), a));
        assert!(cerca(mezclar_hsla(a, b, 1.0), b));
    }
}
