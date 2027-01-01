#!/usr/bin/env bash
# Prepara, compila y ejecuta Retroly en Linux o WSL (X11/XWayland y WSLg).
#
# Uso interactivo:
#   ./scripts/linux.sh
#     Detecta el entorno (WSL o Linux), lo muestra y pregunta la acción:
#     Preparar, Compilar release, Run release, Generar AppImage o Hacer limpieza.
#
# Uso no interactivo:
#   ./scripts/linux.sh [wsl|linux] <acción> [opciones]
#
# Acciones:
#   preparar            comprueba e instala las dependencias del sistema (apt);
#                       en WSL también deja ALSA default → Pulse (audio de WSLg)
#   check               cargo check
#   compilar [--debug]  cargo build --release (o --debug)
#   test                cargo test
#   run [--debug] [-- args]  compila y ejecuta el binario
#   appimage            compila release y genera target/release/retroly.appimage
#                       (scripts/appimage.sh; descarga linuxdeploy/appimagetool)
#   limpiar [rutina|maxima]  limpia target/: rutina (debug, temporales, restos
#                       sueltos, PDB y temporales del AppImage; conserva la
#                       caché release) o maxima (cargo clean: borra todo target/)
#
# Si no se indica entorno se detecta automáticamente (WSL o Linux); `wsl` o
# `linux` lo fuerzan. Si falta la acción, se pregunta.
# `RETROLY_SALTAR_DEPENDENCIAS=1` omite la comprobación de las librerías.
#
# GPUI se compila con el backend X11 (también en XWayland y WSLg), sin
# necesidad de variables de entorno adicionales. El target/ es el del propio
# repositorio (o CARGO_TARGET_DIR si está definido).

set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

PAQUETES_COMPILACION=(
    build-essential
    pkg-config
    libfontconfig1-dev
    libfreetype-dev
    libasound2-dev
    libxkbcommon-dev
    libxkbcommon-x11-dev
)

PAQUETES_X11=(
    libx11-6
    libx11-xcb1
    libxcb1
    libxcb-cursor0
    libxcb-icccm4
    libxcb-image0
    libxcb-keysyms1
    libxcb-randr0
    libxcb-render-util0
    libxcb-shape0
    libxcb-sync1
    libxcb-xfixes0
    libxcb-xinerama0
    libxcb-xkb1
    libxkbcommon-x11-0
    # Selectores de carpeta/archivo y apertura en el gestor de archivos.
    zenity
    xdg-utils
)

# Runtime de audio para rodio/cpal sobre ALSA (en WSLg el default debe llegar
# al servidor Pulse de WSLg; el plugin lo aporta libasound2-plugins).
PAQUETES_AUDIO=(
    libasound2-plugins
    libpulse0
)

MODULOS=(fontconfig freetype2 alsa xkbcommon xkbcommon-x11)

ENTORNO=""
ENTORNO_DETECTADO=0
ACCION=""
LIMPIEZA=""
PERFIL="release"
ARGUMENTOS_BINARIO=()
FALTAN=()
CARGO=""
CARGO_OK=0

uso() {
    awk 'NR == 1 { next } /^#/ { sub(/^# ?/, ""); print; next } { exit }' "${BASH_SOURCE[0]}"
}

error() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

aviso() {
    printf 'aviso: %s\n' "$1" >&2
}

