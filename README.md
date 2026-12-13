# PadGlide

Control your Windows 11 mouse and basic keys with a gamepad.

PadGlide is a lightweight, open-source tool made for using your PC when a mouse and keyboard are out of reach or uncomfortable. It is built for couch PCs, living-room media setups, or simply resting your wrist and hand while browsing, watching videos, or navigating Windows.

## Features

Everything below works today:

- **Smooth pointer movement:** Move the mouse cursor with the left stick. Small tilts move slowly for accuracy, full tilt moves quickly, and diagonal movement stays at the same speed as straight movement. Works across multiple monitors and per-monitor DPI scaling.
- **Precision mode:** Hold the left trigger (`LT`) to slow the cursor down for clicking small targets.
- **Vertical and horizontal scrolling:** Use the right stick to scroll up, down, left, and right.
- **Click, drag, and right-click:** Press `A` to left-click, hold `A` while moving the left stick to drag, and press `B` to right-click. If your controller disconnects or you pause while holding `A`, PadGlide automatically releases the mouse button so it never gets stuck.
- **Basic keyboard controls:** Press `X` for Backspace, `Start` for Enter, and the D-pad for arrow keys. Holding Backspace or a D-pad direction repeats the key automatically.
- **Voice typing shortcut:** Press `Y` to send `Win+H` and bring up Windows voice typing.
- **Manual pause and resume:** Press `Back + Start` together at any time to pause PadGlide (for example, before playing a game) and press `Back + Start` again to resume.
- **Works in the background with hot-plugging:** PadGlide keeps reading your controller even when its window is not focused, detects controllers plugged in or turned on later (checking every half second), and automatically switches to whichever connected controller you start using if another one is idle.
- **Customizable settings:** Adjust cursor speed, scroll speed, stick dead zone, precision speed, and button mappings in a plain text settings file.

## Controls

Default layout (using standard Xbox-style button names):

| Control | Default Action | Details |
| --- | --- | --- |
| **Left stick** | Move mouse cursor | Gentle tilt moves slowly; full tilt moves at full speed. |
| **Left trigger (LT)** | Precision mode | Hold (past 30% pull) to slow the cursor to 30% of normal speed by default. |
| **Right stick** | Scroll | Push up/down to scroll vertically; push left/right to scroll horizontally. |
| **A** | Left-click / Drag | Press to click. Hold `A` and move the left stick to drag; release `A` to drop. |
| **B** | Right-click | Sends a right-click on press. |
| **X** | Backspace | Repeats while held (after a 0.4 s delay, then every 0.05 s). |
| **Y** | Voice typing (`Win+H`) | Press once to open/toggle the Windows voice typing panel. |
| **Start** | Enter | Sent when you release `Start`, so it does not press Enter when using `Back + Start`. |
| **D-pad (Up / Down / Left / Right)** | Arrow keys | Repeats while held (after a 0.4 s delay, then every 0.05 s). |
| **Back + Start** | Pause / Resume | Press both together (in either order) to toggle pause. `Back` alone does nothing. |

> Buttons not listed above (`RT`, `LB`, `RB`, stick clicks, and the Guide/Xbox button) are currently unused. When PadGlide starts, reconnects to a controller, or resumes from pause, any buttons already held down are ignored until you release them.

## Voice Typing

PadGlide lets you open Windows' built-in voice typing panel right from your controller:

1. Move the cursor to a text box and press `A` to click inside it.
2. Press `Y` once. PadGlide sends the `Win+H` shortcut to open and start Windows voice typing.
3. Speak normally. (You do not need to hold `Y` while speaking—PadGlide sends `Win+H` once when you press `Y`, rather than acting as a push-to-talk button.)
4. When you are done, close the voice typing panel using its **X** button. Because the panel belongs to Windows, PadGlide does not close it for you.

**Privacy note:** Windows voice typing requires an internet connection and sends your speech audio to Microsoft for transcription. PadGlide itself records no audio and makes no network connections.

## Getting Started

There is no ready-made download yet, so you will need to build PadGlide from source.

### Requirements

