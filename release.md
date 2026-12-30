# Release y actualizaciones de Retroly

Cómo se publica una versión en GitHub, cómo la app se actualiza y cómo generar
a mano los ejecutables y el instalador.

---

## 1. Workflow de publicación (`.github/workflows/release.yml`)

Se dispara al empujar un tag `vX.Y.Z` que debe coincidir con `version` de
`Cargo.toml`; si no coincide, el workflow falla antes de compilar. Necesita el
repo público para que cualquiera pueda descargar los assets y la API de GitHub
responda sin autenticación.

Jobs:

1. **`windows`** (`windows-latest`)
   - `cargo build --release` → el binario `target/release/Retroly.exe` es a la
     vez app e instalador (sin WiX ni MSI).
   - Se publica versionado como `retroly_<versión>.exe`.
2. **`linux`** (`ubuntu-22.04`, glibc 2.35)
   - Instala dependencias de compilación (`build-essential`, `pkg-config`,
     `patchelf`, `file`, `libfontconfig1-dev`, `libfreetype-dev`,
     `libasound2-dev`, `libxkbcommon-dev`, `libxkbcommon-x11-dev`).
   - `bash scripts/linux.sh linux appimage` → `target/release/retroly.appimage`.
   - Sube el AppImage como artefacto.
3. **`release`** (necesita los dos anteriores)
   - Descarga artefactos y genera `SHA256SUMS.txt` con `sha256sum`.
   - `gh release create "$TAG" ... --generate-notes --latest` con los assets.

Assets publicados:

| Asset | Contenido |
|---|---|
| `retroly_<versión>.exe` | Instalador Windows x64 versionado (mismo binario que la app, por usuario y sin administrador) |
| `retroly.exe` | Copia genérica del mismo instalador para enlaces fijos |
| `retroly.appimage` | Linux x86_64, un solo archivo |
| `SHA256SUMS.txt` | SHA-256 de los anteriores |

El instalador es un `.exe` y no un `.msi` porque Windows Explorer siempre pinta
el icono genérico de Windows Installer para los `.msi`, y además así la
instalación usa la interfaz GPUI de Retroly. El nombre versionado sirve para el
actualizador y el genérico `retroly.exe` para los enlaces
`releases/latest/download/<nombre>`. No se publica versión portable oficial.

No se firma ningún binario: Windows mostrará el aviso de SmartScreen. Las notas
del release (`--generate-notes`, o las que edites en GitHub) son el texto que
sale en el modal «Actualizado» de la app.

### Publicar una versión

```powershell
# 1. Sube la versión en Cargo.toml, Cargo.lock y msix\Package.appxmanifest
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo version

# 2. Commit y tag
git add -A
git commit -m "v0.3.3"
git tag v0.3.3
git push
git push --tags
```

El push del tag lanza Actions y publica el release. Si algo falla, corrige y
vuelve a lanzar el workflow (o borra el release y el tag y repítelo). El repo
puede quedarse en borrador/pre-release solo si no quieres que la app lo vea:
el actualizador consulta `releases/latest`, que ignora borradores y pre-releases.

---

## 2. Cómo se actualiza la app

Código: `src/actualizacion/` (sin UI), `src/utils/actualizacion.rs` (frontera de
SO) y `src/ui/actualizacion.rs` (UI y estado).

1. **Comprobación**: `GET https://api.github.com/repos/yizjak/retroly/releases/latest`
   (`REPO_GITHUB` en `src/actualizacion/cliente.rs`). Si el `tag_name` es mayor
   que `CARGO_PKG_VERSION` (`X.Y.Z`), hay actualización.
   - **Al arrancar**: una vez cada 12 h (`actualizacion.json`), tanto con
     «Instalación inmediata» (`actualizacion_automatica`) activo como apagado.
     Es silenciosa mientras comprueba; un fallo también cuenta como intento y
     no reintenta en bucle. Con «Detener actualizaciones»
     (`actualizaciones_detenidas`) activo no se comprueba nada, igual que en la
     versión MSIX de Microsoft Store.
   - **Manual**: botón «Buscar actualización» en la tarjeta «ACTUALIZACIONES»
     de Ajustes (pestaña App, debajo de Créditos). La tarjeta (título,
     «Instalación inmediata» y botón) se oculta cuando «Detener
     actualizaciones» está activo.
