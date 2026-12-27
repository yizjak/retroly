//! Descarga del asset de la actualización y verificación SHA-256.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use super::cliente;
use super::modelo::{hash_de_sums, Release};
use super::ErrorActualizacion;

/// Tope de la descarga (un instalador/AppImage pesa decenas de MB).
const MAX_DESCARGA_BYTES: u64 = 512 * 1024 * 1024;

/// Descarga el asset que toca, lo verifica contra `SHA256SUMS.txt` y lo deja
/// en `destino` (solo si el hash coincide). Devuelve el SHA-256 verificado
/// (hex en minúsculas) para poder re-verificarlo antes de instalar.
pub fn descargar_y_verificar(
    release: &Release,
    destino: &Path,
) -> Result<String, ErrorActualizacion> {
    let asset = release.asset_actual().ok_or(ErrorActualizacion::SinAsset)?;
    let url_sums = release
        .url_sums
        .as_deref()
        .ok_or(ErrorActualizacion::SinHash)?;
    let sums = cliente::descargar_texto(url_sums)?;
    let esperado = hash_de_sums(&sums, &asset.nombre).ok_or(ErrorActualizacion::SinHash)?;

    let mut respuesta = cliente::agente_descarga()
        .get(&asset.url)
        .call()
        .map_err(|error| ErrorActualizacion::Red(error.to_string()))?;
    let mut lector = respuesta
        .body_mut()
        .with_config()
        .limit(MAX_DESCARGA_BYTES)
        .reader();

    guardar_verificado(&mut lector, destino, &esperado, MAX_DESCARGA_BYTES)?;
    Ok(esperado)
}

fn guardar_verificado(
    lector: &mut impl Read,
    destino: &Path,
    esperado: &str,
    maximo: u64,
) -> Result<(), ErrorActualizacion> {
    if let Some(carpeta) = destino.parent() {
        std::fs::create_dir_all(carpeta)?;
    }
    let temporal = destino.with_extension("descarga");
    let resultado = (|| -> Result<(), ErrorActualizacion> {
        let mut archivo = File::create(&temporal)?;
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        let mut total = 0u64;
        loop {
            let leidos = lector.read(&mut buffer)?;
            if leidos == 0 {
                break;
            }
            total += leidos as u64;
            if total > maximo {
                return Err(ErrorActualizacion::Formato(
                    "la descarga supera el tamaño máximo".into(),
                ));
            }
            hash.update(&buffer[..leidos]);
            archivo.write_all(&buffer[..leidos])?;
        }
        archivo.flush()?;
        drop(archivo);

        let obtenido = format!("{:x}", hash.finalize());
        if !obtenido.eq_ignore_ascii_case(esperado) {
            return Err(ErrorActualizacion::HashNoCoincide);
        }
        std::fs::rename(&temporal, destino)?;
        Ok(())
    })();

    if resultado.is_err() {
        let _ = std::fs::remove_file(&temporal);
    }
    resultado
}

/// ¿El archivo en `ruta` tiene el SHA-256 `esperado` (hex, sin distinguir
/// mayúsculas)?
pub fn verificar_archivo(ruta: &Path, esperado: &str) -> bool {
    let Ok(mut archivo) = File::open(ruta) else {
        return false;
    };
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        match archivo.read(&mut buffer) {
            Ok(0) => break,
            Ok(leidos) => hash.update(&buffer[..leidos]),
            Err(_) => return false,
        }
    }
    format!("{:x}", hash.finalize()).eq_ignore_ascii_case(esperado)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::Cursor;

    fn ruta_temporal(nombre: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "retroly-prueba-actualizacion-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join(nombre);
        let _ = std::fs::remove_file(&ruta);
        let _ = std::fs::remove_file(ruta.with_extension("descarga"));
        ruta
    }

    fn sha256(datos: &[u8]) -> String {
        format!("{:x}", Sha256::digest(datos))
    }

    fn release_falsa() -> Release {
        use super::super::modelo::Asset;

        Release {
            version: super::super::modelo::Version::parse("0.0.1").unwrap(),
            notas: String::new(),
            windows: Some(Asset {
                nombre: "retroly_0.0.1.exe".into(),
                url: "http://127.0.0.1:1/no".into(),
            }),
            appimage: Some(Asset {
                nombre: "retroly.appimage".into(),
                url: "http://127.0.0.1:1/no".into(),
            }),
            url_sums: None,
        }
    }

    #[test]
    fn sin_sums_no_descarga() {
        let destino = ruta_temporal("sin-sums.bin");
        let error = descargar_y_verificar(&release_falsa(), &destino).unwrap_err();
        assert!(matches!(error, ErrorActualizacion::SinHash));
        assert!(!destino.exists());
    }

    #[test]
    fn guarda_y_renombra_solo_si_coincide_el_hash() {
        let datos = b"instalador de prueba";
        let destino = ruta_temporal("hash-ok.bin");
        let esperado = sha256(datos);
        let mut lector = Cursor::new(datos.as_slice());
        guardar_verificado(&mut lector, &destino, &esperado, 1024).unwrap();
        assert!(destino.is_file());
        assert!(verificar_archivo(&destino, &esperado));
        assert!(!verificar_archivo(&destino, &"0".repeat(64)));
        assert!(!destino.with_extension("descarga").exists());
        let _ = std::fs::remove_file(&destino);
    }

    #[test]
    fn hash_incorrecto_no_deja_destino_ni_temporal() {
        let destino = ruta_temporal("hash-mal.bin");
        let mut lector = Cursor::new(b"otro contenido".as_slice());
        let error =
            guardar_verificado(&mut lector, &destino, &"a".repeat(64), 1024).unwrap_err();
        assert!(matches!(error, ErrorActualizacion::HashNoCoincide));
        assert!(!destino.exists());
        assert!(!destino.with_extension("descarga").exists());
    }

    #[test]
    fn exceso_de_tamano_no_deja_archivos() {
        let datos = b"0123456789";
        let destino = ruta_temporal("demasiado.bin");
        let mut lector = Cursor::new(datos.as_slice());
        let error =
            guardar_verificado(&mut lector, &destino, &sha256(datos), 4).unwrap_err();
        assert!(matches!(error, ErrorActualizacion::Formato(_)));
        assert!(!destino.exists());
        assert!(!destino.with_extension("descarga").exists());
    }
}
