//! Vistas del shell GPUI por categoría: álbumes, artistas, canciones,
//! favoritos, listas y cola.

use crate::tema::{TEXTO_S, TEXTO_M};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::Cell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnimationExt as _, AnyElement, BoxShadow, Bounds, Context, CursorStyle, Div, FocusHandle,
    Hsla, IntoElement, MouseButton, ParentElement, Pixels, Render, SharedString, SpringAnimation,
    SpringConfig, SpringPlayback, Styled, Window, canvas, div, point, svg,
};
use crate::comps::tokens::px;
use gpui::prelude::*;

use crate::ajustes::CategoriaColeccion;
use crate::coleccion::models::Pista;
use crate::comps::controles::{BotonRetro, ColoresBoton, TamanoBoton};
use crate::comps::interaccion::Marquesina;
use crate::comps::scroll::{
    BarraScroll, RuedaSuave, lista_virtual, lista_virtual_con_tope, muestreo_scroll,
    sombra_superior_bajo_barra,
};
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, ALTO_INSIGNIA, ICONO_M, ICONO_S, INTERLINEADO_INSIGNIA,
    LADO_BOTON_ICONO_PEQUENO, LADO_PORTADA_LISTA, a_diseno, alto_linea,
    familia_ui, sombra_resplandor_album,
};
use crate::tema::{ANCHO_MAX_LISTA_PISTAS, borde, panel_alt, texto_tenue};
use crate::ui::caratulas::{portada, portada_sin_fundido};
use crate::ui::indicador::{
    casilla_seleccion, duracion_fila, estrella, indicador_o_reproducir, marca_cursor_fila,
    numero_fila, resalte_fila, titulo_fila,
};
use crate::ui::menus::OrigenCancion;
use crate::ui::raiz::{
    ArrastreAlbum, ArrastreFila, BotonTarjetaAlbum, EstadoCarga, Raiz, TipoArrastreFila, Vista,
};
use crate::ui::reproductor::barra_play::espacio_barra_play;
use crate::ui::seleccion::{Ambito, CursorLista, ZonaLista};
use crate::ui::tema::color;
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::play::cola::Cola;
use crate::recursos::{
    RUTA_ICONO_ARRASTRAR, RUTA_ICONO_BORRAR_LETRAS, RUTA_ICONO_EDITAR,
    RUTA_ICONO_EXPORTAR, RUTA_ICONO_FAVORITO_LLENO, RUTA_ICONO_FAVORITOS,
    RUTA_ICONO_IMPORTAR, RUTA_ICONO_LISTA_REP, RUTA_ICONO_MAS, RUTA_ICONO_MEZCLAR,
    RUTA_ICONO_PAUSA, RUTA_ICONO_PLAY,
};
use crate::sesion::OrigenCola;
use crate::tema::LADO_PORTADA;
use crate::utils::formatear::{duracion, plural};

const ALTO_TARJETA_ALBUM: f32 = LADO_PORTADA + 42.0;
/// Hueco reducido entre el título y el artista de la tarjeta de álbum.
const GAP_TITULO_ARTISTA_ALBUM: f32 = 2.0;
pub(crate) const ALTO_FILA_ALBUM: f32 = ALTO_TARJETA_ALBUM + ESPACIO_L;
const SEPARACION_GRILLA: f32 = ESPACIO_L;
pub(crate) const MARGEN_GRILLA: f32 = ESPACIO_L;
const ALTO_FILA_LISTA: f32 = 52.0;
const ANCHO_MIN_TARJETA: f32 = 200.0;
const ALTO_TARJETA_ARTISTA: f32 = 56.0;
const SEPARACION_ARTISTAS: f32 = ESPACIO_L;
const MARGEN_ARTISTAS: f32 = ESPACIO_L;
const ANCHO_ARTISTA_CANCION: f32 = 200.0;
const ANCHO_ASA: f32 = 18.0;

/// Columnas de la rejilla de Álbumes para un ancho de contenido dado.
pub(crate) fn columnas_albumes(ancho_contenido: f32) -> usize {
    let ancho = (ancho_contenido - 2.0 * MARGEN_GRILLA).max(LADO_PORTADA);
    (((ancho + SEPARACION_GRILLA) / (LADO_PORTADA + SEPARACION_GRILLA)).floor() as usize).max(1)
}

/// Alto reservado para el rótulo de cada sección de la lista de Álbumes.
pub(crate) const ALTO_CABECERA_SECCION_ALBUMES: f32 = 36.0;
/// Grosor de la línea divisoria entre secciones.
const ALTO_DIVISOR_ALBUMES: f32 = 1.0;

/// Insignia redonda con el recuento de una tarjeta de artista o lista.
fn insignia_contador(cantidad: usize, fondo: Hsla, color_texto: Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .h(px(ALTO_INSIGNIA))
        .px(px(ESPACIO_S))
        .rounded_full()
        .bg(fondo)
        .text_size(px(TEXTO_M))
        .line_height(px(alto_linea(TEXTO_M, INTERLINEADO_INSIGNIA)))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(color_texto)
        .child(cantidad.to_string())
}

