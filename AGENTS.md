# AGENTS.md — Guía para agentes

Punto de entrada del proyecto: **qué** se construye, **cómo** está organizado y
**qué reglas** no se rompen.

## 🧭 Dónde va cada cosa

| Documento | Única fuente para |
|---|---|
| `AGENTS.md` (este) | objetivo, arquitectura, inventario de funcionalidad (comportamiento), políticas y reglas para agentes |
| `documentado.md` | detalle técnico: API y pitfalls de GPUI/`gpui-base`/`rodio`/`lofty`, componentes de `comps/`, estados, medidas y notas de implementación |
| `README.md` | producto, tecnologías, descarga, ejecución desde código y licencia |
| `release.md` | publicación en GitHub (workflow, assets, instalador EXE, AppImage, SHA256SUMS), actualizador, empaquetado manual, MSIX y limpieza |

**Una sola casa por hecho.** No dupliques contenido entre documentos ni dentro
del mismo documento:

- **Técnico** (firmas, símbolos, campos, constantes, medidas, tiempos, fórmulas,
  algoritmos, pitfalls, notas de componentes): solo en `documentado.md`. Aquí se
  describe el comportamiento y se enlaza (`ver documentado §X`).
- **Procedimientos** (publicar, actualizar, instalar, empaquetar, limpiar): solo
  en `release.md`. `documentado.md` guarda únicamente detalles internos y
  pitfalls, sin repetir el flujo; `AGENTS.md` solo enlaza.
- **Producto** (qué hace, stack, descarga, ejecución, licencia): solo en
  `README.md`. Nada de implementación ni procedimientos de desarrollo.
- **Política y comportamiento** (reglas de color, plataforma, inventario): solo
  en `AGENTS.md`. `documentado.md` no repite la política.
- **Antes de escribir**, busca el término o la idea en el repo (`rg`). Si ya
  existe, enlaza al lugar dueño; no lo parafrasees ni lo resumas en otro archivo.
- **Sin historial** (pasadas de pulido, cambios «nuevos», decisiones viejas,
  etiquetas de planes): el historial es git. El documento describe el estado
  actual una sola vez.
- **Comentarios de código** solo con el invariante o el porqué local que el
  código no muestra. No copian párrafos de `documentado.md` ni usan etiquetas
  privadas de diseño.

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
- **Notas de Linux/WSL**: entorno, WSLg y scripts viven en `documentado.md` §7
  (y el uso básico en `README.md`). No las dupliques aquí.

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
mismo color que el hover. Las opciones de menú, acciones peligrosas y botones
de texto rojo usan `peligro_hover()` (rojo al 10 %) al hover.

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
defecto y en `Dinámico`) apagado pone el fondo del tema en la vista inmersiva,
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
- `Dinámico` (defecto; enum `Colorido`): los cuatro encendidos; el fondo lo
  decide `Fondos de color` (activo).
- `Personalizado`: combinación mixta; se muestran cuatro tarjetas
  independientes (ninguna depende ni apaga a otra) para colores inteligentes
  globales, colores en reproducción, página de álbum adaptada y fondos de color.
  Pulsar una tarjeta fija ese nivel en la vista y enciende los cuatro
  interruptores (`Dinámico`/`Personalizado`) o los apaga (`Neutro`); el nivel no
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

La lista de crates y su uso está en `README.md` (stack) y `Cargo.toml`; no la
repitas aquí. Reglas y restricciones que sí son política del proyecto:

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
  `aws-lc` (documentado §5.4).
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

> Inventario de **comportamiento**. El cómo técnico, las medidas, los nombres de
> estados y las fórmulas viven en `documentado.md` (§1 y §5). ✅ implementado ·
> ⏳ pendiente.

### Colección y datos

- [x] Escaneo de FLAC/WAV/MP3/M4A/AAC en carpetas configurables; metadatos,
  carátulas y géneros; artista del álbum inferido y ordenado (detalle en
  documentado §5.3 y §3).
- [x] Índice persistido para arranque instantáneo y escaneo incremental;
  `Reescanear` relee todo y conserva raíces ausentes o ilegibles. Añadir carpeta
  recorre solo la nueva con progreso en vivo y aviso «Terminado en Xs»; quitarla
  retira sus pistas en memoria sin escanear ni limpiar caché. Colección vacía
  confirmada borra el índice. Un solo escaneo a la vez: cargas viejas no pisan
  una colección reiniciada. Con índice, la colección se pinta al instante y el
  incremental silencioso no toca la UI si no hay cambios; sondeo de respaldo de
  montajes cada 30 s.
- [x] Primer escaneo progresivo en vivo: las pistas aparecen por lotes al final,
  con contador y píldora; durante el escaneo se ocultan Artistas/Favoritos,
  recuentos y «Ordenar», y al terminar se reordena todo y se muestra la duración.
  Se puede navegar y reproducir lo ya cargado; el índice se guarda al final.
- [x] Detección en vivo con `notify` (debounce 2,2 s) y sondeo de respaldo en
  Linux `/mnt`, red, UNC y watcher caído; comprobación al recuperar el foco.
- [x] La vista del álbum abierto se conserva al reindexar (por identidad o rutas)
  y vuelve a Principal si se queda sin pistas.
- [x] Carátulas en dos tamaños con caché por bytes; las visibles no se expulsan
  con zoom reducido o pantallas grandes; carga diferida, listas virtualizadas e
  icono de curvas si no hay imagen (la mini no lo pinta).
