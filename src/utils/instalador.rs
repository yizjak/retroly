//! Instalador propio de Retroly para Windows, sin MSI.
//!
//! El propio `Retroly.exe` hace de instalador: descargado con el nombre
//! `retroly_<versión>.exe` (o con `--instalar`) abre el asistente GPUI y
//! ejecutándose como `Retroly.exe` arranca la app normal. También atiende
//! `/quiet` (instalación/actualización silenciosa, la que usa el actualizador)
//! y `--desinstalar` / `--desinstalar-silencioso` (entrada de «Aplicaciones
//! instaladas»).
//!
//! Todo se escribe por usuario: `%LOCALAPPDATA%\Programs\Retroly`,
//! accesos directos en Inicio/Escritorio y registro en `HKCU`. No toca datos
//! del usuario (configuración, colección, listas ni letras). Si hay una
//! instalación MSI anterior de Retroly, se desinstala en silencio para no dejar
//! una entrada duplicada en «Aplicaciones instaladas».

use std::sync::mpsc::Sender;

/// Qué debe hacer este proceso al arrancar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoInstalador {
    App,
    Instalar,
    InstalarSilencioso,
    Desinstalar,
    DesinstalarSilencioso,
}

impl ModoInstalador {
    pub fn es_instalador(self) -> bool {
        self != Self::App
    }
}

/// Opciones elegidas en el asistente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpcionesInstalacion {
    pub crear_inicio: bool,
    pub crear_escritorio: bool,
}

/// Avisos del instalador hacia la UI.
#[derive(Debug)]
pub enum EventoInstalacion {
    Progreso(f32),
    Hecho(Result<(), String>),
}

/// Decide el modo según los argumentos y el nombre del ejecutable.
fn modo_desde_argumentos(argumentos: &[String], nombre_exe: &str) -> ModoInstalador {
    let tiene = |buscado: &str| argumentos.iter().any(|a| a.eq_ignore_ascii_case(buscado));
    if tiene("--desinstalar-silencioso") {
        return ModoInstalador::DesinstalarSilencioso;
    }
    if tiene("--desinstalar") {
        return ModoInstalador::Desinstalar;
    }
    if tiene("/quiet") || tiene("--quiet") || tiene("/silencioso") || tiene("--silencioso") {
        return ModoInstalador::InstalarSilencioso;
    }
    if tiene("--instalar") {
        return ModoInstalador::Instalar;
    }
    // `cargo run`, `target\release\Retroly.exe` y la app instalada se llaman
    // Retroly.exe; el asset versionado y la copia genérica `retroly.exe` de
    // cada release llegan con otro nombre (se distingue mayúsculas).
    #[cfg(windows)]
    if nombre_exe != "Retroly.exe" {
        return ModoInstalador::Instalar;
    }
    let _ = nombre_exe;
    ModoInstalador::App
}

/// Modo de arranque de este proceso.
pub fn modo_solicitado() -> ModoInstalador {
    let argumentos: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let nombre = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "Retroly.exe".to_string());
    modo_desde_argumentos(&argumentos, &nombre)
}

/// Ejecuta un modo silencioso y devuelve el código de salida del proceso.
pub fn ejecutar_modo_silencioso(modo: ModoInstalador) -> i32 {
    let resultado = match modo {
        ModoInstalador::InstalarSilencioso => instalacion_silenciosa(),
        ModoInstalador::DesinstalarSilencioso => desinstalacion_silenciosa(),
        _ => Ok(()),
    };
    match resultado {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Retroly: {error}");
            1
        }
    }
}

/// Instala/actualiza desde el ejecutable actual en modo silencioso.
pub fn instalacion_silenciosa() -> Result<(), String> {
    #[cfg(windows)]
    {
        let opciones = win::opciones_guardadas().unwrap_or(OpcionesInstalacion {
            crear_inicio: true,
            crear_escritorio: false,
        });
        win::instalar(opciones, &mut |_| {})
    }
    #[cfg(not(windows))]
    {
        Err("el instalador solo existe en Windows".into())
    }
}

/// Desinstala sin UI (Aplicaciones instaladas / `/quiet`).
pub fn desinstalacion_silenciosa() -> Result<(), String> {
    #[cfg(windows)]
    {
        win::desinstalar(false)
    }
    #[cfg(not(windows))]
    {
        Err("el instalador solo existe en Windows".into())
    }
}

