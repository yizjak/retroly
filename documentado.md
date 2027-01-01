# Notas técnicas (GPUI 0.3 + gpui-base 1.0 + rodio 0.23 + lofty 0.25)

Documentación práctica extraída del código y de las dependencias para que un
agente no tenga que investigar la API desde cero.

**Referencia técnica.** La política y el comportamiento están en `AGENTS.md`;
los procedimientos de publicación, actualización, instalación y empaquetado en
`release.md`; el producto en `README.md`. Aquí va solo el detalle técnico:
firmas, componentes, medidas, estados, fórmulas y pitfalls. No repitas política
ni procedimientos.

## Índice

- **1** — Shell GPUI: `src/ui`, `src/comps`, estado, ventana, foco, modales,
  reproductor, inmersiva, letras, mini, escritorio y componentes.
- **2** — rodio 0.23: reproducción y vúmetro.
- **3** — lofty 0.25: metadatos, carátula, escritura y papelera (`trash`).
- **4** — Colores por carátula (Material 3): extracción y paletas.
- **5** — Notas de implementación de Retroly: proceso, persistencia, colección,
  letras, idioma y selección múltiple.
- **6** — Empaquetado MSIX (`winapp`) y detalles internos del release/actualizador.
- **7** — Linux y WSL: estado de verificación, preparación del entorno y WSLg.
- **8** — Gotchas de esta máquina (Windows).

---

## 1. Shell GPUI (`src/ui` y `src/comps`)

- **Paleta**: la extracción Material 3 pura vive en `src/paleta_album.rs`
  (`PaletaAlbum`, `PaletasCaratula`, `mezclar_rgb`). El tema, medidas y
  constantes de UI viven en `src/tema.rs`; `src/ui/tema.rs` los traduce a
  tokens GPUI.
- **Componentes**: `BurbujaTooltip::nuevo(texto)` permite construir la burbuja
  desde un `.tooltip(...)` de GPUI y normaliza a caja de frase los textos todo
  en mayúsculas (`idioma::normalizar_tooltip`: «INFORMACIÓN» → «Información»,
  «BUCLE» → «Bucle»; los mixtos como «Ctrl + ↑ / ↓ …» no cambian).
  `BotonPixelado::paleta(PaletaAlbum)` tiñe
  el botón con los colores de la paleta activa (acento, sobre-acento, panel_alt
  y texto). `comps::tokens::sombra_menu()` centraliza la sombra de menús y
  desplegables (0/8, blur 20, negro al 0x55); `MS_ANIMACION_MENU` (200 ms) y
  `MS_CIERRE_MENU` (120 ms) con `MS_MARGEN_CIERRE_MENU` regulan el despliegue y
  el cierre.
- **Ventana**: en Windows las zonas libres de la barra de título, sidebar e
  inmersiva usan `window_control_area(WindowControlArea::Drag)`; solo maximizar
  lleva `WindowControlArea::Max` (Snap Layouts). Minimizar y cerrar son botones
  cliente con `on_click`, sin `WindowControlArea`. En Linux se ocultan los
  botones propios y mandan las decoraciones del servidor. La cabecera de la
  inmersiva añade una franja de arrastre absoluta en sus 6 px superiores para
  que con la ventana maximizada Windows reciba `HTCAPTION` hasta el borde.
- **Carátulas**: `gpui::img(PathBuf)` carga la imagen local directamente por
  `Resource::Path`; `ui/caratulas.rs` añade el respaldo con el icono de curvas
  y el marco redondeado.
- Las vistas viven en `src/ui/{sidebar,barra_titulo,ordenar,menus}.rs` y
  `src/ui/categorias/{vistas,detalles}.rs` como `impl Raiz`; el estado y la
  reproducción siguen en `src/ui/raiz.rs`, `src/ui/acciones.rs` y
  `src/ui/reproductor/*.rs`.
- **Tipografía, iconos y medidas**: escala unificada en `tema.rs`
  (`TEXTO_S/M/L/TITULO`: 12/14/18/24 px; karaoke 17/22 redondeado y parallax
  24→36 con tokens propios; excepciones compactas `TEXTO_BUSCADOR`/`ALTO_BUSCADOR`
  28 y `ALTO_CAMPO_COMPACTO` 20); iconos enteros `ICONO_S` 14, `ICONO_M` 16 (por
  defecto), `ICONO_L` 18; cajas de botón 22/26/30/40: el play/pausa es siempre
  la mayor, 40 (`LADO_BOTON_ICONO_GRANDE + AUMENTO_BOTON_PLAY`), y los botones
  redondos a su lado usan 30 (`LADO_BOTON_ICONO_GRANDE`); los `BotonRetro`
  primarios de texto usan `TamanoBoton::Md` (32 de alto) y los secundarios
  `TamanoBoton::Sm` (28); mini: transportes 40, bocina 16
  en caja 26, columna 56;
  ojo, curvas de portada y cinta del casete relativos a su contenedor. Medidas de
  la tabla (campos, botones de texto, insignias 22/18, portada de lista 32, X y
  acciones 30, desplegables 28, isotipo y créditos, times y aviso derivados de
  `TEXTO_M`) en `tema.rs`; interlineados en em (`INTERLINEADO_TITULO` 1,05; texto
  base 1,4286; fila de dos líneas `INTERLINEADO_FILA` 1,15; casete 1,15; insignia
  18/14) con `alto_linea` redondeado (`alto_titulo_h4()` = 27 px) y hueco
  título-subtítulo (`GAP_TITULO_SUBTITULO`) a 2 px.
- **Root de `gpui-base`**: `ui/arranque.rs` monta `gpui_base::Root::new(raiz,
  window, cx)` como vista de ventana para que `Tab`/`Shift+Tab` recorran los tab
  stops y funcionen las capas base. En GPUI 0.3 un `FocusHandle` explícito debe
  crearse con `.tab_stop(true)`; el `.tab_stop(true)` del elemento no modifica
  un handle ya existente (solo los auto-creados).
- **Teclado global**: `Raiz::manejar_tecla` atiende `Esc`, `F1`/`F2`,
  flechas/`Tab`/`Enter` del cuadro de orden y `Enter` del sidebar; `Ctrl+Tab` se
  aplica en `capture_key_up` (`manejar_tecla_soltar`). Solo `Tab`/`Shift+Tab`
  puro fuera de campos enciende el modo teclado; `Ctrl+Enter` alterna la vista
  inmersiva sin encenderlo (si el modo ya está activo enfoca el primer control
  de la vista de destino). El clic/rueda lo apagan en captura con
  `guarda_raton` (ver «Modo teclado y ratón»). Los
  botones enfocados del sidebar viven en `foco_sidebar_*` y `focos_categoria`;
  los del título en `foco_boton_*`.
- **Barra de título**: con `bienvenida_abierta` queda bloqueada (solo isotipo y
  botones de ventana en Windows, sin título/buscador/orden/Atrás, barra
  transparente a ancho completo). El título se recorta con `«…»` midiendo con
  `window.text_system().layout_line` en Kode Mono 14 px NORMAL (`TEXTO_M`, no con
  el truncado del motor); si no queda recorte y es categoría se deja el recuento,
  si es detalle solo el isotipo. Atrás entra/sale en 220 ms (`ease_out_quint`,
  la salida invierte la curva); el id de animación incluye la generación.
  Superficies: todas las vistas (`Raiz::vista_sin_cabecera`) dejan que el
  contenido viaje bajo la barra y pintan en ella el degradado
  opaco→`ALFA_BARRA_TITULO`.
- **`window_control_area` en GPUI**: solo genera hitbox si el div tiene `.id` y
  la propiedad de área (`Drag`/`Max`) está en el mismo elemento. Windows resuelve
  el arrastre y Snap Layouts; minimizar/cerrar son botones cliente (`on_click`)
  sin `Min`/`Close` para no duplicar el tooltip nativo. Todas las zonas de
  arrastre (barra, sidebar, inmersiva, mini) llevan id propio.
- **Buscador (`ui/busqueda.rs`)**: al abrir, el botón de la barra de título se
  desvanece 120 ms solo en opacidad (`MS_OCULTAR_BOTON_BUSCAR`, sin foco ni clic
  mientras está oculto) y después sale del layout (`boton_buscar_retirado`), de
  modo que la zona de arrastre de la topbar ocupa su hueco; al cerrar reaparece
  con el mismo fundido y recupera `foco_boton_buscar`. `Raiz::render_busqueda`
  pinta en el contenedor derecho una capa absoluta con `bounds_contenedor_derecha`
  y la caja sin velo (el clic fuera cierra en captura y sigue hasta el elemento
  de debajo; hover, clic y rueda normales). `morph_busqueda` hace aparecer la
  caja desde el centro del topbar (empieza centrada al 25 % de ancho y 60 % de
  alto, sin elemento de origen) y la recoge al cerrar (240 ms, `ease_out_quint`,
  id por generación; `reduce_motion` la hace instantánea); la opacidad de la caja
  sigue el avance (`opacidad_caja`), así al cerrar termina en 0. Las medidas se
  convierten a unidades de diseño con `a_diseno` antes de aplicar `px()`, para no
  escalar dos veces con zoom. El chip de alcance va entre la lupa y el input, es
  un desplegable (`render_selector_alcance`, opciones `Todo` → vista actual →
  categorías), se mueve con flechas, `Enter`/`Espacio` confirma, `Esc` cierra y
  clic fuera lo cierra; mide sus bounds en `bounds_chip_busqueda` y es enfocable
  (`foco_chip_busqueda`, `indice_selector_busqueda`). El placeholder único es
  `BuscarAqui` («¿Qué buscas?»), pintado como capa propia con tono
  `ALFA_ICONO_BUSQUEDA` sobre `anillo_foco()` cuando la consulta está vacía
  (`InputState` no usa placeholder nativo; `InputBase` conserva `aria_label`).
  Los botones de borrar todo (solo con texto, `foco_limpiar_busqueda`) y X de
  cerrar (`foco_cerrar_busqueda`) van al final; la X cierra con o sin texto.
  `consulta_suficiente_busqueda` exige al menos 2 caracteres (tras `trim`; máx.
  40) y conserva el texto de `input_busqueda` en `consulta_busqueda`; el foco
  inicial usa `enfocar_al_final`. `Esc`, botón o `Ctrl+F` cierran con texto y
  enfocan `foco_boton_buscar`; con la búsqueda abierta, `Ctrl+F` no cierra:
  limpia el texto y vuelve a `alcance_de_vista_actual()` sin cambiar
  `generacion_buscador` (sin animación). Vaciar el texto o pulsar borrar todo no
  cierra ni cambia el alcance; Backspace con el campo vacío pasa el alcance a
  `Todo`. El clic fuera se resuelve en captura desde un lienzo global de
  `Raiz::vista` (`procesar_clic_busqueda`): una capa modal/menú abierta o la vista
  inmersiva no lo procesan; topbar entera, barra del reproductor (con
  popup/bocina), caja, resultados y selector están exentos. Solo `Ordenar` cierra
  la búsqueda al abrir su cuadro; sidebar y sus acciones cierran al pulsar,
  `abrir_mini` la cierra y la rueda no la cierra ni se bloquea (`bloqueo_rueda`
  ya no la incluye; el panel de resultados conserva su `RuedaSuave`). El botón
  Atrás y `retroceder_vista` llaman a `sincronizar_busqueda_con_vista` sin
  cerrarla; al abrir el alcance sale de la vista (`AlcanceBusqueda::None` =
  Todo/global). El panel de resultados es un `uniform_list` de filas de 52 px
  (cabeceras y resultados) envuelto en `panel_desplegable_vertical`, con
  `panel_traslucido(ALFA_BARRA_FLOTANTE)` del tema (sin tinte de paleta de
  página) y `backdrop_blur` de `DESENFOQUE_BARRA_FLOTANTE`, alto automático
  `filas * 52 + 2` topado por `espacio_barra_play +
  MARGEN_RESULTADOS_SOBRE_BARRA` (100 px por encima de la barra), `RuedaSuave`
  sin `respetar_bloqueo` y `sombras_scroll_dinamicas_inset(base_scroll,
  fondo_panel, RADIO_TARJETA)`. El panel lleva `overflow_hidden()` y las
  cabeceras usan `resalte_fila` redondeado. Solo con más de una categoría con
  resultados, las categorías con más de 6 resultados se pliegan por defecto
  (`resultados_expandidos: [bool; 4]`) y la cabecera toggla con flecha
  derecha/abajo; si hay una única categoría se muestran todos; el acordeón solo
  oculta filas y la cola usa `resultados_busqueda()` completo. En modo teclado
  `Tab`/`Shift+Tab` cicla chip → input → borrar (si hay texto) → X
  (`mover_foco_busqueda`); `↓` en el campo con resultados entra al cursor y `↑`
  en la primera fila vuelve al campo. La capa de búsqueda tiene prioridad sobre
  la vista de fondo: `contexto_cursor`, `ajustar_cursor_valido`,
  `ambito_seleccion_actual`, `ruta_en_cursor`, `desplazar_cursor`,
  `activar_cursor_actual` y `abrir_menu_en_cursor` atienden
  `ZonaLista::Resultados`/`Ambito::Resultados` (cabeceras, álbumes, artistas,
  listas, canciones y selección múltiple con menú). `Esc` cierra y devuelve foco
  a `foco_boton_buscar`. Sin modo teclado, `↑`/`↓` en el campo mueven
  `cursor_lista` sobre `ZonaLista::Resultados` saltando cabeceras
  (`mover_cursor_resultados_busqueda`) y `Enter` llama a
  `activar_cursor_actual`; el cursor se pinta aunque el modo esté apagado. Con
  alcance `Albumes`, `Artistas` o `Listas`, debajo de cada resultado se insertan
  filas `Cancion { subresultado: true }`; en álbum y artista solo las pistas cuyo
  título contiene el término (buscar el nombre del álbum no despliega todas sus
  pistas) y en listas por título/artista/álbum (mismo índice de canción y cola).
  Al pulsar un álbum/artista/lista se abre su vista; una canción crea la cola
  con las canciones de resultados deduplicadas por ruta y arranca en la pulsada.
  El cálculo se cachea en `cache_resultados` con consulta, alcance, revisión de
  colección, versiones de favoritos, firma de listas, carpeta y criterios de
  orden; la vista de fondo no se filtra. `Raiz::busqueda` queda siempre vacío; el
  texto activo vive en `consulta_busqueda`.
- **Sidebar**: las filas usan `silueta_pixelada(..., 4.0)` para selección y hover
  opaco, `group_hover` para teñir icono/etiqueta/recuento en el acento, recorte
  de etiqueta con `.truncate()`, tooltip solo contraído y anillo de foco de 2 px
  fuera de la fila (`anillo_fila`). El botón contraer/expandir conserva
  `aria_label` dinámico `sidebar.contraer`/`sidebar.expandir` sin tooltip
  anclado. `BotonPixelado::giro(0.5)` gira el glifo
  180° (usado en contraer/expandir). `F1`/`F2` y las filas ATAJOS/AJUSTES
  llaman a `abrir_atajos`/`abrir_ajustes`.
- **Cambio de categoría animado**: `Raiz::fijar_categoria` no aplica el cambio
  al instante; la máquina `TransicionCategoria` (fases `Estable`/`Salida`/
  `Entrada`, `velo` 0..1 y `offset` en px) la avanza un bucle de frames de
  16 ms (`iniciar_bucle_transicion_categoria`/`avanzar_transicion_categoria`,
  reloj `Instant` real, no un temporizador fijo de salida):
  - Salida (130 ms, smoothstep): el velo `0→1` y el contenido se desplaza a
    `-8·dir`; al llegar a 1 (velo opaco) se llama a `aplicar_categoria` y
    arranca la entrada con reloj propio. El cambio nunca ocurre antes de que la
    salida termine, así que no hay corte a mitad de fundido aunque un frame se
    retrase.
  - Entrada (165 ms, ease-out cúbico): el velo `1→0`, el contenido entra desde
    `+8·dir` hasta 0 y `mezcla_paleta` va de 0 a 1. `paleta_interfaz` devuelve
    `paleta_desde.mezclar(paleta_base, mezcla_paleta)` (`PaletaAlbum::mezclar`,
    RGB por canal), así la barra de título, el sidebar y los controles cambian
    de paleta sin saltos al salir de un detalle adaptado; `render_barra_titulo`
    mezcla su borde desde el de la vista adaptada (o el del tema) al del tema
    (el fondo de la barra sigue la regla de página adaptada, sin animarse).
  `pagina_con_transicion_categoria` (en `Raiz::vista`, alrededor de
  `render_vista`) mantiene el envoltorio desde la primera transición y pinta
  un `div` absoluto con `bg(tema::fondo()).opacity(velo)` sobre el contenido en
  lugar de aplicar `.opacity` al contenido: el velo funde tarjetas, sombras y
  carátulas como un todo sin transparencias internas, y el fondo de página
  (mismo color) no parpadea al cambiar. `dir` = +1 si el destino está más abajo
  en `CATEGORIAS_SIDEBAR` y -1 si está arriba. Un clic en otra categoría
  durante la salida conserva el fundido y solo cambia `destino` (reancla
  `velo`/`offset` si cambia el sentido); cancelar con la categoría actual pasa
  a entrada desde el velo actual; interrumpir una entrada arranca la salida
  desde el velo/offset actuales. `reduce_motion` aplica el cambio al instante.
  `transicion_categoria` empieza en `None`: el arranque no anima ni envuelve la
  página.
- **Cuadro de orden**: el botón captura su rectángulo con un `canvas` en
  `bounds_orden` y el panel se ancla ahí; despliegue por máscara de 200 ms y
  cierre con fundido de 120 ms + 20 ms de margen (`panel_desplegable`), con id
  por generación. El foco es propio (`indice_foco_orden`):
  flechas/`Tab` recorren criterios, Invertir y Resetear (este último solo si hay
  cambios), `Enter`/`Espacio` activan y `Esc` cierra devolviendo el foco a
  `foco_boton_ordenar`. Al abrirlo se cierra el buscador aunque tenga texto
  (`cerrar_buscador_sin_foco`, que conserva la consulta) y abrir el buscador
  recoge el orden sin animación, de modo que nunca conviven ambos. La rueda sobre el panel
  se detiene con `comps::scroll::bloqueo_rueda` (canvas absoluto que registra
  una captura de `ScrollEvent` en último lugar y hace `stop_propagation` dentro
  de sus bounds).
#### Álbumes y artistas

- **Rejilla de álbumes**: `ui/categorias/vistas.rs` virtualiza por filas y calcula las
  columnas con el ancho del contenido menos el sidebar, con tope de 8 solo en la categoría Álbumes; los favoritos de Inicio usan el ancho completo sin tope (bloque centrado, última
  fila alineada a la izquierda); las portadas se piden al montar las filas
  visibles y el icono de curvas queda centrado si no hay carátula.
  `album_tarjeta_hover`
  en `Raiz` enciende las marquesinas de título y artista solo con el puntero
  encima; el álbum en curso pinta el fondo `panel_alt` decorativo con
  `inset(-8)`, borde de 2 px del acento (al 50 % en pausa) y un resplandor de
  dos `BoxShadow` alimentado por `resplandor_album` (animado en `Raiz` al cambiar
  `reproduciendo`, no por tarjeta; con `reduce_motion` salta directo al valor
  final; en la portada de la rejilla y en la carátula
  grande del detalle, solo si suena esa pista, el resplandor es doble sombra de
  4 px al 65 % + 8 px al 32 %, sin ampliar el alcance y sin sombra en el fondo de
  la tarjeta). El cursor de teclado pinta un anillo de acento con
  `anillo_cursor`. Al cambiar el número de columnas la rejilla se reacomoda al
  instante, sin fundido ni pestañeo (también en favoritos de Inicio y en el
  detalle de artista).
- **Álbumes y favoritos**: `ui/categorias/vistas.rs` pinta la grilla de Álbumes
  con un `ScrollHandle` propio (`Raiz::handle_albumes`, `RuedaSuave`,
  `BarraScroll`, sombras y `muestreo_scroll` que re-renderiza la ventana visible
  al desplazar) en lugar de `UniformList`; `indices_visibles()` incluye todos los
  álbumes (también los fijados), sin cabeceras ni línea divisora. Solo se montan
  las filas visibles más un overscan (`ALTO_FILA_ALBUM`) y la retícula va
  centrada con ancho `ancho_fila`. `inicio_filas_grilla_albumes` marca el inicio
  de la grilla; el cursor de teclado usa `mover_cursor` genérico con
  `total_albumes_cursor`/`album_en_cursor` y `desplazar_cursor` con
  `handle_albumes`. Las tarjetas comparten `construir_tarjeta_album`
  (`EstiloTarjetaAlbum`): `albumes_favoritos` decide el icono de estrella
  (`RUTA_ICONO_FAVORITOS`/`RUTA_ICONO_FAVORITO_LLENO`) y
  `Raiz::alternar_favorito_album` añade al final o quita, guarda y muestra
  `AvisoAnadidoFavoritos`/`AvisoQuitadoFavoritos` sin mover el álbum de la
  grilla. El fantasma `FantasmaAlbum` es solo la carátula. `FavoritosAlbumes`
  (`coleccion/favoritos_albumes.rs`, `favoritos_albumes.json`) guarda entradas
  ordenadas `{titulo, artista, ruta_ancla}`; la identidad se resuelve por la
  pista ancla y cae a título/artista si desaparece, y
  `Raiz::albumes_favoritos_visibles()` devuelve `(posición guardada, índice de
  álbum)` cacheado por colección, versión, búsqueda y carpeta (ignora
  orden/invertir). El reordenado se hace en la sección de favoritos de Inicio
  (`ui/categorias/inicio.rs`) con `ArrastreAlbum` en `on_drag`, `on_drag_move`
  en la raíz y `on_mouse_up` (`mover_arrastre_album`/`soltar_arrastre_album`):
  las tarjetas se posicionan en absoluto con `envolver_muelle_album` y
  `plan_huecos_favoritos` (mismo compactado de huecos y muelles que antes);
  `bounds_inicio_favoritos` captura la retícula con `canvas` y
  `indice_insercion_grilla` calcula la inserción visual; `columnas_albumes` la
  fija `render_inicio`. Solo reordena dentro de favoritos y soltar fuera cancela;
  si se suelta fuera de la ventana, `render_inicio` aplica el destino pendiente
  cuando `arrastre_album` sigue activo pero GPUI ya no tiene drag activo. Con
  `carpeta_filtro` activo no se reordena (`puede_reordenar_favoritos()`) y
  `on_drag` muestra `AvisoMoverFavoritosBloqueado`. Al soltar, `album_soltado`
  mantiene activos los muelles de las tarjetas 360 ms para que asienten en su
  hueco (`envolver_muelle_album`, temporizador guardado con
  `generacion_album_soltado`) y la portada recién soltada usa
  `portada_sin_fundido` (`albumes_sin_fundido_portada`, se limpia al salir de
  Inicio/Álbumes) para no repetir el fundido al remontar. `Shift+Enter` en
  `ZonaLista::Albumes` fija `album_foco_favorito` y el render enfoca el botón
  +/− de la tarjeta; `Enter` llama a `alternar_favorito_album`. Al borrar pistas
  explícitamente, `FavoritosAlbumes::depurar` reancla, deduplica y retira
  entradas sin álbum.
- **Transición de carátula**: al pulsar una tarjeta se captura el
  rectángulo de su portada con un `canvas` en `bounds_click` y se guarda
  `TransicionCaratula { album, generacion, origen, destino }`. El detalle
  captura el destino en su primer frame y lo registra con `window.defer`; el
  primer frame pinta la portada invisible y después un overlay absoluto anima
  `left/top/w/h` durante 300 ms con `ease_out_quint` (GPUI 0.3 no expone
  transformación de pintura para `Div`; solo SVG tiene
  `with_transformation`). Un temporizador de 340 ms con generación limpia la
  transición; abrir por teclado/ALEATORIO o volver no crea animación.
- **Detalle de álbum**: `ui/categorias/detalles.rs` usa un `ScrollHandle`
  independiente (`Raiz::scroll_unificado`) con la cabecera dentro del mismo
  scroll que las pistas y `.pt(ALTO_BARRA_TITULO)`; la carátula mide 187 px y
  encoge linealmente a 93,5 px en los primeros 150 px, el título dot-matrix de
  26 px (`TEXTO_TITULO`, `alto_titulo_h4()` = 27 px por línea redondeados con
  `INTERLINEADO_TITULO` = 1,05) se parte por palabras
  con `window.text_system().layout_line`, y
  `alto_titulo_detalle` alimenta el umbral de `titulo_detalle_en_barra` que
  `render_barra_titulo` consulta para mostrar «Álbum» o el nombre. Las acciones
  van en una fila `flex_wrap` centrada (Aleatorio solo con más de 2 pistas,
  Reproducir/Pausa grande de 40 en el centro y Aleatorio/Opciones menores de 30
  a los lados, con captura de bounds); las
  filas muestran número real, estrella si procede, casilla en selección, título
  resaltado ceñido al texto, el indicador animado de tres puntos si es la pista
  actual o el glifo de reproducir (que solo se ve con la fila en hover o con el
  cursor de teclado, `indicador_o_reproducir`, que devuelve `None` sin montar
  nada cuando está oculto para no reservar hueco y al aparecer trunca el título
  si hace falta; el hover de fila se guarda en `Raiz::fila_hover` con
  `on_hover` y `fijar_hover_fila`, no con `group_hover`, porque cambiar el
  layout desde `group_hover` rompe el prepaint de GPUI) y la duración al
  final. Un
  `observador_scroll_detalle` engancha `on_next_frame` mientras la rueda mueve el
  offset para re-renderizar cabecera/sombras; la barra de scroll es
  `BarraScroll` con arrastre y sombras dinámicas.
- **Menú «Opciones» del álbum**: `MenuAlbum` se ancla al rectángulo
  de `bounds_opciones_album` (izquierda = borde derecho − ancho, arriba/abajo
  según espacio), despliegue por máscara de 200 ms y cierre de 120 ms + 20 ms,
  bloquea la rueda con
  `bloqueo_rueda_pantalla` y admite flechas/`Tab`/`Enter`/`Esc` con índice de
  foco propio. «Editar álbum» abre el editor masivo y «Borrar álbum» abre la
  confirmación destructiva de `ui/acciones.rs` (papelera con respaldo de
  borrado permanente, reconstrucción de la colección y vuelta a Principal si el
  álbum desaparece), con foco atrapado y animación de modal.
- **Artistas**: rejilla de 3–6 columnas (`columnas_artistas`) con portada
  circular del primer álbum con carátula o inicial, nombre y recuento; el
  círculo vuela al abrir el detalle (`DestinoTransicion::Artista`). El detalle
  es de dos columnas (`render_artista`): izquierda con nombre, meta, acciones
  Aleatorio y Reproducir/Pausa (ambas grandes de 40, Play a la derecha);
  derecha con los álbumes del artista
  (`albumes_de_artista`, tarjetas con favorito y play al hover y vuelo de
  carátula) y las canciones con el mismo scroll unificado,
  umbral de nombre en la barra, estrella, selección, cursor, menú General y
  estados vacíos con «Quitar búsqueda». Las carátulas del detalle se marcan
  visibles en `CacheCaratulas`.
- **Medidas de maquetación** (`tema.rs`): esquinas izquierdas de contenido y mini
  a 12 px, relleno de la topbar de 6 px simétrico (alto 38 px), listas de pistas
  de álbum/artista/lista/canciones/favoritos/cola centradas con ancho máximo de
  800 px (`ANCHO_MAX_LISTA_PISTAS`, `PADDING_BARRA_TITULO`, `RADIO_TARJETA`) y
  rejillas principales de artistas y listas centradas a 800 px con
  `columnas_artistas` (3–6 columnas) y tarjetas de `LADO_ARTISTA`.

