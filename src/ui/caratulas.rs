//! Carátulas del shell GPUI: imagen de disco o respaldo con el icono de curvas.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Div, ElementId, Entity, Hsla,
    ImageAssetLoader, ImageCache, ImageCacheError, ImageCacheItem, ObjectFit, RenderImage, Resource,
    Window, div, ease_out_quint, hash, img, svg,
};
use crate::comps::tokens::px;

use crate::comps::tokens::texto_tenue;
use crate::recursos::RUTA_ICONO_CURVAS;

/// Radio de las esquinas de la portada.
pub const RADIO_PORTADA: f32 = 6.0;

/// Presupuesto de carátulas decodificadas en memoria.
///
/// Con miniaturas de 192 px (~0,14 MB) caben ~110; una ventana grande o con
/// zoom reducido puede mostrar más, así que las carátulas visibles en la
/// rejilla nunca se expulsan (el presupuesto es blando mientras tanto). Al
/// expulsar se llama a `drop_image` para liberar también el sprite del atlas.
/// Las incrustadas (casete) no pasan por aquí.
const PRESUPUESTO_BYTES: usize = 16 * 1024 * 1024;
/// Reintento de una carátula que falló al decodificar.
const REINTENTO_FALLO: Duration = Duration::from_secs(2);
/// Fundido de entrada de la carátula al aparecer en pantalla.
const MS_FUNDIDO_PORTADA: u64 = 320;

/// Caché acotado por bytes para las imágenes del shell.
///
/// GPUI, sin un `ImageCache`, acumula en `App` cada imagen decodificada hasta
/// que se llame a `remove_asset`, y nunca lo hace. Este caché FIFO mantiene
/// como mucho `PRESUPUESTO_BYTES` y libera RGBA y atlas al expulsar.
pub struct CacheCaratulas {
    items: HashMap<u64, ImageCacheItem>,
    bytes: HashMap<u64, usize>,
    orden: VecDeque<u64>,
    total: usize,
    fallos: HashMap<u64, Instant>,
    fijadas: HashSet<u64>,
    /// Carátulas pintadas en el render actual de la rejilla de álbumes.
    visibles: HashSet<u64>,
}

fn recurso_de_ruta(ruta: &PathBuf) -> Resource {
    Resource::Path(Arc::from(ruta.as_path()))
}

fn clave_de_ruta(ruta: &PathBuf) -> u64 {
    hash(&recurso_de_ruta(ruta))
}

