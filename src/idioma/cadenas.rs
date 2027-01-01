//! Catálogo de cadenas de la interfaz.
//!
//! Las traducciones viven en `recursos/textos/{es,en,zh}.json` y se incrustan en el
//! binario con `include_str!`. La tabla se carga una sola vez y sus cadenas se
//! filtran a `&'static str` para que `Text::new` (que exige contenido `'static`)
//! no tenga que clonar. Una clave ausente cae al español y, si tampoco está, se
//! muestra la propia clave para que el fallo sea visible.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::{Idioma, actual};

macro_rules! claves {
    ($($variante:ident => $clave:literal,)*) => {
        /// Cadena traducible de la interfaz.
        ///
        /// Fuera de Windows hay claves que no se usan (botones de la barra de
        /// tareas, SMTC y asociaciones de archivos), por eso el lint de código
        /// muerto se silencia solo en esas plataformas.
        #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Clave {
            $($variante,)*
        }

        impl Clave {
            /// Nombre de la clave en los archivos de texto.
            pub fn clave(self) -> &'static str {
                match self {
                    $(Self::$variante => $clave,)*
                }
            }
        }

        /// Todas las claves, para comprobar la paridad de los catálogos.
        #[cfg(test)]
        const TODAS: &[Clave] = &[$(Clave::$variante,)*];
    };
}

