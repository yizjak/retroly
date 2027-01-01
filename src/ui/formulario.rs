//! Formulario de lista y carátula editable compartida.

use crate::tema::{TEXTO_S};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Focusable, Hsla, IntoElement,
    ParentElement, SharedString, Styled, Subscription, Window, div, };
use crate::comps::tokens::px;
use gpui_base::input::{InputEvent, InputState};

use crate::coleccion::metadata;
use crate::comps::campo::{campo_texto_sin_marco, enfocar_al_final, nuevo_estado};
use crate::comps::controles::{BotonRetro, ColoresBoton, TamanoBoton};
use crate::comps::overlays::{
    acciones_modal, alto_modal, boton_cancelar, boton_cerrar_modal, boton_primario, cabecera_modal,
    espera_animacion_modal, modal_animado, panel_modal_con_acento, titulo_modal,
};
use crate::comps::scroll::{
    BarraScroll, RuedaSuave, sombras_scroll_dinamicas_inset,
};
use crate::ui::caratulas::portada;
use crate::ui::raiz::Raiz;
use crate::ui::tema::color;
use crate::idioma::{Clave, texto as cadena};
use crate::recursos::{
    RUTA_ICONO_EDITAR, RUTA_ICONO_ELIMINAR, RUTA_ICONO_GUARDAR, RUTA_ICONO_MAS,
    RUTA_ICONO_RESTABLECER,
};
use crate::tema::{borde, panel_alt, texto_tenue};

pub const LADO_CARATULA_EDITOR: f32 = 104.0;

/// Estado del borrador de carátula de un modal (tres estados: sin cambios,
/// puesta o quitada).
#[derive(Debug, Clone)]
pub(super) struct CaratulaEditor {
    actual: Option<PathBuf>,
    borrador: Option<PathBuf>,
    quitar: bool,
}

impl CaratulaEditor {
    pub(super) fn nuevo(actual: Option<PathBuf>) -> Self {
        Self {
            actual,
            borrador: None,
            quitar: false,
        }
    }

    pub(super) fn visible(&self) -> Option<&Path> {
        if self.quitar {
            return None;
        }
        self.borrador.as_deref().or(self.actual.as_deref())
    }

    pub(super) fn tiene_caratula(&self) -> bool {
        self.visible().is_some()
    }

    pub(super) fn quitada(&self) -> bool {
        self.quitar
    }

    pub(super) fn fijar(&mut self, ruta: PathBuf) {
        self.descartar_borrador();
        self.borrador = Some(ruta);
        self.quitar = false;
    }

    pub(super) fn alternar_quitar(&mut self) {
        self.quitar = !self.quitar;
    }

    pub(super) fn cambio(&self) -> Option<Option<&Path>> {
        if self.quitar {
            return Some(None);
        }
        self.borrador.as_deref().map(Some)
    }

    pub(super) fn descartar(&mut self) {
        self.descartar_borrador();
        self.quitar = false;
    }

    fn descartar_borrador(&mut self) {
        if let Some(ruta) = self.borrador.take() {
            metadata::descartar_borrador(&ruta);
        }
    }
}

