# Notas técnicas (GPUI 0.3 + gpui-base 1.0 + rodio 0.23 + lofty 0.25)

Documentación práctica extraída del código y de las dependencias para que un
agente no tenga que investigar la API desde cero.

**Referencia técnica.** La política del proyecto (objetivo, arquitectura, reglas
de color, pulido y convenciones) está en `AGENTS.md`; aquí no se repite. Toda
firma, componente, medida o pitfall va en este archivo.

## Índice

- **1** — Shell GPUI: `src/ui`, `src/comps`, estado, ventana, foco, modales,
  reproductor, inmersiva, letras, mini, escritorio y pulido.
- **2** — rodio 0.23: reproducción y vúmetro.
- **3** — lofty 0.25: metadatos, carátula, escritura y papelera (`trash`).
- **4** — Colores por carátula (Material 3) y paletas.
- **5** — Notas de implementación de Retroly: proceso, persistencia, colección,
  tiempos del casete, letras e idioma.
- **6** — Empaquetado MSIX (`winapp`).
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
  botones de ventana en Windows, sin título/buscador/orden/BUCLE/Atrás, barra
  transparente a ancho completo). El ancho del buscador y del título sigue estas
  fórmulas (`ANCHO_BUSCADOR_BARRA = 270`, mínimo 140, reserva por acciones,
  Atrás, isotipo y número). El título se recorta con `«…»` midiendo con
  `window.text_system().layout_line` en Kode Mono 14 px NORMAL (`TEXTO_M`, no con
  el truncado del motor); si no queda recorte y es categoría se deja el recuento,
  si es detalle solo el isotipo. Atrás entra/sale en 220 ms (`ease_out_quint`,
  la salida invierte la curva); el id de animación incluye la generación.
  Superficies: degradado opaco→`ALFA_BARRA_TITULO` en las vistas cuyo contenido
  viaja bajo la barra (`Raiz::vista_sin_cabecera`: álbum/artista/lista y
  Álbumes/Artistas/Cola); en cabeceras fijas (Canciones, Favoritos, Listas) la
  barra es transparente y lleva el borde inferior. El borde mide siempre 1 px
  (transparente cuando no toca) para no saltar.
- **`window_control_area` en GPUI**: solo genera hitbox si el div tiene `.id` y
  la propiedad de área (`Drag`/`Max`) está en el mismo elemento. Windows resuelve
  el arrastre y Snap Layouts; minimizar/cerrar son botones cliente (`on_click`)
  sin `Min`/`Close` para no duplicar el tooltip nativo. Todas las zonas de
  arrastre (barra, sidebar, inmersiva, mini) llevan id propio.
- **Buscador**: apertura/cierre animados 220 ms con ancho redondeado a píxel
  entero; el cierre se desmonta a los 220+40 ms (`MS_ABRIR_BUSCADOR`). El foco
  inicial coloca el caret al final con `comps::campo::enfocar_al_final`. `Esc`
  limpia la consulta, recoge el campo y enfoca `foco_boton_buscar`; el blur
  fuera del campo solo recoge si la consulta está vacía y no roba el foco al
  control pulsado. Con consulta activa el botón de lupa queda relleno con el
  acento aun con el campo cerrado. `Raiz::permite_busqueda` devuelve `true` con
  `permite_ordenar()` (Álbumes, Canciones, Artistas, Favoritos en la vista
  principal) o en detalle de álbum/artista/lista; la Cola y la vista principal de
  Listas no muestran botón ni atienden `Ctrl+F`, y `ocultar_buscador_si_vacio`
  recoge el campo vacío al cambiar de vista o abrir una lista. Abrir el
  buscador desde su botón con el ratón también recoge de inmediato el cuadro de
  orden (`cerrar_ordenar_sin_foco`) y abrir el orden recoge el buscador vacío;
  así no quedan montados a la vez sin modo teclado.
- **Sidebar**: las filas usan `silueta_pixelada(..., 4.0)` para selección y hover
  opaco, `group_hover` para teñir icono/etiqueta/recuento en el acento, recorte
  de etiqueta con `.truncate()`, tooltip solo contraído y anillo de foco de 2 px
  fuera de la fila (`anillo_fila`). El botón contraer/expandir conserva
  `aria_label` dinámico `sidebar.contraer`/`sidebar.expandir` sin tooltip
  anclado. `BotonPixelado::giro(0.5)` gira el glifo
  180° (usado en contraer/expandir). `F1`/`F2` y las filas ATAJOS/AJUSTES
  llaman a `abrir_atajos`/`abrir_ajustes`.
- **Cambio de categoría animado**: `Raiz::fijar_categoria` no aplica el cambio
  al instante; `pagina_con_transicion_categoria` (en `Raiz::vista`, alrededor
  de `render_vista`) envuelve el contenido con `with_animation`:
  - Salida (`categoria_salida_{generacion}`, 80 ms, ease-in cuadrático):
    opacidad `1→0` y `relative().top(-8·dir·p)`.
  - Entrada (`categoria_entrada_{generacion}`, 140 ms, ease-out cúbico):
    opacidad `0→1` y `top(+8·dir·(1-p))`.
  `dir` = +1 si el destino está más abajo en `CATEGORIAS_SIDEBAR` y -1 si está
  arriba. Un clic en otra categoría durante la salida conserva `generacion` (el
  fundido no se reinicia), actualiza `destino`/`direccion` y aplaza el cambio
  con `generacion_espera_categoria`; el temporizador aplica la categoría con
  `aplicar_categoria` y pasa a la fase de entrada con el mismo `generacion`.
  `reduce_motion` aplica el cambio al instante (GPUI pinta la entrada en su
  estado final). `transicion_categoria` empieza en `None`: el arranque no anima
  ni envuelve la página; tras el primer cambio el envoltorio permanece con el
  id de entrada estable (animación terminada, sin coste).
- **Cuadro de orden**: el botón captura su rectángulo con un `canvas` en
  `bounds_orden` y el panel se ancla ahí; despliegue por máscara de 200 ms y
  cierre con fundido de 120 ms + 20 ms de margen (`panel_desplegable`), con id
  por generación. El foco es propio (`indice_foco_orden`):
  flechas/`Tab` recorren criterios, Invertir y Resetear (este último solo si hay
  cambios), `Enter`/`Espacio` activan y `Esc` cierra devolviendo el foco a
  `foco_boton_ordenar`. Con búsqueda activa no se abre; al abrirlo recoge el
  buscador vacío (`ocultar_buscador_si_vacio`) y abrir el buscador recoge el
  orden sin animación, de modo que nunca conviven ambos. La rueda sobre el panel
  se detiene con `comps::scroll::bloqueo_rueda` (canvas absoluto que registra
  una captura de `ScrollEvent` en último lugar y hace `stop_propagation` dentro
  de sus bounds).
#### Álbumes y artistas

- **Rejilla de álbumes**: `ui/categorias/vistas.rs` virtualiza por filas y calcula las
  columnas con el ancho del contenido menos el sidebar (bloque centrado, última
  fila alineada a la izquierda); las portadas se piden al montar las filas
  visibles y el icono de curvas queda centrado si no hay carátula.
  `album_tarjeta_hover`
  en `Raiz` enciende las marquesinas de título y artista solo con el puntero
  encima; el álbum en curso pinta el fondo `panel_alt` decorativo con
  `inset(-8)`, borde de 2 px del acento (al 50 % en pausa) y un resplandor de
  dos `BoxShadow` alimentado por `resplandor_album` (animado en `Raiz` al cambiar
  `reproduciendo`, no por tarjeta). El cursor de teclado pinta un anillo de
  acento con `anillo_cursor`.
- **Álbumes favoritos y «TODOS»**: `ui/categorias/vistas.rs` pinta la lista de
  Álbumes con un `ScrollHandle` propio (`Raiz::handle_albumes`, `RuedaSuave`,
  `BarraScroll`, sombras y `muestreo_scroll` que re-renderiza la ventana visible
  al desplazar) en lugar de `UniformList`, porque las secciones tienen alturas
  variables: cabecera «ÁLBUMES FAVORITOS» (`Clave::AlbumesFavoritos`), rejilla de
  fijados, línea divisora y cabecera «TODOS» (`Clave::AlbumesTodos`) antes de la
  grilla. `disposicion_albumes` calcula todas las Y, el alto total y el bloque
  centrado de ancho `ancho_fila`; cabeceras y línea (color `borde()` del tema,
  opaco) usan ese mismo ancho y `indices_visibles()` excluye los álbumes fijados
  para no repetirlos. Solo se montan los bloques visibles más un overscan
  (`ALTO_FILA_ALBUM`). Los fijados se posicionan en absoluto dentro de la
  sección y se envuelven con muelles `SpringAnimation` de dos ejes
  (`envolver_muelle_album`, `MUELLE_ALBUMES`), de modo que el hueco de destino y
  los demás favoritos se desplazan animados cuando cambia la inserción; el hueco
  de origen es estático. La estructura de muelle queda montada siempre y solo
  cambia `SpringPlayback`: `Completed` en reposo (salta al destino sin animar ni
  parpadear al redimensionar) y `Running` mientras hay `arrastre_album` activo.
  Solo las tarjetas de favoritos llevan `on_drag`; las de la grilla no se
  arrastran. Las tarjetas comparten `construir_tarjeta_album`
  (`EstiloTarjetaAlbum`), que añade al hover (o con foco de teclado) el botón
  redondo S `album-favorito-boton-*` en la esquina superior derecha de la
  carátula, con fondo `panel_alt` opaco y sombra: `RUTA_ICONO_FAVORITOS`
  (`fav.svg`) en la grilla y `RUTA_ICONO_FAVORITO_LLENO` (`fav_lleno.svg`) en
  favoritos; `Raiz::alternar_favorito_album` añade al final o quita y guarda. El
  fantasma `FantasmaAlbum` es solo la carátula. `FavoritosAlbumes`
  (`coleccion/favoritos_albumes.rs`, `favoritos_albumes.json`) guarda entradas
  ordenadas `{titulo, artista, ruta_ancla}`; la identidad se resuelve por la
  pista ancla y cae a título/artista si desaparece, y
  `Raiz::albumes_favoritos_visibles()` devuelve `(posición guardada, índice de
  álbum)` cacheado por colección, versión, búsqueda y carpeta (ignora
  orden/invertir). El arrastre usa `ArrastreAlbum` en `on_drag`, `on_drag_move`
  en la raíz y `on_mouse_up` para soltar
  (`mover_arrastre_album`/`soltar_arrastre_album`); solo reordena dentro de
  favoritos y soltar fuera cancela. `plan_huecos_favoritos` decide los huecos
  visibles; `hueco_album` los pinta con fundido y al soltar `album_soltado`
  anima la llegada de la tarjeta (320 ms, desplazamiento y opacidad) con
  `generacion_album_soltado`. No hay bandejas de arrastre fijas. El contenido del
  scroll lleva `flex_shrink_0` y alto explícito para que `overflow_y_scroll`
  tenga rango. `bounds_lista_albumes` captura el rectángulo del viewport; las
  coordenadas se convierten con `a_diseno`, `indice_insercion_grilla` calcula la
  inserción visual y se descuenta el hueco de destino para obtener el índice
  real. Con búsqueda o filtro de carpeta activos no se reordena. El cursor de
  teclado de Álbumes es combinado (`total_albumes_cursor`/`album_en_cursor`:
  favoritos visibles y luego la grilla) y lo mueve `mover_cursor_albumes`, que
  trata favoritos y «TODOS» como filas independientes de las mismas columnas:
  las flechas cruzan de sección en la misma columna, las filas parciales acotan
  a su último elemento y `Home`/`End` recorren la fila; `fila_cursor_albumes`
  decide cuándo desplazar `handle_albumes` con
  `inicio_filas_favoritas_albumes`/`inicio_filas_grilla_albumes`.
  `abrir_menu_en_cursor` en `ZonaLista::Albumes` con `Shift+Enter` fija
  `album_foco_favorito`; el render enfoca visualmente el botón +/− de esa
  tarjeta y `Enter` llama a `alternar_favorito_album`; flechas, `Esc` o salir del
  modo teclado lo limpian. Al borrar pistas explícitamente,
  `FavoritosAlbumes::depurar` reancla, deduplica y retira entradas sin álbum.
- **Transición de carátula (4.8)**: al pulsar una tarjeta se captura el
  rectángulo de su portada con un `canvas` en `bounds_click` y se guarda
  `TransicionCaratula { album, generacion, origen, destino }`. El detalle
  captura el destino en su primer frame y lo registra con `window.defer`; el
  primer frame pinta la portada invisible y después un overlay absoluto anima
  `left/top/w/h` durante 300 ms con `ease_out_quint` (GPUI 0.3 no expone
  transformación de pintura para `Div`; solo SVG tiene
  `with_transformation`). Un temporizador de 340 ms con generación limpia la
  transición; abrir por teclado/ALEATORIO o volver no crea animación.
- **Detalle de álbum (4.9)**: `ui/categorias/detalles.rs` usa un `ScrollHandle`
  independiente (`Raiz::scroll_unificado`) con la cabecera dentro del mismo
  scroll que las pistas y `.pt(ALTO_BARRA_TITULO)`; la carátula mide 187 px y
  encoge linealmente a 93,5 px en los primeros 150 px, el título dot-matrix de
  24 px (`TEXTO_TITULO`, `alto_titulo_h4()` = 25 px por línea redondeados con
  `INTERLINEADO_TITULO` = 1,05) se parte por palabras
  con `window.text_system().layout_line`, y
  `alto_titulo_detalle` alimenta el umbral de `titulo_detalle_en_barra` que
  `render_barra_titulo` consulta para mostrar «Álbum» o el nombre. Las acciones
  van en una fila `flex_wrap` centrada (Aleatorio solo con más de 2 pistas,
  Reproducir/Pausa con ancho reservado y Opciones con captura de bounds); las
  filas muestran número real, estrella si procede, casilla en selección, título
  resaltado ceñido al texto, duración e indicador de tres puntos. Un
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
- **Artistas**: rejilla de hasta 3 columnas con badge de recuento, hover
  `panel_alt` y anillo de cursor; sin transición de portada al abrir. El
  detalle no tiene carátula ni paleta propia, usa scroll unificado con el mismo
  umbral de nombre en la barra (`tiene_caratula = false`), acciones
  Reproducir/Pausa y Aleatorio, filas ordenadas por álbum y número con el álbum
  truncado a la derecha (`ANCHO_ALBUM_ARTISTA = 220`), estrella, selección,
  cursor, menú General y estados vacíos con «Quitar búsqueda».

#### Canciones y favoritos

- **Canciones**: cabecera fija con acciones compactas (Reproducir/Pausa
  con ancho reservado y Aleatorio) o «Quitar búsqueda» con consulta; filas con
  posición visible, estrella, título con resaltado ceñido, artista a la derecha
  (`ANCHO_ARTISTA_CANCION = 200`), duración e indicador de tres puntos. La
  selección múltiple pinta el fondo de fila con `paleta.hover_fila()` (mismo
  color que el hover) y el cursor de teclado usa `marca_cursor_fila`. El estado
  vacío distingue escaneo, colección vacía y sin resultados con «Quitar
  búsqueda». `ajustar_cursor_valido` mantiene el cursor dentro del total visible
  al filtrar u ordenar.
- **Favoritos**: acciones Reproducir/Pausa, Aleatorio, Exportar e
  Importar; con búsqueda activa se sustituyen por «Quitar búsqueda». Estados
  vacíos con Importar cuando la lista está vacía y «Quitar búsqueda» si no hay
  resultados. `exportar_favoritos` usa `favoritos_ordenados(false)` (lista
  completa, no los resultados filtrados) y `favoritos::exportar_m3u8`;
  `importar_favoritos` lee uno o varios `.m3u8` con `leer_m3u8` (solo audio
  soportado), fusiona sin duplicar y avisa con `AvisoImportadoFavoritos`,
  `AvisoImportadoSinCambios` o `AvisoImportarError`. Los selectores nativos
  reciben `Raiz::dueno_dialogos(cx)`. Las filas llevan
  estrella fija, subtítulo `artista · álbum`, duración, indicador, selección y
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
  índice guardado con `pistas_lista_con_indices` antes de `Listas::mover` y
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

- **Listas**: `vistas.rs` pinta la rejilla virtualizada de listas
  (`uniform_list` con `handle_artistas`, hasta 3 columnas, tarjeta con portada
  de 32 px o icono `lista_rep.svg` en gris, badge de recuento), subbarra
  centrada `Crear`/`Importar` y estados vacíos con los dos botones; el cursor
  de teclado `ZonaLista::Listas` se suma a `seleccion.rs` y `raiz.rs`. El
  detalle usa scroll unificado (`scroll_unificado` + `observador_scroll_detalle`)
  con portada 187→93,5 px, título multilínea, fecha/recuento, acciones
  Aleatorio/Reproducir/Pausa/Opciones y «Quitar búsqueda», filas con asa,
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
- **Cola**: la página de cola conserva las filas virtualizadas,
  número de posición, resaltado de pista actual, selección, menú Cola y asa. El
  control `BUCLE` sale de la barra del reproductor y vive en la barra de título
  solo en `Vista::Principal` + categoría `ColaActual`: chip con fondo
  `paleta.panel` (hover `paleta.hover()`) que comparte etiqueta tenue +
  `Interruptor` teñido con la paleta activa; el clic en el chip o en el
  interruptor alterna (el `Interruptor` corta la propagación para no duplicar),
  `foco_bucle_barra`, `Enter`/`Espacio` alternan y `alternar_bucle` persiste la
  sesión; su ancho se resta del título con `RESERVA_ACCIONES_BUCLE`. Los
  submenús de cola mantienen las
  reglas de disponibilidad y los avisos «Hecho».