claves! {
    // Categorías del sidebar y títulos de página.
    CategoriaInicio => "categoria.inicio",
    CategoriaAlbumes => "categoria.albumes",
    CategoriaCanciones => "categoria.canciones",
    CategoriaArtistas => "categoria.artistas",
    CategoriaFavoritos => "categoria.favoritos",
    CategoriaListas => "categoria.listas",
    CategoriaCola => "categoria.cola",
    CategoriaInfoTotal => "categoria.info.total",
    CategoriaInfoReproduccion => "categoria.info.reproduccion",
    DuracionHora => "duracion.hora",
    DuracionHoras => "duracion.horas",
    DuracionHoraMinuto => "duracion.hora_minuto",
    DuracionHorasMinuto => "duracion.horas_minuto",
    DuracionMinuto => "duracion.minuto",
    TituloAlbumSingular => "titulo.album.singular",
    TituloPistaSingular => "titulo.pista.singular",
    TituloPistaPlural => "titulo.pista.plural",
    TituloArtistaSingular => "titulo.artista.singular",
    TituloListaSingular => "titulo.lista.singular",
    TituloColaPlural => "titulo.cola.plural",
    ArtistaDesconocido => "artista.desconocido",
    SidebarMarca => "sidebar.marca",
    SidebarAjustes => "sidebar.ajustes",
    SidebarActualizar => "sidebar.actualizar",
    SidebarExpandir => "sidebar.expandir",
    SidebarContraer => "sidebar.contraer",

    // Botones y estados comunes.
    ComunNo => "comun.no",
    ComunSi => "comun.si",
    ComunCancelar => "comun.cancelar",
    ComunGuardar => "comun.guardar",
    ComunGuardando => "comun.guardando",
    ComunCrear => "comun.crear",
    ComunEditar => "comun.editar",
    ComunEliminar => "comun.eliminar",
    ComunExportar => "comun.exportar",
    ComunImportar => "comun.importar",
    ComunReproducir => "comun.reproducir",
    ComunPausa => "comun.pausa",
    ComunRepetir => "comun.repetir",
    VistaMaximizar => "vista.maximizar",
    VistaMinimizar => "vista.minimizar",
    ComunAleatorio => "comun.aleatorio",
    ComunTodo => "comun.todo",
    ComunOpciones => "comun.opciones",
    ComunFusionar => "comun.fusionar",
    ComunCerrar => "comun.cerrar",
    ComunQuitarCola => "comun.quitar_cola",
    ComunMinimizar => "comun.minimizar",
    ComunMaximizar => "comun.maximizar",
    ComunRestaurar => "comun.restaurar",
    ComunBuscarMayus => "comun.buscar.mayus",
    ComunQuitarBusqueda => "comun.quitar_busqueda",
    ComunOrdenarMayus => "comun.ordenar.mayus",
    ComunBucle => "comun.bucle",
    ComunSinResultados => "comun.sin_resultados",
    ComunSinReproduccion => "comun.sin_reproduccion",
    ComunSinCanciones => "comun.sin_canciones",
    ComunSinListas => "comun.sin_listas",
    ComunEscaneandoCambios => "comun.escaneando_cambios",
    ComunEscaneandoProgreso => "comun.escaneando_progreso",

    // Recuentos con singular y plural.
    PistaSingular => "plural.pista.singular",
    PistaPlural => "plural.pista.plural",
    ItemSingular => "plural.item.singular",
    ItemPlural => "plural.item.plural",

    // Estados vacíos.
    AlbumesVacios => "albumes.vacios",
    AlbumesVaciosDetalle => "albumes.vacios_detalle",
    AlbumesSinMusica => "albumes.sin_musica",
    ArtistasVacios => "artistas.vacios",
    CancionesVaciasDetalle => "canciones.vacias",
    ArtistaSinCancionesDetalle => "artista.sin_canciones",
    ColaVacia => "cola.vacia",
    FavoritosVacios => "favoritos.vacios",
    FavoritosVaciosDetalle => "favoritos.vacios_detalle",
    FavoritosSinResultadosDetalle => "favoritos.sin_resultados",
    ListasVaciasDetalle => "listas.vacias_detalle",
    ListaNoEncontrada => "listas.no_encontrada",
    ListaSinCancionesDetalle => "listas.sin_canciones",
    AlbumNoEncontrado => "album.no_encontrado",

    // Página de inicio.
    InicioSeleccionDia => "inicio.seleccion_dia",
    InicioRecienAnadido => "inicio.recien_anadido",
    InicioReproducirTodo => "inicio.reproducir_todo",
    InicioVerAlbumes => "inicio.ver_albumes",
    InicioVerTodo => "inicio.ver_todo",
    InicioMisAlbumes => "inicio.mis_albumes",
    InicioCancionesFavoritas => "inicio.canciones_favoritas",

    // Búsqueda de la barra de título.
    BuscarAqui => "buscar.aqui",

    // Panel de orden.
    OrdenPistas => "orden.pistas",
    OrdenNombre => "orden.nombre",
    OrdenAnio => "orden.anio",
    OrdenAgregado => "orden.agregado",
    OrdenAlbumes => "orden.albumes",
    OrdenDuracion => "orden.duracion",
    OrdenArtista => "orden.artista",
    OrdenAlbum => "orden.album",
    OrdenInvertir => "orden.invertir",
    OrdenarPor => "orden.por",
    CarpetasTodas => "carpetas.todas",

    // Ajustes.
    AjustesTitulo => "ajustes.titulo",
    AjustesPestanaGeneral => "ajustes.pestana.general",
    AjustesPestanaReproductor => "ajustes.pestana.reproductor",
    AjustesPestanaCarpetas => "ajustes.pestana.carpetas",
    AjustesPestanaApp => "ajustes.pestana.app",
    AjustesIdioma => "ajustes.idioma",
    AjustesTema => "ajustes.tema",
    AjustesTemaClaro => "ajustes.tema.claro",
    AjustesTemaOscuro => "ajustes.tema.oscuro",
    AjustesTemaSistema => "ajustes.tema.sistema",
    AjustesCategoria => "ajustes.categoria",
    AjustesZoom => "ajustes.zoom",
    AjustesEscalaMenor => "ajustes.escala.menor",
    AjustesEscalaMayor => "ajustes.escala.mayor",
    AjustesSeccionInterfaz => "ajustes.seccion.interfaz",
    AjustesSeccionSistema => "ajustes.seccion.sistema",
    AjustesEfectoVidrio => "ajustes.vidrio",
    AjustesEfectoVidrioAyuda => "ajustes.vidrio.ayuda",
    AjustesColoresInterfaz => "ajustes.colores_interfaz",
    AjustesColoresNeutro => "ajustes.colores.neutro",
    AjustesColoresNeutroAyuda => "ajustes.colores.neutro.ayuda",
    AjustesColoresColorido => "ajustes.colores.colorido",
    AjustesColoresColoridoAyuda => "ajustes.colores.colorido.ayuda",
    AjustesColoresPersonalizado => "ajustes.colores.personalizado",
    AjustesColoresPersonalizadoAyuda => "ajustes.colores.personalizado.ayuda",
    AjustesInterfazColorida => "ajustes.interfaz",
    AjustesInterfazColoridaAyuda => "ajustes.interfaz.ayuda",
    AjustesColoresReproduccion => "ajustes.reproduccion",
    AjustesColoresReproduccionAyuda => "ajustes.reproduccion.ayuda",
    AjustesColoresAlbumActual => "ajustes.album_actual",
    AjustesColoresAlbumActualAyuda => "ajustes.album_actual.ayuda",
    AjustesFondosColor => "ajustes.fondos_color",
    AjustesFondosColorAyuda => "ajustes.fondos_color.ayuda",
    AjustesBarraReproduccion => "ajustes.barra_reproduccion",
    AjustesCasetera => "ajustes.casetera",
    AjustesResplandor => "ajustes.resplandor",
    AjustesPildoraSonora => "ajustes.pildora_sonora",
    AjustesDesenfoqueBarra => "ajustes.desenfoque_barra",
    AjustesBobinas => "ajustes.bobinas",
    AjustesAsociar => "ajustes.asociar",
    AjustesAsociarAyuda => "ajustes.asociar.ayuda",
    AjustesPredeterminadaAyuda => "ajustes.predeterminada.ayuda",
    AjustesPredeterminadaAyudaLinux => "ajustes.predeterminada.ayuda.linux",
    AjustesHacerPredeterminada => "ajustes.hacer_predeterminada",
    AjustesAgregarCarpeta => "ajustes.agregar_carpeta",
    AjustesAbriendoExplorador => "ajustes.abriendo_explorador",
    AjustesMaximoCarpetas => "ajustes.maximo_carpetas",
    AjustesDobleClicRuta => "ajustes.doble_clic",
    AjustesDeteccion => "ajustes.deteccion",
    AjustesReindexar => "ajustes.reindexar",
    AjustesReescaneando => "ajustes.reescaneando",
    AjustesReescanear => "ajustes.reescanear",
    AjustesResetearTitulo => "ajustes.resetear.titulo",
    AjustesResetear => "ajustes.resetear",
    AjustesRespaldo => "ajustes.respaldo",
    AjustesRespaldoTitulo => "ajustes.respaldo.titulo",
    AjustesRespaldoDetalle => "ajustes.respaldo.detalle",
    AjustesRespaldoQuitar => "ajustes.respaldo.quitar",
    AjustesRespaldoError => "ajustes.respaldo.error",
    AjustesRestablecerTitulo => "ajustes.restablecer.titulo",
    AjustesRestablecer => "ajustes.restablecer",
    AjustesCache => "ajustes.cache",

    // Actualizaciones (solo Windows no-MSIX y Linux AppImage).
    AjustesActualizacionesTitulo => "ajustes.actualizaciones_titulo",
    AjustesInstalacionInmediata => "ajustes.instalacion_inmediata",
    AjustesBuscarActualizacion => "ajustes.buscar_actualizacion",
    AjustesActualizacionBuscando => "ajustes.actualizacion.buscando",
    AjustesActualizacionDescargando => "ajustes.actualizacion.descargando",
    AjustesActualizacionInstalar => "ajustes.actualizacion.instalar",
    AjustesActualizacionInstalando => "ajustes.actualizacion.instalando",
    AjustesActualizacionAlDia => "ajustes.actualizacion.al_dia",
    AjustesActualizacionError => "ajustes.actualizacion.error",
    AjustesActualizacionDisponible => "ajustes.actualizacion.disponible",
    AjustesActualizacionesTienda => "ajustes.actualizaciones_tienda",
    AjustesDetenerActualizaciones => "ajustes.detener_actualizaciones",
    ActualizadoTitulo => "actualizado.titulo",
    ActualizadoVersion => "actualizado.version",
    ActualizadoVerCambios => "actualizado.ver_cambios",
    AjustesBorrarCache => "ajustes.borrar_cache",
    AjustesZonaPeligro => "ajustes.zona_peligro",
    AjustesHechoEn => "ajustes.hecho_en",
    AjustesPor => "ajustes.por",
    AjustesDesarrollador => "ajustes.desarrollador",
    AjustesLicencia => "ajustes.licencia",
    AjustesPrivacidad => "ajustes.privacidad",
    AjustesConfirmarReset => "ajustes.confirmar_reset",
    AjustesConfirmarResetDetalle => "ajustes.confirmar_reset_detalle",
    AjustesConfirmarResetRiesgo => "ajustes.confirmar_reset_riesgo",
    AjustesConfirmarSinCarpetas => "ajustes.confirmar_sin_carpetas",
    AjustesConfirmarSinCarpetasDetalle => "ajustes.confirmar_sin_carpetas_detalle",
    AjustesConfirmarCache => "ajustes.confirmar_cache",
    AjustesConfirmarCacheDetalle => "ajustes.confirmar_cache_detalle",
    AjustesErrorBorrarPines => "ajustes.error_borrar_pines",

    // Atajos de teclado.
    AtajosTitulo => "atajos.titulo",
    AtajosReproduccion => "atajos.reproduccion",
    AtajosInterfaz => "atajos.interfaz",
    AtajosAbrev => "atajos.abrev",
    AtajosReproducirPausar => "atajos.reproducir",
    AtajosRetroceder => "atajos.retroceder",
    AtajosAdelantar => "atajos.adelantar",
    AtajosPistaAnterior => "atajos.pista_anterior",
    AtajosPistaSiguiente => "atajos.pista_siguiente",
    AtajosSubirVolumen => "atajos.subir_volumen",
    AtajosBajarVolumen => "atajos.bajar_volumen",
    AtajosAbrirAtajos => "atajos.abrir_atajos",
    AtajosAbrirAjustes => "atajos.abrir_ajustes",
    AtajosVistaInmersiva => "atajos.vista",
    AtajosBuscador => "atajos.buscador",
    AtajosOrden => "atajos.orden",
    AtajosCategoriaSiguiente => "atajos.categoria_siguiente",
    AtajosZoomMas => "atajos.zoom_mas",
    AtajosZoomMenos => "atajos.zoom_menos",
    AtajosCerrarDialogo => "atajos.cerrar",
    AtajosModoTeclado => "atajos.modo_teclado",
    AtajosNavegar => "atajos.navegar",
    AtajosRecorrer => "atajos.recorrer",
    AtajosExtremos => "atajos.extremos",
    AtajosActivar => "atajos.activar",
    AtajosMenu => "atajos.menu",
    AtajosAtras => "atajos.atras",
    AtajosTeclaEspacio => "atajos.tecla_espacio",
    AtajosTeclaRetroceso => "atajos.tecla_retroceso",

    // Ayuda de los carriles de seek y volumen mientras los enfoca el teclado.
    CarrilProgreso => "carril.progreso",
    CarrilVolumen => "carril.volumen",

    // Info de pista y etiquetas de metadatos.
    InfoTitulo => "info.titulo",
    InfoOrigen => "info.origen",
    InfoEtiquetas => "info.etiquetas",
    InfoAudio => "info.audio",
    InfoSenal => "info.senal",
    InfoSalida => "info.salida",
    InfoCalidadSinPerdida => "info.calidad.sin_perdida",
    InfoCalidadConPerdida => "info.calidad.con_perdida",
    InfoHastaNyquist => "info.hasta_nyquist",
    InfoRangoDinamico => "info.rango_dinamico",
    EtiquetaArchivo => "etiqueta.archivo",
    EtiquetaCarpeta => "etiqueta.carpeta",
    EtiquetaTamano => "etiqueta.tamano",
    EtiquetaFormato => "etiqueta.formato",
    EtiquetaCalidad => "etiqueta.calidad",
    EtiquetaCodec => "etiqueta.codec",
    EtiquetaBitrate => "etiqueta.bitrate",
    EtiquetaFrecuencia => "etiqueta.frecuencia",
    EtiquetaProfundidadBits => "etiqueta.profundidad_bits",
    EtiquetaCanales => "etiqueta.canales",
    EtiquetaDuracion => "etiqueta.duracion",
    EtiquetaRangoFrecuencias => "etiqueta.rango_frecuencias",
    EtiquetaRangoDinamico => "etiqueta.rango_dinamico",
    EtiquetaDispositivo => "etiqueta.dispositivo",
    EtiquetaFrecuenciaSalida => "etiqueta.frecuencia_salida",
    EtiquetaCanalesSalida => "etiqueta.canales_salida",
    EtiquetaTitulo => "etiqueta.titulo",
    EtiquetaArtista => "etiqueta.artista",
    EtiquetaAlbum => "etiqueta.album",
    EtiquetaArtistaAlbum => "etiqueta.artista_album",
    EtiquetaAnio => "etiqueta.anio",
    EtiquetaGenero => "etiqueta.genero",
    EtiquetaNumeroPista => "etiqueta.numero_pista",
    EditorNumeroPista => "editor.numero_pista",
    CampoCaratula => "campo.caratula",
    CampoTitulo => "campo.titulo",
    CampoArtista => "campo.artista",
    CampoAlbum => "campo.album",
    CampoArtistaAlbum => "campo.artista_album",
    CampoGenero => "campo.genero",
    CampoAnio => "campo.anio",
    CampoNombre => "campo.nombre",
    LetrasRecentrar => "letras.recentrar",
    MiniSiempreVisible => "mini.siempre_visible",
    MiniVolver => "mini.volver",
    MiniAbrir => "mini.abrir",

    // Letras.
    LetrasPestanaSincronizadas => "letras.pestana_sincronizadas",
    LetrasPestanaArchivo => "letras.pestana_archivo",
    LetrasPestanaLetras => "letras.pestana_letras",
    LetrasPestanaCasete => "letras.pestana_casete",
    LetrasBuscando => "letras.buscando",
    LetrasBuscandoPuntos => "letras.buscando_puntos",
    LetrasSinConexion => "letras.sin_conexion",
    LetrasConexionDetalle => "letras.conexion_detalle",
    LetrasSinResultados => "letras.sin_resultados",
    LetrasSinResultadosDetalle => "letras.sin_resultados_detalle",
    LetrasSincronizada => "letras.sincronizada",
    LetrasSinSincronizar => "letras.sin_sincronizar",
    LetrasSinSincronizadas => "letras.sin_sincronizadas",
    LetrasCache => "letras.cache",
    LetrasDeLrclib => "letras.de_lrclib",
    LetrasDeLrclibSinSincronizar => "letras.de_lrclib_sin_sincronizar",
    LetrasDeArchivo => "letras.de_archivo",
    LetrasSincronizadaArchivoAviso => "letras.sincronizada_archivo_aviso",
    LetrasVerSincronizada => "letras.ver_sincronizada",
    LetrasEncontradas => "letras.encontradas",
    LetrasEnUso => "letras.en_uso",
    LetrasUsarEsta => "letras.usar_esta",
    LetrasSinDetectadas => "letras.sin_detectadas",
    LetrasPlaceholder => "letras.placeholder",

    // Menú de pista, listas y formularios.
    MenuQuitarFavoritos => "menu.quitar_favoritos",
    MenuAnadirFavoritos => "menu.anadir_favoritos",
    AvisoQuitadoFavoritos => "aviso.quitado_favoritos",
    AvisoAnadidoFavoritos => "aviso.anadido_favoritos",
    AvisoMoverFavoritosBloqueado => "aviso.mover_favoritos_bloqueado",
    MenuAnadirLista => "menu.anadir_lista",
    MenuAnadirCola => "menu.anadir_cola",
    MenuSalida => "menu.salida",
    MenuSinSalida => "menu.sin_salida",
    MenuColaAlFinal => "menu.cola_al_final",
    MenuColaDespuesActual => "menu.cola_despues_actual",
    MenuReproducirNuevaCola => "menu.reproducir_nueva_cola",
    MenuNuevaLista => "menu.nueva_lista",
    MenuIrAlbum => "menu.ir_album",
    MenuAbrirCarpeta => "menu.abrir_carpeta",
    MenuQuitarLista => "menu.quitar_lista",
    MenuQuitarListaNombre => "menu.quitar_lista_nombre",
    MenuSeleccionar => "menu.seleccionar",
    MenuQuitarSeleccion => "menu.quitar_seleccion",
    AvisoAnadidoLista => "aviso.anadido_lista",
    AvisoImportadoFavoritos => "aviso.favoritos_importados",
    AvisoImportadoLista => "aviso.lista_importada",
    AvisoImportadoSinCambios => "aviso.importado_sin_cambios",
    AvisoListasImportadas => "aviso.listas_importadas",
    AvisoImportarError => "aviso.importar_error",
    AvisoGuardadoError => "aviso.guardado_error",
    AvisoExportarError => "aviso.exportar_error",
    AvisoYaEnLista => "aviso.ya_en_lista",
    AvisoQuitadoLista => "aviso.quitado_lista",
    AvisoListaBorrada => "aviso.lista_borrada",
    ListaConfirmarBorrar => "lista.confirmar_borrar",
    ListaConfirmarBorrarDetalle => "lista.confirmar_borrar_detalle",
    ListaCreada => "lista.creada",
    ListaRenombrada => "lista.renombrada",
    ListaFecha => "lista.fecha",
    ListaFechaCorta => "lista.fecha_corta",
    FormularioPlaceholder => "formulario.placeholder",
    FormularioEditar => "formulario.editar",
    FormularioNueva => "formulario.nueva",
    MenuEditarLista => "menu.editar_lista",
    MenuBorrarLista => "menu.borrar_lista",
    MenuEditarAlbum => "menu.editar_album",
    MenuBorrarAlbum => "menu.borrar_album",
    ConfirmarSiBorrar => "confirmar.si_borrar",

    // Editor de metadatos.
    EditorTitulo => "editor.titulo",
    EditorAlbumTitulo => "editor.album.titulo",
    AvisoNumeroInvalido => "aviso.numero_invalido",
    AvisoAnioInvalido => "aviso.anio_invalido",
    AvisoMetadatosGuardados => "aviso.metadatos_guardados",
    AvisoMetadatosError => "aviso.metadatos_error",
    CaratulaCambiar => "caratula.cambiar",
    CaratulaQuitar => "caratula.quitar",
    CaratulaRestablecer => "caratula.restablecer",
    AvisoImagenGrande => "aviso.imagen_grande",
    AvisoImagenInvalida => "aviso.imagen_invalida",

    // Fusión de álbumes.
    FusionTitulo => "fusion.titulo",
    FusionCaratulaTitulo => "fusion.caratula_titulo",
    FusionBuscar => "fusion.buscar",
    FusionSinDestino => "fusion.sin_destino",
    FusionSinResultados => "fusion.sin_resultados",
    FusionConfirmarTitulo => "fusion.confirmar_titulo",
    FusionConfirmarDetalle => "fusion.confirmar_detalle",
    FusionAceptar => "fusion.aceptar",
    AvisoFusionHecha => "aviso.fusion_hecha",
    AvisoFusionError => "aviso.fusion_error",

    // Reproducción.
    AvisoAudioError => "aviso.audio_error",
    AvisoRendimientoMonitor => "aviso.rendimiento_monitor",

    // Papelera y confirmaciones.
    ConfirmarPapelera => "confirmar.papelera",
    ConfirmarPapeleraDetalle => "confirmar.papelera_detalle",
    ConfirmarPapeleraVarias => "confirmar.papelera_varias",
    ConfirmarPapeleraAlbum => "confirmar.papelera_album",
    ConfirmarPapeleraAlbumDetalle => "confirmar.papelera_album_detalle",
    ConfirmarBorrar => "confirmar.borrar",
    ConfirmarBorrarDefinitivamente => "confirmar.borrar_definitivamente",
    CancionGenerica => "cancion.generica",
    AvisoEnviadaPapelera => "aviso.enviada_papelera",
    AvisoEnviadasPapelera => "aviso.enviadas_papelera",
    AvisoCancionEliminada => "aviso.cancion_eliminada",
    AvisoEliminadasVarias => "aviso.eliminadas_varias",
    AvisoErrorEliminar => "aviso.error_eliminar",
    AvisoErrorEliminarVarias => "aviso.error_eliminar_varias",
    AvisoQuitadoCola => "aviso.quitado_cola",
    AvisoHecho => "aviso.hecho",
    AvisoCarpetaNoValida => "aviso.carpeta_no_valida",
    AvisoEscaneoTerminado => "aviso.escaneo_terminado",
    AvisoLetraPinError => "aviso.letra_pin_error",
    AvisoDescargandoActualizacion => "aviso.descargando_actualizacion",
    AvisoActualizacionGuardada => "aviso.actualizacion_guardada",
    AvisoErrorActualizacion => "aviso.error_actualizacion",

    // Modo teclado.
    AvisoModoTeclado => "aviso.modo_teclado",

    // Superficies del sistema.
    SistemaPausar => "sistema.pausar",
    SistemaAnterior => "sistema.anterior",
    SistemaSiguiente => "sistema.siguiente",
    SistemaExportarLista => "sistema.exportar_lista",
    SistemaImportarLista => "sistema.importar_lista",
    SistemaFiltroM3u8 => "sistema.filtro_m3u8",
    SistemaElegirCaratula => "sistema.elegir_caratula",
    SistemaFiltroImagen => "sistema.filtro_imagen",
    SistemaSeleccionarCarpeta => "sistema.seleccionar_carpeta",
    AsociacionTipo => "asociacion.tipo",
    AsociacionDescripcion => "asociacion.descripcion",

    // Pantalla de bienvenida sin carpetas de colección.
    BienvenidaTitulo => "bienvenida.titulo",
    BienvenidaSinCarpetas => "bienvenida.sin_carpetas",
    BienvenidaUsarPorDefecto => "bienvenida.usar_por_defecto",
    BienvenidaAceptar => "bienvenida.aceptar",
    BienvenidaSalir => "bienvenida.salir",

    // Instalador y desinstalador propios de Windows.
    InstaladorTitulo => "instalador.titulo",
    InstaladorIconoEscritorio => "instalador.icono_escritorio",
    InstaladorIconoInicio => "instalador.icono_inicio",
    InstaladorInstalar => "instalador.instalar",
    InstaladorReinstalar => "instalador.reinstalar",
    InstaladorYaInstalado => "instalador.ya_instalado",
    InstaladorInstalando => "instalador.instalando",
    InstaladorListo => "instalador.listo",
    InstaladorAbrir => "instalador.abrir",
    InstaladorErrorTitulo => "instalador.error_titulo",
    InstaladorErrorDesinstalar => "instalador.error_desinstalar",
    InstaladorReintentar => "instalador.reintentar",
    InstaladorDesinstalarTitulo => "instalador.desinstalar_titulo",
    InstaladorDesinstalarTexto => "instalador.desinstalar_texto",
    InstaladorDesinstalar => "instalador.desinstalar",
    InstaladorDesinstalando => "instalador.desinstalando",
    InstaladorQuitarDatos => "instalador.quitar_datos",
}

