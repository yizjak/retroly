//! Botones de transporte bajo la miniatura de la barra de tareas.
//!
//! Usa el *thumbnail toolbar* de Windows (`ITaskbarList3::ThumbBarAddButtons`):
//! tres botones —anterior, reproducir/pausar y siguiente— que solo aparecen en
//! la vista previa que se despliega al pasar el mouse por el icono de la barra
//! de tareas. No se registra nada en SMTC, así que no salen en el panel
//! multimedia, la pantalla de bloqueo ni las teclas multimedia.
//!
//! Los clics llegan como `WM_COMMAND` (`THBN_CLICKED`) a la ventana: se
//! interceptan subclasándola con `SetWindowSubclass` y se envían por un canal
//! que `App` sondea en el hilo de la UI.
//!
//! Fuera de Windows no hay backend: los métodos no hacen nada.

use std::sync::mpsc::Sender;

#[cfg(windows)]
use crate::idioma::{Clave, texto};

/// Acción pedida desde los botones de la miniatura.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventoBarra {
    Anterior,
    /// Alterna entre reproducir y pausar.
    Alternar,
    Siguiente,
    /// Windows recreó el botón de la barra de tareas (por ejemplo, al volver
    /// de la mini): hay que volver a agregar el toolbar. Lleva el `HWND` que
    /// avisó para descartar avisos de una ventana que ya no es la dueña.
    Recrear(isize),
}

/// Botonera de la miniatura de la barra de tareas.
pub struct BarraTareas {
    #[cfg(windows)]
    interno: Option<Interno>,
}

#[cfg(windows)]
struct Interno {
    barra: windows::Win32::UI::Shell::ITaskbarList3,
    hwnd: windows::Win32::Foundation::HWND,
    /// Lista de imágenes compartida con el toolbar. Vive lo que viva la ventana.
    imagenes: windows::Win32::UI::Controls::HIMAGELIST,
    /// Último estado publicado: evita llamar al shell en cada frame.
    estado: Option<(bool, bool)>,
}

impl BarraTareas {
    /// Botonera inactiva (sin ventana o sin Windows).
    pub fn vacia() -> Self {
        #[cfg(windows)]
        {
            Self { interno: None }
        }

        #[cfg(not(windows))]
        {
            Self {}
        }
    }

    /// Indica si la barra de tareas aceptó los botones.
    pub fn activa(&self) -> bool {
        #[cfg(windows)]
        {
            self.interno.is_some()
        }

        #[cfg(not(windows))]
        {
            false
        }
    }

    /// Ventana a la que están asociados los botones, si los hay.
    pub fn hwnd(&self) -> Option<isize> {
        #[cfg(windows)]
        {
            self.interno
                .as_ref()
                .map(|interno| interno.hwnd.0 as isize)
        }

        #[cfg(not(windows))]
        {
            None
        }
    }
}

// --- Windows -----------------------------------------------------------------

#[cfg(windows)]
const CLSID_TASKBAR_LIST: windows::core::GUID =
    windows::core::GUID::from_u128(0x56fdf344_fd6d_11d0_958a_006097c9a090);

/// Identificador de los botones en el toolbar (es el `iId` de `THUMBBUTTON`).
#[cfg(windows)]
const BOTON_ANTERIOR: u32 = 0;
#[cfg(windows)]
const BOTON_REPRODUCIR: u32 = 1;
#[cfg(windows)]
const BOTON_SIGUIENTE: u32 = 2;

/// Índices de las imágenes dentro del `HIMAGELIST`.
#[cfg(windows)]
const IMAGEN_ANTERIOR: i32 = 0;
#[cfg(windows)]
const IMAGEN_REPRODUCIR: i32 = 1;
#[cfg(windows)]
const IMAGEN_PAUSAR: i32 = 2;
#[cfg(windows)]
const IMAGEN_SIGUIENTE: i32 = 3;

/// Identificador de la subclase de ventana.
#[cfg(windows)]
const ID_SUBCLASE: usize = 0x5254_4C59; // "RTLY"