- [x] Menú de pista («Abrir en la carpeta» encima de «Editar») y editor de
  metadatos. El álbum añade «Opciones» (con más de una pista): edición masiva de
  datos compartidos sin tocar título ni número, «Añadir a la Lista»/«Cola» y
  borrado completo del álbum con confirmación, papelera por defecto o permanente.
  Editar actualiza cola, sistema y pistas hermanas si se vacía `AlbumArtist`;
  borrar limpia cachés de letras/carátulas huérfanas y pines afectados.
- [x] Carátula editable en pista, álbum y lista: recuadro con borde, cambiar y
  quitar/restablecer, PNG/JPEG hasta 2000 px, recorte cuadrado y JPEG 1000 px en
  borrador; Guardar se deshabilita sin cambios (al crear lista sigue activo).
- [x] «Fusionar con…» en el pie izquierdo de «Editar álbum»: mantiene el velo al
  encadenar modales, selector con buscador de los demás álbumes, selección única
  con check, elección de carátula origen/destino, confirmación previa, rueda
  suave y teclado en capas.

### Reproducción y cola

- [x] Motor de audio y cola circular; `BUCLE` y `REPETIR` persistentes;
  auto-avance y salto con envoltura; siguiente/anterior conservan la pausa;
  `BUCLE` vive en la cabecera del modal de cola.
- [x] Reproducir/aleatorio de álbum, artista, canciones y favoritos; sin cola el
  transporte arranca el aleatorio de Canciones; «Aleatorio» de álbum solo con más
  de dos pistas. El botón de la vista pasa a «Pausa» mientras suena su cola y
  reserva el ancho de la etiqueta; el origen se guarda con la sesión.
- [x] Cola con dos presentaciones y el mismo interior: el botón de cola nunca
  desaparece y alterna abrir/cerrar. Desde la barra, la propia barra oculta la
  fila superior de seek/acciones pequeñas, mantiene visible la fila de
  transporte (título, reproducción y acciones de la derecha) y crece con su
  ancho y marco hasta el alto de su contenido con tope del 80 % de la ventana;
  al abrir usa de fondo el color sólido de la app (el del panel de Ajustes) y
  al cerrar vuelve a su vidrio normal. El fondo sigue funcionando como en los
  resultados de búsqueda: un clic exterior la cierra y sigue hasta el elemento
  de debajo; también se cierra con `Esc` o la flecha hacia abajo, y al abrirla
  se recoge el cuadro de «Ordenar por». Al terminar de desplegarse desplaza la
  pista actual a la segunda fila visible si no estaba visible; con el modo
  teclado activo el cursor de la lista entra por la pista actual y recorre la
  cola con flechas/Inicio/Fin/Pág. Arriba/Abajo, activando con `Enter`. Desde
  la vista inmersiva nace desde el borde inferior, centrada en la ventana con
  el mismo ancho y apariencia que en la barra, mostrando solo el contenido de
  la cola y bloqueando la reproducción hasta cerrarse con clic exterior, `Esc`
  o la flecha hacia abajo. Contenido común: título `N En cola` a la izquierda,
  chip `BUCLE` y flecha de cierre a la derecha, lista virtualizada con número,
  pista actual, selección, arrastre y reproducción al pulsar, con padding de
  contenido, barra de scroll pegada al borde derecho y fundido inferior del
  scroll; vacío «La cola está vacía». Submenús de añadir sin duplicar y
  omitiendo la pista en curso.
- [x] Seek y volumen arrastrables con rueda/trackpad, porcentaje editable, mute,
  info técnica y `ATAJOS`; fila de seek/duration siempre visible sobre el
  transporte de alto fijo; rellenos simétricos; carril vertical de volumen y
  popup en barra/mini con animación vertical; volumen al 1 %; globo de atajo en
  los carriles (documentado §1).
- [x] Monitor de forma de onda en la barra y casetera, con tres animaciones que
  ciclan al pulsar (`hilo_frecuenciador`, `onda_amplitud`, `barras_onda`; esta
  última con 5 barras en la barra y 14 en la casetera según el espectro de
  frecuencias); con `reduce_motion` o ahorro de energía del sistema se fuerza
  `puntitos` sin tocar el ajuste y al volver se recupera lo elegido, y en esos
  modos no se puede cambiar; enfocable por teclado (`Enter` cicla); la casetera
  clona el monitor bajo la pista; la barra no lo calcula con la inmersiva
  abierta; los interruptores «Píldora sonora» de la pestaña Reproductor
  ocultan el monitor por separado en la barra y en la casetera. Detalle en
  documentado §1 y §2.1.
- [x] Salida de audio elegible en barra e inmersiva, guardada como prioridad;
  si falla cae al sistema y luego a otro dispositivo; los cambios del sistema
  no avisan y reabren el sink conservando pista, posición, volumen y pausa
  (documentado §2).
- [x] Persistencia de cola, pista, volumen y tamaño/maximizado; reloj ~30 fps
  solo con audio y ventana visible o mini; X de barra/inmersiva con cola temporal.
- [x] Menú punteado de la pista en curso y estrella solo para pistas indexadas.

### Vista inmersiva y casete

- [x] Casete 2.5D, casetera, letras, inclinación, parallax y cruz de brillo;
  abre en casetera (el casete suelto se recuerda); la carátula y la etiqueta son
  tab stops y `Enter` alterna ambas vistas; al volver a la casetera el casete se
  asienta desde su última inclinación.
