//! Desktop GUI application (`daiblos-ui`) built on a native Win32 window + on-demand
//! WebView2 (`wry`), Wallpaper Engine–inspired library browser, dynamic `project.json`
//! property inspector, multi-monitor display map, system tray integration, and an
//! isolated background wallpaper worker supervisor.

#[cfg(any(windows, target_os = "linux"))]
pub mod app;
pub mod archive;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/autostart.rs")]
pub mod autostart;
#[cfg(any(windows, target_os = "linux"))]
pub mod browse;
pub mod catalog;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/hotkeys.rs")]
pub mod hotkeys;
pub mod i18n;
#[cfg(windows)]
mod icons;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/instance.rs")]
pub mod instance;
pub mod music;
pub mod music_overlay;
#[cfg(any(windows, target_os = "linux"))]
pub mod ipc;
#[cfg(target_os = "linux")]
mod linux;
pub mod project;
pub mod protocol;
pub mod sources;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/static_wallpaper.rs")]
pub mod static_wallpaper;
#[cfg(any(windows, target_os = "linux"))]
#[cfg(any(windows, target_os = "linux"))]
pub mod supervisor;
#[cfg(windows)]
pub mod update_helper;
pub mod updater;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/window.rs")]
pub mod window;
pub mod workshop;
pub mod youtube;

/// Returns the per-user diagnostics log directory (`%LOCALAPPDATA%\daiblos\logs`).
#[cfg(not(target_os = "linux"))]
#[must_use]
pub fn logs_dir() -> std::path::PathBuf {
    if let Some(root) = daiblos_scene::portable::app_data_dir() {
        return root.join("logs");
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("daiblos").join("logs")
}

/// Returns the per-user diagnostics log directory (`$XDG_STATE_HOME/daiblos/logs`, default
/// `~/.local/state/daiblos/logs`).
#[cfg(target_os = "linux")]
#[must_use]
pub fn logs_dir() -> std::path::PathBuf {
    let absolute = |name: &str| {
        std::env::var_os(name)
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = absolute("XDG_STATE_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".local/state")))
        .unwrap_or_else(|| {
            eprintln!("warning: HOME is not set; writing logs under the temporary directory");
            std::env::temp_dir()
        });
    base.join("daiblos").join("logs")
}

#[cfg(any(windows, target_os = "linux"))]
pub use app::{UiApp, UiAppConfig};
#[cfg(any(windows, target_os = "linux"))]
pub use supervisor::{SupervisorStatus, WallpaperSupervisor};

/// Returns the crate identifier for smoke testing the workspace layout.
#[must_use]
pub const fn crate_name() -> &'static str {
    "daiblos-ui"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_smoke_test() {
        assert_eq!(crate_name(), "daiblos-ui");
    }
}
