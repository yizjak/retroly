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
   - `cargo build --release`.
   - Instala WiX v5 y las extensiones UI y Util.
   - `scripts/instalador.ps1` (WiX v5 + `rustc`) → `target/release/retroly_<versión>.exe`
     (lanzador con el MSI incrustado) y `target/release/retroly.msi` (compatible
     con actualizadores antiguos).
   - Sube ambos como artefactos.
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
| `retroly_<versión>.exe` | Instalador Windows x64 (lanzador con el MSI incrustado), por usuario y sin administrador |
| `retroly.msi` | MSI Windows x64, compatible con actualizadores antiguos que buscan este nombre |
| `retroly.appimage` | Linux x86_64, un solo archivo |
| `SHA256SUMS.txt` | SHA-256 de los tres anteriores |

El `.exe` lleva la versión en el nombre, así que no tiene URL fija
`releases/latest/download/...`; el README enlaza a la página de Releases. El
MSI, el AppImage y `SHA256SUMS.txt` sí conservan su nombre fijo.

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
   - **Automática**: al abrir la app, una vez cada 24 h (`actualizacion.json`),
     solo si el ajuste `actualizacion_automatica` está activo. Es silenciosa
     mientras comprueba; un fallo también cuenta como intento y no reintenta en
     bucle.
   - **Manual**: botón «Buscar actualización» en Ajustes (pestaña General,
     encima de Créditos).
2. **Descarga**: al encontrar versión nueva sale el aviso «Descargando
   actualización» y se descarga el asset del SO:
   - **Windows**: `retroly_<versión>.exe` y, si esa release no lo trae,
     `retroly.msi`.
   - **Linux**: `retroly.appimage`.
   Más `SHA256SUMS.txt`. Se verifica el SHA-256 de ese asset con `sha2`; si no
   coincide se borra y se marca error. Queda en `cache/actualizaciones/` con su
   nombre y `lista.json`, y al arrancar se restaura como lista sin volver a la
   red.
3. **Instalar** (solo al pulsar):
   - Sidebar: aparece la fila «Actualizar» (icono `play.svg`, encima de ATAJOS)
     únicamente cuando la actualización está descargada y lista.
   - Ajustes: el botón pasa a «Buscando…» (deshabilitado) → «Descargando…»
     (deshabilitado) → «Instalar» (habilitado), con línea de estado para «al
     día», error o «Nueva versión X lista».
   - Al pulsar «Actualizar»/«Instalar»: se guarda la sesión y los ajustes, se
     anota la versión y las notas del release (`pendiente` en
     `actualizacion.json`) y se instala en silencio:
     - **Windows**: PowerShell oculto espera al PID. Si el archivo es el `.exe`,
       lo ejecuta con `/quiet` (el lanzador corre `msiexec /qn /norestart`); si
       es un `.msi`, ejecuta `msiexec /i <msi> /passive /norestart`. Si termina
       bien, abre `%LOCALAPPDATA%\Programs\Retroly\Retroly.exe`.
     - **Linux**: si corre como AppImage (`$APPIMAGE`) y la carpeta es
       escribible, copia el nuevo al lado, conserva el permiso de ejecución, lo
       renombra sobre el actual y lo relanza cuando sale el proceso viejo. Si no
       (binario suelto o carpeta sin permisos), lo guarda en `~/Descargas` y la
       app avisa de la ruta.
4. **Tras reiniciar**: si la versión actual coincide con `pendiente`, al
   arrancar se muestra una vez el modal «Actualizado» con las notas del release
   (texto plano, scroll suave) y se borra la marca. Si la instalación no llegó a
   completarse, no se muestra.

**Versiones antiguas en producción**: su actualizador solo conoce el asset
`retroly.msi` y ejecuta `msiexec /i <msi> /passive /norestart`. Cada release
sigue publicando ese MSI compatible y su línea en `SHA256SUMS.txt`, así que
pueden actualizarse sin cambiar nada en ellas.

**Versión de Microsoft Store (MSIX)**: no tiene actualizador; no comprueba ni
descarga nada y se ocultan el interruptor, el botón, la fila del sidebar y el
modal. En Ajustes muestra «Actualizaciones a través Microsoft Store». Se
actualiza solo desde la Store.

---

## 3. Generar los ejecutables y el instalador a mano

Requisitos: toolchain MSVC de `rust-toolchain.toml` (Windows) y, para el
AppImage, Linux/WSL con las dependencias de `scripts/linux.sh preparar` y
`curl`.

### Instalador Windows (EXE + MSI compatible)

```powershell
dotnet tool install --global wix --version 5.*        # una vez
wix extension add -g WixToolset.UI.wixext/5.0.2        # una vez
wix extension add -g WixToolset.Util.wixext/5.0.2      # una vez
cargo build --release
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\instalador.ps1
```

- Lee la versión de `Cargo.toml` (`-Version` para forzarla) y genera:
  - `target\release\retroly_<versión>.exe` (`-SalidaExe` para otra ruta):
    lanzador nativo de subsistema Windows que incrusta el MSI. Al abrirlo sin
    argumentos ejecuta `msiexec /i` con el asistente completo; con `/quiet` o
    `/silent` ejecuta `msiexec /qn /norestart`, propaga el código de salida y
    borra el temporal.
  - `target\release\retroly.msi` (`-Salida` para otra ruta): MSI compatible para
    los actualizadores antiguos.
- El MSI instala en `%LOCALAPPDATA%\Programs\Retroly` sin administrador, con
  asistente en español, inglés y chino (según el idioma de Windows; inglés por
  defecto) con bienvenida, elección de accesos directos en Inicio/Escritorio,
  confirmación, progreso y fin con «Abrir Retroly». Crea la entrada en
  «Aplicaciones instaladas»; no toca asociaciones ni datos y desinstalar no
  borra nada del usuario.
- Fuentes:
  - `instalador\Retroly.wxs` (`Scope="perUser"`, `UpgradeCode` fijo,
    `MajorUpgrade`, icono `recursos\app_icono\256x256.ico`).
  - `instalador\textos\{es-ES,en-US,zh-CN}.wxl` y transformaciones de idioma
    incrustadas en el MSI base.
  - `instalador\lanzador.rs`, compilado con `rustc --edition 2021 -O` y la
    variable `RETROLY_MSI` apuntando al MSI ya generado.
- El `.ps1` debe seguir en UTF-8 **con BOM**.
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

Con los tres archivos en la misma carpeta (Git Bash o WSL):

```bash
version=0.3.6
sha256sum "retroly_${version}.exe" retroly.msi retroly.appimage > SHA256SUMS.txt
```

Formato estándar (`hash  nombre`), el mismo que verifica la app y que puede
comprobar el usuario con `sha256sum -c SHA256SUMS.txt` o
`certutil -hashfile retroly_<versión>.exe SHA256`.

### MSIX para Microsoft Store (aparte)

No forma parte del release de GitHub ni del actualizador:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo msix -Firma sinfirmar
```

Genera `target\release\Retroly_<versión>_<arch>.msix` con `winapp` para subirlo
al Partner Center (Microsoft lo firma al publicar).
