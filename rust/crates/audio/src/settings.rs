//! Persisted audio settings (ADR-006: fresh JSON replaces localStorage).
//!
//! js/audio.js kept `rs_audio = { m, s, v, lang }` in localStorage; the Rust
//! port stores the same semantics as a JSON file the app places wherever it
//! likes (the engine is path-agnostic — [`AudioSettings::load`] /
//! [`AudioSettings::save`] take the path). A `ui` bus volume is added for the
//! menu sounds the JS version folded into the sfx master.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::assets::VoiceLang;

/// Per-bus linear volumes (0.0 silent … 1.0 unity). Defaults mirror
/// js/audio.js: music 0.55, sfx 0.8, voice 0.9; the adopted `ui` bus starts
/// at unity (its cues carry their own gains).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioSettings {
    /// BGM + stinger bus.
    pub music: f32,
    /// Effects bus.
    pub sfx: f32,
    /// Fighter voice bus.
    pub voice: f32,
    /// Menu / UI bus (new in the port; JS folded UI into `sfx`).
    pub ui: f32,
    /// Voice language (js/audio.js `voiceLang`, options cycle ja → en → off).
    pub voice_lang: VoiceLang,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            music: 0.55,
            sfx: 0.8,
            voice: 0.9,
            ui: 1.0,
            voice_lang: VoiceLang::default(),
        }
    }
}

impl AudioSettings {
    /// Clamp every volume into 0.0 …= 1.0 (js/ui.js sliders never left the
    /// range; a hand-edited file might).
    #[must_use]
    pub fn clamped(mut self) -> Self {
        let c = |x: f32| x.clamp(0.0, 1.0);
        self.music = c(self.music);
        self.sfx = c(self.sfx);
        self.voice = c(self.voice);
        self.ui = c(self.ui);
        self
    }

    /// Linear amplitude → kira [`kira::Decibels`]; ≤ 0.001 maps to silence
    /// (-60 dB) so a zeroed slider is truly silent, matching the JS gain
    /// node's behaviour at 0.
    #[must_use]
    pub fn bus_db(&self, bus: crate::event::Bus) -> kira::Decibels {
        let v = match bus {
            crate::event::Bus::Music => self.music,
            crate::event::Bus::Sfx => self.sfx,
            crate::event::Bus::Voice => self.voice,
            crate::event::Bus::Ui => self.ui,
        };
        linear_to_db(v)
    }

    /// Read + parse a settings file. A missing or unreadable file yields the
    /// defaults (first run); malformed JSON also falls back to defaults but
    /// reports through [`AudioSettings::load_report`]-style callers — here we
    /// keep it simple and non-fatal, like js/audio.js's try/catch around
    /// localStorage.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<AudioSettings>(t.trim_start_matches('\u{feff}')).ok())
            .map(AudioSettings::clamped)
            .unwrap_or_default()
    }

    /// Write the settings as pretty JSON (creating parent directories).
    /// Returns the IO error, if any — the caller decides whether to care
    /// (a read-only install dir must not kill the game).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, format!("{text}\n"))
    }
}

/// `20·log10(linear)`, floored at kira's SILENCE (-60 dB ≈ amplitude 0.001).
#[must_use]
pub fn linear_to_db(linear: f32) -> kira::Decibels {
    if linear <= 0.001 {
        kira::Decibels::SILENCE
    } else {
        kira::Decibels(20.0 * linear.log10())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_js_audio() {
        let s = AudioSettings::default();
        assert!((s.music - 0.55).abs() < 1e-6);
        assert!((s.sfx - 0.8).abs() < 1e-6);
        assert!((s.voice - 0.9).abs() < 1e-6);
        assert_eq!(s.voice_lang, VoiceLang::Ja);
    }

    #[test]
    fn clamped_bounds() {
        let s = AudioSettings { music: -1.0, sfx: 2.0, voice: f32::NAN.min(1.0), ui: 0.5, voice_lang: VoiceLang::En }.clamped();
        assert_eq!(s.music, 0.0);
        assert_eq!(s.sfx, 1.0);
        assert_eq!(s.ui, 0.5);
    }

    #[test]
    fn db_floor_and_unity() {
        assert_eq!(linear_to_db(0.0), kira::Decibels::SILENCE);
        assert_eq!(linear_to_db(1.0), kira::Decibels::IDENTITY);
        assert!((linear_to_db(0.55).0 - (-5.19)).abs() < 0.01);
    }

    #[test]
    fn json_roundtrip_through_file() {
        let dir = std::env::temp_dir().join("rokugan-audio-settings-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("audio.json");
        let s = AudioSettings { music: 0.3, sfx: 1.0, voice: 0.7, ui: 0.9, voice_lang: VoiceLang::Off };
        s.save(&path).unwrap();
        let back = AudioSettings::load(&path);
        assert_eq!(back.music, 0.3);
        assert_eq!(back.voice_lang, VoiceLang::Off);
        // Missing file → defaults, never a panic.
        let missing = AudioSettings::load(&dir.join("nope.json"));
        assert_eq!(missing, AudioSettings::default());
        std::fs::remove_dir_all(&dir).ok();
    }
}
