<p align="center">
  <img src="recursos/app_icono/1024x1024.png" alt="Retroly icon" width="96" />
</p>

<h1 align="center">Retroly</h1>

<p align="center">
  A clean, fresh and retro-futuristic music player with zero lag, built with Rust & GPUI for Windows and Linux.
</p>

<p align="center">
  <a href="https://github.com/yizjak/retroly/releases/latest"><img src="https://img.shields.io/github/v/release/yizjak/retroly?color=2ea043&label=release" alt="Latest release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-blue.svg" alt="License: AGPL-3.0-only" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20%7C%20Linux-0078D4.svg" alt="Platform: Windows 10/11 and Linux" />
  <img src="https://img.shields.io/badge/rust-edition%202024-orange.svg" alt="Rust Edition 2024" />
  <a href="https://rustyard.store/apps/retroly/"><img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard"></a>
</p>

<p align="center">
  <sub>Want to support the project?</sub>
</p>

<p align="center">
  <a href="https://ko-fi.com/yizjak"><img src="https://img.shields.io/badge/Ko--fi-Donate-FF5E5B?logo=kofi&logoColor=white" alt="Donate on Ko-fi" height="28" /></a>
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9N2KR0XFXBHP"><img src="recursos/windows/badge_microsoft_store.svg" alt="Get it from Microsoft Store" width="200" height="55" /></a>
</p>

<p align="center">
  <img src="msix/capturas_tienda/1.png" alt="Retroly immersive view with the 2.5D cassette" width="900" />
</p>

## Benchmarks

<div align="center">

Indexing 1,007 FLAC songs (23 GB of files, including 369 album covers) on the same machine:

| Player | Time |
|---|---|
| Windows Media Player (no covers) | 16.76 s |
| Retroly (covers included) | 7 s |

**Retroly was 58% faster!**

</div>

## Features

<!-- TODO: UI comparison image (Windows Media Player vs Retroly) -->
<!-- <p align="center"><img src="docs/comparativa.png" alt="UI comparison" width="900" /></p> -->

<p align="center">
  <img src="recursos/gifs/1_intro.gif" alt="Retroly intro" width="360" />
</p>

- Plays **FLAC**, **WAV**, **MP3**, **M4A** and **AAC** from up to three configurable folders.
- **Indexes music in real time**: new, removed or changed files show up without a rescan.
- **Artist → Album → Track** library with covers, technical metadata, search and sorting per category.
- Reorderable queue, persistent **`BUCLE`** (loop) and **`REPETIR`** (repeat), shuffle, **favorites** and **custom playlists** with `.m3u8` import/export.
- **Metadata editor** for title, artist, album, album artist, track number and year.
- Instant startup from the saved collection while changes are scanned in the background.

<p align="center">
  <img src="recursos/gifs/2_interfaz.gif" alt="Retroly interface tour" width="360" />
</p>

- Own visual identity: 8-bit icons, cassette reels and an accent color taken from the cover art.

<p align="center">
  <img src="recursos/gifs/3_casetera.gif" alt="Retroly cassette deck" width="360" />
</p>

- Immersive **"Now Playing"** view with a 2.5D cassette, cassette deck and Material 3 palette extracted from the cover art.
- **Synced lyrics** from LRCLib and embedded lyrics, with karaoke-style highlighting and local cache.

<p align="center">
  <img src="recursos/gifs/4_mini.gif" alt="Retroly mini player" width="360" />
</p>

- **Mini player** window with its own transport and volume, remembering its monitor and position.

<p align="center">
  <img src="recursos/gifs/5_ajustes.gif" alt="Retroly settings" width="360" />
</p>

- **Fully multilingual**: 100% translated into **Spanish, English and Chinese** (`AUTO` follows the system). Want your language in the app? It's open to it — open a PR or request it.
- Light/dark/system theme, native Windows (taskbar, media panel, file associations) and Linux (MPRIS, launcher, file associations) integration.

## Stack

| Area | Technology |
|---|---|
| UI | GPUI 0.3 + gpui-base 1.0 (custom components in `src/comps`) |
| Audio | rodio 0.23 (FLAC, WAV, MP3, MP4/M4A and AAC) |
| Data | lofty, image, walkdir, notify, serde/serde_json |
| Lyrics | ureq (rustls/ring) against LRCLib |
| Color | mcu-dynamiccolor, mcu-hct, mcu-quantize, mcu-scheme, mcu-score (Material 3) |
| Platform | windows (`ITaskbarList3`, SMTC), zbus/MPRIS and x11rb on Linux, raw-window-handle |
| Trash | trash |
| Language | sys-locale + embedded JSON catalogs |
| Packaging | build.rs + winresource (icon/manifest), winapp (MSIX) |
| Runtime | Rust 2024, MSVC toolchain on Windows (`rust-toolchain.toml`) |

