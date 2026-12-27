//! Sidebar del shell GPUI: categorías, acciones y plegado animado.

use crate::tema::{TEXTO_S, TEXTO_M};
use crate::tema::ESPACIO_S;
use gpui::prelude::*;
use gpui::{
    AnimationExt as _, AnyElement, Context, Div, FocusHandle, Hsla, IntoElement, ParentElement,
    SharedString, SpringAnimation, SpringConfig, Stateful, Styled, Window, WindowControlArea,
    div, svg,
};
use crate::comps::tokens::px;

use crate::ajustes::CategoriaColeccion;
use crate::comps::controles::TooltipAnclado;
use crate::comps::foco::anillo_visible;
use crate::comps::pintura::silueta_pixelada;
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, ICONO_M, ICONO_S, LADO_BOTON_ICONO, PADDING_BARRA_TITULO,
    SEPARACION_ICONO_TEXTO, familia_ui,
};
use crate::ui::raiz::{CATEGORIAS_SIDEBAR, Raiz};
use crate::ui::tema::color;
use crate::idioma::Clave;
use crate::idioma::texto as cadena;
use crate::recursos::{
    RUTA_ICONO_AJUSTES, RUTA_ICONO_ALBUMES, RUTA_ICONO_ARTISTAS, RUTA_ICONO_CANCIONES,
    RUTA_ICONO_COLA, RUTA_ICONO_CONTRAER, RUTA_ICONO_FAVORITOS, RUTA_ICONO_LISTA_REP,
    RUTA_ICONO_PLAY, RUTA_ICONO_TECLADO,
};
use crate::tema::anillo_foco;

/// Ancho a partir del cual el sidebar vuelve a mostrar los textos.
const ANCHO_MIN_TEXTO: f32 = 140.0;
/// Recorte de esquina del resalte y la selección de las filas.
const RECORTE_FILA: f32 = 4.0;
/// Relleno horizontal de las filas.
const RELLENO_FILA: f32 = ESPACIO_S;
/// Relleno vertical de las filas, más estrecho que el horizontal.
const RELLENO_FILA_V: f32 = ESPACIO_S / 2.0;
/// Muelle crítico del resalte deslizante (~200 ms, sin rebote).
const MUELLE_RESALTE: SpringConfig = SpringConfig::new(987.0, 62.8, 1.0);
/// Alto de una fila de categoría: línea de texto base + relleno vertical.
fn alto_fila() -> f32 {
    crate::tema::alto_linea(TEXTO_M, crate::tema::INTERLINEADO_TEXTO) + RELLENO_FILA_V * 2.0
}

/// Anillo de foco de 2 px fuera de la fila (no desplaza ni la recorta).
fn anillo_fila() -> Div {
    div()
        .absolute()
        .top(px(-2.0))
        .left(px(-2.0))
        .right(px(-2.0))
        .bottom(px(-2.0))
        .rounded(px(6.0))
        .border_2()
        .border_color(color(anillo_foco()))
}

impl Raiz {
    fn fijar_hover_sidebar(&mut self, id: &'static str, dentro: bool, cx: &mut Context<Self>) {
        let nuevo = if dentro {
            Some(id)
        } else if self.sidebar_hover == Some(id) {
            None
        } else {
            self.sidebar_hover
        };
        if self.sidebar_hover != nuevo {
            self.sidebar_hover = nuevo;
            cx.notify();
        }
    }

    pub(super) fn render_sidebar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // El resalte sigue al destino pendiente para moverse al pulsar, sin
        // esperar a que la página actual termine de salir.
        let actual = self
            .transicion_categoria
            .as_ref()
            .and_then(|t| t.destino)
            .unwrap_or(self.categoria);
        let contraida = self.barra_lateral_contraida;
        let mostrar_textos = self.ancho_lateral >= ANCHO_MIN_TEXTO;
        let opacidad_textos = self.opacidad_textos_lateral;
        let paleta = self.paleta_interfaz(cx);
        let fondo_resalte = color(paleta.acento);
        let texto_resalte = color(paleta.sobre_acento);
        let fondo_hover = color(paleta.hover());
        let texto_hover = color(paleta.acento);
        let ancho_fila = (self.ancho_lateral - RELLENO_FILA * 2.0).max(0.0);
        let alto_fila = alto_fila();
        let debil = cx.entity().downgrade();

