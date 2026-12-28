//! Paleta Material 3 derivada de la carátula de un álbum.
//!
//! El color dominante se extrae con `QuantizerCelebi` + `Score` (utilidades
//! oficiales de Material Color) y con él se genera un esquema para cada
//! apariencia. `TonalSpot` se reserva para las carátulas con croma medio; las
//! de croma casi nulo y las muy saturadas usan `Fidelity`, que conserva el
//! croma de la fuente: un tono tenue se queda tenue y uno intenso sigue
//! intenso. Si la portada no tiene ningún color (blanco y negro), se descarta y
//! la vista usa la paleta por defecto del tema (el verde de la app), nunca un
//! azul ajeno a la imagen. Los fondos salen de tonos bajos de la
//! paleta primaria en el tema oscuro y de tonos altos en el claro; los
//! textos/acentos de los roles de Material (`on_surface`, `primary`,
//! `on_primary`), que garantizan contraste por diseño.

use std::collections::HashMap;
use std::path::Path;

use mcu_dynamiccolor::{DynamicScheme, DynamicSchemeOptions, MaterialDynamicColors};
use mcu_hct::Hct;
use mcu_quantize::QuantizerCelebi;
use mcu_scheme::Variant;
use mcu_score::{Score, ScoreOptions};

use crate::tema;

/// Lado de la muestra que se cuantiza (suficiente para el dominante).
const LADO_MUESTRA: u32 = 64;
/// Colores del cuantizador (Material usa 128 para carátulas).
const COLORES_CUANTIZADOS: usize = 128;
/// Tonos HCT de los fondos del esquema oscuro: más bajo = más oscuro.
const TONO_FONDO_OSCURO: i32 = 12;
const TONO_PANEL_OSCURO: i32 = 18;
const TONO_PANEL_ALT_OSCURO: i32 = 24;
const TONO_BORDE_OSCURO: i32 = 34;

/// Mismos roles en el esquema claro: más alto = más claro.
const TONO_FONDO_CLARO: i32 = 98;
const TONO_PANEL_CLARO: i32 = 94;
const TONO_PANEL_ALT_CLARO: i32 = 90;
const TONO_BORDE_CLARO: i32 = 80;

/// Por debajo de este croma la carátula es prácticamente acromática: se usa
/// `Fidelity` para que la paleta sea gris en vez de inventar un tono saturado.
const CROMA_ACROMATICO: f64 = 8.0;
/// Por encima, `Fidelity` conserva la saturación real de la portada. En el
/// rango intermedio `TonalSpot` garantiza un acento vivo (croma 36).
const CROMA_INTENSO: f64 = 44.0;
/// Valor que `mcu-score` devuelve cuando su filtro descarta todos los colores.
/// Se define uno propio para no depender del azul de respaldo de la librería:
/// sin semilla la carátula se descarta y manda la paleta del tema.
const SIN_SEMILLA: u32 = 0x0000_0001;

/// Colores con los que se tiñe una vista a partir de su carátula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletaAlbum {
    pub fondo: u32,
    pub panel: u32,
    pub panel_alt: u32,
    pub texto: u32,
    pub texto_tenue: u32,
    pub acento: u32,
    pub sobre_acento: u32,
    pub borde: u32,
}

impl PaletaAlbum {
    /// Colores del tema activo: aspecto actual cuando el álbum no tiene portada.
    pub fn del_tema() -> Self {
        Self {
            fondo: tema::fondo(),
            panel: tema::panel(),
            panel_alt: tema::panel_alt(),
            texto: tema::texto(),
            texto_tenue: tema::texto_tenue(),
            acento: tema::acento(),
            sobre_acento: tema::sobre_acento(),
            borde: tema::borde(),
        }
    }

    /// Tema con las superficies y el acento de una carátula.
    ///
    /// Es la base de la interfaz general fuera del detalle del álbum: el cromo
    /// (barra de título y sidebar) y los controles toman el panel, el panel
    /// alternativo, el acento, el sobre-acento y el borde de la pista en curso,
    /// mientras fondos y textos siguen en el tema para no perder contraste.
    pub fn del_tema_con_superficies(
        panel: u32,
        panel_alt: u32,
        acento: u32,
        sobre_acento: u32,
        borde: u32,
    ) -> Self {
        let mut paleta = Self::del_tema();
        paleta.panel = panel;
        paleta.panel_alt = panel_alt;
        paleta.acento = acento;
        paleta.sobre_acento = sobre_acento;
        paleta.borde = borde;
        paleta
    }