- **Base de modales**: `comps/overlays.rs` y los estados de cada modal
  usan `with_animation` de 160 ms para apertura/cierre por opacidad; el velo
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
  Aplicar persiste y lanza `iniciar_carga`); el idioma de la bienvenida
  (`bienvenida_idioma`) se aplica en vivo con `idioma::fijar` pero solo se
  persiste al Aceptar (Salir no guarda). El desplegable de idioma de la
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
  colección. Al quedarse sin carpetas desde Ajustes se detiene el audio, se vacía
  la sesión y se descarta la caché de la colección anterior. La bienvenida incluye la barra de título en modo bloqueado
  (`render_barra_titulo` con `bienvenida_abierta`): transparente a todo el ancho
  sobre `tema::fondo`, sin Atrás/buscador/orden/BUCLE/título, con el isotipo en
  la zona de arrastre y los botones de ventana en Windows (en Linux no); el
  cuerpo centra la columna de 520 px sin tarjeta ni borde, con el título en
  `texto` y el mismo contenido/botones de la bienvenida. Las filas de carpeta de
  Bienvenida y Ajustes van sin borde, con la ruta en acento y `gap(8)`; la
  sección de Ajustes ordena lista, fila de acciones (Agregar/Usar por defecto),
  ayuda y pie (Cancelar/Aplicar) a la derecha, sin compartir fila entre acciones
  y pie. `ui/ajustes_modal.rs` (`EstadoAjustes`) monta el
  modal de ajustes con pestañas General/Carpetas, tema/idioma/categoría en vivo,
  detección, reindexado completo en segundo plano, resplandor/Mica, asociaciones
  (`registrar` + `notificar_cambio` + `abrir_predeterminadas`), niveles y
  cuatro interruptores de color (nivel fijado al abrir hasta reabrir), zona de
  peligro (`Restablecer` inmediato, `Resetear` con respaldo M3U8 y confirmación
  → `pedir_reseteo` + `cx.restart()`, `Borrar caché y letras` con confirmación),
  créditos/enlaces y carpetas con borrador Aplicar/Cancelar y confirmación al
  vaciarlas. Los diálogos internos usan `DialogoAjustes`.
- **Atajos, info, edición y fusión**: `render_atajos` con las tres
  secciones y scroll suave; `render_info_pista` con las filas de información y
  el botón de información en la barra del reproductor. `ui/edicion.rs` monta los
  editores de pista/álbum (`InputState`
  por campo, `Tab` entre campos/botones, Guardar deshabilitado sin cambios,
  escritura en `background_spawn` y reconstrucción de colección), la carátula
  editable compartida y el selector de fusión con buscador, opciones de carátula
  origen/destino, cursor de lista y confirmación no destructiva; «Fusionar con…»
  vive en el pie izquierdo del editor de álbum y encadena ambos modales con un
  solo velo (`FondoModal`), y `fusionar_albumes`
  ejecuta `escribir_metadatos_fusion`/`escribir_metadatos_fusion_destino` y deja
  la vista en el álbum destino, avisando éxito/error. Los menús abren «Editar»,
  «Editar álbum» y «Crear lista» con `window`.

#### Reproductor, inmersiva, letras y escritorio

- **Barra y volumen**: `ui/reproductor/barra_play.rs` monta la barra en tres
  zonas sobre `paleta_reproduccion` (interfaz, pista o tema según ajustes).
  La fila de seek/duración va siempre visible encima del transporte mientras hay
  pista y se oculta entera sin pista. El popup de volumen vive en `Raiz` (`volumen_popup_abierto`,
  `hover_bocina`, `hover_panel_volumen`, `volumen_popup_generacion`) y se cierra
  con un timer de 180 ms si el puntero salió de bocina y panel; el porcentaje
  editable es `EdicionVolumen { texto, en_pantalla, generacion }` y lo
  atiende `Raiz::manejar_tecla_volumen` (dígitos hasta 100, flechas ±5,
  Enter aplica, Esc descarta, Tab no enciende modo teclado). `Deslizador`
  admite `.vertical(largo)`, `.foco(FocusHandle)`, `.relleno(Hsla)` y
  `.borde_thumb(Hsla)`; `fraccion_desde_y` invierte el eje. El reloj usa
  `periodo_reloj(sonando, visible)`: ~30 fps solo con audio y ventana visible;
  el indicador de tres puntos comparte `PULSO_INICIO` y `brillo_pulso` (fase
  triangular con desfase de 1/3 entre puntos).
- **Inmersiva**: `EstadoPantalla` (`Cerrada/Abriendo/Abierta/
  Cerrando`) se anima con `progreso_pantalla` por `on_next_frame`
  (`pantalla_frame_activo` evita cadenas duplicadas) y desplazamiento vertical;
  al completar `Abierta`, `Render for Raiz` usa `vista_pantalla` para no
  reconstruir la base. El fondo mezcla `Hsla` con `mezclar_hsla` durante 360 ms
  (`TransicionFondo`) y solo pide frames mientras dura la transición.
  `ui/reproductor/casete.rs` compone placas, bobinas con `Transformation::rotate`, cinta y
  etiqueta (`EtiquetaCasete`); la casetera pinta el casete detrás del vidrio
  con `render_carrete` (anillo 2/6 px, opacidad base 0.4 que sube con la
  intensidad de la pista hasta 1.0, latido de 280 ms con `ease_out_quint` sobre
  color `tenue`↔acento, opacidad del conjunto, grosor del anillo y tamaño del
  punto central con `factor_latido`) y
  `sombra_audio` con la envolvente de entrada/salida. La inclinación se
  suaviza con `paso_inclinacion` y solo se rearma fuera de casetera. Los
  `Fanzine` de foco se recorren con `focos_pantalla` y `manejar_tecla_pantalla`
  (Tab/Shift+Tab atrapados, Esc por capas, Enter/Espacio en casetera y bocina).
- **Letras**: `ui/reproductor/letras.rs` gestiona el estado
  (`FaseLetras`, `EstadoLetras`, `cache::clave`, `servicio::cargar`,
  memoria de 6 entradas / 200 KB, pines `Pines`). `lrc::analizar` lee marcas
  `[mm:ss]` y también `<mm:ss.xx>` inline (LRC mejorado: la primera marca inline
  sitúa la línea si no trae `[mm:ss]` y todas se quitan del texto visible sin
  tocar el archivo; `cache::leer` limpia las líneas cacheadas con
  `lrc::limpiar_marcas`). `lineas_de_texto` decide con `lrc::tiene_tiempos` si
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
  `indice_linea_activa` y `paso_seguimiento_letras` (lerp 0.2 por frame,
  `letras_animando` unicidad de cadena). El modal `ElegirLetra` usa
  `InputState` con caret al final, `Tab` atrapado entre campo/buscar/lista/X y
  Enter en campos para refrescar; la lista enfocada pinta el cuadro entero y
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
- **Mini**: `Mini` es una entidad propia de una segunda ventana
  `360×160` que observa a `Raiz` (`Context::observe`). El estado de audio sigue
  viviendo en `Raiz`; la mini solo despacha acciones por `Entity::update`. La
  ventana principal se oculta con `utils::ventana::ocultar_ventana` (Win32
  `ShowWindow`; en X11 `unmap_window` sobre el XID con `x11rb`, porque
  `Window::minimize_window` depende del gestor y en WSLg no oculta) y
  `volver_de_mini` la muestra con `mostrar_ventana` (`map_window` + foco de
  entrada + `_NET_ACTIVE_WINDOW`), enfoca y elimina la ventana mini mediante
  `AnyWindowHandle::update(window.remove_window())`; `on_window_should_close`
  devuelve `false` y programa el retorno para que Alt+F4/cruce del SO también
  vuelvan a la app. La chincheta usa `utils::ventana::fijar_siempre_encima`
  (`ShowWindow`/`SetWindowPos` en Windows; `_NET_WM_STATE_ABOVE` en X11, que
  WSLg no anuncia en `_NET_SUPPORTED` y puede ignorar). En Linux la mini publica
  `WM_NORMAL_HINTS` con mínimo = máximo (`fijar_tamano_fijo`) y vuelve a
  `360×160` si el gestor la maximiza. El carril vertical, el popup y el
  porcentaje editable de la mini replican la lógica de la barra con estado
  propio de la mini (`edicion_volumen`, `popup_volumen`, `generacion_popup`).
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
  sesión guardada. El reloj sigue activo con la mini abierta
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

#### Pulido de reproductor, inmersiva, letras y escritorio

- **Scroll bajo la barra**: `comps/scroll.rs::lista_virtual_con_tope`
  aplica el relleno superior de `ALTO_BARRA_TITULO` dentro del `uniform_list`
  (GPUI descuenta el padding del `max_offset`), así el contenido de álbumes,
  artistas y cola pasa por debajo de la barra translúcida. Los detalles
  (álbum, artista y lista) cambian el `pt` exterior por un espaciador como
  primer hijo de su scroll unificado, con el mismo umbral de título y encogido
  de carátula. `sombra_superior_bajo_barra` coloca el degradado justo bajo la
  barra; Canciones, Favoritos y Listas ganan también sombra superior sobre su
  lista fija. Las cabeceras fijas conservan su relleno exterior.
- **Avisos y estados**: los avisos usan `comps::interaccion::Aviso`
  (entrada animada, cierre al clic, duración 3/5 s) también dentro de la vista
  inmersiva; las comprobaciones incremental del observador son silenciosas
  (`generacion_comprobacion`) y muestran `AvisoEscaneo` con pulso de acento solo
  si tardan más de 400 ms, sin tapar la colección. Las tarjetas de álbum usan
  dot-matrix en el título. Los botones de carátula de los editores llevan
  tooltip retro (`con_tooltip_div`) y etiqueta accesible además de su glifo.
- **Foco de modales**: `DialogoEliminar` guarda sus focos de Cancelar,
  Confirmar y de la casilla de borrado permanente; al abrirse enfoca Cancelar,
  `Tab` recorre los focos visibles, `Enter`/`Espacio` activan el enfocado
  (alternando la casilla) y `Esc` cancela devolviendo el foco a la raíz.
  Los diálogos internos de ajustes hacen lo mismo con su Cancelar. Al cerrar
  con `Esc` ajustes, formulario, editor, fusión, atajos, información y el modal
  de letras devuelven el foco a la raíz o al botón BUSCAR de la inmersiva. El
  popup de volumen abierto con `Enter` (barra, inmersiva y mini) se marca como
  `volumen_popup_teclado`/`popup_teclado`, no lo recoge el hover y `Esc` lo
  cierra devolviendo el foco a la bocina. `panel_modal()` añade una sombra
  suave con el color del tema.
- **Casete**: las placas `medio1`/`medio2` y la cinta se rasterizan al
  ancho físico mostrado (`ClavePlacasCasete::nueva(acento, ancho_logico, escala)`:
  `ancho × escala × 1.03`, cuantizado a 64 px, mín. 320, máx. 1792) con
  `SvgRenderer::parse_svg` + `render_parsed(.., SvgSize::Size(..))`. Evita
  `render_single_frame(.., 1.0)`: GPUI lo multiplica por `SMOOTH_SVG_SCALE_FACTOR`
  (2×) y el juego pasaba de ~20 MB a ~2–5 MB. `CachePlacasCasete` guarda actual
  y anterior (LRU de 2); un solo trabajo en vuelo (`placas_casete_preparando`,
  `placas_casete_deseada`, `placas_casete_fallo`, `generacion_placas_casete`),
  el resultado obsoleto se descarta y las que salen se sueltan con
  `soltar_imagenes_casete` (`cx.drop_image`). Mientras falta el juego exacto se
  pinta el último como respaldo; solo sin ninguno se cae al SVG en vivo.
  `paleta_pantalla_aplicada` retrasa `MS_ESPERA_PALETA_PANTALLA` (260 ms) la
  paleta de la inmersiva (fondo, acento y placas) tras el último cambio de
  pista; `abrir_pantalla` la reinicia para aplicar al instante al abrir.
  La portada grande rota con `caratulas::rotar_grande(actual, anterior, nuevo)`
  y `CacheCaratulas::eliminar` suelta la antepasada (RGBA y tile del atlas)
  aunque estuviera pintada. El fundido de fondo de la inmersiva
  (`TransicionFondo`) vive en una capa hija absoluta con su propia
  animación: envolver todo el overlay en un `with_animation` con id por
  generación le cambia el id global a los descendientes y reinicia sus estados
  (el fundido de la carátula de la casetera volvía a empezar: parpadeo al
  cambiar de pista).
  `desplazamiento_sacudida_en` produce la oscilación amortiguada de 520 ms al
  cambiar/reiniciar pista y se aplica a las capas del casete (y a la casetera)
  con frames solo mientras dura; la cruz de brillo se pinta en canvas bajo la
  placa frontal solo en el casete suelto; el velo de hover de la carátula de la
  casetera anima su opacidad en 200 ms.
- **Selectores nativos**: `Raiz::dueno_dialogos` obtiene el HWND (o el
  identificador nativo cuando existe; `None` en Linux no revisado) de la mini si
  está abierta o de la ventana principal; todas las llamadas a
  `elegir_carpeta`, `elegir_imagen`, `elegir_listas` y
  `elegir_ruta_guardado` lo pasan como dueño para que Windows/Linux monten el
  diálogo sobre la ventana correcta.
- **Espaciados estándar S/M/L**: `tema::ESPACIO_S` (8 px), `ESPACIO_M` (12 px)
  y `ESPACIO_L` (16 px) son el único lugar donde se cambian los espaciados de la
  interfaz (reexportados en `comps::tokens`). S: entre botones, al borde de la
  ventana, entre líneas de texto de elementos distintos y del borde de menús a
  su interior. M: relleno de textos, filas de listas respecto a su contenedor y
  entre un deslizador y el elemento de al lado. L: entre rejillas, entre
  carátula y título y entre bloques. `PADDING_BARRA_TITULO`,
  `SEPARACION_ICONO_TEXTO` derivan de `ESPACIO_S`; sidebar, barra del reproductor, mini, menús, modales, listas,
  letras, edición y ajustes usan las tres constantes.
- **Zoom de interfaz**: `ajustes::EscalaInterfaz` (`P80` 0,8 / `P90` 0,9 /
  `P100` 1,0 por defecto / `P110` 1,1 / `P125` 1,25) vive en
  `Ajustes::escala_ui` y se aplica con `tema::aplicar_escala`; el selector de
  Ajustes es un desplegable (`DesplegableAjustes::Escala`) con las etiquetas en
  porcentaje; los valores antiguos `s`/`m`/`l` del config migran a
  `90`/`100`/`125`. `tema::escala_ui()` devuelve el factor vivo y
  `tema::escalar`/`escalar_con` lo aplican. `comps::tokens::px(valor)` es el
  `px` escalado que importan `ui/` y `comps/` (nunca el de `gpui`); `fu(valor)`
  da el `f32` lógico escalado y `a_diseno(valor)` devuelve a unidades de diseño
  una medida lógica (viewport, bounds, `layout.width`). Reglas para código nuevo:
  (1) lo que sale de `bounds`, `viewport_size`, offsets de scroll o eventos ya
  está en píxeles lógicos y no se envuelve en `px()`; si se compara con tokens,
  pásalo antes por `a_diseno`; (2) las APIs que emiten geometría de ejecución
  (pintura de canvas, `CajaDespliegue`, `Bounds::new`, `ScrollHandle::set_offset`,
  `window.resize`) usan `gpui::px` con valores lógicos o `fu(design)`; (3)
  `CajaDespliegue` y las estimaciones/medidas de texto de menús y desplegables
  van en unidades de diseño; (4) pixel art y marcos redondeados reciben
  `scale_factor × escala_ui()` para caer en la rejilla del dispositivo.
  `Raiz::aplicar_escala_ui` persiste, refresca ventanas y redimensiona la mini;
  `Ctrl +` / `Ctrl -` avanzan/retroceden la escala en principal y mini. Al
  crear la ventana principal, `window_min_size` y `calcular_bounds` usan el
  mínimo escalado; GPUI 0.3 no permite actualizarlo en caliente.
- **Ancho máximo de modales**: `modal_animado_con_fondo` da al wrapper animado
  `w_full()` dentro del padding `MARGEN_MODAL` del overlay, de modo que su
  `max_w_full()` resuelve contra un ancho definido y el panel nunca supera el
  ancho útil de la ventana. `panel_modal_con_acento` lleva `min_w(0)` para
  poder encogerse; el contenido interno debe ser flexible (sin anchos fijos
  mayores que el panel) y envolver o truncar.
