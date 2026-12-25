//! Cuadros desplegables de la barra de título: orden y carpetas.

use crate::tema::TEXTO_M;
use crate::tema::{ESPACIO_S};
use std::path::Path;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, Div, Hsla, IntoElement, MouseButton, ParentElement, Pixels,
    SharedString, Stateful, Styled, Window, canvas, div, px, svg,
};

use crate::ajustes::{
    CategoriaColeccion, OrdenAlbumes, OrdenArtistas, OrdenCanciones, OrdenFavoritos,
};
use crate::comps::controles::{BotonPixelado, TooltipAnclado};
use crate::comps::foco::modo_teclado;
use crate::comps::overlays::{CajaDespliegue, EsquinaDespliegue, panel_desplegable};
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, ICONO_M, MS_CIERRE_MENU, MS_MARGEN_CIERRE_MENU, familia_ui,
    sombra_menu,
};
use crate::ui::raiz::Raiz;
use crate::ui::tema::color;
use crate::idioma::Clave;
use crate::idioma::texto as cadena;
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_ARRIBA_ABAJO, RUTA_ICONO_CARPETA, RUTA_ICONO_CARPETA_ABIERTA,
    RUTA_ICONO_ORDENAR, RUTA_ICONO_RESTABLECER,
};
use crate::tema::{anillo_foco, peligro, texto, texto_tenue};

const ANCHO_POPUP: f32 = 210.0;
const ALTO_ITEM: f32 = 34.0;
const PADDING_PANEL: f32 = ESPACIO_S;
const PADDING_PANEL_VERTICAL: f32 = ESPACIO_S;
const SEPARACION_PANEL: f32 = ESPACIO_S;

/// Mueve el foco del cuadro de orden con envoltura.
pub(super) fn mover_foco_circular(actual: usize, total: usize, delta: isize) -> usize {
    if total == 0 {
        return 0;
    }
    let actual = actual.min(total - 1) as isize;
    (actual + delta).rem_euclid(total as isize) as usize
}

impl Raiz {
    pub(super) fn orden_personalizado(&self) -> bool {
        match self.categoria {
            CategoriaColeccion::Albumes => {
                self.ajustes.orden_albumes != OrdenAlbumes::default()
                    || self.ajustes.invertir_albumes
            }
            CategoriaColeccion::Artistas => {
                self.ajustes.orden_artistas != OrdenArtistas::default()
                    || self.ajustes.invertir_artistas
            }
            CategoriaColeccion::Favoritos => {
                self.ajustes.orden_favoritos != OrdenFavoritos::default()
                    || self.ajustes.invertir_favoritos
            }
            CategoriaColeccion::Canciones => {
                self.ajustes.orden_canciones != OrdenCanciones::default()
                    || self.ajustes.invertir_canciones
            }
            _ => false,
        }
    }

    fn opciones_orden(&self) -> usize {
        match self.categoria {
            CategoriaColeccion::Albumes => 4,
            CategoriaColeccion::Artistas => 4,
            CategoriaColeccion::Canciones => 5,
            CategoriaColeccion::Favoritos => 4,
            _ => 0,
        }
    }

    /// Criterios + Invertir + Resetear (este último solo si hay cambios), o
    /// «Todas» + una entrada por carpeta raíz configurada.
    fn items_foco_orden(&self) -> usize {
        if self.popup_carpetas {
            let carpetas = self.ajustes.carpetas().len();
            return if carpetas == 1 { 0 } else { 1 + carpetas };
        }
        let opciones = self.opciones_orden();
        if opciones == 0 {
            return 0;
        }
        opciones + 1 + usize::from(self.orden_personalizado())
    }

