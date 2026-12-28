//! Frontera de ventana para el shell GPUI.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, Bounds, DisplayId, Pixels, PlatformDisplay, Window, point, px, size};

pub use crate::utils::ventana_comun::{ALTO_MINIMO_VENTANA, ANCHO_MINIMO_VENTANA};
#[cfg(target_os = "linux")]
pub use crate::utils::ventana_comun::en_wslg;

/// No hay backend que elegir: `gpui_platform` se compila solo con X11.
//NoRevisadoLinux
pub fn preparar_backend_linux() {}

/// Decoraciones de la ventana principal en Linux (en otros SO no aplica).
pub fn decoraciones_linux() -> gpui::WindowDecorations {
    gpui::WindowDecorations::Server
}

/// ¿El sistema operativo ya dibuja la barra de la ventana?
///
/// En Linux el marco lo pone el gestor de X11/XWayland; en Windows/macOS la app
/// pinta la suya.
pub fn barra_nativa(_window: &gpui::Window) -> bool {
    cfg!(target_os = "linux")
}

/// Reaplica el fondo translúcido (Mica Alt en Windows) al cambiar el ajuste o
/// la apariencia del sistema.
pub fn aplicar_fondo_ventana(window: &gpui::Window, mica: bool) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};

        // Además de fijar el atributo, extiende el marco al área de
        // cliente para que Mica Alt pinte detrás del contenido.
        const FONDO_SISTEMA: u32 = 38;
        const FONDO_NINGUNO: i32 = 1;
        const FONDO_MICA_ALT: i32 = 4;
        const MODO_OSCURO_ACTUAL: u32 = 20;
        const MODO_OSCURO_ANTIGUO: u32 = 19;
        let manejador = HasWindowHandle::window_handle(window).ok();
        let hwnd = manejador.as_ref().and_then(|m| match m.as_raw() {
            RawWindowHandle::Win32(v) => Some(v.hwnd.get() as *mut core::ffi::c_void),
            _ => None,
        });
        if let Some(hwnd) = hwnd {
            // La Mica Alt que pinta DWM sigue el tema claro/oscuro elegido en
            // las preferencias (no solo la apariencia del SO).
            let oscuro: i32 = if crate::tema::oscuro_activo() { 1 } else { 0 };
            unsafe {
                let tamano = std::mem::size_of::<i32>() as u32;
                if DwmSetWindowAttribute(
                    hwnd,
                    MODO_OSCURO_ACTUAL,
                    &oscuro as *const _ as _,
                    tamano,
                ) != 0
                {
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        MODO_OSCURO_ANTIGUO,
                        &oscuro as *const _ as _,
                        tamano,
                    );
                }
            }
        }
        if mica {
            let aplicado = hwnd.is_some_and(|hwnd| unsafe {
                let tamano = std::mem::size_of::<i32>() as u32;
                DwmSetWindowAttribute(
                    hwnd,
                    FONDO_SISTEMA,
                    &FONDO_MICA_ALT as *const _ as _,
                    tamano,
                ) == 0
            });
            if aplicado {
                if let Some(hwnd) = hwnd {
                    unsafe {
                        let _ = DwmExtendFrameIntoClientArea(
                            hwnd,
                            &Margenes {
                                izquierda: -1,
                                derecha: -1,
                                arriba: -1,
                                abajo: -1,
                            },
                        );
                    }
                }
                // El estado de GPUI debe seguir siendo Mica para que el
                // renderer limpie con alfa 0 y se vea el vidrio de Windows.
                window.set_background_appearance(
                    gpui::WindowBackgroundAppearance::MicaAltBackdrop,
                );
            } else {
                // Windows 10 no tiene DWMWA_SYSTEMBACKDROP_TYPE: acrílico.
                window.set_background_appearance(gpui::WindowBackgroundAppearance::Blurred);
            }
        } else {
            if let Some(hwnd) = hwnd {
                unsafe {
                    let tamano = std::mem::size_of::<i32>() as u32;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        FONDO_SISTEMA,
                        &FONDO_NINGUNO as *const _ as _,
                        tamano,
                    );
                    let _ = DwmExtendFrameIntoClientArea(
                        hwnd,
                        &Margenes {
                            izquierda: 0,
                            derecha: 0,
                            arriba: 0,
                            abajo: 0,
                        },
                    );
                }
            }
            window.set_background_appearance(gpui::WindowBackgroundAppearance::Opaque);
        }
    }
    //NoRevisadoLinux
    #[cfg(not(windows))]
    {
        let _ = (window, mica);
    }
}

