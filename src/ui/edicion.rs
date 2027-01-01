//! Editores de metadatos y selector de fusión.

use crate::tema::{TEXTO_S, TEXTO_M};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Focusable, Hsla, IntoElement, ParentElement,
    SharedString, Styled, Subscription, Window, div, };
use crate::comps::tokens::px;
use gpui_base::input::{InputEvent, InputState};

use crate::coleccion::models::{Album, Pista};
use crate::coleccion::metadata;
use crate::comps::campo::{campo_texto_sin_marco, enfocar_al_final, nuevo_estado};
use crate::comps::controles::{
    BotonRetro, ColoresBoton, TamanoBoton,
};
use crate::comps::overlays::{
    acciones_modal, alto_modal, boton_cancelar, boton_cerrar_modal, boton_primario,
    cabecera_modal, espera_animacion_modal, modal_animado_con_fondo, panel_modal_con_acento,
    titulo_modal, FondoModal,
};
use crate::comps::foco::anillo_visible;
use crate::comps::pintura::{anillo_foco_pixelado, marco_pixelado};
use crate::comps::scroll::{BarraScroll, RuedaSuave, sombras_scroll_dinamicas_inset};
use crate::comps::tokens::{ALTO_CAMPO, ICONO_M};
use crate::ui::caratulas::portada;
use crate::ui::formulario::{
    CaratulaEditor, OrigenCaratula, LADO_CARATULA_EDITOR,
};
use crate::ui::raiz::Raiz;
use crate::ui::tema::color;
use crate::idioma::{Clave, artista_visible, texto as cadena, texto_con};
use crate::recursos::{
    RUTA_ICONO_BUSCAR, RUTA_ICONO_COMBINAR, RUTA_ICONO_EDITAR, RUTA_ICONO_ELIMINAR,
    RUTA_ICONO_GUARDAR, RUTA_ICONO_RESTABLECER, RUTA_ICONO_SELECCIONAR,
    RUTA_ICONO_SELECCIONAR_LLENO,
};
use crate::tema::{
    borde, panel as panel_color, panel_alt, peligro, texto as texto_color, texto_tenue,
};

/// Alto fijo de una fila del selector de fusión y separación entre filas.
const ALTO_FILA_FUSION: f32 = 44.0;
const SEPARACION_FILAS_FUSION: f32 = ESPACIO_S;

pub(super) enum Editor {
    Pista(EditorPista),
    Album(EditorAlbum),
}

pub(super) struct EditorPista {
    pub ruta: PathBuf,
    pub campos: Vec<Entity<InputState>>,
    pub etiquetas: Vec<&'static str>,
    pub ids: Vec<&'static str>,
    pub originales: Vec<String>,
    pub caratula: CaratulaEditor,
    pub guardando: bool,
    pub foco_panel: FocusHandle,
    pub foco_cancelar: FocusHandle,
    pub foco_guardar: FocusHandle,
    pub foco_cambiar: FocusHandle,
    pub foco_quitar: FocusHandle,
    pub foco_cerrar: FocusHandle,
    pub scroll: gpui::ScrollHandle,
    pub cerrando: bool,
    pub generacion: u64,
    pub _subs: Vec<Subscription>,
}

pub(super) struct EditorAlbum {
    pub album: Album,
    pub rutas: Vec<PathBuf>,
    pub campos: Vec<Entity<InputState>>,
    pub etiquetas: Vec<&'static str>,
    pub ids: Vec<&'static str>,
    pub originales: Vec<String>,
    pub artista_original: String,
    pub caratula: CaratulaEditor,
    pub guardando: bool,
    pub foco_panel: FocusHandle,
    pub foco_cancelar: FocusHandle,
    pub foco_guardar: FocusHandle,
    pub foco_cambiar: FocusHandle,
    pub foco_quitar: FocusHandle,
    pub foco_cerrar: FocusHandle,
    pub foco_fusionar: FocusHandle,
    pub scroll: gpui::ScrollHandle,
    pub cerrando: bool,
    pub velo_fijo: bool,
    pub generacion: u64,
    pub _subs: Vec<Subscription>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CaratulaFusion {
    Origen,
    Destino,
}

pub(super) struct Fusion {
    pub origen: Album,
    pub input: Entity<InputState>,
    pub busqueda: String,
    pub candidato: Option<usize>,
    pub cursor: Option<usize>,
    pub lista_activa: bool,
    pub caratula: Option<CaratulaFusion>,
    pub scroll: gpui::ScrollHandle,
    pub foco_panel: FocusHandle,
    pub foco_cerrar: FocusHandle,
    pub foco_lista: FocusHandle,
    pub foco_origen: FocusHandle,
    pub foco_destino: FocusHandle,
    pub foco_cancelar: FocusHandle,
    pub foco_aceptar: FocusHandle,
    pub esperando_editor: bool,
    pub velo_fijo: bool,
    pub foco_inicial_pendiente: bool,
    pub cerrando: bool,
    pub generacion: u64,
    pub _sub: Subscription,
}

fn suscribir_campos(
    raiz: &mut Raiz,
    campos: &[Entity<InputState>],
    cx: &mut Context<Raiz>,
) -> Vec<Subscription> {
    let _ = raiz;
    campos
        .iter()
        .map(|input| cx.subscribe(input, |_, _, _e: &InputEvent, cx| cx.notify()))
        .collect()
}

impl Editor {
    pub(super) fn guardando(&self) -> bool {
        match self {
            Self::Pista(e) => e.guardando,
            Self::Album(e) => e.guardando,
        }
    }
    pub(super) fn cerrando(&self) -> bool {
        match self {
            Self::Pista(e) => e.cerrando,
            Self::Album(e) => e.cerrando,
        }
    }
    pub(super) fn scroll(&self) -> gpui::ScrollHandle {
        match self {
            Self::Pista(e) => e.scroll.clone(),
            Self::Album(e) => e.scroll.clone(),
        }
    }
    pub(super) fn hay_cambios(&self, cx: &ReadCx) -> bool {
        match self {
            Self::Pista(e) => {
                e.campos
                    .iter()
                    .zip(&e.originales)
                    .any(|(input, original)| input.read(cx).value().as_ref() != original.as_str())
                    || e.caratula.cambio().is_some()
            }
            Self::Album(e) => {
                e.campos
                    .iter()
                    .zip(&e.originales)
                    .any(|(input, original)| input.read(cx).value().as_ref() != original.as_str())
                    || e.caratula.cambio().is_some()
            }
        }
    }
    pub(super) fn descartar_caratula(&mut self) {
        match self {
            Self::Pista(e) => e.caratula.descartar(),
            Self::Album(e) => e.caratula.descartar(),
        }
    }
}

// Alias para dejar clara la intención en `hay_cambios`.
type ReadCx = gpui::App;

impl Raiz {
    pub(super) fn abrir_editor_pista(
        &mut self,
        ruta: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor_metadatos.is_some() {
            return;
        }
        let Some(pista) = self.pista_por_ruta_ref(ruta).cloned() else {
            return;
        };
        let originales = vec![
            pista.titulo.clone(),
            pista.artista.clone(),
            pista.album.clone(),
            pista.album_artista_tag.clone(),
            (pista.numero > 0)
                .then(|| pista.numero.to_string())
                .unwrap_or_default(),
            pista.anio.map(|a| a.to_string()).unwrap_or_default(),
        ];
        let etiquetas = vec![
            cadena(Clave::EtiquetaTitulo),
            cadena(Clave::EtiquetaArtista),
            cadena(Clave::EtiquetaAlbum),
            cadena(Clave::EtiquetaArtistaAlbum),
            cadena(Clave::EditorNumeroPista),
            cadena(Clave::EtiquetaAnio),
        ];
        let ids = vec![
            "editor_titulo",
            "editor_artista",
            "editor_album",
            "editor_album_artista",
            "editor_numero",
            "editor_anio",
        ];
        let campos: Vec<Entity<InputState>> = originales
            .iter()
            .map(|valor| nuevo_estado(window, cx, valor.clone(), ""))
            .collect();
        let subs = suscribir_campos(self, &campos, cx);
        enfocar_al_final(&campos[0], &originales[0], window, cx);
        let foco_panel = cx.focus_handle();
        let foco_cancelar = cx.focus_handle().tab_stop(true);
        let foco_guardar = cx.focus_handle().tab_stop(true);
        let foco_cambiar = cx.focus_handle().tab_stop(true);
        let foco_quitar = cx.focus_handle().tab_stop(true);
        let foco_cerrar = cx.focus_handle().tab_stop(true);
        self.editor_metadatos = Some(Editor::Pista(EditorPista {
            ruta: pista.ruta.clone(),
            campos,
            etiquetas,
            ids,
            originales,
            caratula: CaratulaEditor::nuevo(pista.caratula.clone()),
            guardando: false,
            foco_panel,
            foco_cancelar,
            foco_guardar,
            foco_cambiar,
            foco_quitar,
            foco_cerrar,
            scroll: gpui::ScrollHandle::new(),
            cerrando: false,
            generacion: self.generacion_menu_cancion.wrapping_add(1),
            _subs: subs,
        }));
        self.cerrar_menu_cancion_sin_animacion(cx);
        self.cerrar_menu_album(cx);
        self.orden_abierto = false;
        cx.notify();
    }