    pub(super) fn render_boton_ordenar(
        &mut self,
        paleta: PaletaAlbum,
        debil: gpui::WeakEntity<Raiz>,
        _cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let abierto =
            self.orden_abierto && !self.orden_cerrando && !self.popup_carpetas;
        let activo = self.orden_personalizado();
        let debil_clic = debil.clone();
        let debil_marca = debil.clone();
        let mut boton = BotonPixelado::nuevo(
            "abrir_ordenar",
            RUTA_ICONO_ORDENAR,
            abierto,
            move |_, window, cx| {
                debil_clic
                    .update(cx, |this, cx| this.alternar_ordenar(window, cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .glifo(ICONO_M)
        .foco(self.foco_boton_ordenar.clone())
        .etiqueta(cadena(Clave::ComunOrdenarMayus));
        if activo {
            boton = boton.fondo_persistente();
        }

        // Rectángulo del botón para anclar el cuadro debajo.
        let bounds = self.bounds_orden.clone();
        let captura = canvas(
            move |rect, _window, _app| {
                bounds.set(rect);
            },
            |_bounds, _state, _window, _app| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        div()
            .id("tip-ordenar")
            .relative()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                debil_marca
                    .update(cx, |this, _cx| {
                        this.clic_en_orden = true;
                    })
                    .ok();
            })
            .tooltip_anclado_en(
                SharedString::from(cadena(Clave::ComunOrdenarMayus)),
                gpui_base::Placement::Bottom,
            )
            .child(div().relative().child(boton).child(captura))
    }

    /// Botón de carpetas, al lado de Ordenar y con las mismas reglas de
    /// aparición. Queda con fondo persistente mientras hay una carpeta activa.
    pub(super) fn render_boton_carpetas(
        &mut self,
        paleta: PaletaAlbum,
        debil: gpui::WeakEntity<Raiz>,
        _cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let abierto = self.orden_abierto && !self.orden_cerrando && self.popup_carpetas;
        let activo =
            self.carpeta_filtro.is_some() && self.ajustes.carpetas().len() > 1;
        let icono = if abierto || activo {
            RUTA_ICONO_CARPETA_ABIERTA
        } else {
            RUTA_ICONO_CARPETA
        };
        let debil_clic = debil.clone();
        let debil_marca = debil.clone();
        let etiqueta = cadena(Clave::AjustesPestanaCarpetas);
        let mut boton = BotonPixelado::nuevo(
            "abrir_carpetas",
            icono,
            abierto,
            move |_, window, cx| {
                debil_clic
                    .update(cx, |this, cx| this.alternar_carpetas(window, cx))
                    .ok();
            },
        )
        .paleta(paleta)
        .glifo(ICONO_M)
        .foco(self.foco_boton_carpetas.clone())
        .etiqueta(etiqueta);
        if activo {
            boton = boton.fondo_persistente();
        }

        let bounds = self.bounds_carpetas.clone();
        let captura = canvas(
            move |rect, _window, _app| {
                bounds.set(rect);
            },
            |_bounds, _state, _window, _app| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        div()
            .id("tip-carpetas")
            .relative()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                debil_marca
                    .update(cx, |this, _cx| {
                        this.clic_en_orden = true;
                    })
                    .ok();
            })
            .tooltip_anclado_en(SharedString::from(etiqueta), gpui_base::Placement::Bottom)
            .child(div().relative().child(boton).child(captura))
    }

    pub(super) fn alternar_ordenar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.alternar_popup_barra(false, window, cx);
    }

    pub(super) fn alternar_carpetas(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.alternar_popup_barra(true, window, cx);
    }

    fn alternar_popup_barra(
        &mut self,
        carpetas: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.permite_ordenar() {
            return;
        }
        // Con el buscador enfocado, `Ctrl+O` debe poder abrir el cuadro: se
        // cierra la edición del campo (si está vacío el buscador se recoge) y
        // el foco pasa al botón que lo ancla, igual que al pulsarlo con el
        // ratón; sin este cambio el popup no se pintaba hasta mover el ratón.
        let foco_boton = if carpetas {
            self.foco_boton_carpetas.clone()
        } else {
            self.foco_boton_ordenar.clone()
        };
        if self.orden_abierto && !self.orden_cerrando {
            if self.popup_carpetas == carpetas {
                self.cerrar_ordenar(cx);
                window.focus(&foco_boton, cx);
                return;
            }
            // Cambiar de panel (orden ↔ carpetas) no cierra el anterior con
            // animación: se sustituye en el sitio y se reancla al nuevo botón.
            self.generacion_orden = self.generacion_orden.wrapping_add(1);
            self.popup_carpetas = carpetas;
            self.clic_en_orden = false;
            self.indice_foco_orden = Some(0);
            self.ocultar_buscador_si_vacio(cx);
            window.focus(&foco_boton, cx);
            cx.notify();
            return;
        }
        self.generacion_orden = self.generacion_orden.wrapping_add(1);
        self.orden_abierto = true;
        self.orden_cerrando = false;
        self.popup_carpetas = carpetas;
        self.clic_en_orden = false;
        self.indice_foco_orden = Some(0);
        self.ocultar_buscador_si_vacio(cx);
        window.focus(&foco_boton, cx);
        cx.notify();
    }

    /// Inicia el cierre animado del cuadro de orden.
    pub(super) fn cerrar_ordenar(&mut self, cx: &mut Context<Self>) {
        if !self.orden_abierto || self.orden_cerrando {
            return;
        }
        self.orden_cerrando = true;
        self.generacion_orden = self.generacion_orden.wrapping_add(1);
        let generacion = self.generacion_orden;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(
                    MS_CIERRE_MENU + MS_MARGEN_CIERRE_MENU,
                ))
                .await;
            this.update(cx, |this, cx| {
                if this.generacion_orden == generacion && this.orden_cerrando {
                    this.orden_abierto = false;
                    this.orden_cerrando = false;
                    this.indice_foco_orden = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Recoge el cuadro sin animación (cambio de vista o categoría).
    pub(super) fn cerrar_ordenar_sin_foco(&mut self, cx: &mut Context<Self>) {
        self.clic_en_orden = false;
        if self.orden_abierto || self.orden_cerrando || self.indice_foco_orden.is_some() {
            self.orden_abierto = false;
            self.orden_cerrando = false;
            self.popup_carpetas = false;
            self.indice_foco_orden = None;
            self.generacion_orden = self.generacion_orden.wrapping_add(1);
            cx.notify();
        }
    }

    /// Flechas, `Tab` y `Shift+Tab` dentro del cuadro de orden.
    pub(super) fn mover_foco_orden(&mut self, delta: isize, cx: &mut Context<Self>) {
        let total = self.items_foco_orden();
        if total == 0 {
            return;
        }
        let actual = self.indice_foco_orden.unwrap_or(0);
        self.indice_foco_orden = Some(mover_foco_circular(actual, total, delta));
        cx.notify();
    }

    /// `Enter`/`Espacio` sobre el elemento enfocado del cuadro de orden.
    pub(super) fn activar_foco_orden(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.orden_abierto {
            return;
        }
        let indice = self.indice_foco_orden.unwrap_or(0);
        if self.popup_carpetas {
            let carpetas = self.ajustes.carpetas();
            if carpetas.len() == 1 || indice > carpetas.len() {
                return;
            }
            let carpeta = (indice > 0).then(|| carpetas[indice - 1].clone());
            self.fijar_carpeta_filtro(carpeta, cx);
            return;
        }
        let opciones = self.opciones_orden();
        if opciones == 0 {
            return;
        }
        if indice < opciones {
            match self.categoria {
                CategoriaColeccion::Albumes => {
                    let ordenes = [
                        OrdenAlbumes::Pistas,
                        OrdenAlbumes::Nombre,
                        OrdenAlbumes::Anio,
                        OrdenAlbumes::Agregado,
                    ];
                    self.fijar_orden_albumes(ordenes[indice], cx);
                }
                CategoriaColeccion::Artistas => {
                    let ordenes = [
                        OrdenArtistas::Nombre,
                        OrdenArtistas::Pistas,
                        OrdenArtistas::Albumes,
                        OrdenArtistas::Agregado,
                    ];
                    self.fijar_orden_artistas(ordenes[indice], cx);
                }
                CategoriaColeccion::Canciones => {
                    let ordenes = [
                        OrdenCanciones::Nombre,
                        OrdenCanciones::Artista,
                        OrdenCanciones::Album,
                        OrdenCanciones::Duracion,
                        OrdenCanciones::Agregado,
                    ];
                    self.fijar_orden_canciones(ordenes[indice], cx);
                }
                CategoriaColeccion::Favoritos => {
                    let ordenes = [
                        OrdenFavoritos::Anadido,
                        OrdenFavoritos::Duracion,
                        OrdenFavoritos::Artista,
                        OrdenFavoritos::Album,
                    ];
                    self.fijar_orden_favoritos(ordenes[indice], cx);
                }
                _ => {}
            }
            return;
        }
        if indice == opciones {
            self.invertir_orden_actual(cx);
            return;
        }
        if self.orden_personalizado() {
            self.resetear_orden_actual(window, cx);
        }
    }

    pub(super) fn render_popup_ordenar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.orden_abierto || !self.permite_ordenar() {
            return None;
        }
        if self.popup_carpetas {
            return self.render_popup_carpetas(window, cx);
        }
        let opciones_n = self.opciones_orden();
        if opciones_n == 0 {
            return None;
        }
        let paleta = self.paleta_interfaz(cx);
        let debil = cx.entity().downgrade();
        let categoria = self.categoria;
        let enfocado = if modo_teclado() {
            self.indice_foco_orden
        } else {
            None
        };
        let hay_cambios = self.orden_personalizado();
        let inverso = match categoria {
            CategoriaColeccion::Albumes => self.ajustes.invertir_albumes,
            CategoriaColeccion::Artistas => self.ajustes.invertir_artistas,
            CategoriaColeccion::Favoritos => self.ajustes.invertir_favoritos,
            CategoriaColeccion::Canciones => self.ajustes.invertir_canciones,
            _ => false,
        };

        let mut items = div().flex().flex_col().w_full();
        match categoria {
            CategoriaColeccion::Albumes => {
                for (indice, orden) in [
                    OrdenAlbumes::Pistas,
                    OrdenAlbumes::Nombre,
                    OrdenAlbumes::Anio,
                    OrdenAlbumes::Agregado,
                ]
                .into_iter()
                .enumerate()
                {
                    let activa = self.ajustes.orden_albumes == orden;
                    items = items.child(opcion_orden(
                        indice,
                        orden.etiqueta(),
                        activa,
                        enfocado == Some(indice),
                        paleta,
                        debil.clone(),
                        move |this, cx| {
                            this.fijar_orden_albumes(orden, cx);
                        },
                    ));
                }
            }
            CategoriaColeccion::Artistas => {
                for (indice, orden) in [
                    OrdenArtistas::Nombre,
                    OrdenArtistas::Pistas,
                    OrdenArtistas::Albumes,
                    OrdenArtistas::Agregado,
                ]
                .into_iter()
                .enumerate()
                {
                    let activa = self.ajustes.orden_artistas == orden;
                    items = items.child(opcion_orden(
                        indice,
                        orden.etiqueta(),
                        activa,
                        enfocado == Some(indice),
                        paleta,
                        debil.clone(),
                        move |this, cx| {
                            this.fijar_orden_artistas(orden, cx);
                        },
                    ));
                }
            }
            CategoriaColeccion::Canciones => {
                for (indice, orden) in [
                    OrdenCanciones::Nombre,
                    OrdenCanciones::Artista,
                    OrdenCanciones::Album,
                    OrdenCanciones::Duracion,
                    OrdenCanciones::Agregado,
                ]
                .into_iter()
                .enumerate()
                {
                    let activa = self.ajustes.orden_canciones == orden;
                    items = items.child(opcion_orden(
                        indice,
                        orden.etiqueta(),
                        activa,
                        enfocado == Some(indice),
                        paleta,
                        debil.clone(),
                        move |this, cx| {
                            this.fijar_orden_canciones(orden, cx);
                        },
                    ));
                }
            }
            CategoriaColeccion::Favoritos => {
                for (indice, orden) in [
                    OrdenFavoritos::Anadido,
                    OrdenFavoritos::Duracion,
                    OrdenFavoritos::Artista,
                    OrdenFavoritos::Album,
                ]
                .into_iter()
                .enumerate()
                {
                    let activa = self.ajustes.orden_favoritos == orden;
                    items = items.child(opcion_orden(
                        indice,
                        orden.etiqueta(),
                        activa,
                        enfocado == Some(indice),
                        paleta,
                        debil.clone(),
                        move |this, cx| {
                            this.fijar_orden_favoritos(orden, cx);
                        },
                    ));
                }
            }
            _ => return None,
        }

        let boton_invertir = boton_encabezado_orden(
            "invertir_orden",
            RUTA_ICONO_ARRIBA_ABAJO,
            if inverso {
                color(paleta.acento)
            } else {
                Hsla::transparent_black()
            },
            if inverso {
                color(paleta.sobre_acento)
            } else {
                color(paleta.acento)
            },
            if inverso {
                color(paleta.acento).opacity(0.9)
            } else {
                color(paleta.hover())
            },
            true,
            enfocado == Some(opciones_n),
            cadena(Clave::OrdenInvertir),
            debil.clone(),
            move |this, cx| this.invertir_orden_actual(cx),
        );
        let boton_reset = boton_encabezado_orden(
            "reset_orden",
            RUTA_ICONO_RESTABLECER,
            color(peligro()).opacity(0.14),
            color(peligro()),
            color(peligro()).opacity(0.24),
            hay_cambios,
            hay_cambios && enfocado == Some(opciones_n + 1),
            cadena(Clave::AjustesResetear),
            debil.clone(),
            move |this, cx| this.resetear_orden_actual_con_foco(cx),
        );

        let cabecera = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .gap(px(ESPACIO_S))
            .pb(px(ESPACIO_S))
            .child(
                div()
                    .text_size(px(TEXTO_M))
                    .text_color(color(texto_tenue()))
                    .font_family(familia_ui())
                    .child(cadena(Clave::OrdenarPor)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .child(boton_invertir)
                    .child(boton_reset),
            );

        // Anclado al botón de orden; las coordenadas del canvas ya vienen en
        // píxeles lógicos.
        let bounds = self.bounds_orden.get();
        // El ancho real lo fija el contenido; el alto es solo la referencia
        // inicial hasta que se mide el panel.
        let alto_estimado =
            PADDING_PANEL * 2.0 + ALTO_ITEM * opciones_n as f32 + ESPACIO_S + 24.0;
        let contenido = div()
            .id("popup_ordenar")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(ANCHO_POPUP - 2.0))
            .px(px(PADDING_PANEL))
            .py(px(PADDING_PANEL_VERTICAL))
            .gap(px(SEPARACION_PANEL))
            .child(cabecera)
            .child(items)
            // La rueda sobre el cuadro no desplaza la lista de detrás.
            .child(crate::comps::scroll::bloqueo_rueda("rueda_ordenar"));
        Some(panel_popup_barra(
            contenido,
            "popup_ordenar",
            "popup_ordenar",
            paleta,
            debil,
            bounds,
            alto_estimado,
            self.generacion_orden,
            self.orden_cerrando,
            window,
            cx,
        ))
    }

    fn render_popup_carpetas(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let paleta = self.paleta_interfaz(cx);
        let debil = cx.entity().downgrade();
        let enfocado = if modo_teclado() {
            self.indice_foco_orden
        } else {
            None
        };
        let carpetas = self.ajustes.carpetas();
        let mut items = div().flex().flex_col().w_full();
        if carpetas.len() == 1 {
            let ruta = &carpetas[0];
            items = items.child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .h(px(ALTO_ITEM))
                    .px(px(ESPACIO_S))
                    .text_size(px(TEXTO_M))
                    .text_color(color(texto()))
                    .font_family(familia_ui())
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .child(nombre_carpeta(ruta)),
                    ),
            );
        } else {
            items = items.child(opcion_orden(
                0,
                cadena(Clave::CarpetasTodas),
                self.carpeta_filtro.is_none(),
                enfocado == Some(0),
                paleta,
                debil.clone(),
                |this, cx| this.fijar_carpeta_filtro(None, cx),
            ));
            for (posicion, ruta) in carpetas.iter().enumerate() {
                let indice = posicion + 1;
                let activa = self.carpeta_filtro.as_deref() == Some(ruta.as_path());
                let ruta_click = ruta.clone();
                items = items.child(opcion_orden(
                    indice,
                    nombre_carpeta(ruta),
                    activa,
                    enfocado == Some(indice),
                    paleta,
                    debil.clone(),
                    move |this, cx| {
                        this.fijar_carpeta_filtro(Some(ruta_click.clone()), cx);
                    },
                ));
            }
        }
        let cabecera = div()
            .flex()
            .items_center()
            .w_full()
            .pb(px(ESPACIO_S))
            .child(
                div()
                    .text_size(px(TEXTO_M))
                    .text_color(color(texto_tenue()))
                    .font_family(familia_ui())
                    .child(cadena(Clave::AjustesPestanaCarpetas)),
            );
        let alto_estimado = PADDING_PANEL * 2.0
            + ALTO_ITEM * if carpetas.len() == 1 { 1 } else { carpetas.len() + 1 } as f32
            + ESPACIO_S
            + 24.0;
        let contenido = div()
            .id("popup_carpetas")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(ANCHO_POPUP - 2.0))
            .px(px(PADDING_PANEL))
            .py(px(PADDING_PANEL_VERTICAL))
            .gap(px(SEPARACION_PANEL))
            .child(cabecera)
            .child(items)
            .child(crate::comps::scroll::bloqueo_rueda("rueda_carpetas"));
        Some(panel_popup_barra(
            contenido,
            "popup_carpetas",
            "popup_carpetas",
            paleta,
            debil,
            self.bounds_carpetas.get(),
            alto_estimado,
            self.generacion_orden,
            self.orden_cerrando,
            window,
            cx,
        ))
    }

