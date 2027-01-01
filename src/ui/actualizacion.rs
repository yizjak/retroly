//! Actualizador en la UI: comprobación automática (cada 12 h) y manual, descarga
//! en segundo plano, instalación y modal «Actualizado».
//!
//! La versión MSIX de Microsoft Store no entra aquí: `soportada()` es false y
//! Ajustes muestra el mensaje de la Store.

use crate::tema::{TEXTO_M};
use crate::tema::{ESPACIO_L, ESPACIO_S};
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, FocusHandle, IntoElement, SharedString, Window, div, };
use crate::comps::tokens::px;

use crate::actualizacion::notas::{BloqueNotas, NotasRelease, interpretar_notas};
use crate::actualizacion::Release;
use crate::comps::controles::{BotonRetro, ColoresBoton, TamanoBoton};
use crate::idioma::{Clave, texto as cadena, texto_con};
use crate::recursos::RUTA_ICONO_ENLACE;
use crate::ui::raiz::Raiz;
use crate::ui::tema::color;

#[derive(Clone, Debug)]
pub(super) enum FaseActualizacion {
    Inactiva,
    Buscando,
    AlDia,
    Descargando,
    Lista {
        version: String,
        notas: String,
        ruta: PathBuf,
        sha256: String,
    },
    Instalando,
    Error,
}

impl FaseActualizacion {
    pub(super) fn lista(&self) -> bool {
        matches!(self, Self::Lista { .. })
    }
}

pub(super) struct ModalActualizado {
    pub version: String,
    pub notas: String,
    pub generacion: u64,
    pub cerrando: bool,
    pub foco_cerrar: FocusHandle,
    pub scroll: gpui::ScrollHandle,
    pub foco_inicial_pendiente: bool,
}

pub(super) struct EstadoActualizacion {
    pub fase: FaseActualizacion,
    pub generacion: u64,
    pub modal_actualizado: Option<ModalActualizado>,
}

impl EstadoActualizacion {
    pub(super) fn nueva() -> Self {
        Self {
            fase: FaseActualizacion::Inactiva,
            generacion: 0,
            modal_actualizado: None,
        }
    }
}

/// ¿La comprobación de arranque debe instalar sola al terminar la descarga?
/// Solo si se lanzó en automático, el ajuste sigue activo y no está detenida.
fn instalar_tras_descarga(auto_al_iniciar: bool, auto_actual: bool, detenidas: bool) -> bool {
    auto_al_iniciar && auto_actual && !detenidas
}

/// ¿Se instala sola al arrancar una descarga pendiente? No si el intento
/// anterior no llegó a completarse (evita el bucle de cierres).
fn instalar_pendiente_al_arrancar(auto: bool, intento_fallido: bool, detenidas: bool) -> bool {
    auto && !intento_fallido && !detenidas
}

