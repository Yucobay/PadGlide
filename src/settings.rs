use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::logic::{Action, Button};

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub pointer_speed: f32,
    pub precision_factor: f32,
    pub scroll_speed: f32,
    pub dead_zone: f32,
    pub buttons: BTreeMap<Action, Button>,
    pub always_pause: Vec<String>,
    pub never_pause: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        let buttons = BTreeMap::from([
            (Action::LeftClick, Button::A),
            (Action::RightClick, Button::B),
            (Action::Backspace, Button::X),
            (Action::Dictate, Button::Y),
            (Action::Enter, Button::Start),
        ]);
        let never_pause = [
            "chrome.exe",
            "msedge.exe",
            "firefox.exe",
            "brave.exe",
            "opera.exe",
            "vlc.exe",
            "explorer.exe",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        Self {
            pointer_speed: 1600.0,
            precision_factor: 0.3,
            scroll_speed: 2400.0,
            dead_zone: 0.15,
            buttons,
            always_pause: Vec::new(),
            never_pause,
        }
    }
}

#[derive(Deserialize)]
struct RawSettings {
    pointer_speed: Option<f32>,
    precision_factor: Option<f32>,
    scroll_speed: Option<f32>,
    dead_zone: Option<f32>,
    buttons: Option<BTreeMap<Action, Button>>,
    always_pause: Option<Vec<String>>,
    never_pause: Option<Vec<String>>,
}

// Serialize tables after scalars and arrays so TOML emission always succeeds.
#[derive(Serialize)]
struct SerializableSettings<'a> {
    pointer_speed: f32,
    precision_factor: f32,
    scroll_speed: f32,
    dead_zone: f32,
    always_pause: &'a [String],
    never_pause: &'a [String],
    buttons: &'a BTreeMap<Action, Button>,
}

fn validate(settings: &Settings) -> Result<(), String> {
    if !settings.pointer_speed.is_finite() || settings.pointer_speed <= 0.0 {
        return Err("pointer_speed must be finite and greater than 0".into());
    }
    if !settings.scroll_speed.is_finite() || settings.scroll_speed <= 0.0 {
        return Err("scroll_speed must be finite and greater than 0".into());
    }
    if !settings.precision_factor.is_finite()
        || settings.precision_factor <= 0.0
        || settings.precision_factor > 1.0
    {
        return Err("precision_factor must be finite, > 0, and <= 1".into());
    }
    if !settings.dead_zone.is_finite() || !(0.0..1.0).contains(&settings.dead_zone) {
        return Err("dead_zone must be finite, >= 0, and < 1".into());
    }

    let mut seen = BTreeSet::new();
    for (&action, &button) in &settings.buttons {
        if matches!(
            button,
            Button::Back | Button::Up | Button::Down | Button::Left | Button::Right
        ) {
            return Err(format!(
                "action {action:?} cannot be mapped to {button:?}"
            ));
        }
        if !seen.insert(button) {
            return Err(format!("duplicate button mapping for {button:?}"));
        }
    }
    Ok(())
}

pub fn parse(text: &str) -> Result<Settings, String> {
    let raw: RawSettings = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut settings = Settings::default();

    if let Some(v) = raw.pointer_speed {
        settings.pointer_speed = v;
    }
    if let Some(v) = raw.precision_factor {
        settings.precision_factor = v;
    }
    if let Some(v) = raw.scroll_speed {
        settings.scroll_speed = v;
    }
    if let Some(v) = raw.dead_zone {
        settings.dead_zone = v;
    }
    if let Some(overrides) = raw.buttons {
        for (action, button) in overrides {
            settings.buttons.insert(action, button);
        }
    }
    if let Some(v) = raw.always_pause {
        settings.always_pause = v;
    }
    if let Some(v) = raw.never_pause {
        settings.never_pause = v;
    }

    validate(&settings)?;
    Ok(settings)
}

fn write_defaults(path: &Path, defaults: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let serializable = SerializableSettings {
        pointer_speed: defaults.pointer_speed,
        precision_factor: defaults.precision_factor,
        scroll_speed: defaults.scroll_speed,
        dead_zone: defaults.dead_zone,
        always_pause: &defaults.always_pause,
        never_pause: &defaults.never_pause,
        buttons: &defaults.buttons,
    };
    let text = toml::to_string_pretty(&serializable).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

pub fn load(path: &Path) -> (Settings, Option<String>) {
    match fs::read_to_string(path) {
        Ok(text) => match parse(&text) {
            Ok(settings) => (settings, None),
            Err(err) => (Settings::default(), Some(err)),
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            let defaults = Settings::default();
            let warning = write_defaults(path, &defaults).err();
            (defaults, warning)
        }
        Err(err) => (Settings::default(), Some(err.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "padglide_settings_test_{}_{}_{}",
            std::process::id(),
            name,
            n
        ))
    }

    #[test]
    fn empty_text_gives_defaults() {
        let parsed = parse("").unwrap();
        assert_eq!(parsed, Settings::default());
    }

    #[test]
    fn partial_settings_keep_the_rest() {
        let parsed = parse("pointer_speed = 900.0\n").unwrap();
        assert!((parsed.pointer_speed - 900.0).abs() < 1e-5);
        assert!((parsed.dead_zone - 0.15).abs() < 1e-5);
        assert_eq!(parsed.buttons, Settings::default().buttons);
    }

    #[test]
    fn remapping_one_button_keeps_others() {
        let parsed = parse(
            r#"
[buttons]
Dictate = "Start"
Enter = "Y"
"#,
        )
        .unwrap();
        assert_eq!(parsed.buttons.get(&Action::Dictate), Some(&Button::Start));
        assert_eq!(parsed.buttons.get(&Action::Enter), Some(&Button::Y));
        assert_eq!(parsed.buttons.get(&Action::LeftClick), Some(&Button::A));
        assert_eq!(parsed.buttons.get(&Action::RightClick), Some(&Button::B));
        assert_eq!(parsed.buttons.get(&Action::Backspace), Some(&Button::X));
    }

    #[test]
    fn duplicate_button_is_rejected() {
        let res = parse(
            r#"
[buttons]
Dictate = "A"
"#,
        );
        assert!(res.is_err());
    }

    #[test]
    fn invalid_numbers_are_rejected() {
        assert!(parse("dead_zone = 1.0\n").is_err());
        assert!(parse("pointer_speed = -5.0\n").is_err());
        assert!(parse("pointer_speed = nan\n").is_err());
    }

    #[test]
    fn broken_file_warns_and_is_not_overwritten() {
        let path = temp_path("broken").with_extension("toml");
        let original = "pointer_speed = [not valid\n";
        fs::write(&path, original).unwrap();

        let (loaded, warning) = load(&path);
        assert!(warning.is_some());
        assert_eq!(loaded, Settings::default());
        assert_eq!(fs::read_to_string(&path).unwrap(), original);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn missing_file_is_created_and_round_trips() {
        let dir = temp_path("missing_dir");
        let path = dir.join("nested").join("settings.toml");

        let (loaded, warning) = load(&path);
        assert!(warning.is_none());
        assert_eq!(loaded, Settings::default());
        assert!(path.exists());

        let (reloaded, warning2) = load(&path);
        assert!(warning2.is_none());
        assert_eq!(reloaded, Settings::default());

        let _ = fs::remove_dir_all(&dir);
    }
}