        // Botón de contraer/expandir: primer tab stop del sidebar. Gira 180°
        // cuando está contraído sin cambiar de glifo.
        let debil_alternar = debil.clone();
        let foco_alternar = self.foco_sidebar_alternar.clone();
        let etiqueta_alternar = if contraida {
            cadena(Clave::SidebarExpandir)
        } else {
            cadena(Clave::SidebarContraer)
        };
        let transformacion = contraida.then(|| {
            gpui::Transformation::rotate(gpui::radians(std::f32::consts::PI))
        });
        let icono_alternar = svg()
            .path(RUTA_ICONO_CONTRAER)
            .size(px(ICONO_S))
            .text_color(color(crate::tema::texto_tenue()))
            .group_hover("alternar_barra_lateral", move |estilo| {
                estilo.text_color(texto_hover)
            });
        let icono_alternar = if let Some(trans) = transformacion {
            icono_alternar.with_transformation(trans)
        } else {
            icono_alternar
        };
        let boton_alternar = div()
            .id("alternar_barra_lateral")
            .group("alternar_barra_lateral")
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .size(px(LADO_BOTON_ICONO))
            .rounded(px(6.0))
            .hover(move |s| s.bg(fondo_hover))
            .track_focus(&foco_alternar)
            .on_click(move |_, window, cx| {
                foco_alternar.focus(window, cx);
                debil_alternar
                    .update(cx, |this, cx| this.alternar_barra_lateral(window, cx))
                    .ok();
            })
            .aria_label(etiqueta_alternar)
            .child(icono_alternar);
        let boton_alternar = if anillo_visible(Some(&self.foco_sidebar_alternar), window) {
            boton_alternar.child(anillo_fila())
        } else {
            boton_alternar
        };

