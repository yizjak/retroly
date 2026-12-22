//! Cliente de LRCLib (`/api/search`, `/api/get` y `/api/get/{id}`).
//!
//! Solo salen los metadatos de la pista; nunca el archivo. Los fallos de red se
//! devuelven como [`ErrorLetras::Red`] para que la UI muestre «No se pudo
//! conectar» sin reintentar en bucle.

use std::collections::HashSet;
use std::time::Duration;

use serde::Deserialize;

use super::lrc;
use super::modelo::{Consulta, Letra, ResultadoBusqueda, Sincronia};

const API_BUSQUEDA: &str = "https://lrclib.net/api/search";
const API_GET: &str = "https://lrclib.net/api/get";
const API_POR_ID: &str = "https://lrclib.net/api/get";
/// Margen máximo entre la duración del archivo y la del resultado.
const MARGEN_DURACION_MS: u64 = 3_000;
/// Tiempo máximo de espera por petición.
const TIEMPO_LIMITE: Duration = Duration::from_secs(8);
/// Enlace de atribución que acompaña a las letras.
pub const ENLACE_LRCLIB: &str = "https://lrclib.net";

/// Error de una consulta a LRCLib.
#[derive(Debug, thiserror::Error)]
pub enum ErrorLetras {
    /// No se pudo hablar con el servidor.
    #[error("sin conexión: {0}")]
    Red(String),
    /// La respuesta no era el JSON esperado.
    #[error("respuesta inválida: {0}")]
    Formato(String),
}

/// Registro tal como lo devuelve LRCLib.
///
/// Muchos registros traen `duration: null` (o nombres nulos). Los campos
/// anulables se leen como `Option`: con `f64` directo, un solo `null` hacía
/// fallar la deserialización de **toda** la respuesta y la búsqueda se
/// confundía con un fallo de red.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RespuestaLrclib {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    track_name: Option<String>,
    #[serde(default)]
    artist_name: Option<String>,
    #[serde(default)]
    album_name: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: Option<bool>,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

/// Busca letras por metadatos (o por texto libre si el usuario lo escribió).
pub fn buscar(consulta: &Consulta) -> Result<Vec<ResultadoBusqueda>, ErrorLetras> {
    if let Some(texto) = consulta
        .texto_libre
        .as_deref()
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
    {
        return buscar_libre(texto);
    }

    if consulta.titulo.is_empty() {
        return Ok(Vec::new());
    }

    let mut peticion = agente().get(API_BUSQUEDA);
    peticion = peticion.query("track_name", consulta.titulo.as_str());
    if !consulta.artista.is_empty() {
        peticion = peticion.query("artist_name", consulta.artista.as_str());
    }
    if !consulta.album.is_empty() {
        peticion = peticion.query("album_name", consulta.album.as_str());
    }

    ejecutar_busqueda(peticion, Some(consulta))
}

/// Busca por texto libre (`q`), como en el modal de elección de letras.
pub fn buscar_libre(texto: &str) -> Result<Vec<ResultadoBusqueda>, ErrorLetras> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Ok(Vec::new());
    }

    let peticion = agente().get(API_BUSQUEDA).query("q", texto);
    ejecutar_busqueda(peticion, None)
}

/// Ejecuta una petición de búsqueda y normaliza la lista.
fn ejecutar_busqueda(
    peticion: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
    consulta: Option<&Consulta>,
) -> Result<Vec<ResultadoBusqueda>, ErrorLetras> {
    let mut respuesta = match peticion.call() {
        Ok(respuesta) => respuesta,
        // La búsqueda sin coincidencias devuelve 200 con `[]`; un 404 se trata
        // igual para no confundirlo con un fallo de red.
        Err(ureq::Error::StatusCode(404)) => return Ok(Vec::new()),
        Err(error) => return Err(ErrorLetras::Red(error.to_string())),
    };

    let crudos: Vec<RespuestaLrclib> = respuesta
        .body_mut()
        .read_json()
        .map_err(|error| ErrorLetras::Formato(error.to_string()))?;

    let mut resultados: Vec<ResultadoBusqueda> = crudos
        .into_iter()
        .filter_map(|crudo| normalizar(crudo, consulta))
        .collect();

    ordenar(&mut resultados, consulta.map_or(0, |consulta| consulta.duracion_ms));
    Ok(resultados)
}