- **Escala tipográfica S/M/L/Título**: todos los tamaños de texto y las
  medidas que dependen de ellos viven en `tema.rs` (reexportados en
  `comps::tokens`). El antiguo paso L (16 px) se integró en M y el antiguo XL
  pasó a ser L; solo quedan cuatro pasos:
  - `TEXTO_S` (12 px): textos secundarios, contadores, ayudas, notas, estado de
    letras y pie de letras.
  - `TEXTO_M` (14 px): texto base de filas, tarjetas, opciones, cuerpo,
    etiquetas, campos de texto, botones (`BotonRetro` Sm y Md), tooltips,
    globos de deslizadores, disparadores y opciones de desplegables, título de
    la barra de título, artista/tiempos de la mini, etiqueta `título · artista`
    del pie de letras, título de resultados de letras y avisos flotantes
    (`Aviso` y `AvisoEscaneo`).
  - `TEXTO_L` (18 px): cabeceras de modal, rótulos parallax, título de pista de
    la mini, título de la etiqueta del casete (`18 × k`), créditos, cabecera de
    la inmersiva y texto destacado de Ajustes.
  - `TEXTO_TITULO` (24 px): detalle, Bienvenida e inmersiva.

  Excepciones compactas con token propio: `TEXTO_BUSCADOR` (= M) con
  `ALTO_BUSCADOR` 28 px en la barra de título y el campo de porcentaje con
  `ALTO_CAMPO_COMPACTO` 20 px y texto M. Karaoke: `TEXTO_KARAOKE` 17 px y
  `TEXTO_KARAOKE_ACTIVO` 22 px (17 × 1,3 redondeado a píxel entero), con el
  ancho de línea derivado de `ESPACIO_L/M/S`. Título grande con parallax:
  `TEXTO_TITULO_PARALLAX` 24 px que crece con `AUMENTO_TITULO_PARALLAX` 0,5
  (24→36 px) dentro de `ALTO_TITULO_PARALLAX` 64 px. `TamanoBoton` usa M en Sm
  y Md, con `ALTO_BOTON_SM/MD` 28/32 px y `RELLENO_BOTON_SM/MD` 10/12 px; todos
  los botones de acción de las categorías y detalles usan `Sm` sin variante
  compacta (misma caja, texto e icono que el detalle de álbum), y
  `ALTO_BOTON_TEXTO_COMPACTO` 24 px solo fija el chip `BUCLE`.
  `Marquesina` usa M por defecto. Los interlineados se expresan en em
  (`INTERLINEADO_TITULO` 1,05; `INTERLINEADO_TEXTO` 1,4286;
  `INTERLINEADO_ETIQUETA_CASETE` 1,15; `INTERLINEADO_INSIGNIA` = 18/14) y se
  convierten a píxeles con `alto_linea(tamano, interlineado_em)`, que redondea
  igual que GPUI (`line_height_in_pixels().round()`); así las cajas y el texto
  quedan alineados. `alto_titulo_h4()` = `alto_linea(TEXTO_TITULO,
  INTERLINEADO_TITULO)` = 25 px. Insignias de contador: `ALTO_INSIGNIA` 22 px y
  línea `alto_linea(TEXTO_M, INTERLINEADO_INSIGNIA)` = 18 px (helper
  `insignia_contador` en `vistas.rs`). Tiempos: `ANCHO_CARACTER_TIEMPO` =
  `TEXTO_M × (8,2/14)` y `ANCHO_TIEMPO_MINIMO` = `TEXTO_M × (30/14)`; ancho de
  aviso `ANCHO_CARACTER_AVISO` = `TEXTO_M × 0,5`. La tarjeta de álbum separa
  título y artista 2 px (`GAP_TITULO_ARTISTA_ALBUM`) y mide `LADO_PORTADA + 42`.
  Escala de iconos (enteros, agrupada en cuatro tokens):
  - `ICONO_S` 14 px: acciones de la fila seek de la barra (cerrar cola,
    información, repetir y abrir inmersiva), contraer/expandir sidebar, botones
    de ventana (minimizar, maximizar/restaurar y cerrar) de la barra de título
    principal y topbar de la mini (chincheta, minimizar y volver). También la X
    de quitar carpeta, el corazón de créditos y el enlace de atribución.
  - `ICONO_M` 16 px: tamaño por defecto de la mayoría de la interfaz: barra de
    título principal (atrás, buscar, lupa, limpiar búsqueda y ordenar),
    cabecera de la inmersiva (quitar, información, letras, menú, minimizar y
    bajar), menús contextuales, botones de acción, filas (estrella, casilla,
    play, asas de arrastre), bocina de la mini, flechas de desplegables,
    traducir, carpetas de pestañas/listas, portada de lista sin carátula (32 px
    de caja) y botón normal (`BotonPixelado::nuevo`). Los iconos compactos
    antiguos de 16 px se integraron aquí.
  - `ICONO_L` 18 px: iconos de la sidebar (filas y acciones), controles de
    reproducción de la mini y de la barra, `BotonRetro` Md, recentrar letras,
    buscar letras, check del selector de color de Ajustes y curvas del casete
    `18 × k`.
  - `ICONO_REP` 22 px: solo los tres controles centrales de reproducción
    (anterior, play/pausa/aleatorio y siguiente) de la vista inmersiva
    (`BotonPixelado::reproduccion`); al abrir la pantalla completa heredan este
    tamaño.
  Cajas: botón normal 26 px (`LADO_BOTON_ICONO` = `ICONO_M` 16 + 2×5), pequeño
  22 px (`LADO_BOTON_ICONO_PEQUENO` = `ICONO_S` 14 + 2×4), grande 30 px
  (`LADO_BOTON_ICONO_GRANDE` = `ICONO_L` 18 + 2×6) y reproducción 34 px
  (`LADO_BOTON_ICONO_REP` = `ICONO_REP` 22 + 2×6); el play de barra e inmersiva
  amplía a 44 px (`AUMENTO_BOTON_PLAY` = 10) y `ALTO_SEEK`
  (= `LADO_BOTON_ICONO_PEQUENO`) es 22 px. `ALTO_BARRA_TITULO` es 38 px;
  `ALTO_CAMPO` 34 px, `ANCHO_CAMPO_PORCENTAJE` 40 px y `ALTO_DESPLEGABLE`
  26 px. `BotonRetro` usa `ICONO_M` (`Sm`) e `ICONO_L` (`Md`); `BotonPixelado`
  usa `ICONO_M` normal, `ICONO_S` pequeño, `ICONO_L` grande e `ICONO_REP`
  reproducción. En la mini, el transporte (anterior, play/pausa y siguiente)
  usa `ICONO_L` sobre caja de 36 px, la bocina usa `ICONO_M` en caja de 26 px y
  `ANCHO_COLUMNA_VOLUMEN` es 48 px (`36 + 2×6`). Estrellas, casillas y play de
  fila usan `ICONO_M` en cajas de `CAJA_ACCION_FILA` 30 px; la X de quitar
  carpeta usa `ICONO_S` en caja de `LADO_BOTON_QUITAR` 30 px. El ojo de hover
  de la carátula (`0,3 × lado_portada`, 32..84 px), el icono de curvas de
  portada (`0,15 × lado` en listas y `0,3 × lado_portada` en la inmersiva) y
  `cinta.svg` del casete no usan la escala fija: son relativos al elemento que
  cubren. Isotipo: `RELACION_ISO` 956/657,25, `ALTO_ISO` 17 px con `ANCHO_ISO`
  derivado y `ALTO_ISO_CREDITOS` 54 px con `ANCHO_ISO_CREDITOS` derivado. Todos
  los tokens de icono y caja son enteros; ninguna vista reescribe sus medidas a
  mano.
- **Medidas de barra y listas**: `tema::RADIO_TARJETA` es 12 px (esquinas
  izquierdas de la tarjeta principal y de la mini); `PADDING_BARRA_TITULO` (6
  px, como la cabecera de la inmersiva) alimenta `ALTO_BARRA_TITULO` (26 + 12)
  para que el relleno vertical de la topbar sea simétrico al horizontal; el
  sidebar usa `RELLENO_FILA` (6 px) en las cuatro direcciones de sus filas,
  deja esas filas a 6 px del borde (`cuerpo` con `p(6)` y `ancho_fila =
  ancho_lateral - 12`) como el carril de la mini y `PADDING_BARRA_TITULO` en su
  barra superior; contraído `ANCHO_LATERAL_CONTRAIDO` = 50 px, con los iconos
  centrados; las
  listas de pistas (álbum, artista, lista, canciones, favoritos y cola) se
  centran con `ANCHO_MAX_LISTA_PISTAS` (800 px) y los fantasmas de arrastre
  respetan ese tope. Las rejillas principales de artistas y listas también se
  centran a 800 px y usan 2 columnas cuando el ancho del contenido baja de 600
  px. El lector de letras usa `sombras_scroll_dinamicas_inset` con el fondo de
  la paleta en ambas pestañas. El resplandor del álbum en curso es
  `comps::tokens::sombra_resplandor_album` (doble sombra: 4 px al 65 % junto al
  borde y 8 px con 1 px de expansión al 32 %, mismo alcance que antes pero más
  intensa) aplicada a la portada de la rejilla y a la
  carátula grande del detalle cuando la pista en curso pertenece al álbum y
  está reproduciendo; el fondo `panel_alt` de la tarjeta en curso no lleva
  sombra. La rejilla de
  álbumes hace un pestañeo de opacidad al cambiar de columnas
  (`FundidoRejillaAlbumes` en `raiz.rs`, `MS_FUNDIDO_REJILLA_SALIDA` 110 ms /
  `MS_FUNDIDO_REJILLA_ENTRADA` 180 ms): mientras se redimensiona sin cambiar de
  columnas la rejilla queda estática; al cambiar las columnas pinta las viejas
  mientras baja la opacidad, las cambia al llegar a cero y sube con las nuevas;
  coalesce cambios durante la salida, reinicia la salida desde la opacidad
  actual si cambian al entrar, bloquea clics mientras dura, respeta
  `reduce_motion` y se olvida al salir de la vista para no animar un resize
  ocurrido fuera.

#### Segunda pasada de pulido (modales y movimiento reducido)

- `comps/overlays.rs` centraliza `MS_ANIMACION_MODAL` (160 ms),
  `MARGEN_MODAL` (24 px), `modal_animado(id, cerrando, panel, window, cx)` (velo
  fundido y cuadro con opacidad + escala 0.8↔1 aproximada escalando su hueco
  natural con `ease_out_quint`), `espera_animacion_modal(reduce)`
  (0 ms con movimiento reducido) y `caja_cierre_modal(cierre)` (pista «Esc» +
  X). `modal_animado_con_fondo(id, cerrando, FondoModal::{Animado, Fijo}, panel,
  window, cx)` permite clavar el velo a plena opacidad para relevar un modal por
  otro sin doble fondo: «Editar álbum» lo usa al cerrarse hacia «Fusionar con…»
  (`Fusion::esperando_editor`/`velo_fijo`) y la fusión al entrar con
  `FondoModal::Fijo`. `panel_modal()` pinta ahora `silueta_pixelada(panel, RECORTE_MODAL)` y
  un resalte superior de 2 px del acento al 50 % (`resalte_modal`), sin
  `rounded`/`border_1`; conserva la sombra suave. `boton_cerrar_modal` ya no
  envuelve la X en tooltip (sí conserva `aria_label`), `boton_cancelar` lleva
  icono de quitar y `boton_primario` recibe la `PaletaAlbum` del modal (acento y
  sobre-acento propios) y, con `destructivo`, usa el rojo de cerrar ventana
  (`ROJO_CERRAR_VENTANA` + `ICONO_CERRAR_HOVER`) e icono de eliminar.
- Cada modal compone `modal_animado(format!("<nombre>_{generacion}"), cerrando,
  panel, window, cx)`: formulario de lista, atajos, información de pista, ajustes
  (y su diálogo interno), editor de pista/álbum, fusión, «Letras encontradas» y
  la confirmación de borrado. El id incluye la generación para que GPUI reinicie
  la animación en cada apertura/cierre.
- Foco: `DialogoEliminar` añade `foco_cerrar`; `Tab`/`Shift+Tab` recorren
  Cancelar → Confirmar → X, `Enter`/`Espacio` activan el enfocado (la X
  cancela) y `Esc` cancela. La confirmación pinta título dot-matrix en acento
  (o peligro si es destructiva), «Esc» + X y 430 px de ancho.
- Movimiento reducido: `Raiz::abrir_pantalla` abre la inmersiva con
  `cx.reduce_motion()` directamente en `Abierta` y `progreso_pantalla = 1.0`;
  el bucle de frames de `encolar_frame_pantalla` salta a 1.0/0.0 y cierra en
  un frame; `fijar_objetivo_inclinacion`/`reposar_inclinacion` no arrancan y
  `reproducir_cola_actual` no inicia la sacudida con movimiento reducido.
  `espera_animacion_modal(cx.reduce_motion())` se usa en los cierres de
  formulario, atajos, información, ajustes, editores, fusión y letras.
- Las mejoras pendientes y las reglas de pulido viven en `AGENTS.md`.

#### Notas de pulido de la interfaz

- **Barra de scroll** (`comps/scroll.rs`): `BarraScroll` acepta acento, modo
  `VisibilidadBarra::{AlPasar, AlAcercarse}` y `respetar_bloqueo()`. Usa dos
  hitboxes (contenido y franja de 16 px), cursor flecha en la franja, grosor
  animado 2→6 px (`MS_GROSOR = 140`), fundido 180 ms y arrastre del rodillo con
  `offset_para_posicion`/`offset_para_arrastre`, ambos con pruebas puras.
  `RuedaSuave` registra su propio hitbox y solo atiende si
  `should_handle_scroll` lo da por visible (las capas `.occlude()` de detrás,
  como la vista inmersiva o un modal, no le roban la rueda); además
  `respetar_bloqueo()` ignora la rueda cuando el render de la raíz fija
  `fijar_bloqueo_rueda(true)` con un modal, menú, orden o bienvenida abiertos.
  `muestreo_scroll(handle, callback)` entrega el offset en prepaint
  mediante `window.defer` para repintar solo cuando el cuerpo se mueve.
  `BarraScroll::con_inset_superior(ALTO_BARRA_TITULO)` reserva el alto de la
  topbar para que carril y rodillo empiecen debajo de ella; las sombras se
  montan entre contenido y barra (`lista_virtual[_con_tope]` recibe
  `tope_superior`, que en la rejilla de álbumes suma `MARGEN_GRILLA`).
  `sombra_superior_bajo_barra` arranca con `color_sombra_bajo_barra`, el mismo
  `fondo` al `ALFA_BARRA_TITULO` con que termina la barra, y funde a
  transparente sin corte.
- **Títulos con parallax**: `comps/overlays.rs::TituloParallax` replica el
  título grande de 64 px de Ajustes y Atajos (avance 0..64, opacidad
  `0.85 · (1-progreso)`, desplazamiento `0.5 × avance` y rótulo con fundido de
  220 ms). GPUI 0.3 no ofrece `transform/scale` en `Styled`: la escala 1→1.5 se
  aproxima con el tamaño de fuente dentro de la franja fija (sin reflujo del
  cuerpo), con `line_clamp(2)` en título grande y rótulo; este va en un
  contenedor `flex_1().min_w(0)` para no tapar la X. `registrar` solo pide
  repintado si cambia el avance o el rótulo y se reinicia al abrir/cambiar
  pestaña en Ajustes.
- **Desplegables de Ajustes**: idioma y categoría inicial son disparadores de
  ancho calculado por el texto más ancho de sus opciones (`ancho_trigger_desplegable`:
  texto + relleno + flecha) con icono de traducir en idioma y descripción debajo,
  26 px de alto, texto de 14 px (`TEXTO_M`) y flecha de 16 px; el panel mide el texto más
  ancho más sus rellenos (`ancho_panel_desplegable`), opciones de 28 px, texto
  14 px, se alinea al borde derecho del disparador, abre sobre una capa de fondo
  que cierra al clic fuera y se coloca encima o debajo del disparador con
  despliegue por máscara de 200 ms y desmontaje a los 140 ms (120 ms de fundido
  + 20 ms de margen). En modo
  teclado el disparador pinta `anillo_foco_pixelado` y es `focusable()`. El
  teclado usa `Enter`/`Espacio` para abrir (no las flechas),
  flechas/`Home`/`End` para recorrer con `mover_seleccion`, `Enter`/`Espacio`
  para elegir y `Esc` para cerrar devolviendo el foco al disparador;
  `Tab`/`Shift+Tab` cierran y salen recorriendo el panel. Al abrir con teclado el
  foco queda en la opción inicial; se guardan los handles de foco en
  `EstadoAjustes` y el overlay se monta sobre el modal para no quedar
  recortado por el scroll.
- **Selector de nivel de color**: las tres tarjetas (`focos_nivel`) son
  `focusable()` y muestran `anillo_foco_pixelado` al enfocarse en modo teclado;
  `Tab`/flechas recorren el modal en el orden visual (colores → áreas si
  Personalizado → resplandor → asociaciones → zona de peligro → X; en Carpetas
  las acciones de carpetas; en App créditos (enlaces) → actualizaciones),
  sin bucles locales; `Enter`/`Espacio` aplican el nivel con
  `fijar_nivel_colores`; los cuatro interruptores de área (`Interruptor` con
  `enfocable(personalizado)`) se añaden al recorrido de foco y se alternan con
  `Enter`/`Espacio` solo cuando Personalizado está activo. Toda la tarjeta
  horizontal de cada ajuste con interruptor alterna con el mismo `on_click`
  (enfocando su `Interruptor`), y `Interruptor` detiene la propagación al
  pulsarse para no alternar dos veces; los botones dentro de una tarjeta con
  interruptor (asociar, buscar actualización) cortan su clic.
- **Pestañas de Ajustes**: `General`, `Carpetas` y `App` usan el diseño de pestañas de
  letras (fila centrada, padding 14×8, gap 6, borde inferior de 2 px, texto 12
  px medium, hover/foco opaco y anillo de foco pixelado en modo teclado).
- **Foco de modales**: Ajustes, Atajos e Info de pista enfocan su panel al
  abrirse y guardan el foco previo para restaurarlo; `Tab`/`Shift+Tab` atrapan
  el foco en cada modal con la X como último tab stop (Ajustes y su diálogo,
  Atajos/Info, formulario, editores, fusión y resultados de letras) y el diálogo
  interno de Ajustes añade X con pista «Esc» (`caja_cierre_modal`). Atajos/Info
  mueven el cuerpo con flechas/`PgUp`/`PgDn`/`Home`/`End`. Durante la edición
  (formulario, editores, fusión y buscador de letras) no se enciende el modo
  teclado. `fijar_bloqueo_rueda` se activa con modal/menú/orden/bienvenida y
  `RuedaSuave::respetar_bloqueo` (listas, detalles y karaoke) ignora la rueda de
  fondo mientras el modal o menú conserva la suya. `comps/foco.rs::
  observar_foco` anota los bounds del control enfocado (botones, interruptor,
  disparadores/deslizadores de Ajustes y campos de edición) y
  `seguir_foco_modal`/`desplazamiento_al_foco` (prueba pura) desplazan el scroll
  del cuerpo 12 px de margen en el cuadro siguiente, solo si el foco pertenece
  al contenido desplazable. La bienvenida tiene `track_focus`, captura de
  teclado, foco inicial, `Tab`/`Shift+Tab` por `focos_bienvenida` (solo visibles)
  con anillo, `Enter`/`Espacio` y `Esc` bloqueante.
