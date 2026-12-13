use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP, HGDIOBJ};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CREATESTRUCTW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, EndMenu,
    GWLP_USERDATA, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, HICON, HMENU,
    ICONINFO, IsWindow, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SM_CXSMICON, SetForegroundWindow, SetWindowLongPtrW, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, UnregisterClassW, WM_APP,
    WM_CLOSE, WM_DESTROY, WM_LBUTTONUP, WM_NCCREATE, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};
use windows::core::PCWSTR;

const TRAY_ICON_ID: u32 = 1;
const WM_TRAY_ICON: u32 = WM_APP + 1;
const WM_TRAY_COMMAND: u32 = WM_APP + 2;

const MENU_TOGGLE_PAUSE: usize = 1;
const MENU_SETTINGS: usize = 2;
const MENU_EXIT: usize = 3;

static CLASS_COUNTER: AtomicU64 = AtomicU64::new(1);

/// User action triggered from the notification area popup menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    TogglePause,
    OpenSettings,
    Exit,
}

/// Visual state reflected by the notification area icon and tooltip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Active,
    Paused,
    NoGamepad,
}

enum TrayCommand {
    SetState(TrayState),
    Notify(String),
    Shutdown,
}

#[derive(Clone, Copy)]
struct SendHwnd(isize);

impl SendHwnd {
    fn as_hwnd(self) -> HWND {
        HWND(self.0 as *mut core::ffi::c_void)
    }
}

/// Notification area icon and popup menu running on a dedicated Win32 message-loop thread.
pub struct Tray {
    hwnd: SendHwnd,
    state: TrayState,
    cmd_tx: Sender<TrayCommand>,
    event_rx: Receiver<TrayEvent>,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    /// Creates the hidden tray window and notification area icon on a dedicated thread.
    pub fn new() -> Result<Self, String> {
        let (ready_tx, ready_rx) = mpsc::channel::<Result<SendHwnd, String>>();
        let (cmd_tx, cmd_rx) = mpsc::channel::<TrayCommand>();
        let (event_tx, event_rx) = mpsc::channel::<TrayEvent>();

        let handle = thread::Builder::new()
            .name("padglide-tray".into())
            .spawn(move || run_tray_thread(ready_tx, cmd_rx, event_tx))
            .map_err(|e| format!("failed to spawn tray thread: {e}"))?;

        match ready_rx.recv() {
            Ok(Ok(hwnd)) => Ok(Self {
                hwnd,
                state: TrayState::Active,
                cmd_tx,
                event_rx,
                thread: Some(handle),
            }),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err("tray thread exited before reporting status".into())
            }
        }
    }

    /// Updates the tray icon and tooltip when `state` differs from the current state.
    pub fn set_state(&mut self, state: TrayState) {
        if self.state == state {
            return;
        }
        self.state = state;
        self.send_command(TrayCommand::SetState(state));
    }

    /// Shows a balloon notification titled `"PadGlide"`.
    pub fn notify(&mut self, text: &str) {
        self.send_command(TrayCommand::Notify(text.to_owned()));
    }

    /// Returns all pending tray menu events without blocking.
    pub fn poll(&mut self) -> Vec<TrayEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.event_rx.try_recv() {
            events.push(event);
        }
        events
    }

    fn send_command(&self, cmd: TrayCommand) {
        if self.cmd_tx.send(cmd).is_ok() {
            // SAFETY: Posting `WM_TRAY_COMMAND` wakes the tray thread's `GetMessageW` loop.
            let _ = unsafe {
                PostMessageW(
                    Some(self.hwnd.as_hwnd()),
                    WM_TRAY_COMMAND,
                    WPARAM(0),
                    LPARAM(0),
                )
            };
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.send_command(TrayCommand::Shutdown);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language {
    English,
    Turkish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Texts {
    pause: &'static str,
    resume: &'static str,
    settings: &'static str,
    exit: &'static str,
    tip_active: &'static str,
    tip_paused: &'static str,
    tip_no_gamepad: &'static str,
}

impl Texts {
    fn tooltip(&self, state: TrayState) -> &'static str {
        match state {
            TrayState::Active => self.tip_active,
            TrayState::Paused => self.tip_paused,
            TrayState::NoGamepad => self.tip_no_gamepad,
        }
    }
}

fn language_from_lang_id(lang_id: u16) -> Language {
    if (lang_id & 0x03FF) == 0x1F {
        Language::Turkish
    } else {
        Language::English
    }
}

fn texts_for_language(lang: Language) -> Texts {
    match lang {
        Language::Turkish => Texts {
            pause: "Duraklat",
            resume: "Devam et",
            settings: "Ayarlar",
            exit: "\u{00c7}\u{0131}k\u{0131}\u{015f}",
            tip_active: "PadGlide",
            tip_paused: "PadGlide - duraklat\u{0131}ld\u{0131}",
            tip_no_gamepad: "PadGlide - kol ba\u{011f}l\u{0131} de\u{011f}il",
        },
        Language::English => Texts {
            pause: "Pause",
            resume: "Resume",
            settings: "Settings",
            exit: "Exit",
            tip_active: "PadGlide",
            tip_paused: "PadGlide - paused",
            tip_no_gamepad: "PadGlide - no gamepad",
        },
    }
}

fn detect_ui_language() -> Language {
    // SAFETY: `GetUserDefaultUILanguage` takes no arguments and returns the current user's `LANGID`.
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    language_from_lang_id(lang_id)
}

struct OwnedBitmap(HBITMAP);

impl Drop for OwnedBitmap {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is a GDI bitmap handle owned by this wrapper.
            let _ = unsafe { DeleteObject(HGDIOBJ::from(self.0)) };
        }
    }
}