    /// Fondo de menús y desplegables: el panel de la paleta atenuado hacia el
    /// del tema para que el tinte de la carátula no sature el panel flotante.
    pub fn panel_menu(&self) -> u32 {
        mezclar_rgb(self.panel, tema::panel(), 0.5)
    }

    /// Mezcla lineal en RGB con otra paleta (`t` 0 = esta, 1 = `hacia`).
    pub(crate) fn mezclar(self, hacia: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            fondo: mezclar_rgb(self.fondo, hacia.fondo, t),
            panel: mezclar_rgb(self.panel, hacia.panel, t),
            panel_alt: mezclar_rgb(self.panel_alt, hacia.panel_alt, t),
            texto: mezclar_rgb(self.texto, hacia.texto, t),
            texto_tenue: mezclar_rgb(self.texto_tenue, hacia.texto_tenue, t),
            acento: mezclar_rgb(self.acento, hacia.acento, t),
            sobre_acento: mezclar_rgb(self.sobre_acento, hacia.sobre_acento, t),
            borde: mezclar_rgb(self.borde, hacia.borde, t),
        }
    }

    /// Fondo de hover opaco: la superficie alternativa con un toque del acento.
    ///
    /// Sustituye al gris de `panel_alt` en las zonas hover de la interfaz
    /// (sidebar, acciones de la barra de título, barra del reproductor y X de
    /// los modales) para que el resalte siga a la paleta activa.
    pub fn hover(&self) -> u32 {
        mezclar_rgb(self.panel_alt, self.acento, 0.16)
    }

    /// Color opaco de los números de pista: el texto tenue teñido con el acento
    /// de la paleta, para que cada lista lo pinte con su color de contexto.
    pub fn texto_numero(&self) -> u32 {
        mezclar_rgb(self.texto_tenue, self.acento, 0.45)
    }

    /// Fondo de hover de las filas de pista: como [`Self::hover`], con menos
    /// acento (10 %) para que una fila entera no pese más que el cromo.
    ///
    /// En la selección múltiple la fila seleccionada usa este mismo color.
    pub fn hover_fila(&self) -> u32 {
        mezclar_rgb(self.panel_alt, self.acento, 0.10)
    }
}

/// Paleta de un álbum para ambas apariencias del tema.
///
/// Se generan las dos en la misma extracción para que cambiar entre tema claro
/// y oscuro no vuelva a decodificar ni cuantizar la carátula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletasCaratula {
    pub oscura: PaletaAlbum,
    pub clara: PaletaAlbum,
}

impl PaletasCaratula {
    /// Deriva ambas paletas de una carátula en disco.
    /// Coste alto: usar en segundo plano.
    pub(crate) fn desde_imagen(ruta: &Path) -> Option<Self> {
        let imagen = image::open(ruta).ok()?;
        let muestra = imagen.thumbnail(LADO_MUESTRA, LADO_MUESTRA).to_rgba8();
        let mut pixeles = Vec::with_capacity((muestra.width() * muestra.height()) as usize);

        for pixel in muestra.pixels() {
            let [r, g, b, a] = pixel.0;

            if a == 0 {
                continue;
            }

            pixeles.push(
                0xFF00_0000 | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
            );
        }

        Self::desde_pixeles(&pixeles)
    }

    /// Deriva ambas paletas de píxeles ARGB (separado para probarlo sin disco).
    fn desde_pixeles(pixeles: &[u32]) -> Option<Self> {
        if pixeles.is_empty() {
            return None;
        }

        let conteo = QuantizerCelebi::quantize(pixeles, COLORES_CUANTIZADOS);
        let semilla = semilla_dominante(&conteo)? | 0xFF00_0000;
        let hct = Hct::from_int(semilla);

        Some(Self {
            oscura: paleta_de(&esquema_de(hct, true), true),
            clara: paleta_de(&esquema_de(hct, false), false),
        })
    }

