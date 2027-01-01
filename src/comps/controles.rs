//! Botones, interruptor y tooltip de Retroly en GPUI.
//!
//! Reutilizan la geometría pixelada de [`crate::comps::pintura`] y los tokens
//! de [`crate::comps::tokens`]: efecto de tecla de plástico, resalte de hover,
//! atenuación de deshabilitado y anillo de foco en modo teclado.

use crate::tema::{INTERLINEADO_TEXTO, TEXTO_M};
use crate::tema::{ESPACIO_S};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, ClickEvent, Context, CursorStyle,
    Div, Entity, FocusHandle, Hsla, IntoElement, MouseButton, ParentElement, Pixels, Render,
    RenderOnce, SharedString, Stateful, Styled, TextRun, WeakEntity, Window, canvas, div, svg,
};
use crate::comps::tokens::{a_diseno, px};
use gpui::prelude::*;
use gpui_base::motion::{Transition, transition};
use gpui_base::{Placement, RootPlugin, TooltipOverlay, TooltipRequest};

use crate::comps::foco::{anillo_visible, marcar_raton};
use crate::comps::pintura::{
    anillo_foco_pixelado, franja_brillo, marco_pixelado, pintar_brillo_redondeado,
    pintar_contorno_forma, pintar_forma_boton, silueta_pixelada, sombra_plastica,
};
use crate::comps::tokens::{
    ALTO_BOTON_MD, ALTO_BOTON_SM, ICONO_L, ICONO_M,
    ICONO_S, LADO_BOTON_ICONO, LADO_BOTON_ICONO_GRANDE, LADO_BOTON_ICONO_PEQUENO,
    RECORTE_BOTON, RECORTE_BOTON_GRANDE,
    RELLENO_BOTON_MD, RELLENO_BOTON_SM, SEPARACION_ICONO_TEXTO, acento, alto_linea, borde,
    familia_ui, panel, panel_alt, rojo_peligro, sobre_acento, sobre_rojo_peligro, texto,
};

/// Colores de una variante de botón de texto.
#[derive(Clone, Copy)]
pub struct ColoresBoton {
    pub background: Hsla,
    pub foreground: Hsla,
    pub hover_background: Hsla,
    pub border: Option<Hsla>,
}

impl ColoresBoton {
    /// Botón principal con el acento de la paleta del modal que lo contiene.
    pub fn primario_paleta(paleta: &crate::paleta_album::PaletaAlbum) -> Self {
        let fondo = crate::ui::tema::color(paleta.acento);
        Self {
            background: fondo,
            foreground: crate::ui::tema::color(paleta.sobre_acento),
            hover_background: aclarar(fondo, 0.06),
            border: None,
        }
    }

    /// Botón secundario: panel alternativo con borde de la paleta.
    pub fn secundario() -> Self {
        Self {
            background: panel_alt(),
            foreground: texto(),
            hover_background: borde(),
            border: Some(borde()),
        }
    }

    /// Confirmación destructiva: relleno con el rojo de cerrar ventana y texto blanco.
    pub fn destructivo() -> Self {
        Self {
            background: rojo_peligro(),
            foreground: sobre_rojo_peligro(),
            hover_background: aclarar(rojo_peligro(), 0.05),
            border: None,
        }
    }

    /// Indica si la cara es opaca (tecla de plástico).
    fn cara_rellena(&self) -> bool {
        self.background.a > 0.1
    }
}

/// Aclara un color en el tema oscuro y lo oscurece en el claro.
fn aclarar(color: Hsla, cantidad: f32) -> Hsla {
    let l = if crate::tema::oscuro_activo() {
        (color.l + cantidad).min(1.0)
    } else {
        (color.l - cantidad).max(0.0)
    };
    Hsla { l, ..color }
}

/// Variante de tamaño de un botón de texto.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TamanoBoton {
    Sm,
    Md,
}

impl TamanoBoton {
    fn fuente(self) -> f32 {
        match self {
            Self::Sm | Self::Md => TEXTO_M,
        }
    }

    fn relleno_h(self) -> f32 {
        match self {
            Self::Sm => RELLENO_BOTON_SM,
            Self::Md => RELLENO_BOTON_MD,
        }
    }

    fn alto(self) -> f32 {
        match self {
            Self::Sm => ALTO_BOTON_SM,
            Self::Md => ALTO_BOTON_MD,
        }
    }

    /// Glifo del botón: conserva la escala de iconos al bajar el texto.
    fn lado_icono(self) -> f32 {
        match self {
            Self::Sm => ICONO_M,
            Self::Md => ICONO_L,
        }
    }
}