struct OwnedIcon(HICON);

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an `HICON` created by `CreateIconIndirect` and owned by this wrapper.
            let _ = unsafe { DestroyIcon(self.0) };
        }
    }
}

struct OwnedMenu(HMENU);

impl Drop for OwnedMenu {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is a popup menu handle created by `CreatePopupMenu`.
            let _ = unsafe { DestroyMenu(self.0) };
        }
    }
}

struct OwnedWindowClass {
    name: Vec<u16>,
    hinstance: HINSTANCE,
}

impl Drop for OwnedWindowClass {
    fn drop(&mut self) {
        // SAFETY: `self.name` is a null-terminated class name registered on `self.hinstance`.
        let _ = unsafe { UnregisterClassW(PCWSTR(self.name.as_ptr()), Some(self.hinstance)) };
    }
}

struct TrayIcons {
    active: OwnedIcon,
    paused: OwnedIcon,
    no_gamepad: OwnedIcon,
}

impl TrayIcons {
    fn get(&self, state: TrayState) -> HICON {
        match state {
            TrayState::Active => self.active.0,
            TrayState::Paused => self.paused.0,
            TrayState::NoGamepad => self.no_gamepad.0,
        }
    }
}

struct TrayThreadState {
    state: TrayState,
    texts: Texts,
    icons: TrayIcons,
    taskbar_created_msg: u32,
    cmd_rx: Receiver<TrayCommand>,
    event_tx: Sender<TrayEvent>,
    menu_open: bool,
    shutting_down: bool,
    icon_added: bool,
}