    /// Aplica la carpeta raíz elegida como filtro de las vistas de colección y
    /// recoge el panel.
    fn fijar_carpeta_filtro(
        &mut self,
        carpeta: Option<std::path::PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.clic_en_orden = false;
        if self.carpeta_filtro != carpeta {
            self.carpeta_filtro = carpeta;
            self.seleccion_lista = None;
            self.cursor_lista = None;
            self.arrastre_fila = None;
            self.fantasma_fila.borrow_mut().take();
            cx.notify();
        }
        self.cerrar_ordenar(cx);
    }

    fn fijar_orden_albumes(&mut self, orden: OrdenAlbumes, cx: &mut Context<Self>) {
        self.clic_en_orden = false;
        if self.ajustes.orden_albumes != orden {
            self.ajustes.orden_albumes = orden;
            self.persistir_ajustes(cx);
        }
        cx.notify();
    }

    fn fijar_orden_artistas(&mut self, orden: OrdenArtistas, cx: &mut Context<Self>) {
        self.clic_en_orden = false;
        if self.ajustes.orden_artistas != orden {
            self.ajustes.orden_artistas = orden;
            self.persistir_ajustes(cx);
        }
        cx.notify();
    }

    fn fijar_orden_favoritos(&mut self, orden: OrdenFavoritos, cx: &mut Context<Self>) {
        self.clic_en_orden = false;
        if self.ajustes.orden_favoritos != orden {
            self.ajustes.orden_favoritos = orden;
            self.persistir_ajustes(cx);
        }
        cx.notify();
    }

