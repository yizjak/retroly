//! Selector nativo para guardar un archivo en el sistema operativo.
//!
//! En Windows se usa `IFileSaveDialog` con la ventana que invoca como dueña
//! (`Show(Some(hwnd))`), el mismo esquema que `utils::carpeta`: el diálogo queda
//! montado sobre la app y el sistema la deshabilita mientras está abierto. En
//! Linux se usa `zenity --file-selection --save` (GNOME, Xfce…) con
//! `kdialog --getsavefilename` (KDE) como respaldo, en modo modal y, con XID
//! X11, adjunto a la ventana. El bloqueo de Retroly mientras el selector está
//! abierto corre a cargo de `utils::ventana::habilitar_ventana` (captura XI2).
//! Siempre desde el hilo de fondo que ya abre el diálogo.

use std::path::{Path, PathBuf};

/// Abre el diálogo "Guardar como" y devuelve la ruta elegida.
///
/// `dueno` es el identificador nativo de la ventana que queda bloqueada
/// mientras el diálogo está abierto (HWND en Windows, XID X11 en Linux).
pub fn elegir_ruta_guardado(
    nombre_sugerido: &str,
    carpeta_inicial: &Path,
    dueno: Option<isize>,
) -> Option<PathBuf> {
    let _bloqueo = crate::utils::ventana::BloqueoVentanaDialogo::nuevo(dueno);
    #[cfg(target_os = "windows")]
    {
        let nombre = nombre_sugerido.to_owned();
        let inicial = carpeta_inicial.to_path_buf();
        // Igual que en `utils::carpeta`: el diálogo modal necesita COM en un
        // apartamento STA y su propia bomba de mensajes, así que se aísla en un
        // hilo que se une al cerrarse.
        std::thread::spawn(move || elegir_ruta_windows(&nombre, &inicial, dueno))
            .join()
            .ok()
            .flatten()
    }

    #[cfg(target_os = "linux")]
    {
        elegir_ruta_linux(nombre_sugerido, carpeta_inicial, dueno)
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (nombre_sugerido, carpeta_inicial, dueno);
        // TODO(fase4): osascript en macOS.
        None
    }
}

/// Añade la extensión que el selector deja opcional.
#[cfg(target_os = "linux")]
fn con_extension(ruta: Option<PathBuf>) -> Option<PathBuf> {
    ruta.map(|mut ruta| {
        if ruta.extension().is_none() {
            ruta.set_extension("m3u8");
        }
        ruta
    })
}

#[cfg(target_os = "linux")]
fn elegir_ruta_linux(
    nombre_sugerido: &str,
    carpeta_inicial: &Path,
    dueno: Option<isize>,
) -> Option<PathBuf> {
    use crate::utils::carpeta::ejecutar_selector;
    use std::process::Command;

    let titulo = crate::idioma::texto(crate::idioma::Clave::SistemaExportarLista);
    let inicial = if carpeta_inicial.as_os_str().is_empty() {
        dirs::home_dir().unwrap_or_default()
    } else {
        carpeta_inicial.to_path_buf()
    };
    let destino = inicial.join(nombre_sugerido);

    let mut zenity = Command::new("zenity");
    zenity.args([
        "--file-selection",
        "--save",
        "--confirm-overwrite",
        "--modal",
        "--title",
        &titulo,
        "--file-filter=*.m3u8",
    ]);
    zenity.arg(format!("--filename={}", destino.display()));
    if let Some(resultado) = ejecutar_selector(zenity) {
        return con_extension(resultado);
    }

    let mut kdialog = Command::new("kdialog");
    if let Some(ventana) = crate::utils::carpeta::xid_dueno(dueno) {
        kdialog.args(["--attach", &ventana]);
    }
    kdialog.arg("--getsavefilename");
    kdialog.arg(destino.to_string_lossy().as_ref());
    kdialog.arg("*.m3u8");
    kdialog.args(["--title", &titulo]);
    if let Some(resultado) = ejecutar_selector(kdialog) {
        return con_extension(resultado);
    }

    crate::utils::diagnostico::anotar(
        "guardar como: no se encontró zenity ni kdialog; instala uno de los dos",
    );
    None
}

#[cfg(target_os = "windows")]
fn elegir_ruta_windows(
    nombre_sugerido: &str,
    carpeta_inicial: &Path,
    dueno: Option<isize>,
) -> Option<PathBuf> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize, IBindCtx,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FileSaveDialog,
        IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PWSTR};

    // SAFETY: COM se inicializa y libera en este mismo hilo; todas las
    // interfaces viven dentro de este bloque y no se envían a otro hilo.
    unsafe {
        let inicializado = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();

        let resultado = (|| -> Option<PathBuf> {
            let dialogo: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;

            let mut opciones = FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST;
            if let Ok(actuales) = dialogo.GetOptions() {
                opciones |= actuales;
            }
            let _ = dialogo.SetOptions(opciones);

            crate::utils::dialogo::aplicar_filtro(
                &dialogo,
                crate::idioma::Clave::SistemaFiltroM3u8,
            );
            let _ = dialogo.SetDefaultExtension(&HSTRING::from("m3u8"));
            let _ = dialogo.SetFileName(&HSTRING::from(nombre_sugerido));
            let _ = dialogo.SetTitle(&HSTRING::from(crate::idioma::texto(
                crate::idioma::Clave::SistemaExportarLista,
            )));

            if !carpeta_inicial.as_os_str().is_empty() {
                let item: windows::core::Result<IShellItem> = SHCreateItemFromParsingName(
                    &HSTRING::from(carpeta_inicial),
                    None::<&IBindCtx>,
                );
                if let Ok(item) = item {
                    let _ = dialogo.SetFolder(&item);
                }
            }

            // El dueño hace el diálogo modal: Windows deshabilita la ventana y
            // lo monta sobre ella, aunque esté en el monitor secundario.
            let dueno = dueno.map(|hwnd| HWND(hwnd as *mut core::ffi::c_void));
            if let Err(error) = dialogo.Show(dueno) {
                if error.code() != ERROR_CANCELLED.to_hresult() {
                    crate::utils::diagnostico::anotar(&format!("guardar como: {error}"));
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
