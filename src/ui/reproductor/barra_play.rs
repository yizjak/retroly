//! Barra del reproductor completa, popup de volumen y porcentaje editable.

use crate::tema::{TEXTO_S, TEXTO_M};
use crate::tema::{ESPACIO_M, ESPACIO_S};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnimationExt as _, AnyElement, BoxShadow, ClickEvent, Context, Entity, FocusHandle, Hsla,
    IntoElement, ParentElement, ScrollEvent, SharedString, Styled, Window, canvas, div,
};
use crate::comps::tokens::{
    MS_CIERRE_MENU, MS_MARGEN_CIERRE_MENU, a_diseno, mezclar_hsla, px,
    sombra_barra_reproductor,
};
use crate::comps::overlays::{CajaDespliegueVertical, panel_desplegable_vertical};
use gpui_base::input::{Input, InputBase, InputEvent, InputState};

use crate::comps::campo::{enfocar_al_final, nuevo_estado};
use crate::comps::controles::{BotonPixelado, TooltipAnclado};
use crate::comps::deslizador::{
    Deslizador as CarrilDeslizador, delta_progreso_rueda, lineas_rueda, pasos_rueda_acumulados,
    rueda_discreta, volumen_al_paso,
};
use crate::comps::interaccion::Marquesina;
use crate::ui::caratulas::portada;
use crate::comps::foco::anillo_visible;
use crate::comps::pintura::{anillo_foco_pixelado, silueta_pixelada};
use crate::ui::indicador::{TAMANO_PUNTO, indicador_reproduccion_con_alfa};
use super::onda::{indicador_barras_onda, indicador_onda, indicador_onda_amplitud};
use super::pantalla_completa::{EstadoPantalla, opacidad_pildora_morph};
use crate::ui::modales::OrigenColaPanel;
use crate::ajustes::MonitorBarra;
use crate::ui::menus::OrigenCancion;
use crate::ui::raiz::Raiz;
use crate::ui::tema::color;
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_ANTERIOR, RUTA_ICONO_COLA, RUTA_ICONO_FLECHA_ABAJO, RUTA_ICONO_INFO,
    RUTA_ICONO_MENU, RUTA_ICONO_MEZCLAR, RUTA_ICONO_MINI, RUTA_ICONO_MUTE, RUTA_ICONO_PAUSA,
    RUTA_ICONO_PLAY, RUTA_ICONO_QUITAR, RUTA_ICONO_REPETIR, RUTA_ICONO_SIGUIENTE,
    RUTA_ICONO_VOLUMEN,
};
use crate::tema::{
    ALFA_BARRA_FLOTANTE, ALTO_CAMPO_COMPACTO, ALTO_ONDA_BARRA, ALTO_SEEK,
    ANCHO_CAMPO_PORCENTAJE, ANCHO_CARACTER_TIEMPO, ANCHO_MAX_BARRA_FLOTANTE,
    ANCHO_ONDA_BARRA, ANCHO_TIEMPO_MINIMO, LADO_BOTON_ICONO, MARGEN_ICONO, MS_CAIDA_ONDA,
    MS_SUAVIZADO_BARRAS_ONDA, MS_SUBIDA_ONDA, RADIO_TARJETA,
    RECORTE_BOTON, borde, panel, panel_alt, texto as texto_color, texto_tenue,
};
/// Punto en pausa del indicador de tres puntos (monitor y resto de la app) y
/// su refuerzo sobre la caja de hover del monitor.
const ALFA_PAUSA_PUNTOS: f32 = 0.25;
const ALFA_PAUSA_PUNTOS_HOVER: f32 = 0.85;

/// Aire del panel de información de la barra.
const AIRE_PANEL_INFO: f32 = ESPACIO_S;
const LADO_PORTADA_BARRA: f32 = 40.0;
const SEPARACION_PORTADA_TEXTO: f32 = ESPACIO_M;
/// Alto fijo del contenido del transporte: el del panel de información con
/// portada, para que la barra no cambie de alto al aparecer la pista.
const ALTO_FILA_TRANSPORTE: f32 = LADO_PORTADA_BARRA + AIRE_PANEL_INFO * 2.0;
/// Relleno de la barra (izquierda, derecha, arriba y abajo simétricos).
const RELLENO_BARRA: f32 = ESPACIO_S;
/// Aire encima de la fila de seek; abajo no lleva porque el transporte ya
/// aporta su relleno superior.
const ESPACIO_SOBRE_SEEK: f32 = RELLENO_BARRA;
const MS_SEEK: u64 = 200;
const MS_VOLUMEN_POPUP: u64 = 180;
/// Ancho del popup de volumen y alto de referencia mientras se mide su contenido.
const ANCHO_POPUP_VOLUMEN: f32 = 48.0;
const ALTO_ESTIMADO_VOLUMEN: f32 = 130.0;
/// El popup se sale 6 px por la derecha de la bocina.
const DESBORDE_POPUP_VOLUMEN: f32 = 6.0;

/// Ancho de texto disponible en la zona izquierda de la barra antes de chocar
/// con el transporte central (descontando portada y aire del panel).
pub(crate) fn ancho_textos_barra(ancho_zona: f32) -> f32 {
    (ancho_zona - (LADO_PORTADA_BARRA + SEPARACION_PORTADA_TEXTO + 2.0 * AIRE_PANEL_INFO))
        .max(0.0)
}

/// Distancia desde el borde inferior de la ventana hasta el borde superior de
/// la barra flotante, según el avance de la fila de seek (`0..=1`). Es la
/// reserva exacta para el contenido y el inset inferior de la barra de scroll:
/// el último elemento queda justo encima de la barra.
pub(crate) fn espacio_barra_play(factor_seek: f32) -> f32 {
    let seek = (ALTO_SEEK + ESPACIO_SOBRE_SEEK) * factor_seek.clamp(0.0, 1.0);
    ESPACIO_S + ALTO_FILA_TRANSPORTE + RELLENO_BARRA * 2.0 + seek
}

/// Edición manual del porcentaje de volumen (doble clic).
pub(crate) struct EdicionVolumen {
    pub input: Entity<InputState>,
    pub en_pantalla: bool,
    pub generacion: u64,
    pub _sub: gpui::Subscription,
}

/// Valida el texto del porcentaje al salir de la edición: solo dígitos, con
/// el resultado acotado a `0..=100`; vacío o con otro carácter no se aplica.
pub(crate) fn porcentaje_desde_texto(texto: &str) -> Option<i32> {
    let limpio = texto.trim();
    if limpio.is_empty() || !limpio.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    limpio.parse::<i32>().ok().map(|valor| valor.clamp(0, 100))
}

/// Hueco estable para los dos tiempos; crece solo si el formato pasa a horas.
pub(crate) fn ancho_tiempo(transcurrido: &str, total: &str) -> f32 {
    (transcurrido.chars().count().max(total.chars().count()) as f32 * ANCHO_CARACTER_TIEMPO)
        .max(ANCHO_TIEMPO_MINIMO)
}

/// Exige doble clic para abrir la edición del porcentaje.
fn doble_clic(evento: &ClickEvent) -> bool {
    match evento {
        ClickEvent::Mouse(mouse) => mouse.down.click_count >= 2,
        _ => false,
    }
}

/// Envuelve un elemento con burbuja de tooltip propia.
pub(crate) fn con_tooltip(
    id: SharedString,
    etiqueta: impl Into<SharedString>,
    elemento: impl IntoElement,
) -> impl IntoElement {
    let etiqueta: SharedString = etiqueta.into();
    div()
        .id(id)
        .tooltip_anclado(etiqueta.clone())
        .aria_label(etiqueta)
        .child(elemento)
}