fn run_tray_thread(
    ready_tx: Sender<Result<SendHwnd, String>>,
    cmd_rx: Receiver<TrayCommand>,
    event_tx: Sender<TrayEvent>,
) {
    let texts = texts_for_language(detect_ui_language());

    // SAFETY: `GetSystemMetrics` is safe to call with `SM_CXSMICON`.
    let icon_size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as usize;
    let icons = match (
        create_tray_icon(TrayState::Active, icon_size),
        create_tray_icon(TrayState::Paused, icon_size),
        create_tray_icon(TrayState::NoGamepad, icon_size),
    ) {
        (Ok(active), Ok(paused), Ok(no_gamepad)) => TrayIcons {
            active,
            paused,
            no_gamepad,
        },
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
            let _ = ready_tx.send(Err(e));
            return;
        }
    };

    // SAFETY: Passing null to `GetModuleHandleW` returns the current executable's module handle.
    let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map(HINSTANCE::from)
        .unwrap_or_default();

    let class_id = CLASS_COUNTER.fetch_add(1, Ordering::Relaxed);
    let class_name = to_wide_null(&format!("PadGlideTrayWindow_{class_id}"));
    let window_title = to_wide_null("PadGlide");

    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };

    // SAFETY: `wc` is a valid `WNDCLASSEXW` with a static window procedure and null-terminated class name.
    if unsafe { RegisterClassExW(&wc) } == 0 {
        let err = windows::core::Error::from_thread();
        let _ = ready_tx.send(Err(format!("RegisterClassExW failed: {err}")));
        return;
    }

    let _class_guard = OwnedWindowClass {
        name: class_name.clone(),
        hinstance,
    };

    let taskbar_msg_name = to_wide_null("TaskbarCreated");
    // SAFETY: `taskbar_msg_name` is a null-terminated UTF-16 string.
    let taskbar_created_msg = unsafe { RegisterWindowMessageW(PCWSTR(taskbar_msg_name.as_ptr())) };

    let initial_icon = icons.get(TrayState::Active);
    let thread_state = Box::new(RefCell::new(TrayThreadState {
        state: TrayState::Active,
        texts,
        icons,
        taskbar_created_msg,
        cmd_rx,
        event_tx,
        menu_open: false,
        shutting_down: false,
        icon_added: false,
    }));

    // SAFETY: All pointers are valid and `thread_state` stays alive until after the message loop ends.
    let hwnd = match unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_title.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance),
            Some((&*thread_state as *const RefCell<TrayThreadState>).cast()),
        )
    } {
        Ok(hwnd) => hwnd,
        Err(e) => {
            let _ = ready_tx.send(Err(format!("CreateWindowExW failed: {e}")));
            return;
        }
    };

    if !add_tray_icon(hwnd, initial_icon, texts.tooltip(TrayState::Active)) {
        // SAFETY: `hwnd` was created on this thread and must be destroyed on startup failure.
        let _ = unsafe { DestroyWindow(hwnd) };
        let _ = ready_tx.send(Err("Shell_NotifyIconW(NIM_ADD) failed".into()));
        return;
    }
    thread_state.borrow_mut().icon_added = true;

    if ready_tx.send(Ok(SendHwnd(hwnd.0 as isize))).is_err() {
        remove_tray_icon(hwnd);
        thread_state.borrow_mut().icon_added = false;
        // SAFETY: `hwnd` belongs to this thread and the receiver already disconnected.
        let _ = unsafe { DestroyWindow(hwnd) };
        return;
    }

    let mut msg = MSG::default();
    loop {
        // SAFETY: `msg` is a valid mutable `MSG` and `GetMessageW` runs on this window's thread.
        let status = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if status.0 <= 0 {
            break;
        }
        // SAFETY: `msg` was just populated by `GetMessageW` on this thread.
        unsafe {
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }
    }
    // SAFETY: `hwnd` was created on this thread; it must not outlive `thread_state`.
    if unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        // SAFETY: `hwnd` is still alive and belongs to this thread.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam.0 as *const CREATESTRUCTW;
        if !cs.is_null() {
            // SAFETY: `lParam` points to a valid `CREATESTRUCTW` during `WM_NCCREATE`.
            let ptr = unsafe { (*cs).lpCreateParams };
            // SAFETY: Storing the `TrayThreadState` pointer in `GWLP_USERDATA` for this window.
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as _) };
        }
        // SAFETY: Forwarding `WM_NCCREATE` to `DefWindowProcW` completes window creation.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    // SAFETY: `GWLP_USERDATA` was initialized in `WM_NCCREATE` and outlives the message loop.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<TrayThreadState>;
    if ptr.is_null() {
        // SAFETY: No user data attached yet; delegate to default window procedure.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    // SAFETY: `ptr` points to the heap-allocated `TrayThreadState` owned by the tray thread.
    let cell = unsafe { &*ptr };

    let taskbar_msg = cell.borrow().taskbar_created_msg;
    if taskbar_msg != 0 && msg == taskbar_msg {
        let (hicon, tip) = {
            let st = cell.borrow();
            (st.icons.get(st.state), st.texts.tooltip(st.state))
        };
        let added = add_tray_icon(hwnd, hicon, tip);
        cell.borrow_mut().icon_added = added;
        return LRESULT(0);
    }

    match msg {
        WM_TRAY_ICON => {
            let mouse_msg = lparam.0 as u32;
            if mouse_msg == WM_LBUTTONUP || mouse_msg == WM_RBUTTONUP {
                handle_tray_click(hwnd, cell);
            }
            LRESULT(0)
        }
        WM_TRAY_COMMAND => {
            handle_commands(hwnd, cell);
            LRESULT(0)
        }
        WM_CLOSE => {
            let menu_open = {
                let mut st = cell.borrow_mut();
                let _ = st.event_tx.send(TrayEvent::Exit);
                st.shutting_down = true;
                st.menu_open
            };
            if menu_open {
                // SAFETY: Cancelling the active menu lets `TrackPopupMenu` unwind cleanly.
                let _ = unsafe { EndMenu() };
            } else {
                // SAFETY: `hwnd` belongs to this thread and no modal menu loop is active.
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            if cell.borrow().icon_added {
                remove_tray_icon(hwnd);
                cell.borrow_mut().icon_added = false;
            }
            // SAFETY: Posting `WM_QUIT` terminates this thread's `GetMessageW` loop.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => {
            // SAFETY: Delegate all unhandled messages to the default window procedure.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

fn handle_tray_click(hwnd: HWND, cell: &RefCell<TrayThreadState>) {
    let (state, texts, event_tx) = {
        let mut st = cell.borrow_mut();
        if st.menu_open || st.shutting_down {
            return;
        }
        st.menu_open = true;
        (st.state, st.texts, st.event_tx.clone())
    };

    if let Some(event) = show_context_menu(hwnd, state, &texts) {
        let _ = event_tx.send(event);
    }

    let should_destroy = {
        let mut st = cell.borrow_mut();
        st.menu_open = false;
        st.shutting_down
    };
    if should_destroy {
        if cell.borrow().icon_added {
            remove_tray_icon(hwnd);
            cell.borrow_mut().icon_added = false;
        }
        // SAFETY: `TrackPopupMenu` has returned, so destroying `hwnd` on this thread is safe.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}

fn handle_commands(hwnd: HWND, cell: &RefCell<TrayThreadState>) {
    loop {
        let cmd = cell.borrow().cmd_rx.try_recv();
        match cmd {
            Ok(TrayCommand::SetState(new_state)) => {
                let (changed, hicon, tip) = {
                    let mut st = cell.borrow_mut();
                    let changed = st.state != new_state;
                    st.state = new_state;
                    (changed, st.icons.get(new_state), st.texts.tooltip(new_state))
                };
                if changed {
                    update_tray_icon(hwnd, hicon, tip);
                }
            }
            Ok(TrayCommand::Notify(text)) => {
                show_balloon(hwnd, &text);
            }
            Ok(TrayCommand::Shutdown) | Err(TryRecvError::Disconnected) => {
                let (already_shutting_down, menu_open) = {
                    let mut st = cell.borrow_mut();
                    let prev = st.shutting_down;
                    st.shutting_down = true;
                    (prev, st.menu_open)
                };
                if already_shutting_down {
                    break;
                }
                if menu_open {
                    // SAFETY: Cancelling the active popup menu ensures `TrackPopupMenu` exits.
                    let _ = unsafe { EndMenu() };
                    break;
                }
                if cell.borrow().icon_added {
                    remove_tray_icon(hwnd);
                    cell.borrow_mut().icon_added = false;
                }
                // SAFETY: `hwnd` belongs to this thread and no modal menu loop is active.
                let _ = unsafe { DestroyWindow(hwnd) };
                break;
            }
            Err(TryRecvError::Empty) => break,
        }
    }
}

fn show_context_menu(hwnd: HWND, state: TrayState, texts: &Texts) -> Option<TrayEvent> {
    // SAFETY: `CreatePopupMenu` takes no pointers and returns a new menu handle or error.
    let Ok(hmenu) = (unsafe { CreatePopupMenu() }) else {
        return None;
    };
    let _menu = OwnedMenu(hmenu);

    let first_label = if state == TrayState::Paused {
        texts.resume
    } else {
        texts.pause
    };
    append_menu_string(hmenu, MENU_TOGGLE_PAUSE, first_label);
    append_menu_string(hmenu, MENU_SETTINGS, texts.settings);
    // SAFETY: `hmenu` is a valid popup menu; `MF_SEPARATOR` ignores item ID and text.
    let _ = unsafe { AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null()) };
    append_menu_string(hmenu, MENU_EXIT, texts.exit);

    let mut pt = POINT::default();
    // SAFETY: `pt` is a valid mutable `POINT` on the stack for `GetCursorPos`.
    if unsafe { GetCursorPos(&mut pt) }.is_err() {
        return None;
    }

    // SAFETY: Win32 requires `SetForegroundWindow` before `TrackPopupMenu` so outside clicks dismiss it.
    let _ = unsafe { SetForegroundWindow(hwnd) };
    // SAFETY: `hmenu` and `hwnd` are valid handles owned by this thread.
    let selected = unsafe {
        TrackPopupMenu(
            hmenu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        )
    };
    // SAFETY: Posting `WM_NULL` after `TrackPopupMenu` ensures clean menu teardown per Win32 docs.
    let _ = unsafe { PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0)) };

    match selected.0 as usize {
        MENU_TOGGLE_PAUSE => Some(TrayEvent::TogglePause),
        MENU_SETTINGS => Some(TrayEvent::OpenSettings),
        MENU_EXIT => Some(TrayEvent::Exit),
        _ => None,
    }
}

fn append_menu_string(hmenu: HMENU, id: usize, label: &str) {
    let wide = to_wide_null(label);
    // SAFETY: `hmenu` is a valid menu handle and `wide` is null-terminated UTF-16.
    let _ = unsafe { AppendMenuW(hmenu, MF_STRING, id, PCWSTR(wide.as_ptr())) };
}

fn base_notify_icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..Default::default()
    }
}

fn add_tray_icon(hwnd: HWND, hicon: HICON, tooltip: &str) -> bool {
    let mut nid = base_notify_icon_data(hwnd);
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_ICON;
    nid.hIcon = hicon;
    copy_utf16_truncated(&mut nid.szTip, tooltip);
    // SAFETY: `nid` is a fully initialized `NOTIFYICONDATAW` with `cbSize` set.
    unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool()
}

fn update_tray_icon(hwnd: HWND, hicon: HICON, tooltip: &str) {
    let mut nid = base_notify_icon_data(hwnd);
    nid.uFlags = NIF_ICON | NIF_TIP;
    nid.hIcon = hicon;
    copy_utf16_truncated(&mut nid.szTip, tooltip);
    // SAFETY: `nid` is a fully initialized `NOTIFYICONDATAW` with `cbSize` set.
    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
}

fn show_balloon(hwnd: HWND, text: &str) {
    let mut nid = base_notify_icon_data(hwnd);
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    copy_utf16_truncated(&mut nid.szInfoTitle, "PadGlide");
    copy_utf16_truncated(&mut nid.szInfo, text);
    // SAFETY: `nid` is a fully initialized `NOTIFYICONDATAW` with `cbSize` set.
    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
}

fn remove_tray_icon(hwnd: HWND) {
    let nid = base_notify_icon_data(hwnd);
    // SAFETY: `nid` identifies the tray icon `(hwnd, TRAY_ICON_ID)` to delete.
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
}

fn create_tray_icon(state: TrayState, size: usize) -> Result<OwnedIcon, String> {
    let size = size.max(16);
    let pixels = render_icon_bgra(state, size);
    let dim = size as i32;

    // SAFETY: `pixels` holds `size * size * 4` bytes of 32-bit BGRA pixel data.
    let color_raw = unsafe { CreateBitmap(dim, dim, 1, 32, Some(pixels.as_ptr().cast())) };
    if color_raw.is_invalid() {
        return Err("CreateBitmap failed for color bitmap".into());
    }
    let color_bmp = OwnedBitmap(color_raw);

    // 1bpp scanlines are WORD-aligned (multiples of 2 bytes).
    let mask_stride = size.div_ceil(16) * 2;
    let mask = vec![0u8; mask_stride * size];
    // SAFETY: `mask` holds `mask_stride * size` zeroed bytes for a 1bpp AND mask.
    let mask_raw = unsafe { CreateBitmap(dim, dim, 1, 1, Some(mask.as_ptr().cast())) };
    if mask_raw.is_invalid() {
        return Err("CreateBitmap failed for mask bitmap".into());
    }
    let mask_bmp = OwnedBitmap(mask_raw);

    let info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp.0,
        hbmColor: color_bmp.0,
    };
    // SAFETY: `info` references valid 1bpp mask and 32bpp color bitmaps of identical dimensions.
    let icon =
        unsafe { CreateIconIndirect(&info) }.map_err(|e| format!("CreateIconIndirect failed: {e}"))?;
    Ok(OwnedIcon(icon))
}

