use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleBitmap,
    CreateCompatibleDC, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FW_MEDIUM,
    FillRect, GetMonitorInfoW, GetStockObject, HBRUSH, HDC, HGDIOBJ, InvalidateRect,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, NULL_PEN, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, RoundRect, SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetClientRect, GetWindowLongPtrW, HICON, HWND_TOPMOST, IDC_ARROW, LoadCursorW,
    MA_NOACTIVATE, MSG, PM_REMOVE, PeekMessageW, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_MOUSEACTIVATE, WM_NCDESTROY, WM_PAINT, WNDCLASSEXW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::PCWSTR;

use crate::logic::Rect;
use crate::logic::keyboard::{Key, KeyKind, Keyboard, placement};

const ROW_UNITS: f32 = 12.0;

const COLOR_BG: COLORREF = rgb(0x14, 0x18, 0x1A);
const COLOR_KEY: COLORREF = rgb(0x23, 0x29, 0x2C);
const COLOR_SELECTED: COLORREF = rgb(0x1F, 0x6B, 0x45);
const COLOR_SHIFT_ACTIVE: COLORREF = rgb(0x2F, 0x4A, 0x3C);
const COLOR_TEXT: COLORREF = rgb(0xF2, 0xF5, 0xF3);

const CLASS_NAME_UTF16: &[u16] = &[
    b'P' as u16,
    b'a' as u16,
    b'd' as u16,
    b'G' as u16,
    b'l' as u16,
    b'i' as u16,
    b'd' as u16,
    b'e' as u16,
    b'K' as u16,
    b'e' as u16,
    b'y' as u16,
    b'b' as u16,
    b'o' as u16,
    b'a' as u16,
    b'r' as u16,
    b'd' as u16,
    0,
];

const FONT_NAME_UTF16: &[u16] = &[
    b'S' as u16,
    b'e' as u16,
    b'g' as u16,
    b'o' as u16,
    b'e' as u16,
    b' ' as u16,
    b'U' as u16,
    b'I' as u16,
    0,
];

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

struct WindowState {
    keyboard: Keyboard,
    clicks: Vec<(usize, usize)>,
    width: i32,
    height: i32,
}

/// Topmost, non-activating Win32 overlay window that renders the on-screen keyboard.
pub struct KeyboardWindow {
    hwnd: HWND,
    state: Rc<RefCell<WindowState>>,
}

