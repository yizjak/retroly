//! Selector nativo de archivos del sistema operativo.
//!
//! Se usa para importar playlists M3U8 y para elegir la carátula de una pista,
//! un álbum o una lista. En Windows se usa `IFileOpenDialog` con la ventana que
//! invoca como dueña (`Show(Some(hwnd))`), el mismo esquema que
//! `utils::carpeta`: el diálogo queda montado sobre la app y el sistema la
//! deshabilita mientras está abierto. En Linux se delega en `zenity` con
//! `kdialog` como respaldo, en modo modal y, con XID X11, adjunto a la ventana.
//! El bloqueo de Retroly mientras el selector está abierto corre a cargo de
//! `utils::ventana::habilitar_ventana` (captura XI2). Como en `utils::carpeta`,
//! la llamada es bloqueante y se hace desde el hilo
//! de fondo que usa `App`.

use std::path::{Path, PathBuf};

use crate::idioma::Clave;

/// Abre el diálogo «Abrir» filtrado a playlists M3U8.
///
/// `multiple` permite elegir varios archivos a la vez. `dueno` es el
/// identificador nativo de la ventana que queda bloqueada mientras el diálogo
/// está abierto (HWND en Windows, XID X11 en Linux).
pub fn elegir_listas(
    carpeta_inicial: &Path,
    multiple: bool,
    dueno: Option<isize>,
) -> Vec<PathBuf> {
    elegir_archivos(
        carpeta_inicial,
        multiple,
        Clave::SistemaImportarLista,
        Clave::SistemaFiltroM3u8,
        dueno,
    )
}

/// Abre el diálogo «Abrir» filtrado a imágenes PNG/JPEG y devuelve la elegida.
///
/// Se usa para la carátula de los modales de edición. El filtro del sistema
/// deja fuera el resto de formatos; el decodificador de `coleccion` vuelve a
/// comprobarlo.
pub fn elegir_imagen(dueno: Option<isize>) -> Option<PathBuf> {
    // Las imágenes suelen estar en la carpeta de fotos del usuario.
    let carpeta = dirs::picture_dir().unwrap_or_default();

    elegir_archivos(
        &carpeta,
        false,
        Clave::SistemaElegirCaratula,
        Clave::SistemaFiltroImagen,
        dueno,
    )
    .into_iter()
    .next()
}

/// Abre un diálogo «Abrir» con el título y el filtro del catálogo de idioma.
fn elegir_archivos(
    carpeta_inicial: &Path,
    multiple: bool,
    titulo: Clave,
    filtro: Clave,
    dueno: Option<isize>,
) -> Vec<PathBuf> {
    let _bloqueo = crate::utils::ventana::BloqueoVentanaDialogo::nuevo(dueno);
    #[cfg(target_os = "windows")]
    {
        let inicial = carpeta_inicial.to_path_buf();
        // Igual que en `utils::carpeta`: el diálogo modal necesita COM en un
        // apartamento STA y su propia bomba de mensajes, así que se aísla en un
        // hilo que se une al cerrarse.
        std::thread::spawn(move || elegir_archivos_windows(&inicial, multiple, titulo, filtro, dueno))
            .join()
            .unwrap_or_default()
    }

    #[cfg(target_os = "linux")]
    {
        elegir_archivos_linux(carpeta_inicial, multiple, titulo, filtro, dueno)
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (carpeta_inicial, multiple, titulo, filtro, dueno);
        // TODO(fase4): osascript en macOS.
        Vec::new()
    }
}

/// Ejecuta un selector del escritorio que puede devolver varias rutas.
///
/// Devuelve `None` si el programa no se pudo lanzar (no está instalado) para
/// que el llamador pruebe el siguiente; `Some(rutas)` si se abrió, aunque el
/// usuario cancelara (vector vacío).
#[cfg(target_os = "linux")]
fn ejecutar_selector_multiple(
    mut comando: std::process::Command,
    separador: char,
) -> Option<Vec<PathBuf>> {
    let salida = comando.output().ok()?;

    if !salida.status.success() {
        return Some(Vec::new());
    }

    let texto = String::from_utf8_lossy(&salida.stdout);
    Some(
        texto
            .split(separador)
            .map(str::trim)
            .filter(|ruta| !ruta.is_empty())
            .map(PathBuf::from)
            .collect(),
    )
}