#### Canciones y favoritos

- **Cabeceras de categoría** (`vistas.rs`): Álbumes, Canciones, Artistas,
  Favoritos y Listas comparten `textos_cabecera_categoria` (Dot Matrix
  `TEXTO_TITULO`, resumen en `TEXTO_S` con `info_categoria` y
  `duracion_resumen`). Álbumes y Artistas usan `seccion_cabecera_categoria_ancho`
  con el ancho exacto de su grilla; Listas, Canciones y Favoritos usan
  `cabecera_categoria_con_acciones` con las acciones a la derecha del título
  (alto `alto_cabecera_categoria()`); Álbumes la posiciona en absoluto en su
  contenido (`inicio_filas` = `ALTO_BARRA_TITULO` + `alto_cabecera_categoria()`).
  En las acciones de categoría solo `Importar` es `BotonRetro` con texto e
  icono (`TamanoBoton::Sm`); `Exportar`, `Crear` y el transporte usan
  `BotonPixelado` redondo con tooltip: Play/Pausa de 40 y los redondos laterales
  de 30 (`.grande()` sin `ampliar`), y sus `FocusHandle` siguen el orden visual
  de `focos_accion_contenido`.
  `Raiz::titulo_categoria_barra` decide si `titulo_categoria_actual()` devuelve
  el título de la categoría (sin contador): el título grande queda bajo la barra
  al superar `umbral_titulo_categoria_barra()` (`ESPACIO_L` + `alto_titulo_h4()`);
  `observador_titulo_categoria` vigila el umbral con `muestreo_scroll` en las
  listas virtuales. El título de la barra guarda `FaseTituloBarra`
  (`Entrando`/`Saliendo`), generación y último texto para animar con
  `with_animation` su opacidad al aparecer/desaparecer
  (`MS_FUNDIDO_TITULO_BARRA`); si solo cambia el texto, se sustituye al instante
  sin animación. `decidir_transicion_titulo` concentra las transiciones con
  prueba.
- **Canciones**: la fila de acciones compactas (Reproducir/Pausa redondo grande,
  Aleatorio y, si hay búsqueda, «Quitar búsqueda») va a la derecha
  del título dentro del encabezado de `lista_virtual_con_encabezado` y se
  desplaza con las filas; filas con
  posición visible, estrella, título con resaltado ceñido, artista a la derecha
  (`ANCHO_ARTISTA_CANCION = 200`), el indicador/glifo de reproducción y la
  duración al final (glifo solo en hover o cursor). La
  selección múltiple pinta el fondo de fila con `paleta.hover_fila()` (mismo
  color que el hover) y el cursor de teclado usa `marca_cursor_fila`. El estado
  vacío distingue escaneo, colección vacía y sin resultados con «Quitar
  búsqueda». `ajustar_cursor_valido` mantiene el cursor dentro del total visible
  al filtrar u ordenar.
- **Favoritos**: acciones Reproducir/Pausa, Aleatorio (redondos), Exportar
  (redondo con tooltip) e Importar (texto e icono) a la derecha del título; con
  búsqueda activa se sustituyen por «Quitar búsqueda». Estados
  vacíos con Importar cuando la lista está vacía y «Quitar búsqueda» si no hay
  resultados. `exportar_favoritos` usa `favoritos_ordenados(false)` (lista
  completa, no los resultados filtrados) y `favoritos::exportar_m3u8`;
  `importar_favoritos` lee uno o varios `.m3u8` con `leer_m3u8` (solo audio
  soportado), fusiona sin duplicar y avisa con `AvisoImportadoFavoritos`,
  `AvisoImportadoSinCambios` o `AvisoImportarError`. Los selectores nativos
  reciben `Raiz::dueno_dialogos(cx)`. Las filas llevan
  estrella fija, subtítulo `artista · álbum`, indicador/glifo de reproducción
  (glifo solo en hover o cursor), duración, selección y
  menú de origen Favoritos (sin eliminar ni editar).

#### Selección, menús y arrastre

- **Cursor y selección (`src/ui/seleccion.rs`)**: `ZonaLista` identifica los
  ocho listados con cursor (`Albumes`, `Artistas`, `PistasAlbum`,
  `ArtistaCanciones`, `Canciones`, `Favoritos`, `Lista`, `Cola`);
  `mover_cursor` aplica saltos por columnas y extremos (`RePág`/`AvPág`,
  `Ctrl+Home/End` en rejillas), con prueba. `Seleccion` guarda
  ámbito, rutas en orden de marcado y ancla; `clic_seleccion` distingue clic,
  `Shift+clic` (rango sobre el orden visible) y el modo selección, `Esc` limpia
  la selección antes del cursor/modo, `Enter` sobre el cursor alterna la fila y
  `Menú`/`Shift+F10`/`Shift+Enter` abre el menú de grupo o de fila. La selección
  se limpia al cambiar de vista y `retener_seleccion_valida` descarta rutas que
  desaparecieron.
- **Menús contextuales (`src/ui/menus.rs`)**: `MenuCancion` + `AccionMenu`
  construyen las opciones según `OrigenCancion` (General, Cola, Favoritos,
  Lista y Reproductor compacto) y si hay selección. Incluye «Seleccionar»,
  favoritos con estrella llena/contorno, «Añadir a la Lista» (submenú con
  «Nueva lista» en acento, listas existentes y scroll interno de 8 filas, añadir
  o quitar según pertenencia), «Añadir a la Cola» (Al final / Después de esta
  canción / Reproducir en nueva cola según disponibilidad y aviso «Hecho»),
  «Abrir en la carpeta», «Editar»,
  «Ir al álbum», «Quitar de esta lista»/«Quitar de la Cola» y «Eliminar» con
  confirmación; en grupo: Quitar selección, Favoritos en bloque, Añadir a
  Lista/Cola, Ir al álbum de la primera ruta si no estamos en su detalle, Quitar
  de la lista/cola y Eliminar (oculto en Favoritos). «Ir al álbum» cierra la
  inmersiva (`cerrar_pantalla`) para dejar ver el detalle; en modo teclado
  el foco queda en la primera acción/selector del álbum
  (`preparar_entrada_acciones`), y fuera de modo teclado no se enfoca nada. El panel mide 232 px (214
  submenús), cabecera fija y opciones de 34 px. Cada opción reserva un marco de
  2 px transparente y `px 6` (contenido a 8 px del borde); las que abren submenú
  pintan ese marco con `borde` y añaden
  `border_l_4` compensado con `pl 4` (mismo inicio de icono y texto), y el aro de
  foco sustituye el color del marco sin mover la opción. Las etiquetas largas usan
  `Marquesina` al hover/foco. El menú
  se ancla al punto del clic o al origen de la fila del cursor
  (`bounds_fila_cursor`) y se coloca/clampa en el viewport; en la pantalla
  completa el ancla es el borde derecho del botón de opciones (`posicion.x` con
  `MenuCancion::anclar_derecha`) para que el panel quede alineado a la
  derecha y su máscara crezca desde `ArribaDerecha`; los submenús abren a
  izquierda o derecha según espacio. El teclado se gestiona en el `capture_key_down`
  raíz con `foco`/`submenu_foco` (flechas y `Tab` recorren, `Enter`/`Espacio`
  activan/abren, `Esc` cierra primero el submenú devolviendo el foco lógico a su
  opción padre y luego el menú); `bloqueo_rueda`/canvas de captura impide que la
  rueda desplace la lista de detrás conservando la rueda suave interna. El hover
  del fondo de opción se anima con un muelle crítico de ~200 ms y el foco vuelve
  al botón invocador al cerrar. «Crear lista» abre el formulario con las pistas
  pendientes.
- **Arrastre de filas**: las asas de cola y detalle de lista usan
  `on_drag(ArrastreFila)` + `on_drag_move::<ArrastreFila>` en la raíz;
  el fantasma es `vistas::FantasmaFila` (panel, borde, dos sombras, número
  vivo con `Rc<Cell<usize>>` y `WeakEntity` notificada desde
  `Raiz::mover_arrastre_fila`). El cálculo del índice vive en
  `indice_destino_arrastre` (prueba de acotado y offset) y usa
  `bounds_lista_arrastre` capturado por `canvas`; la fila original queda con
  `opacity(0)` mientras `cx.has_active_drag()`. La cola reordena con
  `Cola::mover` y persiste la sesión; las listas traducen índice visible a
  índice guardado con `Raiz::lista_resuelta` antes de `Listas::mover` y
  `guardar_listas`. El asa muestra `OpenHand`/`ClosedHand`, corta el clic de
  reproducción y se deshabilita con búsqueda activa o menos de dos pistas. Al
  soltar, la raíz limpia `arrastre_fila`/`fantasma_fila`; un arrastre huérfano no
  deja la fila oculta porque el estado se condiciona a `has_active_drag()`.
- **Avisos y borrado (`src/ui/acciones.rs`)**: `mostrar_aviso` temporaliza
  3 s los cortos y errores y 5 s los textos largos (>260 px estimados);
  `confirmar_confirmacion` ejecuta papelera (`trash` en hilo con
  `catch_unwind`) o borrado permanente según la casilla `permanente` del diálogo
  de archivos (apagada por defecto; el botón «Borrar» usa acento si va a la
  papelera y rojo si es permanente; si la papelera falla se avisa y no se borra
  nada), retira rutas de favoritos/cola/listas y
  reconstruye la colección conservando la vista si sigue existiendo. La
  confirmación es un modal sobre `comps/overlays.rs` con foco inicial en Cancelar
  y chrome completo.
- **Búsqueda en vistas**: el filtrado se aplica por categoría/detalle; el
  detalle de lista filtra por título/artista/álbum y
  reproduce las pistas visibles con `OrigenCola::Busqueda` cuando hay consulta,
  conservando `OrigenCola::Lista(id)` sin ella. El detalle de artista muestra
  estado vacío con «Quitar búsqueda» al no quedar resultados.
#### Listas, cola y modales

- **Listas**: `vistas.rs` pinta la rejilla virtualizada de listas con la
  retícula de Artistas (`uniform_list` con `handle_listas`,
  `columnas_artistas`, tarjeta de `LADO_ARTISTA` con portada cuadrada
  pixelada de `portada_pixelada` —carátula o icono `lista_rep.svg` en gris—
  y nombre + recuento debajo), `Crear`/`Importar` en la cabecera a la derecha
  del título y estados vacíos con los dos botones centrados; las carátulas
  visibles se marcan en `CacheCaratulas` y el cursor de teclado
  `ZonaLista::Listas` usa las mismas columnas en `seleccion.rs` y `raiz.rs`.
  Canciones, Favoritos y Listas ocupan todo el alto con scroll bajo la barra:
  su cabecera de categoría y sus acciones viajan dentro del contenido
  (`lista_virtual_con_encabezado` + `UniformListDecoration`, alto
  `alto_cabecera_categoria()` en Listas, Canciones y Favoritos, tope
  `ALTO_BARRA_TITULO`)
  y `reiniciar_scroll_categorias_sin_memoria` pone sus handles a cero al
  cambiar de categoría o volver de un detalle. El
  detalle usa scroll unificado (`scroll_unificado` + `observador_scroll_detalle`)
  y pinta solo la ventana visible de filas cuando hay más de 80 (posición
  superior del contenedor en `inicio_filas_lista`, alto `ALTO_FILA_LISTA`, con
  relleno superior/inferior para conservar el scroll); la rejilla de listas
  cachea recuentos y portadas en `Raiz::resumen_listas` por versión de `Listas`
  y revisión de la colección, y el detalle reutiliza `Raiz::lista_resuelta`
  (pistas válidas e índices guardados) hasta que cambia la lista o la colección.
  Con portada 187→93,5 px, título multilínea, fecha/recuento, acciones
  Aleatorio / Reproducir-Pausa / Opciones (play de 40 al centro y laterales de
  30) y «Quitar búsqueda», filas con asa,
  selección, menú y búsqueda por título/artista/álbum; el arrastre traduce
  índices visibles a guardados y persiste con `Listas::mover`. El formulario
  (`ui/formulario.rs`) crea/renombra con `InputState`, foco al final, Enter
  para guardar, `Tab` atrapado entre campo/botones y carátula editable de tres
  estados (`CaratulaEditor`, borradores JPEG con `preparar_caratula` y
  limpieza al cerrar). `acciones.rs` añade exportar/importar lista, importar
  M3U8 a lista, importar varias creando/fusionando por nombre de archivo,
  añadir/quitar sin duplicar y borrado con confirmación; el menú de Opciones
  (`MenuLista`) reutiliza el anclaje de `bounds_opciones_lista`, teclado y
  bloqueo de fondo. «Crear lista» del menú de pista abre el formulario con las
  rutas pendientes y avisa al guardar.
- **Cola**: ya no es categoría del sidebar (`CategoriaColeccion::ColaActual`
  queda solo como legado de `config.json` para normalizar a `Álbumes`). El botón
  `RUTA_ICONO_COLA` junto a Opciones en la barra y en la vista inmersiva alterna
  (`alternar_cola_modal`) entre abrir y cerrar `cola_modal` (`ModalSimple`);
  nunca se oculta. `origen_panel_cola` (`Barra`/`Reproductor`) elige la
  presentación y el interior compartido sale de `render_panel_cola` (cabecera
  «[#] En cola», chip `BUCLE` con `Interruptor`, cierre y lista virtualizada
  `render_lista_cola_modal` → `lista_virtual_en_modal` sin `respetar_bloqueo`,
  ocupando el alto disponible); conserva número de posición, resaltado de pista
  actual, selección, arrastre y reproducción al pulsar, sin menú contextual. El
  chip alterna con clic o con `Enter`/`Espacio` sobre `foco_bucle_modal` (el
  `Interruptor` corta la propagación para no duplicar) y `alternar_bucle`
  persiste la sesión; `Tab`/flechas recorren panel → bucle → cierre. Los
  submenús de cola mantienen las reglas de disponibilidad y los avisos «Hecho».
  El estado `estado_cola`/`progreso_cola` avanza por `on_next_frame` con
  `generacion_cola`, inicio diferido de un frame y `reduce_motion` directo.
  La cabecera común muestra a la izquierda `titulo_modal` con el recuento y
  `TituloColaPlural` («12 En cola») y a la derecha el chip `BUCLE` y el botón
  de cierre con flecha hacia abajo (`RUTA_ICONO_FLECHA_ABAJO`). El contenido de la lista lleva
  padding horizontal dentro del helper (`lista_virtual_en_modal` recibe
  `padding_h` y activa `sombra_inferior_dinamica` para el fundido inferior)
  mientras `BarraScroll` queda como hermano exterior a ancho completo, pegado
  al borde derecho del contenedor transformado (como en Atajos). Al abrir la
  cola se llama a `cerrar_ordenar_sin_foco` para que el cuadro de orden no
  quede delante.
  - **Barra**: `render_barra_reproductor` mantiene la fila de transporte
    inferior (título, reproducción y acciones de la derecha) y oculta solo la
    fila superior de seek/botones pequeños, que se desvanece y colapsa;
    `contenido_base` deja de pintarse encima de la cola. La barra crece con su
    ancho desde su alto (`espacio_barra_play` − `ESPACIO_S`) hasta
    `alto_objetivo_cola_barra` (cabecera + relleno + filas ×
    `ALTO_FILA_LISTA` + alto de la fila de transporte + borde de 2 px lógicos
    del contenedor, acotado al 80 % del alto de ventana y nunca menor que la
    barra), manteniendo el anclaje inferior; el
    panel se pinta absoluto en la zona superior (`top_0`, `bottom_0` = alto del
    pie). El fondo de la tarjeta mezcla `panel_traslucido` con el panel sólido
    de la app (`panel()`, el mismo del modal de Ajustes) y al cerrar vuelve al
    vidrio de la barra. Sin overlay ni bloqueo: `procesar_clic_cola` en captura
    cierra si el clic cae fuera de `bounds_barra_reproductor` y deja seguir el
    evento; la rueda y el teclado de fondo siguen activos (el teclado de la cola
    solo captura con foco en sus controles) y `Esc`, la flecha o el botón la
    cierran. Al abrir desde la barra y pasar a la inmersiva, `abrir_pantalla`
    cierra esa cola de barra para no dejar estado colgado.
  - **Desplazamiento al abrir y teclado**: al quedar `EstadoCola::Abierta`,
    `render_cola_modal` llama a `desplazar_cola_actual_si_necesario`: si la
    pista en curso no está completamente visible, hace
    `scroll_to_item_strict(indice_actual - 1, Top)` para dejarla en la segunda
    fila visible (reintenta en el siguiente frame si el viewport aún no mide).
    Con `modo_teclado` activo y foco en el panel, las flechas verticales,
    `Home`/`End`/`PageUp`/`PageDown` llaman a `mover_cursor_cola_modal`: el
    primer acercamiento crea el cursor en el índice de la pista actual (o 0 si
    no hay), los siguientes mueven `ZonaLista::Cola` con `mover_cursor` y
    `desplazar_cursor`; `Enter` activa la fila del cursor. `Tab` sigue
    recorriendo panel → bucle → cierre y las flechas sin modo teclado o con
    foco en bucle/cierre conservan su ciclo anterior.
  - **Inmersiva**: hoja inferior centrada en la ventana con el ancho de la barra
    (`ANCHO_MAX_BARRA_FLOTANTE`, con margen lateral `ESPACIO_S`), fondo sólido
    `panel()`, borde del tema, `RADIO_TARJETA` y sombra de
    `sombra_barra_reproductor`; solo contiene `render_panel_cola` (con chip y
    flecha de cierre, sin pie de transporte). Su alto nace en 0 y sube con
    `progreso_cola` hasta `alto_panel_cola(.., base=0, pie=0, con_cierre=true)`
    (mismo cálculo con su borde, acotado al 80 % del alto de ventana), con el
    mismo estado por frames que la barra; al cerrar baja y restaura el foco. Un fondo `.occlude()` a
    pantalla completa bloquea clics, rueda y controles de la reproducción y
    cierra con clic izquierdo/derecho exterior; `Esc` y la flecha también
    cierran y el `Tab` de la cola incluye panel → bucle → cierre.
- **Base de modales**: `comps/overlays.rs` y los estados de cada modal
  animan apertura/cierre 160 ms con velo y opacidad (`with_animation`) y
  escala uniforme de toda la superficie (0.94↔1); el velo
  `.occlude()` bloquea clics del fondo y la raíz intercepta el teclado antes
  que la app (Esc por capas, Enter/Espacio seguros, `Tab` atrapado con foco
  manual en cada modal). `DialogoEliminar` incorpora `destructivo` para
  confirmaciones no destructivas (fusión), `permanente`/`foco_checkbox` para la
  casilla de borrado de archivos y acciones `BorrarArchivos`/`BorrarLista`/
  `FusionarAlbumes`, con foco inicial en Cancelar y chrome completo.
- **Bienvenida y ajustes**: `ui/modales.rs` mantiene la vista de
  bienvenida a pantalla completa (`bienvenida_abierta`, borrador de carpetas,
  tarjetas de tema e idioma compartidas con Ajustes vía
  `ajustes_modal::{render_tarjeta_tema, render_tarjeta_idioma, render_desplegable_idioma_overlay}`
  con vista previa, añadir/por defecto/quitar, Salir cierra con `cx.quit()`,
  Aplicar persiste y lanza la carga). Las carpetas del borrador se guardan al
  cambiarlas con `Raiz::persistir_borrador_bienvenida`, sin esperar a Aceptar;
  `bienvenida_carpetas_previas` guarda la lista inicial para decidir si Aceptar
  reinicia la colección o llama a `iniciar_carga`. El idioma de la bienvenida
  (`bienvenida_idioma`) se aplica en vivo con `idioma::fijar` pero solo se
  persiste al Aceptar, igual que el tema. El desplegable de idioma de la
  bienvenida usa su propio estado/focos (`bienvenida_desplegable_*`,
  `foco_bienvenida_idioma`, `focos_bienvenida_idioma_opcion`) y su overlay se
  monta en la raíz de `render` (coordenadas de ventana). El mensaje
  `BienvenidaMensaje` va solo bajo el título de bienvenida; la tarjeta de
  Carpetas de Ajustes usa el mismo título icono + `AjustesPestanaCarpetas` que la
  bienvenida. Tema, Idioma, Categoría al abrir y Detectar cambios
  automáticamente van sin línea
  de ayuda; la tarjeta de asociaciones omite la cabecera «Asociaciones» y su
  interruptor lleva «Asociar archivos» con la ayuda debajo. Las rutas, acciones y
  ayuda viven en una tarjeta `tarjeta_ajuste` «Carpetas» (icono y
  `AjustesPestanaCarpetas`, como la de Idioma) y el pie Salir/Aplicar queda
  fuera. Al arrancar sin ninguna carpeta accesible se abre con las carpetas
  configuradas prefijadas y sin tocar `config.json` ni el índice; si el usuario
  aplica las mismas, `iniciar_carga` recupera el índice y el escáner conserva la
  colección. Añadir una carpeta rechazada (repetida, anidada o máximo) muestra
  `AvisoCarpetaNoValida`. Al quedarse sin carpetas desde Ajustes se detiene el audio, se vacía
  la sesión y se descarta la caché de la colección anterior. La bienvenida incluye la barra de título en modo bloqueado
  (`render_barra_titulo` con `bienvenida_abierta`): transparente a todo el ancho
  sobre `tema::fondo`, sin Atrás/buscador/orden/título, con el isotipo en
  la zona de arrastre y los botones de ventana en Windows (en Linux no); el
  cuerpo centra la columna de 520 px sin tarjeta ni borde, con el título en
  `texto` y el mismo contenido/botones de la bienvenida. Las filas de carpeta de
  Bienvenida y Ajustes van sin borde, con la ruta en acento y `gap(8)`; la
  sección de Ajustes ordena lista, fila de acciones (Agregar/Usar por defecto),
  ayuda y pie (Cancelar/Aplicar) a la derecha, sin compartir fila entre acciones
  y pie. `ui/ajustes_modal.rs` (`EstadoAjustes`) monta el
  modal de ajustes con pestañas General/Reproductor/Carpetas/App,
  tema/idioma/categoría en vivo, detección, reindexado completo en segundo
  plano, secciones «Barra de reproducción» y «Casetera» en Reproductor:
  `pildora_barra` + `desenfoque_barra` en la primera y `pildora_casetera` +
  `efecto_resplandor` + `bobinas` en la segunda, sin ayudas ni descripciones; el
  desenfoque entra activo y desactivado quita el `backdrop_blur` de la barra y
  usa `ALFA_BARRA_FLOTANTE_SIN_DESENFOQUE`), Mica en General, asociaciones
  (`registrar` + `notificar_cambio` + `abrir_predeterminadas`), niveles y
  cuatro interruptores de color (nivel fijado al abrir hasta reabrir), zona de
  peligro (`Restablecer` inmediato, `Resetear` con respaldo M3U8 y confirmación
  → `pedir_reseteo` + `cx.restart()`, `Borrar caché y letras` con confirmación),
  créditos/enlaces y carpetas con borrador Aplicar/Cancelar y confirmación al
  vaciarlas; el borrador no se reinicia al cambiar de pestaña ni al cerrar un
  diálogo con Esc. El modal toma acento, hovers, cierres, botones primarios e
  interruptores de `Raiz::paleta_modal` (como Atajos); solo la caja de créditos
  de la pestaña App usa `PaletaAlbum::del_tema()`. `Restablecer` conserva las carpetas configuradas. Los
  diálogos internos usan `DialogoAjustes`.
- **Atajos, info, edición y fusión**: `render_atajos` con las tres
  secciones y scroll suave; `render_info_pista` con tarjetas por sección
  (Origen, Etiquetas, Audio, Señal y Salida), scroll suave y el botón de
  información en la barra del reproductor; las propiedades técnicas se leen bajo
  demanda con `metadata::leer_propiedades_audio` (se cachean en el modal y se
  releen si cambia la pista) y la salida sale de `MotorAudio::salida()`. `ui/edicion.rs` monta los
  editores de pista/álbum (`InputState`
  por campo, `Tab` entre campos/botones, Guardar deshabilitado sin cambios,
  escritura en `background_spawn` y reconstrucción de colección), la carátula
  editable compartida y el selector de fusión con buscador, opciones de carátula
  origen/destino, cursor de lista y confirmación no destructiva. El selector no
  pinta carátulas en las filas de la lista (solo en las dos opciones superiores:
  miniatura, título y check, deshabilitadas si el álbum no tiene carátula o no
  hay destino); la lista es un único tab stop con cursor: `Enter` entra en la
  navegación, flechas/`Home`/`End`/`RePág`/`AvPág` mueven el cursor, `Enter`
  marca o desmarca, `Esc` devuelve el foco al modal sin cerrarlo y `Tab` sale de
  la lista; la rueda se suaviza con `RuedaSuave` y se cancela al cerrar, cambiar
  la búsqueda o mover el cursor. «Fusionar con…»
  vive en el pie izquierdo del editor de álbum y encadena ambos modales con un
  solo velo (`FondoModal`), y `fusionar_albumes`
  ejecuta `escribir_metadatos_fusion`/`escribir_metadatos_fusion_destino` y deja
  la vista en el álbum destino, avisando éxito/error. Los menús abren «Editar»,
  «Editar álbum» y «Crear lista» con `window`.

#### Reproductor, inmersiva, letras y escritorio