- [x] Bobinas y carretes de la casetera antihorarios, a velocidad constante
  con llenado proporcional a la duración (tope 3:30) y giro extrapolado entre
  ticks.
- [x] Casete con etiqueta sin marquesina, rótulo `RETROLY`, escalado, sombra y
  acento del contexto, icono sin carátula, sacudida al cambiar de pista y
  placas/cinta rasterizadas en segundo plano con caché acotada; la paleta de la
  inmersiva espera tras el último cambio de pista; portada actual/anterior con
  liberación de la antepasada (documentado §1).
- [x] Casetera con el ancho de la rama principal y vidrio opaco de base y
  degradado encima desde media casetera hasta abajo (visible en pausa), radios
  concéntricos,
  resplandor de vúmetro, velo de hover; píldora arriba de la portada, ambas
  centradas, portada flexible que llena el alto libre, carretes a los costados
  centrados verticalmente y fila inferior de ancho completo pegada al borde
  bajo con título/álbum/artista centrados (gap `ESPACIO_S`); laten al
  reproducir/pausar.
- [x] Controles de la inmersiva en barra inferior de ancho completo: transporte
  a la izquierda con el tamaño y espaciado de `barra_play`, tiempos y seek
  centrados con ancho máximo de `barra_play` (al chocar ocupan todo el espacio
  flexible hasta el grupo derecho), y repetir, cola, volumen (mismo popup
  vertical que la barra, con edición de porcentaje por teclado) y mini a la
  derecha; la cola sale de la cabecera. Sin vínculo animado entre la barra, la
  mini y la inmersiva.
- [x] Apertura/cierre con morph de la barra flotante a toda la ventana y vuelta;
  casetera/casete sube al abrir; fondo con fundido de 360 ms; `reduce_motion`
  respeta la entrada directa (documentado §1).

### Letras

- [x] Pestañas `SINCRONIZADAS` → `DEL ARCHIVO`; búsqueda automática en LRCLib al
  abrir/cambiar pestaña o pista y en cascada (con álbum → sin álbum → archivo).
- [x] Letra incrustada sincronizada (LRC, marcas inline y etiquetas de voz):
  primera en `SINCRONIZADAS` y resultados como `DEL ARCHIVO`, seleccionada por
  defecto salvo pin, misma dinámica de karaoke; pie solo `DEL ARCHIVO`, `En
  caché` o vacío; sin pie ni botón de búsqueda en `DEL ARCHIVO`. Si hay letra
  sincronizada, `DEL ARCHIVO` muestra el aviso y «Ver sincronizada», que fija el
  pin y lleva a `SINCRONIZADAS`; el usuario aún puede cambiar o buscar.
- [x] Karaoke con píldora de acento, centrado suave, deslizamiento por frame,
  salto al pulsar una línea; scroll manual pausa el seguimiento 4 s y botón
  flotante para recentrar; navegación de líneas con teclado.
- [x] Atribución a LRCLib con enlace y cursor de mano (en modal, enlace centrado
  y clic solo en él; con letra del archivo, `LETRA DEL ARCHIVO` sin enlace);
  estados de búsqueda/sin resultados/sin conexión, `En caché` y `BUSCAR` de solo
  icono.
- [x] Etiqueta al pie `título · artista` con marquesina; modal «Buscar letras»
  con consulta editable, refrescar, vista previa, insignias y pin por pista; la
  búsqueda no cambia la letra en uso hasta elegir (sigue visible sin resultados);
  lista con foco de cuadro completo y navegación por tarjetas; memoria acotada,
  caché/pines persistentes con limpieza al borrar pistas, pestaña y visibilidad
  recordadas; la letra del archivo sale primera sin previa y con «Usar esta»/«En
  uso». `DEL ARCHIVO` se atenúa sin letra embebida pero sigue pulsable.
  Detalle en documentado §1 y §5.4.

### Favoritos y listas

- [x] Favoritos como playlist real con exportación/importación `.m3u8` (varios
  archivos fusionados sin duplicar; solo audio soportado).
- [x] Listas propias: crear, renombrar/borrar, añadir, reordenar, exportar e
  importar (varios M3U8 crean o fusionan una lista por nombre de archivo; un
  archivo sin pistas válidas no crea una lista vacía y, si no añade nada, se
  avisa sin cambios); portada propia en tarjeta y cabecera.
- [x] Listas en rejilla como Artistas: carátula cuadrada con esquinas
  pixeladas o icono de lista, nombre y recuento; `Crear`/`Importar` a la
  derecha del título de la categoría. Estados vacíos con `Crear`/`Importar`
  centrados; arrastre con hueco/fantasma. Al abrir una lista con portada propia
  su carátula vuela de la tarjeta a la cabecera de la página; sin portada vuela
  el nombre de la lista desde la tarjeta hasta el título de la página.

### Interfaz y estética

- [x] Sidebar colapsable con recuentos, rótulo `RETROLY`, plegado animado,
  hover/accento y foco de teclado; `ATAJOS` (F1) y `AJUSTES` (F2).
