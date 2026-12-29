//! Extracción de metadatos (lofty) y carátulas.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use anyhow::Context;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{ItemKey, Tag};

/// Qué hacer con la imagen incrustada del archivo al guardar los metadatos.
///
/// Es un cambio de tres estados porque el modal distingue «no la toqué» de
/// «quítala»: con un `Option` ambos casos serían `None`.
pub enum CambioCaratula {
    /// Conservar la que ya tenía el archivo.
    SinCambios,
    /// Sustituirla por este JPEG.
    Poner(Vec<u8>),
    /// Borrar todas las imágenes incrustadas.
    Quitar,
}

/// Metadatos básicos editables desde el menú contextual de una pista.
pub struct MetadatosEditados {
    pub titulo: String,
    pub artista: String,
    pub album: String,
    pub album_artista: String,
    pub numero: u32,
    pub anio: Option<u32>,
    pub caratula: CambioCaratula,
}

/// Metadatos que comparten todas las pistas de un álbum.
///
/// Se escriben en cada archivo sin tocar el título, el número de pista ni la
/// duración: la edición es masiva, no reescribe la identidad de cada pista.
pub struct MetadatosAlbum {
    pub album: String,
    pub album_artista: String,
    /// Artista de la pista. `None` deja el tag como estaba: un disco con
    /// varios artistas no debe aplanarse al de la primera pista.
    pub artista: Option<String>,
    pub generos: Vec<String>,
    pub anio: Option<u32>,
    pub caratula: CambioCaratula,
}

/// Carátula incrustada tal cual, con su tipo, para copiarla entre archivos.
pub struct CaratulaIncrustada {
    pub bytes: Vec<u8>,
    pub mime: Option<MimeType>,
}

/// Metadatos que se copian al fusionar un álbum en otro.
///
/// Solo se tocan el nombre del álbum, el artista del álbum y, si el usuario
/// eligió una carátula, la imagen incrustada. El título, el número de pista, el
/// artista de cada pista, el año y los géneros se conservan: son datos propios
/// de cada canción.
pub struct MetadatosFusion {
    pub album: String,
    pub album_artista: String,
    pub caratula: Option<CaratulaIncrustada>,
}

use crate::coleccion::models::Pista;

/// Lado del thumbnail que usa la cuadrícula (`Pista::caratula`).
///
/// 192 px en RGBA8 ocupan ~0,14 MB en memoria: se pueden tener cientos
/// decodificados sin salir del presupuesto.
pub const LADO_THUMB: u32 = 192;
/// Lado de la carátula grande de la vista inmersiva (`Pista::caratula_grande`).
///
/// 480 px en RGBA8 ocupan ~0,88 MB; solo se mantiene una en memoria.
pub const LADO_GRANDE: u32 = 480;

/// Lado máximo de la imagen que el usuario elige como carátula.
pub const LADO_ENTRADA_MAX: u32 = 2000;
/// Lado de la carátula que se guarda en el archivo o en la lista.
pub const LADO_CARATULA_GUARDADA: u32 = 1000;
/// Calidad del JPEG que se incrusta: buena para una portada y archivos ligeros.
const CALIDAD_JPEG: u8 = 85;

/// Rutas de caché generadas a partir de una carátula incrustada.
struct Caratulas {
    thumb: PathBuf,
    grande: PathBuf,
}

/// Lee los metadatos de una pista, con fallbacks razonables al nombre de archivo/carpeta.
///
/// `Pista::album_artista_tag` guarda el tag `AlbumArtist` tal cual viene del
/// archivo (o vacío si falta); `Pista::album_artista` queda vacío cuando no
/// hay tag y el escáner lo resuelve después con el artista mayoritario del
/// álbum.
pub fn leer_pista(ruta: &Path) -> Pista {
    leer_pista_con_estado(ruta).0
}

/// Como [`leer_pista`], pero indica si la lectura es estable para cachear.
///
/// Un fallo de `lofty` puede ser transitorio (archivo bloqueado, unidad que no
/// responde): el escáner no guarda la huella y así reintenta en el siguiente
/// escaneo. Solo una lectura correcta se cachea.
pub fn leer_pista_con_estado(ruta: &Path) -> (Pista, bool) {
    leer_pista_con_agregado(ruta, fecha_agregado(ruta))
}

