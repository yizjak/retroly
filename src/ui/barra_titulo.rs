//! Barra de título propia del shell GPUI: logo, título, buscador, orden y
//! botones de ventana.

use crate::tema::{TEXTO_S, TEXTO_M};
use crate::tema::{ESPACIO_S};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Background, Context, CursorStyle, Div, Font,
    FontStyle, FontWeight, Hsla, IntoElement, MouseButton, ParentElement, SharedString, Stateful,
    Styled, TextRun, Window, WindowControlArea, div, ease_out_quint, linear_color_stop,
    linear_gradient, svg,
};
use crate::comps::tokens::{a_diseno, px};
use gpui_base::input::{Input, InputBase};

use crate::comps::controles::{BotonPixelado, Interruptor, TooltipAnclado};
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, ALTO_BOTON_TEXTO_COMPACTO, ALTO_BUSCADOR, ALTO_ISO, ANCHO_ISO, ICONO_M,
    LADO_BOTON_ICONO, PADDING_BARRA_TITULO, TEXTO_BUSCADOR, con_alfa, familia_ui,
};
use crate::ui::raiz::{Raiz, Vista};
use crate::ui::tema::color;
use crate::idioma::{Clave, artista_visible, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_ANTERIOR, RUTA_ICONO_BORRAR_LETRAS, RUTA_ICONO_BUSCAR,
    RUTA_ICONO_MINIMIZAR, RUTA_ICONO_QUITAR, RUTA_ICONO_VENTANA_FULL,
    RUTA_ICONO_VENTANA_MEDIO, RUTA_ISO_BRILLO, RUTA_ISO_CINTA, RUTA_ISO_FONDO,
};
use crate::tema::{
    ALFA_BARRA_TITULO, ICONO_CERRAR_HOVER, ROJO_CERRAR_VENTANA, acento, borde, fondo,
    oscuro_activo, sobre_acento,
};

const ANCHO_BUSCADOR_BARRA: f32 = 270.0;
const ANCHO_BUSCADOR_MIN: f32 = 140.0;
/// Si al recortar el título no quedan al menos estos caracteres, se oculta.
const MIN_CARACTERES_TITULO_BARRA: usize = 4;
/// Coste del recuento de la categoría (número + separación con el isotipo).
const ANCHO_NUMERO_BARRA: f32 = 48.0;
/// Ancho reservado para el chip «BUCLE» + interruptor en la barra de la cola.
const RESERVA_ACCIONES_BUCLE: f32 = 88.0;
/// Separación entre hijos de la barra de título.
pub(crate) const SEPARACION_BARRA_TITULO: f32 = ESPACIO_S;
/// Duración de la apertura/cierre animados del buscador.
pub(super) const MS_ABRIR_BUSCADOR: u64 = 220;
/// Duración de la entrada/salida animadas del botón de volver.
pub(super) const MS_ABRIR_ATRAS: u64 = 220;
/// Ancho que ocupa el botón de volver y su separación con el isotipo.
const ANCHO_ATRAS_BARRA: f32 = LADO_BOTON_ICONO + SEPARACION_BARRA_TITULO;
const SEPARACION_ISO: f32 = ESPACIO_S;
const FACTOR_BRILLO: f32 = 0.8;
const ISO_FONDO_SVG: u32 = 0x9f_d63a;
const ISO_CINTA_SVG: u32 = 0x17_3e00;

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

/// Ancho del campo de búsqueda abierto, acotado por el hueco real de la barra.
fn ancho_buscador_abierto(
    ancho_contenido: f32,
    otros_acciones: f32,
    otros_hijos: usize,
    ancho_atras: f32,
    ancho_numero: f32,
) -> f32 {
    let margen = 2.0 * PADDING_BARRA_TITULO + SEPARACION_BARRA_TITULO;
    let disponible = ancho_contenido
        - margen
        - otros_acciones
        - (otros_hijos + 1) as f32 * SEPARACION_BARRA_TITULO
        - ancho_atras
        - ANCHO_ISO
        - ancho_numero;
    ANCHO_BUSCADOR_BARRA
        .min(disponible)
        .max(ANCHO_BUSCADOR_MIN)
}

