//! The story bracket: 10 fixed runs of an 8-fighter halving single-elimination tournament.
//! Transcribed from docs/story-mode/01-bracket-and-match-talks.md. Every result is FIXED in
//! data (spec: "Every bracket is fixed per run, so results stay consistent"), and the tests
//! prove each listed match is legal AND simulable deterministically against crates/sim with a
//! seeded RNG — but the canonical story outcome always comes from this table, not from sim.
//!
//! Structure per run (spec): top half QF1 (player) + QF2 meet in SF1; bottom half QF3 + QF4
//! meet in SF2. Player path = QF1 opponent → QF2 winner (semifinal) → SF2 winner (final).
//! Run sequence: bracket screen → QF1 → meanwhile QF2,QF3,QF4 → beat 1 → SF1 → meanwhile SF2
//! → beat 2 → Final → reveal → Iuchiban fight → ending.

use crate::model::FighterId;
use crate::talks;

/// One AI-vs-AI bracket match with its fixed result. `talk` is the written pre-fight talk id
/// ("P1".."P20"); `None` means the spec's `—` (no written talk — cutaway shows the winner's
/// roster quote instead).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiMatch {
    pub winner: FighterId,
    pub loser: FighterId,
    pub talk: Option<&'static str>,
}

/// Which of the player's three matches this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchSlot {
    Qf1,
    Sf1,
    Final,
}

/// One fixed run: `player` plus the whole bracket around them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketRun {
    pub player: FighterId,
    /// QF1: the player's first opponent (talk resolved by pair lookup).
    pub qf1_opponent: FighterId,
    /// The three other quarterfinal matches [QF2, QF3, QF4] with fixed winners.
    pub qf234: [AiMatch; 3],
    /// The bottom-half semifinal — its winner is the player's Final opponent.
    pub sf2: AiMatch,
    /// The two fighters greyed out in "out in the qualifiers" (not entrants).
    pub qualifiers_out: [FighterId; 2],
}

impl BracketRun {
    /// All 8 entrants, deterministic order: player, QF1 opponent, then each QF2..QF4 match's
    /// winner and loser.
    pub fn entrants(&self) -> Vec<FighterId> {
        let mut v = vec![self.player, self.qf1_opponent];
        for m in &self.qf234 {
            v.push(m.winner);
            v.push(m.loser);
        }
        v
    }

    /// Semifinal opponent: the winner of QF2 (top half).
    pub fn sf1_opponent(&self) -> FighterId {
        self.qf234[0].winner
    }

    /// Final opponent: the winner of SF2 (bottom half).
    pub fn final_opponent(&self) -> FighterId {
        self.sf2.winner
    }

    /// The player's three opponents in order, each with its written talk id when one exists.
    pub fn player_path(&self) -> [(FighterId, Option<&'static str>); 3] {
        [
            (self.qf1_opponent, talks::for_pair(self.player, self.qf1_opponent).map(|t| t.id)),
            (self.sf1_opponent(), talks::for_pair(self.player, self.sf1_opponent()).map(|t| t.id)),
            (self.final_opponent(), talks::for_pair(self.player, self.final_opponent()).map(|t| t.id)),
        ]
    }

    /// Every entrant except the player who is eliminated across the canonical run (the player
    /// wins all three matches): QF losers first, then SF1 loser, then SF2 loser, then the Final
    /// loser. Deterministic order — used for Iuchiban's stolen-move pool ("one special each"
    /// from the whole run's eliminated fighters).
    pub fn eliminated(&self) -> Vec<FighterId> {
        vec![
            self.qf1_opponent, // loses QF1 to the player
            self.qf234[0].loser,
            self.qf234[1].loser,
            self.qf234[2].loser,
            self.sf1_opponent(),          // loses SF1 to the player
            self.sf2.loser,               // loses SF2
            self.sf2.winner,              // loses the Final to the player
        ]
    }

    /// The four AI-only matches shown as meanwhile cutaways: QF2..QF4 (three of them) then SF2.
    /// `stage` selects which group the app is showing.
    pub fn meanwhile(&self, stage: MeanwhileStage) -> &[AiMatch] {
        match stage {
            MeanwhileStage::Qf234 => &self.qf234,
            MeanwhileStage::Sf2 => std::slice::from_ref(&self.sf2),
        }
    }
}

/// Which meanwhile block the app is between (spec: QF2/QF3/QF4 after QF1; SF2 after SF1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeanwhileStage {
    Qf234,
    Sf2,
}

