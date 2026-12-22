//! Recursos del ejecutable de Windows.
//!
//! Windows toma el icono de la aplicación del recurso `RT_GROUP_ICON` con ID 1
//! del propio `.exe`: lo muestra en el Explorador, el menú Inicio y la barra de
//! tareas, y GPUI lo reutiliza para la ventana.
//!
//! Este script descubre automáticamente todos los `.ico` de
//! `recursos/app_icono`, toma el tamaño del **nombre** (`128x128.ico` → 128 px),
//! lo contrasta con el contenido real (PNG o BMP) y los combina en un único
//! `.ico` multirresolución. Windows elige después la imagen adecuada según el
//! DPI y el contexto.
//!
//! # Tamaños
//!
//! Generar cada tamaño **por separado desde el original** (no reescalando un
//! `.ico` pequeño): los trazos finos del dot-matrix desaparecen con el
//! reescalado. Windows pide estos tamaños según el contexto y el escalado DPI:
//!
//! ```text
//!  16 px  barra de título, menús y listas pequeñas
//!  20 px  125 % de 16
//!  24 px  150 % de 16, barras de herramientas
//!  32 px  barra de tareas y escritorio al 100 %
//!  40 px  125 % de 32
//!  48 px  iconos medianos del Explorador
//!  64 px  200 % de 32 / 150 % de 48
//!  96 px  iconos grandes del Explorador
//! 128 px  125 % de 96
//! 256 px  iconos muy grandes (jumbo) y pantallas de alto DPI
//! ```
//!
//! **Nombre obligatorio**: `ANCHOxALTO.ico`, cuadrado (p. ej. `48x48.ico`). El
//! nombre es la fuente de verdad: si la cabecera del `.ico` declara otro tamaño,
//! se reescribe con el del nombre.
//!
//! # Formato
//!
//! - Cada `.ico` debe contener **una sola imagen**; este script se encarga de
//!   combinarlas (no hace falta un `.ico` multirresolución).
//! - Se aceptan entradas **BMP** (32 bits) y **PNG** comprimidas. Para 256 px
//!   conviene PNG: como BMP de 32 bits ocuparía ~256 KB, mientras que los
//!   tamaños pequeños son más ligeros en BMP. Se aceptan ambos en cualquier
//!   tamaño.
//! - RGBA de 32 bits con **fondo transparente**: un fondo opaco se vería como un
//!   rectángulo en la barra de tareas y en la barra de título.
//! - Si el contenido no coincide con el nombre, el build avisa con
//!   `cargo:warning` y usa igualmente las medidas del nombre.
//!
//! El PNG maestro es `1024x1024.png` (RGBA con transparencia): resolución
//! suficiente para generar todos los `.ico` sin engordar el repositorio.
//!
//! # Recursos y manifiesto
//!
//! Windows admite **una sola entrada de recursos** por ejecutable. GPUI, con su
//! feature `windows-manifest`, incrusta un `.res` propio (solo manifiesto) y
//! fuerza su enlace; si además se enlazara el `.res` del icono, `link.exe` falla
//! con `LNK1241: ya se especificó el archivo de recursos`. Por eso Retroly:
//!
//! - desactiva `gpui/windows-manifest` en `Cargo.toml` (y en los crates
//!   vendoreados `gpui_platform`/`gpui-base`),
//! - aporta en este único `.res` el manifiesto
//!   (`recursos/windows/Retroly.manifest.xml`: DPI `PerMonitorV2`, common
//!   controls y `supportedOS`) junto con el icono.
//!
//! El manifiesto se referencia con `set_manifest_file()` (ruta absoluta), no con
//! `set_manifest()`: esta última lo escribe como bloque de cadenas RC y Windows
//! no puede analizar el recurso resultante (`os error 14001` al arrancar).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Carpeta con los `.ico` de la aplicación (icono de grupo 1).
const CARPETA_ICONOS_APP: &str = "recursos/app_icono";
/// Carpeta con los `.ico` del tipo de archivo (icono de grupo 2).
const CARPETA_ICONOS_ARCHIVO: &str = "recursos/doctipo";

/// Manifiesto del ejecutable (DPI, common controls y versiones soportadas).
const MANIFIESTO: &str = "recursos/windows/Retroly.manifest.xml";

