//! Escaneo recursivo del directorio de música y agrupación por álbum.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::coleccion::metadata::leer_pista_con_estado;
use crate::coleccion::models::{Album, Coleccion, HuellaArchivo, Pista};

const EXTENSIONES: &[&str] = &["flac", "mp3", "wav", "m4a", "aac"];

/// Nombre que se muestra cuando ninguna pista aporta un artista.
pub const ARTISTA_DESCONOCIDO: &str = "Desconocido";

/// Variantes de "sin artista" que algunos etiquetadores escriben literalmente.
const ARTISTAS_VACIOS: &[&str] = &["desconocido", "unknown"];

/// Resultado de un escaneo de la colección.
#[derive(Debug)]
pub struct ResultadoEscaneo {
    pub coleccion: Coleccion,
    pub huellas: BTreeMap<PathBuf, HuellaArchivo>,
    /// Archivos nuevos, cambiados o eliminados. `0` permite no tocar la UI ni
    /// volver a escribir el índice.
    pub cambios: usize,
    /// Una raíz configurada no se pudo recorrer (unidad desconectada, permisos).
    /// En ese caso hay que conservar la colección y las huellas anteriores:
    /// `coleccion` y `huellas` no son fiables. Los errores internos de una
    /// subcarpeta no abortan el escaneo.
    pub abortado: bool,
}

/// Indica si un archivo es de audio soportado.
pub(crate) fn es_audio(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|e| e.to_str())
        .map(|e| EXTENSIONES.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Indica si un nombre de artista equivale a "sin artista".
fn es_artista_vacio(nombre: &str) -> bool {
    let nombre = nombre.trim();
    nombre.is_empty() || ARTISTAS_VACIOS.iter().any(|v| nombre.eq_ignore_ascii_case(v))
}

/// Devuelve la grafía del nombre que más veces aparece, sin distinguir
/// mayúsculas/minúsculas. En empate conserva la primera aparición.
fn mas_frecuente<'a>(nombres: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut conteo: Vec<(String, String, usize)> = Vec::new();

    for nombre in nombres {
        let nombre = nombre.trim();
        if nombre.is_empty() {
            continue;
        }

        let clave = nombre.to_lowercase();
        if let Some(entrada) = conteo.iter_mut().find(|(k, _, _)| *k == clave) {
            entrada.2 += 1;
        } else {
            conteo.push((clave, nombre.to_string(), 1));
        }
    }

    let mut mejor: Option<(String, usize)> = None;
    for (_, grafia, cuenta) in conteo {
        let reemplaza = mejor
            .as_ref()
            .map_or(true, |(_, mejor_cuenta)| cuenta > *mejor_cuenta);
        if reemplaza {
            mejor = Some((grafia, cuenta));
        }
    }

    mejor.map(|(grafia, _)| grafia)
}

/// Resuelve el artista que firma un álbum.
///
/// Cascada: `AlbumArtist` real → `TrackArtist` mayoritario → `"Desconocido"`.
/// El `bool` indica si el nombre salió de un `AlbumArtist` real; la
/// consolidación lo usa para preferir esa grafía sobre la inferida.
fn artista_del_album(pistas: &[Pista]) -> (String, bool) {
    if let Some(artista) = mas_frecuente(
        pistas
            .iter()
            .map(|p| p.album_artista_tag.as_str())
            .filter(|a| !es_artista_vacio(a)),
    ) {
        return (artista, true);
    }

    if let Some(artista) = mas_frecuente(
        pistas
            .iter()
            .map(|p| p.artista.as_str())
            .filter(|a| !es_artista_vacio(a)),
    ) {
        return (artista, false);
    }

    (ARTISTA_DESCONOCIDO.to_string(), false)
}

/// Géneros del álbum: la unión de los de sus pistas, sin repetir y en el orden
/// en que aparecen.
fn generos_del_album(pistas: &[Pista]) -> Vec<String> {
    let mut generos: Vec<String> = Vec::new();

    for genero in pistas.iter().flat_map(|pista| pista.generos.iter()) {
        if !generos
            .iter()
            .any(|previo| previo.eq_ignore_ascii_case(genero))
        {
            generos.push(genero.clone());
        }
    }

    generos
}