/// Desfase óptico vertical del texto: GPUI centra la caja de línea
/// (ascendente + descendente), pero la altura de mayúscula de Kode Mono
/// sobresale ~0,05 em por arriba. Este desfase la baja al centro exacto.
pub(crate) fn desfase_vertical_optico_texto(
    window: &Window,
    tamano_fuente: f32,
    etiqueta: &str,
    color: Hsla,
) -> f32 {
    let fuente = gpui::font(familia_ui());
    let run = TextRun {
        len: etiqueta.len(),
        font: fuente.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let tamano = px(tamano_fuente);
    let sistema = window.text_system();
    let layout = sistema.layout_line(etiqueta, tamano, std::slice::from_ref(&run), None);
    let id = sistema.resolve_font(&fuente);
    let cap_height = f32::from(sistema.cap_height(id, tamano));
    a_diseno(desfase_vertical_optico(
        f32::from(layout.ascent),
        f32::from(layout.descent).abs(),
        cap_height,
    ))
}

fn desfase_vertical_optico(ascent: f32, descent: f32, cap_height: f32) -> f32 {
    cap_height / 2.0 - (ascent - descent) / 2.0
}

/// Botón de texto con la estética pixelada de Retroly.
#[derive(IntoElement)]
pub struct BotonRetro {
    id: SharedString,
    etiqueta: SharedString,
    icono: Option<&'static str>,
    icono_derecha: Option<&'static str>,
    icono_derecha_girado: bool,
    colores: ColoresBoton,
    tamano: TamanoBoton,
    ancho: Option<f32>,
    justificar_entre: bool,
    deshabilitado: bool,
    etiqueta_accesible: Option<SharedString>,
    foco: Option<FocusHandle>,
    mano: bool,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl BotonRetro {
    pub fn nuevo(id: impl Into<SharedString>, etiqueta: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            etiqueta: etiqueta.into(),
            icono: None,
            icono_derecha: None,
            icono_derecha_girado: false,
            colores: ColoresBoton::secundario(),
            tamano: TamanoBoton::Md,
            ancho: None,
            justificar_entre: false,
            deshabilitado: false,
            etiqueta_accesible: None,
            foco: None,
            mano: false,
            on_click: None,
        }
    }

    pub fn icono(mut self, ruta: &'static str) -> Self {
        self.icono = Some(ruta);
        self
    }

    /// Icono decorativo a la derecha del texto (enlaces externos).
    pub fn icono_derecha(mut self, ruta: &'static str) -> Self {
        self.icono_derecha = Some(ruta);
        self
    }

    /// Gira 180° el icono derecho (flecha de desplegable abierto).
    pub fn icono_derecha_girado(mut self, girado: bool) -> Self {
        self.icono_derecha_girado = girado;
        self
    }

    /// Ancho fijo del botón; sin él se ajusta al contenido.
    pub fn ancho(mut self, ancho: f32) -> Self {
        self.ancho = Some(ancho);
        self
    }

    /// Separa la etiqueta a la izquierda y el icono a la derecha.
    pub fn justificar_entre(mut self, justificar_entre: bool) -> Self {
        self.justificar_entre = justificar_entre;
        self
    }

    pub fn colores(mut self, colores: ColoresBoton) -> Self {
        self.colores = colores;
        self
    }

    pub fn tamano(mut self, tamano: TamanoBoton) -> Self {
        self.tamano = tamano;
        self
    }

    pub fn deshabilitado(mut self, deshabilitado: bool) -> Self {
        self.deshabilitado = deshabilitado;
        self
    }

    /// Etiqueta accesible o tooltip sin cambiar el texto visible.
    pub fn etiqueta_accesible(mut self, etiqueta: impl Into<SharedString>) -> Self {
        self.etiqueta_accesible = Some(etiqueta.into());
        self
    }

    pub fn foco(mut self, foco: FocusHandle) -> Self {
        self.foco = Some(foco);
        self
    }

    /// Cursor de mano para enlaces (el resto de botones usa la flecha).
    pub fn mano(mut self) -> Self {
        self.mano = true;
        self
    }

    pub fn on_click(
        mut self,
        al_pulsar: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(al_pulsar));
        self
    }
}

impl RenderOnce for BotonRetro {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tamano_fuente = self.tamano.fuente();
        let padding_base = self.tamano.relleno_h();
        let alto = self.tamano.alto();
        let etiqueta_vacia = self.etiqueta.is_empty();
        let con_icono = self.icono.is_some() || self.icono_derecha.is_some();
        // Sin etiqueta desaparece el hueco que dejaba el texto vacío; se
        // conserva el ancho moviéndolo al relleno para centrar el icono.
        let padding_h = if etiqueta_vacia && con_icono {
            padding_base + SEPARACION_ICONO_TEXTO / 2.0
        } else {
            padding_base
        };

        let paso = RECORTE_BOTON_GRANDE;
        let alfa = if self.deshabilitado { 0.5 } else { 1.0 };
        let cara_rellena = self.colores.cara_rellena();

        let pulsado = window.use_keyed_state(
            SharedString::from(format!("{}:pulsado", self.id)),
            cx,
            |_, _| false,
        );
        let pulsado_ahora = *pulsado.read(cx);
        let apagado_efecto = if pulsado_ahora { 0.0 } else { alfa };

