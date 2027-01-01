//! Ajustes persistentes del usuario.
//!
//! Solo preferencias: la cola y la pista en curso viven en `sesion.json` (ver
//! `crate::sesion`), porque cambian mucho más a menudo y no deben reescribir
//! este archivo. La lectura y escritura reales las resuelve
//! [`crate::utils::persistencia`], con respaldo y log de diagnóstico.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::idioma::{Clave, texto};
use crate::utils::persistencia;

/// Nombre del archivo dentro de la carpeta de datos.
pub const NOMBRE_ARCHIVO: &str = "config.json";

/// Número máximo de carpetas que se pueden indexar a la vez.
pub const MAX_CARPETAS: usize = 5;

/// Tema visual elegido por el usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TemaAplicacion {
    Claro,
    Oscuro,
    /// Valor por defecto
    #[default]
    Sistema,
}

/// Tamaño global de la interfaz. 100 % es el tamaño base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum EscalaInterfaz {
    #[serde(rename = "80")]
    P80,
    /// Conserva el antiguo `s` (87,5 %) como el paso más cercano.
    #[serde(rename = "90", alias = "s")]
    P90,
    #[serde(rename = "100", alias = "m")]
    #[default]
    P100,
    #[serde(rename = "110")]
    P110,
    #[serde(rename = "125", alias = "l")]
    P125,
}

impl EscalaInterfaz {
    /// Opciones del selector, de menor a mayor zoom.
    pub const TODAS: [Self; 5] = [Self::P80, Self::P90, Self::P100, Self::P110, Self::P125];

    /// Porcentaje visible en el selector.
    pub fn porcentaje(self) -> u32 {
        match self {
            Self::P80 => 80,
            Self::P90 => 90,
            Self::P100 => 100,
            Self::P110 => 110,
            Self::P125 => 125,
        }
    }

    /// Multiplicador global de la interfaz.
    pub fn factor(self) -> f32 {
        match self {
            Self::P80 => 0.8,
            Self::P90 => 0.9,
            Self::P100 => 1.0,
            Self::P110 => 1.1,
            Self::P125 => 1.25,
        }
    }

    /// Posición en [`Self::TODAS`].
    pub fn indice(self) -> usize {
        match self {
            Self::P80 => 0,
            Self::P90 => 1,
            Self::P100 => 2,
            Self::P110 => 3,
            Self::P125 => 4,
        }
    }

    /// Escala correspondiente a una posición (acotada al rango).
    pub fn desde_indice(indice: usize) -> Self {
        Self::TODAS[indice.min(Self::TODAS.len() - 1)]
    }

    /// Escala inmediatamente mayor (`Ctrl +`), o la misma si ya es 125 %.
    pub fn siguiente(self) -> Self {
        Self::desde_indice(self.indice() + 1)
    }

    /// Escala inmediatamente menor (`Ctrl -`), o la misma si ya es 80 %.
    pub fn anterior(self) -> Self {
        Self::TODAS[self.indice().saturating_sub(1)]
    }
}

/// Idioma de la interfaz elegido por el usuario.
///
/// `Auto` resuelve el idioma del sistema una vez al arrancar; si no es español,
/// inglés ni chino, la interfaz queda en español (ver `crate::idioma`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IdiomaPreferido {
    /// Sigue el idioma del sistema.
    #[default]
    Auto,
    Espanol,
    Ingles,
    Chino,
}

/// Animación del grupo derecho de la barra del reproductor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorBarra {
    /// Dos hilos (graves y agudos) que se cruzan parcialmente.
    #[default]
    HiloFrecuenciador,
    /// Banda simétrica rellena que crece con la amplitud de la canción.
    OndaAmplitud,
    /// Barras de ecualizador; su altura sigue el espectro de frecuencias.
    BarrasOnda,
    /// Indicador clásico de tres puntos. Solo aparece forzado en ahorro de
    /// batería o con movimiento reducido; no es una opción del ciclo.
    Puntitos,
}

impl MonitorBarra {
    /// Siguiente animación del ciclo al pulsar el monitor.
    pub fn siguiente(self) -> Self {
        match self {
            Self::HiloFrecuenciador => Self::OndaAmplitud,
            Self::OndaAmplitud => Self::BarrasOnda,
            Self::BarrasOnda | Self::Puntitos => Self::HiloFrecuenciador,
        }
    }

    /// Animación mostrada: en ahorro de batería o con movimiento reducido se
    /// fuerza a los tres puntos sin tocar la preferencia guardada.
    pub fn efectivo(self, ahorro_bateria: bool, reduce_motion: bool) -> Self {
        if ahorro_bateria || reduce_motion {
            Self::Puntitos
        } else {
            self
        }
    }
}

/// Categoría de la colección que se muestra al abrir la aplicación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoriaColeccion {
    /// Página de inicio con favoritos y selecciones.
    #[default]
    Inicio,
    /// Cuadrícula de álbumes.
    Albumes,
    /// Todas las canciones de la colección.
    Canciones,
    /// Cuadrícula de artistas.
    Artistas,
    /// Favoritos, guardados como playlist M3U8.
    Favoritos,
    /// Listas de reproducción propias.
    Listas,
    /// Cola de reproducción actual.
    ColaActual,
}

impl CategoriaColeccion {
    /// Etiqueta visible en el sidebar y en las opciones de ajustes.
    pub fn etiqueta(self) -> &'static str {
        texto(match self {
            Self::Inicio => Clave::CategoriaInicio,
            Self::Albumes => Clave::CategoriaAlbumes,
            Self::Canciones => Clave::CategoriaCanciones,
            Self::Artistas => Clave::CategoriaArtistas,
            Self::Favoritos => Clave::CategoriaFavoritos,
            Self::Listas => Clave::CategoriaListas,
            // Legado: la cola ya no se muestra como categoría.
            Self::ColaActual => Clave::CategoriaCola,
        })
    }

    /// Categoría siguiente en el ciclo del sidebar (`Ctrl+Tab`).
    pub fn siguiente(self) -> Self {
        match self {
            Self::Inicio => Self::Albumes,
            Self::Albumes => Self::Canciones,
            Self::Canciones => Self::Artistas,
            Self::Artistas => Self::Favoritos,
            Self::Favoritos => Self::Listas,
            Self::Listas => Self::Inicio,
            Self::ColaActual => Self::Inicio,
        }
    }

    /// Normaliza el valor que puede persistirse como categoría inicial.
    ///
    /// La antigua Cola ya no es una categoría, así que los configs antiguos
    /// vuelven a `Álbumes`.
    pub fn como_inicial(self) -> Self {
        match self {
            Self::ColaActual => Self::Inicio,
            otra => otra,
        }
    }
}