#[cfg(windows)]
#[repr(C)]
struct Margenes {
    izquierda: i32,
    derecha: i32,
    arriba: i32,
    abajo: i32,
}

#[cfg(windows)]
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: *mut core::ffi::c_void,
        atributo: u32,
        valor: *const core::ffi::c_void,
        tamano: u32,
    ) -> i32;

    fn DwmExtendFrameIntoClientArea(
        hwnd: *mut core::ffi::c_void,
        margenes: *const Margenes,
    ) -> i32;
}

/// Devuelve la pantalla bajo el cursor en Windows.
pub fn pantalla_del_cursor(cx: &App) -> Option<Rc<dyn PlatformDisplay>> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint};
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

        let mut cursor = POINT::default();
        unsafe { GetCursorPos(&mut cursor) }.ok()?;
        let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONULL) };
        if monitor.is_invalid() {
            return None;
        }
        let id = monitor.0 as usize as u64;
        cx.displays()
            .into_iter()
            .find(|display| u64::from(display.id()) == id)
    }

    #[cfg(not(windows))]
    {
        let _ = cx;
        None
    }
}

/// Monitor real de RandR en X11 (en lógico, ya dividido por la escala).
#[cfg(target_os = "linux")]
#[derive(Clone, Debug)]
pub struct MonitorX11 {
    pub id: String,
    pub bounds: Bounds<Pixels>,
    pub primary: bool,
}