        let mut capas: Vec<AnyElement> = Vec::new();
        if cara_rellena {
            let sombra = Hsla {
                l: (self.colores.background.l * 0.45).max(0.0),
                s: (self.colores.background.s + 0.1).min(1.0),
                a: 0.65,
                ..self.colores.background
            };
            capas.push(sombra_plastica(sombra, paso).opacity(apagado_efecto).into_any_element());
        }
        if self.colores.background.a > 0.0 {
            capas.push(
                silueta_pixelada(self.colores.background, paso)
                    .opacity(alfa)
                    .into_any_element(),
            );
        }
        if !self.deshabilitado && self.colores.hover_background.a > 0.0 {
            capas.push(
                silueta_pixelada(self.colores.hover_background, paso)
                    .opacity(0.0)
                    .group_hover(self.id.clone(), |estilo| estilo.opacity(1.0))
                    .into_any_element(),
            );
        }
        if cara_rellena {
            let reflejo = Hsla {
                l: (self.colores.background.l + 0.1).min(1.0),
                a: 0.85,
                ..self.colores.background
            };
            capas.push(franja_brillo(reflejo, paso).opacity(apagado_efecto).into_any_element());
        }
        if let Some(borde) = self.colores.border {
            capas.push(
                marco_pixelado(borde, paso, 1.0)
                    .opacity(alfa)
                    .into_any_element(),
            );
        }
        if anillo_visible(self.foco.as_ref(), window) && !self.deshabilitado {
            capas.push(anillo_foco_pixelado(paso).into_any_element());
        }

        let color_texto = self.colores.foreground;
        let lado_icono = px(self.tamano.lado_icono());
        let separacion = if etiqueta_vacia {
            self.icono.is_some() && self.icono_derecha.is_some()
        } else {
            con_icono
        };
        let mut contenido = div()
            .relative()
            .flex()
            .items_center()
            .when(self.justificar_entre, |el| el.w_full().justify_between())
            .when(!self.justificar_entre, |el| el.justify_center())
            .when(separacion, |el| el.gap(px(SEPARACION_ICONO_TEXTO)))
            .text_size(px(tamano_fuente))
            .text_color(color_texto)
            .font_family(familia_ui());
        if let Some(icono) = self.icono {
            contenido = contenido.child(
                svg()
                    .path(icono)
                    .size(lado_icono)
                    .flex_shrink_0()
                    .text_color(color_texto),
            );
        }
        if !etiqueta_vacia {
            let desfase =
                desfase_vertical_optico_texto(window, tamano_fuente, &self.etiqueta, color_texto);
            contenido = contenido.child(
                div()
                    .relative()
                    .top(px(desfase))
                    .child(self.etiqueta.clone()),
            );
        }
        if let Some(icono) = self.icono_derecha {
            let giro = transition(
                format!("boton:{}:icono_derecha", self.id),
                if self.icono_derecha_girado { 1.0_f32 } else { 0.0_f32 },
                Transition::new(Duration::from_millis(MS_GIRO_ICONO)),
                window,
                cx,
            );
            contenido = contenido.child(
                svg()
                    .path(icono)
                    .size(lado_icono)
                    .flex_shrink_0()
                    .text_color(color_texto)
                    .with_transformation(gpui::Transformation::rotate(gpui::radians(
                        std::f32::consts::PI * giro,
                    ))),
            );
        }

        let mut cont = div()
            .group(self.id.clone())
            .id(gpui::ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .h(px(alto))
            .when_some(self.ancho, |el, ancho| el.w(px(ancho)))
            .px(px(padding_h))
            .flex_shrink_0()
            .when(self.mano, |el| el.cursor(CursorStyle::PointingHand))
            .when(self.deshabilitado, |el| el.opacity(0.5))
            .children(capas)
            .child(contenido);
        if let Some(foco) = self.foco.as_ref() {
            cont = cont.track_focus(foco);
            cont = cont.child(crate::comps::foco::observar_foco(foco.clone()));
        }
        if self.deshabilitado {
            return cont;
        }

        let al_presionar = pulsado.clone();
        let al_soltar = pulsado.clone();
        let al_soltar_fuera = pulsado.clone();
        cont = cont.on_mouse_down(MouseButton::Left, move |_, _, cx| {
            marcar_raton();
            al_presionar.update(cx, |valor, cx| {
                if !*valor {
                    *valor = true;
                    cx.notify();
                }
            });
        });
        cont = cont.capture_any_mouse_up(move |_, _, cx| {
            al_soltar.update(cx, |valor, cx| {
                if *valor {
                    *valor = false;
                    cx.notify();
                }
            });
        });
        cont = cont.on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            al_soltar_fuera.update(cx, |valor, cx| {
                if *valor {
                    *valor = false;
                    cx.notify();
                }
            });
        });

        if let Some(al_pulsar) = self.on_click {
            let etiqueta = self
                .etiqueta_accesible
                .unwrap_or_else(|| self.etiqueta.clone());
            let foco = self.foco.clone();
            cont = cont.aria_label(etiqueta).on_click(
                move |evento, window, cx| {
                    if let Some(foco) = &foco {
                        foco.focus(window, cx);
                    }
                    al_pulsar(evento, window, cx);
                },
            );
        }
        cont
    }
}

/// Giro rápido de la flecha de un desplegable al abrir o cerrar.
const MS_GIRO_ICONO: u64 = 160;

/// Duración del cambio entre botón cuadrado y redondo del play/pausa.
const MS_REDONDEZ_BOTON: u64 = 260;

/// Radio del brillo de la cara de un botón que pasa de `recorte` a círculo.
fn radio_redondez(lado: f32, recorte: f32, avance: f32) -> f32 {
    let avance = avance.clamp(0.0, 1.0);
    recorte + (lado / 2.0 - recorte) * avance
}

