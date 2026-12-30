<p align="center">
  <img src="crates/ui/assets/logo.png" alt="Daiblos logo" width="96" />
</p>

<h1 align="center">Daiblos</h1>

<p align="center">
  <b>English</b> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b>A local-first live wallpaper engine for Windows and Linux, written in Rust.</b><br />
  Play Wallpaper Engine scenes, videos, pictures, web pages, Live2D models and applications behind your desktop icons.
</p>

<p align="center">
  <a href="https://github.com/uperfic/Daiblos/releases/latest"><img src="https://img.shields.io/badge/Download%20for%20Windows-2ea043?style=for-the-badge" alt="Download for Windows" /></a>
  <a href="#linux"><img src="https://img.shields.io/badge/Get%20it%20for%20Linux%20(experimental)-E95420?style=for-the-badge" alt="Get it for Linux (experimental)" /></a>
</p>

<p align="center">
  <a href="https://github.com/uperfic/Daiblos/releases/latest"><img src="https://img.shields.io/github/v/release/uperfic/Daiblos?color=2ea043&label=release" alt="Latest release" /></a>
  <a href="https://github.com/uperfic/Daiblos/releases"><img src="https://img.shields.io/github/downloads/uperfic/Daiblos/total?color=2ea043&label=downloads" alt="Total downloads" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--only-blue.svg" alt="License: GPL-3.0-only" /></a>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20(incl.%2024H2)-0078D4.svg" alt="Windows 10 and 11" />
  <img src="https://img.shields.io/badge/Linux-GNOME%2046%2B%20on%20Wayland-E95420.svg" alt="Linux with GNOME 46 or newer on Wayland" />
</p>

<p align="center">
  <a href="#overview">Overview</a> ·
  <a href="#origin-and-independent-development">Origin</a> ·
  <a href="#features">Features</a> ·
  <a href="#download">Download</a> ·
  <a href="#build-from-source">Build</a> ·
  <a href="#documentation">Docs</a>
</p>

---

## Overview

Daiblos is a native desktop wallpaper manager built with Rust. It keeps live wallpapers behind desktop icons while the manager stays small and out of the way. Close the window and the interface is released; only the wallpaper and tray icon remain.

Play what you already have: Daiblos reads your Wallpaper Engine subscriptions from Steam, and works without Wallpaper Engine for videos, pictures, GIFs, web pages, Live2D models, applications and online media links (YouTube and Bilibili). Everything runs locally, with no account and no telemetry.

### Highlights

- **Lightweight by design.** The manager is a separate process, and wallpapers pause automatically when covered by a fullscreen or maximized app, on battery saver, or on the lock screen.
- **Works with your library.** Reads Steam Workshop subscriptions directly, or imports individual files and folders.
- **Hardware friendly.** On dual-GPU laptops, scenes and videos use the integrated GPU unless you choose otherwise.
- **Cross-platform.** Full desktop integration on Windows; experimental Wayland support on Linux via GNOME or layer-shell (Hyprland).
- **Open source.** Licensed under `GPL-3.0-only`; no account, no telemetry.

## Origin and independent development