impl CacheCaratulas {
    /// Crea el caché para registrarlo en `App`.
    pub fn nueva(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            items: HashMap::new(),
            bytes: HashMap::new(),
            orden: VecDeque::new(),
            total: 0,
            fallos: HashMap::new(),
            fijadas: HashSet::new(),
            visibles: HashSet::new(),
        })
    }

    /// Marca las carátulas de la rejilla que se están pintando ahora: no se
    /// expulsan aunque el total supere el presupuesto.
    pub fn marcar_visibles(&mut self, rutas: &[PathBuf]) {
        self.visibles.clear();
        self.visibles
            .extend(rutas.iter().map(clave_de_ruta));
    }

    pub fn limpiar_visibles(&mut self) {
        self.visibles.clear();
    }

    /// Vacía el caché liberando las texturas de todas las carátulas.
    pub fn limpiar(&mut self, cx: &mut App) {
        for (_, item) in std::mem::take(&mut self.items) {
            if let Some(Ok(imagen)) = item.get() {
                cx.drop_image(imagen, None);
            }
        }
        self.bytes.clear();
        self.orden.clear();
        self.fallos.clear();
        self.fijadas.clear();
        self.visibles.clear();
        self.total = 0;
    }

    /// Protege una carátula de la expulsión (la pista en curso).
    pub fn fijar(&mut self, ruta: &PathBuf) {
        self.fijadas.insert(clave_de_ruta(ruta));
    }

    /// Suelta una carátula fijada; si solo estaba precargada y nunca se
    /// pintó, la descarta para no retener memoria sin usar.
    pub fn desfijar(&mut self, ruta: &PathBuf) {
        let clave = clave_de_ruta(ruta);
        self.fijadas.remove(&clave);
        if self.items.contains_key(&clave) && !self.bytes.contains_key(&clave) {
            self.items.remove(&clave);
        }
    }

    /// Descarta una carátula aunque esté pintada: la saca del caché y libera
    /// su RGBA y su tile del atlas. La usa la portada grande al quedar como
    /// antepasada.
    pub fn eliminar(&mut self, ruta: &PathBuf, cx: &mut App) {
        let clave = clave_de_ruta(ruta);
        self.fijadas.remove(&clave);
        self.visibles.remove(&clave);
        self.fallos.remove(&clave);
        self.orden.retain(|otra| *otra != clave);
        if let Some(bytes) = self.bytes.remove(&clave) {
            self.total = self.total.saturating_sub(bytes);
        }
        if let Some(item) = self.items.remove(&clave)
            && let Some(Ok(imagen)) = item.get()
        {
            cx.drop_image(imagen, None);
        }
    }

    /// Empieza a decodificar una carátula antes de que se muestre.
    pub fn precargar(&mut self, ruta: &PathBuf, cx: &mut App) {
        let recurso = recurso_de_ruta(ruta);
        let clave = hash(&recurso);
        if self.items.contains_key(&clave) {
            return;
        }
        if let Some(instante) = self.fallos.get(&clave) {
            if instante.elapsed() < REINTENTO_FALLO {
                return;
            }
            self.fallos.remove(&clave);
        }
        self.items.insert(clave, ImageCacheItem::new(&recurso, cx));
    }

    fn bytes_de(imagen: &Arc<RenderImage>) -> usize {
        (0..imagen.frame_count())
            .map(|frame| {
                let lado = imagen.size(frame);
                (lado.width.0.max(0) as usize) * (lado.height.0.max(0) as usize) * 4
            })
            .sum()
    }

    fn protegida(&self, clave: u64) -> bool {
        self.fijadas.contains(&clave) || self.visibles.contains(&clave)
    }

    /// Expulsa las carátulas más antiguas hasta volver al presupuesto.
    fn recortar(&mut self, window: &mut Window, cx: &mut App) {
        let mut intentos = self.orden.len();
        while self.total > PRESUPUESTO_BYTES && intentos > 0 {
            intentos -= 1;
            let Some(clave) = self.orden.pop_front() else {
                break;
            };
            if self.protegida(clave) {
                self.orden.push_back(clave);
                continue;
            }
            let Some(item) = self.items.remove(&clave) else {
                continue;
            };
            if let Some(bytes) = self.bytes.remove(&clave) {
                self.total = self.total.saturating_sub(bytes);
            }
            if let Some(Ok(imagen)) = item.get() {
                cx.drop_image(imagen, Some(window));
            }
        }
    }
}

impl ImageCache for CacheCaratulas {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        // Las capas incrustadas del casete no son carátulas: van al caché de
        // assets de GPUI, que no expulsa.
        if matches!(resource, Resource::Embedded(_)) {
            return window.use_asset::<ImageAssetLoader>(resource, cx);
        }

        let clave = hash(resource);

        if !self.items.contains_key(&clave) {
            if let Some(instante) = self.fallos.get(&clave) {
                if instante.elapsed() < REINTENTO_FALLO {
                    return None;
                }
                self.fallos.remove(&clave);
            }
            self.items
                .insert(clave, ImageCacheItem::new(resource, cx));
        }

        let resultado = self
            .items
            .get(&clave)
            .and_then(|item| item.use_image(window));

        match resultado {
            None => None,
            Some(Ok(imagen)) => {
                if !self.bytes.contains_key(&clave) {
                    let bytes = Self::bytes_de(&imagen);
                    self.bytes.insert(clave, bytes);
                    self.total = self.total.saturating_add(bytes);
                    self.orden.push_back(clave);
                    self.recortar(window, cx);
                }
                Some(Ok(imagen))
            }
            Some(Err(error)) => {
                self.items.remove(&clave);
                if let Some(bytes) = self.bytes.remove(&clave) {
                    self.total = self.total.saturating_sub(bytes);
                }
                self.orden.retain(|otra| *otra != clave);
                self.fallos.insert(clave, Instant::now());
                Some(Err(error))
            }
        }
    }
}