/// Pide la coincidencia exacta con los metadatos completos.
///
/// Es el respaldo cuando la búsqueda no devuelve nada.
pub fn buscar_exacta(consulta: &Consulta) -> Result<Option<ResultadoBusqueda>, ErrorLetras> {
    if consulta.titulo.is_empty() || consulta.artista.is_empty() {
        return Ok(None);
    }

    let agente = agente();
    let mut peticion = agente
        .get(API_GET)
        .query("track_name", consulta.titulo.as_str())
        .query("artist_name", consulta.artista.as_str());

    if !consulta.album.is_empty() {
        peticion = peticion.query("album_name", consulta.album.as_str());
    }
    if consulta.duracion_ms > 0 {
        let segundos = ((consulta.duracion_ms as f64) / 1000.0).round() as u64;
        peticion = peticion.query("duration", segundos.to_string());
    }

    let mut respuesta = match peticion.call() {
        Ok(respuesta) => respuesta,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(error) => return Err(ErrorLetras::Red(error.to_string())),
    };

    let crudo: RespuestaLrclib = respuesta
        .body_mut()
        .read_json()
        .map_err(|error| ErrorLetras::Formato(error.to_string()))?;

    Ok(normalizar(crudo, Some(consulta)))
}

/// Recupera una letra por su identificador (para respetar el pin del usuario
/// aunque la búsqueda ya no la devuelva).
pub fn buscar_por_id(id: u64) -> Result<Option<ResultadoBusqueda>, ErrorLetras> {
    let agente = agente();
    let url = format!("{API_POR_ID}/{id}");

    let mut respuesta = match agente.get(&url).call() {
        Ok(respuesta) => respuesta,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(error) => return Err(ErrorLetras::Red(error.to_string())),
    };

    let crudo: RespuestaLrclib = respuesta
        .body_mut()
        .read_json()
        .map_err(|error| ErrorLetras::Formato(error.to_string()))?;

    Ok(normalizar(crudo, None))
}

/// Agente HTTP con timeout y User-Agent identificable.
fn agente() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .user_agent(format!("Retroly/{}", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(TIEMPO_LIMITE))
        .build();

    ureq::Agent::new_with_config(config)
}

/// Normaliza un registro; los instrumentales y los que no traen letra se
/// descartan. Con `consulta`, también se filtra por duración.
fn normalizar(
    crudo: RespuestaLrclib,
    consulta: Option<&Consulta>,
) -> Option<ResultadoBusqueda> {
    if crudo.instrumental.unwrap_or(false) {
        return None;
    }

    let duracion_ms = (crudo.duration.unwrap_or(0.0).max(0.0) * 1000.0).round() as u64;

    if let Some(consulta) = consulta {
        if consulta.duracion_ms > 0
            && duracion_ms > 0
            && duracion_ms.abs_diff(consulta.duracion_ms) > MARGEN_DURACION_MS
        {
            return None;
        }
    }

    let (sincronia, lineas) = if let Some(synced) = crudo
        .synced_lyrics
        .as_deref()
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
    {
        let lineas = lrc::analizar(synced);
        if lineas.is_empty() {
            return None;
        }
        (Sincronia::Linea, lineas)
    } else if let Some(plain) = crudo
        .plain_lyrics
        .as_deref()
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
    {
        let lineas = lrc::analizar_plana(plain);
        if lineas.is_empty() {
            return None;
        }
        (Sincronia::Ninguna, lineas)
    } else {
        return None;
    };

    Some(ResultadoBusqueda {
        letra: Letra {
            id: crudo.id,
            titulo: crudo.track_name.unwrap_or_default(),
            artista: crudo.artist_name.unwrap_or_default(),
            album: crudo.album_name.unwrap_or_default(),
            duracion_ms,
            sincronia,
            lineas,
            enlace: ENLACE_LRCLIB.to_string(),
            creada: 0,
        },
        instrumental: false,
    })
}

