use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationValuePattern, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_ValuePatternId,
};

use crate::logic::Rect;
use crate::logic::rules::{FocusInfo, should_open_keyboard};

const CHECK_DELAYS: [Duration; 3] = [
    Duration::from_millis(150),
    Duration::from_millis(300),
    Duration::from_millis(600),
];
const WATCH_INTERVAL: Duration = Duration::from_millis(250);

/// Focus state transitions reported by the UI Automation worker thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusEvent {
    Open(FocusInfo),
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkerMsg {
    Check { click: (i32, i32) },
    Watch(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldKind {
    Edit,
    Document,
    Other,
}

/// Asynchronous UI Automation watcher that monitors focused text fields on a dedicated thread.
pub struct FocusWatcher {
    cmd_tx: Sender<WorkerMsg>,
    event_rx: Receiver<FocusEvent>,
}

impl FocusWatcher {
    /// Spawns the UI Automation background thread and returns a handle to communicate with it.
    pub fn start() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let _ = thread::spawn(move || run_worker(&cmd_rx, &event_tx));
        Self { cmd_tx, event_rx }
    }

    /// Schedules text-field checks at 150, 300, and 600 ms after a click at `click`.
    pub fn request_check(&self, click: (i32, i32)) {
        let _ = self.cmd_tx.send(WorkerMsg::Check { click });
    }

    /// Enables or disables periodic focus monitoring every 250 ms.
    pub fn set_watching(&self, on: bool) {
        let _ = self.cmd_tx.send(WorkerMsg::Watch(on));
    }

    /// Returns the next pending focus event without blocking.
    pub fn poll(&self) -> Option<FocusEvent> {
        self.event_rx.try_recv().ok()
    }
}

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: `CoInitializeEx` succeeded on this thread, so `CoUninitialize` balances it on exit.
            unsafe { CoUninitialize() };
        }
    }
}

struct PendingCheck {
    click: (i32, i32),
    started_at: Instant,
    stage: usize,
}

impl PendingCheck {
    fn deadline(&self) -> Instant {
        self.started_at + CHECK_DELAYS[self.stage]
    }
}

#[derive(Default)]
struct WorkerState {
    pending_check: Option<PendingCheck>,
    watching: bool,
    next_watch: Option<Instant>,
    non_editable_streak: u8,
}

impl WorkerState {
    fn apply(&mut self, msg: WorkerMsg) {
        match msg {
            WorkerMsg::Check { click } => {
                self.pending_check = Some(PendingCheck {
                    click,
                    started_at: Instant::now(),
                    stage: 0,
                });
            }
            WorkerMsg::Watch(on) => {
                if !on {
                    self.pending_check = None;
                }
                self.watching = on;
                self.non_editable_streak = 0;
                self.next_watch = on.then(|| Instant::now() + WATCH_INTERVAL);
            }
        }
    }

    fn next_deadline(&self) -> Option<Instant> {
        match (self.pending_check.as_ref(), self.next_watch) {
            (Some(check), Some(watch)) => Some(check.deadline().min(watch)),
            (Some(check), None) => Some(check.deadline()),
            (None, Some(watch)) => Some(watch),
            (None, None) => None,
        }
    }
}

fn drain_commands(cmd_rx: &Receiver<WorkerMsg>, state: &mut WorkerState) -> bool {
    loop {
        match cmd_rx.try_recv() {
            Ok(msg) => state.apply(msg),
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => return false,
        }
    }
}