/// Consolida los artistas sin distinguir mayúsculas/minúsculas, reescribe en
/// cada álbum la grafía canónica y cuenta cuántos álbumes tiene cada uno.
///
/// Si una variante viene de un tag real y otra fue inferida, se conserva la
/// del tag. `"Desconocido"` se ordena siempre al final del sidebar.
fn consolidar_artistas(albumes: &mut [(Album, bool)]) -> Vec<(String, usize)> {
    // (clave en minúsculas, grafía, desde tag real, número de álbumes)
    let mut canonicos: Vec<(String, String, bool, usize)> = Vec::new();

    for (album, desde_tag) in albumes.iter() {
        let clave = album.artista.trim().to_lowercase();

        if let Some(entrada) = canonicos.iter_mut().find(|(k, _, _, _)| *k == clave) {
            entrada.3 += 1;
            if *desde_tag && !entrada.2 {
                entrada.1 = album.artista.trim().to_string();
                entrada.2 = true;
            }
        } else {
            canonicos.push((
                clave,
                album.artista.trim().to_string(),
                *desde_tag,
                1,
            ));
        }
    }

    // La grafía canónica puede cambiar al encontrar una variante con tag: se
    // aplica a todos los álbumes en una segunda pasada.
    for (album, _) in albumes.iter_mut() {
        let clave = album.artista.trim().to_lowercase();
        if let Some((_, grafia, _, _)) = canonicos.iter().find(|(k, _, _, _)| *k == clave) {
            album.artista = grafia.clone();
        }
    }

    let mut artistas: Vec<(String, usize)> = canonicos
        .into_iter()
        .map(|(_, grafia, _, total)| (grafia, total))
        .collect();

    artistas.sort_by(|(a, _), (b, _)| {
        let a_desconocido = a == ARTISTA_DESCONOCIDO;
        let b_desconocido = b == ARTISTA_DESCONOCIDO;

        a_desconocido
            .cmp(&b_desconocido)
            .then_with(|| a.to_lowercase().cmp(&b.to_lowercase()))
    });

    artistas
}

/// Escanea todas las carpetas y construye la colección ordenada.
///
/// Las rutas repetidas (carpetas solapadas o la misma elegida dos veces) se
/// ignoran para que una pista no aparezca duplicada. Es el escaneo completo que
/// usa el botón `Reescanear` y los cambios de carpeta; el arranque usa
/// [`escanear_incremental`].
pub fn escanear(carpetas: &[PathBuf]) -> ResultadoEscaneo {
    let mut accesibles = Vec::new();
    let mut ausentes = Vec::new();

    for carpeta in carpetas {
        if carpeta.is_dir() {
            accesibles.push(carpeta);
        } else {
            ausentes.push(carpeta);
        }
    }

    for carpeta in &ausentes {
        anotar_incidencia(format!(
            "carpeta de música no disponible: {}",
            carpeta.display()
        ));
    }

    if accesibles.is_empty() {
        return ResultadoEscaneo {
            coleccion: Coleccion::default(),
            huellas: BTreeMap::new(),
            cambios: 0,
            abortado: true,
        };
    }

    let mut pistas = Vec::new();
    let mut huellas = BTreeMap::new();
    let mut vistas = HashSet::new();
    let mut error_raiz: Option<String> = None;

    for carpeta in &accesibles {
        for entrada in WalkDir::new(carpeta).follow_links(true) {
            let entrada = match entrada {
                Ok(entrada) => entrada,
                Err(error) => {
                    // Solo un fallo de la raíz obliga a abortar: los errores
                    // internos (permisos, enlaces rotos, bucles) se saltan y el
                    // resto del recorrido se aplica igual.
                    if error.depth() == 0 {
                        error_raiz.get_or_insert_with(|| error.to_string());
                    } else {
                        anotar_incidencia(error.to_string());
                    }
                    continue;
                }
            };

            let ruta = entrada.path();
            if !entrada.file_type().is_file() || !es_audio(ruta) {
                continue;
            }
            if !vistas.insert(ruta.to_path_buf()) {
                continue;
            }

            let Ok(metadatos) = entrada.metadata() else {
                anotar_incidencia(format!(
                    "no se pudieron leer los metadatos de {}",
                    ruta.display()
                ));
                continue;
            };

            let huella = HuellaArchivo::de_metadatos(&metadatos);
            let (pista, huella_estable) = leer_estable(ruta, huella);
            pistas.push(pista);
            if let Some(huella) = huella_estable {
                huellas.insert(ruta.to_path_buf(), huella);
            }
        }
    }

    if let Some(error) = error_raiz {
        anotar_incidencia(error);
        return ResultadoEscaneo {
            coleccion: Coleccion::default(),
            huellas: BTreeMap::new(),
            cambios: 0,
            abortado: true,
        };
    }

    let cambios = pistas.len();
    ResultadoEscaneo {
        coleccion: agrupar(pistas),
        huellas,
        cambios,
        abortado: false,
    }
}

