//! User settings, kept as a small JSON file in the system's config folder.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub sitting: Option<u16>,
    pub standing: Option<u16>,
    pub auto: bool,
    pub sit_minutes: u32,
    pub stand_minutes: u32,
    /// How long before an automatic move the warning appears.
    pub warning_seconds: u32,
    /// Whether the user has decided about starting at login; until then the panel asks.
    pub autostart_asked: bool,
    /// The desk found last time; see `desk::spawn`.
    pub desk_id: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { sitting: None, standing: None, auto: true, sit_minutes: 45, stand_minutes: 20, warning_seconds: 60, autostart_asked: false, desk_id: None }
    }
}

/// Reads the settings; a missing or unreadable file gives the defaults, out-of-range values are corrected.
/// An unreadable file, e.g. after a typo, is kept as `settings.json.bad`, since the next save would replace it.
pub fn load(path: &Path) -> Settings {
    let mut s: Settings = match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            eprintln!("DeskShift: settings file is unreadable, kept as settings.json.bad: {e}");
            let _ = std::fs::rename(path, path.with_extension("json.bad"));
            Settings::default()
        }),
        Err(_) => Settings::default(),
    };
    s.sit_minutes = s.sit_minutes.clamp(5, 180);
    s.stand_minutes = s.stand_minutes.clamp(5, 120);
    // Well below the 3 min without input that count as away, which would stop the warning.
    s.warning_seconds = s.warning_seconds.clamp(15, 120);
    s.sitting = s.sitting.filter(|h| *h <= crate::logic::HEIGHT_MAX);
    s.standing = s.standing.filter(|h| *h <= crate::logic::HEIGHT_MAX);
    s
}

/// Writes a new file and swaps it in, so a crash while writing cannot damage the saved settings.
pub fn save(path: &Path, s: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = path.with_extension("json.new");
    let mut file = std::fs::File::create(&new)?;
    file.write_all(&serde_json::to_vec_pretty(s)?)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(new, path)
}

pub fn default_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("DeskShift").join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("deskshift-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn roundtrip() {
        let path = temp("roundtrip");
        let s = Settings {
            sitting: Some(1419),
            standing: Some(5480),
            auto: false,
            sit_minutes: 50,
            stand_minutes: 15,
            warning_seconds: 90,
            autostart_asked: true,
            desk_id: Some("78d4c512-a871-2a99-1131-74adae761e86".into()),
        };
        save(&path, &s).unwrap();
        assert_eq!(load(&path), s);
    }

    #[test]
    fn failed_save_keeps_the_old_file() {
        let path = temp("failed-save");
        let old = Settings { sitting: Some(1419), ..Settings::default() };
        save(&path, &old).unwrap();
        // A folder in the way of the new file makes writing it fail.
        std::fs::create_dir(path.with_extension("json.new")).unwrap();
        assert!(save(&path, &Settings::default()).is_err());
        assert_eq!(load(&path), old);
    }

    #[test]
    fn missing_file_gives_defaults() {
        assert_eq!(load(&temp("missing")), Settings::default());
    }

    #[test]
    fn corrupt_file_gives_defaults_and_is_kept() {
        let path = temp("corrupt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let typo = r#"{"sitting": 1419, "sit_minutes": 22.5}"#;
        std::fs::write(&path, typo).unwrap();
        assert_eq!(load(&path), Settings::default());
        save(&path, &Settings::default()).unwrap();
        assert_eq!(std::fs::read_to_string(path.with_extension("json.bad")).unwrap(), typo);
    }

    #[test]
    fn minutes_clamped() {
        let path = temp("clamped");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"sit_minutes": 0, "stand_minutes": 999}"#).unwrap();
        let s = load(&path);
        assert_eq!((s.sit_minutes, s.stand_minutes), (5, 120));
        std::fs::write(&path, r#"{"sit_minutes": 999, "stand_minutes": 0}"#).unwrap();
        let s = load(&path);
        assert_eq!((s.sit_minutes, s.stand_minutes), (180, 5));
    }

    #[test]
    fn settings_from_before_the_warning_time_keep_60s() {
        let path = temp("old");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"sitting": 1419, "standing": 5480, "auto": false, "sit_minutes": 50, "stand_minutes": 15, "desk_id": "a"}"#).unwrap();
        let s = load(&path);
        assert_eq!(s.warning_seconds, 60);
        assert_eq!((s.sitting, s.standing, s.auto, s.sit_minutes, s.stand_minutes), (Some(1419), Some(5480), false, 50, 15));
        assert_eq!(s.desk_id.as_deref(), Some("a"));
    }

    #[test]
    fn warning_seconds_clamped() {
        let path = temp("warning");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (stored, loaded) in [(0, 15), (14, 15), (15, 15), (120, 120), (121, 120), (9999, 120)] {
            std::fs::write(&path, format!(r#"{{"warning_seconds": {stored}}}"#)).unwrap();
            assert_eq!(load(&path).warning_seconds, loaded, "{stored}");
        }
    }

    #[test]
    fn heights_out_of_range_dropped() {
        let path = temp("heights");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"sitting": 7000, "standing": 5000}"#).unwrap();
        let s = load(&path);
        assert_eq!((s.sitting, s.standing), (None, Some(5000)));
    }

    #[test]
    fn default_path_ends_in_app_folder() {
        assert!(default_path().ends_with("DeskShift/settings.json"));
    }
}
