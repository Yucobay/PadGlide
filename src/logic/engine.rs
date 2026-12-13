use std::collections::{BTreeMap, BTreeSet};

use crate::logic::stick::{self, Accumulator};
use crate::logic::{Action, Button, Direction, PadState};
use crate::settings::Settings;

const MAX_DT: f32 = 0.05;
const INITIAL_REPEAT_DELAY: f32 = 0.4;
const REPEAT_INTERVAL: f32 = 0.05;
const REPEAT_EPS: f32 = 1e-4;
const PRECISION_THRESHOLD: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    MovePointer { dx: i32, dy: i32 },
    Scroll { vertical: i32, horizontal: i32 },
    LeftDown,
    LeftUp,
    RightClick,
    Backspace,
    Enter,
    Arrow(Direction),
    Dictate,
    CheckTextField,
    KeyboardMove(Direction),
    KeyboardSelect,
    KeyboardClose,
    TogglePause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Context {
    pub keyboard_open: bool,
    pub paused_by_user: bool,
    pub paused_by_game: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RepeatState {
    elapsed: f32,
    delay: f32,
}

impl RepeatState {
    fn new() -> Self {
        Self {
            elapsed: 0.0,
            delay: INITIAL_REPEAT_DELAY,
        }
    }

    fn tick(&mut self, dt: f32) -> bool {
        self.elapsed += dt;
        if self.elapsed + REPEAT_EPS >= self.delay {
            self.elapsed = (self.elapsed - self.delay).max(0.0);
            self.delay = REPEAT_INTERVAL;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Engine {
    settings: Settings,
    pointer_acc: Accumulator,
    scroll_acc: Accumulator,
    prev_pressed: BTreeSet<Button>,
    ignored: BTreeSet<Button>,
    repeat_timers: BTreeMap<Button, RepeatState>,
    left_down: bool,
    start_held: bool,
    start_saw_back: bool,
    chord_fired: bool,
    disconnected: bool,
    was_paused: bool,
}

fn direction_command(dir: Direction, keyboard_open: bool) -> Command {
    if keyboard_open {
        Command::KeyboardMove(dir)
    } else {
        Command::Arrow(dir)
    }
}

impl Engine {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            pointer_acc: Accumulator::default(),
            scroll_acc: Accumulator::default(),
            prev_pressed: BTreeSet::new(),
            ignored: BTreeSet::new(),
            repeat_timers: BTreeMap::new(),
            left_down: false,
            start_held: false,
            start_saw_back: false,
            chord_fired: false,
            disconnected: false,
            was_paused: false,
        }
    }

    fn action_for(&self, button: Button) -> Option<Action> {
        self.settings
            .buttons
            .iter()
            .find_map(|(&action, &mapped)| (mapped == button).then_some(action))
    }

    fn emit_action_on_release(&self, action: Action, keyboard_open: bool, cmds: &mut Vec<Command>) {
        match action {
            Action::LeftClick => {
                if keyboard_open {
                    cmds.push(Command::KeyboardSelect);
                } else {
                    cmds.push(Command::LeftDown);
                    cmds.push(Command::LeftUp);
                    cmds.push(Command::CheckTextField);
                }
            }
            Action::RightClick => {
                if keyboard_open {
                    cmds.push(Command::KeyboardClose);
                } else {
                    cmds.push(Command::RightClick);
                }
            }
            Action::Backspace => cmds.push(Command::Backspace),
            Action::Dictate => cmds.push(Command::Dictate),
            Action::Enter => cmds.push(Command::Enter),
        }
    }

    pub fn step(&mut self, pad: Option<&PadState>, context: &Context, dt: f32) -> Vec<Command> {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_DT)
        } else {
            0.0
        };
        let mut cmds = Vec::new();
        let is_paused = context.paused_by_game || context.paused_by_user;

        let Some(pad) = pad else {
            if self.left_down {
                cmds.push(Command::LeftUp);
                self.left_down = false;
            }
            self.pointer_acc.clear();
            self.scroll_acc.clear();
            self.prev_pressed.clear();
            self.ignored.clear();
            self.repeat_timers.clear();
            self.start_held = false;
            self.start_saw_back = false;
            self.chord_fired = false;
            self.disconnected = true;
            self.was_paused = is_paused;
            return cmds;
        };

        if self.disconnected || (self.was_paused && !is_paused) {
            self.ignored.extend(pad.pressed.iter().copied());
            self.prev_pressed.clear();
            self.repeat_timers.clear();
            self.start_held = false;
            self.start_saw_back = false;
            self.chord_fired = false;
        }
        self.disconnected = false;
        self.ignored.retain(|btn| pad.pressed.contains(btn));

        let eff: BTreeSet<Button> = pad
            .pressed
            .iter()
            .copied()
            .filter(|btn| !self.ignored.contains(btn))
            .collect();

        if context.paused_by_game {
            if self.left_down {
                cmds.push(Command::LeftUp);
                self.left_down = false;
            }
            self.pointer_acc.clear();
            self.scroll_acc.clear();
            self.repeat_timers.clear();
            self.start_held = false;
            self.start_saw_back = false;
            self.chord_fired = false;
            self.prev_pressed = eff;
            self.was_paused = true;
            return cmds;
        }

        if context.paused_by_user {
            if self.left_down {
                cmds.push(Command::LeftUp);
                self.left_down = false;
            }
            self.pointer_acc.clear();
            self.scroll_acc.clear();
            self.repeat_timers.clear();
            self.start_held = false;
            self.start_saw_back = false;

            let back_now = eff.contains(&Button::Back);
            let start_now = eff.contains(&Button::Start);
            if back_now && start_now {
                if !self.chord_fired {
                    cmds.push(Command::TogglePause);
                    self.chord_fired = true;
                }
            } else {
                self.chord_fired = false;
            }

            self.prev_pressed = eff;
            self.was_paused = true;
            return cmds;
        }

        self.was_paused = false;

        let back_now = eff.contains(&Button::Back);
        let start_now = eff.contains(&Button::Start);
        let start_was = self.prev_pressed.contains(&Button::Start);

        if !start_was && start_now {
            self.start_held = true;
            self.start_saw_back = back_now;
        } else if start_now && back_now {
            self.start_saw_back = true;
        }

        if start_now && back_now {
            if !self.chord_fired {
                cmds.push(Command::TogglePause);
                self.chord_fired = true;
            }
        } else {
            self.chord_fired = false;
        }

        if start_was && !start_now {
            if self.start_held && !self.start_saw_back
                && let Some(action) = self.action_for(Button::Start) {
                    self.emit_action_on_release(action, context.keyboard_open, &mut cmds);
                }
            self.start_held = false;
            self.start_saw_back = false;
        }

        let mappings: Vec<(Action, Button)> = self
            .settings
            .buttons
            .iter()
            .map(|(&action, &button)| (action, button))
            .collect();

        for (action, button) in mappings {
            if button == Button::Start {
                continue;
            }
            let was = self.prev_pressed.contains(&button);
            let now = eff.contains(&button);

            if !was && now {
                match action {
                    Action::LeftClick => {
                        if context.keyboard_open {
                            cmds.push(Command::KeyboardSelect);
                        } else {
                            cmds.push(Command::LeftDown);
                            self.left_down = true;
                        }
                    }
                    Action::RightClick => {
                        if context.keyboard_open {
                            cmds.push(Command::KeyboardClose);
                        } else {
                            cmds.push(Command::RightClick);
                        }
                    }
                    Action::Backspace => {
                        cmds.push(Command::Backspace);
                        self.repeat_timers.insert(button, RepeatState::new());
                    }
                    Action::Dictate => cmds.push(Command::Dictate),
                    Action::Enter => cmds.push(Command::Enter),
                }
            } else if was && now {
                if action == Action::Backspace
                    && let Some(timer) = self.repeat_timers.get_mut(&button)
                        && timer.tick(dt) {
                            cmds.push(Command::Backspace);
                        }
            } else if was && !now {
                self.repeat_timers.remove(&button);
                if action == Action::LeftClick && self.left_down {
                    cmds.push(Command::LeftUp);
                    cmds.push(Command::CheckTextField);
                    self.left_down = false;
                }
            }
        }

        for (button, dir) in [
            (Button::Up, Direction::Up),
            (Button::Down, Direction::Down),
            (Button::Left, Direction::Left),
            (Button::Right, Direction::Right),
        ] {
            let was = self.prev_pressed.contains(&button);
            let now = eff.contains(&button);
            if !was && now {
                cmds.push(direction_command(dir, context.keyboard_open));
                self.repeat_timers.insert(button, RepeatState::new());
            } else if was && now {
                if let Some(timer) = self.repeat_timers.get_mut(&button)
                    && timer.tick(dt) {
                        cmds.push(direction_command(dir, context.keyboard_open));
                    }
            } else if was && !now {
                self.repeat_timers.remove(&button);
            }
        }

        let (lx, ly) = stick::curve(pad.left.0, pad.left.1, self.settings.dead_zone);
        let speed = if pad.left_trigger > PRECISION_THRESHOLD {
            self.settings.pointer_speed * self.settings.precision_factor
        } else {
            self.settings.pointer_speed
        };
        let (dx, dy) = self.pointer_acc.add(lx * speed, ly * speed, dt);
        if dx != 0 || dy != 0 {
            cmds.push(Command::MovePointer { dx, dy });
        }

        let (rx, ry) = stick::curve(pad.right.0, pad.right.1, self.settings.dead_zone);
        let (horizontal, vertical) = self.scroll_acc.add(
            rx * self.settings.scroll_speed,
            -ry * self.settings.scroll_speed,
            dt,
        );
        if horizontal != 0 || vertical != 0 {
            cmds.push(Command::Scroll {
                vertical,
                horizontal,
            });
        }

        self.prev_pressed = eff;
        cmds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad_with(buttons: &[Button]) -> PadState {
        PadState {
            pressed: buttons.iter().copied().collect(),
            ..PadState::default()
        }
    }

    #[test]
    fn a_press_and_release() {
        let mut engine = Engine::new(Settings::default());
        let ctx = Context::default();

        let press = engine.step(Some(&pad_with(&[Button::A])), &ctx, 0.016);
        assert_eq!(press, vec![Command::LeftDown]);

        let release = engine.step(Some(&PadState::default()), &ctx, 0.016);
        assert_eq!(release, vec![Command::LeftUp, Command::CheckTextField]);
    }

    #[test]
    fn disconnect_releases_click() {
        let mut engine = Engine::new(Settings::default());
        let ctx = Context::default();

        assert_eq!(
            engine.step(Some(&pad_with(&[Button::A])), &ctx, 0.016),
            vec![Command::LeftDown]
        );
        assert_eq!(engine.step(None, &ctx, 0.016), vec![Command::LeftUp]);
    }

    #[test]
    fn pause_releases_click() {
        let mut engine = Engine::new(Settings::default());
        let ctx = Context::default();
        let paused = Context {
            paused_by_user: true,
            ..Context::default()
        };

        assert_eq!(
            engine.step(Some(&pad_with(&[Button::A])), &ctx, 0.016),
            vec![Command::LeftDown]
        );
        assert_eq!(
            engine.step(Some(&pad_with(&[Button::A])), &paused, 0.016),
            vec![Command::LeftUp]
        );
    }

    #[test]
    fn a_held_while_keyboard_opens() {
        let mut engine = Engine::new(Settings::default());
        let closed = Context::default();
        let open = Context {
            keyboard_open: true,
            ..Context::default()
        };

        assert_eq!(
            engine.step(Some(&pad_with(&[Button::A])), &closed, 0.016),
            vec![Command::LeftDown]
        );
        assert!(engine.step(Some(&pad_with(&[Button::A])), &open, 0.016).is_empty());

        let release = engine.step(Some(&PadState::default()), &open, 0.016);
        assert!(release.contains(&Command::LeftUp));
        assert!(!release.contains(&Command::KeyboardSelect));
    }

    #[test]
    fn a_selects_and_b_closes_when_keyboard_open() {
        let mut engine = Engine::new(Settings::default());
        let open = Context {
            keyboard_open: true,
            ..Context::default()
        };

        assert_eq!(
            engine.step(Some(&pad_with(&[Button::A])), &open, 0.016),
            vec![Command::KeyboardSelect]
        );
        assert!(engine.step(Some(&PadState::default()), &open, 0.016).is_empty());
        assert_eq!(
            engine.step(Some(&pad_with(&[Button::B])), &open, 0.016),
            vec![Command::KeyboardClose]
        );
    }

    #[test]
    fn start_back_does_not_send_enter() {
        let ctx = Context::default();

        for seq in [
            vec![
                vec![Button::Start],
                vec![Button::Start, Button::Back],
                vec![Button::Back],
                vec![],
            ],
            vec![
                vec![Button::Back],
                vec![Button::Start, Button::Back],
                vec![Button::Start],
                vec![],
            ],
        ] {
            let mut engine = Engine::new(Settings::default());
            let mut all = Vec::new();
            for buttons in seq {
                all.extend(engine.step(Some(&pad_with(&buttons)), &ctx, 0.016));
            }
            let toggles = all.iter().filter(|c| **c == Command::TogglePause).count();
            let enters = all.iter().filter(|c| **c == Command::Enter).count();
            assert_eq!(toggles, 1);
            assert_eq!(enters, 0);
        }
    }

    #[test]
    fn start_alone_sends_enter_on_release() {
        let mut engine = Engine::new(Settings::default());
        let ctx = Context::default();

        assert!(engine.step(Some(&pad_with(&[Button::Start])), &ctx, 0.016).is_empty());
        assert!(engine.step(Some(&pad_with(&[Button::Start])), &ctx, 0.016).is_empty());
        assert_eq!(
            engine.step(Some(&PadState::default()), &ctx, 0.016),
            vec![Command::Enter]
        );
    }

    #[test]
    fn user_pause_only_allows_toggle() {
        let mut engine = Engine::new(Settings::default());
        let paused = Context {
            paused_by_user: true,
            ..Context::default()
        };
        let mut pad = pad_with(&[Button::A, Button::X, Button::Up]);
        pad.left = (1.0, 0.0);
        pad.right = (0.0, 1.0);
        assert!(engine.step(Some(&pad), &paused, 0.016).is_empty());

        let toggle = engine.step(Some(&pad_with(&[Button::Back, Button::Start])), &paused, 0.016);
        assert_eq!(toggle, vec![Command::TogglePause]);
    }

    #[test]
    fn game_pause_allows_nothing() {
        let mut engine = Engine::new(Settings::default());
        let paused = Context {
            paused_by_user: true,
            paused_by_game: true,
            keyboard_open: false,
        };
        let mut pad = pad_with(&[Button::A, Button::Back, Button::Start]);
        pad.left = (1.0, 0.0);
        assert!(engine.step(Some(&pad), &paused, 0.016).is_empty());
    }

    #[test]
    fn held_a_does_not_click_after_game_pause() {
        let mut engine = Engine::new(Settings::default());
        let normal = Context::default();
        let paused = Context {
            paused_by_game: true,
            ..Context::default()
        };

        assert_eq!(
            engine.step(Some(&pad_with(&[Button::A])), &normal, 0.016),
            vec![Command::LeftDown]
        );
        assert_eq!(
            engine.step(Some(&pad_with(&[Button::A])), &paused, 0.016),
            vec![Command::LeftUp]
        );
        assert!(
            engine
                .step(Some(&pad_with(&[Button::A])), &normal, 0.016)
                .is_empty()
        );
        assert!(
            engine
                .step(Some(&PadState::default()), &normal, 0.016)
                .is_empty()
        );
        assert_eq!(
            engine.step(Some(&pad_with(&[Button::A])), &normal, 0.016),
            vec![Command::LeftDown]
        );
    }

    #[test]
    fn backspace_repeats() {
        let mut engine = Engine::new(Settings::default());
        let ctx = Context::default();
        let pad = pad_with(&[Button::X]);

        let mut count = 0;
        for _ in 0..50 {
            count += engine
                .step(Some(&pad), &ctx, 0.01)
                .into_iter()
                .filter(|c| *c == Command::Backspace)
                .count();
        }
        assert!(count == 3 || count == 4);
    }

    #[test]
    fn trigger_slows_pointer() {
        let ctx = Context::default();

        let mut normal_engine = Engine::new(Settings::default());
        let normal_pad = PadState {
            left: (1.0, 0.0),
            ..PadState::default()
        };
        let mut normal_dx = 0;
        for _ in 0..20 {
            for cmd in normal_engine.step(Some(&normal_pad), &ctx, 0.016) {
                if let Command::MovePointer { dx, .. } = cmd {
                    normal_dx += dx;
                }
            }
        }

        let mut slow_engine = Engine::new(Settings::default());
        let slow_pad = PadState {
            left: (1.0, 0.0),
            left_trigger: 0.5,
            ..PadState::default()
        };
        let mut slow_dx = 0;
        for _ in 0..20 {
            for cmd in slow_engine.step(Some(&slow_pad), &ctx, 0.016) {
                if let Command::MovePointer { dx, .. } = cmd {
                    slow_dx += dx;
                }
            }
        }

        let expected = normal_dx as f32 * 0.3;
        assert!((slow_dx as f32 - expected).abs() <= 2.0);
    }

    #[test]
    fn stick_down_scrolls_down() {
        let mut engine = Engine::new(Settings::default());
        let ctx = Context::default();
        let pad = PadState {
            right: (0.0, 1.0),
            ..PadState::default()
        };
        let cmds = engine.step(Some(&pad), &ctx, 0.016);
        assert!(cmds.iter().any(|cmd| matches!(
            cmd,
            Command::Scroll {
                vertical,
                horizontal: 0
            } if *vertical < 0
        )));
    }
}
