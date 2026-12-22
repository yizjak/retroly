//! Controles multimedia del sistema (Windows: *System Media Transport Controls*).
//!
//! Publica la pista en curso en el panel multimedia de la salida de audio, la
//! pantalla de bloqueo y las teclas multimedia de Windows: título, artista,
//! álbum, carátula, barra de progreso y botones de anterior, reproducir/pausar
//! y siguiente.
//!
//! A diferencia de la botonera de la miniatura (`barra_tareas`), SMTC exige un
//! `HWND` y registra manejadores de eventos WinRT. Los eventos se reenvían por
//! un canal que `App` sondea en el hilo de la UI, igual que los clics del
//! toolbar.
//!
//! En Linux el backend es MPRIS 2 (`utils::mpris`) en el bus de sesión. En el
//! resto de sistemas los métodos no hacen nada.

use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::Duration;

/// Acción pedida desde los controles del sistema.
#[cfg_attr(windows, allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventoMedia {
    Reproducir,
    Pausar,
    Anterior,
    Siguiente,
    /// Salto solicitado desde la barra de progreso del panel multimedia.
    Buscar(Duration),
    /// Traer la ventana al frente (método `Raise` de MPRIS).
    Activar,
}

/// Datos de la pista que muestra el panel multimedia.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub struct InfoPista<'a> {
    /// Ruta del archivo; identifica la pista aunque no tenga carátula.
    pub ruta: &'a Path,
    pub titulo: &'a str,
    pub artista: &'a str,
    pub album: &'a str,
    pub caratula: Option<&'a Path>,
    pub duracion: Duration,
}

/// Controles multimedia del sistema.
pub struct ControlesMedia {
    /// SMTC en Windows; MPRIS en Linux.
    #[cfg(any(windows, target_os = "linux"))]
    interno: Option<Interno>,
}

impl ControlesMedia {
    /// Controles inactivos (sin ventana o sin Windows).
    pub fn vacia() -> Self {
        #[cfg(any(windows, target_os = "linux"))]
        {
            Self { interno: None }
        }

        #[cfg(not(any(windows, target_os = "linux")))]
        {
            Self {}
        }
    }

    /// Indica si Windows aceptó los controles.
    pub fn activa(&self) -> bool {
        #[cfg(any(windows, target_os = "linux"))]
        {
            self.interno.is_some()
        }

        #[cfg(not(any(windows, target_os = "linux")))]
        {
            false
        }
    }
}

impl Drop for ControlesMedia {
    fn drop(&mut self) {
        self.cerrar();
    }
}

// --- Linux (MPRIS) -----------------------------------------------------------

#[cfg(target_os = "linux")]
struct Interno {
    mpris: crate::utils::mpris::Mpris,
}

#[cfg(target_os = "linux")]
impl ControlesMedia {
    /// Registra el nombre MPRIS en el bus de sesión.
    ///
    /// `hwnd` no se usa: MPRIS no necesita ventana nativa. Si no hay bus de
    /// sesión (o el nombre ya está tomado), los controles quedan inactivos.
    pub fn nuevo(_hwnd: Option<isize>, eventos: Sender<EventoMedia>) -> Self {
        match crate::utils::mpris::Mpris::nuevo(eventos) {
            Some(mpris) => Self {
                interno: Some(Interno { mpris }),
            },
            None => Self::vacia(),
        }
    }

    pub fn actualizar(
        &mut self,
        info: Option<InfoPista<'_>>,
        reproduciendo: bool,
        terminada: bool,
        anterior: bool,
        siguiente: bool,
        posicion: Duration,
    ) {
        if let Some(interno) = self.interno.as_mut() {
            interno
                .mpris
                .publicar(info, reproduciendo, terminada, anterior, siguiente, posicion);
        }
    }

    pub fn actualizar_posicion(&mut self, posicion: Duration) {
        if let Some(interno) = self.interno.as_mut() {
            interno.mpris.posicion(posicion);
        }
    }

    pub fn cerrar(&mut self) {
        // Al soltar la conexión zbus se libera el nombre del bus.
        self.interno = None;
    }
}

// --- Windows -----------------------------------------------------------------

#[cfg(windows)]
use windows::Media::SystemMediaTransportControls;
#[cfg(windows)]
use windows::Media::SystemMediaTransportControlsDisplayUpdater;
#[cfg(windows)]
use windows::Media::SystemMediaTransportControlsTimelineProperties;