/// Como [`leer_pista_con_estado`], reutilizando la fecha de agregado ya leída
/// de los metadatos del archivo para no consultar el disco otra vez.
pub fn leer_pista_con_agregado(ruta: &Path, agregado: u64) -> (Pista, bool) {
    let nombre = ruta
        .file_stem()
        .map(|s| s.to_string_lossy().trim().to_string())
        .unwrap_or_default();

    let carpeta = ruta
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().trim().to_string())
        .unwrap_or_default();

    let formato = ruta
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_uppercase())
        .unwrap_or_else(|| "AUDIO".to_string());

    let mut pista = Pista {
        ruta: ruta.to_path_buf(),
        titulo: nombre,
        album: carpeta,
        artista: "Desconocido".to_string(),
        album_artista: String::new(),
        album_artista_tag: String::new(),
        numero: 0,
        duracion: Duration::ZERO,
        agregado,
        anio: None,
        generos: Vec::new(),
        formato,
        tasa: None,
        frecuencia: None,
        caratula: None,
        caratula_grande: None,
        tiene_letra: false,
    };

    let archivo = match lofty::read_from_path(ruta) {
        Ok(archivo) => archivo,
        // Cualquier fallo se reintenta en el siguiente escaneo.
        Err(_) => return (pista, false),
    };

    let propiedades = archivo.properties();
    pista.duracion = propiedades.duration();
    pista.tasa = propiedades
        .audio_bitrate()
        .filter(|kbps| *kbps > 0)
        .or_else(|| propiedades.overall_bitrate().filter(|kbps| *kbps > 0));
    pista.frecuencia = propiedades.sample_rate().filter(|hz| *hz > 0);

    if let Some(tag) = archivo.primary_tag() {
        if let Some(v) = tag.get_string(ItemKey::TrackTitle) {
            let v = v.trim();
            if !v.is_empty() {
                pista.titulo = v.to_string();
            }
        }
        if let Some(v) = tag.get_string(ItemKey::TrackArtist) {
            let v = v.trim();
            if !v.is_empty() {
                pista.artista = v.to_string();
            }
        }
        if let Some(v) = tag.get_string(ItemKey::AlbumTitle) {
            let v = v.trim();
            if !v.is_empty() {
                pista.album = v.to_string();
            }
        }
        if let Some(v) = tag.get_string(ItemKey::AlbumArtist) {
            let v = v.trim();
            if !v.is_empty() {
                pista.album_artista_tag = v.to_string();
                pista.album_artista = v.to_string();
            }
        }
        if let Some(v) = tag.get_string(ItemKey::TrackNumber) {
            pista.numero = v.trim().parse().unwrap_or(0);
        }

        // El año puede venir como `Year` o dentro de una fecha completa.
        for clave in [ItemKey::Year, ItemKey::RecordingDate] {
            if let Some(v) = tag.get_string(clave) {
                if let Some(anio) = parsear_anio(v) {
                    pista.anio = Some(anio);
                    break;
                }
            }
        }

        pista.tiene_letra = tiene_letra_en_tag(tag);
        pista.generos = generos_en_tag(tag);

        if let Some(caratulas) = tag.pictures().first().and_then(guardar_caratula) {
            pista.caratula = Some(caratulas.thumb);
            pista.caratula_grande = Some(caratulas.grande);
        }
    }

    (pista, true)
}

/// Propiedades técnicas que solo se leen al abrir la información de la pista.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PropiedadesAudio {
    pub profundidad_bits: Option<u8>,
    pub canales: Option<u8>,
    pub tamano_bytes: Option<u64>,
}

/// Lee las propiedades técnicas del archivo bajo demanda (cabecera y tamaño).
pub fn leer_propiedades_audio(ruta: &Path) -> PropiedadesAudio {
    let mut propiedades = PropiedadesAudio {
        tamano_bytes: std::fs::metadata(ruta).ok().map(|metadatos| metadatos.len()),
        ..PropiedadesAudio::default()
    };
    if let Ok(archivo) = lofty::read_from_path(ruta) {
        let datos = archivo.properties();
        propiedades.profundidad_bits = datos.bit_depth().filter(|bits| *bits > 0);
        propiedades.canales = datos.channels().filter(|canales| *canales > 0);
    }
    propiedades
}

/// Fecha de creación del archivo en segundos Unix a partir de sus metadatos.
///
/// Se prefiere la fecha de creación (es lo más parecido a «cuándo se añadió»)
/// y se cae a la de modificación en los sistemas que no la exponen.
pub fn agregado_de_metadatos(metadatos: &std::fs::Metadata) -> u64 {
    metadatos
        .created()
        .or_else(|_| metadatos.modified())
        .ok()
        .and_then(|fecha| fecha.duration_since(UNIX_EPOCH).ok())
        .map(|transcurrido| transcurrido.as_secs())
        .unwrap_or(0)
}

/// Fecha de creación del archivo en segundos Unix.
fn fecha_agregado(ruta: &Path) -> u64 {
    std::fs::metadata(ruta)
        .map(|metadatos| agregado_de_metadatos(&metadatos))
        .unwrap_or(0)
}

/// Lee la letra incrustada en los tags de una pista.
///
/// Va aparte de [`leer_pista`] a propósito: el texto completo puede ser largo
/// y solo se necesita al abrir el lector de letras.
pub fn leer_letra(ruta: &Path) -> Option<String> {
    let archivo = lofty::read_from_path(ruta).ok()?;
    letra_en_tag(archivo.primary_tag()?)
}

/// Claves de los formatos soportados: `LYRICS`/`\u{a9}lyr` y `USLT`.
const CLAVES_LETRA: [ItemKey; 2] = [ItemKey::Lyrics, ItemKey::UnsyncLyrics];

/// Extrae la letra de un tag probando las dos claves de los formatos
/// soportados: `LYRICS`/`\u{a9}lyr` y `USLT`.
fn letra_en_tag(tag: &Tag) -> Option<String> {
    CLAVES_LETRA
        .into_iter()
        .find_map(|clave| tag.get_string(clave))
        .map(str::trim)
        .filter(|letra| !letra.is_empty())
        .map(str::to_string)
}

/// Comprueba si hay letra sin copiar el texto completo.
fn tiene_letra_en_tag(tag: &Tag) -> bool {
    CLAVES_LETRA
        .into_iter()
        .any(|clave| tag.get_string(clave).is_some_and(|letra| !letra.trim().is_empty()))
}

/// Géneros del tag, sin repetir y en el orden en que aparecen.
///
/// Un formato puede traerlos en varias entradas (`GENRE` de Vorbis, `TCON` de
/// ID3v2.4) o separados por `;` o por el nulo de ID3 dentro de una sola. No se
/// parte por `/`: hay géneros que lo llevan en el nombre (`R&B/Soul`).
fn generos_en_tag(tag: &Tag) -> Vec<String> {
    generos_unicos(tag.get_strings(ItemKey::Genre), &[';', '\0'])
}

fn generos_unicos<'a>(
    valores: impl Iterator<Item = &'a str>,
    separadores: &[char],
) -> Vec<String> {
    let mut generos: Vec<String> = Vec::new();

    for valor in valores {
        for genero in valor.split(separadores) {
            let genero = genero.trim();
            if !genero.is_empty()
                && !generos
                    .iter()
                    .any(|previo| previo.eq_ignore_ascii_case(genero))
            {
                generos.push(genero.to_string());
            }
        }
    }

    generos
}