/// Botón de icono con la silueta pixelada de Retroly.
#[derive(IntoElement)]
pub struct BotonPixelado {
    id: SharedString,
    icono: &'static str,
    relleno: bool,
    secundario: bool,
    icono_acento: bool,
    redondo: Option<bool>,
    lado: f32,
    lado_icono: f32,
    giro: f32,
    recorte: f32,
    etiqueta: Option<SharedString>,
    con_tooltip: bool,
    icono_hover: Option<u32>,
    fondo_hover: Option<u32>,
    fondo_persistente: bool,
    atenuar_deshabilitado: bool,
    deshabilitado: bool,
    foco: Option<FocusHandle>,
    paleta: Option<crate::paleta_album::PaletaAlbum>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl BotonPixelado {
    pub fn nuevo(
        id: impl Into<SharedString>,
        icono: &'static str,
        relleno: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            icono,
            relleno,
            secundario: false,
            icono_acento: false,
            redondo: None,
            lado: LADO_BOTON_ICONO,
            lado_icono: ICONO_M,
            giro: 0.0,
            recorte: RECORTE_BOTON,
            etiqueta: None,
            con_tooltip: false,
            icono_hover: None,
            fondo_hover: None,
            fondo_persistente: false,
            atenuar_deshabilitado: false,
            deshabilitado: false,
            foco: None,
            paleta: None,
            on_click: Some(Rc::new(on_click)),
        }
    }

    /// Medida pequeña (botones de ventana y extremos de la línea de seek).
    pub fn pequeno(mut self) -> Self {
        self.lado = LADO_BOTON_ICONO_PEQUENO;
        self.lado_icono = ICONO_S;
        self
    }

    /// Medida grande (icono L: sidebar, mini y acciones destacadas).
    pub fn grande(mut self) -> Self {
        self.lado = LADO_BOTON_ICONO_GRANDE;
        self.lado_icono = ICONO_L;
        self.recorte = RECORTE_BOTON_GRANDE;
        self
    }

    /// Amplía solo el área pulsable (el glifo conserva su medida).
    pub fn ampliar(mut self, extra: f32) -> Self {
        self.lado += extra;
        self
    }

    pub fn glifo(mut self, lado: f32) -> Self {
        self.lado_icono = lado;
        self
    }

    /// Giro del glifo en fracciones de vuelta (`0.5` = 180°).
    pub fn giro(mut self, giro: f32) -> Self {
        self.giro = giro;
        self
    }

    /// Cara animada que morphea la silueta pixelada a círculo (play/pausa/
    /// aleatorio): `true` redonda y `false` cuadrada.
    pub fn redondo(mut self, redondo: bool) -> Self {
        self.redondo = Some(redondo);
        self
    }

    pub fn etiqueta(mut self, etiqueta: impl Into<SharedString>) -> Self {
        self.etiqueta = Some(etiqueta.into());
        self
    }

    /// Muestra la etiqueta como tooltip al pasar el ratón.
    pub fn tooltip(mut self) -> Self {
        self.con_tooltip = true;
        self
    }

    /// Botón secundario: panel alternativo y texto del tema.
    pub fn secundario(mut self) -> Self {
        self.secundario = true;
        self
    }

    pub fn icono_acento(mut self) -> Self {
        self.icono_acento = true;
        self
    }

    pub fn icono_hover(mut self, hex: u32) -> Self {
        self.icono_hover = Some(hex);
        self
    }

    pub fn fondo_hover(mut self, hex: u32) -> Self {
        self.fondo_hover = Some(hex);
        self
    }

    pub fn fondo_persistente(mut self) -> Self {
        self.fondo_persistente = true;
        self
    }

    pub fn atenuar_deshabilitado(mut self) -> Self {
        self.atenuar_deshabilitado = true;
        self
    }

    pub fn deshabilitado(mut self, deshabilitado: bool) -> Self {
        self.deshabilitado = deshabilitado;
        self
    }

    pub fn foco(mut self, foco: FocusHandle) -> Self {
        self.foco = Some(foco);
        self
    }

    pub fn paleta(mut self, paleta: crate::paleta_album::PaletaAlbum) -> Self {
        self.paleta = Some(paleta);
        self
    }
}

impl RenderOnce for BotonPixelado {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color_acento = self
            .paleta
            .map(|p| crate::ui::tema::color(p.acento))
            .unwrap_or_else(acento);
        let color_texto = self
            .paleta
            .map(|p| crate::ui::tema::color(p.texto))
            .unwrap_or_else(texto);
        let color_sobre_acento = self
            .paleta
            .map(|p| crate::ui::tema::color(p.sobre_acento))
            .unwrap_or_else(sobre_acento);
        let relleno_visible = self.relleno || self.secundario;
        let color_relleno = if self.secundario {
            self.paleta
                .map(|p| crate::ui::tema::color(p.panel_alt))
                .unwrap_or_else(panel_alt)
        } else {
            color_acento
        };
        let color_icono = if self.secundario {
            if self.icono_acento {
                color_acento
            } else {
                color_texto
            }
        } else if self.relleno {
            color_sobre_acento
        } else {
            color_acento
        };
        let atenuado = self.deshabilitado && self.atenuar_deshabilitado;