/// Pestaña activa del lector de letras de la vista inmersiva.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PestanaLetras {
    /// Letra incrustada en los tags del archivo.
    DelArchivo,
    /// Letra traída de LRCLib.
    #[default]
    Sincronizadas,
}

/// Nivel de color que muestra «Colores de la Interfaz».
///
/// No se persiste: se deriva de los cuatro interruptores al abrir el modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModoColores {
    /// Tema completo de Retroly, sin ningún color de carátula.
    Neutro,
    /// Todos los colores de carátula (los cuatro interruptores encendidos).
    #[default]
    Colorido,
    /// Combinación mixta de los interruptores de área.
    Personalizado,
}

impl ModoColores {
    /// Nivel correspondiente al estado de los cuatro interruptores.
    pub fn de_interruptores(
        interfaz: bool,
        reproduccion: bool,
        album: bool,
        fondos: bool,
    ) -> Self {
        match (interfaz, reproduccion, album, fondos) {
            (false, false, false, false) => Self::Neutro,
            (true, true, true, true) => Self::Colorido,
            _ => Self::Personalizado,
        }
    }
}

/// Criterio de orden de la cuadrícula de álbumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrdenAlbumes {
    /// Más pistas primero.
    #[default]
    Pistas,
    /// Nombre A-Z.
    Nombre,
    /// Año más reciente primero.
    Anio,
    /// Fecha del archivo más reciente primero.
    Agregado,
}

impl OrdenAlbumes {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Pistas => texto(Clave::OrdenPistas),
            Self::Nombre => texto(Clave::OrdenNombre),
            Self::Anio => texto(Clave::OrdenAnio),
            Self::Agregado => texto(Clave::OrdenAgregado),
        }
    }
}

/// Criterio de orden de la grilla de artistas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrdenArtistas {
    /// Nombre A-Z.
    #[default]
    Nombre,
    /// Más pistas primero.
    Pistas,
    /// Más álbumes primero.
    Albumes,
    /// Fecha del archivo más reciente primero.
    Agregado,
}

impl OrdenArtistas {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Nombre => texto(Clave::OrdenNombre),
            Self::Pistas => texto(Clave::OrdenPistas),
            Self::Albumes => texto(Clave::OrdenAlbumes),
            Self::Agregado => texto(Clave::OrdenAgregado),
        }
    }
}

/// Criterio de orden de la lista de favoritos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrdenFavoritos {
    /// Más recientes primero (orden inverso al de la playlist).
    #[default]
    Anadido,
    /// Duración, de mayor a menor.
    Duracion,
    /// Artista A-Z.
    Artista,
    /// Álbum A-Z.
    Album,
}

impl OrdenFavoritos {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Anadido => texto(Clave::OrdenAgregado),
            Self::Duracion => texto(Clave::OrdenDuracion),
            Self::Artista => texto(Clave::OrdenArtista),
            Self::Album => texto(Clave::OrdenAlbum),
        }
    }
}

/// Criterio de orden de la lista de canciones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrdenCanciones {
    /// Título A-Z.
    #[default]
    Nombre,
    /// Artista A-Z.
    Artista,
    /// Álbum A-Z.
    Album,
    /// Duración, de mayor a menor.
    Duracion,
    /// Fecha del archivo más reciente primero.
    Agregado,
}

impl OrdenCanciones {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Nombre => texto(Clave::OrdenNombre),
            Self::Artista => texto(Clave::OrdenArtista),
            Self::Album => texto(Clave::OrdenAlbum),
            Self::Duracion => texto(Clave::OrdenDuracion),
            Self::Agregado => texto(Clave::OrdenAgregado),
        }
    }
}

/// Serializa rutas como texto legible salvo que no sean UTF-8; en ese caso
/// las codifica en hexadecimal para no perder el nombre en Linux ni Windows.
mod rutas_json {
    use std::fmt::Write as _;
    use std::path::{Path, PathBuf};

    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    const PREFIJO_HEX: &str = "\0hex:";

    fn a_texto(ruta: &Path) -> String {
        if let Some(texto) = ruta.to_str() {
            return texto.to_owned();
        }

        let mut salida = String::from(PREFIJO_HEX);
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            for byte in ruta.as_os_str().as_bytes() {
                let _ = write!(salida, "{byte:02x}");
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            for unidad in ruta.as_os_str().encode_wide() {
                let _ = write!(salida, "{unidad:04x}");
            }
        }
        salida
    }

    fn de_texto(texto: &str) -> Result<PathBuf, String> {
        let Some(hex) = texto.strip_prefix(PREFIJO_HEX) else {
            return Ok(PathBuf::from(texto));
        };

        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            if hex.len() % 2 != 0 {
                return Err("ruta hexadecimal impar".to_owned());
            }
            let bytes = (0..hex.len() / 2)
                .map(|indice| {
                    u8::from_str_radix(&hex[indice * 2..indice * 2 + 2], 16)
                        .map_err(|_| "ruta hexadecimal inválida".to_owned())
                })
                .collect::<Result<Vec<u8>, String>>()?;
            return Ok(PathBuf::from(std::ffi::OsString::from_vec(bytes)));
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStringExt;
            if hex.len() % 4 != 0 {
                return Err("ruta hexadecimal inválida".to_owned());
            }
            let unidades = (0..hex.len() / 4)
                .map(|indice| {
                    u16::from_str_radix(&hex[indice * 4..indice * 4 + 4], 16)
                        .map_err(|_| "ruta hexadecimal inválida".to_owned())
                })
                .collect::<Result<Vec<u16>, String>>()?;
            return Ok(PathBuf::from(std::ffi::OsString::from_wide(&unidades)));
        }
        #[cfg(not(any(unix, windows)))]
        {
            Err("rutas no UTF-8 no soportadas en esta plataforma".to_owned())
        }
    }

    pub mod una {
        use super::*;

        pub fn serialize<S: Serializer>(ruta: &Path, serializador: S) -> Result<S::Ok, S::Error> {
            serializador.serialize_str(&a_texto(ruta))
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializador: D,
        ) -> Result<PathBuf, D::Error> {
            let texto = String::deserialize(deserializador)?;
            de_texto(&texto).map_err(D::Error::custom)
        }
    }

    pub mod varias {
        use super::*;

        pub fn serialize<S: Serializer>(
            rutas: &[PathBuf],
            serializador: S,
        ) -> Result<S::Ok, S::Error> {
            serializador.collect_seq(rutas.iter().map(|ruta| a_texto(ruta)))
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializador: D,
        ) -> Result<Vec<PathBuf>, D::Error> {
            let textos = Vec::<String>::deserialize(deserializador)?;
            textos
                .iter()
                .map(|texto| de_texto(texto).map_err(D::Error::custom))
                .collect()
        }
    }
}

