//! Mini reproductor independiente.

use crate::tema::{TEXTO_L, TEXTO_M};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnimationExt as _, Bounds, Context, Entity, FocusHandle, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    Pixels, Render, SharedString, Styled, Subscription, Window, WindowBounds, WindowControlArea,
    WindowOptions, canvas, div, img, point, size, svg,
};
use crate::comps::overlays::{
    CajaDespliegueVertical, espera_cierre_menu, panel_desplegable_vertical,
};
use crate::comps::tokens::px;
use gpui_base::input::{InputEvent, InputState};

use crate::ajustes::Ajustes;
use crate::comps::campo::{enfocar_al_final, nuevo_estado};
use crate::comps::controles::{BotonPixelado, TooltipAnclado};
use crate::comps::deslizador::Deslizador as CarrilDeslizador;
use crate::comps::foco::marcar_teclado;
use crate::comps::interaccion::Marquesina;
use crate::ui::barra_titulo::SEPARACION_BARRA_TITULO;
use crate::ui::caratulas::{animacion_fundido, id_fundido};
use crate::ui::raiz::Raiz;
use crate::ui::reproductor::barra_play::{ancho_tiempo, campo_porcentaje, con_tooltip};
use crate::ui::tema::color;
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_ANTERIOR, RUTA_ICONO_FIJAR, RUTA_ICONO_MAXI, RUTA_ICONO_MEZCLAR,
    RUTA_ICONO_MINIMIZAR, RUTA_ICONO_MUTE, RUTA_ICONO_PAUSA, RUTA_ICONO_PLAY,
    RUTA_ICONO_QUITAR, RUTA_ICONO_SIGUIENTE, RUTA_ICONO_VOLUMEN, RUTA_ISO_BRILLO,
    RUTA_ISO_CINTA, RUTA_ISO_FONDO,
};
use crate::tema::{
    ALTO_BARRA_TITULO, ALTO_ISO, ANCHO_CAMPO_PORCENTAJE, ANCHO_ISO, AUMENTO_BOTON_PLAY, FAMILIA_UI,
    ICONO_M, ICONO_S, LADO_BOTON_ICONO, LADO_BOTON_ICONO_GRANDE, PADDING_BARRA_TITULO, panel,
};

pub const ANCHO_MINI: f32 = 360.0;
pub const ALTO_MINI: f32 = 160.0;
/// Relleno del carril izquierdo (izquierda, derecha, arriba y abajo
/// simétricos): fija su ancho junto al del botón más ancho.
const RELLENO_COLUMNA_MINI: f32 = ESPACIO_S;
/// Iconos y cajas del carril de la mini: transporte (anterior, siguiente y
/// play/pausa) con la caja grande; bocina estándar.
const GAP_TRANSPORTE_MINI: f32 = 2.0;
const LADO_TRANSPORTE_MINI: f32 = LADO_BOTON_ICONO_GRANDE + AUMENTO_BOTON_PLAY;
const EXTRA_TRANSPORTE_MINI: f32 = LADO_TRANSPORTE_MINI - LADO_BOTON_ICONO_GRANDE;
const ANCHO_COLUMNA_VOLUMEN: f32 = LADO_TRANSPORTE_MINI + RELLENO_COLUMNA_MINI * 2.0;
/// Relleno vertical del carril: deja sitio a tres transportes de 40 en 160.
const RELLENO_VERTICAL_COLUMNA_MINI: f32 = 4.0;
/// Altura de la capa de volumen bajo la bocina: llega hasta el borde inferior
/// de la mini (incluye el relleno inferior, que se descuenta en el contenido).
const ALTO_VOLUMEN_MINI: f32 = ALTO_MINI - RELLENO_VERTICAL_COLUMNA_MINI - LADO_BOTON_ICONO;
/// Carril vertical de la mini 8 px más corto para que el thumb no toque el
/// recorte del panel en los extremos.
const LARGO_CARRIL_VOLUMEN_MINI: f32 =
    crate::comps::deslizador::LARGO_CARRIL_VERTICAL - ESPACIO_S;
const MS_POPUP_VOLUMEN: u64 = 180;
const MARGEN_MINI: f32 = ESPACIO_S;

pub struct Mini {
    raiz: gpui::Entity<Raiz>,
    foco_raiz: FocusHandle,
    foco_anterior: FocusHandle,
    foco_play: FocusHandle,
    foco_siguiente: FocusHandle,
    foco_seek: FocusHandle,
    foco_bocina: FocusHandle,
    foco_volumen: FocusHandle,
    foco_pin: FocusHandle,
    foco_minimizar: FocusHandle,
    foco_cerrar: FocusHandle,
    foco_porcentaje: FocusHandle,
    observador_bounds: Option<Subscription>,
    bounds_seek: Rc<Cell<Bounds<Pixels>>>,
    bounds_volumen: Rc<Cell<Bounds<Pixels>>>,
    /// Rectángulo de la columna izquierda (bocina/volumen/transportes) para no
    /// cerrar la bandeja al pulsar o arrastrar dentro de ella.
    bounds_columna: Rc<Cell<Bounds<Pixels>>>,
    popup_volumen: bool,
    popup_volumen_cerrando: bool,
    popup_teclado: bool,
    hover_bocina: bool,
    hover_panel: bool,
    arrastrando_volumen: bool,
    modo_teclado: bool,
    generacion_popup: u64,
    generacion_anim_popup: u64,
    edicion_volumen: Option<Entity<InputState>>,
    edicion_sub: Option<Subscription>,
    #[cfg(target_os = "linux")]
    maximizada_vista: bool,
    /// Ya se programó la inicialización de SMTC/barra de tareas desde la mini.
    sistemas_asegurados: bool,
    _obs: Subscription,
}

impl Mini {
    fn nueva(raiz: gpui::Entity<Raiz>, cx: &mut Context<Self>) -> Self {
        let foco_tab = |cx: &mut Context<Self>| cx.focus_handle().tab_stop(true);
        let obs = cx.observe(&raiz, |_this, _raiz, cx| cx.notify());
        Self {
            raiz,
            foco_raiz: cx.focus_handle(),
            foco_anterior: foco_tab(cx),
            foco_play: foco_tab(cx),
            foco_siguiente: foco_tab(cx),
            foco_seek: foco_tab(cx),
            foco_bocina: foco_tab(cx),
            foco_volumen: foco_tab(cx),
            foco_pin: foco_tab(cx),
            foco_minimizar: foco_tab(cx),
            foco_cerrar: foco_tab(cx),
            foco_porcentaje: foco_tab(cx),
            observador_bounds: None,
            bounds_seek: Rc::new(Cell::new(Bounds::default())),
            bounds_volumen: Rc::new(Cell::new(Bounds::default())),
            bounds_columna: Rc::new(Cell::new(Bounds::default())),
            popup_volumen: false,
            popup_volumen_cerrando: false,
            popup_teclado: false,
            hover_bocina: false,
            hover_panel: false,
            arrastrando_volumen: false,
            modo_teclado: false,
            generacion_popup: 0,
            generacion_anim_popup: 0,
            edicion_volumen: None,
            edicion_sub: None,
            #[cfg(target_os = "linux")]
            maximizada_vista: false,
            sistemas_asegurados: false,
            _obs: obs,
        }
    }

    /// Cualquier clic o rueda del ratón apaga el modo teclado local sin aviso.
    fn apagar_modo_teclado_por_raton(&mut self, cx: &mut Context<Self>) {
        crate::comps::foco::marcar_raton();
        if self.modo_teclado {
            self.modo_teclado = false;
            cx.notify();
        }
    }

