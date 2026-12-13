# PadGlide

Control your Windows 11 mouse, basic keys, and an on-screen keyboard with a gamepad.

PadGlide is an open-source tool made for using your PC when a mouse and keyboard are out of reach or uncomfortable. It is built for couch PCs, living-room media setups, or resting your wrist and hand while browsing, watching videos, or navigating Windows.

## Features

- **Smooth pointer movement:** Move the mouse cursor with the left stick. Small tilts move slowly for accuracy, full tilt moves quickly, and diagonal movement stays at the same speed as straight movement. Works across multiple monitors and per-monitor DPI scaling.
- **Precision mode:** Hold the left trigger (`LT`) to slow the cursor down for clicking small targets.
- **Vertical and horizontal scrolling:** Use the right stick to scroll up, down, left, and right.
- **Click, drag, and right-click:** Press `A` to left-click, hold `A` while moving the left stick to drag, and press `B` to right-click. If your controller disconnects, PadGlide pauses (manually or automatically), or PadGlide exits while you are holding `A`, PadGlide releases the mouse button so it does not get stuck.
- **Basic keyboard controls:** Press `X` for Backspace, `Start` for Enter, and the D-pad for arrow keys. Holding Backspace or a D-pad direction repeats the key automatically.
- **On-screen keyboard (Turkish Q layout):** Opens automatically after you left-click into an editable text field with the gamepad, stays on top without taking focus, and closes when you leave the field or press `B`.
- **Voice typing shortcut:** Press `Y` to send `Win+H` and open Windows voice typing.
- **Automatic pause in games and manual pause:** Automatically pauses when a full-screen game (or a program in `always_pause`) is in the foreground, while skipping browsers and media players in `never_pause`. You can also pause and resume manually with `Back + Start` or from the notification area menu.
- **Notification area icon and single instance:** Runs in the background without a console window, shows its current state near the Windows clock, and ensures only one copy runs at a time.
- **Background input with hot-plugging:** Keeps reading your controller while other programs are focused, checks every half second for controllers plugged in or turned on later, and switches to whichever connected controller you start using if another one is idle.
- **Customizable settings:** Adjust cursor speed, scroll speed, stick dead zone, precision speed, game-pause lists, and button mappings in a plain text TOML file.

## Getting Started

### Download and Run

