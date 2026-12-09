//! The game's [`MatchHooks`] implementation: counts sim events (for the smoke
//! report and tests), remembers transient HUD feedback labels (ui README item
//! 4: "capture feedback from match hooks ... until the transient expires"),
//! and delegates every audio-shaped hook to an optional [`AudioMatchHooks`].

use rokugan_sim::matchsim::{EmitPayload, MatchHooks};
use rokugan_ui::Feedback;

/// How long a hit/block label stays on the HUD (ticks). Hitstop plus a short
/// tail — long enough to read, short enough to never mask the next exchange.
const FEEDBACK_TICKS: u64 = 36;

/// Per-kind sim event counters. Cheap Copy struct; the smoke report prints it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub voice: u64,
    pub sfx: u64,
    pub emit: u64,
    pub hit: u64,
    pub block: u64,
    pub ko: u64,
    pub match_end: u64,
    pub round_start: u64,
}

impl Counts {
    /// Total audio-shaped events (voice + sfx + emit). Anything > 0 means the
    /// sim actually fired its sound hooks during the run.
    pub fn audio_events(&self) -> u64 {
        self.voice + self.sfx + self.emit
    }
}

/// Transient HUD feedback memory: the latest hit/block label, tagged with the
/// defender's fighter id and the tick it fired.
#[derive(Default)]
pub struct HudState {
    last: Option<(String, Feedback, u64)>,
}

impl HudState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a feedback event for `defender` (a fighter id from the emit
    /// payload). Later events overwrite earlier ones.
    pub fn note(&mut self, defender: &str, fb: Feedback, tick: u64) {
        self.last = Some((defender.to_string(), fb, tick));
    }

    /// Resolve the retained label into `AppFlow::feedback` slots by matching
    /// the recorded defender id against the live fighters. Expired entries
    /// yield None.
    pub fn feedback(&self, tick: u64, ids: [&str; 2]) -> [Option<Feedback>; 2] {
        let mut out = [None, None];
        if let Some((id, fb, t)) = &self.last {
            if tick.saturating_sub(*t) <= FEEDBACK_TICKS {
                for (i, fid) in ids.iter().enumerate() {
                    if !fid.is_empty() && fid == id {
                        out[i] = Some(*fb);
                    }
                }
            }
        }
        out
    }
}

/// The [`MatchHooks`] sink the game steps matches with. `audio` is None for
/// headless runs (events counted only); the game wraps an
/// `AudioMatchHooks<'_, B>` around its engine for real sound.
pub struct TickHooks<'a, B: kira::backend::Backend> {
    audio: Option<rokugan_audio::hooks::AudioMatchHooks<'a, B>>,
    hud: &'a mut HudState,
    counts: &'a mut Counts,
    tick: u64,
}

impl<'a, B: kira::backend::Backend> TickHooks<'a, B> {
    pub fn new(
        audio: Option<rokugan_audio::hooks::AudioMatchHooks<'a, B>>,
        hud: &'a mut HudState,
        counts: &'a mut Counts,
        tick: u64,
    ) -> Self {
        Self { audio, hud, counts, tick }
    }
}

impl<B: kira::backend::Backend> MatchHooks for TickHooks<'_, B> {
    fn voice(&mut self, id: &str, line: &str, side: i32, chance: f64, index: Option<f64>) -> Option<f64> {
        self.counts.voice += 1;
        match &mut self.audio {
            Some(a) => a.voice(id, line, side, chance, index),
            None => None,
        }
    }

    fn sfx(&mut self, name: &str) {
        self.counts.sfx += 1;
        if let Some(a) = &mut self.audio {
            a.sfx(name);
        }
    }

    fn stamp(&mut self, big: &str, small: &str) {
        if let Some(a) = &mut self.audio {
            a.stamp(big, small);
        }
    }

    fn victory_off(&mut self) {
        if let Some(a) = &mut self.audio {
            a.victory_off();
        }
    }

    fn emit(&mut self, payload: EmitPayload) {
        self.counts.emit += 1;
        match &payload {
            EmitPayload::RoundStart { .. } => self.counts.round_start += 1,
            EmitPayload::Ko { .. } => self.counts.ko += 1,
            EmitPayload::MatchEnd { .. } => self.counts.match_end += 1,
            EmitPayload::Hit { defender, counter, .. } => {
                self.counts.hit += 1;
                let fb = if counter.unwrap_or(false) { Feedback::Counter } else { Feedback::Hit };
                self.hud.note(defender, fb, self.tick);
            }
            EmitPayload::Block { defender, .. } => {
                self.counts.block += 1;
                self.hud.note(defender, Feedback::Block, self.tick);
            }
            // Super / Clash / ThrowBreak ride the emit count only; no HUD label
            // or extra counter is wired for them in part 1.
            _ => {}
        }
        if let Some(a) = &mut self.audio {
            a.emit(payload);
        }
    }

    fn popup(&mut self, side: i32, text: &str, color: u32) {
        if let Some(a) = &mut self.audio {
            a.popup(side, text, color);
        }
    }

    fn announce(&mut self, text: &str, kind: &str) {
        if let Some(a) = &mut self.audio {
            a.announce(text, kind);
        }
    }

    fn flash(&mut self, amount: f64) {
        if let Some(a) = &mut self.audio {
            a.flash(amount);
        }
    }

    fn duck(&mut self, level: f64, sec: f64) {
        if let Some(a) = &mut self.audio {
            a.duck(level, sec);
        }
    }

    fn cut_in(&mut self, fighter_id: &str, move_name: &str) {
        if let Some(a) = &mut self.audio {
            a.cut_in(fighter_id, move_name);
        }
    }

    fn victory(&mut self, fighter_id: &str, quote: Option<&str>, perfect: bool) {
        if let Some(a) = &mut self.audio {
            a.victory(fighter_id, quote, perfect);
        }
    }

    fn wipe(&mut self) {
        if let Some(a) = &mut self.audio {
            a.wipe();
        }
    }
}
