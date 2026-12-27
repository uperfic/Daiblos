//! Portable-mode data-directory resolution.
//!
//! When `daiblos.exe` runs from a portable folder (anything outside the standard MSI
//! install roots), settings, caches, logs, WebView data, and libraries stay next to the
//! executable so the whole folder can be moved or copied as one unit.

use std::path::{Path, PathBuf};

/// Returns the portable application data root (the executable's folder) when running
/// outside the standard Windows installer locations. Returns `None` for MSI installs and
/// non-Windows platforms (which keep their XDG/AppData paths).
#[cfg(windows)]
#[must_use]
pub fn app_data_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    portable_root_for_exe_path(
        &exe,
        std::env::var_os("LOCALAPPDATA").as_deref(),
        std::env::var_os("ProgramFiles").as_deref(),
    )
}

/// Always `None` outside Windows; Unix platforms use their XDG directories.
#[cfg(not(windows))]
#[must_use]
pub fn app_data_dir() -> Option<PathBuf> {
    None
}

/// Resolves the portable data root from an executable path and the standard install roots.
#[cfg(windows)]
#[must_use]
pub fn portable_root_for_exe_path(
    exe: &Path,
    local_appdata: Option<&std::ffi::OsStr>,
    program_files: Option<&std::ffi::OsStr>,
) -> Option<PathBuf> {
    let parent = exe.parent()?;
    // Release layouts keep `daiblos-tools.exe` in a `bin\` subfolder while
    // `daiblos.exe` and the portable data files live in the folder above. Dev
    // builds keep both executables in `bin\`, so only step up when the parent
    // folder actually contains the UI executable.
    let mut root = parent.to_path_buf();
    let is_tools_in_bin = parent
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("bin"))
        && exe
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("daiblos-tools.exe"));
    if is_tools_in_bin {
        if let Some(grandparent) = parent.parent() {
            if grandparent.join("daiblos.exe").is_file() {
                root = grandparent.to_path_buf();
            }
        }
    }

    let exe_norm = root
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    let exe_trimmed = exe_norm.trim_end_matches('\\');

    let mut install_roots: Vec<PathBuf> = Vec::new();
    if let Some(la) = local_appdata {
        let base = PathBuf::from(la);
        install_roots.push(base.join("Programs").join("daiblos"));
        install_roots.push(base.join("daiblos"));
    }
    if let Some(pf) = program_files {
        install_roots.push(PathBuf::from(pf).join("daiblos"));
    }

    let is_installed = install_roots.iter().any(|root| {
        let root_norm = root
            .to_string_lossy()
            .replace('/', "\\")
            .to_ascii_lowercase();
        let root_trimmed = root_norm.trim_end_matches('\\');
        exe_trimmed == root_trimmed || exe_trimmed.starts_with(&format!("{root_trimmed}\\"))
    });
    if is_installed {
        return None;
    }
    Some(root)
}

/// Returns `name` directly inside the portable root when portable mode is active.
#[cfg(windows)]
#[must_use]
pub fn data_path(name: &str) -> Option<PathBuf> {
    app_data_dir().map(|root| root.join(name))
}

/// Returns `name` directly inside the portable root when portable mode is active.
#[cfg(not(windows))]
#[must_use]
pub fn data_path(_name: &str) -> Option<PathBuf> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn portable_root_detects_portable_folder() {
        let exe = Path::new(r"D:\Dev\Daiblos\bin\daiblos.exe");
        let la = std::ffi::OsStr::new(r"C:\Users\me\AppData\Local");
        let pf = std::ffi::OsStr::new(r"C:\Program Files");
        assert_eq!(
            portable_root_for_exe_path(exe, Some(la), Some(pf)),
            Some(PathBuf::from(r"D:\Dev\Daiblos\bin"))
        );
    }

    #[test]
    fn portable_root_tools_in_bin_uses_app_root() {
        let base =
            std::env::temp_dir().join(format!("daiblos-portable-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("bin")).expect("create test bin dir");
        std::fs::write(base.join("daiblos.exe"), []).expect("create fake ui exe");
        let exe = base.join("bin").join("daiblos-tools.exe");
        let la = std::ffi::OsStr::new(r"C:\Users\me\AppData\Local");
        let pf = std::ffi::OsStr::new(r"C:\Program Files");
        assert_eq!(
            portable_root_for_exe_path(&exe, Some(la), Some(pf)),
            Some(base.clone())
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn portable_root_keeps_dev_bin_layout() {
        let base =
            std::env::temp_dir().join(format!("daiblos-portable-dev-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("bin")).expect("create test bin dir");
        let exe = base.join("bin").join("daiblos-tools.exe");
        let la = std::ffi::OsStr::new(r"C:\Users\me\AppData\Local");
        let pf = std::ffi::OsStr::new(r"C:\Program Files");
        assert_eq!(
            portable_root_for_exe_path(&exe, Some(la), Some(pf)),
            Some(base.join("bin"))
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn portable_root_excludes_msi_locations() {
        let la = std::ffi::OsStr::new(r"C:\Users\me\AppData\Local");
        let pf = std::ffi::OsStr::new(r"C:\Program Files");
        for exe in [
            r"C:\Users\me\AppData\Local\Programs\daiblos\daiblos.exe",
            r"C:\Users\me\AppData\Local\Programs\daiblos\bin\daiblos-tools.exe",
            r"C:\Users\me\AppData\Local\daiblos\daiblos.exe",
            r"C:\Program Files\daiblos\daiblos.exe",
            r"C:\Program Files\daiblos\bin\daiblos-tools.exe",
        ] {
            assert_eq!(
                portable_root_for_exe_path(Path::new(exe), Some(la), Some(pf)),
                None
            );
        }
    }
}