/// Ordena por sincronía y cercanía de duración, y quita ids repetidos.
fn ordenar(resultados: &mut Vec<ResultadoBusqueda>, duracion_ms: u64) {
    fn rango(resultado: &ResultadoBusqueda) -> u8 {
        match resultado.letra.sincronia {
            Sincronia::Linea => 0,
            Sincronia::Ninguna => 1,
        }
    }

    fn diferencia(resultado: &ResultadoBusqueda, duracion_ms: u64) -> u64 {
        if duracion_ms == 0 {
            0
        } else {
            resultado.letra.duracion_ms.abs_diff(duracion_ms)
        }
    }

    resultados.sort_by(|a, b| {
        rango(a)
            .cmp(&rango(b))
            .then_with(|| diferencia(a, duracion_ms).cmp(&diferencia(b, duracion_ms)))
    });

    let mut vistos = HashSet::new();
    resultados.retain(|resultado| vistos.insert(resultado.letra.id));
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::letras::modelo::LineaLetra;

    fn consulta(duracion_ms: u64) -> Consulta {
        Consulta {
            titulo: "Canción".to_string(),
            artista: "Artista".to_string(),
            album: "Álbum".to_string(),
            duracion_ms,
            nombre_archivo: None,
            texto_libre: None,
        }
    }

    fn crudo(id: u64, duracion_s: f64, synced: Option<&str>, plain: Option<&str>) -> RespuestaLrclib {
        RespuestaLrclib {
            id,
            track_name: Some("Canción".to_string()),
            artist_name: Some("Artista".to_string()),
            album_name: Some("Álbum".to_string()),
            duration: Some(duracion_s),
            instrumental: Some(false),
            plain_lyrics: plain.map(str::to_string),
            synced_lyrics: synced.map(str::to_string),
        }
    }

    #[test]
    fn acepta_duration_y_nombres_nulos() {
        let json = r#"[{
            "id": 1,
            "trackName": null,
            "artistName": null,
            "albumName": null,
            "duration": null,
            "instrumental": null,
            "plainLyrics": "Uno\nDos",
            "syncedLyrics": null
        }]"#;

        let crudos: Vec<RespuestaLrclib> = serde_json::from_str(json).expect("respuesta tolerante");
        let resultado = normalizar(crudos.into_iter().next().unwrap(), None).expect("letra plana");

        assert_eq!(resultado.letra.duracion_ms, 0);
        assert_eq!(resultado.letra.titulo, "");
        assert_eq!(resultado.letra.sincronia, Sincronia::Ninguna);
    }

    #[test]
    fn descarta_resultados_fuera_del_margen() {
        let consulta = consulta(120_000);

        let cerca = normalizar(crudo(1, 121.5, Some("[00:01.00]Hola"), None), Some(&consulta));
        let lejos = normalizar(crudo(2, 130.0, Some("[00:01.00]Hola"), None), Some(&consulta));

        assert!(cerca.is_some());
        assert!(lejos.is_none());
    }

    #[test]
    fn descarta_instrumentales() {
        let mut registro = crudo(1, 120.0, None, None);
        registro.instrumental = Some(true);

        assert!(normalizar(registro, None).is_none());
    }

    #[test]
    fn prefiere_sincronizada_y_cercana() {
        let consulta = consulta(120_000);
        let mut resultados = vec![
            normalizar(crudo(1, 120.0, None, Some("Plana")), Some(&consulta)).unwrap(),
            normalizar(crudo(2, 123.0, Some("[00:01.00]Lejana"), None), Some(&consulta)).unwrap(),
            normalizar(crudo(3, 120.2, Some("[00:01.00]Cercana"), None), Some(&consulta)).unwrap(),
        ];

        ordenar(&mut resultados, consulta.duracion_ms);

        assert_eq!(resultados[0].letra.id, 3);
        assert_eq!(resultados[1].letra.id, 2);
        assert_eq!(resultados[2].letra.id, 1);
    }

    #[test]
    fn quita_repetidos_por_id() {
        let mut resultados = vec![
            normalizar(crudo(1, 120.0, Some("[00:01.00]A"), None), None).unwrap(),
            normalizar(crudo(1, 120.0, Some("[00:01.00]B"), None), None).unwrap(),
        ];

        ordenar(&mut resultados, 120_000);

        assert_eq!(resultados.len(), 1);
    }

    #[test]
    fn una_letra_plana_conserva_su_sincronia() {
        let resultado = normalizar(crudo(1, 120.0, None, Some("Uno\nDos")), None).unwrap();

        assert_eq!(resultado.letra.sincronia, Sincronia::Ninguna);
        assert_eq!(
            resultado.letra.lineas,
            vec![
                LineaLetra {
                    inicio_ms: 0,
                    texto: "Uno".to_string(),
                    instrumental: false,
                },
                LineaLetra {
                    inicio_ms: 0,
                    texto: "Dos".to_string(),
                    instrumental: false,
                },
            ]
        );
    }
}