impl Raiz {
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
        let transicion_paleta = self
            .transicion_categoria
            .as_ref()
            .and_then(|t| t.mezcla_barra());
        // La paleta mezclada tiñe iconos, isotipo y controles; el fondo de la
        // barra sigue la regla de la página adaptada sin animarse.
        let fondo_pagina = if adaptada && self.ajustes.usa_fondos_color() {
            paleta.fondo
        } else {
            fondo()
        };
        let con_cabecera = !bloqueado && !self.vista_sin_cabecera();
        let color_barra = con_alfa(fondo_pagina, ALFA_BARRA_TITULO);
        let borde_objetivo = if adaptada { paleta.borde } else { borde() };
        let borde_barra: Hsla = if !con_cabecera || mostrar_atras {
            Hsla::transparent_black()
        } else if let Some((desde, mezcla, adaptada_desde)) = transicion_paleta {
            let inicio = if adaptada_desde { desde.borde } else { borde() };
            crate::comps::tokens::mezclar_hsla(
                color(inicio),
                color(borde_objetivo),
                mezcla,
            )
        } else if adaptada {
            color(paleta.borde)
        } else {
            color(borde())
        };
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

        if !bloqueado {
            let placeholder = match &self.vista {
                Vista::Album(_) => cadena(Clave::BuscarAlbum),
                Vista::Artista(_) => cadena(Clave::BuscarArtista),
                Vista::Lista(_) => cadena(Clave::BuscarLista),
                Vista::Principal => cadena(Clave::BuscarAqui),
            };
            if self.placeholder_busqueda != placeholder {
                self.placeholder_busqueda = placeholder;
                self.input_busqueda.update(cx, |estado, cx| {
                    estado.set_placeholder(placeholder, window, cx);
                });
            }
        }

        // Geometría antes de construir: el ancho del título y del buscador
        // depende de las acciones que quepan a la derecha.
        let con_orden = !bloqueado && self.permite_ordenar();
        let con_carpetas = con_orden && self.ajustes.carpetas().len() > 1;
        let buscador_en_barra = !bloqueado && self.permite_busqueda();
        let mostrar_bucle = !bloqueado
            && matches!(self.vista, Vista::Principal)
            && self.categoria == crate::ajustes::CategoriaColeccion::ColaActual;
        let mut otros_acciones = 0.0;
        let mut otros_hijos = 0;
        if mostrar_bucle {
            otros_acciones += RESERVA_ACCIONES_BUCLE;
            otros_hijos += 1;
        }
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
        let hay_contador = resumen_categoria.is_some();
        let ancho_atras = if mostrar_atras { ANCHO_ATRAS_BARRA } else { 0.0 };
        let ancho_numero = if hay_contador { ANCHO_NUMERO_BARRA } else { 0.0 };
        let ancho_buscador = if buscador_en_barra {
            ancho_buscador_abierto(
                ancho_contenido,
                otros_acciones,
                otros_hijos,
                ancho_atras,
                ancho_numero,
            )
        } else {
            0.0
        };
        let ancho_slot_buscador = if !buscador_en_barra {
            0.0
        } else if self.buscador_abierto || self.buscador_cerrando {
            ancho_buscador
        } else {
            LADO_BOTON_ICONO
        };
        let hijos_acciones = otros_hijos + usize::from(buscador_en_barra);
        let ancho_acciones = ancho_slot_buscador
            + otros_acciones
            + hijos_acciones as f32 * SEPARACION_BARRA_TITULO;
        let margen = 2.0 * PADDING_BARRA_TITULO + SEPARACION_BARRA_TITULO;
        let espacio_izquierdo = ancho_contenido - margen - ancho_acciones;
        let ancho_titulo_barra =
            (espacio_izquierdo - ancho_atras - ANCHO_ISO - SEPARACION_ISO - 2.0).max(0.0);