#[cfg(windows)]
struct Interno {
    controles: SystemMediaTransportControls,
    actualizador: SystemMediaTransportControlsDisplayUpdater,
    linea_tiempo: SystemMediaTransportControlsTimelineProperties,
    /// Hay una pista publicada y SMTC está habilitado.
    activo: bool,
    /// Contenido de la última pista publicada (evita reescribir metadatos y
    /// volver a leer la carátula en cada cambio de estado).
    contenido: Option<Contenido>,
    /// Estado de reproducción de la última publicación.
    estado: Option<EstadoPublicado>,
    /// Carátula ya entregada a Windows para no recrear el flujo.
    caratula_publicada: Option<std::path::PathBuf>,
    /// Última posición publicada en segundos completos.
    posicion_publicada: Option<u64>,
    token_botones: i64,
    token_posicion: i64,
}

/// Firma del contenido visible de una pista.
#[cfg(windows)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct Contenido {
    ruta: std::path::PathBuf,
    titulo: String,
    artista: String,
    album: String,
    caratula: Option<std::path::PathBuf>,
    duracion: Duration,
}

/// Firma del estado de reproducción y de los botones habilitados.
#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EstadoPublicado {
    reproduciendo: bool,
    terminada: bool,
    anterior: bool,
    siguiente: bool,
}