- **Barra y volumen**: `ui/reproductor/barra_play.rs` monta la barra en tres
  zonas sobre `paleta_reproduccion` (interfaz, pista o tema según ajustes).
  La fila de seek/duración va siempre visible encima del transporte mientras hay
  pista y se oculta entera sin pista. `Deslizador`
  admite `.vertical(largo)`, `.foco(FocusHandle)`, `.relleno(Hsla)` y
  `.borde_thumb(Hsla)`; `fraccion_desde_y` invierte el eje. El reloj usa
  `periodo_reloj(sonando, visible)`: ~30 fps solo con audio y ventana visible;
  el indicador de tres puntos comparte `PULSO_INICIO` y `brillo_pulso` (fase
  triangular con desfase de 1/3 entre puntos). El grupo derecho de la barra
  monta el monitor (`ui/reproductor/onda.rs`) con tres animaciones que se
  ciclan al pulsar: `indicador_onda` (`hilo_frecuenciador`) pinta en un `canvas`
  dos hilos en un único relleno `PathBuilder::fill` con `FillRule::NonZero`:
  cada hilo es una cinta de ancho constante con normal media por vértice
  (evita el trazado por CPU de `PathBuilder::stroke`, tiny-skia), uno por
  cada banda (graves y agudos), ambos oscilando a los dos lados del centro:
  `perfil_onda` toma la muestra dominante con signo de cada bloque relativa al
  máximo absoluto de su ventana (con piso `PISO_ONDA` para no amplificar el
  silencio), la eleva a `CURVA_ONDA` (tabla `CURVA_LUT` con interpolación
  lineal en vez de `powf`), la suaviza con los vecinos con el signo,
  la multiplica por la ventana de Hann (cero en los extremos, máximo en el
  centro) y la acota a `ALTURA_ONDA` (techo común). `hilo_inclinado(perfil,
  lado)` inclina cada hilo a su lado (`+1` arriba para graves, `-1` abajo para
  agudos): con el signo a favor alcanza su altura máxima (`SESGO_ONDA * |p| +
  (1 - SESGO_ONDA) * p`) y con el signo en contra cruza al otro lado solo una
  fracción (`1 - 2 * SESGO_ONDA`, 0.6 con `SESGO_ONDA = 0.2`), así se cruzan
  sin mezclarse del todo y nunca quedan planos en el centro salvo en calma o
  pausa; en calma ambos caen al centro y, al no haber línea base aparte, forman
  por sí solos la línea central. Un punto redondeado (radio `RADIO_PUNTO_ONDA`)
  en cada extremo. `indicador_onda_amplitud` (`onda_amplitud`) pinta la banda
  simétrica rellena original (`PathBuilder::fill`) con la línea base, los
  mismos puntos y `perfil_amplitud`: pico combinado `max(|grave|, |agudo|)` de
  cada bloque normalizado y con la misma curva, suavizado y ventana;
  `indicador_barras_onda` (`barras_onda`, basado en el wave de smooth.exe)
  pinta 6 barras en la barra y 12 en la casetera (`BARRAS_ONDA_BARRA` /
  `BARRAS_ONDA_CASETERA`) centradas vertical y horizontalmente: en reposo son
  círculos del ancho de la barra y se estiran simétricamente hacia arriba y
  abajo. El ancho base y el hueco parten de `BARRAS_ONDA_BARRA_BASE` (5) y
  `BARRAS_ONDA_CASETERA_BASE` (16), el hueco (`HUECO_BARRAS_ONDA`) se conserva
  y cada barra se ensancha `ENSANCHE_BARRAS_ONDA` (1 px); el grupo se centra
  sobre un ancho de referencia (`ancho_barras`, no el de la píldora) y la
  altura máxima es el alto útil. `perfil_barras` agrupa las 16 bandas ya
  normalizadas (`OndaBarra::bandas`, 0–1) en `n` grupos con el mayor de cada
  uno, y `pintar_barras` interpola la altura por `intensidad` entre círculo y
  máximo; los tres comparten `marco_onda` (canvas de ancho paramétrico, en unidades de diseño,
  con petición de frame si `animando`, que es solo la envolvente: en `barras_onda`
  mientras suena el reloj de 33 ms actualiza sin pedir frames extra),
  `suavizar_y_ventanear` (ventana de Hann en `VENTANA_HANN`, sin `cos` por
  frame) y `puntos_dibujo`/`indice_muestra`: la curva se pinta con 25 puntos
  en la barra (<80 px) o 45 en la casetera, muestreando los 48 bloques tanto en
  la banda rellena (sin `Vec` intermedio) como en las cintas. El color es el acento de la barra; la envolvente
  `intensidad` escala la amplitud y la opacidad (`color.opacity(alfa + (1 -
  alfa) * intensidad)`, 0.4 en pausa u 0.9 con la caja en hover, para que el
  acento no se pierda contra el fondo del hover), así que al plegarse queda la
  línea central atenuada y translúcida y al sonar recupera el acento pleno.
  La caja del monitor mide `ANCHO_ONDA_BARRA + 2 * MARGEN_ICONO` por
  `LADO_BOTON_ICONO` y centra el contenido (espaciado interior); en hover pinta
  `silueta_pixelada(color(paleta.panel_alt), RECORTE_BOTON)`, el mismo fondo
  que `BotonPixelado` de los botones vecinos, sin tooltip; el estado vive en
  `Raiz::hover_monitor_barra` y lo actualiza `on_hover` (también sube la
  opacidad de pausa de los puntos con `indicador_reproduccion_con_alfa`,
  `ALFA_PAUSA_PUNTOS_HOVER` 0.85 frente a 0.25). Todo el widget lo monta
  `Raiz::render_monitor_onda(id, ancho_caja, ancho_barras, alto_caja, lado_puntos,
  foco, paleta, window, cx)`: la barra lo llama con `ANCHO_ONDA_BARRA + 2 *
  MARGEN_ICONO`, `ANCHO_ONDA_BARRA` de referencia y `LADO_BOTON_ICONO` de alto;
  la casetera de la inmersiva con `lado_portada *
  FACTOR_ANCHO_MONITOR_CASETERA` (15 % más estrecha que la reducción anterior;
  Hilo y Amplitud se dibujan en ese ancho), `lado_portada - 2 * MARGEN_ICONO`
  de referencia para las barras, `ICONO_M * 0.75` y `LADO_BOTON_ICONO +
  EXTRA_ALTO_MONITOR_CASETERA` de alto; va bajo la info de la canción, el
  `canvas` de onda se estira a lo ancho con `ALTO_ONDA_BARRA` (más el extra de
  la casetera) y los puntos
  de `Puntitos` se centran algo menores que el área interna; el de la barra no
  se calcula con la vista inmersiva abierta (`EstadoPantalla != Cerrada`), solo
  se reserva su caja; ambas leen el mismo
  `Ajustes::monitor_barra`; con `Ajustes::pildora_barra` o
  `Ajustes::pildora_casetera` apagados (sendos interruptores «Píldora sonora»,
  uno por sección de la pestaña Reproductor) el monitor no se monta en esa
  vista, no ocupa hueco ni es parada de foco, y su `Enter` no cicla. El clic
  cicla la opción compartida
  (`Raiz::ciclar_monitor_onda`). `Raiz::iniciar_vigilancia_energia` crea
  `utils::energia::VigilanciaEnergia`, que envía el estado inicial y cada
  cambio al canal: en Windows usa el evento WinRT
  `PowerManager::EnergySaverStatusChanged` (con `GetSystemPowerStatus` como
  respaldo) y en Linux un hilo con `PropertiesChanged` de power-profiles-daemon
  (solo zbus; sin el servicio no aplica cambios); actualiza `Raiz::ahorro_bateria`:
  con ahorro activo o `reduce_motion` (del sistema) `MonitorBarra::efectivo`
  fuerza `Puntitos`, el clic y `Enter` no cambian el ajuste (muestran el aviso
  `AvisoRendimientoMonitor`) y al desactivarse vuelve la animación elegida. Cada
  monitor tiene su `FocusHandle`
  (`foco_monitor_barra` y `foco_monitor_casetera`): `.track_focus`, anillo de
  `anillo_foco_pixelado(RECORTE_BOTON)` con `anillo_visible`, está en la lista
  de recorrido de su sección (`handles_seccion` del reproductor y
  `focos_pantalla` bajo la casetera) y `Enter` sin modificadores llama a
  `ciclar_monitor_onda` consumiendo la tecla, igual que el clic. La
  intensidad es una envolvente en `Raiz` (`onda_intensidad`, `onda_picos`,
  `onda_instante`) que persigue 1/0 con constantes `MS_SUBIDA_ONDA` /
  `MS_CAIDA_ONDA`; mientras no asienta, el prepaint del `canvas` pide el
  siguiente frame con `window.request_animation_frame()` (al pausar o terminar
  el reloj de 30 fps ya no repinta, y así se pliega igualmente sin cortes); al
  recuperarse vuelve a subir. Un clic sobre el
  monitor (o sobre el indicador de tres puntos, `indicador_reproduccion`)
  cicla `Ajustes::monitor_barra`: `MonitorBarra::HiloFrecuenciador`
  (`hilo_frecuenciador`, por defecto) → `OndaAmplitud` (`onda_amplitud`) →
  `BarrasOnda` (`barras_onda`) → vuelta; se persiste con
  `Raiz::persistir_ajustes`. Los antiguos `onda_barra` booleano y
  `movimiento_sonidos` único se migran en `cargar` (`false` →
  `pildora_barra = pildora_casetera = false`, `true` → se conserva el hilo) y
  dejan de escribirse; un `monitor_barra` guardado como `puntitos` se migra a
  `hilo_frecuenciador`. Medidas y curvas en
  `tema.rs` (`ANCHO_ONDA_BARRA`, `ALTO_ONDA_BARRA`, `GROSOR_HILO_ONDA`,
  `RADIO_PUNTO_ONDA`, `ALTURA_ONDA`, `PISO_ONDA`, `CURVA_ONDA`, `SESGO_ONDA`,
  `BARRAS_ONDA_BARRA`, `BARRAS_ONDA_BARRA_BASE`, `BARRAS_ONDA_CASETERA`,
  `BARRAS_ONDA_CASETERA_BASE`, `ENSANCHE_BARRAS_ONDA`, `HUECO_BARRAS_ONDA`). Las barras añaden un suavizado por frame en `Raiz`
  (`barras_sonido`, `barras_instante`, `MS_SUAVIZADO_BARRAS_ONDA`) que
  persigue los niveles del motor como el keyframe de 60 ms de smooth.exe.

  `ui/reproductor/casete.rs` compone placas, bobinas con `Transformation::rotate`,
  cinta y etiqueta (`EtiquetaCasete`). La inclinación se suaviza con
  `paso_inclinacion` y solo se rearma fuera de casetera. Los `Fanzine` de foco se
  recorren con `focos_pantalla` y `manejar_tecla_pantalla` (Tab/Shift+Tab
  atrapados, Esc por capas, Enter/Espacio en casetera y bocina).
- **Letras**: `ui/reproductor/letras.rs` gestiona el estado
  (`FaseLetras`, `EstadoLetras`, `cache::clave`, `servicio::cargar`,
  memoria de 6 entradas / 200 KB, pines `Pines`). `lrc::analizar` lee marcas
  `[mm:ss]` y también `<mm:ss.xx>` inline (LRC mejorado: la primera marca inline
  sitúa la línea si no trae `[mm:ss]` y todas se quitan del texto visible sin
  tocar el archivo; `cache::leer` limpia las líneas cacheadas con
  `lrc::limpiar_marcas`, que también quita la etiqueta de voz `v1:`/`v2:`/`v1000:`
  (LRC mejorado de Apple Music/Musixmatch) del inicio de cada línea). `lineas_de_texto` decide con `lrc::tiene_tiempos` si
  una letra incrustada es sincronizada; `resultado_archivo` la normaliza como
  `ResultadoBusqueda` con `ID_LETRA_ARCHIVO` (`u64::MAX`) y `con_letra_archivo`
  la inserta siempre primera en los resultados (memoria, disco, red o caída
  sin conexión/vacía). `servicio::elegir` respeta el pin del usuario; sin pin
  se elige esa primera (la del archivo); su id sintético no se pide a LRCLib
  (`pin_red` lo filtra). `DEL ARCHIVO` con letra sincronizada muestra el aviso
  con el botón «Ver sincronizada» que fija el pin en `ID_LETRA_ARCHIVO`, mete
  la letra del archivo en los resultados y cambia a `SINCRONIZADAS`; ahí el pie
  solo muestra `DEL ARCHIVO` o `En caché` (vacío si no, sin `SINCRONIZADA`) y
  la atribución es `LETRA DEL ARCHIVO` sin enlace; `DEL ARCHIVO` no pinta pie
  de estado ni botón de búsqueda. El karaoke sigue la línea activa con
  `indice_linea_activa`; `letras_visibles_actuales` devuelve un `VistaLetras`
  cacheado en `Raiz::letras_vista` (`Rc` de líneas y textos `SharedString`, clave
  por ruta en `DEL ARCHIVO` y por generación + id en `SINCRONIZADAS`) para no
  clonar ni reinterpretar la letra en cada frame; `elegir_pestana_letras` reinicia
  los offsets de scroll y `limpiar_seguimiento_letras` limpia cursor, pausa e
  intentos. El modal `ElegirLetra` usa
  `InputState` con caret al final, `Tab` atrapado entre campo/buscar/lista/X y
  Enter en campos para refrescar; `seleccion` guarda el id de la letra (no el
  índice): si es `None` se marca la activa según `letras_estado.seleccion`, y una
  búsqueda nueva lo limpia; la lista enfocada pinta el cuadro entero y
  `Enter` activa su cursor por tarjetas (`mover_cursor` y bounds de
  `on_children_prepainted` para `desplazamiento_a_visible`), `Enter` elige la
  del cursor y `Esc` vuelve al panel antes de cerrar. Las tarjetas usan
  `RuedaSuave` y `BarraScroll`; la del archivo se titula `DEL ARCHIVO`, no
  pinta previa ni metadatos (solo título y botón de acción a la derecha) y
  participa con el mismo botón «Usar esta»/«En uso» (por defecto está en uso);
  las demás pintan la previa de 2 líneas con `INTERLINEADO_TITULO`. `elegir_letra` fija el pin, guarda,
  enciende el lector y cierra el modal. La atribución del modal «Buscar letras» es un enlace
  centrado (icono `RUTA_ICONO_ENLACE` + texto) con `PointingHand` y clic solo en
  el propio enlace, no en todo el ancho del pie.

- **Escritorio**: `ui/escritorio.rs` concentra el sondeo del
  receptor de archivos (250 ms), la cola temporal (`cola_temporal` /
  `sesion_temporal`, `abrir_archivos`, `terminar_cola_temporal` con
  restauración de la sesión previa), el observador de carpetas
  (`reiniciar_observador` con watcher + sondeo de respaldo y
  `comprobar_cambios` con throttle de 2 s) y los controles del sistema
  (`BarraTareas`/`ControlesMedia` creados en el primer `render` con el HWND de
  `utils::ventana::identificador_nativo`, canales propios y sondeo de 100 ms).
  `Raiz::registrar_tamano_ventana` se suscribe con
  `Context::observe_window_bounds` y guarda tamaño, posición, monitor y
  maximizado. Pendientes de verificación Linux (MPRIS sin HWND) marcados con
  `//NoRevisadoLinux`.
- **Archivos iniciales y cola temporal**: `Raiz` guarda `rutas_iniciales_pendientes`
  y `iniciar_carga` las consume al resolver la colección (vacía, sin índice o
  tras cargar el índice) para abrir `abrir_archivos`; con archivos en
  `argv`, `ui/arranque.rs` crea la principal oculta y difiere
  `abrir_mini` con `window.defer` tras crearse la ventana. La cola temporal
  no se persiste: `guardar_sesion_actual` y `restaurar_cola` salen si
  `cola_temporal`; `reconciliar_cola` conserva las pistas externas existentes y
  usa el mismo `siguiente_que_sobrevive` que la cola normal; `salir_cola_temporal`
  restaura `bucle`/`repetir_actual` y `terminar_cola_temporal` restaura la
  sesión guardada. Si el archivo abierto ya es la pista actual restaurada (sin
  motor) o en pausa, `abrir_archivos` la reproduce; si suena, no la reinicia.
  El reloj sigue activo con la mini abierta
  (`ventana_visible || mini_handle.is_some()`). El velo de hover de la carátula
  de la casetera pinta su propio `rounded(px(radio_interior))` (GPUI 0.3 no
  recorta hijos redondeados).
- **Notas de plataforma**: el hit-test de GPUI resuelve las filas contiguas
  (se usa `PaletaAlbum::hover_fila()` también en selección);
  `comps/scroll.rs` cubre `max_offset`/rueda y el tope de sombras con pruebas;
  los campos de `gpui-base` mantienen caret/scroll horizontal y el tab stop
  dentro de su grupo; `window.refresh()` de GPUI no descarta las cachés de
  imágenes; el arranque GPUI no crea dispositivo D3D11 de diagnóstico ni
  duplica el sondeo de fuentes; `utils/ventana.rs` toma la escala de GPUI
  (X11 HiDPI pendiente de verificar en Linux).

#### Notas actuales de componentes

##### Scroll, barras y sombras

- `comps/scroll.rs::lista_virtual_en_modal` reutiliza el mismo montaje sin
  insets ni `respetar_bloqueo`, para listas dentro de modales que ya bloquean la
  rueda del fondo; `lista_virtual_con_encabezado` añade un encabezado que se
  desplaza con las filas mediante `UniformListDecoration` (se pinta por encima
  de las filas y por debajo del `tope_superior`); el `tope_superior` aplica el
  relleno superior dentro del `uniform_list` (GPUI descuenta el padding del
  `max_offset`) y la reserva inferior con `UniformList::with_bottom_inset`
  (suma altura al contenido y al `max_offset` sin encoger el viewport, así el
  contenido pasa bajo la barra y al final deja la última fila justo encima);
  los detalles (álbum, artista y lista) y la rejilla de álbumes usan un
  espaciador/altura con la misma reserva. El valor sale de
  `ui/reproductor/barra_play.rs::espacio_barra_play(factor_seek)`: distancia
  exacta del borde inferior de la ventana al borde superior de la barra flotante
  (incluye el margen inferior y la fila de seek según su animación), sin aire
  extra; se usa a la vez como reserva del contenido e inset inferior de
  `BarraScroll`. Las vistas ya no pintan degradado inferior: la barra flotante
  lleva su propia sombra (`sombra_barra_reproductor`). `sombra_superior_bajo_barra`
  arranca con `color_sombra_bajo_barra` (el mismo `fondo` al `ALFA_BARRA_TITULO`)
  y funde a transparente. Las cabeceras fijas (Canciones, Favoritos, Listas)
  llevan sombra superior sobre su lista.
- `BarraScroll` acepta acento, `VisibilidadBarra::{AlPasar, AlAcercarse}` y
  `respetar_bloqueo()`: dos hitboxes (contenido y franja de 16 px), cursor
  flecha, grosor animado 2→6 px (140 ms), fundido 180 ms y arrastre con
  `offset_para_posicion`/`offset_para_arrastre` (con pruebas puras).
  `con_inset_superior(ALTO_BARRA_TITULO)` reserva la topbar y
  `con_inset_inferior(espacio_barra_play(..))` hace terminar el carril, el
  rodillo y su zona de arrastre justo encima de la barra flotante; ambos son 0
  por defecto (modales, menús y desplegables no cambian).
- `RuedaSuave` tiene hitbox propio y solo atiende si `should_handle_scroll` lo da
  por visible (las capas `.occlude()` de detrás no roban la rueda; la barra de
  título usa `block_mouse_except_scroll()` para dejar pasar la rueda al
  contenido); los deltas
  `Pixels` y fraccionarios de trackpad se aplican al instante y cancelan la
  animación. `horizontal()` mueve el offset `x` (rueda vertical o trackpad
  horizontal) y lo usan las barras de pestañas; `sombras_scroll_horizontales`
  pinta los fundidos laterales con `alfa_sombra` y `ALTO_DEGRADADO_SCROLL`.
  `muestreo_scroll(handle, callback)`
  entrega el offset en prepaint con `window.defer` para repintar solo cuando el
  cuerpo se mueve.
- `sombras_scroll_dinamicas_inset(handle, fondo, inset)` pinta dos gradientes de
  `ALTO_DEGRADADO_SCROLL` con opacidad `restante / ALTO_DEGRADADO_SCROLL`; va
  después del contenido y antes de la barra. Los modales pasan
  `crate::tema::RECORTE_MODAL` para no pintar sobre la silueta pixelada. En
  listas virtuales y detalles la sombra superior va entre el contenido y
  `RuedaSuave`/`BarraScroll`; la inferior vive en la sombra de la barra.
- `fijar_bloqueo_rueda(true)` lo activa la raíz con modal/menú/orden/bienvenida;
  `fijar_rueda_excluida(Some(bounds))` (thread-local) hace que `RuedaSuave`
  ignore la rueda dentro del popup o rail de volumen mientras está abierto;
  `CarrilDeslizador` detiene la propagación. `bloqueo_rueda` es un canvas
  absoluto que captura `ScrollEvent` al final y hace `stop_propagation`.

##### Modales, menús y desplegables

- `comps/overlays.rs` centraliza `MS_ANIMACION_MODAL` (160 ms), `MARGEN_MODAL`
  (24 px), `modal_animado(id, cerrando, panel, window, cx)` (velo fundido,
  opacidad y escala uniforme 0.94↔1 con `ease_out_cubic`),
  `espera_animacion_modal(reduce)` y `caja_cierre_modal(cierre)` (X). `escala_animacion_modal(id, cerrando, window, cx)` mantiene un reloj por
  id/generación en estado de ventana; cada `render_*` de modal construye su
  panel dentro de `tema::con_escala_uniforme(escala, ..)` y `modal_animado`
  envuelve el panel en `EscalaUniforme` para escalar también prepaint/paint
  diferidos. `modal_animado_con_fondo(id, cerrando, FondoModal::{Animado, Fijo},
  panel, window, cx)` permite clavar el velo para pasar de «Editar álbum» a
  «Fusionar con…» sin doble fondo; el diálogo anidado de Ajustes usa su propia
  escala.
- `panel_modal_con_acento(Hsla)` pinta `silueta_pixelada(panel,
  RECORTE_MODAL)`, sin resalte superior, `rounded`/`border_1` y con sombra
  suave; el argumento de acento se conserva por compatibilidad de firma.
  `min_w(0)` permite encoger. `modal_animado_con_fondo` da al wrapper `w_full()`
  dentro del margen para que `max_w_full()` resuelva; el contenido interno debe
  ser flexible (envolver o truncar).
- `boton_cerrar_modal` no envuelve la X en tooltip (conserva `aria_label`);
  `boton_cancelar` lleva icono de quitar; `boton_primario` recibe la
  `PaletaAlbum` del modal y, con `destructivo`, usa `ROJO_CERRAR_VENTANA` +
  `ICONO_CERRAR_HOVER` e icono de eliminar. Cada modal usa un id con generación
  (`<nombre>_{generacion}`) y `alto_modal(window, tope)` (680 Ajustes, Atajos,
  Información, editores, formulario y confirmaciones; 560 Fusión; 580 letras)
  con scroll interno (`RuedaSuave` + `BarraScroll` + sombras). `cabecera_modal` y
  `titulo_modal` (`line_clamp(2)`) unifican título/Esc/X con contenido
  `flex_1().min_w(0)`; `cabecera_modal_formulario(titulo, subtitulo, acento, cierre)`
  es la de los formularios: título dot-matrix en acento a la izquierda, subtítulo
  opcional debajo y X centrada verticalmente contra el bloque de título. Ajustes
  y Atajos no llevan borde bajo la cabecera y
  `acciones_modal`/pie del editor no llevan borde superior.
- Formularios (editores de pista/álbum, formulario de lista y fusión) reutilizan
  la apariencia de Ajustes: `ui/ajustes_modal.rs` expone `grupo_ajustes`
  (tarjeta `panel_alt` redondeada 14 px con borde y divisorias de 1 px),
  `tarjeta_ajuste` y `seccion_con_titulo` (rótulo en acento). Sus filas salen de
  `comps/campo.rs::fila_campo` (etiqueta `texto()` a la izquierda, control a la
  derecha) y los campos de `campo_formulario(id, estado, foco, enfocado, acento,
  cx)` (fondo `panel`, radio `RADIO_CAMPO` = 8 y borde de 2 px que pasa a acento
  al enfocar; `campo_texto` también usa borde de 2 px). Los editores y el
  formulario miden 540 px; en los editores la carátula es una fila más de la
  tarjeta y los campos numéricos van en 110 px (los demás en 300). Fusionar
  centra la cabecera con el icono, titula «Carátula a asignar» con
  `seccion_con_titulo`, pinta las opciones de carátula como tarjetas de 2 px
  (seleccionada con `paleta.hover()` y borde acento) y agrupa la lista de
  álbumes en un `grupo_ajustes` con filas de 44 px, hover/selección `tinte`,
  check y sin carátulas.
  `DialogoEliminar` guarda `foco_cerrar`; `Tab`/`Shift+Tab` recorren Cancelar →
  Confirmar → X, `Enter`/`Espacio` activan y `Esc` cancela.
- `panel_desplegable(panel, id, clave_medida, generacion, cerrando,
  CajaDespliegue, window, cx)` abre con máscara desde `CajaDespliegue.esquina`:
  `avance_despliegue` lleva el ancho del 50 % al 100 % en el primer 60 % del
  recorrido, el alto del 30 % al 100 % hasta el 90 % y la opacidad del 20 % al
  100 % en el 30 % (`OutCirc`, `MS_ANIMACION_MENU` = 200 ms); al cerrar mantiene
  el tamaño y funde con `opacidad_cierre` en `MS_CIERRE_MENU` (120 ms) + 20 ms
  de margen; el desmontaje espera `espera_cierre_menu(reduce_motion)`, que es 0
  con movimiento reducido para no dejar un panel invisible bloqueando la entrada.
  La sombra/fondo/borde/radio viven en la caja exterior con
  `overflow_hidden`; el panel tiene un único hijo de ancho fijo,
  `flex_shrink_0`, sin fondo ni sombra. El alto real se mide con
  `on_children_prepainted`; `clave_medida` debe ser estable mientras el panel
  siga montado, `alto_estimado` es el respaldo y `borde` suma los dos bordes. Lo
  usan menús de pista/álbum/lista, submenús, cuadro de orden y desplegables de
  Ajustes y Bienvenida.
- Desplegables de Ajustes: idioma y categoría inicial comparten un disparador
  `BotonRetro` `Sm` secundario con flecha a la derecha que gira al abrirse
  (`ancho_trigger_desplegable` usa la opción más larga de ambos campos) y el
  panel con `ancho_panel_desplegable` (lo que necesita el texto más el check,
  con mínimo `ANCHO_SELECTOR_BUSQUEDA` de 190 px como el selector de búsqueda);
  sin cursor de mano. Al abrirse el botón toma el fondo `paleta.hover()` y el
  texto/acento de `paleta.acento` (como la píldora de porcentaje) y la flecha gira
  180° en 160 ms con `transition`. El panel replica los menús contextuales
  (`paleta.panel_menu()`, borde de paleta, radio 6 y `sombra_menu()`) y cada
  opción (`opcion_desplegable`) mide `ALTO_ITEM_MENU` (34 px), a la izquierda el
  texto y a la derecha `RUTA_ICONO_SELECCIONAR_LLENO` solo en la activa; hover
  animado con `fondo_hover_menu` sin resaltar la activa. Las etiquetas de idioma
  van capitalizadas (`Auto`, `Español`, `English`, `中文`). Alineados a la derecha,
  capa de fondo que cierra al clic fuera y se montan sobre el modal para no quedar
  recortados por el scroll. En teclado el disparador pinta anillo de foco;
  `Enter`/`Espacio` abren (no las flechas), flechas/`Home`/`End` recorren con
  `mover_seleccion`, `Enter`/`Espacio` eligen, `Esc` cierra devolviendo el foco y
  `Tab`/`Shift+Tab` cierran saliendo del panel. Los handles viven en
  `EstadoAjustes`.