- **Inmersiva**: cabecera con arrastre en título y hueco izquierdo, botón
  minimizar (solo sin barra nativa), bajar solo (`cerrar_pantalla`) y X con
  `quitar_cola`; todos los botones de cabecera y repetir a medida normal.
  Transporte grande con play `ampliar(AUMENTO_BOTON_PLAY)`; seek/transporte/
  volumen en tres filas (620 y 360 px máximos) y volumen horizontal inline con
  bocina que silencia y rueda `paso_volumen`, sin popup vertical. El menú de
  pista se ancla al rectángulo de su botón.
- **Mini**: carril izquierdo con bocina arriba y transportes apilados
  (anterior, siguiente, play), algo mayores que los grandes de la barra, o carril
  vertical + porcentaje cuando se despliega; relleno `RELLENO_COLUMNA_MINI` de
  6 px simétrico (el ancho del carril es el botón de transporte + 2×6); tarjeta central solo con título/subtítulo y seek al pie; topbar
  con isotipo arrastrable, minimizar sin barra nativa y X a `maxi`; colores del
  isotipo con `barra_titulo::colores_iso`; posición guardada también con
  `observe_window_bounds` ignorando bounds maximizados/alterados. `Esc` recoge
  el carril y devuelve el foco a la raíz.
- **Lector de letras**: pestañas Sincronizadas → Del Archivo con borde inferior
  de 2 px, hover/foco opaco y atenuación 45 % solo en el texto de archivo sin
  letra; karaoke con píldora de acento, texto sobre-acento grande y líneas
  normales tenues, con `ESPACIO_S` entre líneas y en el relleno de cada línea,
  cursor con `hover_fila()` y centrado con las medidas reales
  de `on_children_prepainted`; barra de estado centrada con BUSCAR de solo
  icono grande; atribución LRCLib (o `LETRA DEL ARCHIVO` sin enlace) bajo las
  líneas y etiqueta de pista con marquesina. Con letra incrustada sincronizada,
  `DEL ARCHIVO` muestra el aviso y el botón «Ver sincronizada» (pasa a
  `SINCRONIZADAS`) en lugar de las líneas. El karaoke usa
  `VisibilidadBarra::AlAcercarse`.
- **Editores y fusión**: `editor_scroll` y `fusion_albumes_lista` tienen
  `ScrollHandle`, `RuedaSuave` (id por generación), `BarraScroll` con acento,
  sombras y muestreo; el relleno de 20 px vive dentro del contenido para que el
  scroll vaya a sangre hasta el borde del panel y el pie de acciones quede fijo.
  `fusion_albumes_lista` enlaza `track_focus` con `foco_lista`: `Tab`/flechas
  enfocan el cuadro entero (marco de acento), `Enter` activa el cursor por
  filas (`mover_cursor`, `desplazamiento_a_visible`), `Esc` sale al panel
  general y solo entonces se recorren los demás controles; las opciones de
  carátula disponibles entran en el ciclo con anillo de foco. El orden de
  foco sigue el visual: carátulas (origen → destino disponibles) → buscador →
  lista → Cancelar → Aceptar → X. El editor
  observa sus campos y sigue el foco con `seguir_foco_modal` al tabular. Los
  campos editables usan `campo_texto_sin_marco` dentro de su envoltorio con
  borde/fondo y `.px(ESPACIO_M)` (evita el doble borde y deja el texto con el
  mismo aire lateral que `campo_texto`); `campo_texto` conserva su marco para
  usos sueltos.
  campos largos salen de `0..campos.len()-2` y los cortos de
  `campos.len()-2..` (en pista 4+2 y en álbum 3+2): solaparlos duplicaba ids de
  `InputBase` y el `GlobalElementId` de accesibilidad (`editor_album_genero`).
  La suscripción del buscador de fusión atiende solo `InputEvent::Change` y
  muta `this` directamente (nunca `WeakEntity::update`/reentrada): el `Focus`
  emitido al enfocar el campo o un `Change` síncrono abortaba con «cannot
  update Raiz while it is already being updated».
- **Créditos**: isotipo de 54 px con las tres capas y `colores_iso`, fila
  `RETROLY` + versión y easter egg de la cinta con máquina de estados probada
  (`Visible → Ocultando → Oculta → Mostrando → Visible`, 250/1000 ms).
- **Mica Alt en caliente**: `utils/ventana.rs::aplicar_fondo_ventana` y
  `ui/arranque.rs::fijar_mica_ventana` reaplican el fondo al alternar el
  ajuste (con `cx.refresh_windows()`) o cambiar la apariencia del SO; el tinte
  translúcido de cuerpo/barra se decide en `render` con `efecto_mica`; en Linux
  es no-op (`//NoRevisadoLinux`).
- **Marquesina**: animación en bucle (`Animation::repeat`) con espera inicial
  de 1200 ms, salto cada 130 ms por carácter con `floor`, pausa final de
  2000 ms y reinicio; respeta movimiento reducido truncando el texto. La base y
  el bloque medido usan `whitespace_nowrap()` para que el título de la tarjeta
  de álbum no se parta en dos líneas al activarse en hover.
- **Sombras de scroll delante del contenido y detrás del rodillo**: las sombras
  se montan entre el contenido y `RuedaSuave`/`BarraScroll` (en
  `lista_virtual[_con_tope]`, detalles, cola, editores y fusión).
- **Barra del reproductor**: la fila de seek va antes de la fila de transporte,
  siempre visible mientras hay pista y oculta entera sin pista; el padding
  vertical de la barra vive en la fila del transporte, que tiene alto fijo
  (`ALTO_FILA_TRANSPORTE` = portada 40 + 2×6, más 2×6 de relleno) para que el
  transporte no crezca ni se mueva al aparecer la pista; el relleno horizontal
  de la barra es el mismo `RELLENO_BARRA` (6 px), y la fila de seek solo aporta
  su aire superior (`ESPACIO_SOBRE_SEEK` = 6 px), sin aire inferior. La barra
  es absoluta dentro de la columna derecha (`Raiz::vista`), ancho máximo
  `ANCHO_MAX_BARRA_FLOTANTE` (4 carátulas de la grilla + sus huecos) y tope
  `ANCHO_RELATIVO_TOPE_BARRA_FLOTANTE` (90 % de la columna) centrado,
  `ESPACIO_S` abajo, radio `RADIO_TARJETA`, borde de 1 px y
  `sombra_barra_flotante()`; en Windows su fondo es
  `panel_traslucido(ALFA_BARRA_FLOTANTE)` (90 % opaco, deja ver el contenido de
  la página, sin Mica), y lleva `backdrop_blur(DESENFOQUE_BARRA_FLOTANTE)` con
  el backport local Windows-only del PR #999 de `zed-industries/gpui`: el
  núcleo `vendor/gpui` añade `BackdropBlur`/`Styled::backdrop_blur`/
  `Window::paint_backdrop_blur`, segmentos y barreras en `Scene`, y
  `vendor/gpui_renderer_d3d11` añade `directx_blur.rs`, los shaders
  `backdrop_blur_*` (downsample, gaussian y composite), copia del backbuffer y
  el pipeline D3D11. `vendor/gpui_renderer_wgpu` solo incorpora el brazo no-op
  de `PrimitiveBatch::BackdropBlurs` para que Linux compile; en Linux la barra
  es `panel()` opaco y sin blur. Igual que el PR original, en una ventana con
  fondo transparente la zona desenfocada se pinta opaca (comprobar con Mica).
  `occlude()` evita que la rueda/el clic atraviesen al contenido; el popup de volumen y los
  menús siguen saliendo por encima al no llevar `overflow_hidden`. El sidebar
  queda a todo el alto. Los scrolls no virtuales y la rejilla de álbumes suman
  `alto_reserva_barra()` al final del contenido; los `uniform_list` de
  artistas/canciones/favoritos/listas/cola conservan su viewport completo (GPUI
  no admite relleno inferior desplazable en `uniform_list`).
- **Inmersiva**: filas seek → transporte grande → volumen horizontal inline,
  con el seek bajo letras/casetera y el volumen bajo los botones. Anterior,
  play y siguiente miden lo mismo en barra e inmersiva (`grande().ampliar(
  AUMENTO_BOTON_PLAY)`). Ese grupo repetido se anima entre barra e inmersiva:
  `bounds_transporte_barra` / `bounds_transporte_pantalla` guardan sus centros y
  `factor_transporte_pantalla` (250 ms con 30 ms de retardo y `ease_out_back` al
  abrir, dentro de los 280 ms de la lámina; 220 ms al cerrar, dentro de los 220
  de bajada) desplaza el grupo con `left`/`top` relativos hasta su sitio, sin
  salto al terminar. La cabecera
  tiene arrastre en título y hueco izquierdo, minimizar/bajar/X con
  `quitar_cola`, botones a medida normal y el menú de pista anclado a su
  botón; `focos_pantalla` y `Tab`/flechas recorren el orden nuevo. El overlay
  se pinta antes de popups/menús/modales en `Raiz::vista`, así el menú de pista
  queda por encima de la capa inmersiva; el título de la casetera usa
  `Marquesina` a 24 px (`TEXTO_TITULO`) centrada.
- **Barra del reproductor**: la zona izquierda mide su ancho real con
  `ancho_info_barra` y `Marquesina::hasta(ancho_textos_barra(..))`; el bloque
  clicable se ciñe al contenido (portada + textos) y solo llega al transporte
  cuando el texto lo supera, con fondo `paleta.hover()`. Cada línea solo avanza
  con hover sobre ese bloque (`activar(hover_info)`).
- **Deslizadores**: `comps/deslizador.rs` define `SliderSize`:
  `Sm` = pista 3 px y thumb 20×12; `Md` (`.mediano()`, seek inmersivo) = pista
  4 px y thumb 24×15. El thumb es solo `silueta_pixelada(acento, 4)` +
  `franja_brillo` al 30 % hacia blanco, sin borde ni sombra, con
  `group_hover` 1.15× sobre posición absoluta. El relleno va con
  `linear_gradient` (90° horizontal / 0° vertical ascendente) desde
  `inicio = mix_rgb(panel_alt, acento, 0x66/255)` hasta el acento; el tramo
  vacío es `panel_alt` de la paleta en oscuro e `inicio` en claro. Se pasa con
  `.carril_paleta(panel_alt)` en barra, inmersiva y mini (sin él cae al
  `panel_alt` del tema). `lineas_desde_delta` acepta `Pixels` (50 px/línea) y
  fracciones; la rueda arriba adelanta/sube y abajo retrocede/baja, mientras
  que el trackpad invierte el signo en `lineas_rueda` (dos dedos arriba
  retrocede/baja y abajo adelanta/sube)
  (`delta_progreso_rueda`, `rueda_progreso`, `rueda_volumen` con
  acumulador `acumulador_rueda_volumen`). El porcentaje de volumen editable usa
  un `InputState` real con `InputBase` compacto (barra, inmersiva y mini),
  caret y selección, `Enter`/`Esc` y validación en `Blur`/`PressEnter` con
  `porcentaje_desde_texto`; tiempos con `reproductor::ancho_tiempo` (30 px
  mínimos y 8,2 px/carácter, alineados hacia el carril) a 14 px (`TEXTO_M`). Todo `InputBase`
  (buscador de la barra, `campo_texto` y porcentaje editable) lleva
  `.flex().items_center()`: sin `.flex()` el `Input` interno no llena el alto
  del marco y el texto/placeholder queda pegado arriba. La selección de texto
  usa la paleta activa mediante `comps::campo::fijar_seleccion_input` (fija
  `InputEditorStyle::selection` al acento de la paleta con alfa 0,25), aplicado
  en `campo_texto`, `campo_texto_sin_marco`, `campo_porcentaje` y el
  buscador de la barra de título. `campo_texto_sin_marco` omite borde/fondo
  para los envoltorios que ya los pintan (fusion, editores y formulario).
  Los estados vacíos con búsqueda (`estado_con_quitar_busqueda`) centran el
  bloque de mensaje/ayuda y el botón «Quitar búsqueda» justo debajo, sin un
  `flex_1` interno que lo empuje al fondo. En el sidebar, `Raiz::sidebar_hover`
  tiñe con el acento el icono, texto, recuento y pista de la fila expandida
  bajo el puntero; la categoría seleccionada conserva su color de resalte. El globo de atajo de
  los carriles se pinta con `deferred`: solo existe mientras el carril tiene el
  foco en modo teclado, desaparece al pasar el foco a otro control con `Tab` y
  se dibuja después de todo el contenido (no lo recorta el `overflow_hidden` de
  la fila de seek de la barra ni queda detrás de la tarjeta de la mini). Los
  textos de los globos son solo el comando (`Ctrl + ← / →` y `Ctrl + ↑ / ↓`).
- **Casetera e inmersiva**: las proporciones son fijas (`lado_portada_base =
  alto*0.32`, portada ×0.9, reels a los lados con `separacion = base*0.06` y
  `carrete = base*0.48*0.95`, casete `alto*0.45` tope 400, relleno 8 % y
  horizontal ×1.5, margen lateral 40). La carátula va al centro con marco de
  acento (`medidas_marco_en_escala(10, 3)`), velo de hover negro/blanco al 50 %
  solo sobre la foto e icono de ojo `0.3×` (32..84). Título dot-matrix 24 px
  (`TEXTO_TITULO`, línea 25 de `alto_titulo_h4()`), subtítulo 14 px tenue con «—». El panel mide `rounded(16)`
  (`RADIO_CASETERA`) y la sombra de vúmetro se pone en
  el propio panel (`.shadow`), no como capa hija encima: así queda detrás del
  vidrio. La cabecera usa padding 6/6; los huecos de arrastre
  (`pantalla_acciones_izquierda/derecha` y `pantalla_titulo`) llevan
  `h(px(ALTO_CABECERA))` explícito y `.occlude()` además de
  `window_control_area(Drag)`. Un `h_full()` en una fila de alto automático
  puede medir 0 y entonces el hit-test devuelve `HTCLIENT` en vez de
  `HTCAPTION`. Las filas inferiores: seek máx. 620 con `px 10`,
  transporte grande y volumen máx. 360 con `px 12` y `pb 12`.
- **Letras**: las pestañas (Sincronizadas → Del Archivo) muestran anillo y
  hover/foco opacos; el karaoke detecta scroll manual comparando offset
  esperado/automático, pausa 4 s, muestra arriba/abajo el botón flotante
  `subir`/`bajar` de 22 px (`foco_subir_letras`) según dónde quede la línea
  activa, admite flechas/`Home`/`End`/`RePág`/`AvPág`/`Enter` en
  `foco_letras_scroll` (`teclado_letras`, `mover_cursor_letras`) y la atribución
  usa cursor `PointingHand`.
- **Mini**: porcentaje editable con `InputState` real y foco
  `foco_porcentaje` (tab stop); el carril desplegado recibe foco desde la
  bocina, `Esc` devuelve el foco a la raíz y el observador de bounds guarda la
  posición ignorando maximizado/tamaño alterado. El carril izquierdo
  (`ANCHO_COLUMNA_VOLUMEN` = transporte de 36 px + 2×6 = 48) es
  sólido (`paleta.panel` o `panel()` del tema) y la carátula de fondo solo ocupa
  la tarjeta derecha, con `rounded_tl` y bordes izquierdo/superior; el título
  usa `Marquesina` 18 px (`TEXTO_L`) centrada (`hasta(ANCHO_MINI - ANCHO_COLUMNA_VOLUMEN -
  2×ESPACIO_M)`), el artista va a 14 px y la fila de tiempos lleva `px ESPACIO_M`. La topbar
  mide `ALTO_BARRA_TITULO` (38 px), con `PADDING_BARRA_TITULO` (6 px) y los
  botones de ventana (chincheta, minimizar y volver) a 26 px con glifo
  `ICONO_S` separados por `SEPARACION_BARRA_TITULO` (6 px, `ESPACIO_S`), igual
  que la barra de título principal; la fila de seek queda a `MARGEN_MINI`
  (`ESPACIO_S`, 6 px) del inferior. La chincheta
  recupera el tooltip inferior. La ventana se crea con `is_resizable: false` e
  `is_minimizable: false` y título «MiniRetroly» (tamaño fijo). Al abrirla se
  oculta la principal (`ocultar_ventana`; en Linux `unmap_window`) y al cerrarla
  `Raiz::volver_de_mini` muestra la principal de inmediato (`map_window` + foco en
  Linux) y destruye la mini
  en un tick diferido (`cx.spawn` + timer 1 ms): si la mini se cierra desde su
  propia X/`Esc`, su ventana está en la pila de actualización y
  `AnyWindowHandle::update` no la encontraría, dejando ambas visibles. El
  `on_window_should_close` de la mini devuelve `false` y programa la vuelta;
  así la X, `Esc` y `WM_CLOSE` dejan solo la principal visible. En Linux la
  topbar de la mini solo muestra la chincheta (X/minimizar los aporta el marco
  nativo del gestor; no se enfocan en Tab). En Linux la
  posición y el monitor se eligen con los monitores de RandR 1.5
  (`utils::ventana::monitores_x11`/`monitor_para_bounds`/`identificador_pantalla_ventana`,
  id `x11:<nombre>`), porque GPUI 0.3 expone en X11 una sola pantalla que es la
  unión de todos los monitores y su UUID es cero.
