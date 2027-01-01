//! Listas de reproducción propias.
//!
//! A diferencia de `favoritos` (una única playlist M3U8), aquí conviven varias
//! listas con nombre, fecha de creación y orden manual de sus pistas. Se
//! guardan en `listas.json` dentro de la carpeta de datos, con la escritura
//! atómica de [`crate::utils::persistencia`].

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::coleccion::favoritos::clave_ruta;
use crate::utils::formatear::fecha_civil;
use crate::utils::persistencia;

/// Nombre del archivo dentro de la carpeta de datos.
pub const NOMBRE_ARCHIVO: &str = "listas.json";

/// Una lista de reproducción creada por el usuario.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lista {
    /// Identificador estable: la vista de detalle y los menús lo usan para
    /// sobrevivir a renombrados y reordenaciones.
    pub id: u64,
    pub nombre: String,
    /// Nombre del JPEG de la portada dentro de [`carpeta_caratulas_listas`].
    /// Vacío: la lista no tiene carátula propia.
    #[serde(default)]
    pub caratula: Option<String>,
    /// Fecha de creación ya formateada (`dd/mm/aaaa`).
    #[serde(default)]
    pub creada: String,
    /// Pistas en el orden en que las colocó el usuario.
    #[serde(default)]
    pub pistas: Vec<PathBuf>,
}

impl Lista {
    /// Ruta absoluta del JPEG de la portada, si existe en disco.
    ///
    /// Se comprueba el archivo: una carpeta de datos movida o un JPG borrado a
    /// mano deben caer al icono de respaldo, no pintar un hueco en blanco.
    pub fn caratula_ruta(&self) -> Option<PathBuf> {
        let nombre = self.caratula.as_deref()?;
        let ruta = carpeta_caratulas_listas()?.join(nombre);
        ruta.is_file().then_some(ruta)
    }
}

/// Carpeta de las portadas de las listas.
///
/// Vive en los datos y no en la caché: la carátula es información del usuario
/// y «Borrar caché y letras» no debe llevársela.
pub fn carpeta_caratulas_listas() -> Option<PathBuf> {
    crate::utils::persistencia::carpeta_datos().map(|base| base.join("caratulas_listas"))
}

/// Copia el borrador a la carpeta de datos y devuelve su nombre de archivo.
///
/// El nombre viene del contenido (`<hash>.jpg`), así que reemplazar una portada
/// siempre deja una ruta nueva y ninguna textura vieja en la caché de imágenes.
pub fn guardar_caratula(origen: &Path) -> Result<String> {
    let carpeta = carpeta_caratulas_listas()
        .ok_or_else(|| anyhow::anyhow!("no hay carpeta de datos"))?;
    let nombre = origen
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("el borrador no tiene nombre"))?
        .to_string_lossy()
        .into_owned();

    std::fs::create_dir_all(&carpeta)?;

    let destino = carpeta.join(&nombre);
    if !destino.exists() {
        // Copia con temporal y renombrado: nunca queda un JPG a medias con el
        // nombre definitivo (ese nombre es el hash de su contenido).
        let temporal = destino.with_file_name(format!("{nombre}.tmp"));
        std::fs::copy(origen, &temporal)?;
        std::fs::rename(&temporal, &destino)?;
    }

    Ok(nombre)
}

/// Borra el JPEG de una portada. No falla si ya no está.
pub fn borrar_caratula(nombre: &str) {
    if let Some(carpeta) = carpeta_caratulas_listas() {
        let _ = std::fs::remove_file(carpeta.join(nombre));
    }
}

/// Conjunto de listas del usuario.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Listas {
    #[serde(default)]
    pub listas: Vec<Lista>,
    /// Siguiente identificador disponible; nunca se reutiliza.
    #[serde(default)]
    next_id: u64,
    /// Cambia con cada alta, baja, edición o reordenación para invalidar cachés.
    #[serde(skip)]
    version: u64,
}