- [x] Categoría `Inicio` primera del sidebar (icono `inicio.svg`, sin recuento) y
  categoría inicial por defecto, configurable en Ajustes. La vista abre con el
  título grande `Inicio` sin resumen y la barra de título lo oculta mientras
  está visible; no se puede ordenar, sí filtrar por carpetas, y el buscador
  abre directamente en `Todo`. Muestra los álbumes favoritos con las mismas
  tarjetas que Álbumes y se pueden reordenar arrastrando (con fantasma, hueco y
  muelles; bloqueado con filtro de carpeta), `Selección del día` (hasta 10
  canciones aleatorias, una por álbum priorizando individuales y repitiendo
  álbum solo si hace falta; se oculta con menos de 5, durante el escaneo, y se
  renueva cada día local, también con la app abierta), `Recién añadido` (hasta 5 por fecha de archivo,
  carátula a la izquierda y título/artista a la derecha). Sin título
  `Favoritos`: los subtítulos `Mis álbumes` y `Canciones favoritas` (Dot Matrix)
  encabezan la retícula de álbumes favoritos y la lista de hasta 10
  canciones de favoritos, respectivamente; esta última se oculta con menos de 2
  y comparte el ancho de la sección; su
  cabecera lleva el botón de play/pausa y a su derecha `Ver todo`, que abre la
  categoría Favoritos. Los títulos de sección usan Dot Matrix grande
  capitalizados y comparten alineación; `Ver álbumes`, que abre la categoría
  Álbumes, va centrado a la derecha en la línea del subtítulo `Álbumes`; la
  retícula de favoritos va alineada a la izquierda con el título. Las secciones restantes (`Selección del día` y `Recién
  añadido`) van en una o dos columnas según el ancho (izquierda a derecha, sin
  centrar filas); cada una lleva un botón redondo de play/pausa que arma la cola
  con su lista tal como se ve o pausa/reanuda si ya suena. En `Selección del día`
  y `Canciones` la primera canción muestra la carátula tamaño grilla con título
  y artista centrados debajo (sin duración), a su derecha caben canciones
  compactas sin duración y debajo van las restantes como filas actuales con
  duración; `Recién añadido` se muestra como lista normal con duración. En modo
  teclado, el recorrido sigue el orden visual de arriba a abajo y de izquierda a
  derecha por secciones: `Ver álbumes` → rejilla de favoritos → `Ver todo` y play
  de Canciones → canciones → play de Selección del día → su lista → play de
  Recién añadido → su lista. En horizontal solo se mueve entre botones de la
  misma fila; `Abajo` entra en la lista asociada y al final de cualquier fila o
  sección pasa a la siguiente parada, `Arriba` cruza a la anterior y desde la
  primera fila vuelve a la acción de su sección; `Enter` activa y `Shift+Enter`
  abre el menú/foco de favorito. La
  tarjeta principal no reproduce al pulsarse: al hover muestra un botón redondo
  de play/pausa sobre la carátula (sin botón de favorito) y solo ese botón
  reproduce. El resalte de la pista activa en las filas sigue al texto, no ocupa
  todo el ancho.
- [x] Escala tipográfica e iconos unificados en `tema.rs` y tokens propios;
  todas las medidas de la tabla viven en `tema.rs` (valores en documentado §1).
- [x] Cambio de categoría animado con velo del fondo, mezcla de paleta y
  desplazamiento vertical sutil (8 px); el degradado superior de scroll se
  mantiene fijo durante la transición y se funde al aterrizar si la nueva
  categoría no lo necesita; clics rápidos conservan la transición;
  `reduce_motion` lo vuelve instantáneo.
- [x] Espaciados S/M/L en toda la interfaz; zoom de interfaz seleccionable
  (80–125 % con deslizador de pasos en Ajustes, `Ctrl +`/`Ctrl -`, también en
  mini), persistente, con mínimos y pixel art escalados; `Restablecer` vuelve a
  100 %.
- [x] Tarjeta principal con esquinas izquierdas redondeadas, borde izquierdo,
  máscara opaca en las cuñas sin Mica, vidrio del sidebar y Mica Alt en caliente.
- [x] Barra del reproductor flotante sobre la columna, centrada y acotada,
  redondeada, translúcida con blur y sin borde; sin pistas/cola se oculta el
  transporte y el grupo derecho; canción externa muestra controles sin menú de
  opciones; el sidebar ocupa todo el alto y los scrolls reservan espacio para que
  la última fila quede encima.
- [x] Barra de título unificada: volver animado, isotipo, título medido y
  recortado con `…`, buscador animado, orden con invertir/resetear, botón
  «Carpetas» con desplegable «Todas» + raíces cuando hay más de una (filtra
  álbumes, canciones, artistas, favoritos, detalles, cola aleatoria y los
  recuentos del sidebar),
  excluyente con orden y búsqueda, botones de ventana y Snap Layouts; la rueda
  sobre la barra (incluida su zona de arrastre) desplaza el contenido de debajo.
- [x] Búsqueda global con alcance de la vista actual (Álbumes, Canciones,
  Artistas, Listas o Todo), caja animada desde el topbar, chip desplegable,
  placeholder único y lupa contrastante; página de resultados traslúcida con
  fundido de scroll, secciones en orden de la vista y acordeón solo con varias
  categorías y más de 6 resultados; subresultados de canciones en alcances
  dedicados; canciones crean cola deduplicada y admiten selección y menú;
  `Esc`/X/`Ctrl+F` cierran conservando texto, `Ctrl+F` abierta limpia y resetea
  alcance, vaciar no cambia alcance, Backspace vacío pasa a «Todo»; clic fuera
  cierra salvo zonas exentas y sigue hasta la vista de fondo; cambiar de
  categoría/sidebar/mini cierran; Atrás actualiza alcance; teclado completo
  (`Tab`, flechas, `Enter`, `Esc`) y flechas sin modo teclado. Detalle en
  documentado §1.