/// Ajustes persistentes de la aplicación.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ajustes {
    /// Primera carpeta de la colección musical.
    #[serde(default = "carpeta_musica_por_defecto", with = "rutas_json::una")]
    pub carpeta_musica: PathBuf,
    /// Carpetas adicionales que se indexan junto a `carpeta_musica`. El total
    /// nunca supera [`MAX_CARPETAS`].
    #[serde(default, with = "rutas_json::varias")]
    pub carpetas_extra: Vec<PathBuf>,
    /// Actualiza la colección cuando cambian los archivos de las carpetas.
    ///
    /// Desactivado, la app solo vuelve a indexar con `Reescanear` o al cambiar
    /// de carpeta.
    #[serde(default = "detectar_cambios_por_defecto")]
    pub detectar_cambios: bool,
    /// Tema visual de la aplicación.
    #[serde(default)]
    pub tema: TemaAplicacion,
    /// Tamaño global de la interfaz (S, M o L).
    #[serde(default)]
    pub escala_ui: EscalaInterfaz,
    /// Idioma de la interfaz (`auto`, `espanol`, `ingles` o `chino`).
    #[serde(default)]
    pub idioma: IdiomaPreferido,
    /// Categoría de la colección activa al arrancar.
    #[serde(default)]
    pub categoria_inicial: CategoriaColeccion,
    /// Criterio de orden de la vista de álbumes; se guarda entre arranques.
    #[serde(default)]
    pub orden_albumes: OrdenAlbumes,
    /// Invierte el orden de los álbumes.
    #[serde(default)]
    pub invertir_albumes: bool,
    /// Criterio de orden de la vista de artistas.
    #[serde(default)]
    pub orden_artistas: OrdenArtistas,
    /// Invierte el orden de los artistas.
    #[serde(default)]
    pub invertir_artistas: bool,
    /// Criterio de orden de la vista de favoritos.
    #[serde(default)]
    pub orden_favoritos: OrdenFavoritos,
    /// Invierte el orden de los favoritos.
    #[serde(default)]
    pub invertir_favoritos: bool,
    /// Criterio de orden de la vista de canciones.
    #[serde(default)]
    pub orden_canciones: OrdenCanciones,
    /// Invierte el orden de las canciones.
    #[serde(default)]
    pub invertir_canciones: bool,
    /// El sidebar arranca contraído (solo iconos); el usuario puede expandirlo
    /// y la elección se conserva.
    #[serde(default = "barra_lateral_por_defecto")]
    pub barra_lateral_contraida: bool,
    /// Fondo translúcido (Mica/Acrílico) en la ventana principal.
    #[serde(default = "efecto_mica_por_defecto")]
    pub efecto_mica: bool,
    /// Nivel de color que guardaban versiones anteriores. Se lee para migrar
    /// los interruptores y no se vuelve a escribir.
    #[serde(rename = "colores", default, skip_serializing)]
    nivel_legado: Option<ModoColores>,
    /// Tiñe el acento y los bordes de toda la interfaz con la paleta de la
    /// carátula (álbum abierto o pista en reproducción). Desactivado, la
    /// interfaz general vuelve al color por defecto; el reproductor sigue lo
    /// que diga `colores_reproduccion`.
    #[serde(default = "interfaz_colorida_por_defecto")]
    pub interfaz_colorida: bool,
    /// Tiñe la barra de reproducción, la casetera, las letras y el
    /// minireproductor con la paleta de la pista en curso. Desactivado, toman
    /// el color por defecto de la app.
    #[serde(default = "colores_reproduccion_por_defecto")]
    pub colores_reproduccion: bool,
    /// Tiñe la página del álbum abierto y sus fondos con la paleta de su
    /// carátula. Desactivado, la página vuelve al color por defecto.
    #[serde(default = "colores_album_por_defecto")]
    pub colores_album: bool,
    /// Tiñe el fondo de la vista inmersiva, la mini y la página del álbum con
    /// la paleta de la carátula. Desactivado, usan el fondo del tema. Activado
    /// por defecto.
    #[serde(default = "fondos_color_por_defecto")]
    pub fondos_color: bool,
    /// Animación activa del grupo derecho de la barra.
    ///
    /// Se alterna pulsando el propio monitor y se conserva entre arranques.
    #[serde(default)]
    pub monitor_barra: MonitorBarra,
    /// Antiguo interruptor binario del monitor; se lee para migrar a
    /// `monitor_barra` y no se vuelve a escribir.
    #[serde(rename = "onda_barra", default, skip_serializing)]
    onda_barra_legado: Option<bool>,
    /// Resplandor de vúmetro detrás del panel de la casetera.
    #[serde(default = "efecto_resplandor_por_defecto")]
    pub efecto_resplandor: bool,
    /// Píldora de ondas en la barra de reproducción.
    #[serde(default = "pildora_sonora_por_defecto")]
    pub pildora_barra: bool,
    /// Píldora de ondas en la casetera de la vista inmersiva.
    #[serde(default = "pildora_sonora_por_defecto")]
    pub pildora_casetera: bool,
    /// Bobinas digitales a los lados de la casetera.
    #[serde(default = "pildora_sonora_por_defecto")]
    pub bobinas: bool,
    /// Antiguo interruptor único de la píldora; se lee para migrar a
    /// `pildora_barra` y `pildora_casetera` y no se vuelve a escribir.
    #[serde(rename = "movimiento_sonidos", default, skip_serializing)]
    movimiento_sonidos_legado: Option<bool>,
    /// Desenfoque del fondo de la barra de reproducción. Desactivado, la barra
    /// pierde el `backdrop_blur` y sube su opacidad al 95 %.
    #[serde(default = "desenfoque_barra_por_defecto")]
    pub desenfoque_barra: bool,
    /// La vista inmersiva muestra el casete suelto (2.5D) en vez de la
    /// casetera que lo aloja.
    ///
    /// Se alterna con el botón del casete y se conserva al reabrir la app.
    /// La casetera es la vista predeterminada.
    #[serde(default)]
    pub casete_clasico: bool,
    /// Pestaña activa del lector de letras de la vista inmersiva.
    #[serde(default)]
    pub pestana_letras: PestanaLetras,
    /// La vista inmersiva vuelve a abrirse en el lector de letras.
    #[serde(default)]
    pub letras_visibles: bool,
    /// Volumen maestro de la sesión anterior (`0.0` a `1.0`).
    #[serde(default = "volumen_por_defecto")]
    pub volumen: f32,
    /// Identificador estable (`cpal::DeviceId`) del dispositivo de salida
    /// preferido por el usuario. Si no está disponible se usa otro.
    #[serde(default)]
    pub salida_audio: Option<String>,
    /// Tamaño dejado por el usuario para la ventana principal (ancho y alto en
    /// píxeles lógicos). `None` usa el tamaño por defecto.
    #[serde(default)]
    pub tamano_ventana: Option<(f32, f32)>,
    /// Posición de la esquina superior izquierda de la ventana principal en
    /// píxeles lógicos. `None` la centra en la pantalla de arranque.
    #[serde(default)]
    pub ventana_posicion: Option<(f32, f32)>,
    /// Identificador estable de la pantalla donde estaba la ventana principal
    /// (`PlatformDisplay::uuid`). Permite reabrirla en el mismo monitor. En
    /// Windows depende del nombre del dispositivo; en X11 usa el nombre RandR,
    /// así que si cambia se considera ausente y se usa un monitor visible con
    /// el tamaño por defecto.
    #[serde(default)]
    pub ventana_pantalla: Option<String>,
    /// La ventana principal quedó maximizada al cerrar la app.
    ///
    /// Se guarda junto al tamaño de restauración (`tamano_ventana`): al reabrir
    /// se maximiza directamente y, si el usuario la restaura, recupera ese
    /// tamaño.
    #[serde(default)]
    pub ventana_maximizada: bool,
    /// La mini queda siempre encima de las demás ventanas (chincheta).
    #[serde(default)]
    pub mini_siempre_visible: bool,
    /// Posición de la esquina superior izquierda de la mini en píxeles lógicos.
    /// `None` la centra en el monitor actual. Una posición guardada de un
    /// monitor que ya no existe también se sustituye por el centro.
    #[serde(default)]
    pub mini_posicion: Option<(f32, f32)>,
    /// Pantalla donde estaba la mini (`PlatformDisplay::uuid`). Si sigue
    /// conectada, la mini se restaura en ella; si no, se centra en el monitor
    /// actual.
    #[serde(default)]
    pub mini_pantalla: Option<String>,
    /// Registra Retroly como reproductor de audio en el registro de Windows
    /// (menú «Abrir con…» y tipos soportados). Se re-registra al arrancar.
    #[serde(default = "asociar_archivos_por_defecto")]
    pub asociar_archivos: bool,
    /// «Instalar al abrir la app»: al abrir la app busca actualizaciones (cada
    /// 12 h), las descarga y las verifica; con esto activo además las instala
    /// en cuanto están listas. Desactivado, busca y descarga igual, pero deja
    /// la instalación pendiente para el usuario. La versión MSIX de Microsoft
    /// Store no lo usa.
    #[serde(default = "actualizacion_automatica_por_defecto")]
    pub actualizacion_automatica: bool,
    /// «Detener actualizaciones»: no busca nada al arrancar ni permite buscar o
    /// instalar desde la app. La versión MSIX de Microsoft Store no lo usa.
    #[serde(default)]
    pub actualizaciones_detenidas: bool,
}