/// Escanea solo las diferencias respecto a `previa`.
///
/// Reutiliza las pistas cuyo tamaño y fecha de modificación no cambiaron y solo
/// llama a [`leer_pista`] para las nuevas o modificadas. Las carpetas que ahora
/// no están disponibles conservan sus pistas en lugar de hacerlas desaparecer.
pub fn escanear_incremental(
    carpetas: &[PathBuf],
    previa: &Coleccion,
    huellas_previas: &BTreeMap<PathBuf, HuellaArchivo>,
) -> ResultadoEscaneo {
    let mut ninguno = |_: &Pista| {};
    escanear_incremental_interno(carpetas, previa, huellas_previas, &mut ninguno)
}

/// Como [`escanear_incremental`], avisando de cada pista nueva o modificada en
/// cuanto se lee (para el escaneo progresivo del primer arranque).
pub fn escanear_incremental_con_progreso(
    carpetas: &[PathBuf],
    previa: &Coleccion,
    huellas_previas: &BTreeMap<PathBuf, HuellaArchivo>,
    mut progreso: impl FnMut(&Pista),
) -> ResultadoEscaneo {
    escanear_incremental_interno(carpetas, previa, huellas_previas, &mut progreso)
}

fn escanear_incremental_interno(
    carpetas: &[PathBuf],
    previa: &Coleccion,
    huellas_previas: &BTreeMap<PathBuf, HuellaArchivo>,
    progreso: &mut dyn FnMut(&Pista),
) -> ResultadoEscaneo {
    // Las pistas previas se consultan por referencia (`&Pista`): no se clonan al
    // construir el mapa, solo al reunirlas en la colección nueva. Así un escaneo
    // sin cambios no reserva una copia completa antes de recorrer el disco.
    //
    // shortcut: la colección anterior debe seguir visible mientras dura el
    // escaneo en segundo plano, así que cada pista reutilizada se clona una vez;
    // eliminar esa copia exigiría compartir las pistas con `Arc` entre
    // colecciones.
    let mut previas: HashMap<&Path, &Pista> = HashMap::with_capacity(previa.total_pistas);
    for album in &previa.albums {
        for pista in &album.pistas {
            previas.insert(pista.ruta.as_path(), pista);
        }
    }

    let mut accesibles = Vec::new();
    let mut ausentes = Vec::new();
    for carpeta in carpetas {
        if carpeta.is_dir() {
            accesibles.push(carpeta);
        } else {
            ausentes.push(carpeta);
            anotar_incidencia(format!(
                "carpeta de música no disponible: {}",
                carpeta.display()
            ));
        }
    }

    if accesibles.is_empty() {
        return ResultadoEscaneo {
            coleccion: Coleccion::default(),
            huellas: huellas_previas.clone(),
            cambios: 0,
            abortado: true,
        };
    }

    let mut pistas = Vec::new();
    let mut huellas = BTreeMap::new();
    let mut vistas = HashSet::new();
    let mut error_raiz: Option<String> = None;
    let mut ilegibles: Vec<PathBuf> = Vec::new();
    let mut cambios = 0usize;

    for carpeta in &accesibles {
        for entrada in WalkDir::new(carpeta).follow_links(true) {
            let entrada = match entrada {
                Ok(entrada) => entrada,
                Err(error) => {
                    if error.depth() == 0 {
                        error_raiz.get_or_insert_with(|| error.to_string());
                    } else {
                        if let Some(ruta) = error.path() {
                            ilegibles.push(ruta.to_path_buf());
                        }
                        anotar_incidencia(error.to_string());
                    }
                    continue;
                }
            };

            let ruta = entrada.path();
            if !entrada.file_type().is_file() || !es_audio(ruta) {
                continue;
            }
            if !vistas.insert(ruta.to_path_buf()) {
                continue;
            }

            let Ok(metadatos) = entrada.metadata() else {
                anotar_incidencia(format!(
                    "no se pudieron leer los metadatos de {}",
                    ruta.display()
                ));
                ilegibles.push(ruta.to_path_buf());
                continue;
            };

            let huella = HuellaArchivo::de_metadatos(&metadatos);
            let anterior = previas.remove(ruta);

            let reutilizar = anterior.is_some()
                && huella.modificado_ns.is_some()
                && huellas_previas.get(ruta) == Some(&huella);

            if reutilizar {
                if let Some(pista) = anterior {
                    pistas.push(pista.clone());
                }
                huellas.insert(ruta.to_path_buf(), huella);
            } else {
                let (pista, huella_estable) = leer_estable(ruta, huella);
                // Un archivo que no se puede leer se reintenta en cada escaneo,
                // pero si el resultado no cambió no hay nada que refrescar.
                if anterior != Some(&pista) {
                    cambios += 1;
                }
                progreso(&pista);
                pistas.push(pista);
                if let Some(huella) = huella_estable {
                    huellas.insert(ruta.to_path_buf(), huella);
                }
            }
        }
    }

    if let Some(error) = error_raiz {
        anotar_incidencia(error);
        return ResultadoEscaneo {
            coleccion: Coleccion::default(),
            huellas: huellas_previas.clone(),
            cambios: 0,
            abortado: true,
        };
    }

    // Lo que no apareció en el recorrido: o se borró, o vive en una raíz que
    // ahora mismo no está disponible o en una subcarpeta ilegible, y hay que
    // conservarlo.
    for (ruta, pista) in previas {
        if conservar_no_visitada(ruta, &ausentes, &accesibles, &ilegibles) {
            if let Some(huella) = huellas_previas.get(ruta) {
                huellas.insert(ruta.to_path_buf(), huella.clone());
            }
            pistas.push(pista.clone());
        } else {
            cambios += 1;
        }
    }

    ResultadoEscaneo {
        coleccion: agrupar(pistas),
        huellas,
        cambios,
        abortado: false,
    }
}

