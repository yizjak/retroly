# AGENTS.md — Guía para agentes

Punto de entrada del proyecto: **qué** se construye, **cómo** está organizado y
**qué reglas** no se rompen.

## 🧭 Dónde va cada cosa

| Documento | Contiene |
|---|---|
| `AGENTS.md` (este) | objetivo, arquitectura, funcionalidad, pulido, reglas y convenciones |
| `documentado.md` | API y pitfalls de GPUI/`gpui-base`/`rodio`/`lofty`, componentes de `comps/`, notas de implementación y empaquetado |
| `README.md` | producto, tecnologías usadas, cómo ejecutar y notas de Linux/WSL |
| `release.md` | publicación en GitHub (instalador EXE, AppImage, SHA256SUMS), actualizador y empaquetado manual |

**Regla de oro:** toda firma, componente, medida o pitfall vive en `documentado.md`;
aquí solo se referencia (`ver documentado §X`). No dupliques detalle técnico.

---

## 🎯 Objetivo

Reproductor de música retro-futurista en **Rust (2024) + GPUI** para **Windows 10/11**
y **Linux** (X11/XWayland y WSLg). Lee **FLAC / WAV / MP3 / M4A / AAC** desde
carpetas configurables.

Comportamiento y estilos propios de Retroly (botones pixelados, casete 2.5D,
marquesina, scroll suave, mini, Snap Layouts, Mica Alt) son trabajo de
`src/comps` y `src/ui`; `gpui-base` aporta interacción/foco, no el aspecto.

---

## 🧱 Principios de diseño

1. **Simplicidad**: compila, reproduce y se ve bien; nada de features no pedidas.
2. **Separación estricta**: `coleccion` (datos), `play` (audio), `ui`/`comps`
   (UI GPUI), `ajustes`/`sesion` (persistencia). La UI no habla con `rodio`: pasa
   por `play::motor`.
3. **Estética centralizada**: colores, tipografía y medidas salen de
   `src/tema.rs`, `src/paleta_album.rs` y `src/ui/tema.rs`/`src/comps/tokens.rs`.
   Cero valores hardcodeados.
4. **Errores explícitos**: `thiserror` en módulos, `anyhow` en `main`/arranque.
5. **Sin `unwrap()` en producción**; solo `expect("msg")` en `main` o en
   inicialización de arranque justificada.
6. **Doble plataforma**: ver la sección siguiente.

---

## 🪟🐧 Doble plataforma (Windows primero)

Windows y Linux son plataformas de primera clase por diseño. El shell GPUI se
verifica en Windows; el desarrollador está verificando la interfaz y funciones de
Linux en WSL (WSLg).

- **Plataforma activa: Windows.** Edita, compila y prueba en Windows con
  normalidad (`cargo check`/`cargo test`). No ejecutes la app (`cargo run`) para
  probarla visualmente; esa pasada la hace el desarrollador.
- **Linux/WSL**: el desarrollador verifica visualmente la interfaz y funciones en
  WSL. Los agentes no ejecutan la app en Linux (`cargo run`), pero sí pueden
  sincronizar con WSL y ejecutar pruebas no visuales en Linux (`cargo check`/
  `cargo test`).
- **Compatibilidad dual por diseño.** Si una función es posible en ambos SO, se
  hace en ambos detrás de la misma función pública; si un SO no la ofrece, se
  degrada con una pieza por SO o un `no-op` documentado. No dejes un `#[cfg]` sin
  contraparte.
- **`utils/` es la frontera**: ahí viven las rutas de sistema y llamadas nativas,
  con `no-op` documentado en el otro SO. Hay `#[cfg]` de plataforma también en
  `ajustes`, `arranque`, `play::motor` y `ui` donde el comportamiento difiere.
  Ejemplos: `ventana`, `controles_media`/`mpris`, `instancia`, `asociaciones`,
  `barra_tareas`, `enlace`, `carpeta`.
- **Dependencias por plataforma** en `[target.'cfg(...)'.dependencies]`; el
  código compartido solo usa dependencias comunes.
- **No supongas gestor de ventanas**: barra, arrastre, «siempre encima», foco y
  z-order dependen del entorno (Mutter, KWin, Weston/WSLg). En Linux el marco lo
  pone el gestor de X11/XWayland.
- **Código nuevo potencialmente variable**: si varía o puede variar entre SO
  (`#[cfg]`, APIs nativas, rutas, comandos, variables de entorno, ventanas, audio
  o sistema de archivos), escribe ambas piezas y deja `//NoRevisadoLinux` en el
  punto Linux o potencialmente variable. No lo pongas en código nuevo genérico ni
  en código existente; retíralo solo cuando se verifique en Linux.
- **Notas de Linux/WSL**: entorno, WSLg y scripts viven en `README.md` y documentado
  §7. No las dupliques aquí.

---

## 🗂️ Estructura

```
src/
├── main.rs              Arranque GPUI: instancia única, diagnóstico, ventana y tema.
├── arranque.rs          Arranque común sin UI (proceso, almacenamiento, ajustes, asociaciones).
├── ajustes.rs           `Ajustes` + enums de tema/idioma/categoría/color (config.json).
├── paleta_album.rs      Extracción Material 3 pura (PaletaAlbum, PaletasCaratula).
├── sesion.rs            `Sesion`: cola, pista en curso, volumen, BUCLE, REPETIR.
├── recursos.rs          Fuentes, iconos y SVG/PNG incrustados.
├── tema.rs              Paletas, constantes y medidas puras de UI.
├── idioma/              Idioma activo, catálogo ES/EN/ZH y detección del sistema.
├── coleccion/           Datos: escaneo, metadatos, modelos, favoritos, listas, índice.
├── letras/              LRCLib sin UI: modelo, parser LRC, cliente HTTP, caché, servicio.
├── play/                Audio: `motor` (rodio + vúmetro) y `cola` circular.
├── comps/               Componentes base Retroly sobre GPUI/`gpui-base`.
│                        tokens, pintura pixelada, controles, campo, deslizador,
│                        overlays, scroll, interacción.
├── ui/                Shell GPUI: activos, arranque, tema base, raíz (`raiz.rs`),
│                        acciones, sidebar, barra de título, ordenar, selección,
│                        menús, escritorio, modales, ajustes, edición y formulario;
│                        `categorias/` (vistas y detalles) y `reproductor/` (barra,
│                        casete, pantalla completa, letras, mini).
└── utils/               Sin UI: persistencia, ventana, guardar, instancia
                         (named pipe/socket), asociaciones, diagnóstico, carpeta,
                         formateo, energía/ahorro de batería, barra de tareas y
                         controles multimedia. Cada frontera tiene una pieza por
                         SO con `#[cfg]`.
