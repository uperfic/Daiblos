//! Native Windows system tray icon (`Shell_NotifyIconW`) with RAII cleanup,
//! left-click and right-click activation, and an Apple-style custom popup menu
//! window (`Open daiblos`, `Pause/Resume`, `Mute/Unmute`, `Reload`, `Exit`)
//! matching the in-app context menus (rounded vibrancy card, blue hover pill).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::mem::size_of;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleBitmap,
    CreateCompatibleDC, CreateFontW, CreatePen, CreateRoundRectRgn, CreateSolidBrush,
    DEFAULT_CHARSET, DT_CALCRECT, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject,
    DrawTextW, EndPaint, FillRect, GetDC, GetMonitorInfoW, GetStockObject, HBRUSH, HFONT, HGDIOBJ,
    HPEN, InvalidateRect, LineTo, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    MoveToEx, NULL_BRUSH, NULL_PEN, OUT_TT_PRECIS, PAINTSTRUCT, PS_SOLID, ReleaseDC, RoundRect,
    SRCCOPY, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, SetFocus, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NIN_BALLOONUSERCLICK, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DROPSHADOW, CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DispatchMessageW, GWLP_USERDATA, GetCursorPos, GetMessageW, GetWindowLongPtrW, HICON,
    IDC_ARROW, IDI_APPLICATION, LR_DEFAULTCOLOR, LoadCursorW, LoadIconW, PBT_APMRESUMEAUTOMATIC,
    PBT_APMSUSPEND, PM_REMOVE, PeekMessageW, RegisterClassW, RegisterWindowMessageW, SW_SHOW,
    SetForegroundWindow, SetWindowLongPtrW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_APP,
    WM_CAPTURECHANGED, WM_ENDSESSION, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_POWERBROADCAST, WM_RBUTTONUP,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPED, WS_POPUP,
};
use windows::core::PCWSTR;

use crate::error::{Result, last_win32_err, win32_err};
use crate::raii::{OwnedHwnd, WindowClassGuard};
pub use crate::{TrayCommand, TrayLabels};

const WM_TRAY_CALLBACK: u32 = WM_APP + 42;
const TRAY_ICON_UID: u32 = 1;

const CMD_OPEN_UI: usize = 1000;
const CMD_TOGGLE_PAUSE: usize = 1001;
const CMD_TOGGLE_MUTE: usize = 1002;
const CMD_RELOAD: usize = 1003;
const CMD_EXIT: usize = 1004;
const CMD_NEXT_WALLPAPER: usize = 1005;
const CMD_NEXT_PLAYLIST: usize = 1006;

// Apple-style dark context menu palette, matching `.import-menu` / `.ctx-menu`
// in `crates/ui/frontend/css/tokens.css` (Win32 COLORREF is 0x00BBGGRR).
const COLOR_MENU_BG: COLORREF = COLORREF(0x002E_2A2A); // #2a2a2e (blended rgba(42,42,46,.82))
const COLOR_MENU_BORDER: COLORREF = COLORREF(0x004F_4B4B); // #4b4b4f (rgba(255,255,255,.13))
const COLOR_MENU_HOVER: COLORREF = COLORREF(0x00FF_840A); // #0a84ff (accent)
const COLOR_MENU_SEP: COLORREF = COLORREF(0x0040_3D3D); // #3d3d40 (rgba(255,255,255,.10))
const COLOR_MENU_TEXT: COLORREF = COLORREF(0x00F5_F5F5); // #f5f5f5
const COLOR_MENU_TEXT_SELECTED: COLORREF = COLORREF(0x00FF_FFFF); // #ffffff
const COLOR_MENU_CHECK: COLORREF = COLORREF(0x00E0_E0E0); // #e0e0e0
const COLOR_MENU_CHECK_SELECTED: COLORREF = COLORREF(0x00FF_FFFF); // #ffffff

static NEXT_TRAY_CLASS_ID: AtomicUsize = AtomicUsize::new(1);
static NEXT_MENU_CLASS_ID: AtomicUsize = AtomicUsize::new(1);

#[derive(Debug, Clone)]
struct TrayMenuItem {
    id: usize,
    is_separator: bool,
    is_primary: bool,
    checked: bool,
    label: Vec<u16>,
}

struct TrayMenuPopupState {
    items: Vec<TrayMenuItem>,
    rects: Vec<RECT>,
    dpi: u32,
    width: i32,
    height: i32,
    hovered: Option<usize>,
    chosen: Option<usize>,
    done: bool,
    font_regular: OwnedFont,
    font_bold: OwnedFont,
    brush_bg: OwnedBrush,
    brush_hover: OwnedBrush,
    brush_sep: OwnedBrush,
    pen_border: OwnedPen,
    pen_check: OwnedPen,
    pen_check_selected: OwnedPen,
}

struct TraySharedState {
    has_ui: bool,
    paused: bool,
    muted: bool,
    has_playlists: bool,
    labels: TrayLabels,
    tooltip: String,
    taskbar_created_msg: u32,
    needs_readd: bool,
    queue: VecDeque<TrayCommand>,
}

/// RAII wrapper around a custom Win32 `HICON` ensuring `DestroyIcon` runs on drop.
struct OwnedIcon(HICON);

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: `self.0` was created via `CreateIconFromResourceEx` and owned exclusively here.
            unsafe {
                let _ = DestroyIcon(self.0);
            }
        }
    }
}

/// RAII wrapper around a GDI `HBRUSH`.
struct OwnedBrush(HBRUSH);

