<p align="center">
  <img src="crates/ui/assets/logo.png" alt="Daiblos 图标" width="96" />
</p>

<h1 align="center">Daiblos</h1>

<p align="center">
  <a href="README.md">English</a> · <b>简体中文</b>
</p>

<p align="center">
  <b>用 Rust 编写的本地优先动态壁纸引擎，支持 Windows 与 Linux。</b><br />
  在桌面图标后方播放 Wallpaper Engine 场景、视频、图片、网页、Live2D 模型和应用程序。
</p>

<p align="center">
  <a href="https://github.com/uperfic/Daiblos/releases/latest"><img src="https://img.shields.io/badge/Download%20for%20Windows-2ea043?style=for-the-badge" alt="下载 Windows 版" /></a>
  <a href="#linux"><img src="https://img.shields.io/badge/Get%20it%20for%20Linux%20(experimental)-E95420?style=for-the-badge" alt="获取 Linux 版（实验性）" /></a>
</p>

<p align="center">
  <a href="https://github.com/uperfic/Daiblos/releases/latest"><img src="https://img.shields.io/github/v/release/uperfic/Daiblos?color=2ea043&label=release" alt="最新版本" /></a>
  <a href="https://github.com/uperfic/Daiblos/releases"><img src="https://img.shields.io/github/downloads/uperfic/Daiblos/total?color=2ea043&label=downloads" alt="总下载量" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--only-blue.svg" alt="许可证：GPL-3.0-only" /></a>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20(incl.%2024H2)-0078D4.svg" alt="Windows 10 与 11" />
  <img src="https://img.shields.io/badge/Linux-GNOME%2046%2B%20on%20Wayland-E95420.svg" alt="Linux：Wayland 上的 GNOME 46 或更高版本" />
</p>

<p align="center">
  <a href="#概览">概览</a> ·
  <a href="#起源与独立开发">起源</a> ·
  <a href="#功能">功能</a> ·
  <a href="#下载">下载</a> ·
  <a href="#从源码构建">构建</a> ·
  <a href="#文档">文档</a>
</p>

---

## 概览

Daiblos 是用 Rust 编写的原生桌面动态壁纸管理器。它让动态壁纸固定在桌面图标后方运行，同时保持管理器轻量、不打扰。关闭窗口后会释放整个界面，只保留壁纸和托盘图标。

直接播放你已有的内容：Daiblos 可以从 Steam 读取 Wallpaper Engine 订阅，也支持在没有 Wallpaper Engine 的情况下播放视频、图片、GIF、网页、Live2D 模型、应用程序和网络媒体链接（YouTube 与 Bilibili）。所有内容都在本地运行，无需账号，也不收集遥测数据。

### 核心特点

- **轻量设计。** 管理器是独立进程；当全屏或最大化应用遮挡壁纸、开启省电模式或锁定屏幕时，壁纸会自动暂停。
- **兼容现有壁纸库。** 可直接读取 Steam 创意工坊订阅，也可导入单个文件或文件夹。
- **对硬件友好。** 在双显卡笔记本上，场景和视频默认使用集成显卡，除非你另有设置。
- **跨平台。** Windows 提供完整桌面集成；Linux 通过 GNOME 或 layer-shell（Hyprland）提供实验性 Wayland 支持。
- **开源。** 采用 `GPL-3.0-only` 许可证；无需账号，不收集遥测数据。

## 起源与独立开发

