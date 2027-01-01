//! Modales simples (atajos, información de pista) y bienvenida.

use crate::tema::{
    ALTO_TITULO_PARALLAX, ICONO_M, ICONO_S, LADO_BOTON_QUITAR, TEXTO_L, TEXTO_M, TEXTO_S,
    TEXTO_TITULO, alto_titulo_h4,
};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::time::{Duration, Instant};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FocusHandle, Hsla, IntoElement, MouseButton, ParentElement, Pixels,
    Point, SharedString, Styled, Window, div, svg,
};
use crate::comps::tokens::{
    LADO_BOTON_ICONO, a_diseno, px, sombra_barra_reproductor,
};

use crate::ajustes::{self, IdiomaPreferido, MAX_CARPETAS, TemaAplicacion};
use crate::comps::controles::{BotonPixelado, BotonRetro, ColoresBoton, Interruptor, TamanoBoton};
use crate::comps::overlays::{
    alto_modal, boton_cerrar_modal, cabecera_modal, espera_animacion_modal, modal_animado,
    mover_seleccion, panel_modal_con_acento, titulo_modal, TituloParallax,
};
use crate::ui::ajustes_modal::{
    ETIQUETAS_IDIOMA, ancho_trigger_desplegable, idioma_desde_indice, indice_idioma,
    render_tarjeta_idioma, render_tarjeta_tema, tarjeta_ajuste, DesplegableAjustes,
};
use crate::comps::scroll::{
    BarraScroll, RuedaSuave, muestreo_scroll, sombras_scroll_dinamicas_inset,
};
use crate::comps::tokens::{ALTO_BOTON_TEXTO_COMPACTO, familia_titulo, familia_ui};
use crate::ui::raiz::Raiz;
use crate::ui::tema::color;
use crate::coleccion::metadata::{leer_propiedades_audio, PropiedadesAudio};
use crate::paleta_album::PaletaAlbum;
use crate::idioma::{Clave, artista_visible, texto as cadena, texto_con};
use crate::recursos::{
    RUTA_ICONO_CARPETA, RUTA_ICONO_FLECHA_ABAJO, RUTA_ICONO_GUARDAR, RUTA_ICONO_MAS,
    RUTA_ICONO_QUITAR,
};
use crate::tema::{
    ANCHO_MAX_BARRA_FLOTANTE, RADIO_TARJETA, acento as acento_tema, borde, panel, panel_alt,
    texto as texto_color, texto_tenue,
};
use crate::ui::categorias::vistas::ALTO_FILA_LISTA;
use crate::ui::reproductor::pantalla_completa::progreso_pantalla;
use crate::utils::formatear::{duracion, frecuencia_khz, tamano_archivo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum EstadoCola {
    #[default]
    Cerrada,
    Abriendo,
    Abierta,
    Cerrando,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum OrigenColaPanel {
    #[default]
    Barra,
    Reproductor,
}

pub(super) struct ModalSimple {
    pub foco_panel: FocusHandle,
    pub foco_cerrar: FocusHandle,
    pub cerrando: bool,
    pub generacion: u64,
    pub scroll: gpui::ScrollHandle,
    pub titulo: TituloParallax,
    pub foco_inicial_pendiente: bool,
    pub foco_previo: Option<FocusHandle>,
    pub ruta_info: Option<std::path::PathBuf>,
    pub propiedades_info: PropiedadesAudio,
}

impl ModalSimple {
    fn nuevo(cx: &mut Context<Raiz>, generacion: u64) -> Self {
        Self {
            foco_panel: cx.focus_handle(),
            foco_cerrar: cx.focus_handle().tab_stop(true),
            cerrando: false,
            generacion,
            scroll: gpui::ScrollHandle::new(),
            titulo: TituloParallax::default(),
            foco_inicial_pendiente: true,
            foco_previo: None,
            ruta_info: None,
            propiedades_info: PropiedadesAudio::default(),
        }
    }
}

#[derive(Clone, Copy)]
enum Tecla {
    Fija(&'static str),
    Texto(Clave),
}

fn nombre_tecla(tecla: Tecla) -> SharedString {
    match tecla {
        Tecla::Fija(teclas) => teclas.into(),
        Tecla::Texto(clave) => cadena(clave).into(),
    }
}

const REPRODUCCION: [(Tecla, Clave); 7] = [
    (Tecla::Texto(Clave::AtajosTeclaEspacio), Clave::AtajosReproducirPausar),
    (Tecla::Fija("Shift + ←"), Clave::AtajosPistaAnterior),
    (Tecla::Fija("Shift + →"), Clave::AtajosPistaSiguiente),
    (Tecla::Fija("Ctrl + ←"), Clave::AtajosRetroceder),
    (Tecla::Fija("Ctrl + →"), Clave::AtajosAdelantar),
    (Tecla::Fija("Ctrl + ↑"), Clave::AtajosSubirVolumen),
    (Tecla::Fija("Ctrl + ↓"), Clave::AtajosBajarVolumen),
];

const INTERFAZ: [(Tecla, Clave); 9] = [
    (Tecla::Fija("f1"), Clave::AtajosAbrirAtajos),
    (Tecla::Fija("f2"), Clave::AtajosAbrirAjustes),
    (Tecla::Fija("Ctrl + Enter"), Clave::AtajosVistaInmersiva),
    (Tecla::Fija("Ctrl + F"), Clave::AtajosBuscador),
    (Tecla::Fija("Ctrl + O"), Clave::AtajosOrden),
    (Tecla::Fija("Ctrl + Tab"), Clave::AtajosCategoriaSiguiente),
    (Tecla::Fija("Ctrl + +"), Clave::AtajosZoomMas),
    (Tecla::Fija("Ctrl + -"), Clave::AtajosZoomMenos),
    (Tecla::Fija("Esc"), Clave::AtajosCerrarDialogo),
];

const MODO_TECLADO: [(Tecla, Clave); 6] = [
    (Tecla::Fija("Tab / Shift + Tab"), Clave::AtajosNavegar),
    (Tecla::Fija("↑ ↓ ← →"), Clave::AtajosRecorrer),
    (Tecla::Fija("Home / End"), Clave::AtajosExtremos),
    (Tecla::Fija("Enter"), Clave::AtajosActivar),
    (Tecla::Fija("Menú / Shift + Enter"), Clave::AtajosMenu),
    (Tecla::Texto(Clave::AtajosTeclaRetroceso), Clave::AtajosAtras),
];

fn alto_panel_cola(
    alto_ventana: f32,
    filas: usize,
    alto_base: f32,
    alto_pie: f32,
    con_cierre: bool,
) -> f32 {
    let maximo = (alto_ventana * 0.80).max(alto_base);
    let alto_lista = if filas == 0 {
        ALTO_FILA_LISTA * 2.0
    } else {
        filas as f32 * ALTO_FILA_LISTA
    };
    let alto_cabecera = if con_cierre {
        LADO_BOTON_ICONO.max(ALTO_BOTON_TEXTO_COMPACTO)
    } else {
        ALTO_BOTON_TEXTO_COMPACTO
    };
    let cabecera = ESPACIO_L + alto_cabecera;
    // `border_1` de la barra/hoja no escala con el zoom y come 2 px lógicos del
    // alto interior; contarlos evita que la lista desborde y pinte la barra.
    let borde = a_diseno(2.0);
    let contenido = cabecera + ESPACIO_M * 2.0 + alto_lista + alto_pie + borde;
    contenido.min(maximo).max(alto_base)
}

/// Progreso de la animación de la cola. Al cerrar parte del progreso actual
/// para no saltar al tamaño completo si se cierra antes de terminar de abrir.
fn progreso_animacion_cola(
    abriendo: bool,
    progreso_actual: f32,
    transcurrido: Duration,
) -> f32 {
    if abriendo {
        progreso_pantalla(true, transcurrido)
    } else {
        progreso_actual.clamp(0.0, 1.0) * progreso_pantalla(false, transcurrido)
    }
}

impl Raiz {
    // -----------------------------------------------------------------
    // Atajos
    // -----------------------------------------------------------------

    pub(super) fn abrir_atajos(&mut self, cx: &mut Context<Self>) {
        if self.atajos_modal.is_some() {
            return;
        }
        let modal = ModalSimple::nuevo(cx, self.generacion_menu_cancion.wrapping_add(1));
        self.atajos_modal = Some(modal);
        self.info_pista_modal = None;
        self.cerrar_cola_sin_animacion();
        self.cerrar_menu_cancion_sin_animacion(cx);
        self.cerrar_menu_album(cx);
        cx.notify();
    }

    pub(super) fn cerrar_atajos(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = &mut self.atajos_modal else {
            return;
        };
        if modal.cerrando {
            return;
        }
        modal.cerrando = true;
        modal.generacion = modal.generacion.wrapping_add(1);
        let generacion = modal.generacion;
        let espera = espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this
                    .atajos_modal
                    .as_ref()
                    .is_some_and(|m| m.cerrando && m.generacion == generacion)
                {
                    this.atajos_modal = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn render_atajos(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(modal) = self.atajos_modal.as_mut() {
            if modal.foco_inicial_pendiente {
                modal.foco_previo = window.focused(cx);
                modal.foco_inicial_pendiente = false;
                let foco = modal.foco_panel.clone();
                window.focus(&foco, cx);
            }
        }
        let (foco_panel, foco_cerrar, scroll_handle, cerrando, generacion, titulo, foco_previo) = {
            let modal = self.atajos_modal.as_ref()?;
            (
                modal.foco_panel.clone(),
                modal.foco_cerrar.clone(),
                modal.scroll.clone(),
                modal.cerrando,
                modal.generacion,
                modal.titulo.clone(),
                modal.foco_previo.clone(),
            )
        };
        let id = SharedString::from(format!("atajos_{generacion}"));
        let escala = crate::comps::overlays::escala_animacion_modal(
            id.clone(),
            cerrando,
            window,
            cx,
        );
        crate::tema::con_escala_uniforme(escala, || {
        let paleta = self.paleta_modal(cx);
        let acento = color(paleta.acento);
        let tenue_c = color(texto_tenue());
        let texto_c = color(texto_color());
        let borde_c = color(borde());
        let panel_alt_c = color(panel_alt());
        let debil = cx.entity().downgrade();
        let debil_cerrar = debil.clone();
        let foco_raiz = self.foco_raiz.clone();
        let cerrar = boton_cerrar_modal(
            "atajos_cerrar",
            cadena(Clave::ComunCerrar),
            &paleta,
            Some(foco_cerrar),
            move |_, window, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.cerrar_atajos(cx))
                    .ok();
                let destino = foco_previo.as_ref().unwrap_or(&foco_raiz);
                window.focus(destino, cx);
            },
        );
        let cuerpo = div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_L))
            .w_full()
            .pt(px(ALTO_TITULO_PARALLAX))
            .pb(px(ESPACIO_L))
            .child(seccion_atajos(cadena(Clave::AtajosReproduccion), &REPRODUCCION, acento, texto_c, tenue_c, borde_c, panel_alt_c))
            .child(seccion_atajos(cadena(Clave::AtajosInterfaz), &INTERFAZ, acento, texto_c, tenue_c, borde_c, panel_alt_c))
            .child(seccion_atajos(cadena(Clave::AtajosModoTeclado), &MODO_TECLADO, acento, texto_c, tenue_c, borde_c, panel_alt_c));
        let grande = titulo.grande(cadena(Clave::AtajosTitulo), acento);
        let rotulo = titulo.rotulo("atajos", cadena(Clave::AtajosTitulo), acento, TEXTO_L);
        let scroll = div()
            .id("atajos_scroll")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(&scroll_handle)
            .px(px(ESPACIO_L))
            .child(cuerpo);
        let debil_muestreo = debil.clone();
        let handle_muestreo = scroll_handle.clone();
        let muestreo = muestreo_scroll(handle_muestreo, move |offset, _window, app| {
            debil_muestreo
                .update(app, |this, cx| this.registrar_scroll_modal_atajos(offset.y, cx))
                .ok();
        });
        let panel = panel_modal_con_acento(acento)
            .w(px(600.0))
            .max_h(alto_modal(window, 680.0))
            .track_focus(&foco_panel)
            .child(cabecera_modal(rotulo, cerrar))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(grande)
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.0))
                            .w_full()
                            .child(scroll)
                            .child(sombras_scroll_dinamicas_inset(
                                scroll_handle.clone(),
                                color(panel()),
                                crate::tema::RECORTE_MODAL,
                            )),
                    )
                    .child(RuedaSuave::nueva("atajos_rueda", scroll_handle.clone()))
                    .child(BarraScroll::vertical_con_acento(
                        "atajos_barra",
                        scroll_handle,
                        acento,
                    ))
                    .child(muestreo),
            );
        let overlay = modal_animado(id, cerrando, panel, window, cx);
        Some(overlay.into_any_element())
        })
    }

    fn registrar_scroll_modal_atajos(&mut self, offset_y: gpui::Pixels, cx: &mut Context<Self>) {
        if let Some(modal) = self.atajos_modal.as_mut() {
            if modal.titulo.registrar(f32::from(offset_y)) {
                cx.notify();
            }
        }
    }

    // -----------------------------------------------------------------
    // Información de la pista
    // -----------------------------------------------------------------

    pub(super) fn abrir_info_pista(&mut self, cx: &mut Context<Self>) {
        if self.info_pista_modal.is_some() || self.cola.actual().is_none() {
            return;
        }
        let mut modal = ModalSimple::nuevo(cx, self.generacion_menu_cancion.wrapping_add(1));
        if let Some(pista) = self.cola.actual() {
            modal.propiedades_info = leer_propiedades_audio(&pista.ruta);
            modal.ruta_info = Some(pista.ruta.clone());
        }
        self.info_pista_modal = Some(modal);
        self.atajos_modal = None;
        self.cerrar_cola_sin_animacion();
        self.cerrar_menu_cancion_sin_animacion(cx);
        cx.notify();
    }

    pub(super) fn cerrar_info_pista(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = &mut self.info_pista_modal else {
            return;
        };
        if modal.cerrando {
            return;
        }
        modal.cerrando = true;
        modal.generacion = modal.generacion.wrapping_add(1);
        let generacion = modal.generacion;
        let espera = espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this
                    .info_pista_modal
                    .as_ref()
                    .is_some_and(|m| m.cerrando && m.generacion == generacion)
                {
                    this.info_pista_modal = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn render_info_pista(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(modal) = self.info_pista_modal.as_mut() {
            if modal.foco_inicial_pendiente {
                modal.foco_previo = window.focused(cx);
                modal.foco_inicial_pendiente = false;
                let foco = modal.foco_panel.clone();
                window.focus(&foco, cx);
            }
        }
        let (foco_panel, foco_cerrar, scroll_handle, cerrando, generacion, foco_previo) = {
            let modal = self.info_pista_modal.as_ref()?;
            (
                modal.foco_panel.clone(),
                modal.foco_cerrar.clone(),
                modal.scroll.clone(),
                modal.cerrando,
                modal.generacion,
                modal.foco_previo.clone(),
            )
        };
        let Some(pista) = self.cola.actual().cloned() else {
            self.info_pista_modal = None;
            return None;
        };
        let propiedades = {
            let modal = self.info_pista_modal.as_mut()?;
            if modal.ruta_info.as_deref() != Some(pista.ruta.as_path()) {
                modal.propiedades_info = leer_propiedades_audio(&pista.ruta);
                modal.ruta_info = Some(pista.ruta.clone());
            }
            modal.propiedades_info
        };
        let id = SharedString::from(format!("info_pista_{generacion}"));
        let escala = crate::comps::overlays::escala_animacion_modal(
            id.clone(),
            cerrando,
            window,
            cx,
        );
        crate::tema::con_escala_uniforme(escala, || {
        let paleta = if self.estado_pantalla
            == crate::ui::reproductor::pantalla_completa::EstadoPantalla::Cerrada
        {
            self.paleta_reproduccion(cx)
        } else {
            self.paleta_modal(cx)
        };
        let acento = color(paleta.acento);
        let texto_c = color(texto_color());
        let tenue_c = color(texto_tenue());
        let borde_c = color(borde());
        let archivo = pista
            .ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| pista.ruta.display().to_string());
        let carpeta = pista
            .ruta
            .parent()
            .map(|r| r.display().to_string())
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| "—".to_string());
        let tamano = propiedades
            .tamano_bytes
            .map(tamano_archivo)
            .unwrap_or_else(|| "—".to_string());
        let tasa = pista
            .tasa
            .filter(|k| *k > 0)
            .map(|kbps| format!("{kbps} kbps"))
            .unwrap_or_else(|| "—".to_string());
        let muestreo = pista
            .frecuencia
            .filter(|hz| *hz > 0)
            .map(frecuencia_khz)
            .unwrap_or_else(|| "—".to_string());
        let sin_perdida = matches!(pista.formato.as_str(), "FLAC" | "WAV");
        let calidad = cadena(if sin_perdida {
            Clave::InfoCalidadSinPerdida
        } else {
            Clave::InfoCalidadConPerdida
        })
        .to_string();
        let codec = codec_de(&pista.formato).to_string();
        let profundidad = propiedades
            .profundidad_bits
            .map(|bits| format!("{bits}-bit"))
            .unwrap_or_else(|| "—".to_string());
        let canales = propiedades
            .canales
            .map(|canales| canales.to_string())
            .unwrap_or_else(|| "—".to_string());
        let rango_frecuencias = pista
            .frecuencia
            .filter(|hz| *hz > 0)
            .map(|hz| {
                texto_con(
                    Clave::InfoHastaNyquist,
                    &[("{frecuencia}", &frecuencia_khz(hz / 2))],
                )
            })
            .unwrap_or_else(|| "—".to_string());
        let rango_dinamico = propiedades
            .profundidad_bits
            .map(|bits| {
                let db = (f32::from(bits) * 6.02).round() as u32;
                texto_con(Clave::InfoRangoDinamico, &[("{valor}", &db.to_string())])
            })
            .unwrap_or_else(|| "—".to_string());
        let salida = self.motor.as_ref().map(|motor| motor.salida());
        let dispositivo = salida
            .as_ref()
            .map(|salida| salida.dispositivo.trim().to_string())
            .filter(|nombre| !nombre.is_empty())
            .unwrap_or_else(|| "—".to_string());
        let frecuencia_salida = salida
            .as_ref()
            .map(|salida| frecuencia_khz(salida.frecuencia))
            .unwrap_or_else(|| "—".to_string());
        let canales_salida = salida
            .as_ref()
            .map(|salida| salida.canales.to_string())
            .unwrap_or_else(|| "—".to_string());
        let filas_origen = vec![
            (cadena(Clave::EtiquetaArchivo), archivo),
            (cadena(Clave::EtiquetaCarpeta), carpeta),
            (cadena(Clave::EtiquetaTamano), tamano),
        ];
        let filas_etiquetas = vec![
            (cadena(Clave::EtiquetaTitulo), pista.titulo.clone()),
            (
                cadena(Clave::EtiquetaArtista),
                artista_visible(&pista.artista).to_string(),
            ),
            (cadena(Clave::EtiquetaAlbum), pista.album.clone()),
            (
                cadena(Clave::EtiquetaArtistaAlbum),
                if pista.album_artista.is_empty() {
                    "—".to_string()
                } else {
                    artista_visible(&pista.album_artista).to_string()
                },
            ),
            (
                cadena(Clave::EtiquetaAnio),
                pista
                    .anio
                    .map(|a| a.to_string())
                    .unwrap_or_else(|| "—".to_string()),
            ),
            (
                cadena(Clave::EtiquetaGenero),
                if pista.generos.is_empty() {
                    "—".to_string()
                } else {
                    pista.generos.join(" · ")
                },
            ),
            (
                cadena(Clave::EtiquetaNumeroPista),
                if pista.numero > 0 {
                    pista.numero.to_string()
                } else {
                    "—".to_string()
                },
            ),
        ];
        let filas_audio = vec![
            (cadena(Clave::EtiquetaCalidad), calidad),
            (cadena(Clave::EtiquetaFormato), pista.formato.clone()),
            (cadena(Clave::EtiquetaCodec), codec),
            (cadena(Clave::EtiquetaFrecuencia), muestreo),
            (cadena(Clave::EtiquetaProfundidadBits), profundidad),
            (cadena(Clave::EtiquetaCanales), canales),
            (cadena(Clave::EtiquetaBitrate), tasa),
            (cadena(Clave::EtiquetaDuracion), duracion(pista.duracion)),
        ];
        let filas_senal = vec![
            (cadena(Clave::EtiquetaRangoFrecuencias), rango_frecuencias),
            (cadena(Clave::EtiquetaRangoDinamico), rango_dinamico),
        ];
        let filas_salida = vec![
            (cadena(Clave::EtiquetaDispositivo), dispositivo),
            (cadena(Clave::EtiquetaFrecuenciaSalida), frecuencia_salida),
            (cadena(Clave::EtiquetaCanalesSalida), canales_salida),
        ];
        let cuerpo = div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_M))
            .w_full()
            .pb(px(ESPACIO_L))
            .child(seccion_info(
                cadena(Clave::InfoOrigen),
                &filas_origen,
                acento,
                texto_c,
                tenue_c,
                borde_c,
            ))
            .child(seccion_info(
                cadena(Clave::InfoEtiquetas),
                &filas_etiquetas,
                acento,
                texto_c,
                tenue_c,
                borde_c,
            ))
            .child(seccion_info(
                cadena(Clave::InfoAudio),
                &filas_audio,
                acento,
                texto_c,
                tenue_c,
                borde_c,
            ))
            .child(seccion_info(
                cadena(Clave::InfoSenal),
                &filas_senal,
                acento,
                texto_c,
                tenue_c,
                borde_c,
            ))
            .child(seccion_info(
                cadena(Clave::InfoSalida),
                &filas_salida,
                acento,
                texto_c,
                tenue_c,
                borde_c,
            ));
        let debil = cx.entity().downgrade();
        let debil_cerrar = debil.clone();
        let foco_raiz = self.foco_raiz.clone();
        let cerrar = boton_cerrar_modal(
            "info_cerrar",
            cadena(Clave::ComunCerrar),
            &paleta,
            Some(foco_cerrar),
            move |_, window, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.cerrar_info_pista(cx))
                    .ok();
                let destino = foco_previo.as_ref().unwrap_or(&foco_raiz);
                window.focus(destino, cx);
            },
        );
        let scroll = div()
            .id("info_pista_scroll")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(&scroll_handle)
            .px(px(ESPACIO_L))
            .py(px(ESPACIO_M))
            .child(cuerpo);
        let panel = panel_modal_con_acento(acento)
            .w(px(600.0))
            .max_h(alto_modal(window, 680.0))
            .track_focus(&foco_panel)
            .child(cabecera_modal(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_S))
                    .min_w(px(0.0))
                    .child(titulo_modal(cadena(Clave::InfoTitulo), acento))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(TEXTO_S))
                            .text_color(tenue_c)
                            .child(pista.titulo.clone()),
                    ),
                cerrar,
            ))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.0))
                            .w_full()
                            .child(scroll)
                            .child(sombras_scroll_dinamicas_inset(
                                scroll_handle.clone(),
                                color(panel()),
                                crate::tema::RECORTE_MODAL,
                            )),
                    )
                    .child(RuedaSuave::nueva("info_pista_rueda", scroll_handle.clone()))
                    .child(BarraScroll::vertical_con_acento(
                        "info_pista_barra",
                        scroll_handle,
                        acento,
                    )),
            );
        let overlay = modal_animado(id, cerrando, panel, window, cx);
        Some(overlay.into_any_element())
        })
    }

    // -----------------------------------------------------------------
    // Cola
    // -----------------------------------------------------------------

    pub(super) fn cerrar_cola_sin_animacion(&mut self) {
        self.cola_modal = None;
        self.estado_cola = EstadoCola::Cerrada;
        self.progreso_cola = 0.0;
        self.progreso_cierre_cola = 0.0;
        self.inicio_cola = None;
        self.cola_frame_activo = false;
        self.cola_scroll_actual_pendiente = false;
        if self
            .cursor_lista
            .as_ref()
            .is_some_and(|cursor| cursor.zona == crate::ui::seleccion::ZonaLista::Cola)
        {
            self.cursor_lista = None;
        }
        self.generacion_cola = self.generacion_cola.wrapping_add(1);
    }

    pub(super) fn alternar_cola_modal(
        &mut self,
        origen: OrigenColaPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.cola_modal.is_some() {
            if !self.cola_modal.as_ref().is_some_and(|modal| modal.cerrando) {
                self.cerrar_cola_modal(window, cx);
            }
            return;
        }
        self.origen_panel_cola = origen;
        let mut modal = ModalSimple::nuevo(cx, self.generacion_menu_cancion.wrapping_add(1));
        modal.foco_previo = window.focused(cx);
        // Desde la barra con ratón la cola no es modal: no robar el foco.
        if origen == OrigenColaPanel::Barra && !crate::comps::foco::modo_teclado() {
            modal.foco_inicial_pendiente = false;
        }
        self.cola_modal = Some(modal);
        self.atajos_modal = None;
        self.info_pista_modal = None;
        self.cerrar_ordenar_sin_foco(cx);
        self.cerrar_menu_cancion_sin_animacion(cx);
        if self
            .cursor_lista
            .as_ref()
            .is_some_and(|cursor| cursor.zona == crate::ui::seleccion::ZonaLista::Cola)
        {
            self.cursor_lista = None;
        }
        self.generacion_cola = self.generacion_cola.wrapping_add(1);
        let reduce = cx.reduce_motion();
        self.estado_cola = if reduce {
            EstadoCola::Abierta
        } else {
            EstadoCola::Abriendo
        };
        self.progreso_cola = if reduce { 1.0 } else { 0.0 };
        self.inicio_cola = None;
        self.cola_frame_activo = false;
        self.progreso_cierre_cola = 0.0;
        self.cola_scroll_actual_pendiente = true;
        cx.notify();
    }

    pub(super) fn alto_objetivo_cola_barra(
        &self,
        window: &Window,
        alto_base: f32,
        alto_pie: f32,
    ) -> f32 {
        let alto_ventana = a_diseno(f32::from(window.viewport_size().height));
        alto_panel_cola(
            alto_ventana,
            self.cola.pistas().len(),
            alto_base,
            alto_pie,
            true,
        )
    }

    pub(super) fn procesar_clic_cola(
        &mut self,
        posicion: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.origen_panel_cola != OrigenColaPanel::Barra {
            return;
        }
        if self.cola_modal.as_ref().is_none_or(|modal| modal.cerrando) {
            return;
        }
        let barra = self.bounds_barra_reproductor.get();
        if barra.size.width > px(0.0)
            && barra.size.height > px(0.0)
            && barra.contains(&posicion)
        {
            return;
        }
        self.cerrar_cola_modal(window, cx);
    }

    fn foco_en_cola(&self, window: &Window) -> bool {
        self.cola_modal.as_ref().is_some_and(|modal| {
            modal.foco_panel.is_focused(window)
                || modal.foco_cerrar.is_focused(window)
                || self.foco_bucle_modal.is_focused(window)
        })
    }

    /// Deja la pista en curso como segunda fila visible si no lo estaba: tras
    /// terminar de desplegar la cola se coloca una fila por encima de ella.
    fn desplazar_cola_actual_si_necesario(&self) -> bool {
        let total = self.cola.pistas().len();
        if total == 0 {
            return true;
        }
        let Some(indice) = self.cola.indice_actual() else {
            return true;
        };
        if indice >= total {
            return true;
        }
        let base = self.handle_cola.0.borrow().base_handle.clone();
        let viewport = f32::from(base.bounds().size.height);
        if viewport <= 0.5 {
            return false;
        }
        let alto_fila = f32::from(px(crate::ui::categorias::vistas::ALTO_FILA_LISTA));
        if alto_fila <= 0.5 {
            return true;
        }
        let offset = -f32::from(base.offset().y);
        let arriba = indice as f32 * alto_fila;
        let visible = arriba >= offset - 0.5
            && arriba + alto_fila <= offset + viewport + 0.5;
        if visible {
            return true;
        }
        let destino = indice.saturating_sub(1);
        self.handle_cola
            .scroll_to_item_strict(destino, gpui::ScrollStrategy::Top);
        true
    }

    pub(super) fn cerrar_cola_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = self.cola_modal.as_ref() else {
            return;
        };
        if modal.cerrando {
            return;
        }
        let foco_en_cola = self.foco_en_cola(window);
        let foco_previo = modal.foco_previo.clone();
        if let Some(modal) = self.cola_modal.as_mut() {
            modal.cerrando = true;
            modal.generacion = modal.generacion.wrapping_add(1);
        }
        if cx.reduce_motion() {
            self.cerrar_cola_sin_animacion();
            if foco_en_cola {
                let destino = foco_previo.unwrap_or_else(|| self.foco_raiz.clone());
                window.focus(&destino, cx);
            }
            cx.notify();
            return;
        }
        self.estado_cola = EstadoCola::Cerrando;
        self.progreso_cierre_cola = self.progreso_cola.clamp(0.0, 1.0);
        self.inicio_cola = Some(Instant::now());
        self.cola_frame_activo = false;
        self.generacion_cola = self.generacion_cola.wrapping_add(1);
        cx.notify();
    }

    fn programar_frame_cola(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.cola_frame_activo {
            return;
        }
        self.cola_frame_activo = true;
        self.encolar_frame_cola(window, cx);
    }

    fn encolar_frame_cola(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let generacion = self.generacion_cola;
        let debil = cx.entity().downgrade();
        window.on_next_frame(move |window, cx| {
            debil
                .update(cx, |this, cx| this.paso_frame_cola(window, cx, generacion))
                .ok();
        });
    }

    fn paso_frame_cola(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        generacion: u64,
    ) {
        if self.generacion_cola != generacion || self.cola_modal.is_none() {
            return;
        }
        let Some(inicio) = self.inicio_cola else {
            if matches!(self.estado_cola, EstadoCola::Abriendo | EstadoCola::Cerrando) {
                self.inicio_cola = Some(Instant::now());
                self.encolar_frame_cola(window, cx);
                cx.notify();
            } else {
                self.cola_frame_activo = false;
            }
            return;
        };
        let reduce = cx.reduce_motion();
        match self.estado_cola {
            EstadoCola::Abriendo => {
                let progreso = if reduce {
                    1.0
                } else {
                    progreso_animacion_cola(true, 0.0, inicio.elapsed())
                };
                self.progreso_cola = progreso;
                cx.notify();
                if progreso >= 1.0 {
                    self.estado_cola = EstadoCola::Abierta;
                    self.inicio_cola = None;
                    self.cola_frame_activo = false;
                    cx.notify();
                } else {
                    self.encolar_frame_cola(window, cx);
                }
            }
            EstadoCola::Cerrando => {
                let progreso = if reduce {
                    0.0
                } else {
                    progreso_animacion_cola(
                        false,
                        self.progreso_cierre_cola,
                        inicio.elapsed(),
                    )
                };
                self.progreso_cola = progreso;
                cx.notify();
                if progreso <= 0.0 {
                    let foco_en_cola = self.foco_en_cola(window);
                    let foco_previo = self
                        .cola_modal
                        .as_ref()
                        .and_then(|modal| modal.foco_previo.clone());
                    self.cerrar_cola_sin_animacion();
                    if foco_en_cola {
                        let destino = foco_previo.unwrap_or_else(|| self.foco_raiz.clone());
                        window.focus(&destino, cx);
                    }
                    cx.notify();
                } else {
                    self.encolar_frame_cola(window, cx);
                }
            }
            EstadoCola::Cerrada | EstadoCola::Abierta => {
                self.inicio_cola = None;
                self.cola_frame_activo = false;
            }
        }
    }

    pub(super) fn render_panel_cola(
        &mut self,
        paleta: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (foco_panel, foco_cerrar) = {
            let modal = self.cola_modal.as_ref()?;
            (modal.foco_panel.clone(), modal.foco_cerrar.clone())
        };
        let acento = color(paleta.acento);
        let debil = cx.entity().downgrade();
        let debil_cerrar = debil.clone();
        let foco_bucle = self.foco_bucle_modal.clone();
        let foco_chip = self.foco_bucle_modal.clone();
        let debil_bucle = debil.clone();
        let debil_chip = debil.clone();
        let etiqueta_bucle = cadena(Clave::ComunBucle);
        let interruptor = Interruptor::nuevo("cola_modal_bucle", self.bucle)
            .etiqueta(etiqueta_bucle)
            .colores(paleta.acento, borde(), panel())
            .foco(foco_bucle)
            .on_change(move |_valor, _window, cx| {
                debil_bucle
                    .update(cx, |this, cx| this.alternar_bucle(cx))
                    .ok();
            });
        let color_bucle = color(paleta.acento);
        let desfase_bucle = crate::comps::controles::desfase_vertical_optico_texto(
            window,
            TEXTO_S,
            etiqueta_bucle.as_ref(),
            color_bucle,
        );
        let chip_bucle = div()
            .id("cola_modal_bucle_chip")
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .h(px(ALTO_BOTON_TEXTO_COMPACTO))
            .px(px(ESPACIO_S))
            .rounded(px(6.0))
            .bg(color(panel()))
            .hover(move |estilo| estilo.bg(color(paleta.hover())))
            .flex_shrink_0()
            .child(
                div()
                    .relative()
                    .top(px(desfase_bucle))
                    .flex()
                    .items_center()
                    .text_size(px(TEXTO_S))
                    .text_color(color_bucle)
                    .child(etiqueta_bucle),
            )
            .child(interruptor)
            .on_click(move |_, window, cx| {
                foco_chip.focus(window, cx);
                debil_chip
                    .update(cx, |this, cx| this.alternar_bucle(cx))
                    .ok();
            });
        let cerrar = BotonPixelado::nuevo(
            "cola_cerrar",
            RUTA_ICONO_FLECHA_ABAJO,
            false,
            move |_, window, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.cerrar_cola_modal(window, cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .etiqueta(cadena(Clave::ComunCerrar))
        .foco(foco_cerrar);
        let acciones = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(ESPACIO_S))
            .child(chip_bucle)
            .child(cerrar);
        let total = self.cola.pistas().len();
        let titulo = SharedString::from(format!(
            "{} {}",
            total,
            cadena(Clave::TituloColaPlural)
        ));
        let lista = self.render_lista_cola_modal(paleta, cx);
        let panel = div()
            .occlude()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .overflow_hidden()
            .track_focus(&foco_panel)
            .text_color(color(texto_color()))
            .font_family(familia_ui())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .flex_shrink_0()
                    .gap(px(ESPACIO_S))
                    .px(px(ESPACIO_L))
                    .pt(px(ESPACIO_L))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(titulo_modal(titulo, acento)),
                    )
                    .child(acciones),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .pb(px(ESPACIO_M))
                    .pt(px(ESPACIO_M))
                    .child(lista),
            );
        Some(panel.into_any_element())
    }

    pub(super) fn render_cola_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.cola_modal.as_ref()?;
        if self.cola_scroll_actual_pendiente && self.estado_cola == EstadoCola::Abierta {
            if self.desplazar_cola_actual_si_necesario() {
                self.cola_scroll_actual_pendiente = false;
            } else {
                let debil = cx.entity().downgrade();
                window.on_next_frame(move |_, cx| {
                    debil
                        .update(cx, |this, cx| {
                            if this.cola_scroll_actual_pendiente {
                                cx.notify();
                            }
                        })
                        .ok();
                });
            }
        }
        if matches!(
            self.estado_cola,
            EstadoCola::Abriendo | EstadoCola::Cerrando
        ) && !self.cola_frame_activo
        {
            self.programar_frame_cola(window, cx);
        }
        let listo_para_foco = self.estado_cola != EstadoCola::Cerrando
            && (self.origen_panel_cola != OrigenColaPanel::Barra
                || self.progreso_cola > 0.25);
        if listo_para_foco
            && let Some(modal) = self.cola_modal.as_mut()
            && modal.foco_inicial_pendiente
        {
            modal.foco_inicial_pendiente = false;
            let foco = modal.foco_panel.clone();
            window.focus(&foco, cx);
        }
        if self.origen_panel_cola == OrigenColaPanel::Barra {
            return None;
        }
        let generacion = self.generacion_cola;
        let paleta = if self.estado_pantalla
            == crate::ui::reproductor::pantalla_completa::EstadoPantalla::Cerrada
        {
            self.paleta_reproduccion(cx)
        } else {
            self.paleta_modal(cx)
        };
        let panel_cola = self.render_panel_cola(paleta, window, cx)?;
        let debil = cx.entity().downgrade();

        let tamano = window.viewport_size();
        let ancho_ventana = a_diseno(f32::from(tamano.width));
        let alto_ventana = a_diseno(f32::from(tamano.height));
        let ancho = ANCHO_MAX_BARRA_FLOTANTE
            .min((ancho_ventana - ESPACIO_S * 2.0).max(1.0));
        let izquierda = (ancho_ventana - ancho) * 0.5;
        let alto_objetivo = alto_panel_cola(
            alto_ventana,
            self.cola.pistas().len(),
            0.0,
            0.0,
            true,
        );
        let alto = alto_objetivo * self.progreso_cola.clamp(0.0, 1.0);
        let hoja = div()
            .occlude()
            .absolute()
            .left(px(izquierda))
            .bottom(px(ESPACIO_S))
            .w(px(ancho))
            .h(px(alto.max(0.0)))
            .rounded(px(RADIO_TARJETA))
            .border_1()
            .border_color(color(borde()))
            .bg(color(panel()))
            .shadow(sombra_barra_reproductor(crate::tema::oscuro_activo()))
            .overflow_hidden()
            .child(panel_cola);

        let debil_fondo_izq = debil.clone();
        let debil_fondo_der = debil.clone();
        let fondo = div()
            .id("cola_panel_fondo")
            .occlude()
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                debil_fondo_izq
                    .update(cx, |this, cx| this.cerrar_cola_modal(window, cx))
                    .ok();
            })
            .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                debil_fondo_der
                    .update(cx, |this, cx| this.cerrar_cola_modal(window, cx))
                    .ok();
            });
        let overlay = div()
            .id(SharedString::from(format!("cola_panel_{generacion}")))
            .occlude()
            .absolute()
            .inset_0()
            .child(fondo)
            .child(hoja);
        Some(overlay.into_any_element())
    }

    // -----------------------------------------------------------------
    // Bienvenida
    // -----------------------------------------------------------------

    pub(super) fn abrir_bienvenida(&mut self, cx: &mut Context<Self>) {
        if self.bienvenida_abierta || !self.ajustes.carpetas().is_empty() {
            return;
        }
        if self.ajustes_modal.is_some() {
            self.ajustes_modal = None;
        }
        self.atajos_modal = None;
        self.info_pista_modal = None;
        self.cerrar_cola_sin_animacion();
        self.dialogo_eliminar = None;
        self.detener_audio_conservando_cola(cx);
        self.salir_cola_temporal();
        self.cola = crate::play::cola::Cola::default();
        self.origen_cola = crate::sesion::OrigenCola::Ninguno;
        self.guardar_sesion_actual();
        self.paletas_album.clear();
        self.paletas_pendientes.clear();
        self.ultima_paleta_interfaz = None;
        crate::utils::persistencia::descartar_datos_coleccion_anterior();
        self.bienvenida_carpetas = self.ajustes.carpetas();
        self.bienvenida_carpetas_previas = self.bienvenida_carpetas.clone();
        self.bienvenida_tema = self.ajustes.tema;
        self.bienvenida_idioma = self.ajustes.idioma;
        self.bienvenida_desplegable_abierto = false;
        self.bienvenida_desplegable_resaltado = 0;
        self.bienvenida_desplegable_cerrando = false;
        self.bienvenida_desplegable_generacion =
            self.bienvenida_desplegable_generacion.wrapping_add(1);
        self.bienvenida_abierta = true;
        self.estado = crate::ui::raiz::EstadoCarga::Vacio;
        cx.notify();
    }

    pub(super) fn aplicar_bienvenida(&mut self, cx: &mut Context<Self>) {
        if self.bienvenida_carpetas.is_empty() {
            return;
        }
        let cambio = self.bienvenida_carpetas_previas != self.bienvenida_carpetas;
        let cambio_idioma = self.ajustes.idioma != self.bienvenida_idioma;
        self.ajustes
            .reemplazar_carpetas(self.bienvenida_carpetas.clone());
        self.ajustes.tema = self.bienvenida_tema;
        if cambio_idioma {
            self.ajustes.idioma = self.bienvenida_idioma;
            crate::idioma::fijar(self.bienvenida_idioma.resolver());
        }
        let aparece_oscuro = matches!(
            cx.window_appearance(),
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
        );
        crate::tema::aplicar_tema(self.ajustes.tema, aparece_oscuro);
        crate::ui::tema::instalar_tema_base(cx);
        self.volcar_ajustes_ahora();
        if cambio_idioma {
            self.barra_tareas
                .refrescar_textos(self.cola.actual().is_some(), self.reproduciendo);
            if self.ajustes.asociar_archivos
                && !crate::utils::asociaciones::empaquetado()
                && let Err(error) = crate::utils::asociaciones::registrar()
            {
                crate::utils::diagnostico::anotar(&format!("asociaciones: {error:#}"));
            }
        }
        self.bienvenida_carpetas.clear();
        self.bienvenida_carpetas_previas.clear();
        self.bienvenida_abierta = false;
        if cambio {
            self.reiniciar_coleccion_y_escanear(cx);
        } else {
            self.iniciar_carga(cx);
            self.reiniciar_observador(cx);
        }
        cx.notify();
    }

    /// Persiste solo las carpetas del borrador de bienvenida para no perderlas
    /// si se cierra la ventana antes de Aceptar. Tema e idioma siguen siendo
    /// solo vista previa hasta Aceptar.
    pub(super) fn persistir_borrador_bienvenida(&mut self, cx: &mut Context<Self>) {
        self.ajustes.reemplazar_carpetas(self.bienvenida_carpetas.clone());
        self.volcar_ajustes_ahora();
        cx.notify();
    }

    pub(super) fn elegir_carpeta_bienvenida(
        &mut self,
        indice: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if self.eligiendo_carpeta {
            return;
        }
        let actual = self.ajustes.carpeta_musica.clone();
        let dueno = self.dueno_dialogos(cx);
        self.eligiendo_carpeta = true;
        cx.spawn(async move |this, cx| {
            let elegida = cx
                .background_spawn(async move {
                    crate::utils::carpeta::elegir_carpeta(&actual, dueno)
                })
                .await;
            this.update(cx, |this, cx| {
                this.eligiendo_carpeta = false;
                if let Some(ruta) = elegida {
                    let misma = indice
                        .and_then(|indice| this.bienvenida_carpetas.get(indice))
                        .is_some_and(|actual| *actual == ruta);
                    let cambio = match indice {
                        Some(indice) => ajustes::reemplazar_carpeta_borrador(
                            &mut this.bienvenida_carpetas,
                            indice,
                            ruta,
                        ),
                        None => {
                            ajustes::agregar_carpeta_borrador(&mut this.bienvenida_carpetas, ruta)
                        }
                    };
                    if cambio {
                        this.persistir_borrador_bienvenida(cx);
                    } else if !misma {
                        this.mostrar_aviso(cadena(Clave::AvisoCarpetaNoValida), true, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn manejar_tecla_bienvenida(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.bienvenida_desplegable_abierto && !self.bienvenida_desplegable_cerrando {
            let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
            if clave == "escape" {
                self.cerrar_desplegable_idioma_contexto(true, cx);
                let foco = self.foco_bienvenida_idioma.clone();
                window.focus(&foco, cx);
                cx.notify();
                return;
            }
            if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
                self.cerrar_desplegable_idioma_contexto(true, cx);
                let foco_trigger = self.foco_bienvenida_idioma.clone();
                window.focus(&foco_trigger, cx);
                let focos = self.focos_bienvenida();
                if let Some(actual) = focos.iter().position(|foco| foco == &foco_trigger) {
                    let delta = if mods.shift { -1isize } else { 1 };
                    let nuevo =
                        (actual as isize + delta).rem_euclid(focos.len() as isize) as usize;
                    window.focus(&focos[nuevo], cx);
                }
                cx.notify();
                return;
            }
            if (clave == "up" || clave == "down") && sin_mods {
                let delta = if clave == "up" { -1 } else { 1 };
                let nuevo = mover_seleccion(
                    self.bienvenida_desplegable_resaltado,
                    ETIQUETAS_IDIOMA.len(),
                    delta,
                );
                self.bienvenida_desplegable_resaltado = nuevo;
                if let Some(foco) = self.focos_bienvenida_idioma_opcion.get(nuevo) {
                    window.focus(foco, cx);
                }
                cx.notify();
                return;
            }
            if (clave == "home" || clave == "end") && sin_mods {
                let nuevo = if clave == "home" {
                    0
                } else {
                    ETIQUETAS_IDIOMA.len().saturating_sub(1)
                };
                self.bienvenida_desplegable_resaltado = nuevo;
                if let Some(foco) = self.focos_bienvenida_idioma_opcion.get(nuevo) {
                    window.focus(foco, cx);
                }
                cx.notify();
                return;
            }
            if (clave == "enter" || clave == "space") && sin_mods {
                let idioma = idioma_desde_indice(self.bienvenida_desplegable_resaltado);
                self.fijar_idioma_bienvenida(idioma, cx);
                self.cerrar_desplegable_idioma_contexto(true, cx);
                let foco = self.foco_bienvenida_idioma.clone();
                window.focus(&foco, cx);
                cx.notify();
                return;
            }
            return;
        }
        if clave == "escape" || self.eligiendo_carpeta {
            return;
        }
        if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
            let focos = self.focos_bienvenida();
            if focos.is_empty() {
                return;
            }
            let actual = focos.iter().position(|foco| foco.is_focused(window));
            let delta = if mods.shift { -1isize } else { 1 };
            let nuevo = match actual {
                Some(i) => (i as isize + delta).rem_euclid(focos.len() as isize) as usize,
                None => 0,
            };
            window.focus(&focos[nuevo], cx);
            cx.notify();
            return;
        }
        if matches!(clave, "up" | "down" | "left" | "right")
            && !mods.control
            && !mods.alt
            && !mods.platform
        {
            let focos = self.focos_bienvenida();
            let atras = matches!(clave, "up" | "left");
            if let Some(foco) =
                crate::comps::foco::foco_circular(&focos, window, atras)
            {
                window.focus(&foco, cx);
                cx.notify();
            }
            return;
        }
        if (clave == "enter" || clave == "space")
            && !mods.control
            && !mods.alt
            && !mods.platform
        {
            if let Some(indice) = self
                .focos_bienvenida_tema
                .iter()
                .position(|foco| foco.is_focused(window))
            {
                let valor = [
                    TemaAplicacion::Claro,
                    TemaAplicacion::Oscuro,
                    TemaAplicacion::Sistema,
                ][indice];
                self.fijar_tema_bienvenida(valor, window, cx);
            } else if self.foco_bienvenida_idioma.is_focused(window) {
                let indice = indice_idioma(self.bienvenida_idioma);
                self.abrir_desplegable_idioma_contexto(true, cx);
                if let Some(foco) = self.focos_bienvenida_idioma_opcion.get(indice) {
                    window.focus(foco, cx);
                }
                cx.notify();
            } else if self.foco_bienvenida_agregar.is_focused(window) {
                self.elegir_carpeta_bienvenida(None, cx);
            } else if self.foco_bienvenida_defecto.is_focused(window) {
                let ruta = ajustes::carpeta_musica_por_defecto();
                let disponible = ruta.is_dir()
                    && !self.bienvenida_carpetas.contains(&ruta)
                    && self.bienvenida_carpetas.len() < MAX_CARPETAS;
                if disponible {
                    if ajustes::agregar_carpeta_borrador(&mut self.bienvenida_carpetas, ruta) {
                        self.persistir_borrador_bienvenida(cx);
                    } else {
                        self.mostrar_aviso(cadena(Clave::AvisoCarpetaNoValida), true, cx);
                    }
                    cx.notify();
                }
            } else if self.foco_bienvenida_salir.is_focused(window) {
                self.salir(cx);
            } else if self.foco_bienvenida_aceptar.is_focused(window) {
                self.aplicar_bienvenida(cx);
            }
        }
    }

    pub(super) fn fijar_idioma_bienvenida(
        &mut self,
        idioma: IdiomaPreferido,
        cx: &mut Context<Self>,
    ) {
        if self.bienvenida_idioma != idioma {
            self.bienvenida_idioma = idioma;
            crate::idioma::fijar(idioma.resolver());
        }
        cx.notify();
    }

    pub(super) fn fijar_tema_bienvenida(
        &mut self,
        valor: TemaAplicacion,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.bienvenida_tema = valor;
        let aparece_oscuro = matches!(
            cx.window_appearance(),
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
        );
        crate::tema::aplicar_tema(valor, aparece_oscuro);
        crate::ui::tema::instalar_tema_base(cx);
        crate::utils::ventana::aplicar_fondo_ventana(window, self.ajustes.efecto_mica);
        cx.notify();
    }

    /// Controles visibles de la bienvenida en el orden de `Tab`.
    fn focos_bienvenida(&self) -> Vec<FocusHandle> {
        let mut focos: Vec<FocusHandle> = self.focos_bienvenida_tema.to_vec();
        focos.push(self.foco_bienvenida_idioma.clone());
        let puede_agregar = self.bienvenida_carpetas.len() < MAX_CARPETAS;
        if puede_agregar {
            focos.push(self.foco_bienvenida_agregar.clone());
            let por_defecto = ajustes::carpeta_musica_por_defecto();
            if por_defecto.is_dir() && !self.bienvenida_carpetas.contains(&por_defecto) {
                focos.push(self.foco_bienvenida_defecto.clone());
            }
        }
        focos.push(self.foco_bienvenida_salir.clone());
        if !self.bienvenida_carpetas.is_empty() {
            focos.push(self.foco_bienvenida_aceptar.clone());
        }
        focos
    }

    pub(super) fn render_bienvenida(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let foco_panel = self.foco_bienvenida_panel.clone();
        let focos_tema = self.focos_bienvenida_tema.clone();
        let foco_agregar = self.foco_bienvenida_agregar.clone();
        let foco_defecto = self.foco_bienvenida_defecto.clone();
        let foco_salir = self.foco_bienvenida_salir.clone();
        let foco_aceptar = self.foco_bienvenida_aceptar.clone();
        let focos_actuales = self.focos_bienvenida();
        if !focos_actuales
            .iter()
            .any(|foco| foco.is_focused(window))
            && !foco_panel.is_focused(window)
        {
            window.focus(&foco_panel, cx);
        }
        let carpetas = self.bienvenida_carpetas.clone();
        let hay_carpetas = !carpetas.is_empty();
        let puede_agregar = carpetas.len() < MAX_CARPETAS;
        let tema_actual = self.bienvenida_tema;
        let eligiendo = self.eligiendo_carpeta;
        let por_defecto = ajustes::carpeta_musica_por_defecto();
        let por_defecto_disponible = por_defecto.is_dir()
            && !carpetas.contains(&por_defecto)
            && puede_agregar;
        let acento = color(acento_tema());
        let texto_c = color(texto_color());
        let tenue_c = color(texto_tenue());
        let panel_alt_c = color(panel_alt());
        let debil = cx.entity().downgrade();

        let mut lista = div().flex().flex_col().gap(px(ESPACIO_S)).w_full();
        if carpetas.is_empty() {
            lista = lista.child(
                div()
                    .text_size(px(TEXTO_S))
                    .text_color(tenue_c)
                    .child(cadena(Clave::BienvenidaSinCarpetas)),
            );
        }
        for (indice, ruta) in carpetas.iter().enumerate() {
            let debil_fila = debil.clone();
            let debil_x = debil.clone();
            let ruta_txt = ruta.display().to_string();
            lista = lista.child(
                div()
                    .id(SharedString::from(format!("bienvenida_carpeta_{indice}")))
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .w_full()
                    .px(px(ESPACIO_M))
                    .h(px(36.0))
                    .rounded(px(6.0))
                    .bg(panel_alt_c)
                    .child(
                            svg()
                                .path(RUTA_ICONO_CARPETA)
                                .size(px(ICONO_M))
                                .flex_shrink_0()
                            .text_color(tenue_c),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(TEXTO_M))
                            .text_color(acento)
                            .child(ruta_txt),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("bienvenida_quitar_{indice}")))
                            .size(px(LADO_BOTON_QUITAR))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                debil_x
                                    .update(cx, |this, cx| {
                                        if ajustes::quitar_carpeta_borrador(
                                            &mut this.bienvenida_carpetas,
                                            indice,
                                        ) {
                                            this.persistir_borrador_bienvenida(cx);
                                        }
                                        cx.notify();
                                    })
                                    .ok();
                            })
                            .child(
                                svg()
                                    .path(RUTA_ICONO_QUITAR)
                                    .size(px(ICONO_S))
                                    .text_color(tenue_c),
                            ),
                    )
                    .on_click(move |evento, _, cx| {
                        let doble = matches!(
                            evento,
                            gpui::ClickEvent::Mouse(mouse) if mouse.down.click_count >= 2
                        );
                        if doble {
                            debil_fila
                                .update(cx, |this, cx| {
                                    this.elegir_carpeta_bienvenida(Some(indice), cx)
                                })
                                .ok();
                        }
                    }),
            );
        }

        let paleta_tema = PaletaAlbum::del_tema();
        let tarjeta_tema = render_tarjeta_tema(
            tema_actual,
            focos_tema,
            debil.clone(),
            true,
            &paleta_tema,
        );
        let ancho_idioma = ancho_trigger_desplegable(DesplegableAjustes::Idioma, window);
        let abierto_idioma = self.bienvenida_desplegable_abierto;
        let tarjeta_idioma = render_tarjeta_idioma(
            self.bienvenida_idioma,
            abierto_idioma,
            ancho_idioma,
            self.foco_bienvenida_idioma.clone(),
            self.bounds_bienvenida_idioma.clone(),
            debil.clone(),
            true,
            window,
            &paleta_tema,
        );

        let debil_agregar = debil.clone();
        let mut acciones = div().flex().items_center().gap(px(ESPACIO_S)).w_full();
        if puede_agregar {
            acciones = acciones.child(
                BotonRetro::nuevo("bienvenida_agregar", cadena(Clave::AjustesAgregarCarpeta))
                    .tamano(TamanoBoton::Sm)
                    .icono(RUTA_ICONO_MAS)
                    .colores(ColoresBoton::secundario())
                    .foco(foco_agregar)
                    .deshabilitado(eligiendo)
                    .on_click(move |_, _, cx| {
                        debil_agregar
                            .update(cx, |this, cx| this.elegir_carpeta_bienvenida(None, cx))
                            .ok();
                    }),
            );
        }
        let debil_defecto = debil.clone();
        acciones = acciones.child(
            BotonRetro::nuevo(
                "bienvenida_por_defecto",
                cadena(Clave::BienvenidaUsarPorDefecto),
            )
            .tamano(TamanoBoton::Sm)
            .icono(RUTA_ICONO_CARPETA)
            .colores(ColoresBoton::secundario())
            .foco(foco_defecto)
            .deshabilitado(!por_defecto_disponible || eligiendo)
            .on_click(move |_, _, cx| {
                debil_defecto
                    .update(cx, |this, cx| {
                        if ajustes::agregar_carpeta_borrador(
                            &mut this.bienvenida_carpetas,
                            ajustes::carpeta_musica_por_defecto(),
                        ) {
                            this.persistir_borrador_bienvenida(cx);
                        } else {
                            this.mostrar_aviso(cadena(Clave::AvisoCarpetaNoValida), true, cx);
                        }
                        cx.notify();
                    })
                    .ok();
            }),
        );
        let ayuda = div()
            .w_full()
            .text_size(px(TEXTO_S))
            .text_color(tenue_c)
            .child(if eligiendo {
                cadena(Clave::AjustesAbriendoExplorador)
            } else if !puede_agregar {
                cadena(Clave::AjustesMaximoCarpetas)
            } else {
                cadena(Clave::AjustesDobleClicRuta)
            });

        let tarjeta_carpetas = tarjeta_ajuste(
            div()
                .flex()
                .flex_col()
                .gap(px(ESPACIO_S))
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(ESPACIO_S))
                        .text_size(px(TEXTO_M))
                        .text_color(texto_c)
                        .child(
                            svg()
                                .path(RUTA_ICONO_CARPETA)
                                .size(px(ICONO_M))
                                .text_color(tenue_c),
                        )
                        .child(cadena(Clave::AjustesPestanaCarpetas)),
                )
                .child(lista)
                .child(acciones)
                .child(ayuda)
                .into_any_element(),
            false,
            color(borde()),
            color(panel()),
        );

        let debil_salir = debil.clone();
        let debil_aplicar = debil.clone();
        let mut pie = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(ESPACIO_S))
            .w_full()
            .child(
                BotonRetro::nuevo("bienvenida_salir", cadena(Clave::BienvenidaSalir))
                    .tamano(TamanoBoton::Sm)
                    .colores(ColoresBoton::secundario())
                    .foco(foco_salir)
                    .deshabilitado(eligiendo)
                    .on_click(move |_, _window, cx| {
                        debil_salir
                            .update(cx, |this, cx| this.salir(cx))
                            .ok();
                    }),
            );
        if hay_carpetas {
            pie = pie.child(
                BotonRetro::nuevo("bienvenida_aceptar", cadena(Clave::BienvenidaAceptar))
                    .tamano(TamanoBoton::Sm)
                    .icono(RUTA_ICONO_GUARDAR)
                    .colores(ColoresBoton::primario_paleta(&PaletaAlbum::del_tema()))
                    .foco(foco_aceptar)
                    .deshabilitado(eligiendo)
                    .on_click(move |_, _, cx| {
                        debil_aplicar
                            .update(cx, |this, cx| this.aplicar_bienvenida(cx))
                            .ok();
                    }),
            );
        }

        let debil_captura = debil.clone();
        let debil_raton_raiz = cx.entity().downgrade();
        let guarda_raiz = crate::comps::foco::guarda_raton(move |_window, cx| {
            debil_raton_raiz
                .update(cx, |this, cx| this.apagar_modo_teclado_por_raton(cx))
                .ok();
        });
        let mut raiz = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .size_full()
            .text_color(texto_c)
            .font_family(familia_ui())
            .track_focus(&foco_panel)
            .on_action(cx.listener(Self::accion_area_siguiente))
            .on_action(cx.listener(Self::accion_area_anterior))
            .on_mouse_down(gpui::MouseButton::Left, move |_, _, _| {
                crate::comps::foco::marcar_raton();
            })
            .child(guarda_raiz)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_M))
                    .w(px(520.0))
                    .max_w(px(520.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(ESPACIO_S))
                            .w_full()
                            .child(
                                div()
                                    .font_family(familia_titulo())
                                    .text_size(px(TEXTO_TITULO))
                                    .line_height(px(alto_titulo_h4()))
                                    .text_color(texto_c)
                                    .child(cadena(Clave::BienvenidaTitulo)),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXTO_M))
                                    .text_color(tenue_c)
                                    .child(cadena(Clave::BienvenidaMensaje)),
                            ),
                    )
                    .child(tarjeta_tema)
                    .child(tarjeta_idioma)
                    .child(tarjeta_carpetas)
                    .child(pie),
            );
        raiz = raiz.capture_key_down(move |evento, window, cx| {
            debil_captura
                .update(cx, |this, cx| this.manejar_tecla(evento, window, cx))
                .ok();
        });
        let debil_aviso = cx.entity().downgrade();
        for aviso in self.render_avisos(
            crate::paleta_album::PaletaAlbum::del_tema(),
            debil_aviso,
        ) {
            raiz = raiz.child(aviso);
        }
        raiz.into_any_element()
    }
}

