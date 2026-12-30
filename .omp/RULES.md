# Daiblos 强制规则

- **Git 安全**：禁止把 GitHub token/密码/SSH 私钥/带凭据 URL 写入仓库；`git push` 必须经过用户当次明确同意；不提交本地笔记（`AGENTS.md`/`MEMORY.md`）、fixtures、构建产物。
- **Git 分支**：默认开发分支 `develop`；功能/修复从 `develop` 切主题分支（`feature/*`/`fix/*`/`docs/*`/`chore/*`/`refactor/*`），测试通过后合并 `main`，再同步 `develop`；不要直接改 `main`。
- **构建**：不要在 WSL 执行 `cargo build`；需要构建/发布包时让用户在 Windows 执行 `powershell -ExecutionPolicy Bypass -File .\scripts\build-release.ps1`（可加 `-Tag v0.1.0`；旧 `scripts/build.ps1` 已移除，产物在 `dist/`）。仅用户明确要求 Linux CI/测试检查时才在 WSL 跑 `cargo fmt`/`cargo xtask`。
- **桌面保护**：不要随意在用户桌面运行 worker 或 `daiblos-tools run-*`；不要擅自 taskkill 用户实例。
- **Rust 安全**：`unsafe_op_in_unsafe_fn = "deny"`、Clippy `undocumented_unsafe_blocks = "deny"`；每个 `unsafe` 写 `// SAFETY:`；Win32/COM 句柄 RAII + `Drop`；不破坏 Windows 构建。
- **UI**：主窗口 Apple/macOS dark（`crates/ui/frontend/css/tokens.css`，`#1c1c1f`/glass、`#0a84ff`、SF 字体栈、16px 圆角）；switch 开启态用 `#2563EB`（`--switch-on`）；前端源码只放 `crates/ui/frontend/`。
- **前端资产**：保持 `index.html` 的 `<link>` 级联顺序；新增/重命名前端文件同步 `crates/ui/src/protocol.rs` 的 `UI_TEXT_ASSETS`；CSS 图标用根路径 `url("/icons/...")`。
- **品牌/合规**：品牌元数据集中在 `crates/ui/src/project.rs`；不提交 Wallpaper Engine 资产/专有 SDK/第三方二进制；保留 `LICENSE`/`THIRD_PARTY_NOTICES.txt`。
- **文档/笔记**：用户可见行为变更同步 `docs/PROGRESS.md`、`docs/linux*`，必要时双语 README；改动后同步 `.omp/AGENTS.md`（规则/操作变化）与本地 `MEMORY.md`（环境/状态/经验，不提交）。
