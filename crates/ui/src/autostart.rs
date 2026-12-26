//! Windows auto-start manager using a native per-user Task Scheduler logon task
//! (`\daiblos`) so the manager starts immediately after the user signs in.
//!
//! The scheduled task is created through the Task Scheduler COM API (no
//! `schtasks.exe` process and no generated XML). A legacy
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` entry is still supported
//! as a fallback for migration and for systems where task registration fails.
//!
//! Auto-start is never modified unless the user explicitly toggles
//! **Start with Windows** in Settings and saves, except that an existing enabled
//! entry is migrated/repaired to point at the current executable.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{VARIANT_FALSE, VARIANT_TRUE};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ILogonTrigger, ITaskService, TASK_ACTION_EXEC, TASK_CREATE_OR_UPDATE,
    TASK_INSTANCES_IGNORE_NEW, TASK_LOGON_INTERACTIVE_TOKEN, TASK_RUNLEVEL_LUA, TASK_TRIGGER_LOGON,
    TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Interface, PCWSTR};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE_NAME: &str = "daiblos";
const TASK_PATH: &str = r"\daiblos";

/// RAII wrapper around an opened Win32 `HKEY`.
struct OwnedRegKey(HKEY);

impl Drop for OwnedRegKey {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was successfully opened by `RegOpenKeyExW` and is owned here.
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

/// RAII guard for COM initialization on the calling thread.
struct ComInitGuard {
    initialized: bool,
}

impl ComInitGuard {
    fn init() -> Self {
        // SAFETY: `CoInitializeEx` is safe to call on any thread; `RPC_E_CHANGED_MODE` returns
        // an error and is intentionally treated as already-initialized on the caller's apartment.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            initialized: hr.is_ok(),
        }
    }
}

impl Drop for ComInitGuard {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: Paired with a successful `CoInitializeEx` on this thread.
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn encode_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn normalized_exe_path(exe_path: &Path) -> String {
    let raw = exe_path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

/// Formats the quoted Windows command line launching `exe_path` directly into the tray,
/// stripping any Windows extended-length `\\?\` prefix that Explorer's `Run` handler rejects.
#[must_use]
pub fn format_autostart_command(exe_path: &Path) -> String {
    format!("\"{}\" --minimized", normalized_exe_path(exe_path))
}

fn current_user_account() -> Option<String> {
    let user = std::env::var("USERNAME").ok()?;
    if user.trim().is_empty() {
        return None;
    }
    match std::env::var("USERDOMAIN") {
        Ok(domain) if !domain.trim().is_empty() => Some(format!("{domain}\\{user}")),
        _ => Some(user),
    }
}

fn with_task_service<T>(f: impl FnOnce(&ITaskService) -> Result<T, String>) -> Result<T, String> {
    let _com = ComInitGuard::init();
    // SAFETY: `TaskScheduler` is the registered CLSID for `ITaskService` and COM is initialized
    // above for this thread.
    let service: ITaskService =
        unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER) }
            .map_err(|err| format!("Failed to create Task Scheduler COM service: {err:?}"))?;
    let empty = VARIANT::default();
    // SAFETY: `service` is a valid COM interface and empty VARIANTs select the local task
    // service under the current user's interactive token.
    unsafe { service.Connect(&empty, &empty, &empty, &empty) }
        .map_err(|err| format!("Failed to connect to Task Scheduler service: {err:?}"))?;
    f(&service)
}

#[derive(Debug, Clone)]
struct ScheduledTaskInfo {
    enabled: bool,
    command: String,
}

fn read_scheduled_task() -> Option<ScheduledTaskInfo> {
    with_task_service(|service| {
        // SAFETY: `service` is connected and the root folder path is a valid BSTR.
        let root = unsafe { service.GetFolder(&BSTR::from("\\")) }
            .map_err(|err| format!("Failed to open Task Scheduler root folder: {err:?}"))?;
        // SAFETY: `root` is a valid task folder and `TASK_PATH` is a NUL-safe BSTR.
        let task = match unsafe { root.GetTask(&BSTR::from(TASK_PATH)) } {
            Ok(task) => task,
            Err(_) => return Ok(None),
        };
        // SAFETY: `task` is a valid registered task returned by Task Scheduler.
        let enabled = unsafe { task.Enabled() }.is_ok_and(|value| value.0 != 0);
        // SAFETY: `task` is a valid registered task; its definition remains owned by the caller.
        let definition = unsafe { task.Definition() }
            .map_err(|err| format!("Failed to read scheduled-task definition: {err:?}"))?;
        // SAFETY: `definition` is a valid task definition owned by the caller.
        let actions = unsafe { definition.Actions() }
            .map_err(|err| format!("Failed to read scheduled-task actions: {err:?}"))?;
        // SAFETY: `actions` is a valid collection and task action indexes are 1-based.
        let action = unsafe { actions.get_Item(1) }
            .map_err(|err| format!("Failed to read scheduled-task action: {err:?}"))?;
        // The action created by this module is an executable action; `cast` uses COM
        // QueryInterface and returns an error instead of an invalid interface.
        let exec: IExecAction = action
            .cast()
            .map_err(|err| format!("Scheduled task has a non-exec action: {err:?}"))?;
        let mut path = BSTR::new();
        // SAFETY: `exec` is a valid IExecAction and `path` receives an owned BSTR result.
        unsafe { exec.Path(&mut path) }
            .map_err(|err| format!("Failed to read scheduled-task executable path: {err:?}"))?;
        let mut arguments = BSTR::new();
        // SAFETY: `exec` is a valid IExecAction and `arguments` receives an owned BSTR result.
        if let Err(err) = unsafe { exec.Arguments(&mut arguments) } {
            tracing::warn!(error = ?err, "failed to read scheduled-task arguments; assuming none");
        }
        let path = String::from_utf16_lossy(&path);
        let arguments = String::from_utf16_lossy(&arguments);
        let command = if arguments.trim().is_empty() {
            format!("\"{path}\"")
        } else {
            format!("\"{path}\" {arguments}")
        };
        Ok(Some(ScheduledTaskInfo { enabled, command }))
    })
    .ok()
    .flatten()
}

fn create_scheduled_task(exe_path: &Path) -> Result<(), String> {
    let exe = normalized_exe_path(exe_path);
    with_task_service(|service| {
        // SAFETY: `service` is connected and the root folder path is a valid BSTR.
        let root = unsafe { service.GetFolder(&BSTR::from("\\")) }
            .map_err(|err| format!("Failed to open Task Scheduler root folder: {err:?}"))?;
        // SAFETY: `NewTask(0)` allocates a fresh task definition owned by this scope.
        let definition = unsafe { service.NewTask(0) }
            .map_err(|err| format!("Failed to create scheduled-task definition: {err:?}"))?;

        // SAFETY: `definition` is a valid task definition.
        let registration = unsafe { definition.RegistrationInfo() }
            .map_err(|err| format!("Failed to read scheduled-task registration info: {err:?}"))?;
        // SAFETY: `registration` is a valid registration-info interface.
        let _ = unsafe {
            registration.SetDescription(&BSTR::from(
                "Starts daiblos immediately after Windows sign-in",
            ))
        };

        // SAFETY: `definition` is a valid task definition.
        let settings = unsafe { definition.Settings() }
            .map_err(|err| format!("Failed to read scheduled-task settings: {err:?}"))?;
        // SAFETY: `settings` is a valid settings interface and all values are valid for it.
        unsafe {
            settings
                .SetEnabled(VARIANT_TRUE)
                .and_then(|()| settings.SetDisallowStartIfOnBatteries(VARIANT_FALSE))
                .and_then(|()| settings.SetStopIfGoingOnBatteries(VARIANT_FALSE))
                .and_then(|()| settings.SetMultipleInstances(TASK_INSTANCES_IGNORE_NEW))
                .and_then(|()| settings.SetExecutionTimeLimit(&BSTR::from("PT0S")))
                .and_then(|()| settings.SetStartWhenAvailable(VARIANT_TRUE))
        }
        .map_err(|err| format!("Failed to configure scheduled-task settings: {err:?}"))?;

        // SAFETY: `definition` is a valid task definition.
        let principal = unsafe { definition.Principal() }
            .map_err(|err| format!("Failed to read scheduled-task principal: {err:?}"))?;
        // SAFETY: Interactive-token/LUA are valid values for a per-user task principal.
        unsafe {
            principal
                .SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)
                .and_then(|()| principal.SetRunLevel(TASK_RUNLEVEL_LUA))
        }
        .map_err(|err| format!("Failed to configure scheduled-task principal: {err:?}"))?;

        // SAFETY: `definition` is a valid task definition.
        let triggers = unsafe { definition.Triggers() }
            .map_err(|err| format!("Failed to read scheduled-task triggers: {err:?}"))?;
        // SAFETY: `triggers` is a valid collection and `TASK_TRIGGER_LOGON` is a valid trigger.
        let trigger = unsafe { triggers.Create(TASK_TRIGGER_LOGON) }
            .map_err(|err| format!("Failed to create logon trigger: {err:?}"))?;
        // A logon trigger supports the ILogonTrigger interface; `cast` performs
        // QueryInterface and fails cleanly if the returned trigger is another type.
        let logon: ILogonTrigger = trigger
            .cast()
            .map_err(|err| format!("Failed to access logon trigger: {err:?}"))?;
        // SAFETY: `logon` is a valid ILogonTrigger; `PT0S` requests no startup delay.
        unsafe {
            logon
                .SetEnabled(VARIANT_TRUE)
                .and_then(|()| logon.SetDelay(&BSTR::from("PT0S")))
        }
        .map_err(|err| format!("Failed to configure logon trigger: {err:?}"))?;
        if let Some(user) = current_user_account() {
            // SAFETY: `logon` is a valid ILogonTrigger and `user` is a valid UTF-16 BSTR.
            if let Err(err) = unsafe { logon.SetUserId(&BSTR::from(user.as_str())) } {
                tracing::warn!(
                    error = %err,
                    "failed to scope logon trigger to current user; it will fire for any logon"
                );
            }
        }

        // SAFETY: `definition` is a valid task definition.
        let actions = unsafe { definition.Actions() }
            .map_err(|err| format!("Failed to read scheduled-task actions: {err:?}"))?;
        // SAFETY: `actions` is a valid action collection and `TASK_ACTION_EXEC` is supported.
        let action = unsafe { actions.Create(TASK_ACTION_EXEC) }
            .map_err(|err| format!("Failed to create scheduled-task action: {err:?}"))?;
        // An executable action supports IExecAction; `cast` performs QueryInterface.
        let exec: IExecAction = action
            .cast()
            .map_err(|err| format!("Failed to access executable action: {err:?}"))?;
        // SAFETY: `exec` is a valid IExecAction and both strings are valid UTF-16 BSTRs.
        unsafe {
            exec.SetPath(&BSTR::from(exe.as_str()))
                .and_then(|()| exec.SetArguments(&BSTR::from("--minimized")))
        }
        .map_err(|err| format!("Failed to configure scheduled-task action: {err:?}"))?;

        let empty = VARIANT::default();
        // SAFETY: `root` is the root task folder, `definition` is fully configured, the empty
        // user/password/SDDL VARIANTs pair with the interactive-token logon type, and
        // `TASK_CREATE_OR_UPDATE.0` is the documented creation/update flag.
        unsafe {
            root.RegisterTaskDefinition(
                &BSTR::from(TASK_PATH),
                &definition,
                TASK_CREATE_OR_UPDATE.0,
                &empty,
                &empty,
                TASK_LOGON_INTERACTIVE_TOKEN,
                &empty,
            )
        }
        .map_err(|err| format!("Failed to register scheduled task {TASK_PATH}: {err:?}"))?;
        tracing::info!(task = %TASK_PATH, %exe, "enabled Windows Task Scheduler auto-start task");
        Ok(())
    })
}

fn delete_scheduled_task() -> Result<(), String> {
    with_task_service(|service| {
        // SAFETY: `service` is connected and the root folder path is a valid BSTR.
        let root = unsafe { service.GetFolder(&BSTR::from("\\")) }
            .map_err(|err| format!("Failed to open Task Scheduler root folder: {err:?}"))?;
        // SAFETY: `root` is a valid task folder and `TASK_PATH` is a NUL-safe BSTR.
        let result = unsafe { root.DeleteTask(&BSTR::from(TASK_PATH), 0) };
        match result {
            Ok(()) => {
                tracing::info!(task = %TASK_PATH, "disabled Windows Task Scheduler auto-start task");
                Ok(())
            }
            // ERROR_FILE_NOT_FOUND (HRESULT_FROM_WIN32(2)) means the task is already gone.
            Err(err) if err.code().0 == 0x8007_0002_u32 as i32 => Ok(()),
            Err(err) => Err(format!(
                "Failed to delete scheduled task {TASK_PATH}: {err:?}"
            )),
        }
    })
}

fn read_registry_run_command() -> Option<String> {
    let subkey = encode_wide(RUN_SUBKEY);
    let mut raw = HKEY::default();
    // SAFETY: `subkey` is NUL-terminated UTF-16 and `raw` receives the opened key handle.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_QUERY_VALUE,
            &mut raw,
        )
    };
    if status.is_err() {
        return None;
    }
    let key = OwnedRegKey(raw);
    let name = encode_wide(VALUE_NAME);
    let mut byte_len = 0u32;
    // SAFETY: Querying value presence/size with `None` data pointer is documented Win32 behavior.
    let q = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name.as_ptr()),
            None,
            None,
            None,
            Some(&mut byte_len),
        )
    };
    if q.is_err() || byte_len <= 2 || byte_len > 32 * 1024 {
        return None;
    }
    let mut wide = vec![0u16; (byte_len as usize).div_ceil(2)];
    // SAFETY: `wide` holds at least `byte_len` writable bytes for the `REG_SZ` string.
    let q2 = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name.as_ptr()),
            None,
            None,
            Some(wide.as_mut_ptr().cast::<u8>()),
            Some(&mut byte_len),
        )
    };
    if q2.is_err() {
        return None;
    }
    let len_u16 = (byte_len as usize / 2).min(wide.len());
    let s = String::from_utf16_lossy(&wide[..len_u16]);
    let trimmed = s.trim_end_matches('\0').trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Extracts the executable path from a Windows command line such as
/// `"C:\Users\Alice\AppData\Local\daiblos\daiblos.exe" --minimized`.
fn extract_exe_path_from_run_command(cmd: &str) -> Option<PathBuf> {
    let trimmed = cmd.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let exe = rest[..end].trim();
        (!exe.is_empty()).then(|| PathBuf::from(exe))
    } else {
        let first = trimmed.split_whitespace().next()?;
        (!first.is_empty()).then(|| PathBuf::from(first))
    }
}

/// Returns `true` when Windows Task Manager's `StartupApproved\Run` binary flag marks the item
/// disabled (first byte odd, e.g. `0x03`, `0x05`; even values such as `0x02` mean enabled).
fn is_startup_approved_bytes_disabled(bytes: &[u8]) -> bool {
    bytes.first().is_some_and(|&b| (b & 1) == 1)
}

/// Read-only check of Windows Task Manager's `StartupApproved\Run` flag.
/// Never modifies or deletes `StartupApproved` keys (which AV heuristics flag as persistence tampering).
fn is_startup_approved_disabled() -> bool {
    let subkey = encode_wide(STARTUP_APPROVED_SUBKEY);
    let mut raw = HKEY::default();
    // SAFETY: `subkey` is NUL-terminated UTF-16 and `raw` receives the opened key handle.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_QUERY_VALUE,
            &mut raw,
        )
    };
    if status.is_err() {
        return false;
    }
    let key = OwnedRegKey(raw);
    let name = encode_wide(VALUE_NAME);
    let mut buf = [0u8; 32];
    let mut byte_len = buf.len() as u32;
    // SAFETY: `buf` is a valid 32-byte writable buffer for `StartupApproved\Run` binary data.
    let q = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut byte_len),
        )
    };
    q.is_ok() && is_startup_approved_bytes_disabled(&buf[..(byte_len as usize).min(buf.len())])
}

/// Returns `true` when Windows Task Manager has disabled our legacy `HKCU\...\Run` entry.
/// A scheduled task takes precedence over any stale legacy `StartupApproved\Run` flag.
pub fn is_task_manager_startup_disabled() -> bool {
    if read_scheduled_task().is_some() {
        return false;
    }
    is_startup_approved_disabled()
}

fn is_scheduled_task_enabled() -> bool {
    let Some(task) = read_scheduled_task() else {
        return false;
    };
    task.enabled
        && extract_exe_path_from_run_command(&task.command).is_some_and(|path| path.is_file())
}

fn is_registry_run_enabled() -> bool {
    let Some(cmd) = read_registry_run_command() else {
        return false;
    };
    if is_startup_approved_disabled() {
        return false;
    }
    extract_exe_path_from_run_command(&cmd).is_some_and(|path| path.is_file())
}

fn set_registry_run_enabled(enabled: bool, exe_path: Option<&Path>) -> Result<(), String> {
    let subkey = encode_wide(RUN_SUBKEY);
    let mut raw = HKEY::default();
    // SAFETY: `subkey` is NUL-terminated UTF-16; `RegCreateKeyExW` opens or creates `HKCU\...\Run`.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut raw,
            None,
        )
    };
    if status.is_err() {
        return Err(format!("Failed to open HKCU Run registry key: {status:?}"));
    }
    let key = OwnedRegKey(raw);
    let name = encode_wide(VALUE_NAME);

    if enabled {
        let exe = exe_path.ok_or_else(|| "missing executable path".to_string())?;
        let cmd = format_autostart_command(exe);
        let wide = encode_wide(&cmd);
        let bytes =
            // SAFETY: `wide` is a valid aligned `Vec<u16>` slice reinterpreted as little-endian bytes for `REG_SZ`.
            unsafe { std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
        // SAFETY: `key.0` is open with `KEY_SET_VALUE`, `name` is NUL-terminated, and `bytes` is NUL-terminated UTF-16.
        let res =
            unsafe { RegSetValueExW(key.0, PCWSTR(name.as_ptr()), Some(0), REG_SZ, Some(bytes)) };
        if res.is_err() {
            return Err(format!(
                "Failed to write HKCU Run auto-start entry: {res:?}"
            ));
        }
        tracing::info!(cmd = %cmd, "enabled Windows HKCU Run auto-start entry");
    } else {
        // SAFETY: `key.0` is open with `KEY_SET_VALUE` and `name` is NUL-terminated UTF-16.
        let res = unsafe { RegDeleteValueW(key.0, PCWSTR(name.as_ptr())) };
        // Deleting a non-existent value (`ERROR_FILE_NOT_FOUND = 2`) is already disabled.
        if res.is_err() && res.0 != 2 {
            return Err(format!(
                "Failed to remove HKCU Run auto-start entry: {res:?}"
            ));
        }
        tracing::info!("disabled Windows HKCU Run auto-start entry");
    }
    Ok(())
}

/// Returns `true` if the scheduled logon task is enabled and points to an existing executable.
/// When no scheduled task exists, falls back to checking the legacy
/// `HKCU\...\Run\daiblos` entry.
#[must_use]
pub fn is_autostart_enabled() -> bool {
    if let Some(task) = read_scheduled_task() {
        return task.enabled
            && extract_exe_path_from_run_command(&task.command).is_some_and(|path| path.is_file());
    }
    is_registry_run_enabled()
}

/// Reconciles the displayed auto-start toggle with live Windows auto-start state on launch.
///
/// Existing enabled entries are migrated from the legacy `HKCU\...\Run` key to the
/// immediate logon scheduled task and repaired if their previous `.exe` path was deleted
/// (e.g. after moving a portable build). No entry is created from scratch on startup,
/// and a scheduled task explicitly disabled by the user is left disabled.
pub fn reconcile_autostart_on_launch() -> bool {
    let current_exe = std::env::current_exe().ok();

    if let Some(task) = read_scheduled_task() {
        if !task.enabled {
            return false;
        }
        let exe_ok =
            extract_exe_path_from_run_command(&task.command).is_some_and(|path| path.is_file());
        if !exe_ok {
            if let Some(exe) = current_exe.as_deref()
                && create_scheduled_task(exe).is_ok()
            {
                let _ = set_registry_run_enabled(false, None);
                return is_scheduled_task_enabled();
            }
            return false;
        }
        // Remove a leftover legacy Run value so it cannot race with the scheduled task.
        if read_registry_run_command().is_some() {
            let _ = set_registry_run_enabled(false, None);
        }
        return true;
    }

    let Some(existing) = read_registry_run_command() else {
        return false;
    };
    if is_startup_approved_disabled() {
        return false;
    }
    let existing_ok =
        extract_exe_path_from_run_command(&existing).is_some_and(|path| path.is_file());
    let Some(current_exe) = current_exe else {
        return existing_ok;
    };

    if create_scheduled_task(&current_exe).is_ok() {
        let _ = set_registry_run_enabled(false, None);
        return is_scheduled_task_enabled();
    }

    if !existing_ok {
        let _ = set_registry_run_enabled(true, Some(&current_exe));
        return is_registry_run_enabled();
    }
    existing_ok
}

/// Enables or disables automatic startup for the current `daiblos` executable.
///
/// Enabling registers the immediate logon Task Scheduler task and removes the legacy
/// `HKCU\...\Run` value; if task registration fails, the legacy Run entry is used as a
/// fallback. Disabling removes both.
pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe()
            .map_err(|err| format!("Failed to locate daiblos executable path: {err}"))?;
        match create_scheduled_task(&exe) {
            Ok(()) => {
                if let Err(err) = set_registry_run_enabled(false, None) {
                    tracing::warn!(
                        error = %err,
                        "failed to remove legacy HKCU Run auto-start entry after enabling scheduled task"
                    );
                }
                Ok(())
            }
            Err(task_err) => {
                tracing::warn!(
                    error = %task_err,
                    "failed to register Windows Task Scheduler auto-start; falling back to HKCU Run"
                );
                set_registry_run_enabled(true, Some(&exe)).map_err(|run_err| {
                    format!("{task_err}; fallback HKCU Run entry also failed: {run_err}")
                })
            }
        }
    } else {
        let task_result = delete_scheduled_task();
        let run_result = set_registry_run_enabled(false, None);
        task_result?;
        run_result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_quoted_minimized_autostart_command() {
        let cmd = format_autostart_command(Path::new(r"C:\Program Files\daiblos\daiblos-ui.exe"));
        assert_eq!(
            cmd,
            r#""C:\Program Files\daiblos\daiblos-ui.exe" --minimized"#
        );
        let verbatim = format_autostart_command(Path::new(
            r"\\?\C:\Users\Test\AppData\Local\Programs\daiblos\daiblos.exe",
        ));
        assert_eq!(
            verbatim,
            r#""C:\Users\Test\AppData\Local\Programs\daiblos\daiblos.exe" --minimized"#
        );
    }

    #[test]
    fn read_only_autostart_query_succeeds_without_modifying_registry() {
        let _ = is_autostart_enabled();
    }

    #[test]
    fn parses_quoted_run_command_and_startup_approved_flags() {
        assert_eq!(
            extract_exe_path_from_run_command(
                r#""C:\Users\Alice\AppData\Local\daiblos\daiblos.exe" --minimized"#
            ),
            Some(PathBuf::from(
                r"C:\Users\Alice\AppData\Local\daiblos\daiblos.exe"
            ))
        );
        assert!(!is_startup_approved_bytes_disabled(&[2, 0, 0, 0]));
        assert!(is_startup_approved_bytes_disabled(&[3, 0, 0, 0]));
        assert!(is_startup_approved_bytes_disabled(&[5, 0, 0, 0]));
    }
}