#[cfg(windows)]
impl BarraTareas {
    /// Agrega los botones a la miniatura de la ventana identificada por `hwnd`.
    ///
    /// `eventos` recibe los clics desde el hilo de la UI; `App` los sondea y los
    /// aplica como cualquier otra acción de reproducción.
    pub fn nuevo(hwnd: Option<isize>, eventos: Sender<EventoBarra>) -> Self {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
        use windows::Win32::UI::Shell::ITaskbarList3;

        // kael ya inicializó COM (OLE) en el hilo de la UI, así que se puede
        // pedir la instancia directamente.
        let Some(hwnd) = hwnd else {
            crate::utils::diagnostico::anotar("barra de tareas: ventana sin HWND");
            return Self::vacia();
        };
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);

        let barra: ITaskbarList3 =
            match unsafe { CoCreateInstance(&CLSID_TASKBAR_LIST, None, CLSCTX_INPROC_SERVER) } {
                Ok(barra) => barra,
                Err(error) => {
                    crate::utils::diagnostico::anotar(&format!("barra de tareas: {error}"));
                    return Self::vacia();
                }
            };

        if let Err(error) = unsafe { barra.HrInit() } {
            crate::utils::diagnostico::anotar(&format!("barra de tareas: {error}"));
            return Self::vacia();
        }

        let ancho = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
            windows::Win32::UI::WindowsAndMessaging::SM_CXICON,
        ) }
        .max(16);
        let alto = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
            windows::Win32::UI::WindowsAndMessaging::SM_CYICON,
        ) }
        .max(16);

        let Some(imagenes) = crear_imagenes(ancho, alto) else {
            crate::utils::diagnostico::anotar("barra de tareas: no se pudieron crear los iconos");
            return Self::vacia();
        };

        // El toolbar renderiza en el proceso del Explorador: la lista de
        // imágenes se comparte y debe seguir viva mientras exista el toolbar,
        // así que no se destruye (se libera al terminar el proceso).
        if let Err(error) = unsafe { barra.ThumbBarSetImageList(hwnd, imagenes) } {
            crate::utils::diagnostico::anotar(&format!("barra de tareas: {error}"));
            return Self::vacia();
        }

        let botones = botones_miniatura(false, true);
        if let Err(error) = unsafe { barra.ThumbBarAddButtons(hwnd, &botones) } {
            crate::utils::diagnostico::anotar(&format!("barra de tareas: {error}"));
            return Self::vacia();
        }

        // Los clics se reciben como `WM_COMMAND/THBN_CLICKED` en la ventana de
        // kael. La caja con el emisor queda viva mientras exista la subclase.
        let datos = Box::into_raw(Box::new(eventos)) as usize;
        unsafe {
            let _ = windows::Win32::UI::Shell::SetWindowSubclass(
                hwnd,
                Some(al_clic_de_boton),
                ID_SUBCLASE,
                datos,
            );
        }

        Self {
            interno: Some(Interno {
                barra,
                hwnd,
                imagenes,
                estado: None,
            }),
        }
    }

    /// Vuelve a agregar los botones al toolbar de la ventana.
    ///
    /// Windows destruye el *thumbnail toolbar* junto con el botón de la barra
    /// de tareas cuando la ventana se oculta; al mostrarla otra vez hay que
    /// registrarlo de nuevo. El estado se invalida para que `actualizar`
    /// publique las imágenes y la visibilidad vigentes.
    pub fn readjuntar(&mut self) {
        let Some(interno) = self.interno.as_mut() else {
            return;
        };

        if let Err(error) =
            unsafe { interno.barra.ThumbBarSetImageList(interno.hwnd, interno.imagenes) }
        {
            crate::utils::diagnostico::anotar(&format!("barra de tareas: {error}"));
            return;
        }

        let botones = botones_miniatura(false, true);
        if let Err(error) = unsafe { interno.barra.ThumbBarAddButtons(interno.hwnd, &botones) } {
            crate::utils::diagnostico::anotar(&format!("barra de tareas: {error}"));
            return;
        }

        interno.estado = None;
    }

    /// Actualiza las imágenes y la visibilidad según el estado de reproducción.
    ///
    /// `hay_pista` oculta los botones mientras no hay nada en la cola.
    pub fn actualizar(&mut self, hay_pista: bool, reproduciendo: bool) {
        let Some(interno) = self.interno.as_mut() else {
            return;
        };

        let estado = (hay_pista, reproduciendo);
        if interno.estado == Some(estado) {
            return;
        }
        interno.estado = Some(estado);

        let botones = botones_miniatura(reproduciendo, hay_pista);
        if let Err(error) = unsafe { interno.barra.ThumbBarUpdateButtons(interno.hwnd, &botones) }
        {
            crate::utils::diagnostico::anotar(&format!("barra de tareas: {error}"));
        }
    }

    /// Republica los tooltips con el idioma actual.
    pub fn refrescar_textos(&mut self, hay_pista: bool, reproduciendo: bool) {
        let Some(interno) = self.interno.as_mut() else {
            return;
        };
        let botones = botones_miniatura(reproduciendo, hay_pista);
        if let Err(error) = unsafe { interno.barra.ThumbBarUpdateButtons(interno.hwnd, &botones) }
        {
            crate::utils::diagnostico::anotar(&format!("barra de tareas: {error}"));
        }
    }
}

