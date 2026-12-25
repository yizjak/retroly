//! Actualizador en la UI: comprobación diaria silenciosa y manual, descarga
//! en segundo plano, instalación y modal «Actualizado».
//!
//! La versión MSIX de Microsoft Store no entra aquí: `soportada()` es false y
//! Ajustes muestra el mensaje de la Store.

use crate::tema::{TEXTO_M};
use crate::tema::{ESPACIO_L, ESPACIO_S};
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, FocusHandle, IntoElement, SharedString, Window, div, px,
};

use crate::actualizacion::notas::{BloqueNotas, NotasRelease, interpretar_notas};
use crate::actualizacion::Release;
use crate::comps::controles::{BotonRetro, ColoresBoton, TamanoBoton};
use crate::idioma::{Clave, texto as cadena, texto_con};
use crate::recursos::RUTA_ICONO_ENLACE;
use crate::ui::raiz::Raiz;
use crate::ui::tema::color;

#[derive(Clone, Debug)]
pub(super) enum FaseActualizacionGpui {
    Inactiva,
    Buscando,
    AlDia,
    Descargando,
    Lista {
        version: String,
        notas: String,
        ruta: PathBuf,
    },
    Instalando,
    Error,
}

impl FaseActualizacionGpui {
    pub(super) fn lista(&self) -> bool {
        matches!(self, Self::Lista { .. })
    }
}

pub(super) struct ModalActualizadoGpui {
    pub version: String,
    pub notas: String,
    pub generacion: u64,
    pub cerrando: bool,
    pub foco_cerrar: FocusHandle,
    pub scroll: gpui::ScrollHandle,
    pub foco_inicial_pendiente: bool,
}

pub(super) struct EstadoActualizacionGpui {
    pub fase: FaseActualizacionGpui,
    pub generacion: u64,
    pub manual: bool,
    pub modal_actualizado: Option<ModalActualizadoGpui>,
}

impl EstadoActualizacionGpui {
    pub(super) fn nueva() -> Self {
        Self {
            fase: FaseActualizacionGpui::Inactiva,
            generacion: 0,
            manual: false,
            modal_actualizado: None,
        }
    }
}

impl Raiz {
    /// Al arrancar: modal «Actualizado» pendiente, actualización ya descargada
    /// y comprobación automática diaria (si el interruptor está activo).
    pub(super) fn iniciar_actualizacion(&mut self, cx: &mut Context<Self>) {
        if !crate::utils::actualizacion::soportada() {
            return;
        }

        let actual = crate::actualizacion::Version::actual();
        if let Some(pendiente) = crate::actualizacion::pendiente() {
            if crate::actualizacion::Version::parse(&pendiente.version) == Some(actual) {
                crate::actualizacion::borrar_pendiente();
                self.mostrar_modal_actualizado(pendiente.version, pendiente.notas, cx);
            }
        }

        if let Some(lista) = crate::actualizacion::cargar_lista() {
            self.actualizacion.fase = FaseActualizacionGpui::Lista {
                version: lista.version,
                notas: lista.notas,
                ruta: lista.archivo,
            };
        }

        if self.ajustes.actualizacion_automatica
            && matches!(self.actualizacion.fase, FaseActualizacionGpui::Inactiva)
            && crate::actualizacion::toca_comprobar_ahora()
        {
            self.comprobar_actualizacion(false, cx);
        }
        cx.notify();
    }

    fn mostrar_modal_actualizado(
        &mut self,
        version: String,
        notas: String,
        cx: &mut Context<Self>,
    ) {
        self.actualizacion.modal_actualizado = Some(ModalActualizadoGpui {
            version,
            notas,
            generacion: self.generacion_menu_cancion.wrapping_add(1),
            cerrando: false,
            foco_cerrar: cx.focus_handle().tab_stop(true),
            scroll: gpui::ScrollHandle::new(),
            foco_inicial_pendiente: true,
        });
    }