impl Raiz {
    pub(crate) fn render_vista(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.ajustar_cursor_valido();
        let en_rejilla_albumes = matches!(&self.vista, Vista::Principal)
            && self.categoria == CategoriaColeccion::Albumes;
        if !en_rejilla_albumes {
            self.olvidar_fundido_rejilla_albumes();
            self.cache_caratulas
                .update(cx, |cache, _| cache.limpiar_visibles());
        }
        let vista = self.vista.clone();
        match vista {
            Vista::Album(indice) => {
                let paleta = self.paleta_interfaz(cx);
                self.render_album(indice, paleta, window, cx)
            }
            Vista::Artista(artista) => {
                let paleta = self.paleta_interfaz(cx);
                self.render_artista(&artista, paleta, window, cx)
            }
            Vista::Lista(id) => {
                let paleta = self.paleta_interfaz(cx);
                self.render_lista_pagina(id, paleta, window, cx)
            }
            Vista::Principal => {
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
                    window.scale_factor() * crate::tema::escala_ui(),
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
        self.salir_cola_temporal();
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
        // Las carátulas visibles se marcan al final; si hay un estado vacío no
        // debe quedar protegida la selección anterior.
        self.cache_caratulas
            .update(cx, |cache, _| cache.limpiar_visibles());
        // Si se suelta fuera de la ventana no llega `on_mouse_up`: al acabar el
        // arrastre de GPUI se aplica el destino pendiente en el siguiente render.
        if self.arrastre_album.is_some() && !cx.has_active_drag() {
            self.soltar_arrastre_album(cx);
        }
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
        let favoritos_visibles = self.albumes_favoritos_visibles();
        let indices = self.indices_visibles();
        if indices.is_empty() && favoritos_visibles.is_empty() {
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
            (a_diseno(f32::from(window.viewport_size().width)) - self.ancho_lateral).max(1.0);
        let columnas_deseadas = columnas_albumes(ancho_contenido);
        let (columnas, opacidad_rejilla, interactiva) =
            self.preparar_fundido_rejilla_albumes(columnas_deseadas, cx);
        let columnas = columnas.max(1);
        self.columnas_albumes = columnas;
        let pista_actual = self.cola.actual().map(|pista| pista.ruta.clone());
        let debil = cx.entity().downgrade();
        let fondo_pagina = color(paleta.fondo);

        let offset_y = a_diseno(f32::from(self.handle_albumes.offset().y));
        let scroll_top = -offset_y;
        let permite_reordenar = self.puede_reordenar_favoritos();
        let hay_favoritos = !favoritos_visibles.is_empty();
        let arrastrando = self.arrastre_album.is_some();
        let plan_favoritos = match self.arrastre_album.as_ref() {
            Some(estado) => plan_huecos_favoritos(
                &favoritos_visibles,
                columnas,
                estado.desde_favoritos,
                estado.sobre_favoritos,
                estado.insercion,
                permite_reordenar,
            ),
            None => PlanHuecosFavoritos::sin_arrastre(favoritos_visibles.len(), columnas),
        };
        let mostrar_seccion = hay_favoritos;
        let filas_favoritos = if mostrar_seccion {
            plan_favoritos.filas
        } else {
            0
        };
        let total_favoritos = favoritos_visibles.len();
        let filas_grilla = indices.len().div_ceil(columnas);
        let disposicion = disposicion_albumes(
            mostrar_seccion,
            filas_favoritos,
            filas_grilla,
            columnas,
            ancho_contenido,
        );
        self.inicio_filas_favoritas_albumes = disposicion.inicio_filas_favoritas;
        self.inicio_filas_grilla_albumes = disposicion.inicio_filas_grilla;

        let estilo = EstiloTarjetaAlbum {
            paleta,
            acento,
            pista_actual,
            origen_cola: self.origen_cola.clone(),
            reproduciendo,
            resplandor,
            hover: hover_actual,
            cursor: cursor_grid,
            modo_teclado: modo_teclado_grid,
            interactiva,
            debil: debil.clone(),
            recien_soltado: self.album_soltado,
            portada_sin_fundido: self.albumes_sin_fundido_portada.clone(),
            album_con_boton_foco: if self.modo_teclado {
                self.album_foco_accion
            } else {
                None
            },
        };

        let alto_vista = a_diseno(f32::from(window.viewport_size().height));
        let overscan = ALTO_FILA_ALBUM;
        let visible_ini = (scroll_top - overscan).max(0.0);
        let visible_fin = scroll_top + alto_vista + overscan;

        let mut bloques: Vec<AnyElement> = Vec::new();
        let mut caratulas_visibles: Vec<PathBuf> = Vec::new();

        if mostrar_seccion {
            if disposicion.inicio_favoritos <= visible_fin
                && disposicion.inicio_favoritos + ALTO_CABECERA_SECCION_ALBUMES >= visible_ini
            {
                bloques.push(bloque_cabecera_albumes(
                    disposicion.inicio_favoritos,
                    disposicion.ancho_fila,
                    SharedString::from(cadena(Clave::CategoriaFavoritos).to_uppercase()),
                    acento,
                ));
            }
            if plan_favoritos.slots > 0 {
                let fila_ini = if visible_ini <= disposicion.inicio_filas_favoritas {
                    0
                } else {
                    (((visible_ini - disposicion.inicio_filas_favoritas) / ALTO_FILA_ALBUM)
                        .floor() as usize)
                        .min(plan_favoritos.filas)
                };
                let fila_fin = ((((visible_fin - disposicion.inicio_filas_favoritas).max(0.0))
                    / ALTO_FILA_ALBUM)
                    .ceil() as usize)
                    .min(plan_favoritos.filas);
                let inicio_slot = fila_ini * columnas;
                let fin_slot = (fila_fin * columnas).min(plan_favoritos.slots);
                for slot in inicio_slot..fin_slot {
                    let izquierda = disposicion.izquierda_bloque
                        + (slot % columnas) as f32 * (LADO_PORTADA + SEPARACION_GRILLA);
                    let arriba = disposicion.inicio_filas_favoritas
                        + (slot / columnas) as f32 * ALTO_FILA_ALBUM;
                    if plan_favoritos.hueco_destino == Some(slot) {
                        let hueco = hueco_album(
                            paleta,
                            acento,
                            "hueco-destino",
                            slot,
                        );
                        bloques.push(envolver_muelle_album(
                            "fav-hueco-destino",
                            izquierda,
                            arriba,
                            true,
                            hueco,
                        ));
                        continue;
                    }
                    let compacto = plan_favoritos.hueco_origen.is_some()
                        && plan_favoritos.hueco_destino.is_some();
                    let subyacente = if compacto {
                        let origen = plan_favoritos.hueco_origen.unwrap_or(0);
                        let destino = plan_favoritos.hueco_destino.unwrap_or(0);
                        let mut restante = if slot < destino {
                            slot
                        } else {
                            slot.saturating_sub(1)
                        };
                        if restante >= origen {
                            restante += 1;
                        }
                        restante
                    } else {
                        match plan_favoritos.hueco_destino {
                            Some(hueco) if slot > hueco => slot - 1,
                            _ => slot,
                        }
                    };
                    if plan_favoritos.hueco_origen == Some(subyacente) {
                        // El hueco de origen no se pinta: solo se marca dónde
                        // va a caer la tarjeta.
                        continue;
                    }
                    let Some((posicion_guardada, album_indice)) =
                        favoritos_visibles.get(subyacente).copied()
                    else {
                        continue;
                    };
                    let Some(album) = self.coleccion.albums.get(album_indice) else {
                        continue;
                    };
                    if let Some(ruta) = &album.caratula {
                        caratulas_visibles.push(ruta.clone());
                    }
                    let tarjeta = construir_tarjeta_album(
                        album_indice,
                        album,
                        Some(subyacente),
                        Some(posicion_guardada),
                        false,
                        &estilo,
                    );
                    bloques.push(envolver_muelle_album(
                        &format!("fav-{album_indice}"),
                        izquierda,
                        arriba,
                        arrastrando,
                        tarjeta,
                    ));
                }
            }
        }

        if let Some(y) = disposicion.divisor_y
            && y <= visible_fin
            && y + ALTO_DIVISOR_ALBUMES >= visible_ini
        {
            bloques.push(bloque_divisor_albumes(y, disposicion.ancho_fila));
        }
        if let Some(y) = disposicion.inicio_todos
            && y <= visible_fin
            && y + ALTO_CABECERA_SECCION_ALBUMES >= visible_ini
        {
            bloques.push(bloque_cabecera_albumes(
                y,
                disposicion.ancho_fila,
                SharedString::from(cadena(Clave::AlbumesTodos)),
                acento,
            ));
        }

        if filas_grilla > 0 {
            let inicio = disposicion.inicio_filas_grilla;
            let fila_ini = if visible_ini <= inicio {
                0
            } else {
                (((visible_ini - inicio) / ALTO_FILA_ALBUM).floor() as usize).min(filas_grilla)
            };
            let fila_fin = ((((visible_fin - inicio).max(0.0)) / ALTO_FILA_ALBUM).ceil() as usize)
                .min(filas_grilla);
            for fila in fila_ini..fila_fin {
                let inicio_celdas = fila * columnas;
                let fin_celdas = (inicio_celdas + columnas).min(indices.len());
                let mut celdas = Vec::with_capacity(fin_celdas.saturating_sub(inicio_celdas));
                for posicion in inicio_celdas..fin_celdas {
                    let indice = indices[posicion];
                    let Some(album) = self.coleccion.albums.get(indice) else {
                        continue;
                    };
                    if let Some(ruta) = &album.caratula {
                        caratulas_visibles.push(ruta.clone());
                    }
                    celdas.push(construir_tarjeta_album(
                        indice,
                        album,
                        Some(total_favoritos + posicion),
                        None,
                        false,
                        &estilo,
                    ));
                }
                let y = inicio + fila as f32 * ALTO_FILA_ALBUM;
                bloques.push(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(y))
                        .h(px(ALTO_FILA_ALBUM))
                        .px(px(MARGEN_GRILLA))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .gap(px(SEPARACION_GRILLA))
                                .w(px(disposicion.ancho_fila))
                                .h(px(ALTO_TARJETA_ALBUM))
                                .children(celdas),
                        )
                        .into_any_element(),
                );
            }
        }

        self.cache_caratulas
            .update(cx, |cache, _| cache.marcar_visibles(&caratulas_visibles));
        let alto_barra = espacio_barra_play(self.factor_seek.get());
        let contenido = div()
            .relative()
            .flex_shrink_0()
            .w_full()
            .h(px(disposicion.alto_total + alto_barra))
            .opacity(opacidad_rejilla)
            .children(bloques)
            .into_any_element();

        let offset = self.handle_albumes.offset();
        let sombra_sup = offset.y < px(-0.5);
        let handle_scroll = self.handle_albumes.clone();
        let handle_rueda = self.handle_albumes.clone();
        let handle_barra = self.handle_albumes.clone();
        let handle_muestreo = self.handle_albumes.clone();
        let bounds_lista = self.bounds_lista_albumes.clone();
        let entidad_muestreo = debil.clone();
        let offset_pintado = offset_y;
        let muestreo = muestreo_scroll(handle_muestreo, move |offset, _window, app| {
            let nuevo = a_diseno(f32::from(offset.y));
            if (nuevo - offset_pintado).abs() > 0.5 {
                entidad_muestreo
                    .update(app, |_this, cx| cx.notify())
                    .ok();
            }
        });

        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .child(
                div()
                    .id("album-scroll")
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&handle_scroll)
                    .child(contenido),
            )
            .child(captura_bounds_lista(bounds_lista))
            .child(muestreo)
            .child(sombra_superior_bajo_barra(
                "albumes-sup",
                fondo_pagina,
                sombra_sup,
            ))
            .child(RuedaSuave::nueva("rueda_albumes", handle_rueda).respetar_bloqueo())
            .child(
                BarraScroll::vertical_con_acento("barra_albumes", handle_barra, acento)
                    .respetar_bloqueo()
                    .con_inset_superior(ALTO_BARRA_TITULO)
                    .con_inset_inferior(alto_barra),
            )
            .into_any_element()
    }