/// Patrones del filtro (`*.png;*.jpg`) con espacios: es lo que esperan zenity
/// y kdialog para varios tipos a la vez.
#[cfg(target_os = "linux")]
fn patron_linux(filtro: Clave) -> String {
    let texto = crate::idioma::texto(filtro);
    let patron = texto.split('|').nth(1).unwrap_or("*.m3u8");
    patron.replace(';', " ")
}

#[cfg(target_os = "linux")]
fn elegir_archivos_linux(
    carpeta_inicial: &Path,
    multiple: bool,
    titulo: Clave,
    filtro: Clave,
    dueno: Option<isize>,
) -> Vec<PathBuf> {
    use std::process::Command;

    let titulo = crate::idioma::texto(titulo);
    let patron = patron_linux(filtro);
    let inicial = if carpeta_inicial.as_os_str().is_empty() {
        dirs::home_dir().unwrap_or_default()
    } else {
        carpeta_inicial.to_path_buf()
    };

    // zenity une los archivos con `|`; kdialog los separa por líneas.
    let filtro_zenity = format!("--file-filter={patron}");
    let mut zenity = Command::new("zenity");
    zenity.args([
        "--file-selection",
        "--modal",
        "--title",
        titulo,
        filtro_zenity.as_str(),
    ]);
    if multiple {
        zenity.args(["--multiple", "--separator=|"]);
    }
    if !inicial.as_os_str().is_empty() {
        zenity.arg(format!("--filename={}/", inicial.display()));
    }
    if let Some(rutas) = ejecutar_selector_multiple(zenity, '|') {
        return rutas;
    }

    let inicial_texto = inicial.to_string_lossy().into_owned();
    let mut kdialog = Command::new("kdialog");
    if let Some(ventana) = crate::utils::carpeta::xid_dueno(dueno) {
        kdialog.args(["--attach", &ventana]);
    }
    kdialog.args(["--getopenfilename", &inicial_texto, &patron]);
    if multiple {
        kdialog.args(["--multiple", "--separate-output"]);
    }
    kdialog.args(["--title", titulo]);
    if let Some(rutas) = ejecutar_selector_multiple(kdialog, '\n') {
        return rutas;
    }

    crate::utils::diagnostico::anotar(
        "selector de archivos: no se encontró zenity ni kdialog; instala uno de los dos",
    );
    Vec::new()
}

#[cfg(target_os = "windows")]
fn elegir_archivos_windows(
    carpeta_inicial: &Path,
    multiple: bool,
    titulo: Clave,
    filtro: Clave,
    dueno: Option<isize>,
) -> Vec<PathBuf> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize, IBindCtx,
    };
    use windows::Win32::UI::Shell::{
        FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST,
        FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
        SIGDN_FILESYSPATH,
    };
    use windows::core::HSTRING;

    // SAFETY: COM se inicializa y libera en este mismo hilo; todas las
    // interfaces viven dentro de este bloque y no se envían a otro hilo.
    unsafe {
        let inicializado = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();

        let resultado = (|| -> Vec<PathBuf> {
            let Ok(dialogo) =
                CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            else {
                return Vec::new();
            };

            let mut opciones = FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST;
            if multiple {
                opciones |= FOS_ALLOWMULTISELECT;
            }
            if let Ok(actuales) = dialogo.GetOptions() {
                opciones |= actuales;
            }
            let _ = dialogo.SetOptions(opciones);

            crate::utils::dialogo::aplicar_filtro(&dialogo, filtro);
            let _ = dialogo.SetTitle(&HSTRING::from(crate::idioma::texto(titulo)));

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
                    crate::utils::diagnostico::anotar(&format!("selector de archivos: {error}"));
                }
                return Vec::new();
            }

            let Ok(items) = dialogo.GetResults() else {
                return Vec::new();
            };
            let total = items.GetCount().unwrap_or(0);

            let mut rutas = Vec::new();
            for indice in 0..total {
                let Ok(item) = items.GetItemAt(indice) else {
                    continue;
                };
                let Ok(nombre) = item.GetDisplayName(SIGDN_FILESYSPATH) else {
                    continue;
                };
                let texto = nombre.to_string().ok();
                CoTaskMemFree(Some(nombre.as_ptr() as *const core::ffi::c_void));
                if let Some(texto) = texto.filter(|ruta| !ruta.trim().is_empty()) {
                    rutas.push(PathBuf::from(texto));
                }
            }
            rutas
        })();

        if inicializado {
            CoUninitialize();
        }

        resultado
    }
}