fn codec_de(formato: &str) -> &str {
    match formato {
        "WAV" => "PCM",
        "M4A" | "AAC" => "AAC",
        otro => otro,
    }
}

fn seccion_info(
    titulo: &'static str,
    filas: &[(&'static str, String)],
    acento: Hsla,
    texto: Hsla,
    tenue: Hsla,
    borde: Hsla,
) -> AnyElement {
    let mut tarjeta = div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(6.0))
        .border_1()
        .border_color(borde)
        .overflow_hidden();
    for (indice, (etiqueta, valor)) in filas.iter().enumerate() {
        let mut fila = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(ESPACIO_M))
            .w_full()
            .px(px(ESPACIO_M))
            .py(px(ESPACIO_S))
            .child(
                div()
                    .w(px(190.0))
                    .flex_shrink_0()
                    .text_size(px(TEXTO_S))
                    .text_color(tenue)
                    .child(*etiqueta),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_align(gpui::TextAlign::Right)
                    .text_size(px(TEXTO_M))
                    .text_color(texto)
                    .child(valor.clone()),
            );
        if indice + 1 < filas.len() {
            fila = fila.border_b_1().border_color(borde);
        }
        tarjeta = tarjeta.child(fila);
    }
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(ESPACIO_S))
        .child(
            div()
                .w_full()
                .text_size(px(TEXTO_S))
                .text_color(acento)
                .child(titulo),
        )
        .child(tarjeta)
        .into_any_element()
}