#[cfg(not(windows))]
impl BarraTareas {
    pub fn nuevo(_hwnd: Option<isize>, _eventos: Sender<EventoBarra>) -> Self {
        Self {}
    }

    pub fn actualizar(&mut self, _hay_pista: bool, _reproduciendo: bool) {}

    pub fn refrescar_textos(&mut self, _hay_pista: bool, _reproduciendo: bool) {}

    pub fn readjuntar(&mut self) {}
}

/// Define los tres botones del toolbar.
#[cfg(windows)]
fn botones_miniatura(
    reproduciendo: bool,
    hay_pista: bool,
) -> [windows::Win32::UI::Shell::THUMBBUTTON; 3] {
    use windows::Win32::UI::Shell::{THBF_ENABLED, THBF_HIDDEN};

    let (imagen, tooltip) = if reproduciendo {
        (IMAGEN_PAUSAR, texto(Clave::SistemaPausar))
    } else {
        (IMAGEN_REPRODUCIR, texto(Clave::ComunReproducir))
    };
    let estado = if hay_pista {
        THBF_ENABLED
    } else {
        THBF_HIDDEN
    };

    [
        boton(
            BOTON_ANTERIOR,
            IMAGEN_ANTERIOR,
            texto(Clave::SistemaAnterior),
            estado,
        ),
        boton(BOTON_REPRODUCIR, imagen, tooltip, estado),
        boton(
            BOTON_SIGUIENTE,
            IMAGEN_SIGUIENTE,
            texto(Clave::SistemaSiguiente),
            estado,
        ),
    ]
}

