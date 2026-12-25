//! Colores, paletas y tema activo sin dependencia del framework de UI.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::ajustes::TemaAplicacion;

pub const FAMILIA_FUENTE: &str = "DotMatrix Var";
pub const FAMILIA_UI: &str = "Kode Mono";

/// Paleta completa de la interfaz.
#[derive(Debug, Clone, Copy)]
pub struct Paleta {
    pub fondo: u32,
    pub panel: u32,
    pub panel_alt: u32,
    pub texto: u32,
    pub texto_tenue: u32,
    pub acento: u32,
    pub borde: u32,
    /// Color de acciones destructivas (RESET, borrar…).
    pub peligro: u32,
    /// Color del contenido sobre un fondo de acento.
    pub sobre_acento: u32,
}

// Espaciados estándar de la interfaz (S, M y L): único lugar donde se cambian.
/// Pequeño (S): entre botones, al borde de la ventana, entre líneas de texto de
/// elementos distintos y del borde de menús a su interior.
pub const ESPACIO_S: f32 = 6.0;
/// Mediano (M): relleno de textos, filas de listas respecto a su contenedor y
/// entre un deslizador y el elemento de al lado.
pub const ESPACIO_M: f32 = 12.0;
/// Grande (L): entre rejillas, entre carátula y título y entre bloques.
pub const ESPACIO_L: f32 = 16.0;

// Escala tipográfica de la interfaz (S, M, L, XL y títulos).
/// Textos secundarios, contadores, ayudas y notas.
pub const TEXTO_S: f32 = 12.0;
/// Texto base de filas, tarjetas, opciones, cuerpo y etiquetas.
pub const TEXTO_M: f32 = 14.0;
/// Campos, botones principales, títulos de sección y texto destacado.
pub const TEXTO_L: f32 = 16.0;
/// Cabeceras de modal, rótulos parallax y énfasis.
pub const TEXTO_XL: f32 = 20.0;
/// Título de detalle, Bienvenida e inmersiva.
pub const TEXTO_TITULO: f32 = 28.0;
/// Factor de interlineado de los títulos dot-matrix (detalle, modales,
/// parallax y Bienvenida).
pub const INTERLINEADO_TITULO: f32 = 1.05;

// Medidas de controles compartidas por la interfaz.
/// Lado del glifo estándar de la interfaz.
pub const LADO_ICONO: f32 = 18.0;
/// Glifo de botones pequeños, ventana y acciones compactas.
pub const LADO_ICONO_PEQUENO: f32 = 14.0;
/// Glifo junto a etiquetas (pestañas, secciones y estados vacíos).
pub const LADO_ICONO_COMPACTO: f32 = 16.0;
/// Glifo grande (transporte, botones de texto grandes, recentrar letras,
/// transporte de la mini y curvas del casete).
pub const LADO_ICONO_GRANDE: f32 = 22.0;
/// Margen entre el glifo y el borde de la opción pulsable que lo delimita.
pub const MARGEN_ICONO: f32 = 5.0;
/// Área pulsable de un botón que solo lleva un icono (18 + 2×5).
pub const LADO_BOTON_ICONO: f32 = LADO_ICONO + MARGEN_ICONO * 2.0;
/// Hueco entre un icono y la etiqueta que lo acompaña.
pub const SEPARACION_ICONO_TEXTO: f32 = ESPACIO_S;
/// Caja compacta de los botones de texto de las barras.
pub const ALTO_BOTON_TEXTO_COMPACTO: f32 = 24.0;
/// Relleno horizontal de la caja compacta anterior.
pub const PADDING_BOTON_TEXTO_COMPACTO: f32 = ESPACIO_S;
/// Medida pequeña (botones de ventana y extremos de la línea de seek): 14 + 2×4.
pub const LADO_BOTON_ICONO_PEQUENO: f32 = 22.0;
/// Medida grande (controles de reproducción): 22 + 2×6.
pub const LADO_BOTON_ICONO_GRANDE: f32 = 34.0;
/// Glifo de los botones de ventana y de la topbar de la mini: el mismo de los
/// botones pequeños de la barra del reproductor.
pub const LADO_ICONO_VENTANA: f32 = LADO_ICONO_PEQUENO;
/// Espacio extra del play/pausa en cada lado.
pub const AUMENTO_BOTON_PLAY: f32 = 10.0;
/// Relleno horizontal de la barra de título (y vertical simétrico).
pub const PADDING_BARRA_TITULO: f32 = ESPACIO_S;
/// Alto de la barra de título propia.
pub const ALTO_BARRA_TITULO: f32 = LADO_BOTON_ICONO + PADDING_BARRA_TITULO * 2.0;
/// Recorte de esquina de los botones de icono normales.
pub const RECORTE_BOTON: f32 = 2.0;
/// Recorte de esquina de los botones grandes y de texto.
pub const RECORTE_BOTON_GRANDE: f32 = 4.0;
/// Recorte de esquina de los paneles modales.
pub const RECORTE_MODAL: f32 = 4.0;
/// Desplazamiento hacia abajo de la sombra de un botón relleno.
pub const DESPLAZAMIENTO_SOMBRA_BOTON: f32 = 2.0;

