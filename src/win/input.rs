use windows::Win32::Foundation::{NO_ERROR, POINT, SetLastError};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSE_EVENT_FLAGS,
    MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
    MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_BACK, VK_DOWN, VK_H, VK_LEFT,
    VK_LWIN, VK_RETURN, VK_RIGHT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN,
};

use crate::logic::Direction;
use crate::logic::engine::Command;

/// Executes an engine command using Windows input APIs.
pub fn apply(command: &Command) -> Result<(), String> {
    match command {
        Command::MovePointer { dx, dy } => move_pointer_relative(*dx, *dy),
        Command::Scroll {
            vertical,
            horizontal,
        } => {
            let mut inputs = Vec::with_capacity(2);
            if *vertical != 0 {
                inputs.push(mouse_input(0, 0, *vertical as u32, MOUSEEVENTF_WHEEL));
            }
            if *horizontal != 0 {
                inputs.push(mouse_input(0, 0, *horizontal as u32, MOUSEEVENTF_HWHEEL));
            }
            send_inputs(&inputs)
        }
        Command::LeftDown => send_inputs(&[mouse_input(0, 0, 0, MOUSEEVENTF_LEFTDOWN)]),
        Command::LeftUp => send_inputs(&[mouse_input(0, 0, 0, MOUSEEVENTF_LEFTUP)]),
        Command::RightClick => send_inputs(&[
            mouse_input(0, 0, 0, MOUSEEVENTF_RIGHTDOWN),
            mouse_input(0, 0, 0, MOUSEEVENTF_RIGHTUP),
        ]),
        Command::Backspace => send_inputs(&[
            key_input(VK_BACK, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_BACK, KEYEVENTF_KEYUP),
        ]),
        Command::Enter => send_inputs(&[
            key_input(VK_RETURN, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_RETURN, KEYEVENTF_KEYUP),
        ]),
        Command::Arrow(dir) => {
            let vk = arrow_vk(*dir);
            send_inputs(&[
                key_input(vk, KEYEVENTF_EXTENDEDKEY),
                key_input(vk, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP),
            ])
        }
        Command::Dictate => send_inputs(&[
            key_input(VK_LWIN, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_H, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_H, KEYEVENTF_KEYUP),
            key_input(VK_LWIN, KEYEVENTF_KEYUP),
        ]),
        Command::CheckTextField
        | Command::KeyboardMove(_)
        | Command::KeyboardSelect
        | Command::KeyboardClose
        | Command::TogglePause => Ok(()),
    }
}

/// Sends Unicode keyboard events (down and up per UTF-16 unit) for `c`.
pub fn type_character(c: char) -> Result<(), String> {
    let mut buf = [0u16; 2];
    let units = c.encode_utf16(&mut buf);
    let mut inputs = Vec::with_capacity(units.len() * 2);
    for &unit in units.iter() {
        inputs.push(unicode_key_input(unit, KEYEVENTF_UNICODE));
        inputs.push(unicode_key_input(unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }
    send_inputs(&inputs)
}

/// Returns the current cursor position in screen pixels, or `None` if unavailable.
pub fn cursor_position() -> Option<(i32, i32)> {
    cursor_position_result().ok()
}

fn cursor_position_result() -> Result<(i32, i32), String> {
    let mut pt = POINT::default();
    // SAFETY: `pt` is a valid mutable `POINT` on the stack for `GetCursorPos` to populate.
    unsafe { GetCursorPos(&mut pt) }
        .map(|()| (pt.x, pt.y))
        .map_err(|e| format!("GetCursorPos failed: {e}"))
}

fn move_pointer_relative(dx: i32, dy: i32) -> Result<(), String> {
    if dx == 0 && dy == 0 {
        return Ok(());
    }
    let (cx, cy) = cursor_position_result()?;
    // SAFETY: `GetSystemMetrics` is safe to call with virtual screen metric constants.
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    if vw <= 0 || vh <= 0 {
        return Err("virtual screen metrics returned non-positive dimensions".into());
    }
    let abs_x = normalize_absolute(cx.saturating_add(dx), vx, vw);
    let abs_y = normalize_absolute(cy.saturating_add(dy), vy, vh);
    send_inputs(&[mouse_input(
        abs_x,
        abs_y,
        0,
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
    )])
}

/// Normalizes a virtual desktop pixel coordinate into `[0, 65535]` for `SendInput`.
fn normalize_absolute(pos: i32, origin: i32, size: i32) -> i32 {
    if size <= 0 {
        return 0;
    }
    let size = i64::from(size);
    let offset = (i64::from(pos) - i64::from(origin)).clamp(0, size - 1);
    ((offset * 65536 + size - 1) / size).clamp(0, 65535) as i32
}

fn arrow_vk(dir: Direction) -> VIRTUAL_KEY {
    match dir {
        Direction::Up => VK_UP,
        Direction::Down => VK_DOWN,
        Direction::Left => VK_LEFT,
        Direction::Right => VK_RIGHT,
    }
}

fn mouse_input(dx: i32, dy: i32, mouse_data: u32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: mouse_data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn key_input(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn unicode_key_input(scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_inputs(inputs: &[INPUT]) -> Result<(), String> {
    if inputs.is_empty() {
        return Ok(());
    }
    // SAFETY: Setting the calling thread's last-error code to 0 has no memory safety invariants.
    unsafe { SetLastError(NO_ERROR) };
    // SAFETY: `inputs` is a valid slice of initialized `INPUT` structs with matching element size.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if (sent as usize) < inputs.len() {
        let err = windows::core::Error::from_thread();
        return Err(format!(
            "SendInput sent {sent} of {} events: {err}",
            inputs.len()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_maps_back_to_the_same_pixel() {
        let origin = -1920;
        let size = 4480;
        for x in -1920..=2559 {
            let normalized = normalize_absolute(x, origin, size);
            assert!((0..=65535).contains(&normalized));
            let mapped_back = origin + (i64::from(normalized) * i64::from(size) / 65536) as i32;
            assert_eq!(mapped_back, x, "failed for x = {x}");
        }
    }

    #[test]
    fn absolute_clamps_outside_desktop() {
        let origin = -1920;
        let size = 4480;
        assert_eq!(normalize_absolute(-3000, origin, size), 0);
        assert_eq!(
            normalize_absolute(4000, origin, size),
            normalize_absolute(2559, origin, size)
        );
        let mapped_right = origin
            + (i64::from(normalize_absolute(4000, origin, size)) * i64::from(size) / 65536) as i32;
        assert_eq!(mapped_right, 2559);
    }
}
