//! Detalles de álbum y de artista en el shell GPUI.
//!
//! Ambos comparten scroll unificado con la cabecera dentro del scroll, el
//! encogido de la carátula en los primeros 150 px y la sustitución del rótulo
//! de la barra de título por el nombre cuando la cabecera queda tapada.

use crate::tema::{
    ANCHO_MAX_LISTA_PISTAS, LADO_PORTADA, TEXTO_L, TEXTO_NOMBRE_ARTISTA, TEXTO_S, TEXTO_M,
    TEXTO_TITULO, alto_titulo_h4,
};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Bounds, Context, DispatchPhase, Div, Font,
    FontStyle, FontWeight, Hsla, IntoElement, MouseButton, ParentElement, Pixels, ScrollEvent,
    ScrollHandle, SharedString, SpringAnimation, Styled, TextRun, Window, canvas, div,
    ease_out_quint, };
use crate::comps::tokens::px;
use crate::comps::controles::BotonPixelado;
use crate::comps::scroll::{BarraScroll, RuedaSuave, sombra_superior_bajo_barra};
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, AUMENTO_BOTON_PLAY, a_diseno, familia_titulo, familia_ui,
    sombra_resplandor_album,
};
use crate::tema::panel_alt;
use crate::ui::caratulas::{RADIO_PORTADA, portada, portada_con_marco};
use crate::ui::indicador::{
    casilla_seleccion, duracion_fila, estrella, indicador_o_reproducir, numero_fila, resalte_fila,
    titulo_fila,
};
use crate::ui::raiz::{BotonTarjetaAlbum, DestinoTransicion, Raiz, TransicionCaratula};
use crate::ui::reproductor::barra_play::espacio_barra_play;
use crate::ui::seleccion::{Ambito, ZonaLista};
use crate::ui::tema::color;
use crate::ui::categorias::vistas::{
    MUELLE_HOVER_ACCIONES_ALBUM, anillo_cursor, boton_redondo_reproducir_tarjeta,
    boton_redondo_tarjeta_album,
};
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_FAVORITO_LLENO, RUTA_ICONO_FAVORITOS, RUTA_ICONO_MENU, RUTA_ICONO_MEZCLAR,
    RUTA_ICONO_PAUSA, RUTA_ICONO_PLAY,
};
use crate::sesion::OrigenCola;
use crate::tema::FAMILIA_FUENTE;
use crate::utils::formatear::{duracion, plural};

/// Lado de la carátula de la cabecera del detalle.
pub(crate) const LADO_CARATULA_CABECERA: f32 = 187.0;
const LADO_MIN_CARATULA: f32 = LADO_CARATULA_CABECERA * 0.5;
const DISTANCIA_ENCOGER_CARATULA: f32 = 150.0;
const RELLENO_CABECERA_ALBUM: f32 = 16.0;
const SEPARACION_CABECERA_ALBUM: f32 = 12.0;
/// Alto de una fila de pista del detalle de álbum.
const ALTO_FILA_ALBUM: f32 = 36.0;
/// Alto de una fila de la página de artista.
const ALTO_FILA_LISTA: f32 = 52.0;
const ANCHO_ALBUM_ARTISTA: f32 = 220.0;
const MS_ABRIR_CARATULA: u64 = 300;

/// Carátula de un detalle según el desplazamiento de su scroll unificado.
pub(crate) fn lado_caratula_detalle(desplazamiento: f32) -> f32 {
    let progreso = (desplazamiento.max(0.0) / DISTANCIA_ENCOGER_CARATULA).clamp(0.0, 1.0);
    LADO_CARATULA_CABECERA + (LADO_MIN_CARATULA - LADO_CARATULA_CABECERA) * progreso
}

/// `true` cuando el título grande ya quedó por debajo de la barra de título.
pub(crate) fn titulo_detalle_en_barra(
    desplazamiento: f32,
    tiene_caratula: bool,
    alto_titulo: f32,
) -> bool {
    let base = RELLENO_CABECERA_ALBUM + alto_titulo;
    let umbral = if tiene_caratula {
        base + lado_caratula_detalle(desplazamiento) + SEPARACION_CABECERA_ALBUM
    } else {
        base
    };
    desplazamiento >= umbral
}

/// Ancho útil del título grande: ventana menos sidebar, relleno y borde.
pub(crate) fn ancho_titulo_detalle(ancho_ventana: f32, ancho_lateral: f32) -> f32 {
    (ancho_ventana - ancho_lateral - 2.0 * RELLENO_CABECERA_ALBUM - 1.0).max(0.0)
}

