use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use sdl3::gamepad::{Axis as SdlAxis, Button as SdlButton, Gamepad};
use sdl3::joystick::JoystickId;
use sdl3::{EventPump, GamepadSubsystem, Sdl};

use crate::logic::{Button, PadState};

const SCAN_INTERVAL: Duration = Duration::from_millis(500);
const ACTIVE_THRESHOLD: f32 = 0.3;

const BUTTON_MAP: [(SdlButton, Button); 10] = [
    (SdlButton::South, Button::A),
    (SdlButton::East, Button::B),
    (SdlButton::West, Button::X),
    (SdlButton::North, Button::Y),
    (SdlButton::Start, Button::Start),
    (SdlButton::Back, Button::Back),
    (SdlButton::DPadUp, Button::Up),
    (SdlButton::DPadDown, Button::Down),
    (SdlButton::DPadLeft, Button::Left),
    (SdlButton::DPadRight, Button::Right),
];

struct OpenedPad {
    id: JoystickId,
    pad: Gamepad,
}

/// Manages SDL3 gamepad connections and reads the active controller state.
pub struct Gamepads {
    _sdl: Sdl,
    subsystem: GamepadSubsystem,
    event_pump: EventPump,
    pads: Vec<OpenedPad>,
    active: Option<JoystickId>,
    last_scan: Option<Instant>,
}

impl Gamepads {
    /// Initializes SDL3's gamepad subsystem (without video) and enables background events.
    pub fn open() -> Result<Self, String> {
        // PadGlide runs in the background without a focused window.
        sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");

        let sdl = sdl3::init().map_err(|e| e.to_string())?;
        let subsystem = sdl.gamepad().map_err(|e| e.to_string())?;
        let event_pump = sdl.event_pump().map_err(|e| e.to_string())?;

        Ok(Self {
            _sdl: sdl,
            subsystem,
            event_pump,
            pads: Vec::new(),
            active: None,
            last_scan: None,
        })
    }

    /// Pumps SDL events, updates connected gamepads, and returns the active gamepad's state.
    pub fn read(&mut self) -> Option<PadState> {
        self.event_pump.pump_events();
        while self.event_pump.poll_event().is_some() {}

        self.pads.retain(|entry| entry.pad.connected());
        if let Some(active_id) = self.active
            && !self.pads.iter().any(|entry| entry.id == active_id)
        {
            self.active = None;
        }

        let now = Instant::now();
        if self
            .last_scan
            .is_none_or(|last| now.duration_since(last) >= SCAN_INTERVAL)
        {
            self.last_scan = Some(now);
            self.scan_devices();
        }

        if self.pads.is_empty() {
            return None;
        }

        let states: Vec<(JoystickId, PadState)> = self
            .pads
            .iter()
            .map(|entry| (entry.id, read_pad_state(&entry.pad)))
            .collect();

        let active_id = match self.active {
            Some(id) => {
                let active_used = states
                    .iter()
                    .find(|(entry_id, _)| *entry_id == id)
                    .is_some_and(|(_, state)| is_pad_active(state));
                if !active_used
                    && let Some((other_id, _)) =
                        states.iter().find(|(_, state)| is_pad_active(state))
                {
                    *other_id
                } else {
                    id
                }
            }
            None => states
                .iter()
                .find(|(_, state)| is_pad_active(state))
                .map_or(states[0].0, |(id, _)| *id),
        };

        self.active = Some(active_id);
        states
            .into_iter()
            .find_map(|(id, state)| (id == active_id).then_some(state))
    }

    fn scan_devices(&mut self) {
        let Ok(ids) = self.subsystem.gamepads() else {
            return;
        };
        for id in ids {
            if !self.pads.iter().any(|entry| entry.id == id)
                && let Ok(pad) = self.subsystem.open(id)
            {
                self.pads.push(OpenedPad { id, pad });
            }
        }
    }
}

fn read_pad_state(pad: &Gamepad) -> PadState {
    let mut pressed = BTreeSet::new();
    for (sdl_btn, btn) in BUTTON_MAP {
        if pad.button(sdl_btn) {
            pressed.insert(btn);
        }
    }

    PadState {
        left: (
            normalize_axis(pad.axis(SdlAxis::LeftX)),
            normalize_axis(pad.axis(SdlAxis::LeftY)),
        ),
        right: (
            normalize_axis(pad.axis(SdlAxis::RightX)),
            normalize_axis(pad.axis(SdlAxis::RightY)),
        ),
        left_trigger: normalize_axis(pad.axis(SdlAxis::TriggerLeft)).clamp(0.0, 1.0),
        pressed,
    }
}

fn is_pad_active(state: &PadState) -> bool {
    !state.pressed.is_empty()
        || state.left.0.hypot(state.left.1) > ACTIVE_THRESHOLD
        || state.right.0.hypot(state.right.1) > ACTIVE_THRESHOLD
        || state.left_trigger > ACTIVE_THRESHOLD
}

/// Normalizes a signed 16-bit SDL axis value into `[-1.0, 1.0]`.
fn normalize_axis(raw: i16) -> f32 {
    if raw < 0 {
        (f32::from(raw) / -f32::from(i16::MIN)).clamp(-1.0, 1.0)
    } else {
        (f32::from(raw) / f32::from(i16::MAX)).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_axis_limits() {
        assert!((normalize_axis(i16::MIN) + 1.0).abs() < 1e-6);
        assert!((normalize_axis(i16::MAX) - 1.0).abs() < 1e-6);
        assert!(normalize_axis(0).abs() < 1e-6);
    }
}
