//! Vistas del shell GPUI por categoría: álbumes, artistas, canciones,
//! favoritos, listas y cola (fase 4, bloques B–D).

use crate::tema::{TEXTO_S, TEXTO_M, TEXTO_L};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnimationExt as _, AnyElement, BoxShadow, Bounds, Context, CursorStyle, Div, FocusHandle,
    Hsla, IntoElement, MouseButton, ParentElement, Pixels, Render, SharedString, Styled, Window,
    canvas, div, point, px, svg,
};
use gpui::prelude::*;

use crate::ajustes::CategoriaColeccion;
use crate::coleccion::models::Pista;
use crate::comps::controles::{BotonRetro, ColoresBoton, TamanoBoton};
use crate::comps::interaccion::Marquesina;
use crate::comps::scroll::{
    BarraScroll, RuedaSuave, lista_virtual, lista_virtual_con_tope, sombra_inferior,
    sombra_superior_bajo_barra,
};
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, LADO_ICONO, LADO_ICONO_COMPACTO, TOLERANCIA_FIN_SCROLL, familia_ui,
    sombra_resplandor_album,
};
use crate::tema::{ANCHO_MAX_LISTA_PISTAS, borde, panel_alt, texto_tenue};
use crate::ui::caratulas::portada;
use crate::ui::indicador::{
    casilla_seleccion, duracion_fila, estrella, indicador_o_reproducir, marca_cursor_fila,
    numero_fila, resalte_fila, titulo_fila,
};
use crate::ui::menus::OrigenCancionGpui;
use crate::ui::raiz::{
    ArrastreFilaGpui, EstadoCarga, Raiz, TipoArrastreFila, VistaGpui,
};
use crate::ui::seleccion::{AmbitoGpui, ZonaLista};
use crate::ui::tema::color;
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::play::cola::Cola;
use crate::recursos::{
    RUTA_ICONO_ARRASTRAR, RUTA_ICONO_BORRAR_LETRAS, RUTA_ICONO_EDITAR,
    RUTA_ICONO_GUARDAR, RUTA_ICONO_IMPORTAR, RUTA_ICONO_LISTA_REP, RUTA_ICONO_MAS,
    RUTA_ICONO_MEZCLAR,
};
use crate::sesion::OrigenCola;
use crate::tema::LADO_PORTADA;
use crate::utils::formatear::{duracion, plural};

const ALTO_TARJETA_ALBUM: f32 = LADO_PORTADA + 42.0;
/// Hueco reducido entre el título y el artista de la tarjeta de álbum.
const GAP_TITULO_ARTISTA_ALBUM: f32 = 2.0;
const ALTO_FILA_ALBUM: f32 = ALTO_TARJETA_ALBUM + ESPACIO_L;
const SEPARACION_GRILLA: f32 = ESPACIO_L;
const MARGEN_GRILLA: f32 = ESPACIO_L;
const ALTO_FILA_LISTA: f32 = 52.0;
const ANCHO_MIN_TARJETA: f32 = 200.0;
const ALTO_TARJETA_ARTISTA: f32 = 56.0;
const SEPARACION_ARTISTAS: f32 = ESPACIO_L;
const MARGEN_ARTISTAS: f32 = ESPACIO_L;
const ANCHO_ARTISTA_CANCION: f32 = 200.0;
const ANCHO_ASA: f32 = 18.0;

impl Raiz {
    pub(crate) fn render_vista(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.ajustar_cursor_valido();
        let en_rejilla_albumes = matches!(&self.vista, VistaGpui::Principal)
            && self.categoria == CategoriaColeccion::Albumes;
        if !en_rejilla_albumes {
            self.olvidar_fundido_rejilla_albumes();
        }
        let vista = self.vista.clone();
        match vista {
            VistaGpui::Album(indice) => {
                let paleta = self.paleta_interfaz(cx);
                self.render_album(indice, paleta, window, cx)
            }
            VistaGpui::Artista(artista) => {
                let paleta = self.paleta_interfaz(cx);
                self.render_artista(&artista, paleta, window, cx)
            }
            VistaGpui::Lista(id) => {
                let paleta = self.paleta_interfaz(cx);
                self.render_lista_pagina(id, paleta, window, cx)
            }
            VistaGpui::Principal => {
                let paleta = self.paleta_interfaz(cx);
                let fondo_pagina = if self.pagina_con_paleta_adaptada()
                    && self.ajustes.usa_fondos_color()
                {
                    paleta.fondo
                } else {
                    crate::tema::fondo()
                };
                let contenido = match self.categoria {
                    CategoriaColeccion::Albumes => self.render_albumes(paleta, window, cx),
                    CategoriaColeccion::Canciones => self.render_canciones(paleta, window, cx),
                    CategoriaColeccion::Artistas => self.render_artistas(paleta, window, cx),
                    CategoriaColeccion::Favoritos => self.render_favoritos(paleta, window, cx),
                    CategoriaColeccion::Listas => self.render_listas(paleta, window, cx),
                    CategoriaColeccion::ColaActual => self.render_cola(paleta, window, cx),
                };
                let sin_cabecera = self.vista_sin_cabecera();
                let radio_tarjeta = crate::tema::ajustar_a_dispositivo(
                    crate::tema::RADIO_TARJETA,
                    window.scale_factor(),
                );
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .bg(color(fondo_pagina))
                    .rounded_tl(px(radio_tarjeta))
                    .rounded_bl(px(radio_tarjeta))
                    .when(!sin_cabecera, |el| el.pt(px(ALTO_BARRA_TITULO)))
                    .child(contenido)
                    .into_any_element()
            }
        }
    }

    /// Reproduce una pista del detalle de álbum respetando la búsqueda activa.
    pub(crate) fn reproducir_pista_album(
        &mut self,
        album_indice: usize,
        pista_indice: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(album) = self.coleccion.albums.get(album_indice).cloned() else {
            return;
        };
        if !self.busqueda_activa() {
            self.reproducir_pista(album_indice, pista_indice, cx);
            return;
        }
        let indices = self.indices_pistas_album(&album);
        let Some(posicion) = indices.iter().position(|i| *i == pista_indice) else {
            return;
        };
        let pistas: Vec<Pista> = indices
            .iter()
            .filter_map(|i| album.pistas.get(*i).cloned())
            .collect();
        if pistas.is_empty() {
            return;
        }
        self.salir_cola_temporal_gpui();
        self.origen_cola = OrigenCola::Busqueda;
        self.cola = Cola::nueva(pistas);
        self.cola.ir_a(posicion);
        self.reproducir_cola_actual(cx);
    }

    // -----------------------------------------------------------------
    // Álbumes (4.7)
    // -----------------------------------------------------------------