/// Parte el texto de un campo de géneros en valores sin repetir.
///
/// Acepta el separador con el que la interfaz los muestra (`·`) y el que usan
/// los tags (`;`).
pub fn generos_desde_texto(texto: &str) -> Vec<String> {
    generos_unicos(std::iter::once(texto), &['·', ';'])
}

/// Escribe los metadatos editables en el archivo de audio.
///
/// Si el archivo no tenía tag primario se crea uno del tipo que soporta su
/// formato. Los campos vacíos eliminan la clave para que `leer_pista` vuelva a
/// su respaldo (nombre de archivo o carpeta).
pub fn escribir_metadatos(ruta: &Path, datos: &MetadatosEditados) -> anyhow::Result<()> {
    let mut archivo = lofty::read_from_path(ruta)?;
    let tipo = archivo.primary_tag_type();

    if archivo.primary_tag_mut().is_none() {
        archivo.insert_tag(Tag::new(tipo));
    }

    let tag = archivo
        .primary_tag_mut()
        .ok_or_else(|| anyhow::anyhow!("el formato no admite tags editables"))?;

    escribir_texto(tag, ItemKey::TrackTitle, &datos.titulo);
    escribir_texto(tag, ItemKey::TrackArtist, &datos.artista);
    escribir_texto(tag, ItemKey::AlbumTitle, &datos.album);
    escribir_texto(tag, ItemKey::AlbumArtist, &datos.album_artista);

    if datos.numero > 0 {
        tag.insert_text(ItemKey::TrackNumber, datos.numero.to_string());
    } else {
        tag.remove_key(ItemKey::TrackNumber);
    }

    // El año puede vivir en `Year` o dentro de `RecordingDate`: se limpian
    // ambos antes de escribir el valor nuevo.
    tag.remove_key(ItemKey::Year);
    tag.remove_key(ItemKey::RecordingDate);
    if let Some(anio) = datos.anio {
        tag.insert_text(ItemKey::Year, anio.to_string());
    }

    escribir_caratula(tag, &datos.caratula);

    guardar_tag(archivo, ruta)
}

/// Escribe en un archivo los metadatos compartidos de su álbum.
pub fn escribir_metadatos_album(ruta: &Path, datos: &MetadatosAlbum) -> anyhow::Result<()> {
    let mut archivo = lofty::read_from_path(ruta)?;
    let tipo = archivo.primary_tag_type();

    if archivo.primary_tag_mut().is_none() {
        archivo.insert_tag(Tag::new(tipo));
    }

    let tag = archivo
        .primary_tag_mut()
        .ok_or_else(|| anyhow::anyhow!("el formato no admite tags editables"))?;

    escribir_texto(tag, ItemKey::AlbumTitle, &datos.album);
    escribir_texto(tag, ItemKey::AlbumArtist, &datos.album_artista);
    if let Some(artista) = &datos.artista {
        escribir_texto(tag, ItemKey::TrackArtist, artista);
    }

    // Un solo valor separado por `;`: `generos_en_tag` ya lo vuelve a partir y
    // es válido en todos los formatos (varias entradas de `Genre` no lo son).
    let generos = datos
        .generos
        .iter()
        .map(|genero| genero.trim())
        .filter(|genero| !genero.is_empty())
        .collect::<Vec<_>>()
        .join("; ");
    escribir_texto(tag, ItemKey::Genre, &generos);

    // El año puede vivir en `Year` o dentro de `RecordingDate`: se limpian
    // ambos antes de escribir el valor nuevo.
    tag.remove_key(ItemKey::Year);
    tag.remove_key(ItemKey::RecordingDate);
    if let Some(anio) = datos.anio {
        tag.insert_text(ItemKey::Year, anio.to_string());
    }

    escribir_caratula(tag, &datos.caratula);

    guardar_tag(archivo, ruta)
}

/// Sustituye la primera imagen del tag por `imagen`, o la añade si no había.
fn poner_imagen(tag: &mut Tag, imagen: Picture) {
    if tag.pictures().is_empty() {
        tag.push_picture(imagen);
    } else {
        tag.set_picture(0, imagen);
    }
}

/// Indica si la primera imagen del tag ya es la carátula indicada.
fn tiene_caratula(tag: &Tag, caratula: &CaratulaIncrustada) -> bool {
    tag.pictures()
        .first()
        .is_some_and(|imagen| imagen.data() == caratula.bytes.as_slice())
}

/// Construye la imagen de cover con los bytes y el tipo guardados.
fn imagen_de_caratula(caratula: &CaratulaIncrustada) -> Picture {
    Picture::unchecked(caratula.bytes.clone())
        .pic_type(PictureType::CoverFront)
        .mime_type(caratula.mime.clone().unwrap_or(MimeType::Jpeg))
        .build()
}

/// Aplica sobre un tag los datos que integran una pista en el álbum destino.
fn aplicar_metadatos_fusion(tag: &mut Tag, datos: &MetadatosFusion) {
    escribir_texto(tag, ItemKey::AlbumTitle, &datos.album);
    escribir_texto(tag, ItemKey::AlbumArtist, &datos.album_artista);
    if let Some(caratula) = &datos.caratula {
        poner_imagen(tag, imagen_de_caratula(caratula));
    }
}

/// Lee la primera carátula incrustada de las rutas indicadas, tal cual.
///
/// Recorre las pistas hasta encontrar una con imagen. Sirve para copiar la
/// portada del álbum elegido en todas las pistas sin recomprimirla.
pub fn leer_caratula(rutas: &[PathBuf]) -> Option<CaratulaIncrustada> {
    for ruta in rutas {
        let Ok(archivo) = lofty::read_from_path(ruta) else {
            continue;
        };
        let Some(imagen) = archivo
            .primary_tag()
            .and_then(|tag| tag.pictures().first())
        else {
            continue;
        };
        return Some(CaratulaIncrustada {
            bytes: imagen.data().to_vec(),
            mime: imagen.mime_type().cloned(),
        });
    }
    None
}