    fn abrir_popup(&mut self, cx: &mut Context<Self>) {
        self.hover_bocina = true;
        // La columna que contiene la bocina y el carril ya está bajo el
        // puntero al abrirse; sin esto su `on_hover` no vuelve a dispararse al
        // bajar por el carril y el cierre diferido lo plegaba a los 180 ms.
        self.hover_panel = true;
        if !self.popup_volumen || self.popup_volumen_cerrando {
            if !self.popup_volumen {
                self.popup_volumen = true;
            }
            self.popup_volumen_cerrando = false;
            self.generacion_anim_popup = self.generacion_anim_popup.wrapping_add(1);
            cx.notify();
        }
        self.generacion_popup = self.generacion_popup.wrapping_add(1);
    }

    /// Inicia el cierre animado del carril de volumen; se desmonta al terminar.
    fn iniciar_cierre_popup(&mut self, cx: &mut Context<Self>) {
        if !self.popup_volumen || self.popup_volumen_cerrando {
            return;
        }
        self.popup_volumen_cerrando = true;
        self.generacion_anim_popup = self.generacion_anim_popup.wrapping_add(1);
        let generacion = self.generacion_anim_popup;
        let espera = espera_cierre_menu(cx.reduce_motion());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this.generacion_anim_popup == generacion && this.popup_volumen_cerrando {
                    this.popup_volumen = false;
                    this.popup_volumen_cerrando = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn cerrar_popup_sin_foco(&mut self, cx: &mut Context<Self>) {
        self.popup_teclado = false;
        self.hover_bocina = false;
        self.hover_panel = false;
        self.arrastrando_volumen = false;
        self.generacion_popup = self.generacion_popup.wrapping_add(1);
        self.iniciar_cierre_popup(cx);
    }

    fn programar_cierre_popup(&mut self, cx: &mut Context<Self>) {
        self.generacion_popup = self.generacion_popup.wrapping_add(1);
        let generacion = self.generacion_popup;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(MS_POPUP_VOLUMEN))
                .await;
            this.update(cx, |this, cx| {
                if this.generacion_popup == generacion
                    && !this.hover_bocina
                    && !this.hover_panel
                    && !this.arrastrando_volumen
                    && this.edicion_volumen.is_none()
                    && !this.popup_teclado
                {
                    this.iniciar_cierre_popup(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn volver_a_principal(&mut self, cx: &mut Context<Self>) {
        self.raiz.update(cx, |raiz, cx| raiz.volver_de_mini(cx));
    }

    fn registrar_observador_bounds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.observador_bounds.is_some() {
            return;
        }
        self.observador_bounds = Some(cx.observe_window_bounds(
            window,
            |this, window, cx| {
                let bounds = window.bounds();
                let ancho = f32::from(bounds.size.width);
                let alto = f32::from(bounds.size.height);
                if window.is_maximized()
                    || (ancho - crate::tema::escalar(ANCHO_MINI)).abs() > 4.0
                    || (alto - crate::tema::escalar(ALTO_MINI)).abs() > 4.0
                {
                    return;
                }
                let posicion = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                let pantalla =
                    crate::utils::ventana::identificador_pantalla_ventana(window, cx);
                this.raiz
                    .update(cx, |raiz, cx| raiz.recordar_posicion_mini(posicion, pantalla, cx));
            },
        ));
    }

    fn focos(&self) -> Vec<FocusHandle> {
        // Orden visual y de teclado: columna izquierda → topbar → barra de
        // duración. Dentro de la columna, de arriba abajo.
        let mut focos = vec![self.foco_bocina.clone()];
        if self.popup_volumen {
            focos.push(self.foco_volumen.clone());
            focos.push(self.foco_porcentaje.clone());
        } else {
            focos.push(self.foco_anterior.clone());
            focos.push(self.foco_siguiente.clone());
            focos.push(self.foco_play.clone());
        }
        focos.push(self.foco_pin.clone());
        if !cfg!(target_os = "linux") {
            //NoRevisadoLinux: en Linux con barra nativa el botón no existe.
            focos.push(self.foco_minimizar.clone());
            focos.push(self.foco_cerrar.clone());
        }
        focos.push(self.foco_seek.clone());
        focos
    }

    fn confirmar_edicion(&mut self, cx: &mut Context<Self>) {
        let Some(input) = self.edicion_volumen.take() else {
            return;
        };
        let texto = input.read(cx).value().to_string();
        if let Some(valor) = crate::ui::reproductor::barra_play::porcentaje_desde_texto(&texto) {
            let fraccion = valor as f32 / 100.0;
            self.raiz.update(cx, |raiz, cx| {
                raiz.fijar_volumen(fraccion, cx);
                raiz.guardar_volumen(cx);
            });
        }
        self.edicion_sub = None;
        cx.notify();
    }

    fn abrir_edicion_volumen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.edicion_volumen.is_some() {
            return;
        }
        let porcentaje = (self.raiz.read(cx).volumen * 100.0).round() as i32;
        let texto = porcentaje.to_string();
        let input = nuevo_estado(window, cx, texto.clone(), "");
        input.update(cx, |estado, cx| {
            estado.set_text_align(gpui::TextAlign::Center, cx);
        });
        let sub = cx.subscribe(&input, |this, _input, evento: &InputEvent, cx| match evento {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                if this.edicion_volumen.is_some() {
                    this.confirmar_edicion(cx);
                }
            }
            _ => {}
        });
        enfocar_al_final(&input, &texto, window, cx);
        self.edicion_volumen = Some(input);
        self.edicion_sub = Some(sub);
        if !self.popup_volumen || self.popup_volumen_cerrando {
            self.popup_volumen = true;
            self.popup_volumen_cerrando = false;
            self.generacion_anim_popup = self.generacion_anim_popup.wrapping_add(1);
        }
        cx.notify();
    }

    fn cerrar_edicion_volumen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edicion_volumen = None;
        self.edicion_sub = None;
        window.focus(&self.foco_raiz, cx);
        cx.notify();
    }

    fn accion_area_siguiente(
        &mut self,
        _: &crate::comps::foco::AreaSiguiente,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let evento = crate::comps::foco::evento_tab(false);
        self.manejar_tecla(&evento, window, cx);
    }

    fn accion_area_anterior(
        &mut self,
        _: &crate::comps::foco::AreaAnterior,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let evento = crate::comps::foco::evento_tab(true);
        self.manejar_tecla(&evento, window, cx);
    }

    fn manejar_tecla(
        &mut self,
        evento: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let clave = evento.keystroke.key.as_str();
        let mods = evento.keystroke.modifiers;
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        crate::comps::controles::ocultar_tooltips(window, cx);

        if self.edicion_volumen.is_some() {
            if self.modo_teclado && sin_mods && matches!(clave, "up" | "down") {
                self.confirmar_edicion(cx);
                let atras = clave == "up";
                let focos = self.focos();
                if let Some(actual) =
                    focos.iter().position(|foco| foco == &self.foco_porcentaje)
                {
                    let total = focos.len();
                    let siguiente = if atras {
                        (actual + total - 1) % total
                    } else {
                        (actual + 1) % total
                    };
                    window.focus(&focos[siguiente], cx);
                    cx.notify();
                }
                cx.stop_propagation();
                return;
            }
            match clave {
                "enter" => {
                    self.confirmar_edicion(cx);
                    window.focus(&self.foco_raiz, cx);
                    cx.stop_propagation();
                }
                "escape" => self.cerrar_edicion_volumen(window, cx),
                // El resto viaja al InputState enfocado (caret, selección,
                // borrado y flechas) sin disparar atajos globales.
                _ => {}
            }
            return;
        }

        match clave {
            "escape" => {
                if self.popup_volumen {
                    let tenia_foco = self.popup_teclado
                        || self.foco_volumen.is_focused(window)
                        || self.foco_porcentaje.is_focused(window);
                    self.cerrar_popup_sin_foco(cx);
                    if tenia_foco {
                        window.focus(&self.foco_raiz, cx);
                    }
                } else {
                    self.volver_a_principal(cx);
                }
                cx.stop_propagation();
            }
            "+" | "=" if mods.control && !mods.alt && !mods.platform => {
                let raiz = self.raiz.clone();
                window.defer(cx, move |_window, cx| {
                    raiz.update(cx, |raiz, cx| {
                        let escala = raiz.ajustes.escala_ui.siguiente();
                        raiz.aplicar_escala_ui(escala, cx);
                    });
                });
                cx.stop_propagation();
            }
            "-" | "_" if mods.control && !mods.alt && !mods.platform => {
                let raiz = self.raiz.clone();
                window.defer(cx, move |_window, cx| {
                    raiz.update(cx, |raiz, cx| {
                        let escala = raiz.ajustes.escala_ui.anterior();
                        raiz.aplicar_escala_ui(escala, cx);
                    });
                });
                cx.stop_propagation();
            }
            "space" if sin_mods => {
                self.raiz.update(cx, |raiz, cx| raiz.alternar_reproduccion(cx));
                cx.stop_propagation();
            }
            "tab" if !mods.control && !mods.alt && !mods.platform => {
                self.modo_teclado = true;
                let focos = self.focos();
                let actual = focos.iter().position(|foco| foco.is_focused(window));
                let siguiente = match (actual, mods.shift) {
                    (Some(i), true) => (i + focos.len() - 1) % focos.len(),
                    (Some(i), false) => (i + 1) % focos.len(),
                    (None, _) => 0,
                };
                marcar_teclado();
                window.focus(&focos[siguiente], cx);
                cx.notify();
                cx.stop_propagation();
            }
            "left" if mods.control && !mods.shift => {
                self.raiz.update(cx, |raiz, cx| raiz.cambiar_tiempo(-10.0, cx));
                cx.stop_propagation();
            }
            "right" if mods.control && !mods.shift => {
                self.raiz.update(cx, |raiz, cx| raiz.cambiar_tiempo(10.0, cx));
                cx.stop_propagation();
            }
            "left" if mods.shift && !mods.control => {
                self.raiz.update(cx, |raiz, cx| raiz.anterior(cx));
                cx.stop_propagation();
            }
            "right" if mods.shift && !mods.control => {
                self.raiz.update(cx, |raiz, cx| raiz.siguiente(cx));
                cx.stop_propagation();
            }
            "up" if mods.control && !mods.shift => {
                self.raiz.update(cx, |raiz, cx| raiz.ajustar_volumen(0.10, true, cx));
                cx.stop_propagation();
            }
            "down" if mods.control && !mods.shift => {
                self.raiz.update(cx, |raiz, cx| raiz.ajustar_volumen(-0.10, true, cx));
                cx.stop_propagation();
            }
            "up" | "down" | "left" | "right" if sin_mods => {
                if self.modo_teclado {
                    let atras = matches!(clave, "up" | "left");
                    let focos = self.focos();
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
                cx.stop_propagation();
            }
            "enter" if sin_mods => {
                if self.foco_bocina.is_focused(window) {
                    self.abrir_popup(cx);
                    self.popup_teclado = true;
                    window.focus(&self.foco_volumen, cx);
                    cx.stop_propagation();
                } else if self.foco_minimizar.is_focused(window) {
                    window.minimize_window();
                    cx.stop_propagation();
                } else if self.foco_cerrar.is_focused(window) {
                    self.volver_a_principal(cx);
                    cx.stop_propagation();
                } else if self.foco_pin.is_focused(window) {
                    self.raiz
                        .update(cx, |raiz, cx| raiz.alternar_fijar_mini(window, cx));
                    cx.stop_propagation();
                } else if self.foco_porcentaje.is_focused(window) {
                    self.abrir_edicion_volumen(window, cx);
                    cx.stop_propagation();
                }
            }
            _ => {}
        }
    }
}

impl Render for Mini {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // En Linux el marco nativo puede maximizar la mini aunque los hints de
        // tamaño fijo estén publicados; se devuelve a su medida compacta.
        #[cfg(target_os = "linux")]
        {
            let maximizada = window.is_maximized();
            if maximizada && !self.maximizada_vista {
                window.zoom_window();
                let ancho = crate::tema::escalar(ANCHO_MINI);
                let alto = crate::tema::escalar(ALTO_MINI);
                window.resize(size(gpui::px(ancho), gpui::px(alto)));
            }
            self.maximizada_vista = maximizada;
        }
        // Inicializa SMTC/barra de tareas desde la primera ventana que renderiza:
        // la principal puede arrancar oculta (archivo en `argv`) y no dibujar.
        if !self.sistemas_asegurados {
            self.sistemas_asegurados = true;
            let hwnd = crate::utils::ventana::identificador_nativo(window);
            let raiz = self.raiz.clone();
            window.defer(cx, move |_window, cx| {
                raiz.update(cx, |raiz, cx| {
                    raiz.asegurar_sistemas(hwnd, false, cx)
                });
            });
        }
        if self.modo_teclado && !crate::comps::foco::modo_teclado() {
            self.modo_teclado = false;
        }
        crate::comps::foco::fijar_modo(self.modo_teclado);
        cx.set_cursor_hide_mode(crate::comps::foco::modo_cursor_teclado(self.modo_teclado));
        let debil = cx.entity().downgrade();
        let cache_caratulas = self.raiz.read(cx).cache_caratulas.clone();
        let (usa_color, usa_fondos, caratula, pin, titulo, artista, fraccion,
             tiempo_actual, tiempo_total, reproduciendo, puede_anterior, puede_siguiente,
             volumen, porcentaje, vacio) = {
            let raiz = self.raiz.read(cx);
            let pista = raiz.cola.actual().cloned();
            let total = pista.as_ref().map(|p| p.duracion).unwrap_or_default();
            (
                raiz.ajustes.usa_colores_reproduccion(),
                raiz.ajustes.usa_fondos_color(),
                pista
                    .as_ref()
                    .and_then(|p| p.caratula.clone().or_else(|| p.caratula_grande.clone())),
                raiz.ajustes.mini_siempre_visible,
                pista.as_ref().map(|p| p.titulo.clone()).unwrap_or_default(),
                pista
                    .as_ref()
                    .map(|p| artista_visible(&p.artista).to_string())
                    .unwrap_or_default(),
                raiz.fraccion_progreso(),
                crate::utils::formatear::duracion(raiz.posicion),
                crate::utils::formatear::duracion(total),
                raiz.reproduciendo,
                raiz.puede_anterior(),
                raiz.puede_siguiente(),
                raiz.volumen,
                (raiz.volumen * 100.0).round() as i32,
                pista.is_none(),
            )
        };
        let paleta = if usa_color {
            self.raiz.update(cx, |raiz, cx| raiz.paleta_pantalla(caratula.as_ref(), cx))
        } else {
            PaletaAlbum::del_tema()
        };
        let fondo_card = if usa_fondos {
            color(paleta.fondo)
        } else {
            color(crate::tema::fondo())
        };
        let fondo_sidebar = if usa_fondos {
            color(paleta.panel)
        } else {
            color(panel())
        };
        let acento = color(paleta.acento);
        let texto_c = color(paleta.texto);
        let tenue_c = color(paleta.texto_tenue);
        let borde_c = color(paleta.borde);
        let panel_alt_c = color(paleta.panel_alt);
        let ancho_hueco_tiempo = ancho_tiempo(&tiempo_actual, &tiempo_total);

        let icono_play = if reproduciendo {
            RUTA_ICONO_PAUSA
        } else if vacio {
            RUTA_ICONO_MEZCLAR
        } else {
            RUTA_ICONO_PLAY
        };
        let silenciado = volumen <= 0.0;

        // Botones de transporte.
        let debil_prev = debil.clone();
        let boton_prev = BotonPixelado::nuevo(
            "mini_anterior",
            RUTA_ICONO_ANTERIOR,
            false,
            move |_, _, cx| {
                debil_prev
                    .update(cx, |this, cx| {
                        this.raiz
                            .update(cx, |raiz, cx| raiz.anterior(cx));
                    })
                    .ok();
            },
        )
        .grande()
        .ampliar(EXTRA_TRANSPORTE_MINI)
        .secundario()
        .icono_acento()
        .atenuar_deshabilitado()
        .deshabilitado(!puede_anterior)
        .paleta(paleta)
        .etiqueta(cadena(Clave::SistemaAnterior))
        .foco(self.foco_anterior.clone());
        let debil_play = debil.clone();
        let boton_play = BotonPixelado::nuevo(
            "mini_play",
            icono_play,
            true,
            move |_, _, cx| {
                debil_play
                    .update(cx, |this, cx| {
                        this.raiz.update(cx, |raiz, cx| raiz.alternar_reproduccion(cx));
                    })
                    .ok();
            },
        )
        .paleta(paleta)
        .etiqueta(if reproduciendo {
            cadena(Clave::ComunPausa)
        } else {
            cadena(Clave::ComunReproducir)
        })
        .grande()
        .ampliar(EXTRA_TRANSPORTE_MINI)
        .foco(self.foco_play.clone())
        .redondo(!reproduciendo);
        let debil_next = debil.clone();
        let boton_next = BotonPixelado::nuevo(
            "mini_siguiente",
            RUTA_ICONO_SIGUIENTE,
            false,
            move |_, _, cx| {
                debil_next
                    .update(cx, |this, cx| {
                        this.raiz.update(cx, |raiz, cx| raiz.siguiente(cx));
                    })
                    .ok();
            },
        )
        .grande()
        .ampliar(EXTRA_TRANSPORTE_MINI)
        .secundario()
        .icono_acento()
        .atenuar_deshabilitado()
        .deshabilitado(!puede_siguiente)
        .paleta(paleta)
        .etiqueta(cadena(Clave::SistemaSiguiente))
        .foco(self.foco_siguiente.clone());

        // Seek.
        let debil_seek = debil.clone();
        let debil_seek_rueda = debil.clone();
        let bounds_seek = Rc::clone(&self.bounds_seek);
        let carril_seek = CarrilDeslizador::nuevo(
            "mini-seek",
            fraccion,
            bounds_seek,
            move |fraccion, _window, cx| {
                debil_seek
                    .update(cx, |this, cx| {
                        this.raiz.update(cx, |raiz, cx| raiz.buscar_fraccion(fraccion, cx));
                    })
                    .ok();
            },
        )
        .foco(self.foco_seek.clone())
        .relleno(acento)
        .carril_paleta(panel_alt_c)
        .resalte_foco(color(paleta.hover()))
        .etiqueta(cadena(Clave::CarrilProgreso))
        .al_rueda(move |evento, _window, cx| {
            debil_seek_rueda
                .update(cx, |this, cx| {
                    this.raiz
                        .update(cx, |raiz, cx| raiz.rueda_progreso(evento, cx));
                })
                .ok();
            cx.stop_propagation();
        });

        // Volumen (bocina + popup vertical).
        let debil_bocina = debil.clone();
        let debil_bocina_hover = debil.clone();
        let debil_vol = debil.clone();
        let debil_soltar = debil.clone();
        let debil_vol_rueda = debil.clone();
        let foco_vol_bocina = self.foco_volumen.clone();
        let bounds_vol = Rc::clone(&self.bounds_volumen);
        let boton_bocina = BotonPixelado::nuevo(
            "mini_bocina",
            if silenciado {
                RUTA_ICONO_MUTE
            } else {
                RUTA_ICONO_VOLUMEN
            },
            false,
            move |evento, window, cx| {
                if matches!(evento, gpui::ClickEvent::Keyboard(_)) {
                    debil_bocina
                        .update(cx, |this, cx| {
                            this.abrir_popup(cx);
                            this.popup_teclado = true;
                        })
                        .ok();
                    window.focus(&foco_vol_bocina, cx);
                } else {
                    debil_bocina
                        .update(cx, |this, cx| {
                            this.raiz
                                .update(cx, |raiz, cx| raiz.alternar_silencio(cx));
                        })
                        .ok();
                }
            },
        )
        .glifo(ICONO_M)
        .icono_acento()
        .paleta(paleta)
        .etiqueta(cadena(Clave::CarrilVolumen))
        .foco(self.foco_bocina.clone());
        let carril_vol = CarrilDeslizador::nuevo(
            "mini-volumen",
            volumen,
            bounds_vol,
            move |fraccion, _window, cx| {
                debil_vol
                    .update(cx, |this, cx| {
                        this.raiz.update(cx, |raiz, cx| raiz.fijar_volumen(fraccion, cx));
                    })
                    .ok();
            },
        )
        .vertical(LARGO_CARRIL_VOLUMEN_MINI)
        .ayuda_a_la_derecha()
        .foco(self.foco_volumen.clone())
        .relleno(acento)
        .carril_paleta(panel_alt_c)
        .resalte_foco(color(paleta.hover()))
        .etiqueta(cadena(Clave::CarrilVolumen))
        .al_soltar(move |_window, cx| {
            debil_soltar
                .update(cx, |this, cx| {
                    this.raiz.update(cx, |raiz, cx| raiz.guardar_volumen(cx));
                })
                .ok();
        })
        .al_rueda(move |evento, _window, cx| {
            debil_vol_rueda
                .update(cx, |this, cx| {
                    this.raiz
                        .update(cx, |raiz, cx| raiz.rueda_volumen(evento, cx));
                })
                .ok();
            cx.stop_propagation();
        });

        // Porcentaje editable.
        let foco_porcentaje_campo = self.foco_porcentaje.clone();
        let porcentaje_enfocado =
            crate::comps::foco::anillo_visible(Some(&self.foco_porcentaje), window);
        let porcentaje_widget = if let Some(input) = self.edicion_volumen.as_ref() {
            div()
                .w_full()
                .flex()
                .justify_center()
                .child(campo_porcentaje(
                    "mini_porcentaje_edicion",
                    input,
                    Some(ANCHO_CAMPO_PORCENTAJE),
                    texto_c,
                    fondo_card,
                    acento,
                    cx,
                ))
                .into_any_element()
        } else {
            let debil_edit = debil.clone();
            let mut el = div()
                .id("mini_porcentaje")
                .relative()
                .track_focus(&foco_porcentaje_campo)
                .cursor_text()
                .text_size(px(TEXTO_M))
                .text_color(texto_c)
                .on_click(move |evento: &gpui::ClickEvent, window, cx| {
                    let doble = matches!(
                        evento,
                        gpui::ClickEvent::Mouse(mouse) if mouse.down.click_count >= 2
                    );
                    if doble {
                        debil_edit
                            .update(cx, |this, cx| this.abrir_edicion_volumen(window, cx))
                            .ok();
                    }
                })
                .child(format!("{porcentaje}%"));
            if porcentaje_enfocado {
                el = el.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
            }
            el.into_any_element()
        };
        // Topbar: isotipo + chincheta + minimizar + volver.
        let debil_pin = debil.clone();
        let boton_pin = BotonPixelado::nuevo(
            "mini_pin",
            RUTA_ICONO_FIJAR,
            pin,
            move |_, window, cx| {
                debil_pin
                    .update(cx, |this, cx| {
                        this.raiz
                            .update(cx, |raiz, cx| raiz.alternar_fijar_mini(window, cx));
                    })
                    .ok();
            },
        )
        .glifo(ICONO_S)
        .paleta(paleta)
        .etiqueta(cadena(Clave::MiniSiempreVisible))
        .foco(self.foco_pin.clone());
        let boton_pin = con_tooltip(
            SharedString::from("tip-mini-pin"),
            cadena(Clave::MiniSiempreVisible),
            boton_pin,
        );
        let hover_cerrar = window.use_keyed_state(
            SharedString::from("mini_hover_cerrar"),
            cx,
            |_, _| false,
        );
        let hover_activo = *hover_cerrar.read(cx);
        let debil_hover_cerrar = hover_cerrar.clone();
        let debil_cerrar = debil.clone();
        let debil_cerrar_hover = debil.clone();
        let boton_cerrar = BotonPixelado::nuevo(
            "mini_cerrar",
            if hover_activo {
                RUTA_ICONO_MAXI
            } else {
                RUTA_ICONO_QUITAR
            },
            false,
            move |_, _, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.volver_a_principal(cx))
                    .ok();
            },
        )
        .glifo(ICONO_S)
        .paleta(paleta)
        .etiqueta(cadena(Clave::MiniVolver))
        .foco(self.foco_cerrar.clone());
        let cerrar_zona = div()
            .id("mini_cerrar_zona")
            .on_hover(move |hovered, _window, cx| {
                debil_cerrar_hover
                    .update(cx, |this, cx| {
                        let _ = this;
                        cx.notify();
                    })
                    .ok();
                debil_hover_cerrar.update(cx, |valor, cx| {
                    if *valor != *hovered {
                        *valor = *hovered;
                        cx.notify();
                    }
                });
            })
            .child(
                div()
                    .id("mini_cerrar_tip")
                    .tooltip_anclado_en(
                        cadena(Clave::MiniVolver),
                        gpui_base::Placement::Bottom,
                    )
                    .child(boton_cerrar),
            );
        let (fondo_iso, cinta_iso) = crate::ui::barra_titulo::colores_iso(&paleta);
        let brillo_iso = crate::ui::barra_titulo::oscurecido(fondo_iso);
        let isotipo = div()
            .relative()
            .w(px(ANCHO_ISO))
            .h(px(ALTO_ISO))
            .flex_shrink_0()
            .child(
                svg()
                    .path(RUTA_ISO_FONDO)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .text_color(color(fondo_iso)),
            )
            .child(
                svg()
                    .path(RUTA_ISO_BRILLO)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .text_color(color(brillo_iso)),
            )
            .child(
                svg()
                    .path(RUTA_ISO_CINTA)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .text_color(color(cinta_iso)),
            );
        let boton_minimizar = if !crate::utils::ventana::barra_nativa(window) {
            //NoRevisadoLinux: en Linux con barra nativa el botón no existe.
            con_tooltip(
                SharedString::from("tip-mini-minimizar"),
                cadena(Clave::ComunMinimizar),
                BotonPixelado::nuevo(
                    "mini_minimizar",
                    RUTA_ICONO_MINIMIZAR,
                    false,
                    move |_, window, _cx| {
                        window.minimize_window();
                    },
                )
                .glifo(ICONO_S)
                .paleta(paleta)
                .etiqueta(cadena(Clave::ComunMinimizar))
                .foco(self.foco_minimizar.clone()),
            )
            .into_any_element()
        } else {
            div().into_any_element()
        };
        let topbar = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(ALTO_BARRA_TITULO))
            .px(px(PADDING_BARRA_TITULO))
            .flex()
            .items_center()
            .justify_between()
            .child(
                //NoRevisadoLinux: en Linux el arrastre lo lleva el gestor.
                div()
                    .id("mini_topbar_arrastre")
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(isotipo),
            )
            .child({
                let mut acciones = div()
                    .flex()
                    .items_center()
                    .gap(px(SEPARACION_BARRA_TITULO))
                    .child(boton_pin);
                // En Linux la X y minimizar los pone el marco nativo de la
                // ventana; la topbar deja solo la chincheta.
                if !crate::utils::ventana::barra_nativa(window) {
                    acciones = acciones.child(boton_minimizar).child(cerrar_zona);
                }
                acciones
            });

