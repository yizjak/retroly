//! Integración de escritorio del shell GPUI: instancia única, archivos
//! externos con cola temporal, observador de carpetas y controles del sistema.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{AppContext as _, Context, Window};

use crate::coleccion::metadata;
use crate::coleccion::models::Pista;
use crate::ui::raiz::{EstadoCarga, Raiz};
use crate::idioma::artista_visible;
use crate::play::cola::Cola;
use crate::sesion::OrigenCola;
use crate::utils::barra_tareas::{BarraTareas, EventoBarra};
use crate::utils::controles_media::{ControlesMedia, EventoMedia, InfoPista};
use crate::utils::observador::ObservadorCarpetas;

const MS_SONDEO_ARCHIVOS: u64 = 250;
const MS_SONDEO_OBSERVADOR: u64 = 300;
const MS_SONDEO_CARPETAS: u64 = 30_000;
const MS_SONDEO_SISTEMAS: u64 = 100;
const MS_ESPERA_ENERGIA: u64 = 100;
const MS_MIN_COMPROBACION: u64 = 2000;

impl Raiz {
    // -----------------------------------------------------------------
    // Instancia única: archivos abiertos desde otra instancia
    // -----------------------------------------------------------------

    pub(super) fn iniciar_sondeo_archivos(&mut self, cx: &mut Context<Self>) {
        let Some(receptor) = self.receptor_archivos.take() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(MS_SONDEO_ARCHIVOS))
                    .await;
                let mut rutas = Vec::new();
                let mut aviso = false;
                while let Ok(mas) = receptor.try_recv() {
                    aviso = true;
                    rutas.extend(mas);
                }
                let vivo = if !aviso {
                    true
                } else {
                    this.update(cx, |this, cx| {
                        this.activar_ventana_adecuada(cx);
                        if !rutas.is_empty() {
                            this.abrir_archivos(rutas, cx);
                        }
                    })
                    .is_ok()
                };
                if !vivo {
                    break;
                }
            }
        })
        .detach();
    }

    /// Recibe los avisos del sistema sobre el ahorro de batería y refresca la
    /// UI cuando cambia, para forzar el monitor de tres puntos sin tocar el
    /// ajuste.
    pub(super) fn iniciar_vigilancia_energia(&mut self, cx: &mut Context<Self>) {
        let (emisor, receptor) = std::sync::mpsc::channel();
        self.vigilancia_energia = Some(crate::utils::energia::VigilanciaEnergia::nueva(emisor));
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(MS_ESPERA_ENERGIA))
                    .await;
                let mut ahorro = None;
                loop {
                    match receptor.try_recv() {
                        Ok(valor) => ahorro = Some(valor),
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                    }
                }
                let Some(ahorro) = ahorro else {
                    continue;
                };
                let vivo = this
                    .update(cx, |this, cx| {
                        if this.ahorro_bateria != ahorro {
                            this.ahorro_bateria = ahorro;
                            this.onda_intensidad = 0.0;
                            this.onda_instante = None;
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !vivo {
                    break;
                }
            }
        })
        .detach();
    }

    /// Ventana dueña de los diálogos nativos (la mini si está abierta; si no,
    /// la principal).
    pub(super) fn dueno_dialogos(&self, cx: &mut Context<Self>) -> Option<isize> {
        let manejador = self.mini_handle.unwrap_or(self.ventana_principal);
        manejador
            .update(cx, |_, window, _| {
                crate::utils::ventana::identificador_nativo(window)
            })
            .ok()
            .flatten()
    }

    pub(super) fn activar_ventana_adecuada(&mut self, cx: &mut Context<Self>) {
        if let Some(manejador) = self.mini_handle {
            let _ = manejador.update(cx, |_, window, _| {
                crate::utils::ventana::mostrar_ventana(window);
            });
            return;
        }
        let foco = self.foco_raiz.clone();
        let _ = self.ventana_principal.update(cx, |_, window, cx| {
            crate::utils::ventana::mostrar_ventana(window);
            window.activate_window();
            window.focus(&foco, cx);
        });
    }

    // -----------------------------------------------------------------
    // Cola temporal de archivos externos
    // -----------------------------------------------------------------

    pub(super) fn abrir_archivos(
        &mut self,
        rutas: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let mut unicas: Vec<PathBuf> = Vec::new();
        for ruta in rutas {
            if !unicas.contains(&ruta)
                && crate::utils::instancia::extension_soportada(&ruta)
                && ruta.is_file()
            {
                unicas.push(ruta);
            }
        }
        if unicas.is_empty() {
            return;
        }

        let indices: Vec<Option<(usize, usize)>> = unicas
            .iter()
            .map(|ruta| {
                self.coleccion.albums.iter().enumerate().find_map(|(a, album)| {
                    album
                        .pistas
                        .iter()
                        .position(|pista| &pista.ruta == ruta)
                        .map(|p| (a, p))
                })
            })
            .collect();

        if indices.iter().all(Option::is_some) {
            if unicas.len() == 1 {
                if !self.cola_temporal
                    && self
                        .cola
                        .actual()
                        .is_some_and(|pista| pista.ruta == unicas[0])
                {
                    // La pista ya es la actual: si suena, no se reinicia; si
                    // está en pausa (o solo restaurada tras arrancar), suena.
                    if self.motor.as_ref().is_some_and(|motor| !motor.esta_vacia()) {
                        if !self.reproduciendo {
                            self.alternar_reproduccion(cx);
                        }
                        return;
                    }
                }
                if let Some((album, pista)) = indices[0] {
                    self.salir_cola_temporal();
                    self.reproducir_pista(album, pista, cx);
                    return;
                }
            } else {
                let pistas: Vec<Pista> = indices
                    .iter()
                    .flatten()
                    .filter_map(|(album, pista)| {
                        self.coleccion
                            .albums
                            .get(*album)
                            .and_then(|datos| datos.pistas.get(*pista))
                            .cloned()
                    })
                    .collect();
                if !pistas.is_empty() {
                    self.salir_cola_temporal();
                    self.origen_cola = OrigenCola::Ninguno;
                    self.cola = Cola::nueva(pistas);
                    self.cola.ir_a(0);
                    self.reproducir_cola_actual(cx);
                    return;
                }
            }
        }

        if self.cola_temporal {
            let todo_presente = unicas
                .iter()
                .all(|ruta| self.cola.pistas().iter().any(|pista| &pista.ruta == ruta));
            if todo_presente {
                return;
            }
        } else {
            self.sesion_temporal = Some(self.sesion_guardada.clone());
            self.cola_temporal = true;
        }

        self.bucle = false;
        self.repetir_actual = false;
        self.restauracion_pendiente = None;

        let mut resueltas: Vec<Option<Pista>> = Vec::with_capacity(unicas.len());
        let mut externas: Vec<PathBuf> = Vec::new();
        let mut indices_externas: Vec<usize> = Vec::new();
        for (indice, ruta) in unicas.iter().enumerate() {
            if let Some(pista) = self.pista_por_ruta_ref(ruta).cloned() {
                resueltas.push(Some(pista));
            } else {
                resueltas.push(None);
                externas.push(ruta.clone());
                indices_externas.push(indice);
            }
        }
        if externas.is_empty() {
            let pistas = resueltas.into_iter().flatten().collect();
            self.establecer_cola_temporal(pistas, cx);
            return;
        }
        cx.spawn(async move |this, cx| {
            let leidas = cx
                .background_spawn(async move {
                    externas
                        .into_iter()
                        .map(|ruta| metadata::leer_pista(&ruta))
                        .collect::<Vec<Pista>>()
                })
                .await;
            this.update(cx, move |this, cx| {
                for (indice, pista) in indices_externas.into_iter().zip(leidas) {
                    resueltas[indice] = Some(pista);
                }
                let pistas = resueltas.into_iter().flatten().collect();
                this.establecer_cola_temporal(pistas, cx);
            })
            .ok();
        })
        .detach();
    }

    fn establecer_cola_temporal(&mut self, pistas: Vec<Pista>, cx: &mut Context<Self>) {
        if !self.cola_temporal || pistas.is_empty() {
            return;
        }
        self.origen_cola = OrigenCola::Ninguno;
        self.cola = Cola::nueva(pistas);
        self.reproducir_cola_actual(cx);
    }

    pub(super) fn salir_cola_temporal(&mut self) {
        self.cola_temporal = false;
        if let Some(previa) = self.sesion_temporal.take() {
            self.bucle = previa.bucle;
            self.repetir_actual = previa.repetir_actual;
        }
    }

    pub(super) fn terminar_cola_temporal(&mut self, cx: &mut Context<Self>) {
        let Some(previa) = self.sesion_temporal.take() else {
            self.cola_temporal = false;
            return;
        };
        self.cola_temporal = false;
        self.bucle = previa.bucle;
        self.repetir_actual = previa.repetir_actual;
        if let Some(motor) = &self.motor {
            motor.detener();
        }
        self.cola = Cola::default();
        self.origen_cola = OrigenCola::Ninguno;
        self.reproduciendo = false;
        self.posicion = Duration::ZERO;
        self.instante_posicion = std::time::Instant::now();
        self.restauracion_pendiente = Some(previa);
        self.restaurar_cola(cx);
        self.sincronizar_sistemas();
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Observador de carpetas
    // -----------------------------------------------------------------

    pub(super) fn reiniciar_observador(&mut self, cx: &mut Context<Self>) {
        self.observador_carpetas = None;
        self.generacion_observador = self.generacion_observador.wrapping_add(1);
        if !self.ajustes.detectar_cambios {
            return;
        }
        let carpetas = self.ajustes.carpetas();
        if carpetas.is_empty() {
            return;
        }
        let (observador, receptor) = ObservadorCarpetas::nuevo(&carpetas);
        self.observador_carpetas = Some(observador);
        let generacion = self.generacion_observador;
        // Avisos del watcher.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(MS_SONDEO_OBSERVADOR))
                    .await;
                let mut hay_cambio = false;
                loop {
                    match receptor.try_recv() {
                        Ok(()) => hay_cambio = true,
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                    }
                }
                if hay_cambio {
                    let vivo = this
                        .update(cx, |this, cx| {
                            if this.generacion_observador != generacion {
                                return false;
                            }
                            this.comprobar_cambios(cx);
                            true
                        })
                        .unwrap_or(false);
                    if !vivo {
                        return;
                    }
                }
            }
        })
        .detach();
        // Respaldo por sondeo para montajes de red y watchers caídos.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(MS_SONDEO_CARPETAS))
                    .await;
                let vivo = this
                    .update(cx, |this, cx| {
                        if this.generacion_observador != generacion {
                            return false;
                        }
                        let degradado = this
                            .observador_carpetas
                            .as_ref()
                            .is_none_or(ObservadorCarpetas::requiere_sondeo);
                        if degradado {
                            this.comprobar_cambios(cx);
                        }
                        true
                    })
                    .unwrap_or(false);
                if !vivo {
                    return;
                }
            }
        })
        .detach();
    }

    /// Comprobación incremental silenciosa: refresca la colección sin tapar la
    /// vista con el estado de escaneo (la colección actual sigue visible).
    pub(super) fn comprobar_cambios(&mut self, cx: &mut Context<Self>) {
        if !self.ajustes.detectar_cambios {
            return;
        }
        if self.escaneando {
            self.comprobacion_pendiente = true;
            return;
        }
        if let Some(ultima) = self.ultima_comprobacion {
            if ultima.elapsed() < Duration::from_millis(MS_MIN_COMPROBACION) {
                return;
            }
        }
        self.ultima_comprobacion = Some(Instant::now());
        self.iniciar_comprobacion(cx);
    }

    pub(super) fn iniciar_comprobacion(&mut self, cx: &mut Context<Self>) {
        if !self.ajustes.detectar_cambios {
            return;
        }
        if self.escaneando {
            self.comprobacion_pendiente = true;
            return;
        }
        let carpetas = self.ajustes.carpetas();
        if carpetas.is_empty() {
            return;
        }
        self.escaneando = true;
        self.escaneo_segundo_plano = false;
        self.generacion_escaneo = self.generacion_escaneo.wrapping_add(1);
        let generacion = self.generacion_escaneo;
        let previa = Arc::clone(&self.coleccion);
        let huellas = Arc::clone(&self.huellas);
        // El aviso solo aparece si el escaneo tarda: un cambio suelto no debe
        // hacer parpadear el indicador.
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            this.update(cx, |this, cx| {
                if this.generacion_escaneo == generacion && this.escaneando {
                    this.escaneo_segundo_plano = true;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        self.tarea_escaneo = Some(cx.spawn(async move |this, cx| {
            let resultado = cx
                .background_spawn(async move {
                    crate::coleccion::escaner::escanear_incremental(&carpetas, &previa, &huellas)
                })
                .await;
            this.update(cx, |this, cx| {
                if this.generacion_escaneo != generacion {
                    return;
                }
                this.escaneo_segundo_plano = false;
                if !resultado.abortado {
                    if resultado.cambios > 0 {
                        this.huellas = Arc::new(resultado.huellas);
                        this.reemplazar_coleccion(Arc::new(resultado.coleccion), cx);
                        this.reconciliar_cola(cx);
                        this.guardar_indice(cx);
                    }
                    this.estado = if this.coleccion.albums.is_empty() {
                        EstadoCarga::Vacio
                    } else {
                        EstadoCarga::Listo
                    };
                }
                this.terminar_escaneo(cx);
            })
            .ok();
        }));
    }

    pub(super) fn terminar_escaneo(&mut self, cx: &mut Context<Self>) {
        self.escaneando = false;
        self.escaneo_segundo_plano = false;
        if let Some(modal) = &mut self.ajustes_modal {
            modal.escaneando = false;
        }
        let pendiente = std::mem::take(&mut self.comprobacion_pendiente);
        if pendiente && self.ajustes.detectar_cambios {
            self.iniciar_comprobacion(cx);
        }
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Barra de tareas (Windows) y controles multimedia (SMTC/MPRIS)
    // -----------------------------------------------------------------

    /// Crea los botones de la miniatura y los controles multimedia del sistema
    /// con la primera ventana que renderice, y arranca el sondeo de sus eventos.
    ///
    /// Se invoca desde la principal (`principal = true`) y desde la mini. La
    /// principal tiene prioridad: si la botonera nació en la mini porque arrancó
    /// oculta, al volver se muda a su botón de la barra de tareas.
    pub(super) fn asegurar_sistemas(
        &mut self,
        hwnd: Option<isize>,
        principal: bool,
        cx: &mut Context<Self>,
    ) {
        let mut creado = false;

        if let (Some(emisor), Some(hwnd)) = (self.emisor_barra.as_ref(), hwnd) {
            let crear = match self.barra_tareas.hwnd() {
                None => self.hwnd_intento_barra != Some(hwnd),
                Some(actual) => principal && actual != hwnd,
            };
            if crear {
                self.hwnd_intento_barra = Some(hwnd);
                self.barra_tareas = BarraTareas::nuevo(Some(hwnd), emisor.clone());
                creado |= self.barra_tareas.activa();
            }
        }

        // SMTC necesita un HWND; MPRIS (Linux) no. Se intenta una sola vez por
        // identificador para no registrar el nombre en cada frame.
        let puede_media = cfg!(not(windows)) || hwnd.is_some();
        if let Some(emisor) = self.emisor_media.as_ref() {
            if puede_media
                && !self.controles_media.activa()
                && self.hwnd_intento_media != Some(hwnd.unwrap_or(0))
            {
                self.hwnd_intento_media = Some(hwnd.unwrap_or(0));
                self.controles_media = ControlesMedia::nuevo(hwnd, emisor.clone());
                creado |= self.controles_media.activa();
            }
        }

        if !self.barra_tareas.activa() && !self.controles_media.activa() {
            return;
        }

        if creado {
            self.sincronizar_sistemas();
        }

        let receptor_barra = self.receptor_barra.take();
        let receptor_media = self.receptor_media.take();
        if receptor_barra.is_none() && receptor_media.is_none() {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(MS_SONDEO_SISTEMAS))
                    .await;
                let mut eventos_barra = Vec::new();
                if let Some(receptor) = &receptor_barra {
                    while let Ok(evento) = receptor.try_recv() {
                        eventos_barra.push(evento);
                    }
                }
                let mut eventos_media = Vec::new();
                if let Some(receptor) = &receptor_media {
                    while let Ok(evento) = receptor.try_recv() {
                        eventos_media.push(evento);
                    }
                }
                if eventos_barra.is_empty() && eventos_media.is_empty() {
                    continue;
                }
                let vivo = this
                    .update(cx, |this, cx| {
                        for evento in eventos_barra {
                            this.aplicar_evento_barra(evento, cx);
                        }
                        for evento in eventos_media {
                            this.aplicar_evento_media(evento, cx);
                        }
                    })
                    .is_ok();
                if !vivo {
                    break;
                }
            }
        })
        .detach();
        let firma = self.firma_sistemas();
        if !self.sistemas_sincronizados || firma != self.firma_sistemas {
            self.firma_sistemas = firma;
            self.sistemas_sincronizados = true;
            self.sincronizar_sistemas();
        } else {
            self.controles_media.actualizar_posicion(self.posicion);
        }
    }

    fn firma_sistemas(&self) -> u64 {
        use std::hash::{Hash, Hasher};

        let mut hash = std::collections::hash_map::DefaultHasher::new();
        let actual = self.cola.actual();
        actual.map(|pista| pista.ruta.as_path()).hash(&mut hash);
        if let Some(pista) = actual {
            pista.titulo.hash(&mut hash);
            pista.artista.hash(&mut hash);
            pista.album.hash(&mut hash);
            pista.caratula.hash(&mut hash);
            pista.duracion.hash(&mut hash);
        }
        self.reproduciendo.hash(&mut hash);
        let terminada = !self.reproduciendo
            && self.cola.actual().is_some()
            && self.motor.as_ref().is_some_and(|motor| motor.esta_vacia());
        terminada.hash(&mut hash);
        self.puede_anterior().hash(&mut hash);
        self.puede_siguiente().hash(&mut hash);
        hash.finish()
    }

    pub(super) fn sincronizar_sistemas(&mut self) {
        if !self.barra_tareas.activa() && !self.controles_media.activa() {
            return;
        }
        self.barra_tareas
            .actualizar(self.cola.actual().is_some(), self.reproduciendo);
        let reproduciendo = self.reproduciendo;
        let terminada = !reproduciendo
            && self.cola.actual().is_some()
            && self.motor.as_ref().is_some_and(|motor| motor.esta_vacia());
        let anterior = self.puede_anterior();
        let siguiente = self.puede_siguiente();
        let posicion = self.posicion;
        let pista = self.cola.actual();
        let info = pista.map(|pista| InfoPista {
            ruta: &pista.ruta,
            titulo: &pista.titulo,
            artista: artista_visible(&pista.artista),
            album: &pista.album,
            caratula: pista.caratula.as_deref(),
            duracion: pista.duracion,
        });
        self.controles_media.actualizar(
            info,
            reproduciendo,
            terminada,
            anterior,
            siguiente,
            posicion,
        );
        self.firma_sistemas = self.firma_sistemas();
        self.sistemas_sincronizados = true;
    }

    fn aplicar_evento_barra(&mut self, evento: EventoBarra, cx: &mut Context<Self>) {
        match evento {
            EventoBarra::Anterior => self.anterior(cx),
            EventoBarra::Alternar => self.alternar_reproduccion(cx),
            EventoBarra::Siguiente => self.siguiente(cx),
            EventoBarra::Recrear(hwnd) => {
                if self.barra_tareas.hwnd() == Some(hwnd) {
                    self.barra_tareas.readjuntar();
                    self.sincronizar_sistemas();
                }
            }
        }
    }

    fn aplicar_evento_media(&mut self, evento: EventoMedia, cx: &mut Context<Self>) {
        match evento {
            EventoMedia::Reproducir => {
                if !self.reproduciendo {
                    self.alternar_reproduccion(cx);
                }
            }
            EventoMedia::Pausar => {
                if self.reproduciendo {
                    self.alternar_reproduccion(cx);
                }
            }
            EventoMedia::Anterior => self.anterior(cx),
            EventoMedia::Siguiente => self.siguiente(cx),
            EventoMedia::Activar => self.activar_ventana_adecuada(cx),
            EventoMedia::Buscar(posicion) => {
                let Some(total) = self.cola.actual().map(|pista| pista.duracion) else {
                    return;
                };
                if total.is_zero() {
                    return;
                }
                let fraccion =
                    (posicion.as_secs_f32() / total.as_secs_f32()).clamp(0.0, 1.0);
                self.buscar_fraccion(fraccion, cx);
            }
        }
    }

    // -----------------------------------------------------------------
    // Persistencia de tamaño, posición y monitor de la ventana
    // -----------------------------------------------------------------

    pub(super) fn registrar_tamano_ventana(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.is_fullscreen() || self.mini_handle.is_some() || !window.is_visible() {
            return;
        }
        let maximizada = window.is_maximized();
        let mut cambio = false;
        if self.ajustes.ventana_maximizada != maximizada {
            self.ajustes.ventana_maximizada = maximizada;
            cambio = true;
            cx.notify();
        }
        if let Some(identificador) =
            crate::utils::ventana::identificador_pantalla_ventana(window, cx)
        {
            if self.ajustes.ventana_pantalla.as_deref() != Some(identificador.as_str()) {
                self.ajustes.ventana_pantalla = Some(identificador);
                cambio = true;
            }
        }
        if !maximizada {
            let bounds = window.bounds();
            let nuevo = (
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
            );
            if nuevo.0 >= crate::tema::escalar(crate::utils::ventana::ANCHO_MINIMO_VENTANA)
                && nuevo.1 >= crate::tema::escalar(crate::utils::ventana::ALTO_MINIMO_VENTANA)
            {
                let distinto = self.ajustes.tamano_ventana.map_or(true, |(ancho, alto)| {
                    (ancho - nuevo.0).abs() >= 0.5 || (alto - nuevo.1).abs() >= 0.5
                });
                if distinto {
                    self.ajustes.tamano_ventana = Some(nuevo);
                    cambio = true;
                }
            }
            let origen = bounds.origin;
            let posicion = (f32::from(origen.x), f32::from(origen.y));
            if posicion.0.is_finite() && posicion.1.is_finite() {
                let distinta = self.ajustes.ventana_posicion.map_or(true, |(x, y)| {
                    (x - posicion.0).abs() >= 0.5 || (y - posicion.1).abs() >= 0.5
                });
                if distinta {
                    self.ajustes.ventana_posicion = Some(posicion);
                    cambio = true;
                }
            }
        }
        if cambio {
            self.persistir_ajustes(cx);
        }
    }
}
