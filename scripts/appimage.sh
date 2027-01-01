#!/usr/bin/env bash
# Genera un AppImage único de Retroly (`retroly.appimage`) a partir del binario
# release, con linuxdeploy (librerías no esenciales) y appimagetool.
#
# Uso:
#   scripts/appimage.sh [binario] [salida]
#   Por defecto: target/release/Retroly -> target/release/retroly.appimage
#
# Normalmente se invoca desde `scripts/linux.sh [wsl|linux] appimage`.
# Descarga linuxdeploy y appimagetool en target/appimage/herramientas (se
# ejecutan con APPIMAGE_EXTRACT_AND_RUN=1, sin FUSE). El AppImage resultante
# corre en glibc >= la del sistema que compila: para publicar, compila en
# Ubuntu 22.04 (CI) o en un contenedor/ distro equivalente.

set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BINARIO="${1:-$REPO/target/release/Retroly}"
SALIDA="${2:-$REPO/target/release/retroly.appimage}"
TRABAJO="$REPO/target/appimage"
HERRAMIENTAS="$TRABAJO/herramientas"
APPDIR="$TRABAJO/AppDir"
# linuxdeploy solo acepta iconos de hasta 512 px y usa el nombre del archivo
# como nombre del icono: debe ser retroly.png para casar con Icon=retroly.
ICONO_FUENTE="$REPO/recursos/app_icono/256x256.png"
ICONO="$TRABAJO/retroly.png"

error() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

[ -f "$BINARIO" ] || error "no existe el binario '$BINARIO'; compila antes en release (scripts/linux.sh compilar)"
[ -f "$ICONO_FUENTE" ] || error "no existe el icono '$ICONO_FUENTE'"
command -v curl >/dev/null 2>&1 || error 'falta curl para descargar linuxdeploy/appimagetool'

mkdir -p "$HERRAMIENTAS"

descargar() {
    local url="$1" destino="$2"
    if [ ! -x "$destino" ]; then
        printf 'descargando %s\n' "$(basename "$destino")"
        curl -fsSL --retry 3 -o "$destino" "$url"
        chmod +x "$destino"
    fi
}

LINUXDEPLOY="$HERRAMIENTAS/linuxdeploy-x86_64.AppImage"
APPIMAGETOOL="$HERRAMIENTAS/appimagetool-x86_64.AppImage"
descargar 'https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage' "$LINUXDEPLOY"
descargar 'https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage' "$APPIMAGETOOL"

rm -rf "$APPDIR"
mkdir -p "$APPDIR"
cp "$ICONO_FUENTE" "$ICONO"

# AppStream exige un ID de componente y un .desktop en nombre inverso de dominio.
APP_ID="io.github.yizjak.Retroly"
DESKTOP="$TRABAJO/$APP_ID.desktop"
VERSION="$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "$REPO/Cargo.toml" | head -n 1)"
FECHA="$(date +%F)"
cat > "$DESKTOP" <<'EOF'
[Desktop Entry]
Type=Application
Name=Retroly
Comment=Reproductor de música minimalista
Exec=Retroly
Icon=retroly
Terminal=false
Categories=AudioVideo;Audio;Player;
StartupWMClass=Retroly
EOF

# Metadatos AppStream (appimagetool exige metainfo con ID inverso y releases).
mkdir -p "$APPDIR/usr/share/metainfo"
cat > "$APPDIR/usr/share/metainfo/$APP_ID.metainfo.xml" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>$APP_ID.desktop</id>
  <metadata_license>CC0-1.0</metadata_license>
  <project_license>AGPL-3.0-only</project_license>
  <name>Retroly</name>
  <summary>Reproductor de música retro-futurista</summary>
  <description>
    <p>Reproductor de música retro-futurista con interfaz pixelada, casete 2.5D, letras sincronizadas y paleta extraída de la carátula.</p>
  </description>
  <url type="homepage">https://github.com/yizjak/retroly</url>
  <launchable type="desktop-id">$APP_ID.desktop</launchable>
  <content_rating type="oars-1.1"/>
  <releases>
    <release version="$VERSION" date="$FECHA"/>
  </releases>
</component>
EOF

export APPIMAGE_EXTRACT_AND_RUN=1

# linuxdeploy copia el binario, el .desktop y el icono, y arrastra las
# librerías no esenciales (xcb/xkbcommon/fontconfig/ALSA…); deja glibc, X11,
# Mesa y Vulkan al sistema. Genera también el AppRun.
"$LINUXDEPLOY" --appdir "$APPDIR" --executable "$BINARIO" --desktop-file "$DESKTOP" --icon-file "$ICONO"

# appimagetool exige el icono en la raíz del AppDir con el nombre de Icon=.
cp "$ICONO" "$APPDIR/retroly.png"
cp "$ICONO" "$APPDIR/.DirIcon"
if [ ! -f "$APPDIR/AppRun" ]; then
    # Por si linuxdeploy no lo generara: script mínimo de arranque.
    cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
export LD_LIBRARY_PATH="$HERE/usr/lib:${LD_LIBRARY_PATH:-}"
exec "$HERE/usr/bin/Retroly" "$@"
EOF
    chmod +x "$APPDIR/AppRun"
fi

mkdir -p "$(dirname "$SALIDA")"
rm -f "$SALIDA"
ARCH=x86_64 "$APPIMAGETOOL" "$APPDIR" "$SALIDA"

[ -f "$SALIDA" ] || error "no se generó '$SALIDA'"
printf '\nAppImage: %s\n' "$SALIDA"