impl KeyboardWindow {
    /// Registers the keyboard window class and creates a hidden non-activating overlay window.
    pub fn new() -> Result<Self, String> {
        let hinstance = ensure_class_registered()?;

        // SAFETY: Creating a hidden popup window with `WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                PCWSTR(CLASS_NAME_UTF16.as_ptr()),
                PCWSTR(std::ptr::null()),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinstance),
                None,
            )
        }
        .map_err(|e| format!("CreateWindowExW failed: {e}"))?;

        let state = Rc::new(RefCell::new(WindowState {
            keyboard: Keyboard::new(),
            clicks: Vec::new(),
            width: 1,
            height: 1,
        }));
        let raw_state = Rc::into_raw(Rc::clone(&state));
        // SAFETY: `hwnd` is a valid window owned by this struct; `WM_NCDESTROY` reclaims `raw_state`.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_state as isize) };

        Ok(Self { hwnd, state })
    }

    /// Positions the keyboard on the monitor containing `field` and shows it without taking focus.
    pub fn show(&mut self, field: Rect, keyboard: &Keyboard) {
        let field_rect = RECT {
            left: field.left,
            top: field.top,
            right: field.right,
            bottom: field.bottom,
        };
        // SAFETY: `field_rect` is a valid stack-allocated `RECT`.
        let monitor = unsafe { MonitorFromRect(&field_rect, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `monitor` is a valid `HMONITOR` and `info.cbSize` is initialized.
        let work = if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            Rect {
                left: info.rcWork.left,
                top: info.rcWork.top,
                right: info.rcWork.right,
                bottom: info.rcWork.bottom,
            }
        } else {
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            }
        };

        let pos = placement(work, field);
        {
            let mut state = self.state.borrow_mut();
            state.keyboard = keyboard.clone();
            state.clicks.clear();
            state.width = pos.width();
            state.height = pos.height();
        }

        // SAFETY: `self.hwnd` is valid and no `RefCell` borrow is held across Win32 message calls.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                pos.left,
                pos.top,
                pos.width(),
                pos.height(),
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Updates the displayed keyboard state and schedules a repaint.
    pub fn redraw(&mut self, keyboard: &Keyboard) {
        {
            let mut state = self.state.borrow_mut();
            state.keyboard = keyboard.clone();
        }
        // SAFETY: `self.hwnd` is valid and no `RefCell` borrow is held across `InvalidateRect`.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Hides the keyboard window and clears any queued mouse clicks.
    pub fn hide(&mut self) {
        self.state.borrow_mut().clicks.clear();
        // SAFETY: `self.hwnd` is valid and no `RefCell` borrow is held across `ShowWindow`.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// Dispatches pending messages for this window without blocking and returns clicked key coordinates.
    pub fn pump(&mut self) -> Vec<(usize, usize)> {
        let mut msg = MSG::default();
        // SAFETY: `msg` is stack-allocated and `self.hwnd` is valid; no `RefCell` borrow is held.
        while unsafe { PeekMessageW(&mut msg, Some(self.hwnd), 0, 0, PM_REMOVE) }.as_bool() {
            // SAFETY: `msg` was populated by `PeekMessageW`.
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::mem::take(&mut self.state.borrow_mut().clicks)
    }
}

impl Drop for KeyboardWindow {
    fn drop(&mut self) {
        // SAFETY: `self.hwnd` is owned by this struct and destroyed once when dropped.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

fn ensure_class_registered() -> Result<HINSTANCE, String> {
    static CLASS_RESULT: OnceLock<Result<u16, String>> = OnceLock::new();

    // SAFETY: Passing `None` queries the current process executable module handle.
    let hmodule =
        unsafe { GetModuleHandleW(None) }.map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
    let hinstance = HINSTANCE::from(hmodule);

    let registered = CLASS_RESULT.get_or_init(|| {
        // SAFETY: `IDC_ARROW` is a built-in system cursor identifier.
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: HICON::default(),
            hCursor: cursor,
            hbrBackground: HBRUSH::default(),
            lpszMenuName: PCWSTR(std::ptr::null()),
            lpszClassName: PCWSTR(CLASS_NAME_UTF16.as_ptr()),
            hIconSm: HICON::default(),
        };
        // SAFETY: `wc` is fully initialized with valid pointers for the static class name and wndproc.
        let atom = unsafe { RegisterClassExW(&wc) };
        if atom == 0 {
            Err(format!(
                "RegisterClassExW failed: {}",
                windows::core::Error::from_thread()
            ))
        } else {
            Ok(atom)
        }
    });

    match registered {
        Ok(_) => Ok(hinstance),
        Err(err) => Err(err.clone()),
    }
}

struct LayoutMetrics {
    pad_x: f32,
    pad_y: f32,
    inner_w: f32,
    row_h: f32,
    half_gap: f32,
}

fn layout_metrics(row_count: usize, width: i32, height: i32) -> Option<LayoutMetrics> {
    if row_count == 0 || width <= 0 || height <= 0 {
        return None;
    }
    let w = width as f32;
    let h = height as f32;
    let pad_x = (w * 0.015).round().max(4.0);
    let pad_y = (h * 0.035).round().max(4.0);
    let inner_w = w - 2.0 * pad_x;
    let inner_h = h - 2.0 * pad_y;
    if inner_w <= 0.0 || inner_h <= 0.0 {
        return None;
    }
    let row_h = inner_h / row_count as f32;
    let gap = (row_h * 0.12).round().clamp(2.0, 12.0);
    Some(LayoutMetrics {
        pad_x,
        pad_y,
        inner_w,
        row_h,
        half_gap: gap * 0.5,
    })
}

fn key_rect(key: &Key, row: usize, row_count: usize, width: i32, height: i32) -> Option<Rect> {
    let m = layout_metrics(row_count, width, height)?;
    let row_top = m.pad_y + row as f32 * m.row_h;
    let left = (m.pad_x + (key.x / ROW_UNITS) * m.inner_w + m.half_gap).round() as i32;
    let right =
        (m.pad_x + ((key.x + key.width) / ROW_UNITS) * m.inner_w - m.half_gap).round() as i32;
    let top = (row_top + m.half_gap).round() as i32;
    let bottom = (row_top + m.row_h - m.half_gap).round() as i32;
    if left < right && top < bottom {
        Some(Rect {
            left,
            top,
            right,
            bottom,
        })
    } else {
        None
    }
}

fn hit_test(keyboard: &Keyboard, width: i32, height: i32, x: i32, y: i32) -> Option<(usize, usize)> {
    let rows = keyboard.rows();
    for (r, row) in rows.iter().enumerate() {
        for (c, key) in row.iter().enumerate() {
            if let Some(rect) = key_rect(key, r, rows.len(), width, height)
                && rect.contains(x, y)
            {
                return Some((r, c));
            }
        }
    }
    None
}

fn key_label(kind: KeyKind, shift_on: bool) -> Option<char> {
    match kind {
        KeyKind::Letter { normal, shifted } => Some(if shift_on { shifted } else { normal }),
        KeyKind::Shift => Some('\u{21E7}'),
        KeyKind::Backspace => Some('\u{232B}'),
        KeyKind::Enter => Some('\u{23CE}'),
        KeyKind::Space => None,
    }
}

fn with_state<R>(hwnd: HWND, f: impl FnOnce(&RefCell<WindowState>) -> R) -> Option<R> {
    // SAFETY: Reading `GWLP_USERDATA` on a valid `HWND` is safe.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<WindowState>;
    if ptr.is_null() {
        return None;
    }
    // SAFETY: `ptr` comes from `Rc::into_raw` and remains valid until `WM_NCDESTROY`.
    let cell = unsafe { &*ptr };
    Some(f(cell))
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let snapshot = with_state(hwnd, |cell| {
                cell.try_borrow()
                    .ok()
                    .map(|s| (s.keyboard.clone(), s.width, s.height))
            })
            .flatten();
            paint_window(hwnd, snapshot.as_ref());
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            with_state(hwnd, |cell| {
                if let Ok(mut state) = cell.try_borrow_mut()
                    && let Some(hit) = hit_test(&state.keyboard, state.width, state.height, x, y)
                {
                    state.clicks.push(hit);
                }
            });
            LRESULT(0)
        }
        WM_NCDESTROY => {
            // SAFETY: Reading `GWLP_USERDATA` during final destruction.
            let ptr =
                unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<WindowState>;
            if !ptr.is_null() {
                // SAFETY: Clear user data before reclaiming the `Rc` clone so it is dropped once.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Rc::from_raw(ptr));
                }
            }
            // SAFETY: Forwarding `WM_NCDESTROY` to default window procedure.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        // SAFETY: Standard default message processing.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

struct PaintGuard {
    hwnd: HWND,
    ps: PAINTSTRUCT,
}

impl Drop for PaintGuard {
    fn drop(&mut self) {
        // SAFETY: `self.hwnd` and `self.ps` match the preceding `BeginPaint` call.
        unsafe {
            let _ = EndPaint(self.hwnd, &self.ps);
        }
    }
}

struct MemDcGuard(HDC);

impl Drop for MemDcGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was created by `CreateCompatibleDC` and all selected objects are restored.
            unsafe {
                let _ = DeleteDC(self.0);
            }
        }
    }
}

struct GdiObjGuard(HGDIOBJ);

impl Drop for GdiObjGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is a non-stock GDI object deselected before this guard drops.
            unsafe {
                let _ = DeleteObject(self.0);
            }
        }
    }
}