/// Reparte el título por palabras completas midiendo con la fuente dot-matrix.
pub(crate) fn lineas_titulo_detalle(
    texto: &str,
    ancho: f32,
    window: &Window,
) -> Vec<String> {
    let ancho_de = |linea: &str| {
        let run = TextRun {
            len: linea.len(),
            font: Font {
                family: SharedString::from(FAMILIA_FUENTE),
                features: Default::default(),
                fallbacks: None,
                weight: FontWeight::BOLD,
                style: FontStyle::default(),
            },
            color: Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let layout = window.text_system().layout_line(
            linea,
            px(TEXTO_TITULO),
            std::slice::from_ref(&run),
            None,
        );
        a_diseno(f32::from(layout.width))
    };

    let mut lineas = Vec::new();
    let mut actual = String::new();
    for palabra in texto.split_whitespace() {
        if actual.is_empty() {
            actual.push_str(palabra);
            continue;
        }
        let candidato = format!("{actual} {palabra}");
        if ancho > 0.5 && ancho_de(&candidato) > ancho {
            lineas.push(std::mem::take(&mut actual));
            actual.push_str(palabra);
        } else {
            actual = candidato;
        }
    }
    if !actual.is_empty() || lineas.is_empty() {
        lineas.push(actual);
    }
    lineas
}

pub(crate) fn titulo_multilinea(lineas: Vec<String>, color_texto: Hsla) -> AnyElement {
    let mut columna = div().flex().flex_col().w_full();
    for linea in lineas {
        columna = columna.child(
            div()
                .w_full()
                .text_center()
                .font_family(familia_titulo())
                .text_size(px(TEXTO_TITULO))
                .line_height(px(alto_titulo_h4()))
                .font_weight(FontWeight::BOLD)
                .text_color(color_texto)
                .child(linea),
        );
    }
    columna.into_any_element()
}

/// Observa la rueda sobre el detalle y fuerza re-render mientras el scroll
/// (incluida la animación de rueda suave) sigue moviéndose.
pub(crate) fn observador_scroll_detalle(
    entidad: gpui::WeakEntity<Raiz>,
    handle: ScrollHandle,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let entidad = entidad.clone();
            let handle = handle.clone();
            window.on_mouse_event(move |evento: &ScrollEvent, fase, window, _cx| {
                if fase != DispatchPhase::Capture || !bounds.contains(&evento.position) {
                    return;
                }
                programar_vigilancia_scroll(entidad.clone(), handle.clone(), window);
            });
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

fn programar_vigilancia_scroll(
    entidad: gpui::WeakEntity<Raiz>,
    handle: ScrollHandle,
    window: &mut Window,
) {
    let anterior = f32::from(handle.offset().y);
    window.on_next_frame(move |window, cx| {
        let actual = f32::from(handle.offset().y);
        let cambio = (actual - anterior).abs() > 0.05;
        if cambio {
            entidad
                .update(cx, |_this, cx| cx.notify())
                .ok();
            programar_vigilancia_scroll(entidad, handle, window);
        }
    });
}

impl Raiz {
    pub(crate) fn render_album(
        &mut self,
        indice_album: usize,
        _paleta_entrada: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(album) = self.coleccion.albums.get(indice_album).cloned() else {
            return crate::ui::categorias::vistas::estado_vacio(
                cadena(Clave::AlbumNoEncontrado),
                None,
            );
        };
        let album = Arc::new(album);
        let total = album.pistas.len();
        let indices = self.indices_pistas_album(&album);
        let visibles = indices.len();
        self.sincronizar_resplandor(cx);
        let resplandor = self.resplandor_album;
        let album_sonando = self
            .cola
            .actual()
            .is_some_and(|pista| album.pistas.iter().any(|p| p.ruta == pista.ruta));

        let mut paleta = self.paleta_interfaz(cx);
        if !self.ajustes.usa_fondos_color() {
            paleta.fondo = crate::tema::fondo();
        }
        let fondo_pagina = color(paleta.fondo);
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let color_numero = color(paleta.texto_numero());
        let hover_fila = color(paleta.hover_fila());
        let panel_alt_c = color(panel_alt());

        let titulo = album.titulo.clone();
        let lineas = lineas_titulo_detalle(
            &titulo,
            ancho_titulo_detalle(
                a_diseno(f32::from(window.viewport_size().width)),
                self.ancho_lateral,
            ),
            window,
        );
        self.alto_titulo_detalle = lineas.len().max(1) as f32 * alto_titulo_h4();

        let artista = artista_visible(&album.artista).to_string();
        let caratula = album.caratula.clone();
        let handle = self.scroll_unificado.clone();
        let desplazamiento = a_diseno(f32::from(-handle.offset().y)).max(0.0);
        let lado = if caratula.is_some() {
            lado_caratula_detalle(desplazamiento)
        } else {
            0.0
        };

        let mut meta = vec![plural(total, Clave::PistaSingular, Clave::PistaPlural)];
        if let Some(anio) = album.anio {
            meta.push(anio.to_string());
        }
        meta.push(duracion(album.duracion_total()));
        let generos = album.generos.join(" · ");
        if !generos.is_empty() {
            meta.push(generos);
        }
        let meta = meta.join(" · ");

        let origen = OrigenCola::Album(
            album
                .pistas
                .first()
                .map(|pista| pista.ruta.clone())
                .unwrap_or_default(),
        );
        let (etiqueta_boton, icono_boton) = self.etiqueta_reproducir(
            self.sonando_desde(origen.clone()),
            cadena(Clave::ComunReproducir),
        );
        let debil = cx.entity().downgrade();
        let focos_accion = self.focos_accion_contenido.clone();
        let tiene_caratula = caratula.is_some();
        let acciones_extra = usize::from(tiene_caratula);

        let boton_aleatorio = BotonPixelado::nuevo(
            "reproducir_album_aleatorio",
            RUTA_ICONO_MEZCLAR,
            true,
            {
                let debil = debil.clone();
                move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| {
                            this.reproducir_album_aleatorio(indice_album, cx)
                        })
                        .ok();
                }
            },
        )
        .grande()
        .redondo(true)
        .secundario()
        .paleta(paleta)
        .foco(focos_accion[acciones_extra].clone())
        .etiqueta(cadena(Clave::ComunAleatorio))
        .tooltip();
        let boton_reproducir = BotonPixelado::nuevo("reproducir_album", icono_boton, true, {
            let debil = debil.clone();
            move |_, _, cx| {
                debil
                    .update(cx, |this, cx| {
                        this.alternar_reproduccion_album(indice_album, cx)
                    })
                    .ok();
            }
        })
        .grande()
        .ampliar(AUMENTO_BOTON_PLAY)
        .redondo(true)
        .paleta(paleta)
        .foco(if total > 2 {
            focos_accion[acciones_extra + 1].clone()
        } else {
            focos_accion[acciones_extra].clone()
        })
        .etiqueta(etiqueta_boton)
        .tooltip();
        let bounds_opciones = self.bounds_opciones_album.clone();
        let boton_opciones = div()
            .relative()
            .child(
                BotonPixelado::nuevo("album_opciones", RUTA_ICONO_MENU, true, {
                    let debil = debil.clone();
                    move |_, _, cx| {
                        debil
                            .update(cx, |this, cx| this.alternar_menu_album(cx))
                            .ok();
                    }
                })
                .grande()
                .redondo(true)
                .secundario()
                .paleta(paleta)
                .foco(if total > 2 {
                    focos_accion[acciones_extra + 2].clone()
                } else {
                    focos_accion[acciones_extra + 1].clone()
                })
                .etiqueta(cadena(Clave::ComunOpciones))
                .tooltip(),
            )
            .child(
                canvas(
                    move |bounds, _, _| bounds_opciones.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );

        let mut acciones = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .w_full()
            .gap(px(ESPACIO_S));
        if total > 2 {
            acciones = acciones.child(boton_aleatorio);
        }
        acciones = acciones.child(boton_reproducir).child(boton_opciones);

        // Carátula: con transición activa se oculta la cabecera mientras un
        // overlay animado vuela desde el rectángulo original hasta el destino.
        let es_favorito_album = self.albumes_fijados().contains(&indice_album);
        let portada_hover = self.portada_album_hover;
        let modo_teclado_activo = self.modo_teclado;
        let transicion = self
            .transicion_caratula
            .clone()
            .filter(|transicion| transicion.destino == DestinoTransicion::Album(indice_album));
        let mut portada_cabecera = div()
            .id("album_detalle_portada")
            .relative()
            .flex()
            .items_center()
            .justify_center();
        if let Some(caratula_ruta) = caratula.as_ref() {
            let mut portada = portada_con_marco(
                Some(caratula_ruta),
                lado,
                acento,
                panel_alt_c,
            );
            if album_sonando && resplandor > 0.01 {
                portada = portada
                    .rounded(px(RADIO_PORTADA))
                    .shadow(sombra_resplandor_album(acento, resplandor));
            }
            if transicion
                .as_ref()
                .is_some_and(|transicion| transicion.rect_destino.is_none())
            {
                let entidad = cx.entity().downgrade();
                let captura = canvas(
                    move |bounds, window, app| {
                        let entidad = entidad.clone();
                        window.defer(app, move |_window, app| {
                            entidad
                                .update(app, |this, cx| {
                                    this.registrar_destino_caratula(
                                        DestinoTransicion::Album(indice_album),
                                        bounds,
                                        cx,
                                    )
                                })
                                .ok();
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0();
                portada_cabecera = portada_cabecera
                    .relative()
                    .child(portada.opacity(0.0))
                    .child(captura);
            } else if transicion.is_some() {
                portada_cabecera = portada_cabecera.relative().child(portada.opacity(0.0));
            } else {
                portada_cabecera = portada_cabecera.child(portada);
            }

            let foco_favorito = focos_accion[0].clone();
            let enfocado = modo_teclado_activo && foco_favorito.is_focused(window);
            let mostrar_favorito = transicion.is_none() && (portada_hover || enfocado);
            let mut boton_favorito = boton_redondo_tarjeta_album(if es_favorito_album {
                RUTA_ICONO_FAVORITO_LLENO
            } else {
                RUTA_ICONO_FAVORITOS
            })
            .id("album_detalle_favorito");
            if enfocado {
                boton_favorito = boton_favorito
                    .border_2()
                    .border_color(color(crate::tema::anillo_foco()));
            }
            if mostrar_favorito {
                let debil_favorito = debil.clone();
                let foco_click = foco_favorito.clone();
                boton_favorito = boton_favorito
                    .track_focus(&foco_favorito)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(move |_, window, cx| {
                        foco_click.focus(window, cx);
                        debil_favorito
                            .update(cx, |this, cx| {
                                this.alternar_favorito_album(indice_album, cx)
                            })
                            .ok();
                    });
            }
            let debil_hover = debil.clone();
            portada_cabecera = portada_cabecera.on_hover(move |hoverado, _window, cx| {
                debil_hover
                    .update(cx, |this, cx| {
                        if this.portada_album_hover != *hoverado {
                            this.portada_album_hover = *hoverado;
                            cx.notify();
                        }
                    })
                    .ok();
            });
            let desplazamiento = ESPACIO_S / 2.0;
            let estrella = div()
                .absolute()
                .right(px(ESPACIO_S / 2.0))
                .child(boton_favorito)
                .with_spring(
                    SharedString::from(format!("album-detalle-favorito-{indice_album}")),
                    SpringAnimation::new(MUELLE_HOVER_ACCIONES_ALBUM)
                        .to(if mostrar_favorito { 1.0f32 } else { 0.0 })
                        .from(0.0)
                        .with_epsilon(0.01),
                    move |el, progreso| {
                        let progreso = progreso.clamp(0.0, 1.0);
                        el.top(px(desplazamiento * progreso)).opacity(progreso)
                    },
                );
            portada_cabecera = portada_cabecera.child(estrella);
        }

        let mut cabecera = div()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .gap(px(ESPACIO_M))
            .p(px(ESPACIO_L));
        if tiene_caratula {
            cabecera = cabecera.child(portada_cabecera);
        }
        let cabecera = cabecera
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .w_full()
                    .child(titulo_multilinea(lineas, color_texto))
                    .child(
                        div()
                            .w_full()
                            .text_center()
                            .text_size(px(TEXTO_M))
                            .text_color(color_tenue)
                            .child(artista),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_center()
                            .text_size(px(TEXTO_S))
                            .text_color(acento)
                            .child(meta),
                    ),
            )
            .child(acciones);

        let indices = Arc::new(indices);
        let debil_filas = debil.clone();
        let actual = self.cola.actual().map(|pista| pista.ruta.clone());
        let reproduciendo = self.reproduciendo;
        let fila_hover = self.fila_hover;
        let ambito = Ambito::de_album(&album);
        let modo_seleccion = self.hay_seleccion(&ambito);
        let orden_visibles: Vec<PathBuf> = indices
            .iter()
            .filter_map(|i| album.pistas.get(*i).map(|pista| pista.ruta.clone()))
            .collect();
        let orden_visibles = Arc::new(orden_visibles);
        let mut filas: Vec<AnyElement> = Vec::with_capacity(visibles);
        for posicion in 0..visibles {
                let indice_pista = indices[posicion];
                let pista = &album.pistas[indice_pista];
                let ruta = pista.ruta.clone();
                let titulo_pista = pista.titulo.clone();
                let numero = pista.numero as usize;
                let dur = duracion(pista.duracion);
                let es_actual = actual.as_deref() == Some(ruta.as_path());
                let es_favorito = self.es_favorito(&ruta);
                let seleccionada = modo_seleccion && self.esta_seleccionada(&ambito, &ruta);
                let es_cursor = self.es_cursor(ZonaLista::PistasAlbum, posicion);
                let es_cursor_copia = es_cursor;
                let es_hover = fila_hover == Some((ZonaLista::PistasAlbum, posicion));
                let celda_cursor = self.bounds_fila_cursor.clone();

                let ruta_click = ruta.clone();
                let ambito_click = ambito.clone();
                let orden_click = orden_visibles.clone();
                let debil_click = debil_filas.clone();
                let ruta_menu = ruta.clone();
                let titulo_menu = titulo_pista.clone();
                let ambito_menu = ambito.clone();
                let debil_menu = debil_filas.clone();
                let debil_hover = debil_filas.clone();

                let id_fila =
                    SharedString::from(format!("album-pista-{indice_pista}"));
                let mut fila = div()
                    .group(id_fila.clone())
                    .id(id_fila.clone())
                    .relative()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .w_full()
                    .h(px(ALTO_FILA_ALBUM))
                    .px(px(ESPACIO_M))
                    .gap(px(ESPACIO_M))
                    .child(resalte_fila(
                        id_fila,
                        hover_fila,
                        seleccionada || es_cursor,
                    ))
                    .child(numero_fila(numero, color_numero));
                if modo_seleccion {
                    fila = fila.child(casilla_seleccion(seleccionada, acento, color_tenue));
                }
                if es_favorito {
                    fila = fila.child(estrella(acento));
                }
                fila = fila
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(titulo_fila(
                                titulo_pista,
                                es_actual,
                                color_texto,
                                acento,
                                sobre_acento,
                            )),
                    )
                    .children(indicador_o_reproducir(
                        es_actual,
                        reproduciendo,
                        es_cursor_copia || es_hover,
                        acento,
                    ))
                    .child(duracion_fila(dur, color_tenue));
                if es_cursor_copia {
                    fila = fila.child(marca_cursor_fila(
                        celda_cursor,
                        ZonaLista::PistasAlbum,
                        posicion,
                    ));
                }
                fila = fila
                    .on_click(move |evento, window, cx| {
                        debil_click
                            .update(cx, |this, cx| {
                                if this.clic_seleccion(
                                    &ambito_click,
                                    &ruta_click,
                                    &orden_click,
                                    evento.modifiers().shift,
                                    cx,
                                ) {
                                    return;
                                }
                                this.activar_pista_o_abrir(
                                    &ruta_click,
                                    window,
                                    cx,
                                    |this, cx| {
                                        this.reproducir_pista_album(
                                            indice_album,
                                            indice_pista,
                                            cx,
                                        );
                                    },
                                );
                                cx.notify();
                            })
                            .ok();
                    })
                    .on_mouse_down(MouseButton::Right, move |evento, _window, cx| {
                        debil_menu
                            .update(cx, |this, cx| {
                                if this.hay_seleccion(&ambito_menu) {
                                    this.abrir_menu_seleccion(evento.position, cx);
                                } else {
                                    this.abrir_menu_cancion(
                                        ruta_menu.clone(),
                                        titulo_menu.clone(),
                                        crate::ui::menus::OrigenCancion::General,
                                        None,
                                        None,
                                        None,
                                        evento.position,
                                        cx,
                                    );
                                }
                            })
                            .ok();
                        cx.stop_propagation();
                    })
                    .on_hover(move |dentro, _window, cx| {
                        debil_hover
                            .update(cx, |this, cx| {
                                this.fijar_hover_fila(
                                    ZonaLista::PistasAlbum,
                                    posicion,
                                    *dentro,
                                    cx,
                                )
                            })
                            .ok();
                    });
                filas.push(fila.into_any_element());
            }

        let mut lista_pistas = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(crate::tema::ANCHO_MAX_LISTA_PISTAS))
            .flex_shrink_0();
        for fila in filas {
            lista_pistas = lista_pistas.child(fila);
        }
        let mut scroll = div()
            .id("album-scroll")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&handle)
            .child(div().h(px(ALTO_BARRA_TITULO)).flex_shrink_0())
            .child(cabecera)
            .child(
                div()
                    .flex()
                    .justify_center()
                    .w_full()
                    .flex_shrink_0()
                    .child(lista_pistas),
            );
        let alto_barra = espacio_barra_play(self.factor_seek.get());
        scroll = scroll.child(div().h(px(alto_barra)).flex_shrink_0());

        let offset = handle.offset();
        let sombra_sup = offset.y < gpui::px(-0.5);
        let entidad = cx.entity().downgrade();
        let handle_obs = handle.clone();
        let handle_rueda = handle.clone();
        let handle_barra = handle.clone();

        let radio_tarjeta = crate::tema::ajustar_a_dispositivo(
            crate::tema::RADIO_TARJETA,
            window.scale_factor() * crate::tema::escala_ui(),
        );
        let bounds_capa = self.bounds_detalle.clone();
        let mut capa = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .bg(fondo_pagina)
            .rounded_tl(px(radio_tarjeta))
            .rounded_bl(px(radio_tarjeta))
            .text_color(color_texto)
            .child(
                gpui::canvas(
                    move |bounds, _, _| bounds_capa.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(scroll)
            .child(observador_scroll_detalle(entidad, handle_obs))
            .child(sombra_superior_bajo_barra("detalle-album-sup", fondo_pagina, sombra_sup))
            .child(RuedaSuave::nueva("rueda_detalle_album", handle_rueda).respetar_bloqueo())
            .child(
                BarraScroll::vertical_con_acento("barra_detalle_album", handle_barra, acento)
                    .respetar_bloqueo()
                    .con_inset_superior(ALTO_BARRA_TITULO)
                    .con_inset_inferior(alto_barra),
            );

        // Vuelo de la carátula desde la tarjeta de la rejilla.
        if let Some(transicion) = transicion
            && let Some(animada) = capa_vuelo_caratula(
                &transicion,
                self.bounds_detalle.get(),
                self.ancho_lateral,
                caratula.as_ref(),
                panel_alt_c,
                acento,
                false,
            )
        {
            capa = capa.child(animada);
        }

        capa.into_any_element()
    }

    pub(crate) fn render_artista(
        &mut self,
        artista: &str,
        _paleta_entrada: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pistas = self.canciones_de_artista(artista);
        let total = pistas.len();
        let albumes_indices = self.albumes_de_artista(artista);
        let total_albumes = albumes_indices.len();
        let album_caratula_artista = albumes_indices.iter().copied().find(|&indice| {
            self.coleccion
                .albums
                .get(indice)
                .is_some_and(|album| album.caratula.is_some())
        });
        let caratula_artista = album_caratula_artista
            .and_then(|indice| self.coleccion.albums.get(indice))
            .and_then(|album| album.caratula.clone());
        let mut caratulas_visibles: Vec<PathBuf> = Vec::new();
        if let Some(ruta) = &caratula_artista {
            caratulas_visibles.push(ruta.clone());
        }
        for &indice in &albumes_indices {
            if let Some(ruta) = self
                .coleccion
                .albums
                .get(indice)
                .and_then(|album| album.caratula.as_ref())
            {
                caratulas_visibles.push(ruta.clone());
            }
        }
        let mut paleta = self.paleta_interfaz(cx);
        if !self.ajustes.usa_fondos_color() {
            paleta.fondo = crate::tema::fondo();
        }
        let fondo_pagina = color(paleta.fondo);
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let color_numero = color(paleta.texto_numero());
        let hover_fila = color(paleta.hover_fila());
        let panel_alt_c = color(panel_alt());

        let nombre_artista = artista_visible(artista).to_string();
        let LayoutArtista {
            ancho_artista,
            ancho_albumes,
            apilado,
            ..
        } = self.layout_artista(window);
        let ancho_titulo = if apilado { ancho_albumes } else { ancho_artista };
        let lineas = lineas_titulo_detalle(&nombre_artista, ancho_titulo, window);
        self.alto_titulo_detalle = lineas.len().max(1) as f32 * alto_titulo_h4();

        let transicion = self.transicion_caratula.clone().filter(|transicion| {
            matches!(
                &transicion.destino,
                DestinoTransicion::Artista(nombre) if nombre == artista
            )
        });

        let origen = OrigenCola::Artista(artista.to_string());
        let (etiqueta_boton, icono_boton) = self.etiqueta_reproducir(
            self.sonando_desde(origen.clone()),
            cadena(Clave::ComunReproducir),
        );
        let debil = cx.entity().downgrade();
        let focos_accion = self.focos_accion_contenido.clone();
        let artista_reproducir = artista.to_string();
        let artista_aleatorio = artista.to_string();
        let boton_play = BotonPixelado::nuevo("reproducir_artista", icono_boton, true, {
            let debil = debil.clone();
            let origen = origen.clone();
            let artista = artista_reproducir.clone();
            move |_, _, cx| {
                debil
                    .update(cx, |this, cx| {
                        if this.es_misma_cola(&origen) {
                            this.alternar_reproduccion(cx);
                        } else {
                            this.reproducir_artista(&artista, cx);
                        }
                    })
                    .ok();
            }
        })
        .grande()
        .ampliar(AUMENTO_BOTON_PLAY)
        .redondo(true)
        .paleta(paleta)
        .foco(focos_accion[1].clone())
        .etiqueta(etiqueta_boton)
        .tooltip();
        let boton_aleatorio = BotonPixelado::nuevo(
            "aleatorio_artista",
            RUTA_ICONO_MEZCLAR,
            true,
            {
                let debil = debil.clone();
                let artista = artista_aleatorio.clone();
                move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| {
                            this.reproducir_artista_aleatorio(&artista, cx)
                        })
                        .ok();
                }
            },
        )
        .grande()
        .ampliar(AUMENTO_BOTON_PLAY)
        .redondo(true)
        .secundario()
        .paleta(paleta)
        .foco(focos_accion[0].clone())
        .etiqueta(cadena(Clave::ComunAleatorio))
        .tooltip();
        let mut acciones = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .w_full()
            .gap(px(ESPACIO_S));
        if total > 0 {
            acciones = acciones.child(boton_aleatorio).child(boton_play);
        }

        let duracion_total: Duration = pistas.iter().map(|pista| pista.duracion).sum();
        let mut meta_partes = Vec::new();
        if total_albumes > 0 {
            meta_partes.push(plural(
                total_albumes,
                Clave::TituloAlbumSingular,
                Clave::CategoriaAlbumes,
            ));
        }
        if total > 0 {
            meta_partes.push(plural(total, Clave::PistaSingular, Clave::PistaPlural));
            meta_partes.push(duracion(duracion_total));
        }

        let mut titulo_artista = div().flex().flex_col().w_full();
        for linea in lineas {
            titulo_artista = titulo_artista.child(
                div()
                    .w_full()
                    .text_center()
                    .font_family(familia_titulo())
                    .text_size(px(TEXTO_TITULO))
                    .line_height(px(alto_titulo_h4()))
                    .font_weight(FontWeight::BOLD)
                    .text_color(color_texto)
                    .child(linea),
            );
        }
        let columna_izq = div()
            .flex()
            .flex_col()
            .items_center()
            .flex_shrink_0()
            .when(apilado, |el| el.w_full())
            .when(!apilado, |el| el.w(px(ancho_artista)))
            .gap(px(ESPACIO_M))
            .child(titulo_artista)
            .when(total > 0, |el| el.child(acciones))
            .when(!meta_partes.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .w_full()
                        .gap(px(ESPACIO_S / 2.0))
                        .text_size(px(TEXTO_S))
                        .font_family(familia_ui())
                        .text_color(color_tenue)
                        .children(meta_partes.into_iter().map(|parte| {
                            div().w_full().text_center().child(parte)
                        })),
                )
            });

        let mut columna_der = div()
            .flex()
            .flex_col()
            .when(apilado, |el| el.w_full())
            .when(!apilado, |el| {
                el.flex_1()
                    .min_w(px(0.0))
                    .max_w(px(crate::tema::ANCHO_MAX_LISTA_PISTAS))
            })
            .gap(px(ESPACIO_L));
        if !albumes_indices.is_empty() {
            let album_actual = self.cola.actual().map(|pista| pista.ruta.clone());
            let album_reproduciendo = self.reproduciendo;
            let album_hover = self.album_tarjeta_hover;
            let origen_cola_actual = self.origen_cola.clone();
            let albumes_favoritos = self.albumes_fijados();
            let modo_teclado_albumes = self.modo_teclado;
            let album_foco_accion = self.album_foco_accion;
            self.bounds_albumes_artista.borrow_mut().clear();
            let mut tarjetas = Vec::with_capacity(albumes_indices.len());
            for (posicion, indice_album) in albumes_indices.iter().copied().enumerate() {
                let Some(album) = self.coleccion.albums.get(indice_album).cloned() else {
                    continue;
                };
                let bounds_portada = Rc::new(Cell::new(Bounds::<Pixels>::default()));
                let bounds_click = bounds_portada.clone();
                let debil_album = debil.clone();
                let mut meta_album = Vec::new();
                if let Some(anio) = album.anio {
                    meta_album.push(anio.to_string());
                }
                if !album.pistas.is_empty() {
                    meta_album.push(plural(
                        album.pistas.len(),
                        Clave::PistaSingular,
                        Clave::PistaPlural,
                    ));
                }
                let meta_album = meta_album.join(" · ");
                let hovered = album_hover == Some(indice_album);
                let es_cursor = modo_teclado_albumes
                    && self.es_cursor(ZonaLista::ArtistaAlbumes, posicion);
                let boton_foco = if modo_teclado_albumes {
                    album_foco_accion
                        .filter(|(album, _)| *album == indice_album)
                        .map(|(_, boton)| boton)
                } else {
                    None
                };
                let mostrar_acciones = hovered || boton_foco.is_some();
                let es_favorito = albumes_favoritos.contains(&indice_album);
                let origen_album = OrigenCola::Album(
                    album
                        .pistas
                        .first()
                        .map(|pista| pista.ruta.clone())
                        .unwrap_or_default(),
                );
                let sonando_este =
                    album_actual.is_some() && origen_cola_actual == origen_album && album_reproduciendo;
                let mut boton_favorito = boton_redondo_tarjeta_album(if es_favorito {
                    RUTA_ICONO_FAVORITO_LLENO
                } else {
                    RUTA_ICONO_FAVORITOS
                })
                .id(SharedString::from(format!(
                    "artista-album-favorito-{indice_album}"
                )));
                let mut boton_reproducir = boton_redondo_reproducir_tarjeta(if sonando_este {
                    RUTA_ICONO_PAUSA
                } else {
                    RUTA_ICONO_PLAY
                })
                .id(SharedString::from(format!(
                    "artista-album-play-{indice_album}"
                )));
                if mostrar_acciones {
                    let debil_favorito = debil.clone();
                    boton_favorito = boton_favorito
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            debil_favorito
                                .update(cx, |this, cx| {
                                    this.alternar_favorito_album(indice_album, cx)
                                })
                                .ok();
                        });
                    if boton_foco == Some(BotonTarjetaAlbum::Favorito) {
                        boton_favorito = boton_favorito
                            .border_2()
                            .border_color(color(crate::tema::anillo_foco()));
                    }
                    let debil_play = debil.clone();
                    boton_reproducir = boton_reproducir
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            debil_play
                                .update(cx, |this, cx| {
                                    this.alternar_reproduccion_album(indice_album, cx)
                                })
                                .ok();
                        });
                    if boton_foco == Some(BotonTarjetaAlbum::Reproducir) {
                        boton_reproducir = boton_reproducir
                            .border_2()
                            .border_color(color(crate::tema::anillo_foco()));
                    }
                }
                let acciones_album = div()
                    .absolute()
                    .right(px(ESPACIO_S / 2.0))
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(ESPACIO_S / 2.0))
                    .child(boton_favorito)
                    .child(boton_reproducir)
                    .with_spring(
                        SharedString::from(format!("artista-album-acciones-{indice_album}")),
                        SpringAnimation::new(MUELLE_HOVER_ACCIONES_ALBUM)
                            .to(if mostrar_acciones { 1.0f32 } else { 0.0 })
                            .from(0.0)
                            .with_epsilon(0.01),
                        move |el, progreso| {
                            let progreso = progreso.clamp(0.0, 1.0);
                            el.top(px(ESPACIO_S / 2.0 * progreso))
                                .opacity(progreso)
                        },
                    );
                let es_destino_transicion = transicion.is_some()
                    && Some(indice_album) == album_caratula_artista;
                let portada_album = if es_destino_transicion {
                    portada(album.caratula.as_ref(), LADO_PORTADA, panel_alt_c).opacity(0.0)
                } else {
                    portada(album.caratula.as_ref(), LADO_PORTADA, panel_alt_c)
                };
                let mut cubierta = div()
                    .relative()
                    .child(portada_album)
                    .child(
                        {
                            let bounds_mapa = self.bounds_albumes_artista.clone();
                            canvas(
                                move |bounds, _, _| {
                                    bounds_portada.set(bounds);
                                    bounds_mapa.borrow_mut().insert(posicion, bounds);
                                },
                                |_, _, _, _| {},
                            )
                        }
                        .absolute()
                        .inset_0(),
                    )
                    .child(acciones_album);
                if es_destino_transicion
                    && transicion
                        .as_ref()
                        .is_some_and(|transicion| transicion.rect_destino.is_none())
                {
                    let entidad = cx.entity().downgrade();
                    let destino_artista = artista.to_string();
                    cubierta = cubierta.child(
                        canvas(
                            move |bounds, window, app| {
                                let entidad = entidad.clone();
                                let destino_artista = destino_artista.clone();
                                window.defer(app, move |_window, app| {
                                    entidad
                                        .update(app, |this, cx| {
                                            this.registrar_destino_caratula(
                                                DestinoTransicion::Artista(
                                                    destino_artista.clone(),
                                                ),
                                                bounds,
                                                cx,
                                            )
                                        })
                                        .ok();
                                });
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    );
                }
                let debil_hover = debil.clone();
                let tarjeta = div()
                    .id(SharedString::from(format!("artista-album-{indice_album}")))
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_S))
                    .w(px(LADO_PORTADA))
                    .on_hover(move |hoverado, _window, cx| {
                        debil_hover
                            .update(cx, |this, cx| {
                                let nuevo = if *hoverado {
                                    Some(indice_album)
                                } else if this.album_tarjeta_hover == Some(indice_album) {
                                    None
                                } else {
                                    this.album_tarjeta_hover
                                };
                                if this.album_tarjeta_hover != nuevo {
                                    this.album_tarjeta_hover = nuevo;
                                    cx.notify();
                                }
                            })
                            .ok();
                    })
                    .on_click(move |_, _, cx| {
                        let origen = bounds_click.get();
                        debil_album
                            .update(cx, |this, cx| {
                                this.abrir_album_animado(indice_album, origen, cx)
                            })
                            .ok();
                    })
                    .child(cubierta)
                    .child(
                        div()
                            .w_full()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(TEXTO_M))
                            .font_family(familia_ui())
                            .text_color(color_texto)
                            .child(album.titulo.clone()),
                    )
                    .when(!meta_album.is_empty(), |el| {
                        el.child(
                            div()
                                .w_full()
                                .text_size(px(TEXTO_S))
                                .font_family(familia_ui())
                                .text_color(color_tenue)
                                .child(meta_album),
                        )
                    })
                    .when(es_cursor, |el| el.child(anillo_cursor(acento)));
                tarjetas.push(tarjeta.into_any_element());
            }
            columna_der = columna_der.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_M))
                    .w_full()
                    .child(titulo_seccion_artista(
                        cadena(Clave::CategoriaAlbumes),
                        acento,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(ESPACIO_L))
                            .children(tarjetas),
                    ),
            );
        }

        let handle = self.scroll_unificado.clone();
        let ambito = Ambito::Artista(artista.to_string());
        let modo_seleccion = self.hay_seleccion(&ambito);
        let actual = self.cola.actual().map(|pista| pista.ruta.clone());
        let reproduciendo = self.reproduciendo;
        let fila_hover = self.fila_hover;
        let pistas_arc = Arc::new(pistas);
        let orden_visibles: Vec<PathBuf> = pistas_arc
            .iter()
            .map(|pista| pista.ruta.clone())
            .collect();
        let orden_visibles = Arc::new(orden_visibles);
        let debil_filas = debil.clone();
        let artista_filas = Arc::new(artista.to_string());

        let mut filas: Vec<AnyElement> = Vec::with_capacity(total);
        for indice in 0..total {
            let pista = &pistas_arc[indice];
            let ruta = pista.ruta.clone();
            let titulo_pista = pista.titulo.clone();
            let album_nombre = pista.album.clone();
            let dur = duracion(pista.duracion);
            let es_actual = actual.as_deref() == Some(ruta.as_path());
            let es_favorito = self.es_favorito(&ruta);
            let seleccionada = modo_seleccion && self.esta_seleccionada(&ambito, &ruta);
            let es_cursor = self.es_cursor(ZonaLista::ArtistaCanciones, indice);
            let es_hover = fila_hover == Some((ZonaLista::ArtistaCanciones, indice));
            let celda_cursor = self.bounds_fila_cursor.clone();

            let ruta_click = ruta.clone();
            let ambito_click = ambito.clone();
            let orden_click = orden_visibles.clone();
            let artista_click = artista_filas.clone();
            let debil_click = debil_filas.clone();
            let ruta_menu = ruta.clone();
            let titulo_menu = titulo_pista.clone();
            let ambito_menu = ambito.clone();
            let debil_menu = debil_filas.clone();
            let debil_hover = debil_filas.clone();

            let id_fila = SharedString::from(format!("artista-pista-{indice}"));
            let mut fila = div()
                .group(id_fila.clone())
                .id(id_fila.clone())
                .relative()
                .flex()
                .flex_shrink_0()
                .items_center()
                .w_full()
                .h(px(ALTO_FILA_LISTA))
                .px(px(ESPACIO_M))
                .gap(px(ESPACIO_M))
                .child(resalte_fila(
                    id_fila,
                    hover_fila,
                    seleccionada || es_cursor,
                ))
                .child(numero_fila(indice + 1, color_numero));
            if modo_seleccion {
                fila = fila.child(casilla_seleccion(seleccionada, acento, color_tenue));
            }
            if es_favorito {
                fila = fila.child(estrella(acento));
            }
            fila = fila
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(titulo_fila(
                            titulo_pista,
                            es_actual,
                            color_texto,
                            acento,
                            sobre_acento,
                        )),
                )
                .child(
                    div()
                        .max_w(px(ANCHO_ALBUM_ARTISTA))
                        .truncate()
                        .text_size(px(TEXTO_S))
                        .text_color(color_tenue)
                        .child(album_nombre),
                )
                .children(indicador_o_reproducir(
                    es_actual,
                    reproduciendo,
                    es_cursor || es_hover,
                    acento,
                ))
                .child(duracion_fila(dur, color_tenue));
            if es_cursor {
                fila = fila.child(marca_cursor_fila(
                    celda_cursor,
                    ZonaLista::ArtistaCanciones,
                    indice,
                ));
            }
            fila = fila
                .on_click(move |evento, window, cx| {
                    debil_click
                        .update(cx, |this, cx| {
                            if this.clic_seleccion(
                                &ambito_click,
                                &ruta_click,
                                &orden_click,
                                evento.modifiers().shift,
                                cx,
                            ) {
                                return;
                            }
                            this.activar_pista_o_abrir(
                                &ruta_click,
                                window,
                                cx,
                                |this, cx| {
                                    this.reproducir_cancion_artista(
                                        artista_click.as_str(),
                                        indice,
                                        cx,
                                    );
                                },
                            );
                            cx.notify();
                        })
                        .ok();
                })
                .on_mouse_down(MouseButton::Right, move |evento, _window, cx| {
                    debil_menu
                        .update(cx, |this, cx| {
                            if this.hay_seleccion(&ambito_menu) {
                                this.abrir_menu_seleccion(evento.position, cx);
                            } else {
                                this.abrir_menu_cancion(
                                    ruta_menu.clone(),
                                    titulo_menu.clone(),
                                    crate::ui::menus::OrigenCancion::General,
                                    None,
                                    None,
                                    None,
                                    evento.position,
                                    cx,
                                );
                            }
                        })
                        .ok();
                    cx.stop_propagation();
                })
                .on_hover(move |dentro, _window, cx| {
                    debil_hover
                        .update(cx, |this, cx| {
                            this.fijar_hover_fila(
                                ZonaLista::ArtistaCanciones,
                                indice,
                                *dentro,
                                cx,
                            )
                        })
                        .ok();
                });
            filas.push(fila.into_any_element());
        }

        let mensaje_vacio = (
            cadena(Clave::ComunSinCanciones),
            Some(cadena(Clave::ArtistaSinCancionesDetalle)),
        );
        let seccion_canciones = if total == 0 {
            div()
                .flex()
                .flex_col()
                .gap(px(ESPACIO_M))
                .w_full()
                .child(titulo_seccion_artista(
                    cadena(Clave::TituloPistaPlural),
                    acento,
                ))
                .child(estado_detalle_vacio(
                    mensaje_vacio.0,
                    mensaje_vacio.1,
                    color_tenue,
                ))
        } else {
            let mut lista_pistas = div().flex().flex_col().w_full().flex_shrink_0();
            for fila in filas {
                lista_pistas = lista_pistas.child(fila);
            }
            div()
                .flex()
                .flex_col()
                .gap(px(ESPACIO_M))
                .w_full()
                .child(titulo_seccion_artista(
                    cadena(Clave::TituloPistaPlural),
                    acento,
                ))
                .child(lista_pistas)
        };
        columna_der = columna_der.child(seccion_canciones);

        self.cache_caratulas
            .update(cx, |cache, _| cache.marcar_visibles(&caratulas_visibles));
        let contenido = div()
            .flex()
            .justify_center()
            .gap(px(ESPACIO_L))
            .w_full()
            .when(apilado, |el| {
                el.flex_col()
                    .items_center()
                    .max_w(px(ANCHO_MAX_LISTA_PISTAS + 2.0 * ESPACIO_L))
            })
            .when(!apilado, |el| {
                el.flex_row()
                    .items_start()
                    .max_w(px(
                        crate::tema::ANCHO_MAX_LISTA_PISTAS + 240.0 + ESPACIO_L,
                    ))
            })
            .px(px(ESPACIO_L))
            .pt(px(ESPACIO_L))
            .child(columna_izq)
            .child(columna_der);
        let mut scroll = div()
            .id("artista-scroll")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&handle)
            .child(div().h(px(ALTO_BARRA_TITULO)).flex_shrink_0())
            .child(
                div()
                    .flex()
                    .justify_center()
                    .w_full()
                    .flex_shrink_0()
                    .child(contenido),
            );
        let alto_barra = espacio_barra_play(self.factor_seek.get());
        scroll = scroll.child(div().h(px(alto_barra)).flex_shrink_0());

        let offset = handle.offset();
        let sombra_sup = offset.y < gpui::px(-0.5);
        let entidad = cx.entity().downgrade();
        let handle_obs = handle.clone();
        let handle_rueda = handle.clone();
        let handle_barra = handle.clone();
        let radio_tarjeta = crate::tema::ajustar_a_dispositivo(
            crate::tema::RADIO_TARJETA,
            window.scale_factor() * crate::tema::escala_ui(),
        );
        let bounds_capa = self.bounds_detalle.clone();
        let mut capa = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .bg(fondo_pagina)
            .rounded_tl(px(radio_tarjeta))
            .rounded_bl(px(radio_tarjeta))
            .text_color(color_texto)
            .child(
                canvas(
                    move |bounds, _, _| bounds_capa.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(scroll)
            .child(observador_scroll_detalle(entidad, handle_obs))
            .child(sombra_superior_bajo_barra(
                "detalle-artista-sup",
                fondo_pagina,
                sombra_sup,
            ))
            .child(RuedaSuave::nueva("rueda_detalle_artista", handle_rueda).respetar_bloqueo())
            .child(
                BarraScroll::vertical_con_acento("barra_detalle_artista", handle_barra, acento)
                    .respetar_bloqueo()
                    .con_inset_superior(ALTO_BARRA_TITULO)
                    .con_inset_inferior(alto_barra),
            );
        if let Some(transicion) = transicion
            && let Some(animada) = capa_vuelo_caratula(
                &transicion,
                self.bounds_detalle.get(),
                self.ancho_lateral,
                caratula_artista.as_ref(),
                panel_alt_c,
                acento,
                true,
            )
        {
            capa = capa.child(animada);
        }
        capa.into_any_element()
    }
}

