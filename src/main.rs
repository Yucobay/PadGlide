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
use padglide::settings;
use padglide::win::input;

const LOOP_SLEEP: Duration = Duration::from_millis(8);

fn settings_path() -> PathBuf {
    let base = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("PadGlide").join("settings.toml")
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
            }
            was_connected = connected;
        }

        let pressed = pad.as_ref().map(|p| p.pressed.clone()).unwrap_or_default();
        if debug && pressed != last_pressed {
            println!("Buttons: {pressed:?}");
            last_pressed = pressed;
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
                    } else {
                        println!("Resumed");
                    }
                }
                Command::CheckTextField
                | Command::KeyboardMove(_)
                | Command::KeyboardSelect
                | Command::KeyboardClose => {}
                other => match input::apply(&other) {
                    Ok(()) => input_error_reported = false,
                    Err(err) if !input_error_reported => {
                        eprintln!("Input error: {err}");
                        input_error_reported = true;
                    }
                    Err(_) => {}
                },
            }
        }

        thread::sleep(LOOP_SLEEP);
    }
}
