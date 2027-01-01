//! Barra de título propia del shell GPUI: logo, título, buscador, orden y
//! botones de ventana.

use crate::tema::TEXTO_M;
use crate::tema::{ESPACIO_S};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Background, Context, Div, Font, FontStyle,
    FontWeight, Hsla, IntoElement, ParentElement, SharedString, Stateful, Styled,
    TextRun, Window, WindowControlArea, div, ease_out_quint, linear_color_stop,
    linear_gradient, svg,
};
use crate::comps::tokens::{a_diseno, px};

use crate::comps::controles::{BotonPixelado, TooltipAnclado};
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, ALTO_ISO, ANCHO_ISO, ICONO_M,
    LADO_BOTON_ICONO, PADDING_BARRA_TITULO, con_alfa, familia_ui,
};
use crate::ui::raiz::{FaseTituloBarra, Raiz, Vista};
use crate::ui::tema::color;
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_ANTERIOR, RUTA_ICONO_BUSCAR,
    RUTA_ICONO_MINIMIZAR, RUTA_ICONO_QUITAR, RUTA_ICONO_VENTANA_FULL,
    RUTA_ICONO_VENTANA_MEDIO, RUTA_ISO_BRILLO, RUTA_ISO_CINTA, RUTA_ISO_FONDO,
};
use crate::tema::{
    ALFA_BARRA_TITULO, ICONO_CERRAR_HOVER, ROJO_CERRAR_VENTANA, acento, fondo,
    oscuro_activo, sobre_acento,
};

/// Si al recortar el título no quedan al menos estos caracteres, se oculta.
const MIN_CARACTERES_TITULO_BARRA: usize = 4;
/// Separación entre hijos de la barra de título.
pub(crate) const SEPARACION_BARRA_TITULO: f32 = ESPACIO_S;
/// Duración de la entrada/salida animadas del botón de volver.
pub(super) const MS_ABRIR_ATRAS: u64 = 220;
/// Duración del fundido de opacidad del botón de buscar al abrir/cerrar.
pub(super) const MS_OCULTAR_BOTON_BUSCAR: u64 = 120;
/// Duración del fundido del título al aparecer o desaparecer.
const MS_FUNDIDO_TITULO_BARRA: u64 = 220;
fn decidir_transicion_titulo(
    nuevo_objetivo: Option<&str>,
    texto_actual: Option<&str>,
    fase: FaseTituloBarra,
) -> (Option<String>, FaseTituloBarra, bool) {
    let visible = texto_actual.is_some() && fase != FaseTituloBarra::Saliendo;
    match nuevo_objetivo {
        Some(nuevo) => {
            if visible {
                (Some(nuevo.to_string()), fase, false)
            } else {
                (Some(nuevo.to_string()), FaseTituloBarra::Entrando, true)
            }
        }
        None => {
            if visible {
                (
                    texto_actual.map(str::to_string),
                    FaseTituloBarra::Saliendo,
                    true,
                )
            } else {
                (None, FaseTituloBarra::Estable, false)
            }
        }
    }
}
/// Ancho que ocupa el botón de volver y su separación con el isotipo.
const ANCHO_ATRAS_BARRA: f32 = LADO_BOTON_ICONO + SEPARACION_BARRA_TITULO;
const SEPARACION_ISO: f32 = ESPACIO_S;
const FACTOR_BRILLO: f32 = 0.8;
const ISO_FONDO_SVG: u32 = 0x46_c25f;
const ISO_CINTA_SVG: u32 = 0x04_3d_14;

/// Texto del título de una categoría: singular con 1 y plural con el resto.
pub(super) fn texto_categoria(
    cantidad: usize,
    singular: &str,
    plural: &str,
) -> String {
    let etiqueta = if cantidad == 1 { singular } else { plural };
    format!("{cantidad} {etiqueta}")
}

