//! Fuente de activos: iconos embebidos y lectura de carátulas desde disco.

use std::borrow::Cow;

use anyhow::Result;

/// DotMatrix Bold: instancia estática de la familia de títulos y rótulos.
///
/// Se genera con `fontTools.varLib.instancer` desde la fuente variable original
/// de DotMatrix (OFL) con `ESIZ=80, XESP=100`, los ejes de la instancia `Bold`
/// que resuelve DirectWrite. cosmic-text no aplica ejes variables y usa el
/// máster por defecto (más ancho), así que la instancia estática deja las dos
/// plataformas con las mismas métricas (ver `documentado.md`). Sobre esa
/// instancia se engordaron un poco los contornos (dilatación de 16 unidades) y
/// se quitó `prep`, que ya no corresponde a los glifos nuevos.
pub const FUENTE_TITULOS: &[u8] = include_bytes!("../recursos/fuentes/dotmatrix-bold.ttf");
/// Kode Mono SemiBold (600): familia por defecto de toda la interfaz.
///
/// Se usa la instancia estática para fijar el eje `wght` de la variable:
/// el peso lo decide la cara que encuentra en la familia.
pub const FUENTE_UI: &[u8] = include_bytes!("../recursos/fuentes/kodemono-semi-bold.ttf");
/// Icono maestro de la aplicación (1024 px, PNG RGBA).
pub const ICONO_APP: &[u8] = include_bytes!("../recursos/app_icono/1024x1024.png");

