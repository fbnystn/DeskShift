//! User settings, kept as a small JSON file in the system's config folder.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub sitting: Option<u16>,
    pub standing: Option<u16>,
    /// Whether the heights saved in the desk are used instead of the two above.
    pub store_on_desk: bool,
    /// Whether the panel asks to copy this computer's heights to the desk; set when the user switches to the desk.
    pub ask_copy: bool,
    pub auto: bool,
    pub sit_minutes: u32,
    pub stand_minutes: u32,
    /// How long before an automatic move the warning appears.
    pub warning_seconds: u32,
    /// How long “Move later” postpones an automatic move.
    pub postpone_minutes: u32,
    /// Whether the same move can be postponed more than once.
    pub postpone_unlimited: bool,
    /// Whether the user has decided about starting at login; until then the panel asks.
    pub autostart_asked: bool,
    /// The desk found last time; see `desk::spawn`.
    pub desk_id: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { sitting: None, standing: None, store_on_desk: false, ask_copy: false, auto: true, sit_minutes: 45, stand_minutes: 20, warning_seconds: 60, postpone_minutes: 10, postpone_unlimited: false, autostart_asked: false, desk_id: None }
    }
}

impl Settings {
    /// The sitting and standing height in use: from this computer or from the desk.
    pub fn heights(&self, memory: Option<&[Option<u16>]>) -> (Option<u16>, Option<u16>) {
        if self.store_on_desk {
            memory.map_or((None, None), crate::logic::memory_heights)
        } else {
            (self.sitting, self.standing)
        }
    }

    /// Whether to offer this computer's heights to the desk: they differ, and the user has not decided yet or the
    /// desk is empty and so cannot be used.
    pub fn asks_to_copy(&self, memory: Option<&[Option<u16>]>) -> bool {
        let Some(memory) = memory.filter(|_| self.store_on_desk) else { return false };
        let (sit, stand) = crate::logic::memory_heights(memory);
        let differ = self.sitting.is_some_and(|h| sit != Some(h)) || self.standing.is_some_and(|h| stand != Some(h));
        differ && (self.ask_copy || memory.iter().all(|h| h.is_none()))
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
    s.postpone_minutes = s.postpone_minutes.clamp(1, 480);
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
            store_on_desk: true,
            ask_copy: true,
            auto: false,
            sit_minutes: 50,
            stand_minutes: 15,
            warning_seconds: 90,
            postpone_minutes: 45,
            postpone_unlimited: true,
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
    fn heights_come_from_the_chosen_place() {
        let mut s = Settings { sitting: Some(1000), standing: Some(5000), ..Settings::default() };
        let memory = [Some(1496), Some(5200)];
        assert_eq!(s.heights(Some(&memory)), (Some(1000), Some(5000)));
        s.store_on_desk = true;
        assert_eq!(s.heights(Some(&memory)), (Some(1496), Some(5200)));
        assert_eq!(s.heights(None), (None, None), "never the computer's heights for an unread desk");
    }

    #[test]
    fn asks_to_copy_until_decided() {
        let mut s = Settings { sitting: Some(1000), standing: Some(5000), store_on_desk: true, ask_copy: true, ..Settings::default() };
        let other = [Some(1496), Some(5200)];
        assert!(s.asks_to_copy(Some(&other)));
        assert!(!s.asks_to_copy(Some(&[Some(1000), Some(5000)])), "same heights");
        assert!(!s.asks_to_copy(None), "not read yet");
        s.ask_copy = false;
        assert!(!s.asks_to_copy(Some(&other)), "decided");
        assert!(s.asks_to_copy(Some(&[None, None])), "an empty desk cannot be used");
        s.store_on_desk = false;
        assert!(!s.asks_to_copy(Some(&[None, None])));
        let nothing = Settings { store_on_desk: true, ask_copy: true, ..Settings::default() };
        assert!(!nothing.asks_to_copy(Some(&other)), "nothing to copy");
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
        assert_eq!((s.postpone_minutes, s.postpone_unlimited), (10, false));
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
    fn postpone_minutes_clamped() {
        let path = temp("postpone");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (stored, loaded) in [(0, 1), (480, 480), (9999, 480)] {
            std::fs::write(&path, format!(r#"{{"postpone_minutes": {stored}}}"#)).unwrap();
            assert_eq!(load(&path).postpone_minutes, loaded, "{stored}");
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