/// Escribe en un archivo los datos que lo integran en el álbum destino.
///
/// No toca la identidad de la pista (título, número, artista, año, géneros):
/// solo reasigna el álbum y su artista, y pone la carátula elegida si la hay.
pub fn escribir_metadatos_fusion(
    ruta: &Path,
    datos: &MetadatosFusion,
) -> anyhow::Result<()> {
    let mut archivo = lofty::read_from_path(ruta)?;
    let tipo = archivo.primary_tag_type();

    if archivo.primary_tag_mut().is_none() {
        archivo.insert_tag(Tag::new(tipo));
    }

    let tag = archivo
        .primary_tag_mut()
        .ok_or_else(|| anyhow::anyhow!("el formato no admite tags editables"))?;

    aplicar_metadatos_fusion(tag, datos);

    guardar_tag(archivo, ruta)
}

/// Escribe en una pista del álbum destino su `AlbumArtist` (si hace falta) y/o
/// la carátula elegida. Devuelve si el archivo cambió: si ya tenía todo lo
/// pedido no se reescribe.
pub fn escribir_metadatos_fusion_destino(
    ruta: &Path,
    album_artista: Option<&str>,
    caratula: Option<&CaratulaIncrustada>,
) -> anyhow::Result<bool> {
    if album_artista.is_none() && caratula.is_none() {
        return Ok(false);
    }

    let mut archivo = lofty::read_from_path(ruta)?;
    let tipo = archivo.primary_tag_type();

    if archivo.primary_tag_mut().is_none() {
        archivo.insert_tag(Tag::new(tipo));
    }

    let tag = archivo
        .primary_tag_mut()
        .ok_or_else(|| anyhow::anyhow!("el formato no admite tags editables"))?;

    let mut cambio = false;
    if let Some(artista) = album_artista {
        if tag.get_string(ItemKey::AlbumArtist) != Some(artista) {
            escribir_texto(tag, ItemKey::AlbumArtist, artista);
            cambio = true;
        }
    }
    if let Some(caratula) = caratula {
        if !tiene_caratula(tag, caratula) {
            poner_imagen(tag, imagen_de_caratula(caratula));
            cambio = true;
        }
    }

    if !cambio {
        return Ok(false);
    }
    guardar_tag(archivo, ruta)?;
    Ok(true)
}