2. **Descarga**: al encontrar versión nueva sale el aviso «Descargando
   actualización» y se descarga el asset del SO:
   - **Windows**: `retroly_<versión>.exe` → `retroly.exe` (el primero que exista).
   - **Linux**: `retroly_<versión>.appimage` → `retroly.appimage`.
   - Las versiones antiguas con MSI (hasta 0.3.9) conservan su propio orden
     (`retroly_<versión>.msi` → `retroly_<versión>.exe` → `retroly.msi`) en el
     cliente ya instalado; el código actual ya no busca `.msi`. **0.3.8** publica
     nombres versionados y genéricos para clientes viejos; desde **0.3.9** solo
     los versionados (más `retroly.exe` genérico del instalador actual).
   Más `SHA256SUMS.txt`. Se verifica el SHA-256 de ese asset con `sha2`; si no
   coincide se borra y se marca error. Queda en `cache/actualizaciones/` con su
   nombre y `lista.json` (escrito de forma atómica, con el SHA-256 verificado y
   retirando los instaladores de versiones viejas); al arrancar se restaura como
   lista sin volver a la red, re-verificando el hash del archivo.
3. **Instalar**:
   - Con `actualizacion_automatica` activo, la comprobación de arranque instala
     en cuanto la descarga y la verificación terminan; también instala al
     arrancar si había una descarga pendiente. La búsqueda manual y activar el
     interruptor con una pendiente no instalan solas.
   - Sin `actualizacion_automatica` (o tras una búsqueda manual), la
     actualización queda pendiente: sidebar con la fila «Actualizar» (icono
     `play.svg`, encima de ATAJOS) y Ajustes con el botón «Instalar» y la línea
     de estado («al día», error o «Nueva versión X lista»).
   - El botón de Ajustes pasa a «Buscando…» (deshabilitado) → «Descargando…»
     (deshabilitado) → «Instalar» (habilitado). Con «Detener actualizaciones»
     activo se oculta la tarjeta de actualizaciones y la fila del sidebar, y no
     se busca ni instala nada.
   - Al pulsar «Actualizar»/«Instalar» (o instalar automáticamente): se guarda
     la sesión y los ajustes, se re-verifica el SHA-256 del archivo en caché y
     se instala en silencio. Solo cuando el instalador se ha lanzado se anota la
     versión y las notas del release (`pendiente` en `actualizacion.json`). Si
     un intento anterior no llegó a la versión nueva, el siguiente arranque no
     repite la instalación automática: deja la descarga pendiente con sus
     botones.
     - **Windows**: PowerShell oculto espera al PID y ejecuta
       `msiexec /i <msi> /qn /norestart`. Si termina bien, abre
       `%LOCALAPPDATA%\Programs\Retroly\Retroly.exe`. Las versiones ya
       publicadas (0.3.5 y anteriores usan `/passive`; 0.3.6 usa `/passive` al
       caer al MSI) mantienen su propio comando.
     - **Linux**: si corre como AppImage (`$APPIMAGE`) y la carpeta es
       escribible, copia el nuevo al lado, conserva el permiso de ejecución, lo
       renombra sobre el actual y lo relanza cuando sale el proceso viejo. Si no
       (binario suelto o carpeta sin permisos), lo guarda en `~/Descargas` sin
       sobrescribir (`retroly-2.appimage`, etc.) y la app avisa de la ruta.
4. **Tras reiniciar**: si la versión actual coincide con `pendiente`, al
   arrancar se muestra una vez el modal «Actualizado» con las notas del release
   (texto plano, scroll suave) y se borra la marca. Si la instalación no llegó a
   completarse, no se muestra.

**Versiones antiguas en producción**: su actualizador solo conoce el asset
`retroly.msi` y ejecuta `msiexec /i <msi> /passive /norestart`. La 0.3.8 sigue
publicando ese MSI (y `retroly.appimage`) con su línea en `SHA256SUMS.txt` para
que actualicen; desde la 0.3.9 solo hay assets versionados, así que un cliente
anterior a la 0.3.8 debe pasar por la 0.3.8 (o instalar una versión nueva a
mano) para seguir recibiendo actualizaciones. El 0.3.6 busca
`retroly_<versión>.exe`, no lo encuentra y cae al `retroly.msi` de la 0.3.8.

**Versión de Microsoft Store (MSIX)**: no tiene actualizador; no comprueba ni
descarga nada y se ocultan el interruptor, el botón, la fila del sidebar y el
modal. En Ajustes muestra «Actualizaciones a través Microsoft Store». Se
actualiza solo desde la Store.

---

## 3. Generar los ejecutables y el instalador a mano

Requisitos: toolchain MSVC de `rust-toolchain.toml` (Windows) y, para el
AppImage, Linux/WSL con las dependencias de `scripts/linux.sh preparar` y
`curl`.

### Instalador EXE propio (Windows, sin MSI)

```powershell
cargo build --release
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\instalador.ps1
```

- Lee la versión de `Cargo.toml` (`-Version` para forzarla) y copia
  `target\release\Retroly.exe` a `target\release\retroly_<versión>.exe`
  (`-Salida` para otra ruta).