        // Contenido central.
        let titulo = if vacio {
            cadena(Clave::ComunSinReproduccion).to_string()
        } else {
            titulo
        };
        let subtitulo = if vacio { String::new() } else { artista };
        let ancho_texto_mini = ANCHO_MINI - ANCHO_COLUMNA_VOLUMEN - 2.0 * ESPACIO_M;
        let zona_texto = div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w_full()
            .min_w(px(0.0))
            .child(
                div().w_full().flex().justify_center().child(
                    Marquesina::nueva(titulo, acento)
                        .tamano(TEXTO_L)
                        .titulo()
                        .centrada()
                        .hasta(ancho_texto_mini),
                ),
            )
            .child(
                div().w_full().flex().justify_center().child(
                    div()
                        .max_w(px(ancho_texto_mini))
                        .truncate()
                        .text_align(gpui::TextAlign::Center)
                        .font_family(FAMILIA_UI)
                        .text_size(px(TEXTO_M))
                        .text_color(tenue_c)
                        .child(subtitulo),
                ),
            );
        let seek_row = div()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .w_full()
            .child(
                div()
                    .w(px(ancho_hueco_tiempo))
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
                    .w(px(ancho_hueco_tiempo))
                    .flex_shrink_0()
                    .flex()
                    .justify_start()
                    .text_size(px(TEXTO_M))
                    .text_color(tenue_c)
                    .child(tiempo_total),
            );
        let contenido = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .px(px(ESPACIO_M))
            .pt(px(ESPACIO_L))
            .pb(px(MARGEN_MINI))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .justify_center()
                    .child(
                        // Zona de arrastre por debajo de la topbar (botones) y
                        // por encima de la fila de duración.
                        //NoRevisadoLinux: en Linux el arrastre lo lleva el gestor.
                        div()
                            .absolute()
                            .top(px(ALTO_BARRA_TITULO - ESPACIO_L))
                            .left(px(-ESPACIO_M))
                            .right(px(-ESPACIO_M))
                            .bottom_0()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(zona_texto),
            )
            .child(seek_row);

