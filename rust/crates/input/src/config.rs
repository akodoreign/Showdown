//! Persisted input settings — the `rs_keys` / `rs_pad` / `rs_pad_preset` /
//! `rs_padowner` localStorage replacement (ADR-006: fresh JSON saves, same
//! semantics). One file holds everything; a corrupt or missing file falls
//! back to defaults exactly like js/input.js's `loadJSON` try/catch (:30).
//!
//! Pad ownership is keyed by `"vendor:product"` identity instead of the JS
//! `gamepad.index`: gilrs [`GamepadId`]s are only valid for one Gilrs context,
//! and vendor:product survives restarts. Two identical pads collide on the
//! key — the options screen can reassign with [`InputConfig::assign_pad`].

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::bindings::{resolve_keys, KeymapSave, ResolvedKeys};
use crate::padmap::{PadMap, PadMapSave, PadPreset};
use crate::socd::SocdMode;

/// Engine-side input tuning (not part of the js surface — upgrades, ADR-012).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputTuning {
    /// SOCD cleaning mode (default: js parity so U1 motion inputs are stable).
    pub socd: SocdMode,
    /// Sub-frame tap latch window in polls; 0 = old js sampling semantics.
    pub tap_window_frames: u32,
    /// Menu hold-to-repeat initial delay (frames at 60 Hz).
    pub menu_repeat_delay_frames: u32,
    /// Menu hold-to-repeat step interval (frames).
    pub menu_repeat_interval_frames: u32,
    /// Flip the stick-Y sign assumption if hardware reports opposite to W3C
    /// (see [`crate::padmap::stick_depth`]).
    pub invert_stick_y: bool,
}

impl Default for InputTuning {
    fn default() -> Self {
        Self {
            socd: SocdMode::default(),
            tap_window_frames: 2,
            menu_repeat_delay_frames: 20,
            menu_repeat_interval_frames: 4,
            invert_stick_y: false,
        }
    }
}

/// The whole persisted config (one JSON file).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InputConfig {
    /// P1 saved keymap (partial — missing actions take the js defaults).
    pub keys_p1: KeymapSave,
    /// P2 saved keymap.
    pub keys_p2: KeymapSave,
    /// Which padmap preset is active.
    pub pad_preset: PadPreset,
    /// The custom padmap when `pad_preset == Custom` (fields optional —
    /// pre-Modern partial saves fill from Classic, js :74-76).
    pub custom_pad: Option<PadMapSave>,
    /// `"vendor:product"` → player number (1 or 2).
    pub pad_owner: BTreeMap<String, i32>,
    /// Engine tuning knobs.
    pub tuning: InputTuning,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            keys_p1: KeymapSave::new(),
            keys_p2: KeymapSave::new(),
            pad_preset: PadPreset::default(),
            custom_pad: None,
            pad_owner: BTreeMap::new(),
            tuning: InputTuning::default(),
        }
    }
}

/// Everything the hub needs per frame, precomputed from an [`InputConfig`].
pub struct ResolvedInput {
    /// Per-player resolved keymaps (index 0 = P1).
    pub keys: [ResolvedKeys; 2],
    /// The active padmap (preset/custom merge applied).
    pub padmap: PadMap,
    pub preset: PadPreset,
    pub tuning: InputTuning,
}

impl InputConfig {
    /// js constructor parity (:36-43 keymaps, :70-79 pad presets).
    #[must_use]
    pub fn resolve(&self) -> ResolvedInput {
        let keys = [
            resolve_keys(1, &self.keys_p1),
            resolve_keys(2, &self.keys_p2),
        ];
        let padmap = match self.pad_preset {
            PadPreset::Modern => PadMap::modern(),
            PadPreset::Classic => PadMap::classic(),
            // js spreads `...customPad` — a null customPad degenerates to the
            // Classic base with the HK adoption rule (into_map). A missing
            // save where JS would have crashed on `.HK` degrades gracefully.
            PadPreset::Custom => self
                .custom_pad
                .as_ref()
                .map_or_else(PadMap::classic, |s| s.clone().into_map()),
        };
        ResolvedInput { keys, padmap, preset: self.pad_preset, tuning: self.tuning.clone() }
    }

