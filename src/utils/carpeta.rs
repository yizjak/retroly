//! Selector nativo de carpetas del sistema operativo.
//!
//! En Windows se usa el diálogo moderno de Explorer (`IFileOpenDialog` con
//! `FOS_PICKFOLDERS`) y se le pasa la ventana de ajustes como dueña. Al ser un
//! diálogo modal propiedad de esa ventana, Windows deshabilita la ventana
//! mientras está abierto, lo mantiene por encima y aplica su comportamiento
//! nativo al intentar interactuar con el dueño (parpadeo y sonido del sistema).
//!
//! En Linux se delega en el selector del escritorio: `zenity` (GNOME, Xfce…) y
//! `kdialog` (KDE) como respaldo. Ambos son bloqueantes, así que se invocan
//! desde el hilo de fondo que ya usa `App` para pedir la carpeta. El diálogo se
//! pide modal (`--modal` en zenity) y, cuando hay XID X11, adjunto a la ventana
//! (`--attach` en kdialog) para que quede montado sobre la app. Que esa
//! modalidad bloquee a Retroly de verdad no lo garantiza zenity (es otro
//! proceso), así que `utils::ventana::habilitar_ventana` captura los botones y
//! las teclas de la ventana mientras el selector está abierto.

use std::path::{Path, PathBuf};

/// Abre el explorador del sistema para elegir una carpeta.
///
/// `dueno` es el identificador nativo de la ventana que queda bloqueada
/// mientras el diálogo está abierto (HWND en Windows, XID X11 en Linux).
pub fn elegir_carpeta(carpeta_actual: &Path, dueno: Option<isize>) -> Option<PathBuf> {
    let _bloqueo = crate::utils::ventana::BloqueoVentanaDialogo::nuevo(dueno);
    #[cfg(target_os = "windows")]
    {
        let actual = carpeta_actual.to_path_buf();
        // El diálogo modal necesita su propia bomba de mensajes y COM en un
        // apartamento STA: se aísla en un hilo que se une al cerrarse.
        std::thread::spawn(move || elegir_carpeta_windows(&actual, dueno))
            .join()
            .ok()
            .flatten()
    }

    #[cfg(target_os = "linux")]
    {
        elegir_carpeta_linux(carpeta_actual, dueno)
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (carpeta_actual, dueno);
        // TODO(fase4): osascript en macOS.
        None
    }
}

/// Abre el gestor de archivos del sistema con `ruta` resaltada.
///
/// En Windows se parte de `SHOpenFolderAndSelectItems` y en Linux de
/// `FileManager1.ShowItems` (D-Bus), que abren la carpeta con el archivo
/// seleccionado. Se lanza en un hilo aparte: en Windows el shell puede bombear
/// mensajes y reentrar la UI de kael, y en Linux los lanzadores tardan en
/// volver.
pub fn abrir_contenedor(ruta: &Path) {
    let ruta = ruta.to_path_buf();
    std::thread::spawn(move || abrir_contenedor_bloqueante(&ruta));
}

#[cfg(target_os = "windows")]
fn abrir_contenedor_bloqueante(ruta: &Path) {
    if revelar_en_explorador(ruta) {
        return;
    }

    // Respaldo: `explorer /select,` por si el shell no pudo resolver el PIDL
    // (por ejemplo, con una ruta que ya no existe).
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    // `raw_arg` evita que Rust entrecomille el argumento entero: Explorer
    // espera las comillas solo alrededor de la ruta. `/select,` deja el archivo
    // resaltado en la lista.
    let seleccion = format!("/select,\"{}\"", ruta.display());
    if let Err(error) = Command::new("explorer").raw_arg(seleccion).spawn() {
        crate::utils::diagnostico::anotar(&format!("abrir carpeta: {error}"));
    }
}

