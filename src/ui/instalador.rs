//! Asistente de instalación/desinstalación propio de Windows (GPUI).
//!
//! Ventana fija sin marco con las esquinas redondeadas, sombra y borde nativos
//! de Windows (como la mini) y fondo degradado verde muy oscuro → negro. Tres
//! vistas en slider: bienvenida (checks + Instalar…), progreso (cerrar
//! bloqueado) y fin («¡Listo! Es todo tuyo» + Abrir Retroly).

use std::sync::mpsc::Receiver;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, App, ClickEvent, Context, Div, FocusHandle, IntoElement,
    ParentElement, Render, SharedString, Styled, Window, WindowControlArea, div, ease_out_quint,
    linear_color_stop, linear_gradient, svg,
};

use crate::comps::controles::{BotonPixelado, BotonRetro, ColoresBoton, TamanoBoton};
use crate::comps::pintura::marco_pixelado;
use crate::comps::tokens::{
    ALTO_BARRA_TITULO, ESPACIO_L, ESPACIO_M, ESPACIO_S, ICONO_M, TEXTO_L, TEXTO_M, TEXTO_TITULO,
    familia_titulo, familia_ui, px,
};
use crate::idioma::{Clave, texto as cadena};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_MINIMIZAR, RUTA_ICONO_QUITAR, RUTA_ICONO_SELECCIONAR, RUTA_ICONO_SELECCIONAR_LLENO,
};
use crate::tema::{
    ICONO_CERRAR_HOVER, INSTALADOR_ALTO, INSTALADOR_FONDO_ABAJO, INSTALADOR_FONDO_ARRIBA,
    ROJO_CERRAR_VENTANA,
};
use crate::ui::tema::color;
use crate::utils::instalador::{self, EventoInstalacion, ModoInstalador, OpcionesInstalacion};

const ANCHO_BARRA_PROGRESO: f32 = 300.0;
const ALTO_BARRA_PROGRESO: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Paso {
    Bienvenida,
    Instalando,
    Listo,
    Error,
}

pub struct Instalador {
    modo: ModoInstalador,
    paso: Paso,
    crear_inicio: bool,
    crear_escritorio: bool,
    quitar_datos: bool,
    instalado_previo: bool,
    desinstalando: bool,
    progreso: f32,
    objetivo: f32,
    receptor: Option<Receiver<EventoInstalacion>>,
    resultado: Option<Result<(), String>>,
    mensaje_error: Option<String>,
    generacion: u64,
    foco_minimizar: FocusHandle,
    foco_cerrar: FocusHandle,
    foco_instalar: FocusHandle,
    foco_abrir: FocusHandle,
    foco_reintentar: FocusHandle,
}

impl Instalador {
    pub fn nuevo(window: &mut Window, cx: &mut Context<Self>, modo: ModoInstalador) -> Self {
        let foco_instalar = cx.focus_handle();
        window.focus(&foco_instalar, cx);
        let instalado_previo = modo == ModoInstalador::Instalar && instalador::ya_instalado();
        let opciones = if instalado_previo {
            instalador::opciones_guardadas().unwrap_or(OpcionesInstalacion {
                crear_inicio: false,
                crear_escritorio: false,
            })
        } else {
            OpcionesInstalacion {
                crear_inicio: false,
                crear_escritorio: false,
            }
        };
        Self {
            modo,
            paso: Paso::Bienvenida,
            crear_inicio: opciones.crear_inicio,
            crear_escritorio: opciones.crear_escritorio,
            quitar_datos: false,
            instalado_previo,
            desinstalando: modo == ModoInstalador::Desinstalar,
            progreso: 0.0,
            objetivo: 0.0,
            receptor: None,
            resultado: None,
            mensaje_error: None,
            generacion: 1,
            foco_minimizar: cx.focus_handle(),
            foco_cerrar: cx.focus_handle(),
            foco_instalar,
            foco_abrir: cx.focus_handle(),
            foco_reintentar: cx.focus_handle(),
        }
    }

    pub fn bloquea_cierre(&self) -> bool {
        self.paso == Paso::Instalando
    }

    fn paleta(&self) -> PaletaAlbum {
        PaletaAlbum::del_tema()
    }

