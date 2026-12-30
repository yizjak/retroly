//! Lector de letras y modal «Letras encontradas».

use crate::tema::{TEXTO_KARAOKE, TEXTO_KARAOKE_ACTIVO, TEXTO_S, TEXTO_M};
use crate::tema::{ESPACIO_L, ESPACIO_M, ESPACIO_S};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, CursorStyle, Entity, FocusHandle, Focusable, Hsla, IntoElement, Point,
    SharedString, Styled, Window, div, svg,
};
use crate::comps::tokens::{a_diseno, px};
use gpui_base::input::{InputEvent, InputState};

use crate::ajustes::PestanaLetras;
use crate::coleccion::escaner::ARTISTA_DESCONOCIDO;
use crate::coleccion::metadata;
use crate::coleccion::models::Pista;
use crate::comps::campo::{campo_texto, enfocar_al_final, nuevo_estado};
use crate::comps::controles::{BotonPixelado, BotonRetro, ColoresBoton, TamanoBoton};
use crate::comps::interaccion::Marquesina;
use crate::comps::pintura::{anillo_foco_pixelado, silueta_pixelada};
use crate::comps::tokens::{
    ICONO_L, ICONO_S, LADO_BOTON_ICONO_GRANDE, RECORTE_BOTON_GRANDE,
};
use crate::comps::overlays::{
    alto_modal, boton_cerrar_modal, cabecera_modal, espera_animacion_modal, modal_animado,
    panel_modal_con_acento, titulo_modal,
};
use crate::comps::scroll::{
    BarraScroll, RuedaSuave, sombras_scroll_dinamicas_inset,
};
use crate::comps::pintura::marco_pixelado;
use crate::ui::raiz::Raiz;
use crate::ui::reproductor::barra_play::con_tooltip;
use crate::ui::tema::color;
use crate::idioma::{Clave, texto as cadena, texto_con};
use crate::letras::cache as cache_letras;
use crate::letras::lrc;
use crate::letras::modelo::{Consulta, Letra, LineaLetra, ResultadoBusqueda, Sincronia};
use crate::letras::servicio::{self, Respuesta};
use crate::paleta_album::PaletaAlbum;
use crate::recursos::{
    RUTA_ICONO_BAJAR, RUTA_ICONO_BUSCAR_WEB, RUTA_ICONO_ENLACE, RUTA_ICONO_SUBIR,
};
use crate::tema::{FAMILIA_FUENTE, FAMILIA_UI};