/// Bytes que ocupa la cabecera de un `.ico` (`reserved`, `type` y `count`).
const CABECERA_ICO: usize = 6;
/// Bytes de cada entrada del directorio de un `.ico`.
const ENTRADA_ICO: usize = 16;
/// Firma de un PNG incrustado en un `.ico` (Windows Vista+).
const FIRMA_PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn main() {
    // Las carpetas se vigilan para detectar iconos nuevos; cada archivo se añade
    // también por separado al escanear.
    println!("cargo:rerun-if-changed={CARPETA_ICONOS_APP}");
    println!("cargo:rerun-if-changed={CARPETA_ICONOS_ARCHIVO}");
    println!("cargo:rerun-if-changed={MANIFIESTO}");

    // Solo Windows usa recursos PE; en otros SO el build no necesita hacer nada.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let salida = PathBuf::from(std::env::var("OUT_DIR").expect("falta OUT_DIR"));

    // Icono de la aplicación (grupo 1): barra de tareas, menú Inicio, ventana.
    let iconos_app =
        buscar_iconos(CARPETA_ICONOS_APP).expect("no se pudieron leer los iconos de la aplicación");
    let destino_app = salida.join("Retroly.ico");
    combinar_iconos(&iconos_app, &destino_app)
        .expect("no se pudieron combinar los iconos de la aplicación");

    // Icono del tipo de archivo (grupo 2): lo referencia `DefaultIcon` como
    // `"<exe>",2`.
    let iconos_archivo = buscar_iconos(CARPETA_ICONOS_ARCHIVO)
        .expect("no se pudieron leer los iconos del tipo de archivo");
    let destino_archivo = salida.join("RetrolyArchivo.ico");
    combinar_iconos(&iconos_archivo, &destino_archivo)
        .expect("no se pudieron combinar los iconos del tipo de archivo");

    let mut recurso = winresource::WindowsResource::new();
    // Referenciar el archivo (no pasar el contenido): `set_manifest()` escribe el
    // XML como bloque de cadenas RC y Windows no puede analizarlo (error 14001
    // al arrancar). `rc.exe` necesita una ruta absoluta.
    let manifiesto = Path::new(env!("CARGO_MANIFEST_DIR")).join(MANIFIESTO);
    recurso.set_manifest_file(
        manifiesto
            .to_str()
            .expect("la ruta del manifiesto no es UTF-8"),
    );
    recurso.set_icon(destino_app.to_str().expect("la ruta del icono no es UTF-8"));
    recurso.set_icon_with_id(
        destino_archivo
            .to_str()
            .expect("la ruta del icono de archivo no es UTF-8"),
        "2",
    );
    recurso
        .compile()
        .expect("no se pudo compilar el recurso del icono (¿está instalado el Windows SDK?)");
}

/// Recorre `carpeta` y devuelve `(tamaño en px, ruta)` ordenado.
fn buscar_iconos(carpeta: &str) -> io::Result<Vec<(u16, PathBuf)>> {
    let mut iconos = Vec::new();

    for entrada in fs::read_dir(carpeta)? {
        let ruta = entrada?.path();
        let es_ico = ruta
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ico"));
        if !es_ico {
            continue;
        }

        let tamano = tamano_desde_nombre(&ruta).ok_or_else(|| {
            invalido(&format!(
                "el nombre de {} no indica el tamaño (se espera ANCHOxALTO.ico, p. ej. 128x128.ico)",
                ruta.display()
            ))
        })?;

        println!("cargo:rerun-if-changed={}", ruta.display());
        iconos.push((tamano, ruta));
    }

    if iconos.is_empty() {
        return Err(invalido(&format!("no hay ningún .ico en {carpeta}")));
    }

    iconos.sort_by_key(|(tamano, _)| *tamano);
    for par in iconos.windows(2) {
        if par[0].0 == par[1].0 {
            return Err(invalido(&format!(
                "hay dos iconos de {} px: {} y {}",
                par[0].0,
                par[0].1.display(),
                par[1].1.display()
            )));
        }
    }

    Ok(iconos)
}

/// Extrae el lado del cuadrado del nombre (`128x128.ico` → 128).
///
/// Se acepta el prefijo antiguo (`x16x16.ico`) y cualquier capitalización de
/// la `X`.
fn tamano_desde_nombre(ruta: &Path) -> Option<u16> {
    let tallo = ruta.file_stem()?.to_str()?;
    let limpio = tallo.trim_start_matches(['x', 'X']);
    let (ancho, alto) = limpio.split_once(['x', 'X'])?;

    let ancho: u16 = ancho.trim().parse().ok()?;
    let alto: u16 = alto.trim().parse().ok()?;

    (ancho == alto && (1..=256).contains(&ancho)).then_some(ancho)
}