/// Recorta un título de una línea con «…» según una función de medición.
///
/// Si no cabe ni la elipsis o el recorte queda por debajo del mínimo visible,
/// devuelve cadena vacía para que el título se oculte.
fn recortar_titulo_barra_con(
    texto: &str,
    ancho: f32,
    ancho_de: impl Fn(&str) -> f32,
) -> String {
    if ancho <= 0.0 {
        return String::new();
    }
    if ancho_de(texto) <= ancho {
        return texto.to_string();
    }

    const ELIPSIS: &str = "…";
    if ancho_de(ELIPSIS) > ancho {
        return String::new();
    }
    let caracteres: Vec<char> = texto.chars().collect();
    let candidato = |corte: usize| {
        let mut recorte: String = caracteres[..corte].iter().collect();
        let fin = recorte.trim_end().len();
        recorte.truncate(fin);
        recorte.push_str(ELIPSIS);
        recorte
    };
    let mut bajo = 0;
    let mut alto = caracteres.len();
    while bajo < alto {
        let medio = (bajo + alto + 1) / 2;
        if ancho_de(&candidato(medio)) <= ancho {
            bajo = medio;
        } else {
            alto = medio - 1;
        }
    }
    let resultado = candidato(bajo);
    if resultado.chars().count() < MIN_CARACTERES_TITULO_BARRA {
        String::new()
    } else {
        resultado
    }
}

