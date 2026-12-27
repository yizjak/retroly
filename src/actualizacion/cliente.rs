//! Cliente HTTP contra la API de releases de GitHub y sus assets.

use std::time::Duration;

use super::modelo::Release;
use super::ErrorActualizacion;

/// Repositorio público de donde se descargan las actualizaciones.
pub const REPO_GITHUB: &str = "yizjak/retroly";

const TIEMPO_LIMITE: Duration = Duration::from_secs(15);
/// Tope de la descarga del instalador/AppImage (no del JSON de la release).
const TIEMPO_CUERPO: Duration = Duration::from_secs(60 * 60);

/// Agente con timeout y User-Agent identificable, para consultas pequeñas
/// (release y `SHA256SUMS.txt`).
pub(super) fn agente() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .user_agent(format!("Retroly/{}", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(TIEMPO_LIMITE))
        .build();
    ureq::Agent::new_with_config(config)
}

/// Agente para bajar el asset (decenas de MB): el timeout global de 15 s
/// cortaría la descarga en conexiones lentas. Limita conexión, cabeceras,
/// cada lectura y el cuerpo completo (1 h).
pub(super) fn agente_descarga() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .user_agent(format!("Retroly/{}", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(TIEMPO_LIMITE))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(TIEMPO_CUERPO))
        .build();
    ureq::Agent::new_with_config(config)
}

/// Consulta la última release publicada (ignora borradores y pre-releases).
pub fn ultima_release() -> Result<Release, ErrorActualizacion> {
    let url = format!("https://api.github.com/repos/{REPO_GITHUB}/releases/latest");
    let mut respuesta = agente()
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| ErrorActualizacion::Red(error.to_string()))?;
    let cuerpo = respuesta
        .body_mut()
        .read_to_string()
        .map_err(|error| ErrorActualizacion::Red(error.to_string()))?;
    Release::parse(&cuerpo)
}

/// Descarga un texto pequeño del release (`SHA256SUMS.txt`).
pub fn descargar_texto(url: &str) -> Result<String, ErrorActualizacion> {
    let mut respuesta = agente()
        .get(url)
        .call()
        .map_err(|error| ErrorActualizacion::Red(error.to_string()))?;
    respuesta
        .body_mut()
        .read_to_string()
        .map_err(|error| ErrorActualizacion::Red(error.to_string()))
}
