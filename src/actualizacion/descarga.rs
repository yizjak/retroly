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
/// en `destino` (solo si el hash coincide).
pub fn descargar_y_verificar(
    release: &Release,
    destino: &Path,
) -> Result<(), ErrorActualizacion> {
    let asset = release.asset_actual().ok_or(ErrorActualizacion::SinAsset)?;
    let url_sums = release
        .url_sums
        .as_deref()
        .ok_or(ErrorActualizacion::SinHash)?;
    let sums = cliente::descargar_texto(url_sums)?;
    let esperado = hash_de_sums(&sums, &asset.nombre).ok_or(ErrorActualizacion::SinHash)?;

    let mut respuesta = cliente::agente()
        .get(&asset.url)
        .call()
        .map_err(|error| ErrorActualizacion::Red(error.to_string()))?;
    let mut lector = respuesta
        .body_mut()
        .with_config()
        .limit(MAX_DESCARGA_BYTES)
        .reader();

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
            if total > MAX_DESCARGA_BYTES {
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
        if obtenido != esperado {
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

#[cfg(test)]
mod pruebas {
    use super::*;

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
        let destino = std::env::temp_dir().join("retroly-prueba-actualizacion.bin");
        let error = descargar_y_verificar(&release_falsa(), &destino).unwrap_err();
        assert!(matches!(error, ErrorActualizacion::SinHash));
        assert!(!destino.exists());
    }
}