pub(super) fn capa_vuelo_caratula(
    transicion: &TransicionCaratula,
    capa_rect: Bounds<Pixels>,
    ancho_lateral: f32,
    caratula: Option<&PathBuf>,
    fondo: Hsla,
    acento: Hsla,
    circular: bool,
) -> Option<AnyElement> {
    let destino = transicion.rect_destino?;
    let origen = transicion.origen;
    // Coordenadas relativas al origen real de la vista (la tarjeta tiene 1 px
    // de borde izquierdo): restar solo `ancho_lateral` dejaba la portada
    // animada 1 px desplazada al aterrizar.
    let base_x = if f32::from(capa_rect.size.width) > 0.5 {
        f32::from(capa_rect.origin.x)
    } else {
        crate::tema::escalar(ancho_lateral)
    };
    let base_y = if f32::from(capa_rect.size.height) > 0.5 {
        f32::from(capa_rect.origin.y)
    } else {
        0.0
    };
    let x0 = f32::from(origen.origin.x) - base_x;
    let y0 = f32::from(origen.origin.y) - base_y;
    let x1 = f32::from(destino.origin.x) - base_x;
    let y1 = f32::from(destino.origin.y) - base_y;
    let w0 = f32::from(origen.size.width);
    let h0 = f32::from(origen.size.height);
    let w1 = f32::from(destino.size.width);
    let h1 = f32::from(destino.size.height);
    let generacion = transicion.generacion;
    if circular {
        // El círculo de la rejilla de artistas aterriza en la portada cuadrada
        // del álbum del artista: el radio pasa de círculo a `RADIO_PORTADA`.
        let radio_inicio = w0 / 2.0;
        let radio_final = w1 * (RADIO_PORTADA / LADO_PORTADA);
        let imagen: AnyElement = match caratula {
            Some(ruta) => gpui::img(ruta.clone())
                .size_full()
                .object_fit(gpui::ObjectFit::Cover)
                .with_animation(
                    SharedString::from(format!("caratula_vuelo_forma_{generacion}")),
                    Animation::new(Duration::from_millis(MS_ABRIR_CARATULA))
                        .with_easing(ease_out_quint()),
                    move |el, progreso| {
                        let radio = radio_inicio + (radio_final - radio_inicio) * progreso;
                        el.rounded(gpui::px(radio))
                    },
                )
                .into_any_element(),
            None => div().size_full().rounded_full().bg(fondo).into_any_element(),
        };
        let animada = div()
            .absolute()
            .left(gpui::px(x0))
            .top(gpui::px(y0))
            .w(gpui::px(w0))
            .h(gpui::px(h0))
            .overflow_hidden()
            .child(imagen)
            .with_animation(
                SharedString::from(format!("caratula_vuelo_{generacion}")),
                Animation::new(Duration::from_millis(MS_ABRIR_CARATULA))
                    .with_easing(ease_out_quint()),
                move |el, progreso| {
                    let x = x0 + (x1 - x0) * progreso;
                    let y = y0 + (y1 - y0) * progreso;
                    let w = w0 + (w1 - w0) * progreso;
                    let h = h0 + (h1 - h0) * progreso;
                    let radio = radio_inicio + (radio_final - radio_inicio) * progreso;
                    el.left(gpui::px(x))
                        .top(gpui::px(y))
                        .w(gpui::px(w))
                        .h(gpui::px(h))
                        .rounded(gpui::px(radio))
                },
            );
        return Some(animada.into_any_element());
    }
    let contenido: AnyElement = match caratula {
        Some(ruta) => gpui::img(ruta.clone())
            .size_full()
            .rounded(px(6.0))
            .object_fit(gpui::ObjectFit::Cover)
            .with_fallback(move || crate::ui::caratulas::icono_curvas(187.0))
            .into_any_element(),
        None => crate::ui::caratulas::icono_curvas(187.0),
    };
    let marco = div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .rounded(px(6.0))
        .bg(fondo)
        .child(contenido);
    let portada = div().relative().size_full().child(marco).child(
        div()
            .absolute()
            .inset(px(-2.0))
            .rounded(px(8.0))
            .border_2()
            .border_color(acento),
    );
    let animada = div()
        .absolute()
        .left(gpui::px(x0))
        .top(gpui::px(y0))
        .w(gpui::px(w0))
        .h(gpui::px(h0))
        .child(portada)
        .with_animation(
            SharedString::from(format!("caratula_vuelo_{generacion}")),
            Animation::new(Duration::from_millis(MS_ABRIR_CARATULA))
                .with_easing(ease_out_quint()),
            move |el, progreso| {
                let x = x0 + (x1 - x0) * progreso;
                let y = y0 + (y1 - y0) * progreso;
                el.left(gpui::px(x))
                    .top(gpui::px(y))
                    .w(gpui::px(w0 + (w1 - w0) * progreso))
                    .h(gpui::px(h0 + (h1 - h0) * progreso))
            },
        );
    Some(animada.into_any_element())
}