    pub(super) fn abrir_editor_album(
        &mut self,
        indice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor_metadatos.is_some() {
            return;
        }
        let Some(album) = self.coleccion.albums.get(indice).cloned() else {
            return;
        };
        let primera = album.pistas.first();
        let artista = primera.map(|p| p.artista.clone()).unwrap_or_default();
        let originales = vec![
            album.titulo.clone(),
            artista.clone(),
            primera
                .map(|p| p.album_artista_tag.clone())
                .unwrap_or_default(),
            album.generos.join(" · "),
            album.anio.map(|a| a.to_string()).unwrap_or_default(),
        ];
        let etiquetas = vec![
            cadena(Clave::EtiquetaAlbum),
            cadena(Clave::EtiquetaArtista),
            cadena(Clave::EtiquetaArtistaAlbum),
            cadena(Clave::EtiquetaGenero),
            cadena(Clave::EtiquetaAnio),
        ];
        let ids = vec![
            "editor_album_album",
            "editor_album_artista",
            "editor_album_artista_album",
            "editor_album_genero",
            "editor_album_anio",
        ];
        let campos: Vec<Entity<InputState>> = originales
            .iter()
            .map(|valor| nuevo_estado(window, cx, valor.clone(), ""))
            .collect();
        let subs = suscribir_campos(self, &campos, cx);
        enfocar_al_final(&campos[0], &originales[0], window, cx);
        let foco_panel = cx.focus_handle();
        let foco_cancelar = cx.focus_handle().tab_stop(true);
        let foco_guardar = cx.focus_handle().tab_stop(true);
        let foco_cambiar = cx.focus_handle().tab_stop(true);
        let foco_quitar = cx.focus_handle().tab_stop(true);
        let foco_cerrar = cx.focus_handle().tab_stop(true);
        let foco_fusionar = cx.focus_handle().tab_stop(true);
        let rutas = album.pistas.iter().map(|p| p.ruta.clone()).collect();
        let caratula = album.caratula.clone();
        self.editor_metadatos = Some(Editor::Album(EditorAlbum {
            album,
            rutas,
            campos,
            etiquetas,
            ids,
            originales,
            artista_original: artista,
            caratula: CaratulaEditor::nuevo(caratula),
            guardando: false,
            foco_panel,
            foco_cancelar,
            foco_guardar,
            foco_cambiar,
            foco_quitar,
            foco_cerrar,
            foco_fusionar,
            scroll: gpui::ScrollHandle::new(),
            cerrando: false,
            velo_fijo: false,
            generacion: self.generacion_menu_album.wrapping_add(1),
            _subs: subs,
        }));
        self.cerrar_menu_album(cx);
        self.orden_abierto = false;
        cx.notify();
    }