const MAX_LETRAS_MEMORIA: usize = 6;
const MAX_BYTES_LETRA_MEMORIA: usize = 200_000;
/// Pausa del seguimiento tras un scroll manual (4 s).
const MS_PAUSA_MANUAL_LETRAS: u64 = 4_000;
/// Líneas que avanza `Página arriba/abajo` en el karaoke.
const LINEAS_POR_PAGINA: usize = 5;
/// Id sintético del resultado con la letra sincronizada incrustada en el archivo.
const ID_LETRA_ARCHIVO: u64 = u64::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum FaseLetras {
    #[default]
    Inactivo,
    Buscando,
    Listo,
    SinResultados,
    SinConexion,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct EstadoLetras {
    pub fase: FaseLetras,
    pub clave: Option<String>,
    pub consulta: Option<Consulta>,
    pub resultados: Vec<ResultadoBusqueda>,
    pub seleccion: Option<ResultadoBusqueda>,
    pub desde_cache: bool,
}

/// Líneas visibles de la pestaña activa, cacheadas para no clonar ni
/// reinterpretar la letra en cada repintado.
#[derive(Clone, PartialEq, Eq)]
enum ClaveVistaLetras {
    Archivo(PathBuf),
    Sincronizadas { generacion: u64, id: Option<u64> },
}

#[derive(Clone)]
pub(crate) struct VistaLetras {
    clave: ClaveVistaLetras,
    pub(crate) lineas: Rc<Vec<LineaLetra>>,
    textos: Rc<Vec<SharedString>>,
    pub(crate) sincronizada: bool,
    pub(crate) letra_id: Option<u64>,
}

impl VistaLetras {
    fn con_lineas(
        clave: ClaveVistaLetras,
        lineas: Vec<LineaLetra>,
        sincronizada: bool,
        letra_id: Option<u64>,
    ) -> Self {
        let textos = Rc::new(
            lineas
                .iter()
                .map(|linea| SharedString::from(linea.texto.clone()))
                .collect(),
        );
        Self {
            clave,
            lineas: Rc::new(lineas),
            textos,
            sincronizada,
            letra_id,
        }
    }

    fn vacia(clave: ClaveVistaLetras) -> Self {
        Self {
            clave,
            lineas: Rc::new(Vec::new()),
            textos: Rc::new(Vec::new()),
            sincronizada: false,
            letra_id: None,
        }
    }
}

/// Estado del modal de elección de letras.
pub(crate) struct ElegirLetra {
    pub input: Entity<InputState>,
    pub seleccion: Option<u64>,
    pub lista_activa: bool,
    pub cursor: Option<usize>,
    pub bounds_resultados: Rc<RefCell<Vec<gpui::Bounds<gpui::Pixels>>>>,
    pub foco_panel: FocusHandle,
    pub foco_cerrar: FocusHandle,
    pub foco_buscar: FocusHandle,
    pub foco_lista: FocusHandle,
    pub scroll: gpui::ScrollHandle,
    pub cerrando: bool,
    pub generacion: u64,
    pub _sub: gpui::Subscription,
}

/// Consulta inicial con los metadatos reales de la pista, sin repetidos.
pub(crate) fn consulta_sugerida(pista: &Pista) -> String {
    let mut partes: Vec<&str> = Vec::new();
    for valor in [pista.artista.as_str(), pista.titulo.as_str(), pista.album.as_str()] {
        let valor = valor.trim();
        if valor.is_empty() || valor == ARTISTA_DESCONOCIDO {
            continue;
        }
        if !partes.iter().any(|parte| *parte == valor) {
            partes.push(valor);
        }
    }
    partes.join(" ")
}

/// Índice de la línea activa para un tiempo dado (la última que ya empezó).
pub(crate) fn indice_linea_activa(lineas: &[LineaLetra], tiempo_ms: u64) -> Option<usize> {
    let mut activa = None;
    for (indice, linea) in lineas.iter().enumerate() {
        if linea.inicio_ms <= tiempo_ms {
            activa = Some(indice);
        } else {
            break;
        }
    }
    activa
}

/// Mueve el cursor de líneas del karaoke con los límites de la lista.
///
/// `None` cuando la tecla no mueve el cursor (incluida una lista vacía).
fn mover_cursor_letras(actual: usize, total: usize, clave: &str) -> Option<usize> {
    if total == 0 {
        return None;
    }
    let actual = actual.min(total - 1);
    match clave {
        "up" | "left" => Some(actual.saturating_sub(1)),
        "down" | "right" => Some((actual + 1).min(total - 1)),
        "pageup" => Some(actual.saturating_sub(LINEAS_POR_PAGINA)),
        "pagedown" => Some((actual + LINEAS_POR_PAGINA).min(total - 1)),
        "home" => Some(0),
        "end" => Some(total - 1),
        _ => None,
    }
}

/// Hasta dos líneas visibles de un resultado para la vista previa.
fn vista_previa(resultado: &ResultadoBusqueda) -> Vec<String> {
    resultado
        .letra
        .lineas
        .iter()
        .filter(|linea| !linea.instrumental && !linea.texto.trim().is_empty())
        .map(|linea| linea.texto.clone())
        .take(2)
        .collect()
}

/// Interpreta la letra incrustada como LRC si tiene marcas de tiempo.
fn lineas_de_texto(texto: &str) -> (Vec<LineaLetra>, bool) {
    if lrc::tiene_tiempos(texto) {
        let lineas = lrc::analizar(texto);
        if !lineas.is_empty() {
            return (lineas, true);
        }
    }
    (lrc::analizar_plana(texto), false)
}

/// Resultado normalizado de la letra sincronizada incrustada en la pista.
fn resultado_archivo(pista: &Pista, texto: &str) -> Option<ResultadoBusqueda> {
    let (lineas, sincronizada) = lineas_de_texto(texto);
    if !sincronizada || lineas.is_empty() {
        return None;
    }
    let duracion_ms = u64::try_from(pista.duracion.as_millis()).unwrap_or(u64::MAX);
    Some(ResultadoBusqueda {
        letra: Letra {
            id: ID_LETRA_ARCHIVO,
            titulo: pista.titulo.clone(),
            artista: pista.artista.clone(),
            album: pista.album.clone(),
            duracion_ms,
            sincronia: Sincronia::Linea,
            lineas,
            enlace: String::new(),
            creada: 0,
        },
        instrumental: false,
    })
}

/// Coloca la letra del archivo al principio de los resultados; sin ella no
/// queda ningún resultado sintético viejo.
fn con_letra_archivo(
    resultados: &mut Vec<ResultadoBusqueda>,
    archivo: Option<ResultadoBusqueda>,
) {
    resultados.retain(|resultado| resultado.letra.id != ID_LETRA_ARCHIVO);
    if let Some(archivo) = archivo {
        resultados.insert(0, archivo);
    }
}

impl Raiz {
    pub(crate) fn consulta_letras(&self) -> Option<Consulta> {
        self.cola.actual().map(Consulta::desde_pista)
    }

    pub(crate) fn reiniciar_letras_pista(&mut self, cx: &mut Context<Self>) {
        let ruta = self.cola.actual().map(|pista| pista.ruta.clone());
        if self.letras_pista == ruta {
            return;
        }
        self.letras_pista = ruta;
        self.letras_generacion = self.letras_generacion.wrapping_add(1);
        self.letras_estado = EstadoLetras::default();
        self.limpiar_seguimiento_letras();
        self.scroll_letra_archivo
            .set_offset(Point::new(px(0.0), px(0.0)));
        self.scroll_letra_sinc
            .set_offset(Point::new(px(0.0), px(0.0)));
        self.letra_archivo_cache = None;
        self.letras_vista = None;
        if self.estado_pantalla != crate::ui::reproductor::pantalla_completa::EstadoPantalla::Cerrada
            && self.letras_visibles
        {
            self.asegurar_letras(cx);
        }
        cx.notify();
    }

    pub(crate) fn asegurar_letras(&mut self, cx: &mut Context<Self>) {
        if !self.letras_visibles || self.letras_estado.fase == FaseLetras::Buscando {
            return;
        }
        let Some(consulta) = self.consulta_letras() else {
            return;
        };
        let clave = cache_letras::clave(&consulta);
        if self.letras_estado.clave.as_deref() == Some(clave.as_str())
            && self.letras_estado.fase != FaseLetras::Inactivo
        {
            return;
        }
        self.iniciar_busqueda_letras(consulta, false, cx);
    }

    pub(crate) fn reintentar_busqueda_letras(
        &mut self,
        texto: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(mut consulta) = self
            .letras_estado
            .consulta
            .clone()
            .or_else(|| self.consulta_letras())
        else {
            return;
        };
        match texto {
            Some(texto) if !texto.trim().is_empty() => {
                consulta = consulta.con_texto(texto);
            }
            _ => consulta.texto_libre = None,
        }
        if let Some(modal) = self.modal_elegir_letra.as_mut() {
            modal.seleccion = None;
            modal.lista_activa = false;
            modal.cursor = None;
        }
        self.iniciar_busqueda_letras(consulta, true, cx);
    }

    fn recordar_letras(&mut self, clave: String, resultados: Vec<ResultadoBusqueda>) {
        let bytes: usize = resultados
            .iter()
            .flat_map(|resultado| resultado.letra.lineas.iter())
            .map(|linea| linea.texto.len())
            .sum();
        if bytes > MAX_BYTES_LETRA_MEMORIA {
            return;
        }
        if self.letras_memoria.len() >= MAX_LETRAS_MEMORIA {
            self.letras_memoria.clear();
        }
        self.letras_memoria.insert(clave, resultados);
    }

    fn iniciar_busqueda_letras(
        &mut self,
        consulta: Consulta,
        forzar: bool,
        cx: &mut Context<Self>,
    ) {
        let clave = cache_letras::clave(&consulta);
        let pin = self.pines_letras.obtener(&clave);
        // El id sintético del archivo no existe en LRCLib: no se pide por red.
        let pin_red = pin.filter(|id| *id != ID_LETRA_ARCHIVO);

        if !forzar {
            if let Some(mut resultados) = self.letras_memoria.get(&clave).cloned() {
                let archivo = self.resultado_letra_archivo();
                con_letra_archivo(&mut resultados, archivo);
                let seleccion = servicio::elegir(&resultados, pin);
                self.letras_estado = EstadoLetras {
                    fase: FaseLetras::Listo,
                    clave: Some(clave),
                    consulta: Some(consulta),
                    resultados,
                    seleccion,
                    desde_cache: true,
                };
                self.letras_pausa_seguir = false;
                self.letras_cursor = None;
                self.letras_vista = None;
                self.letras_animando = false;
                cx.notify();
                return;
            }
        }

        self.letras_generacion = self.letras_generacion.wrapping_add(1);
        let generacion = self.letras_generacion;
        let clave_estado = clave.clone();
        let archivo = self.resultado_letra_archivo();
        let resultados_iniciales: Vec<ResultadoBusqueda> = archivo.into_iter().collect();
        let seleccion_inicial = if resultados_iniciales.is_empty() {
            None
        } else {
            servicio::elegir(&resultados_iniciales, pin)
        };

        self.letras_estado = EstadoLetras {
            fase: FaseLetras::Buscando,
            clave: Some(clave_estado.clone()),
            consulta: Some(consulta.clone()),
            resultados: resultados_iniciales,
            seleccion: seleccion_inicial,
            desde_cache: false,
        };
        cx.notify();

        cx.spawn(async move |this, cx| {
            let respuesta = cx
                .background_spawn(async move { servicio::cargar(&consulta, forzar, pin_red) })
                .await;
            this.update(cx, |this, cx| {
                if this.letras_generacion != generacion {
                    return;
                }
                this.letras_vista = None;
                let desde_cache = matches!(&respuesta, Respuesta::Cacheado(_));
                let sin_conexion = matches!(&respuesta, Respuesta::SinConexion);
                match respuesta {
                    Respuesta::Cacheado(mut resultados) | Respuesta::Red(mut resultados) => {
                        this.recordar_letras(clave_estado, resultados.clone());
                        let archivo = this.resultado_letra_archivo();
                        con_letra_archivo(&mut resultados, archivo);
                        let seleccion = servicio::elegir(&resultados, pin);
                        this.letras_estado.fase = FaseLetras::Listo;
                        this.letras_estado.resultados = resultados;
                        this.letras_estado.seleccion = seleccion;
                        this.letras_estado.desde_cache = desde_cache;
                        this.letras_pausa_seguir = false;
                        this.letras_animando = false;
                    }
                    Respuesta::Vacio | Respuesta::SinConexion => {
                        if let Some(archivo) = this.resultado_letra_archivo() {
                            let resultados = vec![archivo];
                            let seleccion = servicio::elegir(&resultados, pin);
                            this.letras_estado.fase = FaseLetras::Listo;
                            this.letras_estado.resultados = resultados;
                            this.letras_estado.seleccion = seleccion;
                            this.letras_estado.desde_cache = false;
                            this.letras_pausa_seguir = false;
                            this.letras_animando = false;
                        } else {
                            this.letras_estado.fase = if sin_conexion {
                                FaseLetras::SinConexion
                            } else {
                                FaseLetras::SinResultados
                            };
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Deja el seguimiento en reposo sin tocar los desplazamientos guardados.
    fn limpiar_seguimiento_letras(&mut self) {
        self.letras_pausa_seguir = false;
        self.letras_pausa_hasta = None;
        self.letras_offset_auto = Point::default();
        self.letras_offset_esperado = None;
        self.letras_cursor = None;
        self.letras_animando = false;
        self.letras_intentos_centrado = 0;
        self.letras_indice_activo = None;
        self.letras_frame_previo = None;
    }

    pub(crate) fn alternar_letras(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.soltar_velo_casetera();
        self.letras_visibles = !self.letras_visibles;
        self.ajustes.letras_visibles = self.letras_visibles;
        self.persistir_ajustes(cx);
        if self.letras_visibles {
            self.limpiar_seguimiento_letras();
            self.scroll_letra_archivo
                .set_offset(Point::new(px(0.0), px(0.0)));
            self.scroll_letra_sinc
                .set_offset(Point::new(px(0.0), px(0.0)));
            self.asegurar_letras(cx);
        } else {
            self.modal_elegir_letra = None;
            let foco_letras = self.foco_tab_sinc.is_focused(window)
                || self.foco_tab_archivo.is_focused(window)
                || self.foco_buscar_letras.is_focused(window)
                || self.foco_letras_scroll.is_focused(window)
                || self.foco_subir_letras.is_focused(window);
            if self.modo_teclado && foco_letras {
                let foco = if self.vista_casete_suelto {
                    self.foco_etiqueta_casete.clone()
                } else {
                    self.foco_casetera.clone()
                };
                window.focus(&foco, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn elegir_pestana_letras(
        &mut self,
        pestana: PestanaLetras,
        cx: &mut Context<Self>,
    ) {
        if self.pestana_letras == pestana {
            return;
        }
        self.pestana_letras = pestana;
        self.ajustes.pestana_letras = pestana;
        self.persistir_ajustes(cx);
        self.limpiar_seguimiento_letras();
        self.scroll_letra_archivo
            .set_offset(Point::new(px(0.0), px(0.0)));
        self.scroll_letra_sinc
            .set_offset(Point::new(px(0.0), px(0.0)));
        if pestana == PestanaLetras::Sincronizadas {
            self.asegurar_letras(cx);
        }
        cx.notify();
    }

    pub(crate) fn letra_archivo_actual(&mut self) -> Option<SharedString> {
        let cacheada = self.cola.actual().is_some_and(|pista| {
            self.letra_archivo_cache
                .as_ref()
                .is_some_and(|(ruta, _)| ruta == &pista.ruta)
        });
        if cacheada {
            return self
                .letra_archivo_cache
                .as_ref()
                .and_then(|(_, letra)| letra.clone());
        }
        let pista = self.cola.actual()?;
        let ruta = pista.ruta.clone();
        let tiene_letra = pista.tiene_letra;
        let letra = if tiene_letra {
            metadata::leer_letra(&ruta).map(SharedString::from)
        } else {
            None
        };
        self.letra_archivo_cache = Some((ruta, letra));
        self.letras_vista = None;
        self.letra_archivo_cache
            .as_ref()
            .and_then(|(_, letra)| letra.clone())
    }

    /// Resultado sintético con la letra sincronizada incrustada en el archivo.
    pub(crate) fn resultado_letra_archivo(&mut self) -> Option<ResultadoBusqueda> {
        let texto = self.letra_archivo_actual()?;
        let pista = self.cola.actual()?;
        resultado_archivo(pista, &texto)
    }

    /// Letra visible según la pestaña activa, con las líneas ya interpretadas
    /// y cacheadas mientras no cambien la pista, la pestaña ni la selección.
    pub(crate) fn letras_visibles_actuales(&mut self) -> VistaLetras {
        let clave = match self.pestana_letras {
            PestanaLetras::DelArchivo => {
                let Some(pista) = self.cola.actual() else {
                    return VistaLetras::vacia(ClaveVistaLetras::Archivo(PathBuf::new()));
                };
                ClaveVistaLetras::Archivo(pista.ruta.clone())
            }
            PestanaLetras::Sincronizadas => ClaveVistaLetras::Sincronizadas {
                generacion: self.letras_generacion,
                id: self.letras_estado.seleccion.as_ref().map(|r| r.letra.id),
            },
        };
        if let Some(cache) = self.letras_vista.as_ref()
            && cache.clave == clave
        {
            return cache.clone();
        }
        let vista = match self.pestana_letras {
            PestanaLetras::DelArchivo => {
                let (lineas, sincronizada) = match self.letra_archivo_actual() {
                    Some(texto) => lineas_de_texto(&texto),
                    None => (Vec::new(), false),
                };
                VistaLetras::con_lineas(clave, lineas, sincronizada, None)
            }
            PestanaLetras::Sincronizadas => match self.letras_estado.seleccion.as_ref() {
                Some(resultado) => VistaLetras::con_lineas(
                    clave,
                    resultado.letra.lineas.clone(),
                    resultado.letra.sincronia == Sincronia::Linea,
                    Some(resultado.letra.id),
                ),
                None => VistaLetras::vacia(clave),
            },
        };
        self.letras_vista = Some(vista.clone());
        vista
    }

    /// Dirección del botón de recentrar (`Some(true)` arriba, `Some(false)`
    /// abajo) cuando la línea activa queda fuera de la vista.
    pub(crate) fn direccion_recentrar_letras(
        &self,
        lineas: &[LineaLetra],
        sincronizada: bool,
    ) -> Option<bool> {
        if !self.letras_pausa_seguir || !sincronizada {
            return None;
        }
        let tiempo_ms = u64::try_from(self.posicion.as_millis()).unwrap_or(0);
        let indice = indice_linea_activa(lineas, tiempo_ms)?;
        let rect = *self.letras_medidas.borrow().get(indice)?;
        let centro = f32::from(rect.origin.y + rect.size.height / 2.0);
        let vista = self.scroll_letra_sinc.bounds();
        if centro < f32::from(vista.top()) {
            Some(true)
        } else if centro > f32::from(vista.bottom()) {
            Some(false)
        } else {
            None
        }
    }

    pub(crate) fn saltar_a_linea_letra(&mut self, inicio_ms: u64, cx: &mut Context<Self>) {
        let destino = Duration::from_millis(inicio_ms);
        self.ultimo_seek = Some(std::time::Instant::now());
        match &self.motor {
            Some(motor) => {
                let _ = motor.buscar(destino);
                self.posicion = destino;
            }
            None => {
                self.posicion = destino;
                self.pendiente_reanudar = Some(destino);
            }
        }
        self.instante_posicion = std::time::Instant::now();
        self.letras_pausa_seguir = false;
        self.letras_pausa_hasta = None;
        self.letras_intentos_centrado = 0;
        self.letras_offset_auto = self.scroll_letra_sinc.offset();
        self.letras_offset_esperado = None;
        self.letras_cursor = None;
        self.letras_animando = false;
        cx.notify();
    }

    /// Reanuda el seguimiento del karaoke tras una pausa manual o el botón
    /// flotante de recentrar.
    pub(crate) fn reanudar_letras(&mut self, cx: &mut Context<Self>) {
        self.letras_pausa_seguir = false;
        self.letras_pausa_hasta = None;
        self.letras_intentos_centrado = 0;
        self.letras_offset_auto = self.scroll_letra_sinc.offset();
        self.letras_offset_esperado = None;
        self.letras_cursor = None;
        self.letras_animando = false;
        cx.notify();
    }

    /// Desplaza el karaoke para dejar centrada la línea del cursor.
    fn desplazar_letras_a_linea(&mut self, indice: usize, window: &mut Window) {
        let Some(centro) = self
            .letras_medidas
            .borrow()
            .get(indice)
            .map(|rect| f32::from(rect.origin.y + rect.size.height / 2.0))
        else {
            return;
        };
        let handle = self.scroll_letra_sinc.clone();
        let maximo = f32::from(handle.max_offset().y).max(0.0);
        let actual = f32::from(handle.offset().y);
        let vista = handle.bounds();
        let centro_vista = f32::from(vista.origin.y + vista.size.height / 2.0);
        let destino = (actual - (centro - centro_vista)).clamp(-maximo, 0.0);
        let punto = Point::new(gpui::px(0.0), gpui::px(destino));
        handle.set_offset(punto);
        self.letras_offset_esperado = Some(punto);
        window.refresh();
    }

    /// Teclado del karaoke sincronizado con el foco en su lista de líneas:
    /// flechas/Home/End/RePág/AvPág mueven el cursor (pausando el seguimiento)
    /// y `Enter` salta a la línea marcada.
    pub(crate) fn teclado_letras(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if mods.control || mods.alt || mods.platform {
            return false;
        }
        if self.pestana_letras != PestanaLetras::Sincronizadas {
            return false;
        }
        let vista = self.letras_visibles_actuales();
        let lineas = &vista.lineas;
        if !vista.sincronizada || lineas.is_empty() {
            return false;
        }
        let total = lineas.len();
        let tiempo_ms = u64::try_from(self.posicion.as_millis()).unwrap_or(0);
        let activa = indice_linea_activa(lineas, tiempo_ms).unwrap_or(0);
        let actual = self.letras_cursor.unwrap_or(activa).min(total - 1);
        if clave == "enter" {
            let inicio_ms = lineas[actual].inicio_ms;
            self.saltar_a_linea_letra(inicio_ms, cx);
            return true;
        }
        let Some(nuevo) = mover_cursor_letras(actual, total, clave) else {
            return false;
        };
        self.letras_cursor = Some(nuevo);
        self.letras_pausa_seguir = true;
        self.letras_pausa_hasta = Some(
            std::time::Instant::now() + Duration::from_millis(MS_PAUSA_MANUAL_LETRAS),
        );
        self.letras_animando = false;
        self.desplazar_letras_a_linea(nuevo, window);
        cx.notify();
        true
    }

    pub(crate) fn render_lector_letras(
        &mut self,
        paleta: PaletaAlbum,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let acento = color(paleta.acento);
        let sobre_acento = color(paleta.sobre_acento);
        let tenue_c = color(paleta.texto_tenue);
        let borde_c = color(paleta.borde);
        let debil = cx.entity().downgrade();

        let pestana_activa = self.pestana_letras;
        let hay_archivo = self.letra_archivo_actual().is_some();
        let foco_archivo = self.foco_tab_archivo.clone();
        let foco_sinc = self.foco_tab_sinc.clone();
        let foco_scroll = self.foco_letras_scroll.clone();
        let debil_tab_archivo = debil.clone();
        let debil_tab_sinc = debil.clone();
        let pestana = |id: &'static str,
                       etiqueta: SharedString,
                       activa: bool,
                       habilitada: bool,
                       foco: FocusHandle,
                       debil: gpui::WeakEntity<Raiz>,
                       valor: PestanaLetras| {
            let hover_c = color(paleta.hover());
            let enfocada = crate::comps::foco::anillo_visible(Some(&foco), window);
            let mut el = div()
                .id(id)
                .track_focus(&foco)
                .relative()
                .px(px(ESPACIO_M))
                .py(px(ESPACIO_S / 2.0))
                .border_b_2()
                .border_color(if activa { acento } else { borde_c })
                .text_size(px(TEXTO_M))
                .text_color(if activa { acento } else { tenue_c })
                .font_weight(gpui::FontWeight::MEDIUM)
                .when(!activa, move |el| el.hover(move |estilo| estilo.bg(hover_c)))
                .when(enfocada, |el| el.bg(hover_c))
                .on_click(move |_, _, cx| {
                    debil
                        .update(cx, |this, cx| this.elegir_pestana_letras(valor, cx))
                        .ok();
                })
                .child(
                    div()
                        .opacity(if habilitada { 1.0 } else { 0.45 })
                        .child(etiqueta),
                );
            if enfocada {
                el = el.child(crate::comps::pintura::anillo_foco_pixelado(2.0));
            }
            el
        };
        let tabs = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(ESPACIO_S))
            .w_full()
            .pt(px(ESPACIO_M))
            .pb(px(ESPACIO_S))
            .child(pestana(
                "tab-letras-sinc",
                cadena(Clave::LetrasPestanaSincronizadas).into(),
                pestana_activa == PestanaLetras::Sincronizadas,
                true,
                foco_sinc,
                debil_tab_sinc,
                PestanaLetras::Sincronizadas,
            ))
            .child(pestana(
                "tab-letras-archivo",
                cadena(Clave::LetrasPestanaArchivo).into(),
                pestana_activa == PestanaLetras::DelArchivo,
                hay_archivo,
                foco_archivo,
                debil_tab_archivo,
                PestanaLetras::DelArchivo,
            ));

        let vista = self.letras_visibles_actuales();
        let lineas = vista.lineas;
        let textos = vista.textos;
        let sincronizada = vista.sincronizada;
        let letra_id = vista.letra_id;
        let tiempo_ms = u64::try_from(self.posicion.as_millis()).unwrap_or(0);
        let activa = if sincronizada {
            indice_linea_activa(&lineas, tiempo_ms)
        } else {
            None
        };

        // Un desplazamiento que no programó el seguimiento es scroll manual:
        // pausa el centrado 4 s y muestra el botón flotante de recentrar.
        if pestana_activa == PestanaLetras::Sincronizadas && sincronizada {
            if self.letras_indice_activo != activa {
                self.letras_indice_activo = activa;
                self.letras_intentos_centrado = 0;
            }
            let ahora = std::time::Instant::now();
            if self.letras_pausa_seguir
                && self
                    .letras_pausa_hasta
                    .is_some_and(|hasta| self.reproduciendo && ahora >= hasta)
            {
                self.letras_pausa_seguir = false;
                self.letras_pausa_hasta = None;
                self.letras_cursor = None;
                self.letras_animando = false;
            }
            let actual = self.scroll_letra_sinc.offset();
            let maximo = self.scroll_letra_sinc.max_offset().y;
            let referencia = self
                .letras_offset_esperado
                .take()
                .map(|esperado| {
                    Point::new(
                        esperado.x,
                        gpui::px(f32::from(esperado.y).clamp(-f32::from(maximo), 0.0)),
                    )
                })
                .unwrap_or(self.letras_offset_auto);
            if (f32::from(actual.y) - f32::from(referencia.y)).abs() > 0.5 {
                self.letras_pausa_seguir = true;
                self.letras_pausa_hasta = Some(
                    ahora + Duration::from_millis(MS_PAUSA_MANUAL_LETRAS),
                );
                self.letras_animando = false;
            }
            self.letras_offset_auto = actual;
        }

        // Centrado suave del karaoke en el propio render: así el
        // scroll manual no compite con un bucle de frames que lo devuelva a la
        // línea activa ni traba la animación de la rueda/barra.
        if pestana_activa == PestanaLetras::Sincronizadas && sincronizada {
            let ahora = std::time::Instant::now();
            let mut pedir_frame = false;
            if !self.letras_pausa_seguir {
                if let Some(indice) = activa {
                    let rect = self.letras_medidas.borrow().get(indice).copied();
                    if let Some(rect) = rect {
                        let vista = self.scroll_letra_sinc.bounds();
                        let centro =
                            f32::from(rect.origin.y + rect.size.height / 2.0);
                        let centro_vista =
                            f32::from(vista.origin.y + vista.size.height / 2.0);
                        let offset_actual = self.scroll_letra_sinc.offset();
                        let actual = f32::from(offset_actual.y);
                        let maximo =
                            f32::from(self.scroll_letra_sinc.max_offset().y).max(0.0);
                        let destino = (actual - (centro - centro_vista)).clamp(-maximo, 0.0);
                        let restante = destino - actual;
                        if restante.abs() > 0.5 {
                            let dt = self
                                .letras_frame_previo
                                .map(|previo| {
                                    ahora.saturating_duration_since(previo).as_secs_f32()
                                })
                                .unwrap_or(1.0 / 60.0)
                                .clamp(0.001, 0.1);
                            let fraccion = 1.0 - (-dt / 0.14).exp();
                            let nuevo = if cx.reduce_motion() || restante.abs() < 1.0 {
                                destino
                            } else {
                                actual + restante * fraccion
                            };
                            let punto = Point::new(offset_actual.x, gpui::px(nuevo));
                            self.scroll_letra_sinc.set_offset(punto);
                            self.letras_offset_esperado = Some(punto);
                            self.letras_animando = true;
                            if self.reproduciendo || self.letras_intentos_centrado < 60 {
                                self.letras_intentos_centrado =
                                    self.letras_intentos_centrado.saturating_add(1);
                                pedir_frame = true;
                            }
                        } else {
                            self.letras_animando = false;
                        }
                    }
                } else {
                    self.letras_animando = false;
                }
            } else {
                self.letras_animando = false;
            }
            self.letras_frame_previo = Some(ahora);
            if pedir_frame {
                window.request_animation_frame();
                window.refresh();
            }
        }

        let cuerpo: AnyElement =
            if pestana_activa == PestanaLetras::DelArchivo && sincronizada {
                let debil_ver = debil.clone();
                let ver = BotonRetro::nuevo(
                    "letras_ver_sincronizada",
                    cadena(Clave::LetrasVerSincronizada),
                )
                .colores(ColoresBoton::primario_paleta(&paleta))
                .on_click(move |_, _, cx| {
                    debil_ver
                        .update(cx, |this, cx| this.ver_letra_archivo_sincronizada(cx))
                        .ok();
                });
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(ESPACIO_M))
                    .flex_1()
                    .w_full()
                    .h_full()
                    .px(px(ESPACIO_L))
                    .text_color(tenue_c)
                    .child(
                        div()
                            .text_size(px(TEXTO_M))
                            .text_align(gpui::TextAlign::Center)
                            .child(cadena(Clave::LetrasSincronizadaArchivoAviso)),
                    )
                    .child(ver)
                    .into_any_element()
            } else if pestana_activa == PestanaLetras::DelArchivo && lineas.is_empty() {
            mensaje_letras(cadena(Clave::LetrasSinDetectadas), "", tenue_c)
        } else if pestana_activa == PestanaLetras::Sincronizadas
            && lineas.is_empty()
        {
            match self.letras_estado.fase {
                FaseLetras::Buscando | FaseLetras::Inactivo => mensaje_letras(
                    cadena(Clave::LetrasBuscando),
                    cadena(Clave::LetrasConsultandoDetalle),
                    tenue_c,
                ),
                FaseLetras::SinConexion => mensaje_letras(
                    cadena(Clave::LetrasSinConexion),
                    cadena(Clave::LetrasConexionDetalle),
                    tenue_c,
                ),
                FaseLetras::SinResultados => mensaje_letras(
                    cadena(Clave::LetrasSinResultados),
                    cadena(Clave::LetrasSinResultadosDetalle),
                    tenue_c,
                ),
                FaseLetras::Listo => {
                    mensaje_letras(cadena(Clave::LetrasSinSincronizadas), "", tenue_c)
                }
            }
        } else {
            let handle = if pestana_activa == PestanaLetras::DelArchivo {
                self.scroll_letra_archivo.clone()
            } else {
                self.scroll_letra_sinc.clone()
            };
            let medidas_letras = self.letras_medidas.clone();
            let mut columna = div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(ESPACIO_S))
                .px(px(ESPACIO_L))
                .py(px(ESPACIO_L))
                .w_full()
                .on_children_prepainted(move |bounds, _window, _cx| {
                    *medidas_letras.borrow_mut() = bounds;
                });
            let ancho_linea = (a_diseno(f32::from(window.viewport_size().width))
                - 2.0 * ESPACIO_L
                - 2.0 * ESPACIO_M
                - 2.0 * ESPACIO_S)
                .clamp(180.0, 760.0);
            for (indice, linea) in lineas.iter().enumerate() {
                let es_activa = activa == Some(indice);
                let es_cursor = self.letras_cursor == Some(indice);
                let debil_linea = debil.clone();
                let inicio_ms = linea.inicio_ms;
                let color_linea = if es_activa { sobre_acento } else { tenue_c };
                let tamano = if es_activa {
                    TEXTO_KARAOKE_ACTIVO
                } else {
                    TEXTO_KARAOKE
                };
                let interior = div()
                    .id(gpui::ElementId::NamedInteger(
                        SharedString::new_static("letra_linea"),
                        indice as u64,
                    ))
                    .relative()
                    .flex()
                    .justify_center()
                    .max_w(px(ancho_linea + 2.0 * ESPACIO_S))
                    .px(px(ESPACIO_S))
                    .py(px(ESPACIO_S))
                    .rounded(px(6.0))
                    .text_size(px(tamano))
                    .text_color(color_linea)
                    .font_family(FAMILIA_UI)
                    .when(es_activa, |el| el.bg(acento))
                    .when(es_activa, |el| el.font_weight(gpui::FontWeight::SEMIBOLD))
                    .when(!es_activa && es_cursor, |el| {
                        el.bg(color(paleta.hover_fila()))
                    })
                    
                    .on_click(move |_, _, cx| {
                        if sincronizada {
                            debil_linea
                                .update(cx, |this, cx| {
                                    this.saltar_a_linea_letra(inicio_ms, cx)
                                })
                                .ok();
                        }
                    })
                    .child(
                        div()
                            .w_full()
                            .text_align(gpui::TextAlign::Center)
                            .child(textos[indice].clone()),
                    );
                let fila = div()
                    .flex()
                    .justify_center()
                    .w_full()
                    .child(interior);
                columna = columna.child(fila);
            }
            if pestana_activa == PestanaLetras::Sincronizadas
                && let Some(letra_actual_id) = letra_id
            {
                let es_archivo = letra_actual_id == ID_LETRA_ARCHIVO;
                let debil_atrib = debil.clone();
                let mut atrib = div()
                    .id("atribucion_letras_sinc")
                    .text_size(px(TEXTO_S))
                    .text_color(tenue_c)
                    .child(if es_archivo {
                        cadena(Clave::LetrasDeArchivo)
                    } else if sincronizada {
                        cadena(Clave::LetrasDeLrclib)
                    } else {
                        cadena(Clave::LetrasDeLrclibSinSincronizar)
                    });
                if !es_archivo {
                    atrib = atrib
                        .cursor(CursorStyle::PointingHand)
                        .on_click(move |_, _, _cx| {
                            let _ = &debil_atrib;
                            crate::utils::enlace::abrir(crate::letras::lrclib::ENLACE_LRCLIB);
                        });
                }
                columna = columna.child(
                    div()
                        .w_full()
                        .pt(px(ESPACIO_L))
                        .flex()
                        .justify_center()
                        .child(atrib),
                );
            }
            let handle_rueda = handle.clone();
            let handle_barra = handle.clone();
            let handle_sombras = handle.clone();
            let contenedor = div()
                .id(if pestana_activa == PestanaLetras::DelArchivo {
                    "letras-archivo-scroll"
                } else {
                    "letras-sinc-scroll"
                })
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&handle)
                .track_focus(&foco_scroll)
                .child(columna);
            let destino_recentrar: Option<(&'static str, bool)> =
                if pestana_activa == PestanaLetras::Sincronizadas {
                    self.direccion_recentrar_letras(&lineas, sincronizada)
                        .map(|arriba| {
                            if arriba {
                                (RUTA_ICONO_SUBIR, true)
                            } else {
                                (RUTA_ICONO_BAJAR, false)
                            }
                        })
                } else {
                    None
                };
            let enfocada_scroll = crate::comps::foco::anillo_visible(Some(&foco_scroll), window);
            let mut vista_letras = div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .child(contenedor)
                .child(sombras_scroll_dinamicas_inset(
                    handle_sombras,
                    color(paleta.fondo),
                    0.0,
                ))
                .when(enfocada_scroll, |el| {
                    el.child(
                        div()
                            .absolute()
                            .inset_0()
                            .border_1()
                            .border_color(acento),
                    )
                })
                .child(
                    RuedaSuave::nueva("rueda_letras", handle_rueda).respetar_bloqueo(),
                )
                .child(BarraScroll::vertical_con_acento(
                    "barra_letras",
                    handle_barra,
                    acento,
                ).modo(if pestana_activa == PestanaLetras::Sincronizadas {
                    crate::comps::scroll::VisibilidadBarra::AlAcercarse
                } else {
                    crate::comps::scroll::VisibilidadBarra::AlPasar
                }));
            if let Some((icono, arriba)) = destino_recentrar {
                let debil_centrar = debil.clone();
                let foco_boton = self.foco_subir_letras.clone();
                let foco_scroll_clic = self.foco_letras_scroll.clone();
                let id = if arriba {
                    "letras-recentrar-subir"
                } else {
                    "letras-recentrar-bajar"
                };
                // Botón flotante de recentrar: silueta del acento con sombra
                // pixelada desplazada y brillo al hover, y glifo de contraste.
                let fondo = Hsla { a: 1.0, ..acento };
                let brillo = Hsla {
                    l: (acento.l + 0.06).min(1.0),
                    a: 1.0,
                    ..acento
                };
                let sombra = Hsla {
                    a: 0.7,
                    ..color(paleta.fondo)
                };
                let glifo = color(paleta.sobre_acento);
                let mut boton = div()
                    .id(id)
                    .group(id)
                    .relative()
                    .occlude()
                    .size(px(LADO_BOTON_ICONO_GRANDE))
                    .flex_shrink_0()
                    .aria_label(cadena(Clave::LetrasRecentrar))
                    .track_focus(&foco_boton)
                    .child(crate::comps::foco::observar_foco(foco_boton.clone()))
                    .child(
                        div()
                            .absolute()
                            .left(px(3.0))
                            .top(px(3.0))
                            .size(px(LADO_BOTON_ICONO_GRANDE))
                            .child(silueta_pixelada(sombra, RECORTE_BOTON_GRANDE)),
                    )
                    .child(silueta_pixelada(fondo, RECORTE_BOTON_GRANDE))
                    .child(
                        silueta_pixelada(brillo, RECORTE_BOTON_GRANDE)
                            .opacity(0.0)
                            .group_hover(id, |estilo| estilo.opacity(1.0)),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path(icono)
                                    .size(px(ICONO_L))
                                    .text_color(glifo),
                            ),
                    )
                    .on_click(move |_, window, cx| {
                        // El botón flota sobre las líneas: este clic no debe
                        // saltar además a la línea que quede debajo.
                        cx.stop_propagation();
                        debil_centrar
                            .update(cx, |this, cx| {
                                this.reanudar_letras(cx);
                            })
                            .ok();
                        foco_scroll_clic.focus(window, cx);
                    });
                if crate::comps::foco::anillo_visible(Some(&foco_boton), window) {
                    boton = boton.child(anillo_foco_pixelado(2.0));
                }
                let mut flotante = div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center();
                flotante = if arriba {
                    flotante.top(px(10.0))
                } else {
                    flotante.bottom(px(10.0))
                };
                vista_letras = vista_letras.child(flotante.child(boton));
            }
            vista_letras.into_any_element()
        };

        // Barra de estado al pie: estado y botón de solo icono centrados.
        let debil_buscar = debil.clone();
        let buscando = self.letras_estado.fase == FaseLetras::Buscando;
        let estado_txt: String = if pestana_activa == PestanaLetras::Sincronizadas {
            if letra_id == Some(ID_LETRA_ARCHIVO) {
                cadena(Clave::LetrasPestanaArchivo).to_string()
            } else if self.letras_estado.desde_cache {
                cadena(Clave::LetrasCache).to_string()
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        let etiqueta_buscar = if buscando {
            cadena(Clave::LetrasBuscandoPuntos).to_string()
        } else {
            cadena(Clave::ComunBuscarMayus).to_string()
        };
        let buscar = con_tooltip(
            SharedString::from("tip-buscar-letras"),
            etiqueta_buscar.clone(),
            BotonPixelado::nuevo(
                "buscar-letras",
                RUTA_ICONO_BUSCAR_WEB,
                false,
                move |_, window, cx| {
                    debil_buscar
                        .update(cx, |this, cx| this.abrir_modal_letras(window, cx))
                        .ok();
                },
            )
            .grande()
            .paleta(paleta)
            .etiqueta(etiqueta_buscar)
            .foco(self.foco_buscar_letras.clone())
            .deshabilitado(buscando),
        );
        let pie = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(ESPACIO_M))
            .w_full()
            .px(px(ESPACIO_L))
            .pt(px(ESPACIO_S))
            .pb(px(ESPACIO_S))
            .when(!estado_txt.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(px(TEXTO_S))
                        .text_color(tenue_c)
                        .child(estado_txt),
                )
            })
            .child(buscar);

        // Etiqueta título · artista al pie, centrada, en la fuente de interfaz
        // y con marquesina si no cabe.
        let etiqueta_pista = self
            .cola
            .actual()
            .map(|pista| {
                format!(
                    "{} · {}",
                    pista.titulo,
                    crate::idioma::artista_visible(&pista.artista)
                )
            })
            .unwrap_or_default();
        let etiqueta = if etiqueta_pista.is_empty() {
            div().into_any_element()
        } else {
            let ancho_etiqueta =
                (a_diseno(f32::from(window.viewport_size().width)) - 48.0).max(80.0);
            div()
                .flex()
                .justify_center()
                .w_full()
                .px(px(ESPACIO_L))
                .pb(px(ESPACIO_S))
                .child(
                    Marquesina::nueva(etiqueta_pista, acento)
                        .tamano(TEXTO_M)
                        .hasta(ancho_etiqueta)
                        .centrada(),
                )
                .into_any_element()
        };

        let mut lector = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .child(tabs)
            .child(cuerpo);
        if pestana_activa == PestanaLetras::Sincronizadas {
            lector = lector.child(pie);
        }
        lector.child(etiqueta).into_any_element()
    }

    // -----------------------------------------------------------------
    // Modal «Letras encontradas»
    // -----------------------------------------------------------------

    pub(crate) fn abrir_modal_letras(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.modal_elegir_letra.is_some() {
            return;
        }
        let Some(pista) = self.cola.actual().cloned() else {
            return;
        };
        let consulta_actual = self
            .letras_estado
            .consulta
            .clone()
            .unwrap_or_else(|| Consulta::desde_pista(&pista));
        let valor = consulta_actual
            .texto_libre
            .clone()
            .unwrap_or_else(|| consulta_sugerida(&pista));
        let input = nuevo_estado(window, cx, valor.clone(), cadena(Clave::LetrasPlaceholder));
        let sub = cx.subscribe(&input, |_, _, _evento: &InputEvent, cx| cx.notify());
        enfocar_al_final(&input, &valor, window, cx);
        self.modal_elegir_letra = Some(ElegirLetra {
            input,
            seleccion: None,
            lista_activa: false,
            cursor: None,
            bounds_resultados: Rc::new(RefCell::new(Vec::new())),
            foco_panel: cx.focus_handle(),
            foco_cerrar: cx.focus_handle().tab_stop(true),
            foco_buscar: cx.focus_handle().tab_stop(true),
            foco_lista: cx.focus_handle().tab_stop(true),
            scroll: gpui::ScrollHandle::new(),
            cerrando: false,
            generacion: self.generacion_menu_cancion.wrapping_add(1),
            _sub: sub,
        });
        self.asegurar_letras(cx);
        cx.notify();
    }

    pub(crate) fn cerrar_modal_letras(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = &mut self.modal_elegir_letra else {
            return;
        };
        if modal.cerrando {
            return;
        }
        modal.cerrando = true;
        modal.generacion = modal.generacion.wrapping_add(1);
        let generacion = modal.generacion;
        let espera = espera_animacion_modal(cx.reduce_motion());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            this.update(cx, |this, cx| {
                if this
                    .modal_elegir_letra
                    .as_ref()
                    .is_some_and(|modal| modal.cerrando && modal.generacion == generacion)
                {
                    this.modal_elegir_letra = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn confirmar_busqueda_modal_letras(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = &self.modal_elegir_letra else {
            return;
        };
        let texto = modal.input.read(cx).value().to_string();
        if texto.trim().is_empty() {
            self.reintentar_busqueda_letras(None, cx);
        } else {
            self.reintentar_busqueda_letras(Some(texto), cx);
        }
    }

    fn fijar_pin_letras(&mut self, clave: String, id: u64, cx: &mut Context<Self>) {
        self.pines_letras.fijar(clave, id);
        if let Err(error) = self.pines_letras.guardar() {
            let aviso = texto_con(
                Clave::AvisoLetraPinError,
                &[("{error}", &error.to_string())],
            );
            self.mostrar_aviso(aviso, true, cx);
        }
    }

    /// «Ver sincronizada»: cambia a `SINCRONIZADAS` mostrando la letra del
    /// archivo aunque el usuario hubiera fijado otra de LRCLib.
    pub(crate) fn ver_letra_archivo_sincronizada(&mut self, cx: &mut Context<Self>) {
        if let Some(archivo) = self.resultado_letra_archivo() {
            let clave = self.letras_estado.clave.clone().or_else(|| {
                self.consulta_letras()
                    .map(|consulta| cache_letras::clave(&consulta))
            });
            if let Some(clave) = clave {
                self.fijar_pin_letras(clave, ID_LETRA_ARCHIVO, cx);
            }
            con_letra_archivo(&mut self.letras_estado.resultados, Some(archivo.clone()));
            self.letras_estado.fase = FaseLetras::Listo;
            self.letras_estado.seleccion = Some(archivo);
            self.letras_estado.desde_cache = false;
        }
        self.elegir_pestana_letras(PestanaLetras::Sincronizadas, cx);
    }

    pub(crate) fn elegir_letra(&mut self, indice: usize, cx: &mut Context<Self>) {
        let Some(resultado) = self.letras_estado.resultados.get(indice).cloned() else {
            return;
        };
        let Some(clave) = self.letras_estado.clave.clone() else {
            return;
        };
        self.fijar_pin_letras(clave, resultado.letra.id, cx);
        self.letras_estado.fase = FaseLetras::Listo;
        self.letras_estado.seleccion = Some(resultado);
        self.letras_estado.desde_cache = false;
        self.letras_visibles = true;
        self.ajustes.letras_visibles = true;
        self.pestana_letras = PestanaLetras::Sincronizadas;
        self.ajustes.pestana_letras = PestanaLetras::Sincronizadas;
        self.persistir_ajustes(cx);
        self.limpiar_seguimiento_letras();
        self.scroll_letra_sinc
            .set_offset(Point::new(px(0.0), px(0.0)));
        self.cerrar_modal_letras(cx);
        cx.notify();
    }

    fn asegurar_cursor_letras_visible(&self, indice: usize) {
        let Some(modal) = self.modal_elegir_letra.as_ref() else {
            return;
        };
        let elemento = modal.bounds_resultados.borrow().get(indice).copied();
        let Some(elemento) = elemento else {
            return;
        };
        let vista = modal.scroll.bounds();
        if f32::from(vista.size.height) <= 0.0 {
            return;
        }
        let offset = modal.scroll.offset();
        let limite = modal.scroll.max_offset().y;
        if let Some(nuevo) =
            crate::comps::foco::desplazamiento_a_visible(vista, elemento, offset, limite)
            && nuevo != offset
        {
            modal.scroll.set_offset(nuevo);
        }
    }

    pub(crate) fn manejar_tecla_elegir_letra(
        &mut self,
        clave: &str,
        mods: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(modal) = self.modal_elegir_letra.as_ref() else {
            return false;
        };
        let input = modal.input.clone();
        let input_foco = input.read(cx).focus_handle(cx);
        let foco_panel = modal.foco_panel.clone();
        let foco_lista = modal.foco_lista.clone();
        let foco_buscar = modal.foco_buscar.clone();
        let foco_cerrar = modal.foco_cerrar.clone();
        let lista_activa = modal.lista_activa;
        let cursor = modal.cursor;
        let en_input = input_foco.is_focused(window);
        let en_lista = foco_lista.is_focused(window);
        let sin_mods = !mods.control && !mods.shift && !mods.alt && !mods.platform;
        let hay_lista = self.letras_estado.fase == FaseLetras::Listo
            && !self.letras_estado.resultados.is_empty();

        if clave == "escape" && sin_mods {
            if lista_activa || en_lista {
                if let Some(modal) = self.modal_elegir_letra.as_mut() {
                    modal.lista_activa = false;
                    modal.cursor = None;
                }
                window.focus(&foco_panel, cx);
                cx.notify();
                return true;
            }
            self.cerrar_modal_letras(cx);
            let foco = if self.estado_pantalla
                != crate::ui::reproductor::pantalla_completa::EstadoPantalla::Cerrada
            {
                self.foco_buscar_letras.clone()
            } else {
                self.foco_raiz.clone()
            };
            window.focus(&foco, cx);
            return true;
        }

        let mut focos: Vec<FocusHandle> = vec![input_foco.clone(), foco_buscar.clone()];
        if hay_lista {
            focos.push(foco_lista.clone());
        }
        focos.push(foco_cerrar.clone());

        if clave == "tab" && !mods.control && !mods.alt && !mods.platform {
            self.activar_modo_teclado(cx);
            if let Some(modal) = self.modal_elegir_letra.as_mut() {
                modal.lista_activa = false;
                modal.cursor = None;
            }
            let actual = focos.iter().position(|foco| foco.is_focused(window));
            let delta = if mods.shift { -1isize } else { 1isize };
            let nuevo = match actual {
                Some(indice) => {
                    (indice as isize + delta).rem_euclid(focos.len() as isize) as usize
                }
                None => 0,
            };
            if focos[nuevo] == input_foco {
                let valor = input.read(cx).value().to_string();
                enfocar_al_final(&input, &valor, window, cx);
            } else {
                window.focus(&focos[nuevo], cx);
            }
            cx.notify();
            return true;
        }

        if clave == "enter" && sin_mods && en_input {
            self.confirmar_busqueda_modal_letras(cx);
            return true;
        }

        if matches!(clave, "enter" | "space") && sin_mods && !en_input {
            if en_lista && clave == "enter" {
                let total = self.letras_estado.resultados.len();
                if total > 0 {
                    if lista_activa {
                        let indice = cursor.unwrap_or(0).min(total - 1);
                        self.elegir_letra(indice, cx);
                    } else {
                        let inicial = cursor
                            .filter(|indice| *indice < total)
                            .or_else(|| {
                                let id = self
                                    .modal_elegir_letra
                                    .as_ref()
                                    .and_then(|modal| modal.seleccion)
                                    .or_else(|| {
                                        self.letras_estado
                                            .seleccion
                                            .as_ref()
                                            .map(|seleccion| seleccion.letra.id)
                                    });
                                id.and_then(|id| {
                                    self.letras_estado
                                        .resultados
                                        .iter()
                                        .position(|resultado| resultado.letra.id == id)
                                })
                            })
                            .unwrap_or(0);
                        if let Some(modal) = self.modal_elegir_letra.as_mut() {
                            modal.lista_activa = true;
                            modal.cursor = Some(inicial);
                        }
                        self.asegurar_cursor_letras_visible(inicial);
                        cx.notify();
                    }
                }
                return true;
            }
            if en_lista {
                return true;
            }
            if foco_buscar.is_focused(window) {
                if clave == "enter" {
                    self.confirmar_busqueda_modal_letras(cx);
                }
            } else if foco_cerrar.is_focused(window) {
                self.cerrar_modal_letras(cx);
                let foco = if self.estado_pantalla
                    != crate::ui::reproductor::pantalla_completa::EstadoPantalla::Cerrada
                {
                    self.foco_buscar_letras.clone()
                } else {
                    self.foco_raiz.clone()
                };
                window.focus(&foco, cx);
            }
            return true;
        }

        let es_movimiento = matches!(
            clave,
            "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
        ) && !mods.control
            && !mods.alt
            && !mods.platform;
        if es_movimiento {
            let sale_vertical_input =
                self.modo_teclado && sin_mods && matches!(clave, "up" | "down");
            if en_input && !sale_vertical_input {
                return false;
            }
            if en_lista && lista_activa {
                let total = self.letras_estado.resultados.len();
                if total > 0 {
                    let actual = cursor.unwrap_or(0).min(total - 1);
                    if let Some(nuevo) = crate::ui::seleccion::mover_cursor(
                        clave,
                        Some(actual),
                        total,
                        1,
                        false,
                    ) && nuevo != actual
                    {
                        if let Some(modal) = self.modal_elegir_letra.as_mut() {
                            modal.cursor = Some(nuevo);
                        }
                        self.asegurar_cursor_letras_visible(nuevo);
                        cx.notify();
                    }
                }
                return true;
            }
            if matches!(clave, "up" | "down" | "left" | "right") {
                let atras = matches!(clave, "up" | "left");
                if let Some(foco) =
                    crate::comps::foco::foco_circular(&focos, window, atras)
                {
                    if let Some(modal) = self.modal_elegir_letra.as_mut() {
                        modal.lista_activa = false;
                        modal.cursor = None;
                    }
                    if foco == input_foco {
                        let valor = input.read(cx).value().to_string();
                        enfocar_al_final(&input, &valor, window, cx);
                    } else {
                        window.focus(&foco, cx);
                    }
                    self.activar_modo_teclado(cx);
                    cx.notify();
                }
            }
            return true;
        }

        if en_input {
            return false;
        }
        true
    }

    pub(crate) fn render_modal_elegir_letra(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.modal_elegir_letra.as_ref()?;
        let input = modal.input.clone();
        let seleccion_id = modal.seleccion;
        let foco_panel = modal.foco_panel.clone();
        let foco_cerrar = modal.foco_cerrar.clone();
        let foco_buscar = modal.foco_buscar.clone();
        let foco_lista = modal.foco_lista.clone();
        let scroll = modal.scroll.clone();
        let cerrando = modal.cerrando;
        let generacion = modal.generacion;
        let lista_activa = modal.lista_activa;
        let cursor_lista = modal.cursor;
        let bounds_resultados = modal.bounds_resultados.clone();
        let paleta = self.paleta_modal(cx);
        let acento = color(paleta.acento);
        let texto_c = color(paleta.texto);
        let tenue_c = color(paleta.texto_tenue);
        let borde_c = color(paleta.borde);
        let panel_c = color(paleta.panel);
        let panel_alt_c = color(paleta.panel_alt);
        let sobre_acento = color(paleta.sobre_acento);
        let acento_opaco = Hsla { a: 0.0, ..acento };
        let acento_hover = Hsla { a: 0.14, ..acento };
        let debil = cx.entity().downgrade();

        let titulo_pista = self
            .cola
            .actual()
            .map(|pista| pista.titulo.clone())
            .unwrap_or_default();
        let fase = self.letras_estado.fase;
        let resultados = &self.letras_estado.resultados;
        let seleccionada_id = self.letras_estado.seleccion.as_ref().map(|r| r.letra.id);
        let buscando = fase == FaseLetras::Buscando;

        let debil_cerrar = debil.clone();
        let foco_retorno = if self.estado_pantalla
            != crate::ui::reproductor::pantalla_completa::EstadoPantalla::Cerrada
        {
            self.foco_buscar_letras.clone()
        } else {
            self.foco_raiz.clone()
        };
        let cerrar = boton_cerrar_modal(
            "elegir_letra_cerrar",
            cadena(Clave::ComunCerrar),
            &paleta,
            Some(foco_cerrar),
            move |_, window, cx| {
                debil_cerrar
                    .update(cx, |this, cx| this.cerrar_modal_letras(cx))
                    .ok();
                window.focus(&foco_retorno, cx);
            },
        );
        let debil_buscar = debil.clone();
        let buscar = BotonRetro::nuevo("elegir_letra_buscar", cadena(Clave::ComunBuscarMayus))
            .icono(crate::recursos::RUTA_ICONO_BUSCAR_WEB)
            .tamano(TamanoBoton::Sm)
            .colores(ColoresBoton {
                background: acento,
                foreground: sobre_acento,
                hover_background: acento,
                border: None,
            })
            .foco(foco_buscar)
            .deshabilitado(buscando)
            .on_click(move |_, _, cx| {
                debil_buscar
                    .update(cx, |this, cx| this.confirmar_busqueda_modal_letras(cx))
                    .ok();
            });

        let contenido: AnyElement = match fase {
            FaseLetras::Buscando | FaseLetras::Inactivo => mensaje_letras(
                cadena(Clave::LetrasBuscando),
                cadena(Clave::LetrasConsultandoDetalle),
                tenue_c,
            ),
            FaseLetras::SinConexion => mensaje_letras(
                cadena(Clave::LetrasSinConexion),
                cadena(Clave::LetrasConexionDetalle),
                tenue_c,
            ),
            FaseLetras::SinResultados => mensaje_letras(
                cadena(Clave::LetrasSinResultados),
                cadena(Clave::LetrasSinResultadosDetalle),
                tenue_c,
            ),
            FaseLetras::Listo if resultados.is_empty() => mensaje_letras(
                cadena(Clave::LetrasSinResultados),
                cadena(Clave::LetrasSinResultadosDetalle),
                tenue_c,
            ),
            FaseLetras::Listo => {
                let mut lista = div().flex().flex_col().gap(px(ESPACIO_M)).w_full();
                for (indice, resultado) in resultados.iter().enumerate() {
                    let en_uso = seleccionada_id == Some(resultado.letra.id);
                    let elegida = seleccion_id.map_or(en_uso, |id| id == resultado.letra.id);
                    let es_cursor = lista_activa && cursor_lista == Some(indice);
                    let es_archivo = resultado.letra.id == ID_LETRA_ARCHIVO;
                    let id_resultado = resultado.letra.id;
                    let debil_tarjeta = debil.clone();
                    let debil_usar = debil.clone();
                    let boton = if elegida {
                        let etiqueta = if en_uso {
                            cadena(Clave::LetrasEnUso)
                        } else {
                            cadena(Clave::LetrasUsarEsta)
                        };
                        Some(
                            BotonRetro::nuevo(
                                SharedString::from(format!("letra_usar_{indice}")),
                                etiqueta,
                            )
                            .tamano(TamanoBoton::Sm)
                            .colores(if en_uso {
                                ColoresBoton {
                                    background: acento,
                                    foreground: sobre_acento,
                                    hover_background: acento,
                                    border: None,
                                }
                            } else {
                                ColoresBoton {
                                    background: acento_opaco,
                                    foreground: acento,
                                    hover_background: acento_hover,
                                    border: Some(acento),
                                }
                            })
                            .on_click(move |_, _, cx| {
                                debil_usar
                                    .update(cx, |this, cx| this.elegir_letra(indice, cx))
                                    .ok();
                            }),
                        )
                    } else {
                        None
                    };
                    let mut tarjeta = div()
                        .id(SharedString::from(format!("letra_resultado_{indice}")))
                        .relative()
                        .w_full()
                        .p(px(ESPACIO_M))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(if elegida { acento } else { borde_c })
                        .bg(if elegida || es_cursor {
                            panel_alt_c
                        } else {
                            panel_c
                        })
                        .on_click(move |_, _, cx| {
                            debil_tarjeta
                                .update(cx, |this, cx| {
                                    if let Some(modal) = this.modal_elegir_letra.as_mut() {
                                        modal.seleccion = Some(id_resultado);
                                        modal.lista_activa = false;
                                        modal.cursor = None;
                                        cx.notify();
                                    }
                                })
                                .ok();
                        });
                    if es_archivo {
                        let mut fila = div()
                            .flex()
                            .items_center()
                            .gap(px(ESPACIO_M))
                            .w_full()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .truncate()
                                    .font_family(FAMILIA_FUENTE)
                                    .text_size(px(TEXTO_M))
                                    .text_color(texto_c)
                                    .child(cadena(Clave::LetrasPestanaArchivo)),
                            );
                        if let Some(boton) = boton {
                            fila = fila.child(boton);
                        }
                        tarjeta = tarjeta.child(fila);
                    } else {
                        let sincronizada = resultado.letra.sincronia == Sincronia::Linea;
                        let insignia = if sincronizada {
                            cadena(Clave::LetrasSincronizada)
                        } else {
                            cadena(Clave::LetrasSinSincronizar)
                        };
                        let interprete = if resultado.letra.album.trim().is_empty() {
                            resultado.letra.artista.clone()
                        } else {
                            format!("{} — {}", resultado.letra.artista, resultado.letra.album)
                        };
                        let total = crate::utils::formatear::duracion(Duration::from_millis(
                            resultado.letra.duracion_ms,
                        ));
                        let mut datos = div()
                            .flex()
                            .flex_col()
                            .gap(px(ESPACIO_S))
                            .min_w(px(0.0))
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(ESPACIO_S))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .truncate()
                                            .font_family(FAMILIA_FUENTE)
                                            .text_size(px(TEXTO_M))
                                            .text_color(texto_c)
                                            .child(resultado.letra.titulo.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(TEXTO_S))
                                            .text_color(if sincronizada { acento } else { tenue_c })
                                            .child(insignia),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXTO_S))
                                    .text_color(tenue_c)
                                    .truncate()
                                    .child(interprete),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXTO_S))
                                    .text_color(tenue_c)
                                    .child(total),
                            );
                        let previa = vista_previa(resultado);
                        if !previa.is_empty() {
                            let mut lineas_previas = div().flex().flex_col();
                            for linea in previa {
                                lineas_previas = lineas_previas.child(
                                    div()
                                        .text_size(px(TEXTO_M))
                                        .line_height(px(crate::tema::alto_linea(
                                            TEXTO_M,
                                            crate::tema::INTERLINEADO_TITULO,
                                        )))
                                        .text_color(tenue_c)
                                        .truncate()
                                        .child(linea),
                                );
                            }
                            datos = datos.child(lineas_previas);
                        }
                        tarjeta = tarjeta.child(datos);
                        if let Some(boton) = boton {
                            tarjeta = tarjeta.child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .w_full()
                                    .mt(px(ESPACIO_S))
                                    .child(boton),
                            );
                        }
                    }
                    if es_cursor {
                        tarjeta = tarjeta.child(anillo_foco_pixelado(2.0));
                    }
                    lista = lista.child(tarjeta);
                }
                let bounds_lista = bounds_resultados.clone();
                lista = lista.on_children_prepainted(move |bounds, _, _| {
                    *bounds_lista.borrow_mut() = bounds;
                });
                let handle_rueda = scroll.clone();
                let handle_barra = scroll.clone();
                let handle_sombras = scroll.clone();
                let enfocada_lista =
                    crate::comps::foco::anillo_visible(Some(&foco_lista), window);
                let mut zona = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .child(
                        div()
                            .id("resultados-letras-scroll")
                            .relative()
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .track_focus(&foco_lista)
                            .px(px(ESPACIO_L))
                            .pb(px(ESPACIO_L))
                            .child(lista),
                    )
                    .child(RuedaSuave::nueva("rueda_resultados_letras", handle_rueda))
                    .child(sombras_scroll_dinamicas_inset(
                        handle_sombras,
                        crate::comps::tokens::panel(),
                        crate::tema::RECORTE_MODAL,
                    ))
                    .child(BarraScroll::vertical_con_acento(
                        "barra_resultados_letras",
                        handle_barra,
                        acento,
                    ));
                if enfocada_lista {
                    zona = zona.child(marco_pixelado(acento, 2.0, 2.0));
                }
                zona.into_any_element()
            }
        };

        let campo = campo_texto("campo_busqueda_letras", &input, acento, cx);
        let atribucion = {
            let debil = debil.clone();
            div()
                .flex()
                .justify_center()
                .w_full()
                .px(px(ESPACIO_L))
                .pb(px(ESPACIO_M))
                .child(
                    div()
                        .id("atribucion_letras")
                        .flex()
                        .items_center()
                        .gap(px(ESPACIO_S))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(TEXTO_S))
                        .text_color(tenue_c)
                        .on_click(move |_, _, _cx| {
                            let _ = &debil;
                            crate::utils::enlace::abrir(crate::letras::lrclib::ENLACE_LRCLIB);
                        })
                        .child(
                            svg()
                                .path(RUTA_ICONO_ENLACE)
                                .size(px(ICONO_S))
                                .flex_shrink_0()
                                .text_color(tenue_c),
                        )
                        .child(cadena(Clave::LetrasDeLrclib)),
                )
        };

        let panel = panel_modal_con_acento(acento)
            .w(px(640.0))
            .max_h(alto_modal(window, 580.0))
            .track_focus(&foco_panel)
            .flex()
            .flex_col()
            .child(cabecera_modal(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ESPACIO_S))
                    .min_w(px(0.0))
                    .child(titulo_modal(cadena(Clave::LetrasEncontradas), acento))
                    .child(
                        div()
                            .text_size(px(TEXTO_M))
                            .text_color(tenue_c)
                            .truncate()
                            .child(titulo_pista),
                    ),
                cerrar,
            ))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(ESPACIO_M))
                    .px(px(ESPACIO_L))
                    .pb(px(ESPACIO_M))
                    .child(div().flex_1().min_w(px(0.0)).child(campo))
                    .child(buscar),
            )
            .child(div().w_full().flex().flex_col().flex_1().min_h(px(0.0)).child(contenido))
            .child(div().flex_shrink_0().child(atribucion));

        let overlay = modal_animado(
            SharedString::from(format!("elegir_letra_{generacion}")),
            cerrando,
            panel,
            window,
            cx,
        );
        let _ = foco_lista;
        Some(overlay.into_any_element())
    }
}