- `comps::pestanas::BarraPestanas` es la barra compartida por Ajustes y letras:
  cada pestaña mide su texto con `layout_line` (Kode Mono 14 px medium) y usa
  alto `ALTO_BOTON_SM`, relleno S horizontal y 2 px de separación entre
  pestañas (como el selector de tema); el fondo activo es una
  `silueta_pixelada` de acento con texto `sobre_acento` que se desliza con
  `with_spring` (muelle 987/62,8) en `left` y `width`, y el hover/foco de los
  inactivos usa fondo redondeado con texto en acento (como el sidebar); la fila
  lleva `pb(ESPACIO_S)`. La fila entera va dentro de un grupo con relleno de
  3 px, fondo y `marco_pixelado` (paso `RECORTE_BOTON_GRANDE`, grosor 1) con
  esquinas pixeladas; el ancho del contenido suma el relleno del grupo. El contenido
  usa `min_w_full().w(total)` para centrarse cuando cabe y desbordar cuando no;
  el viewport con `overflow_x_scroll` + `track_scroll` + `RuedaSuave::horizontal()`
  desplaza la fila, con `sombras_scroll_horizontales` fundiendo al color de
  fondo los lados con contenido escondido, y la pestaña enfocada o recién
  activada se lleva a la vista con el `ScrollHandle` (estado en
  `use_keyed_state`). Las tres tarjetas de nivel
  de color (`focos_nivel`) son enfocables con `anillo_foco_pixelado`; `Tab` y
  flechas siguen el orden visual (colores → áreas en Personalizado → Mica en
  Windows → asociaciones → zona de peligro → X; en Reproductor píldora sonora
  de la barra → desenfoque de fondo → píldora sonora de la casetera → efecto de
  resplandor → bobinas; en Carpetas cada fila de carpeta y su X, luego las
  acciones habilitadas en orden visual y se omiten los botones desactivados; en
  App créditos → actualizaciones),
  `Enter`/`Espacio` aplican el nivel con `fijar_nivel_colores`, el botón X quita
  la carpeta y una fila de carpeta abre su reemplazo; los interruptores de área
  se alternan igual. En la escala, `←`/`→` y `Inicio`/`Fin` con `foco_escala`
  mueven un paso (`anterior`/`siguiente`). El deslizador guarda el paso en
  `escala_previa` al arrastrar o pulsar y solo aplica `aplicar_escala_ui` al
  soltar (`al_soltar`). Toda fila horizontal con interruptor
  (`fila_interruptor_ajuste`) alterna con su `on_click` enfocando el
  `Interruptor`, que detiene la propagación para no alternar dos veces; los
  botones internos cortan su clic. Las filas de área (solo nombre, sin ayuda)
  animan su alto 0 ↔ `ALTO_TARJETAS` (4×`ALTO_FILA_AREA` + divisorias) en 200 ms
  con `ease_out_quint` y `generacion_tarjetas`.
- **Ajustes agrupados**: `seccion_ajustes` antepone el título en el acento de la
  paleta; los títulos de grupo van en mayúsculas y los nombres de ajuste
  capitalizados. `grupo_ajustes` envuelve filas con `RADIO_GRUPO_AJUSTES`
  (14 px), fondo `panel_alt` del tema y divisorias de 1 px. `fila_ajuste` aplica
  el relleno `ESPACIO_S` y `fila_interruptor_ajuste` ese mismo relleno simétrico,
  hover de paleta y fila pulsable; `esquinas_grupo` redondea el hover de la
  primera y la última fila para respetar la tarjeta. Los niveles de color
  («Colores») viven debajo de Escala dentro del grupo Interfaz, sin descripciones
  por nivel, en un único contenedor oscuro redondeado (`panel` del tema, mismo
  patrón que el selector de tema) con segmentos unidos: el activo con borde y
  fondo de acento y radio mayor (11 px frente a 8 px); «Dinámico» sustituye el
  texto de `Colorido`. El grupo de áreas de Personalizado se despliega dentro del
  mismo grupo. `fila_tema` dibuja el mismo selector segmentado unido.
  `render_fila_escala` usa `Deslizador` con `.mediano().pasos(5).centrado()`,
  `bounds_escala` y `escala_desde_fraccion` para elegir el paso más cercano; con
  `.centrado()` el relleno nace en el centro (100 %) y crece hacia el thumb en
  ambos sentidos (`rango_relleno_centrado`), usa el acento de `paleta_modal` vía
  `.relleno()`, y `Deslizador::pasos` pinta marcas sobre el carril. El carril va
  con `ESPACIO_M` de margen lateral para que el thumb no quede recortado en los
  extremos por el `overflow_hidden` del grupo.
- `TituloParallax` replica el título grande de 64 px de Ajustes y Atajos (avance
  0..64, opacidad `0.85 · (1-progreso)`, desplazamiento `0.5 × avance`, rótulo con
  fundido de 220 ms). GPUI 0.3 no tiene `transform/scale` en `Styled`: la escala
  1→1.5 se aproxima con el tamaño de fuente dentro de la franja fija, con
  `line_clamp(2)`; el rótulo va en `flex_1().min_w(0)` para no tapar la X.
  `registrar` solo pide repintado si cambia el avance o el rótulo y se reinicia al
  abrir o cambiar de pestaña.
- Menús: `fondo_hover_menu` anima el hover con `with_spring(SpringConfig::new(625.,
  50., 1.), 0/1)` (~200 ms) y el foco de teclado pinta el fondo directo. Cada
  elemento tiene un solo `on_hover` (GPUI hace `debug_assert!` si se repite): por
  eso el tooltip va en un envoltorio propio cuando el elemento ya escucha hover.
  `MenuLista` reutiliza `item_menu_visual`, `fondo_hover_menu` y el panel de 6/4
  px; los paneles de menús, submenús, orden, opciones y desplegables comparten
  `sombra_menu()` y actualizan `desplegable_resaltado` al hover. `ColoresMenu` de
  la interfaz sale de `paleta_interfaz_estatica()` (`panel_menu()`, `borde`,
  `hover()`); `PaletaAlbum::panel_menu()` mezcla el panel de la paleta al 50 %
  con `tema::panel()`. Si la paleta del menú es la del tema
  (`texto_tenue == tema::texto_tenue()`), `color_texto_menu` usa `tema::texto()`.
  `MenuCancion::anclar_arriba` toma `posicion.x` como borde derecho del botón,
  `posicion.y` como borde superior y coloca el panel encima
  (`y - alto_estimado - MARGEN_MENU`); la inmersiva lo deja en `false` y
  `origen == Reproductor` decide el contenido compacto. El clic de una fila
  principal siempre usa `activar_item_menu_principal` (aunque haya submenú
  abierto) y las filas de submenú usan `activar_item_submenu`, para cambiar de
  submenú o ejecutar sin saltos.
- `TooltipsRoot` (plugin de `gpui_base::Root`) monta un `TooltipOverlay` por
  ventana y lo registra en un mapa thread-local por `AnyWindowHandle` (poda
  entradas muertas al consultar). `TooltipAnclado` (trait sobre `Stateful<Div>`)
  captura bounds con un canvas absoluto y usa `TooltipRequest`/`Positioner`
  (`Placement`: Right en sidebar, Bottom en orden/búsqueda/mini, Top en opciones
  de orden, automático en el resto); no usar el `.tooltip()` nativo si importa el
  anclaje. `TooltipDefaults` usa 500 ms y gracia 0; la animación dura 160 ms
  (`ease_out_quint`). `ocultar_tooltips` se llama en mousedown/click de raíz e
  inmersiva, teclas de raíz/mini, al abrir el buscador, mousedown de la mini y
  `quitar_cola`.
- `Aviso` y `AvisoEscaneo` comparten `render_avisos` en la raíz principal y en
  `vista_pantalla`, se apilan 36 px, se truncan al 92 % en ventana estrecha y
  usan fondo `panel_alt` sólido (sin translucidez ni blur). Los avisos duran 3 s
  (cortos/errores) o 5 s (largos >260 px).
- Créditos: isotipo de 54 px con las tres capas y `colores_iso`, fila `RETROLY`
  + versión y easter egg de la cinta con máquina de estados probada
  (`Visible → Ocultando → Oculta → Mostrando → Visible`, 250/1000 ms).
  `BotonRetro::icono_derecha` añade el icono de enlace usado en créditos;
  `BotonRetro` baja la etiqueta con `desfase_vertical_optico_texto` (0,05 em en
  Kode Mono), omite etiqueta/gap si está vacía y mueve la separación al relleno
  para centrar iconos; los SVG llevan `flex_shrink_0`. `Interruptor` usa
  `tema::borde()` apagado, `tema::panel()`
  como bolita encendida y marco pixelado de 2 px con 2 px de holgura; la bolita
  solo cambia de color (`pista_activa` apagada, `thumb` encendida). En Ajustes
  mide 34×18 px con bolita de 10 px; `.pequeno()` restaura el tamaño compacto
  original (30×15, bolita de 9 px) para el `BUCLE` del modal de cola.

##### Foco y teclado

- `comps::foco::modo_teclado()` es la bandera de pintura; el estado real es
  `Raiz::modo_teclado` (y el local de `Mini`), fijado al inicio de cada render con
  `fijar_modo` y sincronizado a la baja si un control llama a `marcar_raton()`.
  Solo `Tab`/`Shift+Tab` puro fuera de campos llama a `activar_modo_teclado`;
  `Tab` dentro de un `InputState` mueve el foco sin encenderlo. `guarda_raton` es
  un lienzo 1×1 como primer hijo de cada raíz (principal, inmersiva, bienvenida y
  mini): captura `MouseDown`/`Scroll` con `on_mouse_event` y apaga el modo sin
  aviso (el hover no cuenta); `RuedaSuave`, `Deslizador` y los bloqueos también
  llaman a `marcar_raton`.
- `modo_cursor_teclado(self.modo_teclado)` (`Never` sin modo,
  `OnTypingAndAction` con él) evita ocultar el cursor al escribir con el ratón;
  el puntero del SO solo se oculta al teclear en modo teclado.
- `AreaSiguiente`/`AreaAnterior` se rebinden en `Root` tras `gpui_base::init`;
  `Raiz` tiene `seccion_de_foco`/`handles_seccion`/`alternar_area`/
  `mover_foco_seccion`. `SeccionFoco::TODAS` = Sidebar → Contenido → BarraTitulo
  → Reproductor; el área de contenido enfocada pinta borde izquierdo/inferior de
  2 px en `paleta.acento`. `Raiz::focos_accion_contenido` son 4 ranuras y
  `cantidad_acciones_contenido` fija cuántas y en qué orden se montan según la
  vista, búsqueda y estado vacío; `preparar_entrada_acciones`,
  `aplicar_foco_acciones_contenido`, `mover_foco_contenido` y
  `mover_indice_accion` mueven entre acciones y entran/salen de la lista;
  `manejar_tecla` no consume `Enter` si una acción está enfocada. En
  `SeccionFoco::Reproductor`, `handles_seccion` sigue la disposición de la
  barra: fila de seek (cerrar cola, info, progreso, repetir, inmersiva), panel
  de la pista en curso (`foco_pista_barra`, portada y textos como una sola
  parada cuyo `Enter` sintetiza el clic que abre la inmersiva), transporte
  (anterior, play, siguiente) y grupo derecho (monitor, cola, opciones,
  volumen, carril si está abierto, mini).
- `Espacio` alterna play/pausa con cualquier control enfocado salvo
  `BUCLE`/casetera/bocina/minimizar/bajar y corta su `KeyUp` para no sintetizar el
  clic del botón enfocado; solo los modales bloqueantes se quedan con la tecla.
  `F1` cierra Atajos si está abierto y, si no, solo abre con inmersiva cerrada y
  sin bienvenida/modal/menú/orden. `Ctrl+F` cierra el cuadro de orden sin
  animación si estaba abierto y alterna el buscador; `Ctrl+O` alterna el orden
  (si el buscador está abierto le pasa el foco sin cerrar la consulta); ambos
  exigen `estado_pantalla == Cerrada`; `permite_busqueda` es siempre true y
  `permite_ordenar` sigue limitando el orden.
- `comps::foco::foco_circular(focos, window, atras)` devuelve el siguiente foco
  en ciclo. Ajustes, diálogos, confirmación, bienvenida, formulario, editores,
  fusión, Atajos/Info y Letras encontradas recorren controles con flechas y
  atrapan `Tab`/`Shift+Tab`. En un `InputState` de una línea con modo teclado
  activo, `↑`/`↓` salen al control anterior/siguiente y confirman la edición;
  `←`/`→`/`Inicio`/`Fin` son del campo. `observar_foco` anota bounds y
  `seguir_foco_modal`/`desplazamiento_al_foco` (prueba pura) desplazan el scroll
  del cuerpo 12 px de margen; `desplazamiento_a_visible` hace lo mismo en listas.
  Cualquier tecla distinta de `Esc` llama a `marcar_teclado()`. En Letras
  encontradas las tarjetas usan la paleta de la vista y `marco_pixelado` al
  enfocarse.
- `Deslizador`: pista 3 px/thumb 20×12 (`Sm`) o 4 px/24×15 (`Md`), thumb
  `silueta_pixelada` + `franja_brillo` al 30 % sin borde/sombra y `group_hover`
  1.15×; relleno con `linear_gradient` desde `mezclar_rgb(panel_alt, acento,
  0x66/255)` al acento; `.carril_paleta(panel_alt)`, `.relleno`, `.foco`,
  `.resalte_foco(color(paleta.hover()))`, `.ayuda_a_la_derecha()`,
  `.etiqueta(...)` y globo diferido (solo con foco y modo teclado, se oculta al
  cambiar de foco; textos solo del comando). Comprueba `rueda_bloqueada()` en su
  captura; el thumb lleva `.id("{grupo}:thumb")` para que `group_hover` crezca.
  Volumen por rueda: `delta_volumen_rueda` devuelve ±0,05 por muesca discreta y
  0,01 por paso de trackpad; `fijar_volumen` cuantiza al 1 %; `lineas_rueda`
  invierte solo el gesto continuo del trackpad. El porcentaje editable usa
  `InputState` compacto con `Blur`/`Enter`/`Esc` y
  `porcentaje_desde_texto`; centrado en vertical/mini y a la derecha en la
  inmersiva (40 px para tres dígitos).
- La selección de texto de todos los `InputState` usa el acento de la paleta del
  contexto; `InputBase` lleva `.flex()` para centrar texto y placeholder.
- `BotonRetro`/`BotonPixelado`/`Interruptor` pintan anillo de foco de 2 px;
  el cursor flecha es el defecto: `PointingHand` solo en enlaces
  (`BotonRetro::mano()` en créditos y atribución LRCLib) y desplegables de
  Ajustes; `IBeam` en buscadores; `OpenHand`/`ClosedHand` en asas de arrastre.
  `Raiz::render` sincroniza `modo_teclado` y los clics/rueda apagan el modo.
  El botón atrás del ratón (`MouseButton::Navigate(Back)`) llama a
  `retroceder_con_raton` (cierra letras/inmersiva o vuelve de un detalle; ignora
  capas modales/menús/orden).

##### Reproductor e inmersiva

- La barra del reproductor es absoluta dentro de la columna derecha: ancho
  máximo `ANCHO_MAX_BARRA_FLOTANTE` (4 carátulas + huecos), centrada, limitada al
  ancho de la columna con `ESPACIO_S` en laterales y abajo, radio
  `RADIO_TARJETA`, borde de 1 px, fondo
  `panel_traslucido(ALFA_BARRA_FLOTANTE)` (80 % opaco) con
  `backdrop_blur(DESENFOQUE_BARRA_FLOTANTE)` (16 px) si
  `Ajustes::desenfoque_barra` está activo; apagado usa
  `ALFA_BARRA_FLOTANTE_SIN_DESENFOQUE` (95 %) y no monta el blur, y
  `sombra_barra_reproductor(oscuro)` (`BoxShadow` negro, corto, blur 8 sin
  spread; alfa 0x99 en tema oscuro y 0x2e en claro, sin depender del fondo de
  la página). La sombra **no** va en el `.shadow()` de la barra: GPUI pinta los
  `BoxShadow` antes del `backdrop_blur`, y el relleno de la sombra tapaba el
  contenido que este debía desenfocar. Se pinta en un `canvas` hermano
  posterior con `Window::paint_drop_shadows` recortado por cuatro bandas
  alrededor de `bounds_barra_reproductor` más bandas finas en las cuatro
  esquinas (`bandas_esquina`) que cubren el hueco exterior al arco redondeado sin
  pisar el interior de la barra, y multiplicando su alfa por `opacidad_barra`
  durante el morph. `occlude()` evita que la rueda/clic atraviesen; sin
  `overflow_hidden` el popup de volumen y los menús salen por encima. El
  sidebar queda a todo el alto; la reserva inferior de scrolls y listas es
  `espacio_barra_play(factor_seek)` (ver §Scroll, barras y sombras).
- La fila de seek va antes del transporte, siempre visible con pista y oculta sin
  pista; el padding vertical vive en la fila de transporte, de alto fijo
  (`ALTO_FILA_TRANSPORTE` = portada 40 + 2×6, más 2×6 de relleno), y el relleno
  horizontal es `RELLENO_BARRA` (6 px). La fila de seek anima en un envoltorio
  siempre montado con hijo absoluto `bottom_0` de `ALTO_SEEK`, altura
  `(ALTO_SEEK + ESPACIO_SOBRE_SEEK) * factor` y opacidad `factor` en 200 ms
  (`ease_out_quint`, generación en el id). La zona izquierda mide su ancho con
  `ancho_info_barra` y `Marquesina::hasta(ancho_textos_barra(..))`, el bloque
  clicable se ciñe a portada+textos y solo avanza con hover sobre ese bloque.
- `backdrop_blur` del PR #999 tiene backport local en `vendor/gpui` +
  `vendor/gpui_renderer_d3d11` + `vendor/gpui_renderer_wgpu`: el núcleo añade
  `BackdropBlur`/`Styled::backdrop_blur`/`Window::paint_backdrop_blur`, segmentos
  y barreras en `Scene`; D3D11 añade `directx_blur.rs`, shaders
  `backdrop_blur_*` (downsample, gaussian y composite), copia del backbuffer y
  pipeline; WGPU renderiza a una textura intermedia, copia/desenfoca/recupera la
  región y blitea con `shaders_blur.wgsl`/`shaders_blit.wgsl`, texturas
  ping/pong cacheadas y pipelines `blur_*`/`blit_frame`. En ventana con fondo
  transparente la zona desenfocada se pinta opaca (comprobar con Mica).
- Inmersiva: `EstadoPantalla` (`Cerrada/Abriendo/Abierta/Cerrando`) avanza con
  `progreso_pantalla` por `on_next_frame` (`pantalla_frame_activo` evita cadenas
  duplicadas). `progreso_animacion_pantalla(abriendo, desde, t)` compone desde
  `progreso_inicio_pantalla`: cerrar a medio abrir escala el progreso actual y
  reabrir a medio cerrar continúa desde él en vez de saltar. La barra captura su caja bordeada en `Raiz::bounds_barra_reproductor`
  con `on_children_prepainted`; `morph_pantalla` interpola `left/top/w/h` desde
  esa caja (o la ventana completa si aún no está medida) hasta toda la ventana y
  vuelta, con la misma fórmula al abrir y cerrar: `radio` baja de `RADIO_TARJETA`
  a 0, `borde` se funde en 50 %, fondo translúcido→`fondo_inicial` en 35 %,
  `desenfoque` hasta 35 %, contenido fijo al tamaño de ventana recortado por la
  caja con opacidad `((t-0.4)/0.6)` y barra con
  `opacidad_pildora_morph` `(1 - t/0.3)` mientras el estado sea
  `Abriendo`/`Cerrando`. `desplazamiento_entrada_casete` baja el contenedor
  central de casetera/casete un 20 % de su altura (`altura_casete_pantalla`) y lo
  sube a 0 con ease-out cúbico durante `MS_ABRIR_PANTALLA`, solo en `Abriendo` y
  sin letras visibles. `abrir_pantalla` deja `inicio_pantalla = None` y difiere
  un frame (`pantalla_inicio_diferido`/`encolar_frame_pantalla`) para que la
  primera apertura no salte `ease_out_quint`; con `reduce_motion` abre directa
  en `Abierta` con `progreso = 1.0`. Controles en una barra inferior de ancho
  completo: izquierda play/pausa (`.grande()` + `AUMENTO_BOTON_PLAY`, 40),
  anterior y siguiente (`.grande()`, 30) con gap `ESPACIO_S` (como en
  `barra_play`, sin vínculo animado); centro con envoltorios laterales `flex_1` iguales y ancho
  `ANCHO_MAX_BARRA_FLOTANTE + 2*ESPACIO_S` mientras no choque, y si
  `disponible < ancho_centro_max + 2*max(ancho_izq, ancho_der)` pasa a
  `flex_1` entre los grupos reales para llenar el espacio y tocarse con el
  grupo derecho (`anchos_barra_inferior`/`seek_centrado`, con prueba); a la
  derecha repetir, cola, volumen y mini, todos con el tamaño normal de
  `BotonPixelado`. El volumen abre el mismo popup vertical de la barra
  (`panel_popup_volumen`: `ANCHO_POPUP_VOLUMEN`, `ALTO_ESTIMADO_VOLUMEN`,
  `DESBORDE_POPUP_VOLUMEN`, porcentaje editable arriba y carril vertical
  `LARGO_CARRIL_VERTICAL`); reutiliza `volumen_popup_*`, `hover_bocina`,
  `hover_panel_volumen`, `arrastrando_volumen` y `volumen_editando` con
  `bounds_bocina_pantalla`; hover y suelta del carril comparten
  `fijar_hover_panel_volumen`/`soltar_carril_volumen` con la barra, y cualquier
  clic izquierdo apaga `volumen_popup_teclado`; el popup de la barra no se
  monta con la inmersiva abierta (`estado_pantalla == Cerrada`). `Esc` cierra
  el popup antes que la inmersiva (salvo mientras ya está cerrándose) y el foco
  de teclado recorre la barra en orden visual (`focos_pantalla`; en la casetera
  el monitor va antes que la portada porque la píldora está encima). Con el
  popup abierto el orden es bocina → porcentaje → carril → mini (igual en la
  barra con `handles_seccion`), `Enter` sobre el porcentaje abre la edición en
  ambos y al confirmar/cancelar el foco vuelve al porcentaje. Repetir y
  mini llevan `con_tooltip` como en `barra_play`. La cabecera tiene arrastre
  en título y huecos (con `h(ALTO_CABECERA)` explícito y `.occlude()`; un
  `h_full()` en fila automática puede medir 0 y perder `HTCAPTION`), título
  `CASETE`/`LETRAS` solo (sin indicador de puntos), minimizar solo sin barra
  nativa, bajar (`cerrar_pantalla`) y X (`quitar_cola`), botones a medida normal y
  menú anclado a su botón. El overlay se pinta antes de popups/menús/modales.
  `TransicionFondo` (`{desde, hacia, generacion, inicio}`) funde el fondo 360 ms
  con `mezclar_hsla` (interpola en RGB); al encadenar otra paleta,
  `color_en(ahora)` da el color visible del fundido en curso como nuevo origen.
  El fundido usa una capa hija absoluta con su propia animación
  (envolver todo el overlay con un `with_animation` de id generacional
  reiniciaría animaciones hijas), pidiendo frames solo mientras dura;
  `reduce_motion` lo omite. `paleta_pantalla_aplicada` retrasa
  `MS_ESPERA_PALETA_PANTALLA` (260 ms) fondo, acento y placas tras el último
  cambio de pista; `abrir_pantalla` la reinicia. `pista_actual_en_coleccion`
  cachea por revisión de colección y ruta si la pista actual existe (lo usan el
  menú de la inmersiva y `focos_pantalla`), para no recorrer todos los álbumes
  en cada repintado.
- La carátula de casetera usa `hover_portada_casetera`,
  `opacidad_velo_casetera`/`generacion_velo_casetera` con bucle de 16 ms (200 ms,
  `ease_out_cubic`); el velo solo se monta si la opacidad es > 0. El resplandor
  `panel_con_resplandor` usa `Cell<f32>`/`Cell<Option<Instant>>`,
  `TAU_SUBIDA_RESPLANDOR=0.04`, `TAU_BAJADA_RESPLANDOR=0.18`,
  `UMBRAL_RESPLANDOR=0.01`,
  `Animation::new(1 s).repeat()` y se apaga al final de la pista; se suaviza en
  el render con `resplandor_casetera`/`resplandor_ultimo_frame` y pide
  `window.request_animation_frame()` solo en pausa, porque mientras suena el
  reloj principal ya repinta a ~30 fps (no envolver el panel en ramas
  `.with_animation` para no reiniciar animaciones hijas). El panel mide
  `rounded(RADIO_CASETERA)` y la sombra del vúmetro va en el propio panel
  (`.shadow`), detrás del vidrio. Medidas fijas: panel = casete + 2×relleno
  (como en la rama principal), casete `alto*0.45` tope 400, relleno 8 % y
  horizontal ×1.5. El vidrio del panel son dos capas absolutas entre el
  casete y el contenido: una opaca de todo el panel con `panel_alt` (alfa
  `ALFA_VIDRIO_CASETERA_BASE`) y encima el degradado que empieza en `alto*0.5`
  y baja hasta el borde inferior con `linear_gradient` de `panel_alt` (alfa 0 →
  `ALFA_VIDRIO_CASETERA`) y esquinas inferiores redondeadas; son estáticas y
  siguen visibles en pausa. El contenido es un contenedor `relative w_full
  h_full`: una columna `w_full h_full` con `justify_between`,
  `margen_lateral = 2*ESPACIO_L` a los lados y abajo y `margen_superior =
  ESPACIO_M` lleva el monitor arriba, la portada en medio y la fila de info
  pegada al borde inferior; la portada calcula su lado con
  `lado_portada_casetera` para llenar el alto libre descontando márgenes,
  monitor, `ESPACIO_S` por hueco y la fila inferior (acotado por el ancho
  disponible). Los carretes van absolutos a izquierda y derecha con
  `margen_lateral`, centrados verticalmente en el panel (`top = (alto_panel -
  lado_carrete)/2`) y de tamaño `alto_info_casetera() * FACTOR_TAMANO_CARRETE`
  (1.1), y solo se montan con `Ajustes::bobinas` activo. La
  fila de info ocupa el ancho completo entre márgenes, centrada con título
  (dot-matrix a 24 px, `TEXTO_TITULO`, línea `TEXTO_TITULO * 1.65` de
  `alto_info_casetera()` —el interlineado por defecto de GPUI es 1,618—,
  `Marquesina` centrada), álbum y artista en líneas separadas de 14 px tenues
  (gap `ESPACIO_S`) y `ancho_textos = panel - 2*margen_lateral`.
- Casete 2.5D (`ui/reproductor/casete.rs`): GPUI 0.3 no expone `transform`/
  `scale`/`skew` en `Styled` ni `paint_image` con matriz; `Caja` reproduce la
  matriz de `inclinacion::aplicar` (sesgo → giro → escala con origen 0.5/0.65 →
  traslación) recolocando el centro de cada capa y escalando su caja (el
  sesgo/giro no deforman el bitmap). Parallax por capa:
  `-x * fuerza * MAX_PARALLAX * (profundidad*2 - 1)`; cercanía con
  `inclinacion_desde_puntero` (zona fantasma de 20 px); puntero suavizado con
  `TAU_SUAVIZADO=0.070` y retorno `ease_out_quint` de 280 ms. Al volver del
  casete suelto a la casetera, `alternar_casete` no resetea la inclinación:
  `asentar_inclinacion` la lleva a plano y `paso_inclinacion` sigue activo
  mientras hay `inclinacion_salida`; la casetera pinta el casete con la
  inclinación vigente en parallax y caja para que el asiento sea continuo. Los anillos usan
  `paint_quad` (hub 50, radio exterior 50 + 160·llenado); las bobinas giran con
  `-vueltas.fract() * TAU` **en radianes crudos** (`gpui::radians` no convierte
  grados) y usan el color de texto del tema. `gpui::linear_gradient` solo admite
  dos paradas: la cruz de brillo parte cada barra en dos mitades
  transparente→color→transparente con esquinas exteriores redondeadas y halo de
  4 anillos; se pinta en canvas bajo la placa frontal solo en el casete suelto.
  La etiqueta no se escala por `s` (40/35 px, carátula 70, textos 14/20/14,
  semibold dot-matrix en el título) y trunca con `…` sin marquesina. Las ruedas
  suman `desfase_reloj()` entre ticks; la posición extrapolada entre lecturas del
  reloj usa `Raiz::instante_posicion` + `gpui::desfase_reloj()` con tope de
  500 ms. El `canvas` que mide el casete debe llevar
  `absolute().inset_0()` directamente dentro del contenedor relativo (con un
  `div` intermedio queda alto 0 y nunca hay inclinación).