/// Abre el Explorador en la carpeta de `ruta` con el archivo resaltado.
///
/// Usa `SHOpenFolderAndSelectItems`, la API del shell pensada para «revelar un
/// elemento»: pasar el PIDL del archivo con `cidl = 0` abre su carpeta y lo
/// selecciona. Es fiable desde una app empaquetada (MSIX), donde el truco de
/// línea de comandos `explorer /select,` puede lanzarse sin revelar nada.
#[cfg(target_os = "windows")]
fn revelar_en_explorador(ruta: &Path) -> bool {
    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx,
    };
    use windows::Win32::UI::Shell::{SHOpenFolderAndSelectItems, SHParseDisplayName};
    use windows::core::HSTRING;

    // SAFETY: COM se inicializa y libera en este mismo hilo; el PIDL devuelto
    // por `SHParseDisplayName` se libera con `CoTaskMemFree` antes de salir.
    unsafe {
        let inicializado = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();

        let resultado = (|| -> windows::core::Result<()> {
            let mut pidl = std::ptr::null_mut();
            SHParseDisplayName(&HSTRING::from(ruta), None::<&IBindCtx>, &mut pidl, 0, None)?;
            if pidl.is_null() {
                return Err(windows::core::Error::empty());
            }
            let abierto = SHOpenFolderAndSelectItems(pidl as *const _, None, 0);
            CoTaskMemFree(Some(pidl as *const core::ffi::c_void));
            abierto
        })();

        if inicializado {
            CoUninitialize();
        }

        match resultado {
            Ok(()) => true,
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!(
                    "abrir carpeta: SHOpenFolderAndSelectItems: {error}"
                ));
                false
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn abrir_contenedor_bloqueante(ruta: &Path) {
    use std::ffi::OsString;
    use std::process::{Command, Stdio};

    // La interfaz estándar del escritorio abre la carpeta con el archivo
    // resaltado. `--print-reply` espera la respuesta para detectar si el gestor
    // no la implementa y poder caer al respaldo.
    let estado = Command::new("dbus-send")
        .args([
            "--session",
            "--dest=org.freedesktop.FileManager1",
            "--type=method_call",
            "--print-reply",
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1.ShowItems",
        ])
        .arg(format!("array:string:{}", uri_archivo(ruta)))
        .arg("string:")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if matches!(estado, Ok(estado) if estado.success()) {
        return;
    }

    // Respaldo: abrir la carpeta que contiene el archivo.
    let carpeta = ruta.parent().unwrap_or(ruta);
    let mut ultimo_fallo = None;
    let candidatos: [(&str, Vec<OsString>); 2] = [
        ("xdg-open", vec![carpeta.as_os_str().to_owned()]),
        (
            "gio",
            vec![OsString::from("open"), carpeta.as_os_str().to_owned()],
        ),
    ];

    for (programa, argumentos) in candidatos {
        match Command::new(programa).args(&argumentos).status() {
            Ok(estado) if estado.success() => return,
            Ok(estado) => ultimo_fallo = Some(format!("{programa} terminó con {estado}")),
            Err(error) => ultimo_fallo = Some(format!("{programa}: {error}")),
        }
    }

    if let Some(fallo) = ultimo_fallo {
        crate::utils::diagnostico::anotar(&format!("abrir carpeta: {fallo}"));
    }
}

/// Convierte una ruta en un URI `file://` con los bytes fuera del conjunto
/// permitido codificados en porcentaje.
#[cfg(target_os = "linux")]
fn uri_archivo(ruta: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;

    let mut uri = String::from("file://");
    for &byte in ruta.as_os_str().as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(byte as char);
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn abrir_contenedor_bloqueante(_ruta: &Path) {
    // TODO(fase4): `open -R` en macOS.
}

/// Ejecuta un selector del escritorio.
///
/// Devuelve `None` si el programa no se pudo lanzar (no está instalado) para
/// que el llamador pruebe el siguiente; `Some(None)` si se abrió y el usuario
/// canceló (no hay que encadenar otro diálogo); `Some(ruta)` si eligió.
#[cfg(target_os = "linux")]
pub(crate) fn ejecutar_selector(mut comando: std::process::Command) -> Option<Option<PathBuf>> {
    let salida = comando.output().ok()?;

    if !salida.status.success() {
        return Some(None);
    }

    let texto = String::from_utf8_lossy(&salida.stdout);
    let ruta = texto.trim();
    Some((!ruta.is_empty()).then(|| PathBuf::from(ruta)))
}

/// Convierte el identificador nativo de la ventana en un XID que `kdialog`
/// acepta con `--attach`.
///
/// En Linux `identificador_nativo` solo devuelve un id con el backend X11; sin
/// ventana X11 se devuelve `None`.
#[cfg(target_os = "linux")]
pub(crate) fn xid_dueno(dueno: Option<isize>) -> Option<String> {
    dueno.filter(|id| *id > 0).map(|id| id.to_string())
}

#[cfg(target_os = "linux")]
fn elegir_carpeta_linux(carpeta_actual: &Path, dueno: Option<isize>) -> Option<PathBuf> {
    use std::process::Command;

    let titulo = crate::idioma::texto(crate::idioma::Clave::SistemaSeleccionarCarpeta);
    let inicial = if carpeta_actual.as_os_str().is_empty() {
        dirs::home_dir().unwrap_or_default()
    } else {
        carpeta_actual.to_path_buf()
    };

    // zenity necesita la barra final para abrir el diálogo *dentro* de la
    // carpeta en vez de dejarla preseleccionada.
    let mut zenity = Command::new("zenity");
    zenity.args([
        "--file-selection",
        "--directory",
        "--modal",
        "--title",
        &titulo,
    ]);
    if !inicial.as_os_str().is_empty() {
        zenity.arg(format!("--filename={}/", inicial.display()));
    }
    if let Some(resultado) = ejecutar_selector(zenity) {
        return resultado;
    }

    let mut kdialog = Command::new("kdialog");
    if let Some(ventana) = xid_dueno(dueno) {
        kdialog.args(["--attach", &ventana]);
    }
    kdialog.args(["--getexistingdirectory", &inicial.to_string_lossy()]);
    kdialog.args(["--title", &titulo]);
    if let Some(resultado) = ejecutar_selector(kdialog) {
        return resultado;
    }

    crate::utils::diagnostico::anotar(
        "selector de carpeta: no se encontró zenity ni kdialog; instala uno de los dos",
    );
    None
}

#[cfg(target_os = "windows")]
fn elegir_carpeta_windows(carpeta_actual: &Path, dueno: Option<isize>) -> Option<PathBuf> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize, IBindCtx,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
        IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PWSTR};

    // SAFETY: COM se inicializa y libera en este mismo hilo; todas las
    // interfaces viven dentro de este bloque y no se envían a otro hilo.
    unsafe {
        let inicializado = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();

        let resultado = (|| -> Option<PathBuf> {
            let dialogo: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;

            let opciones = dialogo.GetOptions().ok()?
                | FOS_PICKFOLDERS
                | FOS_FORCEFILESYSTEM
                | FOS_PATHMUSTEXIST;
            let _ = dialogo.SetOptions(opciones);
            let _ = dialogo.SetTitle(&HSTRING::from(crate::idioma::texto(
                crate::idioma::Clave::SistemaSeleccionarCarpeta,
            )));

            if !carpeta_actual.as_os_str().is_empty() {
                let item: windows::core::Result<IShellItem> =
                    SHCreateItemFromParsingName(&HSTRING::from(carpeta_actual), None::<&IBindCtx>);
                if let Ok(item) = item {
                    let _ = dialogo.SetFolder(&item);
                }
            }

            let dueno = dueno.map(|hwnd| HWND(hwnd as *mut core::ffi::c_void));
            if let Err(error) = dialogo.Show(dueno) {
                if error.code() != ERROR_CANCELLED.to_hresult() {
                    crate::utils::diagnostico::anotar(&format!("selector de carpeta: {error}"));
                }
                return None;
            }

            let item = dialogo.GetResult().ok()?;
            let nombre: PWSTR = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let texto = nombre.to_string().ok();
            CoTaskMemFree(Some(nombre.as_ptr() as *const core::ffi::c_void));

            texto
                .filter(|ruta| !ruta.trim().is_empty())
                .map(PathBuf::from)
        })();

        if inicializado {
            CoUninitialize();
        }

        resultado
    }
}