impl OwnedBrush {
    fn solid(color: COLORREF) -> Self {
        // SAFETY: `CreateSolidBrush` allocates an owned GDI solid brush handle.
        Self(unsafe { CreateSolidBrush(color) })
    }
}

impl Drop for OwnedBrush {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: `self.0` is an exclusively owned GDI brush not selected into any active DC.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.0.0));
            }
        }
    }
}

/// RAII wrapper around a GDI `HPEN`.
struct OwnedPen(HPEN);

impl OwnedPen {
    fn solid(width: i32, color: COLORREF) -> Self {
        // SAFETY: `CreatePen` allocates an owned GDI pen handle.
        Self(unsafe { CreatePen(PS_SOLID, width, color) })
    }
}

impl Drop for OwnedPen {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: `self.0` is an exclusively owned GDI pen not selected into any active DC.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.0.0));
            }
        }
    }
}

/// RAII wrapper around a GDI `HFONT`.
struct OwnedFont(HFONT);

impl OwnedFont {
    fn segoe_ui(px_height: i32, weight: i32) -> Self {
        let face = encode_wide("Segoe UI Variable Text");
        // SAFETY: `CreateFontW` creates an owned GDI font handle from a NUL-terminated UTF-16 face name.
        let hfont = unsafe {
            CreateFontW(
                -px_height,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_TT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                PCWSTR::from_raw(face.as_ptr()),
            )
        };
        Self(hfont)
    }
}

impl Drop for OwnedFont {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: `self.0` is an exclusively owned GDI font not selected into any active DC.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.0.0));
            }
        }
    }
}

/// Native Windows taskbar notification-area icon with automatic `NIM_DELETE` teardown.
pub struct SystemTrayIcon {
    // Field order: remove tray icon before destroying HWND, custom icon, and unregistering class.
    hwnd: OwnedHwnd,
    custom_icon: Option<OwnedIcon>,
    _class_guard: WindowClassGuard,
    state: Box<RefCell<TraySharedState>>,
    icon_added: bool,
}

impl SystemTrayIcon {
    /// Creates a hidden `HWND_MESSAGE` owner window and registers the tray icon with `tooltip`.
    pub fn new(tooltip: &str) -> Result<Self> {
        Self::new_internal(tooltip, false, None, TrayLabels::default())
    }

    /// Creates a tray icon configured for the desktop GUI app: a left click opens the UI window,
    /// a right click the menu.
    pub fn new_with_ui(tooltip: &str) -> Result<Self> {
        Self::new_internal(tooltip, true, None, TrayLabels::default())
    }

    /// Creates a UI-mode tray icon rendered from custom PNG bytes (`tray.png`) when provided.
    pub fn new_with_ui_and_icon(tooltip: &str, custom_icon_png: Option<&[u8]>) -> Result<Self> {
        Self::new_internal(tooltip, true, custom_icon_png, TrayLabels::default())
    }

    /// Creates a UI-mode tray icon with caller-supplied localized menu labels.
    pub fn new_with_ui_and_icon_and_labels(
        tooltip: &str,
        custom_icon_png: Option<&[u8]>,
        labels: TrayLabels,
    ) -> Result<Self> {
        Self::new_internal(tooltip, true, custom_icon_png, labels)
    }

    fn new_internal(
        tooltip: &str,
        has_ui: bool,
        custom_icon_png: Option<&[u8]>,
        labels: TrayLabels,
    ) -> Result<Self> {
        // SAFETY: `GetModuleHandleW(None)` returns the calling executable's `HMODULE`.
        let hmodule = unsafe { GetModuleHandleW(None) }
            .map_err(|e| win32_err("GetModuleHandleW(tray)", e))?;
        let hinstance = HINSTANCE(hmodule.0);

        let class_id = NEXT_TRAY_CLASS_ID.fetch_add(1, Ordering::Relaxed);
        let class_name_wide = encode_wide(&format!("DaiblosTrayMsgWin_{class_id}"));

        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR::from_raw(class_name_wide.as_ptr()),
            ..Default::default()
        };
        // SAFETY: `wc` holds a valid `tray_wnd_proc` and NUL-terminated UTF-16 `class_name_wide`.
        let atom = unsafe { RegisterClassW(&wc) };
        if atom == 0 {
            return Err(last_win32_err("RegisterClassW(tray)"));
        }
        // SAFETY: `class_name_wide` was just registered against `hinstance`.
        let class_guard = unsafe { WindowClassGuard::new(class_name_wide, hinstance) };

        let taskbar_created_wide = encode_wide("TaskbarCreated");
        // SAFETY: `taskbar_created_wide` is NUL-terminated UTF-16.
        let taskbar_created_msg =
            unsafe { RegisterWindowMessageW(PCWSTR::from_raw(taskbar_created_wide.as_ptr())) };

        let state = Box::new(RefCell::new(TraySharedState {
            has_ui,
            paused: false,
            muted: false,
            has_playlists: false,
            labels,
            tooltip: tooltip.to_string(),
            taskbar_created_msg,
            needs_readd: false,
            queue: VecDeque::new(),
        }));

