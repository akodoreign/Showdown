//! Asset layout: where the sfx / voice / music `.ogg` files live and how the
//! manifests that list them are read.
//!
//! Layout (repo root or the shipped game folder):
//! - `assets/sfx/sfx.json` — `{ name: takes }`; files `assets/sfx/<name>_<k>.ogg`
//! - `assets/voice/<lang>/<fighter>/voice.json` — `{ line: takes }`;
//!   files `<line>_<k>.ogg`
//! - `assets/music/<key>.ogg` — looping BGM, one per arena + title/interlude
//!
//! Loading stays manifest-driven like js/audio.js, plus [`crate::Sfx::EXTRA`]:
//! files that shipped on disk but were never wired in JS (`menu`, `gong`,
//! `victory`, `super`) are adopted by the Rust port for menu ticks and
//! stingers.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Title screen theme (js/main.js:125).
pub const MUSIC_TITLE: &str = "banners_at_dawn";
/// Interlude / story card theme (js/main.js:129).
pub const MUSIC_INTERLUDE: &str = "sakura_interlude";

/// Arena id → music key (js/arena.js:12-21 `music` field). Every arena
/// currently uses its own id as its track key; the table keeps the
/// indirection so an arena can share or swap a track without code changes.
pub const ARENA_MUSIC: [(&str, &str); 10] = [
    ("kaiu_wall", "kaiu_wall"),
    ("kakita_garden", "kakita_garden"),
    ("dragon_monastery", "dragon_monastery"),
    ("lion_ford", "lion_ford"),
    ("phoenix_temple", "phoenix_temple"),
    ("scorpion_rooftops", "scorpion_rooftops"),
    ("unicorn_steppe", "unicorn_steppe"),
    ("river_bridge", "river_bridge"),
    ("squid_shrine", "squid_shrine"),
    ("plains_of_thunder", "plains_of_thunder"),
];

/// Every music key the game can request (arenas + title + interlude).
pub fn all_music_keys() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = ARENA_MUSIC.iter().map(|(_, m)| *m).collect();
    v.push(MUSIC_TITLE);
    v.push(MUSIC_INTERLUDE);
    v
}

/// Music key for an arena id; unknown arenas fall back to their own id
/// (js/main.js:261 `arena.music ?? arena.id`).
pub fn arena_music(arena_id: &str) -> &str {
    ARENA_MUSIC
        .iter()
        .find(|(a, _)| *a == arena_id)
        .map(|(_, m)| *m)
        .unwrap_or(arena_id)
}

/// Voice language (js/audio.js `voiceLang`: 'ja' | 'en' | 'off').
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceLang {
    #[default]
    Ja,
    En,
    Off,
}

impl VoiceLang {
    pub fn dir(self) -> Option<&'static str> {
        match self {
            VoiceLang::Ja => Some("ja"),
            VoiceLang::En => Some("en"),
            VoiceLang::Off => None,
        }
    }
    /// The options-menu cycle ja → en → off → ja (js/main.js:154).
    pub fn next(self) -> VoiceLang {
        match self {
            VoiceLang::Ja => VoiceLang::En,
            VoiceLang::En => VoiceLang::Off,
            VoiceLang::Off => VoiceLang::Ja,
        }
    }
}

/// Asset loading failures. Never fatal to the engine: a missing take is
/// skipped (JS `.filter(Boolean)` behaviour) and reported.
#[derive(Debug)]
pub enum AssetError {
    Io(PathBuf, std::io::Error),
    Json(PathBuf, serde_json::Error),
    Decode(PathBuf, String),
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetError::Io(p, e) => write!(f, "{}: {e}", p.display()),
            AssetError::Json(p, e) => write!(f, "{}: bad json: {e}", p.display()),
            AssetError::Decode(p, e) => write!(f, "{}: decode failed: {e}", p.display()),
        }
    }
}

impl std::error::Error for AssetError {}

/// The directory that contains `assets/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetRoot(PathBuf);

impl AssetRoot {
    pub fn new(root: impl Into<PathBuf>) -> AssetRoot {
        AssetRoot(root.into())
    }

    /// Walk up from the executable's folder and then the working directory
    /// looking for `assets/sfx/sfx.json` (dev checkouts run from `rust/`
    /// or `rust/target/...`; shipped builds sit next to `assets/`).
    pub fn discover() -> Option<AssetRoot> {
        let mut starts = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                starts.push(dir.to_path_buf());
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            starts.push(cwd);
        }
        for start in starts {
            let mut cur: Option<&Path> = Some(start.as_path());
            while let Some(dir) = cur {
                if dir.join("assets").join("sfx").join("sfx.json").is_file() {
                    return Some(AssetRoot(dir.to_path_buf()));
                }
                cur = dir.parent();
            }
        }
        None
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
    pub fn sfx_manifest(&self) -> PathBuf {
        self.0.join("assets").join("sfx").join("sfx.json")
    }
    pub fn sfx_take(&self, name: &str, k: u32) -> PathBuf {
        self.0.join("assets").join("sfx").join(format!("{name}_{k}.ogg"))
    }
    pub fn voice_dir(&self, lang: VoiceLang, fighter: &str) -> Option<PathBuf> {
        lang.dir()
            .map(|l| self.0.join("assets").join("voice").join(l).join(fighter))
    }
    pub fn voice_take(&self, lang: VoiceLang, fighter: &str, line: &str, k: u32) -> Option<PathBuf> {
        self.voice_dir(lang, fighter)
            .map(|d| d.join(format!("{line}_{k}.ogg")))
    }
    pub fn music(&self, key: &str) -> PathBuf {
        self.0.join("assets").join("music").join(format!("{key}.ogg"))
    }

    /// `assets/sfx/sfx.json` → name → take count.
    pub fn load_sfx_manifest(&self) -> Result<BTreeMap<String, u32>, AssetError> {
        read_json(&self.sfx_manifest())
    }

    /// `assets/voice/<lang>/<id>/voice.json` → line → take count. `Ok(empty)`
    /// for [`VoiceLang::Off`].
    pub fn load_voice_manifest(
        &self,
        lang: VoiceLang,
        fighter: &str,
    ) -> Result<BTreeMap<String, u32>, AssetError> {
        match self.voice_dir(lang, fighter) {
            Some(d) => read_json(&d.join("voice.json")),
            None => Ok(BTreeMap::new()),
        }
    }

    /// Fighter ids that ship voices in `lang` (sorted directory names).
    pub fn voiced_fighters(&self, lang: VoiceLang) -> Vec<String> {
        let Some(l) = lang.dir() else { return Vec::new() };
        let dir = self.0.join("assets").join("voice").join(l);
        let mut out: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().join("voice.json").is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        out.sort();
        out
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, AssetError> {
    let text = std::fs::read_to_string(path).map_err(|e| AssetError::Io(path.to_path_buf(), e))?;
    // Files are written by Python tools on Windows; tolerate a UTF-8 BOM.
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text).map_err(|e| AssetError::Json(path.to_path_buf(), e))
}