# Calcula DIR_TARGET a partir de CARGO_TARGET_DIR o target/ del repositorio.
fijar_dir_target() {
    if [ -n "${CARGO_TARGET_DIR:-}" ]; then
        case "$CARGO_TARGET_DIR" in
            /*) DIR_TARGET="$CARGO_TARGET_DIR" ;;
            *)  DIR_TARGET="$REPO/$CARGO_TARGET_DIR" ;;
        esac
    else
        DIR_TARGET="$REPO/target"
    fi
}

# Limpieza de rutina: debug, flycheck, restos sueltos en la raíz de target,
# símbolos PDB y temporales del AppImage; conserva la caché release.
limpiar_target() {
    rm -rf "$DIR_TARGET/debug" "$DIR_TARGET/flycheck0" \
        "$REPO/target/appimage/AppDir" "$REPO/target/appimage/io.github.yizjak.Retroly.desktop" \
        "$REPO/target/appimage/retroly.png"
    if [ -d "$DIR_TARGET" ]; then
        find "$DIR_TARGET" -maxdepth 1 -type f \
            ! -name '.rustc_info.json' ! -name 'CACHEDIR.TAG' -delete
    fi
    if [ -d "$DIR_TARGET/release" ]; then
        find "$DIR_TARGET/release" -type f -name '*.pdb' -delete
    fi
}

es_wsl() {
    [ -n "${WSL_DISTRO_NAME:-}" ] || [ -d /mnt/wslg ] ||
        grep -qi microsoft /proc/version 2>/dev/null
}

detectar_entorno() {
    if es_wsl; then
        printf 'wsl'
    else
        printf 'linux'
    fi
}

nombre_entorno() {
    if [ "$ENTORNO" = "wsl" ]; then
        printf 'WSL (WSLg)'
    else
        printf 'Linux (X11/XWayland)'
    fi
}

elegir_accion() {
    local opcion
    while true; do
        printf '\n¿Qué quieres hacer?\n'
        printf '  1) Preparar (dependencias del sistema)\n'
        printf '  2) Compilar release\n'
        printf '  3) Run release\n'
        printf '  4) Generar AppImage\n'
        printf '  5) Hacer limpieza\n'
        printf 'Elige [1-5]: '
        if ! read -r opcion; then
            printf '\nerror: sin entrada para elegir la acción (usa --ayuda).\n' >&2
            exit 2
        fi
        case "${opcion:-}" in
            1) ACCION="preparar"; return 0 ;;
            2) ACCION="compilar"; return 0 ;;
            3) ACCION="run"; return 0 ;;
            4) ACCION="appimage"; return 0 ;;
            5) ACCION="limpiar"; return 0 ;;
            *) printf 'Opción no válida.\n' ;;
        esac
    done
}

elegir_limpieza() {
    local opcion
    while true; do
        printf '\n¿Qué limpieza quieres hacer?\n'
        printf '  1) Rutina (debug, temporales, restos sueltos y PDB; conserva la caché release)\n'
        printf '  2) Máxima (cargo clean: borra todo target/)\n'
        printf 'Elige [1-2]: '
        if ! read -r opcion; then
            printf '\nerror: sin entrada para elegir la limpieza (usa rutina o maxima).\n' >&2
            exit 2
        fi
        case "${opcion:-}" in
            1) LIMPIEZA="rutina"; return 0 ;;
            2) LIMPIEZA="maxima"; return 0 ;;
            *) printf 'Opción no válida.\n' ;;
        esac
    done
}

while [ $# -gt 0 ]; do
    case "$1" in
        wsl|linux)
            [ -z "$ENTORNO" ] || error "entorno duplicado: $1"
            ENTORNO="$1"
            ;;
        preparar|check|compilar|test|run|appimage|limpiar)
            [ -z "$ACCION" ] || error "acción duplicada: $1"
            ACCION="$1"
            ;;
        rutina|maxima)
            [ -z "$LIMPIEZA" ] || error "limpieza duplicada: $1"
            LIMPIEZA="$1"
            ;;
        build)
            [ -z "$ACCION" ] || error "acción duplicada: $1"
            ACCION="compilar"
            ;;
        --debug)
            PERFIL="debug"
            ;;
        --release)
            PERFIL="release"
            ;;
        --ayuda|-h|--help)
            uso
            exit 0
            ;;
        --)
            shift
            ARGUMENTOS_BINARIO=("$@")
            break
            ;;
        *)
            error "argumento desconocido: $1 (usa --ayuda)"
            ;;
    esac
    shift
done

if [ "$ACCION" = "appimage" ]; then
    PERFIL="release"
fi

if [ -z "$ENTORNO" ]; then
    ENTORNO="$(detectar_entorno)"
    ENTORNO_DETECTADO=1
fi

if [ -z "$ACCION" ]; then
    printf 'Retroly — %s\n\n' "$REPO"
    if [ "$ENTORNO_DETECTADO" -eq 1 ]; then
        printf 'Entorno detectado: %s\n\n' "$(nombre_entorno)"
    else
        printf 'Entorno: %s\n\n' "$(nombre_entorno)"
    fi
    elegir_accion
fi

if [ -n "$LIMPIEZA" ] && [ "$ACCION" != "limpiar" ]; then
    error "la limpieza '$LIMPIEZA' solo vale con la acción 'limpiar'"
fi

if [ "$ACCION" = "limpiar" ] && [ -z "$LIMPIEZA" ]; then
    elegir_limpieza
fi

# ---------------------------------------------------------------------------
# Toolchain de Rust
# ---------------------------------------------------------------------------
buscar_cargo() {
    CARGO_OK=0
    if [ -x "$HOME/.cargo/bin/cargo" ]; then
        CARGO="$HOME/.cargo/bin/cargo"
    else
        CARGO="$(command -v cargo || true)"
    fi

    if [ -z "$CARGO" ]; then
        printf 'aviso: no encuentro cargo. Instala rustup: https://rustup.rs\n' >&2
        return 0
    fi

    CARGO_OK=1

    local version mayor resto menor
    version="$("$CARGO" --version | awk '{print $2}')"
    mayor="${version%%.*}"
    resto="${version#*.}"
    menor="${resto%%.*}"
    printf 'cargo: %s (%s)\n' "$CARGO" "$version"

    case "$mayor:$menor" in
        ''|*[!0-9:]*) ;; # versión con sufijo raro: ya fallará cargo al compilar
        *)
            if [ "$mayor" -lt 1 ] || { [ "$mayor" -eq 1 ] && [ "$menor" -lt 97 ]; }; then
                printf 'aviso: cargo %s es antiguo; GPUI 0.3 exige rustc >= 1.97.1\n' "$version" >&2
                printf '       instala/actualiza rustup y comprueba con: rustup show\n' >&2
            fi
            ;;
    esac

    # El cargo de apt suele quedar antes en el PATH y no lee rust-toolchain.toml.
    local en_path
    en_path="$(command -v cargo || true)"
    if [ -n "$en_path" ] && [ "$en_path" != "$CARGO" ]; then
        printf 'aviso: `cargo` resuelve a %s y no al de rustup (%s)\n' "$en_path" "$CARGO" >&2
        printf '       pon `$HOME/.cargo/bin` antes en el PATH.\n' >&2
    fi
}

# ---------------------------------------------------------------------------
# Dependencias del sistema
# ---------------------------------------------------------------------------
comprobar_dependencias() {
    FALTAN=()

    if [ "${RETROLY_SALTAR_DEPENDENCIAS:-0}" = "1" ]; then
        printf 'dependencias: comprobación omitida (RETROLY_SALTAR_DEPENDENCIAS=1)\n'
        return 0
    fi

    if ! command -v pkg-config >/dev/null 2>&1; then
        printf 'aviso: no encuentro pkg-config; faltan las herramientas de compilación.\n' >&2
        FALTAN=("${MODULOS[@]}")
        return 0
    fi

    local modulo
    for modulo in "${MODULOS[@]}"; do
        if ! pkg-config --exists "$modulo" 2>/dev/null; then
            FALTAN+=("$modulo")
        fi
    done

    if [ "${#FALTAN[@]}" -eq 0 ]; then
        printf 'dependencias: todas presentes (%s)\n' "${MODULOS[*]}"
    else
        printf 'dependencias: faltan %s\n' "${FALTAN[*]}" >&2
    fi
}

instalar_dependencias() {
    if ! command -v apt-get >/dev/null 2>&1; then
        error "la preparación automática solo sabe usar apt; instala manualmente las herramientas de compilación (pkg-config, fontconfig, freetype, ALSA, xkbcommon/X11, zenity y xdg-utils)."
    fi

    local sudo_cmd=""
    if [ "$(id -u)" -ne 0 ]; then
        if ! command -v sudo >/dev/null 2>&1; then
            error "necesito sudo (o ejecutar como root) para instalar paquetes."
        fi
        sudo_cmd="sudo"
    fi

    printf 'Instalando: %s %s %s\n' "${PAQUETES_COMPILACION[*]}" "${PAQUETES_X11[*]}" "${PAQUETES_AUDIO[*]}"
    $sudo_cmd apt-get install -y "${PAQUETES_COMPILACION[@]}" "${PAQUETES_X11[@]}" "${PAQUETES_AUDIO[@]}"
}

# Hace que el dispositivo ALSA `default` llegue a Pulse (WSLg), que es lo que
# abren rodio/cpal. Solo en WSL y sin pisar una configuración existente.
configurar_audio_wsl() {
    [ "$ENTORNO" = "wsl" ] || return 0

    local destino="/etc/alsa/conf.d/99-retroly-pulse.conf"
    if [ -f "$destino" ]; then
        return 0
    fi
    if grep -qs "type pulse" /etc/asound.conf "$HOME/.asoundrc" \
        /etc/alsa/conf.d/*.conf 2>/dev/null; then
        return 0
    fi

    local sudo_cmd=""
    if [ "$(id -u)" -ne 0 ]; then
        if ! command -v sudo >/dev/null 2>&1; then
            aviso "no puedo configurar ALSA→Pulse sin sudo; crea $destino a mano."
            return 0
        fi
        sudo_cmd="sudo"
    fi

    local ejemplo="/usr/share/alsa/alsa.conf.d/99-pulseaudio-default.conf.example"
    $sudo_cmd mkdir -p /etc/alsa/conf.d
    if [ -f "$ejemplo" ]; then
        $sudo_cmd cp "$ejemplo" "$destino"
    else
        $sudo_cmd tee "$destino" >/dev/null <<'EOF'
pcm.!default {
    type pulse
}
ctl.!default {
    type pulse
}
EOF
    fi
    printf 'audio WSL: ALSA default → Pulse (%s)\n' "$destino"
}

# ---------------------------------------------------------------------------
# Entorno de ventana (solo informativo: la compilación no lo necesita)
# ---------------------------------------------------------------------------
informar_entorno() {
    printf 'entorno: %s\n' "$ENTORNO"
    printf 'backend: X11\n'

    if [ "$ENTORNO" = "wsl" ]; then
        if [ -d /mnt/wslg ]; then
            printf 'WSLg detectado: X11 sobre XWayland.\n'
        else
            printf 'aviso: no se detecta /mnt/wslg; ¿WSL 2 con WSLg?\n' >&2
        fi
        if [ -z "${XDG_RUNTIME_DIR:-}" ]; then
            printf '  export XDG_RUNTIME_DIR=/mnt/wslg/runtime-dir\n'
        fi
    fi

    if [ -z "${DISPLAY:-}" ]; then
        printf 'aviso: DISPLAY no está definido; para ejecutar necesitas una sesión X11\n' >&2
        printf '       (en Wayland, XWayland) o WSLg.\n' >&2
    fi
}

avisar_drvfs() {
    case "$REPO" in
        /mnt/*)
            aviso "el repositorio está en $REPO (DrvFs); compilar aquí es lento."
            aviso "cópialo a ext4 (p. ej. ~/dev/Retroly) o usa scripts/win.ps1 -Modo wsl."
            ;;
    esac
}

case "$ACCION" in
    preparar)
        buscar_cargo
        comprobar_dependencias
        instalar_dependencias
        configurar_audio_wsl
        comprobar_dependencias
        informar_entorno

        estado=0
        if [ "${#FALTAN[@]}" -ne 0 ] && [ "${RETROLY_SALTAR_DEPENDENCIAS:-0}" != "1" ]; then
            printf '\nFaltan dependencias tras la instalación: %s\n' "${FALTAN[*]}" >&2
            estado=1
        fi
        if [ "$CARGO_OK" -ne 1 ]; then
            printf '\nFalta el toolchain de Rust: https://rustup.rs\n' >&2
            estado=1
        fi
        [ "$estado" -eq 0 ] || exit 1

        printf '\nSistema listo. Compila y ejecuta con:\n'
        printf '  bash scripts/linux.sh %s compilar\n' "$ENTORNO"
        printf '  bash scripts/linux.sh %s run\n' "$ENTORNO"
        ;;

    limpiar)
        [ -f "$REPO/Cargo.toml" ] || error "no encuentro Cargo.toml en $REPO"
        fijar_dir_target
        if [ "$LIMPIEZA" = "maxima" ]; then
            buscar_cargo
            [ "$CARGO_OK" -eq 1 ] || error "no encuentro cargo; instala rustup: https://rustup.rs"
            cd "$REPO"
            printf 'limpieza: máxima (cargo clean)\n'
            "$CARGO" clean
        else
            printf 'limpieza: rutina (%s)\n' "$DIR_TARGET"
            limpiar_target
        fi
        ;;

    check|compilar|test|run|appimage)
        [ -f "$REPO/Cargo.toml" ] || error "no encuentro Cargo.toml en $REPO"

        buscar_cargo
        [ "$CARGO_OK" -eq 1 ] || error "no encuentro cargo; instala rustup: https://rustup.rs"

        if [ "$ENTORNO" = "wsl" ]; then
            avisar_drvfs
        fi

        # Comprobación temprana de las librerías que necesitan GPUI y rodio.
        if [ "${RETROLY_SALTAR_DEPENDENCIAS:-0}" != "1" ] && command -v pkg-config >/dev/null 2>&1; then
            FALTAN=()
            for modulo in "${MODULOS[@]}"; do
                pkg-config --exists "$modulo" 2>/dev/null || FALTAN+=("$modulo")
            done
            if [ "${#FALTAN[@]}" -gt 0 ]; then
                aviso "faltan dependencias del sistema: ${FALTAN[*]}"
                printf '       instálalas con: bash scripts/linux.sh %s preparar\n' "$ENTORNO" >&2
                exit 1
            fi
        fi

        fijar_dir_target
        BINARIO="$DIR_TARGET/$PERFIL/Retroly"

        FLAGS_PERFIL=()
        if [ "$PERFIL" = "release" ]; then
            FLAGS_PERFIL=(--release)
        fi

        cd "$REPO"

        case "$ACCION" in
            check)
                "$CARGO" check "${FLAGS_PERFIL[@]}"
                ;;
            compilar)
                "$CARGO" build "${FLAGS_PERFIL[@]}"
                printf '\nbinario: %s\n' "$BINARIO"
                ;;
            appimage)
                "$CARGO" build --release
                [ -f "$BINARIO" ] || error "no se generó el binario: $BINARIO"
                bash "$REPO/scripts/appimage.sh" "$BINARIO" "$DIR_TARGET/release/retroly.appimage"
                ;;
            test)
                "$CARGO" test "${FLAGS_PERFIL[@]}"
                ;;
            run)
                "$CARGO" build "${FLAGS_PERFIL[@]}"
                [ -f "$BINARIO" ] || error "no se generó el binario: $BINARIO"

                if [ "$ENTORNO" = "wsl" ]; then
                    # WSLg no siempre define XDG_RUNTIME_DIR; MPRIS y PipeWire lo necesitan.
                    if [ -z "${XDG_RUNTIME_DIR:-}" ] && [ -d /mnt/wslg/runtime-dir ]; then
                        export XDG_RUNTIME_DIR=/mnt/wslg/runtime-dir
                    fi

                    # WSLg expone su servidor Pulse en /mnt/wslg/PulseServer.
                    if [ -z "${PULSE_SERVER:-}" ] && [ -S /mnt/wslg/PulseServer ]; then
                        export PULSE_SERVER=unix:/mnt/wslg/PulseServer
                    fi
                    if ! ls /usr/lib/*/alsa-lib/libasound_module_pcm_pulse.so >/dev/null 2>&1; then
                        aviso "falta libasound2-plugins; ejecuta: bash scripts/linux.sh wsl preparar"
                    fi

                    if [ -z "${DISPLAY:-}" ]; then
                        if [ -d /mnt/wslg ]; then
                            aviso "DISPLAY está vacío; actualiza WSLg con 'wsl --update' y reinicia WSL."
                        else
                            error "DISPLAY está vacío; se necesita una sesión X11/XWayland o WSLg."
                        fi
                    fi
                else
                    if [ -z "${DISPLAY:-}" ]; then
                        error "DISPLAY está vacío; se necesita una sesión X11/XWayland."
                    fi
                fi

                exec "$BINARIO" "${ARGUMENTOS_BINARIO[@]}"
                ;;
        esac
        ;;
esac
