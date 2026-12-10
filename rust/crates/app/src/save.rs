//! Persisted settings/saves — serde JSON under the host settings directory.
//!
//! ADR-006 fresh saves: one JSON file, no migration path. Windows location is
//! `%LOCALAPPDATA%\RokuganShowdown\settings.json`; other platforms fall back
//! to `~/.rokugan_showdown/settings.json` (portable per ADR-001). A missing or
//! corrupt file degrades to defaults with a warning on stderr — never a crash.

use std::path::{Path, PathBuf};

use rokugan_ui::Settings;
use serde::{Deserialize, Serialize};

use crate::runtime::StageMode;

/// One JSON document: the ui `Settings` (video/audio/input) plus host-side
/// memory of the last bout and match knobs the Options screen does not carry.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveFile {
    /// Video resolution/vsync/shadows, audio buses + voice lang, keybinds.
    pub settings: Settings,
    /// Last locked-in fighters (pre-fills the next match request).
    pub last_p1: String,
    pub last_p2: String,
    /// Last stage id; empty = neutral.
    pub last_arena: String,
    /// CPU difficulty for AI matches (MatchSetup carries none — host knob).
    pub difficulty: f64,
    /// Backdrop style preference (host knob; painted is the JS game's default,
    /// `3d` opts into the Hunyuan3D dioramas). Old saves deserialize to Painted.
    pub stage_mode: StageMode,
    /// Seed of the most recent match (Rematch bumps it deterministically).
    pub seed: u32,
    /// Versioned independently of settings; incompatible progress starts fresh.
    #[serde(default = "rokugan_story::progress::StorySave::fresh", deserialize_with = "read_story")]
    pub story: rokugan_story::progress::StorySave,
}

fn read_story<'de, D: serde::Deserializer<'de>>(d: D) -> Result<rokugan_story::progress::StorySave, D::Error> {
    use rokugan_story::progress::StorySave;
    let value = serde_json::Value::deserialize(d)?;
    Ok(StorySave::from_json(&value.to_string()).unwrap_or_else(|error| {
        eprintln!("save: discarding incompatible story progress: {error:?}");
        StorySave::fresh()
    }))
}

impl Default for SaveFile {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            last_p1: "natsuko".to_string(),
            last_p2: "haruki".to_string(),
            last_arena: String::new(),
            difficulty: 2.0,
            stage_mode: StageMode::default(),
            seed: 7,
            story: rokugan_story::progress::StorySave::fresh(),
        }
    }
}

impl SaveFile {
    /// Load from `path`; missing or corrupt files yield [`SaveFile::default`]
    /// (a parse failure warns on stderr but is never fatal).
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return SaveFile::default();
        };
        match serde_json::from_str::<SaveFile>(&text) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("save: {} is corrupt ({e}); using defaults", path.display());
                SaveFile::default()
            }
        }
    }

    /// Write to `path`, creating parent directories. Pretty JSON so hand
    /// edits stay readable.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("write {}: {e}", path.display()))
    }
}

/// `%LOCALAPPDATA%\RokuganShowdown\settings.json` on Windows, else
/// `~/.rokugan_showdown/settings.json`. None only when home is undiscoverable.
pub fn save_path() -> Option<PathBuf> {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return Some(PathBuf::from(local).join("RokuganShowdown").join("settings.json"));
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;
    Some(home.join(".rokugan_showdown").join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("rokugan_app_save_{}_{}.json", name, std::process::id()));
        p
    }

    #[test]
    fn round_trip_preserves_every_field() {
        let path = tmp("rt");
        let mut s = SaveFile::default();
        s.settings.video.resolution = [1920, 1080];
        s.settings.video.vsync = false;
        s.settings.audio.music = 0.25;
        s.last_p1 = "gendo".into();
        s.last_p2 = "shizue".into();
        s.last_arena = "some_stage".into();
        s.difficulty = 3.0;
        s.stage_mode = StageMode::Diorama;
        s.seed = 99;
        s.save(&path).unwrap();

        let back = SaveFile::load(&path);
        assert_eq!(format!("{back:?}"), format!("{s:?}"));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn corrupt_file_falls_back_to_defaults() {
        let path = tmp("corrupt");
        std::fs::write(&path, b"{ not json at all <<<").unwrap();
        let s = SaveFile::load(&path);
        assert_eq!(format!("{:?}", s.settings.video), format!("{:?}", Video::default()));
        assert_eq!(s.last_p1, "natsuko");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn missing_file_falls_back_to_defaults() {
        let s = SaveFile::load(Path::new("Z:/definitely/not/here/settings.json"));
        assert_eq!(s.seed, 7);
        assert!((s.difficulty - 2.0).abs() < f64::EPSILON);
    }

    #[test]
    fn partial_json_fills_from_defaults() {
        let path = tmp("partial");
        std::fs::write(&path, br#"{"last_p1": "sayo"}"#).unwrap();
        let s = SaveFile::load(&path);
        assert_eq!(s.last_p1, "sayo");
        // serde(default) on the struct fills the rest.
        assert_eq!(s.last_p2, "haruki");
        assert_eq!(s.settings.video.resolution, [1280, 720]);
        std::fs::remove_file(&path).ok();
    }

    use rokugan_ui::Video;
}