/// Cadena con marcas sustituidas, p. ej. `{nombre}`.
pub fn texto_con(clave: Clave, valores: &[(&str, &str)]) -> String {
    texto_con_en(clave, valores, actual())
}

/// Variante de [`texto_con`] con el idioma explícito, para pruebas.
pub fn texto_con_en(clave: Clave, valores: &[(&str, &str)], idioma: Idioma) -> String {
    let mut salida = texto_en(clave, idioma).to_string();

    for (marca, valor) in valores {
        salida = salida.replace(marca, valor);
    }

    salida
}

const ESPANOL: &str = include_str!("../../recursos/textos/es.json");
const INGLES: &str = include_str!("../../recursos/textos/en.json");
const CHINO: &str = include_str!("../../recursos/textos/zh.json");

type Tabla = HashMap<&'static str, &'static str>;

fn tablas() -> &'static [Tabla; 3] {
    static TABLAS: OnceLock<[Tabla; 3]> = OnceLock::new();

    TABLAS.get_or_init(|| [cargar(ESPANOL), cargar(INGLES), cargar(CHINO)])
}

fn cargar(fuente: &'static str) -> Tabla {
    let crudo: HashMap<String, String> = match serde_json::from_str(fuente) {
        Ok(crudo) => crudo,
        Err(error) => {
            crate::utils::diagnostico::anotar(&format!("idioma: catálogo inválido: {error}"));
            HashMap::new()
        }
    };

    // Las cadenas se liberan una sola vez al arrancar: así el resto de la app
    // recibe `&'static str` sin clonar en cada render.
    crudo
        .into_iter()
        .map(|(clave, valor)| {
            let clave: &'static str = Box::leak(clave.into_boxed_str());
            let valor: &'static str = Box::leak(valor.into_boxed_str());
            (clave, valor)
        })
        .collect()
}

