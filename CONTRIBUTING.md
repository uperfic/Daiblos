# Contributing to daiblos

Contributions, bug reports, and rendering fixes are welcome.

## Development Setup

- **OS:** Windows 10 or Windows 11 (x64)
- **Toolchain:** Stable Rust (edition 2024) + MSVC Build Tools
- **Run checks:**

```powershell
cargo xtask ci
```

`cargo xtask ci` runs formatting (`cargo fmt --all -- --check`), strict Clippy (`--workspace --all-targets -- -D warnings`), and the full workspace test suite (`cargo test --workspace`). Pull requests should pass all three checks.

For experimental Linux headless development, see [Linux setup](docs/linux.md).
On Linux, `cargo xtask ci` runs Clippy and tests for the supported packages using the committed lockfile. The Windows-only UI and web crates remain workspace members.

## Branch Strategy

- **`main` is the stable release branch.** It should always build and pass CI. Releases are tagged from `main` (`v*`), which triggers the release workflow. Do not commit feature work directly to `main`; integrate through `develop` instead.
- **`develop` is the integration branch.** Feature, fix, documentation and maintenance branches target `develop`. Once CI is green and a change is ready, it is merged into `develop`.
- **Topic branches are short-lived and focused.** Branch from the latest `develop` and use one prefix per change type:
  - `feature/<topic>` — user-visible features
  - `fix/<topic>` — bug fixes
  - `docs/<topic>` — documentation and README changes
  - `chore/<topic>` — tooling, scripts, packaging and repository maintenance
  - `refactor/<topic>` — internal restructuring without behaviour changes
- **One logical change per branch.** Keep each branch reviewable and rebase or merge the latest `develop` before opening a PR. Delete the branch after it is merged.
- **Releases:** when `develop` is ready, open a PR from `develop` to `main`, then tag the merged commit on `main` with `vX.Y.Z`. If an urgent fix is needed on a release, use a short-lived `hotfix/<topic>` branch from `main` and merge it back into both `main` and `develop`.
- **Coordinate larger changes:** Comment on the relevant issue before starting substantial work so two people do not duplicate effort.
- **Allow maintainer edits:** Keep *"Allow edits by maintainers"* checked on your PR so small merge conflicts can be resolved cleanly.

## Pull Request Workflow

- **Fork and branch:** Fork this repository and open a dedicated topic branch (`feature/...`, `fix/...`, `docs/...`, `chore/...`, or `refactor/...`) from `develop` in your fork rather than committing directly to `main` or `develop`.
- **Stay up to date:** Rebase or merge the latest `develop` and run `cargo xtask ci` before opening or updating a PR.
- **Target branch:** Open pull requests against `develop`. Only release PRs and urgent hotfixes should target `main`.

## Important Rules

- **License (`GPL-3.0-only`):** `daiblos` is licensed under the GNU General Public License v3.0 (`GPL-3.0-only`). By submitting a pull request, you agree that your contributions will be licensed under `GPL-3.0-only`.
- **Clean-room implementations only:** Write implementations independently from format notes and documentation rather than copying third-party code verbatim or disassembling/patching proprietary binaries.
- **No copyrighted assets:** Never commit Wallpaper Engine assets, default shaders, Workshop wallpapers, or proprietary SDK binaries to git. Keep local test fixtures inside gitignored directories.
- **Unsafe & Win32 hygiene:** Every `unsafe` block must include a `// SAFETY:` comment explaining its invariants (enforced by Clippy). Wrap Win32/COM handles in RAII types with `Drop`.
- **Keep PRs focused:** One fix or feature per PR makes review much faster. For visual or UI changes, include a before/after screenshot if possible.
