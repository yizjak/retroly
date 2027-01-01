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
   - Se publica versionado como `retroly_<versión>.appimage`.
3. **`release`** (necesita los dos anteriores)
   - Descarga artefactos y genera `SHA256SUMS.txt` con `sha256sum`.
   - `gh release create "$TAG" ... --generate-notes --latest` con los assets.

Assets publicados:

| Asset | Contenido |
|---|---|
| `retroly_<versión>.exe` | Instalador Windows x64 versionado (mismo binario que la app, por usuario y sin administrador) |
| `retroly_<versión>.appimage` | Linux x86_64 versionado |
| `SHA256SUMS.txt` | SHA-256 de los dos assets versionados anteriores |

El instalador es un `.exe` y no un `.msi` porque Windows Explorer siempre pinta
el icono genérico de Windows Installer para los `.msi`, y además así la
instalación usa la interfaz GPUI de Retroly. Solo se publican assets con la
versión en el nombre (no hay `retroly.exe` ni `retroly.appimage` genéricos); el
actualizador encuentra el asset versionado por el `tag_name` del release. No se
publica versión portable oficial.
No se firma ningún binario (ver `README.md`). Las notas del release
(`--generate-notes`, o las que edites en GitHub) son el texto que sale en el
modal «Actualizado» de la app.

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

1. **Comprobación**: al arrancar, una vez cada 12 h, tanto con «Instalar al
   abrir la app» activo como apagado; es silenciosa y un fallo no reintenta en
   bucle. También desde el botón «Buscar actualización» en la tarjeta
   «ACTUALIZACIONES» de Ajustes (pestaña App, debajo de Créditos). Con «Detener
   actualizaciones» activo no se comprueba nada, igual que en la versión MSIX
   de Microsoft Store. Si el `tag_name` de `releases/latest` es mayor que
   `CARGO_PKG_VERSION` (`X.Y.Z`), hay actualización.
2. **Descarga**: al encontrar versión nueva sale el aviso «Descargando
   actualización» y se descarga el asset del SO:
   - **Windows**: `retroly_<versión>.exe` (si falta, cae a `retroly.exe` de releases antiguas).
   - **Linux**: `retroly_<versión>.appimage` (si falta, cae a `retroly.appimage` de releases antiguas).
   - Las versiones antiguas con MSI (hasta 0.3.9) conservan su propio orden
     (`retroly_<versión>.msi` → `retroly_<versión>.exe` → `retroly.msi`) en el
     cliente ya instalado; el código actual ya no busca `.msi`. La 0.3.8 publica
     MSI y nombres genéricos/versionados para clientes viejos; desde la 0.3.9 no
     hay MSI y los assets actuales son solo versionados (ver assets arriba).
   Se verifica el SHA-256 contra `SHA256SUMS.txt`; si no coincide se borra y se
   marca error. Queda en caché con su `lista.json` (SHA verificado); al arrancar
   se restaura sin red y se re-verifica. Detalles internos en `documentado.md
   §Release y actualizador`.
3. **Instalar**:
   - Con «Instalar al abrir la app» activo, la comprobación de arranque instala en
     cuanto termina la descarga/verificación; también instala al arrancar si
     había una pendiente. La búsqueda manual y activar el interruptor con una
     pendiente no instalan solas.
   - Sin «Instalar al abrir la app» (o tras búsqueda manual), queda pendiente:
     fila «Actualizar» en el sidebar (encima de ATAJOS) y Ajustes con «Instalar»
     y línea de estado («al día», error o «Nueva versión X lista»).
   - El botón pasa a «Buscando…» → «Descargando…» → «Instalar». Con «Detener
     actualizaciones» activo se ocultan tarjeta y fila, y no se busca ni instala
     nada.
   - Al pulsar «Actualizar»/«Instalar» (o instalar automáticamente): se guarda
     sesión y ajustes, se re-verifica el hash y se instala en silencio. Si un
     intento anterior no llegó a la versión nueva, el siguiente arranque no
     repite la instalación automática.
     - **Windows**: PowerShell oculto espera al PID y ejecuta el `.exe` con
       `/quiet`; si termina bien abre el `Retroly.exe` instalado, y si falla
       anota el código en `Retroly.log` y reabre el instalador. Las versiones ya
       publicadas (0.3.5 y anteriores usan `/passive`; 0.3.6 usa `/passive` al
       caer al MSI) mantienen su propio comando.
     - **Linux**: si corre como AppImage (`$APPIMAGE`) y la carpeta es
       escribible, copia el nuevo al lado, conserva el permiso de ejecución, lo
       renombra sobre el actual y lo relanza al salir el proceso viejo. Si no,
       lo guarda en `~/Descargas` sin sobrescribir (`retroly-2.appimage`, etc.) y
       avisa de la ruta.
4. **Tras reiniciar**: si la versión actual coincide con `pendiente`, se muestra
   una vez el modal «Actualizado» con las notas del release (texto plano, scroll
   suave) y se borra la marca. Si la instalación no llegó a completarse, no se
   muestra.