fn seccion_atajos(
    titulo: &'static str,
    filas: &'static [(Tecla, Clave)],
    acento: Hsla,
    texto: Hsla,
    tenue: Hsla,
    borde: Hsla,
    panel_alt: Hsla,
) -> AnyElement {
    let mut columna = div().flex().flex_col().w_full().child(
        div()
            .w_full()
            .flex()
            .justify_center()
            .pb(px(ESPACIO_S))
            .text_size(px(TEXTO_M))
            .text_color(texto)
            .child(titulo),
    );
    for (indice, (teclas, descripcion)) in filas.iter().enumerate() {
        let mut fila = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(ESPACIO_M))
            .w_full()
            .p(px(ESPACIO_S))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(TEXTO_M))
                    .text_color(tenue)
                    .child(cadena(*descripcion)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(borde)
                    .bg(panel_alt)
                    .px(px(ESPACIO_S))
                    .py(px(ESPACIO_S))
                    .text_size(px(TEXTO_S))
                    .text_color(acento)
                    .child(nombre_tecla(*teclas)),
            );
        if indice + 1 < filas.len() {
            fila = fila.border_b_1().border_color(borde);
        }
        columna = columna.child(fila);
    }
    let _ = texto;
    columna.into_any_element()
}

#[cfg(test)]
mod pruebas {
    use super::{alto_panel_cola, progreso_animacion_cola};
    use std::time::Duration;