        let pulsado = window.use_keyed_state(
            SharedString::from(format!("{}:pulsado", self.id)),
            cx,
            |_, _| false,
        );
        let pulsado_ahora = *pulsado.read(cx);
        let opacidad_efecto = if pulsado_ahora { 0.0 } else { 1.0 };

        let forma_animada = self.redondo.is_some();
        let redondez = if relleno_visible && forma_animada {
            transition(
                format!("boton:redondez:{}", self.id),
                if self.redondo == Some(true) {
                    1.0_f32
                } else {
                    0.0_f32
                },
                Transition::new(Duration::from_millis(MS_REDONDEZ_BOTON))
                    .ease(gpui::ease_out_quint()),
                window,
                cx,
            )
        } else {
            0.0
        };

        let mut capas: Vec<AnyElement> = Vec::new();
        if relleno_visible {
            let brillo = Hsla {
                l: (color_relleno.l + 0.06).min(1.0),
                ..color_relleno
            };
            let reflejo = Hsla {
                l: (color_relleno.l + 0.1).min(1.0),
                a: 0.85,
                ..color_relleno
            };
            let sombra = Hsla {
                l: (color_relleno.l * 0.45).max(0.0),
                s: (color_relleno.s + 0.1).min(1.0),
                a: 0.65,
                ..color_relleno
            };
            let anillo = anillo_visible(self.foco.as_ref(), window) && !self.deshabilitado;
            if forma_animada {
                let paso = self.recorte;
                capas.push(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            pintar_forma_boton(window, bounds, paso, redondez, color_relleno);
                        },
                    )
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .size_full()
                    .into_any_element(),
                );
                capas.push(
                    div()
                        .absolute()
                        .top(px(0.0))
                        .left(px(0.0))
                        .size_full()
                        .opacity(0.0)
                        .group_hover(self.id.clone(), |estilo| estilo.opacity(1.0))
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    pintar_forma_boton(window, bounds, paso, redondez, brillo);
                                },
                            )
                            .absolute()
                            .top(px(0.0))
                            .left(px(0.0))
                            .size_full(),
                        )
                        .into_any_element(),
                );
                let radio_px = px(radio_redondez(self.lado, self.recorte, redondez));
                let margen_px = px(2.0);
                let grosor_px = px(2.0);
                capas.push(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            pintar_brillo_redondeado(
                                window, bounds, radio_px, margen_px, grosor_px, reflejo,
                            );
                        },
                    )
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .size_full()
                    .opacity(opacidad_efecto)
                    .into_any_element(),
                );
                if anillo {
                    let color_anillo =
                        crate::ui::tema::color(crate::tema::anillo_foco());
                    let grosor_anillo = px(2.0);
                    capas.push(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                pintar_contorno_forma(
                                    window,
                                    bounds,
                                    paso,
                                    redondez,
                                    grosor_anillo,
                                    color_anillo,
                                );
                            },
                        )
                        .absolute()
                        .top(px(0.0))
                        .left(px(0.0))
                        .size_full()
                        .into_any_element(),
                    );
                }
            } else {
                capas.push(
                    sombra_plastica(sombra, self.recorte)
                        .opacity(opacidad_efecto)
                        .into_any_element(),
                );
                capas.push(silueta_pixelada(color_relleno, self.recorte).into_any_element());
                capas.push(
                    silueta_pixelada(brillo, self.recorte)
                        .opacity(0.0)
                        .group_hover(self.id.clone(), |estilo| estilo.opacity(1.0))
                        .into_any_element(),
                );
                capas.push(
                    franja_brillo(reflejo, self.recorte)
                        .opacity(opacidad_efecto)
                        .into_any_element(),
                );
                if anillo {
                    capas.push(anillo_foco_pixelado(self.recorte).into_any_element());
                }
            }
        } else {
            let fondo_hover = self.fondo_hover.unwrap_or_else(|| {
                self.paleta
                    .map(|p| p.panel_alt)
                    .unwrap_or_else(crate::tema::panel_alt)
            });
            let fondo = silueta_pixelada(crate::ui::tema::color(fondo_hover), self.recorte);
            if self.fondo_persistente {
                capas.push(fondo.into_any_element());
            } else {
                capas.push(
                    fondo
                        .opacity(0.0)
                        .group_hover(self.id.clone(), |estilo| estilo.opacity(1.0))
                        .into_any_element(),
                );
            }
            if anillo_visible(self.foco.as_ref(), window) && !self.deshabilitado {
                capas.push(anillo_foco_pixelado(self.recorte).into_any_element());
            }
        }

        let transformacion = (self.giro != 0.0).then(|| {
            gpui::Transformation::rotate(gpui::radians(self.giro * std::f32::consts::TAU))
        });
        let mut boton = div()
            .group(self.id.clone())
            .id(gpui::ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .size(px(self.lado))
            .flex_shrink_0()
            .children(capas)
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(self.lado_icono))
                    .child({
                        let icono = svg()
                            .path(self.icono)
                            .size(px(self.lado_icono))
                            .text_color(color_icono);
                        if let Some(trans) = transformacion {
                            icono.with_transformation(trans)
                        } else {
                            icono
                        }
                    }),
            );

        if let Some(hex) = self.icono_hover {
            boton = boton.child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(self.lado))
                    .opacity(0.0)
                    .group_hover(self.id.clone(), |estilo| estilo.opacity(1.0))
                    .child({
                        let icono = svg()
                            .path(self.icono)
                            .size(px(self.lado_icono))
                            .text_color(crate::ui::tema::color(hex));
                        if let Some(trans) = transformacion {
                            icono.with_transformation(trans)
                        } else {
                            icono
                        }
                    }),
            );
        }
        if atenuado {
            boton = boton.opacity(0.25);
        }
        if let Some(foco) = self.foco.as_ref() {
            boton = boton.track_focus(foco);
            boton = boton.child(crate::comps::foco::observar_foco(foco.clone()));
        }
        if let Some(etiqueta) = self.etiqueta.clone() {
            if self.con_tooltip {
                boton = boton.tooltip_anclado(etiqueta.clone());
            }
            boton = boton.aria_label(etiqueta);
        }
        if self.deshabilitado {
            return boton;
        }

        let al_presionar = pulsado.clone();
        let al_soltar = pulsado.clone();
        let al_soltar_fuera = pulsado.clone();
        boton = boton.on_mouse_down(MouseButton::Left, move |_, _, cx| {
            marcar_raton();
            al_presionar.update(cx, |valor, cx| {
                if !*valor {
                    *valor = true;
                    cx.notify();
                }
            });
        });
        boton = boton.capture_any_mouse_up(move |_, _, cx| {
            al_soltar.update(cx, |valor, cx| {
                if *valor {
                    *valor = false;
                    cx.notify();
                }
            });
        });
        boton = boton.on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            al_soltar_fuera.update(cx, |valor, cx| {
                if *valor {
                    *valor = false;
                    cx.notify();
                }
            });
        });

        if let Some(al_pulsar) = self.on_click {
            let foco = self.foco.clone();
            boton = boton.on_click(move |evento, window, cx| {
                if let Some(foco) = &foco {
                    foco.focus(window, cx);
                }
                al_pulsar(evento, window, cx);
            });
        }
        boton
    }
}

