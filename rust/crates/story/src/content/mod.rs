//! The ten story chapters — one per playable fighter — transcribed from
//! docs/story-mode/fighters/*.md (prologue, beat 1, beat 2, reveal exchange, ending).
//!
//! Stage choices (spec is silent on per-match staging; DECISION, documented in the report):
//! - Bracket matches (all runs): `scorpion_rooftops` — the tournament is held in Ryoko Owari,
//!   the City of Lies (03-lore-reference.md: "Holding the tournament there is his joke").
//! - Iuchiban fight + Mitsue's inner-hall sequence: `tomb_of_iuchiban` (his pocket realm;
//!   docs/stages/tomb_of_iuchiban.md).
//! - Prologues/ends take the fighter's home-clan stage where the scene is clearly there
//!   (kaiu_wall, kakita_garden, dragon_monastery, lion_ford, phoenix_temple, unicorn_steppe,
//!   river_bridge); in-city scenes use `scorpion_rooftops` with a `location` note. Interior
//!   beats without a matching stage asset carry `location` only.
//! - Mitsue is the emotional key (MAP-u8-story.md): her chapter carries the TRUE ending and
//!   her last word ("I'll pick one on the way.").

use std::sync::OnceLock;

use crate::model::{Beat, FighterId, Scene, SceneKind, SceneLoc};

/// What kind of ending a chapter closes with (00-overview.md endings table).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EndingKind {
    /// One of the eight personal endings (~45-50 s), each closing on a hint that only the Box
    /// can hold him.
    Personal,
    /// Mitsue's TRUE ending (~90 s, in-engine; credits roll after).
    True,
    /// Yosai's BAD ending (~60 s; no credits; hint card points at Mitsue).
    Bad,
}

/// One playable fighter's full story chapter.
#[derive(Debug, Clone)]
pub struct Chapter {
    pub fighter: FighterId,
    /// Doc title, e.g. "Hiruma Natsuko: Scout of the Kaiu Wall".
    pub title: &'static str,
    /// The voice note from the fighter file — dialogue direction for writers/app.
    pub voice: &'static str,
    pub prologue: Scene,
    pub beat1: Scene,
    pub beat2: Scene,
    /// Fighter-specific reveal beats (Kamen line + winner reply). The app wraps them with
    /// `crate::iuchiban::reveal_shared_beats()` (shared staging from 02-iuchiban.md steps 1-6).
    pub reveal: Scene,
    pub ending_kind: EndingKind,
    pub ending: Scene,
}

/// Stage for every story bracket match (all runs — the tournament has one venue).
pub const MATCH_STAGE: &str = "scorpion_rooftops";
/// Stage for the Iuchiban fight and Mitsue's hall-of-mirrors interior.
pub const BOSS_STAGE: &str = "tomb_of_iuchiban";

/// Build a scene compactly (beats are runtime-built; not const).
pub(crate) fn scene(
    id: &'static str,
    kind: SceneKind,
    stage: Option<&'static str>,
    location: Option<&'static str>,
    beats: Vec<Beat>,
) -> Scene {
    Scene { id, kind, loc: SceneLoc::new(stage, location), beats }
}

mod natsuko;
mod sachiko;
mod rensei;
mod gendo;
mod shizue;
mod haruki;
mod mitsue;
mod tamotsu;
mod sayo;
mod yosai;

static CHAPTERS: OnceLock<Vec<Chapter>> = OnceLock::new();

fn build() -> Vec<Chapter> {
    vec![
        natsuko::chapter(),
        sachiko::chapter(),
        rensei::chapter(),
        gendo::chapter(),
        shizue::chapter(),
        haruki::chapter(),
        mitsue::chapter(),
        tamotsu::chapter(),
        sayo::chapter(),
        yosai::chapter(),
    ]
}

/// All ten chapters, in bracket-table run order.
pub fn all() -> &'static [Chapter] {
    CHAPTERS.get_or_init(build).as_slice()
}

/// The chapter for a playable fighter id.
pub fn by_fighter(id: FighterId) -> Option<&'static Chapter> {
    all().iter().find(|c| c.fighter == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::PLAYABLE;

    #[test]
    fn one_chapter_per_playable_fighter() {
        assert_eq!(all().len(), 10);
        for p in PLAYABLE {
            let c = by_fighter(p).unwrap_or_else(|| panic!("no chapter for {p}"));
            assert_eq!(c.fighter, p);
        }
    }

    #[test]
    fn ending_kinds_match_the_spec_table() {
        assert_eq!(by_fighter("mitsue").unwrap().ending_kind, EndingKind::True);
        assert_eq!(by_fighter("yosai").unwrap().ending_kind, EndingKind::Bad);
        for c in all() {
            if c.fighter != "mitsue" && c.fighter != "yosai" {
                assert_eq!(c.ending_kind, EndingKind::Personal, "{}", c.fighter);
            }
        }
    }

    #[test]
    fn every_chapter_has_all_five_scenes_with_unique_ids() {
        let mut ids: Vec<&str> = Vec::new();
        for c in all() {
            for s in [&c.prologue, &c.beat1, &c.beat2, &c.reveal, &c.ending] {
                assert!(!s.beats.is_empty(), "{} empty scene {}", c.fighter, s.id);
                ids.push(s.id);
            }
        }
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "duplicate scene ids");
    }
}