/// Ancho real de un texto con la fuente del título de la barra (`TEXTO_M`).
fn ancho_texto_titulo(texto: &str, window: &Window) -> f32 {
    let run = TextRun {
        len: texto.len(),
        font: Font {
            family: familia_ui(),
            features: Default::default(),
            fallbacks: None,
            weight: FontWeight::NORMAL,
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

/// Recorta el título midiendo con la misma fuente del texto.
fn recortar_titulo_barra(texto: &str, ancho: f32, window: &Window) -> String {
    recortar_titulo_barra_con(texto, ancho, |linea| {
        ancho_texto_titulo(linea, window)
    })
}

impl Raiz {
    fn actualizar_titulo_barra(&mut self, objetivo: Option<String>) {
        if self.titulo_barra_objetivo == objetivo {
            return;
        }
        let (texto, fase, avanzar) = decidir_transicion_titulo(
            objetivo.as_deref(),
            self.titulo_barra_texto.as_deref(),
            self.titulo_barra_fase,
        );
        self.titulo_barra_texto = texto;
        self.titulo_barra_fase = fase;
        if avanzar {
            self.titulo_barra_generacion = self.titulo_barra_generacion.wrapping_add(1);
        }
        self.titulo_barra_objetivo = objetivo;
    }

    pub(super) fn render_barra_titulo(
        &mut self,
        paleta: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        crate::comps::campo::fijar_seleccion_input(
            &self.input_busqueda,
            color(paleta.acento),
            cx,
        );
        let debil = cx.entity().downgrade();
        let bloqueado = self.bienvenida_abierta;
        let con_atras = !bloqueado && !matches!(self.vista, Vista::Principal);
        let en_salida_atras = !bloqueado && !con_atras && self.salida_atras;
        let mostrar_atras = con_atras || en_salida_atras;
        let adaptada = !bloqueado && self.pagina_con_paleta_adaptada();
        // La paleta tiñe iconos, isotipo y controles; el fondo de la barra sigue
        // la regla de la página adaptada sin animarse.
        let fondo_pagina = if adaptada && self.ajustes.usa_fondos_color() {
            paleta.fondo
        } else {
            fondo()
        };
        let color_barra = con_alfa(fondo_pagina, ALFA_BARRA_TITULO);
        let fondo_barra: Background = if !bloqueado && self.vista_sin_cabecera() {
            linear_gradient(
                180.0,
                linear_color_stop(color(fondo_pagina), 0.0),
                linear_color_stop(color_barra, 1.0),
            )
            .into()
        } else {
            Hsla::transparent_black().into()
        };

        // Geometría antes de construir: el ancho del título y del buscador
        // depende de las acciones que quepan a la derecha.
        let con_orden = !bloqueado && self.permite_ordenar();
        let con_carpetas =
            !bloqueado && self.permite_filtrar_carpetas() && self.ajustes.carpetas().len() > 1;
        let buscador_en_barra = !bloqueado;
        let mut otros_acciones = 0.0;
        let mut otros_hijos = 0;
        if con_orden {
            otros_acciones += LADO_BOTON_ICONO;
            otros_hijos += 1;
        }
        if con_carpetas {
            otros_acciones += LADO_BOTON_ICONO;
            otros_hijos += 1;
        }
        if !cfg!(target_os = "linux") {
            otros_acciones += 3.0 * LADO_BOTON_ICONO;
            otros_hijos += 3;
        }
        let ancho_contenido = a_diseno(f32::from(window.viewport_size().width))
            - if bloqueado { 0.0 } else { self.ancho_lateral };
        let resumen_categoria = if bloqueado {
            None
        } else {
            self.titulo_categoria_actual()
        };
        let ancho_atras = if mostrar_atras { ANCHO_ATRAS_BARRA } else { 0.0 };
        let ancho_slot_buscador = if buscador_en_barra {
            LADO_BOTON_ICONO
        } else {
            0.0
        };
        let hijos_acciones = otros_hijos + usize::from(buscador_en_barra);
        let ancho_acciones = ancho_slot_buscador
            + otros_acciones
            + hijos_acciones as f32 * SEPARACION_BARRA_TITULO;
        let margen = 2.0 * PADDING_BARRA_TITULO + SEPARACION_BARRA_TITULO;
        let espacio_izquierdo = ancho_contenido - margen - ancho_acciones;
        let ancho_titulo_barra =
            (espacio_izquierdo - ancho_atras - ANCHO_ISO - SEPARACION_ISO - 2.0).max(0.0);

        let titulo_objetivo = if bloqueado {
            None
        } else {
            let texto_titulo = match resumen_categoria {
                Some(titulo) => titulo.to_string(),
                None => match &self.vista {
                    Vista::Album(indice) => {
                        let album = self.coleccion.albums.get(*indice);
                        let desplazamiento = a_diseno(
                            f32::from(-self.scroll_unificado.offset().y).max(0.0),
                        );
                        let mostrar_nombre = album.is_some_and(|album| {
                            crate::ui::categorias::detalles::titulo_detalle_en_barra(
                                desplazamiento,
                                album.caratula.is_some(),
                                self.alto_titulo_detalle,
                            )
                        });
                        if mostrar_nombre {
                            album
                                .map(|album| album.titulo.clone())
                                .unwrap_or_else(|| cadena(Clave::TituloAlbumSingular).to_string())
                        } else {
                            cadena(Clave::TituloAlbumSingular).to_string()
                        }
                    }
                    Vista::Artista(artista) => {
                        let desplazamiento = a_diseno(
                            f32::from(-self.scroll_unificado.offset().y).max(0.0),
                        );
                        if crate::ui::categorias::detalles::titulo_detalle_en_barra(
                            desplazamiento,
                            false,
                            self.alto_titulo_detalle,
                        ) {
                            artista_visible(artista).to_string()
                        } else {
                            cadena(Clave::TituloArtistaSingular).to_string()
                        }
                    }
                    Vista::Lista(id) => {
                        let lista = self.listas.obtener(*id);
                        let desplazamiento = a_diseno(
                            f32::from(-self.scroll_unificado.offset().y).max(0.0),
                        );
                        let tiene_caratula = lista
                            .is_some_and(|lista| lista.caratula_ruta().is_some());
                        if crate::ui::categorias::detalles::titulo_detalle_en_barra(
                            desplazamiento,
                            tiene_caratula,
                            self.alto_titulo_detalle,
                        ) {
                            lista
                                .map(|lista| lista.nombre.clone())
                                .unwrap_or_else(|| cadena(Clave::TituloListaSingular).to_string())
                        } else {
                            cadena(Clave::TituloListaSingular).to_string()
                        }
                    }
                    Vista::Principal => String::new(),
                },
            };
            (!texto_titulo.is_empty()).then_some(texto_titulo)
        };
        self.actualizar_titulo_barra(titulo_objetivo);
        let titulo_texto = self.titulo_barra_texto.as_deref().and_then(|texto| {
            let recortado = recortar_titulo_barra(texto, ancho_titulo_barra, window);
            (!recortado.is_empty()).then_some(recortado)
        });
        let titulo: Option<AnyElement> = titulo_texto.map(|texto| {
            let base = div()
                .flex_1()
                .min_w(px(0.0))
                .pl(px(SEPARACION_ISO))
                .overflow_hidden()
                .font_family(familia_ui())
                .text_size(px(TEXTO_M))
                .text_color(color(paleta.acento))
                .child(texto);
            let generacion = self.titulo_barra_generacion;
            match self.titulo_barra_fase {
                FaseTituloBarra::Estable => base.into_any_element(),
                FaseTituloBarra::Entrando => base
                    .with_animation(
                        SharedString::from(format!("titulo_barra_entra_{generacion}")),
                        Animation::new(Duration::from_millis(MS_FUNDIDO_TITULO_BARRA))
                            .with_easing(ease_out_quint()),
                        |el, progreso| el.opacity(progreso),
                    )
                    .into_any_element(),
                FaseTituloBarra::Saliendo => base
                    .with_animation(
                        SharedString::from(format!("titulo_barra_sale_{generacion}")),
                        Animation::new(Duration::from_millis(MS_FUNDIDO_TITULO_BARRA))
                            .with_easing(ease_out_quint()),
                        |el, progreso| el.opacity(1.0 - progreso),
                    )
                    .into_any_element(),
            }
        });

        // Atrás: solo en vistas de detalle; al volver sigue montado hasta
        // terminar la animación inversa de 220 ms.
        let boton_atras: Option<AnyElement> = mostrar_atras.then(|| {
            let debil_atras = debil.clone();
            let boton = BotonPixelado::nuevo(
                "barra_atras",
                RUTA_ICONO_ANTERIOR,
                false,
                move |_, window, cx| {
                    debil_atras
                        .update(cx, |this, cx| {
                            this.retroceder_vista(window, cx);
                        })
                        .ok();
                },
            )
            .paleta(paleta)
            .glifo(ICONO_M)
            .foco(self.foco_boton_atras.clone())
            .etiqueta(cadena(Clave::AtajosAtras));
            let id = if en_salida_atras {
                format!("barra_atras_salida_{}", self.generacion_salida_atras)
            } else {
                format!("barra_atras_entrada_{}", self.generacion_salida_atras)
            };
            let animacion = Animation::new(Duration::from_millis(MS_ABRIR_ATRAS))
                .with_easing(ease_out_quint());
            div()
                .flex_shrink_0()
                .min_w(px(0.0))
                .overflow_hidden()
                .child(div().flex_shrink_0().child(boton))
                .with_animation(
                    SharedString::from(id),
                    animacion,
                    move |el, progreso| {
                        // La salida invierte el avance ya suavizado por
                        // `ease_out_quint`: arranca deslizando y frena al
                        // desaparecer, sin el tirón rápido del final que daba
                        // evaluar la curva al revés.
                        let factor = if en_salida_atras {
                            1.0 - progreso
                        } else {
                            progreso
                        };
                        el.w(px((ANCHO_ATRAS_BARRA * factor).round()))
                            .opacity(factor)
                    },
                )
                .into_any_element()
        });

        let isotipo = isotipo(&paleta);

        let mut zona_izquierda = div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .items_center()
            .overflow_hidden();
        if let Some(boton) = boton_atras {
            zona_izquierda = zona_izquierda.child(boton);
        }
        // El isotipo y el título viven dentro de la zona de arrastre; el botón
        // de volver queda fuera para conservar su clic.
        //NoRevisadoLinux: en Linux el arrastre lo gestiona el servidor gráfico.
        let mut zona_arrastre = div()
            .id("barra_titulo_izquierda")
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .items_center()
            .overflow_hidden()
            .window_control_area(WindowControlArea::Drag)
            .child(isotipo);
        if let Some(titulo) = titulo {
            zona_arrastre = zona_arrastre.child(titulo);
        }
        zona_izquierda = zona_izquierda.child(zona_arrastre);

        // Acciones a la derecha.
        let mut acciones = div()
            .flex_shrink_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S));

        if buscador_en_barra
            && !(self.buscador_abierto && !self.buscador_cerrando && self.boton_buscar_retirado)
        {
            let oculto = self.buscador_abierto && !self.buscador_cerrando;
            let cerrando = self.buscador_cerrando;
            let buscador_activo = !self.consulta_busqueda.trim().is_empty();
            let boton = if oculto {
                BotonPixelado::nuevo(
                    "abrir_buscador",
                    RUTA_ICONO_BUSCAR,
                    false,
                    |_, _, _| {},
                )
                .paleta(paleta)
                .glifo(ICONO_M)
                .etiqueta(cadena(Clave::ComunBuscarMayus))
            } else {
                let debil_buscar = debil.clone();
                let mut boton = BotonPixelado::nuevo(
                    "abrir_buscador",
                    RUTA_ICONO_BUSCAR,
                    false,
                    move |_, window, cx| {
                        debil_buscar
                            .update(cx, |this, cx| this.alternar_buscador(window, cx))
                            .ok();
                    },
                )
                .paleta(paleta)
                .glifo(ICONO_M)
                .foco(self.foco_boton_buscar.clone())
                .etiqueta(cadena(Clave::ComunBuscarMayus));
                if buscador_activo {
                    boton = boton.fondo_persistente();
                }
                boton
            };
            let boton: AnyElement = if oculto {
                boton.into_any_element()
            } else {
                con_tooltip(
                    "tip-buscar",
                    boton,
                    cadena(Clave::ComunBuscarMayus),
                )
                .into_any_element()
            };
            let contenido: AnyElement = if (oculto || cerrando) && !cx.reduce_motion() {
                let id = if oculto {
                    format!("buscar_ocultar_{}", self.generacion_buscador)
                } else {
                    format!("buscar_mostrar_{}", self.generacion_buscador)
                };
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(boton)
                    .with_animation(
                        SharedString::from(id),
                        Animation::new(Duration::from_millis(MS_OCULTAR_BOTON_BUSCAR))
                            .with_easing(ease_out_quint()),
                        move |el, progreso| {
                            let opacidad = if cerrando { progreso } else { 1.0 - progreso };
                            el.opacity(opacidad)
                        },
                    )
                    .into_any_element()
            } else if oculto {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(boton)
                    .opacity(0.0)
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(boton)
                    .into_any_element()
            };
            acciones = acciones.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(LADO_BOTON_ICONO))
                    .h_full()
                    .child(contenido),
            );
        }

        if con_orden {
            acciones = acciones.child(self.render_boton_ordenar(paleta, debil.clone(), cx));
        }
        if con_carpetas {
            acciones = acciones.child(self.render_boton_carpetas(paleta, debil.clone(), cx));
        }

        //NoRevisadoLinux: los botones propios de ventana solo existen en
        // Windows; en Linux mandan las decoraciones del servidor.
        if !cfg!(target_os = "linux") {
            let maximizada = window.is_maximized();
            // Windows resuelve el clic de ratón por el hit-test de
            // `window_control_area` (HTMINBUTTON/HTMAXBUTTON/HTCLOSE); estos
            // callbacks atienden el clic sintetizado con `Enter` sobre el botón
            // enfocado.
            let boton_min = BotonPixelado::nuevo(
                "barra_minimizar",
                RUTA_ICONO_MINIMIZAR,
                false,
                move |_, window, _cx| {
                    window.minimize_window();
                },
            )
            .paleta(paleta)
            .glifo(ICONO_M)
            .etiqueta(cadena(Clave::ComunMinimizar))
            .foco(self.foco_minimizar_barra.clone());
            let boton_max = BotonPixelado::nuevo(
                "barra_maximizar",
                if maximizada {
                    RUTA_ICONO_VENTANA_MEDIO
                } else {
                    RUTA_ICONO_VENTANA_FULL
                },
                false,
                move |_, window, _cx| {
                    crate::utils::ventana::alternar_maximizada(window);
                },
            )
            .paleta(paleta)
            .glifo(ICONO_M)
            .etiqueta(if maximizada {
                cadena(Clave::ComunRestaurar)
            } else {
                cadena(Clave::ComunMaximizar)
            })
            .foco(self.foco_maximizar_barra.clone());
            let debil_cerrar = debil.clone();
            let boton_cerrar = BotonPixelado::nuevo(
                "barra_cerrar",
                RUTA_ICONO_QUITAR,
                false,
                move |_, _window, cx| {
                    debil_cerrar
                        .update(cx, |this, cx| this.salir(cx))
                        .ok();
                },
            )
            .paleta(paleta)
            .glifo(ICONO_M)
            .etiqueta(cadena(Clave::ComunCerrar))
            .fondo_hover(ROJO_CERRAR_VENTANA)
            .icono_hover(ICONO_CERRAR_HOVER)
            .foco(self.foco_cerrar_barra.clone());

            // Solo maximizar lleva `WindowControlArea::Max` (Snap Layouts);
            // minimizar y cerrar son botones cliente, así Windows
            // no añade su tooltip nativo encima del nuestro. Los tooltips van
            // directamente sobre el botón (sin un div intermedio extra).
            acciones = acciones
                .child(con_tooltip(
                    "tip-minimizar",
                    boton_min,
                    cadena(Clave::ComunMinimizar),
                ))
                .child(
                    con_tooltip(
                        "tip-maximizar",
                        boton_max,
                        if maximizada {
                            cadena(Clave::ComunRestaurar)
                        } else {
                            cadena(Clave::ComunMaximizar)
                        },
                    )
                    .window_control_area(WindowControlArea::Max),
                )
                .child(con_tooltip(
                    "tip-cerrar",
                    boton_cerrar,
                    cadena(Clave::ComunCerrar),
                ));
        }

        let radio_tarjeta = crate::tema::ajustar_a_dispositivo(
            crate::tema::RADIO_TARJETA,
            window.scale_factor() * crate::tema::escala_ui(),
        );
        div()
            .relative()
            .w_full()
            .h(px(ALTO_BARRA_TITULO))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(SEPARACION_BARRA_TITULO))
            .px(px(PADDING_BARRA_TITULO))
            .bg(fondo_barra)
            .rounded_tl(px(radio_tarjeta))
            // La rueda sobre la barra (incluida su zona de arrastre) desplaza el
            // contenido de debajo; clics y hover siguen bloqueados.
            .block_mouse_except_scroll()
            .child(zona_izquierda)
            .child(acciones)
            .into_any_element()
    }

}