    fn empezar_instalacion(&mut self, cx: &mut Context<Self>) {
        if self.paso == Paso::Instalando {
            return;
        }
        self.desinstalando = false;
        let (emisor, receptor) = std::sync::mpsc::channel();
        self.receptor = Some(receptor);
        self.resultado = None;
        self.mensaje_error = None;
        self.progreso = 0.0;
        self.objetivo = 0.0;
        self.paso = Paso::Instalando;
        self.generacion += 1;
        instalador::iniciar_instalacion(
            OpcionesInstalacion {
                crear_inicio: self.crear_inicio,
                crear_escritorio: self.crear_escritorio,
            },
            emisor,
        );
        self.bucle_progreso(cx);
        cx.notify();
    }

    fn empezar_desinstalacion(&mut self, cx: &mut Context<Self>) {
        if self.paso == Paso::Instalando {
            return;
        }
        self.desinstalando = true;
        let (emisor, receptor) = std::sync::mpsc::channel();
        self.receptor = Some(receptor);
        self.resultado = None;
        self.mensaje_error = None;
        self.progreso = 0.0;
        self.objetivo = 0.0;
        self.paso = Paso::Instalando;
        self.generacion += 1;
        instalador::iniciar_desinstalacion(emisor, self.quitar_datos);
        self.bucle_progreso(cx);
        cx.notify();
    }