    fn fijar_orden_canciones(&mut self, orden: OrdenCanciones, cx: &mut Context<Self>) {
        self.clic_en_orden = false;
        if self.ajustes.orden_canciones != orden {
            self.ajustes.orden_canciones = orden;
            self.persistir_ajustes(cx);
        }
        cx.notify();
    }

    pub(super) fn invertir_orden_actual(&mut self, cx: &mut Context<Self>) {
        self.clic_en_orden = false;
        match self.categoria {
            CategoriaColeccion::Albumes => {
                self.ajustes.invertir_albumes = !self.ajustes.invertir_albumes;
            }
            CategoriaColeccion::Artistas => {
                self.ajustes.invertir_artistas = !self.ajustes.invertir_artistas;
            }
            CategoriaColeccion::Favoritos => {
                self.ajustes.invertir_favoritos = !self.ajustes.invertir_favoritos;
            }
            CategoriaColeccion::Canciones => {
                self.ajustes.invertir_canciones = !self.ajustes.invertir_canciones;
            }
            _ => return,
        }
        self.persistir_ajustes(cx);
        cx.notify();
    }

    fn resetear_orden_actual_con_foco(&mut self, cx: &mut Context<Self>) {
        if !self.orden_personalizado() {
            return;
        }
        match self.categoria {
            CategoriaColeccion::Albumes => {
                self.ajustes.orden_albumes = OrdenAlbumes::default();
                self.ajustes.invertir_albumes = false;
            }
            CategoriaColeccion::Artistas => {
                self.ajustes.orden_artistas = OrdenArtistas::default();
                self.ajustes.invertir_artistas = false;
            }
            CategoriaColeccion::Favoritos => {
                self.ajustes.orden_favoritos = OrdenFavoritos::default();
                self.ajustes.invertir_favoritos = false;
            }
            CategoriaColeccion::Canciones => {
                self.ajustes.orden_canciones = OrdenCanciones::default();
                self.ajustes.invertir_canciones = false;
            }
            _ => return,
        }
        self.clic_en_orden = false;
        self.persistir_ajustes(cx);
        // Al quedarse sin cambios el cuadro se recoge y devuelve el foco a su
        // botón (como con `Esc`).
        self.cerrar_ordenar(cx);
        cx.notify();
    }