1. Open the [latest release page](https://github.com/Yucobay/PadGlide/releases/latest) and download `PadGlide-0.1.0-windows-x64.zip`.
2. Extract all files from the zip archive into a folder. The archive contains:
   - `padglide.exe`
   - `SDL3.dll`
   - `README.md`
   - `LICENSE`
   - `SDL3-LICENSE.txt`
   - `THIRD-PARTY-LICENSES.txt`
3. Keep `padglide.exe` and `SDL3.dll` in the same folder.
4. Double-click `padglide.exe`.

There is no installer and no console window. PadGlide starts in the background and places an icon in the Windows notification area near the clock (Windows may hide it behind the upward arrow for hidden icons).

Only one copy of PadGlide runs at a time. Launching `padglide.exe` again while it is already running exits without starting a second copy.

**Windows SmartScreen note:** `padglide.exe` is not code-signed, so Windows SmartScreen may show a warning about an unknown publisher when you first run it.

### Stopping PadGlide

Left-click or right-click the PadGlide icon in the notification area and choose **Exit** (`Çıkış` on Turkish Windows).

### Building from Source

#### Requirements

- Windows 11
- Stable [Rust](https://www.rust-lang.org/tools/install) using the **MSVC** toolchain
- **Visual Studio C++ Build Tools** (required by the Rust MSVC toolchain on Windows)

#### Build and Run

Open PowerShell or Windows Terminal and run:

```powershell
git clone https://github.com/Yucobay/PadGlide
cd PadGlide
cargo build --release
.\target\release\padglide.exe
```

`SDL3.dll` is included in the repository under `vendor\sdl3\` and is copied next to `padglide.exe` automatically during the build (`target\release\SDL3.dll`). If you move `padglide.exe` to another folder, copy `SDL3.dll` with it—both files must stay in the same folder.

Release builds (`cargo build --release`) run without a console window. Debug builds (`cargo run` or `cargo build`) keep a console window attached for development output.

## Controls

Default layout (using standard Xbox-style button names):

| Control | Default Action | Details |
| --- | --- | --- |
| **Left stick** | Move mouse cursor | Gentle tilt moves slowly; full tilt moves at full speed. |
| **Left trigger (LT)** | Precision mode | Hold (past 30% pull) to slow the cursor to 30% of normal speed by default. |
| **Right stick** | Scroll | Push up/down to scroll vertically; push left/right to scroll horizontally. |
| **A** | Left-click / Drag / Select key | Press to click; hold and move the left stick to drag; release to drop (and check for a text field). When the on-screen keyboard is open, presses the highlighted key. |
| **B** | Right-click / Close keyboard | Sends a right-click on press. When the on-screen keyboard is open, closes the keyboard instead. |
| **X** | Backspace | Repeats while held (after a 0.4 s delay, then every 0.05 s). Works normally and while the on-screen keyboard is open. |
| **Y** | Voice typing (`Win+H`) | Press once to open the Windows voice typing panel. |
| **Start** | Enter | Sent when you release `Start`, so it does not press Enter when using `Back + Start`. Works normally and while the on-screen keyboard is open. |
| **D-pad (Up / Down / Left / Right)** | Arrow keys / Move keyboard highlight | Repeats while held (after a 0.4 s delay, then every 0.05 s). Moves the highlighted key while the on-screen keyboard is open. |
| **Back + Start** | Pause / Resume | Press both together (in either order) to toggle manual pause. `Back` alone does nothing. Ignored while automatically paused for a game. |

> Buttons not listed above (`RT`, `LB`, `RB`, stick clicks, and the Guide/Xbox button) are unused. When PadGlide starts, reconnects to a controller, or resumes from pause, any buttons already held down are ignored until you release them.

## On-Screen Keyboard

PadGlide includes a built-in on-screen keyboard using the **Turkish Q** layout (`1`–`0`, Turkish letters `ğ`, `ü`, `ş`, `ı`/`I`, `i`/`İ`, `ö`, `ç`, common punctuation, and a bottom row with Shift, Space, Backspace, and Enter).

### Opening and Placement

- After you release the left-click button (`A` by default) inside an editable text field, PadGlide checks the focused control through Windows UI Automation (at 150, 300, and 600 ms after the click) and opens the keyboard if the click landed inside that editable field.
- The keyboard opens on the monitor containing the text field, at the bottom of the work area by default, or at the top if the bottom position would cover the text field.
- The keyboard window stays on top and **does not take focus**, so typed characters go straight into the active text field.

### Typing

- **Move:** Use the **D-pad** to move the highlight across keys (selection wraps at row and column edges, and holding a direction repeats). You can also click keys directly with a mouse without taking focus from the text field.
- **Type a key:** Press **`A`** (or whichever button is mapped to `LeftClick`) to press the highlighted key. Characters are sent as Unicode input so Turkish letters work regardless of the active Windows keyboard layout.
- **Shift (`⇧`):** Highlight `⇧` on the bottom-left and press **`A`** to turn Shift on. Key labels switch to uppercase letters and symbols (`! @ # - _ / : ( ) ? ; '`). Shift turns off automatically after one letter, digit, or symbol (Space, Backspace, and Enter leave Shift on), or you can press `⇧` again to turn it off.
- **Space:** Highlight the wide Space key on the bottom row and press **`A`**.
- **Delete:** Press **`X`** (or your `Backspace` button) directly on the controller, or select `⌫` on the keyboard and press **`A`**.
- **Enter:** Press **`Start`** (or your `Enter` button) directly on the controller, or select `⏎` on the keyboard and press **`A`**.

### Closing

- Press **`B`** (or whichever button is mapped to `RightClick`) to close the keyboard immediately.
- The keyboard also closes automatically when focus leaves the editable text field (checked every 250 ms), when PadGlide pauses (manually or for a game), or when the controller disconnects.

### Privacy and Compatibility Notes

- **Password fields:** The on-screen keyboard also opens in password fields and visibly highlights each key you move to and select. Be careful when other people can see your screen.
- **UI Automation requirement:** The keyboard may not open in programs that do not expose their text fields through Windows UI Automation.

## Voice Typing

PadGlide lets you open Windows' built-in voice typing panel from your controller:

1. Move the cursor to a text box and press `A` to click inside it.
2. Press `Y` once. PadGlide sends the `Win+H` shortcut to open and start Windows voice typing. (If the on-screen keyboard opened and is in the way, press `B` to close it.)
3. Speak normally. You do not need to hold `Y` while speaking—PadGlide sends `Win+H` once when you press `Y`, rather than acting as a push-to-talk button.
4. The panel belongs to Windows, so PadGlide does not close it for you when you are done.

**Privacy and requirements:** Windows voice typing uses the Windows `Win+H` panel and requires whatever Windows needs for it (such as a microphone, a supported Windows setup/language, and an internet connection). Windows sends your speech audio to Microsoft for transcription; PadGlide itself records no audio and makes no network connections.

## Notification Area Icon

While running, PadGlide shows a gamepad icon in the Windows notification area near the clock (Windows may place it behind the upward arrow for hidden icons).

### Icon States

| Icon | Meaning | Tooltip (English / Turkish) |
| --- | --- | --- |
| **Green** | Active (gamepad connected and running) | `PadGlide` |
| **Gray** | Paused (manually or automatically for a game) | `PadGlide - paused` / `PadGlide - duraklatıldı` |
| **Gray with a red dot** | No gamepad connected | `PadGlide - no gamepad` / `PadGlide - kol bağlı değil` |

### Menu

Left-click or right-click the icon to open the menu:

- **Pause / Resume** (`Duraklat` / `Devam et`): Pauses or resumes PadGlide. When automatically paused for a game, choosing **Resume** overrides automatic pause for that program (see below).
- **Settings** (`Ayarlar`): Opens `%APPDATA%\PadGlide\settings.toml` in Notepad. Save the file and restart PadGlide for changes to take effect.
- **Exit** (`Çıkış`): Closes PadGlide cleanly.

Menu labels and tooltips use Turkish when the Windows user interface language is Turkish, and English otherwise.

## Automatic Pause in Games

PadGlide checks the foreground window every 250 ms so it can step out of the way when you play a game with your controller.

### Detection Rule

When checking the foreground window (ignoring PadGlide's own windows), PadGlide decides whether to pause in this exact order:

1. **Desktop:** If the foreground window is the Windows desktop, PadGlide **does not pause**.
2. **`always_pause`:** If the window's executable name matches an entry in `always_pause` (case-insensitive), PadGlide **pauses**—even if the program is running in a normal or maximized window.
3. **`never_pause`:** If the window's executable name matches an entry in `never_pause` (case-insensitive), PadGlide **does not pause**—even if the program is full-screen (for example, full-screen browser videos or VLC).
4. **Full-screen check:** Otherwise, PadGlide **pauses** if the window covers its entire monitor and is **not** a maximized window with a title bar. Standard maximized desktop apps with a title bar do not trigger pause; exclusive full-screen and borderless full-screen games do.

### Behavior and Override

- While automatically paused, PadGlide releases any held left mouse button, closes the on-screen keyboard, turns the notification area icon gray, and ignores all gamepad input—including `Back + Start`—so controller input goes only to the game.
- Switching away from the game resumes PadGlide automatically.
- Clicking **Resume** in the notification area menu overrides automatic pause for that program's executable until PadGlide exits or you pause PadGlide manually (via the menu or `Back + Start`).
- To make an exception permanent, add the executable name (for example, `"game.exe"`) to `never_pause` or `always_pause` in `settings.toml`.

## Settings

On the first run, PadGlide creates a settings file at:

```text
%APPDATA%\PadGlide\settings.toml
```

You can open it from the notification area menu (**Settings** / **Ayarlar**), or by pasting `%APPDATA%\PadGlide` into the File Explorer address bar.

Edit the file in Notepad or another text editor, save it, and **restart PadGlide** for changes to take effect. You only need to include the settings you want to change—anything you leave out keeps its default value. If the file has a syntax error or an invalid value, PadGlide shows a warning notification from the notification area icon, runs with defaults, and leaves your file untouched so you can fix it.

### Available Settings

| Setting | Default | Allowed Values | Description |
| --- | --- | --- | --- |
| `pointer_speed` | `1600.0` | Any finite number `> 0` | Maximum cursor speed in pixels per second at full left-stick tilt. |
| `precision_factor` | `0.3` | Finite number `> 0` and `<= 1.0` | Speed multiplier applied while holding `LT` (for example, `0.3` = 30% of normal speed). |
| `scroll_speed` | `2400.0` | Any finite number `> 0` | Maximum scroll speed in Windows wheel units per second (120 units = 1 standard wheel notch). |
| `dead_zone` | `0.15` | Finite number `>= 0.0` and `< 1.0` | Inner stick area that is ignored to prevent drift. Applies to both sticks. |
| `always_pause` | `[]` | List of executable names | Programs that always pause PadGlide when in the foreground, even in a window. Matched by file name, case-insensitively. Checked before `never_pause`. |
| `never_pause` | `["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vlc.exe", "explorer.exe"]` | List of executable names | Programs that never trigger automatic pause, even in full-screen mode. Matched by file name, case-insensitively. |
| `[buttons]` | See example below | Action → Button mapping | Remaps actions to controller buttons. |

### Button Mapping Rules

- **Valid action names (case-sensitive):** `LeftClick`, `RightClick`, `Backspace`, `Dictate`, `Enter`.
- **Valid button names (case-sensitive):** `"A"`, `"B"`, `"X"`, `"Y"`, `"Start"`.
- **Reserved buttons:** `"Back"`, `"Up"`, `"Down"`, `"Left"`, and `"Right"` cannot be remapped (they are reserved for the `Back + Start` pause shortcut and D-pad arrow/keyboard navigation).
- **No duplicates:** Each action must be mapped to a different button. If you want to swap two buttons, specify both in `[buttons]` so they do not collide with the defaults.
- **Note on `"Start"`:** Any action mapped to `"Start"` triggers when the button is released (not while held) so `Back + Start` can still pause and resume cleanly.
- **On-screen keyboard:** Whichever buttons are mapped to `LeftClick` and `RightClick` are also used to select a key and close the on-screen keyboard.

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

- **Administrator windows:** PadGlide cannot control programs running as administrator. Windows blocks simulated mouse and keyboard input from a standard-privilege process from reaching elevated windows.
- **Unsigned executable:** `padglide.exe` is not code-signed, so Windows SmartScreen may warn about an unknown publisher.
- **On-screen keyboard detection:** The on-screen keyboard relies on Windows UI Automation to recognize editable text fields and may not open in programs that do not expose their text fields through UI Automation.
- **Password fields:** The on-screen keyboard also opens in password fields and highlights each chosen key on screen, so take care when others can see your display.
- **Voice typing:** Voice typing opens the Windows voice typing panel (`Win+H`) and depends on what Windows requires for it to work.
- **Automatic pause heuristic:** Games running in a regular window do not pause PadGlide automatically unless added to `always_pause`, and full-screen non-game apps not in `never_pause` will pause PadGlide unless added to `never_pause` or resumed from the menu.
- **Steam controller layouts:** Steam's Desktop Layout for controllers can send mouse and keyboard input at the same time as PadGlide, causing double input. Turn off Steam's Desktop Layout if you run Steam in the background.
- **Controller testing:** So far, PadGlide has only been tested with one Xbox-compatible controller. Other SDL3-supported controllers may work, but have not been verified yet.

## Troubleshooting

Settings warnings appear as notifications from the notification area icon, and fatal startup errors show a Windows error dialog.

If buttons or automatic pause are not behaving as expected, set the `PADGLIDE_DEBUG` environment variable before starting PadGlide. Because the release build has no console window, redirect its output to a file from the folder containing `padglide.exe`:

```powershell
$env:PADGLIDE_DEBUG = "1"
Start-Process .\padglide.exe -RedirectStandardOutput padglide.log -RedirectStandardError padglide-errors.log
```

Stop PadGlide from its notification area menu (**Exit**), then open `padglide.log` (and `padglide-errors.log` for errors) to inspect connection events (`Gamepad connected` / `Gamepad disconnected`), pause and automatic game-pause transitions, keyboard open/close events, button changes, commands, and errors.

To keep logs readable and protect privacy:

- Pointer movement and scrolling are not logged.
- What you move to or type with the on-screen keyboard is not logged (button presses, key navigation/selection, Backspace, Enter, and typed characters are omitted while the on-screen keyboard is open).

To turn debug logging off again in the same PowerShell window:

```powershell
Remove-Item Env:PADGLIDE_DEBUG
```

## For Developers

### Project Layout

- `Cargo.toml` — Crate manifest and dependencies (`sdl3`, `serde`, `toml`, `windows`).
- `build.rs` — Links against `vendor/sdl3` and copies `SDL3.dll` into the Cargo build output directory.
- `vendor/sdl3/` — Bundled `SDL3.dll` and its license (`LICENSE.txt`).
- `src/lib.rs` — Library root exporting `gamepad`, `logic`, `settings`, and `win`.
- `src/main.rs` — Entry point (`windows_subsystem = "windows"` in release builds), per-monitor DPI awareness setup, single-instance check, 8 ms main loop, 250 ms foreground check, debug logging, and wiring between all subsystems.
- `src/settings.rs` — TOML settings parsing, defaults, validation, and first-run file creation.
- `src/gamepad.rs` — SDL3 gamepad initialization with background events enabled, hot-plug device scanning (every 500 ms), active-controller selection, and axis/button normalization.
- `src/logic/mod.rs` — Core data types (`Button`, `Action`, `Direction`, `PadState`, `Rect`).
- `src/logic/stick.rs` — Circular dead zone, quadratic response curve, and sub-pixel accumulator.
- `src/logic/engine.rs` — Pure state machine converting gamepad state and context into `Command` values (click/drag handling, key repeat timers, precision scaling, on-screen keyboard commands, `Back + Start` pause chord, game-pause suppression, and disconnect/resume button guards).
- `src/logic/keyboard.rs` — Pure Turkish Q on-screen keyboard state (rows, shifted symbols and Turkish capitals, one-shot Shift, wrap-around navigation, and monitor placement).
- `src/logic/rules.rs` — Pure rules for automatic game pause (`always_pause`, `never_pause`, desktop exclusion, full-screen check) and whether a click should open the on-screen keyboard.
- `src/win/mod.rs` — Windows integration module root.
- `src/win/input.rs` — Translates commands into Win32 `SendInput` calls (virtual-desktop cursor movement, vertical/horizontal scroll, clicks, keys, `Win+H`, and Unicode character typing) and reads cursor position.
- `src/win/focus.rs` — Background Windows UI Automation thread that checks clicked elements for editable text fields and watches focus while the on-screen keyboard is open.
- `src/win/foreground.rs` — Foreground window inspection (executable name, bounds, monitor bounds, title bar, maximized state, desktop check) and the named-mutex single-instance guard.
- `src/win/keyboard_window.rs` — Topmost, non-activating Win32 GDI overlay window that renders the on-screen keyboard and handles direct mouse clicks on keys.
- `src/win/tray.rs` — Notification area icon (generated for active, paused, and no-gamepad states), Turkish/English menu and tooltips, balloon notifications, and taskbar-restart handling.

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

Bug reports, controller compatibility feedback, and pull requests are welcome. Opening an issue before starting a large change is a good way to avoid duplicated work. Please run `cargo test` and `cargo clippy --all-targets` before submitting a pull request.

## License

PadGlide is licensed under the **MIT License** — see [LICENSE](LICENSE) for details.

SDL3 is included in this repository under the **zlib license** — see [vendor/sdl3/LICENSE.txt](vendor/sdl3/LICENSE.txt) (distributed as `SDL3-LICENSE.txt` in the release archive). The licenses of the Rust crates built into `padglide.exe` are in `THIRD-PARTY-LICENSES.txt` in the release archive.
