//! Frontera de plataforma del actualizador: qué sistema la admite, si es la
//! versión de Microsoft Store y cómo instalar/relanzar en cada SO.
//!
//! - Windows no-MSIX: lanza en oculto un PowerShell que espera al PID actual,
//!   ejecuta en silencio el instalador (`msiexec /i <msi> /qn /norestart`, o el
//!   `.exe` con `/quiet` si esa release lo trae) y, si termina bien, abre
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
fn comando_instalador_windows(archivo: &Path, exe: &Path, pid: u32) -> String {
    // Comillas simples de PowerShell: una comilla interna se duplica.
    let archivo_ps = archivo.display().to_string().replace('\'', "''");
    let exe_ps = exe.display().to_string().replace('\'', "''");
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
            "$p = Start-Process msiexec -ArgumentList '/i','\"{archivo_ps}\"','/qn','/norestart' -Wait -PassThru;"
        )
    };
    format!(
        "$ErrorActionPreference='SilentlyContinue'; Wait-Process -Id {pid} -ErrorAction SilentlyContinue; \
         {paso} \
         if ($p.ExitCode -in 0,3010 -and (Test-Path '{exe_ps}')) {{ Start-Process '{exe_ps}' }}"
    )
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
    let comando = comando_instalador_windows(archivo, &exe, std::process::id());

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
        .map(Path::new)
        .unwrap_or_else(|| Path::new("retroly.appimage"));
    let destino = ruta_descarga_libre(&carpeta, nombre);
    std::fs::copy(archivo, &destino)
        .map_err(|error| format!("no se pudo guardar la actualización: {error}"))?;
    let _ = std::fs::set_permissions(&destino, std::fs::Permissions::from_mode(0o755));
    Ok(Instalacion::Guardada(destino))
}

/// Nombre libre en una carpeta para no sobrescribir un archivo existente
/// (`retroly.appimage` → `retroly-2.appimage`, `retroly-3.appimage`…).
#[cfg(target_os = "linux")]
fn ruta_descarga_libre(carpeta: &Path, nombre: &Path) -> PathBuf {
    let directo = carpeta.join(nombre);
    if !directo.exists() {
        return directo;
    }
    let base = nombre
        .file_stem()
        .map(|texto| texto.to_string_lossy().into_owned())
        .unwrap_or_else(|| "retroly".to_string());
    let extension = nombre
        .extension()
        .map(|texto| texto.to_string_lossy().into_owned());
    let mut indice = 2u32;
    loop {
        let candidato = match extension.as_deref() {
            Some(extension) => format!("{base}-{indice}.{extension}"),
            None => format!("{base}-{indice}"),
        };
        let ruta = carpeta.join(candidato);
        if !ruta.exists() || indice == u32::MAX {
            return ruta;
        }
        indice += 1;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn no_sobrescribe_una_descarga_existente() {
        let carpeta = std::env::temp_dir().join(format!(
            "retroly-prueba-descargas-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&carpeta);
        std::fs::create_dir_all(&carpeta).unwrap();
        let nombre = Path::new("retroly.appimage");

        assert_eq!(
            ruta_descarga_libre(&carpeta, nombre),
            carpeta.join("retroly.appimage")
        );
        std::fs::write(carpeta.join("retroly.appimage"), b"viejo").unwrap();
        assert_eq!(
            ruta_descarga_libre(&carpeta, nombre),
            carpeta.join("retroly-2.appimage")
        );
        std::fs::write(carpeta.join("retroly-2.appimage"), b"viejo").unwrap();
        assert_eq!(
            ruta_descarga_libre(&carpeta, nombre),
            carpeta.join("retroly-3.appimage")
        );

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[cfg(windows)]
    #[test]
    fn comando_windows_escapa_comillas_y_espacios() {
        let archivo = Path::new(r"C:\Users\O'Brien\App Data\retroly.msi");
        let exe = Path::new(r"C:\Users\O'Brien\App Data\Retroly.exe");
        let comando = comando_instalador_windows(archivo, exe, 4321);
        assert!(comando.contains("Wait-Process -Id 4321"));
        assert!(comando.contains(
            r#"'/i','"C:\Users\O''Brien\App Data\retroly.msi"','/qn','/norestart'"#
        ));
        assert!(comando.contains(r"Test-Path 'C:\Users\O''Brien\App Data\Retroly.exe'"));
    }

    #[cfg(windows)]
    #[test]
    fn comando_windows_usa_quiet_para_el_exe() {
        let archivo = Path::new(r"C:\Cache\retroly_0.3.9.exe");
        let exe = Path::new(r"C:\Users\Ana\Retroly.exe");
        let comando = comando_instalador_windows(archivo, exe, 77);
        assert!(comando.contains(
            r"Start-Process 'C:\Cache\retroly_0.3.9.exe' -ArgumentList '/quiet' -Wait -PassThru"
        ));
        assert!(!comando.contains("msiexec"));
    }
}