// Medidas del interruptor.
const ANCHO_INTERRUPTOR: f32 = 34.0;
const ALTO_INTERRUPTOR: f32 = 18.0;
const THUMB: f32 = 10.0;
const MARGEN_INTERRUPTOR: f32 = 4.0;
const ANCHO_INTERRUPTOR_PEQUENO: f32 = 30.0;
const ALTO_INTERRUPTOR_PEQUENO: f32 = 15.0;
const THUMB_PEQUENO: f32 = 9.0;
const RECORTE_ESCALON: f32 = 4.0;
const RECORTE_THUMB: f32 = 2.0;
const MS_DESLIZAR: u64 = 150;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TamanoInterruptor {
    Normal,
    Pequeno,
}

impl TamanoInterruptor {
    fn medidas(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Normal => (
                ANCHO_INTERRUPTOR,
                ALTO_INTERRUPTOR,
                THUMB,
                MARGEN_INTERRUPTOR,
            ),
            Self::Pequeno => (
                ANCHO_INTERRUPTOR_PEQUENO,
                ALTO_INTERRUPTOR_PEQUENO,
                THUMB_PEQUENO,
                MARGEN_INTERRUPTOR,
            ),
        }
    }

    fn thumb_en(self, avance: f32) -> (f32, f32, f32) {
        let (ancho, alto, thumb, margen) = self.medidas();
        let t = avance.clamp(0.0, 1.0);
        let x_final = ancho - thumb - margen;
        let x = margen + (x_final - margen) * t;
        ((alto - thumb) / 2.0, x, thumb)
    }
}

/// Interruptor retro con thumb deslizante animado.
#[derive(IntoElement)]
pub struct Interruptor {
    id: SharedString,
    etiqueta: Option<SharedString>,
    activo: bool,
    enfocable: bool,
    tamano: TamanoInterruptor,
    foco: Option<FocusHandle>,
    pista_activa: u32,
    pista_apagada: u32,
    thumb: u32,
    on_change: Option<Rc<dyn Fn(bool, &mut Window, &mut App)>>,
}

impl Interruptor {
    pub fn nuevo(id: impl Into<SharedString>, activo: bool) -> Self {
        Self {
            id: id.into(),
            etiqueta: None,
            activo,
            enfocable: true,
            tamano: TamanoInterruptor::Normal,
            foco: None,
            pista_activa: crate::tema::acento(),
            pista_apagada: crate::tema::borde(),
            // La bolita usa el panel del tema: clara en tema claro y oscura
            // en oscuro.
            thumb: crate::tema::panel(),
            on_change: None,
        }
    }

    pub fn etiqueta(mut self, etiqueta: impl Into<SharedString>) -> Self {
        self.etiqueta = Some(etiqueta.into());
        self
    }

    pub fn foco(mut self, foco: FocusHandle) -> Self {
        self.foco = Some(foco);
        self
    }

    /// Tamaño compacto original (BUCLE de la cola).
    pub fn pequeno(mut self) -> Self {
        self.tamano = TamanoInterruptor::Pequeno;
        self
    }