impl Drop for CaratulaEditor {
    fn drop(&mut self) {
        // El temporizador de cierre puede soltar el estado sin llamar a
        // `descartar`; el borrador nunca debe quedar huérfano en disco.
        if let Some(ruta) = self.borrador.take() {
            metadata::descartar_borrador(&ruta);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OrigenCaratula {
    Lista,
    Pista,
    Album,
}

pub(super) struct FormularioLista {
    pub id: Option<u64>,
    pub input: Entity<InputState>,
    pub nombre_original: String,
    pub caratula: CaratulaEditor,
    pub rutas_pendientes: Option<Vec<PathBuf>>,
    pub foco_panel: FocusHandle,
    pub foco_cancelar: FocusHandle,
    pub foco_guardar: FocusHandle,
    pub foco_cambiar: FocusHandle,
    pub foco_quitar: FocusHandle,
    pub foco_cerrar: FocusHandle,
    pub cerrando: bool,
    pub generacion: u64,
    pub _sub: Subscription,
}

impl Raiz {
    pub(super) fn abrir_formulario_lista(
        &mut self,
        id: Option<u64>,
        rutas_pendientes: Option<Vec<PathBuf>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.formulario_lista.is_some() {
            return;
        }
        let (nombre, caratula) = id
            .and_then(|id| self.listas.obtener(id))
            .map(|lista| (lista.nombre.clone(), lista.caratula_ruta()))
            .unwrap_or_default();
        let input = nuevo_estado(window, cx, nombre.clone(), cadena(Clave::FormularioPlaceholder));
        let sub = cx.subscribe(&input, |_, _, _evento: &InputEvent, cx| cx.notify());
        let foco_panel = cx.focus_handle();
        let foco_cancelar = cx.focus_handle().tab_stop(true);
        let foco_guardar = cx.focus_handle().tab_stop(true);
        let foco_cambiar = cx.focus_handle().tab_stop(true);
        let foco_quitar = cx.focus_handle().tab_stop(true);
        let foco_cerrar = cx.focus_handle().tab_stop(true);
        enfocar_al_final(&input, &nombre, window, cx);
        self.formulario_lista = Some(FormularioLista {
            id,
            input,
            nombre_original: nombre,
            caratula: CaratulaEditor::nuevo(caratula),
            rutas_pendientes,
            foco_panel,
            foco_cancelar,
            foco_guardar,
            foco_cambiar,
            foco_quitar,
            foco_cerrar,
            cerrando: false,
            generacion: self.generacion_menu_cancion.wrapping_add(1),
            _sub: sub,
        });
        self.cerrar_menu_cancion_sin_animacion(cx);
        self.cerrar_menu_lista_sin_animacion(cx);
        self.orden_abierto = false;
        cx.notify();
    }

    pub(super) fn cerrar_formulario_lista(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &mut self.formulario_lista else {
            return;
        };
        if form.cerrando {
            return;
        }
        form.cerrando = true;
        form.generacion = form.generacion.wrapping_add(1);
        let generacion = form.generacion;
        let espera = espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this
                    .formulario_lista
                    .as_ref()
                    .is_some_and(|form| form.cerrando && form.generacion == generacion)
                {
                    this.formulario_lista = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn guardar_formulario_lista(
        &mut self,
        bitacora: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _ = window;
        let Some(form) = &self.formulario_lista else {
            return;
        };
        if form.cerrando {
            return;
        }
        let nombre = form.input.read(cx).value().trim().to_string();
        if nombre.is_empty() {
            self.mostrar_aviso(cadena(Clave::FormularioPlaceholder), true, cx);
            return;
        }
        let editando = form.id.is_some();
        let hay_cambios = nombre != form.nombre_original || form.caratula.cambio().is_some();
        if editando && !hay_cambios {
            return;
        }
        let id = form.id;
        let caratula = form
            .caratula
            .cambio()
            .map(|cambio| cambio.map(Path::to_path_buf));
        let pendiente = self
            .formulario_lista
            .as_mut()
            .and_then(|form| form.rutas_pendientes.take());
        let tenia_pendientes = pendiente.is_some();
        match id {
            Some(id) => {
                let cambiada = self.listas.renombrar(id, nombre);
                let portada_ok = self.aplicar_caratula_lista(id, caratula.clone(), cx);
                if cambiada && portada_ok && self.guardar_listas(cx) {
                    self.mostrar_aviso(cadena(Clave::ListaRenombrada), false, cx);
                }
            }
            None => {
                let nombre_nueva = nombre.clone();
                let nueva = self.listas.crear(nombre);
                let tenia_pendientes = pendiente.is_some();
                if let Some(rutas) = pendiente {
                    self.listas.anadir_muchas(nueva, &rutas);
                }
                if self.guardar_listas(cx) {
                    if tenia_pendientes {
                        let aviso = crate::idioma::texto_con(
                            Clave::AvisoAnadidoLista,
                            &[("{nombre}", &nombre_nueva)],
                        );
                        self.mostrar_aviso(aviso, false, cx);
                    } else {
                        self.mostrar_aviso(cadena(Clave::ListaCreada), false, cx);
                    }
                }
            }
        }
        if id.is_none() && tenia_pendientes {
            self.seleccion_lista = None;
        }
        let _ = bitacora;
        if let Some(form) = self.formulario_lista.as_mut() {
            form.caratula.descartar();
            form.rutas_pendientes = None;
        }
        self.cerrar_formulario_lista(cx);
        cx.notify();
    }

    pub(super) fn alternar_caratula_editor(
        &mut self,
        origen: OrigenCaratula,
        cx: &mut Context<Self>,
    ) {
        match origen {
            OrigenCaratula::Lista => {
                if let Some(form) = &mut self.formulario_lista {
                    form.caratula.alternar_quitar();
                }
            }
            OrigenCaratula::Pista => {
                if let Some(crate::ui::edicion::Editor::Pista(editor)) =
                    &mut self.editor_metadatos
                {
                    editor.caratula.alternar_quitar();
                }
            }
            OrigenCaratula::Album => {
                if let Some(crate::ui::edicion::Editor::Album(editor)) =
                    &mut self.editor_metadatos
                {
                    editor.caratula.alternar_quitar();
                }
            }
        }
        cx.notify();
    }

    pub(super) fn elegir_caratula_editor(
        &mut self,
        origen: OrigenCaratula,
        cx: &mut Context<Self>,
    ) {
        if self.eligiendo_archivo {
            return;
        }
        match origen {
            OrigenCaratula::Lista if self.formulario_lista.is_none() => return,
            OrigenCaratula::Pista if self.editor_metadatos.is_none() => return,
            OrigenCaratula::Album if self.editor_metadatos.is_none() => return,
            _ => {}
        }
        let dueno = self.dueno_dialogos(cx);
        self.eligiendo_archivo = true;
        cx.spawn(async move |this, cx| {
            let elegida = cx
                .background_spawn(async move {
                    let archivo = crate::utils::seleccionar::elegir_imagen(dueno)?;
                    Some(metadata::preparar_caratula(&archivo))
                })
                .await;
            this.update(cx, |app, cx| {
                app.eligiendo_archivo = false;
                app.aplicar_caratula_elegida(origen, elegida, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn aplicar_caratula_elegida(
        &mut self,
        origen: OrigenCaratula,
        elegida: Option<Result<PathBuf, metadata::ErrorCaratula>>,
        cx: &mut Context<Self>,
    ) {
        let Some(elegida) = elegida else {
            return;
        };
        let ruta = match elegida {
            Ok(ruta) => ruta,
            Err(metadata::ErrorCaratula::DemasiadoGrande { .. }) => {
                self.mostrar_aviso(cadena(Clave::AvisoImagenGrande), true, cx);
                return;
            }
            Err(_) => {
                self.mostrar_aviso(cadena(Clave::AvisoImagenInvalida), true, cx);
                return;
            }
        };
        match origen {
            OrigenCaratula::Lista => {
                if let Some(form) = &mut self.formulario_lista {
                    form.caratula.fijar(ruta);
                } else {
                    metadata::descartar_borrador(&ruta);
                }
            }
            OrigenCaratula::Pista | OrigenCaratula::Album => {
                if let Some(editor) = &mut self.editor_metadatos {
                    let caratula = match editor {
                        crate::ui::edicion::Editor::Pista(e) => &mut e.caratula,
                        crate::ui::edicion::Editor::Album(e) => &mut e.caratula,
                    };
                    caratula.fijar(ruta);
                } else {
                    metadata::descartar_borrador(&ruta);
                }
            }
        }
    }

    pub(super) fn manejar_tecla_formulario_lista(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(form) = self.formulario_lista.as_ref() else {
            return false;
        };
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        if clave == "escape" && sin_mods {
            self.cerrar_formulario_lista(cx);
            return true;
        }
        if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
            let editando = form.id.is_some();
            let mut focos: Vec<FocusHandle> = vec![form.input.read(cx).focus_handle(cx)];
            if editando {
                focos.push(form.foco_cambiar.clone());
                focos.push(form.foco_quitar.clone());
            }
            focos.push(form.foco_cancelar.clone());
            focos.push(form.foco_guardar.clone());
            focos.push(form.foco_cerrar.clone());
            let actual = focos.iter().position(|f| f.is_focused(window));
            let delta = if mods.shift { -1isize } else { 1 };
            let nuevo = match actual {
                Some(i) => (i as isize + delta).rem_euclid(focos.len() as isize) as usize,
                None => 0,
            };
            if nuevo == 0 {
                let input = form.input.clone();
                let valor = input.read(cx).value().to_string();
                enfocar_al_final(&input, &valor, window, cx);
            } else {
                window.focus(&focos[nuevo], cx);
            }
            return true;
        }
        if matches!(clave, "up" | "down" | "left" | "right")
            && !mods.control
            && !mods.alt
            && !mods.platform
        {
            let input_foco = form.input.read(cx).focus_handle(cx);
            let sale_vertical =
                self.modo_teclado && sin_mods && matches!(clave, "up" | "down");
            if input_foco.is_focused(window) && !sale_vertical {
                return false;
            }
            let editando = form.id.is_some();
            let mut focos: Vec<FocusHandle> = vec![input_foco.clone()];
            if editando {
                focos.push(form.foco_cambiar.clone());
                focos.push(form.foco_quitar.clone());
            }
            focos.push(form.foco_cancelar.clone());
            focos.push(form.foco_guardar.clone());
            focos.push(form.foco_cerrar.clone());
            let atras = matches!(clave, "up" | "left");
            if let Some(foco) =
                crate::comps::foco::foco_circular(&focos, window, atras)
            {
                if foco == input_foco {
                    let input = form.input.clone();
                    let valor = input.read(cx).value().to_string();
                    enfocar_al_final(&input, &valor, window, cx);
                } else {
                    window.focus(&foco, cx);
                }
                cx.notify();
            }
            return true;
        }
        if clave == "enter" && sin_mods {
            if form.foco_cancelar.is_focused(window) {
                self.cerrar_formulario_lista(cx);
            } else if form.foco_cambiar.is_focused(window) {
                self.elegir_caratula_editor(OrigenCaratula::Lista, cx);
            } else if form.foco_quitar.is_focused(window) {
                self.alternar_caratula_editor(OrigenCaratula::Lista, cx);
            } else if form.foco_cerrar.is_focused(window) {
                self.cerrar_formulario_lista(cx);
            } else {
                self.guardar_formulario_lista("", window, cx);
            }
            return true;
        }
        if clave == "space" && sin_mods {
            let input_focado = form.input.read(cx).focus_handle(cx).is_focused(window);
            if input_focado {
                return false;
            }
            if form.foco_cancelar.is_focused(window) {
                self.cerrar_formulario_lista(cx);
            } else if form.foco_cambiar.is_focused(window) {
                self.elegir_caratula_editor(OrigenCaratula::Lista, cx);
            } else if form.foco_quitar.is_focused(window) {
                self.alternar_caratula_editor(OrigenCaratula::Lista, cx);
            } else if form.foco_cerrar.is_focused(window) {
                self.cerrar_formulario_lista(cx);
            } else {
                self.guardar_formulario_lista("", window, cx);
            }
            return true;
        }
        false
    }

    pub(super) fn render_formulario_lista(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some(form) = self.formulario_lista.as_ref() else {
            return None;
        };
        let editando = form.id.is_some();
        let nombre = form.input.read(cx).value().to_string();
        let hay_cambios = nombre != form.nombre_original || form.caratula.cambio().is_some();
        let sin_cambios = editando && !hay_cambios;
        let caratula = form.caratula.visible().map(Path::to_path_buf);
        let quitada = form.caratula.quitada();
        let tiene = form.caratula.tiene_caratula();
        let input = form.input.clone();
        let foco_panel = form.foco_panel.clone();
        let foco_cancelar = form.foco_cancelar.clone();
        let foco_guardar = form.foco_guardar.clone();
        let foco_cambiar = form.foco_cambiar.clone();
        let foco_quitar = form.foco_quitar.clone();
        let foco_cerrar = form.foco_cerrar.clone();
        let cerrando = form.cerrando;
        let generacion = form.generacion;
        let enfocado = input.read(cx).focus_handle(cx).is_focused(window);
        let id = SharedString::from(format!("formulario_lista_{generacion}"));
        let escala = crate::comps::overlays::escala_animacion_modal(
            id.clone(),
            cerrando,
            window,
            cx,
        );
        crate::tema::con_escala_uniforme(escala, || {
        let paleta = self.paleta_modal(cx);
        let acento = color(paleta.acento);
        let borde_c = color(borde());
        let panel_alt_c = color(panel_alt());
        let peligro_c = color(crate::tema::peligro());
        let panel_c = color(crate::tema::panel());

        let debil = cx.entity().downgrade();
        let debil_cerrar = debil.clone();
        let debil_cancelar = debil.clone();
        let debil_guardar = debil.clone();
        let debil_cambiar = debil.clone();
        let debil_quitar = debil.clone();
        let cerrar = boton_cerrar_modal(
            "formulario_lista_cerrar",
            cadena(Clave::ComunCerrar),
            &paleta,
            Some(foco_cerrar),
            move |_, _, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.cerrar_formulario_lista(cx))
                    .ok();
            },
        );
        let cancelar = boton_cancelar(
            "formulario_lista_cancelar",
            cadena(Clave::ComunCancelar),
            Some(foco_cancelar),
            move |_, _, cx| {
                debil_cancelar
                    .update(cx, |this, cx| this.cerrar_formulario_lista(cx))
                    .ok();
            },
        );
        let guardar = boton_primario(
            "formulario_lista_guardar",
            if editando {
                cadena(Clave::ComunGuardar)
            } else {
                cadena(Clave::ComunCrear)
            },
            false,
            &paleta,
            Some(foco_guardar.clone()),
            move |_, window, cx| {
                debil_guardar
                    .update(cx, |this, cx| this.guardar_formulario_lista("", window, cx))
                    .ok();
            },
        )
        .icono(if editando {
            RUTA_ICONO_GUARDAR
        } else {
            RUTA_ICONO_MAS
        })
        .deshabilitado(sin_cambios);

        let colores_cambiar = ColoresBoton {
            background: crate::comps::tokens::con_alfa(0x000000, 0),
            foreground: acento,
            hover_background: panel_alt_c,
            border: None,
        };
        let colores_quitar = ColoresBoton {
            background: crate::comps::tokens::con_alfa(0x000000, 0),
            foreground: peligro_c,
            hover_background: Hsla { a: 0.24, ..peligro_c },
            border: None,
        };
        let cambiar = BotonRetro::nuevo("caratula_cambiar", "")
            .tamano(TamanoBoton::Sm)
            .icono(RUTA_ICONO_EDITAR)
            .etiqueta_accesible(cadena(Clave::CaratulaCambiar))
            .colores(colores_cambiar)
            .foco(foco_cambiar.clone())
            .on_click(move |_, _, cx| {
                debil_cambiar
                    .update(cx, |this, cx| {
                        this.elegir_caratula_editor(OrigenCaratula::Lista, cx)
                    })
                    .ok();
            });
        let deshabilitado_quitar = !tiene && !quitada;
        let (icono_quitar, etiqueta_quitar) = if quitada {
            (RUTA_ICONO_RESTABLECER, cadena(Clave::CaratulaRestablecer))
        } else {
            (RUTA_ICONO_ELIMINAR, cadena(Clave::CaratulaQuitar))
        };
        let quitar = BotonRetro::nuevo("caratula_quitar", "")
            .tamano(TamanoBoton::Sm)
            .icono(icono_quitar)
            .etiqueta_accesible(etiqueta_quitar)
            .colores(colores_quitar)
            .foco(foco_quitar.clone())
            .deshabilitado(deshabilitado_quitar)
            .on_click(move |_, _, cx| {
                debil_quitar
                    .update(cx, |this, cx| {
                        this.alternar_caratula_editor(OrigenCaratula::Lista, cx)
                    })
                    .ok();
            });
        let cambiar = crate::comps::controles::con_tooltip_div(
            "tip_caratula_cambiar",
            cadena(Clave::CaratulaCambiar),
            cambiar,
        );
        let quitar = crate::comps::controles::con_tooltip_div(
            "tip_caratula_quitar",
            etiqueta_quitar,
            quitar,
        );

        let bloque_caratula = div()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .px(px(ESPACIO_L))
            .gap(px(ESPACIO_M))
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .child(
                        portada(
                            caratula.as_ref(),
                            LADO_CARATULA_EDITOR,
                            panel_alt_c,
                        )
                        .border_2()
                        .border_color(color(paleta.borde)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_S))
                    .child(cambiar)
                    .child(quitar),
            );

        let campo = div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_S))
            .w_full()
            .px(px(ESPACIO_L))
            .child(
                div()
                    .text_size(px(TEXTO_S))
                    .text_color(color(texto_tenue()))
                    .child(cadena(Clave::FormularioNombre)),
            )
            .child(
                div()
                    .w_full()
                    .px(px(ESPACIO_M))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if enfocado { acento } else { borde_c })
                    .bg(panel_alt_c)
                    .child(campo_texto_sin_marco("formulario_lista_nombre", &input, acento, cx)),
            );

        let scroll_handle = window
            .use_keyed_state(
                SharedString::from(format!("formulario_lista_scroll_{generacion}")),
                cx,
                |_, _| gpui::ScrollHandle::new(),
            )
            .read(cx)
            .clone();
        let mut cuerpo = div()
            .flex()
            .flex_col()
            .w_full();
        if editando {
            cuerpo = cuerpo.child(bloque_caratula);
        }
        cuerpo = cuerpo.child(campo);
        let panel = panel_modal_con_acento(acento)
            .w(px(390.0))
            .max_h(alto_modal(window, 680.0))
            .track_focus(&foco_panel)
            .child(cabecera_modal(
                titulo_modal(
                    if editando {
                        cadena(Clave::FormularioEditar)
                    } else {
                        cadena(Clave::FormularioNueva)
                    },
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
                                "formulario_lista_scroll_{generacion}"
                            )))
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.0))
                            .w_full()
                            .overflow_y_scroll()
                            .track_scroll(&scroll_handle)
                            .child(cuerpo),
                    )
                    .child(sombras_scroll_dinamicas_inset(
                        scroll_handle.clone(),
                        panel_c,
                        crate::tema::RECORTE_MODAL,
                    ))
                    .child(RuedaSuave::nueva(
                        SharedString::from(format!("formulario_lista_rueda_{generacion}")),
                        scroll_handle.clone(),
                    ))
                    .child(BarraScroll::vertical_con_acento(
                        SharedString::from(format!("formulario_lista_barra_{generacion}")),
                        scroll_handle,
                        acento,
                    )),
            )
            .child(acciones_modal().child(cancelar).child(guardar));

        let overlay = modal_animado(id, cerrando, panel, window, cx);
        // Devolver el foco al campo al abrir (el modal no se remonta).
        let _ = foco_cambiar;
        Some(overlay.into_any_element())
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::CaratulaEditor;
    use std::path::PathBuf;

    #[test]
    fn restablecer_devuelve_la_caratula_sin_dejar_cambio() {
        let mut editor = CaratulaEditor::nuevo(Some(PathBuf::from("actual.jpg")));
        assert_eq!(editor.cambio(), None);
        assert!(editor.tiene_caratula());

        editor.alternar_quitar();
        assert!(editor.quitada());
        assert!(editor.visible().is_none());
        assert_eq!(editor.cambio(), Some(None));

        editor.alternar_quitar();
        assert!(!editor.quitada());
        assert_eq!(editor.visible(), Some(std::path::Path::new("actual.jpg")));
        assert_eq!(editor.cambio(), None);
    }

    #[test]
    fn sin_caratula_previa_quitar_no_deja_cambio() {
        let mut editor = CaratulaEditor::nuevo(None);
        assert!(!editor.tiene_caratula());
        editor.alternar_quitar();
        assert!(editor.quitada());
        assert_eq!(editor.cambio(), Some(None));
    }
}
