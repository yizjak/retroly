//! Selección múltiple, reordenación, marquesina y avisos flotantes.

use crate::tema::{TEXTO_M};
use crate::tema::{ESPACIO_M, ESPACIO_S};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, App, ClickEvent, Font, Hsla, IntoElement,
    ParentElement, RenderOnce, SharedString, Styled, TextRun, Window, div, ease_out_quint, relative,
};
use crate::comps::tokens::px;
use gpui::prelude::*;

use crate::comps::tokens::{
    FAMILIA_FUENTE, FAMILIA_UI, acento, borde, familia_ui, panel_alt, peligro, texto,
};

const MS_INICIO_MARQUESINA: u64 = 1200;
const MS_PASO_MARQUESINA: u64 = 130;
const MS_FIN_MARQUESINA: u64 = 2000;
/// Frames por segundo de la marquesina: avanza por pasos, no hace falta
/// repintar al refresco del monitor.
const FPS_MARQUESINA: f32 = 8.0;

/// Texto de una línea que se desplaza a saltos cuando no cabe en su hueco.
#[derive(IntoElement)]
pub struct Marquesina {
    texto: SharedString,
    ancho: Option<f32>,
    ancho_max: Option<f32>,
    tamano: f32,
    titulo: bool,
    color: Hsla,
    centrada: bool,
    activa: bool,
}

impl Marquesina {
    pub fn nueva(texto: impl Into<SharedString>, color: Hsla) -> Self {
        Self {
            texto: texto.into(),
            ancho: None,
            ancho_max: None,
            tamano: TEXTO_M,
            titulo: false,
            color,
            centrada: false,
            activa: true,
        }
    }

    pub fn ancho(mut self, ancho: f32) -> Self {
        self.ancho = Some(ancho);
        self
    }

    pub fn hasta(mut self, max: f32) -> Self {
        self.ancho_max = Some(max);
        self
    }

    pub fn tamano(mut self, tamano: f32) -> Self {
        self.tamano = tamano;
        self
    }

    pub fn titulo(mut self) -> Self {
        self.titulo = true;
        self
    }

    pub fn centrada(mut self) -> Self {
        self.centrada = true;
        self
    }

    pub fn activar(mut self, activa: bool) -> Self {
        self.activa = activa;
        self
    }
}