    /// Paleta que corresponde a la apariencia activa del tema.
    pub fn segun_tema(&self) -> PaletaAlbum {
        if tema::oscuro_activo() {
            self.oscura
        } else {
            self.clara
        }
    }
}

/// Semilla de color de la carátula.
///
/// `Score` filtra los colores con croma bajo; si descarta el mapa entero
/// (portadas en blanco y negro) devuelve su color de respaldo. Ese caso se
/// detecta aquí y se devuelve `None`, para que la vista use la paleta por
/// defecto del tema (verde) en vez del azul de la librería.
fn semilla_dominante(conteo: &HashMap<u32, u32>) -> Option<u32> {
    let opciones = ScoreOptions::default().with_fallback_color(SIN_SEMILLA);
    let semilla = Score::score_options(conteo, opciones).first().copied()?;

    (semilla != SIN_SEMILLA).then_some(semilla)
}

/// Esquema Material de una semilla.
///
/// `TonalSpot` fija el croma del acento en 36 para cualquier portada. Para que
/// las carátulas se distingan entre sí, las de croma casi nulo y las muy
/// saturadas usan `Fidelity`, que hereda el croma de la fuente: un tono tenue
/// se queda tenue y un color intenso sigue siendo intenso.
fn esquema_de(semilla: Hct, oscuro: bool) -> DynamicScheme {
    let variante = if semilla.chroma() < CROMA_ACROMATICO || semilla.chroma() > CROMA_INTENSO {
        Variant::Fidelity
    } else {
        Variant::TonalSpot
    };

    DynamicScheme::new(DynamicSchemeOptions::new(semilla, variante, 0.0, oscuro))
}

/// Construye los roles de una vista a partir de un esquema Material.
///
/// El fondo y los paneles son tonos altos en el esquema claro y bajos en el
/// oscuro; textos y acentos salen de los roles `on_*`/`primary`, que ya llevan
/// el contraste correcto para cada apariencia.
fn paleta_de(esquema: &DynamicScheme, oscuro: bool) -> PaletaAlbum {
    let (fondo, panel, panel_alt, borde) = if oscuro {
        (
            TONO_FONDO_OSCURO,
            TONO_PANEL_OSCURO,
            TONO_PANEL_ALT_OSCURO,
            TONO_BORDE_OSCURO,
        )
    } else {
        (
            TONO_FONDO_CLARO,
            TONO_PANEL_CLARO,
            TONO_PANEL_ALT_CLARO,
            TONO_BORDE_CLARO,
        )
    };

    let tono = |valor: i32| rgb_de_argb(esquema.primary_palette.tone(valor));

    PaletaAlbum {
        fondo: tono(fondo),
        panel: tono(panel),
        panel_alt: tono(panel_alt),
        texto: rgb_de_argb(MaterialDynamicColors::on_surface_for(esquema).get_argb(esquema)),
        texto_tenue: rgb_de_argb(
            MaterialDynamicColors::on_surface_variant_for(esquema).get_argb(esquema),
        ),
        acento: rgb_de_argb(MaterialDynamicColors::primary_for(esquema).get_argb(esquema)),
        sobre_acento: rgb_de_argb(
            MaterialDynamicColors::on_primary_for(esquema).get_argb(esquema),
        ),
        borde: tono(borde),
    }
}

/// Descarta el canal alfa de un ARGB.
fn rgb_de_argb(argb: u32) -> u32 {
    argb & 0x00FF_FFFF
}

/// Mezcla dos colores RGB: `t` va de 0 (todo `a`) a 1 (todo `b`).
pub(crate) fn mezclar_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let canal = |desplazamiento: u32| {
        let desde = ((a >> desplazamiento) & 0xFF) as f32;
        let hasta = ((b >> desplazamiento) & 0xFF) as f32;
        (desde + (hasta - desde) * t).round() as u32
    };

    (canal(16) << 16) | (canal(8) << 8) | canal(0)
}


#[cfg(test)]
mod pruebas {
    use super::*;