/// Carpeta de música predeterminada del sistema.
pub fn carpeta_musica_por_defecto() -> PathBuf {
    if let Some(ruta) = dirs::audio_dir().filter(|ruta| !ruta.as_os_str().is_empty()) {
        return ruta;
    }

    // En instalaciones mínimas (WSL, contenedores) falta
    // `~/.config/user-dirs.dirs` y `dirs::audio_dir()` devuelve `None`. Usar
    // `~/Music` evita que la carpeta por defecto sea `./`, que apunta al cwd
    // desde el que se lanzó la app.
    #[cfg(target_os = "linux")]
    if let Some(home) = dirs::home_dir() {
        return home.join("Music");
    }

    PathBuf::from(".")
}

fn efecto_mica_por_defecto() -> bool {
    true
}

fn detectar_cambios_por_defecto() -> bool {
    true
}

fn actualizacion_automatica_por_defecto() -> bool {
    true
}

fn barra_lateral_por_defecto() -> bool {
    true
}

fn interfaz_colorida_por_defecto() -> bool {
    true
}

fn colores_reproduccion_por_defecto() -> bool {
    true
}

fn colores_album_por_defecto() -> bool {
    true
}

fn fondos_color_por_defecto() -> bool {
    true
}

fn efecto_resplandor_por_defecto() -> bool {
    true
}

fn pildora_sonora_por_defecto() -> bool {
    true
}

fn desenfoque_barra_por_defecto() -> bool {
    true
}

fn volumen_por_defecto() -> f32 {
    1.0
}

fn asociar_archivos_por_defecto() -> bool {
    true
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            carpeta_musica: carpeta_musica_por_defecto(),
            carpetas_extra: Vec::new(),
            detectar_cambios: detectar_cambios_por_defecto(),
            tema: TemaAplicacion::default(),
            escala_ui: EscalaInterfaz::default(),
            idioma: IdiomaPreferido::default(),
            categoria_inicial: CategoriaColeccion::default(),
            orden_albumes: OrdenAlbumes::default(),
            invertir_albumes: false,
            orden_artistas: OrdenArtistas::default(),
            invertir_artistas: false,
            orden_favoritos: OrdenFavoritos::default(),
            invertir_favoritos: false,
            orden_canciones: OrdenCanciones::default(),
            invertir_canciones: false,
            barra_lateral_contraida: barra_lateral_por_defecto(),
            efecto_mica: efecto_mica_por_defecto(),
            nivel_legado: None,
            interfaz_colorida: interfaz_colorida_por_defecto(),
            colores_reproduccion: colores_reproduccion_por_defecto(),
            colores_album: colores_album_por_defecto(),
            fondos_color: fondos_color_por_defecto(),
            monitor_barra: MonitorBarra::default(),
            onda_barra_legado: None,
            efecto_resplandor: efecto_resplandor_por_defecto(),
            pildora_barra: pildora_sonora_por_defecto(),
            pildora_casetera: pildora_sonora_por_defecto(),
            bobinas: pildora_sonora_por_defecto(),
            movimiento_sonidos_legado: None,
            desenfoque_barra: desenfoque_barra_por_defecto(),
            casete_clasico: false,
            pestana_letras: PestanaLetras::default(),
            letras_visibles: false,
            volumen: volumen_por_defecto(),
            salida_audio: None,
            tamano_ventana: None,
            ventana_posicion: None,
            ventana_pantalla: None,
            ventana_maximizada: false,
            mini_siempre_visible: false,
            mini_posicion: None,
            mini_pantalla: None,
            asociar_archivos: asociar_archivos_por_defecto(),
            actualizacion_automatica: actualizacion_automatica_por_defecto(),
            actualizaciones_detenidas: false,
        }
    }
}