/// Rutas lógicas de los iconos dentro de `recursos/`.
///
/// La UI carga estos iconos desde `recursos/` con estas rutas lógicas.
pub const RUTA_ICONO_PLAY: &str = "iconos/play.svg";
pub const RUTA_ICONO_PAUSA: &str = "iconos/pause.svg";
pub const RUTA_ICONO_SIGUIENTE: &str = "iconos/next.svg";
pub const RUTA_ICONO_ANTERIOR: &str = "iconos/prev.svg";
/// Punteado del carrete (antes era `iconos/cinta.svg`). El anillo exterior ya
/// no va aquí: se dibuja en `ui/reproductor/casete.rs` (`render_carrete`).
/// No confundir con `casete/cinta.svg`, que es la cinta del casete clásico.
pub const RUTA_PUNTEADO: &str = "varios/punteado.svg";
/// Isotipo de la app para el logo de la barra de título: fondo, cinta y brillo.
///
/// `varios/iso.svg` es la composición a todo color; se incrustan tres capas
/// sueltas porque `svg()` pinta un archivo entero como una sola máscara alfa y
/// el logo necesita teñir cada pieza por separado (`ui/barra_titulo.rs`).
pub const RUTA_ISO_FONDO: &str = "varios/iso_fondo.svg";
pub const RUTA_ISO_CINTA: &str = "varios/iso_cinta.svg";
pub const RUTA_ISO_BRILLO: &str = "varios/iso_brillo.svg";
/// X pixelada: quitar la cola.
pub const RUTA_ICONO_QUITAR: &str = "iconos/x.svg";
/// Tecla de borrar: limpiar la consulta del buscador.
pub const RUTA_ICONO_BORRAR_LETRAS: &str = "iconos/borrar_letras.svg";
/// Chevron hacia abajo: bajar el reproductor inmersivo.
pub const RUTA_ICONO_FLECHA_ABAJO: &str = "iconos/flecha_abajo.svg";
/// Engranaje pixelado: abrir la ventana de ajustes.
pub const RUTA_ICONO_AJUSTES: &str = "iconos/ajustes.svg";
/// Lupa: prefijo del campo de búsqueda.
pub const RUTA_ICONO_BUSCAR: &str = "iconos/buscar.svg";
/// Lupa con globo terráqueo: buscar la letra sincronizada en la web.
pub const RUTA_ICONO_BUSCAR_WEB: &str = "iconos/buscar_web.svg";
/// Ideogramas: acompaña al ajuste de idioma de la interfaz.
pub const RUTA_ICONO_TRADUCIR: &str = "iconos/traducir.svg";
/// Categorías del sidebar.
pub const RUTA_ICONO_INICIO: &str = "iconos/inicio.svg";
pub const RUTA_ICONO_ALBUMES: &str = "iconos/albumes.svg";
/// Nota musical: todas las canciones de la colección.
pub const RUTA_ICONO_CANCIONES: &str = "iconos/musica.svg";
pub const RUTA_ICONO_ARTISTAS: &str = "iconos/artistas.svg";
pub const RUTA_ICONO_FAVORITOS: &str = "iconos/fav.svg";
/// Estrella rellena: la pista ya está en favoritos.
pub const RUTA_ICONO_FAVORITO_LLENO: &str = "iconos/fav_lleno.svg";
pub const RUTA_ICONO_COLA: &str = "iconos/cola.svg";
/// Flecha para contraer y expandir el sidebar (se rota al cambiar de estado).
pub const RUTA_ICONO_CONTRAER: &str = "iconos/contraer.svg";
/// Flechas cruzadas: reproducir en aleatorio / barajar un álbum.
pub const RUTA_ICONO_MEZCLAR: &str = "iconos/mezclar.svg";
/// Dos piezas que se combinan: fusionar un álbum con otro.
pub const RUTA_ICONO_COMBINAR: &str = "iconos/combinar.svg";
/// Barras de orden: abrir el cuadro de orden.
pub const RUTA_ICONO_ORDENAR: &str = "iconos/ordenar.svg";
/// Flechas opuestas: invertir el orden del listado.
pub const RUTA_ICONO_ARRIBA_ABAJO: &str = "iconos/arriba_abajo.svg";
/// Corazón pixelado: créditos de la ventana de ajustes.
pub const RUTA_ICONO_CORA: &str = "iconos/cora.svg";
/// Cadena: enlaces de los créditos de la ventana de ajustes.
pub const RUTA_ICONO_ENLACE: &str = "iconos/link.svg";
/// Bocina: hay volumen y al pulsarla se silencia.
pub const RUTA_ICONO_VOLUMEN: &str = "iconos/volumen.svg";
/// Bocina tachada: el volumen está a 0 % (solo informa, no es botón).
pub const RUTA_ICONO_MUTE: &str = "iconos/mute.svg";
/// Disquete: exportar la playlist de favoritos a M3U8.
pub const RUTA_ICONO_GUARDAR: &str = "iconos/guardar.svg";
/// Lápiz cuadrado: editar los metadatos de una pista.
pub const RUTA_ICONO_EDITAR: &str = "iconos/editar.svg";
/// Papelera: eliminar una pista del sistema.
pub const RUTA_ICONO_ELIMINAR: &str = "iconos/eliminar.svg";
/// Página con líneas: alternar el lector de letras.
pub const RUTA_ICONO_LETRAS: &str = "iconos/letras.svg";
/// Flechas en bucle: repetir indefinidamente la pista actual.
pub const RUTA_ICONO_REPETIR: &str = "iconos/repetir.svg";
/// Flecha de deshacer: restablecer la carátula quitada en el borrador y
/// «Resetear» del cuadro de orden.
pub const RUTA_ICONO_RESTABLECER: &str = "iconos/restablecer.svg";
/// Teclado pixelado: abrir el modal con los atajos.
pub const RUTA_ICONO_TECLADO: &str = "iconos/teclado.svg";
/// Curvas: icono del respaldo de un álbum sin carátula.
pub const RUTA_ICONO_CURVAS: &str = "iconos/curvas.svg";
/// Ojo: sacar el casete desde el velo de su carátula en la casetera.
pub const RUTA_ICONO_OJO: &str = "iconos/ojo.svg";
/// Notas con lista: categoría LISTAS y carátula por defecto de una lista.
pub const RUTA_ICONO_LISTA_REP: &str = "iconos/lista_rep.svg";
/// Cruz: crear una lista nueva.
pub const RUTA_ICONO_MAS: &str = "iconos/mas.svg";
/// Signo de información: datos técnicos de la pista en curso.
pub const RUTA_ICONO_INFO: &str = "iconos/info.svg";
/// Carpeta pixelada: encabezado de cada ruta de la colección.
pub const RUTA_ICONO_CARPETA: &str = "iconos/carpeta.svg";
/// Carpeta abierta: abrir una pista en el gestor de archivos del sistema.
pub const RUTA_ICONO_CARPETA_ABIERTA: &str = "iconos/carpeta_abierta.svg";
/// Ventana reducida: abrir el minireproductor.
pub const RUTA_ICONO_MINI: &str = "iconos/mini.svg";
/// Ventana expandida: volver a la ventana completa desde la mini.
pub const RUTA_ICONO_MAXI: &str = "iconos/maxi.svg";
/// Guion: minimizar la ventana de la mini y la principal.
pub const RUTA_ICONO_MINIMIZAR: &str = "iconos/menos.svg";
/// Dos ventanas superpuestas: restaurar la principal a tamaño medio.
pub const RUTA_ICONO_VENTANA_MEDIO: &str = "iconos/ventana_medio.svg";
/// Ventana sola: maximizar la principal a pantalla completa.
pub const RUTA_ICONO_VENTANA_FULL: &str = "iconos/ventana_full.svg";
/// Chincheta: dejar la mini siempre encima de las demás ventanas.
pub const RUTA_ICONO_FIJAR: &str = "iconos/fijar.svg";
/// Menú punteado: opciones de la pista en reproducción.
pub const RUTA_ICONO_MENU: &str = "iconos/menu.svg";
/// Flecha hacia arriba: volver a la línea activa cuando quedó por encima.
pub const RUTA_ICONO_SUBIR: &str = "iconos/subir.svg";
/// Flecha hacia abajo: volver a la línea activa cuando quedó por debajo.
pub const RUTA_ICONO_BAJAR: &str = "iconos/bajar.svg";
/// Puntos y barras: asa para arrastrar y reordenar las filas de la cola.
pub const RUTA_ICONO_ARRASTRAR: &str = "iconos/arrastrar.svg";
/// Flecha hacia abajo sobre una bandeja: importar playlists M3U8.
pub const RUTA_ICONO_IMPORTAR: &str = "iconos/importar.svg";
/// Flecha hacia arriba desde una bandeja: exportar playlists M3U8.
pub const RUTA_ICONO_EXPORTAR: &str = "iconos/exportar.svg";
/// Varias casillas: entrar en la selección múltiple de pistas.
pub const RUTA_ICONO_SELECCION_MULTIPLE: &str = "iconos/seleccion_multiple.svg";
/// Casilla vacía de una fila que no está seleccionada.
pub const RUTA_ICONO_SELECCIONAR: &str = "iconos/seleccionar.svg";
/// Casilla marcada de una fila seleccionada.
pub const RUTA_ICONO_SELECCIONAR_LLENO: &str = "iconos/seleccionar_lleno.svg";