fn run_worker(cmd_rx: &Receiver<WorkerMsg>, event_tx: &Sender<FocusEvent>) {
    // SAFETY: Initializing COM in multithreaded mode on this dedicated UI Automation worker thread.
    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let _com_guard = ComGuard(hr.is_ok());

    // SAFETY: COM is initialized on this thread and `CUIAutomation` is a standard Windows class.
    let automation: Option<IUIAutomation> =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();

    let mut state = WorkerState::default();

    loop {
        let Some(deadline) = state.next_deadline() else {
            match cmd_rx.recv() {
                Ok(msg) => state.apply(msg),
                Err(_) => break,
            }
            continue;
        };

        let now = Instant::now();
        if deadline > now {
            match cmd_rx.recv_timeout(deadline - now) {
                Ok(msg) => {
                    state.apply(msg);
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }

        if !drain_commands(cmd_rx, &mut state) {
            break;
        }

        let now = Instant::now();
        if let Some(check) = state.pending_check.as_mut()
            && now >= check.deadline()
        {
            let focus = query_focus_info(automation.as_ref());
            if should_open_keyboard(&focus, check.click) {
                if event_tx.send(FocusEvent::Open(focus)).is_err() {
                    break;
                }
                state.pending_check = None;
            } else if check.stage + 1 < CHECK_DELAYS.len() {
                check.stage += 1;
            } else {
                state.pending_check = None;
            }
        }

        if state.watching
            && let Some(watch_at) = state.next_watch
            && Instant::now() >= watch_at
        {
            let focus = query_focus_info(automation.as_ref());
            if focus.editable {
                state.non_editable_streak = 0;
                state.next_watch = Some(Instant::now() + WATCH_INTERVAL);
            } else {
                state.non_editable_streak += 1;
                if state.non_editable_streak >= 2 {
                    if event_tx.send(FocusEvent::Left).is_err() {
                        break;
                    }
                    state.watching = false;
                    state.next_watch = None;
                    state.non_editable_streak = 0;
                } else {
                    state.next_watch = Some(Instant::now() + WATCH_INTERVAL);
                }
            }
        }
    }
}

fn query_focus_info(automation: Option<&IUIAutomation>) -> FocusInfo {
    let Some(automation) = automation else {
        return FocusInfo::default();
    };
    // SAFETY: `automation` is a valid `IUIAutomation` COM pointer on this thread.
    let Ok(element) = (unsafe { automation.GetFocusedElement() }) else {
        return FocusInfo::default();
    };
    // SAFETY: `element` is a valid `IUIAutomationElement` COM pointer on this thread.
    let Ok(control_type) = (unsafe { element.CurrentControlType() }) else {
        return FocusInfo::default();
    };
    // SAFETY: `element` is a valid `IUIAutomationElement` COM pointer on this thread.
    let Ok(enabled) = (unsafe { element.CurrentIsEnabled() }) else {
        return FocusInfo::default();
    };
    // SAFETY: `element` is a valid `IUIAutomationElement` COM pointer on this thread.
    let Ok(focusable) = (unsafe { element.CurrentIsKeyboardFocusable() }) else {
        return FocusInfo::default();
    };
    // SAFETY: `element` is a valid `IUIAutomationElement` COM pointer on this thread.
    let Ok(rect) = (unsafe { element.CurrentBoundingRectangle() }) else {
        return FocusInfo::default();
    };

    let kind = if control_type == UIA_EditControlTypeId {
        FieldKind::Edit
    } else if control_type == UIA_DocumentControlTypeId {
        FieldKind::Document
    } else {
        FieldKind::Other
    };

    // SAFETY: `element` is a valid `IUIAutomationElement` COM pointer on this thread.
    let read_only = match unsafe {
        element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
    } {
        Ok(pattern) => {
            // SAFETY: `pattern` is a valid `IUIAutomationValuePattern` COM pointer on this thread.
            let Ok(is_ro) = (unsafe { pattern.CurrentIsReadOnly() }) else {
                return FocusInfo::default();
            };
            Some(is_ro.as_bool())
        }
        Err(_) => None,
    };

    FocusInfo {
        editable: is_editable(kind, enabled.as_bool(), focusable.as_bool(), read_only),
        area: Rect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        },
    }
}

fn is_editable(
    kind: FieldKind,
    enabled: bool,
    keyboard_focusable: bool,
    read_only: Option<bool>,
) -> bool {
    if !enabled || !keyboard_focusable {
        return false;
    }
    matches!(
        (kind, read_only),
        (FieldKind::Edit, Some(false) | None) | (FieldKind::Document, Some(false))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_without_value_pattern_is_editable() {
        assert!(is_editable(FieldKind::Edit, true, true, None));
    }

    #[test]
    fn document_without_value_pattern_is_not_editable() {
        assert!(!is_editable(FieldKind::Document, true, true, None));
    }

    #[test]
    fn read_only_is_not_editable() {
        assert!(!is_editable(FieldKind::Edit, true, true, Some(true)));
        assert!(!is_editable(FieldKind::Document, true, true, Some(true)));
    }

    #[test]
    fn disabled_is_not_editable() {
        assert!(!is_editable(FieldKind::Edit, false, true, Some(false)));
        assert!(!is_editable(FieldKind::Document, false, true, Some(false)));
    }
}
