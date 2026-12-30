# .omp/AGENTS.md — Daiblos（OMP 项目上下文）

Daiblos 是 Rust workspace 的 Windows 桌面动态壁纸应用（Linux 为实验性 Wayland 支持）。共享事实见 `docs/PROGRESS.md`、`docs/linux.md`、`CONTRIBUTING.md`。硬性规则见 `.omp/RULES.md`。

## 环境与命令
- 当前 WSL2 Debian（用户 `Debian`，systemd=true）；仓库 `/mnt/d/Dev/Daiblos`（Windows `D:\Dev\Daiblos`，9p 慢）。`CARGO_TARGET_DIR=/home/Debian/.cache/daiblos-target`（ext4），不要在 `/mnt/d` 留 `target/`。
- 工具：OMP 内置 `read`/`grep`/`glob`/`bash`/`edit`；bash 内置 `rg`（`/usr/bin/rg`）、`fd`、`jq` 可用；不要混用 Windows PATH 的 grep/find/cargo.exe。当前 WSL PATH 没有 `node`（前端 `node --check` 需先安装 node）。
- Rust stable `~/.cargo/bin`（cargo 1.101.0，含 rustfmt/clippy，仅 Linux target）；`~/.cargo/config` rsproxy 镜像；git 2.47.3；Linux apt 依赖未安装，不要声称跑通 Linux 构建/测试。
- 命令：`cargo xtask fmt-check|clippy|test|ci`（始终 `--locked`，Clippy `-D warnings`，格式 `cargo fmt --all`）；`cargo test --locked -p daiblos-tools --test linux_headless`；前端校验 `node --check crates/ui/frontend/js/*.js` + `jq empty crates/ui/frontend/i18n/{ar,es,ru,tr,zh-CN}.json`（i18n 必须键同步）。
- Linux CI 环境：`unset DISPLAY WAYLAND_DISPLAY`、`RUST_TEST_THREADS=1`（lavapipe 并行偶发 segfault）、`XDG_RUNTIME_DIR=/tmp/daiblos-runtime` (0700)、`VK_DRIVER_FILES=<lavapipe icd>`、`ALSA_CONFIG_PATH` null；真实 GNOME 测试用 `scripts/linux/headless-gnome.sh`；不要随意在用户桌面运行 worker/`daiblos-tools run-*`。
- Windows 构建/发布：由用户在 Windows 执行 `powershell -ExecutionPolicy Bypass -File .\scripts\build-release.ps1`（可加 `-Tag v0.1.0`；`-SkipBuild` 跳过编译），**不要在 WSL 执行 `cargo build`**；脚本需要 WiX Toolset v5（UI/Util 扩展），把 MSI、便携 ZIP 与 `SHA256SUMS.txt` 输出到 `dist\`（`dist\stage` 仅允许 5 个发布文件）。旧 `scripts/build.ps1` 与 `bin\` 产物目录已移除；前端内嵌资源改动也必须重新构建才进 exe。
- Windows 截图/检查：可用 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` 后通过 CDP 检查 DOM；原 pi 的 A-Eyes MCP 未挂载到当前 omp。