/// Campo de texto compacto para editar el porcentaje de volumen.
pub(crate) fn campo_porcentaje(
    id: &'static str,
    input: &Entity<InputState>,
    ancho: Option<f32>,
    texto_c: Hsla,
    fondo: Hsla,
    acento: Hsla,
    cx: &mut gpui::App,
) -> AnyElement {
    crate::comps::campo::fijar_seleccion_input(input, acento, cx);
    let mut campo = InputBase::new(id)
        .flex()
        .items_center()
        .h(px(ALTO_CAMPO_COMPACTO))
        .px(px(ESPACIO_S))
        .rounded(px(2.0))
        .border_1()
        .border_color(acento)
        .bg(fondo)
        .text_size(px(TEXTO_M))
        .text_color(texto_c)
        .font_family(crate::comps::tokens::familia_ui());
    campo = campo.flex_shrink_0();
    campo = match ancho {
        Some(ancho) => campo.w(px(ancho)),
        None => campo.w_full(),
    };
    campo.child(Input::new(input)).into_any_element()
}

/// Texto del porcentaje o su campo editable superpuesto.
#[allow(clippy::too_many_arguments)]
pub(crate) fn porcentaje_editable(
    id: &'static str,
    porcentaje: i32,
    en_pantalla: bool,
    editando: Option<&EdicionVolumen>,
    foco: &FocusHandle,
    texto_c: Hsla,
    acento: Hsla,
    sobre_acento: Hsla,
    debil: gpui::WeakEntity<Raiz>,
    window: &Window,
    cx: &mut gpui::App,
) -> AnyElement {
    if let Some(edicion) = editando {
        return div()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .child(campo_porcentaje(
                "porcentaje_edicion",
                &edicion.input,
                en_pantalla.then_some(ANCHO_CAMPO_PORCENTAJE),
                texto_c,
                color(panel_alt()),
                acento,
                cx,
            ))
            .into_any_element();
    }

    let enfocado = crate::comps::foco::anillo_visible(Some(foco), window);
    let debil_doble = debil;
    let foco_campo = foco.clone();
    let mut el = div()
        .id(id)
        .relative()
        .track_focus(&foco_campo)
        .cursor_text()
        .text_size(px(TEXTO_M))
        .text_color(texto_c)
        .on_click(move |evento: &ClickEvent, window, cx| {
            if doble_clic(evento) {
                debil_doble
                    .update(cx, |this, cx| {
                        this.abrir_edicion_volumen(en_pantalla, window, cx);
                    })
                    .ok();
            }
        })
        .child(format!("{porcentaje}%"));
    if enfocado {
        el = el.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
    }
    let _ = sobre_acento;
    el.into_any_element()
}

impl Raiz {
    /// Paleta de los controles de reproducción según los ajustes de color.
    pub(crate) fn paleta_reproduccion(&mut self, cx: &mut Context<Self>) -> PaletaAlbum {
        if !self.ajustes.usa_colores_reproduccion() {
            return self.paleta_interfaz(cx);
        }
        let caratula = match self.cola.actual() {
            Some(pista) => pista.caratula.clone(),
            None => return self.paleta_interfaz(cx),
        };
        if caratula.is_some() {
            self.paleta_pantalla(caratula.as_ref(), cx)
        } else {
            PaletaAlbum::del_tema()
        }
    }

    /// Paleta completa de la carátula de una pista (inmersiva/barra/mini).
    pub(crate) fn paleta_pantalla(
        &mut self,
        caratula: Option<&PathBuf>,
        cx: &mut Context<Self>,
    ) -> PaletaAlbum {
        if let Some(ruta) = caratula {
            if let Some(paleta) = self.paleta_caratula(ruta, cx) {
                self.ultima_paleta_pantalla = Some(paleta);
                return paleta;
            }
            if self.paletas_pendientes.contains(ruta) {
                if let Some(anterior) = self.ultima_paleta_pantalla {
                    return anterior;
                }
            }
        }
        PaletaAlbum::del_tema()
    }

    pub(crate) fn cambiar_tiempo(&mut self, delta_segundos: f32, cx: &mut Context<Self>) {
        let Some(total) = self.cola.actual().map(|pista| pista.duracion) else {
            return;
        };
        let actual = self.posicion.as_secs_f32();
        let destino = (actual + delta_segundos).clamp(0.0, total.as_secs_f32());
        let destino = Duration::from_secs_f32(destino.max(0.0));
        self.ultimo_seek = Some(std::time::Instant::now());
        match &self.motor {
            Some(motor) => {
                let _ = motor.buscar(destino);
                self.posicion = destino;
            }
            None => {
                self.posicion = destino;
                self.pendiente_reanudar = Some(destino);
            }
        }
        self.instante_posicion = std::time::Instant::now();
        self.controles_media.actualizar_posicion(self.posicion);
        self.guardar_sesion_actual();
        cx.notify();
    }

    pub(crate) fn ajustar_volumen(
        &mut self,
        delta: f32,
        guardar: bool,
        cx: &mut Context<Self>,
    ) {
        self.fijar_volumen(self.volumen + delta, cx);
        if guardar {
            self.guardar_volumen(cx);
        }
    }

    pub(crate) fn alternar_silencio(&mut self, cx: &mut Context<Self>) {
        if self.volumen > 0.0 {
            self.volumen_previo = self.volumen;
            self.fijar_volumen(0.0, cx);
        } else {
            self.fijar_volumen(self.volumen_previo.max(0.05), cx);
        }
        self.guardar_volumen(cx);
        cx.notify();
    }

    pub(crate) fn alternar_repetir(&mut self, cx: &mut Context<Self>) {
        if self.cola_temporal {
            return;
        }
        self.repetir_actual = !self.repetir_actual;
        self.guardar_sesion_actual();
        cx.notify();
    }