/// Indica si una pista que no apareció en el recorrido debe conservarse.
///
/// Se conserva si su raíz está ausente o si el recorrido no pudo entrar en su
/// subcarpeta; en ambos casos no significa que el archivo se haya borrado.
fn conservar_no_visitada(
    ruta: &Path,
    ausentes: &[&PathBuf],
    accesibles: &[&PathBuf],
    ilegibles: &[PathBuf],
) -> bool {
    let en_raiz_ausente = ausentes.iter().any(|carpeta| ruta.starts_with(carpeta));
    let en_raiz_accesible = accesibles.iter().any(|carpeta| ruta.starts_with(carpeta));
    let en_subruta_ilegible = ilegibles.iter().any(|base| ruta.starts_with(base));

    en_subruta_ilegible || (en_raiz_ausente && !en_raiz_accesible)
}

/// Lee la pista y comprueba que el archivo no cambió durante la lectura.
///
/// Si cambió (por ejemplo, una copia en curso), no se guarda huella para que
/// el siguiente escaneo vuelva a leerlo en lugar de quedarse con metadatos a
/// medias.
fn leer_estable(ruta: &Path, huella: HuellaArchivo) -> (Pista, Option<HuellaArchivo>) {
    let (pista, estable) = leer_pista_con_estado(ruta);
    if !estable {
        return (pista, None);
    }

    match HuellaArchivo::leer(ruta) {
        Some(despues) if despues == huella => (pista, Some(despues)),
        _ => (pista, None),
    }
}

