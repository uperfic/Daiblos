//! Floating desktop music player (Windows only): a small topmost, rounded, frameless WebView2
//! window anchored to the bottom-left of the primary monitor's work area.
//!
//! Linux keeps a no-op stub so the manager builds unchanged there.

#[cfg(windows)]
mod imp {
    use std::cell::RefCell;
    use std::mem::size_of;
    use std::num::NonZeroIsize;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
    };
    use wry::dpi::{PhysicalPosition, PhysicalSize};
    use wry::{MemoryUsageLevel, Rect, Theme, WebContext, WebView, WebViewBuilder};
    use wry::{WebViewBuilderExtWindows, WebViewExtWindows};
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        CreateRoundRectRgn, CreateSolidBrush, DeleteObject, GetMonitorInfoW, MONITORINFO,
        MonitorFromPoint, SetWindowRgn,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetClientRect, IDC_ARROW, LoadCursorW, RegisterClassW,
        SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos,
        ShowWindow, UnregisterClassW, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };
    use windows::core::PCWSTR;

    use crate::ipc::UiRequest;
    use crate::protocol::{
        PreviewRegistry, UI_ORIGIN, UI_PROTOCOL_SCHEME, serve_ui_request,
    };

    /// Expanded player logical size in DIPs (CSS pixels at 100% scaling).
    const EXPANDED_WIDTH: i32 = 408;
    const EXPANDED_HEIGHT: i32 = 188;
    /// Collapsed transport-only logical size in DIPs.
    const MINIMIZED_WIDTH: i32 = 312;
    const MINIMIZED_HEIGHT: i32 = 74;
    /// Gap from the primary monitor work-area edges in DIPs.
    const EDGE_GAP: i32 = 18;
    /// Window corner radius in physical pixels at 100% scaling.
    const CORNER_RADIUS: i32 = 26;

    const OVERLAY_BROWSER_ARGS: &str = "\
--autoplay-policy=no-user-gesture-required \
--disable-features=msWebOOUI,msPdfOOUI,BackForwardCache \
--disable-component-update \
--renderer-process-limit=1 \
--js-flags=--max-old-space-size=64,--optimize-for-size \
--disk-cache-size=4194304";

    /// Minimal window procedure; the overlay has no custom paint or input handling.
    unsafe extern "system" fn overlay_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: windows::Win32::Foundation::WPARAM,
        lparam: windows::Win32::Foundation::LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        // SAFETY: Forwards the exact arguments supplied by Windows to DefWindowProcW.
        unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn encode_wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn overlay_data_dir() -> PathBuf {
        if let Some(root) = daiblos_scene::portable::app_data_dir() {
            return root.join("webview-music-player");
        }
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("daiblos").join("webview-music-player")
    }

    /// Topmost rounded frameless Win32 window hosting the music WebView.
    struct OverlayWindow {
        hwnd: HWND,
        hinstance: HINSTANCE,
        class_name_wide: Vec<u16>,
        scale: i32,
        // Keep the GDI brush alive for the lifetime of the window class.
        _bg_brush: windows::Win32::Graphics::Gdi::HBRUSH,
        geometry: RefCell<(i32, i32, i32, i32)>,
    }

    impl OverlayWindow {
        fn new() -> Result<Self, String> {
            // SAFETY: `GetModuleHandleW(None)` retrieves the calling module handle.
            let hmodule = unsafe { GetModuleHandleW(None) }
                .map_err(|e| format!("GetModuleHandleW(music overlay) failed: {e}"))?;
            let hinstance = HINSTANCE(hmodule.0);
            let class_name_wide = encode_wide("DaiblosMusicOverlay");
            let title_wide = encode_wide("daiblos music");
            // SAFETY: Standard Win32 cursor and a solid dark-blue brush matching the player base.
            let (cursor, bg_brush) = unsafe {
                (
                    LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    CreateSolidBrush(COLORREF(0x001f_1c1c)),
                )
            };
            let wc = WNDCLASSW {
                lpfnWndProc: Some(overlay_wnd_proc),
                hInstance: hinstance,
                hCursor: cursor,
                hbrBackground: bg_brush,
                lpszClassName: PCWSTR::from_raw(class_name_wide.as_ptr()),
                ..Default::default()
            };
            // SAFETY: `wc` holds a valid window procedure and NUL-terminated class name.
            let atom = unsafe { RegisterClassW(&wc) };
            if atom == 0 {
                // SAFETY: `bg_brush` was created above and is no longer needed.
                unsafe {
                    let _ = DeleteObject(bg_brush.into());
                }
                return Err("RegisterClassW(music overlay) failed".to_string());
            }
            let scale = primary_work_area_scale();
            let geometry = compute_geometry(false, scale);
            let (x, y, w, h) = geometry;
            // SAFETY: Creating a hidden topmost tool window with our registered class.
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    PCWSTR::from_raw(class_name_wide.as_ptr()),
                    PCWSTR::from_raw(title_wide.as_ptr()),
                    WS_POPUP,
                    x,
                    y,
                    w,
                    h,
                    None,
                    None,
                    Some(hinstance),
                    None,
                )
            }
            .map_err(|e| {
                // SAFETY: Roll back class registration if window creation fails.
                unsafe {
                    let _ = UnregisterClassW(
                        PCWSTR::from_raw(class_name_wide.as_ptr()),
                        Some(hinstance),
                    );
                    let _ = DeleteObject(bg_brush.into());
                }
                format!("CreateWindowExW(music overlay) failed: {e}")
            })?;
            let win = Self {
                hwnd,
                hinstance,
                class_name_wide,
                scale,
                _bg_brush: bg_brush,
                geometry: RefCell::new(geometry),
            };
            win.apply_rounded_region(w, h);
            // SAFETY: `hwnd` is a valid topmost tool window owned by `Self`.
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            Ok(win)
        }

        fn apply_rounded_region(&self, width: i32, height: i32) {
            let radius = CORNER_RADIUS * self.scale.max(1);
            // SAFETY: Creates a fresh GDI region; `SetWindowRgn` takes ownership on success.
            unsafe {
                let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
                if !rgn.is_invalid() {
                    let _ = SetWindowRgn(self.hwnd, Some(rgn), true);
                }
            }
        }

        fn place(&self, minimized: bool) {
            let (x, y, w, h) = compute_geometry(minimized, self.scale);
            self.apply_rounded_region(w, h);
            // SAFETY: `self.hwnd` is a live window owned by `Self`.
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    x,
                    y,
                    w,
                    h,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            *self.geometry.borrow_mut() = compute_geometry(minimized, self.scale);
        }

        fn show_no_activate(&self) {
            // SAFETY: `self.hwnd` is a live topmost tool window owned by `Self`.
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }

        fn client_size(&self) -> (u32, u32) {
            let (_, _, w, h) = *self.geometry.borrow();
            let mut rect = RECT::default();
            // SAFETY: `self.hwnd` is a live window owned by `Self`.
            if unsafe { GetClientRect(self.hwnd, &mut rect) }.is_ok() {
                let cw = (rect.right - rect.left).max(1) as u32;
                let ch = (rect.bottom - rect.top).max(1) as u32;
                (cw, ch)
            } else {
                (w.max(1) as u32, h.max(1) as u32)
            }
        }
    }

    impl HasWindowHandle for OverlayWindow {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let raw_hwnd =
                NonZeroIsize::new(self.hwnd.0 as isize).ok_or(HandleError::Unavailable)?;
            let mut handle = Win32WindowHandle::new(raw_hwnd);
            handle.hinstance = NonZeroIsize::new(self.hinstance.0 as isize);
            // SAFETY: `self.hwnd` remains valid for the entire lifetime of `&self`.
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
        }
    }

    impl Drop for OverlayWindow {
        fn drop(&mut self) {
            // SAFETY: `self.hwnd` is owned solely by this struct; destroy it and unregister class.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
                let _ = UnregisterClassW(
                    PCWSTR::from_raw(self.class_name_wide.as_ptr()),
                    Some(self.hinstance),
                );
            }
        }
    }

    /// Computes `(x, y, width, height, scale)` for the bottom-left of the primary monitor work area.
    fn compute_geometry(minimized: bool, scale: i32) -> (i32, i32, i32, i32) {
        let (left, top, right, bottom) = primary_work_area();
        let (lw, lh) = if minimized {
            (MINIMIZED_WIDTH, MINIMIZED_HEIGHT)
        } else {
            (EXPANDED_WIDTH, EXPANDED_HEIGHT)
        };
        let w = lw * scale;
        let h = lh * scale;
        let gap = EDGE_GAP * scale;
        let x = left + gap;
        let y = bottom - h - gap;
        let _ = (top, right);
        (x, y, w, h)
    }

    fn primary_work_area() -> (i32, i32, i32, i32) {
        // SAFETY: `MonitorFromPoint` with an explicit primary-ish fallback point is safe.
        let monitor = unsafe { MonitorFromPoint(windows::Win32::Foundation::POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY_FALLBACK) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` is a valid MONITORINFO; `GetMonitorInfoW` writes into it.
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return (
                info.rcWork.left,
                info.rcWork.top,
                info.rcWork.right,
                info.rcWork.bottom,
            );
        }
        (0, 0, 1920, 1080)
    }

    const MONITOR_DEFAULTTOPRIMARY_FALLBACK: windows::Win32::Graphics::Gdi::MONITOR_FROM_FLAGS =
        windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTOPRIMARY;

    fn primary_work_area_scale() -> i32 {
        let monitors = daiblos_desktop_host::enumerate_monitors().unwrap_or_default();
        let monitor = monitors.iter().find(|m| m.is_primary).or_else(|| monitors.first());
        monitor.map_or(1, |m| {
            let scale = (m.dpi_x as f32 / 96.0).round() as i32;
            scale.clamp(1, 4)
        })
    }

    /// Owned floating music player WebView session.
    pub struct MusicOverlaySession {
        webview: WebView,
        _web_context: WebContext,
        window: OverlayWindow,
        minimized: bool,
        visible: bool,
    }

    impl MusicOverlaySession {
        /// Creates the hidden floating player window and loads its embedded page.
        pub fn open(
            previews: PreviewRegistry,
            language: Arc<std::sync::RwLock<String>>,
            ipc_inbox: Arc<Mutex<Vec<UiRequest>>>,
        ) -> Result<Self, String> {
            let window = OverlayWindow::new()?;
            let (w, h) = window.client_size();
            let bounds = Rect {
                position: PhysicalPosition::new(0, 0).into(),
                size: PhysicalSize::new(w, h).into(),
            };
            let data_dir = overlay_data_dir();
            let _ = std::fs::create_dir_all(&data_dir);
            let mut web_context = WebContext::new(Some(data_dir));
            let url = format!("{UI_ORIGIN}/music-player.html");
            let webview = WebViewBuilder::new_with_web_context(&mut web_context)
                .with_bounds(bounds)
                .with_background_color((28, 28, 31, 255))
                .with_theme(Theme::Dark)
                .with_https_scheme(true)
                .with_browser_accelerator_keys(false)
                .with_default_context_menus(false)
                .with_additional_browser_args(OVERLAY_BROWSER_ARGS)
                .with_ipc_handler(move |req| {
                    match serde_json::from_str::<UiRequest>(req.body()) {
                        Ok(parsed) => {
                            if let Ok(mut guard) = ipc_inbox.lock() {
                                guard.push(parsed);
                            }
                        }
                        Err(err) => {
                            tracing::warn!("ignoring malformed music player IPC payload: {err}");
                        }
                    }
                })
                .with_url(&url)
                .with_asynchronous_custom_protocol(
                    UI_PROTOCOL_SCHEME.to_string(),
                    move |_id, req, responder| {
                        let code = language
                            .read()
                            .ok()
                            .map_or_else(|| "en".to_string(), |guard| guard.clone());
                        responder.respond(serve_ui_request(&previews, &code, &req));
                    },
                )
                .build_as_child(&window)
                .map_err(|e| format!("failed to initialize music player WebView2: {e}"))?;
            Ok(Self {
                webview,
                _web_context: web_context,
                window,
                minimized: false,
                visible: false,
            })
        }

        /// Pushes serialized music state JSON to the floating page.
        pub fn push_state_json(&self, json: &str) {
            let script = format!(
                "window.__playerState && window.__playerState({json});"
            );
            let _ = self.webview.evaluate_script(&script);
        }

        /// Resizes the window and WebView between expanded and minimized layouts.
        pub fn set_minimized(&mut self, minimized: bool) {
            if self.minimized == minimized {
                return;
            }
            self.minimized = minimized;
            self.window.place(minimized);
            let (w, h) = self.window.client_size();
            let bounds = Rect {
                position: PhysicalPosition::new(0, 0).into(),
                size: PhysicalSize::new(w.max(1), h.max(1)).into(),
            };
            let _ = self.webview.set_bounds(bounds);
        }

        /// Shows or hides the overlay and suspends its WebView while hidden.
        pub fn set_visible(&mut self, visible: bool) {
            if self.visible == visible {
                return;
            }
            self.visible = visible;
            if visible {
                self.window.place(self.minimized);
                let _ = self.webview.set_memory_usage_level(MemoryUsageLevel::Normal);
                let _ = self.webview.set_visible(true);
                self.window.show_no_activate();
            } else {
                let _ = self.webview.set_visible(false);
                let _ = self.webview.set_memory_usage_level(MemoryUsageLevel::Low);
                // SAFETY: `self.window.hwnd` belongs to this session.
                unsafe {
                    let _ = ShowWindow(self.window.hwnd, SW_HIDE);
                }
            }
        }

        /// Reevaluates primary-monitor placement (e.g. after monitor topology changes).
        pub fn relocate(&mut self) {
            self.window.place(self.minimized);
            let (w, h) = self.window.client_size();
            let bounds = Rect {
                position: PhysicalPosition::new(0, 0).into(),
                size: PhysicalSize::new(w.max(1), h.max(1)).into(),
            };
            let _ = self.webview.set_bounds(bounds);
        }
    }
}

#[cfg(windows)]
pub use imp::MusicOverlaySession;

/// Linux placeholder: the floating desktop player is only available on Windows.
#[cfg(target_os = "linux")]
pub struct MusicOverlaySession;

#[cfg(target_os = "linux")]
impl MusicOverlaySession {
    /// Always fails on Linux; the main UI still exposes the music library and controls.
    pub fn open(
        _previews: crate::protocol::PreviewRegistry,
        _language: std::sync::Arc<std::sync::RwLock<String>>,
        _ipc_inbox: std::sync::Arc<std::sync::Mutex<Vec<crate::ipc::UiRequest>>>,
    ) -> Result<Self, String> {
        Err("The floating desktop music player is only available on Windows.".to_string())
    }

    pub fn push_state_json(&self, _json: &str) {}

    pub fn set_minimized(&mut self, _minimized: bool) {}

    pub fn set_visible(&mut self, _visible: bool) {}

    pub fn relocate(&mut self) {}
}