    // -----------------------------------------------------------------
    // Artistas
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
            (a_diseno(f32::from(window.viewport_size().width)) - self.ancho_lateral).max(1.0);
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
            "lista-artistas",
            filas,
            &self.handle_artistas,
            ALTO_BARRA_TITULO,
            espacio_barra_play(self.factor_seek.get()),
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
                                .child(insignia_contador(
                                    cantidad,
                                    color(crate::tema::panel_alt()),
                                    texto_tarjeta_tenue,
                                ));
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
    // Canciones y Favoritos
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
            if self.busqueda_activa() {
                let foco_quitar = Some(self.focos_accion_contenido[0].clone());
                return estado_con_quitar_busqueda(
                    cadena(Clave::ComunSinResultados),
                    Some(cadena(Clave::CancionesSinResultadosDetalle)),
                    true,
                    paleta_para_botones,
                    foco_quitar,
                    cx,
                );
            }
            if self.estado == EstadoCarga::Vacio || self.coleccion.total_pistas == 0 {
                return estado_vacio(cadena(Clave::AlbumesSinMusica), None);
            }
            return estado_vacio(
                cadena(Clave::ComunSinCanciones),
                Some(cadena(Clave::CancionesVaciasDetalle)),
            );
        }
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let color_numero = color(paleta.texto_numero());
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
        let fila_hover = self.fila_hover;
        let favoritas: Arc<Vec<bool>> = Arc::new(
            pistas.iter().map(|p| self.es_favorito(&p.ruta)).collect(),
        );
        let ambito = Ambito::Canciones;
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
                "lista-canciones",
                total,
                &self.handle_canciones,
                espacio_barra_play(self.factor_seek.get()),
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
                            let es_hover =
                                fila_hover == Some((ZonaLista::Canciones, indice));
                            let debil = debil_filas.clone();
                            let debil_menu = debil_filas.clone();
                            let debil_hover = debil_filas.clone();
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
                                .child(numero_fila(indice + 1, color_numero));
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
                                .children(indicador_o_reproducir(
                                    es_actual,
                                    reproduciendo,
                                    es_cursor || es_hover,
                                    acento,
                                ))
                                .child(duracion_fila(dur, color_tenue));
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
                                                &Ambito::Canciones,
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
                                            if this.hay_seleccion(&Ambito::Canciones)
                                                && !this.busqueda_activa()
                                            {
                                                this.abrir_menu_seleccion(evento.position, cx);
                                            } else {
                                                this.abrir_menu_cancion(
                                                    ruta_menu.clone(),
                                                    titulo_menu.clone(),
                                                    OrigenCancion::General,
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
                                                ZonaLista::Canciones,
                                                indice,
                                                *dentro,
                                                cx,
                                            )
                                        })
                                        .ok();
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
        if self.estado == EstadoCarga::Vacio || self.coleccion.total_pistas == 0 {
            return estado_vacio(cadena(Clave::AlbumesSinMusica), None);
        }
        let pistas = self.favoritos_visibles();
        let total = pistas.len();
        let fondo_pagina = color(paleta.fondo);
        if total == 0 {
            let (mensaje, ayuda) = if self.favoritos.esta_vacio() {
                (
                    cadena(Clave::FavoritosVacios),
                    Some(cadena(Clave::FavoritosVaciosDetalle)),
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
        let fila_hover = self.fila_hover;
        let ambito = Ambito::Favoritos;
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
            "lista-favoritos",
            total,
            &self.handle_favoritos,
            espacio_barra_play(self.factor_seek.get()),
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
                        let es_hover =
                            fila_hover == Some((ZonaLista::Favoritos, indice));
                        let debil = debil_filas.clone();
                        let debil_menu = debil_filas.clone();
                        let debil_hover = debil_filas.clone();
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
                            .children(indicador_o_reproducir(
                                es_actual,
                                reproduciendo,
                                es_cursor || es_hover,
                                acento,
                            ))
                            .child(duracion_fila(dur, color_tenue));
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
                                            &Ambito::Favoritos,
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
                                        if this.hay_seleccion(&Ambito::Favoritos)
                                            && !this.busqueda_activa()
                                        {
                                            this.abrir_menu_seleccion(evento.position, cx);
                                        } else {
                                            this.abrir_menu_cancion(
                                                ruta_menu.clone(),
                                                titulo_menu.clone(),
                                                OrigenCancion::Favoritos,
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
                                            ZonaLista::Favoritos,
                                            indice,
                                            *dentro,
                                            cx,
                                        )
                                    })
                                    .ok();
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
                        .icono(RUTA_ICONO_EXPORTAR)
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
    // Listas y cola (con selección, menú y arrastre)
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

        let crear = |id: &'static str, debil: gpui::WeakEntity<Raiz>, foco: FocusHandle| {
            BotonRetro::nuevo(id, cadena(Clave::ComunCrear))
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
                })
        };
        let importar = |id: &'static str, debil: gpui::WeakEntity<Raiz>, foco: FocusHandle| {
            BotonRetro::nuevo(id, cadena(Clave::ComunImportar))
                .tamano(TamanoBoton::Sm)
                .icono(RUTA_ICONO_IMPORTAR)
                .colores(colores_secundario(&paleta))
                .foco(foco)
                .on_click(move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.importar_listas(cx))
                        .ok();
                })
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
                        .text_size(px(TEXTO_M))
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
                    debil.clone(),
                    focos_accion[0].clone(),
                ))
                .child(importar(
                    "listas_vacias_importar",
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
                debil.clone(),
                focos_accion[0].clone(),
            ))
            .child(importar(
                "listas_importar",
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
            (a_diseno(f32::from(window.viewport_size().width)) - self.ancho_lateral).max(1.0);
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
            "lista-listas",
            filas,
            &self.handle_artistas,
            espacio_barra_play(self.factor_seek.get()),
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
                                Some(ruta) => {
                                    portada(Some(ruta), LADO_PORTADA_LISTA, panel_alt_c)
                                }
                                None => div()
                                    .size(px(LADO_PORTADA_LISTA))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(6.0))
                                    .bg(panel_alt_c)
                                    .child(
                                        svg()
                                            .path(RUTA_ICONO_LISTA_REP)
                                            .size(px(ICONO_M))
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
                                .child(insignia_contador(cantidad, panel_alt_c, tenue_c))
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
                                            this.vista = Vista::Lista(id);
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
        let color_numero = color(paleta.texto_numero());
        let hover_fila = color(paleta.hover_fila());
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
                a_diseno(f32::from(window.viewport_size().width)),
                self.ancho_lateral,
            ),
            window,
        );
        self.alto_titulo_detalle =
            lineas.len().max(1) as f32 * crate::tema::alto_titulo_h4();
        let handle = self.scroll_unificado.clone();
        let desplazamiento = a_diseno(f32::from(-handle.offset().y)).max(0.0);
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
                        .update(cx, |this, cx| this.reproducir_lista(id, true, cx))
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
                            this.reproducir_lista(id, false, cx);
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
        let fila_hover = self.fila_hover;
        let ambito = Ambito::Lista(id);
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
            let ancho = a_diseno(f32::from(self.bounds_detalle.get().size.width));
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
            let es_hover = fila_hover == Some((ZonaLista::Lista, indice));
            let arrastrando = activo_arrastre
                && self.arrastre_fila.as_ref().is_some_and(|a| {
                    a.tipo == TipoArrastreFila::Lista && a.indice == indice
                });
            let debil_click = debil.clone();
            let debil_menu = debil.clone();
            let debil_hover = debil.clone();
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
                            .size(px(ICONO_M))
                            .text_color(acento),
                    );
                if activo_arrastre {
                    asa = asa.on_drag(
                        ArrastreFila {
                            tipo: TipoArrastreFila::Lista,
                            indice,
                        },
                        move |_, _, _, cx| {
                            indice_fantasma_asa.set(indice);
                            let fantasma = FantasmaFila {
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
                                color_numero,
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
                        .child(numero_fila(indice + 1, color_numero)),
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
                .children(indicador_o_reproducir(
                    es_actual,
                    reproduciendo,
                    es_cursor || es_hover,
                    acento,
                ))
                .child(duracion_fila(dur, color_tenue));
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
                                &Ambito::Lista(id),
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
                            if this.hay_seleccion(&Ambito::Lista(id))
                                && !this.busqueda_activa()
                            {
                                this.abrir_menu_seleccion(evento.position, cx);
                            } else {
                                this.abrir_menu_cancion(
                                    ruta_menu.clone(),
                                    titulo_menu.clone(),
                                    OrigenCancion::Lista,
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
                })
                .on_hover(move |dentro, _window, cx| {
                    debil_hover
                        .update(cx, |this, cx| {
                            this.fijar_hover_fila(
                                ZonaLista::Lista,
                                indice,
                                *dentro,
                                cx,
                            )
                        })
                        .ok();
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
            .id("lista-scroll")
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
            .child(RuedaSuave::nueva("rueda_detalle_lista", handle_rueda).respetar_bloqueo())
            .child(
                BarraScroll::vertical_con_acento("barra_detalle_lista", handle_barra, acento)
                    .respetar_bloqueo()
                    .con_inset_superior(ALTO_BARRA_TITULO)
                    .con_inset_inferior(alto_barra),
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
        let fila_hover = self.fila_hover;
        let debil = cx.entity().downgrade();
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let color_texto = color(paleta.texto);
        let color_tenue = color(paleta.texto_tenue);
        let color_numero = color(paleta.texto_numero());
        let hover_fila = color(paleta.hover_fila());
        let debil_filas = debil.clone();
        let cursor = self.cursor_lista.clone();
        let modo_teclado = self.modo_teclado;
        let celda_cursor = self.bounds_fila_cursor.clone();
        let modo_seleccion = self.hay_seleccion(&Ambito::Cola);
        let seleccionadas: Arc<Vec<bool>> = Arc::new(
            pistas
                .iter()
                .map(|p| self.esta_seleccionada(&Ambito::Cola, &p.ruta))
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
            let ancho = a_diseno(f32::from(self.bounds_lista_arrastre.get().size.width));
            let ancho = if ancho > 0.0 { ancho } else { 480.0 };
            ancho.min(ANCHO_MAX_LISTA_PISTAS)
        };

        let lista = lista_virtual_con_tope(
            "lista-cola",
            total,
            &self.handle_cola,
            ALTO_BARRA_TITULO,
            espacio_barra_play(self.factor_seek.get()),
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
                        let es_hover = fila_hover == Some((ZonaLista::Cola, indice));
                        let arrastrando = activo_arrastre
                            && cx.has_active_drag()
                            && arrastre_actual.as_ref().is_some_and(|a| {
                                a.tipo == TipoArrastreFila::Cola && a.indice == indice
                            });
                        let debil_click = debil_filas.clone();
                        let debil_menu = debil_filas.clone();
                        let debil_hover = debil_filas.clone();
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
                                        .size(px(ICONO_M))
                                        .text_color(acento),
                                );
                            if activo_arrastre {
                                asa = asa.on_drag(
                                    ArrastreFila {
                                        tipo: TipoArrastreFila::Cola,
                                        indice,
                                    },
                                    move |_, _, _, cx| {
                                        indice_fantasma_asa.set(indice);
                                        let fantasma = FantasmaFila {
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
                                            color_numero,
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
                                    .child(numero_fila(indice + 1, color_numero)),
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
                            .children(indicador_o_reproducir(
                                es_actual,
                                reproduciendo,
                                es_cursor || es_hover,
                                acento,
                            ))
                            .child(duracion_fila(dur, color_tenue));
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
                                            &Ambito::Cola,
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
                                        if this.hay_seleccion(&Ambito::Cola)
                                            && !this.busqueda_activa()
                                        {
                                            this.abrir_menu_seleccion(evento.position, cx);
                                        } else {
                                            this.abrir_menu_cancion(
                                                ruta_menu.clone(),
                                                titulo_menu.clone(),
                                                OrigenCancion::Cola,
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
                            })
                            .on_hover(move |dentro, _window, cx| {
                                debil_hover
                                    .update(cx, |this, cx| {
                                        this.fijar_hover_fila(
                                            ZonaLista::Cola,
                                            indice,
                                            *dentro,
                                            cx,
                                        )
                                    })
                                    .ok();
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

/// Estilo compartido por las tarjetas de la grilla de álbumes y del carril de
/// favoritos.
#[derive(Clone)]
struct EstiloTarjetaAlbum {
    paleta: PaletaAlbum,
    acento: Hsla,
    pista_actual: Option<PathBuf>,
    origen_cola: OrigenCola,
    reproduciendo: bool,
    resplandor: f32,
    hover: Option<usize>,
    cursor: Option<CursorLista>,
    modo_teclado: bool,
    interactiva: bool,
    debil: gpui::WeakEntity<Raiz>,
    recien_soltado: Option<(usize, u64)>,
    portada_sin_fundido: HashSet<usize>,
    /// Álbum y botón de la tarjeta enfocados en modo teclado.
    album_con_boton_foco: Option<(usize, BotonTarjetaAlbum)>,
}

const MUELLE_HOVER_ACCIONES_ALBUM: SpringConfig = SpringConfig::new(625.0, 50.0, 1.0);

/// Botón redondo de las acciones que aparecen al pasar sobre una tarjeta.
fn boton_redondo_tarjeta_album(icono: &'static str) -> Div {
    div()
        .size(px(LADO_BOTON_ICONO_PEQUENO))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(color(crate::tema::panel_alt()))
        .shadow(vec![BoxShadow {
            color: crate::comps::tokens::con_alfa(0x000000, 0x66),
            offset: point(px(0.0), px(2.0)),
            blur_radius: px(6.0),
            spread_radius: px(0.0),
            inset: false,
        }])
        .child(
            svg()
                .path(icono)
                .size(px(ICONO_S))
                .text_color(color(crate::tema::texto())),
        )
}

/// Tarjeta de álbum reutilizada por la grilla y por la sección de favoritos.
fn construir_tarjeta_album(
    indice: usize,
    album: &crate::coleccion::models::Album,
    posicion_grid: Option<usize>,
    desde_favoritos: Option<usize>,
    atenuada: bool,
    estilo: &EstiloTarjetaAlbum,
) -> AnyElement {
    let titulo = album.titulo.clone();
    let artista = artista_visible(&album.artista).to_string();
    let caratula = album.caratula.clone();
    let actual = estilo
        .pista_actual
        .as_deref()
        .is_some_and(|ruta| album.pistas.iter().any(|p| p.ruta == *ruta));
    let es_cursor = posicion_grid.is_some_and(|posicion| {
        estilo.modo_teclado
            && estilo
                .cursor
                .as_ref()
                .is_some_and(|cursor| cursor.zona == ZonaLista::Albumes && cursor.indice == posicion)
    });
    let hovered = estilo.hover == Some(indice);
    let paleta = estilo.paleta;
    let acento = estilo.acento;
    let resplandor = estilo.resplandor;
    let reproduciendo = estilo.reproduciendo;
    let interactiva = estilo.interactiva;

    let id = if desde_favoritos.is_some() {
        SharedString::from(format!("album-favorito-tarjeta-{indice}"))
    } else {
        SharedString::from(format!("album-tarjeta-{indice}"))
    };
    let bounds_portada = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let bounds_click = bounds_portada.clone();
    let debil_click = estilo.debil.clone();
    let debil_hover = estilo.debil.clone();

    let mut fondo_actual: Option<AnyElement> = None;
    if actual {
        let fondo = div()
            .absolute()
            .inset(px(-8.0))
            .rounded(px(6.0))
            .bg(color(panel_alt()));
        fondo_actual = Some(fondo.into_any_element());
    }

    let recien_soltado = estilo
        .recien_soltado
        .filter(|(soltado, _)| *soltado == indice);
    let cover = if estilo.portada_sin_fundido.contains(&indice) {
        portada_sin_fundido(caratula.as_ref(), LADO_PORTADA, color(panel_alt()))
    } else {
        portada(caratula.as_ref(), LADO_PORTADA, color(panel_alt()))
    };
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
    let celda_portada = bounds_click.clone();
    portada_el = portada_el.child(
        canvas(
            move |bounds, _, _| celda_portada.set(bounds),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0(),
    );

    let es_favorito = desde_favoritos.is_some();
    let boton_foco = estilo
        .album_con_boton_foco
        .filter(|(album, _)| *album == indice)
        .map(|(_, boton)| boton);
    let mostrar_acciones = hovered || boton_foco.is_some();
    let origen_album = OrigenCola::Album(
        album
            .pistas
            .first()
            .map(|pista| pista.ruta.clone())
            .unwrap_or_default(),
    );
    let misma_cola = estilo.pista_actual.is_some() && estilo.origen_cola == origen_album;
    let sonando_este = misma_cola && estilo.reproduciendo;

    let mut boton_favorito = boton_redondo_tarjeta_album(if es_favorito {
        RUTA_ICONO_FAVORITO_LLENO
    } else {
        RUTA_ICONO_FAVORITOS
    })
    .id(SharedString::from(format!("album-favorito-boton-{indice}")));
    let mut boton_reproducir = boton_redondo_tarjeta_album(if sonando_este {
        RUTA_ICONO_PAUSA
    } else {
        RUTA_ICONO_PLAY
    })
    .id(SharedString::from(format!("album-play-boton-{indice}")));
    // Sin acciones visibles no llevan listeners: el grupo a opacidad 0 sigue
    // montado para animar la salida, pero no debe capturar clics.
    if mostrar_acciones {
        let debil_favorito = estilo.debil.clone();
        boton_favorito = boton_favorito
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                debil_favorito
                    .update(cx, |this, cx| this.alternar_favorito_album(indice, cx))
                    .ok();
            });
        if boton_foco == Some(BotonTarjetaAlbum::Favorito) {
            boton_favorito = boton_favorito
                .border_2()
                .border_color(color(crate::tema::anillo_foco()));
        }

        let debil_play = estilo.debil.clone();
        boton_reproducir = boton_reproducir
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                debil_play
                    .update(cx, |this, cx| this.alternar_reproduccion_album(indice, cx))
                    .ok();
            });
        if boton_foco == Some(BotonTarjetaAlbum::Reproducir) {
            boton_reproducir = boton_reproducir
                .border_2()
                .border_color(color(crate::tema::anillo_foco()));
        }
    }

    let desplazamiento = ESPACIO_S / 2.0;
    // Si la tarjeta aterriza recién soltada bajo el cursor, los botones ya
    // estaban visibles: el muelle nace en 1 para no fundirse desde cero.
    let progreso_inicial = if recien_soltado.is_some() && mostrar_acciones {
        1.0
    } else {
        0.0
    };
    let acciones = div()
        .absolute()
        .right(px(ESPACIO_S / 2.0))
        .flex()
        .flex_col()
        .gap(px(ESPACIO_S / 2.0))
        .child(boton_favorito)
        .child(boton_reproducir)
        .with_spring(
            SharedString::from(format!("album-acciones-hover-{indice}")),
            SpringAnimation::new(MUELLE_HOVER_ACCIONES_ALBUM)
                .to(if mostrar_acciones { 1.0f32 } else { 0.0 })
                .from(progreso_inicial)
                .with_epsilon(0.01),
            move |el, progreso| {
                let progreso = progreso.clamp(0.0, 1.0);
                el.top(px(desplazamiento * progreso))
                    .opacity(progreso)
            },
        );
    portada_el = portada_el.child(acciones);

    let titulo_color = if actual {
        acento
    } else {
        color(paleta.texto)
    };
    let titulo_el = Marquesina::nueva(titulo, titulo_color)
        .ancho(LADO_PORTADA)
        .titulo()
        .activar(hovered);
    let artista_el = Marquesina::nueva(artista, color(paleta.texto_tenue))
        .tamano(TEXTO_S)
        .ancho(LADO_PORTADA)
        .activar(hovered);

    let mut tarjeta_el = div()
        .id(id)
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
                    } else if this.album_tarjeta_hover == Some(indice) {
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
            if !interactiva || cx.has_active_drag() {
                return;
            }
            debil_click
                .update(cx, |this, cx| {
                    let origen = bounds_click.get();
                    this.abrir_album_animado(indice, origen, cx);
                })
                .ok();
        });
    if let Some(posicion_favorito) = desde_favoritos {
        let debil_arrastre = estilo.debil.clone();
        tarjeta_el = tarjeta_el.on_drag(
            ArrastreAlbum {
                album: indice,
                desde_favoritos: Some(posicion_favorito),
            },
            move |_, _, _, cx| {
                debil_arrastre
                    .update(cx, |this, cx| {
                        if !this.puede_reordenar_favoritos() {
                            this.mostrar_aviso(
                                cadena(Clave::AvisoMoverFavoritosBloqueado),
                                false,
                                cx,
                            );
                        }
                    })
                    .ok();
                cx.new(|_| FantasmaAlbum {
                    caratula: caratula.clone(),
                    acento,
                    actual,
                    reproduciendo,
                    resplandor,
                })
            },
        );
    }
    if es_cursor {
        tarjeta_el = tarjeta_el.child(anillo_cursor(acento));
    }
    if atenuada {
        tarjeta_el = tarjeta_el.opacity(0.35);
    }
    // El envoltorio de llegada queda siempre montado con id estable: quitarlo
    // al acabar la animación cambiaría la ruta de los hijos y reiniciaría el
    // muelle de los botones (parpadeo tras soltar).
    let duracion_llegada = if recien_soltado.is_some() {
        std::time::Duration::from_millis(320)
    } else {
        std::time::Duration::from_millis(1)
    };
    let desplazamiento_llegada = if recien_soltado.is_some() { 12.0 } else { 0.0 };
    tarjeta_el
        .with_animation(
            SharedString::from(format!("album-llegada-{indice}")),
            gpui::Animation::new(duracion_llegada)
                .with_easing(gpui::ease_out_quint()),
            move |el, progreso| {
                el.relative().top(px((1.0 - progreso) * desplazamiento_llegada))
            },
        )
        .into_any_element()
}

/// Posiciones verticales y horizontales de las secciones de la lista de Álbumes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DisposicionAlbumes {
    pub inicio_favoritos: f32,
    pub inicio_filas_favoritas: f32,
    pub fin_favoritas: f32,
    pub divisor_y: Option<f32>,
    pub inicio_todos: Option<f32>,
    pub inicio_filas_grilla: f32,
    pub alto_total: f32,
    pub izquierda_bloque: f32,
    pub ancho_fila: f32,
}

/// Calcula la disposición de la lista unificada con secciones de altura variable.
pub(crate) fn disposicion_albumes(
    mostrar_seccion: bool,
    filas_favoritas: usize,
    filas_grilla: usize,
    columnas: usize,
    ancho_lista: f32,
) -> DisposicionAlbumes {
    let columnas = columnas.max(1);
    let ancho_fila = columnas as f32 * LADO_PORTADA
        + columnas.saturating_sub(1) as f32 * SEPARACION_GRILLA;
    let izquierda_bloque = ((ancho_lista - ancho_fila) / 2.0).max(0.0);
    let mut y = ALTO_BARRA_TITULO + MARGEN_GRILLA;
    let inicio_favoritos = y;
    let (inicio_filas_favoritas, fin_favoritas) = if mostrar_seccion {
        let inicio = y + ALTO_CABECERA_SECCION_ALBUMES;
        let fin = inicio + filas_favoritas as f32 * ALTO_FILA_ALBUM;
        y = fin;
        (inicio, fin)
    } else {
        (y, y)
    };
    let divisor_y = if mostrar_seccion && filas_favoritas > 0 && filas_grilla > 0 {
        let divisor = y;
        y += ALTO_DIVISOR_ALBUMES;
        Some(divisor)
    } else {
        None
    };
    let (inicio_todos, inicio_filas_grilla) = if filas_grilla > 0 {
        let cabecera = y;
        y += ALTO_CABECERA_SECCION_ALBUMES;
        (Some(cabecera), y)
    } else {
        (None, y)
    };
    if filas_grilla > 0 {
        y += filas_grilla as f32 * ALTO_FILA_ALBUM;
    }
    DisposicionAlbumes {
        inicio_favoritos,
        inicio_filas_favoritas,
        fin_favoritas,
        divisor_y,
        inicio_todos,
        inicio_filas_grilla,
        alto_total: y,
        izquierda_bloque,
        ancho_fila,
    }
}

const MUELLE_ALBUMES: SpringConfig = SpringConfig::new(520.0, 46.0, 1.0);

/// Coloca un elemento en absoluto; con `animar` lo envuelve en un muelle de dos
/// ejes. Los muelles solo se usan durante un arrastre para que redimensionar la
/// ventana no deje a los favoritos moviéndose respecto a la grilla.
fn envolver_muelle_album(
    clave: &str,
    izquierda: f32,
    arriba: f32,
    animar: bool,
    contenido: AnyElement,
) -> AnyElement {
    // Se mantiene la misma estructura montada siempre para no parpadear al
    // empezar o terminar el arrastre: en reposo el muelle salta al destino
    // (`Completed`) y solo se anima (`Running`) mientras se arrastra.
    let reproduccion = if animar {
        SpringPlayback::Running
    } else {
        SpringPlayback::Completed
    };
    let animacion_x = SpringAnimation::new(MUELLE_ALBUMES)
        .to(izquierda)
        .with_epsilon(0.2)
        .playback(reproduccion);
    let animacion_y = SpringAnimation::new(MUELLE_ALBUMES)
        .to(arriba)
        .with_epsilon(0.2)
        .playback(reproduccion);
    let interior = div()
        .absolute()
        .top_0()
        .left_0()
        .w(px(LADO_PORTADA))
        .h(px(ALTO_TARJETA_ALBUM))
        .with_spring(
            SharedString::from(format!("{clave}-x")),
            animacion_x,
            |el, x| el.left(px(x)),
        )
        .child(contenido);
    div()
        .absolute()
        .top_0()
        .left_0()
        .w(px(LADO_PORTADA))
        .h(px(ALTO_TARJETA_ALBUM))
        .with_spring(
            SharedString::from(format!("{clave}-y")),
            animacion_y,
            |el, y| el.top(px(y)),
        )
        .child(interior)
        .into_any_element()
}

fn bloque_cabecera_albumes(
    y: f32,
    ancho_fila: f32,
    texto: SharedString,
    color_texto: Hsla,
) -> AnyElement {
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(y))
        .h(px(ALTO_CABECERA_SECCION_ALBUMES))
        .px(px(MARGEN_GRILLA))
        .flex()
        .justify_center()
        .child(
            div()
                .w(px(ancho_fila))
                .h_full()
                .flex()
                .items_center()
                .text_size(px(TEXTO_S))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(color_texto)
                .child(texto),
        )
        .into_any_element()
}

fn bloque_divisor_albumes(y: f32, ancho_fila: f32) -> AnyElement {
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(y))
        .h(px(ALTO_DIVISOR_ALBUMES))
        .px(px(MARGEN_GRILLA))
        .flex()
        .justify_center()
        .child(
            div()
                .w(px(ancho_fila))
                .h(px(ALTO_DIVISOR_ALBUMES))
                .bg(color(borde())),
        )
        .into_any_element()
}

/// Plan visual de la sección de álbumes favoritos durante un arrastre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlanHuecosFavoritos {
    pub slots: usize,
    pub filas: usize,
    pub hueco_destino: Option<usize>,
    pub hueco_origen: Option<usize>,
}

impl PlanHuecosFavoritos {
    pub(crate) fn sin_arrastre(total: usize, columnas: usize) -> Self {
        let columnas = columnas.max(1);
        Self {
            slots: total,
            filas: total.div_ceil(columnas),
            hueco_destino: None,
            hueco_origen: None,
        }
    }
}

/// Calcula los huecos visibles de la sección mientras se arrastra un álbum.
///
/// `desde_favoritos` es la posición guardada si el arrastre viene del carril;
/// `insercion` es la posición de inserción en el orden visible de favoritos.
pub(crate) fn plan_huecos_favoritos(
    visibles: &[(usize, usize)],
    columnas: usize,
    desde_favoritos: Option<usize>,
    sobre_favoritos: bool,
    insercion: usize,
    permite_reordenar: bool,
) -> PlanHuecosFavoritos {
    let columnas = columnas.max(1);
    let total = visibles.len();
    match desde_favoritos {
        None => {
            let hueco_destino = Some(insercion.min(total));
            let slots = total + 1;
            PlanHuecosFavoritos {
                slots,
                filas: slots.div_ceil(columnas),
                hueco_destino,
                hueco_origen: None,
            }
        }
        Some(desde) => {
            let origen = visibles.iter().position(|(pos, _)| *pos == desde);
            let hueco_destino = origen.and_then(|s| {
                if sobre_favoritos && permite_reordenar && total > 0 {
                    let destino = if insercion > s {
                        insercion - 1
                    } else {
                        insercion
                    };
                    Some(destino.min(total - 1))
                } else {
                    None
                }
            });
            // La tarjeta arrastrada sale de su sitio (hueco de origen oculto)
            // y en el mismo número de slots queda solo el hueco de destino.
            PlanHuecosFavoritos {
                slots: total,
                filas: total.div_ceil(columnas),
                hueco_destino,
                hueco_origen: origen,
            }
        }
    }
}

/// Índice de inserción visual `0..=total` dentro de una grilla envolvente.
///
/// `x` e `y_contenido` están en unidades de diseño; `inicio_filas` es la Y del
/// contenido donde arranca la primera fila (incluye el padding superior).
pub(crate) fn indice_insercion_grilla(
    x: f32,
    y_contenido: f32,
    ancho_lista: f32,
    columnas: usize,
    total: usize,
    inicio_filas: f32,
) -> usize {
    if total == 0
        || columnas == 0
        || ancho_lista <= 0.0
        || !x.is_finite()
        || !y_contenido.is_finite()
        || !inicio_filas.is_finite()
    {
        return 0;
    }
    let ancho_fila = columnas as f32 * LADO_PORTADA
        + columnas.saturating_sub(1) as f32 * SEPARACION_GRILLA;
    let izquierda = ((ancho_lista - ancho_fila) / 2.0).max(0.0);
    let x_contenido = x - izquierda;
    if y_contenido < inicio_filas {
        return 0;
    }
    let y = y_contenido - inicio_filas;
    let filas = total.div_ceil(columnas);
    let fila = (y / ALTO_FILA_ALBUM).floor() as usize;
    if fila >= filas {
        return total;
    }
    let columna = if x_contenido <= 0.0 {
        0
    } else if x_contenido >= ancho_fila {
        columnas
    } else {
        let paso = LADO_PORTADA + SEPARACION_GRILLA;
        let columna_celda = ((x_contenido / paso).floor() as usize).min(columnas - 1);
        let centro = columna_celda as f32 * paso + LADO_PORTADA / 2.0;
        if x_contenido > centro {
            columna_celda + 1
        } else {
            columna_celda
        }
    };
    (fila * columnas + columna).min(total)
}

/// Hueco de destino de una tarjeta durante un arrastre.
pub(crate) fn hueco_album(
    paleta: PaletaAlbum,
    acento: Hsla,
    clave: &'static str,
    indice: usize,
) -> AnyElement {
    div()
        .w(px(LADO_PORTADA))
        .h(px(ALTO_TARJETA_ALBUM))
        .rounded(px(6.0))
        .border_2()
        .border_color(acento)
        .bg(color(paleta.panel_alt))
        .with_animation(
            SharedString::from(format!("{clave}-{indice}")),
            gpui::Animation::new(std::time::Duration::from_millis(140)),
            move |el, progreso| el.opacity(0.2 + 0.5 * progreso),
        )
        .into_any_element()
}

/// Fila fantasma que sigue al puntero durante el arrastre de filas.
pub(crate) struct FantasmaFila {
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
    pub color_numero: Hsla,
}

impl Render for FantasmaFila {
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
                                    .size(px(ICONO_M))
                                    .text_color(self.acento),
                            ),
                    )
                    .child(numero_fila(posicion + 1, self.color_numero)),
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
            .children(indicador_o_reproducir(
                self.es_actual,
                self.reproduciendo,
                true,
                self.acento,
            ))
            .child(duracion_fila(self.duracion.clone(), color(texto_tenue())));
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

/// Carátula fantasma que sigue al puntero durante el arrastre de un álbum.
pub(crate) struct FantasmaAlbum {
    pub caratula: Option<PathBuf>,
    pub acento: Hsla,
    pub actual: bool,
    pub reproduciendo: bool,
    pub resplandor: f32,
}

impl Render for FantasmaAlbum {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let cover = portada(self.caratula.as_ref(), LADO_PORTADA, color(panel_alt()));
        let mut portada_el = div().relative().child(cover);
        if self.actual && self.resplandor > 0.01 {
            portada_el = portada_el
                .rounded(px(6.0))
                .shadow(sombra_resplandor_album(self.acento, self.resplandor));
        }
        if self.actual {
            let opacidad = if self.reproduciendo { 1.0 } else { 0.5 };
            portada_el = portada_el.child(
                div()
                    .absolute()
                    .inset(px(-2.0))
                    .rounded(px(8.0))
                    .border_2()
                    .border_color(self.acento)
                    .opacity(opacidad),
            );
        }
        div()
            .w(px(LADO_PORTADA))
            .h(px(LADO_PORTADA))
            .child(portada_el)
            .with_animation(
                SharedString::from("fantasma_album"),
                gpui::Animation::new(std::time::Duration::from_millis(140)),
                |el, delta| el.opacity(0.8 + 0.2 * delta),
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

#[cfg(test)]
mod pruebas {
    use super::{
        ALTO_CABECERA_SECCION_ALBUMES, ALTO_DIVISOR_ALBUMES, ALTO_FILA_ALBUM, LADO_PORTADA,
        MARGEN_GRILLA, SEPARACION_GRILLA, disposicion_albumes, indice_insercion_grilla,
        plan_huecos_favoritos,
    };
    use crate::tema::ALTO_BARRA_TITULO;

    #[test]
    fn disposicion_apila_secciones_sin_solaparse() {
        let base = ALTO_BARRA_TITULO + MARGEN_GRILLA;
        let ancho_fila = 3.0 * LADO_PORTADA + 2.0 * SEPARACION_GRILLA;
        let ancho_lista = ancho_fila + 2.0 * MARGEN_GRILLA;
        let sin_favoritos = disposicion_albumes(false, 0, 2, 3, ancho_lista);
        assert_eq!(sin_favoritos.inicio_todos, Some(base));
        assert_eq!(
            sin_favoritos.inicio_filas_grilla,
            base + ALTO_CABECERA_SECCION_ALBUMES
        );
        assert_eq!(sin_favoritos.divisor_y, None);
        assert_eq!(
            sin_favoritos.alto_total,
            base + ALTO_CABECERA_SECCION_ALBUMES + 2.0 * ALTO_FILA_ALBUM
        );

        let con_favoritos = disposicion_albumes(true, 2, 1, 3, ancho_lista);
        assert_eq!(con_favoritos.inicio_filas_favoritas, base + ALTO_CABECERA_SECCION_ALBUMES);
        assert_eq!(con_favoritos.fin_favoritas, con_favoritos.inicio_filas_favoritas + 2.0 * ALTO_FILA_ALBUM);
        assert_eq!(con_favoritos.divisor_y, Some(con_favoritos.fin_favoritas));
        assert_eq!(
            con_favoritos.inicio_todos,
            Some(con_favoritos.fin_favoritas + ALTO_DIVISOR_ALBUMES)
        );
        assert_eq!(
            con_favoritos.inicio_filas_grilla,
            con_favoritos.inicio_todos.unwrap() + ALTO_CABECERA_SECCION_ALBUMES
        );
        assert_eq!(
            con_favoritos.alto_total,
            con_favoritos.inicio_filas_grilla + ALTO_FILA_ALBUM
        );
        assert_eq!(con_favoritos.ancho_fila, ancho_fila);
        assert_eq!(con_favoritos.izquierda_bloque, MARGEN_GRILLA);
    }

    #[test]
    fn insercion_en_grilla_envolvente_por_filas_y_columnas() {
        let paso = LADO_PORTADA + SEPARACION_GRILLA;
        let ancho = 3.0 * LADO_PORTADA + 2.0 * SEPARACION_GRILLA;
        let inicio = 100.0;
        // Borde izquierdo de la primera fila.
        assert_eq!(indice_insercion_grilla(-5.0, inicio + 10.0, ancho, 3, 5, inicio), 0);
        // Antes de la primera fila (cabecera): inicio.
        assert_eq!(indice_insercion_grilla(5.0, inicio - 5.0, ancho, 3, 5, inicio), 0);
        // Mitad derecha de la primera tarjeta: después de ella.
        assert_eq!(
            indice_insercion_grilla(paso * 0.8, inicio + 10.0, ancho, 3, 5, inicio),
            1
        );
        // Borde derecho de la fila: inicio de la siguiente.
        assert_eq!(
            indice_insercion_grilla(ancho + 5.0, inicio + 10.0, ancho, 3, 5, inicio),
            3
        );
        // Segunda fila, primera tarjeta.
        assert_eq!(
            indice_insercion_grilla(5.0, inicio + ALTO_FILA_ALBUM + 5.0, ancho, 3, 5, inicio),
            3
        );
        // Por debajo de la última fila: al final.
        assert_eq!(
            indice_insercion_grilla(5.0, inicio + ALTO_FILA_ALBUM * 4.0, ancho, 3, 5, inicio),
            5
        );
    }

    #[test]
    fn plan_de_huecos_de_favoritos() {
        let visibles = vec![(10, 0), (11, 1), (12, 2)];
        // Desde la grilla: hueco de destino siempre, sin hueco de origen.
        let plan = plan_huecos_favoritos(&visibles, 2, None, false, 1, true);
        assert_eq!(plan.slots, 4);
        assert_eq!(plan.filas, 2);
        assert_eq!(plan.hueco_destino, Some(1));
        assert_eq!(plan.hueco_origen, None);
        // Reordenando: un solo hueco (destino final) y sin slot extra.
        let plan = plan_huecos_favoritos(&visibles, 2, Some(11), true, 3, true);
        assert_eq!(plan.hueco_origen, Some(1));
        assert_eq!(plan.hueco_destino, Some(2));
        assert_eq!(plan.slots, 3);
        assert_eq!(plan.filas, 2);
        // Insertar antes del primero (origen 1) deja el hueco en 0.
        let plan = plan_huecos_favoritos(&visibles, 2, Some(11), true, 0, true);
        assert_eq!(plan.hueco_destino, Some(0));
        assert_eq!(plan.slots, 3);
        // Soltar sobre su propio hueco lo deja en su posición original.
        let plan = plan_huecos_favoritos(&visibles, 2, Some(11), true, 1, true);
        assert_eq!(plan.hueco_origen, Some(1));
        assert_eq!(plan.hueco_destino, Some(1));
        assert_eq!(plan.slots, 3);
        // Con filtro activo o fuera de favoritos no hay hueco de destino.
        let plan = plan_huecos_favoritos(&visibles, 2, Some(11), true, 3, false);
        assert_eq!(plan.hueco_origen, Some(1));
        assert_eq!(plan.hueco_destino, None);
        assert_eq!(plan.slots, 3);
        let plan = plan_huecos_favoritos(&visibles, 2, Some(11), false, 3, true);
        assert_eq!(plan.hueco_destino, None);
        assert_eq!(plan.slots, 3);
    }
}