/// Bloque centrado de mensaje para estados de letras.
fn mensaje_letras(titulo: &str, detalle: &str, color: Hsla) -> AnyElement {
    let mut col = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(ESPACIO_S))
        .flex_1()
        .w_full()
        .h_full()
        .px(px(ESPACIO_L))
        .text_color(color)
        .child(div().text_size(px(TEXTO_M)).child(titulo.to_string()));
    if !detalle.is_empty() {
        col = col.child(
            div()
                .text_size(px(TEXTO_M))
                .child(detalle.to_string()),
        );
    }
    col.into_any_element()
}

#[cfg(test)]
mod pruebas {
    use super::{
        ID_LETRA_ARCHIVO, con_letra_archivo, consulta_sugerida, indice_linea_activa,
        mover_cursor_letras, resultado_archivo,
    };
    use crate::coleccion::escaner::ARTISTA_DESCONOCIDO;
    use crate::coleccion::models::Pista;
    use crate::letras::modelo::{Letra, LineaLetra, ResultadoBusqueda, Sincronia};
    use crate::letras::servicio;

    #[test]
    fn el_cursor_de_letras_respeta_los_limites_del_karaoke() {
        assert_eq!(mover_cursor_letras(0, 4, "up"), Some(0));
        assert_eq!(mover_cursor_letras(0, 4, "down"), Some(1));
        assert_eq!(mover_cursor_letras(3, 4, "down"), Some(3));
        assert_eq!(mover_cursor_letras(2, 4, "pageup"), Some(0));
        assert_eq!(mover_cursor_letras(1, 9, "pagedown"), Some(6));
        assert_eq!(mover_cursor_letras(2, 4, "home"), Some(0));
        assert_eq!(mover_cursor_letras(0, 4, "end"), Some(3));
        assert_eq!(mover_cursor_letras(0, 0, "down"), None);
        assert_eq!(mover_cursor_letras(0, 4, "enter"), None);
    }