        let titulo = if bloqueado {
            None
        } else {
            let texto_titulo = match resumen_categoria {
                Some((cantidad, singular, plural)) => {
                    texto_categoria(cantidad, singular, plural)
                }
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
                                .unwrap_or_else(|| cadena(Clave::VistaAlbum).to_string())
                        } else {
                            cadena(Clave::VistaAlbum).to_string()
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
                            cadena(Clave::VistaArtista).to_string()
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
                                .unwrap_or_else(|| cadena(Clave::VistaLista).to_string())
                        } else {
                            cadena(Clave::VistaLista).to_string()
                        }
                    }
                    Vista::Principal => String::new(),
                },
            };
            let titulo_recortado =
                recortar_titulo_barra(&texto_titulo, ancho_titulo_barra, window);
            if !titulo_recortado.is_empty() {
                Some(titulo_recortado)
            } else if let Some((cantidad, _, _)) = resumen_categoria {
                // Si no cabe ni el recorte, la categoría deja solo su número.
                let numero = cantidad.to_string();
                (ancho_texto_titulo(&numero, window) <= ancho_titulo_barra)
                    .then_some(numero)
            } else {
                // En los detalles, el hueco mínimo se queda en el isotipo.
                None
            }
        };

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
            zona_arrastre = zona_arrastre.child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .pl(px(SEPARACION_ISO))
                    .overflow_hidden()
                    .font_family(familia_ui())
                    .text_size(px(TEXTO_M))
                    .text_color(color(paleta.acento))
                    .child(titulo),
            );
        }
        zona_izquierda = zona_izquierda.child(zona_arrastre);

        // Acciones a la derecha.
        let mut acciones = div()
            .flex_shrink_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S));

        if buscador_en_barra {
            if self.buscador_abierto || self.buscador_cerrando {
                let (prefijo, desde, hasta) = if self.buscador_abierto {
                    ("abrir_buscador", LADO_BOTON_ICONO, ancho_buscador)
                } else {
                    ("cerrar_buscador", ancho_buscador, LADO_BOTON_ICONO)
                };
                acciones = acciones.child(
                    div()
                        .min_w(px(desde.min(hasta)))
                        .overflow_hidden()
                        .child(self.render_buscador(&paleta, debil.clone(), cx))
                        .with_animation(
                            SharedString::from(format!(
                                "{prefijo}_{}",
                                self.generacion_buscador
                            )),
                            Animation::new(Duration::from_millis(MS_ABRIR_BUSCADOR))
                                .with_easing(ease_out_quint()),
                            // Redondeado a píxeles enteros para que el borde
                            // derecho del grupo no tiemble entre frames.
                            move |el, progreso| {
                                el.w(px((desde + (hasta - desde) * progreso).round()))
                            },
                        )
                        .into_any_element(),
                );
            } else {
                let debil_buscar = debil.clone();
                let buscador_activo = self.busqueda_activa();
                let boton = BotonPixelado::nuevo(
                    "abrir_buscador",
                    RUTA_ICONO_BUSCAR,
                    buscador_activo,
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
                acciones = acciones.child(con_tooltip(
                    "tip-buscar",
                    boton,
                    cadena(Clave::ComunBuscarMayus),
                ));
            }
        }

        if con_orden {
            acciones = acciones.child(self.render_boton_ordenar(paleta, debil.clone(), cx));
            if con_carpetas {
                acciones = acciones.child(self.render_boton_carpetas(paleta, debil.clone(), cx));
            }
        }

        if mostrar_bucle {
            let debil_bucle = debil.clone();
            let debil_bucle_chip = debil.clone();
            let etiqueta = cadena(Clave::ComunBucle);
            let foco = self.foco_bucle_barra.clone();
            let foco_chip = self.foco_bucle_barra.clone();
            let interruptor = Interruptor::nuevo("barra_bucle", self.bucle)
                .etiqueta(etiqueta)
                .colores(paleta.acento, paleta.panel_alt, paleta.panel)
                .foco(foco)
                .on_change(move |_valor, _window, cx| {
                    debil_bucle
                        .update(cx, |this, cx| this.alternar_bucle(cx))
                        .ok();
                });
            let color_bucle = color(paleta.acento);
            let desfase_bucle = crate::comps::controles::desfase_vertical_optico_texto(
                window,
                TEXTO_S,
                etiqueta.as_ref(),
                color_bucle,
            );
            let bloque = div()
                .id("barra_bucle_chip")
                .flex()
                .items_center()
                .gap(px(ESPACIO_S))
                .h(px(ALTO_BOTON_TEXTO_COMPACTO))
                .px(px(ESPACIO_S))
                .rounded(px(6.0))
                .bg(color(paleta.panel))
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
                        .child(etiqueta),
                )
                .child(interruptor)
                .on_click(move |_, window, cx| {
                    foco_chip.focus(window, cx);
                    debil_bucle_chip
                        .update(cx, |this, cx| this.alternar_bucle(cx))
                        .ok();
                });
            acciones = acciones.child(bloque);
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
            .border_b_1()
            .border_color(borde_barra)
            .occlude()
            .child(zona_izquierda)
            .child(acciones)
            .into_any_element()
    }

    fn render_buscador(
        &mut self,
        paleta: &PaletaAlbum,
        debil: gpui::WeakEntity<Raiz>,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let debil_clic = debil.clone();
        let input_clic = self.input_busqueda.clone();
        let debil_limpiar = debil.clone();
        let input_limpiar = self.input_busqueda.clone();
        let busqueda_vacia = self.busqueda.is_empty();
        let color_lupa = color(paleta.texto_tenue);
        let color_texto = color(if busqueda_vacia {
            paleta.texto
        } else {
            paleta.acento
        });

        let mut campo = div()
            .relative()
            .flex()
            .items_center()
            .h_full()
            .w_full()
            .min_w(px(0.0))
            .px(px(ESPACIO_S))
            .gap(px(ESPACIO_S))
            .cursor(CursorStyle::IBeam)
            .child(
                svg()
                    .path(RUTA_ICONO_BUSCAR)
                    .size(px(ICONO_M))
                    .flex_shrink_0()
                    .text_color(color_lupa),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .text_size(px(TEXTO_BUSCADOR))
                    .text_color(color_texto)
                    .child(
                        InputBase::new("buscador-campo")
                            .flex()
                            .items_center()
                            .flex_1()
                            .min_w(px(0.0))
                            .h(px(ALTO_BUSCADOR))
                            .text_size(px(TEXTO_BUSCADOR))
                            .text_color(color_texto)
                            .font_family(familia_ui())
                            .child(Input::new(&self.input_busqueda)),
                    ),
            );
        if !busqueda_vacia {
            let boton_x = BotonPixelado::nuevo(
                "limpiar_busqueda",
                RUTA_ICONO_BORRAR_LETRAS,
                false,
                move |_, window, cx| {
                    input_limpiar.update(cx, |estado, cx| {
                        estado.set_value("", window, cx);
                        estado.focus(window, cx);
                    });
                    debil_limpiar
                        .update(cx, |this, cx| {
                            this.busqueda.clear();
                            cx.notify();
                        })
                        .ok();
                },
            )
            .pequeno()
            .glifo(ICONO_M)
            .paleta(*paleta)
            .etiqueta(cadena(Clave::ComunQuitarBusqueda));
            campo = campo.child(boton_x);
        }

        campo = campo.on_mouse_down(MouseButton::Left, move |_, window, cx| {
            input_clic.update(cx, |estado, cx| estado.focus(window, cx));
            debil_clic
                .update(cx, |this, cx| {
                    this.clic_en_buscador = true;
                    cx.notify();
                })
                .ok();
        });

        div()
            .id("buscador")
            .relative()
            .h_full()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .overflow_hidden()
            .child(campo)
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

fn isotipo(paleta: &PaletaAlbum) -> Div {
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
        ancho_buscador_abierto, oscurecido, recortar_titulo_barra_con, texto_categoria,
        ANCHO_BUSCADOR_BARRA, ANCHO_BUSCADOR_MIN,
    };

    fn diez_por_caracter(texto: &str) -> f32 {
        texto.chars().count() as f32 * 10.0
    }

    #[test]
    fn el_brillo_del_isotipo_oscurece_cada_canal() {
        assert_eq!(oscurecido(0x9f_d63a), 0x7f_ab_2e);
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
    fn el_buscador_se_acota_al_hueco_real_con_minimo() {
        // Con sitio de sobra usa el ancho de barra.
        let amplio = ancho_buscador_abierto(1200.0, 0.0, 0, 0.0, 0.0);
        assert_eq!(amplio, ANCHO_BUSCADOR_BARRA);

        // Con acciones y número baja de 270 pero no del mínimo.
        let medio = ancho_buscador_abierto(380.0, 76.0, 4, 26.0, 48.0);
        assert!(medio < ANCHO_BUSCADOR_BARRA);
        assert!(medio >= ANCHO_BUSCADOR_MIN);

        // En ventana muy estrecha nunca baja del mínimo.
        let estrecho = ancho_buscador_abierto(200.0, 76.0, 4, 26.0, 48.0);
        assert_eq!(estrecho, ANCHO_BUSCADOR_MIN);
    }
}