impl RenderOnce for Marquesina {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let familia: SharedString = if self.titulo {
            FAMILIA_FUENTE.into()
        } else {
            FAMILIA_UI.into()
        };
        // Tarjetas y filas montan muchas marquesinas inactivas (solo truncadas):
        // no miden el texto hasta que se activan.
        if !self.activa
            && !self.centrada
            && let Some(ancho) = self.ancho
        {
            return div()
                .flex()
                .items_center()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(self.tamano))
                .text_color(self.color)
                .font_family(familia)
                .w(px(ancho))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .child(self.texto),
                );
        }
        let run = TextRun {
            len: self.texto.len(),
            font: Font {
                family: familia.clone(),
                ..Default::default()
            },
            color: self.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let layout = window.text_system().layout_line(
            self.texto.clone(),
            px(self.tamano),
            std::slice::from_ref(&run),
            None,
        );
        // `layout` se midió al tamaño escalado uniforme vigente: se devuelve a
        // unidades de diseño del mismo espacio para no aplicar la escala dos veces.
        let ancho_texto = f32::from(layout.width)
            / (crate::tema::escala_ui() * crate::tema::escala_uniforme());
        let ancho_visible = match (self.ancho, self.ancho_max) {
            (Some(ancho), _) => ancho,
            (None, Some(max)) if max > 0.5 => ancho_texto.min(max),
            _ => ancho_texto,
        };
        let excede = ancho_visible > 0.5 && ancho_texto > ancho_visible + 0.5;
        let truncar = !self.activa || (excede && cx.reduce_motion());
        let centrar = self.centrada && !excede;
        let ancho_explicito = self.ancho.is_some() || self.ancho_max.is_some();

        let base = div()
            .flex()
            .items_center()
            .min_w(px(0.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(px(self.tamano))
            .text_color(self.color)
            .font_family(familia);
        let base = if ancho_explicito {
            base.w(px(ancho_visible))
        } else {
            base.w_full()
        };

        if truncar {
            let texto = div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .child(self.texto);
            return base
                .when(centrar, |el| el.justify_center())
                .child(texto);
        }

        // Si cabe (o aún no hay medida) se pinta completo y estático: nunca
        // aparece una elipsis durante la medición ni se monta una animación
        // que no se mueve.
        if !excede {
            let contenido = div()
                .flex_shrink_0()
                .relative()
                .whitespace_nowrap()
                .when(ancho_texto > 0.5, |el| el.w(px(ancho_texto)))
                .child(self.texto);
            return base
                .when(centrar, |el| el.justify_center())
                .child(contenido);
        }

        let desplazamiento = (ancho_texto - ancho_visible).max(0.0);
        let caracteres = self.texto.chars().count().max(1) as f32;
        let paso = (ancho_texto / caracteres).max(2.0);
        let pasos = ((desplazamiento / paso).ceil() as u32).max(1);
        let total = MS_INICIO_MARQUESINA
            + MS_PASO_MARQUESINA * u64::from(pasos)
            + MS_FIN_MARQUESINA;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.texto.hash(&mut hasher);
        let id = SharedString::from(format!("marquesina:{}", hasher.finish()));

        base.child(
            div()
                .w(px(ancho_texto))
                .flex_shrink_0()
                .relative()
                .whitespace_nowrap()
                .child(self.texto.clone())
                .with_animation(
                    id,
                    Animation::new(Duration::from_millis(total))
                        .repeat()
                        .with_max_fps(FPS_MARQUESINA),
                    move |el, progreso| {
                        let t = progreso * total as f32;
                        let avance = if t < MS_INICIO_MARQUESINA as f32 {
                            0.0
                        } else if t
                            < (MS_INICIO_MARQUESINA
                                + MS_PASO_MARQUESINA * u64::from(pasos))
                                as f32
                        {
                            let paso_actual =
                                ((t - MS_INICIO_MARQUESINA as f32) / MS_PASO_MARQUESINA as f32)
                                    .floor()
                                    .min(pasos as f32);
                            (paso_actual * paso).min(desplazamiento)
                        } else {
                            desplazamiento
                        };
                        el.ml(px(-avance))
                    },
                ),
        )
    }
}

const MS_ENTRADA_AVISO: u64 = 220;
const SUBIDA_AVISO: f32 = 10.0;
const MARGEN_SUPERIOR_AVISO: f32 = ESPACIO_S;
const ALTO_AVISO: f32 = 36.0;

/// Aviso flotante temporal (3 s cortos / 5 s largos lo gestiona la vista).
#[derive(IntoElement)]
pub struct Aviso {
    texto: SharedString,
    generacion: u64,
    error: bool,
    apilado: bool,
    acento_color: Hsla,
    al_cerrar: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl Aviso {
    pub fn nuevo(texto: impl Into<SharedString>, generacion: u64) -> Self {
        Self {
            texto: texto.into(),
            generacion,
            error: false,
            apilado: false,
            acento_color: acento(),
            al_cerrar: None,
        }
    }

    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    pub fn apilado(mut self, apilado: bool) -> Self {
        self.apilado = apilado;
        self
    }

    pub fn acento(mut self, color: Hsla) -> Self {
        self.acento_color = color;
        self
    }

    pub fn on_click(
        mut self,
        al_cerrar: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.al_cerrar = Some(Rc::new(al_cerrar));
        self
    }
}

impl RenderOnce for Aviso {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let color_punto = if self.error {
            peligro()
        } else {
            self.acento_color
        };
        let fondo_aviso = panel_alt();
        let superior = MARGEN_SUPERIOR_AVISO
            + if self.apilado {
                ALTO_AVISO
            } else {
                0.0
            };
        let mut pill = div()
            .id("aviso-mensaje")
            .occlude()
            .relative()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .px(px(ESPACIO_M))
            .py(px(ESPACIO_S))
            .max_w(relative(0.92))
            .rounded_full()
            .bg(fondo_aviso)
            .border_1()
            .border_color(borde())
            .font_family(familia_ui())
            .text_size(px(TEXTO_M))
            .text_color(texto())
            .child(
                div()
                    .size(px(6.0))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(color_punto),
            )
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .child(self.texto),
            );
        if let Some(al_cerrar) = self.al_cerrar {
            let al_cerrar = al_cerrar.clone();
            pill = pill.on_click(move |evento, window, cx| al_cerrar(evento, window, cx));
        }
        div()
            .absolute()
            .top(px(superior))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                pill.with_animation(
                    SharedString::from(format!("aviso-{}", self.generacion)),
                    Animation::new(Duration::from_millis(MS_ENTRADA_AVISO))
                        .with_easing(ease_out_quint()),
                    |el, progreso| {
                        let desplazamiento = px(-SUBIDA_AVISO * (1.0 - progreso));
                        el.opacity(progreso).top(desplazamiento)
                    },
                ),
            )
    }
}

/// Indicador de escaneo con punto de acento titilante.
#[derive(IntoElement)]
pub struct AvisoEscaneo {
    texto: SharedString,
    generacion: u64,
    acento_color: Hsla,
}

impl AvisoEscaneo {
    pub fn nuevo(texto: impl Into<SharedString>, generacion: u64) -> Self {
        Self {
            texto: texto.into(),
            generacion,
            acento_color: acento(),
        }
    }

    pub fn acento(mut self, color: Hsla) -> Self {
        self.acento_color = color;
        self
    }
}

impl RenderOnce for AvisoEscaneo {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let fondo_aviso = panel_alt();
        let pill = div()
            .id("aviso-escaneo")
            .relative()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .px(px(ESPACIO_M))
            .py(px(ESPACIO_S))
            .rounded_full()
            .bg(fondo_aviso)
            .border_1()
            .border_color(borde())
            .font_family(familia_ui())
            .text_size(px(TEXTO_M))
            .text_color(texto())
            .child(
                div()
                    .size(px(6.0))
                    .rounded_full()
                    .bg(self.acento_color)
                    .with_animation(
                        "aviso-escaneo-pulso",
                        Animation::new(Duration::from_millis(1400))
                            .repeat()
                            .with_easing(ease_out_quint()),
                        |el, progreso| el.opacity(0.35 + 0.65 * (1.0 - progreso)),
                    ),
            )
            .child(self.texto);
        div()
            .absolute()
            .top(px(MARGEN_SUPERIOR_AVISO))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                pill.with_animation(
                    SharedString::from(format!("aviso-escaneo-{}", self.generacion)),
                    Animation::new(Duration::from_millis(MS_ENTRADA_AVISO))
                        .with_easing(ease_out_quint()),
                    |el, progreso| {
                        let desplazamiento = px(-SUBIDA_AVISO * (1.0 - progreso));
                        el.opacity(progreso).top(desplazamiento)
                    },
                ),
            )
    }
}