    fn render_albumes(
        &mut self,
        paleta: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.estado {
            EstadoCarga::Escaneando => {
                if self.coleccion.albums.is_empty() {
                    self.olvidar_fundido_rejilla_albumes();
                    return estado_vacio(self.texto_escaneo(), None);
                }
            }
            EstadoCarga::Vacio => {
                self.olvidar_fundido_rejilla_albumes();
                return estado_vacio(cadena(Clave::AlbumesSinMusica), None);
            }
            EstadoCarga::Listo => {}
        }
        let indices = self.indices_visibles();
        if indices.is_empty() {
            self.olvidar_fundido_rejilla_albumes();
            if self.estado == EstadoCarga::Escaneando {
                return estado_vacio(self.texto_escaneo(), None);
            }
            let (mensaje, ayuda) = if self.busqueda_activa() {
                (
                    cadena(Clave::ComunSinResultados),
                    Some(cadena(Clave::AlbumesSinResultadosDetalle)),
                )
            } else {
                (
                    cadena(Clave::AlbumesVacios),
                    Some(cadena(Clave::AlbumesVaciosDetalle)),
                )
            };
            return estado_vacio(mensaje, ayuda);
        }

        self.sincronizar_resplandor(cx);
        let acento = color(paleta.acento);
        let resplandor = self.resplandor_album;
        let reproduciendo = self.reproduciendo;
        let hover_actual = self.album_tarjeta_hover;
        let cursor_grid = self.cursor_lista.clone();
        let modo_teclado_grid = self.modo_teclado;

        let ancho_contenido =
            (f32::from(window.viewport_size().width) - self.ancho_lateral).max(1.0);
        let ancho = (ancho_contenido - 2.0 * MARGEN_GRILLA).max(LADO_PORTADA);
        let columnas_deseadas = (((ancho + SEPARACION_GRILLA)
            / (LADO_PORTADA + SEPARACION_GRILLA))
            .floor() as usize)
            .max(1);
        let (columnas, opacidad_rejilla, interactiva) =
            self.preparar_fundido_rejilla_albumes(columnas_deseadas, cx);
        let filas = indices.len().div_ceil(columnas);
        let ancho_fila = columnas as f32 * LADO_PORTADA
            + columnas.saturating_sub(1) as f32 * SEPARACION_GRILLA;
        let pista_actual = self.cola.actual().map(|pista| pista.ruta.clone());
        let debil = cx.entity().downgrade();
        let fondo_pagina = color(paleta.fondo);

        let debil_filas = debil.clone();
        let indices_filas = indices.clone();
        let lista = lista_virtual_con_tope(
            "gpui-albumes",
            filas,
            &self.handle_albumes,
            ALTO_BARRA_TITULO + MARGEN_GRILLA,
            acento,
            fondo_pagina,
            move |rango, _, cx| {
                let Some(entidad) = debil_filas.upgrade() else {
                    return Vec::new();
                };
                let raiz = entidad.read(cx);
                rango
                    .map(|fila| {
                        let inicio = fila * columnas;
                        let fin = (inicio + columnas).min(indices_filas.len());
                        let mut celdas = Vec::with_capacity(fin.saturating_sub(inicio));
                        for posicion in inicio..fin {
                            let indice = indices_filas[posicion];
                            let album = &raiz.coleccion.albums[indice];
                            let titulo = album.titulo.clone();
                            let artista = artista_visible(&album.artista).to_string();
                            let caratula = album.caratula.clone();
                            let debil_click = debil_filas.clone();
                            let debil_hover = debil_filas.clone();
                            let actual = pista_actual
                                .as_ref()
                                .is_some_and(|ruta| album.pistas.iter().any(|p| p.ruta == *ruta));
                            let es_cursor = modo_teclado_grid
                                && cursor_grid.as_ref().is_some_and(|cursor| {
                                    cursor.zona == ZonaLista::Albumes
                                        && cursor.indice == posicion
                                });
                            let hovered = hover_actual == Some(indice);
                            let bounds_portada =
                                Rc::new(Cell::new(Bounds::<Pixels>::default()));
                            let bounds_click = bounds_portada.clone();

                            let mut fondo_actual: Option<AnyElement> = None;
                            if actual {
                                let fondo = div()
                                    .absolute()
                                    .inset(px(-8.0))
                                    .rounded(px(6.0))
                                    .bg(color(panel_alt()));
                                fondo_actual = Some(fondo.into_any_element());
                            }

                            let cover = portada(
                                caratula.as_ref(),
                                LADO_PORTADA,
                                color(panel_alt()),
                            );
                            let mut portada_el = div().relative().child(cover);
                            if actual && resplandor > 0.01 {
                                portada_el = portada_el
                                    .rounded(px(6.0))
                                    .shadow(sombra_resplandor_album(acento, resplandor));
                            }
                            if actual {
                                let opacidad = if reproduciendo { 1.0 } else { 0.5 };
                                portada_el = portada_el.child(
                                    div()
                                        .absolute()
                                        .inset(px(-2.0))
                                        .rounded(px(8.0))
                                        .border_2()
                                        .border_color(acento)
                                        .opacity(opacidad),
                                );
                            }
                            // Captura el rectángulo de la portada para el vuelo
                            // al detalle (4.8).
                            let celda_portada = bounds_click.clone();
                            portada_el = portada_el.child(
                                canvas(
                                    move |bounds, _, _| celda_portada.set(bounds),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            );

                            let titulo_color = if actual {
                                acento
                            } else {
                                color(paleta.texto)
                            };
                            let titulo_el = Marquesina::nueva(titulo, titulo_color)
                                .ancho(LADO_PORTADA)
                                .titulo()
                                .activar(hovered);
                            let artista_el = Marquesina::nueva(
                                artista,
                                color(paleta.texto_tenue),
                            )
                            .tamano(TEXTO_S)
                            .ancho(LADO_PORTADA)
                            .activar(hovered);

                            let mut tarjeta_el = div()
                                .id(SharedString::from(format!("album-tarjeta-{indice}")))
                                .relative()
                                .flex()
                                .flex_col()
                                .w(px(LADO_PORTADA))
                                .gap(px(ESPACIO_S));
                            if let Some(fondo) = fondo_actual {
                                tarjeta_el = tarjeta_el.child(fondo);
                            }
                            tarjeta_el = tarjeta_el
                                .child(portada_el)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(GAP_TITULO_ARTISTA_ALBUM))
                                        .w_full()
                                        .min_w(px(0.0))
                                        .child(div().w_full().min_w(px(0.0)).child(titulo_el))
                                        .child(div().w_full().min_w(px(0.0)).child(artista_el)),
                                )
                                .on_hover(move |hoverado, _window, cx| {
                                    debil_hover
                                        .update(cx, |this, cx| {
                                            let nuevo = if *hoverado {
                                                Some(indice)
                                            } else if this.album_tarjeta_hover == Some(indice)
                                            {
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
                                .on_click(move |_, _window, cx| {
                                    if !interactiva {
                                        return;
                                    }
                                    debil_click
                                        .update(cx, |this, cx| {
                                            let origen = bounds_click.get();
                                            this.abrir_album_animado(indice, origen, cx);
                                        })
                                        .ok();
                                });
                            if es_cursor {
                                tarjeta_el = tarjeta_el.child(anillo_cursor(acento));
                            }
                            celdas.push(tarjeta_el.into_any_element());
                        }
                        div()
                            .h(px(ALTO_FILA_ALBUM))
                            .w_full()
                            .px(px(MARGEN_GRILLA))
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .flex()
                                    .gap(px(SEPARACION_GRILLA))
                                    .w(px(ancho_fila))
                                    .h(px(ALTO_TARJETA_ALBUM))
                                    .children(celdas),
                            )
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            },
        );
        lista.opacity(opacidad_rejilla).into_any_element()
    }

    // -----------------------------------------------------------------
    // Artistas (4.11)
    // -----------------------------------------------------------------

    fn render_artistas(
        &mut self,
        paleta: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.estado {
            EstadoCarga::Escaneando => {
                return estado_vacio(self.texto_escaneo(), None);
            }
            EstadoCarga::Vacio => {
                return estado_vacio(cadena(Clave::AlbumesSinMusica), None);
            }
            EstadoCarga::Listo => {}
        }
        let artistas = self.artistas_visibles();
        if artistas.is_empty() {
            let (mensaje, ayuda) = if self.busqueda_activa() {
                (cadena(Clave::ArtistasSinResultadosDetalle), None)
            } else {
                (cadena(Clave::ArtistasVacios), None)
            };
            return estado_vacio(mensaje, ayuda);
        }
        let acento = color(paleta.acento);
        let total = artistas.len();
        let ancho_contenido =
            (f32::from(window.viewport_size().width) - self.ancho_lateral).max(1.0);
        let ancho = (ancho_contenido - 2.0 * MARGEN_ARTISTAS)
            .max(ANCHO_MIN_TARJETA)
            .min(ANCHO_MAX_LISTA_PISTAS);
        let columnas = if ancho_contenido < 600.0 { 2 } else { 3 };
        let filas = total.div_ceil(columnas);
        let ancho_tarjeta =
            (ancho - columnas.saturating_sub(1) as f32 * SEPARACION_ARTISTAS) / columnas as f32;
        let artistas: Arc<Vec<(String, usize)>> = Arc::new((*artistas).clone());
        let debil = cx.entity().downgrade();
        // Como en `main`: las tarjetas de artistas usan las superficies neutras
        // del tema, no las de la carátula o la pista en curso.
        let fondo_pagina = color(crate::tema::fondo());
        let panel_tarjeta = color(crate::tema::panel());
        let panel_tarjeta_hover = color(crate::tema::panel_alt());
        let texto_tarjeta = color(crate::tema::texto());
        let texto_tarjeta_tenue = color(crate::tema::texto_tenue());
        let cursor = self.cursor_lista.clone();
        let modo_teclado = self.modo_teclado;

        let debil_filas = debil.clone();
        let artistas_filas = artistas.clone();
        let lista = lista_virtual_con_tope(
            "gpui-artistas",
            filas,
            &self.handle_artistas,
            ALTO_BARRA_TITULO,
            acento,
            fondo_pagina,
            move |rango, _, _| {
                rango
                    .map(|fila| {
                        let inicio = fila * columnas;
                        let fin = (inicio + columnas).min(artistas_filas.len());
                        let mut celdas = Vec::with_capacity(fin.saturating_sub(inicio));
                        for posicion in inicio..fin {
                            let (nombre, cantidad) = artistas_filas[posicion].clone();
                            let debil = debil_filas.clone();
                            let visible = artista_visible(&nombre).to_string();
                            let nombre_click = nombre.clone();
                            let es_cursor = modo_teclado
                                && cursor.as_ref().is_some_and(|c| {
                                c.zona == ZonaLista::Artistas && c.indice == posicion
                            });
                            let mut tarjeta = div()
                                .id(SharedString::from(format!("artista-tarjeta-{posicion}")))
                                .relative()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(ESPACIO_S))
                                .w(px(ancho_tarjeta))
                                .h(px(ALTO_TARJETA_ARTISTA))
                                .px(px(ESPACIO_M))
                                .rounded(px(6.0))
                                .bg(panel_tarjeta)
                                .hover(move |s| s.bg(panel_tarjeta_hover))
                                .on_click(move |_, _, cx| {
                                    debil
                                        .update(cx, |this, cx| {
                                            this.abrir_artista(nombre_click.clone(), cx)
                                        })
                                        .ok();
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .truncate()
                                        .text_size(px(TEXTO_M))
                                        .font_family(familia_ui())
                                        .text_color(texto_tarjeta)
                                        .child(visible),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .flex_shrink_0()
                                        .h(px(22.0))
                                        .px(px(ESPACIO_S))
                                        .rounded_full()
                                        .bg(color(crate::tema::panel_alt()))
                                        .text_size(px(TEXTO_M))
                                        .line_height(px(18.0))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(texto_tarjeta_tenue)
                                        .child(cantidad.to_string()),
                                );
                            if es_cursor {
                                tarjeta = tarjeta.child(anillo_cursor(acento));
                            }
                            celdas.push(tarjeta.into_any_element());
                        }
                        div()
                            .h(px(ALTO_TARJETA_ARTISTA + SEPARACION_ARTISTAS))
                            .w_full()
                            .px(px(MARGEN_ARTISTAS))
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .flex()
                                    .gap(px(SEPARACION_ARTISTAS))
                                    .w(px(ancho))
                                    .h(px(ALTO_TARJETA_ARTISTA))
                                    .children(celdas),
                            )
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            },
        );
        lista.into_any_element()
    }

    // -----------------------------------------------------------------
    // Canciones y Favoritos (4.12, 4.13)
    // -----------------------------------------------------------------

    fn render_canciones(
        &mut self,
        paleta: PaletaAlbum,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pistas = self.canciones_visibles();
        let total = pistas.len();
        let fondo_pagina = color(paleta.fondo);
        let paleta_para_botones = paleta;
        if self.estado == EstadoCarga::Escaneando && total == 0 {
            return estado_vacio(self.texto_escaneo(), None);
        }
        if total == 0 {
            let (mensaje, ayuda) = if self.busqueda_activa() {
                (
                    cadena(Clave::ComunSinResultados),
                    Some(cadena(Clave::CancionesSinResultadosDetalle)),
                )
            } else if self.coleccion.total_pistas == 0 {
                (
                    cadena(Clave::ComunSinCanciones),
                    Some(cadena(Clave::CancionesEscaneandoDetalle)),
                )
            } else {
                (
                    cadena(Clave::ComunSinCanciones),
                    Some(cadena(Clave::CancionesVaciasDetalle)),
                )
            };
            let con_busqueda = self.busqueda_activa();
            let foco_quitar = con_busqueda.then(|| self.focos_accion_contenido[0].clone());
            return estado_con_quitar_busqueda(
                mensaje,
                ayuda,
                con_busqueda,
                paleta_para_botones,
                foco_quitar,
                cx,
            );
        }
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let hover_fila = color(paleta.hover_fila());
        let origen = OrigenCola::Canciones;
        let debil = cx.entity().downgrade();
        let focos_accion = self.focos_accion_contenido.clone();
        let acciones = self.barra_acciones_lista(
            "canciones",
            origen,
            paleta,
            debil.clone(),
            focos_accion.clone(),
            cx,
        );
        let pistas: Arc<Vec<Pista>> = Arc::new((*pistas).clone());
        let debil_filas = debil.clone();
        let pistas_filas = pistas.clone();
        let actual = self.cola.actual().map(|p| p.ruta.clone());
        let reproduciendo = self.reproduciendo;
        let favoritas: Arc<Vec<bool>> = Arc::new(
            pistas.iter().map(|p| self.es_favorito(&p.ruta)).collect(),
        );
        let ambito = AmbitoGpui::Canciones;
        let modo_seleccion = self.hay_seleccion(&ambito);
        let seleccionadas: Arc<Vec<bool>> = Arc::new(
            pistas
                .iter()
                .map(|p| self.esta_seleccionada(&ambito, &p.ruta))
                .collect(),
        );
        let cursor = self.cursor_lista.clone();
        let modo_teclado = self.modo_teclado;
        let celda_cursor = self.bounds_fila_cursor.clone();
        let orden_rutas: Arc<Vec<PathBuf>> =
            Arc::new(pistas.iter().map(|p| p.ruta.clone()).collect());
        let fondo_lista = fondo_pagina;

        let lista = {
            let mut vista = div().flex().flex_col().flex_1().min_h(px(0.0)).w_full();
            if self.busqueda_activa() {
                vista = vista.child(barra_quitar_busqueda(
                    "canciones_quitar",
                    paleta,
                    debil.clone(),
                    cx,
                    Some(focos_accion[0].clone()),
                ));
            } else {
                vista = vista.child(acciones);
            }
            let lista = lista_virtual(
                "gpui-canciones",
                total,
                &self.handle_canciones,
                acento,
                fondo_lista,
                move |rango, _, _| {
                    rango
                        .map(|indice| {
                            let pista = &pistas_filas[indice];
                            let ruta = pista.ruta.clone();
                            let titulo = pista.titulo.clone();
                            let artista = artista_visible(&pista.artista).to_string();
                            let dur = duracion(pista.duracion);
                            let es_actual = actual.as_deref() == Some(ruta.as_path());
                            let es_fav = favoritas.get(indice).copied().unwrap_or(false);
                            let marcada = seleccionadas.get(indice).copied().unwrap_or(false);
                            let seleccionada = modo_seleccion && marcada;
                            let es_cursor = modo_teclado
                                && cursor.as_ref().is_some_and(|c| {
                                c.zona == ZonaLista::Canciones && c.indice == indice
                            });
                            let debil = debil_filas.clone();
                            let debil_menu = debil_filas.clone();
                            let ruta_click = ruta.clone();
                            let ruta_menu = ruta.clone();
                            let titulo_menu = titulo.clone();
                            let orden_click = orden_rutas.clone();
                            let celda_cursor_fila = celda_cursor.clone();

                            let id_fila =
                                SharedString::from(format!("cancion-fila-{indice}"));
                            let mut fila = div()
                                .group(id_fila.clone())
                                .id(id_fila.clone())
                                .relative()
                                .flex()
                                .flex_shrink_0()
                                .items_center()
                                .w_full()
                                .max_w(px(ANCHO_MAX_LISTA_PISTAS))
                                .h(px(ALTO_FILA_LISTA))
                                .px(px(ESPACIO_M))
                                .gap(px(ESPACIO_M))
                                .child(resalte_fila(
                                    id_fila,
                                    hover_fila,
                                    seleccionada || es_cursor,
                                ))
                                .child(numero_fila(indice + 1));
                            if modo_seleccion {
                                fila = fila.child(casilla_seleccion(marcada, acento, color_tenue));
                            }
                            if es_fav {
                                fila = fila.child(estrella(acento));
                            }
                            fila = fila
                                .child(
                                    div()
                                        .flex()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(titulo_fila(
                                            titulo,
                                            es_actual,
                                            color_texto,
                                            acento,
                                            sobre_acento,
                                        )),
                                )
                                .child(
                                    div()
                                        .max_w(px(ANCHO_ARTISTA_CANCION))
                                        .truncate()
                                        .text_size(px(TEXTO_S))
                                        .text_color(color_tenue)
                                        .child(artista),
                                )
                                .child(duracion_fila(dur, color_tenue))
                                .child(indicador_o_reproducir(es_actual, reproduciendo, acento));
                            if es_cursor {
                                fila = fila.child(marca_cursor_fila(
                                    celda_cursor_fila,
                                    ZonaLista::Canciones,
                                    indice,
                                ));
                            }
                            fila = fila
                                .on_click(move |evento, window, cx| {
                                    debil
                                        .update(cx, |this, cx| {
                                            if this.clic_seleccion(
                                                &AmbitoGpui::Canciones,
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
                                                    this.reproducir_cancion(indice, cx);
                                                },
                                            );
                                            cx.notify();
                                        })
                                        .ok();
                                })
                                .on_mouse_down(MouseButton::Right, move |evento, _window, cx| {
                                    debil_menu
                                        .update(cx, |this, cx| {
                                            if this.hay_seleccion(&AmbitoGpui::Canciones)
                                                && !this.busqueda_activa()
                                            {
                                                this.abrir_menu_seleccion(evento.position, cx);
                                            } else {
                                                this.abrir_menu_cancion(
                                                    ruta_menu.clone(),
                                                    titulo_menu.clone(),
                                                    OrigenCancionGpui::General,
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
                                });
                            div()
                                .flex()
                                .justify_center()
                                .w_full()
                                .h(px(ALTO_FILA_LISTA))
                                .flex_shrink_0()
                                .child(fila)
                                .into_any_element()
                        })
                        .collect::<Vec<_>>()
                },
            );
            vista = vista.child(lista);
            vista
        };
        lista.into_any_element()
    }

    fn render_favoritos(
        &mut self,
        paleta: PaletaAlbum,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.estado == EstadoCarga::Escaneando {
            return estado_vacio(self.texto_escaneo(), None);
        }
        let pistas = self.favoritos_visibles();
        let total = pistas.len();
        let fondo_pagina = color(paleta.fondo);
        if total == 0 {
            let cargando = !self.favoritos.esta_vacio() && self.coleccion.total_pistas == 0;
            let (mensaje, ayuda) = if self.favoritos.esta_vacio() {
                (
                    cadena(Clave::FavoritosVacios),
                    Some(cadena(Clave::FavoritosVaciosDetalle)),
                )
            } else if cargando {
                (
                    cadena(Clave::FavoritosCargando),
                    Some(cadena(Clave::CancionesEscaneandoDetalle)),
                )
            } else {
                (
                    cadena(Clave::ComunSinResultados),
                    Some(cadena(Clave::FavoritosSinResultadosDetalle)),
                )
            };
            let debil = cx.entity().downgrade();
            let mut contenedor = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .items_center()
                .justify_center()
                .gap(px(ESPACIO_S))
                .child(
                    div()
                        .text_size(px(TEXTO_M))
                        .text_color(color(texto_tenue()))
                        .child(mensaje),
                );
            if let Some(ayuda) = ayuda {
                contenedor = contenedor.child(
                    div()
                        .text_size(px(TEXTO_S))
                        .text_color(color(texto_tenue()))
                        .child(ayuda),
                );
            }
            if !self.busqueda_activa() && self.favoritos.esta_vacio() {
                contenedor = contenedor.child(
                    div().pt(px(ESPACIO_M)).child(
                        BotonRetro::nuevo("importar_favoritos_vacio", cadena(Clave::ComunImportar))
                            .tamano(TamanoBoton::Sm)
                            .icono(RUTA_ICONO_IMPORTAR)
                            .colores(colores_secundario(&paleta))
                            .foco(self.focos_accion_contenido[0].clone())
                            .on_click({
                                let debil = debil.clone();
                                move |_, _, cx| {
                                    debil
                                        .update(cx, |this, cx| this.importar_favoritos(cx))
                                        .ok();
                                }
                            }),
                    ),
                );
            }
            if self.busqueda_activa() {
                contenedor = contenedor.child(
                    div().pt(px(ESPACIO_M)).child(barra_quitar_busqueda_compacta(
                        "favoritos_quitar_vacio",
                        paleta,
                        debil.clone(),
                        cx,
                        Some(self.focos_accion_contenido[0].clone()),
                    )),
                );
            }
            return contenedor.into_any_element();
        }
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let hover_fila = color(paleta.hover_fila());
        let origen = OrigenCola::Favoritos;
        let debil = cx.entity().downgrade();
        let focos_accion = self.focos_accion_contenido.clone();
        let acciones = self.barra_acciones_lista(
            "favoritos",
            origen,
            paleta,
            debil.clone(),
            focos_accion.clone(),
            cx,
        );
        let pistas: Arc<Vec<Pista>> = Arc::new((*pistas).clone());
        let debil_filas = debil.clone();
        let pistas_filas = pistas.clone();
        let actual = self.cola.actual().map(|p| p.ruta.clone());
        let reproduciendo = self.reproduciendo;
        let ambito = AmbitoGpui::Favoritos;
        let modo_seleccion = self.hay_seleccion(&ambito);
        let seleccionadas: Arc<Vec<bool>> = Arc::new(
            pistas
                .iter()
                .map(|p| self.esta_seleccionada(&ambito, &p.ruta))
                .collect(),
        );
        let cursor = self.cursor_lista.clone();
        let modo_teclado = self.modo_teclado;
        let celda_cursor = self.bounds_fila_cursor.clone();
        let orden_rutas: Arc<Vec<PathBuf>> =
            Arc::new(pistas.iter().map(|p| p.ruta.clone()).collect());
        let con_busqueda = self.busqueda_activa();

        let lista = lista_virtual(
            "gpui-favoritos",
            total,
            &self.handle_favoritos,
            acento,
            fondo_pagina,
            move |rango, _, _| {
                rango
                    .map(|indice| {
                        let pista = &pistas_filas[indice];
                        let ruta = pista.ruta.clone();
                        let titulo = pista.titulo.clone();
                        let subtitulo = format!(
                            "{} · {}",
                            artista_visible(&pista.artista),
                            pista.album
                        );
                        let dur = duracion(pista.duracion);
                        let es_actual = actual.as_deref() == Some(ruta.as_path());
                        let marcada = seleccionadas.get(indice).copied().unwrap_or(false);
                        let seleccionada = modo_seleccion && marcada;
                        let es_cursor = modo_teclado
                                && cursor.as_ref().is_some_and(|c| {
                            c.zona == ZonaLista::Favoritos && c.indice == indice
                        });
                        let debil = debil_filas.clone();
                        let debil_menu = debil_filas.clone();
                        let ruta_click = ruta.clone();
                        let ruta_menu = ruta.clone();
                        let titulo_menu = titulo.clone();
                        let orden_click = orden_rutas.clone();
                        let celda_cursor_fila = celda_cursor.clone();

                        let id_fila = SharedString::from(format!("favorito-fila-{indice}"));
                        let mut fila = div()
                            .group(id_fila.clone())
                            .id(id_fila.clone())
                            .relative()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .w_full()
                            .max_w(px(ANCHO_MAX_LISTA_PISTAS))
                            .h(px(ALTO_FILA_LISTA))
                            .px(px(ESPACIO_M))
                            .gap(px(ESPACIO_M))
                            .child(resalte_fila(
                                id_fila,
                                hover_fila,
                                seleccionada || es_cursor,
                            ))
                            .child(estrella(acento));
                        if modo_seleccion {
                            fila = fila.child(casilla_seleccion(marcada, acento, color_tenue));
                        }
                        fila = fila
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap(px(ESPACIO_S))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .min_w(px(0.0))
                                            .child(titulo_fila(
                                                titulo,
                                                es_actual,
                                                color_texto,
                                                acento,
                                                sobre_acento,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(TEXTO_S))
                                            .text_color(color_tenue)
                                            .child(subtitulo),
                                    ),
                            )
                            .child(duracion_fila(dur, color_tenue))
                            .child(indicador_o_reproducir(es_actual, reproduciendo, acento));
                        if es_cursor {
                            fila = fila.child(marca_cursor_fila(
                                celda_cursor_fila,
                                ZonaLista::Favoritos,
                                indice,
                            ));
                        }
                        fila = fila
                            .on_click(move |evento, window, cx| {
                                debil
                                    .update(cx, |this, cx| {
                                        if this.clic_seleccion(
                                            &AmbitoGpui::Favoritos,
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
                                                this.reproducir_favorito(indice, cx);
                                            },
                                        );
                                        cx.notify();
                                    })
                                    .ok();
                            })
                            .on_mouse_down(MouseButton::Right, move |evento, _window, cx| {
                                debil_menu
                                    .update(cx, |this, cx| {
                                        if this.hay_seleccion(&AmbitoGpui::Favoritos)
                                            && !this.busqueda_activa()
                                        {
                                            this.abrir_menu_seleccion(evento.position, cx);
                                        } else {
                                            this.abrir_menu_cancion(
                                                ruta_menu.clone(),
                                                titulo_menu.clone(),
                                                OrigenCancionGpui::Favoritos,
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
                            });
                        div()
                            .flex()
                            .justify_center()
                            .w_full()
                            .h(px(ALTO_FILA_LISTA))
                            .flex_shrink_0()
                            .child(fila)
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            },
        );
        let mut vista = div().flex().flex_col().flex_1().min_h(px(0.0)).w_full();
        if con_busqueda {
            vista = vista.child(barra_quitar_busqueda(
                "favoritos_quitar_busqueda",
                paleta,
                debil.clone(),
                cx,
                Some(focos_accion[0].clone()),
            ));
        } else {
            vista = vista.child(acciones);
        }
        vista.child(lista).into_any_element()
    }

    pub(crate) fn barra_acciones_lista(
        &mut self,
        id: &'static str,
        origen: OrigenCola,
        paleta: PaletaAlbum,
        debil: gpui::WeakEntity<Raiz>,
        focos: [FocusHandle; 4],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (etiqueta, icono, ancho_reservado) =
            self.etiqueta_reproducir(self.sonando_desde(origen.clone()), cadena(Clave::ComunTodo));
        let origen_play = origen.clone();
        let debil_play = debil.clone();
        let debil_aleatorio = debil.clone();
        let id_play = SharedString::from(format!("reproducir_{id}"));
        let id_aleatorio = SharedString::from(format!("aleatorio_{id}"));
        let boton_play = BotonRetro::nuevo(id_play, etiqueta)
            .tamano(TamanoBoton::Sm)
            .compacto()
            .reservar_ancho(ancho_reservado)
            .icono(icono)
            .colores(colores_primario(&paleta))
            .foco(focos[0].clone())
            .on_click(move |_, _, cx| {
                debil_play
                    .update(cx, |this, cx| {
                        if this.es_misma_cola(&origen_play) {
                            this.alternar_reproduccion(cx);
                        } else if origen_play == OrigenCola::Favoritos {
                            this.reproducir_favoritos(cx);
                        } else {
                            this.reproducir_canciones(cx);
                        }
                    })
                    .ok();
            });
        let origen_aleatorio = origen.clone();
        let boton_aleatorio = BotonRetro::nuevo(id_aleatorio, cadena(Clave::ComunAleatorio))
            .tamano(TamanoBoton::Sm)
            .compacto()
            .icono(RUTA_ICONO_MEZCLAR)
            .colores(colores_secundario(&paleta))
            .foco(focos[1].clone())
            .on_click(move |_, _, cx| {
                debil_aleatorio
                    .update(cx, |this, cx| {
                        if origen_aleatorio == OrigenCola::Favoritos {
                            this.reproducir_favoritos_aleatorio(cx)
                        } else {
                            this.reproducir_canciones_aleatorio(cx)
                        }
                    })
                    .ok();
            });
        let mut fila = div()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .gap(px(ESPACIO_S))
            .px(px(ESPACIO_L))
            .pt(px(ESPACIO_M))
            .pb(px(ESPACIO_S))
            .bg(color(paleta.fondo))
            .child(boton_play)
            .child(boton_aleatorio);
        if origen == OrigenCola::Favoritos {
            let debil_exportar = debil.clone();
            let debil_importar = debil.clone();
            fila = fila
                .child(
                    BotonRetro::nuevo("exportar_favoritos", cadena(Clave::ComunExportar))
                        .tamano(TamanoBoton::Sm)
                        .compacto()
                        .icono(RUTA_ICONO_GUARDAR)
                        .colores(colores_secundario(&paleta))
                        .foco(focos[2].clone())
                        .on_click(move |_, _, cx| {
                            debil_exportar
                                .update(cx, |this, cx| this.exportar_favoritos(cx))
                                .ok();
                        }),
                )
                .child(
                    BotonRetro::nuevo("importar_favoritos", cadena(Clave::ComunImportar))
                        .tamano(TamanoBoton::Sm)
                        .compacto()
                        .icono(RUTA_ICONO_IMPORTAR)
                        .colores(colores_secundario(&paleta))
                        .foco(focos[3].clone())
                        .on_click(move |_, _, cx| {
                            debil_importar
                                .update(cx, |this, cx| this.importar_favoritos(cx))
                                .ok();
                        }),
                );
        }
        let _ = cx;
        fila.into_any_element()
    }

    // -----------------------------------------------------------------
    // Listas y cola (base del bloque E; ya con selección, menú y arrastre)
    // -----------------------------------------------------------------

    fn render_listas(
        &mut self,
        paleta: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let debil = cx.entity().downgrade();
        let acento = color(paleta.acento);
        // Como en `main`: tarjetas neutras del tema, sin tintes de la música.
        let texto_c = color(crate::tema::texto());
        let tenue_c = color(crate::tema::texto_tenue());
        let panel_c = color(crate::tema::panel());
        let panel_alt_c = color(crate::tema::panel_alt());
        let fondo_c = color(crate::tema::fondo());
        let focos_accion = self.focos_accion_contenido.clone();

        let crear = |id: &'static str,
                     compacto: bool,
                     debil: gpui::WeakEntity<Raiz>,
                     foco: FocusHandle| {
            let mut boton = BotonRetro::nuevo(id, cadena(Clave::ComunCrear))
                .tamano(TamanoBoton::Sm)
                .icono(RUTA_ICONO_MAS)
                .colores(colores_secundario(&paleta))
                .foco(foco)
                .on_click(move |_, window, cx| {
                    debil
                        .update(cx, |this, cx| {
                            this.abrir_formulario_lista(None, None, window, cx)
                        })
                        .ok();
                });
            if compacto {
                boton = boton.compacto();
            }
            boton
        };
        let importar = |id: &'static str,
                        compacto: bool,
                        debil: gpui::WeakEntity<Raiz>,
                        foco: FocusHandle| {
            let mut boton = BotonRetro::nuevo(id, cadena(Clave::ComunImportar))
                .tamano(TamanoBoton::Sm)
                .icono(RUTA_ICONO_IMPORTAR)
                .colores(colores_secundario(&paleta))
                .foco(foco)
                .on_click(move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.importar_listas_gpui(cx))
                        .ok();
                });
            if compacto {
                boton = boton.compacto();
            }
            boton
        };

        let total = self.listas.listas.len();
        if total == 0 {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .items_center()
                .justify_center()
                .gap(px(ESPACIO_M))
                .child(
                    div()
                        .text_size(px(TEXTO_L))
                        .text_color(texto_c)
                        .child(cadena(Clave::ComunSinListas)),
                )
                .child(
                    div()
                        .text_size(px(TEXTO_S))
                        .text_color(tenue_c)
                        .child(cadena(Clave::ListasVaciasDetalle)),
                )
                .child(crear(
                    "listas_vacias_crear",
                    false,
                    debil.clone(),
                    focos_accion[0].clone(),
                ))
                .child(importar(
                    "listas_vacias_importar",
                    false,
                    debil.clone(),
                    focos_accion[1].clone(),
                ))
                .into_any_element();
        }

        let acciones = div()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .gap(px(ESPACIO_S))
            .px(px(ESPACIO_L))
            .pt(px(ESPACIO_M))
            .pb(px(ESPACIO_S))
            .child(crear(
                "listas_crear",
                true,
                debil.clone(),
                focos_accion[0].clone(),
            ))
            .child(importar(
                "listas_importar",
                true,
                debil.clone(),
                focos_accion[1].clone(),
            ));
        let listas: Vec<(u64, String, usize, Option<PathBuf>)> = self
            .listas
            .listas
            .iter()
            .map(|lista| {
                let cantidad = lista
                    .pistas
                    .iter()
                    .filter(|ruta| self.pista_por_ruta_ref(ruta).is_some())
                    .count();
                (
                    lista.id,
                    lista.nombre.clone(),
                    cantidad,
                    lista.caratula_ruta(),
                )
            })
            .collect();
        let listas = Arc::new(listas);
        let cursor_grid = self.cursor_lista.clone();
        let modo_teclado_grid = self.modo_teclado;
        let ancho_contenido =
            (f32::from(window.viewport_size().width) - self.ancho_lateral).max(1.0);
        let ancho = (ancho_contenido - 2.0 * MARGEN_ARTISTAS)
            .max(200.0)
            .min(ANCHO_MAX_LISTA_PISTAS);
        let columnas = if ancho_contenido < 600.0 { 2 } else { 3 };
        let alto_tarjeta = 56.0;
        let separacion = SEPARACION_ARTISTAS;
        let filas = total.div_ceil(columnas);
        let ancho_tarjeta =
            (ancho - columnas.saturating_sub(1) as f32 * separacion) / columnas as f32;
        let indices = Arc::new(listas);
        let indices_filas = indices.clone();
        let debil_filas = debil.clone();
        let cursor_filas = cursor_grid.clone();
        let modo_teclado_filas = modo_teclado_grid;
        let lista_v = lista_virtual(
            "gpui-listas",
            filas,
            &self.handle_artistas,
            acento,
            fondo_c,
            move |rango, _, _| {
                rango
                    .map(|fila| {
                        let inicio = fila * columnas;
                        let fin = (inicio + columnas).min(indices_filas.len());
                        let mut celdas = Vec::with_capacity(fin.saturating_sub(inicio));
                        for posicion in inicio..fin {
                            let (id, nombre, cantidad, caratula) =
                                indices_filas[posicion].clone();
                            let debil_click = debil_filas.clone();
                            let es_cursor = modo_teclado_filas
                                && cursor_filas.as_ref().is_some_and(|c| {
                                    c.zona == ZonaLista::Listas && c.indice == posicion
                                });
                            let portada_widget = match caratula.as_ref() {
                                Some(ruta) => portada(Some(ruta), 32.0, panel_alt_c),
                                None => div()
                                    .size(px(32.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(6.0))
                                    .bg(panel_alt_c)
                                    .child(
                                        svg()
                                            .path(RUTA_ICONO_LISTA_REP)
                                            .size(px(LADO_ICONO_COMPACTO))
                                            .text_color(color(crate::tema::gris_portada_lista())),
                                    ),
                            };
                            let tarjeta = div()
                                .id(SharedString::from(format!("lista_tarjeta_{id}")))
                                .relative()
                                .w(px(ancho_tarjeta))
                                .h(px(alto_tarjeta))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap(px(ESPACIO_M))
                                .px(px(ESPACIO_M))
                                .rounded(px(6.0))
                                .bg(panel_c)
                                .hover(move |s| s.bg(panel_alt_c))
                                .child(portada_widget)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .truncate()
                                        .text_size(px(TEXTO_M))
                                        .text_color(texto_c)
                                        .child(nombre),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .flex_shrink_0()
                                        .h(px(22.0))
                                        .px(px(ESPACIO_S))
                                        .rounded_full()
                                        .bg(panel_alt_c)
                                        .text_size(px(TEXTO_M))
                                        .line_height(px(18.0))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(tenue_c)
                                        .child(cantidad.to_string()),
                                )
                                .when(es_cursor, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .inset(px(-2.0))
                                            .rounded(px(7.0))
                                            .border_2()
                                            .border_color(acento),
                                    )
                                })
                                .on_click(move |_, _, cx| {
                                    debil_click
                                        .update(cx, |this, cx| {
                                            this.vista = VistaGpui::Lista(id);
                                            this.ocultar_buscador_si_vacio(cx);
                                            this.salida_atras = false;
                                            this.seleccion_lista = None;
                                            this.cursor_lista = None;
                                            this.foco_accion_contenido_pendiente = None;
                                            this.ultima_accion_contenido = 0;
                                            this.arrastre_fila = None;
                                            this.fantasma_fila.borrow_mut().take();
                                            this.cerrar_ordenar_sin_foco(cx);
                                            this.scroll_unificado.set_offset(point(px(0.0), px(0.0)));
                                            cx.notify();
                                        })
                                        .ok();
                                });
                            celdas.push(tarjeta.into_any_element());
                        }
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w_full()
                            .gap(px(separacion))
                            .px(px(MARGEN_ARTISTAS))
                            .h(px(alto_tarjeta + separacion))
                            .children(celdas)
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            },
        );
        let header = div()
            .flex()
            .flex_col()
            .w_full()
            .bg(fondo_c)
            .child(acciones);
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .child(header)
            .child(lista_v)
            .into_any_element()
    }

    fn render_lista_pagina(
        &mut self,
        id: u64,
        _paleta_entrada: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(lista) = self.listas.obtener(id).cloned() else {
            return estado_vacio(cadena(Clave::ListaNoEncontrada), None);
        };
        let mut paleta = self.paleta_interfaz(cx);
        if !self.ajustes.usa_fondos_color() {
            paleta.fondo = crate::tema::fondo();
        }
        let fondo_pagina = color(paleta.fondo);
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let hover_fila = color(paleta.hover_fila());
        let borde_c = color(borde());
        let panel_alt_c = color(panel_alt());

        let pistas_todas: Vec<Pista> = lista
            .pistas
            .iter()
            .filter_map(|ruta| self.pista_por_ruta_ref(ruta).cloned())
            .collect();
        let total_lista = pistas_todas.len();
        let entradas = self.pistas_lista_con_indices(id);
        let pistas: Vec<Pista> = entradas.iter().map(|(_, pista)| pista.clone()).collect();
        let visibles = pistas.len();
        let sin_canciones = total_lista == 0;
        let sin_resultados = !sin_canciones && self.busqueda_activa() && visibles == 0;
        let duracion_total: std::time::Duration =
            pistas_todas.iter().map(|p| p.duracion).sum();

        let lineas = crate::ui::categorias::detalles::lineas_titulo_detalle(
            &lista.nombre,
            crate::ui::categorias::detalles::ancho_titulo_detalle(
                f32::from(window.viewport_size().width),
                self.ancho_lateral,
            ),
            window,
        );
        self.alto_titulo_detalle =
            lineas.len().max(1) as f32 * crate::ui::categorias::detalles::ALTO_TITULO_H4;
        let handle = self.scroll_unificado.clone();
        let desplazamiento = f32::from(-handle.offset().y).max(0.0);
        let caratula = lista.caratula_ruta();
        let tiene_caratula = caratula.is_some();
        let lado = if tiene_caratula {
            crate::ui::categorias::detalles::lado_caratula_detalle(desplazamiento)
        } else {
            0.0
        };

        let origen = OrigenCola::Lista(id);
        let (etiqueta, icono, etiqueta_ancho) = self.etiqueta_reproducir(
            self.sonando_desde(origen.clone()),
            cadena(Clave::ComunReproducir),
        );
        let debil = cx.entity().downgrade();
        let focos_accion = self.focos_accion_contenido.clone();
        let debil_play = debil.clone();
        let debil_aleatorio = debil.clone();
        let debil_opciones = debil.clone();
        let origen_play = origen.clone();
        let boton_aleatorio =
            BotonRetro::nuevo("reproducir_lista_aleatorio", cadena(Clave::ComunAleatorio))
                .tamano(TamanoBoton::Sm)
                .icono(RUTA_ICONO_MEZCLAR)
                .colores(colores_secundario(&paleta))
                .foco(focos_accion[0].clone())
                .on_click(move |_, _, cx| {
                    debil_aleatorio
                        .update(cx, |this, cx| this.reproducir_lista_gpui(id, true, cx))
                        .ok();
                });
        let boton_reproducir = BotonRetro::nuevo("reproducir_lista", etiqueta)
            .tamano(TamanoBoton::Sm)
            .reservar_ancho(etiqueta_ancho)
            .icono(icono)
            .colores(colores_primario(&paleta))
            .foco(focos_accion[1].clone())
            .on_click(move |_, _, cx| {
                debil_play
                    .update(cx, |this, cx| {
                        if this.es_misma_cola(&origen_play) {
                            this.alternar_reproduccion(cx);
                        } else {
                            this.reproducir_lista_gpui(id, false, cx);
                        }
                    })
                    .ok();
            });
        let bounds_opciones = self.bounds_opciones_lista.clone();
        let foco_opciones = if self.busqueda_activa() || sin_canciones {
            focos_accion[0].clone()
        } else {
            focos_accion[2].clone()
        };
        let boton_opciones = div()
            .relative()
            .child(
                BotonRetro::nuevo("lista_opciones", cadena(Clave::ComunOpciones))
                    .tamano(TamanoBoton::Sm)
                    .icono(RUTA_ICONO_EDITAR)
                    .colores(colores_secundario(&paleta))
                    .foco(foco_opciones)
                    .on_click(move |_, _, cx| {
                        debil_opciones
                            .update(cx, |this, cx| this.alternar_menu_lista(cx))
                            .ok();
                    }),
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
        if self.busqueda_activa() {
            acciones = acciones.child(barra_quitar_busqueda_compacta(
                "lista_quitar_busqueda",
                paleta,
                debil.clone(),
                cx,
                Some(focos_accion[0].clone()),
            ));
        } else if sin_canciones {
            acciones = acciones.child(boton_opciones);
        } else {
            acciones = acciones
                .child(boton_aleatorio)
                .child(boton_reproducir)
                .child(boton_opciones);
        }

        let meta = format!(
            "{} · {}",
            plural(total_lista, Clave::PistaSingular, Clave::PistaPlural),
            duracion(duracion_total)
        );
        let creada = if lista.creada.is_empty() {
            cadena(Clave::ListaFechaCorta).to_string()
        } else {
            crate::idioma::texto_con(
                Clave::ListaFecha,
                &[("{fecha}", &lista.creada)],
            )
        };
        let mut cabecera = div()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .gap(px(ESPACIO_M))
            .p(px(ESPACIO_L));
        if tiene_caratula {
            cabecera = cabecera.child(portada_con_marco_lista(
                caratula.as_ref(),
                lado,
                acento,
                panel_alt_c,
            ));
        }
        let cabecera = cabecera
            .child(crate::ui::categorias::detalles::titulo_multilinea(lineas, color_texto))
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_size(px(TEXTO_M))
                    .text_color(color_tenue)
                    .child(creada),
            )
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_size(px(TEXTO_S))
                    .text_color(acento)
                    .child(meta),
            )
            .child(acciones);

        let actual = self.cola.actual().map(|p| p.ruta.clone());
        let reproduciendo = self.reproduciendo;
        let ambito = AmbitoGpui::Lista(id);
        let modo_seleccion = self.hay_seleccion(&ambito);
        let cursor = self.cursor_lista.clone();
        let modo_teclado = self.modo_teclado;
        let celda_cursor = self.bounds_fila_cursor.clone();
        let orden_rutas: Arc<Vec<PathBuf>> =
            Arc::new(pistas.iter().map(|p| p.ruta.clone()).collect());
        let indice_fantasma = self.indice_fantasma_arrastre.clone();
        let celda_fantasma = self.fantasma_fila.clone();
        let activo_arrastre = visibles > 1 && !self.busqueda_activa();
        let ancho_fantasma = {
            let ancho = f32::from(self.bounds_detalle.get().size.width);
            let ancho = if ancho > 0.0 { ancho } else { 480.0 };
            ancho.min(ANCHO_MAX_LISTA_PISTAS)
        };
        let mut filas: Vec<AnyElement> = Vec::with_capacity(visibles);
        for indice in 0..visibles {
            let pista = &pistas[indice];
            let ruta = pista.ruta.clone();
            let titulo = pista.titulo.clone();
            let subtitulo = format!(
                "{} · {}",
                artista_visible(&pista.artista),
                pista.album
            );
            let dur = duracion(pista.duracion);
            let es_actual = actual.as_deref() == Some(ruta.as_path());
            let es_favorito = self.es_favorito(&ruta);
            let marcada = self.esta_seleccionada(&ambito, &ruta);
            let seleccionada = modo_seleccion && marcada;
            let es_cursor = modo_teclado
                && cursor
                    .as_ref()
                    .is_some_and(|c| c.zona == ZonaLista::Lista && c.indice == indice);
            let arrastrando = activo_arrastre
                && self.arrastre_fila.as_ref().is_some_and(|a| {
                    a.tipo == TipoArrastreFila::Lista && a.indice == indice
                });
            let debil_click = debil.clone();
            let debil_menu = debil.clone();
            let ruta_click = ruta.clone();
            let ruta_menu = ruta.clone();
            let titulo_menu = titulo.clone();
            let orden_click = orden_rutas.clone();
            let indice_fantasma_asa = indice_fantasma.clone();
            let celda_fantasma_asa = celda_fantasma.clone();
            let titulo_fantasma = titulo.clone();
            let subtitulo_fantasma = subtitulo.clone();
            let dur_fantasma = dur.clone();
            let celda_cursor_fila = celda_cursor.clone();

            let asa = {
                let mut asa = div()
                    .id(SharedString::from(format!("lista-asa-{indice}")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .w(px(ANCHO_ASA))
                    .h_full()
                    .cursor(if arrastrando {
                        CursorStyle::ClosedHand
                    } else {
                        CursorStyle::OpenHand
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        svg()
                            .path(RUTA_ICONO_ARRASTRAR)
                            .size(px(LADO_ICONO))
                            .text_color(acento),
                    );
                if activo_arrastre {
                    asa = asa.on_drag(
                        ArrastreFilaGpui {
                            tipo: TipoArrastreFila::Lista,
                            indice,
                        },
                        move |_, _, _, cx| {
                            indice_fantasma_asa.set(indice);
                            let fantasma = FantasmaFilaGpui {
                                indice: indice_fantasma_asa.clone(),
                                inicial: indice,
                                titulo: titulo_fantasma.clone(),
                                subtitulo: subtitulo_fantasma.clone(),
                                duracion: dur_fantasma.clone(),
                                es_favorito: false,
                                es_actual,
                                reproduciendo,
                                ancho: ancho_fantasma,
                                acento,
                                sobre_acento,
                            };
                            let entidad = cx.new(|_| fantasma);
                            *celda_fantasma_asa.borrow_mut() = Some(entidad.downgrade());
                            entidad
                        },
                    );
                } else {
                    asa = asa.opacity(0.3);
                }
                asa
            };

            let id_fila = SharedString::from(format!("lista-fila-{indice}"));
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
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap(px(ESPACIO_S))
                        .child(asa)
                        .child(numero_fila(indice + 1)),
                );
            if modo_seleccion {
                fila = fila.child(casilla_seleccion(marcada, acento, color_tenue));
            }
            if es_favorito {
                fila = fila.child(estrella(acento));
            }
            fila = fila
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(ESPACIO_S))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .min_w(px(0.0))
                                .child(titulo_fila(
                                    titulo,
                                    es_actual,
                                    color_texto,
                                    acento,
                                    sobre_acento,
                                )),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(TEXTO_S))
                                .text_color(color_tenue)
                                .child(subtitulo),
                        ),
                )
                .child(duracion_fila(dur, color_tenue))
                .child(indicador_o_reproducir(es_actual, reproduciendo, acento));
            if es_cursor {
                fila = fila.child(marca_cursor_fila(
                    celda_cursor_fila,
                    ZonaLista::Lista,
                    indice,
                ));
            }
            let mut fila = if arrastrando { fila.opacity(0.0) } else { fila };
            fila = fila
                .on_click(move |evento, window, cx| {
                    if cx.has_active_drag() {
                        return;
                    }
                    debil_click
                        .update(cx, |this, cx| {
                            if this.clic_seleccion(
                                &AmbitoGpui::Lista(id),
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
                                    this.reproducir_pista_lista(id, indice, cx);
                                },
                            );
                            cx.notify();
                        })
                        .ok();
                })
                .on_mouse_down(MouseButton::Right, move |evento, _window, cx| {
                    debil_menu
                        .update(cx, |this, cx| {
                            if this.hay_seleccion(&AmbitoGpui::Lista(id))
                                && !this.busqueda_activa()
                            {
                                this.abrir_menu_seleccion(evento.position, cx);
                            } else {
                                this.abrir_menu_cancion(
                                    ruta_menu.clone(),
                                    titulo_menu.clone(),
                                    OrigenCancionGpui::Lista,
                                    None,
                                    Some(id),
                                    Some(indice),
                                    evento.position,
                                    cx,
                                );
                            }
                        })
                        .ok();
                    cx.stop_propagation();
                });
            filas.push(fila.into_any_element());
        }

        let bounds_arrastre = self.bounds_lista_arrastre.clone();
        let mut contenedor_filas = div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(ANCHO_MAX_LISTA_PISTAS))
            .flex_shrink_0()
            .child(captura_bounds_lista(bounds_arrastre));
        for fila in filas {
            contenedor_filas = contenedor_filas.child(fila);
        }
        let mut scroll = div()
            .id("gpui-lista-scroll")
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
                    .child(contenedor_filas),
            );
        if sin_resultados {
            scroll = scroll.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(ESPACIO_M))
                    .py(px(ESPACIO_L))
                    .child(
                        div()
                            .text_size(px(TEXTO_M))
                            .text_color(color_tenue)
                            .child(cadena(Clave::ComunSinResultados)),
                    )
                    .child(barra_quitar_busqueda_compacta(
                        "lista_quitar_busqueda_vacio",
                        paleta,
                        debil.clone(),
                        cx,
                        None,
                    )),
            );
        }
        if sin_canciones {
            scroll = scroll.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .py(px(ESPACIO_L))
                    .text_size(px(TEXTO_M))
                    .text_color(color_tenue)
                    .child(cadena(Clave::ListaSinCancionesDetalle)),
            );
        }
        let offset = handle.offset();
        let maximo = handle.max_offset();
        let sombra_sup = offset.y < px(-0.5);
        let sombra_inf = f32::from(maximo.y) > 0.5
            && f32::from(maximo.y + offset.y) > TOLERANCIA_FIN_SCROLL;
        let entidad = cx.entity().downgrade();
        let handle_obs = handle.clone();
        let handle_rueda = handle.clone();
        let handle_barra = handle.clone();
        let _ = (borde_c, panel_alt_c);
        let radio_tarjeta = crate::tema::ajustar_a_dispositivo(
            crate::tema::RADIO_TARJETA,
            window.scale_factor(),
        );
        div()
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
            .child(scroll)
            .child(crate::ui::categorias::detalles::observador_scroll_detalle(
                entidad,
                handle_obs,
            ))
            .child(sombra_superior_bajo_barra("detalle-lista-sup", fondo_pagina, sombra_sup))
            .child(sombra_inferior("detalle-lista-inf", fondo_pagina, sombra_inf))
            .child(RuedaSuave::nueva("rueda_detalle_lista", handle_rueda).respetar_bloqueo())
            .child(
                BarraScroll::vertical_con_acento("barra_detalle_lista", handle_barra, acento)
                    .respetar_bloqueo()
                    .con_inset_superior(ALTO_BARRA_TITULO),
            )
            .into_any_element()
    }

    fn render_cola(
        &mut self,
        paleta: PaletaAlbum,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let total = self.cola.pistas().len();
        let fondo_pagina = color(paleta.fondo);
        if total == 0 {
            return estado_vacio(cadena(Clave::ColaVacia), None);
        }
        let pistas: Arc<Vec<Pista>> = Arc::new(self.cola.pistas().to_vec());
        let reproduciendo = self.reproduciendo;
        let debil = cx.entity().downgrade();
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let hover_fila = color(paleta.hover_fila());
        let debil_filas = debil.clone();
        let cursor = self.cursor_lista.clone();
        let modo_teclado = self.modo_teclado;
        let celda_cursor = self.bounds_fila_cursor.clone();
        let modo_seleccion = self.hay_seleccion(&AmbitoGpui::Cola);
        let seleccionadas: Arc<Vec<bool>> = Arc::new(
            pistas
                .iter()
                .map(|p| self.esta_seleccionada(&AmbitoGpui::Cola, &p.ruta))
                .collect(),
        );
        let arrastre_actual = self.arrastre_fila.clone();
        let indice_fantasma = self.indice_fantasma_arrastre.clone();
        let celda_fantasma = self.fantasma_fila.clone();
        let activo_arrastre = total > 1;
        let ruta_actual = self.cola.actual().map(|pista| pista.ruta.clone());
        let favoritos_actuales: Arc<Vec<bool>> = Arc::new(
            pistas.iter().map(|p| self.es_favorito(&p.ruta)).collect(),
        );
        let orden_rutas: Arc<Vec<PathBuf>> =
            Arc::new(pistas.iter().map(|p| p.ruta.clone()).collect());
        let ancho_fantasma = {
            let ancho = f32::from(self.bounds_lista_arrastre.get().size.width);
            let ancho = if ancho > 0.0 { ancho } else { 480.0 };
            ancho.min(ANCHO_MAX_LISTA_PISTAS)
        };

        let lista = lista_virtual_con_tope(
            "gpui-cola",
            total,
            &self.handle_cola,
            ALTO_BARRA_TITULO,
            acento,
            fondo_pagina,
            move |rango, _, cx| {
                rango
                    .map(|indice| {
                        let pista = &pistas[indice];
                        let ruta = pista.ruta.clone();
                        let titulo = pista.titulo.clone();
                        let subtitulo = format!(
                            "{} · {}",
                            artista_visible(&pista.artista),
                            pista.album
                        );
                        let dur = duracion(pista.duracion);
                        let es_actual = ruta_actual.as_deref() == Some(ruta.as_path());
                        let es_favorito = favoritos_actuales.get(indice).copied().unwrap_or(false);
                        let marcada = seleccionadas.get(indice).copied().unwrap_or(false);
                        let seleccionada = modo_seleccion && marcada;
                        let es_cursor = modo_teclado
                                && cursor.as_ref().is_some_and(|c| {
                            c.zona == ZonaLista::Cola && c.indice == indice
                        });
                        let arrastrando = activo_arrastre
                            && cx.has_active_drag()
                            && arrastre_actual.as_ref().is_some_and(|a| {
                                a.tipo == TipoArrastreFila::Cola && a.indice == indice
                            });
                        let debil_click = debil_filas.clone();
                        let debil_menu = debil_filas.clone();
                        let ruta_menu = ruta.clone();
                        let titulo_menu = titulo.clone();
                        let orden_click = orden_rutas.clone();
                        let indice_fantasma_asa = indice_fantasma.clone();
                        let celda_fantasma_asa = celda_fantasma.clone();
                        let titulo_fantasma = titulo.clone();
                        let subtitulo_fantasma = subtitulo.clone();
                        let dur_fantasma = dur.clone();
                        let celda_cursor_fila = celda_cursor.clone();

                        let asa = {
                            let mut asa = div()
                                .id(SharedString::from(format!("cola-asa-{indice}")))
                                .flex()
                                .items_center()
                                .justify_center()
                                .flex_shrink_0()
                                .w(px(ANCHO_ASA))
                                .h_full()
                                .cursor(if arrastrando {
                                    CursorStyle::ClosedHand
                                } else {
                                    CursorStyle::OpenHand
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    svg()
                                        .path(RUTA_ICONO_ARRASTRAR)
                                        .size(px(LADO_ICONO))
                                        .text_color(acento),
                                );
                            if activo_arrastre {
                                asa = asa.on_drag(
                                    ArrastreFilaGpui {
                                        tipo: TipoArrastreFila::Cola,
                                        indice,
                                    },
                                    move |_, _, _, cx| {
                                        indice_fantasma_asa.set(indice);
                                        let fantasma = FantasmaFilaGpui {
                                            indice: indice_fantasma_asa.clone(),
                                            inicial: indice,
                                            titulo: titulo_fantasma.clone(),
                                            subtitulo: subtitulo_fantasma.clone(),
                                            duracion: dur_fantasma.clone(),
                                            es_favorito,
                                            es_actual: es_actual,
                                            reproduciendo,
                                            ancho: ancho_fantasma,
                                            acento,
                                            sobre_acento,
                                        };
                                        let entidad = cx.new(|_| fantasma);
                                        *celda_fantasma_asa.borrow_mut() =
                                            Some(entidad.downgrade());
                                        entidad
                                    },
                                );
                            } else {
                                asa = asa.opacity(0.3);
                            }
                            asa
                        };

                        let id_fila = SharedString::from(format!("cola-fila-{indice}"));
                        let mut fila = div()
                            .group(id_fila.clone())
                            .id(id_fila.clone())
                            .relative()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .w_full()
                            .max_w(px(ANCHO_MAX_LISTA_PISTAS))
                            .h(px(ALTO_FILA_LISTA))
                            .px(px(ESPACIO_M))
                            .gap(px(ESPACIO_M))
                            .child(resalte_fila(
                                id_fila,
                                hover_fila,
                                seleccionada || es_cursor,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_shrink_0()
                                    .gap(px(ESPACIO_S))
                                    .child(asa)
                                    .child(numero_fila(indice + 1)),
                            );
                        if modo_seleccion {
                            fila = fila.child(casilla_seleccion(marcada, acento, color_tenue));
                        }
                        if es_favorito {
                            fila = fila.child(estrella(acento));
                        }
                        fila = fila
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap(px(ESPACIO_S))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .min_w(px(0.0))
                                            .child(titulo_fila(
                                                titulo,
                                                es_actual,
                                                color_texto,
                                                acento,
                                                sobre_acento,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(TEXTO_S))
                                            .text_color(color_tenue)
                                            .child(subtitulo),
                                    ),
                            )
                            .child(duracion_fila(dur, color_tenue))
                            .child(indicador_o_reproducir(es_actual, reproduciendo, acento));
                        if es_cursor {
                            fila = fila.child(marca_cursor_fila(
                                celda_cursor_fila,
                                ZonaLista::Cola,
                                indice,
                            ));
                        }
                        let mut fila = if arrastrando { fila.opacity(0.0) } else { fila };
                        fila = fila
                            .on_click(move |evento, window, cx| {
                                if cx.has_active_drag() {
                                    return;
                                }
                                debil_click
                                    .update(cx, |this, cx| {
                                        if this.clic_seleccion(
                                            &AmbitoGpui::Cola,
                                            &ruta,
                                            &orden_click,
                                            evento.modifiers().shift,
                                            cx,
                                        ) {
                                            return;
                                        }
                                        this.activar_pista_o_abrir(
                                            &ruta,
                                            window,
                                            cx,
                                            |this, cx| {
                                                this.reproducir_en_cola(indice, cx);
                                            },
                                        );
                                        cx.notify();
                                    })
                                    .ok();
                            })
                            .on_mouse_down(MouseButton::Right, move |evento, _window, cx| {
                                debil_menu
                                    .update(cx, |this, cx| {
                                        if this.hay_seleccion(&AmbitoGpui::Cola)
                                            && !this.busqueda_activa()
                                        {
                                            this.abrir_menu_seleccion(evento.position, cx);
                                        } else {
                                            this.abrir_menu_cancion(
                                                ruta_menu.clone(),
                                                titulo_menu.clone(),
                                                OrigenCancionGpui::Cola,
                                                Some(indice),
                                                None,
                                                None,
                                                evento.position,
                                                cx,
                                            );
                                        }
                                    })
                                    .ok();
                                cx.stop_propagation();
                            });
                        div()
                            .flex()
                            .justify_center()
                            .w_full()
                            .h(px(ALTO_FILA_LISTA))
                            .flex_shrink_0()
                            .child(fila)
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            },
        );
        let bounds_arrastre = self.bounds_lista_arrastre.clone();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .child(lista)
                    .child(captura_bounds_lista(bounds_arrastre)),
            )
            .into_any_element()
    }
}

/// Fila fantasma que sigue al puntero durante el arrastre de filas.
pub(crate) struct FantasmaFilaGpui {
    pub indice: Rc<Cell<usize>>,
    pub inicial: usize,
    pub titulo: String,
    pub subtitulo: String,
    pub duracion: String,
    pub es_favorito: bool,
    pub es_actual: bool,
    pub reproduciendo: bool,
    pub ancho: f32,
    pub acento: Hsla,
    pub sobre_acento: Hsla,
}

impl Render for FantasmaFilaGpui {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let posicion = self.indice.get();
        let mut contenido = div()
            .flex()
            .items_center()
            .w_full()
            .h_full()
            .px(px(ESPACIO_L))
            .gap(px(ESPACIO_M))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(ESPACIO_S))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(ANCHO_ASA))
                            .h_full()
                            .child(
                                svg()
                                    .path(RUTA_ICONO_ARRASTRAR)
                                    .size(px(LADO_ICONO))
                                    .text_color(self.acento),
                            ),
                    )
                    .child(numero_fila(posicion + 1)),
            );
        if self.es_favorito {
            contenido = contenido.child(estrella(self.acento));
        }
        contenido = contenido
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap(px(ESPACIO_S))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .min_w(px(0.0))
                            .child(titulo_fila(
                                self.titulo.clone(),
                                self.es_actual,
                                color(crate::tema::texto()),
                                self.acento,
                                self.sobre_acento,
                            )),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(TEXTO_S))
                            .text_color(color(texto_tenue()))
                            .child(self.subtitulo.clone()),
                    ),
            )
            .child(duracion_fila(self.duracion.clone(), color(texto_tenue())))
            .child(indicador_o_reproducir(
                self.es_actual,
                self.reproduciendo,
                self.acento,
            ));
        div()
            .relative()
            .w(px(self.ancho))
            .h(px(ALTO_FILA_LISTA))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(self.ancho))
                    .h(px(ALTO_FILA_LISTA))
                    .flex()
                    .items_center()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(color(borde()))
                    .bg(color(crate::tema::panel()))
                    .shadow(vec![
                        BoxShadow {
                            color: crate::comps::tokens::con_alfa(0x000000, 0x4D),
                            offset: point(px(0.0), px(8.0)),
                            blur_radius: px(20.0),
                            spread_radius: px(0.0),
                            inset: false,
                        },
                        BoxShadow {
                            color: crate::comps::tokens::con_alfa(0x000000, 0x26),
                            offset: point(px(0.0), px(18.0)),
                            blur_radius: px(34.0),
                            spread_radius: px(0.0),
                            inset: false,
                        },
                    ])
                    .child(contenido),
            )
            .with_animation(
                SharedString::from(format!("fantasma_fila_{}", self.inicial)),
                gpui::Animation::new(std::time::Duration::from_millis(140)),
                |el, delta| el.opacity(0.75 + 0.25 * delta),
            )
    }
}