```

---

## 🏛️ Arquitectura y datos

- **Un solo `Entity` raíz (`Raiz`)**; el render de cada pantalla es `impl Raiz`
  repartido en `ui/*.rs` (sin entidades separadas ni *plumbing*). La mini es la
  excepción: `Mini` es una entidad propia de su segunda ventana.
- **Audio**: `ui` → `Raiz` → `play::motor` → `rodio` (síncrono y thread-safe).
- **Async**: escaneo, carátulas, paletas, placas del casete y letras en
  `cx.background_spawn(...)` + `cx.notify()`.
- **Persistencia**: `config.json`, `sesion.json`, `listas.json`,
  `favoritos.m3u8`, `favoritos_albumes.json` y `letras.json` (pines) en datos; `coleccion.json` (índice),
  carátulas y `letras/` en caché. Escrituras atómicas y agrupadas (documentado §5.2).
- **Vista inmersiva**: overlay animado sobre el layout, que **sigue montado**;
  su estado (`Cerrada/Abriendo/Abierta/Cerrando`) y la generación de transición
  viven en `Raiz`.
- **Instancia única**: las aperturas siguientes reenvían rutas por pipe/socket.
  `main.rs` abre la principal oculta si hay archivo y abre la mini; la cola temporal
  no se persiste y conserva la sesión anterior (documentado §1, §5.1).
- **Vendoreados**: `vendor/gpui_platform` y `vendor/gpui-base` están fijados en
  `[patch.crates-io]` solo para desactivar `windows-manifest` (duplicaría el
  `.res` de `build.rs`, LNK1241); `vendor/gpui_platform_linux` elige el visual
  X11 opaco en vez del ARGB (gpui#192: ventana negra con lavapipe sobre Xvfb,
  ver documentado §7.3). `vendor/gpui`, `vendor/gpui_renderer_d3d11` y
  `vendor/gpui_renderer_wgpu` son la 0.3.0 con el backport local del PR #999 de
  `gpui` (`backdrop_blur`): el núcleo añade el estilo y el plan, D3D11 y WGPU
  implementan el blur (Windows y Linux). Revisar si upstream lo permite antes
  de volver a crates.io.

---

## 🎨 Reglas de color

La interfaz se tiñe con la paleta de la carátula. Todo color sale de
`src/tema.rs`, `src/comps/tokens.rs` o de una `PaletaAlbum`
(`src/paleta_album.rs` / `ui/tema.rs`). La mecánica y las mezclas están en
documentado §4.

**Prioridad (`Raiz::paleta_interfaz(cx)`):**

1. **Detalle de un álbum, o de una lista con portada propia**, con «Página de
   Álbum Adaptada» → paleta completa de su carátula. Sin el ajuste, la página y
   el cromo siguen la regla 2. Una lista sin portada no inventa colores.
2. **Pista sonando con paleta extraída** y «Colores inteligentes globales»
   activos → superficies de la pista (panel, panel alternativo, acento,
   sobre-acento y borde) con fondo y textos del tema.
3. **Resto** → `PaletaAlbum::del_tema()` (verde lima por defecto).

Sin carátula o sin paleta extraíble **no se inventan colores**: se conserva el
tema y la última paleta válida mientras se extrae. La vista inmersiva y la barra
usan `Raiz::paleta_pantalla(..)`.

Los hover de la interfaz y las filas de pista salen de la paleta visible en su
página (`PaletaAlbum::hover()` / `hover_fila()`); la fila seleccionada usa el
mismo color que el hover.

**Qué se tiñe fuera del detalle del álbum** (con pista sonando): el cromo
(sidebar y barra de título) y los controles toman de la pista `panel`,
`panel_alt`, `acento`, `sobre_acento` y `borde`; `fondo` y los textos siguen en
el tema. **No se tiñen** el fondo de la página, los textos, el sidebar acrílico
ni el fondo del aviso de escaneo. El modal de ajustes sigue `paleta_modal` en
acento, hovers y controles como Atajos; solo su caja de créditos (isotipo,
`RETROLY` y enlaces) conserva el verde del tema.

El detalle del álbum, y el de una lista con portada, tiñen fondo, paneles y
textos. La página de artista y la lista sin portada conservan la paleta general
(regla 2). **«Fondos de color»** (`Ajustes::usa_fondos_color()`, activo por
defecto y en `Colorido`) apagado pone el fondo del tema en la vista inmersiva,
la mini y las páginas de álbum y lista; el resto de la paleta no cambia.

**Texto sobre acento**: usa `paleta.sobre_acento` (el `on-primary` de la
paleta).

**Reproductor**: con «Colores en reproducción» activo, la barra y la vista
inmersiva (casetera y letras) siguen a la pista en curso; apagado, la casetera,
las letras y la mini usan el tema y la barra usa `paleta_interfaz()`. Con él
activo y sin pista, `paleta_reproduccion()` sigue a la página principal; con
pista sin carátula mantiene `PaletaAlbum::del_tema()`. El fondo inmersivo funde
al cambiar de pista (360 ms) solo con «Colores en reproducción» y «Fondos de
color». Los modales abiertos sobre la inmersiva (Información, Letras
encontradas, Atajos, editores, fusión, formulario y confirmaciones) y el menú de
opciones de la pista usan `Raiz::paleta_modal`; con la inmersiva minimizada, el
menú y la información de la barra usan `Raiz::paleta_reproduccion`.

**Ajustes de color:** el nivel `Colores de la Interfaz` se deriva de los cuatro
interruptores guardados (`interfaz_colorida`, `colores_reproduccion`,
`colores_album`, `fondos_color`):

- `Neutro`: los cuatro apagados; todo vuelve al tema y se ocultan los
  interruptores.
- `Colorido` (defecto): los cuatro encendidos; el fondo lo decide `Fondos de
  color` (activo).
- `Personalizado`: combinación mixta; se muestran cuatro tarjetas
  independientes (ninguna depende ni apaga a otra) para colores inteligentes
  globales, colores en reproducción, página de álbum adaptada y fondos de color.
  Pulsar una tarjeta fija ese nivel en la vista y enciende los cuatro
  interruptores (`Colorido`/`Personalizado`) o los apaga (`Neutro`); el nivel no
  se recalcula mientras el modal siga abierto y se deriva de nuevo al reabrirlo.
  Volver a pulsar el nivel activo no hace nada.
- Un `config.json` con el antiguo campo `colores` migra los interruptores según
  ese nivel y deja de guardar el campo.
- Tema claro/oscuro/sistema: la paleta se deriva por apariencia desde la misma
  extracción, sin redecodificar la carátula.

**Uso**: obtén la paleta con `Raiz::paleta_interfaz(cx)`; `tema::acento()` solo
se usa en la frontera del tema (`comps/tokens.rs` y `comps/controles.rs`, nunca
en `ui/`). `del_tema_con_superficies(..)` pinta el cromo y los controles sin
tocar fondos ni textos; no sustituye a la paleta completa del álbum.

---

## 📦 Dependencias

| Crate / build-dep | Uso |
|---|---|
| `gpui` 0.3, `gpui_platform` 0.3, `gpui-base` 1.0 | Framework de UI GPUI, backend y base de interacción/foco |
| `rodio` | Reproducción de audio |
| `lofty` | Metadatos y carátula |
| `image` (`png` + `jpeg`) | Thumbnail 192 px, versión de 480 px y carátula del editor (recorte, escala y JPEG) |
| `walkdir` | Escaneo de directorio |
| `notify` | Observador de cambios (`utils/observador.rs`) |
| `ureq` | Búsqueda de letras en LRCLib (`src/letras`) |
| `trash` | Mover archivos a la papelera |
| `serde`, `serde_json` | Configuración, sesión, listas, letras e idioma |
| `sha2` | Verificación SHA-256 de la actualización (`SHA256SUMS.txt`) |
| `sys-locale` | Idioma del sistema para `Auto` |
| `dirs` | Rutas estándar de datos/caché/música |
| `raw-window-handle` | Acceso a la ventana nativa (`HWND` en Windows) |
| `windows` (solo Windows) | `ITaskbarList3`, SMTC, aviso de ahorro de batería y diálogos/registro de Windows |
| `zbus` (solo Linux) | MPRIS 2 y teclas multimedia |
| `x11rb` (solo Linux) | Soporte X11 auxiliar |
| `anyhow` / `thiserror` | Errores en `main`/arranque / en módulos |
| `mcu-quantize`, `mcu-score`, `mcu-scheme`, `mcu-dynamiccolor`, `mcu-hct` | Paleta Material 3 |
| `winresource` (build-dep) | Manifiesto + icono del `.exe` |

Reglas:

- **No añadir crates** ni tocar features sin consultar. `Cargo.toml` solo se toca
  con justificación en el commit/PR.
- **Sin features de shell**: el binario es siempre GPUI.
- `gpui` sin `windows-manifest` (y con `default-features = false`, `font-kit`,
  `x11`); `gpui_platform` con `default-features = false, features = ["x11"]`.
- `vendor/gpui_platform` y `vendor/gpui-base` están parcheados con
  `[patch.crates-io]` para desactivar `windows-manifest` (y las features por
  defecto que lo activan). **El único `.res` del binario lo crea `build.rs`**
  (manifiesto + iconos); si se actualizan esos crates, comprobar que no vuelva
  a activarse `windows-manifest` o el enlace falla con LNK1241.
- `vendor/gpui_platform_linux` está parcheado con `[patch.crates-io]` para
  elegir el visual X11 opaco; sin él la ventana sale negra con Vulkan software
  (lavapipe) sobre Xvfb (gpui#192, documentado §7.3).
- `vendor/gpui`, `vendor/gpui_renderer_d3d11` y `vendor/gpui_renderer_wgpu` se
  parchean con `[patch.crates-io]` para el backport de `backdrop_blur` del
  PR #999 (D3D11 en Windows y WGPU en Linux). Al actualizar GPUI, retirar o
  rehacer el backport; `vendor/gpui` y `vendor/gpui_renderer_d3d11` deben
  conservar `default-features = false` sin `windows-manifest`.
- `trash` con `coinit_multithreaded` y `catch_unwind` (documentado §3.1).
- `ureq` con rustls/ring/gzip + `json`, sin `platform-verifier`, `native-tls` ni
  `aws-lc` (documentado §5.5).
- `build.rs` combina los `.ico` y el manifiesto en un único `.res` (ID 1 app, ID 2 tipo de archivo).
  `.cargo/config.toml` fija `+crt-static` en MSVC.

---

## ⚖️ Licencia y terceros

- **Retroly: `AGPL-3.0-only`** (`LICENSE`) + **licencia comercial** (`NOTICE`).
  Copyright de Yizjak <retroly@yizjak.com>.
- `LICENCIA_TERCEROS.md` se regenera con
  `cargo about generate about.hbs -o LICENCIA_TERCEROS.md`; no lo edites a mano
  y regénéralo tras cambiar `Cargo.lock`.
- `about.toml` es la lista blanca de licencias. Verifica compatibilidad con
  AGPLv3 + comercial antes de añadir dependencias.
- Las dependencias `MPL-2.0` se usan sin modificar; si se modifican, hay que
  publicar su fuente.
- Las contribuciones externas requieren un CLA para poder ofrecerlas también
  bajo la licencia comercial.

---

## 🧩 Funcionalidad por área

> El *cómo* técnico vive en `documentado.md` o en el código. Aquí solo el inventario.
> ✅ implementado · ⏳ pendiente.

### Colección y datos

- [x] Escaneo de FLAC/WAV/MP3/M4A/AAC con `walkdir`; metadatos y carátula con
  `lofty`.
- [x] `Pista`, `Album` y `Coleccion`; año para ordenar; géneros de los tags
  (`GENRE`/`TCON`, sin repetir) en la pista y unidos en el álbum, visibles en la
  cabecera y en la info técnica; artista del álbum inferido de `TrackArtist`.
- [x] Índice persistido para arranque instantáneo; escaneo incremental por
  tamaño + `mtime` (v6). `Reescanear` es completo y relee todos los archivos,
  pero conserva las pistas de raíces ausentes o subcarpetas ilegibles; cambiar
  carpeta no reescanea las conservadas: al añadir solo se recorre la carpeta
  nueva con progreso en vivo (`escanear_raices_con_progreso`) y aviso
  «Terminado en Xs»; al quitar solo se retiran sus pistas en memoria, sin estado
  de escaneo ni aviso, y sin limpiar la caché; una colección confirmada vacía
  borra el índice. Un solo
  escaneo a la vez con generación, tarea cancelable y comprobación pendiente:
  cargas viejas no pisan una colección recién reiniciada. Con índice, la
  colección se pinta al instante y el incremental corre en silencio (sin
  cambios no toca la UI). El sondeo de respaldo de montajes degradados es cada
  30 s.
- [x] Primer escaneo (colección vacía) progresivo en vivo: `escanear_incremental_con_progreso`
  emite cada pista leída y `Raiz` agrupa por lotes (~150 ms) con
  `AgrupadorProgresivo`, que actualiza solo los álbumes tocados y conserva el
  orden de aparición. Durante el escaneo
  solo se ven Álbumes, Canciones y Listas (Artistas/Favoritos y recuentos
  del sidebar ocultos), el contador va en el mensaje de carga y en la píldora de
  escaneo, «Ordenar» queda oculto, los álbumes/canciones se añaden al final sin
  saltos y al terminar se reordena todo y se muestra el aviso «Terminado en Xs»
  / «1min 40s» con la duración del escaneo. Se puede navegar y reproducir lo ya
  cargado; el índice se guarda solo al final.
- [x] Detección en vivo con `notify` (debounce 2,2 s) y sondeo de respaldo en
  Linux `/mnt`, montajes de red (incluidas unidades mapeadas), UNC y un watcher
  que falla en marcha; comprobación al recuperar el foco.
- [x] La vista abierta de un álbum se conserva al reindexar (por título/artista
  o rutas); si se queda sin pistas, vuelve a `Vista::Principal`.
- [x] Carátulas de 192/480 px con caché por bytes (las visibles en la rejilla de
  álbumes no se expulsan aunque superen el presupuesto, para que no pestañeen
  con zoom reducido o pantallas grandes), carga diferida y listas
  virtualizadas. Las carátulas sin imagen muestran el icono de curvas centrado;
  la mini no lo pinta.
- [x] Menú contextual de pista («Abrir en la carpeta» encima de «Editar») y
  editor de metadatos. El detalle del álbum añade su menú «Opciones» (solo con
  más de una pista): edición masiva de datos compartidos (álbum, artista, artista
  del álbum, género y año) sin tocar título ni número de pista, «Añadir a la
  Lista» y «Añadir a la Cola» con sus submenús para todas las pistas del álbum,
  y borrado del álbum completo con confirmación única (papelera por defecto o
  borrado permanente mediante casilla, que pinta el botón en rojo) y respaldo permanente. Al editar se
  actualizan las entradas de la cola, los metadatos publicados en el sistema y
  las pistas hermanas si se vacía `AlbumArtist`. Al borrar pistas se limpian las
  cachés de letras y carátulas huérfanas y los pines afectados.
- [x] Carátula editable en los modales de pista, álbum y lista: recuadro con
  borde de resalto; botones de cambiar y quitar/restablecer; selector PNG/JPEG
  hasta 2000 px, recorte cuadrado centrado y JPEG 1000 px en borrador; al
  guardar se incrusta o se quitan todas las imágenes; Guardar deshabilitado hasta
  que cambia algo (al crear una lista sigue activo).
- [x] «Fusionar con…» como botón izquierdo del pie de «Editar álbum» (ya no
  está en el menú «Opciones»): al pulsarlo el editor se cierra manteniendo el
  velo y la fusión entra cuando el panel del editor desaparece, sin doble fondo
  oscuro; selector con buscador de
  todos los demás álbumes, selección única con check, opciones de carátula
  origen/destino enfocables con anillo, confirmación previa, búsqueda sin doble
  borde, rueda suave y teclado en capas (`Tab` enfoca el cuadro de la lista,
  `Enter` entra a recorrer filas y `Esc` vuelve al panel; foco en orden visual
  carátulas → buscador → lista → pie → X).

### Reproducción y cola

- [x] `play::motor` (rodio + vúmetro) y cola circular; `BUCLE` y `REPETIR`
  persistentes; auto-avance y salto con envoltura. `BUCLE` vive en la cabecera
  del modal de cola. Siguiente y anterior conservan el
  estado de pausa: si la pista estaba en pausa, la nueva se carga en pausa.
- [x] Reproducir/aleatorio de álbum, artista, canciones y favoritos. Sin cola,
  el transporte arranca el aleatorio de Canciones. El «Aleatorio» del álbum solo
  aparece con más de dos pistas; «Reproducir» siempre.
- [x] El botón «Reproducir»/«Todo» de álbum, artista, lista, canciones y
  favoritos se convierte en «Pausa» mientras suena la cola creada desde esa
  vista; al pulsarlo pausa o reanuda. Reserva de ancho de etiqueta; el origen de
  la cola se guarda con la sesión.
- [x] Cola como modal (ya no es categoría del sidebar): botón de cola junto a
  Opciones en la barra del reproductor y en la cabecera de la vista inmersiva.
  Cabecera con «[#] En cola», chip `BUCLE` con interruptor a la derecha y cierre
  a su derecha; lista virtualizada con filas, número, pista actual, selección,
  arrastre para reordenar y reproducción al pulsar; estado vacío «La cola está
  vacía». Menús «Añadir a la Lista» y «Añadir a la Cola» (Al final, Después de
  esta canción, Reproducir en nueva cola) sin duplicar y omitiendo la pista que
  suena.
- [x] Seek y volumen arrastrables con rueda/trackpad, porcentaje editable, mute,
  info técnica y `ATAJOS`; línea de seek/duración integrada siempre visible sobre
  el transporte, que tiene alto fijo y no se mueve cuando la fila de seek se
  despliega encima; rellenos simétricos de 6 px en sidebar y barra; carril
  vertical de volumen en la barra con animación y cierre
  por clic fuera; popup de volumen de la barra y capa de la mini aparecen y
  desaparecen con la máscara y el fundido de los menús solo en vertical (barra
  de abajo arriba, mini de arriba abajo); volumen cuantizado al 1 %; monitor de
  forma de onda en el grupo derecho de la barra (`ui/reproductor/onda.rs` sobre
  `MotorAudio::onda()`), en el acento de la barra: dos hilos con dinámica propia
  (graves y agudos) a partir de picos recientes normalizados al
  máximo de la ventana (detalle también a volumen alto), con curva, suavizado y
  ventana centrada que muere en dos puntos; cada hilo se inclina a su lado con
  `hilo_inclinado` y `SESGO_ONDA` (graves hacia arriba, agudos hacia abajo):
  con el signo a favor alcanza su altura máxima y en contra cruza al otro lado
  solo una fracción (`1 - 2 * SESGO_ONDA`), sin franja plana en el centro, así
  se cruzan sin mezclarse del todo; en calma, pausa o fin sus dos hilos
  plegados forman la línea central (sin línea base aparte), con envolvente
  animada de amplitud y de opacidad sobre el acento de la barra (atenuada en
  pausa, plena al sonar); plano con `reduce_motion`. Un clic cicla entre
  `hilo_frecuenciador` (doble hilo, por defecto), `onda_amplitud` (banda
  simétrica rellena del inicio, `indicador_onda_amplitud`) y `puntitos`
  (indicador animado de tres puntos), persistido en `Ajustes::monitor_barra`
  (migra el antiguo `onda_barra`); con ahorro de batería del sistema el monitor
  se fuerza a `puntitos` sin tocar el ajuste y no cicla al pulsar, y al volver
  a modo normal recupera la animación elegida; la cajita tiene caja de hover con espaciado
  interior igual a la de los botones vecinos (`silueta_pixelada` con
  `paleta.panel_alt`, sin tooltip) y refuerza la opacidad del monitor o de los
  puntos en pausa para que se sigan viendo sobre ella; el indicador de tres
  puntos sigue en listas; la casetera de la inmersiva clona el mismo monitor
  bajo la info de la canción (misma animación y clic para cambiarla, caja del
  ancho de la portada con el alto delgado de la barra y puntos algo menores que
  el área interna); el de la barra no se calcula con la inmersiva abierta (solo
  reserva su caja); ambos monitores son enfocables en modo teclado (anillo de
  foco en la caja) y `Enter` cicla la animación igual que el clic; el título de
  la inmersiva (`CASETE`/`LETRAS`) va solo, sin puntos.
- [x] Salida de audio elegible: el menú de opciones de la barra y de la vista
  inmersiva tiene «Salida» con submenú de dispositivos disponibles (marcado el
  activo); la elección se guarda como prioridad en `Ajustes::salida_audio`. Si
  el dispositivo preferido no está disponible se usa el del sistema y, si
  tampoco, cualquier otro de salida. Los cambios del sistema
  (`StreamInvalidated` / `DeviceChanged` / `DeviceNotAvailable`) no imprimen
  aviso y el reloj reabre el sink conservando pista, posición, volumen y
  pausa; `MotorAudio::salida()` actualiza dispositivo, frecuencia y canales en
  la info de la pista.
- [x] Persistencia de cola, pista en curso, volumen y tamaño/maximizado; reloj
  de reproducción ~30 fps solo con audio y ventana visible o mini abierta; X de
  barra/inmersiva con cola temporal.
- [x] Menú punteado de la pista en reproducción (barra e inmersiva) solo para
  pistas indexadas; estrella de favoritos solo para pistas de la colección.

### Vista inmersiva y casete

- [x] Casete 2.5D, casetera, letras, inclinación y cruz de brillo; abre en la
  casetera (el casete suelto es la alternativa, recordada en `casete_clasico`);
  parallax al cambiar de pista.
- [x] Carretes y bobinas antihorarios a la misma velocidad para cualquier
  duración, con llenado proporcional a la duración (tope 3 min 30 s) y giro
  continuo extrapolado entre ticks del reloj; anillo 2/6 px en pausa/reproducción.
- [x] Casete: fórmula de inclinación/parallax con zona fantasma de 20 px, caja
  transformada (`Caja`), etiqueta sin marquesina con sus medidas, rótulo
  `RETROLY` en DotMatrix a media altura de la etiqueta y escalado con el
  casete, con sombra y acento del contexto (se oculta con ella en la
  casetera), icono de
  curvas sin carátula, cruz de brillo, sacudida al pulsar siguiente/anterior y
  placas/cinta rasterizadas en segundo plano al ancho mostrado (bucket 64 px,
  tope 1792; un solo trabajo en vuelo con generación) con caché de actual y
  anterior que suelta la antepasada (`CachePlacasCasete`). La paleta de la
  inmersiva se asienta 260 ms tras el último cambio de pista antes de aplicar
  fondo, acento y placas (`paleta_pantalla_aplicada`), para no marear ni
  rasterizar en cadena con «Siguiente» rápido. La portada grande conserva
  actual y anterior y libera la antepasada (`CacheCaratulas::eliminar`); solo
  se precarga si la principal está visible o la inmersiva abierta (en modo
  mini-only no se decodifica).
- [x] Casetera con marco de acento, radios concéntricos, resplandor de vúmetro
  detrás del panel, velo/ojo de hover al 50 % con el radio de la carátula, texto
  de 28/14 px y «—». Los carretes (anillo, punteado de tres puntos y punto
  central) laten al reproducir/pausar en 280 ms con `ease_out_quint`: el borde
  engrosa (2↔6 px), el punto crece (hasta 1,35×), el color pasa suavemente entre
  `tenue` y el acento de la paleta y la opacidad del conjunto sigue la
  intensidad de la pista (`0,4→1,0`) y vuelve suavemente a la base al pausar.
- [x] La vista se abre y cierra con un morph de la caja bordeada de la barra
  flotante (`bounds_barra_reproductor`) hasta toda la ventana y vuelta: radio y
  borde se asientan, la barra se funde en el primer 30 %, el contenido de la
  inmersiva entra del 40 % al 100 % y el fondo pasa de translúcido a sólido;
  al abrir, la casetera/casete sube desde abajo un 20 % de su altura con
  ease-out cúbico (solo en `Abriendo`, sin animación inversa al cerrar ni con
  letras); avanza por frame
  al ritmo del monitor; fondo con fundido de 360 ms y respeto de `reduce_motion`.
- [x] Carátula de casetera y etiqueta del casete son tab stops con anillo; `Enter`
  alterna entre ambas vistas; en modo teclado el foco pasa al equivalente.

### Letras

- [x] Pestañas `SINCRONIZADAS` → `DEL ARCHIVO` (abre en `SINCRONIZADAS`),
  búsqueda automática en LRCLib al abrir, cambiar de pestaña o de pista, y
  búsqueda en cascada (artista+título+álbum → sin álbum → nombre de archivo).
  Si la letra incrustada viene sincronizada (LRC `[mm:ss]`, marcas inline
  `<mm:ss.xx>` o etiquetas de voz `v1:`/`v2:`/`v1000:`, que se ocultan sin
  tocar el archivo), se coloca primera en
  `SINCRONIZADAS` y en los resultados como `DEL ARCHIVO`, se
  selecciona por defecto (salvo pin del usuario), usa la misma dinámica de
  karaoke que LRCLib y en el pie de `SINCRONIZADAS` solo muestra `DEL ARCHIVO`,
  `En caché` o vacío (nunca `SINCRONIZADA`; `DEL ARCHIVO` no tiene pie de
  estado ni botón de búsqueda); `DEL ARCHIVO`
  muestra «Esta letra sí está sincronizada en el archivo.» y el botón «Ver
  sincronizada» que lleva a `SINCRONIZADAS` y fija la letra del archivo aunque
  hubiera otra elegida por el usuario. Se puede cambiar a otra o buscar en
  LRCLib.
- [x] Letras con espaciado `ESPACIO_S` entre líneas y en el relleno de cada una.
- [x] Karaoke con línea activa en píldora de acento, centrado suave,
  deslizamiento por frame y salto al pulsar una línea; scroll manual pausa el
  seguimiento 4 s y botón flotante `subir`/`bajar` para recentrar; navegación de
  líneas con teclado.
- [x] Atribución a LRCLib con enlace y cursor de mano (en el modal es un
  enlace centrado con icono y clic solo en el enlace; con la letra del archivo
  muestra `LETRA DEL ARCHIVO` sin enlace), estados de búsqueda/sin
  resultados/sin conexión, marca `En caché` en el pie de `SINCRONIZADAS` y
  `BUSCAR` de solo icono (solo en esa pestaña).
- [x] Etiqueta al pie `título · artista` centrada, 14 px en acento y Kode Mono
  con marquesina; modal «Buscar letras» con consulta editable, refrescar,
  vista previa (más compacta; sin previa en la del archivo), insignias y pin
  por pista; lista con foco de cuadro completo y
  navegación por tarjetas con `Enter`/`Esc` como en fusión; memoria acotada,
  caché/pines persistentes con limpieza al borrar pistas, pestaña y visibilidad
  recordadas. En «Buscar letras» la letra sincronizada del archivo sale
  primera con título `DEL ARCHIVO` (solo título y botón de acción), sin
  previa, y con botón «Usar esta»/«En uso» como el resto.
- [x] `DEL ARCHIVO` se atenúa sin letra embebida pero sigue pulsable.

### Favoritos y listas

- [x] Favoritos como playlist real, con exportación e importación `.m3u8`
  (varios archivos fusionados sin duplicar; solo audio soportado).
- [x] Listas propias: crear, renombrar/borrar, añadir pistas, reordenar,
  exportar e importar (varios M3U8 crean o fusionan una lista por nombre de
  archivo); portada propia en `datos/caratulas_listas` visible en tarjeta y
  cabecera.
- [x] Estados vacíos con `Crear`/`Importar` centrados y subbarra centrada;
  arrastre con hueco/fantasma.

### Interfaz y estética

- [x] Sidebar colapsable con recuentos, rótulo `RETROLY`, plegado animado por
  frame, hover/accento y foco de teclado; filas a 8 px del borde, relleno
  horizontal de 8 px y vertical de 4 px; contraído a 50 px; `ATAJOS` (F1) y
  `AJUSTES` (F2).
- [x] Escala tipográfica unificada en `tema.rs` (`TEXTO_S/M/L/TITULO`:
  12/14/18/24 px; el antiguo 16 px integrado en M y el antiguo XL ahora es L;
  karaoke 17/22 redondeado y parallax 24→36 con tokens propios; excepciones
  compactas `TEXTO_BUSCADOR`/`ALTO_BUSCADOR` 28 y `ALTO_CAMPO_COMPACTO` 20) e
  iconos en enteros agrupados en `ICONO_S` 14 (seek de barra, contraer/expandir
  sidebar y topbar de la mini),
  `ICONO_M` 16 (por defecto, sidebar, barra de título principal y cabecera de
  la inmersiva: menús, acciones, filas, botones de ventana y bocina mini), `ICONO_L` 18
  (transporte de mini y barra, recentrar, curvas del casete) e `ICONO_REP` 22
  (solo anterior, play/pausa/aleatorio y siguiente de la inmersiva); cajas de botón
  22/26/30 y reproducción 34; play 44; mini: transporte 18 en caja 36, bocina 16 en caja 26,
  columna 48; ojo, curvas de portada y cinta del casete quedan relativos a su
  contenedor); todas las
  medidas de la tabla (campos, botones de texto, insignias 22/18, portada de
  lista 32, X y acciones 30, desplegables 28, isotipo y créditos, times y aviso
  derivados de `TEXTO_M`) viven en `tema.rs`; interlineados en em
  (`INTERLINEADO_TITULO` 1,05; texto base 1,4286; casete 1,15; insignia 18/14)
  convertidos con `alto_linea` redondeado (`alto_titulo_h4()` = 25 px) y hueco
  título-artista de la tarjeta de álbum a 2 px.
- [x] Cambio de categoría animado: la página actual se funde con un velo del
  fondo del tema (130 ms, 8 px hacia arriba/abajo según el orden del sidebar) y
  la nueva emerge (165 ms); el velo funde el contenido como un todo (sin
  opacidad por elemento, sin transparencias internas) y el cambio ocurre solo
  con el velo opaco; la paleta de la interfaz (barra de título, sidebar y
  controles) se mezcla suavemente de la anterior a la nueva durante la entrada;
  clics rápidos durante la salida
  conservan el fundido y solo cambian el destino; el fondo resaltado de la
  categoría se desliza con un muelle crítico hasta la elegida (también en clics
  rápidos, sin esperar la salida de la página); `reduce_motion` cambia al
  instante.
- [x] Espaciados estándar S/M/L (`tema::ESPACIO_S/M/L`) en toda la interfaz:
  sidebar, barra del reproductor, mini, menús, modales, listas, letras, edición
  y ajustes.
- [x] Zoom de interfaz (`EscalaInterfaz`, `Ajustes::escala_ui`): selector
  desplegable de porcentajes (80/90/100 por defecto/110/125 %, mismo patrón que
  el idioma); factor global aplicado en `tema.rs` sobre las medidas de diseño
  mediante `comps::tokens::px/fu/a_diseno`; tarjeta «Tamaño de la interfaz» en
  Ajustes justo debajo de «Categoría al abrir», persistente, atajos globales
  `Ctrl +` / `Ctrl -` (también en la mini), mini y mínimos de ventana
  escalados, pixel art alineado a la rejilla del dispositivo con
  `scale_factor × zoom`, y geometría de ejecución (bounds, scroll, puntero,
  medidas de texto) sin doble escala. `Restablecer` vuelve a 100 %.
- [x] Tarjeta principal con esquinas izquierdas redondeadas a escala de
  dispositivo, borde solo en la izquierda (la barra flotante llega al borde
  inferior) y máscara opaca en las cuñas; vidrio del sidebar en toda la
  fila; Mica Alt en caliente claro/oscuro en Windows.
- [x] Barra del reproductor flotante sobre la columna de contenido, centrada,
  con ancho máximo de cuatro carátulas de la grilla de álbumes con sus huecos
  (`ANCHO_MAX_BARRA_FLOTANTE`) y limitada al ancho de la columna con `ESPACIO_S`
  en ambos laterales y abajo, con esquinas redondeadas, borde de 1 px, sin
  sombra, `backdrop_blur` de 16 px y 80 % opaca (deja ver el contenido de la
  página desenfocado con el backport local del PR #999 en `vendor/gpui` +
  `vendor/gpui_renderer_d3d11` en Windows y `vendor/gpui_renderer_wgpu` en
  Linux); sin pistas en la colección ni cola oculta el transporte y todo el
  grupo derecho (volumen y mini); con una canción externa en cola se muestran
  los controles salvo el menú de opciones; el sidebar ocupa todo el alto y los scrolls
  reservan espacio inferior para que la última fila quede por encima.
- [x] Barra de título unificada: volver animado (220 ms) en detalles, isotipo de
  tres capas, título medido y recortado con `…`, buscador animado con foco al
  final y `Esc`, orden con invertir/resetear, botón «Carpetas» junto a «Ordenar»
  (solo visible con más de una carpeta configurada) con desplegable «Todas» +
  carpetas raíz indexadas que filtra álbumes, canciones, artistas, favoritos y
  sus detalles por ruta (y la cola aleatoria que arranca play/aleatorio sin pista
  en barra y mini), botón con fondo persistente e icono `carpeta_abierta` si hay
  carpeta activa o mientras el menú está desplegado, y cuadro de orden y de
  carpetas excluyentes; botones de ventana y Snap Layouts, superficies
  translúcidas sin borde inferior y degradado de scroll.
- [x] Búsqueda global con alcance de la vista actual (`ui/busqueda.rs`, máx. 40
  caracteres, mínimo 2 para mostrar resultados): el botón de la barra de título se desvanece rápido (120 ms, solo
  opacidad), sale del layout para liberar el arrastre de la topbar y vuelve con
  el mismo fundido al cerrar; la caja aparece animada
  desde el centro del topbar (240 ms), sin elemento de origen, con esquinas y
  sombra retro, fondo traslúcido sin blur, chip desplegable junto a la lupa y
  antes del texto con flecha y botones de borrar todo y cerrar X siempre visible
  al final. Placeholder único «¿Qué buscas?» y lupa con el mismo tono contrastante
  con opacidad reducida (blanco en tema oscuro, negro en claro). El chip muestra «Todo», la vista actual
  si está disponible y las demás categorías (Álbumes, Canciones, Artistas,
  Listas). Al escribir se despliega sobre el contenedor
  derecho una página de resultados traslúcida con el blur de la barra flotante,
  alto automático con tope ~100 px por encima de la barra del reproductor y
  secciones (Álbumes, Canciones, Artistas, Listas; solo las que tengan
  coincidencias) en el orden de la vista actual, o el de la vista principal si
  se quitó el alcance. Con alcance dedicado a Álbumes, Artistas o Listas, cada
  resultado muestra debajo como subresultados las canciones coincidentes dentro
  de ese álbum, artista o lista (pulsables para reproducir); en álbum/artista
  solo cuentan las canciones cuyo título coincide (buscar el nombre del álbum o
  artista no despliega todas sus pistas) y en listas se compara la pista. El
  botón de buscar está disponible en todas las vistas. Solo cuando hay más de una categoría con resultados, las
  secciones con más de 6 resultados se pliegan en un acordeón (flecha derecha
  plegado, abajo desplegado); con una única categoría se muestran todos.
  El panel y sus cabeceras tienen esquinas redondeadas y fundido dinámico de
  scroll arriba y abajo (`sombras_scroll_dinamicas_inset`) al desplazarse.
  Álbumes, artistas y listas abren su vista; las canciones se reproducen creando
  la cola con los resultados sin rutas repetidas y admiten selección múltiple y
  menú contextual. Cerrar con `Esc`, botón o `Ctrl+F` conserva el texto; al
  reabrir se restaura con el alcance de la vista actual. `Ctrl+F` con la búsqueda
  abierta la limpia y resetea su alcance sin animación ni cierre. Vaciar el texto
  no cierra ni cambia el alcance; Backspace con el campo vacío resetea el chip a
  «Todo» (si ya está en «Todo» no hace nada). La X cierra con o sin texto. Clic
  fuera cierra conservando el texto salvo en topbar (solo Ordenar la cierra),
  barra del reproductor con sus modales/popup, vista inmersiva, caja,
  resultados y selector; el clic fuera además sigue hasta la vista de fondo
  (abre el álbum, activa la fila, etc.) y hover/scroll funcionan sin cerrarla. Cambiar de
  categoría o usar el sidebar y pasar al mini la cierran. Pulsar Atrás en el
  topbar con la búsqueda abierta no la cierra: actualiza el chip y los resultados
  a la nueva vista. En modo teclado `Tab` recorre chip, campo, borrar y X
  (y el selector con flechas/`Enter`); las flechas recorren resultados como
  capa con prioridad sobre la vista de fondo (cabeceras, álbumes, artistas,
  listas y canciones; selección múltiple incluida), `Enter` activa y `Esc` sale
  devolviendo el foco al botón de búsqueda. Sin modo teclado, `↑`/`↓` también
  seleccionan las filas de resultado (saltando cabeceras) y `Enter` las activa
  sin salir del campo. Al cerrar la caja se funde hasta
  opacidad 0. La vista de fondo no se filtra ni cambia.
- [x] Barras de scroll con acento por vista, visibilidad por modo (`AlPasar`/
  `AlAcercarse`), grosor 2→6 px animado, fundido, arrastre del rodillo, clic en
  carril, `con_inset_superior` bajo la barra y `con_inset_inferior` sobre la barra
  flotante (el contenido pasa bajo su cristal, pero el tope queda justo encima
  con `espacio_barra_play` y la barra lleva sombra difusa del fondo de la
  página); sombras dinámicas de scroll en
  listas, detalles y modales; rueda suave en todo scroll y bloqueo de rueda de
  fondo con modales/menús/orden/bienvenida.
- [x] Álbumes favoritos: secciones «FAVORITOS» (misma cadena que la categoría,
  `Clave::CategoriaFavoritos` en mayúsculas) y «TODOS» en la misma lista con
  scroll de Álbumes, con cabeceras y línea divisora al ancho de la grilla (línea
  en el borde opaco del tema; los fijados ya no se repiten en «TODOS»). Cada
  tarjeta muestra al hover dos botones redondos S apilados con fondo opaco y
  sombra en la esquina superior derecha de la carátula, que aparecen y se
  ocultan juntos con fundido y 4 px de deslizamiento vertical: arriba el de
  favorito (`fav.svg` en la grilla para añadir y `fav_lleno.svg` en favoritos
  para quitar) y debajo el de reproducir/pausa del álbum (`pausa` si suena la
  cola de ese álbum). Solo las
  tarjetas de favoritos se arrastran, para reordenarlas dentro de la sección; el
  fantasma es solo la carátula, el hueco de origen no se pinta y solo se ve el
  hueco de destino con borde de acento, que ocupa la posición final exacta
  mientras los demás favoritos se compactan y desplazan con muelles (solo durante
  el arrastre). Al soltar, la tarjeta llega con un desplazamiento suave de 320 ms
  sin parpadeo de opacidad. El orden es manual e
  independiente de «Ordenar»; el filtro de carpeta filtra ambas
  secciones. Con un filtro de carpeta distinto de «Todas» no se
  reordena y, al intentar arrastrar un favorito, aparece el aviso general «Debes
  mostrar todo para ordenar tus favoritos». En teclado el cursor recorre favoritos y «TODOS» como filas
  independientes de las mismas columnas (las flechas cruzan de sección en la
  misma columna y llegan hasta el último elemento); `Shift+Enter`
  enfoca el botón de favorito de la tarjeta, `↑`/`↓` alternan entre favorito y
  reproducir/pausa, `Enter` activa el enfocado y `Esc` sale.
- [x] Rejillas virtualizadas de álbumes, artistas y listas (máx. 3 columnas en
  artistas), transición de carátula tarjeta→detalle (300 ms), detalle de
  álbum/artista/lista con scroll único, carátula 187→93,5 px, título multilínea
  por palabras, cabecera que cambia el rótulo por el nombre al taparse y acciones
  centradas con `flex_wrap`.
- [x] Filas de pista con número real teñido con la paleta del contexto
  (`PaletaAlbum::texto_numero()`), estrella, check, indicador de tres puntos
  de la pista actual (siempre visible) o glifo de reproducir solo con la fila en
  hover o con el cursor de teclado (oculto no reserva hueco; al aparecer
  trunca el título si hace falta), duración al final, resaltado de título
  activo (píldora de acento), hover/selección
  opacos en barra inset y redondeada (`resalte_fila`, para no tocar la esquina
  redondeada con Mica), cursor de teclado y `flex_shrink_0`.
- [x] Selección múltiple en los listados de pistas (Shift+clic, check, `Esc`,
  menú de grupo, lote de favoritos/listas/cola/eliminar) y arrastre de filas en
  cola y listas.
- [x] Menús contextuales y submenús con anclaje al puntero/fila/botón, marquesina
  al hover/foco, opciones con marco de 2 px y compensación del borde izquierdo de
  4 px en las que abren submenú, hover animado (~200 ms), despliegue por máscara
  fluida desde la esquina anclada (200 ms, cierre 120 ms) con el contenido a
  tamaño fijo ya en su sitio y la sombra en la caja exterior, scroll interno,
  teclado completo y bloqueo de rueda de detrás. Buscador y orden son
  excluyentes. El panel sale de `PaletaAlbum::panel_menu()` (panel de la
  paleta mezclado al 50 % con el del tema) y el borde/hover de la paleta
  (`borde`/`hover()`), igual que el menú del reproductor; el texto del menú usa
  el tenue de la paleta completa de la pista en curso fuera de las páginas
  adaptadas (para leerse igual que en el detalle del álbum) y el texto claro del
  tema cuando la paleta es la del tema; el cuadro de orden
  y los desplegables de Ajustes/Bienvenida usan la misma fórmula con su paleta.
- [x] Modales con silueta pixelada, resalte de acento, entrada/salida 160 ms
  (`ease_out_quint`, respeta `reduce_motion`), foco atrapado con `Tab`, X como
  último tab stop, «Esc» junto a la X, Cancelar con icono y confirmar destructivo
  en rojo con icono de eliminar; cabeceras a 2 líneas y pies fijos; cuerpo con
  scroll a sangre, `RuedaSuave` y sombras dinámicas.
- [x] Modal de información de la pista scroleable (como Atajos) con tarjetas por
  sección: Origen (archivo, carpeta, tamaño), Etiquetas; Audio (calidad, formato,
  códec, frecuencia de muestreo, profundidad de bits, canales, tasa de bits y
  duración), Señal (rango de frecuencias/Nyquist y rango dinámico teórico) y
  Salida (dispositivo, frecuencia y canales). Las propiedades técnicas se leen
  bajo demanda al abrir y al cambiar de pista (`metadata::leer_propiedades_audio`,
  `MotorAudio::salida`), sin tocar el índice persistido.
- [x] Ajustes con pestañas General/Carpetas/App dentro del scroll, títulos parallax
  de Ajustes/Atajos, desplegables animados de idioma y categoría inicial (ancho
  medido por el texto más largo, alineados a la derecha del disparador y con
  anillo de foco), tarjetas de color (3 niveles enfocables con flechas/`Enter` +
  4 áreas animadas en Personalizado),
  interruptores con anillo, zona de peligro, respaldo M3U8 y pestaña App con
  créditos (isotipo animado con cinta) y, debajo, actualizaciones.
- [x] Marquesina infinita con espera 1200 ms, paso 130 ms/carácter, pausa 2000 ms
  y reinicio; estática si cabe; respeta `reduce_motion`; usada en tarjetas,
  barra, mini, menús y pie de letras.
- [x] Avisos flotantes de acción (3 s cortos/errores, 5 s largos >260 px) y aviso
  de escaneo en segundo plano compartidos entre raíz e inmersiva.
- [x] Tooltips propios anclados al elemento (espera 500 ms, fundido 160 ms,
  ocultación inmediata al salir/teclear), textos en caja de frase, cursor
  flecha por defecto y mano solo
  en enlaces/desplegables; I-beam en buscadores.
- [x] Tooltip/botones/controles con iconografía homologada (`exportar.svg` en
  Exportar y `guardar.svg` en Aplicar de carpetas), medidas normales/
  pequeñas/grandes, `BotonRetro`/`BotonPixelado` con plástica (brillo y sombra),
  play/pausa/aleatorio de barra, inmersiva y mini: redondo animado con icono
  play o aleatorio y cuadrado pixelado solo con pausa (morph fluido de esquina
  con brillo curvo y sin sombra desplazada: la cara ocupa todo el cuadrado o
  círculo, mismo alto que ancho),
  texto e iconos centrados ópticamente (incluidos botones de solo icono),
  interruptor 30×15 con bolita de tamaño fijo (de acento apagada), borde
  pixelado de acento y foco visible.
- [x] Modo teclado explícito (`Tab` puro fuera de campos; `Ctrl+Enter` alterna
  la inmersiva sin encenderlo), clic o rueda lo apagan sin aviso,
  `globo de atajo` en carriles, `Espacio` solo
  play/pausa, foco por secciones (sidebar → contenido → barra → reproductor),
  `↑`/`↓` salen del campo en los `InputState` de una línea con modo teclado
  activo (el resto de flechas edita el texto),
  acciones de cabecera enfocables, `Retroceso`/botón atrás del ratón y atajos
  globales (`Ctrl+F`, `Ctrl+O`, `Ctrl+Tab`, F1/F2, etc.); los atajos del listado
  de detrás (`Shift+Enter`/menú contextual, `Enter` sobre `/−` de favorito,
  `Ctrl+F`/`Ctrl+O`) no actúan con la inmersiva abierta. Ver documentado §1.
- [x] Mini horizontal 360×160 fija: arrastrable también desde la zona del cover/título (panel derecho salvo la topbar con sus botones y la fila de duración y sus tiempos); marco propio, carátula al 25 % con
  `backdrop_blur` de 3 px sobre el fondo del panel derecho, isotipo
  en topbar arrastrable, chincheta, minimizar solo si no hay barra nativa, X con
  tooltip «Volver a la app» e icono `maxi` al hover, carril izquierdo con
  transportes o volumen desplegable (no ambos), relleno simétrico de 6 px en el
  carril y botones algo mayores que los grandes de la barra, topbar con
  chincheta/minimizar/volver del tamaño y espaciado de los botones de ventana
  de la barra de título, seek/tiempos al pie, edición de porcentaje y teclado
  completo; recuerda monitor y posición, y al cerrar vuelve la principal.
- [x] Apertura inmersiva desde pista en curso (primera suena, segunda abre) y
  overlay animado por frame que expande la barra flotante y la contrae al
  cerrar; cabecera con minimizar/bajar/X/columna de arrastre;
  filas seek/transporte/volumen con medidas propias; anterior/play/siguiente
  del mismo tamaño que en la barra y animados con rebote entre barra e
  inmersiva al abrir/cerrar; letras y casetera.

### Ventanas, escritorio y archivos

- [x] Instancia única Windows (mutex + named pipe) y Linux (socket Unix); reenvío
  de archivos en bytes nativos separados por NUL (nombres no UTF-8 y saltos de
  línea intactos), traer al frente la ventana correcta, restaurar y mover al
  escritorio virtual actual en Windows.
- [x] Recuerda tamaño, posición, monitor y maximizado de la principal y monitor
  de la mini; la principal prioriza el monitor guardado (aunque el cursor esté
  en otro) y, si ya no existe, abre centrada con tamaño por defecto en un
  monitor visible; respeta tamaño mínimo (760×600); ventana principal oculta con
  archivos externos y mini encima; la activación en Windows mueve la ventana al
  escritorio virtual actual.
- [x] Icono de ventana, manifiesto y recursos PE en un único `.res` (ID 1 app,
  ID 2 tipo de archivo); manejador propio de cierre en Windows.
- [x] Asociaciones de archivo en Windows (registro `HKCU`, MSIX por manifiesto y
  ofrecer «Establecer» vía `ms-settings`), `.desktop`/`xdg-mime` en Linux;
  `SHChangeNotify` al registrar.
- [x] Botones bajo la miniatura de la barra de tareas (Windows,
  `ITaskbarList3`), SMTC y MPRIS 2 en Linux; teclas multimedia. La
  inicialización se asegura desde la principal o la mini (la principal tiene
  prioridad) y Play/Pausa se publica al instante aunque la principal esté oculta
  por la mini, para que el panel multimedia pueda volver a reproducir.
- [x] Cola temporal desde argv/pipe/socket; archivo indexado se trata como
  elección local; la cola temporal no toca la sesión guardada, reconcilia contra
  la existencia de archivos y restaura la sesión anterior al terminar o salir;
  las rutas iniciales se abren al resolver la colección y con archivos en
  `argv` la principal nace oculta con la mini encima. Abrir un archivo que ya es
  la pista actual restaurada en pausa la reproduce; si está sonando no la reinicia.
- [x] Observador de carpetas con watcher + sondeo de respaldo, comprobación al
  recuperar foco y escaneo incremental silencioso con aviso si tarda.
- [x] Diálogos nativos modales con la ventana activa como dueña (mini o
  principal), filtros de audio/M3U8, y bloqueo de la app mientras están abiertos.
- [x] Linux: backend X11 vía `gpui_platform` vendoreado, carpeta única de datos
  (`$XDG_DATA_HOME`, `RETROLY_DATOS` o `datos/`), preparación/compilación/run
  unificados en `scripts/linux.sh` (WSL o Linux) con `scripts/win.ps1`
  (`-Modo wsl`), que en WSL instala el audio de WSLg (`libasound2-plugins`,
  `libpulse0`), enruta ALSA `default` a Pulse y exporta `PULSE_SERVER` al
ejecutar, y `//NoRevisadoLinux` en las piezas nativas sin comprobar. Ventana principal y
  mini se ocultan/muestran desmapeando/mapeando el XID con `x11rb` (GPUI 0.3 no
  expone hide/show y `minimize` no funciona en WSLg), tamaño fijo de la mini vía
  `WM_NORMAL_HINTS`, chincheta vía `_NET_WM_STATE_ABOVE` (WSLg no anuncia ABOVE)
  y monitores reales de RandR 1.5 para centrar y persistir por pantalla.

### Ajustes e idioma

- [x] Modal `AJUSTES` (F2/`Esc`, fondo sólido del tema, scroll con degradado y
  cabecera parallax, acento/hovers/controles con `paleta_modal` como Atajos y
  créditos con el verde del tema), tema claro/oscuro/sistema en vivo y Mica Alt
  solo Windows.
- [x] Idioma `AUTO`/`ESPAÑOL`/`ENGLISH`/`中文` persistido; `AUTO` cae a español;
  catálogo `recursos/textos/{es,en,zh}.json`.
- [x] Pestañas `General`, `Carpetas` y `App`; rutas en borrador (`Aplicar`/`Cancelar`,
  el borrador se conserva al cambiar de pestaña y hasta cinco carpetas sin anidarse al añadirlas y categoría inicial). Sin carpeta válida, la bienvenida a
  pantalla completa sustituye el layout y bloquea la app hasta `Aplicar` o
  `Salir`; al arrancar con carpetas configuradas ausentes las muestra prefijadas
  y conserva ajustes e índice hasta que el usuario decida; al quedarse sin
  carpetas desde Ajustes detiene la reproducción y descarta índice/carátulas sin
  tocar ajustes, pines, favoritos ni listas. La bienvenida muestra arriba las mismas tarjetas
  de Tema (Claro/Oscuro/Sistema) e Idioma (desplegable AUTO/ESPAÑOL/ENGLISH/中文)
  que Ajustes, seguidas de una tarjeta «Carpetas» con el selector; el saludo
  «Personalicemos tu Retroly» va bajo el título; las carpetas del borrador se
  persisten al añadirlas o quitarlas aunque se cierre sin `Aceptar`, mientras
  tema e idioma se previsualizan en vivo y solo se persisten al pulsar `Aceptar`.
  Si el borrador deja la app sin carpetas, pide
  confirmación final y antes ofrece respaldar favoritos/listas. La bienvenida
  monta la barra de título adaptada: isotipo y botones de ventana (solo Windows),
  sin título/buscador/orden, fondo del tema y contenido centrado.
- [x] Nivel `Colores de la Interfaz` derivado de cuatro interruptores, tarjetas
  animadas y persistencia del nivel/estado tal como describe la sección de color.
- [x] Interruptores de Ajustes: toda la tarjeta horizontal del ajuste alterna al
  pulsarse en cualquier punto (enfocando su interruptor), salvo «Instalación
  inmediata», que solo alterna desde su interruptor; los botones internos
  de una tarjeta no tocan el interruptor y el clic en el propio `Interruptor`
  corta la propagación para no alternar dos veces. El `BUCLE` del modal de cola
  comparte un chip con fondo `panel` (hover de la paleta) con su etiqueta y se
  alterna pulsando el chip o el interruptor.
- [x] Cada ajuste en su tarjeta: interruptores con `panel_alt` y borde; filas
  sin interruptor solo con borde; interruptor para asociar archivos (oculto en
  MSIX) y botón de aplicaciones predeterminadas dentro de asociaciones
  (Windows abre `ms-settings`, Linux usa `xdg-mime`; Mica solo en Windows);
  «Quitar mis ajustes» dentro de `Zona de peligro`. Tema, Idioma, Categoría al
  abrir y Detectar cambios automáticamente van sin línea de ayuda; Asociar archivos no lleva
  cabecera «Asociaciones»; la tarjeta de Carpetas de Ajustes usa icono +
  «Carpetas» y «Personalicemos tu Retroly» es solo subtítulo de la bienvenida.
  «Detectar cambios automáticamente» vive solo en Carpetas. La sección de carpetas (Ajustes y
  Bienvenida) tiene fila de «Añadir carpeta»/«Carpeta del usuario», ayuda debajo
  y pie Cancelar/Aplicar alineado a la derecha.
- [x] `Restablecer`/`Resetear` con respaldo previo de favoritos/listas (si el
  respaldo falla no se avanza al diálogo destructivo);
  `Restablecer` reaplica volumen, Mica, observador, idioma y textos del sistema y conserva las carpetas configuradas;
  `Borrar caché y letras` limpia memoria, pines y disco, y reinicia sin tocar
  ajustes, favoritos ni listas (volcando antes los ajustes pendientes). Los cambios de idioma refrescan tooltips del
  sistema y re-registran asociaciones.
- [x] Pestaña `App`: créditos arriba con isotipo de 54 px animado (cinta
  250/1000 ms), versión, licencia `AGPL-3.0`, enlaces a desarrollador/privacidad
  con icono de enlace y «Hecho en Rust, con ♥ por Yizjak»; debajo, la tarjeta de
  actualizaciones (interruptor y botón).
- [x] Persistencia centralizada con respaldo (`config.json.bak` y copia apartada
  `.bad` si es ilegible), escrituras atómicas con temporal único, guardado de
  ajustes agrupado (~400 ms) con volcado al cerrar, rutas no UTF-8 sin pérdida y
  registro de fallos.

### Pulido y acabado

- [x] Acabado de casetera, deslizadores, ventanas, modales, Ajustes, controles,
  teclado, scrollbars, desplegables, títulos parallax, inmersiva, letras, mini,
  créditos, Mica Alt en caliente, tooltips anclados, cursores, marquesina
  infinita, hover animado de menús y casete 2.5D.
- [x] Modo teclado/ratón y foco: un solo `Tab` puro enciende el modo; clic/rueda
  lo apagan sin aviso; `Espacio` solo play/pausa; foco de acciones de cabecera
  del contenido; foco de modales atrapado; scroll al control enfocado.
- [x] Tercera pasada de pulido: tooltips en caja de frase y nuevos de
  Maximizar reproductor, Mini, Información y Quitar cola; botón de
  expandir/contraer del sidebar con `aria_label` dinámico (sin tooltip); ayuda
  derecha del carril
  vertical de la mini (por encima de la tarjeta) y cierre con fundido al salir
  de su columna; popup de volumen de la barra pegado a la bocina; modal de Atajos
  acotado al viewport como Ajustes; scroll y sombras del modal de «Letras
  encontradas»; franja de arrastre superior en la inmersiva maximizada; sombra
  común en menús, desplegables y opciones; menú de opciones de lista con estilo
  y animación de menú contextual; buscador disponible en todas las vistas;
  tarjetas de listas y artistas con superficies neutras del tema; avisos con
  fondo sólido `panel_alt` (sin transparencia ni blur).
- [x] Pulido de medidas: esquinas izquierdas de contenido y mini a 12 px, relleno de la topbar de 6 px simétrico (alto 38 px), listas de pistas de álbum/artista/lista/canciones/favoritos/cola centradas con ancho máximo de 800 px (`ANCHO_MAX_LISTA_PISTAS`, `PADDING_BARRA_TITULO`, `RADIO_TARJETA` en `tema.rs`) y rejillas principales de artistas y listas centradas a 800 px con 2 columnas por debajo de 600 px de contenido; resplandor del álbum en curso aplicado a la portada en la rejilla y a la carátula grande del detalle solo si esa pista suena (doble sombra de 4 px al 65 % + 8 px al 32 %, sin ampliar el alcance; el fondo de la tarjeta no lleva sombra); el lector de letras pinta fundido de scroll en ambas pestañas; la rejilla de álbumes hace un pestañeo de opacidad al cambiar de columnas (110 ms de salida + 180 ms de entrada, intercambio en opacidad 0, espera sin tocar la rejilla mientras se redimensiona hasta que cambian las columnas y respeta `reduce_motion`).
- [x] Cuarta pasada de pulido: atribución LRCLib del modal como enlace centrado
  con icono y clic acotado; `InputBase` con `.flex()` para centrar texto y
  placeholder; «Ir al álbum» desde la inmersiva la cierra y en modo teclado
  enfoca la primera acción del detalle; sin tooltip en el botón del sidebar;
  esquinas de la tarjeta con máscara opaca solo sin Mica (con Mica, cabeceras
  sin fondo opaco propio) y sombra de la barra flotante tomada del fondo de la
  página; mini multomonitor con monitor actual/guardado, `display_id` en
  Windows y `resize` tras abrir (no gigante en monitores secundarios), con
  prueba de validación de posición.
- [x] Quinta pasada de pulido: mini con carril izquierdo y tarjeta a la derecha
  con la esquina superior izquierda al radio de tarjeta; globos de atajo de
  `Deslizador` en capa diferida (visibles sobre el contenido de la mini y sin
  recorte en la barra), ligados al carril enfocado y ocultos al cambiar de
  foco con `Tab`; textos de los globos reducidos al comando (`Ctrl + ← / →`,
  `Ctrl + ↑ / ↓`).
- [x] Sexta pasada de pulido: apariencia de menú contextual (marco de 2 px,
  borde izquierdo de 4 px y compensación de relleno en opciones con submenú);
  abrir el buscador con el ratón cierra de inmediato el cuadro de orden y abrir
  el orden cierra el buscador aunque tenga texto (conservando la consulta);
  bienvenida con la barra de título adaptada (isotipo, arrastre y botones de
  ventana en Windows) y contenido centrado sobre el fondo del tema sin tarjeta.
- [x] Séptima pasada de pulido: desplegables de Ajustes medidos por su opción
  más ancha, alineados a la derecha del disparador y con anillo de foco en modo
  teclado; selector de nivel de color enfocable y navegable con flechas/`Enter`
  (y sus interruptores de área al elegir Personalizado); selección de texto de
  todos los `InputState` con el acento de la paleta del contexto; hover del
  sidebar expandido tiñe texto, recuento y pista con el acento del icono sin
  afectar a la categoría seleccionada; todos los modales salvo Ajustes y Atajos
  limitan su alto con margen de 24 px y scroll interno (incluidos formulario de
  lista y confirmación); mensaje de Canciones sin resultados centrado.
- [x] Iteración de diseño: `scripts/win.ps1 -Modo dev` sondea `src/`,
  `recursos/`, `Cargo.toml` y `build.rs`, recompila el perfil `dev` (app a
  `opt-level = 0` y solo tablas de líneas; dependencias a 3 sin depuración;
  linker `rust-lld` en Windows x64) y relanza la app al guardar; `Ctrl+C`
  detiene el ciclo y cierra la instancia lanzada. Si hay sesiones activas de
  OpenCode/Rune en este repo (`GET /api/session/active`, filtradas por
  `location.directory`), espera a que terminen todas —la previa sigue abierta
  y los agentes pueden ejecutar `cargo check`/`cargo test`— y si queda un
  `cargo`/`rustc` en marcha también espera antes de compilar. Al arrancar y
  tras cada build detecta `target\`/`Retroly.exe` con integridad baja y lo sube
  a nivel medio con `icacls`; si la terminal es de baja integridad avisa y no
  lanza la previa.
- [ ] Verificación Linux/WSLg (a cargo del desarrollador): ya se verificaron
  compilación release, arranque, bienvenida, Kode Mono, carpeta por defecto,
  selector `zenity` y Salir; sigue probando el resto del shell, audio, MPRIS,
  asociaciones y captura XI2. Mantener `//NoRevisadoLinux` en lo nuevo
  dependiente de plataforma hasta verificarlo.

### Distribución y releases

- [x] Release en GitHub (`.github/workflows/release.yml`, tag `vX.Y.Z` = versión
  de `Cargo.toml`): `retroly.exe` (el propio `Retroly.exe` versionado;
  `src/utils/instalador.rs` + `src/ui/instalador.rs`, por usuario sin
  administrador y sin firmar; al ejecutarse con otro nombre o `--instalar` abre
  el asistente GPUI propio de 520×360 sin marco, con las esquinas
  redondeadas y la sombra/borde nativos de Windows igual que la mini, y fondo
  degradado verde oscuro→negro, checks de escritorio e Inicio apagados por
  defecto, progreso con cierre bloqueado, «¡Listo! Es todo tuyo» y «Abrir
  Retroly»; sin MSI/WiX ni compresión; el desinstalador tiene el check «Quitar
  mis ajustes y datos»; migra la instalación MSI anterior y atiende `/quiet` y
  `--desinstalar[-silencioso]`), `retroly.appimage` (linuxdeploy +
  appimagetool en Ubuntu 22.04 con `scripts/linux.sh appimage` +
  `scripts/appimage.sh`) y `SHA256SUMS.txt`; enlaces de descarga en el README.
  Limpieza explícita en `scripts/win.ps1` y `scripts/linux.sh` («Hacer
  limpieza»): rutina (debug, `flycheck0`, restos sueltos de la raíz, `*.pdb` de
  release y temporales del AppDir, conservando la caché release) o máxima
  (`cargo clean`); `win.ps1 -Modo limpiar` permite elegir `-Donde
  windows|wsl|ambos` (en WSL llama a `scripts/linux.sh wsl limpiar` en el
  destino sincronizado).
- [x] Actualizador en la app (`src/actualizacion/`, `src/ui/actualizacion.rs`,
  `utils/actualizacion.rs`): comprobación silenciosa cada 12 h al arrancar,
  activa o no `actualizacion_automatica`, botón «Buscar actualización» en
  Ajustes («Buscando…» → «Descargando…» → «Instalar»), aviso «Descargando
  actualización», verificación SHA-256 (`sha2`) contra `SHA256SUMS.txt` y
  descarga en `cache/actualizaciones` (en Windows `retroly_<versión>.exe` →
  `retroly.exe`; en Linux `retroly_<versión>.appimage` → `retroly.appimage`;
  0.3.8 publica ambos nombres y desde 0.3.9 solo los versionados; el
  instalador `.exe` propio se publica versionado y como `retroly.exe`; la
  descarga usa un agente sin el timeout global de 15 s
  de las consultas JSON). `lista.json` guarda el SHA-256 verificado y se
  re-verifica al arrancar y antes de instalar; una instalación fallida no se
  repite sola al arrancar (deja los botones) y se limpian los instaladores
  viejos de la caché. Con «Instalación inmediata» activo instala en
  cuanto la comprobación de arranque termina la descarga y verificación, y al
  arrancar si ya había una pendiente; desactivado (o con búsqueda manual),
  deja la actualización pendiente con la fila «Actualizar» en el sidebar y el
  botón «Instalar» en Ajustes. Tarjeta «ACTUALIZACIONES» con «Instalación
  inmediata» y «Buscar actualización»; ambos interruptores («Instalación
  inmediata» y «Detener actualizaciones», en rojo) solo alternan desde su
  interruptor. «Detener actualizaciones» (`actualizaciones_detenidas`) oculta
  la tarjeta de actualizaciones y la fila del sidebar, y no busca ni
  instala nada. Instalar guarda sesión y notas, instala y relanza (el
  instalador `.exe` propio con `/quiet`, que se reemplaza y relanza; las
  versiones anteriores usaban MSI con `msiexec /qn /norestart`; reemplazo del
  AppImage o guardado en Descargas sin sobrescribir en Linux) y al reiniciar
  muestra una vez el
  modal «Actualizado», con las notas
  de la release interpretadas (títulos, viñetas y texto) y el enlace «Ver
  cambios en GitHub»; se cierra con X, Esc o Enter/Espacio sobre la X. La versión MSIX
  de Microsoft Store no tiene controles: en Ajustes muestra «Actualizaciones a
  través Microsoft Store».

### Planes pendientes

- [ ] Notificaciones del sistema al cambiar de pista.
- [ ] Empaquetado `.app` (macOS).

---

## ♻️ Componentes compartidos de UI

Antes de escribir una vista, busca aquí: si el patrón existe, **reutilízalo**; si
aparece tres veces con la misma intención, extrae un componente en `comps/` y
añádelo a esta tabla. No crees abstracciones de un solo uso.

| Módulo | Qué resuelve | API principal |
|---|---|---|
| `comps/tokens.rs` | Colores, tipografía, medidas y duraciones GPUI desde `tema.rs`. | `color`, `fondo`, `panel`, `panel_alt`, `texto`, `texto_tenue`, `acento`, `borde`, `peligro`, `sobre_acento`, `con_alfa`, `panel_traslucido`, `familia_ui`, `familia_titulo`, `px`, `fu`, `a_diseno`, `ALTO_DEGRADADO_SCROLL`, `PASO_RUEDA`, `MS_SCROLL_SUAVE` |
| `comps/pintura.rs` | Siluetas, marcos y brillos pixelados alineados a la rejilla del dispositivo. | `silueta_pixelada`, `marco_pixelado`, `sombra_plastica`, `franja_brillo`, `anillo_foco_pixelado`, `pintar_silueta`, `pintar_marco` |
| `comps/controles.rs` | Botones, interruptor, tooltip anclado y foco visual. | `BotonRetro`, `BotonPixelado`, `Interruptor`, `ColoresBoton`, `BurbujaTooltip`, `TooltipAnclado`, `TooltipsRoot`, `con_tooltip_div`, `ocultar_tooltips` |
| `comps/campo.rs` | Campo de texto sobre `InputState`/`InputBase`; `campo_texto_sin_marco` para envoltorios con marco propio. | `nuevo_estado`, `campo_texto`, `campo_texto_sin_marco`, `enfocar_al_final`, `fijar_seleccion_input` |
| `comps/deslizador.rs` | Carril y thumb pixelados, arrastre global, rueda/trackpad, foco y globo de atajo. | `Deslizador` (`nuevo`, `vertical`, `foco`, `relleno`, `carril_paleta`, `mediano`, `resalte_foco`, `ayuda_a_la_derecha`), `lineas_desde_delta`, `delta_progreso_rueda`, `pasos_rueda_acumulados` |
| `comps/overlays.rs` | Animación y chrome de modales, confirmación y título parallax; despliegue por máscara de paneles. | `modal_animado`, `espera_animacion_modal`, `panel_modal`, `panel_modal_con_acento`, `alto_modal`, `cabecera_modal`, `titulo_modal`, `caja_cierre_modal`, `boton_cerrar_modal`, `boton_cancelar`, `boton_primario`, `acciones_modal`, `TituloParallax`, `mover_seleccion`, `panel_desplegable`, `CajaDespliegue`, `EsquinaDespliegue`, `avance_despliegue` |
| `comps/scroll.rs` | Lista virtual, rueda suave, barra de scroll, sombras y bloqueo de rueda. | `RuedaSuave`, `BarraScroll`, `VisibilidadBarra`, `lista_virtual`, `lista_virtual_con_tope`, `sombras_scroll_dinamicas_inset`, `sombra_superior_bajo_barra`, `bloqueo_rueda`, `fijar_rueda_excluida`, `muestreo_scroll` |
| `comps/interaccion.rs` | Marquesina de una línea y avisos flotantes. | `Marquesina` (`nueva`, `hasta`, `activar`), `Aviso`, `AvisoEscaneo` |
| `comps/foco.rs` | Modo teclado global, cursor por secciones, foco circular y seguimiento del foco. | `modo_teclado`, `fijar_modo`, `marcar_teclado`, `marcar_raton`, `modo_cursor_teclado`, `guarda_raton`, `foco_circular`, `observar_foco`, `seguir_foco_modal`, `desplazamiento_a_visible`, `AreaSiguiente`, `AreaAnterior` |
| `ui/raiz.rs` | Estado raíz `Raiz`, render, teclado/atajos, paletas y coordinación de vistas. | `Raiz::render`, `manejar_tecla`, `manejar_tecla_soltar`, `paleta_interfaz`, `iniciar_carga`, `activar_pista_o_abrir` |
| `ui/acciones.rs` | Acciones de negocio (reproducir, colas, favoritos, listas, borrado, avisos) y confirmación. | `mostrar_aviso`, `render_avisos`, `confirmar_confirmacion`, `fusionar_albumes`, `activar_modo_teclado` |
| `ui/seleccion.rs` | Cursor de listas/cuadrículas, selección múltiple y arrastre de filas. | `ZonaLista`, `Seleccion`, `mover_cursor`, `indice_destino_arrastre`, `clic_seleccion` |
| `ui/categorias/vistas.rs` / `detalles.rs` | Rejillas y listas por categoría, estados vacíos y detalles de álbum/artista/lista. | `render_vista`, `render_album`, `render_artista`, `estado_vacio`, `estado_con_quitar_busqueda`, `FantasmaFila` |
| `ui/menus.rs` | Menús contextuales, submenús y opciones de álbum/lista. | `render_menu_cancion`, `render_menu_album`, `render_menu_lista`, `OrigenCancion` |
| `ui/modales.rs` / `ajustes_modal.rs` / `edicion.rs` / `formulario.rs` | Atajos, info, bienvenida, Ajustes, editores de pista/álbum, fusión y formulario de lista. | `render_atajos`, `render_info_pista`, `render_bienvenida`, `render_ajustes`, `EstadoAjustes`, `render_editor_metadatos`, `render_fusion`, `render_formulario_lista`, `CaratulaEditor` |
| `ui/reproductor/barra_play.rs` / `pantalla_completa.rs` / `casete.rs` / `mini.rs` | Barra, transporte, inmersiva, casete 2.5D y mini. | `render_barra_reproductor`, `paleta_reproduccion`, `paleta_pantalla`, `rueda_progreso`, `rueda_volumen`, `EstadoPantalla`, `Mini` |
| `ui/reproductor/letras.rs` | Lector de letras, karaoke, LRCLib, pines y modal de resultados. | `EstadoLetras`, `FaseLetras`, `render_lector_letras`, `ElegirLetra`, `render_modal_elegir_letra` |
| `ui/escritorio.rs` | Instancia única, archivos externos, observador, barra de tareas/SMTC/MPRIS y tamaño de ventana. | `iniciar_sondeo_archivos`, `asegurar_sistemas`, `sincronizar_sistemas`, `dueno_dialogos`, `registrar_tamano_ventana` |
| `ui/barra_titulo.rs` / `sidebar.rs` / `ordenar.rs` | Cromo superior, navegación lateral y cuadro de orden. | `render_barra_titulo`, `render_sidebar`, `render_boton_ordenar`, `render_popup_ordenar` |

Reglas:

- **Modales**: `comps::overlays::modal_animado` + `panel_modal` y piezas de
  chrome; estado/animación (`DialogoEliminar`, `generacion`, `cerrando`) en
  `Raiz` o en la vista dueña. El wrapper animado de `modal_animado` ocupa el
  ancho útil de la ventana (`w_full` dentro del margen del overlay), así el
  panel se limita al 100% visible y su contenido flexible se adapta.
- **Menús y desplegables**: `bloqueo_rueda` para clic fuera/rueda; `RuedaSuave`
  para scroll interno; hover animado con muelle; no usar `.cursor_pointer()` en
  filas/botones. Los paneles usan `panel_desplegable` para abrir con máscara
  desde su esquina: sombra/fondo/borde en la caja exterior y contenido fijo
  dentro.
- **Textos**: toda cadena visible pasa por `idioma::texto(Clave::...)` /
  `idioma::texto_con(..)`; los literales permitidos son separadores, marcas
  (`RETROLY`), combinaciones de teclas, `Esc` e ids. Usa los helpers de
  tipografía/estilo existentes y no repitas `.color(...)` a mano.
- **Estados vacíos**: usa `estado_vacio`, `estado_con_quitar_busqueda` o
  `barra_quitar_busqueda_compacta` de `ui/categorias/vistas.rs` con los textos del
  catálogo; los colores vienen de la vista/paleta.
- **Listas virtualizadas**: envuelve con `comps::scroll::lista_virtual*` o
  `RuedaSuave`+`BarraScroll`+sombras; no reimplementes scroll ni barra.
- **Rueda suave**: cualquier lista o cuerpo desplazable nuevo debe suavizar la
  rueda como ajustes: listas virtualizadas con `RuedaSuave`/`lista_virtual`, y
  scrolls propios con `RuedaSuave` (estado en el dueño) y su lienzo de captura;
  `ScrollDelta::Pixels` y deltas fraccionarios de trackpad se aplican al instante
  y cancelan la animación pendiente.
- **Colores**: ningún componente compartido fija textos/colores propios; recibe
  paleta o tokens.

---

## 🚫 Reglas para el agente

1. **No tocar `Cargo.toml`** sin justificar en el commit/PR.
2. **No introducir crates nuevos** sin consultar.
3. **No romper la separación** `coleccion` / `play` / UI.
4. **No añadir features no pedidas**; lo posterior va en `// TODO(...)`.
5. **Verificación**: cada cambio debe compilar con `cargo check` y pasar
   `cargo test` en Windows. No ejecutes `cargo run` para verificar la interfaz;
   la prueba visual es del desarrollador. En Linux/WSL puedes sincronizar con WSL
   y ejecutar comprobaciones no visuales (`cargo check`/`cargo test`), nunca
   `cargo run`.
6. **La estética pasa por `tema.rs`**, `comps/tokens.rs` y `paleta_album.rs`;
   cero colores/espaciados hardcodeados.
7. **Al terminar una tarea**, actualizar el inventario de funcionalidad de este
   archivo y, si cambia una API/pitfall, `documentado.md`.
8. **Toolchain MSVC en Windows** (`rust-toolchain.toml` fija `stable` sin triple
   y rustup resuelve el host); el `windows-gnu` de esta máquina no tiene
   `dlltool` y falla con `windows-sys`.
9. **Documenta en `documentado.md`** toda API o pitfall; no dupliques ese detalle en
   `AGENTS.md`.
10. **`README.md` bajo demanda**: describe producto y tecnologías, nunca
    implementación. No añadas funciones por iniciativa propia.
11. **Antes de construir desde cero**: revisa si `gpui-base`, GPUI o `comps/` ya
    lo resuelven. Si no hay uno adecuado, pregunta antes de escribir un
    componente propio o un crate.
12. **Licencias**: al añadir o cambiar dependencias, regenera
    `LICENCIA_TERCEROS.md` con `cargo about` y verifica `about.toml`; nada
    incompatible con `AGPL-3.0-only` + comercial.
13. **Compatibilidad dual por diseño**: no dejes un `#[cfg]` sin contraparte; las
    APIs nativas nuevas van en `utils/` (si no aplica en un SO, `no-op`
    documentado). Escribe ambas piezas aunque no compiles en Linux. Si el código
    nuevo es potencialmente variable entre SO, márcalo con `//NoRevisadoLinux`
    solo en ese punto.
14. **Reutiliza los componentes compartidos** antes de crear filas, tarjetas,
    menús, modales, estados vacíos, desplegables o textos con estilo.
15. **Rueda suave en todo scroll** (ver §Componentes compartidos).
16. **Ahorro de tokens**: no encadenes compilaciones. Describe los archivos y el
    cambio, edita, haz como mucho un `cargo check`/`cargo test` y deja que el
    usuario pruebe con `cargo run`. No dupliques detalle técnico de `documentado.md`.

---

## 🧪 Cómo probar

La plataforma activa de desarrollo es **Windows** (toolchain MSVC). Un cambio
está terminado cuando compila y sus pruebas pasan en Windows. La prueba visual de
la app con `cargo run` corresponde al desarrollador; los agentes no la ejecutan.
En Linux/WSL los agentes pueden sincronizar con WSL y ejecutar pruebas no
visuales (`cargo check`/`cargo test`), no `cargo run` (ver documentado §7).

```bash
cargo check   # compilar (más rápido)
cargo build   # compilar y enlazar
cargo run     # ejecutar (solo desarrollador, prueba visual)
cargo test    # pruebas (unitarias y de teclado)
```

`.cargo/config.toml` fija `TMP`/`TEMP` a `target/`: con `/Z7` `cl.exe` escribe
allí sus «debug records» y, si el temporal del usuario está bloqueado (p. ej.
Defender), aborta con `D8050` sin poder ejecutar `c1.dll` (`ring`,
`vswhom-sys`...).

**Integridad de `target/` (Windows):** si compilas dentro de un shell con
integridad baja (sandbox de agente, terminal restringido), `target/` y el `.exe`
quedan con etiqueta obligatoria *Low*; Windows crea **cada proceso** desde ese
`.exe` en integridad baja y la app no puede escribir en `%APPDATA%`/
`%LOCALAPPDATA%` ni en `HKCU`: falla todo guardado, la caché de carátulas,
«Abrir en la carpeta» y la barra de tareas. `Retroly.log` lo delata
(`integridad=bajo` + `datos ... escritura=fallo`). Se corrige sin admin y sin
`cargo clean`:

```powershell
icacls . /setintegritylevel '(OI)(CI)M' /T /C /Q
```

Un proceso de integridad media puede escribir sobre objetos *Low* (write-down),
pero no al revés: por eso el build funciona y la app no.