/// Por qué no se pudo preparar una carátula elegida por el usuario.
#[derive(Debug, thiserror::Error)]
pub enum ErrorCaratula {
    /// La imagen supera el lado máximo aceptado.
    #[error("la imagen mide {ancho}×{alto} px y el máximo es {LADO_ENTRADA_MAX}")]
    DemasiadoGrande { ancho: u32, alto: u32 },
    /// No se pudo abrir, identificar ni recomprimir el archivo.
    #[error("no se pudo leer la imagen")]
    Ilegible,
    /// No hay carpeta de caché donde dejar el borrador.
    #[error("no hay carpeta para el borrador")]
    SinCarpeta,
    /// El borrador no se pudo escribir.
    #[error("no se pudo guardar el borrador: {0}")]
    Guardado(#[from] std::io::Error),
}

/// Prepara la imagen elegida y deja un borrador JPEG cuadrado en la caché.
///
/// La imagen se recorta al centro en cuadrado, se reduce a
/// [`LADO_CARATULA_GUARDADA`] (sin ampliarla si ya era menor) y se recomprime.
/// El borrador no toca el archivo del usuario: solo se aplica al guardar, y
/// [`descartar_borrador`] lo borra si el modal se cierra sin guardar.
pub fn preparar_caratula(origen: &Path) -> Result<PathBuf, ErrorCaratula> {
    let carpeta = crate::utils::persistencia::carpeta_caratulas()
        .map(|base| base.join("borradores"))
        .ok_or(ErrorCaratula::SinCarpeta)?;
    preparar_caratula_en(&carpeta, origen)
}

/// Como [`preparar_caratula`], con la carpeta del borrador explícita.
fn preparar_caratula_en(carpeta: &Path, origen: &Path) -> Result<PathBuf, ErrorCaratula> {
    let (ancho, alto) = image::ImageReader::open(origen)
        .and_then(|lector| lector.with_guessed_format())
        .map_err(|_| ErrorCaratula::Ilegible)?
        .into_dimensions()
        .map_err(|_| ErrorCaratula::Ilegible)?;

    // Se mira el tamaño antes de decodificar: un PNG de 10000 px no cabe en
    // memoria y no hay razón para intentarlo.
    if ancho > LADO_ENTRADA_MAX || alto > LADO_ENTRADA_MAX {
        return Err(ErrorCaratula::DemasiadoGrande { ancho, alto });
    }

    let lector = image::ImageReader::open(origen)
        .and_then(|lector| lector.with_guessed_format())
        .map_err(|_| ErrorCaratula::Ilegible)?;
    let imagen = lector.decode().map_err(|_| ErrorCaratula::Ilegible)?;

    // Se recorta con las medidas ya decodificadas: si el archivo cambió entre
    // la comprobación de tamaño y la lectura, `crop_imm` no se sale del lienzo.
    let (ancho, alto) = (imagen.width(), imagen.height());
    let lado = ancho.min(alto).max(1);
    let centrada = imagen.crop_imm((ancho - lado) / 2, (alto - lado) / 2, lado, lado);
    let cuadrada = if lado > LADO_CARATULA_GUARDADA {
        centrada.resize(
            LADO_CARATULA_GUARDADA,
            LADO_CARATULA_GUARDADA,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        centrada
    };

    let mut jpg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, CALIDAD_JPEG)
        .encode_image(&cuadrada.to_rgb8())
        .map_err(|_| ErrorCaratula::Ilegible)?;

    std::fs::create_dir_all(carpeta).map_err(ErrorCaratula::Guardado)?;
    let destino = carpeta.join(format!("{}.jpg", hash_de(&jpg)));
    escribir_atomico(&destino, &jpg)?;
    Ok(destino)
}

/// Borra el borrador de una carátula. No falla si ya no está.
pub fn descartar_borrador(ruta: &Path) {
    let _ = std::fs::remove_file(ruta);
}

/// Convierte el borrador del modal en el cambio que se aplica al guardar.
///
/// `Some(Some(ruta))` pone esa imagen, `Some(None)` quita la que hubiera y
/// `None` no toca el archivo.
pub fn cambio_caratula(borrador: Option<Option<PathBuf>>) -> anyhow::Result<CambioCaratula> {
    Ok(match borrador {
        Some(Some(ruta)) => {
            let jpg = std::fs::read(&ruta)
                .with_context(|| format!("no se pudo leer {}", ruta.display()))?;
            CambioCaratula::Poner(jpg)
        }
        Some(None) => CambioCaratula::Quitar,
        None => CambioCaratula::SinCambios,
    })
}

/// Aplica el cambio de carátula al tag del archivo.
fn escribir_caratula(tag: &mut Tag, cambio: &CambioCaratula) {
    match cambio {
        CambioCaratula::SinCambios => {}
        CambioCaratula::Poner(jpg) => {
            let imagen = Picture::unchecked(jpg.clone())
                .pic_type(PictureType::CoverFront)
                .mime_type(MimeType::Jpeg)
                .build();
            // La app pinta la primera imagen del tag: se sustituye esa para no
            // dejar la vieja delante de la nueva.
            if tag.pictures().is_empty() {
                tag.push_picture(imagen);
            } else {
                tag.set_picture(0, imagen);
            }
        }
        // Quitar la primera no basta: la app pintaría la siguiente. Se vacían
        // todas las imágenes del archivo.
        CambioCaratula::Quitar => {
            while !tag.pictures().is_empty() {
                tag.remove_picture(0);
            }
        }
    }
}

/// Nombre de archivo determinista a partir del contenido.
fn hash_de(bytes: &[u8]) -> String {
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    format!("{:x}", hash.finish())
}

/// Escribe bytes con temporal y renombrado, como [`guardar_imagen`].
fn escribir_atomico(destino: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static TEMPORAL: AtomicU64 = AtomicU64::new(0);

    let secuencia = TEMPORAL.fetch_add(1, Ordering::Relaxed);
    let temporal = destino.with_file_name(format!(
        "{}.{secuencia}.tmp.jpg",
        destino
            .file_stem()
            .map(|nombre| nombre.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));

    std::fs::write(&temporal, bytes)?;
    if let Err(error) = std::fs::rename(&temporal, destino) {
        let _ = std::fs::remove_file(&temporal);
        return Err(error);
    }

    Ok(())
}

/// Reemplaza el archivo por una copia con los tags ya escritos.
///
/// `save_to_path` abre el destino en lectura/escritura y reescribe en sitio: se
/// guarda en una copia temporal y solo se reemplaza el original al final, para
/// no truncarlo si el proceso muere a mitad.
fn guardar_tag(archivo: TaggedFile, ruta: &Path) -> anyhow::Result<()> {
    let mut nombre_temporal = ruta
        .file_name()
        .map(|nombre| nombre.to_os_string())
        .unwrap_or_default();
    nombre_temporal.push(".tmp");
    let temporal = ruta.with_file_name(nombre_temporal);

    std::fs::copy(ruta, &temporal).with_context(|| {
        format!(
            "no se pudo copiar {} a {}",
            ruta.display(),
            temporal.display()
        )
    })?;

    if let Err(error) = archivo.save_to_path(&temporal, WriteOptions::default()) {
        let _ = std::fs::remove_file(&temporal);
        return Err(error.into());
    }

    if let Err(error) = std::fs::rename(&temporal, ruta) {
        let _ = std::fs::remove_file(&temporal);
        return Err(error)
            .with_context(|| format!("no se pudo reemplazar {}", ruta.display()));
    }

    Ok(())
}

fn escribir_texto(tag: &mut Tag, clave: ItemKey, valor: &str) {
    let valor = valor.trim();
    if valor.is_empty() {
        tag.remove_key(clave);
    } else {
        tag.insert_text(clave, valor.to_string());
    }
}

/// Extrae los primeros cuatro dígitos consecutivos de un tag de fecha.
fn parsear_anio(valor: &str) -> Option<u32> {
    valor.as_bytes().windows(4).find_map(|ventana| {
        if ventana.iter().all(u8::is_ascii_digit) {
            let anio = std::str::from_utf8(ventana).ok()?.parse::<u32>().ok()?;
            (1000..=2999).contains(&anio).then_some(anio)
        } else {
            None
        }
    })
}

/// Genera, una sola vez por contenido, el thumbnail y la versión grande.
///
/// Devuelve `None` si la imagen no se puede decodificar o guardar: así nunca
/// acaba en la caché (ni en memoria) un original de varios MB, que es lo que
/// inflaba el consumo de la cuadrícula.
fn guardar_caratula(imagen: &Picture) -> Option<Caratulas> {
    let extension = imagen.mime_type().and_then(|m| m.ext()).unwrap_or("jpg");

    let bytes = imagen.data();

    // Nombre determinista a partir del contenido, para reutilizar la caché.
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    let base = format!("{:x}", hash.finish());

    let directorio = crate::utils::persistencia::carpeta_caratulas()?;
    std::fs::create_dir_all(&directorio).ok()?;

    let thumb = directorio.join(format!("{base}_t.{extension}"));
    let grande = directorio.join(format!("{base}_g.{extension}"));

    if !thumb.exists() || !grande.exists() {
        let original = image::load_from_memory(bytes).ok()?;

        if !thumb.exists() {
            guardar_imagen(&original.thumbnail(LADO_THUMB, LADO_THUMB), &thumb, extension)?;
        }

        if !grande.exists() {
            guardar_imagen(
                &original.thumbnail(LADO_GRANDE, LADO_GRANDE),
                &grande,
                extension,
            )?;
        }
    }

    Some(Caratulas { thumb, grande })
}

/// Guarda una imagen de forma atómica: escribe en un temporal con la misma
/// extensión (para que `image` deduzca el formato) y renombra al final.
fn guardar_imagen(imagen: &image::DynamicImage, destino: &Path, extension: &str) -> Option<()> {
    static TEMPORAL: AtomicU64 = AtomicU64::new(0);

    // El sufijo evita que dos escaneos concurrentes escriban el mismo temporal
    // (la base depende solo del contenido de la carátula).
    let secuencia = TEMPORAL.fetch_add(1, Ordering::Relaxed);
    let temporal = destino.with_file_name(format!(
        "{}.{secuencia}.tmp.{extension}",
        destino.file_stem()?.to_string_lossy()
    ));

    imagen.save(&temporal).ok()?;

    if std::fs::rename(&temporal, destino).is_err() {
        let _ = std::fs::remove_file(&temporal);
        // Otro escaneo pudo ganar la carrera y dejar ya el archivo final.
        if !destino.exists() {
            return None;
        }
    }

    Some(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::SystemTime;

    fn carpeta_temporal() -> PathBuf {
        let unico = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("retroly-caratula-{unico}"))
    }

    /// FLAC mínimo (solo STREAMINFO, sin audio): basta para que lofty lea y
    /// reescriba los tags.
    fn escribir_flac_minimo(ruta: &Path) {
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

        std::fs::write(ruta, &datos).unwrap();
    }

    #[test]
    fn una_lectura_fallida_no_se_cachea() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).unwrap();

        // No se pudo abrir: el escaneo debe reintentarlo y no cachear la huella.
        let inexistente = carpeta.join("no-existe.mp3");
        assert!(!leer_pista_con_estado(&inexistente).1);

        // Tampoco se cachea un archivo cuyo formato no se pudo leer.
        let invalido = carpeta.join("invalido.mp3");
        std::fs::write(&invalido, b"x").unwrap();
        assert!(!leer_pista_con_estado(&invalido).1);

        // Una lectura correcta sí es estable.
        let valido = carpeta.join("valido.flac");
        escribir_flac_minimo(&valido);
        assert!(leer_pista_con_estado(&valido).1);

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn lee_las_propiedades_tecnicas_bajo_demanda() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).unwrap();
        let ruta = carpeta.join("tema.flac");
        escribir_flac_minimo(&ruta);

