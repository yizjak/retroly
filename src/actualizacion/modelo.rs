//! Modelo de una release de GitHub y comparación de versiones (`X.Y.Z`).

use std::fmt;

use super::ErrorActualizacion;

/// Versión `mayor.menor.parche` de la app (sin pre-release ni build).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub mayor: u32,
    pub menor: u32,
    pub parche: u32,
}

impl Version {
    /// Acepta `X.Y.Z`, `X.Y` o `X` con `v`/`V` opcional delante.
    pub fn parse(texto: &str) -> Option<Self> {
        let texto = texto.trim();
        let texto = texto
            .strip_prefix('v')
            .or_else(|| texto.strip_prefix('V'))
            .unwrap_or(texto);
        let partes: Vec<&str> = texto.split('.').collect();
        if partes.is_empty() || partes.len() > 3 {
            return None;
        }
        let mut numeros = [0u32; 3];
        for (indice, parte) in partes.iter().enumerate() {
            if parte.is_empty() || !parte.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            numeros[indice] = parte.parse().ok()?;
        }
        Some(Self {
            mayor: numeros[0],
            menor: numeros[1],
            parche: numeros[2],
        })
    }

    /// Versión compilada de Retroly (`CARGO_PKG_VERSION`).
    pub fn actual() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self {
            mayor: 0,
            menor: 0,
            parche: 0,
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.mayor, self.menor, self.parche)
    }
}

/// Asset que corresponde al sistema operativo que ejecuta la app.
pub fn nombre_asset() -> &'static str {
    if cfg!(windows) {
        "retroly.msi"
    } else if cfg!(target_os = "linux") {
        "retroly.appimage"
    } else {
        "retroly.msi"
    }
}

/// Release pública leída de `releases/latest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub notas: String,
    pub url_msi: Option<String>,
    pub url_appimage: Option<String>,
    pub url_sums: Option<String>,
}

impl Release {
    /// Parsea el JSON de la API de GitHub (`tag_name`, `body`, `assets`).
    pub fn parse(json: &str) -> Result<Self, ErrorActualizacion> {
        let valor: serde_json::Value =
            serde_json::from_str(json).map_err(|e| ErrorActualizacion::Formato(e.to_string()))?;
        let etiqueta = valor
            .get("tag_name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ErrorActualizacion::Formato("falta tag_name".into()))?;
        let version = Version::parse(etiqueta)
            .ok_or_else(|| ErrorActualizacion::Formato(format!("tag no válido: {etiqueta}")))?;
        let notas = valor
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let mut url_msi = None;
        let mut url_appimage = None;
        let mut url_sums = None;
        if let Some(assets) = valor.get("assets").and_then(|v| v.as_array()) {
            for asset in assets {
                let (Some(nombre), Some(url)) = (
                    asset.get("name").and_then(|v| v.as_str()),
                    asset.get("browser_download_url").and_then(|v| v.as_str()),
                ) else {
                    continue;
                };
                match nombre {
                    "retroly.msi" => url_msi = Some(url.to_string()),
                    "retroly.appimage" => url_appimage = Some(url.to_string()),
                    "SHA256SUMS.txt" => url_sums = Some(url.to_string()),
                    _ => {}
                }
            }
        }

        Ok(Self {
            version,
            notas,
            url_msi,
            url_appimage,
            url_sums,
        })
    }

    /// URL del asset que toca descargar en este sistema.
    pub fn url_asset(&self) -> Option<&str> {
        if cfg!(windows) {
            self.url_msi.as_deref()
        } else if cfg!(target_os = "linux") {
            self.url_appimage.as_deref()
        } else {
            None
        }
    }
}

/// Busca el SHA-256 de `nombre` en un `SHA256SUMS.txt` (`hash  nombre`).
pub fn hash_de_sums(contenido: &str, nombre: &str) -> Option<String> {
    for linea in contenido.lines() {
        let mut partes = linea.split_whitespace();
        let Some(hash) = partes.next() else {
            continue;
        };
        let Some(archivo) = partes.next() else {
            continue;
        };
        let archivo = archivo.strip_prefix('*').unwrap_or(archivo);
        if archivo == nombre
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn versiones_se_comparan_y_aceptan_prefijo_v() {
        let a = Version::parse("v0.3.2").unwrap();
        let b = Version::parse("0.3.10").unwrap();
        assert_eq!(a, Version::parse("0.3.2").unwrap());
        assert!(b > a);
        assert_eq!(Version::parse("1.2").unwrap(), Version::parse("v1.2.0").unwrap());
        assert!(Version::parse("0.3.2-beta").is_none());
        assert!(Version::parse("").is_none());
    }

    #[test]
    fn release_parsea_assets_y_notas() {
        let json = r#"{
            "tag_name": "v0.3.3",
            "body": "- Novedades\n- Más cosas",
            "assets": [
                {"name": "retroly.msi", "browser_download_url": "https://x/retroly.msi"},
                {"name": "retroly.appimage", "browser_download_url": "https://x/retroly.appimage"},
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://x/SHA256SUMS.txt"}
            ]
        }"#;
        let release = Release::parse(json).unwrap();
        assert_eq!(release.version, Version::parse("0.3.3").unwrap());
        assert_eq!(release.notas, "- Novedades\n- Más cosas");
        assert!(release.url_msi.is_some());
        assert!(release.url_appimage.is_some());
        assert!(release.url_sums.is_some());
        assert!(release.url_asset().is_some());
    }

    #[test]
    fn hash_en_sums_encuentra_el_archivo() {
        let hash = "a".repeat(64);
        let sums = format!(
            "{hash}  retroly.msi\n{} *retroly.appimage\n",
            "b".repeat(64)
        );
        assert_eq!(hash_de_sums(&sums, "retroly.msi"), Some(hash));
        assert_eq!(
            hash_de_sums(&sums, "retroly.appimage"),
            Some("b".repeat(64))
        );
        assert_eq!(hash_de_sums(&sums, "otro.bin"), None);
        assert_eq!(hash_de_sums("no-valido  retroly.msi", "retroly.msi"), None);
    }
}