    /// js gamepadconnected handler (:56-62): an unowned pad goes to the first
    /// free player. Deviation from js (which force-assigns P2 once P1 is used
    /// even when both players have pads): a third pad stays UNASSIGNED
    /// (returns 0, no entry recorded) so the options UI can prompt instead of
    /// silently double-binding.
    pub fn assign_pad(&mut self, identity: &str) -> i32 {
        if let Some(&p) = self.pad_owner.get(identity) {
            return p;
        }
        let used1 = self.pad_owner.values().any(|v| *v == 1);
        let used2 = self.pad_owner.values().any(|v| *v == 2);
        let player = if !used1 { 1 } else if !used2 { 2 } else { 0 };
        if player != 0 {
            self.pad_owner.insert(identity.to_string(), player);
        }
        player
    }

    /// js `assignPad(index, player)` (:67) — explicit options-screen override.
    pub fn set_pad_owner(&mut self, identity: &str, player: i32) {
        if (1..=2).contains(&player) {
            self.pad_owner.insert(identity.to_string(), player);
        } else {
            self.pad_owner.remove(identity);
        }
    }

    /// Load from a JSON file; missing/corrupt → defaults (js loadJSON :30).
    /// Tolerates a UTF-8 BOM like the audio crate's reader.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        serde_json::from_str(text).unwrap_or_else(|_| Self::default())
    }

    /// Pretty-print to a JSON file, creating parent directories. Errors are
    /// the caller's to log (js saveJSON swallowed storage failures; the game
    /// keeps running either way).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, format!("{text}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "rokugan_input_test_{tag}_{}.json",
            std::process::id()
        ))
    }

    #[test]
    fn defaults_resolve_to_js_tables() {
        let cfg = InputConfig::default();
        let r = cfg.resolve();
        assert_eq!(r.preset, PadPreset::Modern);
        use crate::bindings::KeyAction;
        use winit::keyboard::KeyCode;
        assert_eq!(r.keys[0].codes(KeyAction::Up), vec![KeyCode::KeyW]);
        assert_eq!(r.keys[1].codes(KeyAction::Start), vec![KeyCode::NumpadEnter, KeyCode::Backspace]);
        assert_eq!(r.padmap.hk, vec![1], "modern default");
        assert_eq!(r.tuning, InputTuning::default());
    }

    #[test]
    fn config_roundtrip_through_file() {
        let path = tmp_path("roundtrip");
        let mut cfg = InputConfig::default();
        cfg.keys_p1.insert(
            crate::bindings::KeyAction::A,
            vec![winit::keyboard::KeyCode::KeyZ],
        );
        cfg.pad_owner.insert("045e:0b12".to_string(), 1);
        cfg.tuning.socd = SocdMode::Neutral;
        cfg.save(&path).expect("save");
        let loaded = InputConfig::load(&path);
        assert_eq!(loaded, cfg);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn corrupt_or_missing_file_falls_back_to_defaults() {
        let path = tmp_path("corrupt");
        std::fs::write(&path, b"{ not json at all").unwrap();
        assert_eq!(InputConfig::load(&path), InputConfig::default());
        // BOM tolerance.
        let json = serde_json::to_string(&InputConfig::default()).expect("serialize defaults");
        std::fs::write(&path, format!("\u{feff}{json}")).ok();
        let _ = std::fs::remove_file(&path);
        assert_eq!(InputConfig::load(Path::new("/nonexistent/rokugan.json")), InputConfig::default());
    }

    #[test]
    fn assign_pad_first_free_player() {
        let mut cfg = InputConfig::default();
        assert_eq!(cfg.assign_pad("a:1"), 1); // P1 free → P1
        assert_eq!(cfg.assign_pad("b:2"), 2); // P1 used → P2
        assert_eq!(cfg.assign_pad("c:3"), 0); // both used → unassigned (deviation from js double-bind)
        assert_eq!(cfg.assign_pad("a:1"), 1); // known identity keeps its owner
        assert!(cfg.pad_owner.get("c:3").is_none());
    }

    #[test]
    fn custom_preset_merge() {
        let mut cfg = InputConfig::default();
        cfg.pad_preset = PadPreset::Custom;
        // No save → classic base (js would crash here; we degrade).
        assert_eq!(cfg.resolve().padmap, PadMap::classic());
        cfg.custom_pad = Some(PadMapSave { c: Some(vec![5]), ..Default::default() });
        let m = cfg.resolve().padmap;
        assert_eq!(m.c, vec![5]);
        assert_eq!(m.a, vec![2], "classic fill");
    }
}