The codebase is written in Spanish (variables, comments). If that bothers you, PRs are welcome.

## Download

Latest [Releases](https://github.com/yizjak/retroly/releases/latest):

| Platform | File | Notes |
|---|---|---|
| Windows 10/11 x64 | [retroly.msi](https://github.com/yizjak/retroly/releases/latest/download/retroly.msi) | Per-user installer, no admin (`%LOCALAPPDATA%\Programs\Retroly`). |
| Windows 10/11 x64 | [retroly_portable.exe](https://github.com/yizjak/retroly/releases/latest/download/retroly_portable.exe) | No install; stores your data the same way. |
| Linux x86_64 | [retroly.appimage](https://github.com/yizjak/retroly/releases/latest/download/retroly.appimage) | `chmod +x retroly.appimage` and run it. |
| Checksums | [SHA256SUMS.txt](https://github.com/yizjak/retroly/releases/latest/download/SHA256SUMS.txt) | `sha256sum -c SHA256SUMS.txt` or `certutil -hashfile retroly.msi SHA256`. |

- Binaries are **not signed**: Windows may show the SmartScreen warning ("More info → Run anyway").
- **Linux**: requires X11/XWayland, `libvulkan1` with a Vulkan driver and glibc ≥ 2.35. If FUSE is missing (`libfuse2`/`libfuse2t64`), run `./retroly.appimage --appimage-extract-and-run`.
- The **Microsoft Store** version updates through the Store, not from inside the app.

## Running from source

```bash
cargo run            # dev
cargo run --release  # release
```

- **Windows**: MSVC toolchain from `rust-toolchain.toml` and Visual Studio 2022 Build Tools with the C++ workload. Release builds don't open a console.
- **Linux**: set the system up once with `./scripts/linux.sh` (`Preparar`), use the rustup toolchain (rustc ≥ 1.97.1) and run with `cargo run` or `./scripts/linux.sh` (`Run release`). GPUI uses X11, including on Wayland (XWayland) and WSLg; the script warns if `XDG_RUNTIME_DIR` is missing.

### Linux and WSL

In WSL 2 + Ubuntu, keep the repo on the ext4 filesystem and sync from PowerShell with `.\scripts\win.ps1 -Modo wsl` (`-ModoWsl check` only compiles, `-ModoWsl ninguno` only syncs). `bash scripts/linux.sh` detects the environment (`WSL` or `Linux`) and asks what to do (`Preparar`, `Compilar release`, `Run release`); non-interactively it takes `[wsl|linux]` plus `preparar|check|compilar|test|run`. On WSL, `preparar` also installs WSLg audio (`libasound2-plugins`, `libpulse0`), `run` exports `PULSE_SERVER` if missing, and WSLg needs X11 clients (`xeyes` works as a test). Full environment notes are in [documentado.md](documentado.md) §7.

**Verification status:** Windows is the active development and testing platform. Linux is a first-class platform and its UI and features are being verified on WSL 2 + Ubuntu + WSLg (release build, startup, welcome screen, `zenity` folder picker and fonts done; shell, audio, MPRIS and file associations still in progress). New code that may differ between platforms is marked with `//NoRevisadoLinux` only at that spot.

## Versioning and packaging

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\win.ps1
```

`scripts\win.ps1` asks whether to bump the version, build a local release, package a signed/unsigned MSIX into `target\release\`, sync with WSL or remove the `nul` file. Bumping updates `Cargo.toml`, `Cargo.lock` and the MSIX manifest. Building the MSIX requires [winapp](https://github.com/microsoft/winappcli).

**GitHub releases** (`.github/workflows/release.yml`): pushing a `vX.Y.Z` tag matching `Cargo.toml` builds Windows and Linux and publishes `retroly.msi` (WiX v5 per-user, `scripts\instalador.ps1`, unsigned), `retroly_portable.exe`, `retroly.appimage` and `SHA256SUMS.txt`. The AppImage is built on Ubuntu 22.04 (glibc 2.35) with `scripts/linux.sh linux appimage` and `scripts/appimage.sh` (linuxdeploy + appimagetool).

## License

Retroly is distributed under **AGPL-3.0-only** (see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE)). If you need to embed it in a product that can't comply with AGPLv3, a **commercial license** is available: Yizjak <retroly@yizjak.com>.

Third-party dependency licenses are in [`LICENCIA_TERCEROS.md`](LICENCIA_TERCEROS.md).