        // Carril izquierdo: bocina arriba y, debajo, los transportes apilados
        // o el carril de volumen desplegado (que los sustituye).
        let debil_hover_bocina = debil_bocina_hover;
        let debil_lane = debil.clone();
        let bocina_zona = div()
            .id("mini_bocina_zona")
            .on_hover(move |hovered, _window, cx| {
                debil_hover_bocina
                    .update(cx, |this, cx| {
                        if *hovered {
                            this.abrir_popup(cx);
                        } else {
                            this.hover_bocina = false;
                            if this.popup_volumen
                                && this.edicion_volumen.is_none()
                                && !this.popup_teclado
                            {
                                this.programar_cierre_popup(cx);
                            }
                        }
                    })
                    .ok();
            })
            .child(boton_bocina);
        // Los transportes solo quedan debajo mientras se funde el cierre: con
        // el carril abierto no deben capturar el puntero ni el hover.
        let transportes_carril = if !self.popup_volumen || self.popup_volumen_cerrando {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(GAP_TRANSPORTE_MINI))
                .child(boton_prev)
                .child(boton_next)
                .child(boton_play)
                .into_any_element()
        } else {
            div().into_any_element()
        };
        let panel_volumen = if self.popup_volumen {
            let contenido_volumen = div()
                .flex()
                .flex_col()
                .items_center()
                .justify_between()
                .w(px(ANCHO_COLUMNA_VOLUMEN))
                .h(px(ALTO_VOLUMEN_MINI))
                .pt(px(ESPACIO_S))
                .pb(px(RELLENO_COLUMNA_MINI))
                .gap(px(ESPACIO_S))
                .child(
                    div()
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(carril_vol),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(porcentaje_widget),
                );
            let panel = div()
                .absolute()
                .bg(fondo_sidebar)
                .child(contenido_volumen);
            panel_desplegable_vertical(
                panel,
                "mini_volumen",
                "mini_volumen",
                self.generacion_anim_popup,
                self.popup_volumen_cerrando,
                CajaDespliegueVertical {
                    izquierda: 0.0,
                    arriba: 0.0,
                    ancho: ANCHO_COLUMNA_VOLUMEN,
                    alto_estimado: ALTO_VOLUMEN_MINI,
                    borde: 0.0,
                    desde_abajo: false,
                },
                window,
                cx,
            )
        } else {
            div().into_any_element()
        };
        let zona_baja = div()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_end()
            .flex_1()
            .w_full()
            .min_h(px(0.0))
            .child(transportes_carril)
            .child(panel_volumen);
        // La columna izquierda mantiene la bandeja abierta mientras el puntero
        // o un arrastre siguen dentro de ella.
        let debil_columna = debil.clone();
        let bounds_columna = Rc::clone(&self.bounds_columna);
        let bounds_columna_pintura = Rc::clone(&self.bounds_columna);
        let columna_volumen = div()
            .id("mini_carril_volumen")
            .relative()
            .w(px(ANCHO_COLUMNA_VOLUMEN))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .py(px(RELLENO_VERTICAL_COLUMNA_MINI))
            .flex_shrink_0()
            .child(
                canvas(
                    move |bounds, _, _| bounds_columna_pintura.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                debil_columna
                    .update(cx, |this, _cx| {
                        this.arrastrando_volumen = true;
                    })
                    .ok();
            })
            .on_hover(move |hovered, _window, cx| {
                debil_lane
                    .update(cx, |this, cx| {
                        if this.popup_volumen {
                            this.hover_panel = *hovered;
                            if *hovered {
                                this.generacion_popup =
                                    this.generacion_popup.wrapping_add(1);
                                if this.popup_volumen_cerrando {
                                    this.popup_volumen_cerrando = false;
                                    this.generacion_anim_popup =
                                        this.generacion_anim_popup.wrapping_add(1);
                                    cx.notify();
                                }
                            } else if !this.arrastrando_volumen
                                && this.edicion_volumen.is_none()
                                && !this.popup_teclado
                            {
                                // Salir del carril pliega con el fundido de
                                // cierre y deja ver los transportes.
                                this.cerrar_popup_sin_foco(cx);
                            }
                        }
                    })
                    .ok();
            })
            .child(bocina_zona)
            .child(zona_baja);
        let _ = &bounds_columna;

        let fondo_raiz = fondo_card;
        let radio = crate::tema::ajustar_a_dispositivo(
            crate::tema::RADIO_TARJETA,
            window.scale_factor() * crate::tema::escala_ui(),
        );
        let contenido_tarjeta = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .rounded_tl(px(radio))
            .overflow_hidden()
            .bg(fondo_card)
            .border_l_1()
            .border_t_1()
            .border_color(borde_c)
            .when_some(caratula.as_ref(), |el, ruta| {
                el.child(
                    img(ruta.clone())
                        .absolute()
                        .inset_0()
                        .size_full()
                        .rounded_tl(px(radio))
                        .object_fit(gpui::ObjectFit::Cover)
                        .with_animation(id_fundido(ruta), animacion_fundido(), |el, progreso| {
                            el.opacity(0.25 * progreso)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .size_full()
                        .rounded_tl(px(radio))
                        .backdrop_blur(px(crate::tema::DESENFOQUE_MINI)),
                )
            })
            .child(contenido)
            .child(topbar);
        let tarjeta = div()
            .relative()
            .flex()
            .flex_row()
            .size_full()
            .bg(fondo_sidebar)
            .overflow_hidden()
            // Columna del volumen a la izquierda y tarjeta a su derecha; la
            // ayuda del carril se pinta diferida por encima del contenido.
            .child(columna_volumen)
            .child(contenido_tarjeta);


        let debil_raton_raiz = cx.entity().downgrade();
        let guarda_raiz = crate::comps::foco::guarda_raton(move |_window, cx| {
            debil_raton_raiz
                .update(cx, |this, cx| this.apagar_modo_teclado_por_raton(cx))
                .ok();
        });
        let mut root = div()
            .id("mini-raiz")
            .relative()
            .flex()
            .size_full()
            .track_focus(&self.foco_raiz)
            .on_action(cx.listener(Self::accion_area_siguiente))
            .on_action(cx.listener(Self::accion_area_anterior))
            .bg(fondo_raiz)
            .text_color(texto_c)
            .font_family(FAMILIA_UI)
            .child(guarda_raiz)
            .child(tarjeta);
        let debil_teclado = debil.clone();
        root = root.capture_key_down(move |evento, window, cx| {
            debil_teclado
                .update(cx, |this, cx| this.manejar_tecla(evento, window, cx))
                .ok();
        });
        let debil_teclado_up = debil.clone();
        root = root.capture_key_up(move |evento, _window, cx| {
            if evento.keystroke.key == "space" {
                cx.stop_propagation();
            }
            let _ = &debil_teclado_up;
        });
        let debil_raton = debil.clone();
        root = root.on_mouse_down(MouseButton::Left, move |evento, window, cx| {
            crate::comps::controles::ocultar_tooltips(window, cx);
            debil_raton
                .update(cx, |this, cx| {
                    let dentro = this.bounds_columna.get().contains(&evento.position);
                    let estaba_teclado = this.modo_teclado;
                    this.apagar_modo_teclado_por_raton(cx);
                    this.arrastrando_volumen = dentro;
                    if this.popup_volumen && !dentro {
                        this.cerrar_popup_sin_foco(cx);
                        if this.foco_volumen.is_focused(window)
                            || this.foco_porcentaje.is_focused(window)
                        {
                            window.focus(&this.foco_raiz, cx);
                        }
                    } else if estaba_teclado {
                        cx.notify();
                    }
                })
                .ok();
        });
        let debil_soltar = debil.clone();
        root = root.on_mouse_up(MouseButton::Left, move |evento, _window, cx| {
            debil_soltar
                .update(cx, |this, cx| {
                    this.arrastrando_volumen = false;
                    if this.popup_volumen
                        && this.edicion_volumen.is_none()
                        && !this.popup_teclado
                        && !this.bounds_columna.get().contains(&evento.position)
                    {
                        this.cerrar_popup_sin_foco(cx);
                    }
                })
                .ok();
        });
        gpui::image_cache(cache_caratulas)
            .size_full()
            .child(root)
            .into_any_element()
    }
}