/// Combina los iconos en un `.ico` multirresolución.
fn combinar_iconos(iconos: &[(u16, PathBuf)], destino: &Path) -> io::Result<()> {
    let mut imagenes: Vec<([u8; ENTRADA_ICO], Vec<u8>)> =
        Vec::with_capacity(iconos.len());

    for (tamano, ruta) in iconos {
        imagenes.extend(leer_ico(ruta, *tamano)?);
    }

    let base = CABECERA_ICO + ENTRADA_ICO * imagenes.len();
    let mut salida =
        Vec::with_capacity(base + imagenes.iter().map(|(_, datos)| datos.len()).sum::<usize>());

    salida.extend_from_slice(&0u16.to_le_bytes()); // reserved
    salida.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    salida.extend_from_slice(&(imagenes.len() as u16).to_le_bytes());

    let mut desplazamiento = base as u32;
    for (entrada, datos) in &imagenes {
        let mut entrada = *entrada;
        entrada[8..12].copy_from_slice(&(datos.len() as u32).to_le_bytes());
        entrada[12..16].copy_from_slice(&desplazamiento.to_le_bytes());
        salida.extend_from_slice(&entrada);
        desplazamiento += datos.len() as u32;
    }

    for (_, datos) in &imagenes {
        salida.extend_from_slice(datos);
    }

    fs::write(destino, salida)
}

/// Lee un `.ico`, valida su formato y normaliza la entrada con `tamano`.
fn leer_ico(ruta: &Path, tamano: u16) -> io::Result<Vec<([u8; ENTRADA_ICO], Vec<u8>)>> {
    let bytes = fs::read(ruta)?;

    if bytes.len() < CABECERA_ICO {
        return Err(invalido(&format!("{} es demasiado corto", ruta.display())));
    }

    let reservado = u16::from_le_bytes([bytes[0], bytes[1]]);
    let tipo = u16::from_le_bytes([bytes[2], bytes[3]]);
    let cantidad = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;

    if reservado != 0 || tipo != 1 {
        return Err(invalido(&format!("{} no es un .ico válido", ruta.display())));
    }
    if cantidad != 1 {
        return Err(invalido(&format!(
            "{} contiene {cantidad} imágenes; se espera una sola por archivo",
            ruta.display()
        )));
    }
    if bytes.len() < CABECERA_ICO + ENTRADA_ICO * cantidad {
        return Err(invalido(&format!(
            "el directorio de {} está truncado",
            ruta.display()
        )));
    }

    let mut entrada = [0u8; ENTRADA_ICO];
    entrada.copy_from_slice(&bytes[CABECERA_ICO..CABECERA_ICO + ENTRADA_ICO]);

    let tamano_datos =
        u32::from_le_bytes([entrada[8], entrada[9], entrada[10], entrada[11]]) as usize;
    let desplazamiento =
        u32::from_le_bytes([entrada[12], entrada[13], entrada[14], entrada[15]]) as usize;

    let fin = desplazamiento
        .checked_add(tamano_datos)
        .ok_or_else(|| invalido(&format!("la imagen de {} desborda el archivo", ruta.display())))?;
    if fin > bytes.len() {
        return Err(invalido(&format!(
            "la imagen de {} está truncada",
            ruta.display()
        )));
    }

    let datos = &bytes[desplazamiento..fin];
    let formato = if datos.starts_with(&FIRMA_PNG) {
        "PNG"
    } else {
        "BMP"
    };

    // El formato y el tamaño real del contenido solo se usan para avisar: las
    // medidas del nombre son las que mandan en el icono combinado.
    match tamano_real(datos) {
        Some(real) if real != tamano => println!(
            "cargo:warning={}: el contenido es {formato} de {real} px pero el nombre indica \
             {tamano} px; se usará {tamano}",
            ruta.display()
        ),
        None => println!(
            "cargo:warning={}: no se pudo leer el tamaño del contenido ({formato}); \
             se usará {tamano}",
            ruta.display()
        ),
        _ => {}
    }

    // En el formato ICO, ancho/alto 0 representa 256 px.
    let codificado = if tamano >= 256 { 0 } else { tamano as u8 };
    entrada[0] = codificado;
    entrada[1] = codificado;

    Ok(vec![(entrada, datos.to_vec())])
}

/// Lee el tamaño del contenido de una imagen PNG o BMP de icono.
fn tamano_real(datos: &[u8]) -> Option<u16> {
    if datos.starts_with(&FIRMA_PNG) {
        if datos.len() < 24 {
            return None;
        }
        let ancho = u32::from_be_bytes([datos[16], datos[17], datos[18], datos[19]]);
        let alto = u32::from_be_bytes([datos[20], datos[21], datos[22], datos[23]]);
        return (ancho == alto && (1..=256).contains(&ancho)).then_some(ancho as u16);
    }

    // BITMAPINFOHEADER: biWidth en 4..8 y biHeight en 8..12. En los iconos la
    // altura se guarda duplicada porque el bitmap incluye la máscara AND.
    if datos.len() < 12 {
        return None;
    }
    let ancho = i32::from_le_bytes([datos[4], datos[5], datos[6], datos[7]]);
    let alto = i32::from_le_bytes([datos[8], datos[9], datos[10], datos[11]]).unsigned_abs() / 2;

    (ancho > 0 && ancho as u32 == alto && (1..=256).contains(&alto)).then_some(alto as u16)
}

fn invalido(mensaje: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, mensaje)
}