impl Raiz {
    /// Al arrancar: modal «Actualizado» pendiente, actualización ya descargada
    /// y comprobación en segundo plano (cada 12 h; activa o no, salvo «Detener
    /// actualizaciones»).
    pub(super) fn iniciar_actualizacion(&mut self, cx: &mut Context<Self>) {
        if !crate::utils::actualizacion::soportada() {
            return;
        }

        let actual = crate::actualizacion::Version::actual();
        // Un `pendiente` de otra versión significa que el intento anterior no
        // llegó a instalarse (p. ej. el MSI falló): no repetir la instalación
        // automática con esa misma descarga al arrancar.
        let mut intento_fallido: Option<String> = None;
        if let Some(pendiente) = crate::actualizacion::pendiente() {
            if crate::actualizacion::Version::parse(&pendiente.version) == Some(actual) {
                crate::actualizacion::borrar_pendiente();
                self.mostrar_modal_actualizado(pendiente.version, pendiente.notas, cx);
            } else {
                intento_fallido = Some(pendiente.version);
            }
        }

        let mut instalacion_bloqueada = false;
        if let Some(lista) = crate::actualizacion::cargar_lista() {
            instalacion_bloqueada =
                intento_fallido.as_deref() == Some(lista.version.as_str());
            if instalacion_bloqueada {
                crate::utils::diagnostico::anotar(
                    "actualizacion: instalación anterior fallida; se deja la descarga para instalar a mano",
                );
            }
            self.actualizacion.fase = FaseActualizacion::Lista {
                version: lista.version,
                notas: lista.notas,
                ruta: lista.archivo,
                sha256: lista.sha256,
            };
        }

        if self.ajustes.actualizaciones_detenidas {
            cx.notify();
            return;
        }

        // Con una descarga pendiente, «Instalación inmediata» la instala al
        // arrancar; desactivado, espera a que el usuario pulse Instalar.
        if self.actualizacion.fase.lista() {
            if instalar_pendiente_al_arrancar(
                self.ajustes.actualizacion_automatica,
                instalacion_bloqueada,
                self.ajustes.actualizaciones_detenidas,
            ) {
                // Diferido: no cerrar la app a mitad de su construcción.
                cx.spawn(async move |this, cx| {
                    this.update(cx, |this, cx| {
                        if this.actualizacion.fase.lista()
                            && instalar_pendiente_al_arrancar(
                                this.ajustes.actualizacion_automatica,
                                false,
                                this.ajustes.actualizaciones_detenidas,
                            )
                        {
                            this.instalar_actualizacion(cx);
                        }
                    })
                    .ok();
                })
                .detach();
            }
            cx.notify();
            return;
        }

        if matches!(self.actualizacion.fase, FaseActualizacion::Inactiva)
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
        self.actualizacion.modal_actualizado = Some(ModalActualizado {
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
        if !crate::utils::actualizacion::soportada()
            || self.ajustes.actualizaciones_detenidas
        {
            return;
        }
        if matches!(
            self.actualizacion.fase,
            FaseActualizacion::Buscando
                | FaseActualizacion::Descargando
                | FaseActualizacion::Lista { .. }
                | FaseActualizacion::Instalando
        ) {
            return;
        }

        let auto_instalar = !manual && self.ajustes.actualizacion_automatica;
        self.actualizacion.fase = FaseActualizacion::Buscando;
        self.actualizacion.generacion = self.actualizacion.generacion.wrapping_add(1);
        let generacion = self.actualizacion.generacion;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let resultado = cx
                .background_spawn(async {
                    // La marca se guarda también si falla: un fallo cuenta
                    // como intento y no se reintenta en bucle.
                    crate::actualizacion::marcar_chequeo();
                    crate::actualizacion::comprobar()
                })
                .await;

            this.update(cx, |this, cx| {
                if this.actualizacion.generacion != generacion {
                    return;
                }
                if this.ajustes.actualizaciones_detenidas {
                    this.actualizacion.fase = FaseActualizacion::Inactiva;
                    cx.notify();
                    return;
                }
                match resultado {
                    Ok(Some(release)) => {
                        this.actualizacion.fase = FaseActualizacion::Descargando;
                        this.mostrar_aviso(
                            cadena(Clave::AvisoDescargandoActualizacion),
                            false,
                            cx,
                        );
                        this.iniciar_descarga_actualizacion(
                            release,
                            generacion,
                            manual,
                            auto_instalar,
                            cx,
                        );
                    }
                    Ok(None) => {
                        this.actualizacion.fase = if manual {
                            FaseActualizacion::AlDia
                        } else {
                            FaseActualizacion::Inactiva
                        };
                        cx.notify();
                    }
                    Err(error) => {
                        crate::utils::diagnostico::anotar(&format!("actualizacion: {error}"));
                        this.actualizacion.fase = if manual {
                            FaseActualizacion::Error
                        } else {
                            FaseActualizacion::Inactiva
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
        auto_instalar: bool,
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
                        this.actualizacion.fase = FaseActualizacion::Lista {
                            version: lista.version,
                            notas: lista.notas,
                            ruta: lista.archivo,
                            sha256: lista.sha256,
                        };
                        // La comprobación automática instala al terminar si el
                        // ajuste sigue activo; la manual y la de auto apagado
                        // dejan los botones de instalar.
                        if instalar_tras_descarga(
                            auto_instalar,
                            this.ajustes.actualizacion_automatica,
                            this.ajustes.actualizaciones_detenidas,
                        ) {
                            this.instalar_actualizacion(cx);
                            return;
                        }
                        cx.notify();
                    }
                    Err(error) => {
                        crate::utils::diagnostico::anotar(&format!("actualizacion: {error}"));
                        this.actualizacion.fase = if manual
                            && !this.ajustes.actualizaciones_detenidas
                        {
                            FaseActualizacion::Error
                        } else {
                            FaseActualizacion::Inactiva
                        };
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Acción de «Buscar actualización» / «Instalar» (botón y teclado).
    pub(super) fn activar_actualizacion_manual(&mut self, cx: &mut Context<Self>) {
        if self.actualizacion.fase.lista() {
            self.instalar_actualizacion(cx);
        } else {
            self.comprobar_actualizacion(true, cx);
        }
    }

    /// Instala la actualización lista: guarda sesión y ajustes, deja la marca
    /// del modal «Actualizado» e instala/relanza. Si no se puede reemplazar en
    /// caliente (Linux sin AppImage escribible), la guarda en Descargas.
    pub(super) fn instalar_actualizacion(&mut self, cx: &mut Context<Self>) {
        if !crate::utils::actualizacion::soportada()
            || self.ajustes.actualizaciones_detenidas
        {
            return;
        }
        let FaseActualizacion::Lista {
            version,
            notas,
            ruta,
            sha256,
        } = self.actualizacion.fase.clone()
        else {
            return;
        };

        // Re-verifica el archivo en caché justo antes de ejecutarlo.
        if !crate::actualizacion::descarga::verificar_archivo(&ruta, &sha256) {
            crate::utils::diagnostico::anotar(
                "actualizacion: la descarga no supera la verificación SHA-256 antes de instalar",
            );
            crate::actualizacion::descartar_lista();
            self.actualizacion.fase = FaseActualizacion::Inactiva;
            self.mostrar_aviso(cadena(Clave::AvisoErrorActualizacion), true, cx);
            cx.notify();
            return;
        }

        self.actualizacion.fase = FaseActualizacion::Instalando;
        self.actualizacion.generacion = self.actualizacion.generacion.wrapping_add(1);
        cx.notify();

        self.guardar_sesion_actual();
        self.volcar_ajustes_ahora();

        match crate::utils::actualizacion::instalar(&ruta) {
            Ok(crate::utils::actualizacion::Instalacion::Reiniciar) => {
                // Solo se marca «pendiente» cuando el instalador ya se lanzó;
                // así no queda una marca falsa si falla o solo se guarda.
                crate::actualizacion::guardar_pendiente(&version, &notas);
                self.salir(cx);
            }
            Ok(crate::utils::actualizacion::Instalacion::Guardada(destino)) => {
                self.actualizacion.fase = FaseActualizacion::Lista {
                    version,
                    notas,
                    ruta,
                    sha256,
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
                self.actualizacion.fase = FaseActualizacion::Lista {
                    version,
                    notas,
                    ruta,
                    sha256,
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
        let id = SharedString::from(format!("actualizado_{generacion}"));
        let escala = crate::comps::overlays::escala_animacion_modal(
            id.clone(),
            cerrando,
            window,
            cx,
        );
        crate::tema::con_escala_uniforme(escala, || {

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
            crate::comps::overlays::modal_animado(id, cerrando, panel, window, cx)
                .into_any_element(),
        )
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn politica_de_instalacion_automatica() {
        assert!(instalar_tras_descarga(true, true, false));
        // Búsqueda manual o ajuste apagado al iniciar la comprobación.
        assert!(!instalar_tras_descarga(false, true, false));
        // Se apagó «Instalación inmediata» durante la descarga.
        assert!(!instalar_tras_descarga(true, false, false));
        // «Detener actualizaciones» activo.
        assert!(!instalar_tras_descarga(true, true, true));

        assert!(instalar_pendiente_al_arrancar(true, false, false));
        assert!(!instalar_pendiente_al_arrancar(false, false, false));
        // El intento anterior no se completó: no repetir sola.
        assert!(!instalar_pendiente_al_arrancar(true, true, false));
        assert!(!instalar_pendiente_al_arrancar(true, false, true));
    }
}
