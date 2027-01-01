//! Acciones de dominio del shell GPUI: avisos, importar/exportar, borrado,
//! listas, cola y favoritos en bloque.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{Context, FocusHandle, SharedString};

use crate::coleccion::models::Pista;
use crate::coleccion::{escaner, favoritos, metadata};
use crate::ui::raiz::{MS_GUARDADO, Raiz};
use crate::idioma::{Clave, texto, texto_con};
use crate::letras::cache as cache_letras;
use crate::letras::modelo::Consulta;
use crate::play::cola::Cola;
use crate::sesion::OrigenCola;

const MS_AVISO_CORTO: u64 = 3000;
const MS_AVISO_LARGO: u64 = 5000;
/// Ancho estimado a partir del cual el aviso dura 5 s en vez de 3 s.
const ANCHO_AVISO_LARGO: f32 = 260.0;

static TURNO_LISTAS: AtomicU64 = AtomicU64::new(0);
static CERROJO_LISTAS: Mutex<()> = Mutex::new(());
static TURNO_FAVORITOS: AtomicU64 = AtomicU64::new(0);
static CERROJO_FAVORITOS: Mutex<()> = Mutex::new(());

pub(super) fn reservar_turno_listas() -> u64 {
    TURNO_LISTAS.fetch_add(1, Ordering::SeqCst) + 1
}

/// Serializa las escrituras de listas y descarta una instantánea vieja si ya
/// hay otra más reciente esperando el cerrojo.
pub(super) fn escribir_listas_ultimo(
    turno: u64,
    listas: crate::coleccion::listas::Listas,
) -> anyhow::Result<()> {
    let _guarda = CERROJO_LISTAS
        .lock()
        .unwrap_or_else(|envenenado| envenenado.into_inner());
    if TURNO_LISTAS.load(Ordering::SeqCst) != turno {
        return Ok(());
    }
    listas.guardar()
}

pub(super) fn reservar_turno_favoritos() -> u64 {
    TURNO_FAVORITOS.fetch_add(1, Ordering::SeqCst) + 1
}

pub(super) fn escribir_favoritos_ultimo(
    turno: u64,
    datos: favoritos::Favoritos,
) -> anyhow::Result<()> {
    let _guarda = CERROJO_FAVORITOS
        .lock()
        .unwrap_or_else(|envenenado| envenenado.into_inner());
    if TURNO_FAVORITOS.load(Ordering::SeqCst) != turno {
        return Ok(());
    }
    datos.guardar()
}

/// Datos de una fusión de álbumes en el shell GPUI.
#[derive(Debug, Clone)]
pub(super) struct DatosFusion {
    pub origen: Vec<PathBuf>,
    pub destino: Vec<PathBuf>,
    pub album: String,
    pub album_artista: String,
    pub escribir_artista_destino: bool,
    /// `Some(true)` = carátula del origen, `Some(false)` = la del destino.
    pub caratula: Option<bool>,
}

#[derive(Debug, Clone)]
pub(super) enum AccionConfirmacion {
    BorrarArchivos(Vec<PathBuf>),
    BorrarLista(u64),
    FusionarAlbumes(DatosFusion),
}

#[derive(Debug, Clone)]
pub(super) struct DialogoEliminar {
    pub titulo: SharedString,
    pub descripcion: SharedString,
    pub extra: Option<SharedString>,
    pub cancelar: SharedString,
    pub confirmar: SharedString,
    pub destructivo: bool,
    /// Casilla «borrar definitivamente» (borrado de archivos); apagada al abrir.
    pub permanente: bool,
    pub accion: AccionConfirmacion,
    pub foco_cancelar: FocusHandle,
    pub foco_confirmar: FocusHandle,
    pub foco_checkbox: FocusHandle,
    pub foco_cerrar: FocusHandle,
    pub foco_inicial_pendiente: bool,
    /// Animación de salida en curso: `Esc`/clic ignoran nuevas acciones.
    pub cerrando: bool,
    /// Generación de la animación de entrada/salida.
    pub generacion: u64,
}

impl Raiz {
    /// Enciende el modo teclado y avisa solo al entrar (idempotente).
    pub(super) fn activar_modo_teclado(&mut self, cx: &mut Context<Self>) {
        crate::comps::foco::marcar_teclado();
        if !self.modo_teclado {
            self.modo_teclado = true;
            self.mostrar_aviso(texto(Clave::AvisoModoTeclado), false, cx);
        }
    }

