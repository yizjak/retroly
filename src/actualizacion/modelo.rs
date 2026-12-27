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

/// Asset de una release (nombre de archivo y URL de descarga).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub nombre: String,
    pub url: String,
}

/// Release pública leída de `releases/latest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub notas: String,
    /// Instalador de Windows: `retroly_<versión>.exe` o, si falta, `retroly.msi`.
    pub windows: Option<Asset>,
    pub appimage: Option<Asset>,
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

        let nombre_msi = format!("retroly_{version}.msi");
        let nombre_exe = format!("retroly_{version}.exe");
        let nombre_appimage = format!("retroly_{version}.appimage");
        let mut windows_msi_versionado = None;
        let mut windows_exe = None;
        let mut windows_msi = None;
        let mut appimage_versionado = None;
        let mut appimage = None;
        let mut url_sums = None;
        if let Some(assets) = valor.get("assets").and_then(|v| v.as_array()) {
            for asset in assets {
                let (Some(nombre), Some(url)) = (
                    asset.get("name").and_then(|v| v.as_str()),
                    asset.get("browser_download_url").and_then(|v| v.as_str()),
                ) else {
                    continue;
                };
                let crear = || Asset {
                    nombre: nombre.to_string(),
                    url: url.to_string(),
                };
                if nombre == nombre_msi {
                    windows_msi_versionado = Some(crear());
                } else if nombre == nombre_exe {
                    windows_exe = Some(crear());
                } else if nombre == "retroly.msi" {
                    windows_msi = Some(crear());
                } else if nombre == nombre_appimage {
                    appimage_versionado = Some(crear());
                } else if nombre == "retroly.appimage" {
                    appimage = Some(crear());
                } else if nombre == "SHA256SUMS.txt" {
                    url_sums = Some(url.to_string());
                }
            }
        }

        Ok(Self {
            version,
            notas,
            // Prioridad Windows: msi versionado → exe versionado → msi genérico.
            windows: windows_msi_versionado.or(windows_exe).or(windows_msi),
            // Prioridad Linux: AppImage versionado → AppImage genérico.
            appimage: appimage_versionado.or(appimage),
            url_sums,
        })
    }

    /// Asset que toca descargar en este sistema.
    pub fn asset_actual(&self) -> Option<&Asset> {
        if cfg!(windows) {
            self.windows.as_ref()
        } else if cfg!(target_os = "linux") {
            self.appimage.as_ref()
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
            "tag_name": "v0.3.6",
            "body": "- Novedades\n- Más cosas",
            "assets": [
                {"name": "retroly_0.3.6.exe", "browser_download_url": "https://x/retroly_0.3.6.exe"},
                {"name": "retroly.msi", "browser_download_url": "https://x/retroly.msi"},
                {"name": "retroly.appimage", "browser_download_url": "https://x/retroly.appimage"},
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://x/SHA256SUMS.txt"}
            ]
        }"#;
        let release = Release::parse(json).unwrap();
        assert_eq!(release.version, Version::parse("0.3.6").unwrap());
        assert_eq!(release.notas, "- Novedades\n- Más cosas");
        let windows = release.windows.as_ref().unwrap();
        assert_eq!(windows.nombre, "retroly_0.3.6.exe");
        assert_eq!(windows.url, "https://x/retroly_0.3.6.exe");
        assert_eq!(
            release.appimage.as_ref().unwrap().nombre,
            "retroly.appimage"
        );
        assert!(release.url_sums.is_some());
        assert!(release.asset_actual().is_some());
    }

    #[test]
    fn release_usa_el_msi_si_falta_el_exe() {
        let json = r#"{
            "tag_name": "v0.3.6",
            "body": "",
            "assets": [
                {"name": "retroly.msi", "browser_download_url": "https://x/retroly.msi"}
            ]
        }"#;
        let release = Release::parse(json).unwrap();
        let windows = release.windows.as_ref().unwrap();
        assert_eq!(windows.nombre, "retroly.msi");
        assert_eq!(windows.url, "https://x/retroly.msi");
    }

    #[test]
    fn prefiere_assets_versionados_y_cae_a_los_genericos() {
        // Todos presentes: gana el MSI/AppImage versionado.
        let completo = r#"{
            "tag_name": "v0.3.8",
            "body": "",
            "assets": [
                {"name": "retroly.msi", "browser_download_url": "https://x/retroly.msi"},
                {"name": "retroly_0.3.8.exe", "browser_download_url": "https://x/retroly_0.3.8.exe"},
                {"name": "retroly_0.3.8.msi", "browser_download_url": "https://x/retroly_0.3.8.msi"},
                {"name": "retroly.appimage", "browser_download_url": "https://x/retroly.appimage"},
                {"name": "retroly_0.3.8.appimage", "browser_download_url": "https://x/retroly_0.3.8.appimage"}
            ]
        }"#;
        let release = Release::parse(completo).unwrap();
        assert_eq!(release.windows.as_ref().unwrap().nombre, "retroly_0.3.8.msi");
        assert_eq!(
            release.appimage.as_ref().unwrap().nombre,
            "retroly_0.3.8.appimage"
        );
        assert_eq!(
            release.asset_actual().map(|asset| asset.nombre.as_str()),
            Some(if cfg!(windows) {
                "retroly_0.3.8.msi"
            } else {
                "retroly_0.3.8.appimage"
            })
        );

        // Sin MSI versionado: prefiere el exe versionado al MSI genérico.
        let sin_msi_versionado = r#"{
            "tag_name": "v0.3.8",
            "body": "",
            "assets": [
                {"name": "retroly.msi", "browser_download_url": "https://x/retroly.msi"},
                {"name": "retroly_0.3.8.exe", "browser_download_url": "https://x/retroly_0.3.8.exe"}
            ]
        }"#;
        let release = Release::parse(sin_msi_versionado).unwrap();
        assert_eq!(release.windows.as_ref().unwrap().nombre, "retroly_0.3.8.exe");

        // Solo genéricos (retrocompatibilidad).
        let genericos = r#"{
            "tag_name": "v0.3.8",
            "body": "",
            "assets": [
                {"name": "retroly.msi", "browser_download_url": "https://x/retroly.msi"},
                {"name": "retroly.appimage", "browser_download_url": "https://x/retroly.appimage"}
            ]
        }"#;
        let release = Release::parse(genericos).unwrap();
        assert_eq!(release.windows.as_ref().unwrap().nombre, "retroly.msi");
        assert_eq!(release.appimage.as_ref().unwrap().nombre, "retroly.appimage");
    }

    #[test]
    fn hash_en_sums_encuentra_el_archivo() {
        let hash = "a".repeat(64);
        let sums = format!(
            "{hash}  retroly_0.3.6.exe\n{}  retroly.msi\n{} *retroly.appimage\n",
            "b".repeat(64),
            "c".repeat(64)
        );
        assert_eq!(hash_de_sums(&sums, "retroly_0.3.6.exe"), Some(hash));
        assert_eq!(
            hash_de_sums(&sums, "retroly.msi"),
            Some("b".repeat(64))
        );
        assert_eq!(
            hash_de_sums(&sums, "retroly.appimage"),
            Some("c".repeat(64))
        );
        assert_eq!(hash_de_sums(&sums, "otro.bin"), None);
        assert_eq!(
            hash_de_sums("no-valido  retroly.msi", "retroly.msi"),
            None
        );
    }
}
