//! Presentation-only fight hooks for stage set pieces. Nothing here changes
//! match state or draws from the sim's RNG.

mod bridge;
pub(crate) mod kaiu;
mod lighting;
pub(crate) mod steppe;
#[cfg(test)]
mod steppe_tests;
#[cfg(test)]
mod tests;

use rokugan_sim::matchsim::EmitPayload;

pub(crate) use bridge::ObserveHooks;
pub use lighting::{Daylight, LIGHT_BLEND_TICKS, StageLighting, TimeOfDay};

/// Threshold in the sim's `Hit` payload damage units (inclusive). Use the
/// reported damage, not HP deltas: a tick can include more than one contact.
/// The sim's regular lethal-hit path emits `Ko` instead of reporting damage.
pub const BIG_HIT_DAMAGE: f64 = 140.0;

/// One-based fight round, including extended rounds after draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundIndex(u32);

impl RoundIndex {
    pub const FIRST: Self = Self(1);

    pub fn get(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FightHook {
    /// Always precedes `RoundStart`, so subscribers can set their round state.
    RoundIndex(RoundIndex),
    RoundStart,
    SuperFlash {
        fighter: String,
        move_name: String,
    },
    BigHit {
        attacker: String,
        defender: String,
        damage: f64,
    },
    Ko {
        winner: String,
        loser: String,
        is_super: bool,
    },
}

/// Match-local bus, pause-aware clock, and light state. Read the hook batch
/// once at match creation and after each simulation step (not once per draw).
/// A new step replaces the batch, including on paused steps. There is no
/// backlog: subscribers that do not need an event can ignore it.
pub struct SetPieces {
    seed: u32,
    elapsed_ticks: u64,
    round_index: RoundIndex,
    time_of_day: TimeOfDay,
    events: Vec<FightHook>,
}

impl SetPieces {
    pub(crate) fn new(seed: u32) -> Self {
        Self {
            seed,
            elapsed_ticks: 0,
            round_index: RoundIndex::FIRST,
            time_of_day: TimeOfDay::default(),
            events: Vec::new(),
        }
    }

    pub fn events(&self) -> &[FightHook] {
        &self.events
    }

    /// Active presentation ticks at the fixed 60 Hz match rate. The tick
    /// initiating a freeze/KO still counts; all ticks entering one do not.
    pub fn elapsed_ticks(&self) -> u64 {
        self.elapsed_ticks
    }

    pub fn round_index(&self) -> RoundIndex {
        self.round_index
    }

    pub fn time_of_day(&self) -> TimeOfDay {
        self.time_of_day
    }

    /// Independent, stateless sample for a stage-owned stream and occurrence.
    /// Assign each set piece a fixed stream ID and count its occurrences in
    /// game time; adding a subscriber doesn't change another's schedule.
    pub fn schedule_sample(&self, stream: u64, occurrence: u64) -> u64 {
        let round_seed = (u64::from(self.seed) << 32) | u64::from(self.round_index.get());
        mix(mix(round_seed) ^ mix(stream) ^ occurrence)
    }

    pub(crate) fn begin_step(&mut self, paused: bool) {
        self.events.clear();
        if !paused {
            self.elapsed_ticks += 1;
            self.time_of_day.advance();
        }
    }

    fn observe(&mut self, payload: &EmitPayload) {
        let event = match payload {
            EmitPayload::RoundStart { round } => {
                let index = RoundIndex(*round as u32); // sim rounds are positive integers
                self.round_index = index;
                self.time_of_day.start_round(index);
                self.events.push(FightHook::RoundIndex(index));
                FightHook::RoundStart
            }
            EmitPayload::Super { fighter, move_name } => FightHook::SuperFlash {
                fighter: fighter.clone(),
                move_name: move_name.clone(),
            },
            EmitPayload::Hit {
                attacker,
                defender,
                dmg,
                ..
            } if *dmg >= BIG_HIT_DAMAGE => FightHook::BigHit {
                attacker: attacker.clone(),
                defender: defender.clone(),
                damage: *dmg,
            },
            EmitPayload::Ko {
                winner,
                loser,
                is_super,
            } => FightHook::Ko {
                winner: winner.clone(),
                loser: loser.clone(),
                is_super: *is_super,
            },
            _ => return,
        };
        self.events.push(event);
    }
}

// SplitMix64 finalizer, with wrapping arithmetic independent of build mode.
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