/// Indica si una carpeta está dentro de otra (o al revés).
fn carpetas_anidadas(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// Indica si la ruta se puede añadir o colocar en la posición `omitir` sin
/// repetir ni anidar otra carpeta del borrador.
fn carpeta_valida(carpetas: &[PathBuf], ruta: &Path, omitir: Option<usize>) -> bool {
    !ruta.as_os_str().is_empty()
        && !carpetas
            .iter()
            .enumerate()
            .any(|(indice, existente)| Some(indice) != omitir && carpetas_anidadas(ruta, existente))
}

/// Agrega una carpeta a un borrador sin repetir, sin anidarla en otra y sin
/// pasar del máximo.
///
/// Devuelve `true` si el borrador cambió. Lo usan la bienvenida y la pestaña
/// `Carpetas` de ajustes, que trabajan sobre una lista temporal.
pub(crate) fn agregar_carpeta_borrador(carpetas: &mut Vec<PathBuf>, ruta: PathBuf) -> bool {
    if carpetas.len() >= MAX_CARPETAS || !carpeta_valida(carpetas, &ruta, None) {
        return false;
    }

    carpetas.push(ruta);
    true
}

/// Sustituye una carpeta de un borrador por otra, sin duplicarla ni anidarla.
pub(crate) fn reemplazar_carpeta_borrador(
    carpetas: &mut [PathBuf],
    indice: usize,
    ruta: PathBuf,
) -> bool {
    if indice >= carpetas.len()
        || carpetas[indice] == ruta
        || !carpeta_valida(carpetas, &ruta, Some(indice))
    {
        return false;
    }

    carpetas[indice] = ruta;
    true
}

/// Quita la carpeta en `indice` de un borrador.
pub(crate) fn quitar_carpeta_borrador(carpetas: &mut Vec<PathBuf>, indice: usize) -> bool {
    if indice >= carpetas.len() {
        return false;
    }

    carpetas.remove(indice);
    true
}

impl Ajustes {
    /// Cromo y controles de la interfaz teñidos.
    pub fn usa_colores_interfaz(&self) -> bool {
        self.interfaz_colorida
    }

    /// Barra, casetera, letras y mini teñidos con la pista en curso.
    pub fn usa_colores_reproduccion(&self) -> bool {
        self.colores_reproduccion
    }

    /// Página del álbum teñida con su carátula.
    pub fn usa_colores_album(&self) -> bool {
        self.colores_album
    }

    /// Fondos de color: vista inmersiva, mini y página del álbum usan la paleta
    /// de la carátula; desactivado, el fondo del tema.
    pub fn usa_fondos_color(&self) -> bool {
        self.fondos_color
    }

    /// Nivel que se muestra al abrir ajustes, derivado de los interruptores.
    pub fn modo_colores(&self) -> ModoColores {
        ModoColores::de_interruptores(
            self.interfaz_colorida,
            self.colores_reproduccion,
            self.colores_album,
            self.fondos_color,
        )
    }

    /// Migra los antiguos interruptores únicos (`onda_barra` y
    /// `movimiento_sonidos`): apagados desactivan las dos píldoras; encendidos
    /// conservan el valor por defecto (hilo). El antiguo estado `puntitos`, ya
    /// no elegible, vuelve a `hilo_frecuenciador`.
    fn migrar_monitor_legado(&mut self) -> bool {
        let mut cambio = false;
        if let Some(activo) = self.onda_barra_legado.take() {
            if !activo {
                self.pildora_barra = false;
                self.pildora_casetera = false;
            }
            cambio = true;
        }
        if let Some(activo) = self.movimiento_sonidos_legado.take() {
            if !activo {
                self.pildora_barra = false;
                self.pildora_casetera = false;
            }
            cambio = true;
        }
        if self.monitor_barra == MonitorBarra::Puntitos {
            self.monitor_barra = MonitorBarra::HiloFrecuenciador;
            cambio = true;
        }
        cambio
    }

    /// Pasa el antiguo campo `colores` a los interruptores y lo descarta.
    /// Devuelve `true` si había algo que migrar (para reescribir el config).
    fn migrar_nivel_legado(&mut self) -> bool {
        let Some(nivel) = self.nivel_legado.take() else {
            return false;
        };
        if nivel != ModoColores::Personalizado {
            let activo = nivel == ModoColores::Colorido;
            self.interfaz_colorida = activo;
            self.colores_reproduccion = activo;
            self.colores_album = activo;
            self.fondos_color = activo;
        }
        true
    }

    /// Carpetas que se indexan, sin repetir y en orden de presentación.
    ///
    /// La primera es `carpeta_musica`. Puede devolver una lista vacía cuando la
    /// configuración no tiene ninguna carpeta (por ejemplo, tras descartar las
    /// que ya no existen): en ese caso la app pide configurar una al arrancar.
    pub fn carpetas(&self) -> Vec<PathBuf> {
        let mut carpetas = Vec::with_capacity(MAX_CARPETAS);

        for ruta in std::iter::once(&self.carpeta_musica).chain(self.carpetas_extra.iter()) {
            if !ruta.as_os_str().is_empty() && !carpetas.contains(ruta) {
                carpetas.push(ruta.clone());
                if carpetas.len() == MAX_CARPETAS {
                    break;
                }
            }
        }

        carpetas
    }

    /// Normaliza las carpetas leídas de un `config.json` antiguo o editado a
    /// mano: quita vacías, repetidas y el exceso sobre [`MAX_CARPETAS`]. Las
    /// anidadas guardadas por versiones anteriores se conservan.
    pub fn normalizar_carpetas(&mut self) {
        // En Linux, un `config.json` creado cuando faltaban los user-dirs pudo
        // guardar `"."` como carpeta por defecto. Se sustituye por la carpeta
        // convencional (`~/Music`) salvo que el usuario haya elegido otra.
        #[cfg(target_os = "linux")]
        if self.carpeta_musica == PathBuf::from(".") || self.carpeta_musica == PathBuf::from("./") {
            self.carpeta_musica = carpeta_musica_por_defecto();
        }

        let mut carpetas = vec![self.carpeta_musica.clone()];
        carpetas.extend(self.carpetas_extra.iter().cloned());
        self.establecer_carpetas(carpetas);
    }

    /// Sustituye todas las carpetas por `nuevas`.
    ///
    /// Normaliza vacías, repetidas y el exceso sobre [`MAX_CARPETAS`]. Lo usa la
    /// bienvenida para aplicar su borrador en un solo paso al pulsar `Aplicar`.
    pub fn reemplazar_carpetas(&mut self, nuevas: Vec<PathBuf>) {
        self.establecer_carpetas(nuevas);
    }

    fn establecer_carpetas(&mut self, nuevas: Vec<PathBuf>) {
        let mut carpetas: Vec<PathBuf> = Vec::with_capacity(MAX_CARPETAS);

        for ruta in nuevas {
            if ruta.as_os_str().is_empty() || carpetas.contains(&ruta) {
                continue;
            }
            carpetas.push(ruta);
            if carpetas.len() == MAX_CARPETAS {
                break;
            }
        }

        if carpetas.is_empty() {
            self.carpeta_musica = PathBuf::new();
            self.carpetas_extra = Vec::new();
            return;
        }

        self.carpeta_musica = carpetas.remove(0);
        self.carpetas_extra = carpetas;
    }
}

/// Carga los ajustes; si no existen usa los valores por defecto vacíos. Si
/// existen pero no se pueden leer, los aparta como `.bad` en vez de
/// sobrescribirlos y arranca sin carpetas.
pub fn cargar() -> Ajustes {
    match persistencia::leer_json_validado::<Ajustes>(NOMBRE_ARCHIVO) {
        Ok(Some(mut ajustes)) => {
            ajustes.categoria_inicial = ajustes.categoria_inicial.como_inicial();
            ajustes.volumen = ajustes.volumen.clamp(0.0, 1.0);
            ajustes.migrar_nivel_legado();
            ajustes.migrar_monitor_legado();
            ajustes.normalizar_carpetas();
            // Las carpetas ausentes se conservan en la configuración: una
            // unidad desconectada puede volver y el escaneo ya sabe conservar
            // su colección. Tampoco se reescribe el archivo al arrancar.
            return ajustes;
        }
        Ok(None) => {}
        Err(error) => {
            crate::utils::diagnostico::anotar(&format!(
                "ajustes: config ilegible: {error:#}; se conserva apartado"
            ));
            persistencia::apartar_corrupto(NOMBRE_ARCHIVO);
        }
    }

    // Primer arranque (o configuración ilegible apartada): todavía no hay
    // configuración válida. No se elige carpeta por defecto y no se indexa
    // nada: la bienvenida pide las carpetas.
    let mut ajustes = Ajustes::default();
    ajustes.reemplazar_carpetas(Vec::new());
    ajustes
}

/// Guarda los ajustes; los errores quedan en el log de diagnóstico.
pub fn guardar(ajustes: &Ajustes) -> Result<()> {
    let contenido = serde_json::to_vec_pretty(ajustes)?;
    persistencia::escribir(NOMBRE_ARCHIVO, &contenido)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_idioma_se_persiste_sin_tildes() {
        let ajustes = Ajustes::default();
        assert_eq!(ajustes.idioma, IdiomaPreferido::Auto);

        let json = serde_json::to_string(&ajustes).expect("serializa los ajustes");
        assert!(json.contains("\"idioma\":\"auto\""));

        let leido: Ajustes =
            serde_json::from_str(r#"{"idioma":"ingles"}"#).expect("lee un config antiguo");
        assert_eq!(leido.idioma, IdiomaPreferido::Ingles);
        let chino: Ajustes =
            serde_json::from_str(r#"{"idioma":"chino"}"#).expect("lee el idioma chino");
        assert_eq!(chino.idioma, IdiomaPreferido::Chino);
        // Los interruptores de color nuevos entran activos con un config viejo.
        assert!(leido.colores_reproduccion);
        assert!(leido.colores_album);
        assert!(leido.fondos_color);
        assert!(leido.desenfoque_barra);
        assert_eq!(leido.modo_colores(), ModoColores::Colorido);
    }

    #[test]
    fn los_interruptores_deciden_el_nivel_mostrado() {
        let mut ajustes = Ajustes::default();
        assert_eq!(ajustes.modo_colores(), ModoColores::Colorido);
        assert!(ajustes.usa_colores_interfaz());
        assert!(ajustes.usa_colores_reproduccion());
        assert!(ajustes.usa_colores_album());
        assert!(ajustes.usa_fondos_color());

        ajustes.interfaz_colorida = false;
        assert_eq!(ajustes.modo_colores(), ModoColores::Personalizado);
        assert!(!ajustes.usa_colores_interfaz());
        assert!(ajustes.usa_colores_reproduccion());

        ajustes.colores_reproduccion = false;
        ajustes.colores_album = false;
        ajustes.fondos_color = false;
        assert_eq!(ajustes.modo_colores(), ModoColores::Neutro);
        assert!(!ajustes.usa_colores_interfaz());
        assert!(!ajustes.usa_colores_reproduccion());
        assert!(!ajustes.usa_colores_album());
        assert!(!ajustes.usa_fondos_color());
    }

    #[test]
    fn el_config_antiguo_migra_el_nivel_a_los_interruptores() {
        let mut neutro: Ajustes =
            serde_json::from_str(r#"{"colores":"neutro"}"#).expect("lee config antiguo");
        assert!(neutro.migrar_nivel_legado());
        assert_eq!(neutro.modo_colores(), ModoColores::Neutro);
        assert!(!neutro.usa_colores_interfaz());
        assert!(!neutro.usa_fondos_color());

        let mut colorido: Ajustes =
            serde_json::from_str(r#"{"colores":"colorido","interfaz_colorida":false}"#)
                .expect("lee config antiguo");
        assert!(colorido.migrar_nivel_legado());
        assert_eq!(colorido.modo_colores(), ModoColores::Colorido);

        let mut personalizado: Ajustes = serde_json::from_str(
            r#"{"colores":"personalizado","interfaz_colorida":false}"#,
        )
        .expect("lee config antiguo");
        assert!(personalizado.migrar_nivel_legado());
        assert_eq!(personalizado.modo_colores(), ModoColores::Personalizado);
        assert!(!personalizado.interfaz_colorida);

        // El nivel ya no se guarda.
        let json = serde_json::to_string(&personalizado).expect("serializa los ajustes");
        assert!(!json.contains("\"colores\""));
    }

    #[test]
    fn el_monitor_de_la_barra_cicla_y_migra_el_interruptor_antiguo() {
        assert_eq!(
            MonitorBarra::default(),
            MonitorBarra::HiloFrecuenciador
        );
        assert_eq!(
            MonitorBarra::HiloFrecuenciador.siguiente(),
            MonitorBarra::OndaAmplitud
        );
        assert_eq!(
            MonitorBarra::OndaAmplitud.siguiente(),
            MonitorBarra::BarrasOnda
        );
        assert_eq!(
            MonitorBarra::BarrasOnda.siguiente(),
            MonitorBarra::HiloFrecuenciador
        );
        assert_eq!(
            MonitorBarra::Puntitos.siguiente(),
            MonitorBarra::HiloFrecuenciador
        );
        assert_eq!(
            MonitorBarra::HiloFrecuenciador.efectivo(true, false),
            MonitorBarra::Puntitos
        );
        assert_eq!(
            MonitorBarra::BarrasOnda.efectivo(false, true),
            MonitorBarra::Puntitos
        );
        assert_eq!(
            MonitorBarra::OndaAmplitud.efectivo(false, false),
            MonitorBarra::OndaAmplitud
        );

        let mut apagado: Ajustes =
            serde_json::from_str(r#"{"onda_barra":false}"#).expect("lee config antiguo");
        assert!(apagado.migrar_monitor_legado());
        assert!(!apagado.pildora_barra);
        assert!(!apagado.pildora_casetera);
        assert_eq!(apagado.monitor_barra, MonitorBarra::HiloFrecuenciador);

        let mut encendido: Ajustes =
            serde_json::from_str(r#"{"onda_barra":true}"#).expect("lee config antiguo");
        assert!(encendido.migrar_monitor_legado());
        assert!(encendido.pildora_barra);
        assert!(encendido.pildora_casetera);
        assert_eq!(encendido.monitor_barra, MonitorBarra::HiloFrecuenciador);

        let mut legado: Ajustes =
            serde_json::from_str(r#"{"movimiento_sonidos":false}"#).expect("lee config antiguo");
        assert!(legado.migrar_monitor_legado());
        assert!(!legado.pildora_barra);
        assert!(!legado.pildora_casetera);

        let mut puntitos: Ajustes =
            serde_json::from_str(r#"{"monitor_barra":"puntitos"}"#).expect("lee config antiguo");
        assert!(puntitos.migrar_monitor_legado());
        assert_eq!(puntitos.monitor_barra, MonitorBarra::HiloFrecuenciador);

        let json = serde_json::to_string(&encendido).expect("serializa los ajustes");
        assert!(json.contains("\"monitor_barra\":\"hilo_frecuenciador\""));
        assert!(!json.contains("\"onda_barra\""));
        assert!(!json.contains("\"movimiento_sonidos\""));
        assert!(json.contains("\"pildora_barra\":true"));
        assert!(json.contains("\"pildora_casetera\":true"));
    }

    #[test]
    fn el_borrador_de_carpetas_no_duplica_ni_pasa_del_maximo() {
        let mut carpetas = Vec::new();

        assert!(agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/a")
        ));
        assert!(!agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/a")
        ));
        assert!(agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/b")
        ));
        assert!(agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/c")
        ));
        assert!(agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/d")
        ));
        assert!(agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/e")
        ));
        assert!(!agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/f")
        ));

        assert!(reemplazar_carpeta_borrador(
            &mut carpetas,
            0,
            PathBuf::from("/f")
        ));
        assert!(quitar_carpeta_borrador(&mut carpetas, 1));
        assert_eq!(
            carpetas,
            vec![
                PathBuf::from("/f"),
                PathBuf::from("/c"),
                PathBuf::from("/d"),
                PathBuf::from("/e")
            ]
        );
    }

    #[test]
    fn no_permite_carpetas_anidadas() {
        let mut carpetas = Vec::new();
        assert!(agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/musica")
        ));
        assert!(!agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/musica/rock")
        ));
        assert!(!agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/")
        ));
        assert!(agregar_carpeta_borrador(
            &mut carpetas,
            PathBuf::from("/otra")
        ));
        assert!(!reemplazar_carpeta_borrador(
            &mut carpetas,
            1,
            PathBuf::from("/musica/jazz")
        ));
        assert!(reemplazar_carpeta_borrador(
            &mut carpetas,
            1,
            PathBuf::from("/otra2")
        ));
        assert_eq!(
            carpetas,
            vec![PathBuf::from("/musica"), PathBuf::from("/otra2")]
        );

        // Las anidadas que ya estaban guardadas se conservan al normalizar;
        // la restricción solo aplica a añadirlas o reemplazarlas desde la UI.
        let mut ajustes = Ajustes::default();
        ajustes.reemplazar_carpetas(vec![
            PathBuf::from("/musica"),
            PathBuf::from("/musica/rock"),
            PathBuf::from("/musica2"),
        ]);
        assert_eq!(
            ajustes.carpetas(),
            vec![
                PathBuf::from("/musica"),
                PathBuf::from("/musica/rock"),
                PathBuf::from("/musica2")
            ]
        );
    }

    #[test]
    fn las_carpetas_y_ajustes_sobreviven_al_guardado() {
        let base = std::env::temp_dir().join(format!(
            "retroly-ajustes-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let datos = base.join("datos");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&datos).unwrap();
        persistencia::fijar_carpetas_prueba(Some(base.clone()));

        let mut ajustes = Ajustes::default();
        ajustes.reemplazar_carpetas(vec![
            PathBuf::from("C:/Musica"),
            PathBuf::from("D:/Otra"),
        ]);
        ajustes.tema = TemaAplicacion::Oscuro;
        guardar(&ajustes).expect("guarda config.json");

        let leido = cargar();
        assert_eq!(leido.carpetas(), ajustes.carpetas());
        assert_eq!(leido.tema, TemaAplicacion::Oscuro);

        // La segunda escritura conserva la versión anterior en `.bak`.
        let mut nuevo = ajustes.clone();
        nuevo.tema = TemaAplicacion::Claro;
        guardar(&nuevo).expect("guarda la segunda versión");
        assert!(datos.join("config.json.bak").is_file());

        // Un config corrupto se recupera del respaldo.
        std::fs::write(datos.join("config.json"), b"{ roto").unwrap();
        let recuperado = cargar();
        assert_eq!(recuperado.carpetas(), ajustes.carpetas());
        assert_eq!(recuperado.tema, TemaAplicacion::Oscuro);

        // Sin copia válida, el archivo se aparta como `.bad` y no se pisa.
        std::fs::remove_file(datos.join("config.json.bak")).unwrap();
        std::fs::write(datos.join("config.json"), b"{ roto").unwrap();
        let vacio = cargar();
        assert!(vacio.carpetas().is_empty());
        assert!(datos.join("config.json.bad").is_file());
        assert!(!datos.join("config.json").exists());

        persistencia::fijar_carpetas_prueba(None);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn las_rutas_no_utf8_sobreviven_al_json() {
        #[cfg(windows)]
        let ruta: PathBuf = {
            use std::os::windows::ffi::OsStringExt;
            PathBuf::from(std::ffi::OsString::from_wide(&[0x0043, 0x003A, 0xD800]))
        };
        #[cfg(unix)]
        let ruta: PathBuf = {
            use std::os::unix::ffi::OsStringExt;
            PathBuf::from(std::ffi::OsString::from_vec(vec![b'/', b't', 0xff]))
        };
        #[cfg(not(any(unix, windows)))]
        let ruta = PathBuf::from("/tmp/ruta");

        let mut ajustes = Ajustes::default();
        ajustes.reemplazar_carpetas(vec![ruta.clone()]);
        let json = serde_json::to_string(&ajustes).expect("serializa ruta no UTF-8");
        let leido: Ajustes = serde_json::from_str(&json).expect("lee ruta no UTF-8");
        assert_eq!(leido.carpetas(), vec![ruta]);
    }

    #[test]
    fn los_ordenes_de_cada_vista_se_persisten() {
        let mut ajustes = Ajustes::default();
        ajustes.orden_albumes = OrdenAlbumes::Anio;
        ajustes.invertir_albumes = true;
        ajustes.orden_artistas = OrdenArtistas::Pistas;
        ajustes.invertir_artistas = true;
        ajustes.orden_favoritos = OrdenFavoritos::Duracion;
        ajustes.invertir_favoritos = true;
        ajustes.orden_canciones = OrdenCanciones::Agregado;
        ajustes.invertir_canciones = true;

        let json = serde_json::to_string(&ajustes).expect("serializa los ajustes");
        let leido: Ajustes = serde_json::from_str(&json).expect("lee los ajustes");
        assert_eq!(leido.orden_albumes, OrdenAlbumes::Anio);
        assert!(leido.invertir_albumes);
        assert_eq!(leido.orden_artistas, OrdenArtistas::Pistas);
        assert!(leido.invertir_artistas);
        assert_eq!(leido.orden_favoritos, OrdenFavoritos::Duracion);
        assert!(leido.invertir_favoritos);
        assert_eq!(leido.orden_canciones, OrdenCanciones::Agregado);
        assert!(leido.invertir_canciones);

        // Un config antiguo sin estos campos arranca con cada vista por defecto.
        let antiguo: Ajustes = serde_json::from_str("{}").expect("lee un config antiguo");
        assert_eq!(antiguo.orden_albumes, OrdenAlbumes::default());
        assert_eq!(antiguo.orden_artistas, OrdenArtistas::default());
        assert_eq!(antiguo.orden_favoritos, OrdenFavoritos::default());
        assert_eq!(antiguo.orden_canciones, OrdenCanciones::default());
        assert!(!antiguo.invertir_albumes);
        assert!(!antiguo.invertir_canciones);
    }

    #[test]
    fn la_escala_de_interfaz_se_persiste_y_por_defecto_es_m() {
        let mut ajustes = Ajustes::default();
        assert_eq!(ajustes.escala_ui, EscalaInterfaz::P100);
        assert_eq!(ajustes.escala_ui.factor(), 1.0);

        ajustes.escala_ui = EscalaInterfaz::P125;
        let json = serde_json::to_string(&ajustes).expect("serializa los ajustes");
        assert!(json.contains("\"escala_ui\":\"125\""));
        let leido: Ajustes = serde_json::from_str(&json).expect("lee los ajustes");
        assert_eq!(leido.escala_ui, EscalaInterfaz::P125);

        let antiguo: Ajustes = serde_json::from_str("{}").expect("lee un config antiguo");
        assert_eq!(antiguo.escala_ui, EscalaInterfaz::P100);
        assert_eq!(antiguo.idioma, IdiomaPreferido::Auto);

        // Los valores antiguos del config migran al paso más cercano.
        let legado: Ajustes =
            serde_json::from_str("{\"escala_ui\":\"s\"}").expect("lee la escala antigua");
        assert_eq!(legado.escala_ui, EscalaInterfaz::P90);
        let legado: Ajustes =
            serde_json::from_str("{\"escala_ui\":\"m\"}").expect("lee la escala antigua");
        assert_eq!(legado.escala_ui, EscalaInterfaz::P100);
        let legado: Ajustes =
            serde_json::from_str("{\"escala_ui\":\"l\"}").expect("lee la escala antigua");
        assert_eq!(legado.escala_ui, EscalaInterfaz::P125);

        assert_eq!(EscalaInterfaz::P80.factor(), 0.8);
        assert_eq!(EscalaInterfaz::P90.factor(), 0.9);
        assert_eq!(EscalaInterfaz::P100.factor(), 1.0);
        assert_eq!(EscalaInterfaz::P110.factor(), 1.1);
        assert_eq!(EscalaInterfaz::P125.factor(), 1.25);
        assert_eq!(EscalaInterfaz::P80.siguiente(), EscalaInterfaz::P90);
        assert_eq!(EscalaInterfaz::P125.siguiente(), EscalaInterfaz::P125);
        assert_eq!(EscalaInterfaz::P100.anterior(), EscalaInterfaz::P90);
        assert_eq!(EscalaInterfaz::P80.anterior(), EscalaInterfaz::P80);
        assert_eq!(EscalaInterfaz::desde_indice(99), EscalaInterfaz::P125);
    }
}