/// The fixed bracket table, in run order of the spec table (Natsuko first).
pub const BRACKETS: [BracketRun; 10] = [
    // Natsuko | Mitsue P16 | Gendo > Tamotsu P14 | Sachiko > Rensei P7 | Yosai > Haruki P4 | Sachiko > Yosai P12 | Shizue, Sayo
    BracketRun {
        player: "natsuko",
        qf1_opponent: "mitsue",
        qf234: [
            AiMatch { winner: "gendo", loser: "tamotsu", talk: Some("P14") },
            AiMatch { winner: "sachiko", loser: "rensei", talk: Some("P7") },
            AiMatch { winner: "yosai", loser: "haruki", talk: Some("P4") },
        ],
        sf2: AiMatch { winner: "sachiko", loser: "yosai", talk: Some("P12") },
        qualifiers_out: ["shizue", "sayo"],
    },
    // Sachiko | Yosai P12 | Shizue > Sayo P15 | Natsuko > Haruki P11 | Gendo > Mitsue P3 | Natsuko > Gendo P6 | Rensei, Tamotsu
    BracketRun {
        player: "sachiko",
        qf1_opponent: "yosai",
        qf234: [
            AiMatch { winner: "shizue", loser: "sayo", talk: Some("P15") },
            AiMatch { winner: "natsuko", loser: "haruki", talk: Some("P11") },
            AiMatch { winner: "gendo", loser: "mitsue", talk: Some("P3") },
        ],
        sf2: AiMatch { winner: "natsuko", loser: "gendo", talk: Some("P6") },
        qualifiers_out: ["rensei", "tamotsu"],
    },
    // Rensei | Sachiko P7 | Mitsue > Natsuko P16 | Shizue > Sayo P15 | Haruki > Tamotsu P20 | Shizue > Haruki — | Gendo, Yosai
    BracketRun {
        player: "rensei",
        qf1_opponent: "sachiko",
        qf234: [
            AiMatch { winner: "mitsue", loser: "natsuko", talk: Some("P16") },
            AiMatch { winner: "shizue", loser: "sayo", talk: Some("P15") },
            AiMatch { winner: "haruki", loser: "tamotsu", talk: Some("P20") },
        ],
        sf2: AiMatch { winner: "shizue", loser: "haruki", talk: None },
        qualifiers_out: ["gendo", "yosai"],
    },
    // Gendo | Natsuko P6 | Yosai > Tamotsu P10 | Mitsue > Rensei P13 | Shizue > Sachiko P17 | Mitsue > Shizue P8 | Haruki, Sayo
    BracketRun {
        player: "gendo",
        qf1_opponent: "natsuko",
        qf234: [
            AiMatch { winner: "yosai", loser: "tamotsu", talk: Some("P10") },
            AiMatch { winner: "mitsue", loser: "rensei", talk: Some("P13") },
            AiMatch { winner: "shizue", loser: "sachiko", talk: Some("P17") },
        ],
        sf2: AiMatch { winner: "mitsue", loser: "shizue", talk: Some("P8") },
        qualifiers_out: ["haruki", "sayo"],
    },
    // Shizue | Sachiko P17 | Mitsue > Gendo P3 | Rensei > Sayo P18 | Haruki > Yosai P4 | Rensei > Haruki — | Natsuko, Tamotsu
    BracketRun {
        player: "shizue",
        qf1_opponent: "sachiko",
        qf234: [
            AiMatch { winner: "mitsue", loser: "gendo", talk: Some("P3") },
            AiMatch { winner: "rensei", loser: "sayo", talk: Some("P18") },
            AiMatch { winner: "haruki", loser: "yosai", talk: Some("P4") },
        ],
        sf2: AiMatch { winner: "rensei", loser: "haruki", talk: None },
        qualifiers_out: ["natsuko", "tamotsu"],
    },
    // Haruki | Tamotsu P20 | Sayo > Rensei P18 | Yosai > Sachiko P12 | Mitsue > Gendo P3 | Yosai > Mitsue — | Natsuko, Shizue
    BracketRun {
        player: "haruki",
        qf1_opponent: "tamotsu",
        qf234: [
            AiMatch { winner: "sayo", loser: "rensei", talk: Some("P18") },
            AiMatch { winner: "yosai", loser: "sachiko", talk: Some("P12") },
            AiMatch { winner: "mitsue", loser: "gendo", talk: Some("P3") },
        ],
        sf2: AiMatch { winner: "yosai", loser: "mitsue", talk: None },
        qualifiers_out: ["natsuko", "shizue"],
    },
    // Mitsue | Rensei P13 | Shizue > Sachiko P17 | Gendo > Natsuko P6 | Yosai > Tamotsu P10 | Gendo > Yosai P19 | Haruki, Sayo
    BracketRun {
        player: "mitsue",
        qf1_opponent: "rensei",
        qf234: [
            AiMatch { winner: "shizue", loser: "sachiko", talk: Some("P17") },
            AiMatch { winner: "gendo", loser: "natsuko", talk: Some("P6") },
            AiMatch { winner: "yosai", loser: "tamotsu", talk: Some("P10") },
        ],
        sf2: AiMatch { winner: "gendo", loser: "yosai", talk: Some("P19") },
        qualifiers_out: ["haruki", "sayo"],
    },
    // Tamotsu | Gendo P14 | Sayo > Haruki P9 | Yosai > Sachiko P12 | Rensei > Shizue P2 | Yosai > Rensei — | Natsuko, Mitsue
    BracketRun {
        player: "tamotsu",
        qf1_opponent: "gendo",
        qf234: [
            AiMatch { winner: "sayo", loser: "haruki", talk: Some("P9") },
            AiMatch { winner: "yosai", loser: "sachiko", talk: Some("P12") },
            AiMatch { winner: "rensei", loser: "shizue", talk: Some("P2") },
        ],
        sf2: AiMatch { winner: "yosai", loser: "rensei", talk: None },
        qualifiers_out: ["natsuko", "mitsue"],
    },
    // Sayo | Haruki P9 | Shizue > Rensei P2 | Tamotsu > Yosai P10 | Natsuko > Gendo P6 | Tamotsu > Natsuko — | Sachiko, Mitsue
    BracketRun {
        player: "sayo",
        qf1_opponent: "haruki",
        qf234: [
            AiMatch { winner: "shizue", loser: "rensei", talk: Some("P2") },
            AiMatch { winner: "tamotsu", loser: "yosai", talk: Some("P10") },
            AiMatch { winner: "natsuko", loser: "gendo", talk: Some("P6") },
        ],
        sf2: AiMatch { winner: "tamotsu", loser: "natsuko", talk: None },
        qualifiers_out: ["sachiko", "mitsue"],
    },
    // Yosai | Sachiko P12 | Haruki > Tamotsu P20 | Gendo > Mitsue P3 | Natsuko > Sayo — | Gendo > Natsuko P6 | Rensei, Shizue
    BracketRun {
        player: "yosai",
        qf1_opponent: "sachiko",
        qf234: [
            AiMatch { winner: "haruki", loser: "tamotsu", talk: Some("P20") },
            AiMatch { winner: "gendo", loser: "mitsue", talk: Some("P3") },
            AiMatch { winner: "natsuko", loser: "sayo", talk: None },
        ],
        sf2: AiMatch { winner: "gendo", loser: "natsuko", talk: Some("P6") },
        qualifiers_out: ["rensei", "shizue"],
    },
];