impl Listas {
    /// Carga las listas guardadas; si no existen o no se pueden leer, quedan
    /// vacías.
    pub fn cargar() -> Self {
        let mut listas: Self = persistencia::leer_json(NOMBRE_ARCHIVO).unwrap_or_default();
        listas.ajustar_next_id();
        listas
    }

    /// Sube `next_id` por encima del mayor id guardado. Un archivo antiguo o
    /// editado a mano puede venir sin el campo (`serde(default)` lo deja en 0) y
    /// `crear` repetiría un identificador ya existente.
    fn ajustar_next_id(&mut self) {
        if let Some(maximo) = self.listas.iter().map(|lista| lista.id).max() {
            self.next_id = self.next_id.max(maximo.saturating_add(1));
        }
    }

    /// Escribe las listas en disco de forma atómica.
    pub fn guardar(&self) -> Result<()> {
        persistencia::escribir_json(NOMBRE_ARCHIVO, self)
    }

    /// Versión de las listas para invalidar listados y recuentos cacheados.
    pub fn version(&self) -> u64 {
        self.version
    }

    fn cambio(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    /// Crea una lista vacía y devuelve su identificador.
    pub fn crear(&mut self, nombre: String) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.listas.push(Lista {
            id,
            nombre,
            caratula: None,
            creada: fecha_hoy(),
            pistas: Vec::new(),
        });
        self.cambio();
        id
    }

    pub fn obtener(&self, id: u64) -> Option<&Lista> {
        self.listas.iter().find(|lista| lista.id == id)
    }

    /// Cambia el nombre de una lista. Devuelve `true` si existía.
    pub fn renombrar(&mut self, id: u64, nombre: String) -> bool {
        let Some(lista) = self.listas.iter_mut().find(|lista| lista.id == id) else {
            return false;
        };
        lista.nombre = nombre;
        self.cambio();
        true
    }

    /// Fija o quita la portada de una lista. Devuelve `true` si existía.
    ///
    /// El JPEG anterior se borra si ninguna otra lista usa el mismo archivo
    /// (dos listas pueden compartir la misma imagen: su nombre es el hash del
    /// contenido).
    pub fn fijar_caratula(&mut self, id: u64, caratula: Option<String>) -> bool {
        let anterior = {
            let Some(lista) = self.listas.iter_mut().find(|lista| lista.id == id) else {
                return false;
            };
            std::mem::replace(&mut lista.caratula, caratula)
        };

        if let Some(anterior) = anterior {
            let en_uso = self
                .listas
                .iter()
                .any(|otra| otra.caratula.as_deref() == Some(anterior.as_str()));
            if !en_uso {
                borrar_caratula(&anterior);
            }
        }
        self.cambio();

        true
    }

    /// Elimina una lista y su portada. Devuelve `true` si existía.
    pub fn borrar(&mut self, id: u64) -> bool {
        let Some(indice) = self.listas.iter().position(|lista| lista.id == id) else {
            return false;
        };

        let lista = self.listas.remove(indice);
        if let Some(nombre) = lista.caratula {
            let en_uso = self
                .listas
                .iter()
                .any(|otra| otra.caratula.as_deref() == Some(nombre.as_str()));
            if !en_uso {
                borrar_caratula(&nombre);
            }
        }
        self.cambio();

        true
    }

    /// Indica si la pista ya está en una lista concreta.
    pub fn contiene(&self, id: u64, ruta: &Path) -> bool {
        let Some(lista) = self.obtener(id) else {
            return false;
        };
        let clave = clave_ruta(ruta);
        lista.pistas.iter().any(|pista| clave_ruta(pista) == clave)
    }

    /// Quita varias pistas de una lista sin tocar el orden del resto.
    ///
    /// Devuelve cuántas se quitaron.
    pub fn quitar_muchas(&mut self, id: u64, rutas: &[PathBuf]) -> usize {
        let Some(lista) = self.listas.iter_mut().find(|lista| lista.id == id) else {
            return 0;
        };
        let claves: HashSet<String> = rutas.iter().map(|ruta| clave_ruta(ruta)).collect();
        let antes = lista.pistas.len();
        lista.pistas.retain(|pista| !claves.contains(&clave_ruta(pista)));
        let quitadas = antes - lista.pistas.len();
        if quitadas > 0 {
            self.cambio();
        }
        quitadas
    }