**Versiones antiguas en producción**: su actualizador solo conoce el asset
`retroly.msi` y ejecuta `msiexec /i <msi> /passive /norestart`. La 0.3.8 sigue
publicando ese MSI (y `retroly.appimage`) con su línea en `SHA256SUMS.txt` para
que actualicen; desde la 0.3.9 no hay MSI, así que un cliente anterior a la
0.3.8 debe pasar por la 0.3.8 (o instalar una versión nueva a mano) para seguir
recibiendo actualizaciones. El 0.3.6 busca `retroly_<versión>.exe`, no lo
encuentra y cae al `retroly.msi` de la 0.3.8.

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
  propio: ventana fija 520×360 sin marco, fondo verde oscuro → negro, checks de
  escritorio e Inicio (apagados por defecto), progreso con cierre bloqueado, y
  «¡Listo! Es todo tuyo» + «Abrir Retroly». Instala en
  `%LOCALAPPDATA%\Programs\Retroly` sin administrador, crea los accesos directos
  elegidos y migra una instalación MSI anterior. No toca datos del usuario salvo
  que en el desinstalador se marque «Quitar mis ajustes y datos».
- Acepta `/quiet`, `--desinstalar` y `--desinstalar-silencioso`. No usa WiX, MSI
  ni compresión; el binario pesa lo mismo que la app. Implementación y pitfalls
  en `documentado.md §Release y actualizador`.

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
  contenedor o de otra distro WSL. Requisitos del usuario final en `README.md`.

### SHA256SUMS.txt

Con los dos archivos en la misma carpeta (Git Bash o WSL):

```bash
sha256sum retroly_<versión>.exe retroly_<versión>.appimage > SHA256SUMS.txt
```

Formato estándar (`hash  nombre`), el mismo que verifica la app y que puede
comprobar el usuario con `sha256sum -c SHA256SUMS.txt` o
`certutil -hashfile retroly_<versión>.exe SHA256`.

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
  (`target/appimage/{AppDir,io.github.yizjak.Retroly.desktop,retroly.png}`). Conserva la caché de
  compilación release y `target/appimage/herramientas`; en Linux respeta
  `CARGO_TARGET_DIR`.
- **Máxima**: ejecuta `cargo clean` y borra todo `target/`.

### Scripts y versión

`scripts\win.ps1` pregunta qué hacer (`local`, `msix`, subir versión, crear
instalador EXE, sincronizar con WSL o quitar archivos nulos) y, en
`local`/`msix`/`instalador`, si se firma (`firmar` o `sinfirmar`); acepta
`-Modo` (`local`, `msix`, `instalador`, `version`, `wsl`, `nul`), `-Firma`,
`-Version`, `-Arch`, y para WSL `-ModoWsl`, `-Distro`, `-Destino` y
`-SinBorrar`. La subida de versión (`-Modo version`, `-Version` opcional)
actualiza `Cargo.toml`/`Cargo.lock` (`A.B.C`) y `msix\Package.appxmanifest`
(`A.B.C.D`) con confirmación previa; Enter sube el tercer componente
(0.2.9 → 0.3.0; 0.9.9 → 1.0.0). No hay carpeta `herramientas/` ni `dist/`.

### MSIX para Microsoft Store (aparte)

No forma parte del release de GitHub ni del actualizador. Requiere `winapp`
(`winget install Microsoft.WinAppCli`, probado con 0.8.0).

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1 -Modo msix -Firma sinfirmar
```

Genera `target\release\Retroly_<versión>_<arch>.msix` sin firmar para subirlo al
Partner Center (Microsoft lo firma al publicar). El script copia el `.exe`,
`LICENSE`/`NOTICE`/`LICENCIA_TERCEROS.md` y las carpetas `msix/app_icono` y
`msix/doctipo` a `target\release\msix_contenido`, empaqueta y borra esa carpeta;
los iconos no se resuelven si `--manifest` apunta fuera del contenido. Uso en
Git Bash con rutas `/` (`./msix`). El paquete de la Store es
`winapp pack <contenido> --manifest <contenido>/AppxManifest.xml --exe
Retroly.exe --skip-pri --no-sign`; se sube sin firmar y no hace falta
certificado.

Prueba local:

```powershell
winapp cert generate --manifest <contenido>/AppxManifest.xml --output ./privado/devcert.pfx
winapp cert install ./privado/devcert.pfx   # admin, una vez
winapp pack <contenido> --manifest <contenido>/AppxManifest.xml --exe Retroly.exe --skip-pri --cert ./privado/devcert.pfx
Add-AppxPackage <ruta-al-msix>
```

El subject del certificado se deduce del Publisher. Para el release local con
firma Authenticode se usa un certificado autofirmado
(`CN=Retroly (autofirmado, solo este equipo)`) confiado en `Root` y
`TrustedPublisher`; hay que repetir la firma tras cada `cargo build --release`.
Cada envío sube `Identity Version` (cuatro números, mayor que la anterior) en
el manifiesto; el nombre del archivo no importa. Detalles internos, pitfalls de
PRI e iconos y reglas de datos/runtime están en `documentado.md §6`.