        // Expandido: «RETROLY» a la izquierda y el botón a la derecha.
        // Contraído: el botón centrado con zona de arrastre a ambos lados.
        //NoRevisadoLinux: el arrastre de la franja superior depende del gestor
        //de ventanas en Linux.
        let barra_superior: AnyElement = if mostrar_textos {
            div()
                .w_full()
                .h(px(ALTO_BARRA_TITULO))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(ESPACIO_S))
                .px(px(PADDING_BARRA_TITULO))
                .child(
                    div()
                        .id("sidebar_superior")
                        .flex_1()
                        .h_full()
                        .flex()
                        .items_center()
                        .window_control_area(WindowControlArea::Drag)
                        .child(
                            div()
                                .text_size(px(TEXTO_M))
                                .text_color(color(crate::tema::texto_tenue()))
                                .opacity(opacidad_textos)
                                .font_family(familia_ui())
                                .child(cadena(Clave::SidebarMarca)),
                        ),
                )
                .child(boton_alternar)
                .into_any_element()
        } else {
            div()
                .w_full()
                .h(px(ALTO_BARRA_TITULO))
                .flex_shrink_0()
                .flex()
                .items_center()
                .px(px(PADDING_BARRA_TITULO))
                .child(
                    div()
                        .id("sidebar_contraida_izquierda")
                        .flex_1()
                        .h_full()
                        .window_control_area(WindowControlArea::Drag),
                )
                .child(boton_alternar)
                .child(
                    div()
                        .id("sidebar_contraida_derecha")
                        .flex_1()
                        .h_full()
                        .window_control_area(WindowControlArea::Drag),
                )
                .into_any_element()
        };

        let total_albumes = self.coleccion.albums.len();
        let total_canciones = self.coleccion.total_pistas;
        let total_artistas = self.coleccion.artistas.len();
        let total_favoritos = self.favoritos.rutas().len();
        let total_listas = self.listas.listas.len();
        let total_cola = self.cola.pistas().len();
        // Durante el escaneo en vivo no hay recuento completo que enseñar.
        let ocultar_recuentos = self.estado == crate::ui::raiz::EstadoCarga::Escaneando;

        let filas = [
            (RUTA_ICONO_ALBUMES, total_albumes),
            (RUTA_ICONO_CANCIONES, total_canciones),
            (RUTA_ICONO_ARTISTAS, total_artistas),
            (RUTA_ICONO_FAVORITOS, total_favoritos),
            (RUTA_ICONO_LISTA_REP, total_listas),
            (RUTA_ICONO_COLA, total_cola),
        ];

        let mut cuerpo = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .px(px(RELLENO_FILA))
            .pb(px(RELLENO_FILA))
            .gap(px(ESPACIO_S))
            .items_center();

        let posicion_resalte = CATEGORIAS_SIDEBAR
            .iter()
            .filter(|categoria| self.categoria_visible(**categoria))
            .position(|categoria| *categoria == actual);
        if let Some(posicion) = posicion_resalte {
            let y = posicion as f32 * (alto_fila + ESPACIO_S);
            cuerpo = cuerpo.child(
                div()
                    .absolute()
                    .left(px(RELLENO_FILA))
                    .top(px(0.0))
                    .w(px(ancho_fila))
                    .h(px(alto_fila))
                    .child(silueta_pixelada(fondo_resalte, RECORTE_FILA))
                    .with_spring(
                        SharedString::from("resalte_categoria_sidebar"),
                        SpringAnimation::new(MUELLE_RESALTE).to(y).with_epsilon(0.1),
                        |el, y| el.top(px(y)),
                    ),
            );
        }

        for (posicion, (icono, cantidad)) in filas.into_iter().enumerate() {
            let categoria = CATEGORIAS_SIDEBAR[posicion];
            if !self.categoria_visible(categoria) {
                continue;
            }
            let cantidad = (!ocultar_recuentos).then_some(cantidad);
            let seleccionada = categoria == actual;
            let id = id_categoria(categoria);
            let hovered = mostrar_textos && self.sidebar_hover == Some(id);
            let debil = debil.clone();
            let debil_hover = debil.clone();
            let foco = self.focos_categoria[posicion].clone();
            let etiqueta = categoria.etiqueta().to_string();
            let fila = fila_categoria(
                id,
                icono,
                etiqueta.clone(),
                cantidad,
                seleccionada,
                hovered,
                mostrar_textos,
                opacidad_textos,
                ancho_fila,
                alto_fila,
                texto_resalte,
                fondo_hover,
                texto_hover,
                &foco,
                window,
            );
            let fila = if !mostrar_textos {
                fila.tooltip_anclado_en(
                    SharedString::from(etiqueta),
                    gpui_base::Placement::Right,
                )
            } else {
                fila
            };
            let fila = if mostrar_textos {
                fila.on_hover(move |dentro, _window, cx| {
                    debil_hover
                        .update(cx, |this, cx| this.fijar_hover_sidebar(id, *dentro, cx))
                        .ok();
                })
            } else {
                fila
            };
            let foco_clic = foco.clone();
            cuerpo = cuerpo.child(fila.on_click(move |_, window, cx| {
                foco_clic.focus(window, cx);
                debil
                    .update(cx, |this, cx| this.fijar_categoria(categoria, cx))
                    .ok();
            }));
        }

        cuerpo = cuerpo.child(div().flex_1());

        // «Actualizar»: solo aparece cuando la actualización ya está descargada
        // y lista para instalar (nunca en la versión MSIX de Microsoft Store).
        if self.actualizacion.fase.lista()
            && crate::utils::actualizacion::soportada()
            && !self.ajustes.actualizaciones_detenidas
        {
            let debil_actualizar = debil.clone();
            let debil_hover_actualizar = debil.clone();
            let foco_actualizar = self.foco_sidebar_actualizar.clone();
            let hovered_actualizar =
                mostrar_textos && self.sidebar_hover == Some("sidebar_actualizar");
            let fila_actualizar = fila_accion(
                "sidebar_actualizar",
                RUTA_ICONO_PLAY,
                cadena(Clave::SidebarActualizar).to_string(),
                None,
                hovered_actualizar,
                mostrar_textos,
                opacidad_textos,
                ancho_fila,
                fondo_hover,
                texto_hover,
                &foco_actualizar,
                window,
            );
            let fila_actualizar = if !mostrar_textos {
                fila_actualizar.tooltip_anclado_en(
                    SharedString::from(cadena(Clave::SidebarActualizar)),
                    gpui_base::Placement::Right,
                )
            } else {
                fila_actualizar
            };
            let fila_actualizar = if mostrar_textos {
                fila_actualizar.on_hover(move |dentro, _window, cx| {
                    debil_hover_actualizar
                        .update(cx, |this, cx| {
                            this.fijar_hover_sidebar("sidebar_actualizar", *dentro, cx)
                        })
                        .ok();
                })
            } else {
                fila_actualizar
            };
            let foco_clic = foco_actualizar.clone();
            cuerpo = cuerpo.child(fila_actualizar.on_click(move |_, window, cx| {
                foco_clic.focus(window, cx);
                debil_actualizar
                    .update(cx, |this, cx| this.instalar_actualizacion(cx))
                    .ok();
            }));
        }

        // Acciones pegadas al fondo: ATAJOS (F1) y AJUSTES (F2).
        let debil_atajos = debil.clone();
        let debil_hover_atajos = debil.clone();
        let foco_atajos = self.foco_sidebar_atajos.clone();
        let hovered_atajos =
            mostrar_textos && self.sidebar_hover == Some("abrir_atajos");
        let fila_atajos = fila_accion(
            "abrir_atajos",
            RUTA_ICONO_TECLADO,
            cadena(Clave::AtajosAbrev).to_string(),
            Some("f1"),
            hovered_atajos,
            mostrar_textos,
            opacidad_textos,
            ancho_fila,
            fondo_hover,
            texto_hover,
            &foco_atajos,
            window,
        );
        let fila_atajos = if !mostrar_textos {
            fila_atajos.tooltip_anclado_en(
                SharedString::from(cadena(Clave::AtajosAbrev)),
                gpui_base::Placement::Right,
            )
        } else {
            fila_atajos
        };
        let fila_atajos = if mostrar_textos {
            fila_atajos.on_hover(move |dentro, _window, cx| {
                debil_hover_atajos
                    .update(cx, |this, cx| {
                        this.fijar_hover_sidebar("abrir_atajos", *dentro, cx)
                    })
                    .ok();
            })
        } else {
            fila_atajos
        };
        let foco_clic = foco_atajos.clone();
        cuerpo = cuerpo.child(fila_atajos.on_click(move |_, window, cx| {
            foco_clic.focus(window, cx);
            debil_atajos
                .update(cx, |this, cx| this.abrir_atajos(cx))
                .ok();
        }));

        let debil_ajustes = debil.clone();
        let debil_hover_ajustes = debil.clone();
        let foco_ajustes = self.foco_sidebar_ajustes.clone();
        let hovered_ajustes =
            mostrar_textos && self.sidebar_hover == Some("abrir_ajustes");
        let fila_ajustes = fila_accion(
            "abrir_ajustes",
            RUTA_ICONO_AJUSTES,
            cadena(Clave::SidebarAjustes).to_string(),
            Some("f2"),
            hovered_ajustes,
            mostrar_textos,
            opacidad_textos,
            ancho_fila,
            fondo_hover,
            texto_hover,
            &foco_ajustes,
            window,
        );
        let fila_ajustes = if !mostrar_textos {
            fila_ajustes.tooltip_anclado_en(
                SharedString::from(cadena(Clave::SidebarAjustes)),
                gpui_base::Placement::Right,
            )
        } else {
            fila_ajustes
        };
        let fila_ajustes = if mostrar_textos {
            fila_ajustes.on_hover(move |dentro, _window, cx| {
                debil_hover_ajustes
                    .update(cx, |this, cx| {
                        this.fijar_hover_sidebar("abrir_ajustes", *dentro, cx)
                    })
                    .ok();
            })
        } else {
            fila_ajustes
        };
        let foco_clic = foco_ajustes.clone();
        cuerpo = cuerpo.child(fila_ajustes.on_click(move |_, window, cx| {
            foco_clic.focus(window, cx);
            debil_ajustes
                .update(cx, |this, cx| this.abrir_ajustes(cx))
                .ok();
        }));

        let foco_area = self.foco_area_sidebar.clone();
        div()
            .id("area_sidebar")
            .track_focus(&foco_area)
            .relative()
            .w(px(self.ancho_lateral))
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(barra_superior)
            .child(cuerpo)
            .into_any_element()
    }
}