/// Ajusta una medida lógica a la rejilla de píxeles del dispositivo.
pub fn ajustar_a_dispositivo(valor: f32, escala: f32) -> f32 {
    (valor * escala).round() / escala
}

/// Núcleo de las medidas de un marco: `(grosor, radio interior, radio exterior)`
/// en píxeles lógicos para una escala de dispositivo dada.
pub fn medidas_marco_en_escala(radio_interior: f32, grosor: f32, escala: f32) -> (f32, f32, f32) {
    let grosor_dev = (grosor * escala).round().max(1.0);
    let interior_dev = (radio_interior * escala).round();
    (
        grosor_dev / escala,
        interior_dev / escala,
        (interior_dev + grosor_dev) / escala,
    )
}

/// Núcleo de las medidas del pixel art: `(paso, mitad, grosor)` en píxeles
/// lógicos para una escala de dispositivo dada.
pub fn medidas_pixeladas_en_escala(paso: f32, grosor: f32, escala: f32) -> (f32, f32, f32) {
    let paso_dev = ((paso * escala) / 2.0).round().max(1.0) * 2.0;
    let grosor_dev = (grosor * escala).round().max(1.0);
    (
        paso_dev / escala,
        paso_dev / 2.0 / escala,
        grosor_dev / escala,
    )
}

/// Ancho del sidebar expandido.
pub const ANCHO_LATERAL: f32 = 210.0;
/// Ancho del sidebar cuando está contraído (solo iconos).
pub const ANCHO_LATERAL_CONTRAIDO: f32 = 50.0;
/// Radio de las esquinas izquierdas de la tarjeta de contenido (topbar + vista).
pub const RADIO_TARJETA: f32 = 12.0;
/// Ancho máximo centrado de las listas de pistas en los detalles.
pub const ANCHO_MAX_LISTA_PISTAS: f32 = 800.0;
/// Duración de la animación de contraer/expandir el sidebar.
pub const MS_LATERAL: u64 = 300;
/// Duración del fundido de las etiquetas al terminar de expandir el sidebar.
pub const MS_TEXTO_LATERAL: u64 = 120;
/// Duración del fundido del resplandor de la tarjeta del álbum en curso.
pub const MS_RESPLANDOR: u64 = 250;
/// Duración de la salida del pestañeo de la rejilla de álbumes al cambiar columnas.
pub const MS_FUNDIDO_REJILLA_SALIDA: u64 = 110;
/// Duración de la entrada del pestañeo de la rejilla de álbumes tras cambiar columnas.
pub const MS_FUNDIDO_REJILLA_ENTRADA: u64 = 180;
/// Opacidad de los paneles con efecto de vidrio (barra y sidebar). Baja para
/// que Mica Alt se vea: menos alfa = fondo más presente y tinte más saturado.
pub const ALFA_VIDRIO: u8 = 0x30;
/// Opacidad de la barra de título al desplazarse.
pub const ALFA_BARRA_TITULO: u8 = 0xD2;
/// Ancho de la portada en las cuadrículas.
pub const LADO_PORTADA: f32 = 162.0;

pub const PALETA_OSCURA: Paleta = Paleta {
    fondo: 0x0e0e0e,
    panel: 0x1a1a1a,
    panel_alt: 0x232323,
    texto: 0xe6e6e6,
    texto_tenue: 0x8a8a8a,
    acento: 0xb6f542,
    borde: 0x2e2e2e,
    peligro: 0xff6b6b,
    sobre_acento: 0x0e0e0e,
};

pub const PALETA_CLARA: Paleta = Paleta {
    fondo: 0xf5f5f5,
    panel: 0xe5e5e5,
    panel_alt: 0xd8d8d8,
    texto: 0x1a1a1a,
    texto_tenue: 0x5c5c5c,
    acento: 0x246200,
    borde: 0xc3c3c3,
    peligro: 0xb3261e,
    sobre_acento: 0xffffff,
};

