//! Cola de reproducción: una lista de pistas con índice actual.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::coleccion::models::Pista;

/// Cola lineal de pistas (normalmente las de un álbum).
pub struct Cola {
    pistas: Vec<Pista>,
    indice: Option<usize>,
    /// Cambia con cada mutación para invalidar cachés de la cola en la UI.
    version: u64,
}

impl Default for Cola {
    fn default() -> Self {
        Self {
            pistas: Vec::new(),
            indice: None,
            version: 0,
        }
    }
}

impl Cola {
    /// Crea una cola empezando por la primera pista.
    pub fn nueva(pistas: Vec<Pista>) -> Self {
        Self {
            indice: if pistas.is_empty() { None } else { Some(0) },
            pistas,
            version: 1,
        }
    }

    /// Crea una cola con las pistas barajadas y empieza por la primera.
    pub fn aleatoria(pistas: Vec<Pista>) -> Self {
        let mut pistas = pistas;
        barajar(&mut pistas);

        Self {
            indice: if pistas.is_empty() { None } else { Some(0) },
            pistas,
            version: 1,
        }
    }

    /// Versión de la cola para invalidar listados cacheados.
    pub fn version(&self) -> u64 {
        self.version
    }

    fn marcar(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    /// Salta a una pista concreta de la cola.
    pub fn ir_a(&mut self, indice: usize) {
        if indice < self.pistas.len() && self.indice != Some(indice) {
            self.indice = Some(indice);
            self.marcar();
        }
    }

    /// Mueve la pista de `desde` a `hacia`, conservando la pista en curso.
    ///
    /// Devuelve `true` si el orden cambió. El índice actual sigue a su pista:
    /// si era la que se movía, pasa a `hacia`; si otra cruzó por delante o por
    /// detrás, se desplaza una posición para no cambiar lo que está sonando.
    pub fn mover(&mut self, desde: usize, hacia: usize) -> bool {
        if desde == hacia || desde >= self.pistas.len() || hacia >= self.pistas.len() {
            return false;
        }

        let pista = self.pistas.remove(desde);
        self.pistas.insert(hacia, pista);

        if let Some(actual) = self.indice {
            self.indice = Some(if actual == desde {
                hacia
            } else if desde < actual && hacia >= actual {
                actual - 1
            } else if desde > actual && hacia <= actual {
                actual + 1
            } else {
                actual
            });
        }

        self.marcar();
        true
    }

    /// Pista actual, si la hay.
    pub fn actual(&self) -> Option<&Pista> {
        self.indice.and_then(|i| self.pistas.get(i))
    }

    /// Pistas de la cola en su orden actual.
    pub fn pistas(&self) -> &[Pista] {
        &self.pistas
    }

    /// Sustituye las entradas de una pista por su versión recién leída.
    pub fn actualizar_pista(&mut self, pista: &Pista) {
        let mut cambio = false;
        for existente in &mut self.pistas {
            if existente.ruta == pista.ruta {
                *existente = pista.clone();
                cambio = true;
            }
        }
        if cambio {
            self.marcar();
        }
    }

    /// Índice de la pista en curso, si hay cola.
    pub fn indice_actual(&self) -> Option<usize> {
        self.indice
    }

    /// Avanza a la siguiente pista (circular).
    pub fn siguiente(&mut self) -> Option<&Pista> {
        let actual = self.indice?;
        let siguiente = if actual + 1 < self.pistas.len() {
            actual + 1
        } else {
            0
        };
        self.indice = Some(siguiente);
        self.marcar();
        self.actual()
    }

    /// Indica si existe una pista después de la actual, sin envolver.
    pub fn hay_siguiente(&self) -> bool {
        self.indice
            .map_or(false, |actual| actual + 1 < self.pistas.len())
    }

    /// Indica si existe una pista antes de la actual, sin envolver.
    pub fn hay_anterior(&self) -> bool {
        self.indice.map_or(false, |actual| actual > 0)
    }

    /// Reconcilia la cola con la colección recién escaneada.
    ///
    /// `conservar` decide si una entrada sigue siendo válida y `buscar`
    /// devuelve su versión actualizada (o `None` si no hay cambios). Las
    /// entradas que ya no se conservan se quitan en el acto, aunque estén
    /// sonando. Devuelve `true` si se quitó la pista en curso.
    pub fn reconciliar(
        &mut self,
        buscar: impl Fn(&Pista) -> Option<Pista>,
        conservar: impl Fn(&Pista) -> bool,
    ) -> bool {
        let mut era_actual = false;
        let mut indice = 0;
        let mut cambio = false;

        while indice < self.pistas.len() {
            let pista = &self.pistas[indice];

            if !conservar(pista) {
                era_actual |= self.quitar(indice);
                cambio = true;
                continue;
            }

            if let Some(actualizada) = buscar(pista) {
                self.pistas[indice] = actualizada;
                cambio = true;
            }

            indice += 1;
        }

        if cambio {
            self.marcar();
        }
        era_actual
    }

    /// Quita una pista de la cola sin tocar el resto.
    ///
    /// Devuelve `true` si la pista quitada era la que sonaba. En ese caso el
    /// índice queda en la siguiente pista disponible (o en la última) para que
    /// el reproductor pueda detenerse sin perder la cola.
    pub fn quitar(&mut self, indice: usize) -> bool {
        if indice >= self.pistas.len() {
            return false;
        }

        let era_actual = self.indice == Some(indice);
        self.pistas.remove(indice);

        if self.pistas.is_empty() {
            self.indice = None;
        } else if era_actual {
            self.indice = Some(indice.min(self.pistas.len() - 1));
        } else if let Some(actual) = self.indice {
            if indice < actual {
                self.indice = Some(actual - 1);
            }
        }

        self.marcar();
        era_actual
    }

    /// Añade pistas al final de la cola o justo después de la pista en curso.
    ///
    /// Omite la pista que suena y no duplica: una pista que ya estaba en la
    /// cola se mueve a la posición de destino. Devuelve cuántas se añadieron.
    pub fn anadir(&mut self, pistas: Vec<Pista>, tras_actual: bool) -> usize {
        let sonando = self.actual().map(|pista| pista.ruta.clone());
        let mut nuevas: Vec<Pista> = Vec::new();

        for pista in pistas {
            if sonando.as_ref() == Some(&pista.ruta)
                || nuevas.iter().any(|nueva| nueva.ruta == pista.ruta)
            {
                continue;
            }
            nuevas.push(pista);
        }

        if nuevas.is_empty() {
            return 0;
        }

        // Las que ya estaban en la cola se mueven al destino, no se duplican.
        let mut indice = 0;
        while indice < self.pistas.len() {
            if nuevas
                .iter()
                .any(|nueva| nueva.ruta == self.pistas[indice].ruta)
            {
                self.quitar(indice);
            } else {
                indice += 1;
            }
        }

        let destino = if tras_actual {
            self.indice.map_or(self.pistas.len(), |actual| actual + 1)
        } else {
            self.pistas.len()
        };
        let cantidad = nuevas.len();
        for (posicion, pista) in nuevas.into_iter().enumerate() {
            self.pistas.insert(destino + posicion, pista);
        }
        self.marcar();

        cantidad
    }

    /// Retrocede a la pista anterior (circular).
    pub fn anterior(&mut self) -> Option<&Pista> {
        let actual = self.indice?;
        let anterior = if actual > 0 {
            actual - 1
        } else {
            self.pistas.len().saturating_sub(1)
        };
        self.indice = Some(anterior);
        self.marcar();
        self.actual()
    }
}

/// Baraja en sitio con Fisher–Yates.
///
/// El generador es un xorshift64 sembrado con el reloj: evita añadir `rand`
/// solo para barajar una lista que, en el peor caso, tiene unos miles de
/// pistas.
fn barajar(pistas: &mut [Pista]) {
    if pistas.len() < 2 {
        return;
    }

    let mut estado = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duracion| duracion.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        | 1;

    for i in (1..pistas.len()).rev() {
        estado ^= estado << 13;
        estado ^= estado >> 7;
        estado ^= estado << 17;

        let j = (estado % (i as u64 + 1)) as usize;
        pistas.swap(i, j);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::time::Duration;

    fn pista(nombre: &str) -> Pista {
        Pista {
            ruta: PathBuf::from(format!("{nombre}.flac")),
            titulo: nombre.to_string(),
            artista: "Artista".to_string(),
            album: "Álbum".to_string(),
            album_artista: "Artista".to_string(),
            album_artista_tag: String::new(),
            numero: 0,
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

    #[test]
    fn anadir_mueve_duplicados_al_final_y_omite_la_actual() {
        let mut cola = Cola::nueva(vec![pista("uno"), pista("dos"), pista("tres")]);
        cola.ir_a(1);

        let anadidas = cola.anadir(
            vec![pista("tres"), pista("cuatro"), pista("dos")],
            false,
        );

        assert_eq!(anadidas, 2);
        let titulos: Vec<&str> = cola.pistas().iter().map(|p| p.titulo.as_str()).collect();
        assert_eq!(titulos, ["uno", "dos", "tres", "cuatro"]);
        assert_eq!(cola.indice_actual(), Some(1));
        assert_eq!(cola.actual().map(|p| p.titulo.as_str()), Some("dos"));
    }

    #[test]
    fn anadir_despues_de_la_actual_inserta_a_continuacion() {
        let mut cola = Cola::nueva(vec![pista("uno"), pista("dos"), pista("tres")]);
        cola.ir_a(0);

        let anadidas = cola.anadir(vec![pista("cuatro"), pista("tres")], true);

        assert_eq!(anadidas, 2);
        let titulos: Vec<&str> = cola.pistas().iter().map(|p| p.titulo.as_str()).collect();
        assert_eq!(titulos, ["uno", "cuatro", "tres", "dos"]);
        assert_eq!(cola.indice_actual(), Some(0));
    }

    #[test]
    fn reconciliar_quita_ausentes_y_actualiza_las_que_siguen() {
        let mut cola = Cola::nueva(vec![pista("uno"), pista("dos"), pista("tres")]);
        cola.ir_a(1);

        let mut actualizada = pista("dos");
        actualizada.titulo = "Dos (nuevo)".to_string();
        let mapa = HashMap::from([(actualizada.ruta.clone(), actualizada)]);

        let era_actual = cola.reconciliar(
            |entrada| mapa.get(&entrada.ruta).cloned(),
            |entrada| entrada.ruta != PathBuf::from("uno.flac"),
        );

        assert!(!era_actual);
        assert_eq!(cola.pistas().len(), 2);
        assert_eq!(cola.actual().map(|p| p.titulo.as_str()), Some("Dos (nuevo)"));
        assert_eq!(cola.indice_actual(), Some(0));
    }

    #[test]
    fn reconciliar_avisa_si_quita_la_pista_en_curso() {
        let mut cola = Cola::nueva(vec![pista("uno"), pista("dos")]);
        cola.ir_a(1);

        let era_actual = cola.reconciliar(|_| None, |entrada| {
            entrada.ruta != PathBuf::from("dos.flac")
        });

        assert!(era_actual);
        assert_eq!(cola.pistas().len(), 1);
        assert_eq!(cola.indice_actual(), Some(0));
    }
}