    #[test]
    fn la_linea_activa_es_la_ultima_que_ya_empezo() {
        let lineas = vec![
            LineaLetra {
                inicio_ms: 1000,
                texto: "uno".into(),
                instrumental: false,
            },
            LineaLetra {
                inicio_ms: 3000,
                texto: "dos".into(),
                instrumental: false,
            },
        ];
        assert_eq!(indice_linea_activa(&lineas, 0), None);
        assert_eq!(indice_linea_activa(&lineas, 1000), Some(0));
        assert_eq!(indice_linea_activa(&lineas, 2999), Some(0));
        assert_eq!(indice_linea_activa(&lineas, 3000), Some(1));
        assert_eq!(indice_linea_activa(&lineas, 99999), Some(1));
    }

    fn pista_base(titulo: &str, artista: &str, album: &str) -> Pista {
        Pista {
            ruta: std::path::PathBuf::from("cancion.flac"),
            titulo: titulo.into(),
            artista: artista.into(),
            album: album.into(),
            album_artista: String::new(),
            album_artista_tag: String::new(),
            numero: 1,
            duracion: std::time::Duration::from_secs(60),
            agregado: 0,
            anio: None,
            generos: Vec::new(),
            formato: "FLAC".into(),
            tasa: None,
            frecuencia: None,
            caratula: None,
            caratula_grande: None,
            tiene_letra: false,
        }
    }

