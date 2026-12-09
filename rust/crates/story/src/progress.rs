//! Story-progress saves — serde JSON, versioned, FRESH-SAVE semantics per ADR-006 ("the Rust
//! app starts with fresh saves/config; no save-migration tooling"): a save whose
//! `schema_version` differs from [`crate::model::SCHEMA_VERSION`] is REJECTED and the app
//! starts a new one. No migration code exists or should be added without a user decision.
//!
//! Unlocks encoded here (docs/story-mode/00-overview.md + docs/stages/tomb_of_iuchiban.md):
//! - Three runs cleared (any endings) -> "The Box" hint shows on Mitsue's select card.
//! - Credits roll ONLY after Mitsue's true ending (Yosai's bad-ending run unlocks nothing).
//! - Any story clear (any ending) -> Tomb of Iuchiban unlocked for versus/training, phase
//!   effects off there.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::content::EndingKind;
use crate::model::{FighterId, SCHEMA_VERSION};

/// One completed run. Re-clearing a fighter appends another entry (the select screen shows the
/// best/last ending per fighter; that display choice belongs to the app).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletedRun {
    /// The cleared fighter id. `String` (not [`FighterId`]) because this is a serde boundary —
    /// JSON must deserialize into owned data; compare with `== "natsuko"` style literals.
    pub fighter: String,
    pub ending_kind: EndingKind,
}

/// Derived (and stored) unlock flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Unlocks {
    /// >= 3 distinct runs cleared -> Mitsue's select card shows "The Box" hint.
    pub box_hint_on_mitsue_card: bool,
    /// Mitsue's TRUE ending completed -> credits roll available; the only credit source.
    pub credits: bool,
    /// Any clear -> Tomb of Iuchiban playable in versus/training (stage unlock).
    pub tomb_stage_versus: bool,
}

/// Derive unlocks from the completed-run list (pure function — stored unlocks MUST equal this;
/// `validate`-style tests enforce it after every mutation path).
#[must_use]
pub fn unlocks_for(completed: &[CompletedRun]) -> Unlocks {
    let distinct_runs = {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for c in completed {
            seen.insert(c.fighter.as_str());
        }
        seen.len()
    };
    Unlocks {
        box_hint_on_mitsue_card: distinct_runs >= 3,
        credits: completed
            .iter()
            .any(|c| c.fighter == "mitsue" && c.ending_kind == EndingKind::True),
        tomb_stage_versus: !completed.is_empty(),
    }
}

/// The full story-progress save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorySave {
    /// Must equal [`SCHEMA_VERSION`]; anything else is rejected (fresh-save semantics).
    pub schema_version: u32,
    pub completed_runs: Vec<CompletedRun>,
    /// Ids of talks ("P16") and scenes ("mitsue.beat2") already watched — drives skip/replay
    /// affordances. A BTreeSet keeps the JSON stable for diffs.
    pub dialogue_seen: BTreeSet<String>,
    /// Denormalized cache of [`unlocks_for`]; recompute-and-compare on load.
    pub unlocks: Unlocks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// JSON did not parse (corrupt file) -> caller starts fresh (ADR-006).
    Invalid(String),
    /// Version mismatch or unknown future version -> caller starts fresh; never migrate.
    UnsupportedVersion(u32),
}