    pub fn colores(mut self, pista_activa: u32, pista_apagada: u32, thumb: u32) -> Self {
        self.pista_activa = pista_activa;
        self.pista_apagada = pista_apagada;
        self.thumb = thumb;
        self
    }

    pub fn on_change(
        mut self,
        al_cambiar: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(al_cambiar));
        self
    }
}

impl RenderOnce for Interruptor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let avance = transition(
            format!("interruptor:{}", self.id),
            if self.activo { 1.0_f32 } else { 0.0_f32 },
            Transition::new(Duration::from_millis(MS_DESLIZAR)),
            window,
            cx,
        );
        let (ancho, alto, _, _) = self.tamano.medidas();
        let (arriba, x, lado) = self.tamano.thumb_en(avance);
        let pista = if self.activo {
            self.pista_activa
        } else {
            self.pista_apagada
        };
        let bolita = if self.activo {
            self.thumb
        } else {
            self.pista_activa
        };

        let mut cont = div()
            .id(self.id.clone())
            .relative()
            .w(px(ancho))
            .h(px(alto))
            .flex_shrink_0()
            .child(silueta_pixelada(crate::ui::tema::color(pista), RECORTE_ESCALON))
            .child(marco_pixelado(
                crate::ui::tema::color(self.pista_activa),
                RECORTE_ESCALON,
                2.0,
            ))
            .child(
                div()
                    .absolute()
                    .top(px(arriba))
                    .left(px(x))
                    .w(px(lado))
                    .h(px(lado))
                    .rounded(px(RECORTE_THUMB))
                    .bg(crate::ui::tema::color(bolita)),
            );

        if let Some(foco) = self.foco.as_ref() {
            cont = cont.track_focus(foco);
            cont = cont.child(crate::comps::foco::observar_foco(foco.clone()));
            if crate::comps::foco::anillo_visible(Some(foco), window) {
                cont = cont.child(anillo_foco_pixelado(2.0));
            }
        }
        if let Some(etiqueta) = self.etiqueta.clone() {
            cont = cont.aria_label(etiqueta);
        }
        if let Some(al_cambiar) = self.on_change {
            let nuevo = !self.activo;
            let foco = self.foco.clone();
            cont = cont.on_click(move |_, window, cx| {
                marcar_raton();
                if let Some(foco) = &foco {
                    foco.focus(window, cx);
                }
                al_cambiar(nuevo, window, cx);
                // Evita que una tarjeta o fila contenedora vuelva a alternar en
                // el mismo clic (burbuja).
                cx.stop_propagation();
            });
        }
        if !self.enfocable {
            cont = cont.tab_stop(false);
        }
        cont
    }
}

/// Burbuja visible de un tooltip con la estética del tema.
pub struct BurbujaTooltip {
    texto: SharedString,
}

impl BurbujaTooltip {
    pub fn nuevo(texto: impl Into<SharedString>) -> Self {
        let texto: SharedString = texto.into();
        Self {
            texto: crate::idioma::normalizar_tooltip(&texto).into(),
        }
    }
}

impl Render for BurbujaTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(ESPACIO_S))
            .rounded(px(6.0))
            .bg(panel())
            .text_color(texto())
            .text_size(px(TEXTO_M))
            .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_TEXTO)))
            .font_family(familia_ui())
            .child(self.texto.clone())
    }
}

thread_local! {
    /// Overlay de tooltips de cada ventana (registrado por el plugin de raíz).
    static TOOLTIPS_VENTANA: RefCell<HashMap<AnyWindowHandle, WeakEntity<TooltipOverlay>>> =
        RefCell::new(HashMap::new());
}

fn overlay_de_ventana(ventana: AnyWindowHandle) -> Option<Entity<TooltipOverlay>> {
    TOOLTIPS_VENTANA.with(|mapa| {
        let mut mapa = mapa.borrow_mut();
        let debil = mapa.get(&ventana)?.clone();
        match debil.upgrade() {
            Some(overlay) => Some(overlay),
            None => {
                mapa.remove(&ventana);
                None
            }
        }
    })
}

/// Plugin de raíz que monta el overlay de tooltips y lo registra por ventana.
pub struct TooltipsRoot {
    pub overlay: Entity<TooltipOverlay>,
}

impl RootPlugin for TooltipsRoot {}

impl Render for TooltipsRoot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.overlay.clone()
    }
}

/// Oculta de inmediato la burbuja de tooltip de la ventana (al hacer clic,
/// abrir un modal o pulsar una tecla).
pub fn ocultar_tooltips(window: &Window, cx: &mut App) {
    let Some(overlay) = overlay_de_ventana(window.window_handle()) else {
        return;
    };
    overlay.update(cx, |overlay, cx| overlay.hide(cx));
}

/// Asocia el overlay de tooltips a su ventana; lo llama el plugin al crearse.
pub fn registrar_tooltips_ventana(
    ventana: AnyWindowHandle,
    overlay: Entity<TooltipOverlay>,
) {
    TOOLTIPS_VENTANA.with(|mapa| {
        mapa.borrow_mut().insert(ventana, overlay.downgrade());
    });
}

