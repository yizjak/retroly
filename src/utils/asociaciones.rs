//! Asociación de Retroly con los tipos de audio en el registro de Windows.
//!
//! Todo se escribe en `HKCU` (sin administrador) bajo `Software\Classes`. Si el
//! ejecutable corre desde un paquete MSIX/Store, no se toca el registro: las
//! asociaciones las declara el manifiesto.
//!
//! Windows **no** permite fijar la app como predeterminada en silencio: la clave
//! `UserChoice` lleva un hash por usuario que solo el propio Windows escribe.
//! [`abrir_predeterminadas`] abre la pantalla de Ajustes de Windows para que el
//! usuario confirme.
//!
//! En Linux se instala un `.desktop` en `~/.local/share/applications` con los
//! tipos MIME de audio y el icono en `hicolor`; la aplicación predeterminada se
//! fija con `xdg-mime` (sin diálogo intermedio, a diferencia de Windows).
//! Fuera de Windows y Linux todas las funciones son no-op.

/// ProgID del tipo de archivo.
#[cfg(windows)]
const PROGID: &str = "Retroly.ArchivoAudio";
/// Clave de la aplicación dentro de `Software\RegisteredApplications`.
#[cfg(windows)]
const APP_REGISTRO: &str = "Retroly";
/// Nombre visible de la aplicación.
#[cfg(windows)]
const NOMBRE_APP: &str = "Retroly";
/// Nombre del ejecutable en `Applications\`.
#[cfg(windows)]
const EJECUTABLE: &str = "Retroly.exe";
/// Extensiones que se asocian (lista única del escáner).
#[cfg(windows)]
use crate::coleccion::escaner::EXTENSIONES;
/// Ruta de `Capabilities` dentro de `HKCU`.
#[cfg(windows)]
const RUTA_CAPABILITIES: &str = "Software\\Retroly\\Capabilities";

// --- Linux (freedesktop) -----------------------------------------------------

/// Archivo del lanzador. GNOME empareja el `app_id`/`WM_CLASS` con este nombre.
#[cfg(target_os = "linux")]
const ARCHIVO_ESCRITORIO: &str = "Retroly.desktop";
/// Tipos MIME que se declaran como reproductor.
#[cfg(target_os = "linux")]
const MIME_TIPOS: [&str; 9] = [
    "audio/flac",
    "audio/x-flac",
    "audio/wav",
    "audio/x-wav",
    "audio/mpeg",
    "audio/mp4",
    "audio/x-m4a",
    "audio/aac",
    "audio/x-aac",
];

/// Instala el lanzador y el icono, y refresca la base de datos del escritorio.
#[cfg(target_os = "linux")]
pub fn registrar() -> anyhow::Result<()> {
    use std::fs;

    let exe = std::env::current_exe()?;
    let datos = dirs::data_dir()
        .ok_or_else(|| anyhow::anyhow!("no hay carpeta de datos del usuario"))?;
    let aplicaciones = datos.join("applications");
    fs::create_dir_all(&aplicaciones)?;

    // Icono del lanzador y del panel de «Abrir con». Se reduce del maestro
    // (1024 px, embebido) al tamaño de `hicolor` al instalarlo.
    if let Some(icono) = icono_256() {
        let carpeta = datos.join("icons/hicolor/256x256/apps");
        if fs::create_dir_all(&carpeta).is_ok() {
            let _ = fs::write(carpeta.join("retroly.png"), icono);
        }
    }

    let mimes = MIME_TIPOS.join(";");
    let contenido = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Retroly\n\
         Comment={comentario}\n\
         Exec={ejecutable} %F\n\
         Icon=retroly\n\
         Terminal=false\n\
         Categories=AudioVideo;Audio;Player;\n\
         MimeType={mimes};\n\
         StartupWMClass=Retroly\n\
         StartupNotify=false\n",
        comentario = crate::idioma::texto(crate::idioma::Clave::AsociacionDescripcion),
        ejecutable = citar(&exe),
    );

    fs::write(aplicaciones.join(ARCHIVO_ESCRITORIO), contenido)?;
    notificar_cambio();
    Ok(())
}