## 项目与规范
- Workspace：`crates/ui`（`daiblos-ui`：管理器/托盘/设置/库/IPC）、`crates/tools`（worker/CLI）、`crates/desktop-host`、`crates/render`（`scene_renderer.rs` ~1.8 万行）、`crates/scene`、`crates/pkg`、`crates/script`、`crates/video`、`crates/web`、`crates/audio`、`xtask`；版本 `0.1.0`，`edition 2024`，`resolver 3`，GPL-3.0-only，`--locked`；release `lto="thin"`/`panic="abort"`/`strip="symbols"`。
- 大文件：`crates/render/src/scene_renderer.rs` ~1.8 万行、`crates/ui/src/app.rs` ~4.6k、`crates/ui/frontend/js/app.js` ~5.8k、`crates/ui/frontend/index.html` ~1.8k；CSS 已拆为 `crates/ui/frontend/css/*.css`（最大 ~519 行）；改动前先 `rg` 定位读周边测试。
- 模块边界：`pkg`/`scene` 解析，`render` 渲染，`script` 脚本，`desktop-host` 平台宿主，`tools` CLI，`ui` UI/IPC；不破坏 Windows 构建，平台差异用 `#[cfg]` + target dependencies 隔离。
- Lint：`unsafe_op_in_unsafe_fn = "deny"`、Clippy `undocumented_unsafe_blocks = "deny"`；每个 `unsafe` 写 `// SAFETY:`，Win32/COM 句柄 RAII + `Drop`。尽量不新增/升级 crate；worker 日志用 `tracing`（`DAIBLOS_LOG`/`RUST_LOG`），错误最后一行输出到 stderr。
- 品牌/合规：元数据集中在 `crates/ui/src/project.rs`；`origin = https://github.com/uperfic/Daiblos`（独立仓库）；品牌标识 `Daiblos`/`daiblos-*`/`io.github.uperfic.Daiblos.*`/`daiblos.localhost`/`DAIBLOS_*`；原创图标 `crates/ui/assets/{logo.svg,logo.png,tray.png,app.ico}`；保留 `LICENSE`/`THIRD_PARTY_NOTICES.txt`；不提交 Wallpaper Engine 资产/专有 SDK/第三方二进制；改标识符不要无差别替换 `FRAME_`（Win32/WMF/mpv 常量保持原名）。
- 文档：用户可见行为变更同步 `docs/PROGRESS.md`、`docs/linux*`，必要时双语 `README.md`/`README.zh-CN.md` 与 `CONTRIBUTING.md`；提交聚焦。
- Git 流程：默认开发分支 `develop`，`main` 稳定发布；所有功能/修复在对应主题分支 `feature/*`/`fix/*`/`docs/*`/`chore/*`/`refactor/*` 中完成并测试通过后合并到 `main`，随后同步 `develop`；hotfix 从 `main` 切并回流。
- 本地笔记：`AGENTS.md`/`MEMORY.md` 在 `.gitignore` 中不提交；OMP 项目上下文以 `.omp/AGENTS.md` + 常驻规则 `.omp/RULES.md` 为准，环境/状态/经验记录在根 `MEMORY.md`。每次改动后同步更新规则/操作与 `MEMORY.md`，定期合并压缩，事实以仓库现状为准。