/// Extiende un `Stateful<Div>` con un tooltip anclado a su rectángulo.
///
/// La burbuja se coloca respecto a los bounds del elemento (arriba/abajo o
/// lateralmente si se pide), no al cursor, y se oculta al salir.
pub trait TooltipAnclado: Sized {
    fn tooltip_anclado(self, texto: impl Into<SharedString>) -> Self;
    fn tooltip_anclado_en(self, texto: impl Into<SharedString>, placement: Placement) -> Self;
}

impl TooltipAnclado for Stateful<Div> {
    fn tooltip_anclado(self, texto: impl Into<SharedString>) -> Self {
        con_tooltip_anclado(self, texto.into(), None)
    }

    fn tooltip_anclado_en(self, texto: impl Into<SharedString>, placement: Placement) -> Self {
        con_tooltip_anclado(self, texto.into(), Some(placement))
    }
}

fn con_tooltip_anclado(
    elemento: Stateful<Div>,
    texto: SharedString,
    placement: Option<Placement>,
) -> Stateful<Div> {
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let bounds_pintura = bounds.clone();
    let texto_hover = texto.clone();
    elemento
        .on_hover(move |hovered, window, cx| {
            let Some(overlay) = overlay_de_ventana(window.window_handle()) else {
                return;
            };
            if *hovered {
                let rect = bounds.get();
                if f32::from(rect.size.width) <= 0.5 || f32::from(rect.size.height) <= 0.5 {
                    return;
                }
                let texto = texto_hover.clone();
                let mut peticion = TooltipRequest::new(rect, move |_window, cx| {
                    cx.new(|_| BurbujaTooltip::nuevo(texto.clone()))
                        .into()
                });
                if let Some(placement) = placement {
                    peticion = peticion.with_placement(placement);
                }
                overlay.update(cx, |overlay, cx| {
                    overlay.request_show(peticion, window, cx);
                });
            } else {
                overlay.update(cx, |overlay, cx| overlay.hide(cx));
            }
        })
        .child(
            canvas(
                move |rect, _, _| bounds_pintura.set(rect),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
}

/// Envuelve un elemento (por ejemplo un botón de solo icono) con un contenedor
/// que lleva su burbuja de tooltip y su etiqueta accesible.
pub fn con_tooltip_div(
    id: impl Into<SharedString>,
    etiqueta: impl Into<SharedString>,
    elemento: impl IntoElement,
) -> impl IntoElement {
    let id: SharedString = id.into();
    let etiqueta: SharedString = etiqueta.into();
    div()
        .id(id)
        .aria_label(etiqueta.clone())
        .tooltip_anclado(etiqueta)
        .child(elemento)
}

#[cfg(test)]
mod pruebas {
    use super::{
        ALTO_INTERRUPTOR, ANCHO_INTERRUPTOR, MARGEN_INTERRUPTOR, THUMB, TamanoInterruptor,
        desfase_vertical_optico, radio_redondez,
    };

    #[test]
    fn el_texto_se_centra_por_la_altura_de_mayuscula() {
        // Kode Mono a 13 px: asc 0,85 em, desc 0,25 em, mayúscula 0,70 em.
        let desfase = desfase_vertical_optico(0.85 * 13.0, 0.25 * 13.0, 0.70 * 13.0);
        assert!((desfase - 0.65).abs() < 1e-4);
    }

    #[test]
    fn el_radio_del_brillo_va_de_cuadrado_a_circulo() {
        assert_eq!(radio_redondez(40.0, 4.0, 0.0), 4.0);
        assert_eq!(radio_redondez(40.0, 4.0, 1.0), 20.0);
        assert!((radio_redondez(40.0, 4.0, 0.5) - 12.0).abs() < 1e-6);
        assert_eq!(radio_redondez(40.0, 4.0, 2.0), 20.0);
        assert_eq!(radio_redondez(40.0, 4.0, -1.0), 4.0);
    }

    #[test]
    fn el_thumb_del_interruptor_llega_a_los_dos_extremos() {
        let normal = TamanoInterruptor::Normal;
        let (y_off, x_off, lado_off) = normal.thumb_en(0.0);
        assert_eq!(lado_off, THUMB);
        assert_eq!(x_off, MARGEN_INTERRUPTOR);
        assert!((y_off - (ALTO_INTERRUPTOR - THUMB) / 2.0).abs() < 1e-4);

        let (y_on, x_on, lado_on) = normal.thumb_en(1.0);
        assert_eq!(lado_on, THUMB);
        assert_eq!(x_on, ANCHO_INTERRUPTOR - THUMB - MARGEN_INTERRUPTOR);
        assert!((y_on - (ALTO_INTERRUPTOR - THUMB) / 2.0).abs() < 1e-4);

        assert_eq!(normal.thumb_en(-2.0), normal.thumb_en(0.0));
        assert_eq!(normal.thumb_en(4.0), normal.thumb_en(1.0));

        // El BUCLE de la cola conserva el tamaño compacto original (30×15).
        let pequeno = TamanoInterruptor::Pequeno;
        assert_eq!(pequeno.medidas(), (30.0, 15.0, 9.0, 4.0));
        assert_eq!(pequeno.thumb_en(0.0), (3.0, 4.0, 9.0));
        assert_eq!(pequeno.thumb_en(1.0), (3.0, 17.0, 9.0));
    }
}