fn id_categoria(categoria: CategoriaColeccion) -> &'static str {
    match categoria {
        CategoriaColeccion::Albumes => "categoria_albumes",
        CategoriaColeccion::Canciones => "categoria_canciones",
        CategoriaColeccion::Artistas => "categoria_artistas",
        CategoriaColeccion::Favoritos => "categoria_favoritos",
        CategoriaColeccion::Listas => "categoria_listas",
        CategoriaColeccion::ColaActual => "categoria_cola",
    }
}

/// Fila seleccionable de categoría con icono, etiqueta y recuento.
#[allow(clippy::too_many_arguments)]
fn fila_categoria(
    id: &'static str,
    icono: &'static str,
    etiqueta: String,
    cantidad: Option<usize>,
    seleccionada: bool,
    hovered: bool,
    mostrar_textos: bool,
    opacidad_textos: f32,
    ancho_fila: f32,
    alto_fila: f32,
    texto_resalte: Hsla,
    fondo_hover: Hsla,
    texto_hover: Hsla,
    foco: &FocusHandle,
    window: &Window,
) -> Stateful<Div> {
    let color_icono = if seleccionada {
        texto_resalte
    } else if hovered {
        texto_hover
    } else {
        color(crate::tema::texto())
    };
    let color_texto = if seleccionada {
        texto_resalte
    } else if hovered {
        texto_hover
    } else {
        color(crate::tema::texto_tenue())
    };
    let opacidad_cantidad = if !seleccionada && hovered { 1.0 } else { 0.6 };

    let icono_el = svg()
        .path(icono)
        .size(px(ICONO_M))
        .flex_shrink_0()
        .text_color(color_icono);
    let icono_el = if seleccionada || mostrar_textos {
        icono_el
    } else {
        icono_el.group_hover(id, move |estilo| {
            estilo.text_color(texto_hover)
        })
    };

    let contenido = div()
        .relative()
        .flex()
        .items_center()
        .w_full()
        .px(px(RELLENO_FILA))
        .py(px(RELLENO_FILA_V))
        .gap(px(SEPARACION_ICONO_TEXTO))
        .when(!mostrar_textos, |el| el.justify_center())
        .child(icono_el)
        .when(mostrar_textos, |el| {
            let etiqueta_el = div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .font_family(familia_ui())
                .text_size(px(TEXTO_M))
                .text_color(color_texto)
                .child(etiqueta);
            let cantidad_el = cantidad.map(|cantidad| {
                div()
                    .flex_shrink_0()
                    .text_size(px(TEXTO_S))
                    .text_color(color_texto)
                    .opacity(opacidad_cantidad)
                    .child(crate::utils::formatear::recuento(cantidad))
            });
            el.child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .opacity(opacidad_textos)
                    .child(etiqueta_el)
                    .when_some(cantidad_el, |fila, cantidad_el| fila.child(cantidad_el)),
            )
        });

    let hover_silueta = silueta_pixelada(fondo_hover, RECORTE_FILA).opacity(0.0);
    let hover_silueta = if seleccionada {
        hover_silueta
    } else {
        hover_silueta.group_hover(id, |estilo| estilo.opacity(1.0))
    };
    let mut fila = div()
        .id(id)
        .group(id)
        .relative()
        .flex()
        .items_center()
        .w(px(ancho_fila))
        .h(px(alto_fila))
        // Alto fijo: si encoge con poco espacio, el resalte (que usa este
        // mismo alto) deja de cuadrar con las filas inferiores.
        .flex_shrink_0()
        .track_focus(foco)
        .child(hover_silueta)
        .child(contenido);
    if anillo_visible(Some(foco), window) {
        fila = fila.child(anillo_fila());
    }
    fila
}