    #[test]
    fn cerrar_la_cola_a_medio_abrir_no_salta_al_tamano_completo() {
        use crate::ui::reproductor::pantalla_completa::{
            MS_ABRIR_PANTALLA, MS_CERRAR_PANTALLA,
        };
        let inicio = Duration::ZERO;
        assert_eq!(progreso_animacion_cola(false, 0.3, inicio), 0.3);
        let medio = progreso_animacion_cola(
            false,
            0.3,
            Duration::from_millis(MS_CERRAR_PANTALLA / 2),
        );
        assert!(medio < 0.3 && medio > 0.0);
        let fin = progreso_animacion_cola(
            false,
            0.3,
            Duration::from_millis(MS_CERRAR_PANTALLA),
        );
        assert!(fin.abs() < 1e-6);
        let abierto = progreso_animacion_cola(
            true,
            0.0,
            Duration::from_millis(MS_ABRIR_PANTALLA),
        );
        assert!((abierto - 1.0).abs() < 1e-6);
    }

    #[test]
    fn la_cola_en_barra_crece_con_las_filas_y_se_acota_al_ochenta_por_ciento() {
        let base = 102.0;
        let pie = 72.0;
        assert!(alto_panel_cola(1000.0, 3, base, pie, true) > base);
        assert_eq!(alto_panel_cola(1000.0, 100, base, pie, true), 800.0);
        assert_eq!(
            alto_panel_cola(1000.0, 0, base, pie, true),
            base.max(16.0 + 26.0 + 24.0 + 104.0 + 72.0 + 2.0)
        );
        assert_eq!(
            alto_panel_cola(1000.0, 0, 0.0, 0.0, false),
            16.0 + 24.0 + 24.0 + 104.0 + 2.0
        );
    }
}


