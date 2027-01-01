//! Colores, paletas y tema activo sin dependencia del framework de UI.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use crate::ajustes::{EscalaInterfaz, TemaAplicacion};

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
pub const ESPACIO_S: f32 = 8.0;
/// Mediano (M): relleno de textos, filas de listas respecto a su contenedor y
/// entre un deslizador y el elemento de al lado.
pub const ESPACIO_M: f32 = 12.0;
/// Grande (L): entre rejillas, entre carátula y título y entre bloques.
pub const ESPACIO_L: f32 = 16.0;

// Escala tipográfica de la interfaz (S, M, L y título).
/// Textos secundarios, contadores, ayudas y notas.
pub const TEXTO_S: f32 = 12.0;
/// Texto base de filas, tarjetas, opciones, cuerpo, etiquetas, campos y botones.
pub const TEXTO_M: f32 = 14.0;
/// Nombre en las tarjetas de las categorías Artistas y Listas.
pub const TEXTO_NOMBRE_ARTISTA: f32 = 16.0;
/// Cabeceras de modal, rótulos parallax, título de mini/casete y énfasis.
pub const TEXTO_L: f32 = 18.0;
/// Título de detalle, Bienvenida e inmersiva.
pub const TEXTO_TITULO: f32 = 26.0;
/// Factor de interlineado de los títulos dot-matrix (detalle, modales,
/// parallax y Bienvenida).
pub const INTERLINEADO_TITULO: f32 = 1.05;
/// Interlineado normal del texto base (20 px a 14 px).
pub const INTERLINEADO_TEXTO: f32 = 1.4286;
/// Interlineado compacto de filas de dos líneas (título y subtítulo).
pub const INTERLINEADO_FILA: f32 = 1.15;
/// Hueco entre el título y el subtítulo de filas y tarjetas.
pub const GAP_TITULO_SUBTITULO: f32 = 2.0;
/// Interlineado más cerrado del título dot-matrix de la etiqueta del casete.
pub const INTERLINEADO_ETIQUETA_CASETE: f32 = 1.15;
/// Alto de línea en píxeles a partir de un tamaño y un interlineado en em.
/// GPUI redondea `line_height` a píxeles enteros; la maqueta usa el mismo
/// valor redondeado para que las cajas y el texto queden alineados.
pub fn alto_linea(tamano: f32, interlineado_em: f32) -> f32 {
    (tamano * interlineado_em).round()
}
/// Alto de una línea del título H4 de los detalles (redondeado a píxeles).
pub fn alto_titulo_h4() -> f32 {
    alto_linea(TEXTO_TITULO, INTERLINEADO_TITULO)
}
/// Texto de las líneas de letra y de la línea activa del karaoke.
pub const TEXTO_KARAOKE: f32 = 17.0;
/// 17 × 1,3 redondeado a píxel entero.
pub const TEXTO_KARAOKE_ACTIVO: f32 = 22.0;
/// Tamaño y crecimiento del título grande con parallax de los modales.
pub const TEXTO_TITULO_PARALLAX: f32 = 24.0;
pub const AUMENTO_TITULO_PARALLAX: f32 = 0.5;
/// Alto de la franja fija del título grande con parallax.
pub const ALTO_TITULO_PARALLAX: f32 = 64.0;
/// Medidas de los tiempos de la barra y la mini (Kode Mono a `TEXTO_M`).
pub const ANCHO_CARACTER_TIEMPO: f32 = TEXTO_M * (8.2 / 14.0);
pub const ANCHO_TIEMPO_MINIMO: f32 = TEXTO_M * (30.0 / 14.0);
/// Ancho medio por carácter de un aviso (Kode Mono, 0,5 em).
pub const ANCHO_CARACTER_AVISO: f32 = TEXTO_M * 0.5;