fn anotar_incidencia(mensaje: impl AsRef<str>) {
    #[cfg(not(test))]
    crate::utils::diagnostico::anotar(&format!("escaneo: {}", mensaje.as_ref()));

    #[cfg(test)]
    let _ = mensaje.as_ref();
}

/// Reagrupa una lista plana de pistas sin volver a leer el disco.
///
/// Lo usan las ediciones de metadatos y los borrados: reconstruye álbumes,
/// artistas y recuentos como lo haría un escaneo, pero solo con las pistas ya
/// cargadas en memoria.
pub fn agrupar(pistas: Vec<Pista>) -> Coleccion {
    let mut agrupadas: BTreeMap<(String, String), Vec<Pista>> = BTreeMap::new();

    for pista in pistas {
        let clave = (
            pista.album_artista_tag.trim().to_lowercase(),
            pista.album.trim().to_lowercase(),
        );
        agrupadas.entry(clave).or_default().push(pista);
    }

    construir(agrupadas.into_values().collect(), true)
}

/// Agrupa pistas conservando el orden de aparición de cada álbum y sin
/// reordenar el resultado: es la vista parcial del escaneo progresivo.
pub fn agrupar_progresivo(pistas: Vec<Pista>) -> Coleccion {
    let mut agrupadas: HashMap<(String, String), Vec<Pista>> = HashMap::new();
    let mut orden: Vec<(String, String)> = Vec::new();

    for pista in pistas {
        let clave = (
            pista.album_artista_tag.trim().to_lowercase(),
            pista.album.trim().to_lowercase(),
        );
        if !agrupadas.contains_key(&clave) {
            orden.push(clave.clone());
        }
        agrupadas.entry(clave).or_default().push(pista);
    }

    let grupos = orden
        .into_iter()
        .filter_map(|clave| agrupadas.remove(&clave))
        .collect();
    construir(grupos, false)
}