- **Modales de la prioridad media**: `Raiz::paleta_modal` devuelve
  `paleta_interfaz` con la vista inmersiva cerrada y la paleta de la pista en
  curso (`paleta_pantalla`, respetando «Colores en reproducción» y
  «Fondos de color») cuando la inmersiva está abierta; la usan Atajos,
  Información, Letras encontradas, editores, fusión, formulario, confirmación y
  el menú de opciones de la pista (`ColoresMenu`: panel, borde, texto, acento y
  hover `paleta.hover()`). Con la inmersiva cerrada, el menú de pista abierto
  desde la barra (`OrigenCancion::Reproductor`) y el modal de información de
  la barra usan `paleta_reproduccion`.
  `panel_modal_con_acento(Hsla)` pinta el
  resalte con el acento de la vista (Ajustes sigue en tema); `panel_modal` usa
  `max_h_full`/`min_w` y `alto_modal(window, tope)` calcula el tope (680
  Ajustes, Atajos, Información, editores, formulario y confirmaciones; 560
  Fusión; 580 letras) contra el viewport (alto útil = viewport − 2×24 px).
  Atajos, Información, editores, Fusión, «Letras encontradas» y formulario usan
  ese tope con scroll interno (`RuedaSuave` + `BarraScroll` + sombras); la
  confirmación y el formulario envuelven su cuerpo en un scroll nuevo cuando no
  tenían uno. El editor de metadatos mantiene la carátula fija y desplaza el
  formulario; el formulario de lista desplaza carátula + campo. `modal_animado`
  deja de forzar el tamaño natural medido al terminar la apertura para que el
  panel pueda encogerse con la ventana sin perder los 24 px de margen.
  `cabecera_modal` y `titulo_modal` (`line_clamp(2)`) unifican título/Esc/X con
  el contenido `flex_1().min_w(0)`. Ajustes y Atajos no llevan borde bajo su
  cabecera; `acciones_modal` y el pie del editor no llevan borde superior. GPUI
  0.3 no tiene transformación de escala en `div`; `modal_animado` aproxima el
  0.8↔1 escalando el hueco natural del panel junto con la opacidad.
- **Resalte del sidebar**: `ui/sidebar.rs` pinta un único fondo absoluto tras
  las filas (una `silueta_pixelada` de `ancho_fila` ×
  `alto_linea(TEXTO_M, INTERLINEADO_TEXTO) + 2·RELLENO_FILA`; las filas fijan
  ese alto y `flex_shrink_0` para que el layout no las encoja con poco espacio
  cuando el zoom sube, pues el resalte calcula su `top` con ese mismo alto y se
  desalinearía en las filas inferiores) y mueve su `top` con `with_spring` y un id estable
  (`resalte_categoria_sidebar`, `SpringConfig::new(987., 62.8, 1.)`, crítico
  ~200 ms): al cambiar de categoría conserva posición y velocidad y
  `reduce_motion` salta al destino. El objetivo es
  `transicion_categoria.destino` si hay salida pendiente, para que el resalte
  se mueva al pulsar y no espere los 80 ms de salida de la página; las filas
  conservan su propio fondo de hover (desactivado en la seleccionada) y no se
  pinta resalte si la categoría no está visible.
- **Confirmación de borrado**: `DialogoEliminar` tiene `cerrando`,
  `generacion` y `permanente`; el id de `modal_animado` incluye la generación,
  la salida espera `espera_animacion_modal` y la acción se ejecuta al desmontar.
- **Movimiento reducido y bucles frame-driven**: `alternar_barra_lateral` salta
  al ancho/opacidad final, `paso_seguimiento_letras` y `RuedaSuave` aplican el
  destino sin animar, y `transicion_fondo` se omite con `reduce_motion()`.
- **Hover de menús**: `menus.rs::fondo_hover_menu` usa
  `with_spring(SpringConfig::new(625., 50., 1.), 0/1)` (~200 ms) para el fondo;
  el foco de teclado pinta el fondo directo. Los `on_hover` deben ser únicos
  por elemento (GPUI hace `debug_assert!` si se llama dos veces): por eso el
  tooltip va en un envoltorio propio cuando el elemento ya escucha hover.
  `MenuLista` reutiliza `item_menu_visual`, `fondo_hover_menu` y el panel de
  6/4 px como los menús de pista/álbum; los paneles de menús, submenús, orden,
  opciones y los desplegables de Ajustes comparten `sombra_menu()`. Los
  desplegables de Ajustes actualizan `desplegable_resaltado` al hover y animan el
  fondo con el mismo resorte. `ColoresMenu` de la interfaz toma panel, borde
  y hover de `paleta_interfaz_estatica()` (`paleta.panel_menu()`,
  `paleta.borde`, `paleta.hover()`), igual que `colores_menu_cancion` en
  reproductor/inmersiva; `PaletaAlbum::panel_menu()` mezcla el panel de la paleta
  al 50 % con `tema::panel()` para atenuar el tinte. El cuadro de orden usa
  `paleta_interfaz` para el panel/borde y el hover de sus opciones, y los
  desplegables de Ajustes/Bienvenida usan `PaletaAlbum::del_tema().hover()` para
  el hover de opciones y disparadores. `ColoresMenu` toma el texto tenue de
  la paleta (`paleta.texto_tenue`) para que el menú de la interfaz y el del
  reproductor se lean igual. `paleta_interfaz_estatica()` devuelve la paleta
  completa de la pista en curso fuera de las páginas adaptadas (no solo sus
  superficies), así los menús de las demás categorías, listas y cola usan el
  mismo texto tenue que el detalle del álbum. Si la paleta del menú es la del
  tema (`texto_tenue == tema::texto_tenue()`), `color_texto_menu` usa
  `tema::texto()` (el texto claro) en vez del tenue.
- **Despliegue por máscara**: `comps::overlays::panel_desplegable(panel, id,
  clave_medida, generacion, cerrando, CajaDespliegue, window, cx)` abre el panel
  con una máscara que crece desde `CajaDespliegue.esquina`; `avance_despliegue`
  lleva el ancho del 50 % al 100 % en el primer 60 % del recorrido, el alto del
  30 % al 100 % hasta el 90 % y la opacidad del 20 % al 100 % en el 30 %
  (`OutCirc`; `MS_ANIMACION_MENU`), y al cerrar mantiene el tamaño y funde con
  `opacidad_cierre` en `MS_CIERRE_MENU`. La sombra, el fondo, el borde y el
  radio viven en la caja exterior con `overflow_hidden` (la sombra propia no la
  recorta el `overflow`); el panel debe tener un único hijo de ancho fijo,
  `flex_shrink_0`, sin fondo ni sombra y alineado por la caja a la esquina. El
  alto real del hijo se mide con `on_children_prepainted` y es el tope de la
  máscara; `clave_medida` debe ser estable mientras el panel siga montado
  (sobrevive al cambio de `generacion` del cierre), `alto_estimado` es el alto
  total de respaldo y `borde` suma los dos bordes al alto medido; la referencia
  inferior del anclaje es `arriba + alto_estimado`. GPUI 0.3 recorta en
  rectángulo, así que el redondeo visible lo pinta la caja exterior. Lo usan los
  menús de pista/álbum/lista, los submenús, el cuadro de orden y los
  desplegables de Ajustes y Bienvenida.
- **Tooltips anclados**: `TooltipsRoot` (plugin de `gpui_base::Root`) monta un
  `TooltipOverlay` por ventana y lo registra en un mapa thread-local por
  `AnyWindowHandle`; `TooltipAnclado` (trait sobre `Stateful<Div>` en
  `comps/controles.rs`) captura los bounds con un `canvas` absoluto y usa
  `TooltipRequest`/`Positioner` (`Placement` opcional: Right en sidebar,
  Bottom en orden/búsqueda/mini, Top en opciones de orden, automático en el
  resto). No usar el `.tooltip()` nativo de GPUI 0.3 si importa el anclaje: lo
  coloca en el cursor. `Aviso` y `AvisoEscaneo` comparten `render_avisos`
  en la raíz principal y `vista_pantalla` (sin duplicar nodos), se apilan 36
  px y se truncan al 92 % en ventana estrecha. Su fondo es `panel_alt` sólido
  (sin translucidez ni desenfoque).
- **Teclado por secciones y modales**: `comps/foco.rs` define las acciones
  `AreaSiguiente`/`AreaAnterior` y `evento_tab(atras)`; `arranque.rs` las
  rebinda en `Root` después de `gpui_base::init` para que `Tab`/`Shift+Tab`
  lleguen a `Raiz::manejar_tecla` en vez de que `Root` los consuma con su orden
  lineal. `Raiz` declara `seccion_de_foco`/`handles_seccion`/`alternar_area`/
  `mover_foco_seccion`: `Tab` salta entre sidebar, contenido, barra de título y
  reproductor y las flechas recorren en ciclo los controles de la sección
  activa; en contenido mueven el cursor de lista/cuadrícula y `Enter` lo activa.
  El sidebar conserva el foco al cambiar de categoría (clic sintetizado de GPUI
  al soltar `Enter`) y los transportes anterior/play/siguiente de la barra son
  focos propios (`foco_anterior_barra`, `foco_play_barra`,
  `foco_siguiente_barra`). `Mini`, la bienvenida y la inmersiva atan las
  mismas acciones a su raíz.
- **Modales y Ajustes**: `boton_cerrar_modal` exige la
  paleta de la vista (Ajustes usa `PaletaAlbum::del_tema()`); las pestañas de
  Ajustes están dentro del scroll y las tarjetas de área de `Personalizado`
  animan su alto 0 ↔ `ALTO_TARJETAS` (4×84 + 3×6) en 200 ms con
  `ease_out_quint` y `generacion_tarjetas`. `BotonRetro::icono_derecha` añade
  el icono de enlace (`RUTA_ICONO_ENLACE`) usado en créditos. `Interruptor`
  usa `tema::borde()` apagado, `tema::panel()` como bolita encendida y un marco
  pixelado de 2 px con `pista_activa` (acento) y 2 px de holgura interior
  respecto a cada extremo; la bolita mantiene su tamaño y solo cambia de color:
  apagada usa `pista_activa` y encendida `thumb`; el `BUCLE` pasa los colores `paleta.panel_alt`/`paleta.panel` y vive en un chip
  con fondo `paleta.panel` (hover `paleta.hover()`).
- **Alineado de botones**: `BotonRetro` baja la etiqueta con
  `desfase_vertical_optico_texto` (0,05 em en Kode Mono: GPUI centra la caja de
  línea y deja la altura de mayúscula algo alta). Si la etiqueta está vacía no
  monta el texto ni su `gap`, y mueve la separación al relleno horizontal para
  centrar el icono sin cambiar el ancho del botón. Los iconos SVG llevan
  `flex_shrink_0`; `BotonPixelado` ya centra el glifo en su caja exacta.
- **Carriles enfocados**: `Deslizador::resalte_foco(Hsla)` fija el fondo opaco
  del carril enfocado (barra, inmersiva y mini pasan
  `color(paleta.hover())`), sin borde; `.etiqueta(...)` muestra el globo
  diferido `CarrilProgreso`/`CarrilVolumen` encima (horizontal) o a la izquierda
  (vertical), con alto 26 y separación 4, solo con foco y ocultándose al
  cambiar de foco.
- **Cursores**: la flecha es el defecto; no usar `.cursor_pointer()` genérico.
  `PointingHand` solo en enlaces (`BotonRetro::mano()` en créditos y atribución
  LRCLib) y en los desplegables de Ajustes; `IBeam` en el buscador; las asas de
  arrastre mantienen `OpenHand`/`ClosedHand`. Cualquier clic (izquierdo,
  derecho o central) y la rueda marcan ratón y apagan el modo teclado;
  `Raiz::render` sincroniza su campo con el flag global de `comps::foco`.
- **Reanudar cola desde la vista**: `Raiz::es_misma_cola(&OrigenCola)` exige
  `cola.actual().is_some()` y `origen_cola == *origen`, sin mirar
  `reproduciendo`. Los botones
  Reproducir/Pausa de álbum, artista, lista, canciones y favoritos lo usan para
  alternar la cola existente en vez de recrearla; la etiqueta sigue usando
  `sonando_desde` (solo «Pausa» mientras suena).
- **Sombras dinámicas de scroll**: `comps::scroll::sombras_scroll_dinamicas_inset(
  handle, fondo, inset)` pinta dos `canvas`/gradientes de
  `ALTO_DEGRADADO_SCROLL` px con opacidad `alfa_sombra(tramo)` =
  `restante / ALTO_DEGRADADO_SCROLL` (inferior si queda contenido, superior si
  `offset.y < 0`), sin muestreo ni repintados forzados y recortadas con `inset`
  (los modales pasan `RECORTE_MODAL`). Va después del contenido y antes de la
  barra; la usan Ajustes, Atajos, información de pista, editores, fusión y
  resultados de letras.
- **Rueda sobre popups**: `fijar_rueda_excluida(Some(bounds))` (thread-local de
  `comps::scroll`) hace que `RuedaSuave` ignore la rueda dentro de esos bounds;
  `Raiz::render` registra los bounds del popup/rail vertical de volumen cuando
  `volumen_popup_abierto` y los limpia al cerrarlo. Sin esto, el `capture` de la
  lista de detrás (`stop_propagation`) podía adelantarse al `al_rueda` del
  `Deslizador`. `CarrilDeslizador` detiene la propagación al atender la rueda.
  El popup de la barra se mantiene dentro de `bounds_popup_volumen` y la bandeja
  de la mini dentro de `bounds_columna`, con `arrastrando_volumen` para no
  cerrarse durante un arrastre (la mini se mantiene con `hover_panel = true` desde
  `abrir_popup` y la columna lo actualiza; salir de la columna pliega la bandeja
  de inmediato con `cerrar_popup_sin_foco`, sin espera). El porcentaje editable
  usa `InputState::set_text_align(Center)` cuando es vertical (`!en_pantalla` o
  mini) y `Right` en la inmersiva, donde el campo mide
  `ANCHO_CAMPO_PORCENTAJE` (40 px) para que quepan tres dígitos.
- **Teclado de modales**: `comps::foco::foco_circular(focos, window, atras)`
  devuelve el siguiente foco en ciclo (o primero/último si ninguno está
  enfocado). Ajustes, diálogos, confirmación, bienvenida, formulario, editores,
  fusión, Atajos/Info y Letras encontradas recorren sus controles con flechas;
  `Tab`/`Shift+Tab` siguen siendo el salto entre controles. Dentro de un campo
  de texto de una línea (`InputState`) con el modo teclado activo, `↑`/`↓`
  salen al control anterior/siguiente (mismo orden de foco del contexto:
  modales, campos del editor/formulario, buscador de la barra de título,
  porcentaje de volumen de barra/inmersiva/mini) y confirman la edición si la
  había; `←`/`→` (y `Inicio`/`Fin`) siguen perteneciendo al campo, y la
  escritura queda en el propio `InputState`. Sin modo teclado los manejadores
  devuelven `false` para que todas las flechas sean del campo; `Tab` siempre
  se consume para pasar al siguiente. En Atajos/Info `Enter`/`Espacio` sobre
  la X cierran el modal y devuelven el foco a `foco_previo`/`foco_raiz`. Cualquier
  tecla distinta de `Esc` llama a `comps::foco::marcar_teclado()`, por lo que los
  anillos de `BotonRetro`, `BotonPixelado` e `Interruptor` se ven también al
  navegar modales abiertos con ratón; el `Interruptor` es tab stop con anillo
  de 2 px y Ajustes/BUCLE atienden su `Enter`/`Espacio` con ramas explícitas.
  En Letras encontradas las tarjetas y la lista usan la paleta de la vista
  (`paleta_interfaz`), no los colores del tema global: Buscar/En uso sólidos de
  acento, Usar esta contorno de acento y lista con `marco_pixelado` al enfocarse.
- **Botón flotante de recentrar letras**: `ui/reproductor/letras.rs` lo construye como
  `div` relativo con `silueta_pixelada` dos veces (sombra `l=0.04, a=0.8`
  desplazada 3 px y fondo `l=0.14, a=0.94`, brillo `l=0.19` con `group_hover`),
  glifo `svg` de 22 px en `acento.l.max(0.72)`, `aria_label(Clave::LetrasRecentrar)`
  y anillo de foco; el `on_click` reanuda el seguimiento (`reanudar_letras`).
  Sustituye al `BotonPixelado` transparente anterior.
- **Primera apertura de la inmersiva**: `abrir_pantalla` deja
  `inicio_pantalla = None` y programa el primer frame; el callback de
  `encolar_frame_pantalla` toma `Instant::now()` en su primera ejecución,
  mantiene `progreso_pantalla = 0` en ese frame y vuelve a encolar. Medir desde
  el clic hacía que el primer repintado (sobre todo al arrancar) saltara la
  curva `ease_out_quint` y pareciera no animarse. El carril de volumen de la
  inmersiva usa `.mediano()` como el seek. Las carátulas con esquinas redondeadas
  llevan `.rounded(...)` en el propio `img` (GPUI no recorta el hijo con el
  `rounded` del contenedor): rejilla, casetera, transición y mini (esta con
  `rounded_tl` al radio `RADIO_TARJETA` ajustado al dispositivo).
- **Mini**: el isotipo de su topbar usa `barra_titulo::ANCHO_ISO`/`ALTO_ISO`
  (`ALTO_ISO = 17`, ancho `alto * 956 / 657.25`) con los SVG a `size_full`
  para conservar la proporción de la app principal. `abrir_popup` marca
  `hover_panel = true`; el `on_hover` de la columna mantiene/cierra la bandeja
  según el puntero y el `on_mouse_down` de la raíz cierra al hacer clic fuera de
  `bounds_columna`/`bounds_popup_volumen`. Salir de la columna (y soltar fuera
  un arrastre) pliega la bandeja de inmediato. El porcentaje centrado se aplica
  al crear su `InputState`. El carril izquierdo y la tarjeta a su derecha tienen
  la esquina superior izquierda redondeada con `RADIO_TARJETA`; el tooltip del
  carril vertical de la mini usa
  `Deslizador::ayuda_a_la_derecha()` y se pinta en la capa diferida por encima
  de la carátula y del contenido.
