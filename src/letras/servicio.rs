//! Orquestación de la búsqueda de letras: disco → red, y elección de la mejor
//! coincidencia (con el pin del usuario por delante).

use super::cache;
use super::lrclib::{self, ErrorLetras};
use super::modelo::{Consulta, ResultadoBusqueda};
use crate::utils::diagnostico;

/// Respuesta de una carga de letras.
#[derive(Debug, Clone)]
pub enum Respuesta {
    /// Resultados obtenidos del disco (o completados con el pin).
    Cacheado(Vec<ResultadoBusqueda>),
    /// Resultados recién traídos de LRCLib.
    Red(Vec<ResultadoBusqueda>),
    /// La pista no tiene letras en LRCLib.
    Vacio,
    /// No hay red y no hay caché utilizable.
    SinConexion,
}

/// Elige la letra que debe mostrarse: el pin del usuario o la mejor coincidencia.
pub fn elegir(resultados: &[ResultadoBusqueda], pin: Option<u64>) -> Option<ResultadoBusqueda> {
    if let Some(id) = pin {
        if let Some(resultado) = resultados.iter().find(|resultado| resultado.letra.id == id) {
            return Some(resultado.clone());
        }
    }

    resultados.first().cloned()
}

/// Carga las letras de una pista.
///
/// `forzar` ignora la caché (positiva y negativa) para el refresco manual. El
/// pin se resuelve incluso cuando el resultado viene del disco y el id ya no
/// está en la lista: en ese caso se pide por identificador y, si no hay red, se
/// conserva lo cacheado.
///
/// La búsqueda cae en cascada: primero con álbum, después sin él y, si la pista
/// no tiene título, por el nombre del archivo. Solo un fallo de transporte se
/// traduce en «no se pudo conectar»; una respuesta inválida o vacía es «no se
/// encontró la letra».
pub fn cargar(consulta: &Consulta, forzar: bool, pin: Option<u64>) -> Respuesta {
    let clave = cache::clave(consulta);

    if !forzar {
        if let Some(mut resultados) = cache::leer(&clave) {
            completar_pin(&mut resultados, pin, &clave);
            return Respuesta::Cacheado(resultados);
        }

        if cache::negativo_vigente(&clave) {
            return Respuesta::Vacio;
        }
    }

    let mut resultados = match buscar_con_fallback(consulta) {
        Ok(resultados) => resultados,
        Err(ErrorLetras::Red(error)) => {
            diagnostico::anotar(&format!("letras: búsqueda fallida: {error}"));
            return Respuesta::SinConexion;
        }
        Err(ErrorLetras::Formato(error)) => {
            // El servidor respondió algo que no se pudo interpretar: no es un
            // problema de conexión y no conviene fijar un negativo de una
            // semana por un fallo transitorio.
            diagnostico::anotar(&format!("letras: respuesta inválida: {error}"));
            return Respuesta::Vacio;
        }
    };

    completar_pin(&mut resultados, pin, &clave);

    if resultados.is_empty() {
        cache::escribir_negativo(&clave);
        return Respuesta::Vacio;
    }

    cache::escribir(&clave, &resultados);
    Respuesta::Red(resultados)
}