- Bobinas, carretes y placas: giro constante para cualquier duración
  (`GIRO_VUELTAS_POR_SEGUNDO`, 12 vueltas por 210 s); las bobinas del casete
  y los carretes de la casetera giran antihorario con `DIRECCION_GIRO`;
  llenado máximo `duración / DURACION_TOPE` con
  tope 1 (3:30). `render_carrete` pinta anillo 2/6 px, punteado de tres puntos
  (`punteado.svg`, radio 2/64) y punto central `tamano * 8/64`; latido de 280 ms
  con `ease_out_quint` sobre color `tenue`↔acento, opacidad del conjunto
  `0.4→1.0` y `factor_latido`; `opacidad_carrete`/`anillo` puras con prueba.
  `sombra_audio` usa la envolvente RMS (§2.1) suavizada; el ajuste de
  resplandor apaga solo el halo.
- Placas `medio1`/`medio2` y cinta se rasterizan al ancho físico mostrado:
  `ClavePlacasCasete::nueva(acento, ancho_logico, escala)` =
  `ancho × escala × 1.03`, cuantizado a 64 px (mín. 320, máx. 1792), con
  `SvgRenderer::parse_svg` + `render_parsed(.., SvgSize::Size(..))` (evita
  `render_single_frame(.., 1.0)`: GPUI lo multiplica por `SMOOTH_SVG_SCALE_FACTOR`
  2×). `CachePlacasCasete` guarda actual y anterior (LRU de 2); un solo trabajo
  en vuelo (`placas_casete_preparando`, `placas_casete_deseada`,
  `placas_casete_fallo`, `generacion_placas_casete`), descarta obsoletos y suelta
  las que salen con `soltar_imagenes_casete` (`cx.drop_image`). Mientras falta el
  juego exacto pinta el último; solo sin ninguno cae al SVG en vivo. La portada
  grande rota con `caratulas::rotar_grande(actual, anterior, nuevo)` y
  `CacheCaratulas::eliminar` suelta la antepasada (RGBA y tile del atlas) aunque
  estuviera pintada. `CacheCaratulas::marcar_visibles` (llamado por
  `render_albumes` con las portadas de las tarjetas renderizadas; se limpia al
  salir de la rejilla) impide que `recortar` expulse carátulas en pantalla: el
  presupuesto de 16 MB es blando cuando la ventana grande o el zoom al 80 %
  muestran más carátulas y evita el ciclo de expulsar/recargar que las hacía
  pestañear. Las carátulas redondeadas llevan `.rounded(...)` en el
  propio `img` (GPUI no recorta el hijo con el `rounded` del contenedor):
  rejilla, casetera, transición y mini (`rounded_tl` al radio ajustado).
  `desplazamiento_sacudida_en` produce la oscilación amortiguada de 520 ms al
  cambiar/reiniciar pista (solo `siguiente`/`anterior` la disparan con
  `pulso_sacudida_en`: `direccion * 2 * sin(u*TAU*1.5) * (1-u)²`), aplicada a
  capas del casete y casetera con frames solo mientras dura.
- Popup de volumen de la barra (compartido con la inmersiva vía
  `panel_popup_volumen`, con relleno inferior `ESPACIO_S + desborde_thumb_vertical()`
  para que el thumb no toque el borde): vive en `Raiz` (`volumen_popup_abierto`,
  `hover_bocina`, `hover_panel_volumen`, `volumen_popup_generacion`) y se cierra
  con timer de 180 ms si el puntero salió de bocina y panel. Tiene `occlude()`;
  el arrastre se marca con `Deslizador::al_iniciar`/`al_soltar` y al soltar
  `soltar_carril_volumen` consulta `window.mouse_position()` contra
  `bounds_popup_volumen` y la bocina activa (`bounds_bocina_pantalla` en
  inmersiva o `bounds_bocina_barra` en barra), conservando
  `hover_panel_volumen` e invalidando la generación. `panel_popup_volumen` lo
  ancla sobre la bocina (`izquierda = LADO_BOTON_ICONO + DESBORDE_POPUP_VOLUMEN
  - ANCHO_POPUP_VOLUMEN`, `arriba = -ALTO_ESTIMADO_VOLUMEN`, `desde_abajo`),
  con porcentaje editable arriba y carril vertical debajo; el contenido mide
  `ANCHO_POPUP_VOLUMEN - 2`, con `pt(ESPACIO_S)` y
  `pb(ESPACIO_S + desborde_thumb_vertical())`. Con teclado
  (`volumen_popup_teclado`) el hover no lo recoge, cualquier clic izquierdo lo
  apaga y `Esc` lo cierra devolviendo foco a la bocina. El porcentaje editable
  es `EdicionVolumen { input, en_pantalla, generacion, _sub }` y lo atiende
  `Raiz::manejar_tecla_volumen` (Enter aplica, Esc descarta y ambos devuelven
  foco al porcentaje; en modo teclado ↑/↓ confirman y pasan al control
  anterior/siguiente vía `mover_foco_desde_volumen_edicion`; el resto de teclas
  va al campo real y `porcentaje_desde_texto` acepta solo dígitos acotados a
  `0..=100`).
- Sistemas de escritorio: `Raiz::asegurar_sistemas(hwnd, principal, cx)` se
  llama desde la principal (`principal = true`, con HWND si visible y sin mini) y
  desde la mini en su primer render (`principal = false`, diferido); la
  botonera de la principal tiene prioridad y se muda si nació en la mini.
  `firma_sistemas` (pista, metadatos, carátula, estado, vecinos) evita
  sincronización completa si nada cambió; cada render/reloj llama a
  `ControlesMedia::actualizar_posicion` (Windows limita a 1 cambio/s; MPRIS
  filtra a 200 ms) y `BarraTareas::actualizar` (deduplicado).
  `alternar_reproduccion`, `reproducir_cola_actual`, fin de pista, detener y cola
  temporal llaman a `sincronizar_sistemas` para Play/Pausa inmediato aunque la
  principal esté oculta; `poner_cola_actual(reproducir)` carga la pista con
  `MotorAudio::reproducir` o `MotorAudio::cargar_en_pausa` y siguiente/anterior
  conservan el estado de pausa; `BarraTareas::refrescar_textos` republica tooltips tras
  cambiar idioma. El reloj sigue activo con `ventana_visible || mini_handle.is_some()`.
- Listados visibles: `indices_visibles`, `artistas_visibles`,
  `canciones_visibles` y `favoritos_*` devuelven `Rc<Vec<…>>` cacheado por
  revisión de colección, versión de favoritos, búsqueda y orden (`CacheVisibles`);
  `artistas_visibles` agrega en un recorrido y favoritos usa mapa de rutas; los
  llamadores que cruzan a `background_spawn` clonan el `Vec` interno.
- `Raiz::activar_pista_o_abrir(ruta, window, cx, reproducir)` compara con
  `cola.actual()`: si coincide abre la inmersiva; si no reproduce. Lo usan clic y
  `Enter` de todas las listas. `Raiz::es_misma_cola(&OrigenCola)` exige
  `cola.actual().is_some()` y `origen_cola == *origen`, sin mirar
  `reproduciendo`; los botones Reproducir/Pausa lo usan para alternar la cola
  existente y `sonando_desde` decide la etiqueta «Pausa».
- `raiz.rs` también conserva los atajos de ratón/teclado globales y
  `Raiz::manejar_tecla_soltar` (corta `Ctrl+Tab` y `KeyUp` de `Espacio`), la
  máquina de transición de categoría (`TransicionCategoria`, salida 130 ms /
  entrada 165 ms con velo del fondo del tema, desplazamiento vertical de 8 px
  según el orden del sidebar y mezcla de paleta de interfaz, `reduce_motion`
  instantáneo, `pagina_con_transicion_categoria`) y
  `aplicar_categoria`/`fijar_categoria` descritos en §1.
  En `Vista::Principal` el degradado superior de scroll vive en una capa fija
  de la raíz (`comps::scroll::sombra_superior_principal`), fuera de la página
  escalada, y las sombras internas de las categorías se omiten con
  `comps::scroll::con_sombra_superior_oculta`. Durante la transición la capa
  conserva la visibilidad de la categoría que sale (`sombra_desde`); al
  terminar se decide con el `ScrollHandle` de la nueva categoría y el cambio de
  `visible` la funde con `MS_DEGRADADO`.

##### Mini reproductor

- `Mini` es entidad de una segunda ventana `360×160` fija (`is_resizable: false`,
  `is_minimizable: false`, título «MiniRetroly») que observa a `Raiz`
  (`Context::observe`); el audio vive en `Raiz` y la mini despacha acciones por
  `Entity::update`. Se oculta la principal con `utils::ventana::ocultar_ventana`
  (Win32 `ShowWindow`; X11 `unmap_window` sobre el XID con `x11rb`, porque
  `Window::minimize_window` no oculta en WSLg) y `volver_de_mini` la muestra con
  `mostrar_ventana` (`map_window` + foco + `_NET_ACTIVE_WINDOW`), enfoca y
  elimina la mini en un tick diferido (`AnyWindowHandle::update` falla si la mini
  se cierra desde su propia X/`Esc`, porque su ventana está en la pila de
  actualización). `on_window_should_close` devuelve `false` y programa la vuelta
  para que Alt+F4/WM_CLOSE dejen solo la principal. La chincheta usa
  `fijar_siempre_encima` (`ShowWindow`/`SetWindowPos` en Windows y
  `_NET_WM_STATE_ABOVE` en X11; WSLg no anuncia ABOVE) directamente con la
  `Window` actual al pulsar/`Enter`, no con `mini_handle.update`: durante el
  despacho de la propia mini su ventana ya está fuera de `cx.windows` y el
  `update` reentrante falla en silencio. En Linux publica
  `WM_NORMAL_HINTS` con mínimo = máximo (`fijar_tamano_fijo`), vuelve a `360×160`
  si el gestor la maximiza y su topbar solo muestra chincheta (X/minimizar los
  aporta el marco del gestor).
- Multimonitor: `Raiz::abrir_mini` elige pantalla (al arrancar oculta manda la
  actual de la principal; si no, la guardada por UUID `mini_pantalla`, luego la
  actual, con respaldo primaria), persiste monitor y valida `mini_posicion` con
  `origen_mini_en_area` (centro dentro del área; si no, centra y sustituye). En
  Windows pasa `display_id` (`None` en Linux `//NoRevisadoLinux`) para que GPUI
  valide bounds con la escala del monitor elegido y no caiga en
  `default_bounds()`; tras abrir refuerza `window.resize(tamano)`. En Linux el
  monitor y el XID se resuelven con RandR 1.5
  (`utils::ventana::monitores_x11`/`monitor_para_bounds`/`identificador_pantalla_ventana`,
  id `x11:<nombre>`), porque GPUI 0.3 ve una sola pantalla unión de todos los
  monitores y UUID cero.
- Maquetación: carril izquierdo sólido (`paleta.panel` o `panel()` del tema) con
  relleno horizontal `RELLENO_COLUMNA_MINI` (8 px simétrico) y vertical
  `RELLENO_VERTICAL_COLUMNA_MINI` (4 px simétrico) y ancho
  `ANCHO_COLUMNA_VOLUMEN = play 40 + 2×8 = 56`; transportes (anterior,
  siguiente y play de 40) o carril vertical + porcentaje al desplegarse; tarjeta derecha
  con carátula de fondo al 25 % sobre `fondo_card`, `backdrop_blur(DESENFOQUE_MINI)`
  (3 px) en capa absoluta sobre la imagen y debajo del contenido, título
  `Marquesina` 18 px (`TEXTO_L`) centrada (`hasta(ANCHO_MINI -
  ANCHO_COLUMNA_VOLUMEN - 2×ESPACIO_M)`), artista 14 px y fila de tiempos con
  `px ESPACIO_M`; seek a `MARGEN_MINI` (`ESPACIO_S`) del inferior. Topbar de
  `ALTO_BARRA_TITULO` (38 px) con `PADDING_BARRA_TITULO` (6 px), botones de
  ventana 26 px con glifo `ICONO_S` separados por
  `SEPARACION_BARRA_TITULO` (6 px) e isotipo con `ALTO_ISO`/`ANCHO_ISO` y SVG a
  `size_full`; chincheta recupera tooltip inferior. Esquina superior izquierda
  redondeada con `RADIO_TARJETA`.
- Volumen de la mini: estado propio (`edicion_volumen`, `popup_volumen`,
  `generacion_popup`), `abrir_popup` marca `hover_panel = true`, el `on_hover`
  de la columna mantiene/cierra la bandeja, el `on_mouse_down` de la raíz cierra
  si el clic cae fuera de `bounds_columna`/`bounds_popup_volumen`, salir de la
  columna (o soltar fuera un arrastre) la pliega de inmediato con
  `cerrar_popup_sin_foco`; `arrastrando_volumen` evita cerrar durante arrastre.
  El porcentaje usa `InputState` real con foco `foco_porcentaje` (tab stop),
  centrado al crearse; `Deslizador::ayuda_a_la_derecha()` pinta el tooltip en capa
  diferida; `Esc` recoge el carril y devuelve foco a la raíz. El observador de
  bounds guarda la posición ignorando maximizado/tamaño alterado. El botón mini
  de la barra inferior abre la mini sin cerrar la inmersiva y oculta la
  principal en el acto, sin animación de carátula (`mini_abriendo` evita
  aperturas dobles y `generacion_mini` descarta vueltas/aperturas pendientes,
  incluida la fallida).

##### Letras

- `render_lector_letras` hace el centrado suave (no un `window.on_next_frame`
  paralelo): compara offset actual con `letras_offset_esperado`/
  `letras_offset_auto` (tolerancia 0.5 px), pausa el seguimiento 4 s ante scroll
  manual y solo reanuda si reproducía; `pedir_frame` llama a
  `window.request_animation_frame()` y `window.refresh()` acotado por
  `letras_intentos_centrado`. Evitar bucles de seguimiento en `on_next_frame`
  (competían con `RuedaSuave`/barra y trababan el rodillo).
- El botón flotante de recentrar es un `div` relativo con `silueta_pixelada` dos
  veces (sombra y fondo + brillo con `group_hover`), glifo `svg` de 22 px en
  `acento.l.max(0.72)`, `aria_label(Clave::LetrasRecentrar)` y anillo de foco;
  `occlude()` y `stop_propagation()` en el clic para no activar la línea de
  detrás; `on_click` llama a `reanudar_letras`. Se muestra arriba/abajo según
  dónde quede la línea activa (`foco_subir_letras`).
- Pestañas Sincronizadas → Del Archivo con borde inferior de 2 px, hover/foco
  opacos y atenuación 45 % solo en el texto de archivo sin letra. Karaoke con
  píldora de acento, texto sobre-acento grande y líneas normales tenues,
  `ESPACIO_S` entre líneas y en el relleno, cursor con `hover_fila()` y centrado
  con medidas reales de `on_children_prepainted`; admite flechas/`Home`/`End`/
  `RePág`/`AvPág`/`Enter` en `foco_letras_scroll` (`teclado_letras`,
  `mover_cursor_letras`) y `VisibilidadBarra::AlAcercarse`. `focos_pantalla(&mut
  self)` solo añade `foco_letras_scroll` y `foco_subir_letras` cuando el cuerpo
  de scroll y el botón de recentrar se pintan de verdad (`direccion_recentrar_letras`
  comparte la condición); reanudar o recentrar enfoca el scroll, ocultar las
  letras enfoca la casetera/casete si el foco estaba en un control de letras y
  ambos limpian `letras_cursor`. Barra de estado
  centrada con BUSCAR de solo icono; atribución LRCLib (o `LETRA DEL ARCHIVO` sin
  enlace) bajo las líneas y etiqueta de pista con marquesina; el pie de
  `SINCRONIZADAS` solo muestra `DEL ARCHIVO`, `En caché` o vacío.
- En «Letras encontradas» el cuerpo envuelve la zona de resultados en un
  contenedor `flex().flex_col()` con `flex_1().min_h(0)` para que el scroll
  acotado y su barra funcionen; las sombras del modal usan
  `comps::tokens::panel()` (el fondo real de `panel_modal_con_acento`), no
  `paleta.panel`.

##### Barra de título, sidebar y ventana

- El resalte del sidebar es un único fondo absoluto tras las filas
  (`silueta_pixelada` de `ancho_fila` ×
  `alto_linea(TEXTO_M, INTERLINEADO_TEXTO) + 2·RELLENO_FILA_V`; las filas fijan ese
  alto y `flex_shrink_0` para que no se encojan con poco espacio al subir el zoom;
  el paso vertical redondea alto y hueco a píxeles de dispositivo por separado,
  como el layout, para no derivar con zoom fraccionario)
  y mueve su `top` con `with_spring(SpringConfig::new(987., 62.8, 1.))`
  (~200 ms crítico, id `resalte_categoria_sidebar`); el objetivo es
  `transicion_categoria.destino` si hay salida pendiente y `reduce_motion` salta
  al destino. Las filas conservan su hover propio salvo la seleccionada; no se
  pinta resalte si la categoría no está visible.
- La salida del botón Atrás anima `progreso` con `ease_out_quint` y
  `factor = 1 - progreso` (derivada nula al final), no evaluando la curva sobre
  un progreso lineal. `foco_minimizar_barra`/`foco_maximizar_barra`/
  `foco_cerrar_barra` forman parte de `BarraTitulo` solo en Windows;
  `utils::ventana::alternar_maximizada` usa `ShowWindowAsync(SW_RESTORE)` si está
  maximizada y en otro caso (y en Linux `//NoRevisadoLinux`) delega en
  `Window::zoom_window`. Las zonas libres usan `window_control_area(Drag)` y solo
  maximizar lleva `Max` (Snap Layouts); minimizar/cerrar son botones cliente con
  `on_click` sin `Min`/`Close` para no duplicar tooltip nativo. `window_control_area`
  solo genera hitbox si el div tiene `.id` y el área está en el mismo elemento.
- Esquinas de la tarjeta principal: GPUI 0.3 solo recorta en rectángulo. Sin
  Mica, `Raiz::vista` añade `mascara_esquinas_tarjeta(radio, color(panel()))`
  sobre el contenido (dos cuñas con `PathBuilder::fill` y un cuarto de círculo
  Bézier pintadas con `Window::paint_path`); con Mica se omite porque el cuerpo
  es translúcido. Las cabeceras desplazables de detalles no llevan
  `.bg(fondo_pagina)` propio (el fondo lo pone la raíz con `.rounded_tl`/`.rounded_bl`);
  las filas pintan hover/selección con `ui::indicador::resalte_fila` (capa
  absoluta inset 4 px y radio 8 px con `group_hover`) para no tocar la cuña; las
  raíces de vista, detalle y barra de título conservan `.rounded_tl`/`.rounded_bl`;
  la barra flotante pinta su `BoxShadow` con el fondo de la página visible y las
  vistas ya no llevan degradado inferior.
- Mica Alt: `utils::ventana::aplicar_fondo_ventana` aplica en Windows
  `DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE=38, 4)` +
  `DwmExtendFrameIntoClientArea(-1)` + `set_background_appearance(MicaAltBackdrop)`
  (estado no opaco para que D3D11 limpie con alfa 0; cae a `Blurred` si falla) y
  fija `DWMWA_USE_IMMERSIVE_DARK_MODE` (20, fallback 19) con
  `tema::oscuro_activo()`. Al cambiar de tema se llama con la `Window` actual (no
  basta `cx.windows()` dentro de `update`: falla en ese contexto); lo llaman
  `ajustes_modal::aplicar_tema`, `modales::fijar_tema_bienvenida` y el observador
  de apariencia de `arranque`; en Linux es no-op (`//NoRevisadoLinux`). Con Mica
  `Raiz::vista` omite el fondo opaco de la raíz y pinta el cuerpo con
  `panel_traslucido(ALFA_VIDRIO)`.
- `Raiz::permite_busqueda` es siempre true: el botón de buscar aparece en todas
  las vistas y las que no tienen alcance propio (Listas principal, Cola, etc.)
  abren el chip en «Todo».
- Las tarjetas de Artistas y Listas (vista principal) usan superficies y textos
  del tema (`panel`/`panel_alt`/`texto`/`texto_tenue`), sin paleta de carátula ni
  colores de reproducción; el contador es un badge redondeado de 22 px con
  `panel_alt`. En el vuelo de carátula, `render_album` captura los bounds reales
  de `capa` en `bounds_detalle` con un canvas absoluto y calcula `x0/x1/y0/y1`
  relativos a ese origen (restar solo `ancho_lateral` ignoraba el borde izquierdo
  de 1 px de la tarjeta y la portada saltaba 1 px al aterrizar). El vuelo de
  Listas comparte `TransicionCaratula` con `DestinoTransicion::Lista`: la
  tarjeta captura la portada o, si no hay, el nombre; `texto` decide entre
  `capa_vuelo_caratula` y `capa_vuelo_titulo` (que interpola posición y tamaño
  tipográfico hasta el título multilínea).

---

## 2. rodio 0.23.0

```rust
use rodio::{Decoder, DeviceSinkBuilder, Player};

// El dispositivo debe vivir mientras dure la reproducción.
let dispositivo = DeviceSinkBuilder::open_default_sink()?;  // -> MixerDeviceSink
let reproductor = Player::connect_new(&dispositivo.mixer()); // -> Player

let archivo = std::fs::File::open("cancion.mp3")?;
let fuente = Decoder::try_from(archivo)?;   // impl TryFrom<File> for Decoder<BufReader<File>>

reproductor.stop();
reproductor.append(fuente);
reproductor.play();
```

- `Player` (antes `Sink`): `append`, `play`, `pause`, `is_paused`, `stop`, `clear`, `skip_one`, `set_volume`, `empty`, `len`, `get_pos`, `try_seek`.
- **No existe `get_duration` en `Player`**: la duración sale de los metadatos de `lofty` (`Pista::duracion`).
- `try_seek(Duration) -> Result<(), SeekError>` funciona también en pausa.
- `set_volume(f32)` acepta `0.0..=1.0`; el volumen se conserva entre pistas.
- `empty()` pasa a `true` cuando se consume la fuente: es la señal usada por Retroly para el auto-avance.
- `Decoder` también tiene `new`, `new_looped`, `new_wav`, `new_flac`, `new_mp3`, etc.
- Sin `default-features` en Retroly, con features `playback`, `flac`, `mp3`, `wav` y `mp4`. `mp4` habilita `symphonia-isomp4` + `symphonia-aac`, es decir, AAC dentro de MP4/M4A y también AAC crudo (ADTS), porque la feature `aac` registra `AacDecoder` y `AdtsReader`.
- **Ruido ALSA/JACK en WSLg:** sin tarjeta de sonido, ALSA prueba `card0`, JACK y OSS antes de caer a Pulse y escribe los avisos en `stderr`; el audio sí reproduce. `MotorAudio::nuevo` silencia `stderr` con `dup2("/dev/null")` durante `open_default_sink()` solo si `utils::ventana::en_wslg()`, y restaura el descriptor en `Drop`. El error real de apertura se sigue propagando como `Result`. Fuera de WSLg no se toca.
- **Errores de stream:** el sink se abre siempre con `DeviceSinkBuilder::with_error_callback(aviso_audio)`. En Windows cpal 0.18 emite `CpalErrorKind::StreamInvalidated` al cambiar el dispositivo por defecto aunque el stream viejo siga sonando; el callback marca un `Arc<AtomicBool>` (`MotorAudio::tomar_cambio_salida()`) en lugar de imprimir `audio stream error`, y el reloj de `Raiz` llama a `reabrir_salida`, que crea otro `MotorAudio` y recarga la pista en su posición, volumen y estado de pausa. Esto también refresca `MotorAudio::salida()`. Los cambios de ruta (`DeviceChanged`) se tratan igual. En WSLg se siguen silenciando `Xrun` y `BackendError` (ALSA repite `snd_pcm_avail_delay` y `buffer underrun` al cambiar de pista); ambos filtros se deciden con el `en_wslg` capturado al abrir. Si `abrir_sink` no puede con el dispositivo por defecto repite la búsqueda de `open_default_sink` (resto de dispositivos con `open_sink_or_fallback`) para conservar el callback.
- **Salida para la info de la pista:** `MixerDeviceSink::config()` expone `sample_rate()` y `channel_count()`; el sink no guarda el nombre del dispositivo, así que `MotorAudio` lo toma del `Device` abierto con `DeviceTrait::description().name()` y su `DeviceTrait::id()` (`//NoRevisadoLinux`) y lo publica en `MotorAudio::salida() -> SalidaAudio`.
- **Elegir salida:** `dispositivos_salida()` enumera `cpal::default_host().output_devices()` sin el driver `null` y deduplicando por `DeviceId::to_string()`. `MotorAudio::nuevo(preferido)` prueba primero ese `DeviceId` (`HostTrait::device_by_id`), luego el dispositivo por defecto y por último el resto de dispositivos, siempre con `DeviceSinkBuilder::from_device(device).with_error_callback(..).open_sink_or_fallback()`. La prioridad se guarda en `Ajustes::salida_audio` (string opcional); el menú «Salida» del reproductor refresca `Raiz::dispositivos_salida` al abrirse y marca el dispositivo activo según `MotorAudio::salida().id`. Si el preferido desaparece, la reapertura elige otro y refresca la lista.

### 2.1 Medir el nivel de la fuente (vúmetro)

- Para que el volumen de la app no altere la medida, el envoltorio va **dentro** de lo que se pasa a `Player::append`: rodio aplica `set_volume` con un `amplify` **posterior** en la cadena.
- Implementa `Source` delegando `current_span_len`, `channels`, `sample_rate` y `total_duration`, y **reenvía `try_seek`** (`rodio::source::SeekError`): el método por defecto devuelve `NotSupported` y rompería `Player::try_seek`.
- En `Iterator::next` se acumulan las muestras por bloques (p. ej. 512) y se publica una envolvente RMS en un `Arc<AtomicU32>` (`f32::to_bits`, `Ordering::Relaxed`). El ataque rápido y la caída lenta viven en el bloque, así la UI puede leer el nivel en cada frame sin tocar el hilo de audio.
- **Onda de la barra:** el mismo bloque publica dos picos con signo (la muestra dominante `max |muestra|` de cada banda, conservando su signo) en `HistorialOnda`, un anillo de `BLOQUES_ONDA` (48) pares de `AtomicU32` (graves y agudos) con índice `AtomicUsize` (`store` Release tras escribir ambos; lectura Acquire en `MotorAudio::onda() -> OndaBarra`, que devuelve los últimos bloques en orden cronológico con ceros delante), y la energía actual de `BANDAS_ONDA` (16) bandas logarítmicas (`50`–`10000` Hz) en sendos `AtomicU32`. Para las bandas `MedidorNivel` guarda solo el canal 0 en un historial circular de `MUESTRAS_FFT` (1024) y al cerrar cada bloque aplica ventana de Hann y una FFT radix-2 propia (`bandas_espectro`, sin reservas), tomando el mayor de los bins de cada banda y convirtiéndolo a dB con realce de agudos (`1 + b * 0.28`). Cada banda se normaliza con su propio techo móvil que cae `TOPE_BANDAS_CAIDA_DB` por bloque (y un 20 % del techo más fuerte), rango `BANDAS_SPAN_DB` y piso `BANDAS_FAINT_DB`, y se suaviza por bloque con `BANDAS_ATAQUE` / `BANDAS_CAIDA` (equivalente al ataque rápido y descenso suave de smooth.exe a 30 Hz). La separación es un paso bajo de un polo por muestra con corte `CORTE_GRAVES_HZ` (180 Hz): lo filtrado da la banda de graves y `muestra - filtrado` la de agudos, así cada hilo tiene su propia dinámica y el signo le permite cruzar el centro y al otro hilo. Sin locks ni reservas en el hilo de audio; la transformada solo corre una vez por bloque (~12 ms). `cargar`, `detener` y `buscar` limpian el anillo para no arrastrar la onda anterior (pausar no lo limpia: la UI conserva la última lectura y la pliega con su envolvente); el nivel se mide antes del volumen, así que el monitor sigue a la canción aunque el volumen esté a 0. La UI lo lee a 30 fps desde el reloj de reproducción y suaviza cada banda con la ventana de `onda.rs`.
- `Sample` es un alias de `Float` (`f32` por defecto) y `ChannelCount` / `SampleRate` son `NonZero<u16>` / `NonZero<u32>`.