- **Menú del reproductor**: `MenuCancion::anclar_arriba` (fijado por el
  botón de tres puntos de `reproductor.rs`) hace que `render_menu_cancion` tome
  `posicion.x` como borde derecho del botón, `posicion.y` como borde superior y
  coloque el panel encima (`y - alto_estimado - MARGEN_MENU`). El menú de la
  inmersiva deja la bandera en `false` y conserva su posición superior izquierda
  bajo el botón; `origen == Reproductor` sigue decidiendo el contenido compacto.
- **Barra de título**: la salida del botón Atrás anima el `progreso` con
  `ease_out_quint` y usa `factor = 1 - progreso` (derivada nula al final) en
  vez de evaluar `ease_out_quint()(1 - progreso)` sobre un progreso lineal, que
  aceleraba al final. `foco_minimizar_barra`/`foco_maximizar_barra`/
  `foco_cerrar_barra` forman parte de la sección `BarraTitulo` en Windows (no en
  Linux) y `utils::ventana::alternar_maximizada` usa `ShowWindowAsync(SW_RESTORE)`
  si está maximizada; en otro caso y en Linux `//NoRevisadoLinux` delega en
  `Window::zoom_window`.
- **Atajos `Ctrl+F`/`Ctrl+O`**: se atienden en `Raiz::manejar_tecla` antes de
  los guards de `en_buscador`/`orden_abierto` y después de modales, menús y
  edición. `Ctrl+F` cierra el cuadro de orden sin animación si estaba abierto y
  alterna el buscador; `Ctrl+O` alterna el cuadro de orden (si el buscador está
  abierto le pasa el foco sin cerrar la consulta). Ambos exigen
  `estado_pantalla == Cerrada` y respetan `permite_busqueda`/`permite_ordenar`.
  `alternar_ordenar` enfoca `foco_boton_ordenar` y hace `cx.notify()`
  para que el popup se monte en el acto.
- **Esquinas de la tarjeta principal**: GPUI 0.3 solo tiene máscaras de recorte
  rectangulares; sin Mica, `Raiz::vista` añade
  `mascara_esquinas_tarjeta(radio, color(panel()))` sobre el contenido (dos
  cuñas con `PathBuilder::fill` y un cuarto de círculo Bézier pintadas con
  `Window::paint_path`) para tapar hijos opacos en las esquinas izquierdas.
  Con Mica activo la máscara se omite porque el cuerpo es translúcido y el panel
  opaco se notaría como un cuadrado; las cabeceras desplazables de los detalles
  (álbum, artista y lista) no llevan `.bg(fondo_pagina)` propio: el fondo lo
  pone la raíz de la vista con `.rounded_tl`/`.rounded_bl`, así la cuña queda
  vacía y muestra el vidrio. Las filas de pista pintan hover/selección con
  `ui::indicador::resalte_fila` (capa absoluta inset 4 px y radio 8 px detrás
  del contenido, con `group_hover`) para que tampoco toquen la cuña. Las raíces
  de vista, detalle y la barra de título
  conservan `.rounded_tl`/`.rounded_bl` y `sombra_inferior` lleva
  `.rounded_bl(RADIO_TARJETA)` para no cuadrar la esquina inferior izquierda.
- **Fila de seek animada**: `Raiz` guarda `seek_desde`, `seek_hacia`,
  `generacion_seek` y `factor_seek: Rc<Cell<f32>>`; en cada render, si cambia el
  objetivo (hay pista o no) toma el factor actual como inicio e incrementa la
  generación. El envoltorio siempre montado tiene hijo absoluto `bottom_0` de
  `ALTO_SEEK` y `.with_animation("barra_seek_{generacion}", 200 ms,
  ease_out_quint)` con altura `(ALTO_SEEK + ESPACIO_SOBRE_SEEK) * factor` (el
  aire de `ESPACIO_SOBRE_SEEK` queda encima de la fila, porque el contenido va
  anclado a `bottom_0`) y opacidad `factor`, recortado con `overflow_hidden`.
- **Deslizadores**: `Deslizador` comprueba `comps::scroll::rueda_bloqueada()` en
  su captura de `ScrollEvent` antes de mover el carril (los menús/modales abren
  el bloqueo global). El thumb lleva `.id("{grupo}:thumb")` además de
  `.group_hover(grupo, …)`: sin id, `InteractiveElementState` de GPUI no
  actualiza el estado hover del grupo y el thumb no crecía. El resalte de foco y
  el globo de atajo exigen `modo_teclado()`.
- **Volumen por rueda**: `reproductor::delta_volumen_rueda(&mut acumulador,
  lineas, discreta)` devuelve ±0,05 por muesca discreta y `0,01 * pasos` para
  trackpad; `fijar_volumen` sigue cuantizando al 1 %. `lineas_rueda`
  invierte solo el gesto continuo del trackpad.
- **Clic en pista en curso**: `Raiz::activar_pista_o_abrir(ruta, window, cx,
  reproducir)` compara la ruta con `cola.actual()`; si coincide llama a
  `abrir_pantalla`, si no ejecuta el reproductor. Lo usan clic y `Enter`
  de todas las listas (álbum, artista, canciones, favoritos, lista y cola).
- **Tooltips**: `arranque` instala `TooltipDefaults::new()
  .with_show_delay(500 ms).with_grace_period(ZERO)` y configura
  `TooltipOverlay::new().render_with(...)` con `with_animation("tooltip-{epoch}",
  160 ms, ease_out_quint, opacity)`. `comps::controles::ocultar_tooltips(window,
  cx)` llama a `overlay.hide(cx)` y se invoca en mousedown/click de raíz e
  inmersiva, teclas de raíz/mini, `alternar_buscador` al abrir y mousedown de la
  mini; `con_tooltip_anclado` también lo llama en hover=false.
- **Foco de secciones**: `SeccionFoco::TODAS` es Sidebar → Contenido →
  BarraTitulo → Reproductor (los tests de `raiz` fijan el ciclo); el área de
  contenido enfocada pinta un hijo absoluto con borde izquierdo/inferior de 2 px
  en `paleta.acento`. `Raiz::focos_pantalla` ordena la inmersiva de arriba abajo
  (topbar con cerrar/info/letras/menú/minimizar/bajar, contenido, seek,
  transporte mini/anterior/play/siguiente/repetir y volumen bocina/carril/porcentaje);
  `Mini::focos` ordena columna izquierda (bocina, anterior, siguiente, play),
  topbar (chincheta, minimizar, cerrar) y seek, y las flechas solo navegan si
  `modo_teclado`.
- **Mica Alt**: `utils::ventana::aplicar_fondo_ventana` aplica en
  Windows: `DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE=38, 4)` +
  `DwmExtendFrameIntoClientArea(-1)` y `set_background_appearance(MicaAltBackdrop)`
  (estado no opaco para que el renderer D3D11 limpie con alfa 0; caída a
  `Blurred` si el atributo falla). Se llama al crear la ventana y al cambiar la
  apariencia del sistema; `Raiz::vista` omite el fondo opaco de la raíz con Mica
  y pinta el cuerpo con `panel_traslucido(ALFA_VIDRIO)`.
- **Inmersiva**: `TransicionFondo` guarda `{desde, hacia, generacion}`;
  `mezclar_hsla` convierte a RGB antes de interpolar y el overlay usa
  `.with_animation("fondo_pantalla_{generacion}", 360 ms, ease_in_out)` (la
  generación se incrementa al cambiar el color destino y reinicia la animación).
  El resplandor de casetera pasa por `panel_con_resplandor` con
  `Cell<f32>`/`Cell<Option<Instant>>`, `TAU_SUBIDA=0.04`, `TAU_BAJADA=0.18`,
  `UMBRAL=0.01`, `Animation::new(1 s).repeat()` y corte al alcanzar 0.
  `abrir_pantalla` difiere un frame el reloj inicial
  (`pantalla_inicio_diferido`) para que la primera apertura tras arrancar no
  salte la curva.
- **Atajos `F1`**: `Raiz::manejar_tecla` atiende `F1` antes de los modales: si
  `atajos_modal` existe lo cierra (restaurando `foco_previo`); si no, solo abre
  cuando `estado_pantalla == Cerrada`, no hay bienvenida, modal, menú ni orden
  abiertos. `F1` en inmersiva u otro modal se consume sin abrir nada.
- **Ajustes/Atajos**: `comps::overlays::cabecera_modal` mantiene `px(20)` y
  `pt(18)` sin `pb`; la cabecera propia de Ajustes usa `px(20).pt(14)`. La
  sección de colores define el selector de modos: título tenue, tres
  tarjetas `flex_1` con borde `borde`/`acento`, fondo `panel`/tinte
  `PaletaAlbum::del_tema().hover()`, hover `panel_alt`, icono
  `ICONO_L`, label 14 px (`TEXTO_M`) y descripción única centrada con
  `whitespace_nowrap`.
- **Mini volumen**: la columna izquierda guarda sus bounds en `bounds_columna` y
  la raíz marca `arrastrando_volumen` al pulsar dentro; mousedown fuera cierra la
  bandeja, salida de hover fuera de la columna programa el cierre si no se
  arrastra y `on_mouse_up` solo cierra si se suelta fuera.
- **Mica y tema claro/oscuro**: `utils/ventana::aplicar_fondo_ventana`
  fija `DWMWA_USE_IMMERSIVE_DARK_MODE` (20, fallback 19) con
  `tema::oscuro_activo()` además de `DWMWA_SYSTEMBACKDROP_TYPE=4` y el marco
  extendido. Al cambiar el tema hay que llamarlo con la `Window` actual (no
  basta `cx.windows()` dentro de un `update`: `AnyWindowHandle::update` falla
  en ese contexto y el atributo queda con el valor anterior). Lo llaman
  `ajustes_modal::aplicar_tema`, `modales::fijar_tema_bienvenida` y el
  observador de apariencia de `arranque`.
- **Popup de volumen de la barra**: el popup tiene `occlude()`, por lo que el
  `on_mouse_down/up` de la raíz no recibe el clic sobre el carril. El arrastre
  real se marca con `Deslizador::al_iniciar` (llamado en el `on_mouse_down` del
  carril, antes de `al_cambiar`) y se cierra en `al_soltar` (registrado en
  `on_mouse_up` y `on_mouse_up_out`); al soltar se consulta
  `window.mouse_position()` contra `bounds_popup_volumen`/`bounds_bocina_barra`,
  se conserva `hover_panel_volumen` y se invalida `volumen_popup_generacion`
  para no cerrar el popup tras arrastrar dentro. El popup va a
  `bottom(LADO_BOTON_ICONO)`, justo encima de la bocina. El carril vertical
  usa `Deslizador::ayuda_a_la_derecha()` solo en la mini (por defecto la ayuda
  queda a la izquierda). En «Letras encontradas» el cuerpo del modal envuelve la
  zona de resultados en un contenedor `flex().flex_col()` con `flex_1().min_h(0)`
  para que el scroll acotado y su barra funcionen; las sombras de scroll del
  modal usan `comps::tokens::panel()` (el fondo real de `panel_modal`), no
  `paleta.panel`, para fundirse con él.
- **Cuadrículas neutras**: las tarjetas de Artistas y de Listas (vista
  principal) usan superficies y textos del tema (`tema::panel`/`panel_alt`/
  `texto`/`texto_tenue`), sin la paleta de la carátula ni colores de
  reproducción; el contador se pinta como badge redondeado de 22 px con
  `panel_alt`.
- **Casete 2.5D**: GPUI 0.3 no expone `transform`/`scale`/
  `skew` en `Styled` ni `paint_image` con matriz; `casete::Caja` reproduce
  la matriz de `inclinacion::aplicar` (sesgo → giro → escala con origen
  0.5/0.65 → traslación) recolocando el centro de cada capa y escalando su
  caja; el sesgo/giro no deforman el bitmap. El parallax por capa usa la fórmula
  `-x * fuerza * MAX_PARALLAX * (profundidad*2 - 1)`, la cercanía se
  calcula con `inclinacion_desde_puntero` (zona fantasma de 20 px) y el puntero
  se suaviza con `TAU_SUAVIZADO=0.070` y retorno `ease_out_quint` de 280 ms.
  Los anillos se pintan con `paint_quad` (hub 50, radio exterior
  50 + 160·llenado); las bobinas giran con `-vueltas.fract() * TAU` **en
  radianes crudos** (`gpui::radians` no convierte grados; pasar grados o
  `TAU` a `radians` multiplica el giro ×57) y usan el color de texto del tema,
  no el de la paleta. `gpui::linear_gradient` solo admite dos paradas: la cruz
  de brillo parte cada barra en dos mitades transparente→color→transparente con
  esquinas exteriores redondeadas y halo de 4 anillos. La etiqueta no se escala
  por `s` (constantes: 40/35 px, carátula 70, textos 14/20/14 y
  semibold dot-matrix en el título) y trunca con `…`, sin marquesina. Las ruedas
  (bobinas y carretes) suman `desfase_reloj()` para girar entre ticks del
  reloj. El `canvas` que mide el casete debe llevar `absolute().inset_0()`
  directamente dentro del contenedor relativo (con un `div` intermedio sin
  tamaño el `canvas` queda con alto 0, `bounds.size` es cero y el puntero nunca
  produce inclinación). La sacudida del casete dentro de la casetera solo la
  disparan `siguiente` (−1) y `anterior` (+1) con `pulso_sacudida_en`: 520 ms,
  `direccion * 2 · sin(u·TAU·1.5) · (1-u)²`, y se pasa como
  `Inclinacion { x: pulso.clamp(-1, 1), y: 0, cercania: 1 }` cuando no es
  cero.
- **Casetera y casete**: el ojo de hover usa `Raiz::hover_portada_casetera`,
  `opacidad_velo_casetera` y `generacion_velo_casetera` con un bucle de 16 ms
  (200 ms, `ease_out_cubic`); el velo solo se monta si la opacidad es > 0 (evita
  el destello al remontar). El resplandor se suaviza en el propio render con
  `resplandor_casetera`/`resplandor_ultimo_frame` y `window.request_animation_frame()`
  mientras converge; no se envuelve el panel en ramas `.with_animation`, así
  pausar/reproducir no cambia el árbol y no reinicia animaciones hijas.
  `casete::preparar_placas_casete(acento, &SvgRenderer)` rasteriza una vez
  `medio1`/`medio2` (reemplazando `#ffffff` por el acento) y la cinta (color
  `#452a2a`) a `RenderImage`; se ejecuta en `background_spawn` y se pinta con
  `img(Arc<RenderImage>)`. No volver a usar `svg().path(medio1/medio2)` por
  frame: GPUI rasteriza SVG con clave `(path, tamaño)` y cada alto nuevo de la
  ventana re-resolvía resvg al instante (lag y áreas negras al redimensionar).
- **Modo teclado y ratón (GPUI)**: `comps::foco::MODO_TECLADO` es la bandera de
  pintura para anillos, sliders, orden y cursor; el estado real es
  `Raiz::modo_teclado` (y el local de `Mini`). Al inicio de cada `render` se
  fija con `comps::foco::fijar_modo(self.modo_teclado)` y se sincroniza a la baja
  si un control llamó a `marcar_raton()` (rueda/slider/botón). Solo `Tab` puro
  fuera de campos de texto llama a `activar_modo_teclado`; `Ctrl+Enter`
  alterna la inmersiva sin encenderlo (con el modo activo enfoca el primer
  control de la vista destino). «Puro» excluye `Ctrl`/`Alt`/Windows, y `Tab`
  dentro de un `InputState` mueve el
  foco sin activar el modo. `comps::foco::guarda_raton` es un lienzo 1×1 que se
  monta como **primer hijo** de cada raíz (principal, inmersiva, bienvenida y
  mini): registra captura de `MouseDown` y `Scroll` con `window.on_mouse_event`
  y apaga el modo sin aviso; el hover no cuenta. Pintarlo primero hace que su
  captura corra antes que las de contenido (GPUI despacha `mouse_listeners` en
  orden de pintura y detiene la captura con `cx.stop_propagation`); además
  `RuedaSuave`, `Deslizador` y los bloqueos de rueda llaman a `marcar_raton` por
  si otra captura consume el evento. En la inmersiva el velo/ojo de la carátula
  también se muestra con `foco_casetera` enfocada (`enfocada`), aunque no haya
  hover; `foco_menu_pantalla` queda anclado al botón de menú y el `Enter` global
  de cursor solo se atiende con `estado_pantalla == Cerrada`, dejando que GPUI
  sintetice el clic del botón enfocado en la inmersiva. **`Espacio`** es
  independiente del modo: nunca lo enciende ni mueve el foco; alterna
  play/pausa en la vista principal y la inmersiva con cualquier control
  enfocado (quitados los casos de `BUCLE`/casetera/bocina/minimizar/bajar) y su
  `KeyUp` se corta en `manejar_tecla_soltar` para no sintetizar el clic del
  botón enfocado; solo los modales bloqueantes se quedan con la tecla. GPUI
  oculta el puntero del SO al teclear por defecto (`CursorHideMode`); cada
  `render` fija `comps::foco::modo_cursor_teclado(self.modo_teclado)`
  (`Never` sin modo teclado y `OnTypingAndAction` con él), así `Espacio` o
  escribir con el ratón no ocultan el mouse. **Acciones de la cabecera del
  contenido**: `Raiz::focos_accion_contenido` son 4 ranuras reutilizables y
  `cantidad_acciones_contenido` fija cuántas y en qué orden se montan según la
  vista (álbum, artista, lista, Canciones, Favoritos, Listas), la búsqueda
  activa y el estado vacío; cada `BotonRetro` recibe `.foco(focos[i])` en ese
  mismo orden. Al abrir un detalle con teclado (`preparar_entrada_acciones` deja
  `foco_accion_contenido_pendiente`) o entrar con `Tab` en el contenido
  (`ir_a_seccion`), se enfoca la ranura 0 y `cursor_lista` queda en `None`.
  `mover_foco_contenido` delega el movimiento horizontal en
  `mover_indice_accion` (`izquierda`/`derecha`, `Inicio`/`Fin`, `arriba`
  quieto), `abajo`/`AvPág` entra en la primera fila de la lista o rejilla
  (incluida la primera fila de columnas) enfocando `foco_area_contenido`, y
  `arriba`/`RePág` desde esa primera fila vuelve a `ultima_accion_contenido`.
  `manejar_tecla` calcula `en_accion` y no consume `Enter` cuando una acción
  está enfocada, para que GPUI sintetice su clic; `Espacio` no cambia.
  `aplicar_foco_acciones_contenido` corre al inicio de cada `render` para
  aplicar el foco pendiente y recolocar una ranura que quede fuera de rango
  cuando cambia la vista o la búsqueda. Clic/rueda (`apagar_modo_teclado_por_raton`)
  limpian el pendiente; `retroceder_vista` enfoca `foco_area_contenido` y
  restaura el cursor de la tarjeta si el foco estaba en una acción.