    /// `Enter` sobre «Resetear»: cierra el cuadro y devuelve el foco a Ordenar.
    fn resetear_orden_actual(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.resetear_orden_actual_con_foco(cx);
        window.focus(&self.foco_boton_ordenar, cx);
    }
}

/// Envuelve el contenido de un panel de la barra con su anclaje bajo el botón
/// de origen, borde, sombra y despliegue animado.
#[allow(clippy::too_many_arguments)]
fn panel_popup_barra(
    contenido: Stateful<Div>,
    id: &'static str,
    clave_medida: &'static str,
    paleta: PaletaAlbum,
    debil: gpui::WeakEntity<Raiz>,
    bounds: Bounds<Pixels>,
    alto_estimado: f32,
    generacion: u64,
    cerrando: bool,
    window: &mut Window,
    cx: &mut Context<Raiz>,
) -> AnyElement {
    let (izquierda, arriba, ancla_derecha) = if bounds.size.width > px(0.0) {
        let derecha = f32::from(bounds.origin.x + bounds.size.width);
        let izquierda = (derecha - ANCHO_POPUP).max(8.0);
        let arriba = f32::from(bounds.origin.y + bounds.size.height) + 8.0;
        (izquierda, arriba, derecha)
    } else {
        let derecha = f32::from(window.viewport_size().width) - 12.0;
        (
            (derecha - ANCHO_POPUP).max(8.0),
            ALTO_BARRA_TITULO + 4.0,
            derecha,
        )
    };
    let panel = div()
        .occlude()
        .absolute()
        .rounded(px(6.0))
        .border_1()
        .border_color(color(paleta.borde))
        .bg(color(paleta.panel_menu()))
        .shadow(sombra_menu())
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            debil
                .update(cx, |this, _cx| {
                    this.clic_en_orden = true;
                })
                .ok();
        })
        .child(contenido);
    let desde_derecha = (izquierda + ANCHO_POPUP - ancla_derecha).abs() < 0.5;
    panel_desplegable(
        panel,
        id,
        clave_medida,
        generacion,
        cerrando,
        CajaDespliegue {
            izquierda,
            arriba,
            ancho: ANCHO_POPUP,
            alto_estimado,
            borde: 1.0,
            esquina: if desde_derecha {
                EsquinaDespliegue::ArribaDerecha
            } else {
                EsquinaDespliegue::ArribaIzquierda
            },
        },
        window,
        cx,
    )
}