/// Quita el lanzador y el icono instalados.
#[cfg(target_os = "linux")]
pub fn quitar() {
    let Some(datos) = dirs::data_dir() else {
        return;
    };

    let _ = std::fs::remove_file(datos.join("applications").join(ARCHIVO_ESCRITORIO));
    let _ = std::fs::remove_file(datos.join("icons/hicolor/256x256/apps/retroly.png"));
    notificar_cambio();
}

/// Fija Retroly como reproductor predeterminado de audio.
///
/// En Linux no existe el bloqueo de Windows: `xdg-mime` escribe la elección en
/// `~/.config/mimeapps.list` sin intervención del usuario.
/// Se lanza en un hilo aparte para no congelar la UI mientras `xdg-mime` corre.
#[cfg(target_os = "linux")]
pub fn abrir_predeterminadas() {
    std::thread::spawn(|| {
        use std::process::{Command, Stdio};

        for mime in MIME_TIPOS {
            let _ = Command::new("xdg-mime")
                .args(["default", ARCHIVO_ESCRITORIO, mime])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }

        notificar_cambio();
    });
}

/// Refresca la caché de lanzadores del escritorio.
#[cfg(target_os = "linux")]
pub fn notificar_cambio() {
    use std::process::{Command, Stdio};

    if let Some(datos) = dirs::data_dir() {
        let _ = Command::new("update-desktop-database")
            .arg(datos.join("applications"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// PNG de 256 px para `hicolor`, reducido desde el maestro embebido.
#[cfg(target_os = "linux")]
fn icono_256() -> Option<Vec<u8>> {
    let original = include_bytes!("../../recursos/app_icono/1024x1024.png");
    let imagen = image::load_from_memory(original).ok()?;
    let reducida = imagen.resize_exact(256, 256, image::imageops::FilterType::Lanczos3);

    let mut salida = Vec::new();
    reducida
        .write_to(&mut std::io::Cursor::new(&mut salida), image::ImageFormat::Png)
        .ok()?;
    Some(salida)
}

/// Cita una ruta para el campo `Exec` del lanzador.
#[cfg(target_os = "linux")]
fn citar(ruta: &std::path::Path) -> String {
    let mut salida = String::from("\"");

    for caracter in ruta.to_string_lossy().chars() {
        match caracter {
            '\\' | '"' | '`' | '$' => {
                salida.push('\\');
                salida.push(caracter);
            }
            '%' => salida.push_str("%%"),
            _ => salida.push(caracter),
        }
    }

    salida.push('"');
    salida
}

// --- Windows -----------------------------------------------------------------

#[cfg(windows)]
pub fn empaquetado() -> bool {
    use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
    use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;

    let mut longitud = 0u32;
    let estado = unsafe { GetCurrentPackageFullName(&mut longitud, None) };
    estado != APPMODEL_ERROR_NO_PACKAGE
}

#[cfg(not(windows))]
pub fn empaquetado() -> bool {
    false
}

/// Registra todas las claves (idempotente). No hace nada si está empaquetado.
#[cfg(windows)]
pub fn registrar() -> anyhow::Result<()> {
    use crate::idioma::{Clave, texto};

    if empaquetado() {
        return Ok(());
    }

    let exe = std::env::current_exe()?;
    let exe = ruta_ejecutable(&exe);

    let comando = format!("\"{exe}\" \"%1\"");
    let icono = format!("\"{exe}\",2");

    let mut cambio = false;

    // ProgID del tipo de archivo.
    let progid = format!("Software\\Classes\\{PROGID}");
    cambio |= escribir_sz(&progid, None, texto(Clave::AsociacionTipo))?;
    cambio |= escribir_sz(&progid, Some("FriendlyTypeName"), texto(Clave::AsociacionTipo))?;
    cambio |= escribir_sz(&format!("{progid}\\DefaultIcon"), None, &icono)?;
    cambio |= escribir_sz(&format!("{progid}\\shell\\open\\command"), None, &comando)?;
    cambio |= escribir_sz(&format!("{progid}\\shell\\play"), None, texto(Clave::ComunReproducir))?;
    cambio |= escribir_sz(&format!("{progid}\\shell\\play\\command"), None, &comando)?;

    // Extensión → OpenWithProgids (menú «Abrir con…»).
    for extension in EXTENSIONES {
        cambio |= escribir_vacio(
            &format!("Software\\Classes\\.{extension}\\OpenWithProgids"),
            PROGID,
        )?;
    }

    // Aplicación (entrada en «Abrir con…» y tipos soportados).
    let aplicacion = format!("Software\\Classes\\Applications\\{EJECUTABLE}");
    cambio |= escribir_sz(&aplicacion, Some("FriendlyAppName"), NOMBRE_APP)?;
    cambio |= escribir_sz(&format!("{aplicacion}\\DefaultIcon"), None, &icono)?;
    cambio |= escribir_sz(&format!("{aplicacion}\\shell\\open\\command"), None, &comando)?;
    // Multiselección: todos los archivos en un solo proceso (cola temporal).
    cambio |= escribir_sz(
        &format!("{aplicacion}\\shell\\open"),
        Some("MultiSelectModel"),
        "Player",
    )?;
    for extension in EXTENSIONES {
        cambio |= escribir_vacio(
            &format!("{aplicacion}\\SupportedTypes"),
            &format!(".{extension}"),
        )?;
    }

    // Capabilities: lo que lista la pantalla de «aplicaciones predeterminadas».
    cambio |= escribir_sz(RUTA_CAPABILITIES, Some("ApplicationName"), NOMBRE_APP)?;
    cambio |= escribir_sz(
        RUTA_CAPABILITIES,
        Some("ApplicationDescription"),
        texto(Clave::AsociacionDescripcion),
    )?;
    cambio |= escribir_sz(RUTA_CAPABILITIES, Some("ApplicationIcon"), &icono)?;
    for extension in EXTENSIONES {
        cambio |= escribir_sz(
            &format!("{RUTA_CAPABILITIES}\\FileAssociations"),
            Some(&format!(".{extension}")),
            PROGID,
        )?;
    }
    cambio |= escribir_sz(
        "Software\\RegisteredApplications",
        Some(APP_REGISTRO),
        RUTA_CAPABILITIES,
    )?;

    // Solo avisar al Explorador si algo cambió: evita refrescar todos los
    // iconos del escritorio en cada arranque.
    if cambio {
        notificar_cambio();
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn registrar() -> anyhow::Result<()> {
    Ok(())
}

/// Elimina nuestras claves del registro.
#[cfg(windows)]
pub fn quitar() {
    for ruta in [
        format!("Software\\Classes\\{PROGID}"),
        format!("Software\\Classes\\Applications\\{EJECUTABLE}"),
        RUTA_CAPABILITIES.to_string(),
    ] {
        borrar_clave(&ruta);
    }

    // Quita el ProgID de los OpenWithProgids de cada extensión.
    for extension in EXTENSIONES {
        borrar_valor(
            &format!("Software\\Classes\\.{extension}\\OpenWithProgids"),
            PROGID,
        );
    }

    // Quita RegisteredApplications\Retroly.
    borrar_valor("Software\\RegisteredApplications", APP_REGISTRO);

    notificar_cambio();
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn quitar() {}

/// Abre la pantalla de «aplicaciones predeterminadas» de Windows.
///
/// Windows 11 22H2+ acepta el filtro por aplicación; si la versión no lo
/// soporta, se abre la pantalla genérica.
///
/// Se lanza en un hilo aparte: `ShellExecuteW` puede bombear mensajes y
/// reentrar la UI mientras el clic mantiene prestado `App` (igual que
/// `utils/enlace.rs`).
#[cfg(windows)]
pub fn abrir_predeterminadas() {
    std::thread::spawn(|| {
        if !shell_open("ms-settings:defaultapps?registeredAppUser=Retroly") {
            let _ = shell_open("ms-settings:defaultapps");
        }
    });
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn abrir_predeterminadas() {}

/// Avisa al Explorador de que las asociaciones cambiaron (refresca iconos).
#[cfg(windows)]
pub fn notificar_cambio() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};

    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

// --- Helpers (Windows) -------------------------------------------------------

/// Convierte la ruta del ejecutable a una cadena sin el prefijo `\\?\`.
///
/// `current_exe` puede devolver la ruta extendida de Windows; en el registro se
/// prefiere la forma normal para que el Explorador la resuelva.
#[cfg(windows)]
fn ruta_ejecutable(ruta: &std::path::Path) -> String {
    let texto = ruta.to_string_lossy();
    texto.strip_prefix(r"\\?\").unwrap_or(&texto).to_string()
}

/// Comprueba el estado de una llamada al registro.
#[cfg(windows)]
fn comprobar(estado: windows::Win32::Foundation::WIN32_ERROR) -> anyhow::Result<()> {
    if estado == windows::Win32::Foundation::ERROR_SUCCESS {
        Ok(())
    } else {
        Err(anyhow::anyhow!("registro de Windows: error {}", estado.0))
    }
}

/// Crea (o abre) una clave `HKCU` y la devuelve lista para escribir.
#[cfg(windows)]
fn crear_clave(ruta: &str) -> anyhow::Result<windows::Win32::System::Registry::HKEY> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, RegCreateKeyExW,
    };

    let mut clave = HKEY::default();
    let ruta_h = HSTRING::from(ruta);
    let clase_h = HSTRING::new();

    let estado = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &ruta_h,
            None,
            &clase_h,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut clave,
            None,
        )
    };
    comprobar(estado)?;
    Ok(clave)
}

/// Escribe un valor `REG_SZ`; `nombre` `None` escribe el valor `(Default)`.
/// Devuelve `true` solo si el valor cambió (no reescribe si ya coincide).
#[cfg(windows)]
fn escribir_sz(ruta: &str, nombre: Option<&str>, valor: &str) -> anyhow::Result<bool> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{REG_SZ, RegCloseKey, RegSetValueExW};

    if leer_valor(ruta, nombre.unwrap_or(""))
        .is_some_and(|(tipo, datos)| tipo == REG_SZ && texto_utf16(&datos).as_deref() == Some(valor))
    {
        return Ok(false);
    }

    let clave = crear_clave(ruta)?;
    let nombre_h = HSTRING::from(nombre.unwrap_or(""));
    let datos = bytes_utf16(valor);

    let estado = unsafe { RegSetValueExW(clave, &nombre_h, None, REG_SZ, Some(datos.as_slice())) };
    unsafe {
        let _ = RegCloseKey(clave);
    }
    comprobar(estado)?;
    Ok(true)
}

/// Escribe un valor vacío (`REG_NONE`) con el nombre indicado si no existe.
///
/// Se usa para las entradas de `OpenWithProgids` y `SupportedTypes`, donde solo
/// importa la existencia del nombre. Devuelve `true` si lo creó.
#[cfg(windows)]
fn escribir_vacio(ruta: &str, nombre: &str) -> anyhow::Result<bool> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{REG_NONE, RegCloseKey, RegSetValueExW};

    if leer_valor(ruta, nombre).is_some() {
        return Ok(false);
    }

    let clave = crear_clave(ruta)?;
    let nombre_h = HSTRING::from(nombre);

    let estado = unsafe { RegSetValueExW(clave, &nombre_h, None, REG_NONE, None) };
    unsafe {
        let _ = RegCloseKey(clave);
    }
    comprobar(estado)?;
    Ok(true)
}

/// Lee un valor `HKCU` (tipo y bytes) sin crear claves ni tocarlas.
#[cfg(windows)]
fn leer_valor(ruta: &str, nombre: &str) -> Option<(windows::Win32::System::Registry::REG_VALUE_TYPE, Vec<u8>)> {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };

    let mut clave = HKEY::default();
    let ruta_h = HSTRING::from(ruta);
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &ruta_h, None, KEY_QUERY_VALUE, &mut clave) }
        != ERROR_SUCCESS
    {
        return None;
    }

    let nombre_h = HSTRING::from(nombre);
    let mut tipo = windows::Win32::System::Registry::REG_VALUE_TYPE::default();
    let mut longitud = 0u32;
    let estado = unsafe {
        RegQueryValueExW(clave, &nombre_h, None, Some(&mut tipo), None, Some(&mut longitud))
    };
    if estado != ERROR_SUCCESS {
        unsafe {
            let _ = RegCloseKey(clave);
        }
        return None;
    }

    let mut datos = vec![0u8; longitud as usize];
    let estado = unsafe {
        RegQueryValueExW(
            clave,
            &nombre_h,
            None,
            Some(&mut tipo),
            Some(datos.as_mut_ptr()),
            Some(&mut longitud),
        )
    };
    unsafe {
        let _ = RegCloseKey(clave);
    }
    if estado != ERROR_SUCCESS {
        return None;
    }
    datos.truncate(longitud as usize);
    Some((tipo, datos))
}