    #[test]
    fn la_consulta_inicial_no_repite_metadatos() {
        let pista = pista_base("Titulo", ARTISTA_DESCONOCIDO, "Album");
        assert_eq!(consulta_sugerida(&pista), "Titulo Album");
        let repetida = pista_base("Mismo", "Mismo", "Mismo");
        assert_eq!(consulta_sugerida(&repetida), "Mismo");
    }

    #[test]
    fn la_letra_del_archivo_va_primero_y_se_elige_por_defecto() {
        let pista = pista_base("Titulo", "Artista", "Album");
        let archivo = resultado_archivo(
            &pista,
            "[00:15.05]<00:15.054>Hanging <00:15.726>round",
        )
        .expect("LRC incrustado sincronizado");
        assert_eq!(archivo.letra.id, ID_LETRA_ARCHIVO);
        assert_eq!(archivo.letra.sincronia, Sincronia::Linea);
        assert_eq!(archivo.letra.lineas[1].texto, "Hanging round");

        let lrclib = ResultadoBusqueda {
            letra: Letra {
                id: 7,
                titulo: "Titulo".to_string(),
                artista: "Artista".to_string(),
                album: "Album".to_string(),
                duracion_ms: 60_000,
                sincronia: Sincronia::Linea,
                lineas: Vec::new(),
                enlace: String::new(),
                creada: 0,
            },
            instrumental: false,
        };
        let mut resultados = vec![lrclib];
        con_letra_archivo(&mut resultados, Some(archivo));

        assert_eq!(resultados[0].letra.id, ID_LETRA_ARCHIVO);
        assert_eq!(
            servicio::elegir(&resultados, None).unwrap().letra.id,
            ID_LETRA_ARCHIVO
        );
        assert_eq!(servicio::elegir(&resultados, Some(7)).unwrap().letra.id, 7);
        assert_eq!(
            servicio::elegir(&resultados, Some(ID_LETRA_ARCHIVO))
                .unwrap()
                .letra
                .id,
            ID_LETRA_ARCHIVO
        );

        // La letra sin marcas de tiempo no se ofrece como sincronizada.
        assert!(resultado_archivo(&pista, "Solo texto\nen dos líneas").is_none());
    }
}