- [x] Barras de scroll con acento por vista, visibilidad por modo, grosor
  animado, arrastre/clic y fundido; insets superior/inferior, sombras dinámicas
  en listas/detalles/modales y rueda suave en todo scroll con bloqueo de fondo
  bajo modales/menús/orden/bienvenida.
- [x] Canciones, Favoritos y Listas ocupan todo el alto con scroll bajo la
  barra de título; sus botones de acción van en la cabecera derecha del título
  dentro del contenido desplazable (se desplazan con las filas) y estas tres
  categorías no conservan scroll: al entrar o volver a ellas empiezan arriba.
  Solo `Importar` lleva texto e icono; `Exportar`, `Crear` y el transporte son
  botones redondos de icono con tooltip; los redondos y el transporte van a la
  derecha, con Play al extremo derecho, y en Listas `Crear` (+) va a la derecha
  resaltado en acento y con el tamaño del play; el foco de teclado recorre los
  botones en su orden visual. El play/pausa es el botón redondo mayor en todas
  las vistas; los
  redondos vecinos son menores (también en barra, mini e inmersiva); los
  botones de texto con icono quedan por debajo. En modales todos los botones de
  texto comparten el tamaño pequeño (Cancelar y primario iguales). En Artistas
  los dos botones son grandes y Play queda a la derecha.
- [x] Inicio y las categorías Álbumes, Canciones, Artistas, Favoritos y Listas
  abren con una cabecera propia agrupada: título grande y debajo su resumen en
  pequeño (total y duración de reproducción en Canciones y Favoritos; solo total
  en Álbumes, Artistas y Listas; Inicio sin resumen), limitada al ancho de la
  grilla de la categoría. Mientras esa cabecera está visible la barra de título
  no muestra el título de la categoría; al quedar fuera de la vista por el
  scroll muestra solo el título de la categoría, sin contador. El título de la
  barra aparece y desaparece con fundido de opacidad; si solo cambia su texto,
  cambia al instante. Las subvistas no cambian.
- [x] Álbumes: la grilla muestra toda la colección sin secciones ni rótulo
  «TODOS»; marcar/desmarcar favorito rellena o vacía la estrella sin mover ni
  quitar el álbum de la grilla, con aviso de añadido/quitado. Los favoritos se
  ordenan arrastrando en Inicio; al hover las tarjetas muestran dos botones
  apilados (favorito y reproducir/pausa); orden manual independiente de
  «Ordenar»; `Shift+Enter` enfoca el botón de favorito en la grilla. La página
  del álbum muestra la misma estrella animada sobre la carátula al hover,
  enfocable y activable desde las acciones de la cabecera.
- [x] Rejillas virtualizadas de álbumes, artistas (3–6 columnas, círculos con la
  carátula del álbum o la inicial y recuento de canciones pluralizado) y listas
  (misma retícula, carátula cuadrada pixelada o icono de lista y recuento)
  centradas; rejilla de álbumes (categoría, Inicio y detalle de artista) sin
  animación al cambiar de columnas; transición de
  carátula tarjeta→detalle; detalle con scroll único, carátula que encoge,
  título multilínea por palabras, rótulo que cambia al taparse y acciones
  centradas con `flex_wrap`; página de artista en dos columnas (nombre, meta y
  dos botones redondos de icono centrados a la izquierda; álbumes con acciones
  de favorito y reproducción al hover y canciones a la derecha; el vuelo del
  círculo de la rejilla aterriza en la portada del álbum del artista si existe);
  las carátulas visibles de ambas rejillas se protegen del caché; medida de las
  listas en documentado §1.
- [x] Filas de pista con número real teñido, estrella, check, indicador de la
  pista actual o glifo de reproducir solo en hover/foco, duración al final,
  título activo en píldora, hover/selección opacos y redondeados, cursor de
  teclado y sin encoger; resplandor del álbum en curso en rejilla y detalle.
- [x] Selección múltiple en listados de pistas (Shift+clic, check, `Esc`, menú de
  grupo, lotes de favoritos/listas/cola/eliminar) y arrastre de filas en cola y
  listas.
- [x] Menús contextuales y submenús anclados al puntero/fila/botón, con
  marquesina, marco y compensación para submenús, hover animado, despliegue por
  máscara, sombra exterior, scroll interno, teclado completo y bloqueo de rueda;
  buscador y orden excluyentes; paneles con la paleta de menú (documentado §1).
- [x] Formularios (editar metadatos/álbum, lista y fusión) con la apariencia de
  Ajustes: cabecera a la izquierda en acento con la X centrada verticalmente,
  tarjetas redondeadas con filas
  etiqueta/control y divisorias, rótulos de sección en acento y cajas de texto
  con borde de 2 px.
- [x] Modales con silueta pixelada, resalte de acento, entrada/salida animada con
  escala uniforme y opacidad,
  foco atrapado con `Tab`, X como último tab stop, Cancelar con icono y
  destructivo en rojo; cabecera a 2 líneas, pies fijos y cuerpo con
  scroll a sangre y sombras; alto limitado al viewport con margen salvo Ajustes
  y Atajos.
- [x] Modal de información de la pista con tarjetas Origen, Etiquetas, Audio,
  Señal y Salida; propiedades técnicas leídas bajo demanda al abrir y cambiar de
  pista, sin tocar el índice.