/// Escala de la ventana en X11: misma prioridad que GPUI (env, `Xft.dpi`).
//NoRevisadoLinux
#[cfg(target_os = "linux")]
fn escala_x11() -> f32 {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

    if let Ok(valor) = std::env::var("GPUI_X11_SCALE_FACTOR") {
        if let Ok(escala) = valor.parse::<f32>() {
            if escala.is_finite() && escala > 0.0 {
                return escala;
            }
        }
    }
    if let Ok((conexion, indice)) = x11rb::connect(None) {
        if let Some(root) = conexion.setup().roots.get(indice).map(|pantalla| pantalla.root) {
            if let Ok(consulta) = conexion.get_property(
                false,
                root,
                AtomEnum::RESOURCE_MANAGER,
                AtomEnum::STRING,
                0,
                1024,
            ) {
                if let Ok(respuesta) = consulta.reply() {
                    let texto = String::from_utf8_lossy(&respuesta.value);
                    for linea in texto.lines() {
                        let mut partes = linea.splitn(2, ':');
                        let clave = partes.next().unwrap_or("").trim();
                        let valor = partes.next().unwrap_or("").trim();
                        if clave == "Xft.dpi" {
                            if let Ok(dpi) = valor.parse::<f32>() {
                                if dpi.is_finite() && dpi > 0.0 {
                                    return dpi / 96.0;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    1.0
}

/// Monitores activos vía RandR 1.5.
///
/// GPUI 0.3 expone en X11 una sola pantalla que es la unión de todos los
/// monitores; para centrar y guardar ventanas por monitor (WSLg con varios
/// monitores) hay que consultar RandR directamente.
//NoRevisadoLinux
#[cfg(target_os = "linux")]
pub fn monitores_x11() -> Vec<MonitorX11> {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::randr::ConnectionExt as _;
    use x11rb::protocol::xproto::ConnectionExt as _;

    let Ok((conexion, indice)) = x11rb::connect(None) else {
        return Vec::new();
    };
    let Some(pantalla) = conexion.setup().roots.get(indice) else {
        return Vec::new();
    };
    let Ok(consulta) = conexion.randr_get_monitors(pantalla.root, true) else {
        return Vec::new();
    };
    let Ok(respuesta) = consulta.reply() else {
        return Vec::new();
    };
    let escala = escala_x11();
    respuesta
        .monitors
        .into_iter()
        .filter(|monitor| monitor.width != 0 && monitor.height != 0)
        .map(|monitor| {
            let nombre = conexion
                .get_atom_name(monitor.name)
                .ok()
                .and_then(|consulta| consulta.reply().ok())
                .map(|respuesta| String::from_utf8_lossy(&respuesta.name).into_owned())
                .filter(|nombre| !nombre.is_empty())
                .unwrap_or_else(|| monitor.name.to_string());
            MonitorX11 {
                id: format!("x11:{nombre}"),
                bounds: Bounds::new(
                    point(
                        px(f32::from(monitor.x) / escala),
                        px(f32::from(monitor.y) / escala),
                    ),
                    size(
                        px(f32::from(monitor.width) / escala),
                        px(f32::from(monitor.height) / escala),
                    ),
                ),
                primary: monitor.primary,
            }
        })
        .collect()
}

/// Monitor que contiene el centro de `bounds` o, si cae en un hueco, el de
/// mayor solape; sin solape cae al primario y luego al primero.
//NoRevisadoLinux
#[cfg(target_os = "linux")]
pub fn monitor_para_bounds(
    monitores: &[MonitorX11],
    bounds: Bounds<Pixels>,
) -> Option<MonitorX11> {
    if monitores.is_empty() {
        return None;
    }
    let x = bounds.origin.x.as_f32();
    let y = bounds.origin.y.as_f32();
    let ancho = bounds.size.width.as_f32();
    let alto = bounds.size.height.as_f32();
    let centro_x = x + ancho / 2.0;
    let centro_y = y + alto / 2.0;

    let contiene = monitores.iter().find(|monitor| {
        let mx = monitor.bounds.origin.x.as_f32();
        let my = monitor.bounds.origin.y.as_f32();
        centro_x >= mx
            && centro_x <= mx + monitor.bounds.size.width.as_f32()
            && centro_y >= my
            && centro_y <= my + monitor.bounds.size.height.as_f32()
    });
    if let Some(monitor) = contiene {
        return Some(monitor.clone());
    }

    let solape = monitores.iter().max_by_key(|monitor| {
        let mx = monitor.bounds.origin.x.as_f32();
        let my = monitor.bounds.origin.y.as_f32();
        let derecha = (x + ancho).min(mx + monitor.bounds.size.width.as_f32());
        let abajo = (y + alto).min(my + monitor.bounds.size.height.as_f32());
        let ancho_solape = (derecha - x.max(mx)).max(0.0);
        let alto_solape = (abajo - y.max(my)).max(0.0);
        // Comparación entera para no depender del redondeo de f32.
        (ancho_solape * alto_solape * 1000.0).round() as i64
    });
    match solape {
        Some(monitor) if {
            let mx = monitor.bounds.origin.x.as_f32();
            let my = monitor.bounds.origin.y.as_f32();
            (x + ancho).min(mx + monitor.bounds.size.width.as_f32()) > x.max(mx)
                && (y + alto).min(my + monitor.bounds.size.height.as_f32()) > y.max(my)
        } => Some(monitor.clone()),
        _ => monitores
            .iter()
            .find(|monitor| monitor.primary)
            .or_else(|| monitores.first())
            .cloned(),
    }
}

/// Identificador estable de la pantalla de la ventana para persistirla.
pub fn identificador_pantalla_ventana(window: &Window, cx: &App) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let _ = cx;
        let monitores = monitores_x11();
        monitor_para_bounds(&monitores, window.bounds()).map(|monitor| monitor.id)
    }
    #[cfg(not(target_os = "linux"))]
    {
        window
            .display(cx)
            .and_then(|pantalla| pantalla.uuid().ok().map(|uuid| uuid.to_string()))
    }
}

fn calcular_bounds(
    area: Bounds<Pixels>,
    tamano: Option<(f32, f32)>,
    posicion: Option<(f32, f32)>,
) -> Bounds<Pixels> {
    let izquierda = area.origin.x.as_f32();
    let arriba = area.origin.y.as_f32();
    let ancho_pantalla = area.size.width.as_f32().max(1.0);
    let alto_pantalla = area.size.height.as_f32().max(1.0);

    let (ancho, alto) = tamano.unwrap_or((1100.0, 750.0));
    let ancho = ancho
        .max(crate::tema::escalar(ANCHO_MINIMO_VENTANA))
        .min(ancho_pantalla);
    let alto = alto
        .max(crate::tema::escalar(ALTO_MINIMO_VENTANA))
        .min(alto_pantalla);

    let centro_dentro = |x: f32, y: f32| {
        let centro_x = x + ancho / 2.0;
        let centro_y = y + alto / 2.0;
        centro_x >= izquierda
            && centro_x <= izquierda + ancho_pantalla
            && centro_y >= arriba
            && centro_y <= arriba + alto_pantalla
    };

    let origen = posicion
        .filter(|(x, y)| centro_dentro(*x, *y))
        .unwrap_or((
            izquierda + (ancho_pantalla - ancho) / 2.0,
            arriba + (alto_pantalla - alto) / 2.0,
        ));

    let x = origen
        .0
        .clamp(izquierda, (izquierda + ancho_pantalla - ancho).max(izquierda));
    let y = origen
        .1
        .clamp(arriba, (arriba + alto_pantalla - alto).max(arriba));

    Bounds::new(point(px(x), px(y)), size(px(ancho), px(alto)))
}

/// Tamaño y posición a restaurar: si el monitor guardado sigue existiendo se
/// reutilizan; si había monitor guardado pero ya no está, se descartan ambos
/// para abrir centrada con el tamaño por defecto en un monitor visible.
fn datos_restauracion(
    pantalla: Option<&str>,
    encontrada: bool,
    tamano: Option<(f32, f32)>,
    posicion: Option<(f32, f32)>,
) -> (Option<(f32, f32)>, Option<(f32, f32)>) {
    if encontrada || pantalla.is_none() {
        (tamano, posicion)
    } else {
        (None, None)
    }
}

/// Calcula las bounds iniciales de la ventana principal en píxeles lógicos.
///
/// Prioridad: pantalla guardada (con su posición y tamaño); si ya no está
/// disponible, monitor bajo el cursor (Windows), primario o primero visible,
/// centrada con el tamaño por defecto. La posición guardada solo se reutiliza
/// si su centro cae dentro de la pantalla elegida.
pub fn bounds_iniciales(
    cx: &App,
    tamano: Option<(f32, f32)>,
    posicion: Option<(f32, f32)>,
    pantalla: Option<&str>,
) -> (Bounds<Pixels>, Option<DisplayId>) {
    // En X11 se usan los monitores reales de RandR, no la pantalla completa
    // que GPUI expone como suma de monitores.
    #[cfg(target_os = "linux")]
    {
        let monitores = monitores_x11();
        if !monitores.is_empty() {
            let guardada = pantalla.and_then(|id| {
                monitores
                    .iter()
                    .find(|monitor| monitor.id == id)
                    .cloned()
            });
            let visible = monitores
                .iter()
                .find(|monitor| monitor.primary)
                .or_else(|| monitores.first())
                .cloned();
            let (tamano, posicion) =
                datos_restauracion(pantalla, guardada.is_some(), tamano, posicion);
            if let Some(monitor) = guardada.or(visible) {
                return (calcular_bounds(monitor.bounds, tamano, posicion), None);
            }
        }
    }

    let pantallas = cx.displays();
    let guardada = pantalla.and_then(|uuid| {
        pantallas
            .iter()
            .find(|display| {
                display
                    .uuid()
                    .ok()
                    .map(|identificador| identificador.to_string())
                    .as_deref()
                    == Some(uuid)
            })
            .cloned()
    });
    let visible = pantalla_del_cursor(cx)
        .or_else(|| cx.primary_display())
        .or_else(|| pantallas.first().cloned());
    let (tamano, posicion) =
        datos_restauracion(pantalla, guardada.is_some(), tamano, posicion);

    let Some(pantalla) = guardada.or(visible) else {
        let (ancho, alto) = tamano.unwrap_or((1100.0, 750.0));
        let ancho = ancho.max(crate::tema::escalar(ANCHO_MINIMO_VENTANA));
        let alto = alto.max(crate::tema::escalar(ALTO_MINIMO_VENTANA));
        return (
            Bounds::new(point(px(0.0), px(0.0)), size(px(ancho), px(alto))),
            None,
        );
    };

    #[cfg(windows)]
    let display_id = Some(pantalla.id());
    //NoRevisadoLinux
    #[cfg(not(windows))]
    let display_id: Option<DisplayId> = None;

    (
        calcular_bounds(pantalla.bounds(), tamano, posicion),
        display_id,
    )
}

/// Icono de la ventana para las plataformas que lo piden en `WindowOptions`.
pub fn icono_ventana() -> Option<Arc<image::RgbaImage>> {
    crate::utils::ventana_comun::icono_app().map(Arc::new)
}

/// Escala lógica con la que nació la ventana.
pub fn escala_ventana(window: &Window) -> f32 {
    window.scale_factor()
}

/// Identificador nativo de la ventana (HWND en Windows) para los controles del
/// sistema y la barra de tareas.
pub fn identificador_nativo(window: &Window) -> Option<isize> {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let manejador = HasWindowHandle::window_handle(window).ok()?;
        match manejador.as_raw() {
            RawWindowHandle::Win32(ventana) => Some(ventana.hwnd.get() as isize),
            _ => None,
        }
    }
    #[cfg(target_os = "linux")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};

        let manejador = HasWindowHandle::window_handle(window).ok()?;
        match manejador.as_raw() {
            RawWindowHandle::Xcb(ventana) => Some(ventana.window.get() as isize),
            RawWindowHandle::Xlib(ventana) => Some(ventana.window as isize),
            _ => None,
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = window;
        None
    }
}

/// XID de la ventana X11, si la ventana usa el backend X11.
#[cfg(target_os = "linux")]
//NoRevisadoLinux
fn xid_x11(window: &Window) -> Option<u32> {
    identificador_nativo(window)
        .and_then(|id| u32::try_from(id).ok())
        .filter(|id| *id != 0)
}

/// Oculta la ventana principal sin cerrarla (al abrir la mini).
pub fn ocultar_ventana(window: &Window) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};

        if let Ok(manejador) = HasWindowHandle::window_handle(window) {
            if let RawWindowHandle::Win32(ventana) = manejador.as_raw() {
                // SAFETY: el HWND pertenece a la ventana viva de GPUI.
                unsafe {
                    let _ = ShowWindow(HWND(ventana.hwnd.get() as *mut _), SW_HIDE);
                }
            }
        }
    }
    // GPUI 0.3 no expone ocultar en X11 y `minimize` depende del gestor:
    // WSLg no lo soporta. Se desmapea directamente.
    //NoRevisadoLinux
    #[cfg(target_os = "linux")]
    {
        use x11rb::protocol::xproto::ConnectionExt as _;
        use x11rb::wrapper::ConnectionExt as _;

        if let Some(id) = xid_x11(window) {
            if let Ok((conexion, _)) = x11rb::connect(None) {
                let _ = conexion.unmap_window(id);
                let _ = conexion.sync();
            }
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        window.minimize_window();
    }
}

/// Vuelve a mostrar y enfocar la ventana principal.
pub fn mostrar_ventana(window: &Window) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::Foundation::HWND;

        if let Ok(manejador) = HasWindowHandle::window_handle(window) {
            if let RawWindowHandle::Win32(ventana) = manejador.as_raw() {
                enfocar_ventana_windows(HWND(ventana.hwnd.get() as *mut _));
            }
        }
    }
    // En X11 hay que mapear de nuevo (GPUI no expone `show_window`) y pedir
    // foco de teclado además de `_NET_ACTIVE_WINDOW`.
    //NoRevisadoLinux
    #[cfg(target_os = "linux")]
    {
        use x11rb::connection::Connection as _;
        use x11rb::protocol::xproto::{
            ClientMessageEvent, ConnectionExt as _, EventMask, InputFocus, Time,
        };
        use x11rb::wrapper::ConnectionExt as _;

        if let Some(id) = xid_x11(window) {
            if let Ok((conexion, indice)) = x11rb::connect(None) {
                let root = conexion.setup().roots.get(indice).map(|p| p.root);
                let _ = conexion.map_window(id);
                if let Some(root) = root {
                    if let Ok(consulta) = conexion.intern_atom(false, b"_NET_ACTIVE_WINDOW") {
                        if let Ok(atom) = consulta.reply() {
                            let evento = ClientMessageEvent::new(
                                32,
                                id,
                                atom.atom,
                                [1, Time::CURRENT_TIME.into(), 0, 0, 0],
                            );
                            let _ = conexion.send_event(
                                false,
                                root,
                                EventMask::SUBSTRUCTURE_REDIRECT
                                    | EventMask::SUBSTRUCTURE_NOTIFY,
                                evento,
                            );
                        }
                    }
                }
                let _ = conexion.set_input_focus(InputFocus::POINTER_ROOT, id, Time::CURRENT_TIME);
                let _ = conexion.sync();
            }
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        window.activate_window();
    }
}

/// En X11 publica `WM_NORMAL_HINTS` con mínimo = máximo para que el gestor no
/// ofrezca maximizar ni redimensionar la ventana (GPUI ignora `is_resizable`).
//NoRevisadoLinux
pub fn fijar_tamano_fijo(window: &Window, ancho: f32, alto: f32) {
    #[cfg(target_os = "linux")]
    {
        use x11rb::properties::WmSizeHints;
        use x11rb::wrapper::ConnectionExt as _;

        if let Some(id) = xid_x11(window) {
            let escala = window.scale_factor();
            let ancho = (ancho * escala).round() as i32;
            let alto = (alto * escala).round() as i32;
            if let Ok((conexion, _)) = x11rb::connect(None) {
                let mut pistas = WmSizeHints::new();
                pistas.min_size = Some((ancho, alto));
                pistas.max_size = Some((ancho, alto));
                let _ = pistas.set_normal_hints(&conexion, id);
                let _ = conexion.sync();
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (window, ancho, alto);
    }
}

/// Restaura y enfoca el HWND, moviéndolo antes al escritorio virtual actual.
#[cfg(windows)]
fn enfocar_ventana_windows(ventana: windows::Win32::Foundation::HWND) {
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
    use windows::Win32::UI::WindowsAndMessaging::{
        FLASHW_ALL, FLASHW_TIMERNOFG, FLASHWINFO, FlashWindowEx, GetForegroundWindow,
        GetShellWindow, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindowAsync,
    };

    // SAFETY: `ventana` es el HWND vivo de la ventana de Retroly.
    unsafe {
        if IsIconic(ventana).as_bool() {
            let _ = ShowWindowAsync(ventana, SW_RESTORE);
        } else {
            let _ = ShowWindowAsync(ventana, SW_SHOW);
        }

        if let Ok(administrador) = CoCreateInstance::<_, IVirtualDesktopManager>(
            &VirtualDesktopManager,
            None::<&windows::core::IUnknown>,
            CLSCTX_ALL,
        ) {
            let en_actual = administrador
                .IsWindowOnCurrentVirtualDesktop(ventana)
                .map(|resultado| resultado.as_bool())
                .unwrap_or(true);
            if !en_actual {
                let actual = GetForegroundWindow();
                let actual = if actual.0.is_null() {
                    GetShellWindow()
                } else {
                    actual
                };
                if !actual.0.is_null() {
                    match administrador.GetWindowDesktopId(actual) {
                        Ok(escritorio) => {
                            if let Err(error) =
                                administrador.MoveWindowToDesktop(ventana, &escritorio)
                            {
                                crate::utils::diagnostico::anotar(&format!(
                                    "escritorio virtual: no se pudo mover la ventana ({error})"
                                ));
                            }
                        }
                        Err(error) => crate::utils::diagnostico::anotar(&format!(
                            "escritorio virtual: no se pudo leer el escritorio actual ({error})"
                        )),
                    }
                }
            }
        }

        if !SetForegroundWindow(ventana).as_bool() {
            let aviso = FLASHWINFO {
                cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                hwnd: ventana,
                dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG,
                uCount: 3,
                dwTimeout: 0,
            };
            let _ = FlashWindowEx(&aviso);
        }
    }
}

/// Alterna entre maximizada y restaurada desde los botones de la barra.
///
/// En Windows `Window::zoom_window` solo maximiza (`ShowWindowAsync(SW_MAXIMIZE)`);
/// para restaurar se usa `SW_RESTORE`.
/// En el resto de plataformas delega en `zoom_window`.
pub fn alternar_maximizada(window: &Window) {
    #[cfg(windows)]
    {
        if window.is_maximized() {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            use windows::Win32::Foundation::HWND;
            use windows::Win32::UI::WindowsAndMessaging::{SW_RESTORE, ShowWindowAsync};

            if let Ok(manejador) = HasWindowHandle::window_handle(window) {
                if let RawWindowHandle::Win32(ventana) = manejador.as_raw() {
                    // SAFETY: el HWND pertenece a la ventana viva de GPUI.
                    unsafe {
                        let _ = ShowWindowAsync(
                            HWND(ventana.hwnd.get() as *mut _),
                            SW_RESTORE,
                        );
                    }
                }
            }
            return;
        }
    }
    //NoRevisadoLinux: en Linux `zoom_window` delega en el marco del gestor.
    window.zoom_window();
}

/// Deja la ventana siempre encima (chincheta de la mini).
pub fn fijar_siempre_encima(window: &Window, activo: bool) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
        };

        if let Ok(manejador) = HasWindowHandle::window_handle(window) {
            if let RawWindowHandle::Win32(ventana) = manejador.as_raw() {
                let hwnd = HWND(ventana.hwnd.get() as *mut _);
                let insertar = if activo { HWND_TOPMOST } else { HWND_NOTOPMOST };
                // SAFETY: el HWND pertenece a la ventana viva de GPUI.
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(insertar),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
        }
    }
    // EWMH `_NET_WM_STATE_ABOVE`. WSLg no anuncia ABOVE en
    // `_NET_SUPPORTED`, así que allí el gestor puede ignorarlo.
    //NoRevisadoLinux
    #[cfg(target_os = "linux")]
    {
        use x11rb::connection::Connection as _;
        use x11rb::protocol::xproto::{
            ClientMessageEvent, ConnectionExt as _, EventMask, Time,
        };
        use x11rb::wrapper::ConnectionExt as _;

        if let Some(id) = xid_x11(window) {
            if let Ok((conexion, indice)) = x11rb::connect(None) {
                let Some(root) = conexion.setup().roots.get(indice).map(|p| p.root) else {
                    return;
                };
                let Ok(estado) = conexion.intern_atom(false, b"_NET_WM_STATE") else {
                    return;
                };
                let Ok(arriba) = conexion.intern_atom(false, b"_NET_WM_STATE_ABOVE") else {
                    return;
                };
                let (Ok(estado), Ok(arriba)) = (estado.reply(), arriba.reply()) else {
                    return;
                };
                let accion = if activo { 1 } else { 0 };
                let evento = ClientMessageEvent::new(
                    32,
                    id,
                    estado.atom,
                    [
                        accion,
                        arriba.atom,
                        0,
                        1,
                        Time::CURRENT_TIME.into(),
                    ],
                );
                let _ = conexion.send_event(
                    false,
                    root,
                    EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                    evento,
                );
                let _ = conexion.sync();
            }
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (window, activo);
    }
}

// --- Bloqueo modal de ventanas nativas --------------------------------------

/// Deshabilita la ventana dueña mientras un selector nativo está abierto.
///
/// En Windows usa `EnableWindow`; en Linux captura botones y teclas con XI2
/// sobre la ventana X11. Al soltarse restaura el control.
pub struct BloqueoVentanaDialogo {
    ventana: isize,
}

impl BloqueoVentanaDialogo {
    pub fn nuevo(dueno: Option<isize>) -> Option<Self> {
        let ventana = dueno?;
        habilitar_ventana(ventana, false);
        Some(Self { ventana })
    }
}

impl Drop for BloqueoVentanaDialogo {
    fn drop(&mut self) {
        habilitar_ventana(self.ventana, true);
    }
}

/// Habilita o deshabilita una ventana nativa.
pub fn habilitar_ventana(ventana: isize, habilitar: bool) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn EnableWindow(hwnd: *mut core::ffi::c_void, habilitar: i32) -> i32;
        }
        // SAFETY: el HWND pertenece a una ventana viva del proceso.
        unsafe {
            let _ = EnableWindow(ventana as *mut core::ffi::c_void, i32::from(habilitar));
        }
    }

    #[cfg(target_os = "linux")]
    {
        if habilitar {
            liberar_entrada_x11();
        } else {
            capturar_entrada_x11(ventana);
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (ventana, habilitar);
    }
}

#[cfg(target_os = "linux")]
struct CapturaEntradaX11 {
    conexion: x11rb::rust_connection::RustConnection,
    ventana: u32,
}

#[cfg(target_os = "linux")]
const X11_CUALQUIER_MODIFICADOR: u32 = 1 << 31;

#[cfg(target_os = "linux")]
static CAPTURA_ENTRADA_X11: std::sync::Mutex<Option<CapturaEntradaX11>> =
    std::sync::Mutex::new(None);

#[cfg(target_os = "linux")]
fn capturar_entrada_x11(ventana: isize) {
    use x11rb::protocol::xinput::{self, ConnectionExt as _};
    use x11rb::protocol::xproto::GrabMode;

    let Ok(ventana) = u32::try_from(ventana) else {
        return;
    };
    if ventana == 0 {
        return;
    }

    let mut captura = match CAPTURA_ENTRADA_X11.lock() {
        Ok(guarda) => guarda,
        Err(envenenado) => envenenado.into_inner(),
    };
    if captura.is_some() {
        return;
    }

    let Ok((conexion, _)) = x11rb::connect(None) else {
        return;
    };

    let mascara_botones = [
        u32::from(xinput::XIEventMask::BUTTON_PRESS | xinput::XIEventMask::BUTTON_RELEASE),
    ];
    let mascara_teclas = [
        u32::from(xinput::XIEventMask::KEY_PRESS | xinput::XIEventMask::KEY_RELEASE),
    ];
    let modificadores = [X11_CUALQUIER_MODIFICADOR];

    let Ok(botones) = conexion.xinput_xi_passive_grab_device(
        x11rb::CURRENT_TIME,
        ventana,
        x11rb::NONE,
        0,
        0u16,
        xinput::GrabType::BUTTON,
        xinput::GrabMode22::ASYNC,
        GrabMode::ASYNC,
        xinput::GrabOwner::NO_OWNER,
        &mascara_botones,
        &modificadores,
    ) else {
        return;
    };
    let Ok(teclas) = conexion.xinput_xi_passive_grab_device(
        x11rb::CURRENT_TIME,
        ventana,
        x11rb::NONE,
        0,
        0u16,
        xinput::GrabType::KEYCODE,
        xinput::GrabMode22::ASYNC,
        GrabMode::ASYNC,
        xinput::GrabOwner::NO_OWNER,
        &mascara_teclas,
        &modificadores,
    ) else {
        return;
    };

    for (nombre, consulta) in [("botones", botones), ("teclas", teclas)] {
        match consulta.reply() {
            Ok(respuesta) if !respuesta.modifiers.is_empty() => {
                crate::utils::diagnostico::anotar(&format!(
                    "selector nativo: {} combinaciones de {nombre} no se pudieron capturar",
                    respuesta.modifiers.len()
                ));
            }
            Ok(_) => {}
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!(
                    "selector nativo: no se pudo capturar {nombre} de la ventana: {error}"
                ));
            }
        }
    }

    *captura = Some(CapturaEntradaX11 { conexion, ventana });
}