    /// Abre la edición del porcentaje (barra o inmersiva) con un campo real.
    pub(crate) fn abrir_edicion_volumen(
        &mut self,
        en_pantalla: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.volumen_editando.is_some() {
            return;
        }
        self.volumen_popup_generacion = self.volumen_popup_generacion.wrapping_add(1);
        let generacion = self.volumen_popup_generacion;
        let porcentaje = (self.volumen * 100.0).round() as i32;
        let texto = porcentaje.to_string();
        let input = nuevo_estado(window, cx, texto.clone(), "");
        let alineacion = if en_pantalla {
            gpui::TextAlign::Right
        } else {
            gpui::TextAlign::Center
        };
        input.update(cx, |estado, cx| {
            estado.set_text_align(alineacion, cx);
        });
        let sub = cx.subscribe(&input, move |this, _input, evento: &InputEvent, cx| match evento {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                if this
                    .volumen_editando
                    .as_ref()
                    .is_some_and(|ed| ed.generacion == generacion)
                {
                    this.confirmar_edicion_volumen(cx);
                }
            }
            _ => {}
        });
        enfocar_al_final(&input, &texto, window, cx);
        self.volumen_editando = Some(EdicionVolumen {
            input,
            en_pantalla,
            generacion,
            _sub: sub,
        });
        cx.notify();
    }

    pub(crate) fn confirmar_edicion_volumen(&mut self, cx: &mut Context<Self>) {
        let Some(edicion) = self.volumen_editando.take() else {
            return;
        };
        let texto = edicion.input.read(cx).value().to_string();
        if let Some(valor) = porcentaje_desde_texto(&texto) {
            self.fijar_volumen(valor as f32 / 100.0, cx);
            self.guardar_volumen(cx);
        }
        cx.notify();
    }

    pub(crate) fn cancelar_edicion_volumen(&mut self, cx: &mut Context<Self>) {
        self.volumen_editando = None;
        cx.notify();
    }

    /// Teclas que consumen la edición del porcentaje. El resto viaja al campo
    /// real (`InputState`) para caret, selección, flechas y borrado.
    pub(crate) fn manejar_tecla_volumen(
        &mut self,
        clave: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.volumen_editando.is_none() {
            return false;
        }
        match clave {
            "enter" => {
                self.confirmar_edicion_volumen(cx);
                window.focus(&self.foco_raiz, cx);
                true
            }
            "escape" => {
                self.cancelar_edicion_volumen(cx);
                window.focus(&self.foco_raiz, cx);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn programar_cierre_volumen(&mut self, cx: &mut Context<Self>) {
        self.volumen_popup_generacion = self.volumen_popup_generacion.wrapping_add(1);
        let generacion = self.volumen_popup_generacion;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(MS_VOLUMEN_POPUP))
                .await;
            this.update(cx, |this, cx| {
                if this.volumen_popup_generacion == generacion
                    && !this.hover_bocina
                    && !this.hover_panel_volumen
                    && !this.arrastrando_volumen
                    && this.volumen_editando.is_none()
                    && !this.volumen_popup_teclado
                {
                    this.cerrar_popup_volumen_animado(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn abrir_popup_volumen(&mut self, cx: &mut Context<Self>) {
        self.hover_bocina = true;
        if !self.volumen_popup_abierto || self.volumen_popup_cerrando {
            if !self.volumen_popup_abierto {
                self.volumen_popup_abierto = true;
            }
            self.volumen_popup_cerrando = false;
            self.volumen_popup_animacion = self.volumen_popup_animacion.wrapping_add(1);
            cx.notify();
        }
        self.hover_panel_volumen = false;
        self.volumen_popup_generacion = self.volumen_popup_generacion.wrapping_add(1);
    }

    /// Inicia el cierre animado del popup de volumen; se desmonta al terminar.
    pub(crate) fn cerrar_popup_volumen_animado(&mut self, cx: &mut Context<Self>) {
        if !self.volumen_popup_abierto || self.volumen_popup_cerrando {
            return;
        }
        self.volumen_popup_cerrando = true;
        self.volumen_popup_animacion = self.volumen_popup_animacion.wrapping_add(1);
        self.volumen_popup_generacion = self.volumen_popup_generacion.wrapping_add(1);
        let generacion = self.volumen_popup_animacion;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(
                    MS_CIERRE_MENU + MS_MARGEN_CIERRE_MENU,
                ))
                .await;
            this.update(cx, |this, cx| {
                if this.volumen_popup_animacion == generacion && this.volumen_popup_cerrando {
                    this.volumen_popup_abierto = false;
                    this.volumen_popup_cerrando = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Recoge el popup de volumen sin animación (cambio a inmersiva).
    pub(crate) fn cerrar_popup_volumen_sin_animacion(&mut self) {
        if self.volumen_popup_abierto || self.volumen_popup_cerrando {
            self.volumen_popup_abierto = false;
            self.volumen_popup_cerrando = false;
            self.volumen_popup_teclado = false;
            self.arrastrando_volumen = false;
            self.hover_panel_volumen = false;
            self.hover_bocina = false;
            self.volumen_popup_animacion = self.volumen_popup_animacion.wrapping_add(1);
            self.volumen_popup_generacion = self.volumen_popup_generacion.wrapping_add(1);
        }
    }

    pub(crate) fn cerrar_popup_volumen_si_lejos(&mut self, cx: &mut Context<Self>) {
        self.hover_bocina = false;
        if self.volumen_popup_abierto
            && self.volumen_editando.is_none()
            && !self.volumen_popup_teclado
        {
            self.programar_cierre_volumen(cx);
        }
    }

    pub(crate) fn quitar_cola(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // La barra flotante lleva `occlude()`, así que el `on_mouse_down` de la
        // raíz no oculta el tooltip del botón antes de retirar la fila de seek.
        crate::comps::controles::ocultar_tooltips(window, cx);
        if self.cola_temporal {
            self.terminar_cola_temporal(cx);
            self.cerrar_pantalla(cx);
            cx.notify();
        } else {
            self.detener_todo(cx);
        }
    }

    /// Detiene la reproducción y deja la app como al arrancar.
    pub(crate) fn detener_todo(&mut self, cx: &mut Context<Self>) {
        self.salir_cola_temporal();
        if let Some(motor) = &self.motor {
            motor.detener();
        }
        self.cola = crate::play::cola::Cola::default();
        self.origen_cola = crate::sesion::OrigenCola::Ninguno;
        self.reproduciendo = false;
        self.posicion = Duration::ZERO;
        self.instante_posicion = std::time::Instant::now();
        self.pendiente_reanudar = None;
        self.info_pista_modal = None;
        self.cerrar_cola_sin_animacion();
        self.modal_elegir_letra = None;
        self.letras_estado = Default::default();
        self.restauracion_pendiente = None;
        self.cola_temporal = false;
        self.sesion_temporal = None;
        self.guardar_sesion_actual();
        self.sincronizar_sistemas();
        self.cerrar_pantalla(cx);
        cx.notify();
    }

    pub(crate) fn render_barra_reproductor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let debil = cx.entity().downgrade();
        let paleta = self.paleta_reproduccion(cx);
        let actual = self.cola.actual().cloned();
        let hay_pista = actual.is_some();
        let sin_contenido = self.canciones.is_empty() && self.cola.pistas().is_empty();
        let total = actual.as_ref().map(|p| p.duracion).unwrap_or_default();
        let tiempo_actual = crate::utils::formatear::duracion(self.posicion);
        let tiempo_total = crate::utils::formatear::duracion(total);
        let ancho_hueco_tiempo = ancho_tiempo(&tiempo_actual, &tiempo_total);
        let puede_siguiente = self.puede_siguiente();
        let puede_anterior = self.puede_anterior();
        let porcentaje_volumen = (self.volumen * 100.0).round() as i32;
        let silenciado = self.volumen <= 0.0;
        let fraccion_progreso = self.fraccion_progreso();
        let reproduciendo = self.reproduciendo;
        let repetir_actual = self.repetir_actual;
        let en_coleccion = actual
            .as_ref()
            .is_some_and(|pista| self.pista_por_ruta_ref(&pista.ruta).is_some());
        let cola_en_barra = self.origen_panel_cola == OrigenColaPanel::Barra
            && self.cola_modal.is_some();
        let progreso_cola = if cola_en_barra {
            self.progreso_cola.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let panel_alt_c = color(paleta.panel_alt);
        let hover_info_c = color(paleta.hover());
        let borde_c = color(borde());
        let texto_c = color(texto_color());
        let tenue_c = color(texto_tenue());
        if actual.is_none() && self.hover_info_barra {
            self.hover_info_barra = false;
        }
        if actual.is_none() && self.hover_monitor_barra {
            self.hover_monitor_barra = false;
        }
        let hover_info = self.hover_info_barra;

        let icono_play = if reproduciendo {
            RUTA_ICONO_PAUSA
        } else if !hay_pista && !self.canciones.is_empty() {
            RUTA_ICONO_MEZCLAR
        } else {
            RUTA_ICONO_PLAY
        };
        let etiqueta_play = if reproduciendo {
            cadena(Clave::ComunPausa)
        } else {
            cadena(Clave::ComunReproducir)
        };

        // --- Zona izquierda: portada + título/artista ---
        let ancho_textos = ancho_textos_barra(self.ancho_info_barra.get());
        let foco_pista = self.foco_pista_barra.clone();
        let enfocado_pista = anillo_visible(Some(&foco_pista), window);
        let zona_izquierda = {
            let celda_ancho = Rc::clone(&self.ancho_info_barra);
            let medidor = canvas(
                move |bounds, window, _| {
                    let ancho = a_diseno(f32::from(bounds.size.width));
                    if (ancho - celda_ancho.get()).abs() > 0.5 {
                        celda_ancho.set(ancho);
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            let pista = actual.clone();
            let contenido = match &pista {
                Some(pista) => {
                    let resaltado = hover_info || enfocado_pista;
                    let color_titulo = if resaltado { acento } else { texto_c };
                    let color_artista = if resaltado { acento } else { tenue_c };
                    let titulo = Marquesina::nueva(pista.titulo.clone(), color_titulo)
                        .tamano(TEXTO_M)
                        .hasta(ancho_textos)
                        .activar(resaltado);
                    let artista = Marquesina::nueva(
                        artista_visible(&pista.artista).to_string(),
                        color_artista,
                    )
                    .tamano(TEXTO_S)
                    .hasta(ancho_textos)
                    .activar(resaltado);
                    let debil_clic = debil.clone();
                    let debil_hover = debil.clone();
                    div()
                        .id("barra-info")
                        .relative()
                        .flex()
                        .min_w(px(0.0))
                        .max_w_full()
                        .overflow_hidden()
                        .items_center()
                        .gap(px(SEPARACION_PORTADA_TEXTO))
                        .px(px(AIRE_PANEL_INFO))
                        .py(px(AIRE_PANEL_INFO))
                        .rounded(px(6.0))
                        .track_focus(&foco_pista)
                        .when(resaltado, |el| el.bg(hover_info_c))
                        .on_hover(move |hovered, _window, cx| {
                            debil_hover
                                .update(cx, |this, cx| {
                                    if this.hover_info_barra != *hovered {
                                        this.hover_info_barra = *hovered;
                                        cx.notify();
                                    }
                                })
                                .ok();
                        })
                        .on_click(move |_, window, cx| {
                            debil_clic
                                .update(cx, |this, cx| this.abrir_pantalla(window, cx))
                                .ok();
                        })
                        .child(portada(pista.caratula.as_ref(), LADO_PORTADA_BARRA, panel_alt_c))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .child(titulo)
                                .child(artista),
                        )
                        .when(enfocado_pista, |el| {
                            el.child(anillo_foco_pixelado(RECORTE_BOTON))
                        })
                        .into_any_element()
                }
                None => div()
                    .flex()
                    .items_center()
                    .px(px(AIRE_PANEL_INFO))
                    .py(px(AIRE_PANEL_INFO))
                    .text_size(px(TEXTO_M))
                    .text_color(tenue_c)
                    .child(cadena(Clave::ComunSinReproduccion))
                    .into_any_element(),
            };
            div()
                .relative()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .flex()
                .items_center()
                .child(contenido)
                .child(medidor)
        };

        // --- Transporte ---
        let debil_play = debil.clone();
        let debil_siguiente = debil.clone();
        let debil_anterior = debil.clone();
        let boton_anterior = BotonPixelado::nuevo(
            "anterior",
            RUTA_ICONO_ANTERIOR,
            false,
            move |_, _, cx| {
                debil_anterior
                    .update(cx, |this, cx| this.anterior(cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .etiqueta(cadena(Clave::SistemaAnterior))
        .foco(self.foco_anterior_barra.clone())
        .grande()
        .ampliar(crate::tema::AUMENTO_BOTON_PLAY)
        .atenuar_deshabilitado()
        .deshabilitado(!puede_anterior);
        let boton_play = BotonPixelado::nuevo(
            "play",
            icono_play,
            true,
            move |_, _, cx| {
                debil_play
                    .update(cx, |this, cx| this.alternar_reproduccion(cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .etiqueta(etiqueta_play)
        .foco(self.foco_play_barra.clone())
        .grande()
        .ampliar(crate::tema::AUMENTO_BOTON_PLAY)
        .redondo(!reproduciendo);
        let boton_siguiente = BotonPixelado::nuevo(
            "siguiente",
            RUTA_ICONO_SIGUIENTE,
            false,
            move |_, _, cx| {
                debil_siguiente
                    .update(cx, |this, cx| this.siguiente(cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .etiqueta(cadena(Clave::SistemaSiguiente))
        .foco(self.foco_siguiente_barra.clone())
        .grande()
        .ampliar(crate::tema::AUMENTO_BOTON_PLAY)
        .atenuar_deshabilitado()
        .deshabilitado(!puede_siguiente);
        let bounds_transporte = Rc::clone(&self.bounds_transporte_barra);
        let transporte = div()
            .relative()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .flex_shrink_0()
            .child(
                canvas(
                    move |bounds, _, _| bounds_transporte.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .when(!sin_contenido, |el| {
                el.child(boton_anterior)
                    .child(boton_play)
                    .child(boton_siguiente)
            });

        // --- Grupo derecho ---
        // Con la vista inmersiva abierta la barra queda tapada: se reserva la
        // caja para no mover los botones, pero no se calcula ni pinta la onda.
        let pulso = if self.estado_pantalla != EstadoPantalla::Cerrada {
            Some(
                div()
                    .flex_shrink_0()
                    .w(px(ANCHO_ONDA_BARRA + MARGEN_ICONO * 2.0))
                    .h(px(LADO_BOTON_ICONO))
                    .into_any_element(),
            )
        } else if hay_pista && self.ajustes.movimiento_sonidos {
            let foco_monitor = self.foco_monitor_barra.clone();
            Some(self.render_monitor_onda(
                "monitor-barra",
                ANCHO_ONDA_BARRA + MARGEN_ICONO * 2.0,
                ANCHO_ONDA_BARRA,
                LADO_BOTON_ICONO,
                TAMANO_PUNTO,
                &foco_monitor,
                &paleta,
                window,
                cx,
            ))
        } else {
            None
        };

        let debil_cola = debil.clone();
        let boton_cola = BotonPixelado::nuevo(
            "cola-barra",
            RUTA_ICONO_COLA,
            false,
            move |_, window, cx| {
                debil_cola
                    .update(cx, |this, cx| {
                        this.alternar_cola_modal(OrigenColaPanel::Barra, window, cx)
                    })
                    .ok();
            },
        )
        .paleta(paleta)
        .etiqueta(cadena(Clave::TituloColaSingular))
        .foco(self.foco_cola_barra.clone());
        let boton_cola = con_tooltip(
            SharedString::from("tip-cola-barra"),
            cadena(Clave::TituloColaSingular),
            boton_cola,
        )
        .into_any_element();

        let boton_menu = if hay_pista && en_coleccion {
            let pista = actual.clone().unwrap_or_else(|| unreachable!());
            let debil_menu = debil.clone();
            let ruta_menu = pista.ruta.clone();
            let titulo_menu = pista.titulo.clone();
            let bounds_menu = Rc::clone(&self.bounds_menu_pista_barra);
            let bounds_menu_pintura = Rc::clone(&self.bounds_menu_pista_barra);
            let ancla = div()
                .relative()
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(gpui::canvas(
                            move |bounds, _, _| bounds_menu_pintura.set(bounds),
                            |_, _, _, _| {},
                        )),
                )
                .child(
                    BotonPixelado::nuevo(
                        "menu-pista",
                        RUTA_ICONO_MENU,
                        false,
                        move |evento, _window, cx| {
                            let _ = evento;
                            let rect = bounds_menu.get();
                            // El menú del reproductor se ancla arriba y a la
                            // derecha de los tres puntos; el render resta su
                            // alto real para dejarlo justo encima del botón.
                            let posicion = gpui::Point::new(
                                gpui::px(f32::from(rect.origin.x + rect.size.width)),
                                gpui::px(f32::from(rect.origin.y)),
                            );
                            debil_menu
                                .update(cx, |this, cx| {
                                    this.abrir_menu_cancion(
                                        ruta_menu.clone(),
                                        titulo_menu.clone(),
                                        OrigenCancion::Reproductor,
                                        None,
                                        None,
                                        None,
                                        posicion,
                                        cx,
                                    );
                                    if let Some(menu) = this.menu_cancion.as_mut() {
                                        menu.anclar_arriba = true;
                                        menu.anclar_derecha = true;
                                    }
                                })
                                .ok();
                        },
                    )
                    .paleta(paleta)
                    .etiqueta(cadena(Clave::ComunOpciones))
                    .foco(self.foco_menu_pista_barra.clone()),
                );
            Some(
                con_tooltip(
                    SharedString::from("tip-menu-pista"),
                    cadena(Clave::ComunOpciones),
                    ancla,
                )
                .into_any_element(),
            )
        } else {
            None
        };

        // Volumen: bocina + popup vertical.
        let debil_bocina = debil.clone();
        let debil_bocina_hover = debil.clone();
        let debil_hover_fuera = debil.clone();
        let debil_rueda = debil.clone();
        let debil_soltar = debil.clone();
        let bounds_volumen = Rc::clone(&self.bounds_volumen);
        let porcentaje_widget = porcentaje_editable(
            "porcentaje-barra",
            porcentaje_volumen,
            false,
            self.volumen_editando
                .as_ref()
                .filter(|ed| !ed.en_pantalla),
            &self.foco_porcentaje_volumen,
            texto_c,
            acento,
            sobre_acento,
            debil.clone(),
            window,
            cx,
        );
        let bocina = BotonPixelado::nuevo(
            "bocina-barra",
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
        .foco(self.foco_bocina_barra.clone())
        .icono_acento();
        let carril_volumen = CarrilDeslizador::nuevo(
            "volumen-barra",
            self.volumen,
            bounds_volumen,
            {
                let debil = debil.clone();
                move |fraccion, _window, cx| {
                    debil
                        .update(cx, |this, cx| this.fijar_volumen(fraccion, cx))
                        .ok();
                }
            },
        )
        .vertical(crate::comps::deslizador::LARGO_CARRIL_VERTICAL)
        .foco(self.foco_volumen_carril_barra.clone())
        .relleno(acento)
        .carril_paleta(color(paleta.panel_alt))
        .resalte_foco(color(paleta.hover()))
        .etiqueta(cadena(Clave::CarrilVolumen));
        let debil_iniciar = debil.clone();
        let carril_volumen = carril_volumen
            .al_iniciar(move |_window, cx| {
                debil_iniciar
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
                debil_soltar
                    .update(cx, |this, cx| {
                        this.arrastrando_volumen = false;
                        this.guardar_volumen(cx);
                        if this.volumen_popup_abierto {
                            let popup = this.bounds_popup_volumen.get();
                            let bocina = this.bounds_bocina_barra.get();
                            let dentro_popup = popup.size.width > px(0.0)
                                && popup.size.height > px(0.0)
                                && popup.contains(&posicion);
                            let dentro_bocina = bocina.size.width > px(0.0)
                                && bocina.size.height > px(0.0)
                                && bocina.contains(&posicion);
                            if dentro_popup || dentro_bocina {
                                this.hover_panel_volumen = dentro_popup;
                                this.hover_bocina = dentro_bocina;
                                this.volumen_popup_generacion =
                                    this.volumen_popup_generacion.wrapping_add(1);
                            } else if this.volumen_editando.is_none()
                                && !this.volumen_popup_teclado
                            {
                                this.hover_panel_volumen = false;
                                this.hover_bocina = false;
                                this.programar_cierre_volumen(cx);
                            }
                        }
                        cx.notify();
                    })
                    .ok();
            })
            .al_rueda(move |evento, _window, cx| {
                debil_rueda
                    .update(cx, |this, cx| this.rueda_volumen(evento, cx))
                    .ok();
                cx.stop_propagation();
            });
        let bounds_popup_pintura = Rc::clone(&self.bounds_popup_volumen);
        let popup_volumen = if self.volumen_popup_abierto {
            let contenido_popup = div()
                .id("popup-volumen")
                .relative()
                .w(px(ANCHO_POPUP_VOLUMEN - 2.0))
                .py(px(ESPACIO_S))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(ESPACIO_S))
                .child(
                    canvas(
                        move |bounds, _, _| bounds_popup_pintura.set(bounds),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .child(porcentaje_widget)
                .child(carril_volumen)
                .on_hover(move |hovered, _window, cx| {
                    debil_hover_fuera
                        .update(cx, |this, cx| {
                            this.hover_panel_volumen = *hovered;
                            if *hovered {
                                this.volumen_popup_generacion =
                                    this.volumen_popup_generacion.wrapping_add(1);
                                if this.volumen_popup_cerrando {
                                    this.volumen_popup_cerrando = false;
                                    this.volumen_popup_animacion =
                                        this.volumen_popup_animacion.wrapping_add(1);
                                    cx.notify();
                                }
                            } else if this.volumen_popup_abierto
                                && !this.arrastrando_volumen
                                && this.volumen_editando.is_none()
                            {
                                this.programar_cierre_volumen(cx);
                            }
                        })
                        .ok();
                });
            let panel_volumen = div()
                .occlude()
                .absolute()
                .rounded(px(6.0))
                .bg(color(panel()))
                .border_1()
                .border_color(borde_c)
                .child(contenido_popup);
            panel_desplegable_vertical(
                panel_volumen,
                "popup_volumen",
                "popup_volumen",
                self.volumen_popup_animacion,
                self.volumen_popup_cerrando,
                CajaDespliegueVertical {
                    izquierda: crate::comps::tokens::LADO_BOTON_ICONO
                        + DESBORDE_POPUP_VOLUMEN
                        - ANCHO_POPUP_VOLUMEN,
                    arriba: -ALTO_ESTIMADO_VOLUMEN,
                    ancho: ANCHO_POPUP_VOLUMEN,
                    alto_estimado: ALTO_ESTIMADO_VOLUMEN,
                    borde: 1.0,
                    desde_abajo: true,
                },
                window,
                cx,
            )
        } else {
            div().into_any_element()
        };
        let bounds_bocina_pintura = Rc::clone(&self.bounds_bocina_barra);
        let bloque_volumen = div()
            .relative()
            .flex()
            .items_center()
            .child(
                div()
                    .id("bocina-zona")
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
                    .child(bocina),
            )
            // En capa diferida para que el borde/desenfoque de la barra no lo tape.
            .child(gpui::deferred(popup_volumen));

        // Botón mini.
        let debil_mini = debil.clone();
        let boton_mini = BotonPixelado::nuevo(
            "mini-barra",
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
        .foco(self.foco_mini_barra.clone());
        let boton_mini = con_tooltip(
            SharedString::from("tip-mini-barra"),
            cadena(Clave::MiniAbrir),
            boton_mini,
        );

        // Sin pistas en la colección ni cola el grupo derecho queda vacío.
        let zona_derecha = if sin_contenido {
            div().flex_1().min_w(px(0.0))
        } else {
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .justify_end()
                .gap(px(ESPACIO_S))
                .when_some(pulso, |el, pulso| el.child(pulso))
                .child(boton_cola)
                .when_some(boton_menu, |el, menu| el.child(menu))
                .child(bloque_volumen)
                .child(boton_mini)
        };

        // --- Fila de seek: siempre visible con pista, encima del transporte ---
        // La altura se anima de 0 a su alto real: al aparecer la primera pista o
        // cerrar la cola el contenido superior se desplaza suave y la fila se
        // revela desde detrás del transporte.
        let foco_seek = self.foco_seek_barra.clone();
        let foco_repetir = self.foco_repetir_barra.clone();
        let foco_cerrar = self.foco_cerrar_cola.clone();
        let foco_info = self.foco_boton_info_barra.clone();
        let foco_inmersiva = self.foco_abrir_inmersiva.clone();

        let objetivo_seek = if hay_pista { 1.0 } else { 0.0 };
        if (self.seek_hacia - objetivo_seek).abs() > f32::EPSILON {
            self.seek_desde = self.factor_seek.get();
            self.seek_hacia = objetivo_seek;
            self.generacion_seek = self.generacion_seek.wrapping_add(1);
        }
        let seek_desde = self.seek_desde;
        let seek_hacia = self.seek_hacia;
        let generacion_seek = self.generacion_seek;
        let factor_seek = Rc::clone(&self.factor_seek);

        let fila_seek_contenido: AnyElement = if hay_pista {
            let debil_cerrar = debil.clone();
            let debil_info = debil.clone();
            let debil_repetir = debil.clone();
            let debil_abrir = debil.clone();
            let debil_progreso = debil.clone();
            let debil_rueda_progreso = debil.clone();
            let bounds_progreso = Rc::clone(&self.bounds_progreso);
            let deslizador_progreso = CarrilDeslizador::nuevo(
                "progreso",
                fraccion_progreso,
                bounds_progreso,
                move |fraccion, _window, cx| {
                    debil_progreso
                        .update(cx, |this, cx| this.buscar_fraccion(fraccion, cx))
                        .ok();
                },
            )
            .foco(foco_seek.clone())
            .relleno(acento)
            .carril_paleta(color(paleta.panel_alt))
            .resalte_foco(color(paleta.hover()))
            .etiqueta(cadena(Clave::CarrilProgreso))
            .al_rueda(move |evento, _window, cx| {
                debil_rueda_progreso
                    .update(cx, |this, cx| this.rueda_progreso(evento, cx))
                    .ok();
                cx.stop_propagation();
            });
            let boton_cerrar = BotonPixelado::nuevo(
                "cerrar-cola",
                RUTA_ICONO_QUITAR,
                false,
                move |_, window, cx| {
                    debil_cerrar
                        .update(cx, |this, cx| this.quitar_cola(window, cx))
                        .ok();
                },
            )
            .pequeno()
            .paleta(paleta)
            .etiqueta(cadena(Clave::ComunQuitarCola))
            .foco(foco_cerrar);
            let boton_cerrar = con_tooltip(
                SharedString::from("tip-cerrar-cola-barra"),
                cadena(Clave::ComunQuitarCola),
                boton_cerrar,
            )
            .into_any_element();
            let boton_info = BotonPixelado::nuevo(
                "info-barra",
                RUTA_ICONO_INFO,
                false,
                move |_, _, cx| {
                    debil_info
                        .update(cx, |this, cx| this.abrir_info_pista(cx))
                        .ok();
                },
            )
            .pequeno()
            .paleta(paleta)
            .etiqueta(cadena(Clave::InfoTitulo))
            .foco(foco_info);
            let boton_info = con_tooltip(
                SharedString::from("tip-info-barra"),
                cadena(Clave::InfoTitulo),
                boton_info,
            )
            .into_any_element();
            let boton_repetir = BotonPixelado::nuevo(
                "repetir-barra",
                RUTA_ICONO_REPETIR,
                repetir_actual,
                move |_, _, cx| {
                    debil_repetir
                        .update(cx, |this, cx| this.alternar_repetir(cx))
                        .ok();
                },
            )
            .pequeno()
            .paleta(paleta)
            .etiqueta(cadena(Clave::ComunRepetir))
            .foco(foco_repetir);
            let boton_repetir = con_tooltip(
                SharedString::from("tip-repetir-barra"),
                cadena(Clave::ComunRepetir),
                boton_repetir,
            )
            .into_any_element();
            let boton_inmersiva = BotonPixelado::nuevo(
                "abrir-inmersiva",
                RUTA_ICONO_FLECHA_ABAJO,
                false,
                move |_, window, cx| {
                    debil_abrir
                        .update(cx, |this, cx| this.abrir_pantalla(window, cx))
                        .ok();
                },
            )
            .pequeno()
            .giro(0.5)
            .paleta(paleta)
            .etiqueta(cadena(Clave::VistaMaximizar))
            .foco(foco_inmersiva);
            let boton_inmersiva = con_tooltip(
                SharedString::from("tip-maximizar-barra"),
                cadena(Clave::VistaMaximizar),
                boton_inmersiva,
            )
            .into_any_element();
            let fila = div()
                .flex()
                .items_center()
                .gap(px(ESPACIO_S))
                .w_full()
                .h(px(ALTO_SEEK))
                .child(boton_cerrar)
                .child(boton_info)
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
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(deslizador_progreso),
                )
                .child(
                    div()
                        .w(px(ancho_hueco_tiempo))
                        .flex_shrink_0()
                        .flex()
                        .justify_start()
                        .text_size(px(TEXTO_M))
                        .text_color(tenue_c)
                        .child(tiempo_total),
                )
                .child(boton_repetir)
                .child(boton_inmersiva);
            fila.into_any_element()
        } else {
            div().into_any_element()
        };
        let fila_seek = div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(ALTO_SEEK))
                    .child(fila_seek_contenido),
            )
            .with_animation(
                SharedString::from(format!("barra_seek_{generacion_seek}")),
                gpui::Animation::new(Duration::from_millis(MS_SEEK))
                    .with_easing(gpui::ease_out_quint()),
                move |el, progreso| {
                    let factor = seek_desde + (seek_hacia - seek_desde) * progreso;
                    factor_seek.set(factor);
                    el.h(px((ALTO_SEEK + ESPACIO_SOBRE_SEEK) * factor))
                        .opacity(factor)
                },
            )
            .into_any_element();

        let fondo_barra_normal = crate::comps::tokens::panel_traslucido(ALFA_BARRA_FLOTANTE);
        let fondo_barra = if cola_en_barra {
            mezclar_hsla(fondo_barra_normal, color(panel()), progreso_cola)
        } else {
            fondo_barra_normal
        };
        let debil_salida = debil.clone();
        let foco_reproductor = self.foco_area_reproductor.clone();
        let opacidad_barra = match self.estado_pantalla {
            EstadoPantalla::Abriendo | EstadoPantalla::Cerrando => {
                opacidad_pildora_morph(self.progreso_pantalla)
            }
            _ => 1.0,
        };
        let alto_pie = ALTO_FILA_TRANSPORTE + RELLENO_BARRA * 2.0;
        let fila_transporte = div()
            .flex()
            .items_center()
            .gap(px(ESPACIO_M))
            .w_full()
            .h(px(alto_pie))
            .py(px(RELLENO_BARRA))
            .px(px(RELLENO_BARRA))
            .flex_shrink_0()
            .child(zona_izquierda)
            .child(transporte)
            .child(zona_derecha);
        let (alto_barra, panel_cola) = if cola_en_barra {
            let alto_base = espacio_barra_play(self.factor_seek.get()) - ESPACIO_S;
            let alto_objetivo = self.alto_objetivo_cola_barra(window, alto_base, alto_pie);
            let alto = alto_base + (alto_objetivo - alto_base) * progreso_cola;
            let panel = if progreso_cola > 0.25 {
                self.render_panel_cola(paleta, window, cx)
            } else {
                None
            };
            (Some(alto), panel)
        } else {
            (None, None)
        };
        let bounds_barra = Rc::clone(&self.bounds_barra_reproductor);
        // La sombra se pinta aparte y recortada fuera de la caja de la barra:
        // el `shadow` propio se dibuja antes del `backdrop_blur` y tapaba el
        // contenido que este tenía que desenfocar.
        let sombra_barra = {
            let bounds = Rc::clone(&self.bounds_barra_reproductor);
            let sombras_base = sombra_barra_reproductor(crate::tema::oscuro_activo());
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let bar = bounds.get();
                    if f32::from(bar.size.width) <= 0.5
                        || f32::from(bar.size.height) <= 0.5
                        || opacidad_barra <= 0.001
                    {
                        return;
                    }
                    let mut sombras: Vec<BoxShadow> = sombras_base.clone();
                    for sombra in &mut sombras {
                        sombra.color.a *= opacidad_barra;
                    }
                    crate::comps::pintura::pintar_sombra_caja_redondeada(
                        window,
                        bar,
                        f32::from(px(RADIO_TARJETA)),
                        &sombras,
                    );
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };
        let mut barra = div()
            .id("barra-reproductor")
            .relative()
            .track_focus(&foco_reproductor)
            .occlude()
            .w(px(ANCHO_MAX_BARRA_FLOTANTE))
            .max_w_full()
            .flex()
            .flex_col()
            .rounded(px(RADIO_TARJETA))
            .border_1()
            .border_color(borde_c)
            .bg(fondo_barra)
            .when(!(cola_en_barra && progreso_cola >= 0.999), |el| {
                el.backdrop_blur(px(crate::tema::DESENFOQUE_BARRA_FLOTANTE))
            })
            .opacity(opacidad_barra)
            .on_hover(move |hovered, _window, cx| {
                if !*hovered {
                    debil_salida
                        .update(cx, |this, cx| {
                            this.cerrar_popup_volumen_si_lejos(cx);
                            if this.volumen_popup_abierto
                                && !this.hover_panel_volumen
                                && this.volumen_editando.is_none()
                            {
                                this.programar_cierre_volumen(cx);
                            }
                        })
                        .ok();
                }
            });
        if let Some(alto) = alto_barra {
            barra = barra
                .h(px(alto))
                .justify_end()
                .overflow_hidden();
            if progreso_cola < 0.35 {
                let alto_seek = (ALTO_SEEK + ESPACIO_SOBRE_SEEK)
                    * self.factor_seek.get().clamp(0.0, 1.0);
                barra = barra.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(alto_pie))
                        .h(px(alto_seek))
                        .px(px(RELLENO_BARRA))
                        .opacity((1.0 - progreso_cola / 0.35).clamp(0.0, 1.0))
                        .child(fila_seek),
                );
            }
            barra = barra.child(fila_transporte);
            if let Some(panel) = panel_cola {
                barra = barra.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .bottom(px(alto_pie))
                        .opacity(((progreso_cola - 0.25) / 0.55).clamp(0.0, 1.0))
                        .child(panel),
                );
            }
        } else {
            barra = barra
                .child(div().w_full().px(px(RELLENO_BARRA)).child(fila_seek))
                .child(fila_transporte);
        }
        div()
            .absolute()
            .bottom(px(ESPACIO_S))
            .left_0()
            .right_0()
            .px(px(ESPACIO_S))
            .flex()
            .justify_center()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    bounds_barra.set(*bounds);
                }
            })
            .child(barra)
            .child(sombra_barra)
            .into_any_element()
    }

    /// Cicla la animación del monitor (hilo → amplitud → barras) y persiste.
    /// En ahorro de batería o con movimiento reducido queda bloqueada en los
    /// tres puntos sin cambiar la preferencia del usuario.
    pub(crate) fn ciclar_monitor_onda(&mut self, cx: &mut Context<Self>) {
        if self.ahorro_bateria || cx.reduce_motion() {
            self.mostrar_aviso(cadena(Clave::AvisoRendimientoMonitor), false, cx);
            return;
        }
        self.ajustes.monitor_barra = self.ajustes.monitor_barra.siguiente();
        self.persistir_ajustes(cx);
        cx.notify();
    }

    /// Monitor de la pista en curso: alterna al pulsar (o con `Enter` enfocado
    /// en modo teclado) entre las tres animaciones de `Ajustes::monitor_barra`.
    /// `ancho_caja`, `ancho_barras` y `lado_puntos` van en unidades de diseño;
    /// la casetera usa el ancho de la portada (reducido) y uno de referencia
    /// para las barras, siempre con el alto delgado de la barra.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_monitor_onda(
        &mut self,
        id: &'static str,
        ancho_caja: f32,
        ancho_barras: f32,
        alto_caja: f32,
        lado_puntos: f32,
        foco: &FocusHandle,
        paleta: &PaletaAlbum,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.cola.actual().is_none() || !self.ajustes.movimiento_sonidos {
            self.hover_monitor_barra = false;
            return div().into_any_element();
        }
        let debil_onda = cx.entity().downgrade();
        let debil_hover_monitor = cx.entity().downgrade();
        let foco_click = foco.clone();
        let enfocado = anillo_visible(Some(foco), window);
        let reproduciendo = self.reproduciendo;
        let hover_monitor = self.hover_monitor_barra;
        let acento = color(paleta.acento);
        let panel_alt_c = color(paleta.panel_alt);
        let ancho_onda = (ancho_caja - 2.0 * MARGEN_ICONO).max(0.0);
        let alto_onda =
            (alto_caja - (LADO_BOTON_ICONO - ALTO_ONDA_BARRA)).max(0.0);
        let modo = self
            .ajustes
            .monitor_barra
            .efectivo(self.ahorro_bateria, cx.reduce_motion());
        let contenido: AnyElement = match modo {
            MonitorBarra::Puntitos => indicador_reproduccion_con_alfa(
                reproduciendo,
                acento,
                lado_puntos,
                if hover_monitor {
                    ALFA_PAUSA_PUNTOS_HOVER
                } else {
                    ALFA_PAUSA_PUNTOS
                },
            ),
            modo => {
                let reduce = cx.reduce_motion();
                let objetivo = if reproduciendo && !reduce { 1.0 } else { 0.0 };
                if reduce {
                    self.onda_intensidad = 0.0;
                } else {
                    let ahora = std::time::Instant::now();
                    let dt = self.onda_instante.map_or(0.0, |antes| {
                        (ahora - antes).as_secs_f32().clamp(0.0, 0.05)
                    });
                    self.onda_instante = Some(ahora);
                    let tau = if objetivo > self.onda_intensidad {
                        MS_SUBIDA_ONDA as f32 / 1000.0
                    } else {
                        MS_CAIDA_ONDA as f32 / 1000.0
                    };
                    let paso = 1.0 - (-dt / tau).exp();
                    self.onda_intensidad += (objetivo - self.onda_intensidad) * paso;
                    if (objetivo - self.onda_intensidad).abs() < 0.01 {
                        self.onda_intensidad = objetivo;
                    }
                }
                if reproduciendo && !reduce {
                    if let Some(motor) = &self.motor {
                        self.onda_picos = motor.onda();
                    }
                }
                let animando = (objetivo - self.onda_intensidad).abs() > 0.001;
                match modo {
                    MonitorBarra::OndaAmplitud => indicador_onda_amplitud(
                        self.onda_picos,
                        acento,
                        self.onda_intensidad,
                        animando,
                        hover_monitor,
                        ancho_onda,
                        alto_onda,
                    ),
                    MonitorBarra::BarrasOnda => {
                        let ahora = std::time::Instant::now();
                        let dt = self.barras_instante.map_or(1.0 / 30.0, |antes| {
                            (ahora - antes).as_secs_f32().clamp(0.0, 0.05)
                        });
                        self.barras_instante = Some(ahora);
                        let tau = MS_SUAVIZADO_BARRAS_ONDA as f32 / 1000.0;
                        let paso = 1.0 - (-dt / tau).exp();
                        let mut asentadas = true;
                        for (mostrada, objetivo) in
                            self.barras_sonido.iter_mut().zip(self.onda_picos.bandas)
                        {
                            *mostrada += (objetivo - *mostrada) * paso;
                            if (objetivo - *mostrada).abs() > 0.002 {
                                asentadas = false;
                            }
                        }
                        let mut onda = self.onda_picos;
                        onda.bandas = self.barras_sonido;
                        indicador_barras_onda(
                            onda,
                            acento,
                            self.onda_intensidad,
                            animando || !asentadas,
                            hover_monitor,
                            ancho_onda,
                            alto_onda,
                            ancho_barras,
                        )
                    }
                    _ => indicador_onda(
                        self.onda_picos,
                        acento,
                        self.onda_intensidad,
                        animando,
                        hover_monitor,
                        ancho_onda,
                        alto_onda,
                    ),
                }
            }
        };
        div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .w(px(ancho_caja))
            .h(px(alto_caja))
            .track_focus(foco)
            .on_hover(move |hovered, _window, cx| {
                debil_hover_monitor
                    .update(cx, |this, cx| {
                        if this.hover_monitor_barra != *hovered {
                            this.hover_monitor_barra = *hovered;
                            cx.notify();
                        }
                    })
                    .ok();
            })
            .on_click(move |_, window, cx| {
                foco_click.focus(window, cx);
                debil_onda
                    .update(cx, |this, cx| this.ciclar_monitor_onda(cx))
                    .ok();
            })
            .child(
                silueta_pixelada(panel_alt_c, RECORTE_BOTON)
                    .opacity(if hover_monitor { 1.0 } else { 0.0 }),
            )
            .child(contenido)
            .when(enfocado, |el| el.child(anillo_foco_pixelado(RECORTE_BOTON)))
            .into_any_element()
    }
}

impl Raiz {
    /// Rueda o trackpad sobre el carril de progreso: arriba adelanta y abajo
    /// retrocede; el gesto fraccionario avanza proporcionalmente.
    pub(crate) fn rueda_progreso(
        &mut self,
        evento: &ScrollEvent,
        cx: &mut Context<Self>,
    ) {
        let lineas = lineas_rueda(evento);
        if lineas == 0.0 {
            return;
        }
        let delta = delta_progreso_rueda(lineas, rueda_discreta(&evento.delta));
        self.cambiar_tiempo(delta, cx);
    }

    /// Rueda o trackpad sobre el carril de volumen: arriba sube y abajo baja.
    pub(crate) fn rueda_volumen(
        &mut self,
        evento: &ScrollEvent,
        cx: &mut Context<Self>,
    ) {
        let lineas = lineas_rueda(evento);
        if lineas == 0.0 {
            return;
        }
        let delta = delta_volumen_rueda(
            &mut self.acumulador_rueda_volumen,
            lineas,
            rueda_discreta(&evento.delta),
        );
        if delta == 0.0 {
            return;
        }
        let nuevo = volumen_al_paso(self.volumen + delta);
        self.fijar_volumen(nuevo, cx);
        self.guardar_volumen(cx);
    }
}

/// Cambio de volumen por rueda o trackpad: cada muesca de rueda mueve 5 % y
/// el trackpad sigue siendo proporcional en pasos de 1 %.
fn delta_volumen_rueda(acumulador: &mut f32, lineas: f32, discreta: bool) -> f32 {
    if discreta {
        *acumulador = 0.0;
        lineas.signum() * 0.05
    } else {
        pasos_rueda_acumulados(acumulador, lineas) * 0.01
    }
}

#[cfg(test)]
mod pruebas {
    use super::{ancho_textos_barra, ancho_tiempo, delta_volumen_rueda, porcentaje_desde_texto};
    use crate::comps::pintura::bandas_esquina;

    #[test]
    fn el_plan_de_desenfoque_acota_la_region_de_la_barra() {
        use gpui::{
            BackdropBlur, Bounds, ContentMask, Corners, DevicePixels, ScaledPixels, point, size,
        };
        let blur = BackdropBlur {
            order: 0,
            sigma: ScaledPixels(24.0),
            bounds: Bounds {
                origin: point(ScaledPixels(100.0), ScaledPixels(500.0)),
                size: size(ScaledPixels(696.0), ScaledPixels(102.0)),
            },
            content_mask: ContentMask {
                bounds: Bounds {
                    origin: point(ScaledPixels(0.0), ScaledPixels(0.0)),
                    size: size(ScaledPixels(1200.0), ScaledPixels(800.0)),
                },
            },
            corner_radii: Corners::default(),
            opacity: 1.0,
            pad: 0,
        };
        let plan = blur
            .plan(size(DevicePixels(1200), DevicePixels(800)))
            .expect("la barra visible debe tener plan");
        assert_eq!(plan.factor, 8);
        assert_eq!((plan.sigma * 10.0).round(), 30.0);
        assert_eq!(
            (
                plan.region.origin.x.0,
                plan.region.origin.y.0,
                plan.region.size.width.0,
                plan.region.size.height.0
            ),
            (28, 428, 840, 246)
        );
        assert_eq!((plan.shrunk_size.width, plan.shrunk_size.height), (105, 31));
    }

    #[test]
    fn el_desenfoque_en_capa_separa_los_lotes_y_segmentos() {
        use gpui::{
            BackdropBlur, Bounds, ContentMask, Corners, Quad, ScaledPixels, Scene, point, size,
        };
        let square = |x: f32| Bounds {
            origin: point(ScaledPixels(x), ScaledPixels(0.0)),
            size: size(ScaledPixels(10.0), ScaledPixels(10.0)),
        };
        let quad = |x: f32| Quad {
            bounds: square(x),
            content_mask: ContentMask { bounds: square(x) },
            ..Default::default()
        };
        let blur = BackdropBlur {
            order: 0,
            sigma: ScaledPixels(1.0),
            bounds: square(0.0),
            content_mask: ContentMask { bounds: square(0.0) },
            corner_radii: Corners::default(),
            opacity: 1.0,
            pad: 0,
        };
        let mut scene = Scene::default();
        scene.push_layer();
        scene.insert_primitive(quad(0.0));
        scene.insert_primitive(blur);
        scene.insert_primitive(quad(5.0));
        scene.pop_layer();
        scene.finish();
        let labels: Vec<String> = scene.batches().map(|b| b.label()).collect();
        assert_eq!(
            labels,
            ["quads (1)", "backdrop blurs (1)", "quads (1)"]
        );
        let segments: Vec<_> = scene
            .segments()
            .map(|segment| (segment.quads, segment.backdrop_blurs))
            .collect();
        assert_eq!(segments, [(0..1, 0..1), (1..2, 0..0)]);
    }

    #[test]
    fn las_bandas_de_esquina_cubren_el_arco_sin_pasarse() {
        let radio = 12.0;
        let bandas = bandas_esquina(radio, 1.0);
        assert!(!bandas.is_empty());
        let mut alto_total = 0.0;
        let mut anterior = f32::INFINITY;
        for (desde, alto, ancho) in bandas {
            assert!(alto > 0.0);
            assert!(ancho > 0.0 && ancho <= radio);
            assert!(ancho <= anterior);
            anterior = ancho;
            alto_total += alto;
            assert!(desde + alto <= radio + 1e-3);
        }
        assert!(alto_total > radio - 2.5);
        assert!(bandas_esquina(0.0, 1.0).is_empty());
        assert!(bandas_esquina(radio, 0.0).is_empty());
    }

    #[test]
    fn la_reserva_inferior_termina_en_el_borde_superior_de_la_barra() {
        let cuerpo = super::ALTO_FILA_TRANSPORTE + super::RELLENO_BARRA * 2.0;
        let seek = crate::tema::ALTO_SEEK + super::ESPACIO_SOBRE_SEEK;
        let margen = crate::tema::ESPACIO_S;
        assert!((super::espacio_barra_play(0.0) - (cuerpo + margen)).abs() < 1e-3);
        assert!((super::espacio_barra_play(1.0) - (cuerpo + seek + margen)).abs() < 1e-3);
        assert!(
            (super::espacio_barra_play(0.5) - (cuerpo + seek * 0.5 + margen)).abs() < 1e-3
        );
        assert!((super::espacio_barra_play(2.0) - super::espacio_barra_play(1.0)).abs() < 1e-3);
    }

    #[test]
    fn el_transporte_fijo_cabe_el_play_ampliado() {
        let play = crate::tema::LADO_BOTON_ICONO_GRANDE + crate::tema::AUMENTO_BOTON_PLAY;
        assert!(super::ALTO_FILA_TRANSPORTE >= play);
    }

    #[test]
    fn la_rueda_discreta_de_volumen_mueve_cinco_por_ciento() {
        let mut acumulador = 0.0;
        assert!((delta_volumen_rueda(&mut acumulador, 1.0, true) - 0.05).abs() < 1e-6);
        assert!((delta_volumen_rueda(&mut acumulador, -1.0, true) + 0.05).abs() < 1e-6);
        // El trackpad mantiene pasos finos de 1 %.
        assert!((delta_volumen_rueda(&mut acumulador, 1.0, false) - 0.01).abs() < 1e-6);
        assert_eq!(delta_volumen_rueda(&mut acumulador, 0.4, false), 0.0);
        assert!((delta_volumen_rueda(&mut acumulador, 0.6, false) - 0.01).abs() < 1e-6);
    }

    #[test]
    fn el_hueco_de_los_tiempos_es_estable_y_crece_con_horas() {
        assert!((ancho_tiempo("2:32", "6:07") - 32.8).abs() < 0.01);
        assert!((ancho_tiempo("0:01", "0:02") - 32.8).abs() < 0.01);
        assert!((ancho_tiempo("9:59", "1:02:03") - 57.4).abs() < 0.01);
        assert!(
            (ancho_tiempo("", "") - crate::tema::ANCHO_TIEMPO_MINIMO).abs() < 0.01,
            "sin caracteres queda el mínimo derivado de TEXTO_M"
        );
    }

    #[test]
    fn los_textos_de_la_barra_solo_avanzan_si_chocan_con_el_transporte() {
        assert_eq!(ancho_textos_barra(400.0), 332.0);
        assert_eq!(ancho_textos_barra(50.0), 0.0);
    }

    #[test]
    fn el_porcentaje_editable_valida_al_salir() {
        assert_eq!(porcentaje_desde_texto("42"), Some(42));
        assert_eq!(porcentaje_desde_texto(" 7 "), Some(7));
        assert_eq!(porcentaje_desde_texto("150"), Some(100));
        assert_eq!(porcentaje_desde_texto(""), None);
        assert_eq!(porcentaje_desde_texto("abc"), None);
        assert_eq!(porcentaje_desde_texto("-5"), None);
    }
}