/// Generates a `size x size` 32-bit BGRA icon buffer with alpha transparency.
fn render_icon_bgra(state: TrayState, size: usize) -> Vec<u8> {
    if size == 0 {
        return Vec::new();
    }
    let body_bgra: [u8; 4] = match state {
        TrayState::Active => [0x6B, 0xA3, 0x2F, 0xFF],
        TrayState::Paused => [0x96, 0x92, 0x8A, 0xFF],
        TrayState::NoGamepad => [0x96, 0x92, 0x8A, 0xFF],
    };
    let dot_bgra: [u8; 4] = [0x44, 0x44, 0xE0, 0xFF];

    let mut buf = vec![0u8; size * size * 4];
    let inv = 1.0_f32 / (size as f32);

    for y in 0..size {
        let ny = (y as f32 + 0.5) * inv;
        for x in 0..size {
            let nx = (x as f32 + 0.5) * inv;
            let idx = (y * size + x) * 4;

            if state == TrayState::NoGamepad && dist_sq(nx, ny, 0.76, 0.74) <= 0.17 * 0.17 {
                buf[idx..idx + 4].copy_from_slice(&dot_bgra);
            } else if in_gamepad_silhouette(nx, ny) {
                buf[idx..idx + 4].copy_from_slice(&body_bgra);
            }
        }
    }
    buf
}