    fn bucle_progreso(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let seguir = this
                    .update(cx, |this, cx| this.avanzar(cx))
                    .unwrap_or(false);
                if !seguir {
                    break;
                }
            }
        })
        .detach();
    }

    fn avanzar(&mut self, cx: &mut Context<Self>) -> bool {
        if self.paso != Paso::Instalando {
            return false;
        }
        if let Some(receptor) = self.receptor.as_ref() {
            while let Ok(evento) = receptor.try_recv() {
                match evento {
                    EventoInstalacion::Progreso(p) => {
                        if p > self.objetivo {
                            self.objetivo = p;
                        }
                    }
                    EventoInstalacion::Hecho(resultado) => {
                        self.resultado = Some(resultado);
                        self.objetivo = 1.0;
                    }
                }
            }
        }
        let diferencia = self.objetivo - self.progreso;
        if diferencia > 0.0001 {
            self.progreso = (self.progreso + (diferencia * 0.16).max(0.02)).min(self.objetivo);
        }
        let terminado = self.resultado.is_some() && self.progreso >= 0.999;
        if terminado {
            let resultado = self.resultado.take().unwrap_or(Ok(()));
            self.receptor = None;
            match resultado {
                Ok(()) if self.desinstalando => {
                    cx.quit();
                    return false;
                }
                Ok(()) => {
                    self.progreso = 1.0;
                    self.paso = Paso::Listo;
                    self.generacion += 1;
                }
                Err(error) => {
                    self.mensaje_error = Some(error);
                    self.paso = Paso::Error;
                    self.generacion += 1;
                }
            }
            cx.notify();
            return false;
        }
        cx.notify();
        true
    }

    fn reintentar(&mut self, cx: &mut Context<Self>) {
        if self.desinstalando && self.modo != ModoInstalador::Desinstalar {
            match instalador::abrir_desinstalador_instalado() {
                Ok(()) => cx.quit(),
                Err(error) => {
                    self.mensaje_error = Some(error);
                    self.paso = Paso::Error;
                    self.generacion += 1;
                    cx.notify();
                }
            }
            return;
        }
        if self.desinstalando {
            self.empezar_desinstalacion(cx);
        } else {
            self.empezar_instalacion(cx);
        }
    }

    fn render_topbar(&self, paleta: &PaletaAlbum, bloqueado: bool) -> Div {
        let isotipo = crate::ui::barra_titulo::isotipo(paleta);
        let boton_minimizar = BotonPixelado::nuevo(
            "instalador_minimizar",
            RUTA_ICONO_MINIMIZAR,
            false,
            move |_, window, _cx| {
                window.minimize_window();
            },
        )
        .paleta(*paleta)
        .glifo(ICONO_M)
        .etiqueta(cadena(Clave::ComunMinimizar))
        .foco(self.foco_minimizar.clone());
        let boton_cerrar = BotonPixelado::nuevo(
            "instalador_cerrar",
            RUTA_ICONO_QUITAR,
            false,
            move |_, _window, cx| {
                cx.quit();
            },
        )
        .paleta(*paleta)
        .glifo(ICONO_M)
        .etiqueta(cadena(Clave::ComunCerrar))
        .fondo_hover(ROJO_CERRAR_VENTANA)
        .icono_hover(ICONO_CERRAR_HOVER)
        .deshabilitado(bloqueado)
        .foco(self.foco_cerrar.clone());

        div()
            .w_full()
            .h(px(ALTO_BARRA_TITULO))
            .flex_shrink_0()
            .flex()
            .items_center()
            .pl(px(ESPACIO_M))
            .pr(px(ESPACIO_S))
            .child({
                //NoRevisadoLinux: el instalador propio solo se compila en Windows.
                div()
                    .id("instalador_topbar_arrastre")
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .window_control_area(WindowControlArea::Drag)
                    .child(isotipo)
                    .child(
                        div()
                            .font_family(familia_titulo())
                            .text_size(px(TEXTO_M))
                            .text_color(color(paleta.acento))
                            .child("Retroly"),
                    )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_S))
                    .child(boton_minimizar)
                    .child(boton_cerrar),
            )
    }

    fn fila_check(
        &self,
        id: &'static str,
        activo: bool,
        etiqueta: &'static str,
        paleta: &PaletaAlbum,
        al_pulsar: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .px(px(4.0))
            .py(px(2.0))
            .on_click(al_pulsar)
            .child(
                svg()
                    .path(if activo {
                        RUTA_ICONO_SELECCIONAR_LLENO
                    } else {
                        RUTA_ICONO_SELECCIONAR
                    })
                    .size(px(ICONO_M))
                    .flex_shrink_0()
                    .text_color(if activo {
                        color(paleta.acento)
                    } else {
                        color(paleta.texto_tenue)
                    }),
            )
            .child(
                div()
                    .font_family(familia_ui())
                    .text_size(px(TEXTO_M))
                    .text_color(color(paleta.texto))
                    .child(etiqueta),
            )
    }

    fn pagina_bienvenida(&self, paleta: &PaletaAlbum, debil: gpui::WeakEntity<Self>) -> Div {
        let acento = color(paleta.acento);
        let tenue = color(paleta.texto_tenue);
        let base = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(ESPACIO_M))
            .px(px(ESPACIO_L * 2.0));

        if self.modo == ModoInstalador::Desinstalar {
            let debil_cancelar = debil.clone();
            let cancelar = BotonRetro::nuevo("instalador_cancelar", cadena(Clave::ComunCancelar))
                .colores(ColoresBoton::secundario())
                .on_click(move |_, _, cx| {
                    debil_cancelar.update(cx, |_, cx| cx.quit()).ok();
                });
            let desinstalar = BotonRetro::nuevo(
                "instalador_desinstalar",
                cadena(Clave::InstaladorDesinstalar),
            )
            .colores(ColoresBoton::destructivo())
            .on_click({
                let debil = debil.clone();
                move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.empezar_desinstalacion(cx))
                        .ok();
                }
            });
            let check_quitar = self.fila_check(
                "instalador_check_quitar_datos",
                self.quitar_datos,
                cadena(Clave::InstaladorQuitarDatos),
                paleta,
                {
                    let debil = debil.clone();
                    move |_, _, cx| {
                        debil
                            .update(cx, |this, cx| {
                                this.quitar_datos = !this.quitar_datos;
                                cx.notify();
                            })
                            .ok();
                    }
                },
            );
            let mut pagina = base.child(
                div()
                    .font_family(familia_titulo())
                    .text_size(px(TEXTO_TITULO))
                    .text_color(acento)
                    .text_center()
                    .child(cadena(Clave::InstaladorDesinstalarTitulo)),
            );
            if !self.quitar_datos {
                pagina = pagina.child(
                    div()
                        .max_w(px(360.0))
                        .font_family(familia_ui())
                        .text_size(px(TEXTO_M))
                        .text_color(tenue)
                        .text_center()
                        .child(cadena(Clave::InstaladorDesinstalarTexto)),
                );
            }
            return pagina
                .child(div().flex().justify_center().w_full().child(check_quitar))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(ESPACIO_S))
                        .mt(px(ESPACIO_S))
                        .child(cancelar)
                        .child(desinstalar),
                );
        }

        let debil_escritorio = debil.clone();
        let debil_inicio = debil.clone();
        let check_escritorio = self.fila_check(
            "instalador_check_escritorio",
            self.crear_escritorio,
            cadena(Clave::InstaladorIconoEscritorio),
            paleta,
            move |_, _, cx| {
                debil_escritorio
                    .update(cx, |this, cx| {
                        this.crear_escritorio = !this.crear_escritorio;
                        cx.notify();
                    })
                    .ok();
            },
        );
        let check_inicio = self.fila_check(
            "instalador_check_inicio",
            self.crear_inicio,
            cadena(Clave::InstaladorIconoInicio),
            paleta,
            move |_, _, cx| {
                debil_inicio
                    .update(cx, |this, cx| {
                        this.crear_inicio = !this.crear_inicio;
                        cx.notify();
                    })
                    .ok();
            },
        );
        let clave_instalar = if self.instalado_previo {
            Clave::InstaladorReinstalar
        } else {
            Clave::InstaladorInstalar
        };
        let boton_instalar = BotonRetro::nuevo("instalador_instalar", cadena(clave_instalar))
            .colores(ColoresBoton::primario_paleta(paleta))
            .tamano(TamanoBoton::Md)
            .foco(self.foco_instalar.clone())
            .on_click({
                let debil = debil.clone();
                move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.empezar_instalacion(cx))
                        .ok();
                }
            });
        let mut botones = div()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .mt(px(ESPACIO_S))
            .child(boton_instalar);
        if self.instalado_previo {
            let boton_desinstalar = BotonRetro::nuevo(
                "instalador_desinstalar_abrir",
                cadena(Clave::InstaladorDesinstalar),
            )
            .colores(ColoresBoton::secundario())
            .tamano(TamanoBoton::Md)
            .on_click({
                let debil = debil.clone();
                move |_, _, cx| match instalador::abrir_desinstalador_instalado() {
                    Ok(()) => {
                        debil.update(cx, |_, cx| cx.quit()).ok();
                    }
                    Err(error) => {
                        debil
                            .update(cx, |this, cx| {
                                this.desinstalando = true;
                                this.mensaje_error = Some(error);
                                this.paso = Paso::Error;
                                this.generacion += 1;
                                cx.notify();
                            })
                            .ok();
                    }
                }
            });
            botones = botones.child(boton_desinstalar);
        }

        let mut pagina = base.child(
            div()
                .font_family(familia_titulo())
                .text_size(px(TEXTO_L))
                .text_color(acento)
                .text_center()
                .child(cadena(Clave::InstaladorTitulo)),
        );
        if self.instalado_previo {
            pagina = pagina.child(
                div()
                    .max_w(px(380.0))
                    .font_family(familia_ui())
                    .text_size(px(TEXTO_M))
                    .text_color(tenue)
                    .text_center()
                    .child(cadena(Clave::InstaladorYaInstalado)),
            );
        }
        pagina
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(ESPACIO_S))
                    .mt(px(ESPACIO_S))
                    .child(check_escritorio)
                    .child(check_inicio),
            )
            .child(botones)
    }

    fn pagina_instalando(&self, paleta: &PaletaAlbum) -> Div {
        let acento = color(paleta.acento);
        let relleno = (ANCHO_BARRA_PROGRESO - 4.0) * self.progreso.clamp(0.0, 1.0);
        let titulo = if self.desinstalando {
            cadena(Clave::InstaladorDesinstalando)
        } else {
            cadena(Clave::InstaladorInstalando)
        };
        let barra = div()
            .relative()
            .w(px(ANCHO_BARRA_PROGRESO))
            .h(px(ALTO_BARRA_PROGRESO))
            .child(
                div()
                    .absolute()
                    .top(px(2.0))
                    .left(px(2.0))
                    .h(px(ALTO_BARRA_PROGRESO - 4.0))
                    .w(px(relleno))
                    .bg(acento),
            )
            .child(marco_pixelado(acento, 2.0, 2.0));
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(ESPACIO_L))
            .child(
                div()
                    .font_family(familia_titulo())
                    .text_size(px(TEXTO_L))
                    .text_color(acento)
                    .child(titulo),
            )
            .child(barra)
    }

    fn pagina_listo(&self, paleta: &PaletaAlbum, debil: gpui::WeakEntity<Self>) -> Div {
        let acento = color(paleta.acento);
        let tenue = color(paleta.texto_tenue);
        let boton_abrir = BotonRetro::nuevo("instalador_abrir", cadena(Clave::InstaladorAbrir))
            .colores(ColoresBoton::primario_paleta(paleta))
            .tamano(TamanoBoton::Md)
            .foco(self.foco_abrir.clone())
            .on_click({
                let debil = debil.clone();
                move |_, _, cx| match instalador::abrir_app_instalada() {
                    Ok(()) => {
                        debil.update(cx, |_, cx| cx.quit()).ok();
                    }
                    Err(error) => {
                        debil
                            .update(cx, |this, cx| {
                                this.mensaje_error = Some(error);
                                cx.notify();
                            })
                            .ok();
                    }
                }
            });
        let mut pagina = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(ESPACIO_L))
            .child(
                div()
                    .font_family(familia_titulo())
                    .text_size(px(TEXTO_TITULO))
                    .text_color(acento)
                    .text_center()
                    .child(cadena(Clave::InstaladorListo)),
            )
            .child(boton_abrir);
        if let Some(error) = self.mensaje_error.as_ref() {
            pagina = pagina.child(
                div()
                    .max_w(px(400.0))
                    .font_family(familia_ui())
                    .text_size(px(TEXTO_M))
                    .text_color(tenue)
                    .text_center()
                    .child(error.clone()),
            );
        }
        pagina
    }

    fn pagina_error(&self, paleta: &PaletaAlbum, debil: gpui::WeakEntity<Self>) -> Div {
        let acento = color(paleta.acento);
        let tenue = color(paleta.texto_tenue);
        let titulo_error = if self.desinstalando {
            cadena(Clave::InstaladorErrorDesinstalar)
        } else {
            cadena(Clave::InstaladorErrorTitulo)
        };
        let mensaje = self
            .mensaje_error
            .clone()
            .unwrap_or_else(|| titulo_error.to_string());
        let boton = BotonRetro::nuevo("instalador_reintentar", cadena(Clave::InstaladorReintentar))
            .colores(ColoresBoton::primario_paleta(paleta))
            .tamano(TamanoBoton::Md)
            .foco(self.foco_reintentar.clone())
            .on_click(move |_, _, cx| {
                debil.update(cx, |this, cx| this.reintentar(cx)).ok();
            });
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(ESPACIO_M))
            .px(px(ESPACIO_L * 2.0))
            .child(
                div()
                    .font_family(familia_titulo())
                    .text_size(px(TEXTO_L))
                    .text_color(acento)
                    .text_center()
                    .child(titulo_error),
            )
            .child(
                div()
                    .max_w(px(400.0))
                    .font_family(familia_ui())
                    .text_size(px(TEXTO_M))
                    .text_color(tenue)
                    .text_center()
                    .child(mensaje),
            )
            .child(boton)
    }
}