/// Fila de acción del sidebar (atajos, ajustes) con icono, etiqueta y pista.
#[allow(clippy::too_many_arguments)]
fn fila_accion(
    id: &'static str,
    icono: &'static str,
    etiqueta: String,
    pista: Option<&'static str>,
    hovered: bool,
    mostrar_textos: bool,
    opacidad_textos: f32,
    ancho_fila: f32,
    fondo_hover: Hsla,
    texto_hover: Hsla,
    foco: &FocusHandle,
    window: &Window,
) -> Stateful<Div> {
    let color_icono = if hovered {
        texto_hover
    } else {
        color(crate::tema::texto())
    };
    let color_base = if hovered {
        texto_hover
    } else {
        color(crate::tema::texto_tenue())
    };
    let opacidad_pista = if hovered { 1.0 } else { 0.6 };
    let icono_el = svg()
        .path(icono)
        .size(px(ICONO_M))
        .flex_shrink_0()
        .text_color(color_icono);
    let icono_el = if mostrar_textos {
        icono_el
    } else {
        icono_el.group_hover(id, move |estilo| {
            estilo.text_color(texto_hover)
        })
    };

    let contenido = div()
        .relative()
        .flex()
        .items_center()
        .w_full()
        .px(px(RELLENO_FILA))
        .py(px(RELLENO_FILA_V))
        .gap(px(SEPARACION_ICONO_TEXTO))
        .when(!mostrar_textos, |el| el.justify_center())
        .child(icono_el)
        .when(mostrar_textos, |el| {
            let etiqueta_el = div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .font_family(familia_ui())
                .text_size(px(TEXTO_M))
                .text_color(color_base)
                .child(etiqueta);
            el.child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .opacity(opacidad_textos)
                    .child(etiqueta_el)
                    .when_some(pista, |el, pista| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(TEXTO_S))
                                .text_color(color_base)
                                .opacity(opacidad_pista)
                                .child(pista),
                        )
                    }),
            )
        });

    let mut fila = div()
        .id(id)
        .group(id)
        .relative()
        .flex()
        .items_center()
        .w(px(ancho_fila))
        .flex_shrink_0()
        .track_focus(foco)
        .child(
            silueta_pixelada(fondo_hover, RECORTE_FILA)
                .opacity(0.0)
                .group_hover(id, |estilo| estilo.opacity(1.0)),
        )
        .child(contenido);
    if anillo_visible(Some(foco), window) {
        fila = fila.child(anillo_fila());
    }
    fila
}
