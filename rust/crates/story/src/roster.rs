//! Who is playable in story mode, and the boss-only exclusions.
//!
//! Spec (docs/story-mode/00-overview.md, user decisions):
//! - Playable: the 10 non-boss fighters below — nothing else.
//! - Not selectable AND not in any bracket: the five human bosses
//!   (yasurugi, shogen, akuro, chihaya, katsuo).
//! - Iuchiban the Heartless is non-playable EVERYWHERE: he is not in the sim roster at all
//!   (boss-only data lives in `iuchiban.rs`), never appears in select/arcade lists.

use crate::model::FighterId;

/// The 10 story-mode playable fighters (order = run order in the bracket table).
pub const PLAYABLE: [FighterId; 10] = [
    "natsuko",
    "sachiko",
    "rensei",
    "gendo",
    "shizue",
    "haruki",
    "mitsue",
    "tamotsu",
    "sayo",
    "yosai",
];

/// Boss-only fighters that exist in the sim roster but must never be offered to the player:
/// no select screen, no bracket, no story run.
pub const BOSS_ONLY_ROSTER: [FighterId; 5] =
    ["yasurugi", "shogen", "akuro", "chihaya", "katsuo"];

/// The final boss. Not in the sim roster (never selectable anywhere); his fight data is pure
/// story-side data + phase machine (`crate::iuchiban`).
pub const IUCHIBAN_ID: FighterId = "iuchiban";

/// Is `id` one of the 10 story-mode playable fighters?
pub fn is_playable(id: FighterId) -> bool {
    PLAYABLE.contains(&id)
}

/// Is `id` a boss that exists in the sim roster but must stay out of every player-facing list?
pub fn is_boss_only_roster(id: FighterId) -> bool {
    BOSS_ONLY_ROSTER.contains(&id)
}

/// Is `id` Iuchiban himself (scripted/boss scenes only)?
pub fn is_iuchiban(id: FighterId) -> bool {
    id == IUCHIBAN_ID
}

/// Every id the story data may legally name as a FIGHTER speaker: playable + boss-only roster
/// fighters + Iuchiban. NPC names go through `Speaker::Npc` instead.
pub fn is_scriptable_fighter(id: FighterId) -> bool {
    is_playable(id) || is_boss_only_roster(id) || is_iuchiban(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playable_ids_all_exist_in_the_sim_roster() {
        for id in PLAYABLE {
            assert!(
                rokugan_sim::data::ROSTER.iter().any(|d| d.id == id),
                "playable id not in sim roster: {id}"
            );
        }
    }

    #[test]
    fn bosses_exist_in_roster_but_are_excluded() {
        for id in BOSS_ONLY_ROSTER {
            assert!(
                rokugan_sim::data::ROSTER.iter().any(|d| d.id == id),
                "boss not in roster: {id}"
            );
            assert!(!is_playable(id));
        }
    }

    #[test]
    fn iuchiban_is_not_in_the_sim_roster() {
        // He must stay non-selectable everywhere; story data carries him separately.
        assert!(!rokugan_sim::data::ROSTER.iter().any(|d| d.id == IUCHIBAN_ID));
    }

    #[test]
    fn playable_and_boss_sets_are_disjoint_and_complete_vs_roster() {
        for id in PLAYABLE.iter().chain(BOSS_ONLY_ROSTER.iter()) {
            assert!(!is_iuchiban(id));
        }
        // 10 + 5 = the whole sim roster (15).
        assert_eq!(PLAYABLE.len() + BOSS_ONLY_ROSTER.len(), rokugan_sim::data::ROSTER.len());
    }
}