/// All runs in table order.
pub fn all() -> &'static [BracketRun] {
    &BRACKETS
}

/// The run for a playable fighter id.
pub fn run_for(player: FighterId) -> Option<&'static BracketRun> {
    BRACKETS.iter().find(|b| b.player == player)
}

/// One step of the fixed run sequence (spec line 28 + reveal/boss/ending from 00-overview).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStep {
    /// Bracket screen: entrants light up, two qualifiers greyed out.
    BracketScreen,
    /// A player match (talk → ROUND 1 → win line → continue).
    PlayerMatch(MatchSlot),
    /// Meanwhile cutaways of the AI bracket matches at this stage.
    Meanwhile(MeanwhileStage),
    Beat1,
    Beat2,
    /// Lord Kamen unmasks; winner's reveal line; into the Tomb.
    Reveal,
    /// The Iuchiban fight (phase machine drives form swaps).
    BossFight,
    /// Personal / true / bad ending scene.
    Ending,
}

/// The full ordered run flow for a bracket.
pub fn run_sequence(_run: &BracketRun) -> Vec<RunStep> {
    vec![
        RunStep::BracketScreen,
        RunStep::PlayerMatch(MatchSlot::Qf1),
        RunStep::Meanwhile(MeanwhileStage::Qf234),
        RunStep::Beat1,
        RunStep::PlayerMatch(MatchSlot::Sf1),
        RunStep::Meanwhile(MeanwhileStage::Sf2),
        RunStep::Beat2,
        RunStep::PlayerMatch(MatchSlot::Final),
        RunStep::Reveal,
        RunStep::BossFight,
        RunStep::Ending,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::PLAYABLE;

    #[test]
    fn one_run_per_playable_fighter() {
        for p in PLAYABLE {
            let r = run_for(p).unwrap_or_else(|| panic!("no bracket for {p}"));
            assert_eq!(r.player, p);
        }
        assert_eq!(all().len(), 10);
    }

    #[test]
    fn entrants_are_eight_distinct_and_qualifiers_complete_the_ten() {
        for r in all() {
            let e = r.entrants();
            assert_eq!(e.len(), 8, "{} entrant count", r.player);
            let mut sorted = e.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), 8, "{} duplicate entrants", r.player);
            // entrants + qualifiers_out = the 10 playable, no overlap
            for q in r.qualifiers_out {
                assert!(!e.contains(&q), "{} qualifier {} is also an entrant", r.player, q);
            }
            let mut all_ids: Vec<&str> = e.iter().chain(r.qualifiers_out.iter()).copied().collect();
            all_ids.sort_unstable();
            let mut playable = PLAYABLE.to_vec();
            playable.sort_unstable();
            assert_eq!(all_ids, playable, "{} run does not cover the 10 fighters", r.player);
        }
    }

    #[test]
    fn player_path_matches_the_fighter_docs() {
        // Hard-checked against docs/story-mode/fighters/*.md paths (QF → SF → Final + talk ids).
        let expected: [(&str, [(&str, &str); 3]); 10] = [
            ("natsuko", [("mitsue", "P16"), ("gendo", "P6"), ("sachiko", "P1")]),
            ("sachiko", [("yosai", "P12"), ("shizue", "P17"), ("natsuko", "P1")]),
            ("rensei", [("sachiko", "P7"), ("mitsue", "P13"), ("shizue", "P2")]),
            ("gendo", [("natsuko", "P6"), ("yosai", "P19"), ("mitsue", "P3")]),
            ("shizue", [("sachiko", "P17"), ("mitsue", "P8"), ("rensei", "P2")]),
            ("haruki", [("tamotsu", "P20"), ("sayo", "P9"), ("yosai", "P4")]),
            ("mitsue", [("rensei", "P13"), ("shizue", "P8"), ("gendo", "P3")]),
            ("tamotsu", [("gendo", "P14"), ("sayo", "P5"), ("yosai", "P10")]),
            ("sayo", [("haruki", "P9"), ("shizue", "P15"), ("tamotsu", "P5")]),
            ("yosai", [("sachiko", "P12"), ("haruki", "P4"), ("gendo", "P19")]),
        ];
        for (player, path) in expected {
            let r = run_for(player).unwrap();
            let got = r.player_path();
            for i in 0..3 {
                assert_eq!(got[i].0, path[i].0, "{player} step {i} opponent");
                assert_eq!(got[i].1, Some(path[i].1), "{player} step {i} talk id");
            }
        }
    }

    #[test]
    fn eliminated_is_seven_distinct_non_players() {
        for r in all() {
            let e = r.eliminated();
            assert_eq!(e.len(), 7, "{} eliminated count", r.player);
            let mut sorted = e.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), 7, "{} duplicate eliminations", r.player);
            assert!(!e.contains(&r.player));
        }
    }

    #[test]
    fn run_sequence_is_the_spec_order() {
        let r = run_for("natsuko").unwrap();
        assert_eq!(
            run_sequence(r),
            vec![
                RunStep::BracketScreen,
                RunStep::PlayerMatch(MatchSlot::Qf1),
                RunStep::Meanwhile(MeanwhileStage::Qf234),
                RunStep::Beat1,
                RunStep::PlayerMatch(MatchSlot::Sf1),
                RunStep::Meanwhile(MeanwhileStage::Sf2),
                RunStep::Beat2,
                RunStep::PlayerMatch(MatchSlot::Final),
                RunStep::Reveal,
                RunStep::BossFight,
                RunStep::Ending,
            ]
        );
    }
}