---

## 3. lofty 0.25.5

```rust
use lofty::file::{AudioFile, TaggedFileExt}; // .properties(), .primary_tag()
use lofty::tag::ItemKey;

let archivo = lofty::read_from_path(ruta)?;      // -> TaggedFile
let propiedades = archivo.properties();
let duracion = propiedades.duration();           // -> Duration
let bitrate = propiedades.audio_bitrate()        // -> Option<u32> en kbps
    .or_else(|| propiedades.overall_bitrate());  // -> Option<u32> en kbps
let frecuencia = propiedades.sample_rate();      // -> Option<u32> en Hz

if let Some(tag) = archivo.primary_tag() {
    let titulo = tag.get_string(ItemKey::TrackTitle);
    let artista = tag.get_string(ItemKey::TrackArtist);
    let album = tag.get_string(ItemKey::AlbumTitle);
    let album_artista = tag.get_string(ItemKey::AlbumArtist);
    let numero = tag.get_string(ItemKey::TrackNumber); // String -> parse

    for imagen in tag.pictures() {                 // -> &[Picture]
        let bytes = imagen.data();                 // -> &[u8]
        let mime = imagen.mime_type();             // -> Option<&MimeType>
        let ext = mime.and_then(|m| m.ext());      // -> Option<&str> ("jpg","png",...)
    }
}
```

- `lofty::read_from_path` devuelve `Result<TaggedFile, FileParseError>`.
- `primary_tag()` requiere el trait `TaggedFileExt`; `properties()` requiere `AudioFile`.
- `FileProperties`: `duration()` (`Duration`), `audio_bitrate()` y `overall_bitrate()` (`Option<u32>` en kbps), `sample_rate()` (`Option<u32>` en Hz), `bit_depth()` (`Option<u8>`) y `channels()` (`Option<u8>`). La profundidad de bits y los canales se leen bajo demanda en `metadata::leer_propiedades_audio` al abrir la info de la pista, sin añadirlos al índice persistido.
- `ItemKey` útil: `TrackTitle`, `TrackArtist`, `AlbumTitle`, `AlbumArtist`, `TrackNumber`, `DiscNumber`.
- Letras: según el formato viven en claves distintas. Vorbis (`LYRICS`) y MP4 (`©lyr`) usan `ItemKey::Lyrics`; ID3v2 (`USLT`) y APE (`UNSYNCEDLYRICS`) usan `ItemKey::UnsyncLyrics`. Para detectarlas hay que probar ambas, como hace `metadata::letra_en_tag`. Son textos largos: el índice solo guarda el booleano `Pista::tiene_letra` y el texto se lee bajo demanda con `metadata::leer_letra`.
- Géneros: `ItemKey::Genre` (`GENRE`/`TCON`). Pueden venir en varias entradas (Vorbis, ID3v2.4) o separados por `;` o por el nulo de ID3 en una sola: `metadata::generos_en_tag` usa `tag.get_strings(ItemKey::Genre)` y parte por `;`/`\0` sin repetir (no por `/`: `R&B/Soul` es un género). Se guardan en `Pista::generos` (los muestra la info técnica) y `Album::generos` (unión de sus pistas, para la cabecera del álbum).
- **`Tag::insert_text` reemplaza las entradas de la misma clave** (`retain` + push): para varias entradas de un mismo `ItemKey` hay que usar `Tag::push(TagItem::new(clave, ItemValue::Text(..)))`. Afecta a construir tags de prueba con varios géneros.
- `Picture::data()` y `Picture::mime_type()` son los accesores públicos; `MimeType::ext()` da la extensión (`jpg`, `png`, `tif`, `bmp`, `gif`).
- Escritura de tags (`metadata::escribir_metadatos`):
  ```rust
  use lofty::config::WriteOptions;
  use lofty::file::{AudioFile, TaggedFileExt};
  use lofty::tag::{ItemKey, Tag};

  let mut archivo = lofty::read_from_path(ruta)?;
  let tipo = archivo.primary_tag_type();
  if archivo.primary_tag_mut().is_none() {
      archivo.insert_tag(Tag::new(tipo));
  }
  let tag = archivo.primary_tag_mut().unwrap();
  tag.insert_text(ItemKey::TrackTitle, "Título".into());
  tag.remove_key(ItemKey::Year);
  archivo.save_to_path(ruta, WriteOptions::default())?;
  ```
  `insert_tag` es de `TaggedFileExt`; `save_to_path` es de `AudioFile`. Ojo: **no crea el destino**; lo abre con `OpenOptions::read(true).write(true)` y reescribe en sitio. Por eso `metadata::escribir_metadatos` copia el original a `<ruta>.tmp`, guarda los tags ahí y renombra al final: así el original no se trunca si el proceso muere a mitad. Un campo vacío se escribe como `Tag::remove_key` para que `leer_pista` use su respaldo.
- `metadata::escribir_metadatos_album(ruta, &MetadatosAlbum { .. })` reescribe solo los datos compartidos del álbum (álbum, artista del álbum, géneros y año) y deja intactos el título y el número de pista. `artista: None` mantiene el `TrackArtist` de cada archivo: un disco con varios artistas no debe aplanarse al de la primera pista. Los géneros se guardan como un único `Genre` separado por `; ` (varias entradas del mismo `ItemKey` no son válidas en todos los formatos) y `metadata::generos_desde_texto` los vuelve a partir y deduplicar al leer el campo del formulario.
- `metadata::escribir_metadatos_fusion(ruta, &MetadatosFusion { album, album_artista, caratula })` reescribe `AlbumTitle` y `AlbumArtist` (vacío = `remove_key`) y, si `caratula` es `Some(CaratulaIncrustada { bytes, mime })`, sustituye la primera imagen incrustada por esa sin recomprimirla. Conserva título, número de pista, `TrackArtist`, año y géneros. Es la escritura de «Fusionar…» (`ui/edicion.rs` + `fusionar_albumes` en `ui/acciones.rs`): las pistas del álbum origen pasan al destino con la identidad de álbum del destino; `metadata::leer_caratula(&[PathBuf])` recupera la primera imagen incrustada de las rutas indicadas con sus bytes y su MIME tal cual para copiarla entre álbumes; si no hay ninguna devuelve `None`. En la UI, `CaratulaFusion::{Origen, Destino}` elige de qué álbum sale la carátula y se aplica a todas las pistas de ambos; sin elección no se toca ninguna. Si el destino declara `AlbumArtist`, se usa su grafía resuelta; si no lo declara pero su artista es conocido, `metadata::escribir_metadatos_fusion_destino(ruta, Option<&str>, Option<&CaratulaIncrustada>) -> anyhow::Result<bool>` toca las pistas del destino solo cuando `AlbumArtist` o los bytes de la primera imagen difieren, y devuelve si el archivo cambió. Solo si el artista es desconocido se escribe vacío y la agrupación cae al artista mayoritario. Tras escribir, la colección se reconstruye y la vista salta al álbum destino.
- **Pitfall de test:** con un FLAC sintético **sin frames de audio**, una reescritura de lofty 0.25.5 que deja el tag más corto trunca el archivo: `replace_range` recorta a `old_len - replacement_len` cuando el rango de metadatos llega al final del archivo (`util/io.rs`). En archivos reales el audio va después de los tags, así que no ocurre; los tests de escritura usan un archivo por escritura.
- Escritura de la carátula (`metadata::escribir_caratula`, privada; la usan `escribir_metadatos` y `escribir_metadatos_album` a través de `CambioCaratula`):
  ```rust
  use lofty::picture::{MimeType, Picture, PictureType};

  let imagen = Picture::unchecked(bytes_jpeg)         // Vec<u8>, sin verificar firma
      .pic_type(PictureType::CoverFront)
      .mime_type(MimeType::Jpeg)
      .build();
  if tag.pictures().is_empty() {
      tag.push_picture(imagen);                       // -> Tag
  } else {
      tag.set_picture(0, imagen);                     // sustituye la primera
  }
  ```
  `Tag::pictures()` es la fuente de `Pista::caratula` (`metadata::guardar_caratula` toma la primera). **Quitar** no puede ser `set_picture(0, ..)` ni un solo `remove_picture_type`: si quedara otra imagen, la app pintaría esa. `metadata` vacía la lista con `while !tag.pictures().is_empty() { tag.remove_picture(0); }`. `remove_picture(i)` hace *panic* fuera de rango: siempre con la lista comprobada.
- `CambioCaratula::{SinCambios, Poner(Vec<u8>), Quitar}` es el campo `caratula` de `MetadatosEditados` y `MetadatosAlbum`: tres estados porque «no tocar» y «quitar» serían los dos `None` de un `Option`. `metadata::cambio_caratula(Option<Option<PathBuf>>)` lee el borrador del modal y lo convierte (mismo mapeo que devuelve `CaratulaEditor::cambio`).
- La imagen que elige el usuario se normaliza en `metadata::preparar_caratula(&Path) -> Result<PathBuf, ErrorCaratula>` (hilo de fondo, junto al selector): `ImageReader::open(..).with_guessed_format()?.into_dimensions()` para **rechazar antes de decodificar** si algún lado supera `LADO_ENTRADA_MAX` (2000 px); después `decode()`, `crop_imm` centrado al cuadrado, `resize` a `LADO_CARATULA_GUARDADA` (1000 px, solo si era mayor) y `JpegEncoder::new_with_quality(.., 85)`. El JPEG resultante se deja en caché (`caratulas/borradores/<hash>.jpg`): la ruta cambia con el contenido, así el `CacheCaratulas` (que indexa por ruta) nunca sirve una textura vieja. `metadata::descartar_borrador` lo borra al cerrar el modal sin guardar; quitar la carátula en el borrador no lo borra, se conserva hasta cerrarlo para poder restablecerla (`CaratulaEditor::alternar_quitar`).

### 3.1 Papelera de reciclaje (`trash` 5.4)

- `trash::delete(ruta)` mueve el archivo a la papelera del sistema y es **bloqueante**: llamarlo dentro de `cx.background_spawn(...)`.
- En Windows usa `IFileOperation` con `FOF_ALLOWUNDO | FOF_WANTNUKEWARNING` y devuelve `Err` cuando ese volumen no ofrece papelera (red, extraíble, cuota o papelera deshabilitada). No se debe asumir que el archivo se podrá restaurar.
- **Feature obligatoria**: `coinit_multithreaded` en lugar de la default `coinit_apartmentthreaded`. El hilo de UI de GPUI ya inicializa COM en modo `COINIT_MULTITHREADED`; si `trash` pide STA en ese hilo, `CoInitializeEx` devuelve `RPC_E_CHANGED_MODE` (0x80010106) y la crate entra en pánico. Declararla con `default-features = false` y las features `coinit_multithreaded`, `freedesktop` y `jiff`. Aun así, la llamada va dentro de `catch_unwind` para caer en el diálogo de borrado permanente en vez de tumbar la app.
- Con `Ok`, la ruta original deja de existir: hay que quitarla de favoritos, cola y colección. Si el usuario la recupera desde la papelera, no reaparece hasta reescanear la carpeta.


---

## 4. Colores por carátula (Material 3) y paletas

GPUI no tiñe un subárbol con un tema global: cada componente recibe los colores
de la paleta activa (`PaletaAlbum` / `tema`) como argumentos de estilo. Lo que
no recibe paleta usa los tokens de `comps::tokens` o del tema activo.

- **Colores de la paleta**: `PaletaAlbum::hover()` mezcla `panel_alt` con un
  16 % de `acento` y devuelve un RGB opaco; lo usan el sidebar, las acciones de
  la barra de título, la X de los modales, `BotonPixelado::fondo_hover` y el
  bloque de portada + título. `PaletaAlbum::hover_fila()` (10 % del acento) se
  usa en el hover/selección de filas y en el cursor de letras.
  `PaletaAlbum::texto_numero()` mezcla `texto_tenue` con un 45 % de `acento`
  (RGB opaco) y lo usan los números de pista de todas las listas, con la paleta
  de su contexto.
- **Botones y controles**: `BotonPixelado::paleta(PaletaAlbum)` y
  `BotonRetro` reciben la paleta de la vista; el contorno/relleno y la pulsación
  salen de `comps::controles` (sin el tema visual de `gpui-component`).
  `BotonPixelado::redondo(bool)` anima la cara rellena entre la silueta
  pixelada cuadrada (`false`, icono pausa) y el círculo (`true`, icono play o
  aleatorio) en 260 ms (`ease_out_quint`, respeta `reduce_motion`). La esquina
  se interpola punto a punto entre la escalera de píxeles y el cuarto de círculo
  (`pintura::puntos_forma_boton` / `pintar_forma_boton`), sin sombra
  desplazada (la cara llena exactamente el cuadrado o el círculo del botón,
  mismo alto que ancho), con brillo superior curvo (`pintar_brillo_redondeado`)
  y anillo de foco (`pintar_contorno_forma`) siguiendo la misma forma. Lo usan
  los botones play/pausa/aleatorio de barra, inmersiva y mini.
  `Deslizador` acepta `.relleno(..)`, `.carril_paleta(..)` y
  `.resalte_foco(..)`; el thumb se pinta en el acento con `comps::pintura`.
- **Crates**: se usan las sub-crates `mcu-dynamiccolor`, `mcu-hct`, `mcu-quantize`,
  `mcu-scheme` y `mcu-score` en vez del facade `mcu-material-color`, porque el
  facade arrastra `ratatui` y `crossterm` sin ser opcionales.
- **Flujo** de `src/paleta_album.rs`:
  `QuantizerCelebi::quantize(pixeles, 128)` → `Score::score_options(&conteo,
  …with_fallback_color(centinela))` (primer dominante) → `Hct::from_int(semilla)` →
  dos esquemas (oscuro y claro). `Score` descarta los colores con croma < 5 o
  proporción ≤ 1 % y, si no queda ninguno (portadas en blanco y negro), devuelve su
  azul de respaldo `0xFF4285F4`: por eso se le pasa un centinela propio
  (`SIN_SEMILLA`) y, cuando aparece, `desde_pixeles` devuelve `None`: la vista cae en
  `PaletaAlbum::del_tema()` (el verde de la app según la apariencia), nunca en azul.
  La variante depende del croma de la semilla: `< 8` o `> 44` → `Variant::Fidelity`
  (hereda el croma real); el rango intermedio → `Variant::TonalSpot` (acento a
  croma 36). Ambas usan la especificación 2021 (`spec_version: None`). En el
  oscuro los fondos son `primary_palette.tone(12/18/24/34)`; en el claro, tonos
  altos (`98/94/90/80`). Textos y acentos salen de
  `MaterialDynamicColors::{on_surface_for, on_surface_variant_for, primary_for,
  on_primary_for}`. Todo llega como ARGB: enmascarar con `& 0x00FF_FFFF` antes de
  pasarlo a `rgb()`.
- **Apariencia activa**: `PaletasCaratula` guarda las dos variantes y `segun_tema()`
  elige con `tema::oscuro_activo()`. Cambiar entre tema claro y oscuro (incluido
  `Sistema`) no vuelve a decodificar la carátula.
- **`Raiz::paleta_interfaz`**: aplica la prioridad de `AGENTS.md §Reglas de
  color`. Implementación: `PaletaAlbum::del_tema_con_superficies` da panel,
  panel alternativo, acento, sobre-acento y borde de la pista con fondo y textos
  del tema; es la base de la barra y la casetera. `Raiz::paleta_modal` usa
  `paleta_pantalla` si `estado_pantalla != Cerrada` y `paleta_interfaz` si no;
  `paleta_reproduccion` devuelve `paleta_interfaz()` sin pista y
  `PaletaAlbum::del_tema()` con pista sin paleta. El texto sobre acento usa
  `paleta.sobre_acento` (el `on_primary` de Material), no `tema::fondo()`.
  `comps::tokens::mezclar_hsla` interpola colores en RGB (no en HSL) y lo usan
  los fundidos y el latido de los carretes.
- **Fondos**: el fondo sólido de la inmersiva y de los detalles usa
  `paleta.fondo` cuando su área está teñida (`usa_colores_reproduccion()` /
  `usa_colores_album()`); sin ella, `tema::fondo()` y el separador de la cabecera
  del álbum vuelve a `tema::borde()`. Con `fondos_color` apagado, la mini
  conserva la carátula de fondo y su marco/carril usa `tema::panel()`, y en la
  inmersiva las sombras de letras y el botón flotante usan el fondo del tema y no
  se anima `TransicionFondo`.
- **Ajustes de color**: la política (niveles, interruptores y migración) está en
  `AGENTS.md §Reglas de color`. Detalles internos: `Ajustes::modo_colores()`
  deriva el nivel de los cuatro interruptores;
  `Ajustes::usa_colores_{interfaz,reproduccion,album}()` y
  `Ajustes::usa_fondos_color()` devuelven su interruptor sin dependencias.
  `EstadoAjustes` conserva el nivel derivado al abrir hasta reabrir el modal. El
  campo `colores` de un config anterior se lee solo para migrar
  (`Ajustes::nivel_legado`, `skip_serializing`) y no se vuelve a escribir. Las
  cuatro tarjetas de área viven en un contenedor con `overflow_hidden` cuyo alto
  anima entre 0 y `ALTO_TARJETAS` (200 ms, `ease_out_quint`); la generación solo
  cambia al entrar o salir de `Personalizado`.
- **Coste**: extraer la paleta decodifica la imagen, así que se hace en
  `cx.background_spawn` desde `cx.spawn(...)` y se cachea por ruta en
  `Raiz::paletas_album`, con `paletas_pendientes` para no lanzar dos trabajos
  para la misma carátula. Mientras no hay paleta se devuelve
  `PaletaAlbum::del_tema()`.
- **Barra inferior**: mantiene el fondo de vidrio del tema (Mica/Acrílico) y solo
  recibe el acento de la paleta en transporte, indicador, X y sliders. Los textos
  siguen usando `tema::texto_tenue()` para conservar legibilidad sobre el acrílico;
  teñirlos con `PaletaAlbum::texto` fallaría en tema claro.

---

## 5. Notas de implementación de Retroly

Decisiones propias del proyecto que no dependen de una crate concreta. La
política (qué debe pasar) está en `AGENTS.md`; aquí queda el detalle técnico.

### 5.1 Proceso y ventana

- **Instancia única** (`utils/instancia.rs`): mutex con nombre en Windows y
  socket Unix en `$XDG_RUNTIME_DIR` en Linux. Si ya existe una instancia, esta
  apertura delega el primer plano y le avisa por el pipe/socket (con las rutas, si
  las hay; un mensaje vacío significa «enfoca la ventana»); después termina. El
  shell GPUI (`ui/escritorio.rs`) decide qué ventana traer al frente (mini o
  principal) y la restaura si está minimizada; `utils/ventana.rs` expone
  `mostrar_ventana`/`ocultar_ventana`. En Windows `mostrar_ventana` mueve la
  ventana al escritorio virtual actual con `IVirtualDesktopManager` si estaba en
  otro. En Linux `ocultar_ventana` desmapea el XID (`unmap_window`) y
  `mostrar_ventana` lo mapea de nuevo, le da foco de entrada y envía
  `_NET_ACTIVE_WINDOW`; GPUI 0.3 no expone hide/show y su `minimize_window` (vía
  `WM_CHANGE_STATE`) no lo soporta WSLg. `ventana_pantalla`/`mini_pantalla`
  guardan el monitor de RandR real (`x11:<nombre>`), no el UUID cero de GPUI.
  `WindowOptions::show: false` tampoco se respeta en X11: con archivos en `argv`
  la principal se desmapea explícitamente al crearse.
- **Reenvío de archivos** (named pipe `\\.\pipe\Retroly-Abrir`): las rutas se
  codifican con `OsStr::as_encoded_bytes()` y se separan con NUL (byte inválido
  en rutas de ambos SO), sin `to_string_lossy`; así sobreviven nombres no UTF-8
  y saltos de línea. La segunda
  instancia conecta con `CreateFileW` y escribe las rutas separadas por NUL
  (o nada, si solo pide enfocar); la primera escucha en un hilo
  (`CreateNamedPipeW` + `ConnectNamedPipe` + `ReadFile`), separa por NUL y
  entrega `Vec<PathBuf>` por un `mpsc::channel` que la UI sondea. El
  cliente reintenta durante ~2 s mientras el servidor crea el pipe. Las funciones
  van como FFI cruda en `instancia.rs`, no con la feature `Win32_System_Pipes`:
  `CreateNamedPipeW` exigiría además `Win32_Security` y `ConnectNamedPipe`
  `Win32_System_IO`, features que no aportan nada al resto del proyecto.
- **Ventana principal oculta**: `WindowOptions::show` (campo, `true` por defecto)
  se pone en `false` cuando `main.rs` recibe archivos por `argv`. La ventana existe
  igual —el `Raiz` se crea y arranca el motor y la cola temporal—, solo no se
  muestra; `window.defer` abre la mini encima cuando la principal ya existe. Las
  rutas pendientes se consumen en `iniciar_carga`.
- **Asociaciones de archivo** (`utils/asociaciones.rs`): todo en
  `HKCU\Software\Classes` (sin administrador). Se escribe el ProgID
  `Retroly.ArchivoAudio` (descripción, `FriendlyTypeName`, `DefaultIcon`
  `"<exe>",2`, verbos `open` y `play` con `"<exe>" "%1"`), `OpenWithProgids` en
  `.flac`/`.wav`/`.mp3`/`.m4a`/`.aac`, `Applications\Retroly.exe`
  (`FriendlyAppName`, `DefaultIcon`, `SupportedTypes`, `MultiSelectModel =
  Player`) y `Capabilities` + `RegisteredApplications` para la pantalla de
  aplicaciones predeterminadas. `registrar` compara cada valor antes de
  escribirlo y solo llama a `SHChangeNotify(SHCNE_ASSOCCHANGED)` si algo cambió
  (si no, el Explorador refresca todos los iconos en cada arranque). Se
  re-registra al arrancar (tolera un exe movido) y `Resetear` elimina las claves. Si el exe está empaquetado
  (MSIX, `GetCurrentPackageFullName`), no se toca el registro: manda el
  manifiesto. Windows no permite fijar la app como predeterminada en silencio
  (`UserChoice` lleva un hash por usuario); «Establecer» abre
  `ms-settings:defaultapps` (con filtro `?registeredAppUser=` en Win11 22H2+, y
  cae al URI genérico si falla) en un hilo aparte: `ShellExecuteW` bombea
  mensajes y reentraría la UI con `App` prestado (doble pánico de
  `RefCell`), igual que `utils/enlace.rs`. En Linux `abrir_predeterminadas`
  también lanza `xdg-mime` en un hilo aparte para no congelar la UI.
  `MultiSelectModel = Player` (no `Document`) hace
  que Explorer entregue todos los archivos seleccionados en **un** proceso: con
  `Document` lanzaría uno por archivo y la cola temporal se quedaría solo con el
  último. Requiere las features de `windows` `Win32_System_Registry`,
  `Win32_Security` (obligatoria para `RegCreateKeyExW`) y
  `Win32_Storage_Packaging_Appx`.
- **Icono del tipo de archivo**: `build.rs` combina `recursos/doctipo/*.ico` en
  `RetrolyArchivo.ico` y lo incrusta con `set_icon_with_id(..., "2")`; el icono de
  la app sigue en el grupo 1 (`set_icon`, ID 1). `DefaultIcon` apunta a
  `"<exe>",2`.
- **Probar las asociaciones**: el Explorador cachea iconos; `SHChangeNotify`
  basta en producción, pero para ver el cambio al instante durante las pruebas se
  puede ejecutar `ie4uinit.exe -show`. Multiselección: seleccionar varios audios y
  «Abrir con» debe meterlos en una sola cola temporal.
- **Consola**: `windows_subsystem = "windows"` en release; en debug se conserva
  para ver logs y pánicos.
- **Diagnóstico** (`utils/diagnostico.rs`): escribe `Retroly.log` (se reinicia al
  superar 64 KB en cada `anotar`, no solo al fijar la ruta) con privilegios del
  token, rutas resueltas, prueba de escritura
  en datos/caché/TEMP/`.exe` y pánicos. Si la caché no es escribible, cae a
  `%TEMP%`.
- **Firma opcional**: `scripts\win.ps1 -Modo local -Firma firmar` compila y firma
  `target\release\Retroly.exe` con un certificado autofirmado. El `.ps1` debe
  seguir en UTF-8 **con BOM** (PowerShell 5.1 lo leería como ANSI y rompería los
  acentos). Válida en este equipo, no ante SmartScreen; hay que repetirla tras
  cada build porque el linker reescribe el `.exe`.
- **Reseteo total**: se deja la marca `Retroly.reset` y el borrado corre al
  arrancar el proceso nuevo, cuando ya no hay archivos en uso (Windows no borra
  carpetas con archivos abiertos). `aplicar_reseteo()` devuelve `true` si borró
  algo: en ese caso `main.rs` no migra datos heredados (ni siquiera si alguna carpeta
  antigua no se pudo eliminar). Ver `persistencia::pedir_reseteo` /
  `aplicar_reseteo`.
- **Diálogos modales del sistema** (`utils/carpeta.rs`, `utils/seleccionar.rs`,
  `utils/guardar.rs`): usan los diálogos COM modernos de Explorer
  (`IFileOpenDialog` con `FOS_PICKFOLDERS` para carpetas, `IFileOpenDialog` con
  filtro `*.m3u8` para importar e `IFileSaveDialog` para exportar) y pasan la
  ventana que los invoca como dueña (`Show(Some(hwnd))`). Así Windows los monta
  sobre la app —aunque esté en el monitor secundario— y deshabilita la ventana
  mientras están abiertos. El diálogo se crea en un hilo propio con
  `CoInitializeEx(COINIT_APARTMENTTHREADED)` y se une al cerrarse: `IFileDialog`
  necesita bomba de mensajes y apartamento STA. El dueño lo aporta
  `Raiz::dueno_dialogos()` (mini si está abierta o ventana principal) desde
  identificadores nativos cacheados al crear cada ventana: leerlos con
  `AnyWindowHandle::update` desde un handler de la propia ventana falla porque
  GPUI la saca de `cx.windows` durante el update, y el diálogo quedaba sin
  dueño. `Raiz` evita abrir dos selectores a la vez. El filtro usa
  `IFileDialog::SetFileTypes`, que exige la feature `Win32_UI_Shell_Common`
  (no añade paquetes); `utils/dialogo::aplicar_filtro_m3u8` traduce el catálogo
  `SistemaFiltroM3u8` (`Nombre|Patrón|…`) a `COMDLG_FILTERSPEC`.