- Es el **mismo binario** que la app. Ejecutado con otro nombre (el asset de
  release `retroly_<versión>.exe`) o con `--instalar`, abre el asistente GPUI
  propio (`src/ui/instalador.rs` + `src/utils/instalador.rs`): ventana fija
  520×360 sin marco, esquinas redondeadas y sombra/borde nativos de Windows
  como la mini, fondo degradado verde oscuro → negro, checks «Crear icono del
  escritorio» y «Crear icono en el menú Inicio» (ambos apagados por defecto),
  barra de progreso y «¡Listo! Es todo tuyo» + «Abrir Retroly». Títulos
  capitalizados como frase y logo «Retroly» en verde acento. Durante la
  instalación el cierre queda bloqueado.
- Instala en `%LOCALAPPDATA%\Programs\Retroly` sin administrador, crea los
  accesos directos elegidos, escribe la entrada en «Aplicaciones instaladas»
  (`HKCU\...\Uninstall\Retroly`), guarda las preferencias de accesos directos
  en `HKCU\Software\Retroly\Instalador` y, si hay una instalación MSI anterior
  de Retroly, la desinstala en silencio antes de copiar. No toca datos del
  usuario salvo que en el desinstalador se marque «Quitar mis ajustes y datos».
- Acepta `/quiet` (instalación/actualización silenciosa para el actualizador),
  `--desinstalar` (confirmación GPUI desde «Aplicaciones instaladas») y
  `--desinstalar-silencioso`. Desinstalar no borra ajustes, listas ni
  colección.
- No usa WiX, MSI ni compresión; el binario pesa lo mismo que la app.
- No firmado: SmartScreen avisará al ejecutarlo desde otro equipo.

### AppImage (Linux)

Desde WSL o Linux:

```bash
bash scripts/linux.sh linux appimage
# salida: target/release/retroly.appimage
```

- Compila release y llama a `scripts/appimage.sh`, que descarga linuxdeploy y
  appimagetool en `target/appimage/herramientas` (se ejecutan con
  `APPIMAGE_EXTRACT_AND_RUN=1`, sin FUSE), monta `target/appimage/AppDir` con el
  binario, el `.desktop` y el icono `recursos/app_icono/256x256.png`, arrastra
  las librerías no esenciales y empaqueta.
- **glibc**: el AppImage corre en sistemas con glibc igual o mayor que la del
  sistema que compila. Compilado en el WSL Ubuntu 26.04 (glibc 2.43) solo sirve
  para distros muy nuevas; para que corra en Ubuntu 22.04/24.04, Debian 12…
  compílalo en `Ubuntu 22.04` (como hace el workflow en CI) dentro de un
  contenedor o de otra distro WSL.
- El usuario final necesita X11/XWayland, `libvulkan1` + driver Vulkan y, si no
  trae FUSE (`libfuse2`/`libfuse2t64`), ejecutarlo con
  `--appimage-extract-and-run`.

### SHA256SUMS.txt

Con los dos archivos en la misma carpeta (Git Bash o WSL):

```bash
sha256sum retroly.exe retroly.appimage > SHA256SUMS.txt
```

Formato estándar (`hash  nombre`), el mismo que verifica la app y que puede
comprobar el usuario con `sha256sum -c SHA256SUMS.txt` o
`certutil -hashfile retroly.exe SHA256`.

### Limpieza de `target/`

Es una opción explícita, no se ejecuta tras compilar o empaquetar:

- Windows: `scripts/win.ps1` → «Hacer limpieza», o
  `.\scripts\win.ps1 -Modo limpiar -Limpieza rutina|maxima` (si se omite
  `-Limpieza`, pregunta).
- Linux/WSL: `bash scripts/linux.sh limpiar [rutina|maxima]` (sin tipo,
  pregunta). También aparece en el menú interactivo como «Hacer limpieza».

Tipos:

- **Rutina**: borra `target/debug`, `target/flycheck0`, los archivos sueltos de
  la raíz de `target` (salvo `.rustc_info.json`/`CACHEDIR.TAG`), todos los
  `*.pdb` de `target/release` y los temporales del AppImage
  (`target/appimage/{AppDir,retroly.desktop,retroly.png}`). Conserva la caché de
  compilación release y `target/appimage/herramientas`; en Linux respeta
  `CARGO_TARGET_DIR`.
- **Máxima**: ejecuta `cargo clean` y borra todo `target/`.

### MSIX para Microsoft Store (aparte)

No forma parte del release de GitHub ni del actualizador:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo msix -Firma sinfirmar
```

Genera `target\release\Retroly_<versión>_<arch>.msix` con `winapp` para subirlo
al Partner Center (Microsoft lo firma al publicar).