/// Construye un `THUMBBUTTON` con imagen de la lista, tooltip y estado.
#[cfg(windows)]
fn boton(
    id: u32,
    imagen: i32,
    tooltip: &str,
    estado: windows::Win32::UI::Shell::THUMBBUTTONFLAGS,
) -> windows::Win32::UI::Shell::THUMBBUTTON {
    use windows::Win32::UI::Shell::{THB_BITMAP, THB_FLAGS, THB_TOOLTIP, THUMBBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::HICON;

    let mut texto = [0u16; 260];
    for (destino, unidad) in texto.iter_mut().zip(tooltip.encode_utf16()) {
        *destino = unidad;
    }

    THUMBBUTTON {
        dwMask: THB_BITMAP | THB_TOOLTIP | THB_FLAGS,
        iId: id,
        iBitmap: imagen as u32,
        hIcon: HICON(std::ptr::null_mut()),
        szTip: texto,
        dwFlags: estado,
    }
}

/// Recibe el clic de un botón y lo reenvía al `App` por el canal.
#[cfg(windows)]
unsafe extern "system" fn al_clic_de_boton(
    hwnd: windows::Win32::Foundation::HWND,
    mensaje: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _subclase: usize,
    datos: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::THBN_CLICKED;
    use windows::Win32::UI::WindowsAndMessaging::WM_COMMAND;

    if mensaje == WM_COMMAND {
        // `HIWORD(wparam)` dice si es un clic del toolbar; `LOWORD` es el `iId`.
        let notificacion = ((wparam.0 >> 16) & 0xFFFF) as u32;
        if notificacion == THBN_CLICKED {
            let id = (wparam.0 & 0xFFFF) as u32;
            let evento = match id {
                BOTON_ANTERIOR => Some(EventoBarra::Anterior),
                BOTON_REPRODUCIR => Some(EventoBarra::Alternar),
                BOTON_SIGUIENTE => Some(EventoBarra::Siguiente),
                _ => None,
            };

            if let Some(evento) = evento {
                // SAFETY: `datos` es la caja creada en `BarraTareas::nuevo`,
                // que se mantiene viva mientras exista esta subclase.
                let emisor = unsafe { &*(datos as *const Sender<EventoBarra>) };
                let _ = emisor.send(evento);
            }
        }
    } else if mensaje == mensaje_barra_creada() {
        // Al ocultar la ventana Windows destruye su botón de la barra de
        // tareas junto con el toolbar; al mostrarla de nuevo hay que volver a
        // agregar los botones.
        let emisor = unsafe { &*(datos as *const Sender<EventoBarra>) };
        let _ = emisor.send(EventoBarra::Recrear(hwnd.0 as isize));
    }

    // SAFETY: se delega el resto del procesamiento a la clase de ventana
    // original de kael.
    unsafe { windows::Win32::UI::Shell::DefSubclassProc(hwnd, mensaje, wparam, lparam) }
}

/// Mensaje que Windows envía cuando crea el botón de la barra de tareas.
///
/// Se registra una sola vez: el identificador es estable durante toda la
/// sesión de Windows.
#[cfg(windows)]
fn mensaje_barra_creada() -> u32 {
    use std::sync::OnceLock;

    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe {
        windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(
            windows::core::w!("TaskbarButtonCreated"),
        )
    })
}

/// Crea la lista de imágenes con los cuatro glifos.
#[cfg(windows)]
fn crear_imagenes(ancho: i32, alto: i32) -> Option<windows::Win32::UI::Controls::HIMAGELIST> {
    use windows::Win32::Graphics::Gdi::{DeleteObject, HGDIOBJ};
    use windows::Win32::UI::Controls::{ILC_COLOR32, ImageList_Add, ImageList_Create};

    let lista = unsafe { ImageList_Create(ancho, alto, ILC_COLOR32, 4, 1) };
    if lista.is_invalid() {
        return None;
    }

    for glifo in [
        Glifo::Anterior,
        Glifo::Reproducir,
        Glifo::Pausar,
        Glifo::Siguiente,
    ] {
        let bitmap = unsafe { bitmap_glifo(glifo, ancho, alto) }?;
        let indice = unsafe { ImageList_Add(lista, bitmap, None) };
        // La lista copia el mapa de bits: se puede liberar ya.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
        }
        if indice < 0 {
            return None;
        }
    }

    Some(lista)
}

/// Glifo dibujado en cada botón.
#[cfg(windows)]
#[derive(Clone, Copy)]
enum Glifo {
    Anterior,
    Reproducir,
    Pausar,
    Siguiente,
}