struct SelectedObjGuard {
    hdc: HDC,
    prev: HGDIOBJ,
}

impl SelectedObjGuard {
    fn select(hdc: HDC, obj: HGDIOBJ) -> Self {
        // SAFETY: `hdc` and `obj` are valid GDI handles; `prev` is restored on drop.
        let prev = unsafe { SelectObject(hdc, obj) };
        Self { hdc, prev }
    }
}

impl Drop for SelectedObjGuard {
    fn drop(&mut self) {
        if !self.prev.is_invalid() {
            // SAFETY: Restores the original GDI object before any owned object is deleted.
            unsafe { SelectObject(self.hdc, self.prev) };
        }
    }
}

fn fill_round_rect(hdc: HDC, rect: RECT, radius: i32, brush: HBRUSH) {
    // SAFETY: `hdc` and `brush` are valid GDI handles; previous brush is restored immediately.
    unsafe {
        let prev = SelectObject(hdc, brush.into());
        let _ = RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, radius, radius);
        if !prev.is_invalid() {
            SelectObject(hdc, prev);
        }
    }
}

fn paint_window(hwnd: HWND, snapshot: Option<&(Keyboard, i32, i32)>) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: `hwnd` is a valid window and `ps` is stack-allocated for `BeginPaint`.
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    let _paint_guard = PaintGuard { hwnd, ps };
    if hdc.is_invalid() {
        return;
    }

    let Some((keyboard, state_w, state_h)) = snapshot else {
        return;
    };

    let mut client = RECT::default();
    // SAFETY: `hwnd` is valid and `client` is stack-allocated.
    let (w, h) = if unsafe { GetClientRect(hwnd, &mut client) }.is_ok() {
        (client.right - client.left, client.bottom - client.top)
    } else {
        (*state_w, *state_h)
    };
    if w <= 0 || h <= 0 {
        return;
    }

    // SAFETY: `hdc` is a valid paint DC.
    let mem_dc = MemDcGuard(unsafe { CreateCompatibleDC(Some(hdc)) });
    if mem_dc.0.is_invalid() {
        return;
    }
    // SAFETY: `hdc` is valid and dimensions are positive.
    let bitmap = GdiObjGuard(unsafe { CreateCompatibleBitmap(hdc, w, h) }.into());
    if bitmap.0.is_invalid() {
        return;
    }
    let _bitmap_sel = SelectedObjGuard::select(mem_dc.0, bitmap.0);

    // SAFETY: `NULL_PEN` is a built-in stock object that does not require `DeleteObject`.
    let null_pen = unsafe { GetStockObject(NULL_PEN) };
    let _pen_sel = SelectedObjGuard::select(mem_dc.0, null_pen);

    // SAFETY: Color constants are valid `COLORREF` values.
    let bg_brush = unsafe { CreateSolidBrush(COLOR_BG) };
    let _bg_guard = GdiObjGuard(bg_brush.into());
    // SAFETY: `COLOR_KEY` is a valid `COLORREF`.
    let key_brush = unsafe { CreateSolidBrush(COLOR_KEY) };
    let _key_guard = GdiObjGuard(key_brush.into());
    // SAFETY: `COLOR_SELECTED` is a valid `COLORREF`.
    let selected_brush = unsafe { CreateSolidBrush(COLOR_SELECTED) };
    let _selected_guard = GdiObjGuard(selected_brush.into());
    // SAFETY: `COLOR_SHIFT_ACTIVE` is a valid `COLORREF`.
    let shift_brush = unsafe { CreateSolidBrush(COLOR_SHIFT_ACTIVE) };
    let _shift_guard = GdiObjGuard(shift_brush.into());

    if bg_brush.is_invalid()
        || key_brush.is_invalid()
        || selected_brush.is_invalid()
        || shift_brush.is_invalid()
    {
        return;
    }

    let bg_rect = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    // SAFETY: `mem_dc.0`, `bg_rect`, and `bg_brush` are valid.
    unsafe { FillRect(mem_dc.0, &bg_rect, bg_brush) };

    let rows = keyboard.rows();
    let Some(metrics) = layout_metrics(rows.len(), w, h) else {
        return;
    };
    let key_h = (metrics.row_h - metrics.half_gap * 2.0).max(1.0);
    let font_height = -((key_h * 0.42).round() as i32).max(8);

    // SAFETY: Creating a Segoe UI font sized relative to key height; `FONT_NAME_UTF16` is null-terminated.
    let font = GdiObjGuard(
        unsafe {
            CreateFontW(
                font_height,
                0,
                0,
                0,
                FW_MEDIUM.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH.0 as u32,
                PCWSTR(FONT_NAME_UTF16.as_ptr()),
            )
        }
        .into(),
    );
    let _font_sel = (!font.0.is_invalid()).then(|| SelectedObjGuard::select(mem_dc.0, font.0));

    // SAFETY: `mem_dc.0` is a valid DC; setting transparent background and text color.
    unsafe {
        SetBkMode(mem_dc.0, TRANSPARENT);
        SetTextColor(mem_dc.0, COLOR_TEXT);
    }

    let selected = keyboard.selected();
    let shift_on = keyboard.shift_on();

    for (r, row) in rows.iter().enumerate() {
        for (c, key) in row.iter().enumerate() {
            let Some(rect) = key_rect(key, r, rows.len(), w, h) else {
                continue;
            };
            let brush = if (r, c) == selected {
                selected_brush
            } else if matches!(key.kind, KeyKind::Shift) && shift_on {
                shift_brush
            } else {
                key_brush
            };
            let radius = (rect.width().min(rect.height()) / 4).clamp(6, 18);
            let mut win_rect = RECT {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            };
            fill_round_rect(mem_dc.0, win_rect, radius, brush);

            if let Some(ch) = key_label(key.kind, shift_on) {
                let mut buf = [0u16; 2];
                let utf16 = ch.encode_utf16(&mut buf);
                // SAFETY: `mem_dc.0` is valid, `utf16` is a valid mutable UTF-16 slice, and `win_rect` is stack-allocated.
                unsafe {
                    DrawTextW(
                        mem_dc.0,
                        utf16,
                        &mut win_rect,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                }
            }
        }
    }

    // SAFETY: Both `hdc` and `mem_dc.0` are valid DCs covering `(0, 0, w, h)`.
    let _ = unsafe { BitBlt(hdc, 0, 0, w, h, Some(mem_dc.0), 0, 0, SRCCOPY) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_center_hits_itself() {
        let kb = Keyboard::new();
        let rows = kb.rows();
        for (r, row) in rows.iter().enumerate() {
            for (c, key) in row.iter().enumerate() {
                let rect = key_rect(key, r, rows.len(), 1152, 378).expect("key rect");
                let cx = (rect.left + rect.right) / 2;
                let cy = (rect.top + rect.bottom) / 2;
                assert_eq!(hit_test(&kb, 1152, 378, cx, cy), Some((r, c)));
            }
        }
    }

    #[test]
    fn click_outside_keys_hits_nothing() {
        let kb = Keyboard::new();
        assert_eq!(hit_test(&kb, 1152, 378, 0, 0), None);
        assert_eq!(hit_test(&kb, 1152, 378, 1151, 377), None);
        assert_eq!(hit_test(&kb, 1152, 378, -5, 100), None);
        assert_eq!(hit_test(&kb, 1152, 378, 1200, 100), None);
        assert_eq!(hit_test(&kb, 1152, 378, 100, 400), None);

        let first = key_rect(&kb.rows()[1][0], 1, kb.rows().len(), 1152, 378).unwrap();
        let second = key_rect(&kb.rows()[1][1], 1, kb.rows().len(), 1152, 378).unwrap();
        let gap_x = (first.right + second.left) / 2;
        let gap_y = (first.top + first.bottom) / 2;
        assert_eq!(hit_test(&kb, 1152, 378, gap_x, gap_y), None);
    }
}