fn con_tooltip(
    id: &'static str,
    elemento: impl IntoElement,
    texto: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .tooltip_anclado_en(texto, gpui_base::Placement::Bottom)
        .child(elemento)
}

/// Colores del isotipo para la paleta: sin paleta de carátula se conservan los
/// del SVG; con ella, el tema oscuro usa el acento de fondo y su sobre-acento
/// en la cinta, y el tema claro el borde (tinte claro) y el acento en la cinta.
pub(super) fn colores_iso(paleta: &PaletaAlbum) -> (u32, u32) {
    if paleta.acento == acento() && paleta.sobre_acento == sobre_acento() {
        (ISO_FONDO_SVG, ISO_CINTA_SVG)
    } else if oscuro_activo() {
        (paleta.acento, paleta.sobre_acento)
    } else {
        (paleta.borde, paleta.acento)
    }
}

pub fn isotipo(paleta: &PaletaAlbum) -> Div {
    let (fondo_iso, cinta) = colores_iso(paleta);
    let brillo = oscurecido(fondo_iso);

    div()
        .relative()
        .flex_shrink_0()
        .h(px(ALTO_ISO))
        .w(px(ANCHO_ISO))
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
                .text_color(color(brillo)),
        )
        .child(
            svg()
                .path(RUTA_ISO_CINTA)
                .absolute()
                .inset_0()
                .size_full()
                .text_color(color(cinta)),
        )
}