- [x] Ajustes con pestañas General/Reproductor/Carpetas/App dentro del scroll,
  títulos parallax, secciones con título en acento y tarjetas agrupadas
  redondeadas con filas separadas por divisorias, desplegables animados de
  idioma y categoría medidos por la opción más ancha, selector de tema segmentado
  unido con la opción activa más redondeada, deslizador de pasos para la escala
  con el centro (100 %) como valor neutro y relleno hacia el thumb en ambos
  sentidos, selector `Colores` (Neutro/Dinámico/Personalizado) debajo de Escala
  dentro del grupo Interfaz, en un contenedor unido como el selector de tema, sin
  descripciones por nivel y con interruptores de área solo con nombre, títulos de
  ajuste capitalizados y solo los de grupo en mayúsculas, desplegables con
  disparador tipo botón pixelado y panel de menú con check en la opción activa,
  interruptores con anillo, zona de peligro, respaldo M3U8 y pestaña App con
  créditos y actualizaciones.
- [x] Marquesina infinita con espera, paso, pausa y reinicio; estática si cabe;
  respeta `reduce_motion`; usada en tarjetas, barra, mini, menús y letras.
- [x] Avisos flotantes de acción (3 s cortos/errores, 5 s largos) y aviso de
  escaneo compartido entre raíz e inmersiva; fondo sólido sin blur.
- [x] Tooltips propios anclados (espera 500 ms, fundido 160 ms, cierre inmediato
  al salir/teclear), caja de frase, cursor flecha por defecto, mano solo en
  enlaces/desplegables e I-beam en buscadores.
- [x] Controles con iconografía homologada (`exportar`, `guardar`, etc.), botones
  con plástica, play/pausa/aleatorio redondos o cuadrados con morph, texto e
  iconos centrados ópticamente, interruptor pequeño con bolita fija, borde
  pixelado y foco visible; herramientas y medidas en documentado §1.
- [x] Modo teclado explícito (`Tab` puro fuera de campos; `Ctrl+Enter` alterna
  inmersiva sin encenderlo), clic/rueda lo apagan sin aviso, `Espacio` solo
  play/pausa, foco por secciones (sidebar → contenido → barra → reproductor),
  salida de campos de una línea con flechas, acciones de cabecera enfocables,
  panel de pista de la barra enfocable (abre la inmersiva con `Enter`) y orden
  de foco del reproductor acorde a su disposición (ver documentado §1), botón
  atrás del ratón y atajos globales.
- [x] Mini horizontal fija 360×160: arrastrable desde carátula/título, marco
  propio, carátula de fondo con blur, isotipo en topbar, chincheta, minimizar
  solo sin barra nativa, X con tooltip e icono al hover, carril izquierdo con
  transportes o volumen desplegable, topbar compacta, seek/tiempos al pie,
  porcentaje editable, teclado completo, recuerdo de monitor/posición y vuelta a
  la principal al cerrar.
- [x] Apertura inmersiva desde pista en curso (primera suena, segunda abre) y
  overlay animado por frame; cabecera con minimizar/bajar/X/arrastre; filas
  seek/transporte/volumen propias; transporte con rebote entre barra e inmersiva;
  letras y casetera; detalle en documentado §1.

### Ventanas, escritorio y archivos

- [x] Instancia única Windows (mutex + named pipe) y Linux (socket Unix);
  reenvío de archivos en bytes nativos separados por NUL, traer al frente la
  ventana correcta, restaurar y mover al escritorio virtual actual en Windows.
- [x] Recuerda tamaño, posición, monitor y maximizado de la principal y monitor
  de la mini; prioriza el monitor guardado y, si no existe, abre centrada en uno
  visible; mínimo 760×600; principal oculta con archivos externos y mini encima.
- [x] Icono, manifiesto y recursos PE en un único `.res` (ID 1 app, ID 2 tipo de
  archivo); manejador propio de cierre en Windows.
- [x] Asociaciones de archivo en Windows (`HKCU`, MSIX por manifiesto y ofrecer
  «Establecer» vía `ms-settings`) y `.desktop`/`xdg-mime` en Linux;
  `SHChangeNotify` al registrar.
- [x] Botones de la barra de tareas (Windows), SMTC y MPRIS 2 en Linux; teclas
  multimedia; inicialización desde principal o mini (principal prioritaria) y
  Play/Pausa inmediato aunque la principal esté oculta.
- [x] Cola temporal desde argv/pipe/socket: un archivo indexado se trata como
  elección local; no toca la sesión guardada, reconcilia contra archivos y
  restaura la sesión anterior al terminar; rutas iniciales al resolver la
  colección y principal oculta con mini encima; abrir la pista actual en pausa
  la reproduce y si suena no la reinicia.
- [x] Observador de carpetas con watcher + sondeo de respaldo, comprobación al
  recuperar el foco y aviso si el escaneo tarda.
- [x] Diálogos nativos modales con la ventana activa como dueña (mini o
  principal), filtros de audio/M3U8 y bloqueo de la app mientras están abiertos.
- [x] Linux: backend X11 con `gpui_platform` vendoreado, carpeta única de datos,
  scripts unificados de preparación/compilación/run, audio WSLg enrutado a
  Pulse, `//NoRevisadoLinux` en piezas nativas sin comprobar, ocultar/mostrar
  ventana y mini con X11, tamaño fijo, chincheta y monitores RandR. Detalle en
  documentado §5.1 y §7.

### Ajustes e idioma

- [x] Modal `AJUSTES` (F2/`Esc`) con fondo sólido, scroll y degradado, cabecera
  parallax, acento/hovers/controles con paleta de modal y créditos en verde;
  tema claro/oscuro/sistema en vivo y Mica Alt solo en Windows.
