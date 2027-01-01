//! Barra de pestañas compartida: resalte deslizante con esquinas pixeladas,
//! relleno simétrico y desplazamiento horizontal cuando no caben.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnimationExt as _, App, FocusHandle, Font, FontStyle, FontWeight, Hsla, IntoElement, Pixels,
    RenderOnce, ScrollHandle, SharedString, SpringAnimation, SpringConfig, Styled, TextRun,
    Window, div, point,
};

use crate::comps::foco::anillo_visible;
use crate::comps::pintura::{anillo_foco_pixelado, marco_pixelado, silueta_pixelada};
use crate::comps::scroll::{RuedaSuave, sombras_scroll_horizontales};
use crate::comps::tokens::{
    ALTO_BOTON_SM, ESPACIO_S, RECORTE_BOTON_GRANDE, TEXTO_M, a_diseno, familia_ui, mezclar_hsla,
    px,
};
use crate::tema::avance_resalte_texto;

/// Alto de cada pestaña (el mismo del selector de tema).
const ALTO_PESTANA: f32 = ALTO_BOTON_SM;
/// Relleno horizontal de cada pestaña.
const RELLENO_PESTANA_LATERAL: f32 = ESPACIO_S;
/// Separación entre pestañas (el mismo del selector de tema).
const SEPARACION_PESTANAS: f32 = 2.0;
/// Relleno interior del grupo de pestañas.
const RELLENO_GRUPO: f32 = 3.0;
/// Grosor del marco pixelado del grupo.
const GROSOR_MARCO_GRUPO: f32 = 1.0;
/// Muelle crítico del resalte (~200 ms, sin rebote).
const MUELLE_RESALTE: SpringConfig = SpringConfig::new(987.0, 62.8, 1.0);

pub struct Pestana {
    pub id: SharedString,
    pub etiqueta: SharedString,
    pub activa: bool,
    pub habilitada: bool,
    pub foco: FocusHandle,
    pub al_elegir: Rc<dyn Fn(&mut Window, &mut App)>,
}

impl Pestana {
    pub fn nueva(
        id: impl Into<SharedString>,
        etiqueta: impl Into<SharedString>,
        activa: bool,
        habilitada: bool,
        foco: FocusHandle,
        al_elegir: Rc<dyn Fn(&mut Window, &mut App)>,
    ) -> Self {
        Self {
            id: id.into(),
            etiqueta: etiqueta.into(),
            activa,
            habilitada,
            foco,
            al_elegir,
        }
    }
}

#[derive(IntoElement)]
pub struct BarraPestanas {
    id: SharedString,
    handle: ScrollHandle,
    acento: Hsla,
    sobre_acento: Hsla,
    hover: Hsla,
    tenue: Hsla,
    fondo: Hsla,
    fondo_grupo: Hsla,
    borde_grupo: Hsla,
    pestanas: Vec<Pestana>,
}

impl BarraPestanas {
    pub fn nueva(
        id: impl Into<SharedString>,
        handle: ScrollHandle,
        acento: Hsla,
        sobre_acento: Hsla,
        hover: Hsla,
        tenue: Hsla,
        fondo: Hsla,
        fondo_grupo: Hsla,
        borde_grupo: Hsla,
    ) -> Self {
        Self {
            id: id.into(),
            handle,
            acento,
            sobre_acento,
            hover,
            tenue,
            fondo,
            fondo_grupo,
            borde_grupo,
            pestanas: Vec::new(),
        }
    }

    pub fn pestanas(mut self, pestanas: Vec<Pestana>) -> Self {
        self.pestanas = pestanas;
        self
    }
}

#[derive(Default)]
struct EstadoPestanas {
    objetivo: Cell<Option<usize>>,
    activo: Cell<Option<usize>>,
    instante_activo: Cell<Option<Instant>>,
    ancho: Cell<f32>,
    maximo: Cell<f32>,
}