impl Render for Instalador {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paleta = self.paleta();
        let bloqueado = self.bloquea_cierre();
        let debil = cx.entity().downgrade();
        let pagina = match self.paso {
            Paso::Bienvenida => self.pagina_bienvenida(&paleta, debil.clone()),
            Paso::Instalando => self.pagina_instalando(&paleta),
            Paso::Listo => self.pagina_listo(&paleta, debil.clone()),
            Paso::Error => self.pagina_error(&paleta, debil.clone()),
        };
        let pagina = if cx.reduce_motion() {
            pagina.into_any_element()
        } else {
            let paso = match self.paso {
                Paso::Bienvenida => "bienvenida",
                Paso::Instalando => "instalando",
                Paso::Listo => "listo",
                Paso::Error => "error",
            };
            pagina
                .with_animation(
                    SharedString::from(format!("instalador_pagina_{paso}_{}", self.generacion)),
                    Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint()),
                    move |el, progreso| el.left(px((1.0 - progreso) * 32.0)).opacity(progreso),
                )
                .into_any_element()
        };

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .font_family(familia_ui())
            .bg(linear_gradient(
                180.0,
                linear_color_stop(color(INSTALADOR_FONDO_ARRIBA), 0.0),
                linear_color_stop(color(INSTALADOR_FONDO_ABAJO), 1.0),
            ))
            .child(self.render_topbar(&paleta, bloqueado))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(INSTALADOR_ALTO - ALTO_BARRA_TITULO))
                    .overflow_hidden()
                    .child(pagina),
            )
    }
}