    fn luminancia(color: u32) -> f32 {
        let r = ((color >> 16) & 0xFF) as f32;
        let g = ((color >> 8) & 0xFF) as f32;
        let b = (color & 0xFF) as f32;
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// Una carátula sin color no inventa una paleta: se descarta para que la
    /// vista caiga en la paleta por defecto del tema (el verde de la app),
    /// nunca en el azul de respaldo de `mcu-score`.
    #[test]
    fn caratula_acromatica_cae_en_el_tema() {
        for semilla in [0xFFFF_FFFF, 0xFF80_8080, 0xFF00_0000] {
            assert!(
                PaletasCaratula::desde_pixeles(&[semilla; 64]).is_none(),
                "{semilla:#08X} no debería producir paleta"
            );
        }
    }

    /// La variante sigue el croma de la portada: cromas casi nulos y muy
    /// saturados heredan su intensidad con `Fidelity`; el rango medio mantiene
    /// `TonalSpot`.
    #[test]
    fn el_esquema_hereda_el_croma_de_la_caratula() {
        let tenue = Hct::from(30.0, 6.0, 50.0);
        assert!(tenue.chroma() >= 5.0);
        assert!(tenue.chroma() < CROMA_ACROMATICO);
        assert_eq!(esquema_de(tenue, true).variant, Variant::Fidelity);
        assert_eq!(esquema_de(tenue, false).variant, Variant::Fidelity);

        let apagado = Hct::from(30.0, 20.0, 50.0);
        assert!(apagado.chroma() > CROMA_ACROMATICO);
        assert!(apagado.chroma() < CROMA_INTENSO);
        assert_eq!(esquema_de(apagado, true).variant, Variant::TonalSpot);

        let vivo = Hct::from_int(0xFFFF_0000);
        assert!(vivo.chroma() > CROMA_INTENSO);
        assert_eq!(esquema_de(vivo, true).variant, Variant::Fidelity);
    }

    #[test]
    fn oscura_y_clara_respetan_el_contraste() {
        let pixeles = vec![0xFFFF0000; 64];
        let paletas = PaletasCaratula::desde_pixeles(&pixeles).expect("paletas del rojo");

        assert!(luminancia(paletas.oscura.fondo) < 96.0);
        assert!(luminancia(paletas.oscura.texto) > luminancia(paletas.oscura.fondo) + 120.0);

        assert!(luminancia(paletas.clara.fondo) > 200.0);
        assert!(luminancia(paletas.clara.texto) < 100.0);
        assert!(luminancia(paletas.clara.texto) < luminancia(paletas.clara.fondo) - 120.0);

        assert_eq!(paletas.oscura.fondo, rgb_de_argb(paletas.oscura.fondo));
        assert_eq!(paletas.clara.fondo, rgb_de_argb(paletas.clara.fondo));
    }

    #[test]
    fn la_paleta_se_mezcla_por_canales_rgb() {
        let a = PaletaAlbum::del_tema();
        let mut b = a;
        b.fondo = 0x112233;
        assert_eq!(a.mezclar(b, 0.0).fondo, a.fondo);
        assert_eq!(a.mezclar(b, 1.0).fondo, b.fondo);
        let medio = a.mezclar(b, 0.5).fondo;
        assert_eq!(
            medio,
            mezclar_rgb(a.fondo, b.fondo, 0.5)
        );
    }

    #[test]
    fn el_numero_de_pista_tiñe_el_tenue_con_el_acento_de_su_paleta() {
        let tema = PaletaAlbum::del_tema();
        assert_eq!(
            tema.texto_numero(),
            mezclar_rgb(tema.texto_tenue, tema.acento, 0.45)
        );

        let paletas = PaletasCaratula::desde_pixeles(&[0xFFFF0000; 64]).expect("paletas");
        let paleta = paletas.oscura;
        assert_ne!(paleta.texto_numero(), paleta.texto_tenue);
        assert_eq!(paleta.texto_numero() & 0xFF00_0000, 0);
    }

    #[test]
    fn el_panel_de_menu_atenua_el_tinte_hacia_el_tema() {
        let tema = PaletaAlbum::del_tema();
        assert_eq!(tema.panel_menu(), tema.panel);

        let paletas = PaletasCaratula::desde_pixeles(&[0xFFFF0000; 64]).expect("paletas");
        let paleta = paletas.oscura;
        assert_eq!(
            paleta.panel_menu(),
            mezclar_rgb(paleta.panel, tema.panel, 0.5)
        );
    }
}