fn anillo_cursor(acento: Hsla) -> Div {
    div()
        .absolute()
        .inset(px(-2.0))
        .rounded(px(6.0))
        .border_2()
        .border_color(acento)
}

fn portada_con_marco_lista(
    caratula: Option<&PathBuf>,
    lado: f32,
    borde: Hsla,
    fondo: Hsla,
) -> Div {
    crate::ui::caratulas::portada_con_marco(caratula, lado, borde, fondo)
}

fn captura_bounds_lista(celda: Rc<Cell<Bounds<Pixels>>>) -> AnyElement {
    canvas(
        move |bounds, _, _| celda.set(bounds),
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

pub(crate) fn estado_vacio(
    mensaje: impl Into<SharedString>,
    ayuda: Option<&'static str>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .items_center()
        .justify_center()
        .gap(px(ESPACIO_S))
        .child(
            div()
                .text_size(px(TEXTO_M))
                .text_color(color(texto_tenue()))
                .child(mensaje.into()),
        )
        .when_some(ayuda, |el, ayuda| {
            el.child(
                div()
                    .text_size(px(TEXTO_S))
                    .text_color(color(texto_tenue()))
                    .child(ayuda),
            )
        })
        .into_any_element()
}

pub(crate) fn estado_con_quitar_busqueda(
    mensaje: &'static str,
    ayuda: Option<&'static str>,
    con_busqueda: bool,
    paleta: PaletaAlbum,
    foco_quitar: Option<FocusHandle>,
    cx: &mut Context<Raiz>,
) -> AnyElement {
    let debil = cx.entity().downgrade();
    let mut textos = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(ESPACIO_S))
        .child(
            div()
                .text_size(px(TEXTO_M))
                .text_color(color(texto_tenue()))
                .child(mensaje),
        );
    if let Some(ayuda) = ayuda {
        textos = textos.child(
            div()
                .text_size(px(TEXTO_S))
                .text_color(color(texto_tenue()))
                .child(ayuda),
        );
    }
    let mut contenedor = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .items_center()
        .justify_center()
        .gap(px(ESPACIO_M))
        .child(textos);
    if con_busqueda {
        contenedor = contenedor.child(barra_quitar_busqueda_compacta(
            "quitar_busqueda_vacio",
            paleta,
            debil,
            cx,
            foco_quitar,
        ));
    }
    contenedor.into_any_element()
}

pub(crate) fn barra_quitar_busqueda_compacta(
    id: &'static str,
    paleta: PaletaAlbum,
    debil: gpui::WeakEntity<Raiz>,
    cx: &mut Context<Raiz>,
    foco: Option<FocusHandle>,
) -> BotonRetro {
    let _ = cx;
    let boton = BotonRetro::nuevo(id, cadena(Clave::ComunQuitarBusqueda))
        .tamano(TamanoBoton::Sm)
        .icono(RUTA_ICONO_BORRAR_LETRAS)
        .colores(colores_secundario(&paleta))
        .on_click(move |_, window, cx| {
            debil
                .update(cx, |this, cx| this.cerrar_buscador(window, cx))
                .ok();
        });
    match foco {
        Some(foco) => boton.foco(foco),
        None => boton,
    }
}

fn barra_quitar_busqueda(
    id: &'static str,
    paleta: PaletaAlbum,
    debil: gpui::WeakEntity<Raiz>,
    cx: &mut Context<Raiz>,
    foco: Option<FocusHandle>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .px(px(ESPACIO_L))
        .pt(px(ESPACIO_M))
        .pb(px(ESPACIO_S))
        .bg(color(paleta.fondo))
        .child(barra_quitar_busqueda_compacta(id, paleta, debil, cx, foco))
        .into_any_element()
}

pub(crate) fn colores_primario(paleta: &PaletaAlbum) -> ColoresBoton {
    ColoresBoton {
        background: color(paleta.acento),
        foreground: color(paleta.sobre_acento),
        hover_background: color(paleta.acento),
        border: None,
    }
}

pub(crate) fn colores_secundario(paleta: &PaletaAlbum) -> ColoresBoton {
    ColoresBoton {
        background: color(paleta.panel_alt),
        foreground: color(paleta.texto),
        hover_background: color(paleta.borde),
        border: Some(color(paleta.borde)),
    }
}

