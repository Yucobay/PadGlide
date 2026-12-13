use std::path::Path;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_INSUFFICIENT_BUFFER, GetLastError, HANDLE, NO_ERROR,
    RECT, SetLastError,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow,
    GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsZoomed, WS_CAPTION,
};
use windows::core::{BOOL, Error, PCWSTR, PWSTR};

use crate::logic::Rect;
use crate::logic::rules::ForegroundWindow;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(
        mutex_attributes: *const core::ffi::c_void,
        initial_owner: BOOL,
        name: PCWSTR,
    ) -> HANDLE;
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is a valid Win32 kernel handle owned by this wrapper.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

/// Guard holding a named Win32 mutex to ensure only one instance of PadGlide runs.
pub struct SingleInstance {
    _handle: OwnedHandle,
}

impl SingleInstance {
    /// Acquires the single-instance named mutex (`Local\PadGlide-single-instance`).
    ///
    /// Returns `Ok(None)` when another copy is already running.
    pub fn acquire() -> Result<Option<Self>, String> {
        Self::acquire_named("Local\\PadGlide-single-instance")
    }

    fn acquire_named(mutex_name: &str) -> Result<Option<Self>, String> {
        let wide: Vec<u16> = mutex_name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: Clearing the calling thread's last-error code has no memory safety invariants.
        unsafe { SetLastError(NO_ERROR) };
        // SAFETY: `wide` is null-terminated UTF-16 and null attributes select default security.
        let handle = unsafe {
            CreateMutexW(
                core::ptr::null(),
                BOOL::from(false),
                PCWSTR(wide.as_ptr()),
            )
        };
        if handle.is_invalid() {
            return Err(format!("CreateMutexW failed: {}", Error::from_thread()));
        }
        let guard = OwnedHandle(handle);
        // SAFETY: `GetLastError` reads the calling thread's last-error code set by `CreateMutexW`.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            return Ok(None);
        }
        Ok(Some(Self { _handle: guard }))
    }
}

/// Collects metadata about the current foreground window, or `None` if there is none.
pub fn foreground_window() -> Option<ForegroundWindow> {
    // SAFETY: `GetForegroundWindow` takes no arguments and returns a handle or null.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return None;
    }

    let exe = process_exe_name(hwnd);

    let mut win_rect = RECT::default();
    // SAFETY: `win_rect` is a valid mutable `RECT` on the stack for `GetWindowRect` to populate.
    let area = if unsafe { GetWindowRect(hwnd, &mut win_rect) }.is_ok() {
        rect_from_win(win_rect)
    } else {
        Rect::default()
    };

    // SAFETY: `MonitorFromWindow` accepts any `HWND` and `MONITOR_DEFAULTTONEAREST`.
    let monitor_handle = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut monitor_info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `monitor_info` has `cbSize` initialized and is writable for `GetMonitorInfoW`.
    let monitor = if unsafe { GetMonitorInfoW(monitor_handle, &mut monitor_info) }.as_bool() {
        rect_from_win(monitor_info.rcMonitor)
    } else {
        Rect::default()
    };

    // SAFETY: `GetWindowLongW` with `GWL_STYLE` safely reads the window style flags.
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    let has_caption = (style & WS_CAPTION.0) == WS_CAPTION.0;

    // SAFETY: `IsZoomed` only reads the state of the window.
    let is_maximized = unsafe { IsZoomed(hwnd) }.as_bool();

    // SAFETY: `GetShellWindow` and `GetDesktopWindow` take no pointers and return `HWND` handles.
    let (shell, desktop) = unsafe { (GetShellWindow(), GetDesktopWindow()) };
    let is_desktop = hwnd == shell
        || hwnd == desktop
        || matches!(window_class_name(hwnd).as_str(), "Progman" | "WorkerW");

    Some(ForegroundWindow {
        exe,
        area,
        monitor,
        has_caption,
        is_maximized,
        is_desktop,
    })
}

fn process_exe_name(hwnd: windows::Win32::Foundation::HWND) -> String {
    let mut pid = 0u32;
    // SAFETY: `pid` is a valid mutable `u32` on the stack for `GetWindowThreadProcessId`.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return String::new();
    }

    // SAFETY: `OpenProcess` with `PROCESS_QUERY_LIMITED_INFORMATION` returns an owned handle or error.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return String::new();
    };
    let _guard = OwnedHandle(handle);

    let mut buf = vec![0u16; 512];
    loop {
        let mut len = buf.len() as u32;
        // SAFETY: `handle` is an open process handle and `buf` is a writable UTF-16 slice of `len` elements.
        let result = unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
        };
        if result.is_ok() {
            let full_path = String::from_utf16_lossy(&buf[..len as usize]);
            return file_name_from_path(&full_path);
        }
        // SAFETY: `GetLastError` reads the calling thread's last-error code.
        if unsafe { GetLastError() } == ERROR_INSUFFICIENT_BUFFER && buf.len() < 32768 {
            buf.resize(buf.len() * 2, 0);
        } else {
            return String::new();
        }
    }
}

fn window_class_name(hwnd: windows::Win32::Foundation::HWND) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: `buf` is a valid mutable UTF-16 buffer for `GetClassNameW`.
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

fn file_name_from_path(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_owned()
}

fn rect_from_win(rect: RECT) -> Rect {
    Rect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_exe_file_name_from_windows_path() {
        assert_eq!(
            file_name_from_path("C:\\Windows\\System32\\notepad.exe"),
            "notepad.exe"
        );
        assert_eq!(file_name_from_path("game.exe"), "game.exe");
        assert_eq!(file_name_from_path(""), "");
    }

    #[test]
    fn converts_win32_rect() {
        let win = RECT {
            left: -10,
            top: 20,
            right: 1910,
            bottom: 1060,
        };
        assert_eq!(
            rect_from_win(win),
            Rect {
                left: -10,
                top: 20,
                right: 1910,
                bottom: 1060,
            }
        );
    }

    #[test]
    fn single_instance_blocks_second_acquire_and_releases_on_drop() {
        let name = format!("Local\\PadGlide-test-{}", std::process::id());
        let first = SingleInstance::acquire_named(&name).expect("first acquire should succeed");
        assert!(first.is_some());
        let second = SingleInstance::acquire_named(&name).expect("second acquire should succeed");
        assert!(second.is_none());
        drop(first);
        let third = SingleInstance::acquire_named(&name).expect("third acquire should succeed");
        assert!(third.is_some());
    }
}