/// Devuelve el origen de la mini en el monitor elegido y, si la posición
/// guardada no pertenece a esa pantalla, el centro con el que sustituirla.
fn origen_mini_en_area(
    area: Bounds<Pixels>,
    posicion: Option<(f32, f32)>,
    ancho: f32,
    alto: f32,
) -> ((f32, f32), Option<(f32, f32)>) {
    let izquierda = f32::from(area.origin.x);
    let arriba = f32::from(area.origin.y);
    let ancho_pantalla = f32::from(area.size.width).max(1.0);
    let alto_pantalla = f32::from(area.size.height).max(1.0);
    let centrada = (
        izquierda + (ancho_pantalla - ancho) / 2.0,
        arriba + (alto_pantalla - alto) / 2.0,
    );
    let valida = posicion.filter(|(x, y)| {
        let centro_x = x + ancho / 2.0;
        let centro_y = y + alto / 2.0;
        centro_x >= izquierda
            && centro_x <= izquierda + ancho_pantalla
            && centro_y >= arriba
            && centro_y <= arriba + alto_pantalla
    });
    match valida {
        Some(posicion) => (posicion, None),
        None => (centrada, posicion.map(|_| centrada)),
    }
}

impl Raiz {
    pub(crate) fn abrir_mini(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cerrar_buscador_sin_foco(cx);
        if let Some(manejador) = self.mini_handle {
            if manejador
                .update(cx, |_, window, _| {
                    crate::utils::ventana::mostrar_ventana(window);
                })
                .is_ok()
            {
                return;
            }
            self.mini_handle = None;
            self.dueno_mini = None;
        }
        if self.mini_abriendo {
            return;
        }
        self.mini_abriendo = true;
        self.generacion_mini = self.generacion_mini.wrapping_add(1);
        let generacion = self.generacion_mini;
        let ancho = crate::tema::escalar(ANCHO_MINI);
        let alto = crate::tema::escalar(ALTO_MINI);
        let tamano = size(gpui::px(ancho), gpui::px(alto));
        // Con posición guardada se intenta restaurar en su monitor; al
        // arrancar oculta manda el monitor de la invocación.
        let desde_arranque = !self.ventana_visible || !window.is_visible();
        let (identificador_pantalla, area, display_id): (
            Option<String>,
            Bounds<Pixels>,
            Option<gpui::DisplayId>,
        ) = {
            #[cfg(target_os = "linux")]
            {
                //NoRevisadoLinux: GPUI expone una sola pantalla (la unión de
                // todos los monitores); en X11 se usan los de RandR.
                let monitores = crate::utils::ventana::monitores_x11();
                let guardada = self.ajustes.mini_pantalla.as_deref().and_then(|id| {
                    monitores.iter().find(|monitor| monitor.id == id).cloned()
                });
                let actual =
                    crate::utils::ventana::monitor_para_bounds(&monitores, window.bounds());
                let principal = monitores
                    .iter()
                    .find(|monitor| monitor.primary)
                    .or_else(|| monitores.first())
                    .cloned();
                let pantalla = if desde_arranque {
                    actual.or(guardada)
                } else if self.ajustes.mini_posicion.is_some() {
                    guardada.or(actual)
                } else {
                    actual.or(guardada)
                }
                .or(principal);
                match pantalla {
                    Some(pantalla) => (Some(pantalla.id), pantalla.bounds, None),
                    None => (None, window.bounds(), None),
                }
            }
            #[cfg(not(target_os = "linux"))]
            {
                let pantallas = cx.displays();
                let pantalla_guardada = self.ajustes.mini_pantalla.as_deref().and_then(|uuid| {
                    pantallas
                        .iter()
                        .find(|pantalla| {
                            pantalla
                                .uuid()
                                .ok()
                                .map(|uuid| uuid.to_string())
                                .as_deref()
                                == Some(uuid)
                        })
                        .cloned()
                });
                let pantalla_actual = window.display(cx);
                let pantalla = if desde_arranque {
                    pantalla_actual.or(pantalla_guardada)
                } else if self.ajustes.mini_posicion.is_some() {
                    pantalla_guardada.or(pantalla_actual)
                } else {
                    pantalla_actual.or(pantalla_guardada)
                }
                .or_else(|| cx.primary_display())
                .or_else(|| pantallas.first().cloned());
                let identificador = pantalla
                    .as_ref()
                    .and_then(|pantalla| pantalla.uuid().ok())
                    .map(|uuid| uuid.to_string());
                let area = pantalla
                    .as_ref()
                    .map(|pantalla| pantalla.bounds())
                    .unwrap_or_else(|| window.bounds());
                let display_id = pantalla.as_ref().map(|pantalla| pantalla.id());
                (identificador, area, display_id)
            }
        };
        if let Some(identificador) = identificador_pantalla {
            if self.ajustes.mini_pantalla.as_deref() != Some(identificador.as_str()) {
                self.ajustes.mini_pantalla = Some(identificador);
                self.persistir_ajustes(cx);
            }
        }
        let (origen, reemplazo) =
            origen_mini_en_area(area, self.ajustes.mini_posicion, ancho, alto);
        if let Some(centrada) = reemplazo {
            self.ajustes.mini_posicion = Some(centrada);
            self.persistir_ajustes(cx);
        }
        let bounds = Bounds::new(point(gpui::px(origen.0), gpui::px(origen.1)), tamano);
        //NoRevisadoLinux: decoraciones del servidor en Linux, como la principal.
        #[cfg(target_os = "linux")]
        let window_decorations = Some(crate::utils::ventana::decoraciones_linux());
        #[cfg(not(target_os = "linux"))]
        let window_decorations = None;
        let raiz_para_mini = cx.entity();
        let raiz_cierre = cx.entity().downgrade();
        let pin = self.ajustes.mini_siempre_visible;
        let titulo_ventana = "MiniRetroly".to_string();
        let tarea = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                display_id,
                window_decorations,
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some(titulo_ventana.into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_background: gpui::WindowBackgroundAppearance::Opaque,
                app_id: Some("Retroly".into()),
                icon: crate::utils::ventana::icono_ventana(),
                // Tamaño fijo, sin maximizar; su X vuelve a la app completa.
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            move |window, cx| {
                window.on_window_should_close(cx, move |_window, cx| {
                    raiz_cierre
                        .update(cx, |raiz, cx| raiz.programar_volver_de_mini(cx))
                        .ok();
                    false
                });
                crate::utils::ventana::fijar_siempre_encima(window, pin);
                let mini = cx.new(|cx| Mini::nueva(raiz_para_mini, cx));
                let foco = mini.read(cx).foco_raiz.clone();
                mini.update(cx, |mini, cx| mini.registrar_observador_bounds(window, cx));
                let root = cx.new(|cx| gpui_base::Root::new(mini, window, cx));
                window.focus(&foco, cx);
                root
            },
        );
        let principal = self.ventana_principal;
        self.ventana_visible = false;
        crate::utils::ventana::ocultar_ventana(window);
        cx.spawn(async move |this, cx| {
            let resultado = tarea.await;
            let _ = this.update(cx, |this, cx| {
                let vigente = this.generacion_mini == generacion;
                if vigente {
                    this.mini_abriendo = false;
                }
                match resultado {
                    Ok(handle) => {
                        let manejador: gpui::AnyWindowHandle = handle.into();
                        if !vigente {
                            let _ = manejador.update(cx, |_, window, _| {
                                window.remove_window();
                            });
                            return;
                        }
                        // Refuerzo del tamaño compacto si el backend descartó las
                        // bounds por un cambio de monitor.
                        let dueno = manejador
                            .update(cx, |_, window, _| {
                                window.resize(tamano);
                                crate::utils::ventana::fijar_tamano_fijo(window, ancho, alto);
                                crate::utils::ventana::mostrar_ventana(window);
                                crate::utils::ventana::identificador_nativo(window)
                            })
                            .ok()
                            .flatten();
                        this.mini_handle = Some(manejador);
                        this.dueno_mini = dueno;
                        // Algunos WM/WSLg ignoran el primer `_NET_WM_STATE_ABOVE`.
                        #[cfg(target_os = "linux")]
                        if pin {
                            cx.spawn(async move |this, cx| {
                                cx.background_executor()
                                    .timer(Duration::from_millis(100))
                                    .await;
                                let _ = this.update(cx, |this, cx| {
                                    if this.mini_handle == Some(manejador) {
                                        let _ = manejador.update(cx, |_, window, _| {
                                            crate::utils::ventana::fijar_siempre_encima(window, true);
                                        });
                                    }
                                    cx.notify();
                                });
                            })
                            .detach();
                        }
                        cx.notify();
                    }
                    Err(error) => {
                        if !vigente {
                            return;
                        }
                        crate::utils::diagnostico::anotar(&format!(
                            "mini: no se pudo abrir: {error:#}"
                        ));
                        this.ventana_visible = true;
                        let _ = principal.update(cx, |_, window, _| {
                            crate::utils::ventana::mostrar_ventana(window);
                        });
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn programar_volver_de_mini(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(10))
                .await;
            this.update(cx, |this, cx| this.volver_de_mini(cx)).ok();
        })
        .detach();
    }

    pub(crate) fn recordar_posicion_mini(
        &mut self,
        posicion: (f32, f32),
        pantalla: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let cambio_posicion = self.ajustes.mini_posicion != Some(posicion);
        let cambio_pantalla = pantalla
            .as_ref()
            .is_some_and(|pantalla| self.ajustes.mini_pantalla.as_ref() != Some(pantalla));
        if cambio_posicion {
            self.ajustes.mini_posicion = Some(posicion);
        }
        if cambio_pantalla {
            self.ajustes.mini_pantalla = pantalla;
        }
        if cambio_posicion || cambio_pantalla {
            self.persistir_ajustes(cx);
        }
    }

    pub(crate) fn volver_de_mini(&mut self, cx: &mut Context<Self>) {
        // Mostrar la principal en el acto: la mini se cierra fuera de este
        // update, porque si el cierre viene de su propia X o de `Esc` su
        // ventana sigue en la pila de actualización y `remove_window` no la
        // alcanzaría (quedarían las dos ventanas vivas).
        self.generacion_mini = self.generacion_mini.wrapping_add(1);
        self.mini_abriendo = false;
        self.mini_entity = None;
        self.dueno_mini = None;
        self.ventana_visible = true;
        let foco = self.foco_raiz.clone();
        let _ = self.ventana_principal.update(cx, |_, window, cx| {
            crate::utils::ventana::mostrar_ventana(window);
            window.activate_window();
            window.focus(&foco, cx);
        });
        if let Some(manejador) = self.mini_handle.take() {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1))
                    .await;
                let mut posicion = None;
                let mut pantalla = None;
                let _ = manejador.update(cx, |_, window, cx| {
                    let b = window.bounds();
                    posicion = Some((f32::from(b.origin.x), f32::from(b.origin.y)));
                    pantalla =
                        crate::utils::ventana::identificador_pantalla_ventana(window, cx);
                    window.remove_window();
                });
                if let Some((x, y)) = posicion {
                    let _ = this.update(cx, |this, cx| {
                        this.ajustes.mini_posicion = Some((x, y));
                        if pantalla.is_some() {
                            this.ajustes.mini_pantalla = pantalla;
                        }
                        this.persistir_ajustes(cx);
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        cx.notify();
    }

    pub(crate) fn alternar_fijar_mini(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ajustes.mini_siempre_visible = !self.ajustes.mini_siempre_visible;
        let pin = self.ajustes.mini_siempre_visible;
        self.persistir_ajustes(cx);
        // Se aplica con la ventana actual: `mini_handle.update` reentrante
        // falla en silencio porque la mini ya está sacada de `cx.windows`.
        crate::utils::ventana::fijar_siempre_encima(window, pin);
        #[cfg(target_os = "linux")]
        if let Some(manejador) = self.mini_handle {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.mini_handle == Some(manejador) {
                        let _ = manejador.update(cx, |_, window, _| {
                            crate::utils::ventana::fijar_siempre_encima(window, pin);
                        });
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }
}

// Ajustes se usa para documentar que la mini comparte el archivo de ajustes.
const _: fn() -> Ajustes = Ajustes::default;

#[cfg(test)]
mod pruebas {
    use super::{
        ALTO_MINI, ANCHO_COLUMNA_VOLUMEN, ANCHO_MINI, GAP_TRANSPORTE_MINI, LADO_TRANSPORTE_MINI,
        RELLENO_COLUMNA_MINI, RELLENO_VERTICAL_COLUMNA_MINI, origen_mini_en_area,
    };
    use crate::tema::LADO_BOTON_ICONO;
    use gpui::{Bounds, point, px, size};

    #[test]
    fn la_mini_tiene_tamano_fijo() {
        assert_eq!(ANCHO_MINI, 360.0);
        assert_eq!(ALTO_MINI, 160.0);
    }

    #[test]
    fn el_carril_de_la_mini_tiene_relleno_simetrico_y_cabe_en_alto() {
        assert_eq!(LADO_TRANSPORTE_MINI, 40.0);
        assert_eq!(
            ANCHO_COLUMNA_VOLUMEN,
            LADO_TRANSPORTE_MINI + RELLENO_COLUMNA_MINI * 2.0
        );
        let bocina = LADO_BOTON_ICONO;
        let transportes = LADO_TRANSPORTE_MINI * 3.0 + GAP_TRANSPORTE_MINI * 2.0;
        assert!(bocina + transportes <= ALTO_MINI - RELLENO_VERTICAL_COLUMNA_MINI * 2.0);
    }

    #[test]
    fn la_posicion_guardada_solo_vale_en_su_monitor() {
        let area = Bounds::new(point(px(1920.0), px(0.0)), size(px(1280.0), px(720.0)));
        let (origen, reemplazo) =
            origen_mini_en_area(area, Some((2000.0, 100.0)), ANCHO_MINI, ALTO_MINI);
        assert_eq!(origen, (2000.0, 100.0));
        assert_eq!(reemplazo, None);

        let (origen, reemplazo) =
            origen_mini_en_area(area, Some((100.0, 100.0)), ANCHO_MINI, ALTO_MINI);
        let centrada = (1920.0 + (1280.0 - ANCHO_MINI) / 2.0, (720.0 - ALTO_MINI) / 2.0);
        assert_eq!(origen, centrada);
        assert_eq!(reemplazo, Some(centrada));

        let (origen, reemplazo) = origen_mini_en_area(area, None, ANCHO_MINI, ALTO_MINI);
        assert_eq!(origen, centrada);
        assert_eq!(reemplazo, None);
    }
}