- **Diálogos modales en Linux**: `zenity` recibe `--modal` y, cuando hay XID,
  `kdialog` recibe `--attach <xid>`. `ventana::identificador_nativo` obtiene el
  XID X11 con `raw-window-handle` (`Xcb`/`Xlib`) y `utils::ventana::habilitar_ventana`
  captura botones y teclas con XInput2 mientras el selector está abierto; los
  selectores envuelven su apertura en `BloqueoVentanaDialogo` (RAII). En Windows
  el mismo bloqueo usa `EnableWindow` vía FFI de `user32` (la feature de
  `windows` no incluye `EnableWindow` en el módulo usado). Queda pendiente
  verificar Linux en un entorno real (`//NoRevisadoLinux`).
- **Requieren zenity o kdialog instalados:** en Linux el selector de carpetas
  (`utils/carpeta.rs`), el de listas (`utils/seleccionar.rs`) y el de guardado
  (`utils/guardar.rs`) lanzan `zenity` y, si no está, `kdialog`. En una Ubuntu de
  WSLg no vienen de serie: sin ninguno de los dos el diálogo no se abre y solo
  queda una nota en `Retroly.log` (`instala uno de los dos`); la app no muestra
  error en la interfaz. Instala `zenity` (y `xdg-utils` para «Abrir en la
  carpeta») con `sudo apt install -y zenity xdg-utils`.
- **Selector de playlists** (`utils/seleccionar.rs`): importa una o varias listas
  (`FOS_ALLOWMULTISELECT` cuando se importan varias) filtrando `*.m3u8`. En Linux
  usa `zenity --file-selection --multiple --separator=|` (una sola ruta si se
  importa a una lista) con `kdialog --getopenfilename --multiple
  --separate-output` como respaldo; un programa ausente devuelve `None` para
  probar el siguiente y una cancelación devuelve una lista vacía.
- **Selector de guardado** (`utils/guardar.rs`): `IFileSaveDialog` con
  `FOS_OVERWRITEPROMPT`, extensión por defecto `m3u8` y nombre sugerido; en Linux
  `zenity --file-selection --save --confirm-overwrite` con
  `kdialog --getsavefilename` como respaldo.
- **Formato M3U8 compartido**: `coleccion::favoritos::exportar_m3u8` y
  `exportar_rutas_m3u8` escriben `#EXTM3U` (+ `#EXTINF` en la primera) con
  rutas absolutas mediante un temporal junto al destino y renombrado atómico;
  fallan si una ruta no es UTF-8 en vez de corromperla. `leer_m3u8` acepta
  absolutas o relativas al propio archivo, decodifica UTF-8 (con o sin BOM) o
  UTF-16 con BOM y devuelve error si el texto no es válido; ignora líneas con
  `://`, normaliza `.`/`..` sin tocar disco (`normalizar_lexica`) y solo
  conserva audio soportado (`escaner::es_audio`), así una lista con basura o
  rutas ajenas no engorda favoritos ni listas. `clave_ruta` aplica la misma
  normalización léxica (más `\`→`/` y minúsculas en Windows) y se usa en
  deduplicación y búsquedas; en listas, cada archivo se vuelca en la lista con
  su nombre (se fusiona si ya existe). El índice de pistas
  (`Raiz::pista_por_ruta_ref`) es un `HashMap` por clave normalizada,
  invalidado con la revisión de colección.
- **Abrir en la carpeta** (`utils/carpeta::abrir_contenedor`): en Windows revela
  el archivo con `SHOpenFolderAndSelectItems` (PIDL por `SHParseDisplayName`,
  `cidl = 0`) en un hilo con `CoInitializeEx(COINIT_APARTMENTTHREADED)`, liberando
  el PIDL con `CoTaskMemFree`. No se usa `explorer /select,` como método
  principal: desde una app MSIX ese truco a veces no revela nada y `spawn` no
  reporta error (queda como respaldo). En Linux: `FileManager1.ShowItems` por
  D-Bus y `xdg-open`/`gio` de respaldo.

### 5.2 Persistencia

- Carpetas: datos en `%APPDATA%\Retroly` y caché en `%LOCALAPPDATA%\Retroly`
  (más la grafía heredada `retroly`). Si datos no es escribible, se lee la copia
  válida más reciente de la caché.
- **Linux**: todo vive en una sola carpeta, `$XDG_DATA_HOME/Retroly`
  (`~/.local/share/Retroly` por defecto). Se puede cambiar con `RETROLY_DATOS` o
  con una carpeta `datos/` junto al ejecutable (modo portable). Dentro conviven
  `config.json`, `sesion.json`, `listas.json`, `favoritos.m3u8`,
  `favoritos_albumes.json`, `letras.json`, `coleccion.json`, `caratulas/`,
  `letras/` y `Retroly.log`. `limpiar_cache()`
  solo borra índice, carátulas, caché de letras y `.tmp` huérfanos en ambos
  sistemas (también en Windows, donde la caché puede compartir carpeta con los
  datos de respaldo). «Resetear»
  deja `Retroly.reset` junto a la carpeta y el siguiente arranque borra la carpeta
  única y las heredadas, retira las asociaciones del escritorio y vuelve a
  registrarlas con los ajustes por defecto. Al arrancar se migran una sola vez los
  datos de `~/.config/Retroly` y `~/.cache/Retroly`.
- Archivos: `config.json` (`Ajustes`), `sesion.json` (`Sesion`), `listas.json`,
  `favoritos.m3u8`, `favoritos_albumes.json`, `letras.json` (pines) y
  `coleccion.json` (índice, en caché,
  ≈1 MB). La caché de letras vive en `<caché>/letras/` (resultados y negativos;
  §5.4).
- Todas las escrituras pasan por `utils/persistencia.rs`: atómicas y agrupadas
  (≈400 ms; `Raiz::persistir_ajustes(cx)` marca sucio y programa el volcado,
  `Raiz::volcar_ajustes_ahora()` fuerza el guardado al cerrar, restablecer o
  aceptar la bienvenida) para no escribir en cada frame de un arrastre ni
  reescribir la sesión en cada avance. `guardar_listas` y `guardar_favoritos`
  también agrupan ≈400 ms, pero clonan la instantánea y escriben en
  `background_spawn`; un turno monotónico y un cerrojo por archivo descartan
  instantáneas viejas si otra escritura más reciente espera, y el volcado
  pendiente se hace al cerrar la ventana o antes de reiniciar
  (`Raiz::volcar_datos_ahora`). La sesión sigue guardándose al cambiar
  pista/cola. Los fallos van a `Retroly.log`. El temporal de escritura incluye
  PID y secuencia (`<nombre>.<pid>.<n>.tmp`) para que dos escrituras no choquen.
  Antes de reemplazar un archivo existente se copia la versión anterior a
  `<nombre>.bak` en la misma carpeta. `persistencia::leer_json_validado` prueba
  las copias normales y luego `.bak`; `Ajustes::cargar` usa esa lectura y si
  existe algo ilegible lo aparta como `.bad` (`apartar_corrupto`) en vez de
  sobrescribirlo con valores por defecto. Las rutas de `Ajustes` se serializan
  como texto y, si no son UTF-8, como `\0hex:` (`rutas_json`), sin pérdida en
  Linux ni Windows. `config.json` guarda también la posición y el UUID de pantalla de la ventana
  principal y de la mini (`mini_pantalla`), para reabrirlas en el mismo monitor
  (`bounds_iniciales` y `abrir_mini`/`origen_mini_en_area`). `bounds_iniciales`
  prioriza el monitor guardado sobre el cursor; si el monitor guardado ya no
  existe, usa uno visible (cursor/primario/primero) centrada con tamaño por
  defecto (`datos_restauracion` descarta tamaño y posición guardados).
- Favoritos: `HashSet` de claves normalizadas para consulta O(1) por fila.

### 5.3 Colección y escaneo

- Formatos: `flac`, `wav`, `mp3`, `m4a` y `aac` bajo las carpetas configuradas
  (hasta cinco, sin anidarse al añadirlas desde la UI).
- Carpeta por defecto: `dirs::audio_dir()`; si falta (WSL o contenedores sin
  `user-dirs.dirs`), en Linux cae a `$HOME/Music` en vez de `"."`.
  `Ajustes::normalizar_carpetas()` sustituye un `"."` heredado al cargar y
  conserva las carpetas anidadas guardadas por versiones anteriores; `cargar()`
  no reescribe `config.json` al arrancar.
- Escaneo con `walkdir`; metadatos y carátula con `lofty` (API en §3).
- **Escaneo incremental y turno único**: `HuellaArchivo` guarda tamaño y `mtime`
  en el índice v6. Cambiar la forma de `Coleccion` (p. ej. añadir
  `Pista::generos`) obliga a subir `VERSION_INDICE` (`coleccion/indice.rs`): un
  guardado de otra versión se descarta y la colección se reescanea una vez. Al
  arrancar, `Raiz::iniciar_carga` pinta el índice y solo relee los archivos cuya
  huella cambió; el resto reutiliza su `Pista`. `Reescanear` hace un escaneo
  completo (escape para sistemas con `mtime` grueso) con el mismo recorrido
  incremental forzado a releer todo: conserva las pistas de raíces ausentes y
  subcarpetas ilegibles. Al cambiar carpetas con una colección ya cargada,
  `Raiz::actualizar_carpetas_coleccion` llama a
  `escanear_raices_con_progreso(carpetas, raices_nuevas, previa, huellas,
  progreso)`: recorre solo las raíces añadidas, reutiliza las pistas de las
  raíces conservadas sin releerlas (aunque no se visiten) y descarta las que
  quedan fuera de `carpetas`; después guarda el índice aunque no haya cambios
  para persistir la lista nueva, sin borrar la caché ni detener el audio.
  Si hay raíces nuevas, mientras dura `EstadoCarga::Escaneando` reutiliza el
  progreso en vivo del primer escaneo (`AgrupadorProgresivo::desde_coleccion`
  parte de la colección existente para añadir lotes cada 150 ms) y al terminar
  muestra `AvisoEscaneoTerminado` con `duracion_escaneo`; si solo se quitaron
  carpetas no entra en estado de escaneo ni muestra aviso (el barrido sin
  raíces nuevas solo descarta pistas en memoria). Un aborto restaura `previa`.
  Si no hay colección cargada o hay un escaneo en curso, cae a
  `reiniciar_coleccion_y_escanear`.
  `Raiz::escaneando`, `Raiz::comprobacion_pendiente`,
  `Raiz::tarea_escaneo` y `Raiz::generacion_escaneo` garantizan un solo
  escaneo a la vez: cada carga/reindexado/comprobación incrementa la generación,
  suelta la tarea anterior (cancelándola) y al terminar `terminar_escaneo`
  lanza la comprobación pendiente. La generación invalida también las cargas
  antiguas tras cambiar de carpeta.
  `escanear_incremental` indexa las pistas previas por referencia y clona cada
  una solo al reunir la colección nueva: la anterior sigue visible durante el
  escaneo en segundo plano (`shortcut: compartir con Arc queda pendiente`). La
  comparación de cambios usa `album_artista_tag` en la pista guardada, porque
  `album_artista` ya está resuelto por álbum y un archivo ilegible no debe contar
  como cambio en cada escaneo. Las raíces solapadas se recorren una sola vez.
- **Agrupación y tag crudo**: `Pista::album_artista_tag` conserva el
  `AlbumArtist` tal cual viene del archivo y es lo que usa `agrupar`; el valor
  resuelto sigue en `Pista::album_artista`. Sin el tag crudo, una pista nueva sin
  `AlbumArtist` no se uniría a las pistas reutilizadas del mismo álbum, que ya
  llevan el artista resuelto.
- **Unidad desconectada**: `ResultadoEscaneo::abortado` conserva la colección y
  las huellas anteriores. Si falta una raíz pero otras siguen accesibles, las
  pistas de la raíz ausente se mantienen; nunca se borran por un desmontaje.
  `Ajustes::cargar` ya no descarta carpetas ausentes de `config.json`; la
  bienvenida aparece si ninguna existe ahora, con las guardadas como borrador.
  Solo se omite guardar el índice en un escaneo abortado: una colección
  confirmada vacía sí se escribe para borrar el índice y no dejar fantasmas.
- Si un archivo cambia mientras se lee (copia en curso), no se guarda huella y el
  siguiente escaneo lo relee.
- **Cola tras un escaneo**: `Cola::reconciliar` actualiza los metadatos de las
  pistas que siguen en la colección y retira las que ya no están; si la que suena
  desapareció, `App` detiene el audio. En la cola temporal (archivos externos) el
  criterio es `Path::exists`, porque no están indexados. `reproducir_cola_actual`
  detiene el motor si el archivo no se puede decodificar, para no dejar sonando
  la pista anterior con la nueva en pantalla. `Reescanear` también reconcilia la
  cola. Si falla el respaldo M3U8 previo a `Resetear` o a quitar todas las
  carpetas, no se avanza al diálogo destructivo.
- **Vista de álbum tras un escaneo**: `reemplazar_coleccion` conserva el álbum
  abierto por título y artista (el índice puede cambiar porque los álbumes se
  reordenan). Si eso falla, busca el álbum que comparte más rutas con las pistas
  que se estaban viendo; si no queda ninguna, vuelve a `Vista::Principal` con
  `Ajustes::categoria_inicial`.
- Artista del álbum: si falta `AlbumArtist`, se infiere del `TrackArtist`
  mayoritario consolidando grafías; `Desconocido` va al final del sidebar.
- Carátulas: se cachean dos tamaños (192 px y 480 px) en `ui/caratulas.rs` con
  presupuesto de 16 MB de RGBA decodificado (los tamaños y la calidad del JPEG
  incrustado no cambian); la rejilla virtualizada pide las visibles y muestra el
  icono de curvas si no hay imagen.
- **Inicio**: `ui/categorias/inicio.rs` cachea en `Raiz::cache_inicio` las tres
  selecciones por separado (`ClaveDia`, `ClaveRecientes`, `ClaveFavoritos`):
  `Raiz::dia_local_actual` (actualizado por el reloj con `dia_local`,
  `AAAAMMDD`) + revisión + carpeta para la clave de caché de la diaria;
  revisión + carpeta para recientes; versión + orden/invertir + carpeta para
  favoritos. Mientras `EstadoCarga::Escaneando` la revisión de las tres claves
  es 0 para no reordenar en cada lote; al pasar a `Listo` se recalcula con la
  revisión real. El reloj de `Raiz` compara `dia_local_actual` cada tick y hace
  `cx.notify()` si cambia con Inicio visible, así la diaria se renueva a
  medianoche aunque esté en pausa. La selección diaria usa un PRNG determinista
  cuya semilla es solo día local + carpeta (la revisión solo invalida la caché,
  no rebaraja): baraja álbumes, elige una pista de los individuales primero y
  luego del resto, completa con pistas sobrantes si no llega a 10 y se descarta
  con menos de 5; solo reserva un `Option<usize>` por álbum en vez de una
  matriz de marcas. `Recién añadido` elige las 5 pistas de `agregado` más
  reciente con un top-5 acotado sin ordenar toda la colección; `De mis
  favoritos` toma los favoritos ordenados y filtrados por carpeta. La retícula
  de álbumes favoritos pinta solo filas visibles cuando hay más de 8 filas, no
  hay muelles activos y `inicio_favoritos_top` ya está medido; conserva el
  cursor y la tarjeta bajo el hover. Los títulos
  de sección usan `familia_titulo()` (Dot Matrix), `TEXTO_TITULO` y
  `alto_titulo_h4()`; las secciones de canciones se reparten en dos columnas si
  `ancho_util >= 2 * ANCHO_MIN_COLUMNA_INICIO + ESPACIO_L` y en una si no, sin
  centrar filas. La cabecera de favoritos ocupa el ancho útil con el mismo
  `px(ESPACIO_M)` que las demás y un enlace `InicioVerAlbumes` llama a
  `fijar_categoria(Albumes)`; la retícula de favoritos va alineada a la izquierda
  (columnas calculadas con `ESPACIO_M` menos para no desbordar) y se reacomoda
  al instante al cambiar de columnas. Las tarjetas se emiten siempre en el orden estable de
  `albumes_favoritos` (las ocultas dejan un hueco de tamaño cero y el hueco de
  destino se añade al final) para que arrastrar no remonte ni haga parpadear al
  resto. Los subtítulos `Mis álbumes` y `Canciones favoritas` usan `subtitulo_seccion`
  (Dot Matrix, `TEXTO_L`, color de texto fuerte del tema) alineados con el
  título; `Canciones favoritas`
  (`Clave::InicioCancionesFavoritas`) se pinta dentro de la misma sección Favoritos,
  debajo de la retícula, con `ancho_util`, el botón de sección
  (`InicioFavoritos`) y a su derecha `InicioVerTodo` (`enlace_categoria_inicio`
  hacia Favoritos). Las secciones destacadas (`Selección del día` y
  `Canciones`), con `tarjeta_primera_inicio`, pintan la pista 0 con portada
  `LADO_PORTADA` y título/artista centrados debajo; todas las carátulas de
  Inicio usan `Pista::caratula` (miniatura de 192 px), no `caratula_grande`.
  A la derecha van hasta `floor(LADO_PORTADA / ALTO_FILA_LISTA)` pistas en
  `fila_cancion_inicio` sin duración y el resto debajo con duración;
  `fila_cancion_inicio` lleva `px(ESPACIO_M)` en ambos márgenes también en la
  columna compacta (el `bloque` no añade `gap`), así el resalte de hover queda
  alineado con el contenido como en las filas de abajo. `Recién añadido`
  (`destacada: false`) usa `fila_cancion_inicio` con duración para todas.
  `tarjeta_primera_inicio` no lleva `on_click` en la tarjeta:
  `Raiz::inicio_principal_hover` guarda la tarjeta bajo el puntero y solo
  entonces monta el `on_click` de un botón redondo play/pausa superpuesto a la
  carátula; el botón entra/sale con `with_spring` y
  `MUELLE_HOVER_ACCIONES_ALBUM` (desplazamiento vertical y opacidad), igual que
  las acciones de las tarjetas de álbum. En `fila_cancion_inicio` el título va
  dentro de un `div().flex()` para que la píldora activa se ciña al texto y no
  al ancho de la columna. Cada sección lleva
  `BotonPixelado` redondo mediano con
  play/pausa (`OrigenCola::InicioSeleccionDia`/`InicioRecientes`/
  `InicioFavoritos` para reanudar con `alternar_reproduccion` o rearmar la cola).
  Modo teclado: `AccionInicio` ordena los focos de acción (`Ver álbumes`,
  `Ver todo`, play de Canciones, Selección del día, Recién añadido) en
  `focos_accion_contenido` (6 handles); `construir_paradas_inicio`/
  `paradas_inicio` intercalan cada acción con su zona (`InicioAlbumes`,
  `InicioCanciones`, `InicioSeleccionDia`, `InicioRecientes`) en orden visual y
  `parada_vecina_inicio` cruza paradas; `accion_vecina_inicio` limita
  izquierda/derecha a botones de la misma fila e `indice_bajada_inicio` saca de
  la rejilla en cuanto no hay fila debajo. `mover_foco_inicio` e
  `ir_a_parada_inicio` mueven foco/cursor entre acciones y zonas. Cada
  tarjeta/fila registra su `Bounds` en `bounds_inicio_items` con
  `EstadoCursorInicio`; `desplazar_cursor` usa `desplazamiento_a_visible` sobre
  `handle_inicio`. Los enlaces de categoría son enfocables con anillo
  (`enlace_categoria_inicio`).
  Las tarjetas de favoritos reutilizan `construir_tarjeta_album` con
  `permitir_arrastre: true`. `permite_ordenar` excluye Inicio y
  `permite_filtrar_carpetas` lo habilita en Inicio para el popup de carpetas.
- El índice guardado se pinta al instante y el escaneo incremental corre en
  segundo plano sin desmontar la colección visible (con índice,
  `EstadoCarga::Listo/Vacio` se fija al cargarlo, no al terminar el incremental).
  Si no hay cambios no se reescribe el índice ni se toca la UI.
- **Primer escaneo progresivo**: si no hay índice válido, `iniciar_carga` usa
  `escaner::escanear_incremental_con_progreso` (avisa de cada pista nueva o
  modificada con `&Pista`), que corre en `background_spawn` y envía cada pista
  por un canal `mpsc` a una tarea de primer plano que drena cada 150 ms
  (`MS_LOTE_ESCANEO`), acumula con `escaner::AgrupadorProgresivo` (solo rehace
  los álbumes tocados, conserva el orden de aparición de álbumes y actualiza
  artistas en el sitio) y llama `Raiz::actualizar_coleccion_progresiva`
  (incrementa `revision_coleccion`, muta `coleccion` y `canciones` en orden de
  escaneo, sin tocar cola/sesión ni restaurar). `Fin` llega por el mismo canal y
  aplica el resultado normal (`reemplazar_coleccion`, reconciliación, guardado
  del índice); un escaneo abortado restaura la colección previa y los eventos de
  una generación vieja se descartan. Mientras
  `estado == Escaneando`: `categoria_visible` oculta Artistas/Favoritos del
  sidebar y de `handles_seccion(Sidebar)`, el sidebar oculta recuentos,
  `permite_ordenar` es `false` (botón, popup, atajo y foco), Álbumes y
  Canciones muestran `texto_escaneo()` (clave `comun.escaneando_progreso` con
  `plural` de álbumes y pistas) cuando están vacíos y se llenan en vivo, y
  `render_avisos` añade la píldora `AvisoEscaneo` con el contador cuando ya
  hay pistas. `indices_visibles`/`canciones_visibles` no ordenan durante el
  escaneo. Al terminar se reordena todo y vuelven las categorías, recuentos y
  «Ordenar». Al terminar el escaneo en vivo se muestra el aviso
  `AvisoEscaneoTerminado` con `utils::formatear::duracion_escaneo` (`42s` o
  `1min 40s`, redondeado y mínimo 1 s; `mostrar_aviso`). El álbum aparece con su primera pista y se completa con las
  siguientes; las vistas de álbum abiertas mantienen su índice porque solo se
  añade al final.
- `Ajustes::detectar_cambios` (activo por defecto) crea o destruye el observador.
  Al activarlo se lanza una comprobación inmediata; al desactivarlo se sueltan el
  watcher y sus tareas y el índice se queda como está hasta un `Reescanear` o un
  cambio de carpeta.
- **Detección en vivo (`utils/observador.rs`)**: `notify` 8 vigila las carpetas
  con `RecursiveMode::Recursive`. El callback solo envía «algo cambió»; un hilo
  propio agrupa los eventos y, tras 2,2 s de silencio, avisa a la UI. El shell
  sondea ese aviso cada 250 ms y lanza un escaneo
  incremental, con un solo escaneo a la vez y `comprobacion_pendiente` para los
  avisos que llegan durante uno. Los refrescos automáticos no muestran el aviso
  flotante hasta que pasan 500 ms.
  - **Eventos `Access` filtrados**: en Linux `notify` emite `Access(Open)` al
    abrir un archivo. El escaneo abre los archivos al leer tags y el reproductor
    al sonar; reaccionar provocaría escaneos en cadena. Se ignoran las aperturas y
    los accesos de lectura; se conserva `Access(Close(Write))` como red de
    seguridad para escrituras que no emitan `Modify`.
- **Respaldo del watcher**: en Linux se lee `/proc/mounts`; si la carpeta vive en
  `9p`, `drvfs`, `virtiofs`, `cifs`, `smb3`, `nfs` o un FUSE remoto (WSL sobre
  `/mnt/c`, unidades de red), o si el watcher falla, se añade un sondeo cada 30 s
  con el mismo escaneo incremental. En Windows las rutas UNC activan el sondeo.
  El sondeo corre siempre pero solo escanea si el observador está degradado; un
  error de `notify` en marcha (p. ej. desbordamiento de búfer) activa el sondeo
  aunque el watcher se creara bien. Además, al recuperar el foco de una ventana
  se comprueba como mucho una vez cada 30 s.
- **Arc**: la colección y las huellas del shell son `Arc`; el escaneo y el
  guardado del índice comparten el estado sin clonar la colección en el hilo de UI.

### 5.4 Letras: red, caché y pines

- **Dependencia**: `ureq = { version = "3.5", features = ["json"] }`. Las
  features por defecto traen `rustls` (proveedor `ring`) y `gzip`; `json`
  habilita `read_json`. No se activan `platform-verifier` ni `native-tls`. El
  árbol no arrastra `aws-lc`; `webpki-roots` añade la licencia
  `CDLA-Permissive-2.0` a `about.toml`.
- **Agente**: `Agent::config_builder()` con `user_agent("Retroly/<versión>")` y
  `timeout_global(8 s)`. Es bloqueante; las llamadas van dentro de
  `cx.background_spawn`. Los fallos no se reintentan en bucle.
- **Endpoints**: `GET /api/search` con `track_name`, `artist_name`, `album_name`
  (o `q` para el texto libre del modal); `GET /api/get` como respaldo con
  `track_name`, `artist_name`, `album_name` y `duration` en segundos;
  `GET /api/get/{id}` para recuperar un pin que ya no aparezca en la búsqueda. Un
  404 de `/api/get` se trata como «sin resultado», no como fallo de red.
- **Normalización**: los campos llegan en `camelCase` (`trackName`,
  `plainLyrics`, `syncedLyrics`, `instrumental`, `duration`). Se descartan los
  instrumentales y los que no traen letra. Si la duración real se conoce, se
  filtra a ±3 s. El orden es sincronizada más cercana → plana más cercana, y se
  quitan ids repetidos.
- **Caché** (`<caché>/letras/`): `<clave>.json` con los resultados (escritura
  atómica con temporal único `{archivo}.{pid}.{seq}.tmp` para no chocar entre
  búsquedas simultáneas de la misma clave) y
  `<clave>.neg.json` para «sin resultados», con TTL de 7 días. La clave es FNV-1a
  de 64 bits sobre `artista\0titulo\0album\0duracion_ms` (minúsculas y sin
  espacios extremos), no sobre la ruta. Escritura atómica (`.tmp` + rename) y
  purga por presupuesto de 25 MB desde el archivo más antiguo.
- **Pines** (`<datos>/letras.json`): mapa clave → id de LRCLib (o
  `ID_LETRA_ARCHIVO` = `u64::MAX` para la letra sincronizada del archivo),
  escrito con `persistencia::escribir_json`. `servicio::elegir` prioriza el id
  fijado; si no está en los resultados, `completar_pin` lo pide por id y
  actualiza la caché (el id sintético del archivo nunca se pide).
- **Limpieza**: al borrar pistas se borran las claves de caché/pin que ya no usa
  ninguna pista restante y las carátulas de álbumes desaparecidos que no
  compartan otras pistas (`cache::olvidar` y `Pines::eliminar` ya no son solo de
  tests). «Borrar caché y letras» vacía memoria, estado y pines en RAM, guarda
  `letras.json` vacío, limpia la caché en disco y reinicia la app (`cx.restart`)
  para no dejar carátulas/paletas en RAM.
- **Memoria**: `ui/reproductor/letras.rs` guarda hasta 6 búsquedas de la sesión (200 KB)
  en `Raiz`; el orden es memoria → disco → red. `forzar = true` (refresco manual)
  ignora memoria, caché positiva y negativa.
- **Estado**: `EstadoLetras { fase, clave, consulta, resultados, seleccion,
  desde_cache }` vive en `Raiz`; `generacion_letras` descarta respuestas de una
  pista anterior. La búsqueda se dispara al abrir el lector, al cambiar a
  `SINCRONIZADOS`, al cambiar de pista con el lector visible y al fijar una letra.
- **Privacidad**: solo salen título, artista, álbum y duración; nunca la ruta ni
  el archivo. Una petición por pista (más el respaldo y, si hace falta, el pin por
  id).

---

### 5.5 Idioma (`sys-locale` + catálogo JSON)

- **Dependencia**: `sys-locale = "0.3"` consulta `sys_locale::get_locale()`, que
  devuelve etiquetas como `es-ES`, `en-US`, `zh-CN` o `C` (o `None`). Solo se mira
  el prefijo primario: `es` → español, `en` → inglés, `zh` → chino, cualquier
  otro → `None`. Con `Auto`, `None` cae a español. La detección ocurre al
  arrancar y cada vez que se elige `AUTO` (`idioma::fijar` y
  `Raiz::cambiar_idioma`).
- **Catálogo**: `recursos/textos/{es,en,zh}.json` se incrustan con `include_str!`
  y se cargan una vez en un `OnceLock`. Las cadenas se filtran a `&'static str`
  con `Box::leak` (una sola vez) para que no clonen en cada render. Falta una
  clave → se usa español; falta en todos → se muestra la propia clave.
- **Claves tipadas**: `Clave` se genera con una macro a partir de una lista
  `Variante => "clave.json"`; el compilador detecta variantes inexistentes y dos
  pruebas mantienen la paridad entre `es.json`, `en.json` y `zh.json`.
- **Cambio en vivo**: el idioma activo es global (`AtomicU8`, como el tema).
  `Raiz::cambiar_idioma` guarda el ajuste, llama a `idioma::fijar`,
  republica los tooltips de `BarraTareas` (`refrescar_textos`) y vuelve a
  registrar asociaciones si están activas; el texto se calcula en el `render`.
  En ajustes, idioma y categoría inicial son desplegables animados de
  `ui/ajustes_modal.rs` (`EstadoAjustes`), con foco, teclado
  (`Enter`/`Espacio` abren, flechas eligen, `Esc` cierra) y cierre por clic
  fuera; los controles se renderizan desde el estado, sin recrear entidades al
  cambiar de idioma.
- **Nombres de idioma**: las opciones son siempre `AUTO`, `ESPAÑOL`, `ENGLISH` y
  `中文` (endónimos, no traducidos) para que el usuario reconozca el suyo aunque
  la interfaz esté en otro idioma.
- **Cobertura**: toda la interfaz visible (categorías, reproductor, letras,
  ajustes, menús, avisos y diálogos) usa `idioma::texto`. Solo quedan literales
  los separadores (` · `, ` — `), las combinaciones de teclas, `RETROLY` y los
  ids de elementos.
- **Placeholders**: `idioma::texto_con(Clave, &[("{nombre}", &valor)])` devuelve
  un `String` con las marcas sustituidas; así las traducciones conservan el orden
  natural de la frase.
- **Recuentos**: `utils::formatear::plural(cantidad, singular, plural)` recibe
  dos `Clave` (p. ej. `PistaSingular`/`PistaPlural`); ya no concatena una `s`.
- **Superficies del sistema**: `BarraTareas` publica sus tooltips con el catálogo
  al actualizarse; el registro de asociaciones se reescribe con
  `asociaciones::registrar`; y los diálogos nativos de guardar y elegir carpeta
  usan el idioma activo.
- **Fallback de artista**: `ARTISTA_DESCONOCIDO` sigue siendo el valor interno
  (`"Desconocido"`) que se guarda, ordena y compara. Solo al pintar se traduce
  con `idioma::artista_visible` («Desconocido», «Unknown» o «未知艺术家»). Se aplica en tarjetas,
  listas, cabeceras, reproductor, mini, casete y SMTC (`InfoPista`). No se usa para
  filtrar, ordenar, construir consultas a LRCLib ni escribir metadatos.
- **Pruebas sin global**: `plural_en` y `artista_visible_en` reciben el `Idioma`
  explícito. Las pruebas deben usarlas en vez de `idioma::fijar` para no pisarse
  entre tests paralelos.

### 5.6 Selección múltiple de pistas (listados)

- **Estado GPUI**: `Seleccion` (`src/ui/seleccion.rs`) guarda ámbito
  (`AmbitoSeleccion`), rutas en orden de marcado y ancla, nunca índices (una
  reindexación cambia el orden). Se limpia al salir del listado, cambiar de
  categoría, abrir el buscador, escribir una consulta o pulsar `Esc` después de
  menús/confirmaciones y antes de soltar el cursor.
- **Entrada**: «Seleccionar» aparece en cualquier listado con ámbito salvo el menú
  del reproductor y con búsqueda activa. `Shift+clic` sin selección inicia el modo;
  ya en modo, el clic de fila alterna el check y no reproduce. `Enter` sobre la
  fila del cursor alterna en vez de reproducir; `Esc` sale primero de la selección.
- **Menú de grupo**: reutiliza `MenuCancion` con la selección; «Quitar
  selección» va primero. Favoritos en bloque, «Añadir a la Lista» (submenú con
  «Nueva lista» en acento, scroll interno de 8 filas y quitar de la lista actual),
  «Añadir a la Cola» (Al final / Después de esta canción / Reproducir en nueva
  cola, con omitir la pista en curso y mover repetidas) e «Ir al álbum» si todas
  son del mismo; «Eliminar» en lote con papelera y respaldo permanente (oculto en
  Favoritos). Las alturas de menú salen de `comps::overlays`/`menus` (no números a
  mano).
- **Filas**: el check usa `RUTA_ICONO_SELECCIONAR`/`_LLENO`; la fila seleccionada
  pinta el mismo color opaco que `PaletaAlbum::hover_fila()` para no parpadear;
  en el detalle de lista, el asa de arrastre no alterna la selección.
- **Lote**: favoritos y listas deduplican; el borrado usa un solo hilo de `trash`
  y lista en la confirmación permanente las rutas que fallaron.
- **Crear lista**: `pista_pendiente_lista` es `Option<Vec<PathBuf>>` para que
  «Nueva lista…» funcione con toda la selección.
## 6. Empaquetado MSIX (winapp 0.8) y detalles internos del release

Los comandos de publicación, empaquetado, firma local y limpieza están en
`release.md`. Aquí quedan los detalles internos y pitfalls:

- **Archivos**: `msix/Package.appxmanifest` (identidad de la Store),
  `msix/app_icono/` (tiles y `app.ico`) y `msix/doctipo/` (logo del tipo de
  archivo), en minúsculas. Se regeneran desde `recursos/app_icono/1024x1024.png`
  y `recursos/doctipo/1024x1024.png` con `scripts/generar_iconos.ps1` o con
  `winapp manifest update-assets`.
- **Iconos del taskbar (plated/unplated)**: `Square44x44Logo` exige, para cada
  `AppList.targetsize-*` (16…256), las tres variantes: plated,
  `_altform-unplated` (tema oscuro) y `_altform-lightunplated` (tema claro),
  aunque el dibujo sea el mismo. Si falta la variante del tema activo, Windows cae
  al icono plated y pinta `BackgroundColor` detrás: en Retroly, el cuadrado negro
  `#0E0E0E` que solo aparece en el taskbar del MSIX. Además, el PRI debe ser **uno
  solo**: la plantilla de `makepri` que usa `winapp` incluye
  `<autoResourcePackage qualifier="Scale"/>` y genera `resources.scale-125.pri`,
  etc.; en un MSIX único el taskbar resuelve a través de esos PRI parciales, que
  no tienen los candidatos targetsize + alternate form. `scripts\win.ps1` genera
  `resources.pri` sin `<packaging>` y empaqueta con `--skip-pri` para que `winapp`
  no lo sustituya.
- **Salida**: todo queda en `target\release\`:
  `Retroly_<version>_<arch>.msix` (Store, sin firmar) o
  `Retroly_<version>_<arch>_firmado.msix` (prueba local).
- **Identidad**: `Identity Name` y `Identity Publisher` deben coincidir
  **carácter por carácter** con el Partner Center, y `PublisherDisplayName`
  también. El PFN (`Yizjak.Retroly_sk7bbhemfgw9r`) y el SID son derivados; no se
  escriben en el manifiesto.
- **Manifiesto**: `Application` usa `EntryPoint="Windows.FullTrustApplication"`,
  `Executable="$targetnametoken$.exe"` (se resuelve a `Retroly.exe`),
  `runFullTrust` y **ningún** `AppListEntry="none"` ni alias: es una app GUI y
  aparece en Inicio. `Resource Language="es-419"` (debe coincidir con el idioma
  del listado en el Partner Center).
- **Asociaciones en el paquete**: declara `windows.fileTypeAssociation`
  (`uap:Extension` dentro de `<Extensions>` del `<Application>`) con
  `uap:FileTypeAssociation Name="retroly.archivoaudio"` (el `Name` debe casar
  `[-_.a-z0-9]+`: **solo minúsculas**, `makeappx` rechaza mayúsculas),
  `uap:DisplayName`, `uap:Logo` (`doctipo\Archivo44x44.png`, con variantes
  `scale-125/150/200/400`) y los cinco `uap:FileType`. Los PNG salen de
  `recursos/doctipo/1024x1024.png`. En un paquete **no** se toca `HKCU`:
  `asociaciones::registrar()` detecta el paquete con `GetCurrentPackageFullName`
  y no escribe nada; el registro para «aplicaciones predeterminadas» lo aporta el
  manifiesto. La activación con archivo llega por `argv` y la mini arranca como en
  la versión portable. A diferencia del registro portable
  (`MultiSelectModel = Player`), el manifiesto no ofrece multiselección: Windows
  decide si entrega varios archivos en una activación o una por archivo. Si
  entrega una por archivo, la cola temporal se reemplaza y solo suena el último;
  conviene probarlo en el paquete instalado.
- **Versión**: `Identity Version` debe tener **cuatro** números; `makeappx`
  rechaza `X.X.X` con `C00CE169`. El script acepta `-Version` con uno a cuatro
  componentes y completa con ceros; como `winapp` no tiene opción de versión,
  escribe una copia del manifiesto en `<contenido>\AppxManifest.xml` con la
  versión efectiva y empaqueta con ella. El nombre del archivo no importa, manda
  el manifiesto.
- **Datos de la app empaquetada**: las escrituras a `%APPDATA%`/`%LOCALAPPDATA%`
  se virtualizan en
  `%LOCALAPPDATA%\Packages\Yizjak.Retroly_sk7bbhemfgw9r\LocalCache` (usar el PFN
  real del manifiesto). Al desinstalar se borran y la primera ejecución vuelve a
  escanear la colección.
- **Runtime**: `.cargo/config.toml` fija `-C target-feature=+crt-static` en
  `x86_64-pc-windows-msvc` y `aarch64-pc-windows-msvc`. Así el `.exe` no importa
  `VCRUNTIME140.dll` ni `api-ms-win-crt-*`: solo DLL del sistema, requisito para
  que el MSIX funcione en equipos limpios. **No se puede mover a `Cargo.toml`**:
  `rustflags` solo se configuran en `.cargo/config.toml` (o con `RUSTFLAGS`), y la
  variable perdería la caché de compilación entre invocaciones.

---

### Release y actualizador

El flujo de publicación, assets, actualización, instalación y modal
«Actualizado» está en `release.md`. Aquí quedan solo detalles internos y
pitfalls:

- **Lógica sin UI** (`src/actualizacion/`): `cliente.rs` consulta
  `releases/latest` con `REPO_GITHUB` (ureq, timeout **global** de 15 s solo
  para el JSON y `SHA256SUMS.txt`); el asset usa `agente_descarga()` sin límite
  global corto (conexión 15 s, cabeceras y cada lectura 30 s, cuerpo 1 h),
  porque `timeout_global` de ureq 3 cubre la lectura del cuerpo y cortaría un
  instalador/AppImage grande. `modelo.rs` compara `X.Y.Z` con prefijo `v`
  opcional y elige asset por prioridad; `comprobar()` exige asset para este SO
  (ya no se contemplan `.msi`). `descarga.rs` baja en streaming con tope de
  512 MB, verifica SHA-256 con `sha2` contra `SHA256SUMS.txt`, solo renombra si
  coincide y devuelve el hash; `verificar_archivo()` re-comprueba un archivo
  cacheado.
- **Frontera** `utils/actualizacion.rs`: `es_tienda()` =
  `asociaciones::empaquetado()` (MSIX); `soportada()` = Windows no-MSIX o
  Linux; `instalar()` en Windows usa PowerShell oculto (`CREATE_NO_WINDOW`) y
  espera el PID, lanza el exe con `'/quiet' -Wait`, lo relanza si sale bien
  (0/3010) y, si sale mal, anota el código en `diagnostico::ruta_log()` y
  relanza el `Retroly.exe` instalado para no dejar la app cerrada; el comando
  está en `comando_instalador_windows()` (testado con rutas con espacios y
  comillas simples); en Linux (`//NoRevisadoLinux`) copia el AppImage o guarda
  en `~/Descargas` con `ruta_descarga_libre()` para no sobrescribir
  (`Instalacion::Guardada`).
- **Estado y UI**: `actualizacion.json` guarda `ultimo_chequeo` y `pendiente`;
  `cache/actualizaciones/` guarda el archivo y `lista.json` (escrito con
  `persistencia::escribir_en` atómico; incluye su `sha256`; `cargar_lista` lo
  re-verifica y descarta si no coincide o no parsea, y `descargar` limpia los
  instaladores viejos). `Raiz::actualizacion` (`src/ui/actualizacion.rs`) restaura
  el estado, muestra el modal «Actualizado» con
  `actualizacion::notas::interpretar_notas` y la versión MSIX muestra
  `ajustes.actualizaciones_tienda` sin controles. Antes de instalar se re-verifica
  el hash y solo se guarda `pendiente` cuando el instalador ya se lanzó
  (`Instalacion::Reiniciar`). Al auto-instalar una descarga pendiente restaurada
  al arrancar se difiere con `cx.spawn` para no cerrar la app durante la
  construcción de `Raiz`. Las reglas viven en `instalar_tras_descarga()` /
  `instalar_pendiente_al_arrancar()` con pruebas.
- **Pitfalls del instalador**: el instalador es el propio `Retroly.exe` en modo
  instalador, detectado por `modo_solicitado()` **antes** de
  instancia única/colección/audio: args `--instalar`, `/quiet`, `--desinstalar`,
  `--desinstalar-silencioso` o nombre distinto de `Retroly.exe` (Windows,
  comparación exacta: `retroly_<versión>.exe` abre el instalador). El asset
  versionado no debe llamarse `Retroly.exe` en
  `target\release\` (colisiona en mayúsculas/minúsculas con la app): el script
  local genera `target\release\retroly_<versión>.exe`.
  La ventana del asistente es fija de 520×360, sin marco
  (`window_decorations: None` + `titlebar` transparente, como la mini) y deja el
  redondeo, la sombra y el borde a Windows (sin `SetWindowRgn`); usa
  `linear_gradient` vertical. El cierre se bloquea durante la instalación con
  `on_window_should_close` y el botón X deshabilitado. `utils::instalador`
  escribe `HKCU\...\Uninstall\Retroly` y `HKCU\Software\Retroly\Instalador`,
  copia con `.nuevo`/`.viejo` (rollback, en `reemplazar_exe` /
  `apartar_y_colocar`), crea `.lnk` con `IShellLinkW` y `IPersistFile`, y antes
  desinstala en silencio cualquier MSI antiguo de Retroly (`msiexec /x
  {ProductCode} /qn /norestart`). Los helpers HKCU/UTF-16 viven en
  `utils/registro`; la instancia abierta se consulta con
  `instancia::en_ejecucion()`; el directorio sale de `dirs::data_local_dir()`
  vía `instalador::directorio_instalacion()`. `ya_instalado()` cuenta registro +
  exe, el MSI antiguo y el paquete MSIX de la Store (`Yizjak.Retroly_*`).
  Instalar y desinstalar comprueban antes si hay una instancia de Retroly abierta
  y devuelven un error pidiendo cerrarla. En actualización silenciosa sin
  preferencias guardadas usa Inicio sí / Escritorio no; en la UI ambos checks
  empiezan apagados en la primera instalación, en una reinstalación se rellenan
  con las preferencias guardadas y, si quedan apagados, `instalar()` borra el
  `.lnk` correspondiente. Si falla abrir el desinstalador desde la pantalla de
  reinstalación, Reintentar vuelve a intentar la desinstalación (no instala).
  El desinstalador UI corre desde `Retroly.exe --desinstalar`; al marcar «Quitar
  mis ajustes y datos» oculta la línea que explica que los datos se conservan y
  borra las carpetas de datos/caché con `persistencia::borrar_datos` (solo la
  grafía `Retroly`) y las asociaciones. Como el `.exe` en ejecución no puede
  borrarse, borra el resto y lanza un `cmd.exe` oculto (`CREATE_NO_WINDOW`) que
  hace `rmdir /s /q` tras salir. `scripts/instalador.ps1` debe seguir en UTF-8
  con BOM (PowerShell 5.1). Los `.msi` ya no se contemplan en el actualizador ni
  se publican; solo sobreviven como instalaciones antiguas a migrar.

---

## 7. Linux y WSL: entorno y verificación

**Estado actual.** Linux está diseñado como plataforma de primera clase. El
desarrollador está verificando la interfaz y funciones en WSL 2 + Ubuntu 26.04 +
WSLg. Verificado hasta ahora: compila en release, arranca, la bienvenida y la
ventana principal pintan Kode Mono, «Carpeta del usuario» crea `~/Music` y
aplica, el selector de carpeta y el de guardado abren con `zenity`, y «Salir»
cierra con código 0. Sigue pendiente el resto del shell, audio, MPRIS,
asociaciones, captura XI2 y el empaquetado en un entorno real. Los agentes no
ejecutan la app en Linux (`cargo run`); sí pueden sincronizar con WSL y ejecutar
pruebas no visuales (`cargo check`/`cargo test`). El código nuevo potencialmente
variable entre SO lleva `//NoRevisadoLinux` solo en ese punto (ver `AGENTS.md`
§Doble plataforma); la marca se retira tras verificar en Linux. Los scripts
`scripts/win.ps1` (`-Modo wsl`) y `scripts/linux.sh` se conservan para ese
flujo.