/// Gris neutro de la portada provisional de las listas.
pub const GRIS_PORTADA_LISTA: u32 = 0x8a8a8a;
/// Rojo del botón de cerrar la ventana al pasar el mouse (el de Windows 11).
pub const ROJO_CERRAR_VENTANA: u32 = 0xc42b1c;
/// Glifo del botón de cerrar con el rojo encendido: blanco en ambos temas.
pub const ICONO_CERRAR_HOVER: u32 = 0xffffff;

pub fn gris_portada_lista() -> u32 {
    GRIS_PORTADA_LISTA
}

static ACTIVO_FONDO: AtomicU32 = AtomicU32::new(PALETA_OSCURA.fondo);
static ACTIVO_PANEL: AtomicU32 = AtomicU32::new(PALETA_OSCURA.panel);
static ACTIVO_PANEL_ALT: AtomicU32 = AtomicU32::new(PALETA_OSCURA.panel_alt);
static ACTIVO_TEXTO: AtomicU32 = AtomicU32::new(PALETA_OSCURA.texto);
static ACTIVO_TEXTO_TENUE: AtomicU32 = AtomicU32::new(PALETA_OSCURA.texto_tenue);
static ACTIVO_ACENTO: AtomicU32 = AtomicU32::new(PALETA_OSCURA.acento);
static ACTIVO_BORDE: AtomicU32 = AtomicU32::new(PALETA_OSCURA.borde);
static ACTIVO_PELIGRO: AtomicU32 = AtomicU32::new(PALETA_OSCURA.peligro);
static ACTIVO_SOBRE_ACENTO: AtomicU32 = AtomicU32::new(PALETA_OSCURA.sobre_acento);
static ACTIVO_OSCURO: AtomicBool = AtomicBool::new(true);

pub fn fondo() -> u32 {
    ACTIVO_FONDO.load(Ordering::Relaxed)
}

pub fn panel() -> u32 {
    ACTIVO_PANEL.load(Ordering::Relaxed)
}

pub fn panel_alt() -> u32 {
    ACTIVO_PANEL_ALT.load(Ordering::Relaxed)
}

pub fn texto() -> u32 {
    ACTIVO_TEXTO.load(Ordering::Relaxed)
}

pub fn texto_tenue() -> u32 {
    ACTIVO_TEXTO_TENUE.load(Ordering::Relaxed)
}

pub fn acento() -> u32 {
    ACTIVO_ACENTO.load(Ordering::Relaxed)
}

pub fn borde() -> u32 {
    ACTIVO_BORDE.load(Ordering::Relaxed)
}

pub fn peligro() -> u32 {
    ACTIVO_PELIGRO.load(Ordering::Relaxed)
}

pub fn sobre_acento() -> u32 {
    ACTIVO_SOBRE_ACENTO.load(Ordering::Relaxed)
}

pub fn oscuro_activo() -> bool {
    ACTIVO_OSCURO.load(Ordering::Relaxed)
}

pub fn anillo_foco() -> u32 {
    if oscuro_activo() {
        0xffffff
    } else {
        0x000000
    }
}

fn aplicar_paleta(paleta: Paleta, oscura: bool) {
    ACTIVO_OSCURO.store(oscura, Ordering::Relaxed);
    ACTIVO_FONDO.store(paleta.fondo, Ordering::Relaxed);
    ACTIVO_PANEL.store(paleta.panel, Ordering::Relaxed);
    ACTIVO_PANEL_ALT.store(paleta.panel_alt, Ordering::Relaxed);
    ACTIVO_TEXTO.store(paleta.texto, Ordering::Relaxed);
    ACTIVO_TEXTO_TENUE.store(paleta.texto_tenue, Ordering::Relaxed);
    ACTIVO_ACENTO.store(paleta.acento, Ordering::Relaxed);
    ACTIVO_BORDE.store(paleta.borde, Ordering::Relaxed);
    ACTIVO_PELIGRO.store(paleta.peligro, Ordering::Relaxed);
    ACTIVO_SOBRE_ACENTO.store(paleta.sobre_acento, Ordering::Relaxed);
}