/// Capas del casete clásico (visualizador 2.5D de la vista inmersiva).
///
/// `atras` y `frente` van en PNG: el renderizador SVG no
/// rasteriza bien sus degradados y los pinta planos. La bobina y la cinta
/// siguen en SVG porque son trazos y máscaras sin degradado.
///
/// Las placas se rasterizan teñidas en `ui/reproductor/casete.rs`, no con
/// `svg()`: ese elemento las aplanaría a un único tinte. La cinta y el
/// arrollamiento se pintan como máscara alfa teñida con el acento de la
/// interfaz (`imagen::svg_tenido`), y la bobina con el texto del tema (negro en
/// claro, blanco en oscuro), así que los colores del SVG son indiferentes.
pub const RUTA_CASETE_ATRAS: &str = "casete/atras.png";
/// Ruta de la placa `medio1` dentro de los assets. La app la rasteriza teñida
/// desde sus bytes (`SVG_CASETE_MEDIO1`), pero se registra igual para que la
/// capa conserve su ruta y pueda cargarse con `img()` si hace falta.
pub const RUTA_CASETE_MEDIO1: &str = "casete/medio1.svg";
/// Ruta de la placa `medio2` dentro de los assets. La app la rasteriza teñida
/// desde sus bytes (`SVG_CASETE_MEDIO2`), pero se registra igual para que la
/// capa conserve su ruta y pueda cargarse con `img()` si hace falta.
pub const RUTA_CASETE_MEDIO2: &str = "casete/medio2.svg";
pub const RUTA_CASETE_FRENTE: &str = "casete/frente.png";
pub const RUTA_CASETE_BOBINA: &str = "casete/bobina.svg";
pub const RUTA_CASETE_CINTA: &str = "casete/cinta.svg";

/// SVGs de las placas `medio1` y `medio2` (el interior y la carcasa con marco y
/// brillos).
///
/// No se cargan como assets: sus blancos puros se sustituyen por el acento en
/// tiempo de ejecución (`App::preparar_casete_clasico`), así que se rasterizan a
/// mano.
pub const SVG_CASETE_MEDIO1: &[u8] = include_bytes!("../recursos/casete/medio1.svg");
pub const SVG_CASETE_MEDIO2: &[u8] = include_bytes!("../recursos/casete/medio2.svg");