    pub(super) fn cerrar_editor_metadatos(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor_metadatos else {
            return;
        };
        if editor.guardando() || editor.cerrando() {
            return;
        }
        match editor {
            Editor::Pista(e) => {
                e.cerrando = true;
                e.generacion = e.generacion.wrapping_add(1);
            }
            Editor::Album(e) => {
                e.cerrando = true;
                e.generacion = e.generacion.wrapping_add(1);
            }
        }
        let generacion = match self.editor_metadatos.as_ref() {
            Some(Editor::Pista(e)) => e.generacion,
            Some(Editor::Album(e)) => e.generacion,
            None => return,
        };
        let espera = espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                let coincide = match this.editor_metadatos.as_ref() {
                    Some(Editor::Pista(e)) => e.cerrando && e.generacion == generacion,
                    Some(Editor::Album(e)) => e.cerrando && e.generacion == generacion,
                    None => false,
                };
                if coincide {
                    if let Some(mut editor) = this.editor_metadatos.take() {
                        editor.descartar_caratula();
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn guardar_editor_metadatos(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _ = window;
        let Some(editor) = self.editor_metadatos.as_ref() else {
            return;
        };
        if editor.guardando() || !editor.hay_cambios(cx) {
            return;
        }
        match editor {
            Editor::Pista(e) => {
                let numero_txt = e.campos[4].read(cx).value().trim().to_string();
                let numero = if numero_txt.is_empty() {
                    0
                } else {
                    match numero_txt.parse::<u32>() {
                        Ok(v) => v,
                        Err(_) => {
                            self.mostrar_aviso(cadena(Clave::AvisoNumeroInvalido), true, cx);
                            return;
                        }
                    }
                };
                let anio_txt = e.campos[5].read(cx).value().trim().to_string();
                let anio = if anio_txt.is_empty() {
                    None
                } else {
                    match anio_txt.parse::<u32>() {
                        Ok(v) if (1000..=2999).contains(&v) => Some(v),
                        _ => {
                            self.mostrar_aviso(cadena(Clave::AvisoAnioInvalido), true, cx);
                            return;
                        }
                    }
                };
                let campos = metadata::MetadatosEditados {
                    titulo: e.campos[0].read(cx).value().to_string(),
                    artista: e.campos[1].read(cx).value().to_string(),
                    album: e.campos[2].read(cx).value().to_string(),
                    album_artista: e.campos[3].read(cx).value().to_string(),
                    numero,
                    anio,
                    caratula: metadata::CambioCaratula::SinCambios,
                };
                let cambio = e
                    .caratula
                    .cambio()
                    .map(|c| c.map(Path::to_path_buf));
                let datos = match metadata::cambio_caratula(cambio) {
                    Ok(caratula) => metadata::MetadatosEditados { caratula, ..campos },
                    Err(_) => {
                        self.mostrar_aviso(cadena(Clave::AvisoImagenInvalida), true, cx);
                        return;
                    }
                };
                let ruta = e.ruta.clone();
                if self.cola.actual().map(|p| p.ruta == ruta) == Some(true) {
                    self.detener_audio_conservando_cola(cx);
                }
                if let Some(Editor::Pista(e)) = self.editor_metadatos.as_mut() {
                    e.guardando = true;
                }
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let resultado = cx
                        .background_spawn(async move {
                            metadata::escribir_metadatos(&ruta, &datos)?;
                            let pista = metadata::leer_pista(&ruta);
                            let huella = crate::coleccion::models::HuellaArchivo::leer(&ruta);
                            Ok::<(Pista, Option<crate::coleccion::models::HuellaArchivo>), anyhow::Error>((pista, huella))
                        })
                        .await;
                    this.update(cx, |app, cx| {
                        match resultado {
                            Ok((pista, huella)) => {
                                app.aplicar_pistas_releidas(vec![(pista, huella)], cx);
                                if let Some(mut editor) = app.editor_metadatos.take() {
                                    editor.descartar_caratula();
                                }
                                app.mostrar_aviso(cadena(Clave::AvisoMetadatosGuardados), false, cx);
                            }
                            Err(_) => {
                                if let Some(Editor::Pista(e)) = app.editor_metadatos.as_mut() {
                                    e.guardando = false;
                                }
                                app.mostrar_aviso(cadena(Clave::AvisoMetadatosError), true, cx);
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
            Editor::Album(e) => {
                let anio_txt = e.campos[4].read(cx).value().trim().to_string();
                let anio = if anio_txt.is_empty() {
                    None
                } else {
                    match anio_txt.parse::<u32>() {
                        Ok(v) if (1000..=2999).contains(&v) => Some(v),
                        _ => {
                            self.mostrar_aviso(cadena(Clave::AvisoAnioInvalido), true, cx);
                            return;
                        }
                    }
                };
                let album_val = e.campos[0].read(cx).value().to_string();
                let artista_val = e.campos[1].read(cx).value().to_string();
                let album_artista_val = e.campos[2].read(cx).value().to_string();
                let genero_val = e.campos[3].read(cx).value().to_string();
                let datos = metadata::MetadatosAlbum {
                    album: album_val,
                    album_artista: album_artista_val,
                    artista: (artista_val != e.artista_original).then_some(artista_val),
                    generos: metadata::generos_desde_texto(&genero_val),
                    anio,
                    caratula: metadata::CambioCaratula::SinCambios,
                };
                let rutas = e.rutas.clone();
                let cambio = e
                    .caratula
                    .cambio()
                    .map(|c| c.map(Path::to_path_buf));
                let datos = match metadata::cambio_caratula(cambio) {
                    Ok(caratula) => metadata::MetadatosAlbum { caratula, ..datos },
                    Err(_) => {
                        self.mostrar_aviso(cadena(Clave::AvisoImagenInvalida), true, cx);
                        return;
                    }
                };
                if self
                    .cola
                    .actual()
                    .is_some_and(|p| rutas.contains(&p.ruta))
                {
                    self.detener_audio_conservando_cola(cx);
                }
                if let Some(Editor::Album(e)) = self.editor_metadatos.as_mut() {
                    e.guardando = true;
                }
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let (leidas, fallidas) = cx
                        .background_spawn(async move {
                            let mut leidas = Vec::new();
                            let mut fallidas = 0usize;
                            for ruta in rutas {
                                match metadata::escribir_metadatos_album(&ruta, &datos) {
                                    Ok(()) => {
                                        let pista = metadata::leer_pista(&ruta);
                                        let huella =
                                            crate::coleccion::models::HuellaArchivo::leer(&ruta);
                                        leidas.push((pista, huella));
                                    }
                                    Err(_) => fallidas += 1,
                                }
                            }
                            (leidas, fallidas)
                        })
                        .await;
                    this.update(cx, |app, cx| {
                        app.aplicar_pistas_releidas(leidas, cx);
                        if fallidas > 0 {
                            if let Some(Editor::Album(e)) = app.editor_metadatos.as_mut() {
                                e.guardando = false;
                            }
                            app.mostrar_aviso(cadena(Clave::AvisoMetadatosError), true, cx);
                        } else {
                            if let Some(mut editor) = app.editor_metadatos.take() {
                                editor.descartar_caratula();
                            }
                            app.mostrar_aviso(cadena(Clave::AvisoMetadatosGuardados), false, cx);
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
        }
    }

    // -----------------------------------------------------------------
    // Fusión
    // -----------------------------------------------------------------

    /// Abre la fusión desde el pie del editor de álbum: el editor se cierra
    /// conservando el velo y la fusión entra cuando ya no queda su panel, sin
    /// doble fondo oscuro.
    pub(super) fn fusionar_album_desde_editor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.fusion.is_some() {
            return;
        }
        let Some(Editor::Album(editor)) = self.editor_metadatos.as_mut() else {
            return;
        };
        if editor.guardando || editor.cerrando {
            return;
        }
        let origen = editor.album.clone();
        editor.velo_fijo = true;
        editor.cerrando = true;
        editor.generacion = editor.generacion.wrapping_add(1);
        let generacion = editor.generacion;

        let input = nuevo_estado(window, cx, "", cadena(Clave::FusionBuscar));
        let input_sub = input.clone();
        let sub = cx.subscribe(&input_sub, move |this, _input, evento: &InputEvent, cx| {
            if !matches!(evento, InputEvent::Change) {
                return;
            }
            let texto = this
                .fusion
                .as_ref()
                .map(|f| f.input.read(cx).value().to_string())
                .unwrap_or_default();
            this.actualizar_busqueda_fusion(texto, cx);
        });
        self.fusion = Some(Fusion {
            origen,
            input,
            busqueda: String::new(),
            candidato: None,
            cursor: None,
            lista_activa: false,
            caratula: None,
            scroll: gpui::ScrollHandle::new(),
            foco_panel: cx.focus_handle(),
            foco_cerrar: cx.focus_handle().tab_stop(true),
            foco_lista: cx.focus_handle().tab_stop(true),
            foco_origen: cx.focus_handle().tab_stop(true),
            foco_destino: cx.focus_handle().tab_stop(true),
            foco_cancelar: cx.focus_handle().tab_stop(true),
            foco_aceptar: cx.focus_handle().tab_stop(true),
            esperando_editor: true,
            velo_fijo: true,
            foco_inicial_pendiente: true,
            cerrando: false,
            generacion: self.generacion_menu_album.wrapping_add(1),
            _sub: sub,
        });
        let espera = espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                let listo = this
                    .editor_metadatos
                    .as_ref()
                    .is_some_and(|editor| match editor {
                        Editor::Album(e) => e.cerrando && e.generacion == generacion,
                        Editor::Pista(_) => false,
                    });
                if !listo {
                    return;
                }
                if let Some(mut editor) = this.editor_metadatos.take() {
                    editor.descartar_caratula();
                }
                if let Some(fusion) = this.fusion.as_mut() {
                    fusion.esperando_editor = false;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn cerrar_fusion(&mut self, cx: &mut Context<Self>) {
        let Some(fusion) = &mut self.fusion else {
            return;
        };
        if fusion.cerrando {
            return;
        }
        fusion.cerrando = true;
        fusion.generacion = fusion.generacion.wrapping_add(1);
        let generacion = fusion.generacion;
        let espera = espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this
                    .fusion
                    .as_ref()
                    .is_some_and(|f| f.cerrando && f.generacion == generacion)
                {
                    this.fusion = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn fusion_visibles_internos(&self) -> Vec<usize> {
        let Some(fusion) = &self.fusion else {
            return Vec::new();
        };
        let consulta = fusion.busqueda.trim().to_lowercase();
        let origen_rutas: HashSet<&PathBuf> = fusion.origen.pistas.iter().map(|p| &p.ruta).collect();
        self.coleccion
            .albums
            .iter()
            .enumerate()
            .filter(|(_, album)| {
                !album.pistas.iter().any(|p| origen_rutas.contains(&p.ruta))
            })
            .filter(|(_, album)| {
                consulta.is_empty()
                    || album.titulo.to_lowercase().contains(&consulta)
                    || artista_visible(&album.artista)
                        .to_lowercase()
                        .contains(&consulta)
            })
            .map(|(indice, _)| indice)
            .collect()
    }

    pub(super) fn seleccionar_album_fusion(&mut self, indice: usize, cx: &mut Context<Self>) {
        let visibles = self.fusion_visibles_internos();
        if !visibles.contains(&indice) {
            return;
        }
        let Some(fusion) = &mut self.fusion else {
            return;
        };
        fusion.candidato = if fusion.candidato == Some(indice) {
            None
        } else {
            Some(indice)
        };
        if fusion.lista_activa {
            fusion.cursor = visibles.iter().position(|v| *v == indice);
        }
        self.sanear_caratula_fusion();
        cx.notify();
    }

    pub(super) fn seleccionar_caratula_fusion(
        &mut self,
        lado: CaratulaFusion,
        cx: &mut Context<Self>,
    ) {
        if !self.fusion_caratula_disponible(lado) {
            return;
        }
        if let Some(fusion) = &mut self.fusion {
            fusion.caratula = if fusion.caratula == Some(lado) {
                None
            } else {
                Some(lado)
            };
        }
        cx.notify();
    }

    fn fusion_caratula_disponible(&self, lado: CaratulaFusion) -> bool {
        let Some(fusion) = &self.fusion else {
            return false;
        };
        match lado {
            CaratulaFusion::Origen => fusion.origen.caratula.is_some(),
            CaratulaFusion::Destino => fusion
                .candidato
                .filter(|indice| self.fusion_visibles_internos().contains(indice))
                .and_then(|indice| self.coleccion.albums.get(indice))
                .is_some_and(|album| album.caratula.is_some()),
        }
    }

    fn sanear_caratula_fusion(&mut self) {
        let Some(caratula) = self.fusion.as_ref().and_then(|f| f.caratula) else {
            return;
        };
        if !self.fusion_caratula_disponible(caratula) {
            if let Some(fusion) = self.fusion.as_mut() {
                fusion.caratula = None;
            }
        }
    }

    pub(super) fn abrir_confirmacion_fusion(&mut self, cx: &mut Context<Self>) {
        let Some(fusion) = &self.fusion else {
            return;
        };
        let Some(indice) = fusion.candidato else {
            return;
        };
        if !self.fusion_visibles_internos().contains(&indice) {
            return;
        }
        let Some(destino) = self.coleccion.albums.get(indice).cloned() else {
            return;
        };
        let origen = fusion.origen.clone();
        let artista_destino = destino.artista.trim();
        let tiene_album_artista = destino
            .pistas
            .iter()
            .any(|p| !p.album_artista_tag.trim().is_empty());
        let escribir_artista_destino = !tiene_album_artista
            && !artista_destino.is_empty()
            && artista_destino != crate::coleccion::escaner::ARTISTA_DESCONOCIDO;
        let caratula = fusion.caratula.filter(|lado| match lado {
            CaratulaFusion::Origen => origen.caratula.is_some(),
            CaratulaFusion::Destino => destino.caratula.is_some(),
        });
        let datos = crate::ui::acciones::DatosFusion {
            origen: origen.pistas.iter().map(|p| p.ruta.clone()).collect(),
            destino: destino.pistas.iter().map(|p| p.ruta.clone()).collect(),
            album: destino.titulo.clone(),
            album_artista: if tiene_album_artista || escribir_artista_destino {
                artista_destino.to_string()
            } else {
                String::new()
            },
            escribir_artista_destino,
            caratula: caratula.map(|lado| lado == CaratulaFusion::Origen),
        };
        let cantidad = crate::utils::formatear::plural(
            origen.pistas.len(),
            Clave::PistaSingular,
            Clave::PistaPlural,
        );
        let descripcion = texto_con(
            Clave::FusionConfirmarDetalle,
            &[
                ("{cantidad}", &cantidad),
                ("{origen}", &origen.titulo),
                ("{destino}", &destino.titulo),
            ],
        );
        self.fusion = None;
        self.dialogo_eliminar = Some(self.confirmacion(crate::ui::acciones::DialogoEliminar {
            titulo: cadena(Clave::FusionConfirmarTitulo).into(),
            descripcion: descripcion.into(),
            extra: None,
            cancelar: cadena(Clave::ComunCancelar).into(),
            confirmar: cadena(Clave::FusionAceptar).into(),
            destructivo: false,
            permanente: false,
            accion: crate::ui::acciones::AccionConfirmacion::FusionarAlbumes(datos),
            foco_cancelar: cx.focus_handle().tab_stop(true),
            foco_confirmar: cx.focus_handle().tab_stop(true),
            foco_checkbox: cx.focus_handle().tab_stop(true),
            foco_cerrar: cx.focus_handle().tab_stop(true),
            foco_inicial_pendiente: true,
            cerrando: false,
            generacion: 0,
        }));
        cx.notify();
    }

    pub(super) fn actualizar_busqueda_fusion(&mut self, texto: String, cx: &mut Context<Self>) {
        let cambio = self
            .fusion
            .as_ref()
            .is_some_and(|fusion| fusion.busqueda != texto);
        if !cambio {
            return;
        }
        if let Some(fusion) = self.fusion.as_mut() {
            fusion.busqueda = texto;
        }
        let visibles = self.fusion_visibles_internos();
        if let Some(fusion) = self.fusion.as_mut() {
            if fusion
                .candidato
                .is_some_and(|indice| !visibles.contains(&indice))
            {
                fusion.candidato = None;
            }
            if visibles.is_empty() {
                fusion.lista_activa = false;
                fusion.cursor = None;
            } else if let Some(cursor) = fusion.cursor {
                fusion.cursor = Some(cursor.min(visibles.len() - 1));
            }
        }
        self.sanear_caratula_fusion();
        cx.notify();
    }

    pub(super) fn asegurar_cursor_fusion_visible(&self, posicion: usize) {
        let Some(fusion) = self.fusion.as_ref() else {
            return;
        };
        let vista = fusion.scroll.bounds();
        if f32::from(vista.size.height) <= 0.0 {
            return;
        }
        let offset = fusion.scroll.offset();
        let elemento = gpui::Bounds::new(
            gpui::point(
                vista.origin.x,
                vista.origin.y
                    + offset.y
                    + gpui::px(crate::tema::escalar(
                        posicion as f32 * (ALTO_FILA_FUSION + SEPARACION_FILAS_FUSION),
                    )),
            ),
            gpui::size(
                vista.size.width,
                gpui::px(crate::tema::escalar(ALTO_FILA_FUSION)),
            ),
        );
        let limite = fusion.scroll.max_offset().y;
        if let Some(nuevo) =
            crate::comps::foco::desplazamiento_a_visible(vista, elemento, offset, limite)
            && nuevo != offset
        {
            fusion.scroll.set_offset(nuevo);
        }
    }

    pub(super) fn mover_cursor_fusion(
        &mut self,
        clave: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let visibles = self.fusion_visibles_internos();
        let total = visibles.len();
        if total == 0 {
            return false;
        }
        let Some(fusion) = self.fusion.as_mut() else {
            return false;
        };
        if !fusion.lista_activa {
            return false;
        }
        let actual = fusion.cursor.unwrap_or(0).min(total - 1);
        let Some(nuevo) =
            crate::ui::seleccion::mover_cursor(clave, Some(actual), total, 1, false)
        else {
            return false;
        };
        if nuevo != actual {
            fusion.cursor = Some(nuevo);
            self.asegurar_cursor_fusion_visible(nuevo);
            cx.notify();
        }
        true
    }

    pub(super) fn manejar_tecla_editor(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(editor) = self.editor_metadatos.as_ref() else {
            return false;
        };
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        if clave == "escape" && sin_mods {
            self.cerrar_editor_metadatos(cx);
            return true;
        }
        let (campos, focos_botones, es_album, guardando, scroll_editor) = match editor {
            Editor::Pista(e) => (
                e.campos.clone(),
                vec![
                    e.foco_cambiar.clone(),
                    e.foco_quitar.clone(),
                    e.foco_cancelar.clone(),
                    e.foco_guardar.clone(),
                    e.foco_cerrar.clone(),
                ],
                false,
                e.guardando,
                e.scroll.clone(),
            ),
            Editor::Album(e) => (
                e.campos.clone(),
                vec![
                    e.foco_cambiar.clone(),
                    e.foco_quitar.clone(),
                    e.foco_fusionar.clone(),
                    e.foco_cancelar.clone(),
                    e.foco_guardar.clone(),
                    e.foco_cerrar.clone(),
                ],
                true,
                e.guardando,
                e.scroll.clone(),
            ),
        };
        let _ = es_album;
        if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
            let mut todos: Vec<FocusHandle> = campos
                .iter()
                .map(|input| input.read(cx).focus_handle(cx))
                .collect();
            todos.extend(focos_botones.clone());
            let actual = todos.iter().position(|f| f.is_focused(window));
            let delta = if mods.shift { -1isize } else { 1 };
            let nuevo = match actual {
                Some(i) => (i as isize + delta).rem_euclid(todos.len() as isize) as usize,
                None => 0,
            };
            if nuevo < campos.len() {
                let input = campos[nuevo].clone();
                let valor = input.read(cx).value().to_string();
                enfocar_al_final(&input, &valor, window, cx);
            } else {
                window.focus(&todos[nuevo], cx);
            }
            crate::comps::foco::seguir_foco_modal(window, scroll_editor);
            return true;
        }
        if matches!(clave, "up" | "down" | "left" | "right")
            && !mods.control
            && !mods.alt
            && !mods.platform
        {
            let campo_focado = campos
                .iter()
                .any(|input| input.read(cx).focus_handle(cx).is_focused(window));
            let sale_vertical =
                self.modo_teclado && sin_mods && matches!(clave, "up" | "down");
            if campo_focado && !sale_vertical {
                // En un campo de una línea `←`/`→` mueven el cursor; `↑`/`↓`
                // salen al campo o botón anterior/siguiente en modo teclado.
                return false;
            }
            let mut todos: Vec<FocusHandle> = campos
                .iter()
                .map(|input| input.read(cx).focus_handle(cx))
                .collect();
            todos.extend(focos_botones.clone());
            let atras = matches!(clave, "up" | "left");
            if let Some(foco) =
                crate::comps::foco::foco_circular(&todos, window, atras)
            {
                if let Some(input) = campos
                    .iter()
                    .find(|input| input.read(cx).focus_handle(cx) == foco)
                {
                    let input = input.clone();
                    let valor = input.read(cx).value().to_string();
                    enfocar_al_final(&input, &valor, window, cx);
                } else {
                    window.focus(&foco, cx);
                }
                cx.notify();
            }
            crate::comps::foco::seguir_foco_modal(window, scroll_editor.clone());
            return true;
        }
        let alguno_focado = campos
            .iter()
            .any(|input| input.read(cx).focus_handle(cx).is_focused(window));
        if alguno_focado {
            return false;
        }
        if (clave == "enter" || clave == "space") && sin_mods {
            if guardando {
                return true;
            }
            let Some(editor) = self.editor_metadatos.as_ref() else {
                return true;
            };
            let (foco_cancelar, foco_guardar, foco_cambiar, foco_quitar, foco_cerrar, foco_fusionar) =
                match editor {
                    Editor::Pista(e) => (
                        e.foco_cancelar.clone(),
                        e.foco_guardar.clone(),
                        e.foco_cambiar.clone(),
                        e.foco_quitar.clone(),
                        e.foco_cerrar.clone(),
                        None,
                    ),
                    Editor::Album(e) => (
                        e.foco_cancelar.clone(),
                        e.foco_guardar.clone(),
                        e.foco_cambiar.clone(),
                        e.foco_quitar.clone(),
                        e.foco_cerrar.clone(),
                        Some(e.foco_fusionar.clone()),
                    ),
                };
            if foco_cerrar.is_focused(window) {
                self.cerrar_editor_metadatos(cx);
            } else if foco_fusionar
                .as_ref()
                .is_some_and(|foco| foco.is_focused(window))
            {
                self.fusionar_album_desde_editor(window, cx);
            } else if foco_cancelar.is_focused(window) {
                self.cerrar_editor_metadatos(cx);
            } else if foco_cambiar.is_focused(window) {
                self.elegir_caratula_editor(
                    if es_album {
                        OrigenCaratula::Album
                    } else {
                        OrigenCaratula::Pista
                    },
                    cx,
                );
            } else if foco_quitar.is_focused(window) {
                self.alternar_caratula_editor(
                    if es_album {
                        OrigenCaratula::Album
                    } else {
                        OrigenCaratula::Pista
                    },
                    cx,
                );
            } else if foco_guardar.is_focused(window) {
                self.guardar_editor_metadatos(window, cx);
            }
            return true;
        }
        true
    }

    pub(super) fn manejar_tecla_fusion(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(fusion) = self.fusion.as_ref() else {
            return false;
        };
        let input = fusion.input.clone();
        let input_foco = input.read(cx).focus_handle(cx);
        let foco_panel = fusion.foco_panel.clone();
        let foco_cerrar = fusion.foco_cerrar.clone();
        let foco_lista = fusion.foco_lista.clone();
        let foco_origen = fusion.foco_origen.clone();
        let foco_destino = fusion.foco_destino.clone();
        let foco_cancelar = fusion.foco_cancelar.clone();
        let foco_aceptar = fusion.foco_aceptar.clone();
        let lista_activa = fusion.lista_activa;
        let cursor = fusion.cursor;
        let origen_disponible = fusion.origen.caratula.is_some();
        let destino_disponible = fusion
            .candidato
            .filter(|indice| self.fusion_visibles_internos().contains(indice))
            .and_then(|indice| self.coleccion.albums.get(indice))
            .is_some_and(|album| album.caratula.is_some());

        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        let es_tab = clave == "tab" && !mods.control && !mods.alt && !mods.platform;
        let es_flecha = matches!(clave, "up" | "down" | "left" | "right")
            && !mods.control
            && !mods.alt
            && !mods.platform;
        let es_movimiento = matches!(
            clave,
            "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
        ) && !mods.control
            && !mods.alt
            && !mods.platform;
        let en_lista = foco_lista.is_focused(window);
        let en_input = input_foco.is_focused(window);

        if clave == "escape" && sin_mods {
            if lista_activa || en_lista {
                if let Some(fusion) = self.fusion.as_mut() {
                    fusion.lista_activa = false;
                    fusion.cursor = None;
                }
                window.focus(&foco_panel, cx);
                cx.notify();
            } else {
                self.cerrar_fusion(cx);
            }
            return true;
        }

        // Orden visual: carátulas (arriba) → buscador → lista → pie → X.
        let mut focos = Vec::new();
        if origen_disponible {
            focos.push(foco_origen.clone());
        }
        if destino_disponible {
            focos.push(foco_destino.clone());
        }
        focos.push(input_foco.clone());
        focos.push(foco_lista.clone());
        focos.push(foco_cancelar.clone());
        focos.push(foco_aceptar.clone());
        focos.push(foco_cerrar.clone());

        if es_tab {
            self.activar_modo_teclado(cx);
            let actual = focos.iter().position(|foco| foco.is_focused(window));
            let delta = if mods.shift { -1isize } else { 1isize };
            let nuevo = match actual {
                Some(indice) => {
                    (indice as isize + delta).rem_euclid(focos.len() as isize) as usize
                }
                None => 0,
            };
            if let Some(fusion) = self.fusion.as_mut() {
                fusion.lista_activa = false;
                fusion.cursor = None;
            }
            if focos[nuevo] == input_foco {
                let valor = input.read(cx).value().to_string();
                enfocar_al_final(&input, &valor, window, cx);
            } else {
                window.focus(&focos[nuevo], cx);
            }
            cx.notify();
            return true;
        }

        // En un campo de una línea, `↑`/`↓` salen al control anterior/siguiente
        // cuando el modo teclado está activo; `←`/`→` siguen editando el texto.
        let sale_vertical_input = self.modo_teclado && sin_mods && matches!(clave, "up" | "down");
        if en_input && !sale_vertical_input {
            return false;
        }

        if lista_activa && en_lista && es_movimiento {
            self.mover_cursor_fusion(clave, cx);
            return true;
        }

        if es_flecha {
            let atras = matches!(clave, "up" | "left");
            if let Some(foco) = crate::comps::foco::foco_circular(&focos, window, atras) {
                self.activar_modo_teclado(cx);
                if let Some(fusion) = self.fusion.as_mut() {
                    fusion.lista_activa = false;
                    fusion.cursor = None;
                }
                if foco == input_foco {
                    let valor = input.read(cx).value().to_string();
                    enfocar_al_final(&input, &valor, window, cx);
                } else {
                    window.focus(&foco, cx);
                }
                cx.notify();
            }
            return true;
        }

        if clave == "enter" && sin_mods && en_lista {
            let visibles = self.fusion_visibles_internos();
            if !visibles.is_empty() {
                if lista_activa {
                    let indice = cursor
                        .filter(|posicion| *posicion < visibles.len())
                        .map(|posicion| visibles[posicion])
                        .or_else(|| {
                            self.fusion
                                .as_ref()
                                .and_then(|fusion| fusion.candidato)
                                .filter(|indice| visibles.contains(indice))
                        });
                    if let Some(indice) = indice {
                        self.seleccionar_album_fusion(indice, cx);
                    }
                } else {
                    let posicion = self
                        .fusion
                        .as_ref()
                        .and_then(|fusion| fusion.candidato)
                        .and_then(|indice| {
                            visibles.iter().position(|visible| *visible == indice)
                        })
                        .unwrap_or(0);
                    if let Some(fusion) = self.fusion.as_mut() {
                        fusion.lista_activa = true;
                        fusion.cursor = Some(posicion);
                    }
                    self.asegurar_cursor_fusion_visible(posicion);
                    cx.notify();
                }
            }
            return true;
        }

        if en_lista {
            return true;
        }

        if (clave == "enter" || clave == "space") && sin_mods {
            self.activar_modo_teclado(cx);
            if foco_cancelar.is_focused(window) {
                self.cerrar_fusion(cx);
            } else if foco_origen.is_focused(window) {
                if origen_disponible {
                    self.seleccionar_caratula_fusion(CaratulaFusion::Origen, cx);
                }
            } else if foco_destino.is_focused(window) {
                if destino_disponible {
                    self.seleccionar_caratula_fusion(CaratulaFusion::Destino, cx);
                }
            } else if foco_cerrar.is_focused(window) {
                self.cerrar_fusion(cx);
            } else {
                self.abrir_confirmacion_fusion(cx);
            }
            return true;
        }
        true
    }

    // -----------------------------------------------------------------
    // Render de editores y fusión
    // -----------------------------------------------------------------

    pub(super) fn render_editor_metadatos(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let paleta = self.paleta_modal(cx);
        let Some(editor) = self.editor_metadatos.as_ref() else {
            return None;
        };
        let sin_cambios_global = !editor.hay_cambios(cx);
        let scroll_handle = editor.scroll();
        let (titulo, subtitulo, guardando, sin_cambios, cerrando, generacion, campos, etiquetas, ids, caratula, quitada_caratula, tiene_caratula, foco_panel, foco_cancelar, foco_guardar, foco_cambiar, foco_quitar, foco_cerrar, es_album, foco_fusionar, velo_fijo) =
            match editor {
                Editor::Pista(e) => (
                    cadena(Clave::EditorTitulo).to_string(),
                    e.campos[0].read(cx).value().to_string(),
                    e.guardando,
                    sin_cambios_global,
                    e.cerrando,
                    e.generacion,
                    e.campos.clone(),
                    e.etiquetas.clone(),
                    e.ids.clone(),
                    e.caratula.visible().map(Path::to_path_buf),
                    e.caratula.quitada(),
                    e.caratula.tiene_caratula(),
                    e.foco_panel.clone(),
                    e.foco_cancelar.clone(),
                    e.foco_guardar.clone(),
                    e.foco_cambiar.clone(),
                    e.foco_quitar.clone(),
                    e.foco_cerrar.clone(),
                    false,
                    None,
                    false,
                ),
                Editor::Album(e) => (
                    cadena(Clave::EditorAlbumTitulo).to_string(),
                    crate::utils::formatear::plural(
                        e.rutas.len(),
                        Clave::PistaSingular,
                        Clave::PistaPlural,
                    ),
                    e.guardando,
                    sin_cambios_global,
                    e.cerrando,
                    e.generacion,
                    e.campos.clone(),
                    e.etiquetas.clone(),
                    e.ids.clone(),
                    e.caratula.visible().map(Path::to_path_buf),
                    e.caratula.quitada(),
                    e.caratula.tiene_caratula(),
                    e.foco_panel.clone(),
                    e.foco_cancelar.clone(),
                    e.foco_guardar.clone(),
                    e.foco_cambiar.clone(),
                    e.foco_quitar.clone(),
                    e.foco_cerrar.clone(),
                    true,
                    Some(e.foco_fusionar.clone()),
                    e.velo_fijo,
                ),
            };
        let id = SharedString::from(format!("editor_metadatos_{generacion}"));
        let escala = crate::comps::overlays::escala_animacion_modal(
            id.clone(),
            cerrando,
            window,
            cx,
        );
        crate::tema::con_escala_uniforme(escala, || {
        let acento = color(paleta.acento);
        let borde_c = color(borde());
        let panel_alt_c = color(panel_alt());
        let panel_c = color(panel_color());
        let peligro_c = color(peligro());
        let texto_tenue_c = color(texto_tenue());
        let debil = cx.entity().downgrade();
        let debil_cerrar = debil.clone();
        let debil_cancelar = debil.clone();
        let debil_guardar = debil.clone();
        let debil_cambiar = debil.clone();
        let debil_quitar = debil.clone();
        let debil_fusionar = debil.clone();
        let cerrar_boton = boton_cerrar_modal(
            "editor_cerrar",
            cadena(Clave::ComunCerrar),
            &paleta,
            Some(foco_cerrar),
            move |_, _, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.cerrar_editor_metadatos(cx))
                    .ok();
            },
        );
        let cancelar = boton_cancelar(
            "editor_cancelar",
            cadena(Clave::ComunCancelar),
            Some(foco_cancelar),
            move |_, _, cx| {
                debil_cancelar
                    .update(cx, |this, cx| this.cerrar_editor_metadatos(cx))
                    .ok();
            },
        )
        .deshabilitado(guardando);
        let guardar = boton_primario(
            "editor_guardar",
            if guardando {
                cadena(Clave::ComunGuardando)
            } else {
                cadena(Clave::ComunGuardar)
            },
            false,
            &paleta,
            Some(foco_guardar),
            move |_, window, cx| {
                debil_guardar
                    .update(cx, |this, cx| this.guardar_editor_metadatos(window, cx))
                    .ok();
            },
        )
        .icono(RUTA_ICONO_GUARDAR)
        .deshabilitado(guardando || sin_cambios);

        let fusionar = foco_fusionar.map(|foco_fusionar| {
            BotonRetro::nuevo("editor_fusionar", cadena(Clave::ComunFusionar))
                .tamano(TamanoBoton::Sm)
                .icono(RUTA_ICONO_COMBINAR)
                .colores(ColoresBoton::secundario())
                .foco(foco_fusionar)
                .deshabilitado(guardando)
                .on_click(move |_, window, cx| {
                    debil_fusionar
                        .update(cx, |this, cx| this.fusionar_album_desde_editor(window, cx))
                        .ok();
                })
        });

        let mut formulario = div()
            .flex()
            .flex_col()
            .gap(px(ESPACIO_M))
            .w_full()
            .px(px(ESPACIO_L))
            .py(px(ESPACIO_M));
        let campos_largos = campos.len().saturating_sub(2);
        for indice in 0..campos_largos {
            let input = campos[indice].clone();
            let foco_input = input.read(cx).focus_handle(cx);
            let enfocado = foco_input.is_focused(window);
            let fila = div()
                .flex()
                .flex_col()
                .gap(px(ESPACIO_S))
                .w_full()
                .child(
                    div()
                        .text_size(px(TEXTO_S))
                        .text_color(texto_tenue_c)
                        .child(etiquetas[indice]),
                )
                .child(
                    div()
                        .relative()
                        .w_full()
                        .px(px(ESPACIO_M))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(if enfocado { acento } else { borde_c })
                        .bg(panel_alt_c)
                        .child(campo_texto_sin_marco(ids[indice], &input, acento, cx))
                        .child(crate::comps::foco::observar_foco(foco_input)),
                );
            formulario = formulario.child(fila);
        }
        let mut cortos = div().flex().gap(px(ESPACIO_M)).w_full();
        for indice in campos_largos..campos.len() {
            let input = campos[indice].clone();
            let foco_input = input.read(cx).focus_handle(cx);
            let enfocado = foco_input.is_focused(window);
            cortos = cortos.child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_S))
                    .child(
                        div()
                            .text_size(px(TEXTO_S))
                            .text_color(texto_tenue_c)
                            .child(etiquetas[indice]),
                    )
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .px(px(ESPACIO_M))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(if enfocado { acento } else { borde_c })
                            .bg(panel_alt_c)
                            .child(campo_texto_sin_marco(ids[indice], &input, acento, cx))
                            .child(crate::comps::foco::observar_foco(foco_input)),
                    ),
            );
        }
        formulario = formulario.child(cortos);

        let deshabilitado_quitar = !tiene_caratula && !quitada_caratula;
        let quitar_icono = if quitada_caratula {
            RUTA_ICONO_RESTABLECER
        } else {
            RUTA_ICONO_ELIMINAR
        };
        let cambiar = BotonRetro::nuevo("caratula_cambiar", "")
            .tamano(TamanoBoton::Sm)
            .icono(RUTA_ICONO_EDITAR)
            .etiqueta_accesible(cadena(Clave::CaratulaCambiar))
            .colores(ColoresBoton {
                background: Hsla { a: 0.0, ..acento },
                foreground: acento,
                hover_background: panel_alt_c,
                border: None,
            })
            .foco(foco_cambiar)
            .on_click(move |_, _, cx| {
                let origen = if es_album {
                    OrigenCaratula::Album
                } else {
                    OrigenCaratula::Pista
                };
                debil_cambiar
                    .update(cx, |this, cx| this.elegir_caratula_editor(origen, cx))
                    .ok();
            });
        let etiqueta_quitar = if quitada_caratula {
            cadena(Clave::CaratulaRestablecer)
        } else {
            cadena(Clave::CaratulaQuitar)
        };
        let quitar = BotonRetro::nuevo("caratula_quitar", "")
            .tamano(TamanoBoton::Sm)
            .icono(quitar_icono)
            .etiqueta_accesible(etiqueta_quitar)
            .colores(ColoresBoton {
                background: Hsla { a: 0.0, ..peligro_c },
                foreground: peligro_c,
                hover_background: Hsla { a: 0.24, ..peligro_c },
                border: None,
            })
            .foco(foco_quitar)
            .deshabilitado(deshabilitado_quitar)
            .on_click(move |_, _, cx| {
                let origen = if es_album {
                    OrigenCaratula::Album
                } else {
                    OrigenCaratula::Pista
                };
                debil_quitar
                    .update(cx, |this, cx| this.alternar_caratula_editor(origen, cx))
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
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .w_full()
            .px(px(ESPACIO_L))
            .gap(px(ESPACIO_M))
            .child(
                portada(caratula.as_ref(), LADO_CARATULA_EDITOR, panel_alt_c)
                    .border_2()
                    .border_color(color(paleta.borde)),
            )
            .child(div().flex().flex_col().gap(px(ESPACIO_S)).child(cambiar).child(quitar));

        let mut pie = acciones_modal();
        if let Some(fusionar) = fusionar {
            pie = pie.child(fusionar).child(div().flex_1());
        }
        let pie = pie.child(cancelar).child(guardar);

        let panel = panel_modal_con_acento(acento)
            .w(px(430.0))
            .max_h(alto_modal(window, 680.0))
            .track_focus(&foco_panel)
            .child(cabecera_modal(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_S))
                    .min_w(px(0.0))
                    .child(titulo_modal(titulo, acento))
                    .child(
                        div()
                            .text_size(px(TEXTO_S))
                            .text_color(texto_tenue_c)
                            .truncate()
                            .child(subtitulo),
                    ),
                cerrar_boton,
            ))
            .child(bloque_caratula)
            .child({
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(
                        div()
                            .id("editor_scroll")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_y_scroll()
                            .track_scroll(&scroll_handle)
                            .child(formulario),
                    )
                    .child(sombras_scroll_dinamicas_inset(
                        scroll_handle.clone(),
                        panel_c,
                        crate::tema::RECORTE_MODAL,
                    ))
                    .child(RuedaSuave::nueva(
                        SharedString::from(format!("rueda_editor_{generacion}")),
                        scroll_handle.clone(),
                    ))
                    .child(BarraScroll::vertical_con_acento(
                        "barra_editor",
                        scroll_handle.clone(),
                        acento,
                    ))
            })
            .child(pie);
        let fondo = if cerrando && velo_fijo {
            FondoModal::Fijo
        } else {
            FondoModal::Animado
        };
        let overlay = modal_animado_con_fondo(
            id,
            cerrando,
            fondo,
            panel,
            window,
            cx,
        );
        let _ = panel_c;
        Some(overlay.into_any_element())
        })
    }

    pub(super) fn render_fusion(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self
            .fusion
            .as_ref()
            .is_some_and(|fusion| fusion.esperando_editor)
        {
            return None;
        }
        if self
            .fusion
            .as_ref()
            .is_some_and(|fusion| fusion.foco_inicial_pendiente)
        {
            let input = self.fusion.as_ref().map(|fusion| fusion.input.clone())?;
            let valor = input.read(cx).value().to_string();
            if let Some(fusion) = self.fusion.as_mut() {
                fusion.foco_inicial_pendiente = false;
            }
            enfocar_al_final(&input, &valor, window, cx);
        }
        let paleta = self.paleta_modal(cx);
        let Some(fusion) = self.fusion.as_ref() else {
            return None;
        };
        let scroll_fusion = fusion.scroll.clone();
        let origen = fusion.origen.clone();
        let candidato = fusion
            .candidato
            .filter(|indice| self.fusion_visibles_internos().contains(indice));
        let visibles = self.fusion_visibles_internos();
        let input = fusion.input.clone();
        let cerrando = fusion.cerrando;
        let velo_fijo = fusion.velo_fijo;
        let generacion = fusion.generacion;
        let enfocada_origen = anillo_visible(Some(&fusion.foco_origen), window);
        let enfocada_destino = anillo_visible(Some(&fusion.foco_destino), window);
        let enfocada_lista = anillo_visible(Some(&fusion.foco_lista), window);
        let caratula_sel = fusion.caratula.filter(|lado| match lado {
            CaratulaFusion::Origen => origen.caratula.is_some(),
            CaratulaFusion::Destino => candidato
                .and_then(|i| self.coleccion.albums.get(i))
                .is_some_and(|a| a.caratula.is_some()),
        });
        let destino = candidato.and_then(|i| self.coleccion.albums.get(i).cloned());
        let id = SharedString::from(format!("fusion_{generacion}"));
        let escala = crate::comps::overlays::escala_animacion_modal(
            id.clone(),
            cerrando,
            window,
            cx,
        );
        crate::tema::con_escala_uniforme(escala, || {
        let acento = color(paleta.acento);
        let borde_c = color(borde());
        let panel_alt_c = color(panel_alt());
        let panel_c = color(panel_color());
        let texto_c = color(texto_color());
        let tenue_c = color(texto_tenue());
        let debil = cx.entity().downgrade();
        let debil_cerrar = debil.clone();
        let debil_cancelar = debil.clone();
        let debil_aceptar = debil.clone();

        let cerrar = boton_cerrar_modal(
            "fusion_cerrar",
            cadena(Clave::ComunCerrar),
            &paleta,
            Some(fusion.foco_cerrar.clone()),
            move |_, _, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.cerrar_fusion(cx))
                    .ok();
            },
        );

        let opcion_caratula = |lado: CaratulaFusion,
                               titulo: String,
                               caratula: Option<PathBuf>,
                               disponible: bool,
                               seleccionada: bool,
                               enfocada: bool,
                               foco: FocusHandle,
                               debil: gpui::WeakEntity<Raiz>| {
            let mut tarjeta = div()
                .id(SharedString::from(if lado == CaratulaFusion::Origen {
                    "fusion_caratula_origen"
                } else {
                    "fusion_caratula_destino"
                }))
                .relative()
                .flex()
                .items_center()
                .gap(px(ESPACIO_M))
                .flex_1()
                .min_w(px(0.0))
                .h(px(52.0))
                .px(px(ESPACIO_M))
                .rounded(px(6.0))
                .border_1()
                .border_color(if seleccionada { acento } else { borde_c })
                .bg(if seleccionada { panel_alt_c } else { panel_c })
                .opacity(if disponible { 1.0 } else { 0.45 })
                .track_focus(&foco)
                .tab_stop(disponible)
                .child(portada(caratula.as_ref(), 40.0, panel_alt_c))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(TEXTO_M))
                        .text_color(if disponible { texto_c } else { tenue_c })
                        .child(titulo),
                )
                .child(
                    gpui::svg()
                        .path(if seleccionada {
                            RUTA_ICONO_SELECCIONAR_LLENO
                        } else {
                            RUTA_ICONO_SELECCIONAR
                        })
                        .size(px(ICONO_M))
                        .text_color(if seleccionada { acento } else { tenue_c }),
                );
            if enfocada && disponible {
                tarjeta = tarjeta.child(anillo_foco_pixelado(2.0));
            }
            if disponible {
                tarjeta = tarjeta.on_click(move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| {
                            this.seleccionar_caratula_fusion(lado, cx)
                        })
                        .ok();
                });
            }
            tarjeta
        };

        let titulo_destino = destino
            .as_ref()
            .map(|a| a.titulo.clone())
            .unwrap_or_else(|| cadena(Clave::FusionSinDestino).to_string());
        let caratula_destino = destino.as_ref().and_then(|a| a.caratula.clone());
        let seccion_caratula = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(ESPACIO_S))
            .w_full()
            .px(px(ESPACIO_L))
            .child(
                div()
                    .text_size(px(TEXTO_S))
                    .text_color(tenue_c)
                    .child(cadena(Clave::FusionCaratulaTitulo)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(ESPACIO_S))
                    .w_full()
                    .child(opcion_caratula(
                        CaratulaFusion::Origen,
                        origen.titulo.clone(),
                        origen.caratula.clone(),
                        origen.caratula.is_some(),
                        caratula_sel == Some(CaratulaFusion::Origen),
                        enfocada_origen,
                        fusion.foco_origen.clone(),
                        debil.clone(),
                    ))
                    .child(opcion_caratula(
                        CaratulaFusion::Destino,
                        titulo_destino.clone(),
                        caratula_destino,
                        candidato
                            .and_then(|i| self.coleccion.albums.get(i))
                            .is_some_and(|a| a.caratula.is_some()),
                        caratula_sel == Some(CaratulaFusion::Destino),
                        enfocada_destino,
                        fusion.foco_destino.clone(),
                        debil.clone(),
                    )),
            );

        let campo = div()
            .flex()
            .items_center()
            .gap(px(ESPACIO_S))
            .w_full()
            .h(px(ALTO_CAMPO))
            .px(px(ESPACIO_M))
            .rounded(px(6.0))
            .border_1()
            .border_color(if input.read(cx).focus_handle(cx).is_focused(window) {
                acento
            } else {
                borde_c
            })
            .bg(panel_alt_c)
            .child(
                gpui::svg()
                    .path(RUTA_ICONO_BUSCAR)
                    .size(px(ICONO_M))
                    .text_color(tenue_c),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(campo_texto_sin_marco("fusion_buscar_campo", &input, acento, cx)),
            );

        let mut filas = div()
            .flex()
            .flex_col()
            .gap(px(SEPARACION_FILAS_FUSION))
            .w_full()
            .px(px(ESPACIO_L))
            .pb(px(ESPACIO_L));
        if visibles.is_empty() {
            filas = filas.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .py(px(ESPACIO_L))
                    .text_size(px(TEXTO_M))
                    .text_color(tenue_c)
                    .child(cadena(Clave::FusionSinResultados)),
            );
        } else {
            for (posicion, indice) in visibles.iter().enumerate() {
                let Some(album) = self.coleccion.albums.get(*indice) else {
                    continue;
                };
                let titulo = album.titulo.clone();
                let artista = artista_visible(&album.artista).to_string();
                let seleccionado = candidato == Some(*indice);
                let es_cursor = fusion.lista_activa && fusion.cursor == Some(posicion);
                let debil_fila = debil.clone();
                let indice_click = *indice;
                let mut fila = div()
                    .id(SharedString::from(format!("fusion_album_{indice_click}")))
                    .flex()
                    .items_center()
                    .gap(px(ESPACIO_M))
                    .w_full()
                    .h(px(ALTO_FILA_FUSION))
                    .px(px(ESPACIO_M))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if seleccionado { acento } else { borde_c })
                    .bg(if seleccionado || es_cursor {
                        panel_alt_c
                    } else {
                        panel_c
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(TEXTO_M))
                                    .text_color(texto_c)
                                    .child(titulo),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(TEXTO_S))
                                    .text_color(tenue_c)
                                    .child(artista),
                            ),
                    )
                    .child(
                        gpui::svg()
                            .path(if seleccionado {
                                RUTA_ICONO_SELECCIONAR_LLENO
                            } else {
                                RUTA_ICONO_SELECCIONAR
                            })
                            .size(px(ICONO_M))
                            .text_color(if seleccionado { acento } else { tenue_c }),
                    );
                if es_cursor {
                    fila = fila.child(anillo_foco_pixelado(2.0));
                }
                fila = fila.on_click(move |_, _, cx| {
                    debil_fila
                        .update(cx, |this, cx| {
                            this.seleccionar_album_fusion(indice_click, cx)
                        })
                        .ok();
                });
                filas = filas.child(fila);
            }
        }
        let lista = div()
            .id("fusion_albumes_lista")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&scroll_fusion)
            .track_focus(&fusion.foco_lista)
            .child(filas);