    /// Añade varias pistas sin duplicar (ni entre ellas ni con las que ya
    /// estaban).
    ///
    /// Devuelve `None` si la lista no existe y, si existe, cuántas quedaron
    /// añadidas.
    pub fn anadir_muchas(&mut self, id: u64, rutas: &[PathBuf]) -> Option<usize> {
        let lista = self.listas.iter_mut().find(|lista| lista.id == id)?;
        let mut claves: HashSet<String> = lista
            .pistas
            .iter()
            .map(|ruta| clave_ruta(ruta))
            .collect();
        let antes = lista.pistas.len();

        for ruta in rutas {
            if claves.insert(clave_ruta(ruta)) {
                lista.pistas.push(ruta.clone());
            }
        }
        let anadidas = lista.pistas.len() - antes;
        if anadidas > 0 {
            self.cambio();
        }

        Some(anadidas)
    }

    /// Identificador de la lista con ese nombre (sin distinguir mayúsculas ni
    /// espacios sobrantes).
    pub fn id_por_nombre(&self, nombre: &str) -> Option<u64> {
        let buscado = nombre.trim().to_lowercase();
        self.listas
            .iter()
            .find(|lista| lista.nombre.trim().to_lowercase() == buscado)
            .map(|lista| lista.id)
    }

    /// Importa una playlist: si ya existe una lista con ese nombre le añade las
    /// pistas (sin duplicar) y, si no, la crea.
    ///
    /// Devuelve el identificador, cuántas pistas quedaron añadidas y si la
    /// lista se creó en esta llamada.
    pub fn importar_nombrada(&mut self, nombre: &str, rutas: &[PathBuf]) -> (u64, usize, bool) {
        let nombre = nombre.trim();

        if let Some(id) = self.id_por_nombre(nombre) {
            let anadidas = self.anadir_muchas(id, rutas).unwrap_or(0);
            (id, anadidas, false)
        } else {
            let id = self.crear(nombre.to_string());
            let anadidas = self.anadir_muchas(id, rutas).unwrap_or(0);
            (id, anadidas, true)
        }
    }

    /// Quita la pista en la posición `indice` de una lista. Devuelve `true` si
    /// la posición existía.
    #[cfg(test)]
    pub fn quitar(&mut self, id: u64, indice: usize) -> bool {
        let Some(lista) = self.listas.iter_mut().find(|lista| lista.id == id) else {
            return false;
        };
        if indice >= lista.pistas.len() {
            return false;
        }
        lista.pistas.remove(indice);
        true
    }

    /// Mueve una pista dentro de su lista conservando el resto del orden.
    pub fn mover(&mut self, id: u64, desde: usize, hacia: usize) -> bool {
        let Some(lista) = self.listas.iter_mut().find(|lista| lista.id == id) else {
            return false;
        };
        let total = lista.pistas.len();
        if desde >= total || hacia >= total || desde == hacia {
            return false;
        }

        let pista = lista.pistas.remove(desde);
        lista.pistas.insert(hacia, pista);
        self.cambio();
        true
    }

    /// Retira todas las apariciones de una ruta (al borrar el archivo).
    /// Devuelve `true` si alguna lista cambió.
    pub fn quitar_ruta(&mut self, ruta: &Path) -> bool {
        let clave = clave_ruta(ruta);
        let mut cambio = false;

        for lista in &mut self.listas {
            let antes = lista.pistas.len();
            lista.pistas.retain(|pista| clave_ruta(pista) != clave);
            cambio |= lista.pistas.len() != antes;
        }
        if cambio {
            self.cambio();
        }

        cambio
    }
}