        // Use a hidden top-level `WS_OVERLAPPED` window (never shown, 0x0) rather than
        // `HWND_MESSAGE` so Windows delivers the `TaskbarCreated` broadcast when Explorer starts
        // after logon or restarts, allowing the tray icon to auto-register reliably.
        // SAFETY: Creating a hidden top-level window using our registered class.
        let raw_hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_guard.as_pcwstr(),
                PCWSTR::null(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinstance),
                None,
            )
        }
        .map_err(|e| win32_err("CreateWindowExW(tray)", e))?;
        // SAFETY: `raw_hwnd` was just created on this thread and is owned by `OwnedHwnd`.
        let hwnd = unsafe { OwnedHwnd::from_raw(raw_hwnd) };

        let state_ptr = (&*state) as *const RefCell<TraySharedState> as isize;
        // SAFETY: `state` is heap-boxed and remains at a stable address for the lifetime of `Self`,
        // and `Drop` removes the tray icon and destroys `hwnd` before `state` is dropped.
        unsafe {
            let _ = SetWindowLongPtrW(hwnd.raw(), GWLP_USERDATA, state_ptr);
        }

        let custom_icon = custom_icon_png.and_then(|png| {
            // SAFETY: Windows Vista+ natively decodes PNG buffers passed to `CreateIconFromResourceEx`.
            unsafe { CreateIconFromResourceEx(png, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR) }
                .ok()
                .map(OwnedIcon)
        });
        let icon_override = custom_icon.as_ref().map(|i| i.0);

        let nid = build_notify_icon_data(hwnd.raw(), tooltip, icon_override)?;
        // SAFETY: `nid` has `cbSize == size_of::<NOTIFYICONDATAW>()` and valid `hWnd`.
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
        if !added {
            // Early Windows logon can run before `Shell_TrayWnd` is ready; keep the tray owner
            // alive and let `TaskbarCreated` / `poll_commands()` retry `NIM_ADD` cleanly.
            tracing::warn!("Shell_NotifyIconW(NIM_ADD) deferred; will retry when taskbar is ready");
        }

        Ok(Self {
            hwnd,
            custom_icon,
            _class_guard: class_guard,
            state,
            icon_added: added,
        })
    }

    /// Replaces the native menu labels (e.g. after switching UI language).
    pub fn set_labels(&mut self, labels: TrayLabels) {
        self.state.borrow_mut().labels = labels;
    }

    /// Whether the menu offers "Next Playlist".
    pub fn set_has_playlists(&self, has_playlists: bool) {
        self.state.borrow_mut().has_playlists = has_playlists;
    }

    /// Shows a Windows notification from the tray icon. Clicking it opens the window.
    pub fn notify(&self, title: &str, body: &str) {
        if !self.icon_added {
            return;
        }
        let icon_override = self.custom_icon.as_ref().map(|i| i.0);
        let tooltip = self.state.borrow().tooltip.clone();
        let Ok(mut nid) = build_notify_icon_data(self.hwnd.raw(), &tooltip, icon_override) else {
            return;
        };
        nid.uFlags |= NIF_INFO;
        nid.dwInfoFlags = NIIF_INFO;
        copy_wide(title, &mut nid.szInfoTitle);
        copy_wide(body, &mut nid.szInfo);
        // SAFETY: `nid` is properly sized and references our live tray icon.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    /// Updates menu checkmarks (`paused`, `muted`) and refreshes the tray tooltip text.
    pub fn update_status(&mut self, paused: bool, muted: bool, tooltip: &str) {
        {
            let mut st = self.state.borrow_mut();
            st.paused = paused;
            st.muted = muted;
            st.tooltip.clear();
            st.tooltip.push_str(tooltip);
        }
        let icon_override = self.custom_icon.as_ref().map(|i| i.0);
        if let Ok(nid) = build_notify_icon_data(self.hwnd.raw(), tooltip, icon_override) {
            if self.icon_added {
                // SAFETY: `nid` is properly sized and references our live tray icon.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                }
            } else {
                // SAFETY: `nid` is properly sized; retry `NIM_ADD` once taskbar is available.
                self.icon_added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
            }
        }
    }

    /// Pumps pending Win32 messages for the tray window (non-blocking) and drains queued commands.
    pub fn poll_commands(&mut self) -> Vec<TrayCommand> {
        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        // SAFETY: `PeekMessageW` scoped to `self.hwnd.raw()` pumps only tray window messages.
        unsafe {
            while PeekMessageW(&mut msg, Some(self.hwnd.raw()), 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let (needs_readd, tooltip) = {
            let mut st = self.state.borrow_mut();
            let flag = std::mem::take(&mut st.needs_readd);
            (flag || !self.icon_added, st.tooltip.clone())
        };
        if needs_readd {
            let icon_override = self.custom_icon.as_ref().map(|i| i.0);
            if let Ok(nid) = build_notify_icon_data(self.hwnd.raw(), &tooltip, icon_override) {
                // SAFETY: `nid` is properly sized and re-registers the icon after early boot or Explorer restart.
                self.icon_added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
            }
        }
        let mut st = self.state.borrow_mut();
        st.queue.drain(..).collect()
    }
}

impl Drop for SystemTrayIcon {
    fn drop(&mut self) {
        if self.icon_added {
            let nid = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd.raw(),
                uID: TRAY_ICON_UID,
                ..Default::default()
            };
            // SAFETY: `NIM_DELETE` cleanly removes the notification icon from the taskbar.
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.icon_added = false;
        }
        // Clear GWLP_USERDATA before `OwnedHwnd` destroys the window so `tray_wnd_proc`
        // cannot dereference `state` during teardown.
        // SAFETY: `self.hwnd` is still valid until field drop runs after this `Drop::drop`.
        unsafe {
            let _ = SetWindowLongPtrW(self.hwnd.raw(), GWLP_USERDATA, 0);
        }
    }
}

fn build_notify_icon_data(
    hwnd: HWND,
    tooltip: &str,
    custom_icon: Option<HICON>,
) -> Result<NOTIFYICONDATAW> {
    let icon = match custom_icon {
        Some(h) => h,
        None => {
            // SAFETY: `LoadIconW(None, IDI_APPLICATION)` loads the standard system application icon.
            unsafe { LoadIconW(None, IDI_APPLICATION) }
                .map_err(|e| win32_err("LoadIconW(IDI_APPLICATION)", e))?
        }
    };
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_UID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: icon,
        ..Default::default()
    };
    copy_wide(tooltip, &mut nid.szTip);
    Ok(nid)
}