// Medidas de controles compartidas por la interfaz.
// Escala de iconos: cuatro tamaños agrupados por uso.
/// Iconos pequeños: acciones de la fila seek de la barra, contraer/expandir
/// sidebar y topbars (principal, inmersiva y mini).
pub const ICONO_S: f32 = 14.0;
/// Icono por defecto: acciones, menús contextuales y mayoría de la interfaz.
pub const ICONO_M: f32 = 16.0;
/// Iconos grandes: filas del sidebar, controles de la mini, botones de texto
/// con icono y demás usos destacados.
pub const ICONO_L: f32 = 18.0;
/// Margen entre el glifo y el borde de la opción pulsable que lo delimita.
pub const MARGEN_ICONO: f32 = 5.0;
/// Margen del botón pequeño (14 + 2×4 = 22).
pub const MARGEN_ICONO_PEQUENO: f32 = 4.0;
/// Margen de los botones grandes y de reproducción (icono + 2×6).
pub const MARGEN_ICONO_GRANDE: f32 = 6.0;
/// Área pulsable de un botón que solo lleva un icono (16 + 2×5 = 26).
pub const LADO_BOTON_ICONO: f32 = ICONO_M + MARGEN_ICONO * 2.0;
/// Hueco entre un icono y la etiqueta que lo acompaña.
pub const SEPARACION_ICONO_TEXTO: f32 = ESPACIO_S;
/// Alto del chip `BUCLE` de la barra de título.
pub const ALTO_BOTON_TEXTO_COMPACTO: f32 = 24.0;
/// Caja y relleno horizontal de `BotonRetro` en sus dos tamaños.
pub const ALTO_BOTON_SM: f32 = 28.0;
pub const ALTO_BOTON_MD: f32 = 32.0;
pub const RELLENO_BOTON_SM: f32 = 10.0;
pub const RELLENO_BOTON_MD: f32 = 12.0;
/// Alto estándar de un campo de texto de formulario.
pub const ALTO_CAMPO: f32 = 34.0;
/// Alto del campo compacto de porcentaje (barra, mini e inmersiva).
pub const ALTO_CAMPO_COMPACTO: f32 = 20.0;
/// Ancho del campo compacto de porcentaje (mini): tres dígitos.
pub const ANCHO_CAMPO_PORCENTAJE: f32 = 40.0;
/// Medida pequeña (botones de ventana y extremos de la línea de seek): 14 + 2×4.
pub const LADO_BOTON_ICONO_PEQUENO: f32 = ICONO_S + MARGEN_ICONO_PEQUENO * 2.0;
/// Alto de la fila de seek de la barra.
pub const ALTO_SEEK: f32 = LADO_BOTON_ICONO_PEQUENO;
/// Caja de la X para quitar una carpeta o un elemento de lista.
pub const LADO_BOTON_QUITAR: f32 = 30.0;
/// Caja de las acciones de fila (estrella, casilla y play).
pub const CAJA_ACCION_FILA: f32 = 30.0;
/// Alto de las insignias de contador.
pub const ALTO_INSIGNIA: f32 = 22.0;
/// Portada de una lista sin carátula en la cuadrícula.
pub const LADO_PORTADA_LISTA: f32 = 32.0;
/// Medida grande (icono L): 18 + 2×6 = 30.
pub const LADO_BOTON_ICONO_GRANDE: f32 = ICONO_L + MARGEN_ICONO_GRANDE * 2.0;
/// Espacio extra del play/pausa en cada lado.
pub const AUMENTO_BOTON_PLAY: f32 = 10.0;
/// Relleno horizontal de la barra de título (y vertical simétrico).
pub const PADDING_BARRA_TITULO: f32 = ESPACIO_S;
/// Alto de la barra de título propia.
pub const ALTO_BARRA_TITULO: f32 = LADO_BOTON_ICONO + PADDING_BARRA_TITULO * 2.0;
/// Alto del buscador compacto de la barra de título.
pub const ALTO_BUSCADOR: f32 = ALTO_BARRA_TITULO - 2.0 * MARGEN_ICONO;
/// Texto del buscador compacto de la barra de título.
pub const TEXTO_BUSCADOR: f32 = TEXTO_M;
/// Isotipo de la app (barra de título y topbar de la mini) y de créditos.
pub const RELACION_ISO: f32 = 956.0 / 657.25;
pub const ALTO_ISO: f32 = 17.0;
pub const ANCHO_ISO: f32 = ALTO_ISO * RELACION_ISO;
pub const ALTO_ISO_CREDITOS: f32 = 54.0;
pub const ANCHO_ISO_CREDITOS: f32 = ALTO_ISO_CREDITOS * RELACION_ISO;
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
/// Radio de las cajas de texto de los formularios.
pub const RADIO_CAMPO: f32 = 8.0;
/// Radio de las tarjetas agrupadas de Ajustes.
pub const RADIO_GRUPO_AJUSTES: f32 = 14.0;
/// Radio de un segmento o tarjeta de nivel inactiva.
pub const RADIO_SEGMENTO: f32 = 8.0;
/// Radio de un segmento o tarjeta de nivel activa.
pub const RADIO_SEGMENTO_ACTIVO: f32 = 11.0;
/// Ancho del campo largo de los formularios (editores y nombre de lista).
pub const ANCHO_CAMPO_FORMULARIO: f32 = 300.0;
/// Ancho de los campos cortos (número de pista y año).
pub const ANCHO_CAMPO_CORTO: f32 = 110.0;
/// Ancho del panel de los formularios.
pub const ANCHO_PANEL_FORMULARIO: f32 = 540.0;
/// Ventana fija del instalador propio.
#[cfg(windows)]
pub const INSTALADOR_ANCHO: f32 = 520.0;
#[cfg(windows)]
pub const INSTALADOR_ALTO: f32 = 360.0;
/// Fondo del instalador: degradado vertical de verde muy oscuro a negro.
#[cfg(windows)]
pub const INSTALADOR_FONDO_ARRIBA: u32 = 0x0B1F18;
#[cfg(windows)]
pub const INSTALADOR_FONDO_ABAJO: u32 = 0x000000;
/// Ancho máximo centrado de las listas de pistas en los detalles.
pub const ANCHO_MAX_LISTA_PISTAS: f32 = 800.0;
/// Duración de la animación de contraer/expandir el sidebar.
pub const MS_LATERAL: u64 = 300;
/// Duración del fundido de las etiquetas al terminar de expandir el sidebar.
pub const MS_TEXTO_LATERAL: u64 = 120;
/// Duración del fundido del resplandor de la tarjeta del álbum en curso.
pub const MS_RESPLANDOR: u64 = 250;
/// Duración del fundido de color del texto de la fila/pestaña recién activada,
/// a la par que el resalte (muelle crítico `987/62,8`).
pub const MS_RESALTE_TEXTO: u64 = 160;

