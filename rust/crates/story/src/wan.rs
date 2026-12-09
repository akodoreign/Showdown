//! Wan 2.2 lore-clip shot lists — DATA, not rendering. The GPU is shared (Wan 2.2 owns it while
//! the user works), so this crate only carries the shot list + prompts; the user/Claude Code
//! batch-renders later with `C:\AI\wan-batch\batch_while_asleep.py` (see that README).
//!
//! Source of truth: `data/wan_shots.json` (embedded here with `include_str!`). Every clip is
//! OPTIONAL — the app falls back to a still + caption when the file is absent and never blocks.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::model::SCHEMA_VERSION;

/// Clip name constants (content references these, so renames fail loudly at compile time).
pub const MASKS_SWIRL: &str = "masks_swirl";
pub const HALL_OF_MIRRORS: &str = "hall_of_mirrors";
pub const IUCHIBAN_HISTORY: &str = "iuchiban_history";
pub const IRON_BOX: &str = "iron_box";
pub const FACELESS_ENTRANTS: &str = "faceless_entrants";

/// One shot in the list. Fields without `Option` map 1:1 onto the wan-batch shots schema
/// (`C:\AI\wan-batch\shots.example.json`); `scene_ref`/`optional`/`image_todo`/`fallback` are
/// story-side metadata that never goes to the batch script.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WanShot {
    pub name: String,
    /// Which story beat consumes this clip (and why it exists).
    pub scene_ref: String,
    /// Spec marks every current clip `[WAN] optional`.
    pub optional: bool,
    pub prompt: String,
    pub negative: Option<String>,
    pub seed: Option<u64>,
    /// Default 121 frames ≈ 5 s at 24 fps (wan-batch README).
    pub length_frames: Option<u32>,
    /// Start frame path (1280x704 landscape recommended). Null until the art pass fills it.
    pub image: Option<String>,
    /// What art to use as the start frame — TODO note for whoever renders.
    pub image_todo: Option<String>,
    /// What the app shows instead when the clip file is missing.
    pub fallback: Option<String>,
}

/// The embedded shot-list file, parsed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WanShotList {
    pub schema_version: u32,
    pub note: String,
    pub style_anchor: String,
    pub shots: Vec<WanShot>,
}

static SHOTS: OnceLock<Result<WanShotList, String>> = OnceLock::new();

const RAW: &str = include_str!("../data/wan_shots.json");

fn parse() -> Result<WanShotList, String> {
    serde_json::from_str(RAW).map_err(|e| format!("wan_shots.json: {e}"))
}

/// The shot list (parses the embedded JSON; guaranteed valid by tests).
pub fn shots() -> &'static WanShotList {
    SHOTS.get_or_init(|| parse())
        .as_ref()
        .unwrap_or_else(|e| panic!("embedded wan shot list is invalid: {e}"))
}

/// Parse result as a Result (for callers that prefer not to panic; tests use this).
pub fn try_shots() -> Result<WanShotList, String> {
    parse()
}

/// A shot by name.
pub fn by_name(name: &str) -> Option<&'static WanShot> {
    shots().shots.iter().find(|s| s.name == name)
}

/// Export in the exact schema `batch_while_asleep.py` consumes (one JSON array of shot objects,
/// wan-batch keys only). Shots without a start frame are exported with `"image": null` — the
/// renderer MUST fill `image_todo` art before batching; this export is the worklist, not a
/// runnable command yet.
#[must_use]
pub fn to_batch_json() -> String {
    let arr: Vec<serde_json::Value> = shots()
        .shots
        .iter()
        .map(|s| {
            serde_json::json!({
                "name": s.name,
                "prompt": s.prompt,
                "image": s.image,
                "seed": s.seed,
                "length": s.length_frames,
                "negative": s.negative,
            })
        })
        .collect();
    serde_json::to_string_pretty(&arr).expect("serialize batch json")
}

/// Schema stamp helper — keeps the data file aligned with the crate's version constant.
pub fn schema_ok() -> bool {
    shots().schema_version == SCHEMA_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_shot_list_parses_and_is_versioned() {
        let list = try_shots().expect("parse");
        assert_eq!(list.schema_version, SCHEMA_VERSION);
        assert_eq!(list.shots.len(), 5);
        assert!(schema_ok());
    }

    #[test]
    fn shot_names_are_unique_and_constants_match() {
        let list = shots();
        let mut names: Vec<&str> = list.shots.iter().map(|s| s.name.as_str()).collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n);
        for c in [MASKS_SWIRL, HALL_OF_MIRRORS, IUCHIBAN_HISTORY, IRON_BOX, FACELESS_ENTRANTS] {
            assert!(by_name(c).is_some(), "missing clip constant target {c}");
        }
    }

    #[test]
    fn batch_export_matches_wan_batch_schema_keys() {
        let v: serde_json::Value = serde_json::from_str(&to_batch_json()).expect("json");
        let arr = v.as_array().expect("array");
        assert_eq!(arr.len(), shots().shots.len());
        for entry in arr {
            for key in ["name", "prompt", "image", "seed", "length", "negative"] {
                assert!(entry.get(key).is_some(), "wan-batch key missing: {key}");
            }
            // story-side metadata must NOT leak into the batch payload
            assert!(entry.get("scene_ref").is_none());
            assert!(entry.get("image_todo").is_none());
        }
    }

    #[test]
    fn every_prompt_carries_the_style_anchor_and_pg13_guard() {
        for s in shots().shots.iter() {
            assert!(s.prompt.contains("Painterly feudal") || s.prompt.contains("painterly"), "{}", s.name);
            let neg = s.negative.as_deref().unwrap_or("");
            assert!(neg.contains("gore") && neg.contains("blood"), "{} negative lacks PG-13 guard", s.name);
        }
    }
}