#[cfg(windows)]
impl ControlesMedia {
    /// Registra los controles multimedia para la ventana identificada por `hwnd`.
    ///
    /// `eventos` recibe los botones y los saltos desde el hilo de WinRT; `App`
    /// los sondea y los aplica como cualquier otra acción de reproducción.
    pub fn nuevo(hwnd: Option<isize>, eventos: Sender<EventoMedia>) -> Self {
        use windows::Foundation::TypedEventHandler;
        use windows::Media::MediaPlaybackType;
        use windows::Media::PlaybackPositionChangeRequestedEventArgs;
        use windows::Media::SystemMediaTransportControlsButton;
        use windows::Media::SystemMediaTransportControlsButtonPressedEventArgs;
        use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
        use windows::core::factory;

        let Some(hwnd) = hwnd else {
            crate::utils::diagnostico::anotar("controles multimedia: ventana sin HWND");
            return Self::vacia();
        };

        // kael inicializa OLE en el hilo de la UI, así que la factoría de WinRT
        // puede activarse directamente.
        let interop: ISystemMediaTransportControlsInterop =
            match factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>() {
                Ok(interop) => interop,
                Err(error) => {
                    crate::utils::diagnostico::anotar(&format!("controles multimedia: {error}"));
                    return Self::vacia();
                }
            };

        let controles: SystemMediaTransportControls = match unsafe {
            interop.GetForWindow(windows::Win32::Foundation::HWND(
                hwnd as *mut core::ffi::c_void,
            ))
        } {
                Ok(controles) => controles,
                Err(error) => {
                    crate::utils::diagnostico::anotar(&format!("controles multimedia: {error}"));
                    return Self::vacia();
                }
            };

        let actualizador = match controles.DisplayUpdater() {
            Ok(actualizador) => actualizador,
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!("controles multimedia: {error}"));
                return Self::vacia();
            }
        };

        let linea_tiempo = match SystemMediaTransportControlsTimelineProperties::new() {
            Ok(linea) => linea,
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!("controles multimedia: {error}"));
                return Self::vacia();
            }
        };

        // Los botones de reproducción siempre están disponibles; anterior y
        // siguiente se habilitan según la cola en `actualizar`.
        let _ = controles.SetIsPlayEnabled(true);
        let _ = controles.SetIsPauseEnabled(true);
        let _ = controles.SetIsStopEnabled(false);
        let _ = controles.SetIsPreviousEnabled(false);
        let _ = controles.SetIsNextEnabled(false);
        let _ = controles.SetIsFastForwardEnabled(false);
        let _ = controles.SetIsRewindEnabled(false);
        let _ = actualizador.SetType(MediaPlaybackType::Music);

        let manejador_botones = TypedEventHandler::new({
            let eventos = eventos.clone();
            move |_,
                  args: windows::core::Ref<
                '_,
                SystemMediaTransportControlsButtonPressedEventArgs,
            >| {
                let args = args.ok()?;
                let boton = args.Button()?;

                let evento = if boton == SystemMediaTransportControlsButton::Play {
                    Some(EventoMedia::Reproducir)
                } else if boton == SystemMediaTransportControlsButton::Pause {
                    Some(EventoMedia::Pausar)
                } else if boton == SystemMediaTransportControlsButton::Previous {
                    Some(EventoMedia::Anterior)
                } else if boton == SystemMediaTransportControlsButton::Next {
                    Some(EventoMedia::Siguiente)
                } else {
                    None
                };

                if let Some(evento) = evento {
                    let _ = eventos.send(evento);
                }

                Ok(())
            }
        });

        let token_botones = match controles.ButtonPressed(&manejador_botones) {
            Ok(token) => token,
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!("controles multimedia: {error}"));
                return Self::vacia();
            }
        };

        // Permite arrastrar la barra de progreso del panel multimedia.
        let manejador_posicion = TypedEventHandler::new({
            let eventos = eventos.clone();
            move |_, args: windows::core::Ref<'_, PlaybackPositionChangeRequestedEventArgs>| {
                if let Ok(args) = args.ok() {
                    if let Ok(posicion) = args.RequestedPlaybackPosition() {
                        let _ = eventos.send(EventoMedia::Buscar(Duration::from(posicion)));
                    }
                }
                Ok(())
            }
        });

        let token_posicion = match controles.PlaybackPositionChangeRequested(&manejador_posicion) {
            Ok(token) => token,
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!("controles multimedia: {error}"));
                let _ = controles.RemoveButtonPressed(token_botones);
                return Self::vacia();
            }
        };

        Self {
            interno: Some(Interno {
                controles,
                actualizador,
                linea_tiempo,
                activo: false,
                contenido: None,
                estado: None,
                caratula_publicada: None,
                posicion_publicada: None,
                token_botones,
                token_posicion,
            }),
        }
    }

    /// Publica la pista en curso y el estado de reproducción.
    ///
    /// Solo habla con SMTC cuando el contenido o el estado cambian, de modo que
    /// se puede invocar desde cualquier punto que actualice la reproducción.
    pub fn actualizar(
        &mut self,
        info: Option<InfoPista<'_>>,
        reproduciendo: bool,
        terminada: bool,
        anterior: bool,
        siguiente: bool,
        posicion: Duration,
    ) {
        use windows::Foundation::TimeSpan;
        use windows::Media::{MediaPlaybackStatus, MusicDisplayProperties};
        use windows::core::HSTRING;

        let Some(interno) = self.interno.as_mut() else {
            return;
        };

        let Some(info) = info else {
            if interno.activo || interno.contenido.is_some() {
                let _ = interno
                    .controles
                    .SetPlaybackStatus(MediaPlaybackStatus::Stopped);
                let _ = interno.actualizador.ClearAll();
                let _ = interno.controles.SetIsEnabled(false);
                interno.activo = false;
                interno.contenido = None;
                interno.estado = None;
                interno.caratula_publicada = None;
                interno.posicion_publicada = None;
            }
            return;
        };

        if !interno.activo {
            let _ = interno.controles.SetIsEnabled(true);
            interno.activo = true;
        }

        let contenido = Contenido {
            ruta: info.ruta.to_path_buf(),
            titulo: info.titulo.to_owned(),
            artista: info.artista.to_owned(),
            album: info.album.to_owned(),
            caratula: info.caratula.map(Path::to_path_buf),
            duracion: info.duracion,
        };

        if interno.contenido.as_ref() != Some(&contenido) {
            let propiedades: MusicDisplayProperties = match interno.actualizador.MusicProperties() {
                Ok(propiedades) => propiedades,
                Err(error) => {
                    crate::utils::diagnostico::anotar(&format!("controles multimedia: {error}"));
                    return;
                }
            };

            let _ = propiedades.SetTitle(&HSTRING::from(contenido.titulo.as_str()));
            let _ = propiedades.SetArtist(&HSTRING::from(contenido.artista.as_str()));
            let _ = propiedades.SetAlbumTitle(&HSTRING::from(contenido.album.as_str()));

            // La carátula se reabre solo cuando cambia la ruta del archivo.
            if interno.caratula_publicada.as_deref() != contenido.caratula.as_deref() {
                let referencia = contenido.caratula.as_deref().and_then(miniatura);
                let _ = interno.actualizador.SetThumbnail(referencia.as_ref());
                interno.caratula_publicada = contenido.caratula.clone();
            }

            // La línea de tiempo define el largo de la pista en el panel.
            let total = TimeSpan::from(contenido.duracion);
            let actual = TimeSpan::from(posicion.min(contenido.duracion));
            let _ = interno.linea_tiempo.SetStartTime(TimeSpan::default());
            let _ = interno.linea_tiempo.SetMinSeekTime(TimeSpan::default());
            let _ = interno.linea_tiempo.SetEndTime(total);
            let _ = interno.linea_tiempo.SetMaxSeekTime(total);
            let _ = interno.linea_tiempo.SetPosition(actual);
            let _ = interno
                .controles
                .UpdateTimelineProperties(&interno.linea_tiempo);

            if let Err(error) = interno.actualizador.Update() {
                crate::utils::diagnostico::anotar(&format!("controles multimedia: {error}"));
            }

            interno.contenido = Some(contenido);
        }

        publicar_posicion(interno, posicion);

        let estado = EstadoPublicado {
            reproduciendo,
            terminada,
            anterior,
            siguiente,
        };

        if interno.estado != Some(estado) {
            let estado_reproduccion = if terminada {
                MediaPlaybackStatus::Stopped
            } else if reproduciendo {
                MediaPlaybackStatus::Playing
            } else {
                MediaPlaybackStatus::Paused
            };

            let _ = interno.controles.SetPlaybackStatus(estado_reproduccion);
            let _ = interno.controles.SetIsPreviousEnabled(anterior);
            let _ = interno.controles.SetIsNextEnabled(siguiente);
            interno.estado = Some(estado);
        }
    }

    /// Actualiza la posición de la barra de progreso del panel multimedia.
    ///
    /// Windows la redibuja con cada publicación; se limita a un cambio por
    /// segundo para no saturar el shell.
    pub fn actualizar_posicion(&mut self, posicion: Duration) {
        if let Some(interno) = self.interno.as_mut() {
            publicar_posicion(interno, posicion);
        }
    }

    /// Suelta los manejadores y oculta los controles.
    pub fn cerrar(&mut self) {
        let Some(interno) = self.interno.take() else {
            return;
        };

        let _ = interno.controles.SetIsEnabled(false);
        let _ = interno.controles.RemoveButtonPressed(interno.token_botones);
        let _ = interno
            .controles
            .RemovePlaybackPositionChangeRequested(interno.token_posicion);
    }
}