### 7.1 Preparación y ejecución en Linux

La primera vez, prepara el sistema y elige lo que quieras hacer con el script
único `scripts/linux.sh`:

```bash
./scripts/linux.sh
```

Al arrancar detecta y muestra el entorno (`WSL` o `Linux`) y pregunta la acción
(`Preparar`, `Compilar release` o `Run release`). Sin preguntas acepta
`./scripts/linux.sh [wsl|linux] <acción>` con `preparar`, `check`,
`compilar`, `test`, `run` o `appimage` (y `--debug` para el perfil de desarrollo); si
falta el entorno se detecta WSL o Linux, y si falta la acción se pregunta.
`RETROLY_SALTAR_DEPENDENCIAS=1` omite la comprobación de librerías. El script
avisa del toolchain y de las variables de WSLg (`XDG_RUNTIME_DIR`).

```bash
cargo check
cargo build
cargo run
cargo test
```

GPUI se compila con el backend X11 (`gpui_platform` vendoreado sin feature
Wayland), también en Wayland vía XWayland y en WSLg. No hace falta variable de
entorno.

Usa el `cargo` de rustup (el de apt no lee `rust-toolchain.toml` ni soporta GPUI
0.3, que exige rustc ≥ 1.97.1); deja `~/.cargo/bin` antes que `/usr/bin` en el
`PATH`. `rust-toolchain.toml` fija `channel = "stable"` sin triple para que
rustup elija el host (MSVC en Windows, GNU en Linux).

### 7.2 WSL 2 + Ubuntu

Desde Windows, el repositorio se copia al sistema de archivos de WSL (ext4) para
compilar rápido y se sincroniza solo:

```powershell
.\scripts\win.ps1 -Modo wsl                  # rsync + cargo build --release
.\scripts\win.ps1 -Modo wsl -ModoWsl check   # rsync + cargo check
.\scripts\win.ps1 -Modo wsl -ModoWsl ninguno # solo sincronizar
```

El destino por defecto es la distro `Ubuntu` y `~/dev/Retroly` (`-Distro`,
`-Destino`, `-ModoWsl release|debug|check|ninguno` y `-SinBorrar`). Dentro de
WSL, `bash scripts/linux.sh` detecta el entorno y pregunta la acción; sin
preguntas acepta `wsl|linux` y `preparar|check|compilar|test|run` (con
`--debug` opcional). `run` prepara el entorno de WSLg y queda reservado al
desarrollador; los agentes usan `check`/`compilar`/`test`, sin `run`. Desde
Windows se puede lanzar con `wsl -d Ubuntu -- bash -lc 'cd ~/dev/Retroly &&
bash scripts/linux.sh'`.

### 7.3 WSLg y X11

WSLg viene con WSL 2. Desde PowerShell (Windows):

```powershell
wsl --update
wsl --shutdown
wsl --version
```

En Ubuntu, comprobar WSLg e instalar clientes X11:

```bash
ls -l /mnt/wslg
echo "DISPLAY=$DISPLAY"
sudo apt update
sudo apt install -y x11-apps libx11-6 libx11-xcb1 libxcb1 libxcb-cursor0 \
  libxcb-icccm4 libxcb-image0 libxcb-keysyms1 libxcb-randr0 \
  libxcb-render-util0 libxcb-shape0 libxcb-sync1 libxcb-xfixes0 \
  libxcb-xinerama0 libxcb-xkb1 libxkbcommon-x11-0 \
  libasound2t64 libasound2-plugins libpulse0 \
  zenity xdg-utils
xeyes   # si abre, X11/WSLg está listo
```

`zenity` es necesario para los selectores nativos de carpeta/guardado en Linux
(`utils/carpeta.rs` y `utils/guardar.rs`) y `xdg-utils` para `xdg-open`/`xdg-mime`
(abrir en la carpeta y asociaciones). `scripts/linux.sh` (acción `Preparar`)
ya los instala.

**Audio en WSLg:** `rodio`/`cpal` abren el dispositivo ALSA `default`, que en
WSL debe apuntar al PulseAudio de WSLg (`/mnt/wslg/PulseServer`). `scripts/linux.sh`
(`preparar` en WSL) instala `libasound2-plugins` y `libpulse0` y, si no hay ya
una configuración `type pulse` en `/etc/asound.conf`, `~/.asoundrc` o
`/etc/alsa/conf.d/*.conf`, copia el ejemplo de `libasound2-plugins` a
`/etc/alsa/conf.d/99-retroly-pulse.conf`; `run` exporta
`PULSE_SERVER=unix:/mnt/wslg/PulseServer` si falta y el socket existe. En
Ubuntu 24.04+ el paquete base es `libasound2t64` (en 22.04, `libasound2`), ya
presente vía `libasound2-dev`. Si falta el plugin o `PULSE_SERVER`, la app abre
pero muestra el aviso de audio al reproducir. Si falta `~/Music` (instalación mínima sin `user-dirs.dirs`), el
arranque lo crea para que «Carpeta del usuario» funcione. La bienvenida
hereda `FAMILIA_UI` en su raíz para que los textos sin `font_family` explícito
usen Kode Mono en Linux (el `.SystemUIFont` de GPUI cae a IBM Plex Sans, que no
está instalado y termina en una fuente del sistema).

Retroly usa X11 bajo XWayland en WSLg. El detalle de comportamiento en
Linux/WSLg (MPRIS, asociaciones, icono, marcos, audio y watcher) está en §5.

- **Aviso `libEGL warning: Ensure your X server supports DRI3…`**: es benigno.
  GPUI 0.3 crea `wgpu` con `Backends::VULKAN | GL` y enumera adaptadores GL,
  por lo que Mesa/libEGL intenta EGL sobre X11; en WSLg el Xwayland usa glamor
  por software (`Xwayland glamor: … failing back to sw` en `weston.log`) y no
  ofrece DRI3. La app sigue por software (llvmpipe/lavapipe) y renderiza. No
  depende de Retroly ni se arregla con código de la app; el aviso viene de
  wgpu/libEGL antes del primer frame.
- **Ventana negra con lavapipe sobre Xvfb (gpui#192)**: GPUI 0.3 crea la
  ventana X11 con el visual ARGB de 32 bits aunque sea opaca; Mesa 23.2
  (Ubuntu 22.04, el Xvfb del test del catálogo AppImage) con Vulkan software
  lavapipe presenta con `xcb_put_image` de profundidad 24 sobre esa ventana y
  el servidor lo rechaza (`BadMatch`), así que la ventana queda `#000000` (no
  es el tema oscuro) y el test de AppImage falla por «ventana vacía». El
  parche de una línea en `vendor/gpui_platform_linux` (`src/linux/x11/window.rs`)
  prefiere `visual_set.opaque` y lo arregla; la app no usa ventanas
  transparentes en X11. Quitar el vendor cuando upstream cierre gpui#192.
- **Mini y ventanas en WSLg**: pendiente de verificar (`//NoRevisadoLinux`); su
  XWM no reparenta como Mutter/KWin y las coordenadas guardadas pueden incluir
  el desplazamiento del marco (`+8,+27`); la validación por monitor evita que la
  mini quede fuera del monitor visible. La implementación (unmap/map, tamaño
  fijo, chincheta y RandR) está en §5.1.

---

## 8. Gotchas de esta máquina (Windows)

- Toolchain por defecto `windows-gnu` **no tiene `dlltool`** → falla al compilar `windows-sys`. `rust-toolchain.toml` fija `channel = "stable"` sin triple (rustup resuelve el host); si en Windows el rustup quedó GNU, forzarlo con `rustup default stable-x86_64-pc-windows-msvc` (requiere VS 2022 Build Tools con workload C++).
- `.cargo/config.toml` fija `TMP`/`TEMP` a `target/`: con `/Z7` `cl.exe` escribe allí sus «debug records» y, si el temporal del usuario está bloqueado (p. ej. Defender), aborta con `D8050` sin poder ejecutar `c1.dll` (`ring`, `vswhom-sys`...).
- Sin el workload C++, `link.exe` resuelve al `link.exe` de Git y da *"extra operand"*. La solución es instalar `Microsoft.VisualStudio.2022.BuildTools`.
- Modo dev (`scripts/win.ps1 -Modo dev`): perfil `dev` con la app a `opt-level = 0`, dependencias a 3 con `debug = false`, la app con `debug = "line-tables-only"` y `linker = "rust-lld"` en `.cargo/config.toml` para Windows x64 (`rust-lld` viene en el sysroot y enlaza más rápido que `link.exe`). El script sondea `src/`, `recursos/`, `Cargo.toml` y `build.rs` cada 300 ms, espera a que los guardados se asienten, cierra la instancia anterior antes de compilar (Windows bloquea el `.exe` al enlazar) y relanza; si la compilación falla sigue esperando al siguiente guardado. Antes de compilar o relanzar consulta `GET /api/session/active` con el CLI de OpenCode (`opencode-cli.exe api get ...`, localizado por el proceso de Rune, el PATH o `%APPDATA%\rune-opencode.stable\cli`) y espera hasta que no haya sesiones activas cuya `location.directory` sea este repo (incluye subagentes); si no encuentra el CLI avisa una vez y sigue sin esperar agentes. La previa actual sigue abierta mientras espera y también espera a que no haya procesos `cargo`/`rustc` en marcha antes de construir. Al arrancar y después de cada build comprueba con `icacls` si `target\` o `target\debug\Retroly.exe` tienen integridad baja (típico si el build lo hizo un sandbox como Codex) y los pasa a nivel medio con `icacls` (sin `/T`: `target`, `target\debug` con `(OI)(CI)M` y el `.exe` con `M`); si la propia terminal es de baja integridad no puede repararlo, avisa con el comando a ejecutar y no lanza la previa. Cualquier otro Retroly abierto estorba por la instancia única. Cambiar el perfil o el linker recompila las dependencias una vez.