        let propiedades = leer_propiedades_audio(&ruta);
        assert_eq!(propiedades.profundidad_bits, Some(8));
        assert_eq!(propiedades.canales, Some(1));
        assert_eq!(
            propiedades.tamano_bytes,
            std::fs::metadata(&ruta).ok().map(|metadatos| metadatos.len())
        );

        // Sin archivo legible no inventa propiedades.
        let ausente = leer_propiedades_audio(&carpeta.join("no-existe.flac"));
        assert_eq!(ausente, PropiedadesAudio::default());

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn escribe_y_lee_metadatos_en_un_flac_temporal() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).unwrap();
        let ruta = carpeta.join("tema.flac");
        escribir_flac_minimo(&ruta);

        let datos = MetadatosEditados {
            titulo: "Canción".to_string(),
            artista: "Artista".to_string(),
            album: "Álbum".to_string(),
            album_artista: "Artista del álbum".to_string(),
            numero: 3,
            anio: Some(1999),
            caratula: CambioCaratula::SinCambios,
        };
        escribir_metadatos(&ruta, &datos).unwrap();

        let pista = leer_pista(&ruta);
        assert_eq!(pista.titulo, "Canción");
        assert_eq!(pista.artista, "Artista");
        assert_eq!(pista.album, "Álbum");
        assert_eq!(pista.album_artista_tag, "Artista del álbum");
        assert_eq!(pista.numero, 3);
        assert_eq!(pista.anio, Some(1999));

        // La escritura no deja el temporal junto al original.
        assert!(!ruta.with_file_name("tema.flac.tmp").exists());

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn separa_y_deduplica_los_generos_del_tag() {
        use lofty::tag::{ItemValue, TagItem};

        let mut tag = Tag::new(lofty::tag::TagType::VorbisComments);
        // `insert_text` reemplaza la clave; los tags reales pueden traer varias.
        for valor in ["Rock; Indie", "rock", "  "] {
            tag.push(TagItem::new(
                ItemKey::Genre,
                ItemValue::Text(valor.to_string()),
            ));
        }

        assert_eq!(generos_en_tag(&tag), vec!["Rock", "Indie"]);
    }

    #[test]
    fn fusionar_conserva_la_identidad_de_la_pista_y_toma_el_album_destino() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).unwrap();

        let ruta = carpeta.join("tema.flac");
        escribir_flac_minimo(&ruta);
        escribir_metadatos(
            &ruta,
            &MetadatosEditados {
                titulo: "Canción".to_string(),
                artista: "Artista propio".to_string(),
                // Nombres cortos: el tag debe crecer al fusionar para que el
                // FLAC sintético (sin audio) no se trunque (documentado §3).
                album: "Álbum".to_string(),
                album_artista: "Artista".to_string(),
                numero: 3,
                anio: Some(1999),
                caratula: CambioCaratula::SinCambios,
            },
        )
        .unwrap();

        escribir_metadatos_fusion(
            &ruta,
            &MetadatosFusion {
                album: "Álbum destino".to_string(),
                album_artista: "Artista del destino".to_string(),
                // El FLAC sintético no tiene audio: un tag más corto lo trunca
                // (documentado §3). La carátula se prueba en memoria.
                caratula: None,
            },
        )
        .unwrap();

        let pista = leer_pista(&ruta);
        assert_eq!(pista.titulo, "Canción");
        assert_eq!(pista.numero, 3);
        assert_eq!(pista.artista, "Artista propio");
        assert_eq!(pista.anio, Some(1999));
        assert_eq!(pista.album, "Álbum destino");
        assert_eq!(pista.album_artista_tag, "Artista del destino");

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn fusionar_aplica_la_caratula_elegida_sin_tocar_el_resto() {
        let mut tag = Tag::new(lofty::tag::TagType::VorbisComments);
        tag.insert_text(ItemKey::TrackTitle, "Canción".to_string());
        tag.insert_text(ItemKey::TrackNumber, "3".to_string());
        tag.insert_text(ItemKey::TrackArtist, "Artista propio".to_string());
        tag.insert_text(ItemKey::Year, "1999".to_string());
        tag.insert_text(ItemKey::Genre, "Rock".to_string());
        tag.push_picture(Picture::unchecked(vec![1, 2, 3]).build());

        // Sin carátula elegida, la imagen de la pista se conserva.
        aplicar_metadatos_fusion(
            &mut tag,
            &MetadatosFusion {
                album: "Álbum destino".to_string(),
                album_artista: "Artista del destino".to_string(),
                caratula: None,
            },
        );
        assert_eq!(tag.pictures().len(), 1);
        assert_eq!(tag.pictures()[0].data(), &[1, 2, 3]);
        assert_eq!(tag.get_string(ItemKey::AlbumTitle), Some("Álbum destino"));

        aplicar_metadatos_fusion(
            &mut tag,
            &MetadatosFusion {
                album: "Álbum destino".to_string(),
                album_artista: "Artista del destino".to_string(),
                caratula: Some(CaratulaIncrustada {
                    bytes: vec![9, 8, 7],
                    mime: None,
                }),
            },
        );

        assert_eq!(tag.pictures().len(), 1);
        assert_eq!(tag.pictures()[0].data(), &[9, 8, 7]);
        assert_eq!(tag.get_string(ItemKey::AlbumTitle), Some("Álbum destino"));
        assert_eq!(
            tag.get_string(ItemKey::AlbumArtist),
            Some("Artista del destino")
        );
        assert_eq!(tag.get_string(ItemKey::TrackTitle), Some("Canción"));
        assert_eq!(tag.get_string(ItemKey::TrackNumber), Some("3"));
        assert_eq!(tag.get_string(ItemKey::TrackArtist), Some("Artista propio"));
        assert_eq!(tag.get_string(ItemKey::Year), Some("1999"));
        assert_eq!(tag.get_string(ItemKey::Genre), Some("Rock"));
    }

    #[test]
    fn el_destino_solo_se_reescribe_si_cambia_algo() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).unwrap();
        let ruta = carpeta.join("tema.flac");
        escribir_flac_minimo(&ruta);
        let caratula = CaratulaIncrustada {
            bytes: vec![1, 2, 3],
            mime: None,
        };

        // Nada pedido: no toca el archivo.
        assert!(!escribir_metadatos_fusion_destino(&ruta, None, None).unwrap());

        assert!(escribir_metadatos_fusion_destino(&ruta, Some("Artista del álbum"), None).unwrap());
        let pista = leer_pista(&ruta);
        assert_eq!(pista.album_artista_tag, "Artista del álbum");

        // Ya tiene el artista y la carátula: no se reescribe.
        assert!(
            escribir_metadatos_fusion_destino(&ruta, Some("Artista del álbum"), Some(&caratula))
                .unwrap()
        );
        assert!(
            !escribir_metadatos_fusion_destino(&ruta, Some("Artista del álbum"), Some(&caratula))
                .unwrap()
        );

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn escribe_los_metadatos_compartidos_sin_tocar_la_pista() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).unwrap();
        let ruta = carpeta.join("tema.flac");
        escribir_flac_minimo(&ruta);

        escribir_metadatos(
            &ruta,
            &MetadatosEditados {
                titulo: "Canción".to_string(),
                artista: "Artista viejo".to_string(),
                album: "Álbum viejo".to_string(),
                album_artista: String::new(),
                numero: 3,
                anio: Some(1990),
                caratula: CambioCaratula::SinCambios,
            },
        )
        .unwrap();

        escribir_metadatos_album(
            &ruta,
            &MetadatosAlbum {
                album: "Álbum nuevo".to_string(),
                album_artista: "Artista del álbum".to_string(),
                artista: Some("Artista nuevo".to_string()),
                generos: vec!["Rock".to_string(), "Indie".to_string()],
                anio: Some(2001),
                caratula: CambioCaratula::SinCambios,
            },
        )
        .unwrap();

        let pista = leer_pista(&ruta);
        // Título y número son de la pista: la edición masiva no los toca.
        assert_eq!(pista.titulo, "Canción");
        assert_eq!(pista.numero, 3);
        assert_eq!(pista.album, "Álbum nuevo");
        assert_eq!(pista.album_artista_tag, "Artista del álbum");
        assert_eq!(pista.artista, "Artista nuevo");
        assert_eq!(pista.anio, Some(2001));
        assert_eq!(pista.generos, vec!["Rock", "Indie"]);

        // Sin artista explícito el `TrackArtist` de la pista no se toca. Va en
        // un archivo aparte: reescribir el mismo FLAC sintético (sin audio)
        // acorta el cuerpo y no representa a un archivo real.
        let otra = carpeta.join("otra.flac");
        escribir_flac_minimo(&otra);
        escribir_metadatos(
            &otra,
            &MetadatosEditados {
                titulo: "Otra".to_string(),
                artista: "Artista propio".to_string(),
                album: "Álbum viejo".to_string(),
                album_artista: String::new(),
                numero: 1,
                anio: None,
                caratula: CambioCaratula::SinCambios,
            },
        )
        .unwrap();
        escribir_metadatos_album(
            &otra,
            &MetadatosAlbum {
                album: "Otro álbum".to_string(),
                album_artista: "Artista del álbum".to_string(),
                artista: None,
                generos: vec![],
                anio: Some(1980),
                caratula: CambioCaratula::SinCambios,
            },
        )
        .unwrap();
        let pista = leer_pista(&otra);
        assert_eq!(pista.artista, "Artista propio");
        assert_eq!(pista.album, "Otro álbum");
        assert!(pista.generos.is_empty());

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn parte_los_generos_escritos_a_mano() {
        assert_eq!(
            generos_desde_texto("Rock · Indie; rock"),
            vec!["Rock", "Indie"]
        );
        assert!(generos_desde_texto("   ").is_empty());
    }

    #[test]
    fn guarda_la_imagen_de_forma_atomica() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).unwrap();
        let destino = carpeta.join("caratula.jpg");

        let imagen = image::DynamicImage::new_rgb8(2, 2);
        assert!(guardar_imagen(&imagen, &destino, "jpg").is_some());

        assert!(destino.exists());
        let temporales = std::fs::read_dir(&carpeta)
            .unwrap()
            .flatten()
            .filter(|entrada| entrada.file_name().to_string_lossy().contains(".tmp."))
            .count();
        assert_eq!(temporales, 0);
        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn prepara_la_caratula_cuadrada_y_rechaza_las_grandes() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).unwrap();

        // 1600×1000: se recorta al centro y queda en 1000×1000 (el máximo).
        let origen = carpeta.join("ancha.png");
        image::RgbImage::new(1600, 1000).save(&origen).unwrap();

        let borrador = preparar_caratula_en(&carpeta, &origen).unwrap();
        assert_eq!(borrador.extension().and_then(|e| e.to_str()), Some("jpg"));

        let (ancho, alto) = image::ImageReader::open(&borrador)
            .unwrap()
            .with_guessed_format()
            .unwrap()
            .into_dimensions()
            .unwrap();
        assert_eq!((ancho, alto), (LADO_CARATULA_GUARDADA, LADO_CARATULA_GUARDADA));

        // Una más chica no se amplía: 600×600 se guarda tal cual.
        let pequena = carpeta.join("pequena.png");
        image::RgbImage::new(600, 600).save(&pequena).unwrap();
        let borrador = preparar_caratula_en(&carpeta, &pequena).unwrap();
        let (ancho, alto) = image::ImageReader::open(&borrador)
            .unwrap()
            .with_guessed_format()
            .unwrap()
            .into_dimensions()
            .unwrap();
        assert_eq!((ancho, alto), (600, 600));

        // Por encima del máximo de entrada se rechaza sin decodificar entero.
        let enorme = carpeta.join("enorme.png");
        image::RgbImage::new(LADO_ENTRADA_MAX + 1, 10)
            .save(&enorme)
            .unwrap();
        assert!(matches!(
            preparar_caratula_en(&carpeta, &enorme),
            Err(ErrorCaratula::DemasiadoGrande { .. })
        ));

        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn incrusta_y_quita_la_caratula_del_tag() {
        let carpeta = carpeta_temporal();
        std::fs::create_dir_all(&carpeta).unwrap();
        let ruta = carpeta.join("tema.flac");
        escribir_flac_minimo(&ruta);

        let jpg = {
            let mut bytes = Vec::new();
            let mut codificador =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, CALIDAD_JPEG);
            codificador
                .encode_image(&image::RgbImage::new(4, 4))
                .unwrap();
            bytes
        };

        escribir_metadatos(
            &ruta,
            &MetadatosEditados {
                titulo: "Canción".to_string(),
                artista: "Artista".to_string(),
                album: "Álbum".to_string(),
                album_artista: String::new(),
                numero: 1,
                anio: None,
                caratula: CambioCaratula::Poner(jpg.clone()),
            },
        )
        .unwrap();

        let archivo = lofty::read_from_path(&ruta).unwrap();
        let tag = archivo.primary_tag().expect("el FLAC tiene tag");
        assert_eq!(tag.pictures().len(), 1);
        assert_eq!(tag.pictures()[0].data(), jpg.as_slice());

        // «Quitar» se comprueba sobre el tag en memoria: reescribir el FLAC
        // sintético sin audio con un tag más corto lo trunca (documentado §3).
        let mut tag = Tag::new(lofty::tag::TagType::VorbisComments);
        let portada = Picture::unchecked(jpg.clone())
            .pic_type(PictureType::CoverFront)
            .mime_type(MimeType::Jpeg)
            .build();
        tag.push_picture(portada.clone());
        tag.push_picture(Picture::unchecked(vec![1, 2, 3]).build());

        // Una imagen nueva sustituye a la primera, no se acumula.
        escribir_caratula(&mut tag, &CambioCaratula::Poner(jpg.clone()));
        assert_eq!(tag.pictures().len(), 2);
        assert_eq!(tag.pictures()[0].data(), jpg.as_slice());

        // Quitar deja el archivo sin ninguna imagen incrustada.
        escribir_caratula(&mut tag, &CambioCaratula::Quitar);
        assert!(tag.pictures().is_empty());

        // Sin cambios no toca lo que ya hubiera.
        tag.push_picture(portada);
        escribir_caratula(&mut tag, &CambioCaratula::SinCambios);
        assert_eq!(tag.pictures().len(), 1);

        let _ = std::fs::remove_dir_all(&carpeta);
    }
}