- [x] Idioma `AUTO`/`ESPAÑOL`/`ENGLISH`/`中文` persistido; `AUTO` cae a español;
  catálogo `recursos/textos/{es,en,zh}.json` (documentado §5.5).
- [x] Pestañas General/Reproductor/Carpetas/App; la pestaña Reproductor se
  divide en «Barra de reproducción» («Píldora sonora» y «Desenfoque de fondo»,
  activo por defecto; desactivado, la barra pierde el desenfoque y queda al
  95 % visible) y «Casetera» («Píldora sonora» que afecta solo a la casetera,
  «Efecto de resplandor» y «Bobinas», activo por defecto; apagado quita los dos
  carretes digitales de la casetera; sin descripciones). Rutas en borrador
  (`Aplicar`/`Cancelar`)
  conservadas al cambiar de pestaña, hasta cinco carpetas sin anidarse y
  categoría inicial (por defecto `Inicio`). Sin carpeta válida, la bienvenida a pantalla completa
  bloquea la app hasta `Aplicar` o `Salir`; al arrancar con carpetas ausentes las
  muestra como borrador y conserva ajustes e índice; al quedarse sin carpetas
  desde Ajustes detiene la reproducción y descarta índice/carátulas sin tocar
  ajustes, pines, favoritos ni listas. La bienvenida muestra tema e idioma como
  Ajustes, tarjeta de carpetas, saludo bajo el título, carpetas del borrador
  persistentes al cambiarlas, tema/idioma en vivo solo al `Aceptar`, confirmación
  y oferta de respaldo si deja sin carpetas, y barra de título adaptada.
- [x] Nivel `Colores de la Interfaz` derivado de cuatro interruptores, tarjetas
  animadas y migración del nivel legado (reglas en §Color).
- [x] Interruptores de Ajustes: toda la fila horizontal alterna al pulsarse
  enfocando su interruptor, también «Instalar al abrir la app» y «Detener
  actualizaciones»; esta última tiñe su fila de rojo al 10 % al hover y su
  interruptor de rojo; botones internos no lo tocan y el `Interruptor` corta la
  propagación. El chip `BUCLE` del modal de cola alterna desde chip o interruptor
  y conserva su interruptor compacto.
- [x] Cada ajuste en su fila agrupada: tarjetas redondeadas con fondo `panel_alt`
  y borde, filas separadas por divisorias; asociar archivos (oculto en MSIX) y
  botón de aplicaciones predeterminadas; «Quitar mis ajustes» en zona de peligro.
  Tema, Idioma, Categoría al abrir y Detectar cambios automáticamente sin línea
  de ayuda; Asociar archivos sin cabecera; tarjeta Carpetas con icono; «Detectar
  cambios automáticamente» solo en Carpetas; sección de carpetas con añadir/usar
  por defecto, ayuda y pie Cancelar/Aplicar a la derecha.
- [x] `Restablecer`/`Resetear`: respaldo previo de favoritos/listas y si falla no
  se avanza; `Restablecer` reaplica volumen, Mica, observador, idioma y textos
  del sistema y conserva carpetas; `Borrar caché y letras` limpia memoria, pines
  y disco y reinicia sin tocar ajustes, favoritos ni listas, volcando ajustes
  pendientes antes.
- [x] Pestaña App: créditos arriba con isotipo animado, versión, licencia
  `AGPL-3.0`, enlaces con icono y «Hecho en Rust, con ♥ por Yizjak»; debajo
  tarjeta de actualizaciones.
- [x] Persistencia centralizada con respaldo, copia `.bad`, escrituras atómicas
  con temporal único, guardado agrupado (~400 ms) con volcado al cerrar, rutas
  no UTF-8 sin pérdida y registro de fallos (documentado §5.2).

### Planes pendientes

- [ ] Verificación completa Linux/WSLg (estado en documentado §7).
- [ ] Notificaciones del sistema al cambiar de pista.
- [ ] Empaquetado `.app` (macOS).

### Distribución y releases

- [x] Release en GitHub, instalador EXE propio, AppImage, `SHA256SUMS.txt`,
  limpieza de `target/` y MSIX: procedimiento, assets y comandos en `release.md`.
- [x] Actualizador integrado (comprobación, descarga verificada, instalación,
  modal «Actualizado», pausa/Store): flujo en `release.md`; detalles internos y
  pitfalls en `documentado.md §Release y actualizador`.

---

## ♻️ Componentes compartidos de UI

Antes de escribir una vista, busca aquí: si el patrón existe, **reutilízalo**; si
aparece tres veces con la misma intención, extrae un componente en `comps/` y
añádelo a esta tabla. No crees abstracciones de un solo uso.