## 当前功能约定
- **无边框 Apple UI**：`crates/ui/frontend/css/` 按 `index.html` 中 `<link>` 顺序加载（`tokens/base/library/inspector/displays-settings/status-network/download-progress/dialogs/youtube-linux/macos-chrome/macos-controls/macos-surfaces/picker`），`#titlebar` 左 `#btn-sidebar-toggle` 与刷新壁纸库图标按钮 `#btn-refresh`、右 28px 圆形窗口按钮（标题栏按钮共用 `.titlebar-icon-btn`）；`aside.sidebar` 含主导航（已安装/发现/收藏夹/网络媒体/本地导入）+ `.sidebar-workspace-tabs`（显示器/设置，刷新已移至标题栏）+ 底部 `.sidebar-toolbar`；已安装页搜索/筛选按钮/排序/密度位于网格上方 `.library-toolbar`；自定义下拉 `.apple-select-menu`；`z-index`：`.we-header(300) > .import-menu(1200) > .content-frame(1)`。
- **配色/开关**：主窗口 **Apple/macOS dark**（`tokens.css` 的 `:root` tokens：`#1c1c1f`/glass、`--accent: #0a84ff`、SF 字体栈、16px 圆角）；UI 开关 `.win-toggle` 开启态使用 `#2563EB`（`--switch-on`），聚焦环同色系。
- **窗口**：启动隐藏，前端语言加载后双 `requestAnimationFrame` 发 `{cmd:"uiReady"}`，Rust `reveal_window()` 显示并有 1.5s 兜底；窗口/WebView/`--mica-base` 背景一致 `#1c1f24`，避免闪烁；初始居中按显示器 workarea。
- **CSS 合并/拆分纪律**：必须保持 `index.html` 中 `<link>` 级联顺序；CSS 内图标使用根路径 `url("/icons/...")`，因样式文件位于 `/css/`；`protocol.rs` 的 `UI_TEXT_ASSETS` 是 URL 路径/内容类型/`include_str!` 的单一清单，新增/重命名前端文件须同步 `index.html` 与清单。缺失 `[hidden]` 规则会被 `display:flex` 覆盖（播放列表 bug 教训）。
- **黄金分割间距**：`crates/ui/frontend/css/tokens.css` 顶部定义 `--sp-3xs..--sp-lg`（3/5/8/13/21/34px，每级约 ×1.618）；设置页/显示器页的卡片、文本行、控件间距统一引用这些 token；`.displays-list` 两列且外缘与上方预览卡片 `.win-card` 最外层边框等宽（不额外内缩）。
- **壁纸恢复**：退出与 `StopWallpaper` 调 `Syncer::restore_original_blocking()`（45s 兜底）；备份副本存于 `static_wallpaper_backup.json` 同目录（配置目录），不再放可清空的 `static-sync`；备份路径缺失时从 Windows 记录的壁纸源（`WallpaperSource`/`WallPaper`/`BackgroundHistoryPath*`，过滤生成帧与临时主题文件）修复，当前桌面已是生成帧时也能恢复；跳过/清理 `static-sync\still_*.png` 等生成帧，恢复失败保留备份。
- **网络媒体**：支持 YouTube/Bilibili（`MediaSource`，`bl-` slug，`Referer: https://www.bilibili.com/`，CDN 白名单含 hdslb/bilivideo/upos-akamai，`--use-extractors youtube,bilibili`）。
- **Portable 模式**：`scripts/build-release.ps1` 打包布局为根目录 `daiblos.exe` + `bin\daiblos-tools.exe`；`crates/scene/src/portable.rs::app_data_dir()` 在 Windows 非 MSI 路径把 logs/downloads/catalog/thumbs/static-sync/wallpaper-cache/webview-*/shader-cache 放应用根目录，`settings.json` 放在应用根目录的 `config/` 下；MSI 安装版默认配置在 `%APPDATA%\daiblos\settings.json`，Linux 默认在 `$XDG_CONFIG_HOME/daiblos/settings.json`，设置向导可选择其他文件夹（默认目录的 `config-path` 指针记录自定义路径，`AppSettings::default_path()` 统一解析）；旧版 `%LOCALAPPDATA%\daiblos\settings.json` 在无自定义指针时自动迁移（发布布局 `bin\daiblos-tools.exe` 会自动上溯到含 `daiblos.exe` 的根，开发布局同在 `bin\` 时保持 `bin\`）；未选择自定义路径时 MSI 与 Linux 使用上述默认路径。配置路径优先级：用户覆盖 > 便携 `<exe dir>\config\settings.json` > 展开后的平台默认；相对/`~` 路径始终展开为绝对路径。
- **硬编码资产**：动态 SVG/CSS data URI/catalog preview 已外置到 `crates/ui/frontend/icons/`（当前 10 个，`protocol.rs` 的 `ICON_ASSETS` + `icons/*` 路由，`Cache-Control: public, max-age=86400`）与 `crates/ui/frontend/catalog/previews/`（6 个内置预览 SVG，`catalog.rs` `include_str!`）；新图标沿用 `.ui-ico`/`.mp-ico` mask 类。
- 已移除：桌面“试用”功能、内置桌面音乐播放器（Music 页面、悬浮播放器、音乐 IPC/settings/翻译/图标）、Music 壁纸/per-wallpaper `own_music`（保留 genre/Steam 标签/场景音频响应）。
- 性能陷阱：`/mnt/d` 上 `target/` 很慢；`.gitignore` 只忽略根 `/target/` 与 `/target_*/`；Linux `xtask` 不覆盖 `cfg(windows)` 代码；ALSA null 不代表物理音频验证。

## 项目状态与发布
- **CI/发布**：用户要求暂只保留 Windows —— `.github/workflows/ci.yml` 仅 `check-and-test`/`windows-release-package`（Linux/Fedora check、linux-package、arch-package 已删）；`release.yml` 仅 `build-windows-release`；Linux 构建脚本仍在 `scripts/linux/` 未删，需要时可恢复。
- **发布流程**：推 `v*` tag 触发 Windows Release，tag 含 `-` 后缀自动为 pre-release，否则为正式发布；手动 `workflow_dispatch` 指定 `version`/`prerelease`/`notes_file`，正式 `v0.1.0` 使用 `docs/releases/v0.1.0.md`；重新发布需把 tag 指向新 `main` commit 后 force push（push 需用户明确同意）。README 记录 libmpv 固定下载 URL/hash 与可选 yt-dlp/FFmpeg 链接；release 打包仅 `daiblos.exe`、`bin/daiblos-tools.exe`、`bin/libmpv-2.dll`、`LICENSE`、`THIRD_PARTY_NOTICES.txt`，拒绝额外文件。
- **当前构建状态**：前端改动已过语法/JSON 校验；Rust 改动由用户在 Windows 构建或 GitHub Actions 验证；`bin/` 已移除，发布产物在 `dist/`（gitignore）。
- **已知观察项**（多为 Windows）：`#156` 雨滴偏淡、`#155` RustyDock freeze、`#110` 休眠恢复消失、`#91` 切视频冻结（`#91` 有诊断修复待验证）。
- **经验**：UI 修改前按 间距→配色→图标→文字→字体→布局→细节→视觉→动效 九项顺序设计；间距优先用 token；窗口背景色/WebView/`--mica-base` 必须一致；静态装饰图标用 mask 类；内部图标走 `include_str!` + 长缓存；`rg`/OMP `glob` 可能忽略 gitignore 项（本地笔记/ fixtures），需要时 `rg --no-ignore`/`glob hidden`。
