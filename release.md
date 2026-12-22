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
   - `scripts/instalador.ps1` (WiX v5) → `target/release/retroly.msi`.
   - Copia `target/release/Retroly.exe` → `target/release/retroly_portable.exe`.
   - Sube `retroly.msi` y `retroly_portable.exe` como artefactos.
2. **`linux`** (`ubuntu-22.04`, glibc 2.35)
   - Instala dependencias de compilación (`build-essential`, `pkg-config`,
     `patchelf`, `file`, `libfontconfig1-dev`, `libfreetype-dev`,
     `libasound2-dev`, `libxkbcommon-dev`, `libxkbcommon-x11-dev`).
   - `bash scripts/linux.sh linux appimage` → `target/release/retroly.appimage`.
   - Sube el AppImage como artefacto.
3. **`release`** (necesita los dos anteriores)
   - Descarga artefactos y genera `SHA256SUMS.txt` con `sha256sum`.
   - `gh release create "$TAG" ... --generate-notes --latest` con los 4 assets.

Assets publicados (nombres fijos, sin versión, para que sirvan los enlaces
`releases/latest/download/<nombre>`):

| Asset | Contenido |
|---|---|
| `retroly.msi` | Instalador Windows x64, por usuario y sin administrador |
| `retroly_portable.exe` | Ejecutable portable x64 (el `Retroly.exe` renombrado) |
| `retroly.appimage` | Linux x86_64, un solo archivo |
| `SHA256SUMS.txt` | SHA-256 de los tres anteriores |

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
   actualización» y se descarga el asset del SO (`retroly.msi` en Windows,
   `retroly.appimage` en Linux) más `SHA256SUMS.txt`. Se verifica el SHA-256
   con `sha2`; si no coincide se borra y se marca error. Queda en
   `cache/actualizaciones/` con `lista.json`, y al arrancar se restaura como
   lista sin volver a la red.
3. **Instalar** (solo al pulsar):
   - Sidebar: aparece la fila «Actualizar» (icono `play.svg`, encima de ATAJOS)
     únicamente cuando la actualización está descargada y lista.
   - Ajustes: el botón pasa a «Buscando…» (deshabilitado) → «Descargando…»
     (deshabilitado) → «Instalar» (habilitado), con línea de estado para «al
     día», error o «Nueva versión X lista».
   - Al pulsar «Actualizar»/«Instalar»: se guarda la sesión y los ajustes, se
     anota la versión y las notas del release (`pendiente` en
     `actualizacion.json`) y se instala:
     - **Windows**: PowerShell oculto espera al PID, ejecuta
       `msiexec /i <msi> /passive /norestart` y, si termina bien, abre
       `%LOCALAPPDATA%\Programs\Retroly\Retroly.exe`.
     - **Linux**: si corre como AppImage (`$APPIMAGE`) y la carpeta es
       escribible, copia el nuevo al lado, conserva el permiso de ejecución, lo
       renombra sobre el actual y lo relanza cuando sale el proceso viejo. Si no
       (binario suelto o carpeta sin permisos), lo guarda en `~/Descargas` y la
       app avisa de la ruta.
4. **Tras reiniciar**: si la versión actual coincide con `pendiente`, al
   arrancar se muestra una vez el modal «Actualizado» con las notas del release
   (texto plano, scroll suave) y se borra la marca. Si la instalación no llegó a
   completarse, no se muestra.

**Versión de Microsoft Store (MSIX)**: no tiene actualizador; no comprueba ni
descarga nada y se ocultan el interruptor, el botón, la fila del sidebar y el
modal. En Ajustes muestra «Actualizaciones a través Microsoft Store». Se
actualiza solo desde la Store.

---

## 3. Generar los ejecutables y el instalador a mano

Requisitos: toolchain MSVC de `rust-toolchain.toml` (Windows) y, para el
AppImage, Linux/WSL con las dependencias de `scripts/linux.sh preparar` y
`curl`.

### Windows portable

```powershell
cargo build --release
Copy-Item target\release\Retroly.exe target\release\retroly_portable.exe
```

### Instalador MSI (WiX v5, por usuario)

```powershell
dotnet tool install --global wix --version 5.*   # una vez
cargo build --release
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\instalador.ps1
```

- Lee la versión de `Cargo.toml` (`-Version` para forzarla) y genera
  `target\release\retroly.msi` (`-Salida` para otra ruta).
- Instala en `%LOCALAPPDATA%\Programs\Retroly` sin administrador, crea el acceso
  directo en Inicio y la entrada en «Aplicaciones instaladas»; no toca
  asociaciones ni datos y desinstalar no borra nada del usuario.
- Fuente WiX: `instalador\Retroly.wxs` (`Scope="perUser"`, `UpgradeCode` fijo,
  `MajorUpgrade`, icono `recursos\app_icono\256x256.ico`). El `.ps1` debe seguir
  en UTF-8 **con BOM**.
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
sha256sum retroly.msi retroly_portable.exe retroly.appimage > SHA256SUMS.txt
```

Formato estándar (`hash  nombre`), el mismo que verifica la app y que puede
comprobar el usuario con `sha256sum -c SHA256SUMS.txt` o
`certutil -hashfile retroly.msi SHA256`.

### MSIX para Microsoft Store (aparte)

No forma parte del release de GitHub ni del actualizador:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo msix -Firma sinfirmar
```

Genera `target\release\Retroly_<versión>_<arch>.msix` con `winapp` para subirlo
al Partner Center (Microsoft lo firma al publicar).