const ICONO_PLAY: &[u8] = include_bytes!("../recursos/iconos/play.svg");
const ICONO_PAUSA: &[u8] = include_bytes!("../recursos/iconos/pause.svg");
const ICONO_SIGUIENTE: &[u8] = include_bytes!("../recursos/iconos/next.svg");
const ICONO_ANTERIOR: &[u8] = include_bytes!("../recursos/iconos/prev.svg");
const PUNTEADO: &[u8] = include_bytes!("../recursos/varios/punteado.svg");
const ISO_FONDO: &[u8] = include_bytes!("../recursos/varios/iso_fondo.svg");
const ISO_CINTA: &[u8] = include_bytes!("../recursos/varios/iso_cinta.svg");
const ISO_BRILLO: &[u8] = include_bytes!("../recursos/varios/iso_brillo.svg");
const ICONO_QUITAR: &[u8] = include_bytes!("../recursos/iconos/x.svg");
const ICONO_BORRAR_LETRAS: &[u8] = include_bytes!("../recursos/iconos/borrar_letras.svg");
const ICONO_FLECHA_ABAJO: &[u8] = include_bytes!("../recursos/iconos/flecha_abajo.svg");
const ICONO_AJUSTES: &[u8] = include_bytes!("../recursos/iconos/ajustes.svg");
const ICONO_BUSCAR: &[u8] = include_bytes!("../recursos/iconos/buscar.svg");
const ICONO_BUSCAR_WEB: &[u8] = include_bytes!("../recursos/iconos/buscar_web.svg");
const ICONO_TRADUCIR: &[u8] = include_bytes!("../recursos/iconos/traducir.svg");
const ICONO_INICIO: &[u8] = include_bytes!("../recursos/iconos/inicio.svg");
const ICONO_ALBUMES: &[u8] = include_bytes!("../recursos/iconos/albumes.svg");
const ICONO_CANCIONES: &[u8] = include_bytes!("../recursos/iconos/musica.svg");
const ICONO_ARTISTAS: &[u8] = include_bytes!("../recursos/iconos/artistas.svg");
const ICONO_FAVORITOS: &[u8] = include_bytes!("../recursos/iconos/fav.svg");
const ICONO_FAVORITO_LLENO: &[u8] = include_bytes!("../recursos/iconos/fav_lleno.svg");
const ICONO_COLA: &[u8] = include_bytes!("../recursos/iconos/cola.svg");
const ICONO_CONTRAER: &[u8] = include_bytes!("../recursos/iconos/contraer.svg");
const ICONO_MEZCLAR: &[u8] = include_bytes!("../recursos/iconos/mezclar.svg");
const ICONO_COMBINAR: &[u8] = include_bytes!("../recursos/iconos/combinar.svg");
const ICONO_ORDENAR: &[u8] = include_bytes!("../recursos/iconos/ordenar.svg");
const ICONO_ARRIBA_ABAJO: &[u8] = include_bytes!("../recursos/iconos/arriba_abajo.svg");
const ICONO_CORA: &[u8] = include_bytes!("../recursos/iconos/cora.svg");
const ICONO_ENLACE: &[u8] = include_bytes!("../recursos/iconos/link.svg");
const ICONO_VOLUMEN: &[u8] = include_bytes!("../recursos/iconos/volumen.svg");
const ICONO_MUTE: &[u8] = include_bytes!("../recursos/iconos/mute.svg");
const ICONO_GUARDAR: &[u8] = include_bytes!("../recursos/iconos/guardar.svg");
const ICONO_EDITAR: &[u8] = include_bytes!("../recursos/iconos/editar.svg");
const ICONO_ELIMINAR: &[u8] = include_bytes!("../recursos/iconos/eliminar.svg");
const ICONO_LETRAS: &[u8] = include_bytes!("../recursos/iconos/letras.svg");
const ICONO_REPETIR: &[u8] = include_bytes!("../recursos/iconos/repetir.svg");
const ICONO_RESTABLECER: &[u8] = include_bytes!("../recursos/iconos/restablecer.svg");
const ICONO_TECLADO: &[u8] = include_bytes!("../recursos/iconos/teclado.svg");
const ICONO_CURVAS: &[u8] = include_bytes!("../recursos/iconos/curvas.svg");
const ICONO_OJO: &[u8] = include_bytes!("../recursos/iconos/ojo.svg");
const ICONO_LISTA_REP: &[u8] = include_bytes!("../recursos/iconos/lista_rep.svg");
const ICONO_MAS: &[u8] = include_bytes!("../recursos/iconos/mas.svg");
const ICONO_INFO: &[u8] = include_bytes!("../recursos/iconos/info.svg");
const ICONO_CARPETA: &[u8] = include_bytes!("../recursos/iconos/carpeta.svg");
const ICONO_CARPETA_ABIERTA: &[u8] = include_bytes!("../recursos/iconos/carpeta_abierta.svg");
const ICONO_MINI: &[u8] = include_bytes!("../recursos/iconos/mini.svg");
const ICONO_MAXI: &[u8] = include_bytes!("../recursos/iconos/maxi.svg");
const ICONO_MINIMIZAR: &[u8] = include_bytes!("../recursos/iconos/menos.svg");
const ICONO_VENTANA_MEDIO: &[u8] = include_bytes!("../recursos/iconos/ventana_medio.svg");
const ICONO_VENTANA_FULL: &[u8] = include_bytes!("../recursos/iconos/ventana_full.svg");
const ICONO_FIJAR: &[u8] = include_bytes!("../recursos/iconos/fijar.svg");
const ICONO_MENU: &[u8] = include_bytes!("../recursos/iconos/menu.svg");
const ICONO_SUBIR: &[u8] = include_bytes!("../recursos/iconos/subir.svg");
const ICONO_BAJAR: &[u8] = include_bytes!("../recursos/iconos/bajar.svg");
const ICONO_ARRASTRAR: &[u8] = include_bytes!("../recursos/iconos/arrastrar.svg");
const ICONO_IMPORTAR: &[u8] = include_bytes!("../recursos/iconos/importar.svg");
const ICONO_EXPORTAR: &[u8] = include_bytes!("../recursos/iconos/exportar.svg");
const ICONO_SELECCION_MULTIPLE: &[u8] =
    include_bytes!("../recursos/iconos/seleccion_multiple.svg");