fn construir(grupos: Vec<Vec<Pista>>, ordenar_albumes: bool) -> Coleccion {
    let total_pistas = grupos.iter().map(Vec::len).sum();

    let mut resueltos: Vec<(Album, bool)> = grupos
        .into_iter()
        .map(|mut pistas| {
            // Orden natural del álbum: por número de pista y, en empate, por
            // ruta. La ruta desempata de forma estable para que la carátula
            // elegida no cambie entre un escaneo completo y uno incremental.
            pistas.sort_by(|a, b| {
                a.numero
                    .cmp(&b.numero)
                    .then_with(|| a.ruta.cmp(&b.ruta))
            });

            let titulo = pistas
                .first()
                .map(|p| p.album.trim().to_string())
                .unwrap_or_else(|| "Sin álbum".to_string());
            let (artista, desde_tag) = artista_del_album(&pistas);
            let caratula = pistas.iter().find_map(|p| p.caratula.clone());
            let anio = pistas.iter().find_map(|p| p.anio);
            let generos = generos_del_album(&pistas);
            let agregado = pistas.iter().map(|p| p.agregado).max().unwrap_or(0);

            // El nombre resuelto se escribe en todas las pistas para que la
            // cola y la vista inmersiva compartan la clasificación del álbum.
            for pista in &mut pistas {
                pista.album_artista = artista.clone();
            }

            (
                Album {
                    titulo,
                    artista,
                    caratula,
                    agregado,
                    anio,
                    generos,
                    pistas,
                },
                desde_tag,
            )
        })
        .collect();

    // Álbumes con más canciones primero; empate por título.
    if ordenar_albumes {
        resueltos.sort_by(|(a, _), (b, _)| {
            b.pistas
                .len()
                .cmp(&a.pistas.len())
                .then_with(|| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase()))
        });
    }

    let artistas = consolidar_artistas(&mut resueltos);
    let albums = resueltos.into_iter().map(|(album, _)| album).collect();

    Coleccion {
        albums,
        artistas,
        total_pistas,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::PathBuf;
    use std::time::Duration;

    fn pista(
        titulo: &str,
        artista: &str,
        album: &str,
        album_artista: &str,
        numero: u32,
    ) -> Pista {
        Pista {
            ruta: PathBuf::from(format!("{titulo}.flac")),
            titulo: titulo.to_string(),
            artista: artista.to_string(),
            album: album.to_string(),
            album_artista: album_artista.to_string(),
            album_artista_tag: album_artista.to_string(),
            numero,
            duracion: Duration::ZERO,
            agregado: 0,
            anio: None,
            generos: Vec::new(),
            formato: "FLAC".to_string(),
            tasa: None,
            frecuencia: None,
            caratula: None,
            caratula_grande: None,
            tiene_letra: false,
        }
    }

    fn album(titulo: &str, artista: &str) -> Album {
        Album {
            titulo: titulo.to_string(),
            artista: artista.to_string(),
            caratula: None,
            agregado: 0,
            anio: None,
            generos: Vec::new(),
            pistas: Vec::new(),
        }
    }

    #[test]
    fn usa_album_artist_cuando_existe() {
        let pistas = vec![
            pista("Uno", "Otro", "Álbum", "Artista real", 1),
            pista("Dos", "Tercero", "Álbum", "Artista real", 2),
        ];

        assert_eq!(
            artista_del_album(&pistas),
            ("Artista real".to_string(), true)
        );
    }

    #[test]
    fn infiere_el_artista_desde_las_pistas() {
        let pistas = vec![
            pista("Uno", "Daft Punk", "Álbum", "", 1),
            pista("Dos", "Daft Punk", "Álbum", "", 2),
        ];

        assert_eq!(
            artista_del_album(&pistas),
            ("Daft Punk".to_string(), false)
        );
    }

    #[test]
    fn usa_el_artista_mayoritario() {
        let pistas = vec![
            pista("Uno", "Artista A", "Álbum", "", 1),
            pista("Dos", "Artista B", "Álbum", "", 2),
            pista("Tres", "Artista A", "Álbum", "", 3),
        ];

        assert_eq!(
            artista_del_album(&pistas),
            ("Artista A".to_string(), false)
        );
    }

    #[test]
    fn en_empate_conserva_el_primero() {
        let pistas = vec![
            pista("Uno", "Artista B", "Álbum", "", 1),
            pista("Dos", "Artista A", "Álbum", "", 2),
        ];

        assert_eq!(
            artista_del_album(&pistas),
            ("Artista B".to_string(), false)
        );
    }

    #[test]
    fn sin_artista_queda_desconocido() {
        let pistas = vec![
            pista("Uno", ARTISTA_DESCONOCIDO, "Álbum", "", 1),
            pista("Dos", ARTISTA_DESCONOCIDO, "Álbum", "", 2),
        ];

        assert_eq!(
            artista_del_album(&pistas),
            (ARTISTA_DESCONOCIDO.to_string(), false)
        );
    }

    #[test]
    fn ignora_el_tag_literal_desconocido() {
        let pistas = vec![
            pista("Uno", "Artista real", "Álbum", "Desconocido", 1),
            pista("Dos", "Artista real", "Álbum", "Desconocido", 2),
        ];

        assert_eq!(
            artista_del_album(&pistas),
            ("Artista real".to_string(), false)
        );
    }

    #[test]
    fn consolida_grafias_y_cuenta_albumes() {
        let mut resueltos = vec![
            (album("Uno", "daft punk"), false),
            (album("Dos", "Daft Punk"), true),
            (album("Tres", "Daft Punk"), true),
            (album("Cuatro", ARTISTA_DESCONOCIDO), false),
        ];

        let artistas = consolidar_artistas(&mut resueltos);

        assert_eq!(
            artistas,
            vec![
                ("Daft Punk".to_string(), 3),
                (ARTISTA_DESCONOCIDO.to_string(), 1),
            ]
        );

        assert!(resueltos
            .iter()
            .take(3)
            .all(|(a, _)| a.artista == "Daft Punk"));
    }

    #[test]
    fn desconocido_va_al_final_del_sidebar() {
        let mut resueltos = vec![
            (album("Uno", "Zeta"), false),
            (album("Dos", ARTISTA_DESCONOCIDO), false),
            (album("Tres", "Alfa"), false),
        ];

        let artistas = consolidar_artistas(&mut resueltos);

        assert_eq!(
            artistas,
            vec![
                ("Alfa".to_string(), 1),
                ("Zeta".to_string(), 1),
                (ARTISTA_DESCONOCIDO.to_string(), 1),
            ]
        );
    }

    #[test]
    fn reutilizar_pistas_resueltas_no_parte_el_album() {
        // Así llega una pista del índice (artista resuelto, tag crudo vacío) y
        // así llega una pista nueva del mismo álbum sin `AlbumArtist`.
        let mut resuelta = pista("Uno", "Daft Punk", "Discovery", "", 1);
        resuelta.album_artista = "Daft Punk".to_string();
        let nueva = pista("Dos", "Daft Punk", "Discovery", "", 2);

        let coleccion = agrupar(vec![resuelta, nueva]);

        assert_eq!(coleccion.albums.len(), 1);
        assert_eq!(coleccion.albums[0].artista, "Daft Punk");
        assert_eq!(coleccion.total_pistas, 2);
    }

    #[test]
    fn el_escaneo_incremental_detecta_altas_y_bajas() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).expect("crea la carpeta temporal");
        escribir_flac_sin_audio(&carpeta.join("uno.flac"));
        escribir_flac_sin_audio(&carpeta.join("dos.flac"));

        let primero = escanear_incremental(
            std::slice::from_ref(&carpeta),
            &Coleccion::default(),
            &BTreeMap::new(),
        );
        assert!(!primero.abortado);
        assert_eq!(primero.coleccion.total_pistas, 2);
        assert_eq!(primero.huellas.len(), 2);
        assert_eq!(primero.cambios, 2);

        // Sin tocar nada, todo se reutiliza y no hay cambios.
        let segundo = escanear_incremental(
            std::slice::from_ref(&carpeta),
            &primero.coleccion,
            &primero.huellas,
        );
        assert!(!segundo.abortado);
        assert_eq!(segundo.coleccion.total_pistas, 2);
        assert_eq!(segundo.cambios, 0);

        escribir_flac_sin_audio(&carpeta.join("tres.flac"));
        let tercero = escanear_incremental(
            std::slice::from_ref(&carpeta),
            &segundo.coleccion,
            &segundo.huellas,
        );
        assert_eq!(tercero.coleccion.total_pistas, 3);
        assert_eq!(tercero.cambios, 1);

        std::fs::remove_file(carpeta.join("dos.flac")).expect("borra dos.flac");
        let cuarto = escanear_incremental(
            std::slice::from_ref(&carpeta),
            &tercero.coleccion,
            &tercero.huellas,
        );
        assert_eq!(cuarto.coleccion.total_pistas, 2);
        assert_eq!(cuarto.cambios, 1);

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn una_raiz_ausente_no_borra_la_coleccion() {
        let previa = agrupar(vec![pista("Uno", "Daft Punk", "Discovery", "", 1)]);
        let ausente = carpeta_temporal().join("no-existe");

        let resultado = escanear_incremental(
            std::slice::from_ref(&ausente),
            &previa,
            &BTreeMap::new(),
        );

        assert!(resultado.abortado);
    }

    #[test]
    fn conserva_las_pistas_de_una_subruta_ilegible() {
        let raiz = PathBuf::from("musica");
        let accesibles = vec![&raiz];
        let ausentes: Vec<&PathBuf> = Vec::new();
        let ilegibles = vec![raiz.join("bloqueada")];

        let dentro = raiz.join("bloqueada").join("tema.flac");
        let fuera = raiz.join("otro").join("tema.flac");

        assert!(conservar_no_visitada(
            &dentro,
            &ausentes,
            &accesibles,
            &ilegibles
        ));
        assert!(!conservar_no_visitada(
            &fuera,
            &ausentes,
            &accesibles,
            &ilegibles
        ));
    }

    #[test]
    fn las_carpetas_solapadas_no_duplican_pistas() {
        let raiz = carpeta_temporal();
        let sub = raiz.join("sub");
        std::fs::create_dir_all(&sub).expect("crea la subcarpeta");
        std::fs::write(sub.join("uno.mp3"), b"x").expect("escribe uno.mp3");

        let resultado = escanear(&[raiz.clone(), sub]);

        assert!(!resultado.abortado);
        assert_eq!(resultado.coleccion.total_pistas, 1);

        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn el_escaneo_progresivo_avisa_de_cada_pista_nueva() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).expect("crea la carpeta temporal");
        escribir_flac_sin_audio(&carpeta.join("uno.flac"));
        escribir_flac_sin_audio(&carpeta.join("dos.flac"));

        let mut avisadas = Vec::new();
        let resultado = escanear_incremental_con_progreso(
            std::slice::from_ref(&carpeta),
            &Coleccion::default(),
            &BTreeMap::new(),
            |pista| avisadas.push(pista.ruta.clone()),
        );

        assert!(!resultado.abortado);
        assert_eq!(avisadas.len(), 2);
        assert_eq!(resultado.coleccion.total_pistas, 2);
        assert_eq!(
            avisadas.iter().cloned().collect::<HashSet<_>>(),
            resultado.huellas.keys().cloned().collect::<HashSet<_>>()
        );

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn agrupar_progresivo_conserva_el_orden_de_aparicion() {
        let coleccion = agrupar_progresivo(vec![
            pista("Uno", "Zeta", "Primero", "", 1),
            pista("Dos", "Alfa", "Segundo", "", 1),
            pista("Tres", "Zeta", "Primero", "", 2),
        ]);

        let titulos: Vec<&str> = coleccion
            .albums
            .iter()
            .map(|album| album.titulo.as_str())
            .collect();
        assert_eq!(titulos, vec!["Primero", "Segundo"]);
        assert_eq!(coleccion.albums[0].pistas.len(), 2);
        assert_eq!(coleccion.total_pistas, 3);
    }

    /// FLAC mínimo (solo STREAMINFO, sin audio): `lofty` lo lee sin error, a
    /// diferencia de un archivo con bytes basura.
    fn escribir_flac_sin_audio(ruta: &Path) {
        let mut datos = Vec::new();
        datos.extend_from_slice(b"fLaC");

        let mut stream_info = Vec::new();
        stream_info.extend_from_slice(&4096u16.to_be_bytes());
        stream_info.extend_from_slice(&4096u16.to_be_bytes());
        stream_info.extend_from_slice(&[0, 0, 0]);
        stream_info.extend_from_slice(&[0, 0, 0]);
        // 44100 Hz, mono, 8 bits, 0 muestras.
        let packed = (44_100u64 << 44) | (7u64 << 36);
        stream_info.extend_from_slice(&packed.to_be_bytes());
        stream_info.extend_from_slice(&[0u8; 16]);
        assert_eq!(stream_info.len(), 34);

        datos.push(0x80); // último bloque, tipo STREAMINFO (0)
        datos.extend_from_slice(&(stream_info.len() as u32).to_be_bytes()[1..]);
        datos.extend_from_slice(&stream_info);

        std::fs::write(ruta, &datos).expect("escribe el FLAC de prueba");
    }

    fn carpeta_temporal() -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};

        static CONTADOR: AtomicU64 = AtomicU64::new(0);
        let secuencia = CONTADOR.fetch_add(1, Ordering::Relaxed);
        let ahora = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("reloj después de 1970")
            .as_nanos();

        std::env::temp_dir().join(format!(
            "retroly-escaner-{}-{ahora}-{secuencia}",
            std::process::id()
        ))
    }
}