    /// Busca una versión nueva. En automático (`manual == false`) los fallos y
    /// «al día» no dejan rastro visible; en manual se refleja en Ajustes.
    pub(super) fn comprobar_actualizacion(&mut self, manual: bool, cx: &mut Context<Self>) {
        if !crate::utils::actualizacion::soportada() {
            return;
        }
        if matches!(
            self.actualizacion.fase,
            FaseActualizacionGpui::Buscando
                | FaseActualizacionGpui::Descargando
                | FaseActualizacionGpui::Lista { .. }
                | FaseActualizacionGpui::Instalando
        ) {
            return;
        }

        self.actualizacion.manual = manual;
        self.actualizacion.fase = FaseActualizacionGpui::Buscando;
        self.actualizacion.generacion = self.actualizacion.generacion.wrapping_add(1);
        let generacion = self.actualizacion.generacion;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let resultado = cx
                .background_spawn(async {
                    // La marca se guarda también si falla: un fallo cuenta
                    // como intento y no se reintenta en bucle.
                    let _ = crate::actualizacion::marcar_chequeo();
                    crate::actualizacion::comprobar()
                })
                .await;

            this.update(cx, |this, cx| {
                if this.actualizacion.generacion != generacion {
                    return;
                }
                match resultado {
                    Ok(Some(release)) => {
                        this.actualizacion.fase = FaseActualizacionGpui::Descargando;
                        this.mostrar_aviso(
                            cadena(Clave::AvisoDescargandoActualizacion),
                            false,
                            cx,
                        );
                        this.iniciar_descarga_actualizacion(release, generacion, manual, cx);
                    }
                    Ok(None) => {
                        this.actualizacion.fase = if manual {
                            FaseActualizacionGpui::AlDia
                        } else {
                            FaseActualizacionGpui::Inactiva
                        };
                        cx.notify();
                    }
                    Err(error) => {
                        crate::utils::diagnostico::anotar(&format!("actualizacion: {error}"));
                        this.actualizacion.fase = if manual {
                            FaseActualizacionGpui::Error
                        } else {
                            FaseActualizacionGpui::Inactiva
                        };
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn iniciar_descarga_actualizacion(
        &mut self,
        release: Release,
        generacion: u64,
        manual: bool,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let resultado = cx
                .background_spawn(async move { crate::actualizacion::descargar(&release) })
                .await;

            this.update(cx, |this, cx| {
                if this.actualizacion.generacion != generacion {
                    return;
                }
                match resultado {
                    Ok(lista) => {
                        this.actualizacion.fase = FaseActualizacionGpui::Lista {
                            version: lista.version,
                            notas: lista.notas,
                            ruta: lista.archivo,
                        };
                        cx.notify();
                    }
                    Err(error) => {
                        crate::utils::diagnostico::anotar(&format!("actualizacion: {error}"));
                        this.actualizacion.fase = if manual {
                            FaseActualizacionGpui::Error
                        } else {
                            FaseActualizacionGpui::Inactiva
                        };
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Instala la actualización lista: guarda sesión y ajustes, deja la marca
    /// del modal «Actualizado» e instala/relanza. Si no se puede reemplazar en
    /// caliente (Linux sin AppImage escribible), la guarda en Descargas.
    pub(super) fn instalar_actualizacion_gpui(&mut self, cx: &mut Context<Self>) {
        if !crate::utils::actualizacion::soportada() {
            return;
        }
        let FaseActualizacionGpui::Lista {
            version,
            notas,
            ruta,
        } = self.actualizacion.fase.clone()
        else {
            return;
        };

        self.actualizacion.fase = FaseActualizacionGpui::Instalando;
        self.actualizacion.generacion = self.actualizacion.generacion.wrapping_add(1);
        cx.notify();

        self.guardar_sesion_actual();
        self.volcar_ajustes_ahora();
        crate::actualizacion::guardar_pendiente(&version, &notas);

        match crate::utils::actualizacion::instalar(&ruta) {
            Ok(crate::utils::actualizacion::Instalacion::Reiniciar) => {
                self.salir_gpui(cx);
            }
            Ok(crate::utils::actualizacion::Instalacion::Guardada(destino)) => {
                self.actualizacion.fase = FaseActualizacionGpui::Lista {
                    version,
                    notas,
                    ruta,
                };
                let mensaje = texto_con(
                    Clave::AvisoActualizacionGuardada,
                    &[("{ruta}", &destino.display().to_string())],
                );
                self.mostrar_aviso(mensaje, false, cx);
                cx.notify();
            }
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!("actualizacion: {error}"));
                self.actualizacion.fase = FaseActualizacionGpui::Lista {
                    version,
                    notas,
                    ruta,
                };
                self.mostrar_aviso(cadena(Clave::AvisoErrorActualizacion), true, cx);
                cx.notify();
            }
        }
    }

    pub(super) fn cerrar_modal_actualizado(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.actualizacion.modal_actualizado.as_mut() else {
            return;
        };
        if modal.cerrando {
            return;
        }
        modal.cerrando = true;
        modal.generacion = modal.generacion.wrapping_add(1);
        let generacion = modal.generacion;
        let espera = crate::comps::overlays::espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this
                    .actualizacion
                    .modal_actualizado
                    .as_ref()
                    .is_some_and(|m| m.cerrando && m.generacion == generacion)
                {
                    this.actualizacion.modal_actualizado = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Modal «Actualizado»: se muestra una sola vez al arrancar tras instalar,
    /// con las notas de la release (`body` de GitHub) en texto plano.
    pub(super) fn render_modal_actualizado(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(modal) = self.actualizacion.modal_actualizado.as_mut() {
            if modal.foco_inicial_pendiente {
                modal.foco_inicial_pendiente = false;
                let foco = modal.foco_cerrar.clone();
                window.focus(&foco, cx);
            }
        }
        let (version, notas, generacion, cerrando, foco_cerrar, scroll) = {
            let modal = self.actualizacion.modal_actualizado.as_ref()?;
            (
                modal.version.clone(),
                modal.notas.clone(),
                modal.generacion,
                modal.cerrando,
                modal.foco_cerrar.clone(),
                modal.scroll.clone(),
            )
        };

        let paleta = self.paleta_modal(cx);
        let acento = color(paleta.acento);
        let texto_c = color(crate::tema::texto());
        let tenue_c = color(crate::tema::texto_tenue());
        let debil_cerrar = cx.entity().downgrade();

        let al_cerrar = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            debil_cerrar
                .update(cx, |this, cx| this.cerrar_modal_actualizado(cx))
                .ok();
        };
        let cerrar = crate::comps::overlays::boton_cerrar_modal(
            "actualizado_cerrar",
            cadena(Clave::ComunCerrar),
            &paleta,
            Some(foco_cerrar.clone()),
            al_cerrar,
        );

        let encabezado = texto_con(
            Clave::ActualizadoVersion,
            &[("{version}", &version)],
        );
        let NotasRelease { bloques, enlace: url_cambios } = interpretar_notas(&notas, &version);
        let mut cuerpo = div()
            .px(px(ESPACIO_L))
            .pb(px(ESPACIO_L))
            .flex()
            .flex_col()
            .gap(px(ESPACIO_S))
            .w_full()
            .child(
                div()
                    .text_size(px(TEXTO_M))
                    .text_color(acento)
                    .child(SharedString::from(encabezado)),
            );
        if bloques.is_empty() {
            cuerpo = cuerpo.child(
                div()
                    .text_size(px(TEXTO_M))
                    .text_color(tenue_c)
                    .child(cadena(Clave::ActualizadoGracias)),
            );
        } else {
            for bloque in bloques {
                cuerpo = match bloque {
                    BloqueNotas::Titulo(titulo) => cuerpo.child(
                        div()
                            .pt(px(ESPACIO_S))
                            .text_size(px(TEXTO_M))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(texto_c)
                            .child(SharedString::from(titulo)),
                    ),
                    BloqueNotas::Vineta(linea) => cuerpo.child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(ESPACIO_S))
                            .child(div().text_color(acento).child("•"))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(TEXTO_M))
                                    .text_color(tenue_c)
                                    .child(SharedString::from(linea)),
                            ),
                    ),
                    BloqueNotas::Texto(linea) => cuerpo.child(
                        div()
                            .text_size(px(TEXTO_M))
                            .text_color(tenue_c)
                            .child(SharedString::from(linea)),
                    ),
                };
            }
        }
        let enlace = BotonRetro::nuevo(
            "actualizado_ver_cambios",
            cadena(Clave::ActualizadoVerCambios),
        )
        .tamano(TamanoBoton::Sm)
        .mano()
        .icono_derecha(RUTA_ICONO_ENLACE)
        .colores(ColoresBoton {
            background: gpui::Hsla { a: 0.0, ..texto_c },
            foreground: acento,
            hover_background: color(paleta.hover()),
            border: None,
        })
        .on_click(move |_, _, _| {
            crate::utils::enlace::abrir(&url_cambios);
        });
        cuerpo = cuerpo.child(div().flex().pt(px(ESPACIO_S)).child(enlace));

        let panel = crate::comps::overlays::panel_modal_con_acento(acento)
            .w(px(500.0))
            .max_h(crate::comps::overlays::alto_modal(window, 640.0))
            .child(crate::comps::overlays::cabecera_modal(
                crate::comps::overlays::titulo_modal(
                    cadena(Clave::ActualizadoTitulo),
                    acento,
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
                    .w_full()
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "actualizado_scroll_{generacion}"
                            )))
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .child(div().text_color(texto_c).child(cuerpo)),
                    )
                    .child(crate::comps::scroll::sombras_scroll_dinamicas_inset(
                        scroll.clone(),
                        color(crate::tema::panel()),
                        crate::tema::RECORTE_MODAL,
                    ))
                    .child(crate::comps::scroll::RuedaSuave::nueva(
                        SharedString::from(format!(
                            "actualizado_rueda_{generacion}"
                        )),
                        scroll.clone(),
                    ))
                    .child(
                        crate::comps::scroll::BarraScroll::vertical_con_acento(
                            SharedString::from(format!(
                                "actualizado_barra_{generacion}"
                            )),
                            scroll,
                            acento,
                        ),
                    ),
            );

        Some(
            crate::comps::overlays::modal_animado(
                SharedString::from(format!("actualizado_{generacion}")),
                cerrando,
                panel,
                window,
                cx,
            )
            .into_any_element(),
        )
    }
}