/// Copies `text` into a fixed wide-string field, cut short if need be and always terminated.
fn copy_wide(text: &str, field: &mut [u16]) {
    let mut len = 0;
    for (slot, unit) in field.iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
        len += 1;
    }
    let end = len.min(field.len().saturating_sub(1));
    if let Some(slot) = field.get_mut(end) {
        *slot = 0;
    }
}

fn scale_px(px_at_96: i32, dpi: u32) -> i32 {
    ((px_at_96 as i64 * dpi.max(96) as i64 + 48) / 96) as i32
}

fn dpi_at_point(pt: POINT) -> u32 {
    // SAFETY: `MonitorFromPoint` and `GetDpiForMonitor` safely query effective DPI for `pt`.
    unsafe {
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok() && dpi_x >= 96
        {
            return dpi_x;
        }
    }
    96
}

fn build_menu_items(
    has_ui: bool,
    paused: bool,
    muted: bool,
    has_playlists: bool,
    labels: &TrayLabels,
) -> Vec<TrayMenuItem> {
    let mut items = Vec::with_capacity(8);
    if has_ui {
        items.push(TrayMenuItem {
            id: CMD_OPEN_UI,
            is_separator: false,
            is_primary: true,
            checked: false,
            label: encode_wide(&labels.open_ui),
        });
        items.push(TrayMenuItem {
            id: 0,
            is_separator: true,
            is_primary: false,
            checked: false,
            label: Vec::new(),
        });
    }
    items.push(TrayMenuItem {
        id: CMD_TOGGLE_PAUSE,
        is_separator: false,
        is_primary: false,
        checked: paused,
        label: encode_wide(if paused {
            &labels.resume
        } else {
            &labels.pause
        }),
    });
    items.push(TrayMenuItem {
        id: CMD_TOGGLE_MUTE,
        is_separator: false,
        is_primary: false,
        checked: muted,
        label: encode_wide(if muted { &labels.unmute } else { &labels.mute }),
    });
    if has_ui {
        items.push(TrayMenuItem {
            id: CMD_NEXT_WALLPAPER,
            is_separator: false,
            is_primary: false,
            checked: false,
            label: encode_wide(&labels.next_wallpaper),
        });
        if has_playlists {
            items.push(TrayMenuItem {
                id: CMD_NEXT_PLAYLIST,
                is_separator: false,
                is_primary: false,
                checked: false,
                label: encode_wide(&labels.next_playlist),
            });
        }
    }
    items.push(TrayMenuItem {
        id: CMD_RELOAD,
        is_separator: false,
        is_primary: false,
        checked: false,
        label: encode_wide(&labels.reload),
    });
    items.push(TrayMenuItem {
        id: 0,
        is_separator: true,
        is_primary: false,
        checked: false,
        label: Vec::new(),
    });
    items.push(TrayMenuItem {
        id: CMD_EXIT,
        is_separator: false,
        is_primary: false,
        checked: false,
        label: encode_wide(&labels.exit),
    });
    items
}