Daiblos started from the codebase of [aliumutidiz/frame-rust](https://github.com/aliumutidiz/frame-rust). We thank the upstream repository and the frame-rust contributors for their work. Daiblos is now developed independently: the project maintains its own name, branding, icons, build and release pipeline, update channel and development roadmap, and does not regularly track or merge changes from the original repository.

Daiblos is not affiliated with or endorsed by the original project or its author. Prior contributions, including those from frame-rust contributors, and third-party notices are preserved in [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt), and the project remains licensed under `GPL-3.0-only`.

## Features

### Wallpaper types

| Type | What works |
| --- | --- |
| **Scene (2D and 3D)** | Wallpaper Engine `.pkg`, `.tex` and `.mdl` assets: effects, particles, puppet warp, 3D models, SceneScript, sound, audio reactivity, media info and Workshop presets |
| **Video and pictures** | `MP4`, `MKV`, `WebM`, `MOV`, `AVI`, `GIF`, `PNG`, `JPG`, `WebP`, with hardware decoding |
| **Web** | HTML/JS wallpapers with Wallpaper Engine's web API: properties, audio spectrum, media metadata and FPS cap |
| **Live2D** | Cubism 3, 4 and 5 (`.model3.json`, `.zip`, `.7z`) with physics, blinking, idle motions, cursor tracking and hit areas |
| **Application** | Any Windows `.exe`, embedded behind desktop icons and closed cleanly with the app (Windows only) |
| **Online media** | Stream or download YouTube and Bilibili videos through your own [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) |

### Desktop and library

- **Displays:** give each display its own wallpaper, use the same wallpaper everywhere, or stretch one wallpaper across displays (spanning is Windows only).
- **Playlists:** timed rotation, optionally per display, with *Next Wallpaper* and *Next Playlist* in the tray.
- **Pause rules:** fullscreen, maximized, battery, other audio playing, or per application.
- **Per-wallpaper settings:** alignment, speed, flip, volume and colour adjustments.
- **Windows extras:** matching lock screen and static wallpaper, hide desktop icons while away, and global hotkeys (`Ctrl+Alt+P` pause, `Ctrl+Alt+M` mute, `Ctrl+Alt+N` next).
- **Discover:** search Steam Workshop (with Wallpaper Engine), Wallhaven, NASA, Wikimedia Commons and MotionBGs, with links to Wallsflow.
- **Folder browsing and drag-and-drop:** preview wallpapers in a folder before adding them, or drag files onto the window.
- **Localized UI:** English, Turkish, Spanish, Arabic, Russian and Simplified Chinese.

## Download

### Windows

1. Download **`daiblos-*-win64-setup.msi`** (installer) or **`daiblos-*-win64-portable.zip`** from [Releases](https://github.com/uperfic/Daiblos/releases/latest).
2. Install or extract it, then run **`daiblos.exe`**. Video playback uses `libmpv` (LGPL-2.1), included in the release packages.

The manager window uses Microsoft Edge WebView2, which ships with Windows 11 and current Windows 10.

#### Third-party components and download sources

Release packages bundle `bin/libmpv-2.dll` (LGPL-2.1-or-later) so video wallpapers work out of the box. The pinned LGPL-only Windows build comes from [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild):

`https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-19-af46702b05/mpv-dev-lgpl-x86_64-20261219-git-af46702b05.7z`

Archive SHA-256: `af91fbd64da407caa519c5df7ac045e7306bba08fe71e839b154d835d08012c3`; `libmpv-2.dll` SHA-256: `cf0c240d16cb0c0761c700e9f1ba0a93f0722b77e2241b6521c1cd625665d069`. Upstream sources are [mpv](https://github.com/mpv-player/mpv) and [FFmpeg](https://ffmpeg.org/); the full license and replacement notice is in [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt).

The optional online-media features use external [yt-dlp](https://github.com/yt-dlp/yt-dlp) (required for YouTube/Bilibili) and [FFmpeg](https://ffmpeg.org/) (optional for high-quality downloads); neither is bundled. Release packages contain only `daiblos.exe`, `bin/daiblos-tools.exe`, `bin/libmpv-2.dll`, `LICENSE` and `THIRD_PARTY_NOTICES.txt` — no `settings.json`, `config-path`, logs, caches or machine-specific files.

Builds are not code signed yet. SmartScreen may ask before the first launch, and antivirus tools may occasionally flag a new release. Every release asset is built by GitHub Actions from this repository; verify a download with the [GitHub CLI](https://cli.github.com/):

```powershell
gh attestation verify <downloaded-file> --repo uperfic/Daiblos
```

### Linux

Linux support is new and experimental. The primary tested setup is Ubuntu 26.04 with GNOME 50. The `.deb` targets x86_64, Ubuntu 24.04 or newer, and GNOME 46 or newer on Wayland.

1. Download **`daiblos_*_amd64.deb`** from [Releases](https://github.com/uperfic/Daiblos/releases/latest), then install it from the folder where you saved it:

   ```sh
   sudo apt install ./daiblos_*_amd64.deb
   ```

2. Log out and back in so GNOME finds the included Shell extension, which keeps wallpaper windows behind your desktop windows.
3. Open **daiblos** and press **Enable** in the extension notice.

**Arch Linux:** download `daiblos-git-*-x86_64.pkg.tar.zst` and `SHA256SUMS-arch.txt` from the same [release](https://github.com/uperfic/Daiblos/releases) into an empty folder, then run:

```sh
sha256sum -c SHA256SUMS-arch.txt && sudo pacman -U ./daiblos-git-*-x86_64.pkg.tar.zst
```

If a release does not include an Arch package, build it from the [PKGBUILD](scripts/linux/packaging/arch/README.md). It is not published on the AUR yet. Hyprland support is experimental and needs no extension; an AppImage build script is also available.

Not supported on Linux yet: application wallpapers, one wallpaper stretched across displays, matching lock screen/static wallpaper, hiding desktop icons, and automatic updates. Clicks inside wallpapers work on Hyprland but not on GNOME; global hotkeys need GNOME 48 or newer. See the [Linux user guide](docs/linux/USER_GUIDE.md) and [troubleshooting page](docs/linux/TROUBLESHOOTING.md) for details.

### Do I need Wallpaper Engine?

| What you want to play | Requires Wallpaper Engine on Steam? |
| --- | --- |
| Video, picture, GIF, web, Live2D, applications, and free Discover sources | **No** |
| Online media (YouTube, Bilibili) | **No**, but requires `yt-dlp` (`winget install yt-dlp.yt-dlp` or `sudo apt install yt-dlp`); `ffmpeg` is optional for HD downloads |
| Wallpaper Engine scenes and Steam Workshop items | **Yes**: stock shaders and your subscriptions are read from your own installation |

## Performance

### Windows

Measured on Windows 11 (Ryzen 9 8945H, Radeon 780M, RTX 4070 idle), 1920×1080 at 30 FPS, on an earlier 2.x build.

<details>
<summary>Benchmark details and reproduction commands</summary>

| Scene (Steam Workshop) | Working set | Private commit | Cold load |
| --- | ---: | ---: | ---: |
| In The Early Morning Forest (`1959836574`, 11 particle systems) | 18.3 MB | 145.2 MB | 261 ms |
| Cat with Headphones on Roof (`3477054430`, 4× 3D models) | 31.4 MB | 169.8 MB | 314 ms |
| LoFi/Chill, Cozy Dreams (`2447397404`, 27 effects, clock, music) | 36.7 MB | 242.0 MB | 353 ms |
| Stray Feline (`3085606089`, 9 effects, 21-bone puppet, audio) | 44.9 MB | 226.0 MB | 527 ms |
| *Wallpaper Engine `wallpaper64.exe`, same machine, Stray Feline* | *202.3 MB* | *308.6 MB* | |

| Condition | Measured |
| --- | --- |
| Closed to tray | 10.7 MB working set, 2.0 MB private for the manager |
| Fullscreen or maximized app | 0% GPU |
| Discrete GPU on a hybrid laptop | 0% |
| Web wallpaper at 30 FPS | 70% less WebView2 and 77% less DWM GPU time than uncapped |

```powershell
cargo build --release -p daiblos-ui -p daiblos-tools
.\target\release\daiblos-tools.exe render-scene "<workshop-dir>\3085606089" --out bench.png --size 1920x1080 --time 1.0
.\target\release\daiblos-tools.exe run-wallpaper 3085606089 --fps 30 --no-pause --no-tray --seconds 10
```

</details>

### Linux

Measured with the 3.0.0 `.deb` on Ubuntu 26.04 with GNOME 50 (i7-12650H, Intel UHD graphics, RTX 3050 Ti unused), on one virtual 1920×1080 display at 30 FPS.

<details>
<summary>Benchmark details</summary>

| Wallpaper | Memory | Graphics memory | CPU (one core) | GPU: 3D | GPU: video |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1080p video (H.264) | 78 MB | 93 MB | 3% | 4% | 8% |
| 4K video (H.264) | 101 MB | 232 MB | 4% | 11% | 22% |
| Picture (1080p) | 74 MB | 96 MB | under 1% | 0% | 0% |
| GIF (480×270) | 71 MB | 59 MB | 2% | 1% | 0% |
| Small scene (3 layers, 1 particle system) | 41 MB | 64 MB | 2% | 1% | 0% |
| Web page (simple canvas animation) | 158 MB | 153 MB | 6% | 4% | 0% |
| *Manager closed to tray* | *18 MB* | *0 MB* | *0%* | *0%* | *0%* |
| *Manager window open, empty library* | *223 MB* | *169 MB* | *under 1%* | *0%* | *0%* |

- **Memory** is proportional set size (PSS): private memory plus a fair share of shared libraries, summed over all processes. **Graphics memory** comes on top; integrated graphics take it from normal RAM.
- The manager is a separate process, so add its row to the wallpaper's.
- These figures are not comparable with the Windows ones: machine, wallpapers and memory accounting all differ. Steam Workshop scenes have not been measured on Linux.

</details>

## Known limitations

- **Scene fidelity:** not every scene looks exactly as it does in Wallpaper Engine. Some effects, custom shaders and lighting cases differ; 3D shadows and ambient occlusion are simplified.
- **Live2D:** supports Cubism 3 to 5 models only.
- **Linux:** several Windows-only desktop integrations are unavailable; see [Linux](#linux) and the [known limits](docs/linux/GNOME.md).
- **Packaging:** Windows builds are unsigned; Linux packages are experimental.

Found a wallpaper that looks wrong? [Open an issue](https://github.com/uperfic/Daiblos/issues) with its Workshop ID and a screenshot.

## Build from source

### Windows

Requirements: Windows 10 or 11, stable Rust (edition 2024) and the MSVC build tools.

```powershell
dotnet tool install --global wix --version 5.0.2
wix extension add -g WixToolset.UI.wixext/5.0.2
wix extension add -g WixToolset.Util.wixext/5.0.2
.\scripts\build-release.ps1 -Tag v0.1.0
```

`scripts/build-release.ps1` builds `daiblos-ui` and `daiblos-tools` in release mode, prepares the required `libmpv-2.dll`, and stages only `daiblos.exe`, `bin/daiblos-tools.exe`, `bin/libmpv-2.dll`, `LICENSE` and `THIRD_PARTY_NOTICES.txt`. It requires WiX Toolset v5 with the UI and Util extensions and writes the MSI, portable ZIP and `SHA256SUMS.txt` into `dist/`.

> The repository does not include third-party programs, libraries or binary resources such as `libmpv-2.dll`. `scripts/build-release.ps1` downloads a pinned LGPL-2.1 build from [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild) at `https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-19-af46702b05/mpv-dev-lgpl-x86_64-20261219-git-af46702b05.7z`, verifies its SHA-256 hash, and caches it in `third_party/mpv/` (not committed). On Linux, install `libmpv2` through your package manager.

### Linux

Requirements: stable Rust (Ubuntu packages below; see the [Linux build instructions](docs/linux.md) for Arch and other systems).

```sh
sudo apt install build-essential pkg-config libasound2-dev libwayland-dev libwebkit2gtk-4.1-dev libgtk-3-dev libmpv2
scripts/linux/packaging/build-deb.sh   # dist/daiblos_<version>_amd64.deb
```

Run formatting, strict Clippy and tests with:

```sh
cargo xtask ci
```

<details>
<summary>Command-line tools and project layout</summary>

```powershell
.\target\release\daiblos-tools.exe list-library
.\target\release\daiblos-tools.exe run-wallpaper 3085606089 --fps 30 --save
.\target\release\daiblos-tools.exe render-scene <scene-dir> --out frame.png --size 1920x1080
.\target\release\daiblos-tools.exe compare reference.png frame.png --diff-out diff.png
.\target\release\daiblos-tools.exe pkg-extract scene.pkg out_dir
.\target\release\daiblos-tools.exe tex-to-png material.tex out_dir
cargo xtask ci
```

```text
crates/
├── desktop-host/  windows behind desktop icons, monitors, pause rules, tray
├── pkg/           clean-room .pkg, .tex and .mdl parsers
├── scene/         project.json and scene.json, Steam library, settings
├── render/        wgpu renderer, GLSL to WGSL, particles, puppets, 3D, Live2D
├── script/        SceneScript (QuickJS)
├── audio/         audio spectrum, media sessions, scene sound
├── video/         libmpv playback
├── web/           WebView2 and WebKitGTK hosts, Wallpaper Engine web API
├── ui/            desktop app
└── tools/         wallpaper worker and command-line tools
linux/             GNOME Shell extension, packaging and test scripts
```

</details>

## Documentation

- **User and platform guides:** [Linux user guide](docs/linux/USER_GUIDE.md), [making wallpapers on Linux](docs/linux/MAKE_WALLPAPERS.md), [troubleshooting](docs/linux/TROUBLESHOOTING.md), [GNOME details and limits](docs/linux/GNOME.md)
- **Development:** [contributing](CONTRIBUTING.md), [security policy](SECURITY.md), [Linux build notes](docs/linux.md), [progress log](docs/PROGRESS.md)
- **Formats and research:** [format notes](docs/formats/README.md), [research notes](docs/research/)
- **Third-party notices:** [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt)

## License and disclaimer

- Licensed under the [GNU General Public License v3.0 (`GPL-3.0-only`)](LICENSE). Credit to the upstream [aliumutidiz/frame-rust](https://github.com/aliumutidiz/frame-rust) and frame-rust contributors, along with third-party and prior-contribution notices, is kept in [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt).
- File parsers and shader translation are written from scratch from independent [format notes](docs/formats/). No Wallpaper Engine assets or shaders and no Live2D Cubism SDK binaries are bundled.
- `daiblos` is an independent project, not affiliated with or endorsed by Wallpaper Engine, Steam, Valve or Live2D Inc.