/// Rasteriza un glifo en un `HBITMAP` de 32 bits con canal alfa.
///
/// Blanco con contorno negro: así se lee sobre el fondo claro y el oscuro de la
/// vista previa sin depender del tema del sistema.
#[cfg(windows)]
unsafe fn bitmap_glifo(
    glifo: Glifo,
    ancho: i32,
    alto: i32,
) -> Option<windows::Win32::Graphics::Gdi::HBITMAP> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS,
    };

    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = ancho;
    // Altura negativa: el origen del bitmap queda arriba.
    info.bmiHeader.biHeight = -alto;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB.0;

    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let bitmap = unsafe {
        CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)
    }
    .ok()?;
    if bits.is_null() {
        return None;
    }

    let (columnas, filas) = (ancho as usize, alto as usize);
    let mut mascara = vec![false; columnas * filas];
    for fila in 0..filas {
        for columna in 0..columnas {
            let x = (columna as f32 + 0.5) / columnas as f32;
            let y = (fila as f32 + 0.5) / filas as f32;
            mascara[fila * columnas + columna] = cubre(glifo, x, y);
        }
    }

    let borde = (ancho.min(alto) / 20).max(1) as usize;
    // SAFETY: `bits` apunta al buffer del DIB, que tiene `columnas * filas`
    // píxeles de 32 bits.
    let pixeles = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u32>(), columnas * filas) };

    for fila in 0..filas {
        for columna in 0..columnas {
            let indice = fila * columnas + columna;
            pixeles[indice] = if mascara[indice] {
                0xFFFF_FFFF // blanco opaco
            } else if hay_vecino(&mascara, columnas, filas, columna, fila, borde) {
                0xFF00_0000 // negro opaco (contorno)
            } else {
                0 // transparente
            };
        }
    }

    Some(bitmap)
}

/// Indica si el glifo cubre el punto (`x`, `y`) en coordenadas `0.0`–`1.0`.
#[cfg(windows)]
fn cubre(glifo: Glifo, x: f32, y: f32) -> bool {
    match glifo {
        Glifo::Reproducir => en_triangulo(x, y, (0.30, 0.12), (0.30, 0.88), (0.84, 0.50)),
        Glifo::Anterior => {
            en_rectangulo(x, y, 0.12, 0.24, 0.12, 0.88)
                || en_triangulo(x, y, (0.84, 0.12), (0.84, 0.88), (0.30, 0.50))
        }
        Glifo::Siguiente => {
            en_rectangulo(x, y, 0.76, 0.88, 0.12, 0.88)
                || en_triangulo(x, y, (0.16, 0.12), (0.16, 0.88), (0.70, 0.50))
        }
        Glifo::Pausar => {
            en_rectangulo(x, y, 0.22, 0.42, 0.12, 0.88)
                || en_rectangulo(x, y, 0.58, 0.78, 0.12, 0.88)
        }
    }
}

/// Punto dentro de un rectángulo.
#[cfg(windows)]
fn en_rectangulo(x: f32, y: f32, x0: f32, x1: f32, y0: f32, y1: f32) -> bool {
    x >= x0 && x <= x1 && y >= y0 && y <= y1
}

/// Punto dentro de un triángulo (producto vectorial por signos).
#[cfg(windows)]
fn en_triangulo(
    x: f32,
    y: f32,
    a: (f32, f32),
    b: (f32, f32),
    c: (f32, f32),
) -> bool {
    let lado = |p: (f32, f32), q: (f32, f32)| (x - q.0) * (p.1 - q.1) - (p.0 - q.0) * (y - q.1);

    let d1 = lado(a, b);
    let d2 = lado(b, c);
    let d3 = lado(c, a);

    let hay_negativo = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let hay_positivo = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;

    !(hay_negativo && hay_positivo)
}

/// Hay algún píxel de la máscara a menos de `radio` píxeles.
#[cfg(windows)]
fn hay_vecino(
    mascara: &[bool],
    columnas: usize,
    filas: usize,
    columna: usize,
    fila: usize,
    radio: usize,
) -> bool {
    let desde_fila = fila.saturating_sub(radio);
    let hasta_fila = (fila + radio).min(filas - 1);
    let desde_columna = columna.saturating_sub(radio);
    let hasta_columna = (columna + radio).min(columnas - 1);

    (desde_fila..=hasta_fila).any(|f| {
        (desde_columna..=hasta_columna).any(|c| mascara[f * columnas + c])
    })
}