/// Nombre visible de una carpeta raíz indexada.
fn nombre_carpeta(ruta: &Path) -> String {
    ruta.file_name()
        .map(|nombre| nombre.to_string_lossy().into_owned())
        .filter(|nombre| !nombre.is_empty())
        .unwrap_or_else(|| ruta.display().to_string())
}

/// Opción de orden o carpeta: fila con hover y anillo de foco sin mover el layout.
fn opcion_orden(
    indice: usize,
    etiqueta: impl Into<SharedString>,
    activa: bool,
    enfocada: bool,
    paleta: PaletaAlbum,
    debil: gpui::WeakEntity<Raiz>,
    al_pulsar: impl Fn(&mut Raiz, &mut Context<Raiz>) + 'static,
) -> Stateful<Div> {
    let etiqueta: SharedString = etiqueta.into();
    let color_texto = if activa {
        color(paleta.sobre_acento)
    } else {
        color(texto())
    };
    let fondo = if activa {
        color(paleta.acento)
    } else {
        color(paleta.panel_menu())
    };
    let fondo_hover = if activa {
        color(paleta.acento).opacity(0.9)
    } else {
        color(paleta.hover())
    };
    let bordes = if enfocada {
        color(anillo_foco())
    } else {
        Hsla::transparent_black()
    };
    let debil_hover = debil.clone();
    div()
        .id(SharedString::from(format!("orden_opcion_{indice}")))
        .flex()
        .items_center()
        .w_full()
        .h(px(ALTO_ITEM))
        .px(px(ESPACIO_S))
        .border_2()
        .border_color(bordes)
        .rounded(px(6.0))
        .bg(fondo)
        .hover(move |s| s.bg(fondo_hover))
        .text_size(px(TEXTO_M))
        .text_color(color_texto)
        .font_family(familia_ui())
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .child(etiqueta),
        )
        .on_hover(move |hovered, _window, cx| {
            if *hovered && modo_teclado() {
                debil_hover
                    .update(cx, |this, cx| {
                        if this.indice_foco_orden != Some(indice) {
                            this.indice_foco_orden = Some(indice);
                            cx.notify();
                        }
                    })
                    .ok();
            }
        })
        .on_click(move |_, _window, cx| {
            debil.update(cx, |this, cx| al_pulsar(this, cx)).ok();
        })
}

