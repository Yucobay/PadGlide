use std::env;
use std::path::PathBuf;
use std::process;
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

use padglide::gamepad::Gamepads;
use padglide::logic::engine::{Command, Context, Engine};
use padglide::logic::keyboard::{Keyboard, Output};
use padglide::settings;
use padglide::win::focus::{FocusEvent, FocusWatcher};
use padglide::win::input;
use padglide::win::keyboard_window::KeyboardWindow;

const LOOP_SLEEP: Duration = Duration::from_millis(8);

fn settings_path() -> PathBuf {
    let base = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("PadGlide").join("settings.toml")
}

fn report_input(result: Result<(), String>, input_error_reported: &mut bool) {
    match result {
        Ok(()) => *input_error_reported = false,
        Err(err) if !*input_error_reported => {
            eprintln!("Input error: {err}");
            *input_error_reported = true;
        }
        Err(_) => {}
    }
}

fn apply_keyboard_output(output: Output, input_error_reported: &mut bool) {
    let result = match output {
        Output::Character(ch) => input::type_character(ch),
        Output::Backspace => input::apply(&Command::Backspace),
        Output::Enter => input::apply(&Command::Enter),
        Output::None => return,
    };
    report_input(result, input_error_reported);
}

fn close_keyboard(
    context: &mut Context,
    focus: &FocusWatcher,
    keyboard_window: Option<&mut KeyboardWindow>,
    debug: bool,
) {
    let was_open = context.keyboard_open;
    if let Some(win) = keyboard_window {
        win.hide();
    }
    context.keyboard_open = false;
    focus.set_watching(false);
    if debug && was_open {
        println!("Keyboard: closed");
    }
}

fn main() {
    // SAFETY: Called once at startup before any screen metrics or cursor queries.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    let (settings, warning) = settings::load(&settings_path());
    if let Some(warning) = warning {
        eprintln!("Settings warning: {warning}");
    }

    let mut gamepads = match Gamepads::open() {
        Ok(gamepads) => gamepads,
        Err(err) => {
            eprintln!("Failed to initialize gamepads: {err}");
            process::exit(1);
        }
    };

    let focus = FocusWatcher::start();
    let mut keyboard_window = match KeyboardWindow::new() {
        Ok(win) => Some(win),
        Err(err) => {
            eprintln!("Failed to create keyboard window: {err}");
            None
        }
    };
    let mut keyboard = Keyboard::new();

    let mut engine = Engine::new(settings);
    let mut context = Context::default();
    // Prime the engine as disconnected so buttons already held at startup are ignored.
    let _ = engine.step(None, &context, 0.0);

    let mut last_tick = Instant::now();
    let mut was_connected = false;
    let mut input_error_reported = false;
    let debug = env::var_os("PADGLIDE_DEBUG").is_some();
    let mut last_pressed = Default::default();

    loop {
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32();
        last_tick = now;

        let pad = gamepads.read();
        let connected = pad.is_some();
        if connected != was_connected {
            if connected {
                println!("Gamepad connected");
            } else {
                println!("Gamepad disconnected");
                close_keyboard(&mut context, &focus, keyboard_window.as_mut(), debug);
            }
            was_connected = connected;
        }

        let pressed = pad.as_ref().map(|p| p.pressed.clone()).unwrap_or_default();
        if debug && pressed != last_pressed {
            println!("Buttons: {pressed:?}");
            last_pressed = pressed;
        }

        while let Some(event) = focus.poll() {
            match event {
                FocusEvent::Open(info) => {
                    let paused = context.paused_by_user || context.paused_by_game;
                    if !paused && let Some(win) = keyboard_window.as_mut() {
                        let was_open = context.keyboard_open;
                        keyboard = Keyboard::new();
                        win.show(info.area, &keyboard);
                        context.keyboard_open = true;
                        focus.set_watching(true);
                        if debug && !was_open {
                            println!("Keyboard: open");
                        }
                    }
                }
                FocusEvent::Left => {
                    close_keyboard(&mut context, &focus, keyboard_window.as_mut(), debug);
                }
            }
        }

        for cmd in engine.step(pad.as_ref(), &context, dt) {
            if debug && !matches!(cmd, Command::MovePointer { .. } | Command::Scroll { .. }) {
                println!("Command: {cmd:?}");
            }
            match cmd {
                Command::TogglePause => {
                    context.paused_by_user = !context.paused_by_user;
                    if context.paused_by_user {
                        println!("Paused");
                        close_keyboard(&mut context, &focus, keyboard_window.as_mut(), debug);
                    } else {
                        println!("Resumed");
                    }
                }
                Command::CheckTextField => {
                    if let Some(pos) = input::cursor_position() {
                        focus.request_check(pos);
                    }
                }
                Command::KeyboardMove(dir) => {
                    if let Some(win) = keyboard_window.as_mut() {
                        keyboard.move_selection(dir);
                        win.redraw(&keyboard);
                    }
                }
                Command::KeyboardSelect => {
                    if let Some(win) = keyboard_window.as_mut() {
                        let output = keyboard.select();
                        apply_keyboard_output(output, &mut input_error_reported);
                        win.redraw(&keyboard);
                    }
                }
                Command::KeyboardClose => {
                    close_keyboard(&mut context, &focus, keyboard_window.as_mut(), debug);
                }
                other => report_input(input::apply(&other), &mut input_error_reported),
            }
        }

        if let Some(win) = keyboard_window.as_mut() {
            for (row, col) in win.pump() {
                let output = keyboard.press(row, col);
                apply_keyboard_output(output, &mut input_error_reported);
                win.redraw(&keyboard);
            }
        }

        thread::sleep(LOOP_SLEEP);
    }
}