/// Lanza la instalación en un hilo y va reportando progreso por `emisor`.
pub fn iniciar_instalacion(opciones: OpcionesInstalacion, emisor: Sender<EventoInstalacion>) {
    std::thread::spawn(move || {
        let mut progreso = |p: f32| {
            let _ = emisor.send(EventoInstalacion::Progreso(p.clamp(0.0, 1.0)));
        };
        #[cfg(windows)]
        let resultado = win::instalar(opciones, &mut progreso);
        #[cfg(not(windows))]
        let resultado = Err("el instalador solo existe en Windows".to_string());
        let _ = emisor.send(EventoInstalacion::Hecho(resultado));
    });
}

/// Lanza la desinstalación en un hilo y avisa al terminar.
pub fn iniciar_desinstalacion(emisor: Sender<EventoInstalacion>, borrar_datos: bool) {
    std::thread::spawn(move || {
        let _ = emisor.send(EventoInstalacion::Progreso(0.2));
        #[cfg(windows)]
        let resultado = win::desinstalar(borrar_datos);
        #[cfg(not(windows))]
        let _ = borrar_datos;
        #[cfg(not(windows))]
        let resultado = Err("el instalador solo existe en Windows".to_string());
        let _ = emisor.send(EventoInstalacion::Progreso(1.0));
        let _ = emisor.send(EventoInstalacion::Hecho(resultado));
    });
}