impl StorySave {
    /// A brand-new save (the only state the app may start from besides a valid loaded one).
    #[must_use]
    pub fn fresh() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            completed_runs: Vec::new(),
            dialogue_seen: BTreeSet::new(),
            unlocks: Unlocks::default(),
        }
    }

    /// Record a cleared run + its ending; refreshes the unlock cache.
    pub fn mark_run_completed(&mut self, fighter: FighterId, ending_kind: EndingKind) {
        self.completed_runs.push(CompletedRun { fighter: fighter.to_string(), ending_kind });
        self.unlocks = unlocks_for(&self.completed_runs);
    }

    /// Record a watched talk/scene id.
    pub fn mark_dialogue_seen(&mut self, id: impl Into<String>) {
        self.dialogue_seen.insert(id.into());
    }

    /// Number of distinct fighters cleared (drives the 3-run hint rule).
    #[must_use]
    pub fn distinct_runs_cleared(&self) -> usize {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for c in &self.completed_runs {
            seen.insert(c.fighter.as_str());
        }
        seen.len()
    }

    /// Serialize to pretty JSON.
    /// # Panics
    /// Never for this type (all fields are serde-clean).
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("StorySave serialization is infallible")
    }

    /// Parse + validate. Rejects corrupt JSON and any version != [`SCHEMA_VERSION`] — the app
    /// then calls [`StorySave::fresh`] (ADR-006: fresh saves, no migration tooling).
    pub fn from_json(text: &str) -> Result<Self, SaveError> {
        let save: Self = serde_json::from_str(text).map_err(|e| SaveError::Invalid(e.to_string()))?;
        if save.schema_version != SCHEMA_VERSION {
            return Err(SaveError::UnsupportedVersion(save.schema_version));
        }
        // The stored unlock cache must agree with the derivation (tamper/corruption guard).
        if save.unlocks != unlocks_for(&save.completed_runs) {
            return Err(SaveError::Invalid("unlock cache disagrees with completed runs".into()));
        }
        Ok(save)
    }

    /// Default on-disk location, following ADR-006's config dir convention:
    /// `%LOCALAPPDATA%\Rokugan Showdown\story_progress.json` on Windows; the nearest portable
    /// equivalent elsewhere (`$XDG_CONFIG_HOME/rokugan-showdown` or `$HOME/.config/rokugan-showdown`).
    /// The app may override with an explicit path; this crate never writes by itself.
    #[must_use]
    pub fn default_save_path() -> Option<PathBuf> {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return Some(PathBuf::from(local).join("Rokugan Showdown").join("story_progress.json"));
        }
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("rokugan-showdown").join("story_progress.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_save_is_empty_and_versioned() {
        let s = StorySave::fresh();
        assert_eq!(s.schema_version, SCHEMA_VERSION);
        assert!(s.completed_runs.is_empty());
        assert!(s.dialogue_seen.is_empty());
        assert_eq!(s.unlocks, Unlocks::default());
    }

    #[test]
    fn round_trip_is_exact() {
        let mut s = StorySave::fresh();
        s.mark_run_completed("natsuko", EndingKind::Personal);
        s.mark_run_completed("sachiko", EndingKind::Personal);
        s.mark_dialogue_seen("P1");
        s.mark_dialogue_seen("mitsue.beat2");
        let json = s.to_json();
        let back = StorySave::from_json(&json).expect("round trip");
        assert_eq!(back, s);
    }

    #[test]
    fn wrong_version_is_rejected_not_migrated() {
        let mut s = StorySave::fresh();
        s.schema_version = SCHEMA_VERSION + 1; // future format
        let json = s.to_json();
        assert!(matches!(
            StorySave::from_json(&json),
            Err(SaveError::UnsupportedVersion(v)) if v == SCHEMA_VERSION + 1
        ));
        s.schema_version = SCHEMA_VERSION - 1; // past format (would be 0 in practice)
        let json = s.to_json();
        assert!(matches!(StorySave::from_json(&json), Err(SaveError::UnsupportedVersion(_))));
    }

    #[test]
    fn corrupt_json_is_rejected() {
        assert!(matches!(StorySave::from_json("{not json"), Err(SaveError::Invalid(_))));
    }

    #[test]
    fn tampered_unlock_cache_is_rejected() {
        let mut s = StorySave::fresh();
        s.mark_run_completed("yosai", EndingKind::Bad);
        let mut json: serde_json::Value = serde_json::from_str(&s.to_json()).unwrap();
        json["unlocks"]["credits"] = serde_json::Value::Bool(true); // lie
        let text = serde_json::to_string(&json).unwrap();
        assert!(matches!(StorySave::from_json(&text), Err(SaveError::Invalid(_))));
    }

    #[test]
    fn unlock_rules_match_the_spec() {
        // Two clears: nothing yet.
        let mut s = StorySave::fresh();
        s.mark_run_completed("natsuko", EndingKind::Personal);
        s.mark_run_completed("sachiko", EndingKind::Personal);
        assert!(!s.unlocks.box_hint_on_mitsue_card);
        // Third distinct run: Mitsue-card hint; tomb stage unlocked by the FIRST clear.
        s.mark_run_completed("rensei", EndingKind::Personal);
        assert!(s.unlocks.box_hint_on_mitsue_card);
        assert!(s.unlocks.tomb_stage_versus);
        assert!(!s.unlocks.credits, "credits need Mitsue's true ending");
        // Re-clearing an old fighter does not push the count.
        s.mark_run_completed("natsuko", EndingKind::Personal);
        assert_eq!(s.distinct_runs_cleared(), 3);
        // Yosai's bad run alone unlocks nothing special (credits stay off).
        let mut y = StorySave::fresh();
        y.mark_run_completed("yosai", EndingKind::Bad);
        assert!(!y.unlocks.credits);
        assert!(!y.unlocks.box_hint_on_mitsue_card);
        assert!(y.unlocks.tomb_stage_versus, "any clear opens the Tomb for versus");
        // Mitsue true ending: the only credit source.
        let mut t = StorySave::fresh();
        t.mark_run_completed("mitsue", EndingKind::True);
        assert!(t.unlocks.credits);
    }

    #[test]
    fn default_path_is_platform_sane() {
        if let Some(p) = StorySave::default_save_path() {
            assert!(p.to_string_lossy().contains("story_progress.json"));
        }
    }
}