- **Karaoke**: el centrado suave se ejecuta en `render_lector_letras`, no en un
  `window.on_next_frame` paralelo. Compara el offset actual con
  `letras_offset_esperado`/`letras_offset_auto` (tolerancia 0.5 px), pausa el
  seguimiento 4 s ante scroll manual y solo reanuda si reproducía; `pedir_frame`
  llama a `window.request_animation_frame()` y `window.refresh()` acotado por
  `letras_intentos_centrado`. El botón flotante de recentrar lleva `occlude()` y
  su `on_click` llama a `cx.stop_propagation()` para no activar la línea de
  detrás. Evitar bucles de seguimiento en `on_next_frame`: competían con
  `RuedaSuave`/barra y trababan el rodillo.
- **Vuelo de carátula**: `render_album` captura los bounds reales de `capa` en
  `bounds_detalle` mediante un `canvas` absoluto y calcula `x0/x1/y0/y1`
  relativos a ese origen. Restar solo `ancho_lateral` ignoraba el borde
  izquierdo de 1 px de la tarjeta y la portada animada saltaba 1 px al aterrizar.
- **Submenús del menú contextual**: `activar_item_menu_principal` y
  `activar_item_submenu` son acciones distintas. El clic de una fila principal
  siempre usa la principal (aunque haya submenú abierto), de modo que elegir
  otra opción con submenú cierra el anterior y abre el nuevo, o ejecuta la
  acción y cierra el menú; las filas de submenú usan `activar_item_submenu`.
  El teclado elige según `menu.submenu`.
- **Sombras y esquinas**: `sombras_scroll_dinamicas_inset(handle, fondo, inset)`
  recorta el degradado horizontalmente; los modales pasan
  `crate::tema::RECORTE_MODAL` para no pintar sobre los escalones de 4 px de la
  silueta pixelada. Sin Mica, la máscara de esquinas de la tarjeta principal
  (`mascara_esquinas_tarjeta`) es opaca (`color(panel())`) porque el cuerpo usa
  el mismo panel; con Mica se omite y las cabeceras desplazables no pintan fondo
  opaco propio para dejar ver el vidrio en la cuña. La sombra inferior
  del scroll usa `.rounded_bl(RADIO_TARJETA)` para respetar la curva y el
  reborde de foco del contenido lleva `.rounded_tl(radio).rounded_bl(radio)`
  para seguir la curva.
- **Tooltips y botones de ventana**: `TooltipDefaults` usa 500 ms y gracia 0.
  Minimizar y cerrar son botones cliente normales (`on_click`) sin
  `WindowControlArea`; solo maximizar conserva
  `.window_control_area(WindowControlArea::Max)` para Snap Layouts. Poner
  `Min`/`Close` hacía que Windows mostrara su tooltip nativo encima del propio;
  el tooltip custom va envolviendo al botón (`con_tooltip_div`/`con_tooltip`).
  La cabecera de la inmersiva lleva arrastre en el título, los huecos laterales
  y una franja superior de 6 px; la X de la barra y de la inmersiva dice
  «Quitar cola» (`comun.quitar_cola`), la info «Información» (`info.titulo`
  normalizado), la flecha de la barra «Maximizar reproductor»
  (`vista.maximizar`) y el botón mini de la barra «Mini» (`mini.abrir`).
- **Textos**: la barra del reproductor muestra título + artista (sin álbum) en
  el bloque izquierdo; la mini pinta el título con `Marquesina` de 18 px en
  acento (`FAMILIA_FUENTE`) y debajo el artista a 14 px con `FAMILIA_UI`.
- **Sistemas de escritorio**: `Raiz::asegurar_sistemas(hwnd, principal, cx)`
  se invoca desde la principal (`principal = true`, con HWND solo si está
  visible y sin mini) y desde la mini en su primer `render` (`principal = false`,
  diferido), así que la inicialización funciona aunque la
  principal arranque oculta. La botonera de la principal tiene prioridad y se
  muda a su ventana si nació en la mini. `firma_sistemas` (pista,
  metadatos, carátula, estado, vecinos) evita la sincronización completa cuando
  nada cambió; en cada render/reloj llama a `ControlesMedia::actualizar_posicion`
  (Windows limita a un cambio por segundo; MPRIS filtra a 200 ms) y a
  `BarraTareas::actualizar` (deduplicado). Además `alternar_reproduccion`,
  `reproducir_cola_actual`, el fin de pista, detener y la cola temporal llaman
  directamente a `sincronizar_sistemas` para que SMTC/MPRIS y la botonera
  reciban Play/Pausa al instante aunque la principal esté oculta por la mini. El
  reloj de reproducción sigue activo con `ventana_visible || mini_handle.is_some()`,
  así la posición y el fin de pista avanzan con la mini abierta.
  `BarraTareas::refrescar_textos` republica tooltips tras cambiar el idioma.
- **Listados visibles**: `indices_visibles`, `artistas_visibles`,
  `canciones_visibles` y `favoritos_*` devuelven `Rc<Vec<…>>` cacheado por
  revisión de colección, versión de favoritos, búsqueda y orden
  (`CacheVisibles`). `artistas_visibles` calcula los agregados en un solo
  recorrido y los favoritos usan un mapa de rutas; los llamadores que cruzan a
  `background_spawn` clonan el `Vec` interno.
- **Mini multomonitor**: `Raiz::abrir_mini` elige monitor así: al
  arrancar oculta manda la pantalla actual de la principal; si no, con posición
  guardada prueba la guardada por UUID (`mini_pantalla`), si no la actual, con
  respaldo en la primaria. Persiste el monitor elegido y
  `origen_mini_en_area` valida que el centro de `mini_posicion` caiga dentro de
  su área; si no, centra la mini y sustituye la posición guardada por ese
  centro. En Windows pasa `display_id` (None en Linux `//NoRevisadoLinux`) para
  que GPUI valide las bounds con la escala del monitor elegido y no caiga en
  `default_bounds()` —la mini gigante en monitores secundarios—; tras abrir
  refuerza `window.resize(tamano)`.
- **Botón atrás del ratón**: `MouseButton::Navigate(NavigationDirection::Back)`
  llama a `retroceder_con_raton` (cierra letras/inmersiva o vuelve de un
  detalle; ignora capas modales/menús/orden). Los pasos de teclado son 10 s y
  10 % en principal y mini.
- **Tooltips por ventana**: `TOOLTIPS_VENTANA` guarda `WeakEntity` y poda
  entradas muertas al consultar, para que abrir/cerrar la mini no acumule
  overlays.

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
- **Errores de stream en WSLg:** al cambiar de pista ALSA repite `snd_pcm_avail_delay` (I/O error) y `buffer underrun`. En WSLg el sink se abre con `DeviceSinkBuilder::with_error_callback(aviso_audio_wslg)`, que ignora `CpalErrorKind::Xrun` y `BackendError` y deja pasar el resto; el audio sigue. En un Linux normal se conserva el callback por defecto de rodio.

### 2.1 Medir el nivel de la fuente (vúmetro)

- Para que el volumen de la app no altere la medida, el envoltorio va **dentro** de lo que se pasa a `Player::append`: rodio aplica `set_volume` con un `amplify` **posterior** en la cadena.
- Implementa `Source` delegando `current_span_len`, `channels`, `sample_rate` y `total_duration`, y **reenvía `try_seek`** (`rodio::source::SeekError`): el método por defecto devuelve `NotSupported` y rompería `Player::try_seek`.
- En `Iterator::next` se acumulan las muestras por bloques (p. ej. 512) y se publica una envolvente RMS en un `Arc<AtomicU32>` (`f32::to_bits`, `Ordering::Relaxed`). El ataque rápido y la caída lenta viven en el bloque, así la UI puede leer el nivel en cada frame sin tocar el hilo de audio.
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
- `FileProperties`: `duration()` (`Duration`), `audio_bitrate()` y `overall_bitrate()` (`Option<u32>` en kbps), `sample_rate()` (`Option<u32>` en Hz), `bit_depth()` (`Option<u8>`) y `channels()` (`Option<u8>`).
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
- **Fusionar (UI)**: el selector no pinta carátulas en las filas de la lista (solo en las dos opciones superiores: miniatura, título y check, deshabilitadas si el álbum no tiene carátula o no hay destino). La lista es un único tab stop con cursor: `Enter` entra en la navegación, flechas/`Home`/`End`/`RePág`/`AvPág` mueven el cursor, `Enter` marca o desmarca, `Esc` devuelve el foco al modal sin cerrarlo y `Tab` sale de la lista. La rueda se suaviza con `RuedaSuave` y se cancela al cerrar, cambiar la búsqueda o mover el cursor. Ver §1.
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
- **`Raiz::paleta_interfaz`**: en el detalle de un álbum, o de una lista con
  portada propia, con «Página de Álbum Adaptada» devuelve su paleta completa;
  una lista sin portada no inventa colores y cae a la regla general; la página de
  artista, sin carátula propia, también. Fuera de esos casos (o sin el ajuste),
  con «Colores inteligentes globales» y una pista con paleta,
  `PaletaAlbum::del_tema_con_superficies` (panel, panel alternativo, acento,
  sobre-acento y borde de la pista, con fondo y textos del tema). Es la misma base
  que usan la barra del reproductor y la casetera. `Raiz::paleta_modal` usa
  `paleta_pantalla` si `estado_pantalla != Cerrada` (modales y menú de pista
  abiertos sobre la inmersiva) y `paleta_interfaz` si no; la barra y lo que
  abre en ella (menú de pista e información) usan `paleta_reproduccion`, que sin
  pista devuelve `paleta_interfaz()` y con pista sin paleta `PaletaAlbum::del_tema()`.
  La página del detalle del álbum (y la de la lista cuando tiene portada) también
  la lee. El texto sobre un fondo de acento usa
  `paleta.sobre_acento` (el `on_primary` de Material), no `tema::fondo()`.
  `comps::tokens::mezclar_hsla` interpola colores en RGB (no en HSL) y lo usan
  los fundidos y el latido de los carretes.
- **Fondos**: el fondo sólido de la inmersiva y de los detalles de álbum y lista
  usa `paleta.fondo` cuando su área está teñida (`usa_colores_reproduccion()` /
  `usa_colores_album()`); sin ella, `tema::fondo()` y el separador bajo la
  cabecera del álbum vuelve a `tema::borde()`. `Ajustes::usa_fondos_color()`
  (campo `fondos_color`, activo por defecto y en `Colorido`): desactivado fuerza
  `tema::fondo()` en la inmersiva, la mini y las páginas de álbum y lista; la mini
  conserva la carátula de fondo y su marco/carril usa `tema::panel()`, y en la
  inmersiva las sombras de letras y el botón flotante usan el fondo del tema y no
  se anima `TransicionFondo`. La política de qué se tiñe está en `AGENTS.md`.
- **Ajustes de color**: el nivel no se persiste; se deriva de los cuatro
  interruptores guardados (`interfaz_colorida`, `colores_reproduccion`,
  `colores_album`, `fondos_color`) con `Ajustes::modo_colores()`: todos
  apagados → `Neutro`, todos encendidos → `Colorido`, mezcla → `Personalizado`.
  `Ajustes::usa_colores_{interfaz,reproduccion,album}()` y
  `Ajustes::usa_fondos_color()` devuelven su interruptor, sin dependencias entre
  áreas. El panel guarda en `EstadoAjustes` el nivel derivado al abrir el
  modal y lo mantiene durante esa sesión aunque se toquen los interruptores;
  pulsar una tarjeta fija ese nivel y pone los cuatro interruptores a `true`
  (Colorido y Personalizado) o `false` (Neutro), y volver a pulsar el nivel
  activo no hace nada. Al reabrir el modal el nivel se deriva de nuevo. El campo
  `colores` de un config anterior se lee solo para migrar
  (`Ajustes::nivel_legado`, `skip_serializing`): `Neutro`/`Colorido` fijan los
  interruptores y `Personalizado` los conserva; no se vuelve a escribir.
  `colores_reproduccion` hace que `paleta_reproduccion()` vuelva a
  `paleta_interfaz()` (también sin pista, para seguir a la página principal) y
  que la inmersiva y la mini usen `PaletaAlbum::del_tema()`; `colores_album`
  apaga la página del álbum y su
  cromo. El panel dibuja el nivel como tres tarjetas seleccionables; solo en
  `Personalizado` se muestran las cuatro tarjetas de área, montadas dentro de un
  contenedor con `overflow_hidden` cuyo alto anima entre 0 y `ALTO_TARJETAS`
  (200 ms, `ease_out_quint`). La generación solo cambia al entrar o salir de
  `Personalizado`.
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
  `Raiz::dueno_dialogos(cx)` (mini si está abierta o ventana principal) y
  `Raiz` evita abrir dos selectores a la vez. El filtro usa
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
- **Formato M3U8 compartido**: `coleccion::favoritos::exportar_m3u8` escribe
  `#EXTM3U` + `#EXTINF` con rutas absolutas y `leer_m3u8` acepta absolutas o
  relativas al propio archivo, así que lo exportado se importa en otra app o de
  vuelta aquí. Las importaciones deduplican por `clave_ruta` y `leer_m3u8` solo
  conserva audio soportado (`escaner::es_audio`), así una lista con basura o
  rutas ajenas no engorda favoritos ni listas; en listas, cada archivo se vuelca
  en la lista con su nombre (se fusiona si ya existe).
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
  §5.5).
- Todas las escrituras pasan por `utils/persistencia.rs`: atómicas y agrupadas
  (≈400 ms; `Raiz::persistir_ajustes(cx)` marca sucio y programa el volcado,
  `Raiz::volcar_ajustes_ahora()` fuerza el guardado al cerrar, restablecer o
  aceptar la bienvenida) para no escribir en cada frame de un arrastre ni
  reescribir la sesión en cada avance. La sesión sigue guardándose al cambiar
  pista/cola. Los fallos van a `Retroly.log`. El temporal de escritura incluye
  PID y secuencia (`<nombre>.<pid>.<n>.tmp`) para que dos escrituras no choquen.
  `config.json` guarda también la posición y el UUID de pantalla de la ventana
  principal y de la mini (`mini_pantalla`), para reabrirlas en el mismo monitor
  (`bounds_iniciales` y `abrir_mini`/`origen_mini_en_area`).
- Favoritos: `HashSet` de claves normalizadas para consulta O(1) por fila.

### 5.3 Colección y escaneo

- Formatos: `flac`, `wav`, `mp3`, `m4a` y `aac` bajo las carpetas configuradas
  (hasta cinco, sin anidarse entre sí).
- Carpeta por defecto: `dirs::audio_dir()`; si falta (WSL o contenedores sin
  `user-dirs.dirs`), en Linux cae a `$HOME/Music` en vez de `"."`.
  `Ajustes::normalizar_carpetas()` sustituye un `"."` heredado al cargar.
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

### 5.4 Tiempos y constantes del casete

- Bobinas y carretes: giran con la posición extrapolada entre lecturas del reloj
  (`Raiz::instante_posicion` + `gpui::desfase_reloj()`, tope de 500 ms) para
  que el repintado a 60 fps no se vea a saltos.
- El giro es constante para cualquier duración (`GIRO_VUELTAS_POR_SEGUNDO`, 12
  vueltas por cada 210 s) y es antihorario en ambas vistas. El llenado máximo es
  `duración / DURACION_TOPE` con tope en 1 (3 min 30 s): una pista corta muestra
  menos cinta y el llenado termina con la pista.
- Vidrio y resplandor: el vidrio de la casetera y el resplandor del vúmetro se
  pintan en `ui/reproductor/casete.rs`/`ui/reproductor/pantalla_completa.rs`; la envolvente RMS (§2.1) se
  suaviza con `TAU_SUBIDA_RESPLANOR`/`TAU_BAJADA` y se apaga antes del final de la
  pista. El ajuste de resplandor apaga solo el halo.

### 5.5 Letras: red, caché y pines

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
- **Caché** (`<caché>/letras/`): `<clave>.json` con los resultados y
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

### 5.6 Idioma (`sys-locale` + catálogo JSON)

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

### 5.7 Selección múltiple de pistas (listados)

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
## 6. Empaquetado MSIX (winapp 0.8)

