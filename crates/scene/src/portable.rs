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
    let exe_norm = parent.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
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
        let root_norm = root.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
        let root_trimmed = root_norm.trim_end_matches('\\');
        exe_trimmed == root_trimmed || exe_trimmed.starts_with(&format!("{root_trimmed}\\"))
    });
    if is_installed {
        return None;
    }
    Some(parent.to_path_buf())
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
    fn portable_root_excludes_msi_locations() {
        let la = std::ffi::OsStr::new(r"C:\Users\me\AppData\Local");
        let pf = std::ffi::OsStr::new(r"C:\Program Files");
        for exe in [
            r"C:\Users\me\AppData\Local\Programs\daiblos\daiblos.exe",
            r"C:\Users\me\AppData\Local\daiblos\daiblos.exe",
            r"C:\Program Files\daiblos\daiblos.exe",
        ] {
            assert_eq!(
                portable_root_for_exe_path(Path::new(exe), Some(la), Some(pf)),
                None
            );
        }
    }
}