#[cfg(windows)]
fn publicar_posicion(interno: &mut Interno, posicion: Duration) {
    use windows::Foundation::TimeSpan;

    let Some(contenido) = interno.contenido.as_ref() else {
        return;
    };
    if contenido.duracion.is_zero() {
        return;
    }

    let segundos = posicion.as_secs();
    if interno.posicion_publicada == Some(segundos) {
        return;
    }
    interno.posicion_publicada = Some(segundos);

    let _ = interno
        .linea_tiempo
        .SetPosition(TimeSpan::from(posicion.min(contenido.duracion)));
    let _ = interno
        .controles
        .UpdateTimelineProperties(&interno.linea_tiempo);
}

/// Crea la referencia de flujo que SMTC usa como miniatura.
#[cfg(windows)]
fn miniatura(ruta: &Path) -> Option<windows::Storage::Streams::RandomAccessStreamReference> {
    use windows::Storage::StorageFile;
    use windows::Storage::Streams::RandomAccessStreamReference;
    use windows::core::HSTRING;

    let ruta = HSTRING::from(ruta.to_string_lossy().into_owned());
    let operacion = StorageFile::GetFileFromPathAsync(&ruta).ok()?;
    let archivo = operacion.join().ok()?;
    let _ = operacion.Close();

    RandomAccessStreamReference::CreateFromFile(&archivo).ok()
}

#[cfg(not(any(windows, target_os = "linux")))]
impl ControlesMedia {
    pub fn nuevo(_hwnd: Option<isize>, _eventos: Sender<EventoMedia>) -> Self {
        Self {}
    }

    pub fn actualizar(
        &mut self,
        _info: Option<InfoPista<'_>>,
        _reproduciendo: bool,
        _terminada: bool,
        _anterior: bool,
        _siguiente: bool,
        _posicion: Duration,
    ) {
    }

    pub fn actualizar_posicion(&mut self, _posicion: Duration) {}

    pub fn cerrar(&mut self) {}
}