/// Fecha de hoy como `dd/mm/aaaa`.
fn fecha_hoy() -> String {
    let dias = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duracion| (duracion.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    let (anio, mes, dia) = fecha_civil(dias);
    format!("{dia:02}/{mes:02}/{anio}")
}

/// Nombre de archivo seguro a partir del nombre visible de una lista.
pub fn nombre_archivo(nombre: &str) -> String {
    let limpio: String = nombre
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '-'
            } else {
                c
            }
        })
        .collect();
    let limpio = limpio.trim_end_matches(|c| c == '.' || c == ' ').trim();
    if limpio.is_empty() {
        "Retroly-lista".to_string()
    } else if es_nombre_reservado(limpio) {
        // Windows no permite crear `CON`, `NUL`, `COM1`… aunque lleven extensión.
        format!("{limpio}-lista")
    } else {
        limpio.to_string()
    }
}

/// ¿El nombre coincide con un dispositivo reservado de Windows?
fn es_nombre_reservado(nombre: &str) -> bool {
    let base = nombre
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();

    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefijo| {
            base.strip_prefix(prefijo).is_some_and(|numero| {
                matches!(
                    numero,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
                )
            })
        })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lista_de(listas: &Listas, id: u64) -> &[PathBuf] {
        &listas.obtener(id).expect("la lista existe").pistas
    }

    #[test]
    fn la_portada_de_una_lista_sobrevive_al_json() {
        let texto = r#"{"listas":[{"id":1,"nombre":"A","caratula":"abc.jpg"}]}"#;
        let mut listas: Listas = serde_json::from_str(texto).expect("deserializa las listas");

        assert_eq!(
            listas.obtener(1).and_then(|lista| lista.caratula.as_deref()),
            Some("abc.jpg")
        );
        assert!(listas.fijar_caratula(1, None));
        assert!(
            listas
                .obtener(1)
                .expect("la lista existe")
                .caratula
                .is_none()
        );
        assert!(!listas.fijar_caratula(99, None));
    }

    #[test]
    fn nombre_archivo_evita_dispositivos_de_windows() {
        assert_eq!(nombre_archivo("CON"), "CON-lista");
        assert_eq!(nombre_archivo("com1"), "com1-lista");
        assert_eq!(nombre_archivo("NUL.txt"), "NUL.txt-lista");
        assert_eq!(nombre_archivo("Mi lista"), "Mi lista");
    }

    #[test]
    fn importar_fusiona_por_nombre_sin_duplicar() {
        let mut listas = Listas::default();
        let rock = PathBuf::from("Musica/rock.mp3");
        let jazz = PathBuf::from("Musica/jazz.mp3");

        let (id, anadidas, creada) =
            listas.importar_nombrada("Rock", std::slice::from_ref(&rock));
        assert!(creada);
        assert_eq!(anadidas, 1);

        // Mismo nombre con espacios y otra caja: se fusiona y no se repite
        // la pista que ya estaba.
        let (mismo_id, anadidas, creada) =
            listas.importar_nombrada("  rock ", &[rock.clone(), jazz.clone()]);
        assert!(!creada);
        assert_eq!(mismo_id, id);
        assert_eq!(anadidas, 1);
        assert_eq!(lista_de(&listas, id), [rock, jazz]);
    }

    #[test]
    fn mover_y_quitar_conservan_el_orden_manual() {
        let mut listas = Listas::default();
        let a = PathBuf::from("a.mp3");
        let b = PathBuf::from("b.mp3");
        let c = PathBuf::from("c.mp3");
        let id = listas.crear("Lista".to_string());
        assert_eq!(listas.anadir_muchas(id, &[a.clone(), b.clone(), c.clone()]), Some(3));

        assert!(listas.mover(id, 2, 0));
        assert_eq!(lista_de(&listas, id), [c.clone(), a.clone(), b.clone()]);

        // Destinos fuera de rango no cambian el orden.
        assert!(!listas.mover(id, 0, 3));
        assert!(!listas.mover(id, 9, 0));
        assert_eq!(lista_de(&listas, id), [c.clone(), a.clone(), b.clone()]);

        assert!(listas.quitar(id, 1));
        assert_eq!(lista_de(&listas, id), [c, b]);
    }

    #[test]
    fn quitar_muchas_conserva_el_resto_y_cuenta_las_quitadas() {
        let mut listas = Listas::default();
        let a = PathBuf::from("a.mp3");
        let b = PathBuf::from("b.mp3");
        let c = PathBuf::from("c.mp3");
        let id = listas.crear("Lista".to_string());
        listas.anadir_muchas(id, &[a.clone(), b.clone(), c.clone()]);

        assert!(listas.contiene(id, &a));
        assert!(!listas.contiene(id, &PathBuf::from("fuera.mp3")));
        assert_eq!(
            listas.quitar_muchas(id, &[a.clone(), c.clone(), PathBuf::from("fuera.mp3")]),
            2
        );
        assert_eq!(lista_de(&listas, id), [b]);
        assert_eq!(listas.quitar_muchas(id, &[a]), 0);
    }

    #[test]
    fn quitar_ruta_la_retira_de_todas_las_listas() {
        let mut listas = Listas::default();
        let ruta = PathBuf::from("Musica/compartida.mp3");
        let otra = PathBuf::from("Musica/otra.mp3");
        let primera = listas.crear("A".to_string());
        let segunda = listas.crear("B".to_string());
        listas.anadir_muchas(primera, &[ruta.clone(), otra.clone()]);
        listas.anadir_muchas(segunda, std::slice::from_ref(&ruta));

        assert!(listas.quitar_ruta(&ruta));
        assert_eq!(lista_de(&listas, primera), [otra]);
        assert!(lista_de(&listas, segunda).is_empty());
        assert!(!listas.quitar_ruta(&ruta));
    }

    #[test]
    fn la_version_cambia_con_cada_edicion() {
        let mut listas = Listas::default();
        let ruta = PathBuf::from("Musica/tema.mp3");
        let inicial = listas.version();
        let id = listas.crear("A".to_string());
        let tras_crear = listas.version();
        assert_ne!(tras_crear, inicial);

        listas.anadir_muchas(id, std::slice::from_ref(&ruta));
        let tras_anadir = listas.version();
        assert_ne!(tras_anadir, tras_crear);

        listas.renombrar(id, "B".to_string());
        let tras_renombrar = listas.version();
        assert_ne!(tras_renombrar, tras_anadir);

        assert!(listas.borrar(id));
        assert_ne!(listas.version(), tras_renombrar);
    }

    #[test]
    fn los_identificadores_no_se_reutilizan() {
        let mut listas = Listas::default();
        let primero = listas.crear("A".to_string());
        assert!(listas.borrar(primero));

        let segundo = listas.crear("B".to_string());
        assert_ne!(segundo, primero);
    }

    #[test]
    fn un_archivo_sin_next_id_no_repite_identificadores() {
        // Sin el campo, `next_id` arranca en 0 y `crear` reutilizaría un id.
        let texto = r#"{"listas":[{"id":3,"nombre":"A"},{"id":7,"nombre":"B"}]}"#;
        let mut listas: Listas = serde_json::from_str(texto).expect("deserializa las listas");
        listas.ajustar_next_id();

        assert_eq!(listas.crear("C".to_string()), 8);
    }

    #[test]
    fn el_serializado_conserva_el_siguiente_identificador() {
        // `guardar` y `cargar` usan este mismo serde: el contador de ids debe
        // sobrevivir al ciclo para no repetir un id tras reiniciar.
        let mut listas = Listas::default();
        let primero = listas.crear("A".to_string());

        let texto = serde_json::to_string(&listas).expect("serializa las listas");
        let mut leidas: Listas = serde_json::from_str(&texto).expect("deserializa las listas");

        assert_eq!(leidas.crear("B".to_string()), primero.wrapping_add(1));
    }
}
