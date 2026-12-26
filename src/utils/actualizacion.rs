//! Frontera de plataforma del actualizador: qué sistema la admite, si es la
//! versión de Microsoft Store y cómo instalar/relanzar en cada SO.
//!
//! - Windows no-MSIX: lanza en oculto un PowerShell que espera al PID actual,
//!   ejecuta en silencio el instalador (el `.exe` con `/quiet`, que a su vez
//!   lanza `msiexec /qn /norestart`; o `msiexec /i <msi> /passive /norestart`
//!   si llegó un `.msi` de una release antigua) y, si termina bien, abre
//!   `%LOCALAPPDATA%\Programs\Retroly\Retroly.exe`.
//! - Linux: si corre como AppImage (`$APPIMAGE`) y la carpeta es escribible,
//!   copia el nuevo AppImage al lado, conserva el bit ejecutable, lo renombra
//!   sobre el actual y relanza; si no, lo guarda en `~/Descargas`.
//! - La versión MSIX de Microsoft Store no tiene actualizador (lo gestiona la
//!   Store).

use std::path::{Path, PathBuf};

/// Resultado de instalar la actualización descargada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instalacion {
    /// Se instaló (o se dejó listo el relanzamiento): la app debe cerrarse.
    Reiniciar,
    /// No se pudo reemplazar en caliente; quedó guardada en esta ruta.
    #[cfg_attr(windows, allow(dead_code))]
    Guardada(PathBuf),
}

/// ¿Esta instalación se actualiza desde Microsoft Store (MSIX)?
pub fn es_tienda() -> bool {
    crate::utils::asociaciones::empaquetado()
}

/// ¿La app puede actualizarse a sí misma en este sistema?
///
/// La versión MSIX de la Store no; Windows no-MSIX y Linux AppImage sí.
pub fn soportada() -> bool {
    if es_tienda() {
        return false;
    }
    cfg!(any(windows, target_os = "linux"))
}

/// Instala la actualización descargada en `archivo` y relanza la app si puede.
pub fn instalar(archivo: &Path) -> Result<Instalacion, String> {
    #[cfg(windows)]
    {
        instalar_windows(archivo)
    }
    #[cfg(target_os = "linux")]
    {
        instalar_linux(archivo)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = archivo;
        Err("actualizaciones no soportadas en este sistema".into())
    }
}

#[cfg(windows)]
fn instalar_windows(archivo: &Path) -> Result<Instalacion, String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if !archivo.is_file() {
        return Err("no existe el instalador descargado".into());
    }
    let exe = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|base| base.join("Programs").join("Retroly").join("Retroly.exe"))
        .ok_or_else(|| "no se encontró LOCALAPPDATA".to_string())?;

    // Comillas simples de PowerShell: una comilla interna se duplica.
    let archivo_ps = archivo.display().to_string().replace('\'', "''");
    let exe_ps = exe.display().to_string().replace('\'', "''");
    let pid = std::process::id();
    let es_ejecutable = archivo
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    let paso = if es_ejecutable {
        format!(
            "$p = Start-Process '{archivo_ps}' -ArgumentList '/quiet' -Wait -PassThru;"
        )
    } else {
        format!(
            "$p = Start-Process msiexec -ArgumentList '/i','\"{archivo_ps}\"','/passive','/norestart' -Wait -PassThru;"
        )
    };
    let comando = format!(
        "$ErrorActionPreference='SilentlyContinue'; Wait-Process -Id {pid} -ErrorAction SilentlyContinue; \
         {paso} \
         if ($p.ExitCode -eq 0 -and (Test-Path '{exe_ps}')) {{ Start-Process '{exe_ps}' }}"
    );

    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &comando])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|error| format!("no se pudo iniciar el instalador: {error}"))?;
    Ok(Instalacion::Reiniciar)
}

#[cfg(target_os = "linux")]
fn instalar_linux(archivo: &Path) -> Result<Instalacion, String> {
    use std::os::unix::fs::PermissionsExt;

    if !archivo.is_file() {
        return Err("no existe el AppImage descargado".into());
    }

    //NoRevisadoLinux: reemplazo del AppImage en ejecución mediante $APPIMAGE.
    let appimage = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|ruta| ruta.is_file());
    if let Some(destino) = appimage.as_ref() {
        if let Some(carpeta) = destino.parent() {
            let temporal = carpeta.join(".retroly.appimage.nuevo");
            if std::fs::copy(archivo, &temporal).is_ok() {
                let _ = std::fs::set_permissions(&temporal, std::fs::Permissions::from_mode(0o755));
                if std::fs::rename(&temporal, destino).is_ok() {
                    // El relanzamiento espera a que salga este proceso: si
                    // arrancara antes, la instancia única cerraría la nueva.
                    let pid = std::process::id();
                    let ruta_ps = destino.display().to_string();
                    std::process::Command::new("sh")
                        .arg("-c")
                        .arg(
                            "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; exec \"$2\"",
                        )
                        .arg("sh")
                        .arg(pid.to_string())
                        .arg(&ruta_ps)
                        .spawn()
                        .map_err(|error| format!("no se pudo relanzar el AppImage: {error}"))?;
                    return Ok(Instalacion::Reiniciar);
                }
                let _ = std::fs::remove_file(&temporal);
            }
        }
    }

    // Sin $APPIMAGE o sin permisos de escritura: se guarda en Descargas para
    // que el usuario lo reemplace o lo ejecute a mano.
    //NoRevisadoLinux
    let carpeta = dirs::download_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| "no se encontró la carpeta de descargas".to_string())?;
    let nombre = archivo
        .file_name()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("retroly.appimage"));
    let destino = carpeta.join(nombre);
    std::fs::copy(archivo, &destino)
        .map_err(|error| format!("no se pudo guardar la actualización: {error}"))?;
    let _ = std::fs::set_permissions(&destino, std::fs::Permissions::from_mode(0o755));
    Ok(Instalacion::Guardada(destino))
}