| Módulo | Qué resuelve | API principal |
|---|---|---|
| `comps/tokens.rs` | Colores, tipografía, medidas y duraciones GPUI desde `tema.rs`. | `color`, `fondo`, `panel`, `panel_alt`, `texto`, `texto_tenue`, `acento`, `borde`, `peligro`, `peligro_hover`, `sobre_acento`, `con_alfa`, `panel_traslucido`, `familia_ui`, `familia_titulo`, `px`, `fu`, `a_diseno`, `ALTO_DEGRADADO_SCROLL`, `PASO_RUEDA`, `MS_SCROLL_SUAVE` |
| `comps/pintura.rs` | Siluetas, marcos y brillos pixelados alineados a la rejilla del dispositivo. | `silueta_pixelada`, `marco_pixelado`, `sombra_plastica`, `franja_brillo`, `anillo_foco_pixelado`, `pintar_silueta`, `pintar_marco`, `recorte_esquinas_pixeladas` |
| `comps/controles.rs` | Botones, interruptor, tooltip anclado y foco visual. | `BotonRetro`, `BotonPixelado`, `Interruptor` (`pequeno`), `ColoresBoton`, `BurbujaTooltip`, `TooltipAnclado`, `TooltipsRoot`, `con_tooltip_div`, `ocultar_tooltips` |
| `comps/campo.rs` | Campo de texto sobre `InputState`/`InputBase`; `campo_texto_sin_marco` para envoltorios con marco propio. | `nuevo_estado`, `campo_texto`, `campo_formulario`, `campo_texto_sin_marco`, `fila_campo`, `enfocar_al_final`, `fijar_seleccion_input` |
| `comps/deslizador.rs` | Carril y thumb pixelados, arrastre global, rueda/trackpad, foco y globo de atajo. | `Deslizador` (`nuevo`, `vertical`, `foco`, `relleno`, `carril_paleta`, `mediano`, `resalte_foco`, `ayuda_a_la_derecha`, `pasos`, `centrado`, `marcas_colores`), `lineas_desde_delta`, `delta_progreso_rueda`, `pasos_rueda_acumulados` |
| `comps/pestanas.rs` | Barra de pestañas con fondo activo pixelado deslizante, hover redondeado con texto de acento, fundido lateral y scroll horizontal con foco. | `BarraPestanas` (`nueva`, `pestanas`), `Pestana` (`nueva`) |
| `comps/overlays.rs` | Animación y chrome de modales, confirmación y título parallax; despliegue por máscara de paneles. | `modal_animado`, `espera_animacion_modal`, `espera_cierre_menu`, `panel_modal`, `panel_modal_con_acento`, `alto_modal`, `cabecera_modal`, `cabecera_modal_formulario`, `titulo_modal`, `caja_cierre_modal`, `boton_cerrar_modal`, `boton_cancelar`, `boton_primario`, `acciones_modal`, `TituloParallax`, `mover_seleccion`, `panel_desplegable`, `CajaDespliegue`, `EsquinaDespliegue`, `avance_despliegue` |
| `comps/scroll.rs` | Lista virtual, rueda suave, barra de scroll, sombras y bloqueo de rueda. | `RuedaSuave`, `BarraScroll`, `VisibilidadBarra`, `lista_virtual`, `sombras_scroll_dinamicas_inset`, `sombras_scroll_horizontales`, `sombra_superior_bajo_barra`, `bloqueo_rueda`, `fijar_rueda_excluida`, `muestreo_scroll` |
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
5. **Verificación**: sigue `Cómo probar`; no repitas sus reglas en otros sitios.
6. **La estética pasa por `tema.rs`**, `comps/tokens.rs` y `paleta_album.rs`;
   cero colores/espaciados hardcodeados.
7. **Documentación sin duplicados**: cada hecho se actualiza solo en su dueño
   (`Dónde va cada cosa`). Técnico/medidas/API/pitfalls → `documentado.md`;
   publicar/actualizar/instalar/empaquetar → `release.md`; producto/stack/descarga
   → `README.md`; comportamiento/política → inventario y secciones de este
   archivo. En los demás, solo un enlace, nunca un resumen ni una tabla copiada.
8. **Antes de documentar o comentar**, busca si el hecho ya existe (`rg`). Si
   existe, enlaza al dueño; si no, escríbelo una vez en el dueño y no lo repitas
   en el mismo archivo ni en otro.
9. **Comentarios de código**: solo invariante o porqué local que el código no
   muestra; no copian párrafos de `documentado.md`, no repiten el comentario
   vecino y no usan etiquetas privadas de planes o pulido.
10. **Sin historial en documentos**: nada de pasadas de pulido, cambios «nuevos»
    ni decisiones viejas; el estado actual se describe una vez y el historial
    queda en git.
11. **Antes de construir desde cero**: revisa si `gpui-base`, GPUI o `comps/` ya
    lo resuelven. Si no hay uno adecuado, pregunta antes de escribir un
    componente propio o un crate.
12. **Licencias**: al añadir o cambiar dependencias, regenera
    `LICENCIA_TERCEROS.md` con `cargo about` y verifica `about.toml`; nada
    incompatible con `AGPL-3.0-only` + comercial.
13. **Compatibilidad dual**: sigue `Doble plataforma`; no repitas sus reglas aquí.
14. **Reutiliza los componentes compartidos** antes de crear filas, tarjetas,
    menús, modales, estados vacíos, desplegables o textos con estilo.
15. **Rueda suave en todo scroll** (ver §Componentes compartidos).
16. **Ahorro de tokens**: no encadenes compilaciones. Describe los archivos y el
    cambio, edita, haz como mucho un `cargo check`/`cargo test` y deja que el
    usuario pruebe con `cargo run`.

---

## 🧪 Cómo probar

La plataforma activa y quién puede ejecutar `cargo run` están en
`Doble plataforma`. Un cambio está terminado cuando compila y sus pruebas pasan
en Windows.

```bash
cargo check   # compilar (más rápido)
cargo build   # compilar y enlazar
cargo run     # ejecutar (solo desarrollador, prueba visual)
cargo test    # pruebas (unitarias y de teclado)
```

Toolchain, `TMP`/`TEMP` y `windows-gnu` están en `documentado.md` §8.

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