/// Vuelo del nombre de una lista sin carátula desde la tarjeta hasta el título
/// de su página.
pub(super) fn capa_vuelo_titulo(
    transicion: &TransicionCaratula,
    capa_rect: Bounds<Pixels>,
    ancho_lateral: f32,
    nombre: &str,
    color_texto: Hsla,
) -> Option<AnyElement> {
    let destino = transicion.rect_destino?;
    let origen = transicion.origen;
    let base_x = if f32::from(capa_rect.size.width) > 0.5 {
        f32::from(capa_rect.origin.x)
    } else {
        crate::tema::escalar(ancho_lateral)
    };
    let base_y = if f32::from(capa_rect.size.height) > 0.5 {
        f32::from(capa_rect.origin.y)
    } else {
        0.0
    };
    let x0 = f32::from(origen.origin.x) - base_x;
    let y0 = f32::from(origen.origin.y) - base_y;
    let x1 = f32::from(destino.origin.x) - base_x;
    let y1 = f32::from(destino.origin.y) - base_y;
    let w0 = f32::from(origen.size.width);
    let h0 = f32::from(origen.size.height);
    let w1 = f32::from(destino.size.width);
    let h1 = f32::from(destino.size.height);
    let generacion = transicion.generacion;
    let tamano_inicio = TEXTO_NOMBRE_ARTISTA;
    let tamano_final = TEXTO_TITULO;
    let alto_final = alto_titulo_h4();
    let nombre = nombre.to_string();
    let animada = div()
        .absolute()
        .left(gpui::px(x0))
        .top(gpui::px(y0))
        .w(gpui::px(w0))
        .h(gpui::px(h0))
        .overflow_hidden()
        .font_family(familia_titulo())
        .font_weight(FontWeight::BOLD)
        .text_color(color_texto)
        .text_size(px(tamano_inicio))
        .line_height(px(alto_final * (tamano_inicio / tamano_final)))
        .child(
            div()
                .w_full()
                .text_center()
                .child(nombre),
        )
        .with_animation(
            SharedString::from(format!("titulo_vuelo_{generacion}")),
            Animation::new(Duration::from_millis(MS_ABRIR_CARATULA))
                .with_easing(ease_out_quint()),
            move |el, progreso| {
                let x = x0 + (x1 - x0) * progreso;
                let y = y0 + (y1 - y0) * progreso;
                let w = w0 + (w1 - w0) * progreso;
                let h = h0 + (h1 - h0) * progreso;
                let tamano = tamano_inicio + (tamano_final - tamano_inicio) * progreso;
                el.left(gpui::px(x))
                    .top(gpui::px(y))
                    .w(gpui::px(w))
                    .h(gpui::px(h))
                    .text_size(px(tamano))
                    .line_height(px(alto_final * (tamano / tamano_final)))
            },
        );
    Some(animada.into_any_element())
}