- **Herramienta**: `winget install Microsoft.WinAppCli` (preview; probado con
  0.8.0). Todo lo orquesta `scripts\win.ps1`: pregunta qué hacer (`local`,
  `msix`, subir versión, crear instalador MSI, sincronizar con WSL o quitar
  archivos nulos) y, en `local`/`msix`/`msi`, si se firma (`firmar` o
  `sinfirmar`); también acepta `-Modo` (`local`, `msix`, `msi`, `version`,
  `wsl`, `nul`), `-Firma`, `-Version` y `-Arch`, y para WSL `-ModoWsl`,
  `-Distro`, `-Destino` y `-SinBorrar`. `msi` compila release, llama a
  `scripts\instalador.ps1` y, si se elige, firma el `.msi` con el certificado
  autofirmado local. La subida de versión (`-Modo version`, `-Version`
  opcional) actualiza `Cargo.toml`/`Cargo.lock` (`A.B.C`) y
  `msix\Package.appxmanifest` (`A.B.C.D`) con confirmación previa; Enter sube
  el tercer componente (0.2.9 → 0.3.0; 0.9.9 → 1.0.0). No hay carpeta
  `herramientas/` ni `dist/`.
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
- **Generar**: `winapp pack` recibe un directorio autocontenido. El script copia
  el `.exe`, `LICENSE`/`NOTICE`/`LICENCIA_TERCEROS.md` y las carpetas
  `msix/app_icono` y `msix/doctipo` a `target\release\msix_contenido`, empaqueta
  y borra esa carpeta al terminar. Los iconos **no** se resuelven solos desde la
  carpeta del manifiesto cuando `--manifest` apunta fuera del contenido: sin esas
  copias, el paquete se genera pero sin logos. En Git Bash usa rutas con `/`
  (`./msix`), no con barras invertidas.
- **Versión**: `Identity Version` debe tener **cuatro** números; `makeappx`
  rechaza `X.X.X` con `C00CE169`. El script acepta `-Version` con uno a cuatro
  componentes y completa con ceros. Como `winapp` no tiene opción de versión,
  escribe una copia del manifiesto en `<contenido>\AppxManifest.xml` con la
  versión efectiva y empaqueta con ella.
- **Paquete de la Store**: `winapp pack <contenido> --manifest
  <contenido>/AppxManifest.xml --exe Retroly.exe --skip-pri --no-sign`. Se sube el
  `.msix` sin firmar; Microsoft lo firma. No hace falta certificado para la Store.
- **Prueba local**: `winapp cert generate --manifest
  <contenido>/AppxManifest.xml --output ./privado/devcert.pfx` (el subject se deduce
  del Publisher), `winapp cert install ./privado/devcert.pfx` (admin, una vez) y
  `winapp pack <contenido> --manifest <contenido>/AppxManifest.xml --exe
  Retroly.exe --skip-pri --cert ./privado/devcert.pfx`. Instalar con
  `Add-AppxPackage`.
- **Release local**: `cargo build --release`; si se firma, se usa un certificado
  Authenticode autofirmado (`CN=Retroly (autofirmado, solo este equipo)`) que se
  confía en `Root` y `TrustedPublisher` de este equipo. Hay que repetir la firma
  tras cada `cargo build --release`.
- **Actualizaciones**: subir `Identity Version` (cuatro números, mayor que la
  anterior) en cada envío; el nombre del archivo no importa, manda el manifiesto.
- **Datos de la app empaquetada**: las escrituras a `%APPDATA%`/`%LOCALAPPDATA%`
  se virtualizan en
  `%LOCALAPPDATA%\Packages\Yizjak.Retroly_sk7bbhemfgw9r\LocalCache`. Al
  desinstalar se borran y la primera ejecución vuelve a escanear la colección.
- **Runtime**: `.cargo/config.toml` fija `-C target-feature=+crt-static` en
  `x86_64-pc-windows-msvc` y `aarch64-pc-windows-msvc`. Así el `.exe` no importa
  `VCRUNTIME140.dll` ni `api-ms-win-crt-*`: solo DLL del sistema, requisito para
  que el MSIX funcione en equipos limpios. **No se puede mover a `Cargo.toml`**:
  `rustflags` solo se configuran en `.cargo/config.toml` (o con `RUSTFLAGS`), y la
  variable perdería la caché de compilación entre invocaciones.

---

### Release en GitHub (MSI, AppImage)

- **Workflow** `.github/workflows/release.yml`: se dispara al empujar un tag
  `vX.Y.Z`; falla si no coincide con `version` de `Cargo.toml`. Jobs
  `windows` (`windows-latest`), `linux` (`ubuntu-22.04`) y `release` (descarga
  artefactos, genera `SHA256SUMS.txt` con `sha256sum` y publica con
  `gh release create --generate-notes --latest`). Permisos:
  `contents: write`. Assets con nombre fijo (`releases/latest/download/<nombre>`):
  `retroly.msi` (instalador Windows), `retroly.appimage` (Linux) y
  `SHA256SUMS.txt` (con los dos). No se publica `.exe` versionado ni versión
  portable oficial. Sin firma de código.
- **MSI (WiX v5)**: `instalador/Retroly.wxs` +
  `instalador/textos/{es-ES,en-US,zh-CN}.wxl` + `scripts/instalador.ps1` (lee
  la versión de `Cargo.toml` y deriva un `ProductCode` estable de
  `Retroly-<versión>`; compila un MSI por cultura con `wix build -arch x64
  -culture <cultura> -loc <wxl> -d Version=… -d ProductCode=… -d Raiz=… -ext
  WixToolset.UI.wixext -ext WixToolset.Util.wixext`, genera las
  transformaciones `es-ES`/`zh-CN` con `wix msi transform <base> <idioma> -t
  language` e incrusta ambas en el MSI base `en-US` como substorages `3082` y
  `2052` de `_Storages`, con `Template` de Summary Information
  `x64;1033,3082,2052`, usando `msi.dll` por P/Invoke desde PowerShell). El
  MSI elige el idioma según el de Windows (inglés como base y alternativa si
  Windows no aplica la transformación): es la técnica de transformaciones de
  idioma incrustadas de Windows Installer, no documentada oficialmente pero
  usada por InstallShield/Advanced Installer. Los `.wxl` usan
  `Codepage="65001"` (base de datos UTF-8) y `SummaryInformationCodepage="1252"`
  (el resumen solo tiene ASCII). Herramientas:
  `dotnet tool install --global wix --version 5.*` y extensiones
  `wix extension add -g WixToolset.UI.wixext/5.0.2` y `wix extension add -g
  WixToolset.Util.wixext/5.0.2` (CI las instala en `release.yml`; fijar v5: la
  v6 cambia atributos como `Id`/`UpgradeStrategy`). `Package Scope="perUser"` y
  `UpgradeCode` fijo, `MajorUpgrade`, `LocalAppDataFolder\Programs\Retroly`,
  icono `recursos\app_icono\256x256.ico` (`ARPPRODUCTICON`),
  `LICENSE`/`NOTICE`/`LICENCIA_TERCEROS.md` copiados. Asistente propio
  (`RetrolyUI`) en español, inglés y chino: Bienvenida → Opciones (accesos
  directos) → Listo para instalar → progreso → fin; los textos propios salen de
  `!(loc.Retroly…)` en los `.wxl` y los comunes de la extensión UI con
  `-culture`. Los accesos directos son features opcionales con
  componente propio (`FeatureInicio` en `ProgramMenuFolder`, activa por
  defecto; `FeatureEscritorio` en `DesktopFolder`, ausente por defecto) y su
  keypath es una clave en `HKCU\Software\Retroly\Instalador`; las casillas
  `INSTALAR_INICIO`/`INSTALAR_ESCRITORIO` publican `AddLocal`/`Remove` al pulsar
  Siguiente. El fin reutiliza `ExitDialog` con
  `WIXUI_EXITDIALOGOPTIONALCHECKBOX`/`...TEXT` («Abrir Retroly», marcado por
  defecto) y `WixShellExec` (`BinaryRef="Wix4UtilCA_X64"`, objetivo
  `[#ArchivoExe]`) lo lanza con `DoAction` al pulsar Finalizar.
  Máscaras propias en `instalador/bitmaps/`: `retroly_dialog.bmp` (493×312 px,
  `RetrolyBmpDialog`) con `recursos/casete/logo.png` girado 90° a la izquierda
  en el lateral de la bienvenida, y `retroly_banner.bmp` (493×58 px,
  `RetrolyBmpBanner`) con `recursos/app_icono/256x256.png` a la derecha en
  Opciones y Confirmar. Las medidas son píxeles a 96 DPI y equivalen a los
  370×234 y 370×44 DLU de los controles `Bitmap` de WiX; el fondo es blanco
  para que los textos (Tahoma negro) se lean igual que con los bitmaps de WiX
  (493×312 / 493×58). `WixUIDialogBmp`/`WixUIBannerBmp` sustituyen los de la
  extensión UI, así que también los usan las pantallas estándar (progreso, fin,
  cancelar, error y mantenimiento), no solo Bienvenida/Opciones/Confirmar.
  `ARPNOMODIFY=1`; el asistente solo se muestra con `NOT Installed` (instalación
  nueva o actualización) y reparar/quitar usan los diálogos estándar de progreso
  y fin. No toca asociaciones ni datos del usuario; el registro solo guarda las
  claves keypath de los accesos directos y se limpia al desinstalar. Sigue sin
  firma y `msiexec /qn` instala en silencio (Inicio sí, Escritorio no).
  `retroly.msi` se publica con ese nombre fijo para no romper a los
  actualizadores antiguos (ni al 0.3.6, que busca primero un `.exe` versionado y
  cae al MSI si no existe). `scripts/instalador.ps1` en UTF-8 con BOM (PS 5.1).
- **AppImage**: `scripts/linux.sh [wsl|linux] appimage` compila release y llama
  a `scripts/appimage.sh [binario] [salida]`. Descarga `linuxdeploy` y
  `appimagetool` (AppImage continuos) en `target/appimage/herramientas` y los
  ejecuta con `APPIMAGE_EXTRACT_AND_RUN=1` (sin FUSE); monta
  `target/appimage/AppDir` y la salida es `target/release/retroly.appimage`.
  linuxdeploy arrastra librerías no esenciales (xcb/xkbcommon/fontconfig/ALSA);
  glibc, X11, Mesa y Vulkan se dejan al sistema (requisitos del README). El
  AppImage del release se compila en Ubuntu 22.04 (glibc 2.35); compilarlo en
  el WSL Ubuntu 26.04 (glibc 2.43) solo sirve para distros muy nuevas. En CI se
  instala `patchelf` y `file` junto a las dependencias de compilación.
- **Limpieza explícita de target**: opción «Hacer limpieza» en `scripts/win.ps1`
  (`-Modo limpiar -Limpieza rutina|maxima`, o se pregunta) y en `scripts/linux.sh`
  (`limpiar [rutina|maxima]`, o se pregunta). La rutina borra
  `target/{debug,flycheck0}`, los archivos sueltos de la raíz de `target`
  (salvo `.rustc_info.json`/`CACHEDIR.TAG`), todos los `*.pdb` de
  `target/release` (o `$CARGO_TARGET_DIR/release` en Linux) y los temporales del
  AppImage (`target/appimage/{AppDir,retroly.desktop,retroly.png}`), conservando
  la caché de compilación release y `target/appimage/herramientas`. La máxima
  ejecuta `cargo clean` (borra todo `target/`). No se ejecuta automáticamente al
  compilar ni empaquetar.
- **`.gitignore`**: además de `target/`, `nul`, `privado/` (claves, fuentes de
  diseño y datos locales), `*.pfx`, `*.msix*`, `*.appx*` y `ms_store_info.md`,
  ignora `datos/`, `cache/`, `*.log`, `*.tmp`, `.env*`, `*.vectorcraft`
  (contienen rutas `C:\Users\…`), `opencode.json` y carpetas de editor.

### Actualizador en la app

- **Lógica sin UI** (`src/actualizacion/`): `cliente.rs` consulta
  `https://api.github.com/repos/yizjak/retroly/releases/latest` (ureq, timeout
  15 s, User-Agent `Retroly/<versión>`; constante `REPO_GITHUB`), `modelo.rs`
  compara `X.Y.Z` con prefijo `v` opcional y elige el asset (`Asset {nombre,
  url}`; en Windows `retroly_<versión>.exe` y, si falta, `retroly.msi`; en
  Linux `retroly.appimage`; `Release::asset_actual()`), `descarga.rs` baja en
  streaming con tope de 512 MB, calcula SHA-256 con `sha2` y solo renombra si
  coincide con la línea de ese asset en `SHA256SUMS.txt`. Estados en
  `actualizacion.json` (datos): `ultimo_chequeo`
  (segundos UNIX; un fallo también lo guarda) y `pendiente {version, notas}`
  para el modal «Actualizado»; la actualización lista vive en
  `cache/actualizaciones/{retroly.msi|retroly.appimage,lista.json}` (o el `.exe`
  versionado si alguna release lo trajera) y se restaura al arrancar sin red
  (`cargar_lista` limpia la caché si ya no es más nueva).
  `INTERVALO_COMPROBACION` = 12 h; `toca_comprobar(None)` es true. Las releases
  publican solo `retroly.msi`, así que tanto los actualizadores antiguos como el
  0.3.6 (que prefiere `retroly_<versión>.exe` y cae al MSI) se actualizan con
  ese asset.
- **Frontera** `utils/actualizacion.rs`: `es_tienda()` =
  `asociaciones::empaquetado()` (MSIX); `soportada()` = Windows no-MSIX o
  Linux. `instalar()` Windows: PowerShell oculto (`CREATE_NO_WINDOW`) espera al
  PID actual y ejecuta en silencio el archivo descargado: si es `.msi`,
  `msiexec /i <msi> /qn /norestart -Wait`; si es el `.exe` de una release que
  lo traiga, lo lanza con `'/quiet' -Wait`; si sale 0 o 3010, abre
  `%LOCALAPPDATA%\Programs\Retroly\Retroly.exe`. Linux
  (`//NoRevisadoLinux`): si `$APPIMAGE` existe y su carpeta es escribible copia
  al lado con `chmod 755` y `rename()`, y relanza con un `sh` que espera al PID
  (la instancia única cerraría la nueva si arrancara antes); si no, guarda en
  `~/Descargas` y devuelve `Instalacion::Guardada(ruta)` (la UI lo avisa con
  `aviso.actualizacion_guardada`).
- **UI** (`src/ui/actualizacion.rs`, estado `Raiz::actualizacion`): al arrancar
  `iniciar_actualizacion` muestra el modal «Actualizado» si la versión actual
  casa con `pendiente` (y borra la marca), restaura `Lista` y, si
  `actualizacion_automatica` está activo y pasaron 12 h, comprueba en silencio.
  Si hay versión nueva: aviso «Descargando actualización» y descarga en segundo
  plano; al terminar, `Lista` habilita la fila «Actualizar» del sidebar (encima
  de ATAJOS, icono `play.svg`, solo visible en ese estado, también en
  `handles_seccion`) y en Ajustes → App (debajo de Créditos) el botón pasa a
  «Instalar». En Ajustes: interruptor «Actualizaciones automáticas» y botón
  manual -> «Buscando…» deshabilitado -> «Descargando…» deshabilitado ->
  «Instalar»; línea de estado para «al día»/error/«Nueva versión X lista».
  Instalar guarda sesión (`guardar_sesion_actual`), vuelca ajustes, escribe
  `pendiente` e instala; `Instalacion::Reiniciar` llama a `salir`. El
  modal «Actualizado» (`render_modal_actualizado`) es el único modal nuevo:
  `actualizacion::notas::interpretar_notas` convierte el Markdown del release
  en títulos, viñetas y texto, separa la URL de «Full Changelog» (o usa la
  release de la versión si falta) y el enlace «Ver cambios en GitHub» la abre
  con `utils::enlace::abrir`; sin cuerpo de cambios muestra
  `actualizado.gracias`. Tiene scroll suave y sin pie: se cierra con X, Esc o
  Enter/Espacio sobre la X, y bloquea rueda/teclado como los demás. La versión
  MSIX no tiene controles y muestra `ajustes.actualizaciones_tienda`.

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
- **Mini y ventanas en WSLg**: WSLg/XWayland no anuncia `_NET_WM_STATE_HIDDEN`
  ni `_NET_WM_STATE_ABOVE` en `_NET_SUPPORTED`, y su XWM no oculta con
  `WM_CHANGE_STATE`; por eso se usa `unmap_window`/`map_window` directo y la
  chincheta puede no funcionar en WSLg (sí en X11 con un WM EWMH normal).
  Multi-monitor: el root X11 es la unión de todos los monitores de Windows
  (p. ej. 2560×2520 con `rdp-2` y `rdp-0` desplazados); GPUI 0.3 solo ve esa
  unión como una pantalla, así que Retroly consulta RandR 1.5 para centrar la
  principal, la mini y validar posiciones guardadas por monitor. En WSLg el
  XWM no reparenta como Mutter/KWin y las coordenadas guardadas pueden incluir
  el desplazamiento del marco (`+8,+27`); la validación por monitor evita que la
  mini quede fuera del monitor visible.

---

## 8. Gotchas de esta máquina (Windows)

- Toolchain por defecto `windows-gnu` **no tiene `dlltool`** → falla al compilar `windows-sys`. `rust-toolchain.toml` fija `channel = "stable"` sin triple (rustup resuelve el host); si en Windows el rustup quedó GNU, forzarlo con `rustup default stable-x86_64-pc-windows-msvc` (requiere VS 2022 Build Tools con workload C++).
- Sin el workload C++, `link.exe` resuelve al `link.exe` de Git y da *"extra operand"*. La solución es instalar `Microsoft.VisualStudio.2022.BuildTools`.