/// Records sleep, resume and session-end messages, so a log shows what happened to the process
/// around the time it disappeared. Logging only: every message keeps its default handling.
fn log_system_event(msg: u32, wparam: WPARAM, lparam: LPARAM) {
    match msg {
        WM_POWERBROADCAST if wparam.0 == PBT_APMSUSPEND as usize => {
            tracing::info!("Windows is going to sleep");
        }
        WM_POWERBROADCAST if wparam.0 == PBT_APMRESUMEAUTOMATIC as usize => {
            tracing::info!("Windows resumed from sleep");
        }
        // `wparam` is zero when the session end was cancelled.
        WM_ENDSESSION if wparam.0 != 0 => {
            tracing::info!(
                reason = format_args!("{:#x}", lparam.0),
                "Windows asked the app to close (sign-out, shutdown or an installer)"
            );
        }
        _ => {}
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: `GWLP_USERDATA` points to `Box<RefCell<TraySharedState>>` while `SystemTrayIcon` is alive.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<TraySharedState>;
    log_system_event(msg, wparam, lparam);
    if !ptr.is_null() {
        // SAFETY: Pointer is non-null and cleared in `SystemTrayIcon::drop` before deallocation.
        let state_cell = unsafe { &*ptr };

        if let Ok(mut st) = state_cell.try_borrow_mut()
            && st.taskbar_created_msg != 0
            && msg == st.taskbar_created_msg
        {
            st.needs_readd = true;
            return LRESULT(0);
        }

        if msg == WM_TRAY_CALLBACK {
            let event = (lparam.0 as u32) & 0xFFFF;
            let has_ui = state_cell.borrow().has_ui;
            // With a window to open, a left click opens it and the menu stays on the right
            // button (#93). A double click arrives as two releases; one request is enough.
            if has_ui && (event == WM_LBUTTONUP || event == NIN_BALLOONUSERCLICK) {
                let mut st = state_cell.borrow_mut();
                if st.queue.back() != Some(&TrayCommand::OpenUi) {
                    st.queue.push_back(TrayCommand::OpenUi);
                }
                return LRESULT(0);
            }
            if event == WM_LBUTTONDBLCLK {
                if !has_ui {
                    state_cell
                        .borrow_mut()
                        .queue
                        .push_back(TrayCommand::TogglePause);
                }
                return LRESULT(0);
            }
            // Workers have no window: both buttons open their menu.
            if event == WM_RBUTTONUP || event == WM_LBUTTONUP {
                let cmd = show_dark_tray_menu(hwnd, state_cell);
                if let Some(cmd) = cmd {
                    state_cell.borrow_mut().queue.push_back(cmd);
                }
                return LRESULT(0);
            }
        }
    }
    // SAFETY: Standard Win32 fallback window procedure.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe extern "system" fn tray_menu_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: `GWLP_USERDATA` points to the stack `RefCell<TrayMenuPopupState>` for the lifetime of
    // this modal popup window; it is cleared implicitly when the window is destroyed before `state`.
    let ptr =
        unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<TrayMenuPopupState>;
    if ptr.is_null() {
        // SAFETY: Standard Win32 fallback window procedure.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    // SAFETY: Pointer is non-null and valid while the popup window exists on this thread.
    let cell = unsafe { &*ptr };
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            paint_tray_menu(hwnd, cell);
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let idx = popup_item_at(cell, lparam);
            if let Ok(mut st) = cell.try_borrow_mut()
                && st.hovered != idx
            {
                st.hovered = idx;
                // SAFETY: Repaint request for our live popup window.
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let idx = popup_item_at(cell, lparam);
            if let Ok(mut st) = cell.try_borrow_mut() {
                if idx != st.hovered {
                    st.hovered = idx;
                    // SAFETY: Repaint request for our live popup window.
                    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
                }
                if idx.is_none() {
                    st.done = true;
                }
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let idx = popup_item_at(cell, lparam);
            if let Ok(mut st) = cell.try_borrow_mut() {
                if let Some(idx) = idx {
                    st.chosen = Some(idx);
                }
                st.done = true;
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let key = (wparam.0 & 0xFFFF) as u16;
            if let Ok(mut st) = cell.try_borrow_mut() {
                if key == VK_ESCAPE.0 {
                    st.done = true;
                } else if key == VK_RETURN.0 {
                    if let Some(idx) = st.hovered
                        && st.items.get(idx).is_some_and(|item| !item.is_separator)
                    {
                        st.chosen = Some(idx);
                    }
                    st.done = true;
                } else if key == VK_DOWN.0 || key == VK_UP.0 {
                    let step = if key == VK_DOWN.0 { 1isize } else { -1isize };
                    let selectable: Vec<usize> = st
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| !item.is_separator)
                        .map(|(idx, _)| idx)
                        .collect();
                    if !selectable.is_empty() {
                        let pos = st
                            .hovered
                            .and_then(|h| selectable.iter().position(|&idx| idx == h));
                        let next = match (pos, step) {
                            (Some(pos), 1) => (pos + 1) % selectable.len(),
                            (Some(pos), _) => (pos + selectable.len() - 1) % selectable.len(),
                            (None, 1) => 0,
                            (None, _) => selectable.len() - 1,
                        };
                        st.hovered = Some(selectable[next]);
                        // SAFETY: Repaint request for our live popup window.
                        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
                    }
                }
            }
            return LRESULT(0);
        }
        WM_KILLFOCUS | WM_CAPTURECHANGED => {
            if let Ok(mut st) = cell.try_borrow_mut() {
                st.done = true;
            }
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: Standard Win32 fallback window procedure.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn popup_item_at(cell: &RefCell<TrayMenuPopupState>, lparam: LPARAM) -> Option<usize> {
    let raw = lparam.0 as u32;
    let x = i32::from((raw & 0xFFFF) as u16 as i16);
    let y = i32::from(((raw >> 16) & 0xFFFF) as u16 as i16);
    let st = cell.try_borrow().ok()?;
    st.rects.iter().enumerate().find_map(|(idx, rc)| {
        let item = st.items.get(idx)?;
        if item.is_separator
            || !(rc.left..rc.right).contains(&x)
            || !(rc.top..rc.bottom).contains(&y)
        {
            None
        } else {
            Some(idx)
        }
    })
}

fn paint_tray_menu(hwnd: HWND, cell: &RefCell<TrayMenuPopupState>) {
    let Ok(st) = cell.try_borrow() else {
        return;
    };
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: `BeginPaint` is paired with `EndPaint` below and `ps` is valid writable memory.
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.0.is_null() {
        return;
    }

    // SAFETY: Double-buffered GDI paint. All GDI objects are restored/deleted before returning.
    let mem_dc = unsafe { CreateCompatibleDC(Some(hdc)) };
    if mem_dc.0.is_null() {
        // SAFETY: Fallback direct paint and matching `EndPaint`.
        unsafe {
            draw_tray_menu_contents(hdc, &st);
            let _ = EndPaint(hwnd, &ps);
        }
        return;
    }
    // SAFETY: Creates an owned compatible bitmap for the popup's client size.
    let bitmap = unsafe { CreateCompatibleBitmap(hdc, st.width.max(1), st.height.max(1)) };
    if bitmap.0.is_null() {
        // SAFETY: Release the temporary DC, paint directly, then end the paint cycle.
        unsafe {
            let _ = DeleteDC(mem_dc);
            draw_tray_menu_contents(hdc, &st);
            let _ = EndPaint(hwnd, &ps);
        }
        return;
    }
    // SAFETY: Selects the temporary bitmap into the memory DC and blits the finished frame.
    unsafe {
        let old_bitmap = SelectObject(mem_dc, HGDIOBJ(bitmap.0));
        draw_tray_menu_contents(mem_dc, &st);
        let _ = BitBlt(hdc, 0, 0, st.width, st.height, Some(mem_dc), 0, 0, SRCCOPY);
        let _ = SelectObject(mem_dc, old_bitmap);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn draw_tray_menu_contents(hdc: windows::Win32::Graphics::Gdi::HDC, st: &TrayMenuPopupState) {
    let dpi = st.dpi;
    // SAFETY: `hdc` is a valid device context and all GDI handles in `st` are live.
    unsafe {
        let full = RECT {
            left: 0,
            top: 0,
            right: st.width,
            bottom: st.height,
        };
        FillRect(hdc, &full, st.brush_bg.0);

        let radius = scale_px(14, dpi);
        let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let old_pen = SelectObject(hdc, HGDIOBJ(st.pen_border.0.0));
        let _ = RoundRect(hdc, 0, 0, st.width, st.height, radius * 2, radius * 2);
        let _ = SelectObject(hdc, old_pen);
        let _ = SelectObject(hdc, old_brush);

        for (idx, item) in st.items.iter().enumerate() {
            let Some(&rc) = st.rects.get(idx) else {
                continue;
            };
            if item.is_separator {
                let mid_y = (rc.top + rc.bottom) / 2;
                let sep_rc = RECT {
                    left: rc.left + scale_px(6, dpi),
                    top: mid_y,
                    right: rc.right - scale_px(6, dpi),
                    bottom: mid_y + scale_px(1, dpi).max(1),
                };
                FillRect(hdc, &sep_rc, st.brush_sep.0);
                continue;
            }

            let selected = st.hovered == Some(idx);
            if selected {
                let item_radius = scale_px(8, dpi);
                let old_brush = SelectObject(hdc, HGDIOBJ(st.brush_hover.0.0));
                let old_pen = SelectObject(hdc, GetStockObject(NULL_PEN));
                let _ = RoundRect(
                    hdc,
                    rc.left,
                    rc.top,
                    rc.right,
                    rc.bottom,
                    item_radius * 2,
                    item_radius * 2,
                );
                let _ = SelectObject(hdc, old_pen);
                let _ = SelectObject(hdc, old_brush);
            }

            if item.checked {
                let cx = rc.left + scale_px(12, dpi);
                let cy = (rc.top + rc.bottom) / 2;
                let pen = if selected {
                    st.pen_check_selected.0
                } else {
                    st.pen_check.0
                };
                let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
                let _ = MoveToEx(hdc, cx, cy, None);
                let _ = LineTo(hdc, cx + scale_px(3, dpi), cy + scale_px(3, dpi));
                let _ = LineTo(hdc, cx + scale_px(8, dpi), cy - scale_px(3, dpi));
                let _ = SelectObject(hdc, old_pen);
            }

            let font = if item.is_primary {
                st.font_bold.0
            } else {
                st.font_regular.0
            };
            let old_font = SelectObject(hdc, HGDIOBJ(font.0));
            let _ = SetBkMode(hdc, TRANSPARENT);
            let _ = SetTextColor(
                hdc,
                if selected {
                    COLOR_MENU_TEXT_SELECTED
                } else {
                    COLOR_MENU_TEXT
                },
            );
            let mut text_rc = RECT {
                left: rc.left + scale_px(30, dpi),
                top: rc.top,
                right: rc.right - scale_px(12, dpi),
                bottom: rc.bottom,
            };
            let mut text_buf = item.label.clone();
            if text_buf.last() == Some(&0) {
                text_buf.pop();
            }
            let _ = DrawTextW(
                hdc,
                &mut text_buf,
                &mut text_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let _ = SelectObject(hdc, old_font);
        }
    }
}

fn measure_menu_label_width(
    items: &[TrayMenuItem],
    font_regular: &OwnedFont,
    font_bold: &OwnedFont,
) -> i32 {
    // SAFETY: Screen DC is only used to measure text and is released before returning.
    let hdc = unsafe { GetDC(None) };
    if hdc.0.is_null() {
        return 160;
    }
    let mut max_width = 0;
    // SAFETY: `hdc` is valid, `SelectObject` restores the previous font after each measurement.
    unsafe {
        for item in items.iter().filter(|item| !item.is_separator) {
            let font = if item.is_primary {
                font_bold.0
            } else {
                font_regular.0
            };
            let old_font = SelectObject(hdc, HGDIOBJ(font.0));
            let mut buf = item.label.clone();
            if buf.last() == Some(&0) {
                buf.pop();
            }
            let mut rc = RECT::default();
            let _ = DrawTextW(
                hdc,
                &mut buf,
                &mut rc,
                DT_CALCRECT | DT_SINGLELINE | DT_LEFT,
            );
            max_width = max_width.max(rc.right - rc.left);
            let _ = SelectObject(hdc, old_font);
        }
        let _ = ReleaseDC(None, hdc);
    }
    max_width
}

fn tray_command_for_id(id: usize) -> Option<TrayCommand> {
    match id {
        CMD_OPEN_UI => Some(TrayCommand::OpenUi),
        CMD_NEXT_WALLPAPER => Some(TrayCommand::NextWallpaper),
        CMD_NEXT_PLAYLIST => Some(TrayCommand::NextPlaylist),
        CMD_TOGGLE_PAUSE => Some(TrayCommand::TogglePause),
        CMD_TOGGLE_MUTE => Some(TrayCommand::ToggleMute),
        CMD_RELOAD => Some(TrayCommand::Reload),
        CMD_EXIT => Some(TrayCommand::Exit),
        _ => None,
    }
}

fn show_dark_tray_menu(_hwnd: HWND, state_cell: &RefCell<TraySharedState>) -> Option<TrayCommand> {
    let mut pt = POINT::default();
    // SAFETY: `GetCursorPos` writes the current screen cursor coordinates.
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    let dpi = dpi_at_point(pt);

    let (has_ui, paused, muted, has_playlists, labels) = {
        let st = state_cell.borrow();
        (
            st.has_ui,
            st.paused,
            st.muted,
            st.has_playlists,
            st.labels.clone(),
        )
    };
    let items = build_menu_items(has_ui, paused, muted, has_playlists, &labels);

    let hmodule = {
        // SAFETY: `GetModuleHandleW(None)` returns the calling executable's `HMODULE`.
        unsafe { GetModuleHandleW(None) }.ok()?
    };
    let hinstance = HINSTANCE(hmodule.0);

    let font_regular = OwnedFont::segoe_ui(scale_px(13, dpi), 400);
    let font_bold = OwnedFont::segoe_ui(scale_px(13, dpi), 600);
    let brush_bg = OwnedBrush::solid(COLOR_MENU_BG);
    let brush_hover = OwnedBrush::solid(COLOR_MENU_HOVER);
    let brush_sep = OwnedBrush::solid(COLOR_MENU_SEP);
    let pen_border = OwnedPen::solid(scale_px(1, dpi).max(1), COLOR_MENU_BORDER);
    let pen_check = OwnedPen::solid(scale_px(1, dpi).max(1), COLOR_MENU_CHECK);
    let pen_check_selected = OwnedPen::solid(scale_px(2, dpi).max(1), COLOR_MENU_CHECK_SELECTED);

    let pad = scale_px(5, dpi);
    let gap = scale_px(2, dpi);
    let item_h = scale_px(30, dpi);
    let sep_h = scale_px(9, dpi);
    let text_left = scale_px(30, dpi);
    let text_right = scale_px(12, dpi);
    let label_width = measure_menu_label_width(&items, &font_regular, &font_bold);
    let width = (text_left + label_width + text_right + pad * 2).max(scale_px(196, dpi));
    let mut rects = Vec::with_capacity(items.len());
    let mut y = pad;
    for (idx, item) in items.iter().enumerate() {
        let h = if item.is_separator { sep_h } else { item_h };
        rects.push(RECT {
            left: pad,
            top: y,
            right: width - pad,
            bottom: y + h,
        });
        y += h;
        if idx + 1 < items.len() {
            y += gap;
        }
    }
    let height = y + pad;

    let state = RefCell::new(TrayMenuPopupState {
        items,
        rects,
        dpi,
        width,
        height,
        hovered: None,
        chosen: None,
        done: false,
        font_regular,
        font_bold,
        brush_bg,
        brush_hover,
        brush_sep,
        pen_border,
        pen_check,
        pen_check_selected,
    });

    // Keep the popup on the current monitor's work area, opening toward the cursor
    // (flipping left/up when the tray is near the screen edge).
    // SAFETY: `MonitorFromPoint` and `GetMonitorInfoW` query the monitor under the cursor.
    let work = unsafe {
        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            info.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: pt.x + width,
                bottom: pt.y + height,
            }
        }
    };
    let mut x = if pt.x + width > work.right {
        pt.x - width
    } else {
        pt.x
    };
    let mut y_pos = if pt.y + height > work.bottom {
        pt.y - height
    } else {
        pt.y
    };
    x = x.clamp(work.left, (work.right - width).max(work.left));
    y_pos = y_pos.clamp(work.top, (work.bottom - height).max(work.top));

    let class_id = NEXT_MENU_CLASS_ID.fetch_add(1, Ordering::Relaxed);
    let class_name_wide = encode_wide(&format!("DaiblosTrayMenuPopup_{class_id}"));
    // SAFETY: Standard arrow cursor for the popup menu class.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default();
    let wc = WNDCLASSW {
        style: CS_DROPSHADOW,
        lpfnWndProc: Some(tray_menu_wnd_proc),
        hInstance: hinstance,
        hCursor: cursor,
        lpszClassName: PCWSTR::from_raw(class_name_wide.as_ptr()),
        ..Default::default()
    };
    // SAFETY: `wc` holds a valid `tray_menu_wnd_proc` and NUL-terminated UTF-16 class name.
    let atom = unsafe { RegisterClassW(&wc) };
    if atom == 0 {
        return None;
    }
    // SAFETY: `class_name_wide` was just registered against `hinstance`.
    let class_guard = unsafe { WindowClassGuard::new(class_name_wide, hinstance) };

    // SAFETY: Creating the hidden-until-shown layered-style popup window with our registered class.
    let raw_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class_guard.as_pcwstr(),
            PCWSTR::null(),
            WS_POPUP,
            x,
            y_pos,
            width,
            height,
            None,
            None,
            Some(hinstance),
            None,
        )
    }
    .ok()?;
    // SAFETY: `raw_hwnd` was just created on this thread and is owned by `OwnedHwnd`.
    let hwnd = unsafe { OwnedHwnd::from_raw(raw_hwnd) };

    let state_ptr = (&state) as *const RefCell<TrayMenuPopupState> as isize;
    // SAFETY: `state` lives on this stack frame and outlives `hwnd` (declared later; dropped first).
    unsafe {
        let _ = SetWindowLongPtrW(hwnd.raw(), GWLP_USERDATA, state_ptr);
    }

    // Rounded window region matching the Apple 14px menu corner radius.
    let radius = scale_px(14, dpi);
    // SAFETY: Creates a region used for the popup window shape.
    let rgn = unsafe { CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2) };
    if !rgn.0.is_null() {
        // SAFETY: On success `SetWindowRgn` takes ownership of the region; otherwise delete it.
        let result = unsafe { SetWindowRgn(hwnd.raw(), Some(rgn), true) };
        if result == 0 {
            // SAFETY: Region was not adopted by the window.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(rgn.0));
            }
        }
    }

    // SAFETY: Show and activate the popup, then capture the mouse so clicks outside dismiss it.
    unsafe {
        let _ = ShowWindow(hwnd.raw(), SW_SHOW);
        let _ = SetForegroundWindow(hwnd.raw());
        let _ = SetFocus(Some(hwnd.raw()));
        SetCapture(hwnd.raw());
    }

    let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
    loop {
        if state.borrow().done {
            break;
        }
        // SAFETY: Standard modal message pump for the popup window on this thread.
        let ret = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if ret.0 <= 0 {
            break;
        }
        // SAFETY: Dispatch the message we just retrieved.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    let chosen_id = {
        let st = state.borrow();
        st.chosen
            .and_then(|idx| st.items.get(idx))
            .map(|item| item.id)
    };
    // SAFETY: Release the capture taken when the popup opened.
    let _ = unsafe { ReleaseCapture() };
    drop(hwnd);
    drop(class_guard);
    chosen_id.and_then(tray_command_for_id)
}

fn encode_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_registers_updates_polls_and_removes_cleanly() {
        // On interactive Windows desktops `Shell_NotifyIconW` succeeds; tolerate headless sessions
        // where explorer taskbar is absent while still exercising the full lifecycle when present.
        if let Ok(mut tray) = SystemTrayIcon::new("daiblos test") {
            tray.update_status(true, false, "daiblos paused");
            assert!(tray.poll_commands().is_empty());
        }
    }

    #[test]
    fn a_left_click_asks_for_the_window_once_even_when_doubled() {
        use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
        let Ok(mut tray) = SystemTrayIcon::new_with_ui("daiblos click test") else {
            return;
        };
        for event in [WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_LBUTTONUP] {
            // SAFETY: The tray's own message window, on its own thread.
            unsafe {
                SendMessageW(
                    tray.hwnd.raw(),
                    WM_TRAY_CALLBACK,
                    Some(WPARAM(0)),
                    Some(LPARAM(event as isize)),
                );
            }
        }
        assert_eq!(tray.poll_commands(), [TrayCommand::OpenUi]);
    }

    #[test]
    fn dark_tray_menu_items_reflect_ui_pause_and_mute_state() {
        let with_playlists = build_menu_items(true, false, false, true, &TrayLabels::default());
        assert_eq!(with_playlists.len(), 9);
        assert_eq!(with_playlists[5].id, CMD_NEXT_PLAYLIST);
        let items = build_menu_items(true, true, true, false, &TrayLabels::default());
        assert_eq!(items.len(), 8);
        assert_eq!(items[0].id, CMD_OPEN_UI);
        assert!(items[0].is_primary);
        assert!(items[1].is_separator);
        assert_eq!(items[2].id, CMD_TOGGLE_PAUSE);
        assert!(items[2].checked);
        assert_eq!(items[3].id, CMD_TOGGLE_MUTE);
        assert!(items[3].checked);
        assert_eq!(items[4].id, CMD_NEXT_WALLPAPER);
        assert_eq!(items[7].id, CMD_EXIT);
    }

    #[test]
    fn tray_labels_default_to_english_and_accept_localized_overrides() {
        let defaults = TrayLabels::default();
        assert_eq!(defaults.open_ui, "Open daiblos");
        assert_eq!(defaults.pause, "Pause");
        assert_eq!(defaults.resume, "Resume");
        assert_eq!(defaults.mute, "Mute");
        assert_eq!(defaults.unmute, "Unmute");
        assert_eq!(defaults.next_wallpaper, "Next Wallpaper");
        assert_eq!(defaults.reload, "Reload");
        assert_eq!(defaults.exit, "Exit");

        let localized = TrayLabels {
            open_ui: "打开 daiblos".to_string(),
            pause: "暂停".to_string(),
            resume: "继续".to_string(),
            mute: "静音".to_string(),
            unmute: "取消静音".to_string(),
            next_wallpaper: "下一张壁纸".to_string(),
            next_playlist: "下一个播放列表".to_string(),
            reload: "重新加载".to_string(),
            exit: "退出".to_string(),
        };
        let items = build_menu_items(true, false, false, false, &localized);
        assert_eq!(items[0].label, encode_wide("打开 daiblos"));
        assert_eq!(items[2].label, encode_wide("暂停"));
        assert_eq!(items[3].label, encode_wide("静音"));
        assert_eq!(items[4].label, encode_wide("下一张壁纸"));
        assert_eq!(items[5].label, encode_wide("重新加载"));
        assert_eq!(items[7].label, encode_wide("退出"));
    }
}