/// Rota la portada grande de la pista en curso: conserva la actual y la
/// anterior (volver atrás no la recodifica) y devuelve la antepasada que sale
/// para liberarla. Si se vuelve a la anterior, ambas intercambian su papel.
pub fn rotar_grande(
    actual: Option<PathBuf>,
    anterior: Option<PathBuf>,
    nuevo: Option<PathBuf>,
) -> (Option<PathBuf>, Option<PathBuf>, Option<PathBuf>) {
    if nuevo == actual {
        return (actual, anterior, None);
    }
    if nuevo.is_some() && nuevo == anterior {
        return (nuevo, actual, None);
    }
    // La actual pasa a anterior; la vieja anterior deja de estar a mano.
    let a_liberar = anterior.filter(|vieja| {
        Some(vieja) != nuevo.as_ref() && Some(vieja) != actual.as_ref()
    });
    (nuevo, actual, a_liberar)
}

/// Identificador estable de la animación de entrada de una carátula.
pub fn id_fundido(caratula: &PathBuf) -> ElementId {
    ElementId::named_usize("portada", hash(caratula) as usize)
}

/// Animación de entrada suave de una carátula (respeta `reduce_motion`).
pub fn animacion_fundido() -> Animation {
    Animation::new(Duration::from_millis(MS_FUNDIDO_PORTADA)).with_easing(ease_out_quint())
}

/// Portada cuadrada de `lado` px con respaldo sólido o icono de curvas.
pub fn portada(caratula: Option<&PathBuf>, lado: f32, fondo: Hsla) -> Div {
    portada_con_fundido(caratula, lado, fondo, true)
}

/// Portada que aparece sin fundido de entrada (p. ej. una tarjeta que ya se veía
/// en el fantasma de arrastre y no debe parpadear al aterrizar).
pub fn portada_sin_fundido(caratula: Option<&PathBuf>, lado: f32, fondo: Hsla) -> Div {
    portada_con_fundido(caratula, lado, fondo, false)
}

fn portada_con_fundido(
    caratula: Option<&PathBuf>,
    lado: f32,
    fondo: Hsla,
    animar: bool,
) -> Div {
    let base = div()
        .relative()
        .size(px(lado))
        .flex_shrink_0()
        .rounded(px(RADIO_PORTADA))
        .overflow_hidden()
        .bg(fondo);

    let Some(ruta) = caratula else {
        return base.child(icono_curvas(lado));
    };

    let imagen = img(ruta.clone())
        .size_full()
        .rounded(px(RADIO_PORTADA))
        .object_fit(ObjectFit::Cover)
        .with_fallback(move || icono_curvas(lado));
    let imagen: AnyElement = if animar {
        imagen
            .with_animation(id_fundido(ruta), animacion_fundido(), |el, progreso| {
                el.opacity(progreso)
            })
            .into_any_element()
    } else {
        imagen.into_any_element()
    };

    base.child(
        // `img` pinta su bitmap sin heredar el recorte redondeado del padre;
        // el radio va también en la propia imagen para que la esquina se
        // redondee de verdad.
        imagen,
    )
}

/// Portada circular de la rejilla y la cabecera de artistas.
pub fn portada_circular(caratula: &PathBuf, lado: f32, fondo: Hsla) -> Div {
    div()
        .relative()
        .size(px(lado))
        .flex_shrink_0()
        .rounded_full()
        .overflow_hidden()
        .bg(fondo)
        .child(
            img(caratula.clone())
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Cover)
                .with_animation(id_fundido(caratula), animacion_fundido(), |el, progreso| {
                    el.opacity(progreso)
                }),
        )
}

/// Portada cuadrada con esquinas pixeladas. Sin carátula pinta `icono` sobre
/// `fondo`; con carátula recorta las esquinas con `fondo_pagina` al pintar.
pub fn portada_pixelada(
    caratula: Option<&PathBuf>,
    lado: f32,
    fondo: Hsla,
    fondo_pagina: Hsla,
    icono: &'static str,
    color_icono: Hsla,
) -> Div {
    use crate::comps::pintura::recorte_esquinas_pixeladas;

    let paso = crate::tema::RECORTE_BOTON_GRANDE;
    let base = div()
        .relative()
        .size(px(lado))
        .flex_shrink_0()
        .bg(fondo);
    let Some(ruta) = caratula else {
        return base
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path(icono)
                            .size(px((lado * 0.25).clamp(24.0, 48.0)))
                            .text_color(color_icono),
                    ),
            )
            .child(recorte_esquinas_pixeladas(fondo_pagina, paso));
    };

    base.child(
        img(ruta.clone())
            .size_full()
            .object_fit(ObjectFit::Cover)
            .with_animation(id_fundido(ruta), animacion_fundido(), |el, progreso| {
                el.opacity(progreso)
            }),
    )
    .child(recorte_esquinas_pixeladas(fondo_pagina, paso))
}

