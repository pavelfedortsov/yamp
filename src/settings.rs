//! Persistent playback and UI preferences.
//!
//! Stored as a small JSON document in the platform config directory
//! (`~/Library/Application Support/dev.yamp.YAMP/settings.json` on macOS). Loading and saving
//! are best-effort: a missing, unreadable or corrupt file simply yields the defaults, and a
//! read-only config directory never breaks playback. Only the windowed app enables persistence
//! (`State::new` outside tests/headless tooling); `--demo` and headless runs never touch it.

use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::model::{RepeatMode, Tab};
use crate::visualizer::Effect;

/// User choices restored on the next launch.
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub tab: Tab,
    pub effect: Effect,
    pub expanded: bool,
    pub playlist_collapsed: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            volume: 0.78,
            muted: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            tab: Tab::Search,
            effect: Effect::default(),
            expanded: false,
            playlist_collapsed: false,
        }
    }
}

/// `settings.json` inside the platform config dir (macOS: `~/Library/Application Support/dev.yamp.YAMP`).
pub fn settings_path() -> Option<PathBuf> {
    ProjectDirs::from("dev", "yamp", "YAMP").map(|dirs| dirs.config_dir().join("settings.json"))
}

/// Reads preferences from `path`. Every field is decoded leniently: a missing file, invalid
/// JSON, a wrong field type or an unknown enum name falls back to the default for that field.
pub fn load_from(path: &Path) -> Prefs {
    let defaults = Prefs::default();
    let Ok(text) = fs::read_to_string(path) else {
        return defaults;
    };
    let Ok(serde_json::Value::Object(object)) = serde_json::from_str::<serde_json::Value>(&text)
    else {
        return defaults;
    };
    let volume = object
        .get("volume")
        .and_then(|value| value.as_f64())
        .map(|value| value as f32)
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(defaults.volume);
    let muted = object.get("muted").and_then(|value| value.as_bool()).unwrap_or(defaults.muted);
    let shuffle =
        object.get("shuffle").and_then(|value| value.as_bool()).unwrap_or(defaults.shuffle);
    let repeat = match object.get("repeat").and_then(|value| value.as_str()) {
        Some("off") => RepeatMode::Off,
        Some("all") => RepeatMode::All,
        Some("one") => RepeatMode::One,
        _ => defaults.repeat,
    };
    let tab = match object.get("tab").and_then(|value| value.as_str()) {
        Some("search") => Tab::Search,
        Some("liked") => Tab::Liked,
        Some("vibe") => Tab::Vibe,
        _ => defaults.tab,
    };
    let effect = object
        .get("effect")
        .and_then(|value| value.as_str())
        .and_then(|name| Effect::ALL.into_iter().find(|mode| mode.name() == name))
        .unwrap_or_default();
    let expanded = object.get("expanded").and_then(|v| v.as_bool()).unwrap_or_default();
    let playlist_collapsed = object.get("playlist_collapsed").and_then(|v| v.as_bool()).unwrap_or_default();
    Prefs { volume, muted, shuffle, repeat, tab, effect, expanded, playlist_collapsed }
}

/// Writes preferences atomically (temp file + rename). Errors are ignored: preferences are a
/// convenience and must never interrupt playback or UI actions.
pub fn save_to(path: &Path, prefs: &Prefs) {
    let repeat = match prefs.repeat {
        RepeatMode::Off => "off",
        RepeatMode::All => "all",
        RepeatMode::One => "one",
    };
    let tab = match prefs.tab {
        Tab::Search => "search",
        Tab::Liked => "liked",
        Tab::Vibe => "vibe",
    };
    let volume = if prefs.volume.is_finite() { prefs.volume.clamp(0.0, 1.0) } else { 0.78 };
    let payload = serde_json::json!({
        "version": 1,
        "volume": volume,
        "muted": prefs.muted,
        "shuffle": prefs.shuffle,
        "repeat": repeat,
        "tab": tab,
        "effect": prefs.effect.name(),
        "expanded": prefs.expanded,
        "playlist_collapsed": prefs.playlist_collapsed,
    });
    let Ok(serialized) = serde_json::to_string_pretty(&payload) else { return };
    let Some(parent) = path.parent() else { return };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, serialized.as_bytes()).is_err() {
        return;
    }
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_path(tag: &str) -> PathBuf {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!("yamp-settings-test-{}-{seq}-{tag}", std::process::id()))
            .join("settings.json")
    }

    #[test]
    fn round_trip_keeps_every_choice() {
        let path = temp_path("roundtrip");
        let prefs = Prefs {
            volume: 0.42,
            muted: true,
            shuffle: true,
            repeat: RepeatMode::One,
            tab: Tab::Vibe,
            effect: Effect::Ridges,
            expanded: true,
            playlist_collapsed: true,
        };
        save_to(&path, &prefs);
        assert_eq!(load_from(&path), prefs);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_or_corrupt_file_falls_back_to_defaults() {
        let path = temp_path("missing");
        assert_eq!(load_from(&path), Prefs::default());
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent).unwrap();
        fs::write(&path, "{not json").unwrap();
        assert_eq!(load_from(&path), Prefs::default());
        let _ = fs::remove_dir_all(parent);
    }

    #[test]
    fn out_of_range_and_unknown_values_are_sanitized() {
        let path = temp_path("sanitize");
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent).unwrap();

        fs::write(
            &path,
            r#"{"volume": 9.5, "muted": true, "shuffle": "yes", "repeat": "forever", "tab": "nowhere", "effect": "unknown", "expanded": 1}"#,
        )
        .unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.volume, 1.0, "volume is clamped to 0..1");
        assert!(loaded.muted);
        assert!(!loaded.shuffle, "wrong field type falls back to the default");
        assert_eq!(loaded.repeat, RepeatMode::Off, "unknown repeat falls back to off");
        assert_eq!(loaded.tab, Tab::Search, "unknown tab falls back to search");
        assert_eq!(loaded.effect, Effect::Classic);
        assert!(!loaded.expanded);

        fs::write(&path, r#"{"volume": -3.0, "repeat": "one", "tab": "vibe"}"#).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.volume, 0.0);
        assert_eq!(loaded.repeat, RepeatMode::One);
        assert_eq!(loaded.tab, Tab::Vibe);
        assert_eq!(loaded.effect, Effect::Classic, "legacy settings retain Classic");
        assert!(!loaded.playlist_collapsed);

        let _ = fs::remove_dir_all(parent);
    }
}