/// Decodifica un `REG_SZ` en UTF-16 little-endian sin el terminador nulo.
#[cfg(windows)]
fn texto_utf16(datos: &[u8]) -> Option<String> {
    if datos.len() % 2 != 0 {
        return None;
    }
    let unidades: Vec<u16> = datos
        .chunks_exact(2)
        .map(|par| u16::from_le_bytes([par[0], par[1]]))
        .collect();
    let fin = unidades
        .iter()
        .rposition(|&unidad| unidad != 0)
        .map_or(0, |indice| indice + 1);
    String::from_utf16(&unidades[..fin]).ok()
}

/// Borra una clave completa (con sus subclaves y valores).
#[cfg(windows)]
fn borrar_clave(ruta: &str) {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};

    let ruta_h = HSTRING::from(ruta);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &ruta_h);
    }
}

/// Borra un valor concreto de una clave existente (ignora si no existe).
#[cfg(windows)]
fn borrar_valor(ruta: &str, nombre: &str) {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_WRITE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    };

    let mut clave = HKEY::default();
    let ruta_h = HSTRING::from(ruta);

    let abierto = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &ruta_h, None, KEY_WRITE, &mut clave) };
    if abierto != ERROR_SUCCESS {
        return;
    }

    let nombre_h = HSTRING::from(nombre);
    unsafe {
        let _ = RegDeleteValueW(clave, &nombre_h);
        let _ = RegCloseKey(clave);
    }
}

/// Abre un URI con `ShellExecuteW`; `true` si el shell lo lanzó.
#[cfg(windows)]
fn shell_open(uri: &str) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let uri_h = HSTRING::from(uri);
    let abrir_h = HSTRING::from("open");
    let vacio = HSTRING::new();

    let resultado = unsafe {
        ShellExecuteW(
            None,
            &abrir_h,
            &uri_h,
            &vacio,
            &vacio,
            SW_SHOWNORMAL,
        )
    };

    resultado.0 as isize > 32
}

/// UTF-16 little-endian terminado en cero, como bytes para `RegSetValueExW`.
#[cfg(windows)]
fn bytes_utf16(texto: &str) -> Vec<u8> {
    texto
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(|unidad| unidad.to_le_bytes())
        .collect()
}

#[cfg(all(test, windows))]
mod tests {
    use super::{bytes_utf16, texto_utf16};

    #[test]
    fn texto_utf16_redondea_y_descarta_terminador() {
        assert_eq!(texto_utf16(&bytes_utf16("Retroly.exe")).as_deref(), Some("Retroly.exe"));
        assert_eq!(texto_utf16(&bytes_utf16("")).as_deref(), Some(""));
        assert_eq!(texto_utf16(&[0x41]), None);
    }
}
