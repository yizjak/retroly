//! Helpers de HKCU compartidos por el instalador y las asociaciones (Windows).

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_NONE, REG_OPTION_NON_VOLATILE,
    REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW,
    RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::{HSTRING, PWSTR};

pub(crate) fn crear_clave(ruta: &str) -> Result<HKEY, String> {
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

pub(crate) fn escribir_bytes(
    ruta: &str,
    nombre: &str,
    tipo: REG_VALUE_TYPE,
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

pub(crate) fn escribir_sz(ruta: &str, nombre: &str, valor: &str) -> Result<(), String> {
    let datos = bytes_utf16(valor);
    escribir_bytes(ruta, nombre, REG_SZ, &datos)
}

pub(crate) fn escribir_u32(ruta: &str, nombre: &str, valor: u32) -> Result<(), String> {
    escribir_bytes(ruta, nombre, REG_DWORD, &valor.to_le_bytes())
}

/// Escribe un valor vacío (`REG_NONE`) con el nombre indicado.
pub(crate) fn escribir_vacio(ruta: &str, nombre: &str) -> Result<(), String> {
    let clave = crear_clave(ruta)?;
    let nombre_h = HSTRING::from(nombre);
    let estado = unsafe { RegSetValueExW(clave, &nombre_h, None, REG_NONE, None) };
    unsafe {
        let _ = RegCloseKey(clave);
    }
    if estado != ERROR_SUCCESS {
        return Err(format!("registro de Windows: error {}", estado.0));
    }
    Ok(())
}

pub(crate) fn leer_datos(ruta: &str, nombre: &str) -> Option<(REG_VALUE_TYPE, Vec<u8>)> {
    let mut clave = HKEY::default();
    let ruta_h = HSTRING::from(ruta);
    let abierto =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &ruta_h, None, KEY_READ, &mut clave) };
    if abierto != ERROR_SUCCESS {
        return None;
    }
    let nombre_h = HSTRING::from(nombre);
    let mut tipo = REG_VALUE_TYPE::default();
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

pub(crate) fn leer_sz(ruta: &str, nombre: &str) -> Option<String> {
    let (tipo, datos) = leer_datos(ruta, nombre)?;
    if tipo != REG_SZ {
        return None;
    }
    texto_utf16(&datos)
}

pub(crate) fn leer_u32(ruta: &str, nombre: &str) -> Option<u32> {
    let (tipo, datos) = leer_datos(ruta, nombre)?;
    if tipo != REG_DWORD || datos.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([datos[0], datos[1], datos[2], datos[3]]))
}

pub(crate) fn borrar_clave(ruta: &str) {
    let ruta_h = HSTRING::from(ruta);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &ruta_h);
    }
}

pub(crate) fn borrar_valor(ruta: &str, nombre: &str) {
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

pub(crate) fn subclaves(ruta: &str) -> Vec<String> {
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
                Some(PWSTR(buf.as_mut_ptr())),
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

/// UTF-16 little-endian terminado en cero, como bytes para `RegSetValueExW`.
pub(crate) fn bytes_utf16(texto: &str) -> Vec<u8> {
    texto
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(|unidad| unidad.to_le_bytes())
        .collect()
}

/// Decodifica un `REG_SZ` en UTF-16 little-endian sin el terminador nulo.
pub(crate) fn texto_utf16(datos: &[u8]) -> Option<String> {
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
