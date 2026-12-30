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
    // Retroly.exe; el asset versionado de cada release llega con otro nombre.
    #[cfg(windows)]
    if !nombre_exe.eq_ignore_ascii_case("Retroly.exe") {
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

/// Abre la app instalada (botón «Abrir Retroly»).
pub fn abrir_app_instalada() -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = win::directorio_instalacion().join("Retroly.exe");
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
    use std::ffi::OsStr;
    use std::fs::{self, File};
    use std::io::{Read, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        IPersistFile,
    };
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegEnumKeyExW, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW,
    };
    use windows::Win32::UI::Shell::{
        IShellLinkW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellLink,
    };
    use windows::core::{HSTRING, Interface as _, PCWSTR};

    const CLAVE_UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Retroly";
    const CLAVE_UNINSTALL_RAIZ: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const CLAVE_INSTALADOR: &str = r"Software\Retroly\Instalador";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    const LICENCIAS: [(&str, &[u8]); 3] = [
        ("LICENSE", include_bytes!("../../LICENSE")),
        ("NOTICE", include_bytes!("../../NOTICE")),
        (
            "LICENCIA_TERCEROS.md",
            include_bytes!("../../LICENCIA_TERCEROS.md"),
        ),
    ];

    pub fn directorio_instalacion() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Programs")
            .join("Retroly")
    }

    pub fn opciones_guardadas() -> Option<OpcionesInstalacion> {
        let inicio = leer_u32(CLAVE_INSTALADOR, "Inicio")?;
        let escritorio = leer_u32(CLAVE_INSTALADOR, "Escritorio").unwrap_or(0);
        Some(OpcionesInstalacion {
            crear_inicio: inicio != 0,
            crear_escritorio: escritorio != 0,
        })
    }

    // --- Registro -----------------------------------------------------------

    fn crear_clave(ruta: &str) -> Result<HKEY, String> {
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
        if estado != ERROR_SUCCESS {
            return Err(format!("registro de Windows: error {}", estado.0));
        }
        Ok(clave)
    }

    fn escribir_bytes(
        ruta: &str,
        nombre: &str,
        tipo: windows::Win32::System::Registry::REG_VALUE_TYPE,
        datos: &[u8],
    ) -> Result<(), String> {
        let clave = crear_clave(ruta)?;
        let nombre_h = HSTRING::from(nombre);
        let estado = unsafe { RegSetValueExW(clave, &nombre_h, None, tipo, Some(datos)) };
        unsafe {
            let _ = RegCloseKey(clave);
        }
        if estado != ERROR_SUCCESS {
            return Err(format!("registro de Windows: error {}", estado.0));
        }
        Ok(())
    }

    fn escribir_sz(ruta: &str, nombre: &str, valor: &str) -> Result<(), String> {
        let datos: Vec<u8> = valor
            .encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(|u| u.to_le_bytes())
            .collect();
        escribir_bytes(ruta, nombre, REG_SZ, &datos)
    }

    fn escribir_u32(ruta: &str, nombre: &str, valor: u32) -> Result<(), String> {
        escribir_bytes(ruta, nombre, REG_DWORD, &valor.to_le_bytes())
    }

    fn leer_datos(
        ruta: &str,
        nombre: &str,
    ) -> Option<(windows::Win32::System::Registry::REG_VALUE_TYPE, Vec<u8>)> {
        let mut clave = HKEY::default();
        let ruta_h = HSTRING::from(ruta);
        let abierto =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &ruta_h, None, KEY_READ, &mut clave) };
        if abierto != ERROR_SUCCESS {
            return None;
        }
        let nombre_h = HSTRING::from(nombre);
        let mut tipo = windows::Win32::System::Registry::REG_VALUE_TYPE::default();
        let mut longitud = 0u32;
        let estado = unsafe {
            RegQueryValueExW(
                clave,
                &nombre_h,
                None,
                Some(&mut tipo),
                None,
                Some(&mut longitud),
            )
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

    fn leer_sz(ruta: &str, nombre: &str) -> Option<String> {
        let (tipo, datos) = leer_datos(ruta, nombre)?;
        if tipo != REG_SZ || datos.len() % 2 != 0 {
            return None;
        }
        let unidades: Vec<u16> = datos
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_le_bytes(*p))
            .collect();
        let fin = unidades.iter().rposition(|&u| u != 0).map_or(0, |i| i + 1);
        String::from_utf16(&unidades[..fin]).ok()
    }

    fn leer_u32(ruta: &str, nombre: &str) -> Option<u32> {
        let (tipo, datos) = leer_datos(ruta, nombre)?;
        if tipo != REG_DWORD || datos.len() < 4 {
            return None;
        }
        Some(u32::from_le_bytes([datos[0], datos[1], datos[2], datos[3]]))
    }

    fn borrar_clave(ruta: &str) {
        let ruta_h = HSTRING::from(ruta);
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &ruta_h);
        }
    }

    // --- Proceso de la app --------------------------------------------------

    /// ¿Hay una instancia de Retroly abierta? (mutex que crea `utils::instancia`).
    fn app_en_ejecucion() -> bool {
        const ERROR_ALREADY_EXISTS: u32 = 183;
        const NOMBRE_MUTEX: &str = "Local\\Retroly-Instancia-Unica";
        unsafe extern "system" {
            fn CreateMutexW(
                atributos: *const core::ffi::c_void,
                propietario: i32,
                nombre: *const u16,
            ) -> *mut core::ffi::c_void;
            fn GetLastError() -> u32;
            fn CloseHandle(objeto: isize) -> i32;
        }
        let nombre: Vec<u16> = NOMBRE_MUTEX
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, nombre.as_ptr()) };
        if mutex.is_null() {
            return false;
        }
        let existe = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        unsafe {
            let _ = CloseHandle(mutex as isize);
        }
        existe
    }

    // --- MSI anterior -------------------------------------------------------

    fn subclaves(ruta: &str) -> Vec<String> {
        let mut resultado = Vec::new();
        let mut clave = HKEY::default();
        let ruta_h = HSTRING::from(ruta);
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &ruta_h, None, KEY_READ, &mut clave) }
            != ERROR_SUCCESS
        {
            return resultado;
        }
        let mut indice = 0u32;
        loop {
            let mut buf = [0u16; 256];
            let mut longitud = buf.len() as u32;
            let estado = unsafe {
                RegEnumKeyExW(
                    clave,
                    indice,
                    Some(windows::core::PWSTR(buf.as_mut_ptr())),
                    &mut longitud,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if estado != ERROR_SUCCESS {
                break;
            }
            resultado.push(String::from_utf16_lossy(&buf[..longitud as usize]));
            indice += 1;
        }
        unsafe {
            let _ = RegCloseKey(clave);
        }
        resultado
    }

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

    pub fn ya_instalado() -> bool {
        leer_sz(CLAVE_UNINSTALL, "UninstallString").is_some()
            || directorio_instalacion().join("Retroly.exe").is_file()
            || !codigos_msi().is_empty()
    }

    pub fn abrir_desinstalador_instalado() -> Result<(), String> {
        let exe = directorio_instalacion().join("Retroly.exe");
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
        if exe.is_file() {
            return Command::new(&exe)
                .arg("--desinstalar")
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

    pub fn instalar(
        opciones: OpcionesInstalacion,
        progreso: &mut dyn FnMut(f32),
    ) -> Result<(), String> {
        let origen =
            std::env::current_exe().map_err(|e| format!("no se pudo leer el ejecutable: {e}"))?;
        let origen = PathBuf::from(origen.to_string_lossy().trim_start_matches(r"\\?\"));
        let directorio = directorio_instalacion();
        if app_en_ejecucion() {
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
            let temporal = directorio.join("Retroly.exe.nuevo");
            let viejo = directorio.join("Retroly.exe.viejo");
            let _ = fs::remove_file(&temporal);
            let _ = fs::remove_file(&viejo);
            copiar_con_progreso(&origen, &temporal, progreso, 0.15, 0.78)?;
            if destino.exists() {
                fs::rename(&destino, &viejo).map_err(|e| {
                    format!("No se pudo reemplazar Retroly.exe (¿está abierto Retroly?): {e}")
                })?;
            }
            if let Err(e) = fs::rename(&temporal, &destino) {
                if viejo.exists() {
                    let _ = fs::rename(&viejo, &destino);
                }
                let _ = fs::remove_file(&temporal);
                return Err(format!("no se pudo colocar Retroly.exe: {e}"));
            }
            let _ = fs::remove_file(&viejo);
        } else {
            progreso(0.78);
        }

        for (nombre, bytes) in LICENCIAS {
            fs::write(directorio.join(nombre), bytes)
                .map_err(|e| format!("no se pudo escribir {nombre}: {e}"))?;
        }
        progreso(0.84);

        if opciones.crear_inicio
            && let Some(lnk) = acceso_inicio()
        {
            crear_acceso_directo(&destino, &lnk, "Retroly")?;
        }
        if opciones.crear_escritorio
            && let Some(lnk) = acceso_escritorio()
        {
            crear_acceso_directo(&destino, &lnk, "Retroly")?;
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
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
        progreso(1.0);
        Ok(())
    }

    pub fn desinstalar(borrar_datos: bool) -> Result<(), String> {
        if app_en_ejecucion() {
            return Err("Cierra Retroly antes de desinstalarlo y vuelve a intentarlo.".into());
        }
        let directorio = directorio_instalacion();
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
        let dir_s = directorio.to_string_lossy().to_string();
        Command::new("cmd.exe")
            .args([
                "/C",
                &format!("ping 127.0.0.1 -n 2 >nul & rmdir /s /q \"{dir_s}\""),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("no se pudo programar la desinstalación: {e}"))?;
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod pruebas {
    use super::{ModoInstalador, modo_desde_argumentos};

    fn args(lista: &[&str]) -> Vec<String> {
        lista.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn los_modos_se_detectan_por_argumentos() {
        assert_eq!(
            modo_desde_argumentos(&[], "Retroly.exe"),
            ModoInstalador::App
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
}