fn ancho_etiqueta(texto: &str, window: &Window) -> f32 {
    let run = TextRun {
        len: texto.len(),
        font: Font {
            family: familia_ui(),
            features: Default::default(),
            fallbacks: None,
            weight: FontWeight::MEDIUM,
            style: FontStyle::default(),
        },
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let layout = window.text_system().layout_line(
        texto,
        px(TEXTO_M),
        std::slice::from_ref(&run),
        None,
    );
    a_diseno(f32::from(layout.width))
}

fn a_diseno_px(valor: Pixels) -> f32 {
    a_diseno(f32::from(valor))
}

impl RenderOnce for BarraPestanas {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut posiciones = Vec::with_capacity(self.pestanas.len());
        let mut anchos = Vec::with_capacity(self.pestanas.len());
        let mut x = 0.0_f32;
        for pestana in &self.pestanas {
            let ancho = ancho_etiqueta(&pestana.etiqueta, window) + RELLENO_PESTANA_LATERAL * 2.0;
            posiciones.push(x);
            anchos.push(ancho);
            x += ancho + SEPARACION_PESTANAS;
        }
        let total = (x - SEPARACION_PESTANAS).max(0.0);
        let activo = self.pestanas.iter().position(|p| p.activa).unwrap_or(0);
        let enfocado = self
            .pestanas
            .iter()
            .position(|p| p.foco.is_focused(window));
        let objetivo = enfocado.unwrap_or(activo).min(self.pestanas.len().saturating_sub(1));

        let estado = window.use_keyed_state(
            SharedString::from(format!("pestanas_estado:{}", self.id)),
            cx,
            |_, _| Rc::new(EstadoPestanas::default()),
        );
        let estado = estado.read(cx).clone();
        let ancho_vista = a_diseno_px(self.handle.bounds().size.width);
        let maximo = a_diseno_px(self.handle.max_offset().x).max(0.0);
        let activo_cambio = estado.activo.get() != Some(activo);
        if estado.activo.get().is_some() && activo_cambio {
            estado.instante_activo.set(Some(Instant::now()));
        }
        if enfocado.is_none() && !activo_cambio {
            estado.objetivo.set(None);
        }
        let redimension = (estado.ancho.get() - ancho_vista).abs() > 1.0
            || (estado.maximo.get() - maximo).abs() > 1.0;
        let debe_ajustar = enfocado.is_some() && estado.objetivo.get() != Some(objetivo)
            || activo_cambio && estado.objetivo.get() != Some(objetivo)
            || redimension && estado.objetivo.get().is_some();
        if !self.pestanas.is_empty() && ancho_vista > 0.0 && debe_ajustar {
            let actual = a_diseno_px(self.handle.offset().x);
            let izq = posiciones[objetivo] + RELLENO_GRUPO + actual;
            let der = izq + anchos[objetivo];
            let mut nuevo = actual;
            if izq < 0.0 {
                nuevo = actual - izq;
            } else if der > ancho_vista {
                nuevo = actual - (der - ancho_vista);
            }
            nuevo = nuevo.clamp(-maximo, 0.0);
            if (nuevo - actual).abs() > 0.5 {
                self.handle
                    .set_offset(point(px(nuevo), self.handle.offset().y));
            }
            estado.objetivo.set(Some(objetivo));
        }
        estado.activo.set(Some(activo));
        estado.ancho.set(ancho_vista);
        estado.maximo.set(maximo);
        // Mientras el muelle del resalte sigue pidiendo frames, el color del
        // texto de la pestaña activa se funde a la par que el fondo llega.
        let avance_resalte = if cx.reduce_motion() {
            1.0
        } else {
            estado
                .instante_activo
                .get()
                .map_or(1.0, |desde| avance_resalte_texto(desde.elapsed()))
        };

        let fila = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(SEPARACION_PESTANAS));
        let mut contenido_fila: Vec<gpui::AnyElement> = Vec::with_capacity(self.pestanas.len() + 1);
        if !self.pestanas.is_empty() {
            let id_x = SharedString::from(format!("resalte_pestanas_x:{}", self.id));
            let id_w = SharedString::from(format!("resalte_pestanas_w:{}", self.id));
            let resalte = div()
                .absolute()
                .top(px(0.0))
                .bottom(px(0.0))
                .with_spring(
                    id_x,
                    SpringAnimation::new(MUELLE_RESALTE)
                        .to(posiciones[activo])
                        .with_epsilon(0.1),
                    |el, x| el.left(px(x)),
                )
                .child(
                    div()
                        .relative()
                        .h_full()
                        .with_spring(
                            id_w,
                            SpringAnimation::new(MUELLE_RESALTE)
                                .to(anchos[activo])
                                .with_epsilon(0.1),
                            |el, w| el.w(px(w)),
                        )
                        .child(silueta_pixelada(self.acento, RECORTE_BOTON_GRANDE)),
                );
            contenido_fila.push(resalte.into_any_element());
        }

        for pestana in self.pestanas {
            let ancho = ancho_etiqueta(&pestana.etiqueta, window) + RELLENO_PESTANA_LATERAL * 2.0;
            let enfocada = anillo_visible(Some(&pestana.foco), window);
            let hover = self.hover;
            let acento = self.acento;
            let foco = pestana.foco.clone();
            let accion = pestana.al_elegir;
            let id_grupo = pestana.id;
            let color_texto = if pestana.activa {
                mezclar_hsla(acento, self.sobre_acento, avance_resalte)
            } else if enfocada {
                acento
            } else {
                self.tenue
            };
            let mut boton = div()
                .id(id_grupo.clone())
                .group(id_grupo.clone())
                .track_focus(&pestana.foco)
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .h(px(ALTO_PESTANA))
                .w(px(ancho))
                .px(px(RELLENO_PESTANA_LATERAL))
                .font_family(familia_ui())
                .text_size(px(TEXTO_M))
                .font_weight(FontWeight::MEDIUM)
                .when(!pestana.activa, move |el| {
                    el.rounded(px(RECORTE_BOTON_GRANDE))
                        .hover(move |estilo| estilo.bg(hover))
                })
                .when(enfocada && !pestana.activa, |el| {
                    el.rounded(px(RECORTE_BOTON_GRANDE)).bg(hover)
                })
                .on_click(move |_, window, cx| {
                    foco.focus(window, cx);
                    accion(window, cx);
                });
            let matiz_hover = if pestana.activa { color_texto } else { acento };
            let etiqueta = div()
                .id(SharedString::from(format!("{id_grupo}:etiqueta")))
                .opacity(if pestana.habilitada { 1.0 } else { 0.45 })
                .text_color(color_texto)
                .group_hover(id_grupo, move |estilo| estilo.text_color(matiz_hover))
                .child(pestana.etiqueta);
            boton = boton.child(etiqueta);
            if enfocada {
                boton = boton.child(anillo_foco_pixelado(2.0));
            }
            contenido_fila.push(boton.into_any_element());
        }
        let fila = fila.children(contenido_fila);
        let grupo = div()
            .relative()
            .flex()
            .items_center()
            .p(px(RELLENO_GRUPO))
            .child(silueta_pixelada(self.fondo_grupo, RECORTE_BOTON_GRANDE))
            .child(fila)
            .child(marco_pixelado(
                self.borde_grupo,
                RECORTE_BOTON_GRANDE,
                GROSOR_MARCO_GRUPO,
            ));

        let contenido = div()
            .flex()
            .justify_center()
            .min_w_full()
            .w(px(total + 2.0 * RELLENO_GRUPO))
            .child(grupo);

        let viewport = div()
            .relative()
            .w_full()
            .child(
                div()
                    .id(SharedString::from(format!("pestanas_scroll:{}", self.id)))
                    .w_full()
                    .overflow_x_scroll()
                    .track_scroll(&self.handle)
                    .child(contenido),
            )
            .child(sombras_scroll_horizontales(
                self.handle.clone(),
                self.fondo,
            ));

        div()
            .relative()
            .w_full()
            .pb(px(ESPACIO_S))
            .child(viewport)
            .child(
                RuedaSuave::nueva(format!("pestanas_rueda:{}", self.id), self.handle.clone())
                    .horizontal(),
            )
    }
}