pub(super) fn oscurecido(valor: u32) -> u32 {
    let canal = |desplazamiento: u32| {
        (((valor >> desplazamiento) & 0xFF) as f32 * FACTOR_BRILLO).round() as u32
    };
    (canal(16) << 16) | (canal(8) << 8) | canal(0)
}

#[cfg(test)]
mod pruebas {
    use super::{
        decidir_transicion_titulo, oscurecido, recortar_titulo_barra_con, texto_categoria,
    };
    use crate::ui::raiz::FaseTituloBarra;

    fn diez_por_caracter(texto: &str) -> f32 {
        texto.chars().count() as f32 * 10.0
    }

    #[test]
    fn el_brillo_del_isotipo_oscurece_cada_canal() {
        assert_eq!(oscurecido(0x46_c25f), 0x38_9b_4c);
        assert_eq!(oscurecido(0x00_00_00), 0);
    }

    #[test]
    fn el_titulo_de_la_barra_oculta_el_recorte_de_menos_de_cuatro_caracteres() {
        let texto = "ABCDEFGHIJ";

        assert_eq!(
            recortar_titulo_barra_con(texto, 100.0, diez_por_caracter),
            texto
        );
        assert_eq!(
            recortar_titulo_barra_con(texto, 50.0, diez_por_caracter),
            "ABCD…"
        );
        assert_eq!(
            recortar_titulo_barra_con(texto, 40.0, diez_por_caracter),
            "ABC…"
        );
        assert_eq!(
            recortar_titulo_barra_con(texto, 30.0, diez_por_caracter),
            ""
        );
        assert_eq!(recortar_titulo_barra_con(texto, 0.0, diez_por_caracter), "");
        assert_eq!(
            recortar_titulo_barra_con("ABC", 25.0, diez_por_caracter),
            ""
        );
        assert_eq!(
            recortar_titulo_barra_con("ABC", 50.0, diez_por_caracter),
            "ABC"
        );
    }