/// Botón de icono del encabezado (invertir / resetear), con tooltip.
#[allow(clippy::too_many_arguments)]
fn boton_encabezado_orden(
    id: &'static str,
    icono: &'static str,
    fondo: Hsla,
    color_icono: Hsla,
    fondo_hover: Hsla,
    habilitado: bool,
    enfocado: bool,
    tooltip: &'static str,
    debil: gpui::WeakEntity<Raiz>,
    al_pulsar: impl Fn(&mut Raiz, &mut Context<Raiz>) + 'static,
) -> AnyElement {
    let fondo_hover = if habilitado {
        fondo_hover
    } else {
        fondo
    };
    let bordes = if enfocado && habilitado {
        color(anillo_foco())
    } else {
        Hsla::transparent_black()
    };
    let mut boton = div()
        .id(SharedString::from(format!("orden_btn_{id}")))
        .flex()
        .items_center()
        .justify_center()
        .h(px(24.0))
        .px(px(ESPACIO_S))
        .border_2()
        .border_color(bordes)
        .rounded(px(6.0))
        .bg(fondo)
        .child(
            svg()
                .path(icono)
                .size(px(ICONO_M))
                .text_color(color_icono),
        );
    if habilitado {
        boton = boton
            .hover(move |s| s.bg(fondo_hover))
            .on_click(move |_, _window, cx| {
                debil.update(cx, |this, cx| al_pulsar(this, cx)).ok();
            });
    } else {
        boton = boton.opacity(0.4);
    }
    div()
        .id(SharedString::from(format!("tip-orden-{id}")))
        .tooltip_anclado_en(
            SharedString::from(tooltip),
            gpui_base::Placement::Top,
        )
        .child(boton)
        .into_any_element()
}

#[cfg(test)]
mod pruebas {
    use super::{mover_foco_circular, nombre_carpeta};
    use std::path::Path;

    #[test]
    fn el_nombre_de_carpeta_usa_el_ultimo_tramo_o_la_ruta_si_no_hay() {
        assert_eq!(nombre_carpeta(&Path::new("musica").join("Rock")), "Rock");
        assert_eq!(nombre_carpeta(Path::new("")), "");
    }

    #[test]
    fn el_foco_del_cuadro_de_orden_rodea_por_los_extremos() {
        assert_eq!(mover_foco_circular(0, 5, 1), 1);
        assert_eq!(mover_foco_circular(4, 5, 1), 0);
        assert_eq!(mover_foco_circular(0, 5, -1), 4);
        assert_eq!(mover_foco_circular(9, 5, 0), 4);
        assert_eq!(mover_foco_circular(2, 0, 1), 0);
    }
}