/// Avance suave `0..=1` del fundido de color del texto del resalte.
pub fn avance_resalte_texto(transcurrido: Duration) -> f32 {
    let duracion = MS_RESALTE_TEXTO as f32 / 1000.0;
    let t = (transcurrido.as_secs_f32() / duracion).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Opacidad de los paneles con efecto de vidrio (barra y sidebar). Baja para
/// que Mica Alt se vea: menos alfa = fondo más presente y tinte más saturado.
pub const ALFA_VIDRIO: u8 = 0x30;
/// Opacidad de la barra de título al desplazarse.
pub const ALFA_BARRA_TITULO: u8 = 0xD2;
/// Ancho máximo de la barra del reproductor flotante: cuatro carátulas de la
/// grilla de álbumes con sus huecos.
pub const ANCHO_MAX_BARRA_FLOTANTE: f32 = 4.0 * LADO_PORTADA + 3.0 * ESPACIO_L;
/// Opacidad de la barra del reproductor flotante (deja ver el contenido detrás).
pub const ALFA_BARRA_FLOTANTE: u8 = 0xCC;
/// Opacidad de la barra del reproductor sin desenfoque: 95 % visible.
pub const ALFA_BARRA_FLOTANTE_SIN_DESENFOQUE: u8 = 0xF2;
/// Opacidad de la lupa del buscador (blanco/negro del tema, sin ser opaco).
pub const ALFA_ICONO_BUSQUEDA: u8 = 0xB8;
/// Caja de búsqueda centrada en la barra de título.
pub const ANCHO_CAJA_BUSQUEDA: f32 = 420.0;
pub const RECORTE_BUSQUEDA: f32 = 4.0;
/// Desplazamiento de la sombra dura retro de la caja de búsqueda.
pub const DESPLAZAMIENTO_SOMBRA_BUSQUEDA: f32 = 4.0;
/// Menú desplegable del alcance de búsqueda.
pub const ANCHO_SELECTOR_BUSQUEDA: f32 = 190.0;
pub const ALTO_OPCION_SELECTOR_BUSQUEDA: f32 = 34.0;
/// Altura libre que se deja entre los resultados y la barra flotante.
pub const MARGEN_RESULTADOS_SOBRE_BARRA: f32 = 100.0;
/// Radio de desenfoque del fondo de la barra flotante.
pub const DESENFOQUE_BARRA_FLOTANTE: f32 = 16.0;
/// Radio de desenfoque del fondo del panel derecho de la mini.
pub const DESENFOQUE_MINI: f32 = 3.0;
/// Monitor de forma de onda del grupo derecho de la barra.
pub const ANCHO_ONDA_BARRA: f32 = 48.0;
pub const ALTO_ONDA_BARRA: f32 = 22.0;
pub const RADIO_PUNTO_ONDA: f32 = 1.5;
/// Grosor de cada uno de los dos hilos (graves y agudos).
pub const GROSOR_HILO_ONDA: f32 = 2.0;
/// Techo de la amplitud respecto a la mitad del alto del monitor.
pub const ALTURA_ONDA: f32 = 1.0;
/// Peso del lado propio de cada hilo del monitor: con el signo en contra invade
/// el otro lado un `1 - 2 * SESGO_ONDA` (0.6 con 0.2).
pub const SESGO_ONDA: f32 = 0.2;
/// Piso de normalización del monitor: por debajo no se amplifica el silencio.
pub const PISO_ONDA: f32 = 0.06;
/// Exponente de la curva relativa del monitor (más alto, valles más marcados).
pub const CURVA_ONDA: f32 = 1.3;
/// Constantes de tiempo de subida y caída de la envolvente del monitor (ms).
pub const MS_SUBIDA_ONDA: u64 = 60;
pub const MS_CAIDA_ONDA: u64 = 120;
/// Suavizado por frame de las barras de `barras_onda` (como el keyframe de
/// 60 ms de smooth.exe).
pub const MS_SUAVIZADO_BARRAS_ONDA: u64 = 45;
/// Barras del monitor `barras_onda` en la barra y en la casetera. El ancho
/// base de cada barra y el hueco parten de `*_BASE` barras (5 y 16) para
/// conservarlos al cambiar el número mostrado.
pub const BARRAS_ONDA_BARRA: usize = 6;
pub const BARRAS_ONDA_BARRA_BASE: usize = 5;
pub const BARRAS_ONDA_CASETERA: usize = 12;
pub const BARRAS_ONDA_CASETERA_BASE: usize = 16;
/// Fracción del ancho útil que ocupaba el grupo base y hueco relativo al
/// ancho base de cada barra.
pub const ANCHO_GRUPO_BARRAS_ONDA: f32 = 0.5;
pub const HUECO_BARRAS_ONDA: f32 = 0.4;
/// Ensanche de cada barra respecto al ancho base (px de diseño).
pub const ENSANCHE_BARRAS_ONDA: f32 = 1.0;
/// Alto extra de la píldora del monitor en la casetera.
pub const EXTRA_ALTO_MONITOR_CASETERA: f32 = 10.0;
/// Reducción del ancho de la píldora del monitor en la casetera (0.9 × 0.85).
pub const FACTOR_ANCHO_MONITOR_CASETERA: f32 = 0.765;
/// Ancho de la portada en las cuadrículas.
pub const LADO_PORTADA: f32 = 162.0;

pub const PALETA_OSCURA: Paleta = Paleta {
    fondo: 0x0e0e0e,
    panel: 0x1a1a1a,
    panel_alt: 0x232323,
    texto: 0xe6e6e6,
    texto_tenue: 0x8a8a8a,
    acento: 0x46c25f,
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
    acento: 0x1d8139,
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
/// Factor de zoom de la interfaz en milésimas (1000 = M).
static ACTIVO_ESCALA: AtomicU32 = AtomicU32::new(1000);

pub fn aplicar_escala(escala: EscalaInterfaz) {
    ACTIVO_ESCALA.store((escala.factor() * 1000.0).round() as u32, Ordering::Relaxed);
}

pub fn escala_ui() -> f32 {
    ACTIVO_ESCALA.load(Ordering::Relaxed) as f32 / 1000.0
}

thread_local! {
    /// Escala uniforme de una página o modal durante su animación de escala.
    static ESCALA_UNIFORME: Cell<f32> = const { Cell::new(1.0) };
}

/// Ejecuta `f` con la escala uniforme indicada, restaurando la anterior al
/// terminar.
pub fn con_escala_uniforme<R>(escala: f32, f: impl FnOnce() -> R) -> R {
    ESCALA_UNIFORME.with(|celda| {
        let anterior = celda.replace(escala.clamp(0.0, 1.0));
        let resultado = f();
        celda.set(anterior);
        resultado
    })
}

/// Escala uniforme activa de página o modal (1.0 en reposo).
pub fn escala_uniforme() -> f32 {
    ESCALA_UNIFORME.with(Cell::get)
}

/// Escala una medida de diseño al zoom vigente y a la escala uniforme activa.
pub fn escalar(valor: f32) -> f32 {
    escalar_con(valor, escala_ui() * escala_uniforme())
}

/// Versión pura de [`escalar`] para pruebas y cálculos sin el estado global.
pub fn escalar_con(valor: f32, factor: f32) -> f32 {
    valor * factor
}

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
        ALTO_BOTON_MD, ALTO_BOTON_SM, ALTO_BUSCADOR, ALTO_CAMPO, ALTO_CAMPO_COMPACTO,
        ALTO_INSIGNIA, ALTO_ISO, ALTO_ISO_CREDITOS, ALTO_SEEK,
        ALTO_TITULO_PARALLAX, ANCHO_CARACTER_TIEMPO, ANCHO_ISO, ANCHO_ISO_CREDITOS,
        ANCHO_TIEMPO_MINIMO, AUMENTO_TITULO_PARALLAX, CAJA_ACCION_FILA,
        ICONO_L, ICONO_M, ICONO_S, INTERLINEADO_TEXTO,
        INTERLINEADO_TITULO, LADO_BOTON_ICONO, LADO_BOTON_ICONO_GRANDE,
        LADO_BOTON_ICONO_PEQUENO, LADO_BOTON_QUITAR, LADO_PORTADA_LISTA,
        MARGEN_ICONO, MARGEN_ICONO_GRANDE, MARGEN_ICONO_PEQUENO, RELACION_ISO, RELLENO_BOTON_MD,
        RELLENO_BOTON_SM, TEXTO_BUSCADOR, TEXTO_KARAOKE, TEXTO_KARAOKE_ACTIVO, TEXTO_L, TEXTO_M,
        TEXTO_S, TEXTO_TITULO, TEXTO_TITULO_PARALLAX, ajustar_a_dispositivo, alto_linea,
        alto_titulo_h4, escalar_con, medidas_marco_en_escala, medidas_pixeladas_en_escala,
    };

    #[test]
    fn las_medidas_de_iconos_y_botones_son_enteras() {
        for valor in [
            ICONO_S,
            ICONO_M,
            ICONO_L,
            LADO_BOTON_ICONO,
            LADO_BOTON_ICONO_PEQUENO,
            LADO_BOTON_ICONO_GRANDE,
            ALTO_CAMPO,
            ALTO_CAMPO_COMPACTO,
            ALTO_SEEK,
            LADO_BOTON_QUITAR,
            CAJA_ACCION_FILA,
            ALTO_INSIGNIA,
            LADO_PORTADA_LISTA,
            ALTO_BUSCADOR,
            ALTO_BOTON_SM,
            ALTO_BOTON_MD,
            RELLENO_BOTON_SM,
            RELLENO_BOTON_MD,
            ALTO_ISO,
            ALTO_ISO_CREDITOS,
        ] {
            assert_eq!(valor.fract(), 0.0, "medida no entera: {valor}");
        }
        assert!(ICONO_S < ICONO_M);
        assert!(ICONO_M < ICONO_L);
        assert_eq!(LADO_BOTON_ICONO, ICONO_M + MARGEN_ICONO * 2.0);
        assert_eq!(
            LADO_BOTON_ICONO_PEQUENO,
            ICONO_S + MARGEN_ICONO_PEQUENO * 2.0
        );
        assert_eq!(
            LADO_BOTON_ICONO_GRANDE,
            ICONO_L + MARGEN_ICONO_GRANDE * 2.0
        );
        assert_eq!(ALTO_SEEK, LADO_BOTON_ICONO_PEQUENO);
        assert_eq!(ALTO_BUSCADOR, 32.0);
        assert_eq!(ALTO_INSIGNIA, 22.0);
    }

    #[test]
    fn la_escala_de_texto_crece_en_orden_y_deriva_sus_medidas() {
        assert_eq!(TEXTO_S, 12.0);
        assert_eq!(TEXTO_M, 14.0);
        assert_eq!(TEXTO_L, 18.0);
        assert_eq!(TEXTO_TITULO, 26.0);
        assert!(TEXTO_S < TEXTO_M);
        assert!(TEXTO_M < TEXTO_L);
        assert!(TEXTO_L < TEXTO_TITULO);
        assert!(TEXTO_KARAOKE > TEXTO_M && TEXTO_KARAOKE < TEXTO_L);
        assert!(TEXTO_KARAOKE_ACTIVO > TEXTO_L);
        assert_eq!(TEXTO_KARAOKE_ACTIVO.fract(), 0.0);
        assert!(TEXTO_TITULO_PARALLAX >= TEXTO_L);
        assert!(AUMENTO_TITULO_PARALLAX > 0.0);
        assert_eq!(alto_titulo_h4(), alto_linea(TEXTO_TITULO, INTERLINEADO_TITULO));
        assert_eq!(alto_titulo_h4(), 27.0);
        assert_eq!(alto_linea(TEXTO_M, INTERLINEADO_TEXTO), 20.0);
        assert!((ANCHO_CARACTER_TIEMPO - 8.2).abs() < 1e-4);
        assert!((ANCHO_TIEMPO_MINIMO - 30.0).abs() < 1e-4);
        assert!((ANCHO_CARACTER_TIEMPO / TEXTO_M - 8.2 / 14.0).abs() < 1e-6);
        assert_eq!(TEXTO_BUSCADOR, TEXTO_M);
        assert!((INTERLINEADO_TEXTO - 20.0 / 14.0).abs() < 1e-3);
        assert!((ALTO_TITULO_PARALLAX / (TEXTO_TITULO_PARALLAX * INTERLINEADO_TITULO)) >= 2.0);
        assert!((ANCHO_ISO - ALTO_ISO * RELACION_ISO).abs() < 1e-4);
        assert!((ANCHO_ISO_CREDITOS - ALTO_ISO_CREDITOS * RELACION_ISO).abs() < 1e-4);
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

    #[test]
    fn el_zoom_escala_las_medidas_de_diseno_en_proporcion() {
        for factor in [0.8, 0.9, 1.0, 1.1, 1.25] {
            assert_eq!(escalar_con(TEXTO_M, factor), TEXTO_M * factor);
            assert_eq!(
                escalar_con(ANCHO_CARACTER_TIEMPO, factor),
                ANCHO_CARACTER_TIEMPO * factor
            );
            assert_eq!(
                escalar_con(LADO_BOTON_ICONO, factor),
                LADO_BOTON_ICONO * factor
            );
        }
        assert!(escalar_con(LADO_PORTADA_LISTA, 0.8) < LADO_PORTADA_LISTA);
        assert!(escalar_con(LADO_PORTADA_LISTA, 1.25) > LADO_PORTADA_LISTA);
    }
}