    #[test]
    fn el_texto_de_categoria_pluraliza_solo_desde_dos() {
        assert_eq!(texto_categoria(1, "Álbum", "Álbumes"), "1 Álbum");
        assert_eq!(texto_categoria(0, "Álbum", "Álbumes"), "0 Álbumes");
        assert_eq!(texto_categoria(2, "Álbum", "Álbumes"), "2 Álbumes");
    }

    #[test]
    fn el_titulo_de_la_barra_transiciona_al_aparecer_cambiar_y_salir() {
        let (texto, fase, avanza) = decidir_transicion_titulo(
            Some("Álbumes"),
            None,
            FaseTituloBarra::Estable,
        );
        assert_eq!(texto.as_deref(), Some("Álbumes"));
        assert_eq!(fase, FaseTituloBarra::Entrando);
        assert!(avanza);

        let (texto, fase, avanza) = decidir_transicion_titulo(
            Some("Canciones"),
            Some("Álbumes"),
            FaseTituloBarra::Estable,
        );
        assert_eq!(texto.as_deref(), Some("Canciones"));
        assert_eq!(fase, FaseTituloBarra::Estable);
        assert!(!avanza);

        let (texto, fase, avanza) = decidir_transicion_titulo(
            None,
            Some("Canciones"),
            FaseTituloBarra::Estable,
        );
        assert_eq!(texto.as_deref(), Some("Canciones"));
        assert_eq!(fase, FaseTituloBarra::Saliendo);
        assert!(avanza);

        let (texto, fase, avanza) =
            decidir_transicion_titulo(Some("Listas"), Some("Canciones"), FaseTituloBarra::Saliendo);
        assert_eq!(texto.as_deref(), Some("Listas"));
        assert_eq!(fase, FaseTituloBarra::Entrando);
        assert!(avanza);

        let (texto, fase, avanza) = decidir_transicion_titulo(
            Some("Álbumes"),
            Some("Álbumes"),
            FaseTituloBarra::Estable,
        );
        assert_eq!(texto.as_deref(), Some("Álbumes"));
        assert_eq!(fase, FaseTituloBarra::Estable);
        assert!(!avanza);
    }
}