/// ¿Hay una instalación de Retroly en este equipo (propia o MSI antigua)?
pub fn ya_instalado() -> bool {
    #[cfg(windows)]
    {
        win::ya_instalado()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Abre el desinstalador de la instalación existente (o el MSI antiguo).
pub fn abrir_desinstalador_instalado() -> Result<(), String> {
    #[cfg(windows)]
    {
        win::abrir_desinstalador_instalado()
    }
    #[cfg(not(windows))]
    {
        Err("el instalador solo existe en Windows".into())
    }
}

/// Carpeta de instalación por usuario (`%LOCALAPPDATA%\Programs\Retroly`).
pub fn directorio_instalacion() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        win::directorio_instalacion()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Opciones de accesos directos guardadas por la última instalación.
pub fn opciones_guardadas() -> Option<OpcionesInstalacion> {
    #[cfg(windows)]
    {
        win::opciones_guardadas()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Abre la app instalada (botón «Abrir Retroly»).
pub fn abrir_app_instalada() -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = win::directorio_instalacion()
            .ok_or_else(|| "no se encontró la carpeta local del usuario".to_string())?
            .join("Retroly.exe");
        std::process::Command::new(&exe)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("no se pudo abrir Retroly: {e}"))
    }
    #[cfg(not(windows))]
    {
        Err("solo Windows".into())
    }
}

#[cfg(windows)]
mod win {
    use super::OpcionesInstalacion;
    use crate::utils::registro::{
        borrar_clave, escribir_sz, escribir_u32, leer_sz, leer_u32, subclaves,
    };
    use std::ffi::OsStr;
    use std::fs::{self, File};
    use std::io::{Read, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        IPersistFile,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface as _, PCWSTR};

    const CLAVE_UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Retroly";
    const CLAVE_UNINSTALL_RAIZ: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const CLAVE_INSTALADOR: &str = r"Software\Retroly\Instalador";
    const CLAVE_PAQUETES: &str =
        r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    const PREFIJO_PAQUETE: &str = "yizjak.retroly_";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    const LICENCIAS: [(&str, &[u8]); 3] = [
        ("LICENSE", include_bytes!("../../LICENSE")),
        ("NOTICE", include_bytes!("../../NOTICE")),
        (
            "LICENCIA_TERCEROS.md",
            include_bytes!("../../LICENCIA_TERCEROS.md"),
        ),
    ];

    pub fn directorio_instalacion() -> Option<PathBuf> {
        dirs::data_local_dir().map(|base| base.join("Programs").join("Retroly"))
    }

    pub fn opciones_guardadas() -> Option<OpcionesInstalacion> {
        let inicio = leer_u32(CLAVE_INSTALADOR, "Inicio")?;
        let escritorio = leer_u32(CLAVE_INSTALADOR, "Escritorio").unwrap_or(0);
        Some(OpcionesInstalacion {
            crear_inicio: inicio != 0,
            crear_escritorio: escritorio != 0,
        })
    }

    // --- MSI anterior -------------------------------------------------------

    /// Códigos de producto MSI de instalaciones antiguas de Retroly.
    fn codigos_msi() -> Vec<String> {
        let mut codigos = Vec::new();
        for sub in subclaves(CLAVE_UNINSTALL_RAIZ) {
            if sub.eq_ignore_ascii_case("Retroly") {
                continue;
            }
            let ruta = format!(r"{CLAVE_UNINSTALL_RAIZ}\{sub}");
            let es_msi = leer_u32(&ruta, "WindowsInstaller").unwrap_or(0) == 1;
            let es_retroly = leer_sz(&ruta, "DisplayName")
                .is_some_and(|nombre| nombre.eq_ignore_ascii_case("Retroly"));
            if es_msi && es_retroly {
                codigos.push(sub);
            }
        }
        codigos
    }

    /// ¿Está registrado el paquete de Microsoft Store (MSIX) para este usuario?
    fn hay_tienda() -> bool {
        subclaves(CLAVE_PAQUETES)
            .iter()
            .any(|nombre| nombre.to_ascii_lowercase().starts_with(PREFIJO_PAQUETE))
    }

    /// Solo cuenta como instalado si está registrado y el `.exe` existe (o hay
    /// un MSI antiguo o el paquete de Microsoft Store). Un `.exe` suelto que
    /// quedó tras desinstalar no basta.
    pub(super) fn esta_instalado(registrado: bool, exe: bool, hay_msi: bool) -> bool {
        (registrado && exe) || hay_msi
    }

    pub fn ya_instalado() -> bool {
        let registrado = leer_sz(CLAVE_UNINSTALL, "UninstallString").is_some()
            || leer_sz(CLAVE_UNINSTALL, "DisplayName").is_some();
        let exe = directorio_instalacion()
            .is_some_and(|directorio| directorio.join("Retroly.exe").is_file());
        esta_instalado(
            registrado,
            exe,
            !codigos_msi().is_empty() || hay_tienda(),
        )
    }

    pub fn abrir_desinstalador_instalado() -> Result<(), String> {
        let exe = directorio_instalacion()
            .ok_or_else(|| "no se encontró la carpeta local del usuario".to_string())?
            .join("Retroly.exe");
        if leer_sz(CLAVE_UNINSTALL, "UninstallString").is_some() && exe.is_file() {
            return Command::new(&exe)
                .arg("--desinstalar")
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("no se pudo abrir el desinstalador: {e}"));
        }
        if let Some(codigo) = codigos_msi().first() {
            return Command::new("msiexec.exe")
                .args(["/x", codigo.as_str()])
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("no se pudo abrir el desinstalador: {e}"));
        }
        Err("Retroly no está instalado".into())
    }

    /// Quita la instalación MSI antigua de Retroly (0.3.9 y anteriores), si la hay.
    fn migrar_msi(progreso: &mut dyn FnMut(f32)) -> Result<(), String> {
        let codigos = codigos_msi();
        if codigos.is_empty() {
            return Ok(());
        }
        progreso(0.08);
        for codigo in codigos {
            let estado = Command::new("msiexec.exe")
                .args(["/x", &codigo, "/qn", "/norestart"])
                .status()
                .map_err(|e| format!("no se pudo quitar la versión MSI anterior: {e}"))?;
            let codigo_salida = estado.code().unwrap_or(-1);
            if !matches!(codigo_salida, 0 | 1605 | 3010 | 1641) {
                return Err(format!(
                    "no se pudo quitar la versión MSI anterior (código {codigo_salida})"
                ));
            }
        }
        Ok(())
    }

    // --- Accesos directos ---------------------------------------------------

    fn carpeta_inicio() -> Option<PathBuf> {
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from)?;
        Some(
            appdata
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        )
    }

    fn crear_acceso_directo(exe: &Path, lnk: &Path, descripcion: &str) -> Result<(), String> {
        if let Some(padre) = lnk.parent() {
            fs::create_dir_all(padre)
                .map_err(|e| format!("no se pudo crear {}: {e}", padre.display()))?;
        }
        let exe_s = exe.to_string_lossy().to_string();
        let dir_s = exe
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let lnk_s = lnk.to_string_lossy().to_string();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("no se pudo crear el acceso directo: {e}"))?;
            let exe_h = HSTRING::from(exe_s);
            let dir_h = HSTRING::from(dir_s);
            let desc_h = HSTRING::from(descripcion);
            link.SetPath(&exe_h)
                .map_err(|e| format!("acceso directo: {e}"))?;
            let _ = link.SetWorkingDirectory(&dir_h);
            let _ = link.SetDescription(&desc_h);
            let _ = link.SetIconLocation(&exe_h, 0);
            let persist: IPersistFile = link.cast().map_err(|e| format!("acceso directo: {e}"))?;
            let lnk_w: Vec<u16> = OsStr::new(&lnk_s)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            persist
                .Save(PCWSTR(lnk_w.as_ptr()), true)
                .map_err(|e| format!("no se pudo guardar {}: {e}", lnk.display()))?;
        }
        Ok(())
    }

    fn rutas_accesos() -> Vec<PathBuf> {
        let mut rutas = Vec::new();
        if let Some(inicio) = carpeta_inicio() {
            rutas.push(inicio.join("Retroly.lnk"));
        }
        if let Some(escritorio) = dirs::desktop_dir() {
            rutas.push(escritorio.join("Retroly.lnk"));
        }
        rutas
    }

    fn acceso_inicio() -> Option<PathBuf> {
        carpeta_inicio().map(|c| c.join("Retroly.lnk"))
    }

    fn acceso_escritorio() -> Option<PathBuf> {
        dirs::desktop_dir().map(|c| c.join("Retroly.lnk"))
    }

    // --- Instalación --------------------------------------------------------

    fn copiar_con_progreso(
        origen: &Path,
        destino: &Path,
        progreso: &mut dyn FnMut(f32),
        desde: f32,
        hasta: f32,
    ) -> Result<(), String> {
        let mut entrada =
            File::open(origen).map_err(|e| format!("no se pudo leer {}: {e}", origen.display()))?;
        let total = entrada.metadata().map(|m| m.len()).unwrap_or(0).max(1);
        let mut salida = File::create(destino)
            .map_err(|e| format!("no se pudo crear {}: {e}", destino.display()))?;
        let mut buffer = vec![0u8; 512 * 1024];
        let mut leido = 0u64;
        loop {
            let n = entrada
                .read(&mut buffer)
                .map_err(|e| format!("error leyendo el instalador: {e}"))?;
            if n == 0 {
                break;
            }
            salida
                .write_all(&buffer[..n])
                .map_err(|e| format!("error copiando Retroly.exe: {e}"))?;
            leido += n as u64;
            let avance = leido as f32 / total as f32;
            progreso(desde + (hasta - desde) * avance);
        }
        salida
            .sync_all()
            .map_err(|e| format!("error escribiendo Retroly.exe: {e}"))?;
        Ok(())
    }

    /// Sustituye `destino` por `origen`: copia a `.nuevo`, aparta el actual a
    /// `.viejo` y coloca el nuevo; si el último paso falla, restaura el viejo.
    pub(super) fn reemplazar_exe(
        origen: &Path,
        destino: &Path,
        progreso: &mut dyn FnMut(f32),
    ) -> Result<(), String> {
        let mut nombre_temporal = destino.as_os_str().to_os_string();
        nombre_temporal.push(".nuevo");
        let temporal = PathBuf::from(nombre_temporal);
        let mut nombre_viejo = destino.as_os_str().to_os_string();
        nombre_viejo.push(".viejo");
        let viejo = PathBuf::from(nombre_viejo);
        let _ = fs::remove_file(&temporal);
        let _ = fs::remove_file(&viejo);
        copiar_con_progreso(origen, &temporal, progreso, 0.15, 0.78)?;
        if let Err(error) = apartar_y_colocar(&temporal, destino, &viejo) {
            let _ = fs::remove_file(&temporal);
            return Err(error);
        }
        let _ = fs::remove_file(&viejo);
        Ok(())
    }

    pub(super) fn apartar_y_colocar(
        temporal: &Path,
        destino: &Path,
        viejo: &Path,
    ) -> Result<(), String> {
        if destino.exists() {
            fs::rename(destino, viejo).map_err(|e| {
                format!("No se pudo reemplazar Retroly.exe (¿está abierto Retroly?): {e}")
            })?;
        }
        if let Err(e) = fs::rename(temporal, destino) {
            if viejo.exists() {
                let _ = fs::rename(viejo, destino);
            }
            return Err(format!("no se pudo colocar Retroly.exe: {e}"));
        }
        Ok(())
    }

    pub fn instalar(
        opciones: OpcionesInstalacion,
        progreso: &mut dyn FnMut(f32),
    ) -> Result<(), String> {
        let origen =
            std::env::current_exe().map_err(|e| format!("no se pudo leer el ejecutable: {e}"))?;
        let origen = PathBuf::from(origen.to_string_lossy().trim_start_matches(r"\\?\"));
        let directorio = directorio_instalacion()
            .ok_or_else(|| "no se encontró la carpeta local del usuario".to_string())?;
        if crate::utils::instancia::en_ejecucion() {
            return Err("Cierra Retroly antes de instalarlo y vuelve a intentarlo.".into());
        }
        progreso(0.03);

        migrar_msi(progreso)?;
        fs::create_dir_all(&directorio)
            .map_err(|e| format!("no se pudo crear {}: {e}", directorio.display()))?;
        progreso(0.15);

        let destino = directorio.join("Retroly.exe");
        let mismo = fs::canonicalize(&origen).ok() == fs::canonicalize(&destino).ok();
        if !mismo {
            reemplazar_exe(&origen, &destino, progreso)?;
        } else {
            progreso(0.78);
        }

        for (nombre, bytes) in LICENCIAS {
            fs::write(directorio.join(nombre), bytes)
                .map_err(|e| format!("no se pudo escribir {nombre}: {e}"))?;
        }
        progreso(0.84);

        if let Some(lnk) = acceso_inicio() {
            if opciones.crear_inicio {
                crear_acceso_directo(&destino, &lnk, "Retroly")?;
            } else {
                let _ = fs::remove_file(&lnk);
            }
        }
        if let Some(lnk) = acceso_escritorio() {
            if opciones.crear_escritorio {
                crear_acceso_directo(&destino, &lnk, "Retroly")?;
            } else {
                let _ = fs::remove_file(&lnk);
            }
        }
        progreso(0.92);

        let dir_s = directorio.to_string_lossy().to_string();
        let exe_s = destino.to_string_lossy().to_string();
        let version = env!("CARGO_PKG_VERSION");
        escribir_sz(CLAVE_UNINSTALL, "DisplayName", "Retroly")?;
        escribir_sz(CLAVE_UNINSTALL, "DisplayVersion", version)?;
        escribir_sz(CLAVE_UNINSTALL, "Publisher", "Yizjak")?;
        escribir_sz(CLAVE_UNINSTALL, "InstallLocation", &dir_s)?;
        escribir_sz(CLAVE_UNINSTALL, "DisplayIcon", &format!("\"{exe_s}\",0"))?;
        escribir_sz(
            CLAVE_UNINSTALL,
            "UninstallString",
            &format!("\"{exe_s}\" --desinstalar"),
        )?;
        escribir_sz(
            CLAVE_UNINSTALL,
            "QuietUninstallString",
            &format!("\"{exe_s}\" --desinstalar-silencioso"),
        )?;
        escribir_sz(
            CLAVE_UNINSTALL,
            "URLInfoAbout",
            "https://github.com/yizjak/retroly",
        )?;
        escribir_u32(CLAVE_UNINSTALL, "NoModify", 1)?;
        escribir_u32(CLAVE_UNINSTALL, "NoRepair", 1)?;
        let tamano = fs::metadata(&destino).map(|m| m.len()).unwrap_or(0);
        escribir_u32(CLAVE_UNINSTALL, "EstimatedSize", (tamano / 1024) as u32)?;

        escribir_sz(CLAVE_INSTALADOR, "Version", version)?;
        escribir_u32(CLAVE_INSTALADOR, "Inicio", u32::from(opciones.crear_inicio))?;
        escribir_u32(
            CLAVE_INSTALADOR,
            "Escritorio",
            u32::from(opciones.crear_escritorio),
        )?;
        // Las asociaciones las registra la app al arrancar; esto solo refresca
        // «Abrir con» y la caché de iconos del Explorador.
        crate::utils::asociaciones::notificar_cambio();
        progreso(1.0);
        Ok(())
    }

    pub fn desinstalar(borrar_datos: bool) -> Result<(), String> {
        if crate::utils::instancia::en_ejecucion() {
            return Err("Cierra Retroly antes de desinstalarlo y vuelve a intentarlo.".into());
        }
        let directorio = directorio_instalacion()
            .ok_or_else(|| "no se encontró la carpeta local del usuario".to_string())?;
        for ruta in rutas_accesos() {
            let _ = fs::remove_file(ruta);
        }
        borrar_clave(CLAVE_UNINSTALL);
        borrar_clave(CLAVE_INSTALADOR);
        if borrar_datos {
            crate::utils::persistencia::borrar_datos();
            crate::utils::asociaciones::quitar();
        }

        let actual = std::env::current_exe()
            .ok()
            .map(|p| PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_string()));
        let corriendo_desde_instalacion = actual
            .as_ref()
            .and_then(|p| p.parent())
            .is_some_and(|p| p == directorio);

        if !directorio.exists() {
            return Ok(());
        }
        if !corriendo_desde_instalacion {
            let _ = fs::remove_dir_all(&directorio);
            return Ok(());
        }
        // El ejecutable actual es el instalado: se borra todo lo demás ahora y
        // la carpeta (incluido este .exe) cuando el proceso termine.
        if let Ok(entradas) = fs::read_dir(&directorio) {
            for entrada in entradas.flatten() {
                let ruta = entrada.path();
                if actual.as_ref().is_some_and(|a| a == &ruta) {
                    continue;
                }
                let _ = if ruta.is_dir() {
                    fs::remove_dir_all(&ruta)
                } else {
                    fs::remove_file(&ruta)
                };
            }
        }
        // El .exe en marcha impide borrar su carpeta hasta que el proceso muera:
        // se reintenta desde fuera de ella (cwd en %TEMP%) hasta 40 s.
        let dir_s = directorio.to_string_lossy().to_string();
        let guion = format!(
            "ping 127.0.0.1 -n 2 >nul & for /L %i in (1,1,40) do @(if exist \"{dir_s}\" (rmdir /s /q \"{dir_s}\" 2>nul & ping 127.0.0.1 -n 1 >nul))"
        );
        Command::new("cmd.exe")
            .current_dir(std::env::temp_dir())
            // `raw_arg`: el escape automático de Rust rompe las comillas de cmd.
            .raw_arg("/C")
            .raw_arg(&guion)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("no se pudo programar la desinstalación: {e}"))?;
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod pruebas {
    use super::{
        ModoInstalador, modo_desde_argumentos,
        win::{apartar_y_colocar, esta_instalado, reemplazar_exe},
    };
    use std::path::PathBuf;

    fn args(lista: &[&str]) -> Vec<String> {
        lista.iter().map(|s| s.to_string()).collect()
    }

    fn carpeta_prueba(nombre: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "retroly-instalador-{}-{nombre}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn los_modos_se_detectan_por_argumentos() {
        assert_eq!(
            modo_desde_argumentos(&[], "Retroly.exe"),
            ModoInstalador::App
        );
        assert_eq!(
            modo_desde_argumentos(&[], "retroly.exe"),
            ModoInstalador::Instalar
        );
        assert_eq!(
            modo_desde_argumentos(&[], "retroly_0.3.10.exe"),
            ModoInstalador::Instalar
        );
        assert_eq!(
            modo_desde_argumentos(&args(&["/quiet"]), "Retroly.exe"),
            ModoInstalador::InstalarSilencioso
        );
        assert_eq!(
            modo_desde_argumentos(&args(&["--desinstalar"]), "Retroly.exe"),
            ModoInstalador::Desinstalar
        );
        assert_eq!(
            modo_desde_argumentos(&args(&["--desinstalar-silencioso"]), "Retroly.exe"),
            ModoInstalador::DesinstalarSilencioso
        );
        assert_eq!(
            modo_desde_argumentos(&args(&["--instalar"]), "Retroly.exe"),
            ModoInstalador::Instalar
        );
    }

    #[test]
    fn un_exe_suelto_no_cuenta_como_instalado() {
        assert!(!esta_instalado(false, true, false));
        assert!(esta_instalado(true, true, false));
        assert!(!esta_instalado(true, false, false));
        assert!(esta_instalado(false, false, true));
    }

    #[test]
    fn reemplazar_exe_copia_y_limpia_los_temporales() {
        let base = carpeta_prueba("reemplazo");
        let origen = base.join("origen.exe");
        let destino = base.join("Retroly.exe");
        std::fs::write(&origen, b"nuevo").unwrap();
        std::fs::write(&destino, b"viejo").unwrap();
        let mut avance = |_| {};

        reemplazar_exe(&origen, &destino, &mut avance).unwrap();

        assert_eq!(std::fs::read(&destino).unwrap(), b"nuevo");
        assert!(!base.join("Retroly.exe.nuevo").exists());
        assert!(!base.join("Retroly.exe.viejo").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn si_no_se_puede_colocar_restaura_el_anterior() {
        let base = carpeta_prueba("rollback");
        let destino = base.join("Retroly.exe");
        let temporal = base.join("Retroly.exe.nuevo");
        let viejo = base.join("Retroly.exe.viejo");
        std::fs::write(&destino, b"viejo").unwrap();

        assert!(apartar_y_colocar(&temporal, &destino, &viejo).is_err());
        assert_eq!(std::fs::read(&destino).unwrap(), b"viejo");
        assert!(!viejo.exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
