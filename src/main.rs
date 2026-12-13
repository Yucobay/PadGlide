#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::path::PathBuf;
use std::process;
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::PCWSTR;

use padglide::gamepad::Gamepads;
use padglide::logic::engine::{Command, Context, Engine};
use padglide::logic::keyboard::{Keyboard, Output};
use padglide::logic::rules;
use padglide::settings;
use padglide::win::focus::{FocusEvent, FocusWatcher};
use padglide::win::foreground::{SingleInstance, foreground_window};
use padglide::win::input;
use padglide::win::keyboard_window::KeyboardWindow;
use padglide::win::tray::{Tray, TrayEvent, TrayState};

const LOOP_SLEEP: Duration = Duration::from_millis(8);
const FOREGROUND_CHECK_INTERVAL: Duration = Duration::from_millis(250);

fn settings_path() -> PathBuf {
    let base = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("PadGlide").join("settings.toml")
}

fn notepad_path() -> PathBuf {
    let root = env::var_os("SystemRoot")
        .filter(|val| !val.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join("notepad.exe")
}

fn current_exe_name() -> Option<String> {
    env::current_exe().ok().and_then(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
    })
}

fn fatal(message: &str) -> ! {
    eprintln!("{message}");
    let wide_message: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    let wide_title: Vec<u16> = "PadGlide".encode_utf16().chain(Some(0)).collect();
    // SAFETY: `wide_message` and `wide_title` are valid null-terminated UTF-16 strings for this call.
    let _ = unsafe {
        MessageBoxW(
            None,
            PCWSTR(wide_message.as_ptr()),
            PCWSTR(wide_title.as_ptr()),
            MB_OK | MB_ICONERROR,
        )
    };
    process::exit(1);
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

fn set_user_pause(
    paused: bool,
    context: &mut Context,
    focus: &FocusWatcher,
    keyboard_window: Option<&mut KeyboardWindow>,
    debug: bool,
) {
    context.paused_by_user = paused;
    if paused {
        println!("Paused");
        close_keyboard(context, focus, keyboard_window, debug);
    } else {
        println!("Resumed");
    }
}

fn should_log_command(cmd: &Command, keyboard_open: bool) -> bool {
    if matches!(cmd, Command::MovePointer { .. } | Command::Scroll { .. }) {
        return false;
    }
    if keyboard_open
        && matches!(
            cmd,
            Command::KeyboardMove(_)
                | Command::KeyboardSelect
                | Command::Backspace
                | Command::Enter
        )
    {
        return false;
    }
    true
}

fn main() {
    // SAFETY: Called once at startup before any screen metrics or cursor queries.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    let _instance_guard = match SingleInstance::acquire() {
        Ok(Some(guard)) => guard,
        Ok(None) => {
            println!("PadGlide is already running");
            return;
        }
        Err(err) => fatal(&format!("Failed to initialize single-instance guard: {err}")),
    };

    let settings_path = settings_path();
    let (settings, warning) = settings::load(&settings_path);
    if let Some(warning) = &warning {
        eprintln!("Settings warning: {warning}");
    }

    let mut gamepads = match Gamepads::open() {
        Ok(gamepads) => gamepads,
        Err(err) => fatal(&format!("Failed to initialize gamepads: {err}")),
    };

    let mut tray = match Tray::new() {
        Ok(tray) => tray,
        Err(err) => fatal(&format!("Failed to create tray icon: {err}")),
    };
    if let Some(warning) = warning {
        tray.notify(&format!("Settings warning: {warning}"));
    }

    let focus = FocusWatcher::start();
    let mut keyboard_window = match KeyboardWindow::new() {
        Ok(win) => Some(win),
        Err(err) => {
            eprintln!("Failed to create keyboard window: {err}");
            None
        }
    };
    let mut keyboard = Keyboard::new();

    let game_settings = settings.clone();
    let mut engine = Engine::new(settings);
    let mut context = Context::default();
    // Prime the engine as disconnected so buttons already held at startup are ignored.
    let _ = engine.step(None, &context, 0.0);

    let mut last_tick = Instant::now();
    let mut next_foreground_check = last_tick;
    let mut was_connected = false;
    let mut input_error_reported = false;
    let debug = env::var_os("PADGLIDE_DEBUG").is_some();
    let self_exe = current_exe_name();
    let mut last_pressed = Default::default();
    let mut game_pause_exe: Option<String> = None;
    let mut resumed_exe: Option<String> = None;

    'main_loop: loop {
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
            if !context.keyboard_open {
                println!("Buttons: {pressed:?}");
            }
            last_pressed = pressed;
        }

        if now >= next_foreground_check {
            next_foreground_check = now + FOREGROUND_CHECK_INTERVAL;
            if let Some(fg) = foreground_window()
                && !self_exe
                    .as_deref()
                    .is_some_and(|exe| fg.exe.eq_ignore_ascii_case(exe))
            {
                let is_resumed_exe = resumed_exe
                    .as_deref()
                    .is_some_and(|exe| fg.exe.eq_ignore_ascii_case(exe));
                let paused_by_game = !is_resumed_exe && rules::is_game(&fg, &game_settings);
                if paused_by_game {
                    if fg.exe.is_empty() {
                        game_pause_exe = None;
                    } else if game_pause_exe.as_deref() != Some(fg.exe.as_str()) {
                        game_pause_exe = Some(fg.exe.clone());
                    }
                } else {
                    game_pause_exe = None;
                }
                if paused_by_game != context.paused_by_game {
                    context.paused_by_game = paused_by_game;
                    if paused_by_game {
                        close_keyboard(&mut context, &focus, keyboard_window.as_mut(), debug);
                    }
                    if debug {
                        if paused_by_game {
                            if fg.exe.is_empty() {
                                println!("Game pause: on");
                            } else {
                                println!("Game pause: on ({})", fg.exe);
                            }
                        } else {
                            println!("Game pause: off");
                        }
                    }
                }
            }
        }

        for event in tray.poll() {
            match event {
                TrayEvent::TogglePause => {
                    let pause = !(context.paused_by_user || context.paused_by_game);
                    if context.paused_by_game {
                        context.paused_by_game = false;
                        if let Some(exe) = game_pause_exe.take() {
                            resumed_exe = Some(exe);
                        }
                    } else if pause {
                        resumed_exe = None;
                    }
                    set_user_pause(
                        pause,
                        &mut context,
                        &focus,
                        keyboard_window.as_mut(),
                        debug,
                    );
                }
                TrayEvent::OpenSettings => {
                    if let Err(err) = process::Command::new(notepad_path())
                        .arg(&settings_path)
                        .spawn()
                    {
                        let msg = format!("Failed to open settings: {err}");
                        eprintln!("{msg}");
                        tray.notify(&msg);
                    }
                }
                TrayEvent::Exit => break 'main_loop,
            }
        }

        while let Some(event) = focus.poll() {
            match event {
                FocusEvent::Open(info) => {
                    let paused = context.paused_by_user || context.paused_by_game;
                    if connected && !paused && let Some(win) = keyboard_window.as_mut() {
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
            if debug && should_log_command(&cmd, context.keyboard_open) {
                println!("Command: {cmd:?}");
            }
            match cmd {
                Command::TogglePause => {
                    let pause = !context.paused_by_user;
                    if pause {
                        resumed_exe = None;
                    }
                    set_user_pause(
                        pause,
                        &mut context,
                        &focus,
                        keyboard_window.as_mut(),
                        debug,
                    );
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

        let tray_state = if !connected {
            TrayState::NoGamepad
        } else if context.paused_by_user || context.paused_by_game {
            TrayState::Paused
        } else {
            TrayState::Active
        };
        tray.set_state(tray_state);

        if let Some(win) = keyboard_window.as_mut() {
            let can_apply =
                context.keyboard_open && !(context.paused_by_user || context.paused_by_game);
            for (row, col) in win.pump() {
                if !can_apply {
                    continue;
                }
                let output = keyboard.press(row, col);
                apply_keyboard_output(output, &mut input_error_reported);
                win.redraw(&keyboard);
            }
        }

        thread::sleep(LOOP_SLEEP);
    }

    for cmd in engine.step(None, &context, 0.0) {
        if debug && should_log_command(&cmd, context.keyboard_open) {
            println!("Command: {cmd:?}");
        }
        report_input(input::apply(&cmd), &mut input_error_reported);
    }
    close_keyboard(&mut context, &focus, keyboard_window.as_mut(), debug);
}