#[cfg(test)]
mod pruebas {
    use super::datos_restauracion;

    #[test]
    fn la_ventana_restaura_datos_solo_si_el_monitor_guardado_existe() {
        let tamano = Some((1400.0, 900.0));
        let posicion = Some((100.0, 80.0));
        assert_eq!(
            datos_restauracion(Some("monitor-a"), true, tamano, posicion),
            (tamano, posicion)
        );
        // Monitor guardado ausente: tamaño y posición por defecto.
        assert_eq!(
            datos_restauracion(Some("monitor-a"), false, tamano, posicion),
            (None, None)
        );
        // Sin monitor guardado (config antigua o primer arranque): se conservan
        // los datos disponibles.
        assert_eq!(
            datos_restauracion(None, false, tamano, posicion),
            (tamano, posicion)
        );
    }
}

#[cfg(target_os = "linux")]
fn liberar_entrada_x11() {
    use x11rb::protocol::xinput::{self, ConnectionExt as _};
    use x11rb::wrapper::ConnectionExt as _;

    let mut captura = match CAPTURA_ENTRADA_X11.lock() {
        Ok(guarda) => guarda,
        Err(envenenado) => envenenado.into_inner(),
    };
    let Some(activa) = captura.take() else {
        return;
    };

    let modificadores = [X11_CUALQUIER_MODIFICADOR];
    for tipo in [xinput::GrabType::BUTTON, xinput::GrabType::KEYCODE] {
        let _ = activa.conexion.xinput_xi_passive_ungrab_device(
            0,
            activa.ventana,
            0u16,
            tipo,
            &modificadores,
        );
    }
    let _ = activa.conexion.sync();
}
