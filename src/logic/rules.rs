use crate::logic::Rect;
use crate::settings::Settings;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForegroundWindow {
    pub exe: String,
    pub area: Rect,
    pub monitor: Rect,
    pub has_caption: bool,
    pub is_maximized: bool,
    pub is_desktop: bool,
}

pub fn is_game(window: &ForegroundWindow, settings: &Settings) -> bool {
    if window.is_desktop {
        return false;
    }
    if settings
        .always_pause
        .iter()
        .any(|exe| exe.eq_ignore_ascii_case(&window.exe))
    {
        return true;
    }
    if settings
        .never_pause
        .iter()
        .any(|exe| exe.eq_ignore_ascii_case(&window.exe))
    {
        return false;
    }
    !(window.has_caption && window.is_maximized)
        && window.monitor.width() > 0
        && window.monitor.height() > 0
        && window.area.left <= window.monitor.left
        && window.area.top <= window.monitor.top
        && window.area.right >= window.monitor.right
        && window.area.bottom >= window.monitor.bottom
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FocusInfo {
    pub editable: bool,
    pub area: Rect,
}

pub fn should_open_keyboard(focus: &FocusInfo, click: (i32, i32)) -> bool {
    focus.editable && focus.area.contains(click.0, click.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor() -> Rect {
        Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        }
    }

    #[test]
    fn fullscreen_game_pauses() {
        let settings = Settings::default();
        let win = ForegroundWindow {
            exe: "eldenring.exe".into(),
            area: monitor(),
            monitor: monitor(),
            has_caption: false,
            is_maximized: false,
            is_desktop: false,
        };
        assert!(is_game(&win, &settings));
    }

    #[test]
    fn maximized_window_does_not_pause() {
        let settings = Settings::default();
        let win = ForegroundWindow {
            exe: "notepad.exe".into(),
            area: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            monitor: monitor(),
            has_caption: true,
            is_maximized: true,
            is_desktop: false,
        };
        assert!(!is_game(&win, &settings));
    }

    #[test]
    fn a_title_bar_only_excludes_maximized_windows() {
        let settings = Settings::default();
        let mut win = ForegroundWindow {
            exe: "program.exe".into(),
            area: monitor(),
            monitor: monitor(),
            has_caption: true,
            is_maximized: true,
            is_desktop: false,
        };
        assert!(!is_game(&win, &settings));
        win.is_maximized = false;
        assert!(is_game(&win, &settings));
    }

    #[test]
    fn browser_video_does_not_pause() {
        let settings = Settings::default();
        let win = ForegroundWindow {
            exe: "Chrome.EXE".into(),
            area: monitor(),
            monitor: monitor(),
            has_caption: false,
            is_maximized: false,
            is_desktop: false,
        };
        assert!(!is_game(&win, &settings));
    }

    #[test]
    fn always_pause_works_in_a_window() {
        let mut settings = Settings::default();
        settings.always_pause.push("retroarch.exe".into());
        let win = ForegroundWindow {
            exe: "RetroArch.exe".into(),
            area: Rect {
                left: 100,
                top: 100,
                right: 900,
                bottom: 700,
            },
            monitor: monitor(),
            has_caption: true,
            is_maximized: true,
            is_desktop: false,
        };
        assert!(is_game(&win, &settings));
    }

    #[test]
    fn desktop_does_not_pause() {
        let settings = Settings::default();
        let win = ForegroundWindow {
            exe: "explorer.exe".into(),
            area: monitor(),
            monitor: monitor(),
            has_caption: false,
            is_maximized: false,
            is_desktop: true,
        };
        assert!(!is_game(&win, &settings));
    }

    #[test]
    fn click_on_a_button_does_not_open() {
        let focus = FocusInfo {
            editable: true,
            area: Rect {
                left: 100,
                top: 200,
                right: 300,
                bottom: 240,
            },
        };
        assert!(!should_open_keyboard(&focus, (50, 220)));
    }

    #[test]
    fn click_in_field_opens() {
        let focus = FocusInfo {
            editable: true,
            area: Rect {
                left: 100,
                top: 200,
                right: 300,
                bottom: 240,
            },
        };
        assert!(should_open_keyboard(&focus, (150, 220)));
    }

    #[test]
    fn read_only_field_does_not_open() {
        let focus = FocusInfo {
            editable: false,
            area: Rect {
                left: 100,
                top: 200,
                right: 300,
                bottom: 240,
            },
        };
        assert!(!should_open_keyboard(&focus, (150, 220)));
    }
}