const ICONO_SELECCIONAR: &[u8] = include_bytes!("../recursos/iconos/seleccionar.svg");
const ICONO_SELECCIONAR_LLENO: &[u8] = include_bytes!("../recursos/iconos/seleccionar_lleno.svg");
pub(crate) const CASETE_ATRAS: &[u8] = include_bytes!("../recursos/casete/atras.png");
pub(crate) const CASETE_FRENTE: &[u8] = include_bytes!("../recursos/casete/frente.png");
const CASETE_BOBINA: &[u8] = include_bytes!("../recursos/casete/bobina.svg");
const CASETE_CINTA: &[u8] = include_bytes!("../recursos/casete/cinta.svg");

/// Resuelve un recurso incrustado o, si no lo es, lo lee de disco (carátulas).
pub fn cargar(ruta: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let incrustado = match ruta {
            RUTA_ICONO_PLAY => Some(ICONO_PLAY),
            RUTA_ICONO_PAUSA => Some(ICONO_PAUSA),
            RUTA_ICONO_SIGUIENTE => Some(ICONO_SIGUIENTE),
            RUTA_ICONO_ANTERIOR => Some(ICONO_ANTERIOR),
            RUTA_PUNTEADO => Some(PUNTEADO),
            RUTA_ISO_FONDO => Some(ISO_FONDO),
            RUTA_ISO_CINTA => Some(ISO_CINTA),
            RUTA_ISO_BRILLO => Some(ISO_BRILLO),
            RUTA_ICONO_QUITAR => Some(ICONO_QUITAR),
            RUTA_ICONO_BORRAR_LETRAS => Some(ICONO_BORRAR_LETRAS),
            RUTA_ICONO_FLECHA_ABAJO => Some(ICONO_FLECHA_ABAJO),
            RUTA_ICONO_AJUSTES => Some(ICONO_AJUSTES),
            RUTA_ICONO_BUSCAR => Some(ICONO_BUSCAR),
            RUTA_ICONO_BUSCAR_WEB => Some(ICONO_BUSCAR_WEB),
            RUTA_ICONO_TRADUCIR => Some(ICONO_TRADUCIR),
            RUTA_ICONO_INICIO => Some(ICONO_INICIO),
            RUTA_ICONO_ALBUMES => Some(ICONO_ALBUMES),
            RUTA_ICONO_CANCIONES => Some(ICONO_CANCIONES),
            RUTA_ICONO_ARTISTAS => Some(ICONO_ARTISTAS),
            RUTA_ICONO_FAVORITOS => Some(ICONO_FAVORITOS),
            RUTA_ICONO_FAVORITO_LLENO => Some(ICONO_FAVORITO_LLENO),
            RUTA_ICONO_COLA => Some(ICONO_COLA),
            RUTA_ICONO_CONTRAER => Some(ICONO_CONTRAER),
            RUTA_ICONO_MEZCLAR => Some(ICONO_MEZCLAR),
            RUTA_ICONO_COMBINAR => Some(ICONO_COMBINAR),
            RUTA_ICONO_ORDENAR => Some(ICONO_ORDENAR),
            RUTA_ICONO_ARRIBA_ABAJO => Some(ICONO_ARRIBA_ABAJO),
            RUTA_ICONO_CORA => Some(ICONO_CORA),
            RUTA_ICONO_ENLACE => Some(ICONO_ENLACE),
            RUTA_ICONO_VOLUMEN => Some(ICONO_VOLUMEN),
            RUTA_ICONO_MUTE => Some(ICONO_MUTE),
            RUTA_ICONO_GUARDAR => Some(ICONO_GUARDAR),
            RUTA_ICONO_EDITAR => Some(ICONO_EDITAR),
            RUTA_ICONO_ELIMINAR => Some(ICONO_ELIMINAR),
            RUTA_ICONO_LETRAS => Some(ICONO_LETRAS),
            RUTA_ICONO_REPETIR => Some(ICONO_REPETIR),
            RUTA_ICONO_RESTABLECER => Some(ICONO_RESTABLECER),
            RUTA_ICONO_TECLADO => Some(ICONO_TECLADO),
            RUTA_ICONO_CURVAS => Some(ICONO_CURVAS),
            RUTA_ICONO_OJO => Some(ICONO_OJO),
            RUTA_ICONO_LISTA_REP => Some(ICONO_LISTA_REP),
            RUTA_ICONO_MAS => Some(ICONO_MAS),
            RUTA_ICONO_INFO => Some(ICONO_INFO),
            RUTA_ICONO_CARPETA => Some(ICONO_CARPETA),
            RUTA_ICONO_CARPETA_ABIERTA => Some(ICONO_CARPETA_ABIERTA),
            RUTA_ICONO_MINI => Some(ICONO_MINI),
            RUTA_ICONO_MAXI => Some(ICONO_MAXI),
            RUTA_ICONO_MINIMIZAR => Some(ICONO_MINIMIZAR),
            RUTA_ICONO_VENTANA_MEDIO => Some(ICONO_VENTANA_MEDIO),
            RUTA_ICONO_VENTANA_FULL => Some(ICONO_VENTANA_FULL),
            RUTA_ICONO_FIJAR => Some(ICONO_FIJAR),
            RUTA_ICONO_MENU => Some(ICONO_MENU),
            RUTA_ICONO_SUBIR => Some(ICONO_SUBIR),
            RUTA_ICONO_BAJAR => Some(ICONO_BAJAR),
            RUTA_ICONO_ARRASTRAR => Some(ICONO_ARRASTRAR),
            RUTA_ICONO_IMPORTAR => Some(ICONO_IMPORTAR),
            RUTA_ICONO_EXPORTAR => Some(ICONO_EXPORTAR),
            RUTA_ICONO_SELECCION_MULTIPLE => Some(ICONO_SELECCION_MULTIPLE),
            RUTA_ICONO_SELECCIONAR => Some(ICONO_SELECCIONAR),
            RUTA_ICONO_SELECCIONAR_LLENO => Some(ICONO_SELECCIONAR_LLENO),
            RUTA_CASETE_ATRAS => Some(CASETE_ATRAS),
            RUTA_CASETE_MEDIO1 => Some(SVG_CASETE_MEDIO1),
            RUTA_CASETE_MEDIO2 => Some(SVG_CASETE_MEDIO2),
            RUTA_CASETE_FRENTE => Some(CASETE_FRENTE),
            RUTA_CASETE_BOBINA => Some(CASETE_BOBINA),
            RUTA_CASETE_CINTA => Some(CASETE_CINTA),
            _ => None,
        };

        if let Some(bytes) = incrustado {
            return Ok(Some(Cow::Borrowed(bytes)));
        }

        // Cualquier otra ruta (carátulas) se lee directamente del disco.
        match std::fs::read(ruta) {
            Ok(bytes) => Ok(Some(Cow::Owned(bytes))),
            Err(error) => {
                crate::utils::diagnostico::anotar(&format!(
                    "activo: no se pudo leer {ruta}: {error}"
                ));
                Ok(None)
            }
        }
}