        let cancelar = boton_cancelar(
            "fusion_cancelar",
            cadena(Clave::ComunCancelar),
            Some(fusion.foco_cancelar.clone()),
            move |_, _, cx| {
                debil_cancelar
                    .update(cx, |this, cx| this.cerrar_fusion(cx))
                    .ok();
            },
        );
        let aceptar = boton_primario(
            "fusion_aceptar",
            cadena(Clave::FusionAceptar),
            false,
            &paleta,
            Some(fusion.foco_aceptar.clone()),
            move |_, _, cx| {
                debil_aceptar
                    .update(cx, |this, cx| this.abrir_confirmacion_fusion(cx))
                    .ok();
            },
        )
        .icono(RUTA_ICONO_COMBINAR)
        .deshabilitado(candidato.is_none() || self.fusion_guardando);

        let panel = panel_modal_con_acento(acento)
            .w(px(560.0))
            .max_h(alto_modal(window, 560.0))
            .track_focus(&fusion.foco_panel)
            .child(cabecera_modal(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_S))
                    .min_w(px(0.0))
                    .child(titulo_modal(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(ESPACIO_S))
                            .child(
                                gpui::svg()
                                    .path(RUTA_ICONO_COMBINAR)
                                    .size(px(ICONO_M))
                                    .text_color(acento),
                            )
                            .child(cadena(Clave::FusionTitulo)),
                        acento,
                    ))
                    .child(
                        div()
                            .text_size(px(TEXTO_S))
                            .text_color(tenue_c)
                            .child(cadena(Clave::FusionSubtitulo)),
                    ),
                cerrar,
            ))
            .child(seccion_caratula)
            .child(div().flex_shrink_0().px(px(ESPACIO_L)).py(px(ESPACIO_S)).child(campo))
            .child({
                let fondo = color(panel_color());
                let mut contenedor = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(lista)
                    .child(sombras_scroll_dinamicas_inset(
                        scroll_fusion.clone(),
                        fondo,
                        crate::tema::RECORTE_MODAL,
                    ))
                    .child(RuedaSuave::nueva(
                        SharedString::from(format!("rueda_fusion_{generacion}")),
                        scroll_fusion.clone(),
                    ))
                    .child(BarraScroll::vertical_con_acento(
                        "barra_fusion",
                        scroll_fusion.clone(),
                        acento,
                    ));
                if enfocada_lista {
                    contenedor = contenedor.child(marco_pixelado(acento, 2.0, 2.0));
                }
                contenedor
            })
            .child(acciones_modal().child(cancelar).child(aceptar));
        let fondo = if velo_fijo && !cerrando {
            FondoModal::Fijo
        } else {
            FondoModal::Animado
        };
        let overlay = modal_animado_con_fondo(
            id,
            cerrando,
            fondo,
            panel,
            window,
            cx,
        );
        Some(overlay.into_any_element())
        })
    }
}