fn in_gamepad_silhouette(nx: f32, ny: f32) -> bool {
    let in_bridge = (0.26..=0.74).contains(&nx) && (0.26..=0.54).contains(&ny);
    let left_grip = dist_to_segment_sq(nx, ny, 0.27, 0.40, 0.20, 0.70) <= 0.135 * 0.135;
    let right_grip = dist_to_segment_sq(nx, ny, 0.73, 0.40, 0.80, 0.70) <= 0.135 * 0.135;
    in_bridge || left_grip || right_grip
}

fn dist_sq(x: f32, y: f32, cx: f32, cy: f32) -> f32 {
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy
}

fn dist_to_segment_sq(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let len_sq = vx * vx + vy * vy;
    if len_sq == 0.0 {
        return dist_sq(px, py, ax, ay);
    }
    let t = (((px - ax) * vx + (py - ay) * vy) / len_sq).clamp(0.0, 1.0);
    dist_sq(px, py, ax + t * vx, ay + t * vy)
}

fn copy_utf16_truncated<const N: usize>(dst: &mut [u16; N], text: &str) {
    dst.fill(0);
    if N == 0 {
        return;
    }
    let max_units = N - 1;
    let mut len = 0;
    let mut unit_buf = [0u16; 2];
    for ch in text.chars() {
        let units = ch.encode_utf16(&mut unit_buf);
        if len + units.len() > max_units {
            break;
        }
        dst[len..len + units.len()].copy_from_slice(units);
        len += units.len();
    }
}

fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_choice_selects_turkish_and_english() {
        assert_eq!(language_from_lang_id(0x041F), Language::Turkish);
        assert_eq!(language_from_lang_id(0x001F), Language::Turkish);
        assert_eq!(language_from_lang_id(0x0409), Language::English);
        assert_eq!(language_from_lang_id(0x0000), Language::English);

        let tr = texts_for_language(Language::Turkish);
        assert_eq!(tr.pause, "Duraklat");
        assert_eq!(tr.resume, "Devam et");
        assert_eq!(tr.settings, "Ayarlar");
        assert_eq!(tr.exit, "\u{00c7}\u{0131}k\u{0131}\u{015f}");
        assert_eq!(tr.tooltip(TrayState::Active), "PadGlide");
        assert_eq!(
            tr.tooltip(TrayState::Paused),
            "PadGlide - duraklat\u{0131}ld\u{0131}"
        );
        assert_eq!(
            tr.tooltip(TrayState::NoGamepad),
            "PadGlide - kol ba\u{011f}l\u{0131} de\u{011f}il"
        );

        let en = texts_for_language(Language::English);
        assert_eq!(en.pause, "Pause");
        assert_eq!(en.resume, "Resume");
        assert_eq!(en.settings, "Settings");
        assert_eq!(en.exit, "Exit");
        assert_eq!(en.tooltip(TrayState::Active), "PadGlide");
        assert_eq!(en.tooltip(TrayState::Paused), "PadGlide - paused");
        assert_eq!(en.tooltip(TrayState::NoGamepad), "PadGlide - no gamepad");
    }

    #[test]
    fn icon_has_transparent_corners() {
        for size in [16usize, 24] {
            for state in [TrayState::Active, TrayState::Paused, TrayState::NoGamepad] {
                let pixels = render_icon_bgra(state, size);
                assert_eq!(pixels.len(), size * size * 4);
                let corners = [
                    (0, 0),
                    (size - 1, 0),
                    (0, size - 1),
                    (size - 1, size - 1),
                ];
                for (x, y) in corners {
                    let alpha = pixels[(y * size + x) * 4 + 3];
                    assert_eq!(alpha, 0, "corner ({x}, {y}) was not transparent for {state:?}");
                }
            }
        }
    }

    #[test]
    fn states_look_different() {
        let active = render_icon_bgra(TrayState::Active, 16);
        let paused = render_icon_bgra(TrayState::Paused, 16);
        let no_gamepad = render_icon_bgra(TrayState::NoGamepad, 16);
        assert_ne!(active, paused);
        assert_ne!(paused, no_gamepad);
        assert_ne!(active, no_gamepad);
    }

    #[test]
    fn utf16_truncation_respects_surrogate_pairs() {
        let mut buf = [0u16; 6];
        copy_utf16_truncated(&mut buf, "abcd\u{1F600}");
        assert_eq!(
            buf,
            [b'a' as u16, b'b' as u16, b'c' as u16, b'd' as u16, 0, 0]
        );

        copy_utf16_truncated(&mut buf, "abc\u{1F600}");
        let nul_pos = buf.iter().position(|&u| u == 0).unwrap();
        assert_eq!(nul_pos, 5);
        assert_eq!(String::from_utf16(&buf[..nul_pos]).unwrap(), "abc\u{1F600}");
    }
}