/// Búsqueda en cascada: metadatos completos → sin álbum → nombre del archivo.
///
/// Una respuesta con formato inválido se trata como lista vacía para no
/// abortar la cascada; un fallo de red sí se propaga.
fn buscar_con_fallback(consulta: &Consulta) -> Result<Vec<ResultadoBusqueda>, ErrorLetras> {
    if consulta.texto_libre.is_some() {
        return lrclib::buscar(consulta);
    }

    // Sin título no hay metadatos útiles: se busca por el nombre del archivo.
    if consulta.sin_titulo() {
        return match consulta.nombre_archivo.as_deref() {
            Some(nombre) => ignorar_formato(lrclib::buscar_libre(nombre)),
            None => Ok(Vec::new()),
        };
    }

    // 1) Artista + título + álbum.
    let mut resultados = ignorar_formato(lrclib::buscar(consulta))?;
    if !resultados.is_empty() {
        return Ok(resultados);
    }

    // 2) Artista + título, sin el álbum.
    let mut sin_album = consulta.clone();
    if !sin_album.album.trim().is_empty() {
        sin_album.album.clear();
        resultados = ignorar_formato(lrclib::buscar(&sin_album))?;
        if !resultados.is_empty() {
            return Ok(resultados);
        }
    }

    // 3) Sin metadatos de artista fiables: el nombre del archivo como texto
    // libre. No se usa cuando hay artista y título reales para no emparejar
    // letras de otra canción por el nombre del archivo.
    if consulta.artista.trim().is_empty() {
        if let Some(nombre) = consulta
            .nombre_archivo
            .as_deref()
            .map(str::trim)
            .filter(|nombre| !nombre.is_empty() && *nombre != consulta.titulo.trim())
        {
            resultados = ignorar_formato(lrclib::buscar_libre(nombre))?;
            if !resultados.is_empty() {
                return Ok(resultados);
            }
        }
    }

    // 4) Coincidencia exacta como último respaldo.
    match lrclib::buscar_exacta(&sin_album) {
        Ok(Some(resultado)) => resultados.push(resultado),
        Ok(None) => {}
        Err(ErrorLetras::Red(error)) => return Err(ErrorLetras::Red(error)),
        Err(ErrorLetras::Formato(error)) => {
            diagnostico::anotar(&format!("letras: coincidencia exacta fallida: {error}"));
        }
    }

    Ok(resultados)
}

/// Convierte una respuesta inválida en lista vacía; la red sigue propagándose.
fn ignorar_formato(
    resultado: Result<Vec<ResultadoBusqueda>, ErrorLetras>,
) -> Result<Vec<ResultadoBusqueda>, ErrorLetras> {
    match resultado {
        Ok(resultados) => Ok(resultados),
        Err(ErrorLetras::Formato(error)) => {
            diagnostico::anotar(&format!("letras: respuesta inválida: {error}"));
            Ok(Vec::new())
        }
        Err(error @ ErrorLetras::Red(_)) => Err(error),
    }
}

/// Añade la letra fijada por el usuario si no vino en los resultados.
fn completar_pin(resultados: &mut Vec<ResultadoBusqueda>, pin: Option<u64>, clave: &str) {
    let Some(id) = pin else {
        return;
    };

    if resultados.iter().any(|resultado| resultado.letra.id == id) {
        return;
    }

    match lrclib::buscar_por_id(id) {
        Ok(Some(resultado)) => {
            resultados.insert(0, resultado);
            // La caché se actualiza para que el pin siga disponible sin red en
            // la próxima apertura.
            cache::escribir(clave, resultados);
        }
        Ok(None) => {}
        Err(error) => {
            diagnostico::anotar(&format!("letras: pin {id} no recuperable: {error}"));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::letras::modelo::{Letra, Sincronia};

    fn resultado(id: u64) -> ResultadoBusqueda {
        ResultadoBusqueda {
            letra: Letra {
                id,
                titulo: "Canción".to_string(),
                artista: "Artista".to_string(),
                album: String::new(),
                duracion_ms: 1_000,
                sincronia: Sincronia::Linea,
                lineas: Vec::new(),
                enlace: String::new(),
                creada: 0,
            },
            instrumental: false,
        }
    }

    #[test]
    fn prioriza_el_pin() {
        let resultados = vec![resultado(1), resultado(2)];

        assert_eq!(elegir(&resultados, Some(2)).unwrap().letra.id, 2);
        assert_eq!(elegir(&resultados, Some(9)).unwrap().letra.id, 1);
        assert_eq!(elegir(&resultados, None).unwrap().letra.id, 1);
        assert!(elegir(&[], Some(1)).is_none());
    }
}