- Windows 11
- Stable [Rust](https://www.rust-lang.org/tools/install) using the **MSVC** toolchain
- **Visual Studio C++ Build Tools** (required by the Rust MSVC toolchain on Windows)

### Build and Run

Open PowerShell or Windows Terminal and run:

```powershell
git clone https://github.com/Yucobay/PadGlide
cd PadGlide
cargo build --release
.\target\release\padglide.exe
```

`SDL3.dll` is included in the repository under `vendor\sdl3\` and is copied next to `padglide.exe` automatically during the build (`target\release\SDL3.dll`). If you move `padglide.exe` to another folder, copy `SDL3.dll` with it—both files must stay in the same folder.

### Stopping PadGlide

PadGlide currently runs in a console window. To stop it, press `Ctrl+C` in that window or close the console window.

## Settings

On the first run, PadGlide automatically creates a settings file at:

```text
%APPDATA%\PadGlide\settings.toml
```

(You can paste `%APPDATA%\PadGlide` into the File Explorer address bar to open the folder.)

Edit the file with any text editor such as Notepad, save it, and **restart PadGlide** for changes to take effect. You only need to include the settings you want to change—anything you leave out keeps its default value. If the file has a syntax error or an invalid value, PadGlide prints a warning to the console, runs with defaults, and leaves your file untouched so you can fix it.

### Available Settings

| Setting | Default | Allowed Values | Description |
| --- | --- | --- | --- |
| `pointer_speed` | `1600.0` | Any finite number `> 0` | Maximum cursor speed in pixels per second at full left-stick tilt. |
| `precision_factor` | `0.3` | Finite number `> 0` and `<= 1.0` | Speed multiplier applied while holding `LT` (for example, `0.3` = 30% of normal speed). |
| `scroll_speed` | `2400.0` | Any finite number `> 0` | Maximum scroll speed in Windows wheel units per second (120 units = 1 standard wheel notch). |
| `dead_zone` | `0.15` | Finite number `>= 0.0` and `< 1.0` | Inner stick area that is ignored to prevent drift. Applies to both sticks. |
| `always_pause` | `[]` | List of executable names | Reserved for future automatic game pause. **Exists in the file, but has no effect yet.** |
| `never_pause` | `["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vlc.exe", "explorer.exe"]` | List of executable names | Reserved for future automatic game pause. **Exists in the file, but has no effect yet.** |
| `[buttons]` | See example below | Action → Button mapping | Remaps actions to controller buttons. |

### Button Mapping Rules

- **Valid action names (case-sensitive):** `LeftClick`, `RightClick`, `Backspace`, `Dictate`, `Enter`.
- **Valid button names (case-sensitive):** `"A"`, `"B"`, `"X"`, `"Y"`, `"Start"`.
- **Reserved buttons:** `"Back"`, `"Up"`, `"Down"`, `"Left"`, and `"Right"` cannot be remapped (they are reserved for the `Back + Start` pause shortcut and arrow keys).
- **No duplicates:** Each action must be mapped to a different button. If you want to swap two buttons, specify both in `[buttons]` so they do not collide with the defaults.
- **Note on `"Start"`:** Any action mapped to `"Start"` triggers when the button is released (not while held) so `Back + Start` can still pause and resume cleanly.

### Example `settings.toml`

This is the default configuration generated on first run:

```toml
pointer_speed = 1600.0
precision_factor = 0.3
scroll_speed = 2400.0
dead_zone = 0.15
always_pause = []
never_pause = [
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vlc.exe",
    "explorer.exe",
]

[buttons]
LeftClick = "A"
RightClick = "B"
Backspace = "X"
Dictate = "Y"
Enter = "Start"
```

## Known Limits

- **No automatic pause in games yet:** PadGlide does not detect games automatically yet. Press `Back + Start` to pause PadGlide before playing a game with your controller.
- **Administrator windows:** Windows blocks simulated mouse and keyboard input from reaching programs running as administrator unless PadGlide is also run as administrator.
- **Steam controller layouts:** Steam's Desktop Layout for controllers can send mouse and keyboard input at the same time as PadGlide, causing double input. Turn off Steam's Desktop Layout if you run Steam in the background.
- **Controller testing:** So far, PadGlide has only been tested with one Xbox-compatible controller. Other SDL3-supported controllers may work, but have not been verified yet.

## Roadmap

Planned features for future versions:

- On-screen **Turkish Q keyboard** that opens automatically when clicking into text fields
- **Notification area (system tray) icon** instead of a console window
- **Automatic pause in games** (making `always_pause` and `never_pause` active)
- **Ready-made downloads** so you do not need Rust or build tools to install PadGlide

## Troubleshooting

PadGlide prints connection status (`Gamepad connected` / `Gamepad disconnected`), pause state (`Paused` / `Resumed`), settings warnings, and Windows input errors directly to its console window.

If buttons are not doing what you expect, set the `PADGLIDE_DEBUG` environment variable before launching PadGlide. It will print every button change and resulting command (pointer movement and scrolling are hidden so the log stays readable):

```powershell
$env:PADGLIDE_DEBUG = "1"
.\target\release\padglide.exe
```

To turn debug output off again in the same PowerShell window:

```powershell
Remove-Item Env:PADGLIDE_DEBUG
```

## For Developers

### Project Layout

- `Cargo.toml` — Crate manifest and dependencies (`sdl3`, `serde`, `toml`, `windows`).
- `build.rs` — Links against `vendor/sdl3` and copies `SDL3.dll` into the Cargo build output directory.
- `vendor/sdl3/` — Bundled `SDL3.dll` and its license (`LICENSE.txt`).
- `src/main.rs` — Entry point, per-monitor DPI awareness setup, main 8 ms polling loop, console logging, and wiring between gamepad input, the logic engine, and Windows input.
- `src/settings.rs` — TOML settings parsing, defaults, validation, and first-run file creation.
- `src/gamepad.rs` — SDL3 gamepad initialization with background events enabled, hot-plug device scanning, active-controller selection, and axis/button normalization.
- `src/logic/mod.rs` — Core data types (`Button`, `Action`, `Direction`, `PadState`, `Rect`).
- `src/logic/stick.rs` — Circular dead zone, quadratic response curve, and sub-pixel accumulator.
- `src/logic/engine.rs` — Pure state machine converting gamepad state and context into `Command` values (click/drag handling, key repeat timers, precision scaling, `Back + Start` pause chord, and disconnect/resume button guards).
- `src/win/input.rs` — Translates commands into Win32 `SendInput` calls (virtual-desktop cursor movement, vertical/horizontal scroll, clicks, keys, and `Win+H`).

### Running Tests and Lints

Run the unit tests (no physical controller required):

```powershell
cargo test
```

Run Clippy to check for lints and common issues:

```powershell
cargo clippy --all-targets
```

### Contributing

Bug reports, controller compatibility feedback, and pull requests are welcome. Because parts of the codebase are still in progress, opening an issue before starting a large change is a good way to avoid duplicated work. Please run `cargo test` and `cargo clippy --all-targets` before submitting a pull request.

## License

PadGlide is licensed under the **MIT License** — see [LICENSE](LICENSE) for details.

SDL3 is included in this repository under the **zlib license** — see [vendor/sdl3/LICENSE.txt](vendor/sdl3/LICENSE.txt).