/// Aplica el tema elegido y devuelve si queda oscuro.
pub fn aplicar_tema(variante: TemaAplicacion, apariencia_os_oscura: bool) -> bool {
    let oscura = match variante {
        TemaAplicacion::Claro => false,
        TemaAplicacion::Oscuro => true,
        TemaAplicacion::Sistema => apariencia_os_oscura,
    };
    let paleta = if oscura {
        PALETA_OSCURA
    } else {
        PALETA_CLARA
    };
    aplicar_paleta(paleta, oscura);
    oscura
}

#[cfg(test)]
mod pruebas {
    use super::{
        LADO_BOTON_ICONO, LADO_BOTON_ICONO_GRANDE, LADO_BOTON_ICONO_PEQUENO, LADO_ICONO,
        LADO_ICONO_COMPACTO, LADO_ICONO_GRANDE, LADO_ICONO_PEQUENO, LADO_ICONO_VENTANA,
        MARGEN_ICONO, ajustar_a_dispositivo, medidas_marco_en_escala,
        medidas_pixeladas_en_escala,
    };

    #[test]
    fn las_medidas_de_iconos_y_botones_son_enteras() {
        for valor in [
            LADO_ICONO,
            LADO_ICONO_PEQUENO,
            LADO_ICONO_COMPACTO,
            LADO_ICONO_GRANDE,
            LADO_ICONO_VENTANA,
            LADO_BOTON_ICONO,
            LADO_BOTON_ICONO_PEQUENO,
            LADO_BOTON_ICONO_GRANDE,
        ] {
            assert_eq!(valor.fract(), 0.0, "medida no entera: {valor}");
        }
        assert_eq!(LADO_BOTON_ICONO, LADO_ICONO + MARGEN_ICONO * 2.0);
        assert_eq!(LADO_ICONO_VENTANA, LADO_ICONO_PEQUENO);
    }

    const ESCALAS: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];

    fn en_rejilla(valor: f32, escala: f32) -> bool {
        let dispositivo = valor * escala;
        (dispositivo - dispositivo.round()).abs() < 1e-3
    }

    #[test]
    fn el_marco_es_concentrico_y_cae_en_la_rejilla_en_toda_escala() {
        for escala in ESCALAS {
            for (radio, borde) in [(10.0, 3.0), (6.0, 2.0), (0.0, 1.0)] {
                let (grosor, interior, exterior) = medidas_marco_en_escala(radio, borde, escala);
                assert!(
                    (exterior - (interior + grosor)).abs() < 1e-4,
                    "escala {escala}: exterior {exterior} != interior {interior} + grosor {grosor}"
                );
                for valor in [grosor, interior, exterior] {
                    assert!(en_rejilla(valor, escala), "escala {escala}: {valor} fuera de rejilla");
                }
                assert!(grosor > 0.0, "un marco nunca mide cero");
            }
        }
    }

    #[test]
    fn el_redondeo_de_las_tarjetas_no_cambia_el_radio_a_100_por_ciento() {
        for escala in ESCALAS {
            let radio = ajustar_a_dispositivo(18.0, escala);
            assert!(en_rejilla(radio, escala), "escala {escala}: {radio}");
            assert!((radio - 18.0).abs() <= 0.5 / escala + 1e-4);
        }
        assert_eq!(ajustar_a_dispositivo(18.0, 1.0), 18.0);
    }

    #[test]
    fn el_pixel_art_cae_en_la_rejilla_del_dispositivo() {
        for escala in ESCALAS {
            for (paso, grosor) in [(2.0, 2.0), (4.0, 1.0), (2.0, 1.0)] {
                let (paso, mitad, grosor) = medidas_pixeladas_en_escala(paso, grosor, escala);
                assert!((mitad - paso / 2.0).abs() < 1e-4, "escala {escala}: mitad");
                let paso_dev = (paso * escala).round() as i64;
                assert!(
                    paso_dev > 0 && paso_dev % 2 == 0,
                    "escala {escala}: paso {paso_dev} impar"
                );
                for valor in [paso, mitad, grosor] {
                    assert!(
                        en_rejilla(valor, escala),
                        "escala {escala}: {valor} lógicos no caen en la rejilla"
                    );
                }
                assert!(grosor * escala >= 0.99, "escala {escala}: grosor nulo");
            }
        }
    }

    #[test]
    fn a_100_por_ciento_el_paso_no_cambia() {
        for paso in [2.0, 4.0] {
            let (p, m, _) = medidas_pixeladas_en_escala(paso, 1.0, 1.0);
            assert_eq!(p, paso);
            assert_eq!(m, paso / 2.0);
        }
    }
}