/// Medidas de la página de artista según el ancho disponible.
pub(crate) struct LayoutArtista {
    pub(crate) ancho_artista: f32,
    pub(crate) ancho_albumes: f32,
    pub(crate) columnas_album: usize,
    pub(crate) apilado: bool,
}

impl Raiz {
    pub(crate) fn layout_artista(&self, window: &Window) -> LayoutArtista {
        let ancho_contenido =
            (a_diseno(f32::from(window.viewport_size().width)) - self.ancho_lateral).max(1.0);
        let ancho_util = (ancho_contenido - 2.0 * ESPACIO_L).max(1.0);
        let ancho_artista = (ancho_util * 0.30).clamp(180.0, 260.0);
        let ancho_detalle = ancho_contenido.min(ANCHO_MAX_LISTA_PISTAS + 240.0 + ESPACIO_L);
        let ancho_interior = (ancho_detalle - 2.0 * ESPACIO_L).max(1.0);
        let ancho_albumes_lado = (ancho_interior - ancho_artista - ESPACIO_L)
            .clamp(LADO_PORTADA, ANCHO_MAX_LISTA_PISTAS);
        let columnas_lado =
            (((ancho_albumes_lado + ESPACIO_L) / (LADO_PORTADA + ESPACIO_L)).floor() as usize)
                .max(1);
        let apilado = columnas_lado < 3;
        let ancho_albumes = if apilado {
            (ancho_contenido.min(ANCHO_MAX_LISTA_PISTAS + 2.0 * ESPACIO_L) - 2.0 * ESPACIO_L)
                .clamp(LADO_PORTADA, ANCHO_MAX_LISTA_PISTAS)
        } else {
            ancho_albumes_lado
        };
        let columnas_album = (((ancho_albumes + ESPACIO_L) / (LADO_PORTADA + ESPACIO_L)).floor()
            as usize)
            .max(1);
        LayoutArtista {
            ancho_artista,
            ancho_albumes,
            columnas_album,
            apilado,
        }
    }
}

fn titulo_seccion_artista(texto: &'static str, color_texto: Hsla) -> Div {
    div()
        .font_family(familia_titulo())
        .text_size(px(TEXTO_L))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color_texto)
        .child(texto)
}

/// Marca invisible que guarda el rectángulo de la fila del cursor para anclar
/// el menú contextual de teclado.
fn marca_cursor_fila(
    celda: std::rc::Rc<std::cell::Cell<Option<(ZonaLista, usize, gpui::Point<Pixels>)>>>,
    zona: ZonaLista,
    indice: usize,
) -> AnyElement {
    canvas(
        move |bounds, _, _| {
            celda.set(Some((zona, indice, bounds.origin)));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

fn estado_detalle_vacio(
    mensaje: &'static str,
    ayuda: Option<&'static str>,
    color_tenue: Hsla,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .py(px(ESPACIO_L))
        .gap(px(ESPACIO_S))
        .child(
            div()
                .text_size(px(TEXTO_M))
                .text_color(color_tenue)
                .child(mensaje),
        )
        .when_some(ayuda, |el, ayuda| {
            el.child(
                div()
                    .text_size(px(TEXTO_S))
                    .text_color(color_tenue)
                    .child(ayuda),
            )
        })
        .into_any_element()
}