    pub(super) fn mostrar_aviso(
        &mut self,
        mensaje: impl Into<SharedString>,
        error: bool,
        cx: &mut Context<Self>,
    ) {
        let mensaje = mensaje.into();
        self.aviso = Some(mensaje.clone());
        self.aviso_error = error;
        self.aviso_generacion = self.aviso_generacion.wrapping_add(1);
        let generacion = self.aviso_generacion;
        let duracion = if error {
            MS_AVISO_CORTO
        } else {
            let ancho = mensaje.chars().count() as f32 * crate::tema::ANCHO_CARACTER_AVISO;
            if ancho > ANCHO_AVISO_LARGO {
                MS_AVISO_LARGO
            } else {
                MS_AVISO_CORTO
            }
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(duracion))
                .await;
            this.update(cx, |this, cx| {
                if this.aviso_generacion == generacion {
                    this.aviso = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Avisos flotantes de acción y escaneo en segundo plano para la raíz
    /// principal o la vista inmersiva (se montan una sola vez por marco).
    pub(super) fn render_avisos(
        &self,
        paleta: crate::paleta_album::PaletaAlbum,
        debil: gpui::WeakEntity<Raiz>,
    ) -> Vec<gpui::AnyElement> {
        let mut avisos = Vec::new();
        if let Some(aviso) = self.aviso.clone() {
            let debil_aviso = debil.clone();
            avisos.push(
                crate::comps::interaccion::Aviso::nuevo(aviso, self.aviso_generacion)
                    .error(self.aviso_error)
                    .apilado(self.escaneo_segundo_plano)
                    .acento(crate::ui::tema::color(paleta.acento))
                    .on_click(move |_, _, cx| {
                        debil_aviso
                            .update(cx, |this, cx| {
                                this.aviso = None;
                                cx.notify();
                            })
                            .ok();
                    })
                    .into_any_element(),
            );
        }
        if self.escaneo_segundo_plano {
            avisos.push(
                crate::comps::interaccion::AvisoEscaneo::nuevo(
                    texto(Clave::ComunEscaneandoCambios),
                    self.generacion_escaneo,
                )
                .acento(crate::ui::tema::color(paleta.acento))
                .into_any_element(),
            );
        }
        if self.estado == crate::ui::raiz::EstadoCarga::Escaneando
            && self.coleccion.total_pistas > 0
        {
            avisos.push(
                crate::comps::interaccion::AvisoEscaneo::nuevo(
                    self.texto_escaneo(),
                    self.generacion_escaneo,
                )
                .acento(crate::ui::tema::color(paleta.acento))
                .into_any_element(),
            );
        }
        avisos
    }

    pub(super) fn guardar_favoritos(&mut self, cx: &mut Context<Self>) -> bool {
        self.favoritos_sucios = true;
        if !self.guardado_favoritos_programado {
            self.guardado_favoritos_programado = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(MS_GUARDADO))
                    .await;
                let Some((copia, version, turno)) = this
                    .update(cx, |this, _cx| {
                        if !this.favoritos_sucios {
                            this.guardado_favoritos_programado = false;
                            return None;
                        }
                        let turno = reservar_turno_favoritos();
                        Some((this.favoritos.clone(), this.favoritos.version(), turno))
                    })
                    .ok()
                    .flatten()
                else {
                    return;
                };
                let resultado = cx
                    .background_spawn(async move {
                        escribir_favoritos_ultimo(turno, copia)
                    })
                    .await;
                this.update(cx, |this, cx| {
                    this.guardado_favoritos_programado = false;
                    match resultado {
                        Ok(()) => {
                            if this.favoritos.version() == version {
                                this.favoritos_sucios = false;
                            }
                            if this.favoritos_sucios {
                                this.guardar_favoritos(cx);
                            }
                        }
                        Err(error) => {
                            let aviso = texto_con(
                                Clave::AvisoGuardadoError,
                                &[("{error}", &format!("{error:#}"))],
                            );
                            this.mostrar_aviso(aviso, true, cx);
                        }
                    }
                })
                .ok();
            })
            .detach();
        }
        true
    }

    pub(super) fn guardar_favoritos_albumes(&mut self, cx: &mut Context<Self>) -> bool {
        match self.favoritos_albumes.guardar() {
            Ok(()) => true,
            Err(error) => {
                let aviso = texto_con(
                    Clave::AvisoGuardadoError,
                    &[("{error}", &format!("{error:#}"))],
                );
                self.mostrar_aviso(aviso, true, cx);
                false
            }
        }
    }

    /// Añade o quita un álbum de «Álbumes favoritos» desde el botón +/−.
    pub(super) fn alternar_favorito_album(
        &mut self,
        album_indice: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(album) = self.coleccion.albums.get(album_indice) else {
            return;
        };
        let posicion = self
            .favoritos_albumes
            .entradas()
            .iter()
            .position(|entrada| {
                crate::coleccion::favoritos_albumes::resolver_indice(
                    entrada,
                    &self.coleccion.albums,
                ) == Some(album_indice)
            });
        let anadido = posicion.is_none();
        let cambiado = match posicion {
            Some(posicion) => self.favoritos_albumes.quitar(posicion),
            None => {
                let destino = self.favoritos_albumes.len();
                self.favoritos_albumes
                    .fijar(album, &self.coleccion.albums, destino)
            }
        };
        if cambiado {
            self.guardar_favoritos_albumes(cx);
            let aviso = if anadido {
                texto(Clave::AvisoAnadidoFavoritos)
            } else {
                texto(Clave::AvisoQuitadoFavoritos)
            };
            self.mostrar_aviso(aviso, false, cx);
        }
        self.album_foco_accion = None;
        cx.notify();
    }

    pub(super) fn guardar_listas(&mut self, cx: &mut Context<Self>) -> bool {
        // La búsqueda cachea las listas; cualquier cambio invalida el resultado.
        self.cache_resultados.borrow_mut().take();
        self.listas_sucias = true;
        if !self.guardado_listas_programado {
            self.guardado_listas_programado = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(MS_GUARDADO))
                    .await;
                let Some((copia, version, turno)) = this
                    .update(cx, |this, _cx| {
                        if !this.listas_sucias {
                            this.guardado_listas_programado = false;
                            return None;
                        }
                        let turno = reservar_turno_listas();
                        Some((this.listas.clone(), this.listas.version(), turno))
                    })
                    .ok()
                    .flatten()
                else {
                    return;
                };
                let resultado = cx
                    .background_spawn(async move { escribir_listas_ultimo(turno, copia) })
                    .await;
                this.update(cx, |this, cx| {
                    this.guardado_listas_programado = false;
                    match resultado {
                        Ok(()) => {
                            if this.listas.version() == version {
                                this.listas_sucias = false;
                            }
                            if this.listas_sucias {
                                this.guardar_listas(cx);
                            }
                        }
                        Err(error) => {
                            let aviso = texto_con(
                                Clave::AvisoGuardadoError,
                                &[("{error}", &format!("{error:#}"))],
                            );
                            this.mostrar_aviso(aviso, true, cx);
                        }
                    }
                })
                .ok();
            })
            .detach();
        }
        true
    }

    pub(super) fn alternar_favorito(&mut self, ruta: &std::path::Path, cx: &mut Context<Self>) {
        self.favoritos.alternar(ruta);
        self.guardar_favoritos(cx);
        cx.notify();
    }

    pub(super) fn aplicar_favoritos_seleccion(
        &mut self,
        rutas: &[PathBuf],
        quitar: bool,
        cx: &mut Context<Self>,
    ) {
        if quitar {
            for ruta in rutas {
                self.favoritos.quitar(ruta);
            }
            if self.guardar_favoritos(cx) {
                self.mostrar_aviso(texto(Clave::AvisoQuitadoFavoritos), false, cx);
            }
        } else {
            let anadidas = self.favoritos.importar(rutas);
            if anadidas > 0 && self.guardar_favoritos(cx) {
                let aviso = if anadidas == 1 {
                    texto(Clave::AvisoAnadidoFavoritos).to_string()
                } else {
                    texto_con(
                        Clave::AvisoImportadoFavoritos,
                        &[("{cantidad}", &anadidas.to_string())],
                    )
                };
                self.mostrar_aviso(aviso, false, cx);
            }
        }
        self.seleccion_lista = None;
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Favoritos: exportar / importar M3U8
    // -----------------------------------------------------------------

    pub(super) fn exportar_favoritos(&mut self, cx: &mut Context<Self>) {
        let pistas: Vec<Pista> = (*self.favoritos_ordenados(false)).clone();
        if pistas.is_empty() || self.eligiendo_archivo {
            return;
        }
        let carpeta = self.ajustes.carpeta_musica.clone();
        let dueno = self.dueno_dialogos();
        self.eligiendo_archivo = true;
        cx.spawn(async move |this, cx| {
            let destino = cx
                .background_spawn(async move {
                    crate::utils::guardar::elegir_ruta_guardado(
                        "Retroly-favoritos.m3u8",
                        &carpeta,
                        dueno,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                this.eligiendo_archivo = false;
                cx.notify();
            })
            .ok();
            let Some(destino) = destino else {
                return;
            };
            let resultado = cx
                .background_spawn(async move {
                    favoritos::exportar_m3u8(&destino, &pistas)
                })
                .await;
            if let Err(error) = resultado {
                let aviso = texto_con(
                    Clave::AvisoExportarError,
                    &[("{error}", &format!("{error:#}"))],
                );
                this.update(cx, |this, cx| this.mostrar_aviso(aviso, true, cx))
                    .ok();
            }
        })
        .detach();
    }

    pub(super) fn importar_favoritos(&mut self, cx: &mut Context<Self>) {
        if self.eligiendo_archivo {
            return;
        }
        let carpeta = self.ajustes.carpeta_musica.clone();
        let dueno = self.dueno_dialogos();
        self.eligiendo_archivo = true;
        cx.spawn(async move |this, cx| {
            let seleccion = cx
                .background_spawn(async move {
                    crate::utils::seleccionar::elegir_listas(&carpeta, true, dueno)
                })
                .await;
            this.update(cx, |this, cx| {
                this.eligiendo_archivo = false;
                cx.notify();
            })
            .ok();
            if seleccion.is_empty() {
                return;
            }
            let (rutas, leidas) = cx
                .background_spawn(async move {
                    let mut rutas = Vec::new();
                    let mut leidas = 0usize;
                    for archivo in &seleccion {
                        match favoritos::leer_m3u8(archivo) {
                            Ok(nuevas) => {
                                leidas += 1;
                                rutas.extend(nuevas);
                            }
                            Err(error) => crate::utils::diagnostico::anotar(&format!(
                                "importar favoritos: no se pudo leer {}: {error}",
                                archivo.display()
                            )),
                        }
                    }
                    (rutas, leidas)
                })
                .await;
            this.update(cx, |this, cx| {
                if leidas == 0 {
                    this.mostrar_aviso(texto(Clave::AvisoImportarError), true, cx);
                    cx.notify();
                    return;
                }
                let anadidas = this.favoritos.importar(&rutas);
                if anadidas == 0 {
                    this.mostrar_aviso(texto(Clave::AvisoImportadoSinCambios), false, cx);
                } else if this.guardar_favoritos(cx) {
                    let aviso = texto_con(
                        Clave::AvisoImportadoFavoritos,
                        &[("{cantidad}", &anadidas.to_string())],
                    );
                    this.mostrar_aviso(aviso, false, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // -----------------------------------------------------------------
    // Lista propia: añadir / quitar
    // -----------------------------------------------------------------

    pub(super) fn anadir_a_lista_muchas(
        &mut self,
        id: u64,
        rutas: &[PathBuf],
        cx: &mut Context<Self>,
    ) {
        let nombre = self
            .listas
            .obtener(id)
            .map(|lista| lista.nombre.clone())
            .unwrap_or_default();
        match self.listas.anadir_muchas(id, rutas) {
            Some(anadidas) if anadidas > 0 => {
                if self.guardar_listas(cx) {
                    let aviso = if anadidas > 1 {
                        texto_con(
                            Clave::AvisoImportadoLista,
                            &[
                                ("{cantidad}", &anadidas.to_string()),
                                ("{nombre}", &nombre),
                            ],
                        )
                    } else {
                        texto_con(Clave::AvisoAnadidoLista, &[("{nombre}", &nombre)])
                    };
                    self.mostrar_aviso(aviso, false, cx);
                }
            }
            Some(_) => self.mostrar_aviso(texto(Clave::AvisoYaEnLista), false, cx),
            None => {}
        }
        cx.notify();
    }

    pub(super) fn quitar_de_lista_muchas(
        &mut self,
        id: u64,
        rutas: &[PathBuf],
        cx: &mut Context<Self>,
    ) {
        if self.listas.quitar_muchas(id, rutas) > 0 {
            if self.guardar_listas(cx) {
                self.mostrar_aviso(texto(Clave::AvisoQuitadoLista), false, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn reordenar_lista(
        &mut self,
        id: u64,
        desde: usize,
        hacia: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.listas.mover(id, desde, hacia) {
            return false;
        }
        self.guardar_listas(cx);
        cx.notify();
        true
    }

    /// Pistas válidas de una lista en su orden manual.
    pub(super) fn pistas_de_lista(&self, id: u64) -> Vec<Pista> {
        self.lista_resuelta(id)
            .entradas
            .iter()
            .map(|(_, pista)| pista.clone())
            .collect()
    }

    pub(super) fn reproducir_lista(
        &mut self,
        id: u64,
        aleatorio: bool,
        cx: &mut Context<Self>,
    ) {
        self.salir_cola_temporal();
        let pistas = self.pistas_de_lista(id);
        if pistas.is_empty() {
            return;
        }
        self.origen_cola = OrigenCola::Lista(id);
        self.cola = if aleatorio {
            Cola::aleatoria(pistas)
        } else {
            Cola::nueva(pistas)
        };
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn exportar_lista(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.eligiendo_archivo {
            return;
        }
        let pistas = self.pistas_de_lista(id);
        let nombre = self
            .listas
            .obtener(id)
            .map(|lista| lista.nombre.clone())
            .unwrap_or_default();
        let archivo = format!(
            "{}.m3u8",
            crate::coleccion::listas::nombre_archivo(&nombre)
        );
        let carpeta = self.ajustes.carpeta_musica.clone();
        let dueno = self.dueno_dialogos();
        self.eligiendo_archivo = true;
        cx.spawn(async move |this, cx| {
            let destino = cx
                .background_spawn(async move {
                    crate::utils::guardar::elegir_ruta_guardado(&archivo, &carpeta, dueno)
                })
                .await;
            this.update(cx, |this, cx| {
                this.eligiendo_archivo = false;
                cx.notify();
            })
            .ok();
            let Some(destino) = destino else {
                return;
            };
            let resultado = cx
                .background_spawn(async move { favoritos::exportar_m3u8(&destino, &pistas) })
                .await;
            if let Err(error) = resultado {
                let aviso = texto_con(
                    Clave::AvisoExportarError,
                    &[("{error}", &format!("{error:#}"))],
                );
                this.update(cx, |this, cx| this.mostrar_aviso(aviso, true, cx))
                    .ok();
            }
        })
        .detach();
    }

    pub(super) fn importar_listas(&mut self, cx: &mut Context<Self>) {
        if self.eligiendo_archivo {
            return;
        }
        let carpeta = self.ajustes.carpeta_musica.clone();
        let dueno = self.dueno_dialogos();
        self.eligiendo_archivo = true;
        cx.spawn(async move |this, cx| {
            let seleccion = cx
                .background_spawn(async move {
                    crate::utils::seleccionar::elegir_listas(&carpeta, true, dueno)
                })
                .await;
            this.update(cx, |this, cx| {
                this.eligiendo_archivo = false;
                cx.notify();
            })
            .ok();
            if seleccion.is_empty() {
                return;
            }
            let (leidas, archivos): (Vec<(String, Vec<PathBuf>)>, usize) = cx
                .background_spawn(async move {
                    let mut leidas = Vec::new();
                    let mut archivos = 0usize;
                    for archivo in &seleccion {
                        match favoritos::leer_m3u8(archivo) {
                            Ok(rutas) => {
                                archivos += 1;
                                if rutas.is_empty() {
                                    continue;
                                }
                                let nombre = archivo
                                    .file_stem()
                                    .map(|n| n.to_string_lossy().trim().to_string())
                                    .filter(|n| !n.is_empty())
                                    .unwrap_or_else(|| texto(Clave::CategoriaListas).to_string());
                                leidas.push((nombre, rutas));
                            }
                            Err(error) => crate::utils::diagnostico::anotar(&format!(
                                "importar listas: no se pudo leer {}: {error}",
                                archivo.display()
                            )),
                        }
                    }
                    (leidas, archivos)
                })
                .await;
            this.update(cx, |this, cx| {
                if archivos == 0 {
                    this.mostrar_aviso(texto(Clave::AvisoImportarError), true, cx);
                    cx.notify();
                    return;
                }
                let mut importadas: Vec<u64> = Vec::new();
                for (nombre, rutas) in &leidas {
                    let (id, anadidas, _) = this.listas.importar_nombrada(nombre, rutas);
                    if anadidas > 0 && !importadas.contains(&id) {
                        importadas.push(id);
                    }
                }
                let total = importadas.len();
                if total == 0 {
                    this.mostrar_aviso(texto(Clave::AvisoImportadoSinCambios), false, cx);
                } else if this.guardar_listas(cx) {
                    let aviso = texto_con(
                        Clave::AvisoListasImportadas,
                        &[("{cantidad}", &total.to_string())],
                    );
                    this.mostrar_aviso(aviso, false, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn importar_a_lista(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.eligiendo_archivo {
            return;
        }
        let carpeta = self.ajustes.carpeta_musica.clone();
        let dueno = self.dueno_dialogos();
        self.eligiendo_archivo = true;
        cx.spawn(async move |this, cx| {
            let seleccion = cx
                .background_spawn(async move {
                    crate::utils::seleccionar::elegir_listas(&carpeta, false, dueno)
                })
                .await;
            this.update(cx, |this, cx| {
                this.eligiendo_archivo = false;
                cx.notify();
            })
            .ok();
            let Some(archivo) = seleccion.into_iter().next() else {
                return;
            };
            let rutas = cx
                .background_spawn(async move { favoritos::leer_m3u8(&archivo) })
                .await;
            this.update(cx, |this, cx| {
                let rutas = match rutas {
                    Ok(rutas) => rutas,
                    Err(_) => {
                        this.mostrar_aviso(texto(Clave::AvisoImportarError), true, cx);
                        cx.notify();
                        return;
                    }
                };
                let nombre = this
                    .listas
                    .obtener(id)
                    .map(|lista| lista.nombre.clone())
                    .unwrap_or_default();
                let anadidas = this.listas.anadir_muchas(id, &rutas).unwrap_or(0);
                if anadidas == 0 {
                    this.mostrar_aviso(texto(Clave::AvisoImportadoSinCambios), false, cx);
                } else if this.guardar_listas(cx) {
                    let aviso = texto_con(
                        Clave::AvisoImportadoLista,
                        &[
                            ("{cantidad}", &anadidas.to_string()),
                            ("{nombre}", &nombre),
                        ],
                    );
                    this.mostrar_aviso(aviso, false, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn confirmacion(
        &mut self,
        mut dialogo: DialogoEliminar,
    ) -> DialogoEliminar {
        self.generacion_confirmacion = self.generacion_confirmacion.wrapping_add(1);
        dialogo.generacion = self.generacion_confirmacion;
        dialogo
    }

    pub(super) fn abrir_confirmacion_borrar_lista(
        &mut self,
        id: u64,
        cx: &mut Context<Self>,
    ) {
        if self.dialogo_eliminar.is_some() {
            return;
        }
        let nombre = self
            .listas
            .obtener(id)
            .map(|lista| lista.nombre.clone())
            .unwrap_or_default();
        self.dialogo_eliminar = Some(self.confirmacion(DialogoEliminar {
            titulo: texto(Clave::ListaConfirmarBorrar).into(),
            descripcion: texto_con(
                Clave::ListaConfirmarBorrarDetalle,
                &[("{nombre}", &nombre)],
            )
            .into(),
            extra: None,
            cancelar: texto(Clave::ComunNo).into(),
            destructivo: true,
            permanente: false,
            confirmar: texto(Clave::ConfirmarSiBorrar).into(),
            accion: AccionConfirmacion::BorrarLista(id),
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

    pub(super) fn borrar_lista(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.listas.borrar(id) {
            let guardado = self.guardar_listas(cx);
            if matches!(&self.vista, crate::ui::raiz::Vista::Lista(actual) if *actual == id)
            {
                self.vista = crate::ui::raiz::Vista::Principal;
                self.reiniciar_scroll_categorias_sin_memoria();
                self.fila_hover = None;
                self.portada_album_hover = false;
                self.salida_atras = false;
                self.sincronizar_busqueda_con_vista(cx);
            }
            if guardado {
                self.mostrar_aviso(texto(Clave::AvisoListaBorrada), false, cx);
            }
        }
        cx.notify();
    }

    /// Aplica la carátula elegida en el formulario de lista.
    pub(super) fn aplicar_caratula_lista(
        &mut self,
        id: u64,
        cambio: Option<Option<PathBuf>>,
        cx: &mut Context<Self>,
    ) -> bool {
        match cambio {
            Some(Some(ruta)) => match crate::coleccion::listas::guardar_caratula(&ruta) {
                Ok(nombre) => {
                    self.listas.fijar_caratula(id, Some(nombre));
                    true
                }
                Err(_) => {
                    self.mostrar_aviso(texto(Clave::AvisoImagenInvalida), true, cx);
                    false
                }
            },
            Some(None) => {
                self.listas.fijar_caratula(id, None);
                true
            }
            None => true,
        }
    }

    /// Archivos M3U8 con favoritos y listas para respaldar antes de un reseteo.
    pub(super) fn respaldos_de_favoritos_y_listas(&self) -> Vec<(String, Vec<PathBuf>)> {
        let mut archivos = Vec::new();
        let mut usados = std::collections::HashSet::new();
        let favoritos_rutas = self.favoritos.rutas().to_vec();
        if !favoritos_rutas.is_empty() {
            let nombre = format!(
                "favoritos_retroly_{}.m3u8",
                crate::utils::formatear::marca_tiempo_archivo()
            );
            usados.insert(nombre.clone());
            archivos.push((nombre, favoritos_rutas));
        }
        for lista in &self.listas.listas {
            if lista.pistas.is_empty() {
                continue;
            }
            let base = crate::coleccion::listas::nombre_archivo(&lista.nombre);
            let mut nombre = format!("{base}.m3u8");
            let mut sufijo = 2;
            while !usados.insert(nombre.clone()) {
                nombre = format!("{base}_{sufijo}.m3u8");
                sufijo += 1;
            }
            archivos.push((nombre, lista.pistas.clone()));
        }
        archivos
    }

    /// Aplica el resultado de una escritura de metadatos de álbum o fusión.
    pub(super) fn aplicar_pistas_releidas(
        &mut self,
        leidas: Vec<(Pista, Option<crate::coleccion::models::HuellaArchivo>)>,
        cx: &mut Context<Self>,
    ) {
        let mut pistas = self.pistas_planas();
        for (pista, huella) in leidas {
            if pista.album_artista_tag.trim().is_empty() {
                let album_anterior = pistas
                    .iter()
                    .find(|actual| actual.ruta == pista.ruta && actual.album == pista.album)
                    .map(|actual| actual.album.clone());
                if let Some(album) = album_anterior {
                    for otra in &mut pistas {
                        if otra.album == album {
                            otra.album_artista.clear();
                            otra.album_artista_tag.clear();
                        }
                    }
                }
            }
            self.cola.actualizar_pista(&pista);
            match huella {
                Some(huella) => {
                    Arc::make_mut(&mut self.huellas).insert(pista.ruta.clone(), huella);
                }
                None => {
                    Arc::make_mut(&mut self.huellas).remove(&pista.ruta);
                }
            }
            if let Some(actual) = pistas.iter_mut().find(|actual| actual.ruta == pista.ruta) {
                *actual = pista;
            } else {
                pistas.push(pista);
            }
        }
        self.reconstruir_coleccion(pistas, cx);
        self.sincronizar_sistemas();
    }

    pub(super) fn fusionar_albumes(
        &mut self,
        datos: DatosFusion,
        cx: &mut Context<Self>,
    ) {
        if self.fusion_guardando {
            return;
        }
        if self.cola.actual().is_some_and(|pista| {
            datos.origen.contains(&pista.ruta)
                || ((datos.escribir_artista_destino || datos.caratula.is_some())
                    && datos.destino.contains(&pista.ruta))
        }) {
            self.detener_audio_conservando_cola(cx);
        }
        self.fusion_guardando = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let para_trabajo = datos.clone();
            let resultado = cx
                .background_spawn(async move {
                    let DatosFusion {
                        origen,
                        destino,
                        album,
                        album_artista,
                        escribir_artista_destino,
                        caratula,
                    } = para_trabajo;
                    let necesita_destino = escribir_artista_destino || caratula.is_some();
                    let caratula_elegida = match caratula {
                        Some(true) => metadata::leer_caratula(&origen),
                        Some(false) => metadata::leer_caratula(&destino),
                        None => None,
                    };
                    let artista_destino =
                        escribir_artista_destino.then(|| album_artista.clone());
                    let metadatos = metadata::MetadatosFusion {
                        album,
                        album_artista,
                        caratula: caratula_elegida,
                    };
                    let mut leidas = Vec::new();
                    let mut fallidas = 0usize;
                    if caratula.is_some() && metadatos.caratula.is_none() {
                        fallidas += 1;
                    }
                    for ruta in &origen {
                        match metadata::escribir_metadatos_fusion(ruta, &metadatos) {
                            Ok(()) => {
                                let pista = metadata::leer_pista(ruta);
                                let huella = crate::coleccion::models::HuellaArchivo::leer(ruta);
                                leidas.push((pista, huella));
                            }
                            Err(_) => fallidas += 1,
                        }
                    }
                    if necesita_destino {
                        for ruta in &destino {
                            match metadata::escribir_metadatos_fusion_destino(
                                ruta,
                                artista_destino.as_deref(),
                                metadatos.caratula.as_ref(),
                            ) {
                                Ok(true) => {
                                    let pista = metadata::leer_pista(ruta);
                                    let huella =
                                        crate::coleccion::models::HuellaArchivo::leer(ruta);
                                    leidas.push((pista, huella));
                                }
                                Ok(false) => {}
                                Err(_) => fallidas += 1,
                            }
                        }
                    }
                    (leidas, fallidas)
                })
                .await;
            this.update(cx, |app, cx| {
                app.finalizar_fusion(resultado, datos, cx);
            })
            .ok();
        })
        .detach();
    }

    fn finalizar_fusion(
        &mut self,
        resultado: (
            Vec<(Pista, Option<crate::coleccion::models::HuellaArchivo>)>,
            usize,
        ),
        datos: DatosFusion,
        cx: &mut Context<Self>,
    ) {
        let (leidas, fallidas) = resultado;
        self.aplicar_pistas_releidas(leidas, cx);
        let rutas_destino: std::collections::HashSet<PathBuf> =
            datos.destino.iter().cloned().collect();
        if let Some(indice) = self.coleccion.albums.iter().position(|album| {
            album
                .pistas
                .iter()
                .any(|pista| rutas_destino.contains(&pista.ruta))
        }) {
            self.vista = crate::ui::raiz::Vista::Album(indice);
            self.fila_hover = None;
            self.portada_album_hover = false;
            self.salida_atras = false;
            self.transicion_caratula = None;
            self.seleccion_lista = None;
            self.cursor_lista = None;
        }
        self.fusion_guardando = false;
        if fallidas > 0 {
            self.mostrar_aviso(texto(Clave::AvisoFusionError), true, cx);
        } else {
            self.mostrar_aviso(texto(Clave::AvisoFusionHecha), false, cx);
        }
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Cola
    // -----------------------------------------------------------------

    pub(super) fn pistas_por_rutas(&self, rutas: &[PathBuf]) -> Vec<crate::coleccion::models::Pista> {
        let mut pistas = Vec::new();
        for ruta in rutas {
            let Some(pista) = self.pista_por_ruta_ref(ruta) else {
                continue;
            };
            if pistas
                .iter()
                .any(|otra: &crate::coleccion::models::Pista| otra.ruta == pista.ruta)
            {
                continue;
            }
            pistas.push(pista.clone());
        }
        pistas
    }

    pub(super) fn anadir_a_cola(
        &mut self,
        rutas: &[PathBuf],
        tras_actual: bool,
        cx: &mut Context<Self>,
    ) {
        let pistas = self.pistas_por_rutas(rutas);
        if self.cola.anadir(pistas, tras_actual) == 0 {
            return;
        }
        self.guardar_sesion_actual();
        cx.notify();
    }

    pub(super) fn reproducir_en_nueva_cola(&mut self, rutas: &[PathBuf], cx: &mut Context<Self>) {
        let pistas = self.pistas_por_rutas(rutas);
        if pistas.is_empty() {
            return;
        }
        self.salir_cola_temporal();
        self.origen_cola = OrigenCola::Ninguno;
        self.cola = Cola::nueva(pistas);
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn reordenar_cola(&mut self, desde: usize, hacia: usize, cx: &mut Context<Self>) {
        if !self.cola.mover(desde, hacia) {
            return;
        }
        self.guardar_sesion_actual();
        cx.notify();
    }

    pub(super) fn quitar_varias_de_cola(&mut self, rutas: &[PathBuf], cx: &mut Context<Self>) {
        if rutas.is_empty() {
            return;
        }
        let habia_siguiente = self.cola.hay_siguiente();
        let indice_actual = self.cola.indice_actual();
        let mut indices: Vec<usize> = self
            .cola
            .pistas()
            .iter()
            .enumerate()
            .filter(|(_, pista)| rutas.iter().any(|ruta| ruta == &pista.ruta))
            .map(|(indice, _)| indice)
            .collect();
        if indices.is_empty() {
            return;
        }
        let afecta_actual = indice_actual
            .is_some_and(|actual| indices.iter().any(|indice| *indice == actual));
        indices.sort_unstable();
        indices.reverse();
        for indice in indices {
            self.cola.quitar(indice);
        }
        if afecta_actual {
            if habia_siguiente && self.cola.actual().is_some() {
                self.reproducir_cola_actual(cx);
            } else {
                self.detener_audio_conservando_cola(cx);
            }
        }
        if self.cola.pistas().is_empty() {
            self.restauracion_pendiente = None;
        }
        self.guardar_sesion_actual();
        self.mostrar_aviso(texto(Clave::AvisoQuitadoCola), false, cx);
        cx.notify();
    }

    pub(super) fn quitar_de_cola(&mut self, indice: usize, cx: &mut Context<Self>) {
        if indice >= self.cola.pistas().len() {
            return;
        }
        let habia_siguiente = self.cola.hay_siguiente();
        let era_actual = self.cola.quitar(indice);
        if era_actual {
            if habia_siguiente && self.cola.actual().is_some() {
                self.reproducir_cola_actual(cx);
            } else {
                self.detener_audio_conservando_cola(cx);
            }
        }
        if self.cola.pistas().is_empty() {
            self.restauracion_pendiente = None;
        }
        self.guardar_sesion_actual();
        self.mostrar_aviso(texto(Clave::AvisoQuitadoCola), false, cx);
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Borrado a papelera / permanente
    // -----------------------------------------------------------------

    pub(super) fn abrir_confirmacion_papelera(
        &mut self,
        ruta: PathBuf,
        titulo: String,
        cx: &mut Context<Self>,
    ) {
        if self.dialogo_eliminar.is_some() {
            return;
        }
        self.dialogo_eliminar = Some(self.confirmacion(DialogoEliminar {
            titulo: texto(Clave::ConfirmarPapelera).into(),
            descripcion: texto_con(
                Clave::ConfirmarPapeleraDetalle,
                &[("{titulo}", &titulo)],
            )
            .into(),
            extra: None,
            cancelar: texto(Clave::ComunNo).into(),
            destructivo: false,
            permanente: false,
            confirmar: texto(Clave::ConfirmarBorrar).into(),
            accion: AccionConfirmacion::BorrarArchivos(vec![ruta]),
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

    pub(super) fn abrir_confirmacion_papelera_varias(
        &mut self,
        rutas: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if rutas.is_empty() {
            return;
        }
        if rutas.len() == 1 {
            let ruta = rutas[0].clone();
            let titulo = self
                .pista_por_ruta_ref(&ruta)
                .map(|pista| pista.titulo.clone())
                .unwrap_or_else(|| texto(Clave::CancionGenerica).to_string());
            self.abrir_confirmacion_papelera(ruta, titulo, cx);
            return;
        }
        if self.dialogo_eliminar.is_some() {
            return;
        }
        let cantidad = rutas.len().to_string();
        self.dialogo_eliminar = Some(self.confirmacion(DialogoEliminar {
            titulo: texto_con(
                Clave::ConfirmarPapeleraVarias,
                &[("{cantidad}", &cantidad)],
            )
            .into(),
            descripcion: "".into(),
            extra: None,
            cancelar: texto(Clave::ComunNo).into(),
            destructivo: false,
            permanente: false,
            confirmar: texto(Clave::ConfirmarBorrar).into(),
            accion: AccionConfirmacion::BorrarArchivos(rutas),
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

    pub(super) fn abrir_confirmacion_borrar_album(
        &mut self,
        indice_album: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(album) = self.coleccion.albums.get(indice_album) else {
            return;
        };
        let rutas: Vec<PathBuf> = album.pistas.iter().map(|pista| pista.ruta.clone()).collect();
        if rutas.is_empty() || self.dialogo_eliminar.is_some() {
            return;
        }
        let cantidad = crate::utils::formatear::plural(
            rutas.len(),
            Clave::PistaSingular,
            Clave::PistaPlural,
        );
        self.dialogo_eliminar = Some(self.confirmacion(DialogoEliminar {
            titulo: texto(Clave::ConfirmarPapeleraAlbum).into(),
            descripcion: texto_con(
                Clave::ConfirmarPapeleraAlbumDetalle,
                &[("{album}", &album.titulo), ("{cantidad}", &cantidad)],
            )
            .into(),
            extra: None,
            cancelar: texto(Clave::ComunNo).into(),
            destructivo: false,
            permanente: false,
            confirmar: texto(Clave::ConfirmarBorrar).into(),
            accion: AccionConfirmacion::BorrarArchivos(rutas),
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

    pub(super) fn alternar_borrado_permanente(&mut self, cx: &mut Context<Self>) {
        let Some(dialogo) = self.dialogo_eliminar.as_mut() else {
            return;
        };
        if dialogo.cerrando
            || !matches!(&dialogo.accion, AccionConfirmacion::BorrarArchivos(_))
        {
            return;
        }
        dialogo.permanente = !dialogo.permanente;
        dialogo.destructivo = dialogo.permanente;
        cx.notify();
    }

    pub(super) fn cancelar_confirmacion(&mut self, cx: &mut Context<Self>) {
        let Some(dialogo) = self.dialogo_eliminar.as_mut() else {
            return;
        };
        if dialogo.cerrando {
            return;
        }
        dialogo.cerrando = true;
        dialogo.generacion = dialogo.generacion.wrapping_add(1);
        let generacion = dialogo.generacion;
        let espera = crate::comps::overlays::espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this
                    .dialogo_eliminar
                    .as_ref()
                    .is_some_and(|d| d.cerrando && d.generacion == generacion)
                {
                    this.dialogo_eliminar = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn confirmar_confirmacion(&mut self, cx: &mut Context<Self>) {
        let Some(dialogo) = self.dialogo_eliminar.as_mut() else {
            return;
        };
        if dialogo.cerrando {
            return;
        }
        let accion = dialogo.accion.clone();
        let permanente = dialogo.permanente;
        dialogo.cerrando = true;
        dialogo.generacion = dialogo.generacion.wrapping_add(1);
        let generacion = dialogo.generacion;
        let espera = crate::comps::overlays::espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this
                    .dialogo_eliminar
                    .as_ref()
                    .is_some_and(|d| d.cerrando && d.generacion == generacion)
                {
                    this.dialogo_eliminar = None;
                    this.ejecutar_confirmacion(accion, permanente, cx);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn ejecutar_confirmacion(
        &mut self,
        accion: AccionConfirmacion,
        permanente: bool,
        cx: &mut Context<Self>,
    ) {
        match accion {
            AccionConfirmacion::BorrarArchivos(rutas) => {
                if permanente {
                    self.eliminar_varias_permanentemente(rutas, cx);
                } else {
                    self.enviar_varias_a_papelera(rutas, cx);
                }
            }
            AccionConfirmacion::BorrarLista(id) => {
                self.borrar_lista(id, cx);
            }
            AccionConfirmacion::FusionarAlbumes(datos) => {
                self.fusionar_albumes(datos, cx);
            }
        }
    }

    fn enviar_varias_a_papelera(&mut self, rutas: Vec<PathBuf>, cx: &mut Context<Self>) {
        if rutas.is_empty() {
            return;
        }
        if self
            .cola
            .actual()
            .is_some_and(|pista| rutas.iter().any(|ruta| ruta == &pista.ruta))
        {
            self.detener_audio_conservando_cola(cx);
        }
        let originales = rutas.clone();
        cx.spawn(async move |this, cx| {
            let resultado = cx
                .background_spawn(async move {
                    std::thread::spawn(move || {
                        let mut enviadas = Vec::new();
                        let mut fallidas = Vec::new();
                        for ruta in rutas {
                            let borrado = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| trash::delete(&ruta)),
                            );
                            match borrado {
                                Ok(Ok(())) => enviadas.push(ruta),
                                Ok(Err(_)) if !ruta.exists() => enviadas.push(ruta),
                                _ => fallidas.push(ruta),
                            }
                        }
                        (enviadas, fallidas)
                    })
                    .join()
                    .unwrap_or_else(|_| (Vec::new(), originales))
                })
                .await;

            this.update(cx, |app, cx| {
                let (enviadas, fallidas) = resultado;
                if !enviadas.is_empty() {
                    let guardado = app.quitar_canciones_de_la_coleccion(&enviadas, cx);
                    if guardado {
                        let aviso = if enviadas.len() == 1 {
                            texto(Clave::AvisoEnviadaPapelera).to_string()
                        } else {
                            texto_con(
                                Clave::AvisoEnviadasPapelera,
                                &[("{cantidad}", &enviadas.len().to_string())],
                            )
                        };
                        app.mostrar_aviso(aviso, false, cx);
                    }
                }
                app.seleccion_lista = None;
                if !fallidas.is_empty() {
                    let aviso = if fallidas.len() == 1 {
                        texto(Clave::AvisoErrorEliminar).to_string()
                    } else {
                        texto_con(
                            Clave::AvisoErrorEliminarVarias,
                            &[("{cantidad}", &fallidas.len().to_string())],
                        )
                    };
                    app.mostrar_aviso(aviso, true, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn eliminar_varias_permanentemente(&mut self, rutas: Vec<PathBuf>, cx: &mut Context<Self>) {
        if rutas.is_empty() {
            return;
        }
        if self
            .cola
            .actual()
            .is_some_and(|pista| rutas.iter().any(|ruta| ruta == &pista.ruta))
        {
            self.detener_audio_conservando_cola(cx);
        }
        cx.spawn(async move |this, cx| {
            let (eliminadas, fallidas) = cx
                .background_spawn(async move {
                    let mut eliminadas = Vec::new();
                    let mut fallidas = 0usize;
                    for ruta in rutas {
                        match std::fs::remove_file(&ruta) {
                            Ok(()) => eliminadas.push(ruta),
                            Err(_) if !ruta.exists() => eliminadas.push(ruta),
                            Err(_) => fallidas += 1,
                        }
                    }
                    (eliminadas, fallidas)
                })
                .await;
            this.update(cx, |app, cx| {
                if !eliminadas.is_empty() {
                    let guardado = app.quitar_canciones_de_la_coleccion(&eliminadas, cx);
                    if guardado && fallidas == 0 {
                        let aviso = if eliminadas.len() == 1 {
                            texto(Clave::AvisoCancionEliminada).to_string()
                        } else {
                            texto_con(
                                Clave::AvisoEliminadasVarias,
                                &[("{cantidad}", &eliminadas.len().to_string())],
                            )
                        };
                        app.mostrar_aviso(aviso, false, cx);
                    }
                }
                if fallidas > 0 {
                    let aviso = if fallidas == 1 {
                        texto(Clave::AvisoErrorEliminar).to_string()
                    } else {
                        texto_con(
                            Clave::AvisoErrorEliminarVarias,
                            &[("{cantidad}", &fallidas.to_string())],
                        )
                    };
                    app.mostrar_aviso(aviso, true, cx);
                } else if eliminadas.is_empty() {
                    app.mostrar_aviso(texto(Clave::AvisoErrorEliminar), true, cx);
                }
                app.seleccion_lista = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Retira las rutas de favoritos, cola y listas y reconstruye la colección.
    pub(super) fn quitar_canciones_de_la_coleccion(
        &mut self,
        rutas: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> bool {
        if rutas.is_empty() {
            return true;
        }
        let actual_afectada = self
            .cola
            .actual()
            .is_some_and(|pista| rutas.iter().any(|ruta| ruta == &pista.ruta));
        let continuar_con_siguiente = actual_afectada
            && siguiente_que_sobrevive(&self.cola, |pista| {
                !rutas.iter().any(|ruta| ruta == &pista.ruta)
            });

        let mut guardado = true;
        let mut favoritos_cambio = false;
        for ruta in rutas {
            favoritos_cambio |= self.favoritos.quitar(ruta);
        }
        if favoritos_cambio {
            guardado = self.guardar_favoritos(cx);
        }

        let mut cola_cambio = false;
        for ruta in rutas {
            loop {
                let Some(indice) = self
                    .cola
                    .pistas()
                    .iter()
                    .position(|pista| &pista.ruta == ruta)
                else {
                    break;
                };
                let era_actual = self.cola.quitar(indice);
                cola_cambio = true;
                if era_actual {
                    self.detener_audio_conservando_cola(cx);
                }
            }
        }
        if cola_cambio {
            self.guardar_sesion_actual();
        }

        let mut listas_cambio = false;
        for ruta in rutas {
            listas_cambio |= self.listas.quitar_ruta(ruta);
        }
        if listas_cambio {
            guardado &= self.guardar_listas(cx);
        }

        for ruta in rutas {
            Arc::make_mut(&mut self.huellas).remove(ruta);
        }

        let claves: HashSet<String> =
            rutas.iter().map(|r| favoritos::clave_ruta(r)).collect();
        let mut pistas = self.pistas_planas();
        let eliminadas: Vec<Pista> = pistas
            .iter()
            .filter(|pista| claves.contains(&favoritos::clave_ruta(&pista.ruta)))
            .cloned()
            .collect();
        pistas.retain(|pista| !claves.contains(&favoritos::clave_ruta(&pista.ruta)));

        let claves_letras = claves_letras_eliminadas(&eliminadas, &pistas);
        let mut pines_cambiaron = false;
        for clave in &claves_letras {
            cache_letras::olvidar(clave);
            self.letras_memoria.remove(clave);
            pines_cambiaron |= self.pines_letras.eliminar(clave);
            if self.letras_estado.clave.as_deref() == Some(clave.as_str()) {
                self.letras_generacion = self.letras_generacion.wrapping_add(1);
                self.letras_estado = Default::default();
                self.letras_pista = None;
                self.letra_archivo_cache = None;
                self.letras_vista = None;
            }
        }
        if pines_cambiaron {
            if let Err(error) = self.pines_letras.guardar() {
                crate::utils::diagnostico::anotar(&format!(
                    "letras: no se pudo guardar la limpieza de pines: {error:#}"
                ));
            }
        }
        for ruta in caratulas_album_eliminado(&eliminadas, &pistas) {
            if let Err(error) = std::fs::remove_file(&ruta) {
                if error.kind() != std::io::ErrorKind::NotFound {
                    crate::utils::diagnostico::anotar(&format!(
                        "caché de carátula: no se pudo borrar {}: {error}",
                        ruta.display()
                    ));
                }
            }
        }
        if self
            .letra_archivo_cache
            .as_ref()
            .is_some_and(|(ruta, _)| eliminadas.iter().any(|pista| &pista.ruta == ruta))
        {
            self.letra_archivo_cache = None;
            self.letras_vista = None;
        }

        self.reconstruir_coleccion(pistas, cx);
        if self.favoritos_albumes.depurar(&self.coleccion.albums) {
            guardado &= self.guardar_favoritos_albumes(cx);
        }
        self.sincronizar_sistemas();
        if continuar_con_siguiente && self.cola.actual().is_some() {
            self.reproducir_cola_actual(cx);
        }
        self.retener_seleccion_valida();
        guardado
    }

    fn reconstruir_coleccion(
        &mut self,
        pistas: Vec<crate::coleccion::models::Pista>,
        cx: &mut Context<Self>,
    ) {
        let coleccion = escaner::agrupar(pistas);
        self.reemplazar_coleccion(Arc::new(coleccion), cx);
        self.transicion_caratula = None;
        self.guardar_indice(cx);
        cx.notify();
    }

}

/// `true` si tras quitar las pistas excluidas queda una siguiente que suena.
pub(super) fn siguiente_que_sobrevive(
    cola: &Cola,
    sobrevive: impl Fn(&crate::coleccion::models::Pista) -> bool,
) -> bool {
    let Some(actual) = cola.indice_actual() else {
        return false;
    };
    cola.pistas()
        .iter()
        .skip(actual + 1)
        .any(|pista| sobrevive(pista))
}

fn clave_album(pista: &Pista) -> (String, String) {
    (
        pista.album_artista_tag.trim().to_lowercase(),
        pista.album.trim().to_lowercase(),
    )
}

/// Claves de letras en caché que ya no usa ninguna pista restante.
fn claves_letras_eliminadas(eliminadas: &[Pista], restantes: &[Pista]) -> Vec<String> {
    let vigentes: HashSet<String> = restantes
        .iter()
        .map(|pista| cache_letras::clave(&Consulta::desde_pista(pista)))
        .collect();
    let mut claves: Vec<String> = eliminadas
        .iter()
        .map(|pista| cache_letras::clave(&Consulta::desde_pista(pista)))
        .filter(|clave| !vigentes.contains(clave))
        .collect();
    claves.sort();
    claves.dedup();
    claves
}

/// Carátulas en caché que se pueden borrar al desaparecer sus álbumes.
fn caratulas_album_eliminado(eliminadas: &[Pista], restantes: &[Pista]) -> Vec<PathBuf> {
    let albumes_vigentes: HashSet<(String, String)> =
        restantes.iter().map(clave_album).collect();
    let caratulas_vigentes: HashSet<&Path> = restantes
        .iter()
        .flat_map(|pista| [pista.caratula.as_deref(), pista.caratula_grande.as_deref()])
        .flatten()
        .collect();
    let mut borrar = HashSet::new();
    for pista in eliminadas {
        if albumes_vigentes.contains(&clave_album(pista)) {
            continue;
        }
        for ruta in [&pista.caratula, &pista.caratula_grande].into_iter().flatten() {
            if !caratulas_vigentes.contains(ruta.as_path()) {
                borrar.insert(ruta.clone());
            }
        }
    }
    let mut borrar: Vec<PathBuf> = borrar.into_iter().collect();
    borrar.sort();
    borrar
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pista(
        ruta: &str,
        album: &str,
        album_artista: &str,
        caratula: Option<&str>,
    ) -> Pista {
        Pista {
            ruta: PathBuf::from(ruta),
            titulo: "Tema".to_string(),
            artista: "Artista".to_string(),
            album: album.to_string(),
            album_artista: album_artista.to_string(),
            album_artista_tag: album_artista.to_string(),
            numero: 1,
            duracion: Duration::from_secs(180),
            agregado: 0,
            anio: None,
            generos: Vec::new(),
            formato: "FLAC".to_string(),
            tasa: None,
            frecuencia: None,
            caratula: caratula.map(PathBuf::from),
            caratula_grande: None,
            tiene_letra: false,
        }
    }

    #[test]
    fn siguiente_que_sobrevive_salta_las_pistas_borradas() {
        let mut cola = Cola::nueva(vec![
            pista("a.flac", "Album", "Autor", None),
            pista("b.flac", "Album", "Autor", None),
            pista("c.flac", "Album", "Autor", None),
        ]);
        cola.ir_a(0);

        // b borrada, c sigue: hay siguiente.
        assert!(siguiente_que_sobrevive(&cola, |p| {
            p.ruta == PathBuf::from("c.flac")
        }));
        // b y c borradas: no hay siguiente.
        assert!(!siguiente_que_sobrevive(&cola, |p| {
            p.ruta == PathBuf::from("a.flac")
        }));

        cola.ir_a(2);
        assert!(!siguiente_que_sobrevive(&cola, |_| true));
    }

    #[test]
    fn conserva_letras_y_caratulas_compartidas_al_borrar() {
        let eliminada = pista("a.flac", "Album", "Autor", Some("compartida.jpg"));
        let mut restante = eliminada.clone();
        restante.ruta = PathBuf::from("b.flac");
        assert!(claves_letras_eliminadas(&[eliminada.clone()], &[restante.clone()]).is_empty());
        assert!(caratulas_album_eliminado(&[eliminada.clone()], &[restante]).is_empty());

        let mut distinta = eliminada.clone();
        distinta.album = "Otro".to_string();
        distinta.artista = "Otro artista".to_string();
        assert_eq!(claves_letras_eliminadas(&[eliminada.clone()], &[distinta]).len(), 1);
        assert_eq!(
            caratulas_album_eliminado(&[eliminada], &[]),
            vec![PathBuf::from("compartida.jpg")]
        );
    }
}