/// Cadena de `clave` en el idioma activo.
pub fn texto(clave: Clave) -> &'static str {
    texto_en(clave, actual())
}

/// Cadena de `clave` en `idioma`, con el español como respaldo.
pub fn texto_en(clave: Clave, idioma: Idioma) -> &'static str {
    let tablas = tablas();

    tablas[idioma as usize]
        .get(clave.clave())
        .or_else(|| tablas[Idioma::Espanol as usize].get(clave.clave()))
        .copied()
        .unwrap_or_else(|| clave.clave())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn crudas(fuente: &str) -> HashMap<String, String> {
        serde_json::from_str(fuente).expect("catálogo JSON válido")
    }

    #[test]
    fn todos_los_catalogos_tienen_las_mismas_claves() {
        let es = crudas(ESPANOL);
        let en = crudas(INGLES);
        let zh = crudas(CHINO);
        let mut claves_es: Vec<_> = es.keys().cloned().collect();
        let mut claves_en: Vec<_> = en.keys().cloned().collect();
        let mut claves_zh: Vec<_> = zh.keys().cloned().collect();

        claves_es.sort();
        claves_en.sort();
        claves_zh.sort();
        assert_eq!(claves_es, claves_en);
        assert_eq!(claves_es, claves_zh);
    }

    #[test]
    fn toda_clave_declarada_existe_en_los_catalogos() {
        let es = crudas(ESPANOL);
        let en = crudas(INGLES);
        let zh = crudas(CHINO);

        for clave in TODAS {
            assert!(
                es.contains_key(clave.clave()),
                "falta en es.json: {}",
                clave.clave()
            );
            assert!(
                en.contains_key(clave.clave()),
                "falta en en.json: {}",
                clave.clave()
            );
            assert!(
                zh.contains_key(clave.clave()),
                "falta en zh.json: {}",
                clave.clave()
            );
        }
    }

    #[test]
    fn cada_idioma_resuelve_su_cadena() {
        assert_eq!(
            texto_en(Clave::CategoriaAlbumes, Idioma::Espanol),
            "Álbumes"
        );
        assert_eq!(texto_en(Clave::CategoriaAlbumes, Idioma::Ingles), "Albums");
        assert_eq!(texto_en(Clave::CategoriaAlbumes, Idioma::Chino), "专辑");
    }

    #[test]
    fn sustituye_las_marcas_de_texto_con() {
        assert_eq!(
            texto_con(Clave::AvisoAnadidoLista, &[("{nombre}", "Rock")]),
            "Añadido a «Rock»"
        );
    }
}