Daiblos 最初基于 [aliumutidiz/frame-rust](https://github.com/aliumutidiz/frame-rust) 的代码库起步，在此感谢上游仓库及 frame-rust contributors 的贡献。Daiblos 现已作为独立项目开发：本项目拥有独立的名称、品牌、图标、构建与发布流程、更新渠道和开发路线，不再定期跟踪或合并原仓库的改动。

Daiblos 与原项目及其作者不存在隶属关系，也未获得其背书。原有贡献声明（包括 frame-rust contributors 的贡献）和第三方声明保留在 [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt) 中，项目继续采用 `GPL-3.0-only` 许可证。

## 功能

### 壁纸类型

| 类型 | 支持内容 |
| --- | --- |
| **场景（2D 与 3D）** | Wallpaper Engine 的 `.pkg`、`.tex` 和 `.mdl` 资源：特效、粒子、木偶变形、3D 模型、SceneScript、声音、音频响应、媒体信息和创意工坊预设 |
| **视频与图片** | `MP4`、`MKV`、`WebM`、`MOV`、`AVI`、`GIF`、`PNG`、`JPG`、`WebP`，支持硬件解码 |
| **网页** | 支持 Wallpaper Engine 网页 API 的 HTML/JS 壁纸：属性、音频频谱、媒体元数据和帧率上限 |
| **Live2D** | Cubism 3、4 和 5（`.model3.json`、`.zip`、`.7z`），支持物理效果、眨眼、待机动作、鼠标追踪和点击区域 |
| **应用程序** | 任意 Windows `.exe`，嵌入桌面图标后方，并随应用一起干净关闭（仅 Windows） |
| **网络媒体** | 通过你自己的 [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) 在线播放或下载 YouTube 与 Bilibili 视频 |

### 桌面与壁纸库

- **显示器：** 每台显示器使用不同壁纸、所有显示器使用相同壁纸，或将一张壁纸拉伸横跨所有显示器（拉伸仅支持 Windows）。
- **播放列表：** 定时轮换，可按显示器单独设置；托盘中提供*下一张壁纸*和*下一个播放列表*。
- **暂停规则：** 全屏、最大化、电池供电、其他应用播放音频，或按应用程序设置。
- **单个壁纸设置：** 对齐方式、速度、翻转、音量和颜色调整。
- **Windows 附加功能：** 同步锁屏和静态壁纸、离开时隐藏桌面图标，以及全局快捷键（`Ctrl+Alt+P` 暂停、`Ctrl+Alt+M` 静音、`Ctrl+Alt+N` 下一张）。
- **发现：** 搜索 Steam 创意工坊（配合 Wallpaper Engine）、Wallhaven、NASA、Wikimedia Commons 和 MotionBGs，并提供前往 Wallsflow 的链接。
- **文件夹浏览与拖放：** 可通过动态预览查看文件夹中的壁纸并添加所需内容，也可以直接把文件拖到窗口中。
- **界面语言：** 英语、土耳其语、西班牙语、阿拉伯语、俄语和简体中文。

## 下载

### Windows

1. 从 [Releases](https://github.com/uperfic/Daiblos/releases/latest) 下载 **`daiblos-*-win64-setup.msi`**（安装程序）或 **`daiblos-*-win64-portable.zip`**（便携版）。
2. 安装或解压后运行 **`daiblos.exe`**。视频播放使用 `libmpv`（LGPL-2.1），已包含在发布包中。

管理器窗口使用 Microsoft Edge WebView2，Windows 11 和当前版本的 Windows 10 已自带该组件。

#### 第三方组件与下载地址

发布包内置 `bin/libmpv-2.dll`（LGPL-2.1-or-later），视频壁纸可直接使用。固定版本的无 GPL 组件构建来自 [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild)：

`https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-19-af46702b05/mpv-dev-lgpl-x86_64-20261219-git-af46702b05.7z`

压缩包 SHA-256：`af91fbd64da407caa519c5df7ac045e7306bba08fe71e839b154d835d08012c3`；`libmpv-2.dll` SHA-256：`cf0c240d16cb0c0761c700e9f1ba0a93f0722b77e2241b6521c1cd625665d069`。上游源码为 [mpv](https://github.com/mpv-player/mpv) 与 [FFmpeg](https://ffmpeg.org/)；完整许可与替换说明见 [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt)。

可选的在线媒体功能使用外部 [yt-dlp](https://github.com/yt-dlp/yt-dlp)（YouTube/Bilibili 必需）和 [FFmpeg](https://ffmpeg.org/)（高质量下载可选），两者均不随包分发。发布包只包含 `daiblos.exe`、`bin/daiblos-tools.exe`、`bin/libmpv-2.dll`、`LICENSE` 与 `THIRD_PARTY_NOTICES.txt`，不包含 `settings.json`、`config-path`、日志、缓存或本机特定文件。

目前构建尚未进行代码签名，SmartScreen 可能会在首次启动前询问，杀毒软件也可能偶尔误报新版本。每个发布文件都由 GitHub Actions 从本仓库构建，你可以使用 [GitHub CLI](https://cli.github.com/) 验证下载文件：

```powershell
gh attestation verify <downloaded-file> --repo uperfic/Daiblos
```

### Linux

Linux 支持仍是实验性的新功能。主要测试环境为 Ubuntu 26.04 + GNOME 50。`.deb` 面向 x86_64、Ubuntu 24.04 或更高版本，以及 Wayland 上的 GNOME 46 或更高版本。

1. 从 [Releases](https://github.com/uperfic/Daiblos/releases/latest) 下载 **`daiblos_*_amd64.deb`**，并在保存该文件的目录中安装：

   ```sh
   sudo apt install ./daiblos_*_amd64.deb
   ```

2. 注销并重新登录，让 GNOME 找到软件包附带的 Shell 扩展。该扩展负责让壁纸保持在桌面窗口后方。
3. 打开 **daiblos**，并在扩展提示中点击 **启用**。

**Arch Linux：** 从同一个 [release](https://github.com/uperfic/Daiblos/releases) 页面下载 `daiblos-git-*-x86_64.pkg.tar.zst` 和 `SHA256SUMS-arch.txt` 到一个空文件夹，然后运行：

```sh
sha256sum -c SHA256SUMS-arch.txt && sudo pacman -U ./daiblos-git-*-x86_64.pkg.tar.zst
```

如果某个版本未包含 Arch 软件包，请使用 [PKGBUILD](scripts/linux/packaging/arch/README.md) 自行构建。该软件包尚未发布到 AUR。Hyprland 支持仍为实验性功能，且无需扩展；此外还提供了 AppImage 构建脚本。

Linux 目前尚未支持：应用程序壁纸、跨显示器拉伸同一张壁纸、同步锁屏和静态壁纸、隐藏桌面图标以及自动更新。壁纸内的点击操作在 Hyprland 上可用，但在 GNOME 上不可用；全局快捷键需要 GNOME 48 或更高版本。其余内容请参阅 [Linux 用户指南](docs/linux/USER_GUIDE.md) 和 [故障排查页面](docs/linux/TROUBLESHOOTING.md)。

### 需要 Wallpaper Engine 吗？

| 想要播放的内容 | 需要在 Steam 上安装 Wallpaper Engine 吗？ |
| --- | --- |
| 视频、图片、GIF、网页、Live2D、应用程序，以及发现中的免费来源 | **不需要** |
| 网络媒体（YouTube、Bilibili） | **不需要**，但需要 `yt-dlp`（`winget install yt-dlp.yt-dlp` 或 `sudo apt install yt-dlp`）；下载高清视频时可选安装 `ffmpeg` |
| Wallpaper Engine 场景和 Steam 创意工坊 | **需要**：内置着色器和你的订阅内容会从本地安装中读取 |

## 性能

### Windows

在 Windows 11（Ryzen 9 8945H、Radeon 780M、RTX 4070 空闲）、1920×1080、30 FPS 下使用早期 2.x 版本测得。

<details>
<summary>基准数据与复现命令</summary>

| 场景（Steam 创意工坊） | 工作集 | 私有提交内存 | 冷启动加载 |
| --- | ---: | ---: | ---: |
| In The Early Morning Forest (`1959836574`，11 个粒子系统) | 18.3 MB | 145.2 MB | 261 ms |
| Cat with Headphones on Roof (`3477054430`，4× 3D 模型) | 31.4 MB | 169.8 MB | 314 ms |
| LoFi/Chill, Cozy Dreams (`2447397404`，27 个特效、时钟、音乐) | 36.7 MB | 242.0 MB | 353 ms |
| Stray Feline (`3085606089`，9 个特效、21 骨骼木偶、音频) | 44.9 MB | 226.0 MB | 527 ms |
| *Wallpaper Engine `wallpaper64.exe`，同一台机器，Stray Feline* | *202.3 MB* | *308.6 MB* | |

| 条件 | 测量结果 |
| --- | --- |
| 关闭到托盘 | 管理器工作集 10.7 MB，私有内存 2.0 MB |
| 全屏或最大化应用 | GPU 占用 0% |
| 混合显卡笔记本上的独立显卡 | 占用 0% |
| 30 FPS 网页壁纸 | 相比不限帧率，WebView2 降低 70%，DWM GPU 时间降低 77% |

```powershell
cargo build --release -p daiblos-ui -p daiblos-tools
.\target\release\daiblos-tools.exe render-scene "<workshop-dir>\3085606089" --out bench.png --size 1920x1080 --time 1.0
.\target\release\daiblos-tools.exe run-wallpaper 3085606089 --fps 30 --no-pause --no-tray --seconds 10
```

</details>

### Linux

使用 3.0.0 版 `.deb`，在 Ubuntu 26.04 + GNOME 50（i7-12650H、Intel UHD 核显、未使用 RTX 3050 Ti）以及一块虚拟 1920×1080 显示器、30 FPS 下测得。

<details>
<summary>基准数据</summary>

| 壁纸 | 内存 | 显存 | CPU（单核） | GPU：3D | GPU：视频 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1080p 视频（H.264） | 78 MB | 93 MB | 3% | 4% | 8% |
| 4K 视频（H.264） | 101 MB | 232 MB | 4% | 11% | 22% |
| 图片（1080p） | 74 MB | 96 MB | 低于 1% | 0% | 0% |
| GIF（480×270） | 71 MB | 59 MB | 2% | 1% | 0% |
| 小型场景（3 个图层，1 个粒子系统） | 41 MB | 64 MB | 2% | 1% | 0% |
| 网页（简单 Canvas 动画） | 158 MB | 153 MB | 6% | 4% | 0% |
| *管理器关闭到托盘* | *18 MB* | *0 MB* | *0%* | *0%* | *0%* |
| *管理器窗口打开，库为空* | *223 MB* | *169 MB* | *低于 1%* | *0%* | *0%* |

- **内存** 为比例集大小（PSS）：私有内存加上应分摊的共享库内存，并对所有进程求和。**显存** 是额外计算的；集成显卡的显存来自普通内存。
- 管理器是独立进程，因此需要将其占用与壁纸进程的占用相加。
- 这些数据不能与 Windows 数据直接比较：机器、壁纸和内存统计方式均不同。Linux 上尚未测量 Steam 创意工坊场景。

</details>

## 已知限制

- **场景还原度：** 并非所有场景都显示得与 Wallpaper Engine 完全一致。部分特效、自定义着色器和光照情况存在差异；3D 阴影和环境光遮蔽为简化实现。
- **Live2D：** 仅支持 Cubism 3 至 5 模型。
- **Linux：** 部分 Windows 专属桌面集成不可用；请参阅 [Linux](#linux) 和[已知限制](docs/linux/GNOME.md)。
- **打包：** Windows 构建尚未签名；Linux 软件包仍为实验性。

如果某个壁纸显示异常？请带上创意工坊 ID 和截图 [提交 issue](https://github.com/uperfic/Daiblos/issues)。

## 从源码构建

### Windows

需要 Windows 10 或 11、稳定版 Rust（edition 2024）以及 MSVC 构建工具。

```powershell
dotnet tool install --global wix --version 5.0.2
wix extension add -g WixToolset.UI.wixext/5.0.2
wix extension add -g WixToolset.Util.wixext/5.0.2
.\scripts\build-release.ps1 -Tag v0.1.0
```

`scripts/build-release.ps1` 会以 release 模式构建 `daiblos-ui` 与 `daiblos-tools`，准备运行所需的 `libmpv-2.dll`，并仅暂存 `daiblos.exe`、`bin/daiblos-tools.exe`、`bin/libmpv-2.dll`、`LICENSE` 和 `THIRD_PARTY_NOTICES.txt`。脚本需要 WiX Toolset v5 及 UI/Util 扩展，最终在 `dist/` 生成 MSI、便携 ZIP 与 `SHA256SUMS.txt`。

> 仓库不包含第三方程序、库或二进制资源（例如 `libmpv-2.dll`）。`scripts/build-release.ps1` 会在构建时从 [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild) 的 `https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-19-af46702b05/mpv-dev-lgpl-x86_64-20261219-git-af46702b05.7z` 下载固定版本的 LGPL-2.1 构建并校验 SHA-256，缓存到本地 `third_party/mpv/`（不提交）；Linux 请通过发行版包管理器安装 `libmpv2`。

### Linux

需要稳定版 Rust（以下为 Ubuntu 所需软件包；Arch 及其他系统请参阅 [Linux 构建说明](docs/linux.md)）。

```sh
sudo apt install build-essential pkg-config libasound2-dev libwayland-dev libwebkit2gtk-4.1-dev libgtk-3-dev libmpv2
scripts/linux/packaging/build-deb.sh   # dist/daiblos_<version>_amd64.deb
```

运行格式检查、严格 Clippy 与测试：

```sh
cargo xtask ci
```

<details>
<summary>命令行工具与项目结构</summary>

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
├── desktop-host/  桌面图标后方的窗口、显示器、暂停规则、托盘
├── pkg/           净室实现的 .pkg、.tex 与 .mdl 解析器
├── scene/         project.json 与 scene.json、Steam 库、设置
├── render/        wgpu 渲染器、GLSL 转 WGSL、粒子、木偶、3D、Live2D
├── script/        SceneScript（QuickJS）
├── audio/         音频频谱、媒体会话、场景声音
├── video/         libmpv 播放
├── web/           WebView2 与 WebKitGTK 宿主、Wallpaper Engine 网页 API
├── ui/            桌面应用
└── tools/         壁纸 worker 与命令行工具
linux/             GNOME Shell 扩展、打包和测试脚本
```

</details>

## 文档

- **用户与平台指南：** [Linux 用户指南](docs/linux/USER_GUIDE.md)、[Linux 壁纸制作](docs/linux/MAKE_WALLPAPERS.md)、[故障排查](docs/linux/TROUBLESHOOTING.md)、[GNOME 细节与限制](docs/linux/GNOME.md)
- **开发：** [贡献指南](CONTRIBUTING.md)、[安全策略](SECURITY.md)、[Linux 构建说明](docs/linux.md)、[进展记录](docs/PROGRESS.md)
- **格式与研究：** [格式笔记](docs/formats/README.md)、[研究笔记](docs/research/)
- **第三方声明：** [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt)

## 许可证与免责声明

- 按 [GNU 通用公共许可证 v3.0（`GPL-3.0-only`）](LICENSE) 授权。上游 [aliumutidiz/frame-rust](https://github.com/aliumutidiz/frame-rust) 与 frame-rust contributors 的致谢、第三方及先前贡献者声明保留在 [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt) 中。
- 文件解析器和着色器转换均依据独立的[格式笔记](docs/formats/)从零编写。不捆绑 Wallpaper Engine 的素材或着色器，也不包含 Live2D Cubism SDK 的二进制文件。
- `daiblos` 是独立项目，与 Wallpaper Engine、Steam、Valve 或 Live2D Inc. 没有关联，也未获得其认可。