/// Portada con marco de 2 px del acento dibujado por fuera, sin cambiar el
/// tamaño de maquetación de la portada.
pub fn portada_con_marco(
    caratula: Option<&PathBuf>,
    lado: f32,
    borde: Hsla,
    fondo: Hsla,
) -> Div {
    div()
        .relative()
        .flex_shrink_0()
        .child(portada(caratula, lado, fondo))
        .child(
            div()
                .absolute()
                .inset(px(-2.0))
                .rounded(px(8.0))
                .border_2()
                .border_color(borde),
        )
}

/// Icono de curvas centrado para un álbum sin carátula.
pub fn icono_curvas(lado: f32) -> AnyElement {
    let lado_icono = (lado * 0.15).clamp(24.0, 72.0);
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path(RUTA_ICONO_CURVAS)
                .size(px(lado_icono))
                .text_color(texto_tenue()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::rotar_grande;
    use std::path::{Path, PathBuf};

    fn ruta(nombre: &str) -> Option<PathBuf> {
        Some(PathBuf::from(nombre))
    }

    fn como_refs(
        estado: &(Option<PathBuf>, Option<PathBuf>, Option<PathBuf>),
    ) -> (Option<&Path>, Option<&Path>, Option<&Path>) {
        (estado.0.as_deref(), estado.1.as_deref(), estado.2.as_deref())
    }

    #[test]
    fn la_portada_grande_conserva_actual_y_anterior_y_libera_la_antepasada() {
        let mut estado = rotar_grande(None, None, ruta("a"));
        assert_eq!(como_refs(&estado), (Some(Path::new("a")), None, None));

        estado = rotar_grande(estado.0, estado.1, ruta("b"));
        assert_eq!(como_refs(&estado), (Some(Path::new("b")), Some(Path::new("a")), None));

        estado = rotar_grande(estado.0, estado.1, ruta("c"));
        assert_eq!(
            como_refs(&estado),
            (Some(Path::new("c")), Some(Path::new("b")), Some(Path::new("a")))
        );

        // Volver a la anterior no libera nada: intercambian su papel.
        estado = rotar_grande(estado.0, estado.1, ruta("b"));
        assert_eq!(como_refs(&estado), (Some(Path::new("b")), Some(Path::new("c")), None));

        // Repetir la pista actual no rota ni libera.
        estado = rotar_grande(estado.0, estado.1, ruta("b"));
        assert_eq!(como_refs(&estado), (Some(Path::new("b")), Some(Path::new("c")), None));

        // Quedarse sin portada: la actual pasa a anterior y sale la antepasada.
        estado = rotar_grande(estado.0, estado.1, None);
        assert_eq!(como_refs(&estado), (None, Some(Path::new("b")), Some(Path::new("c"))));
    }

    #[test]
    fn las_caratulas_visibles_no_se_expulsan() {
        let mut cache = super::CacheCaratulas {
            items: Default::default(),
            bytes: Default::default(),
            orden: Default::default(),
            fallos: Default::default(),
            fijadas: Default::default(),
            visibles: Default::default(),
            total: 0,
        };
        let ruta = PathBuf::from("portada");
        cache.marcar_visibles(std::slice::from_ref(&ruta));
        let clave = super::clave_de_ruta(&ruta);
        assert!(cache.protegida(clave));
        // Reemplaza la selección anterior y se limpia al salir de la rejilla.
        let otra = PathBuf::from("otra");
        cache.marcar_visibles(std::slice::from_ref(&otra));
        assert!(!cache.protegida(clave));
        assert!(cache.protegida(super::clave_de_ruta(&otra)));
        cache.limpiar_visibles();
        assert!(!cache.protegida(super::clave_de_ruta(&otra)));
    }
}
