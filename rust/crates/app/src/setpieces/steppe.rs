use super::{FightHook, SetPieces};
use rokugan_render::steppe::{CARD_FRAMES, DEPART_TICKS, HorsePose, SteppeFrame};

const CARD_PERIODS: [u64; 3] = [193, 93, 213]; // Prepared 77/37/85 frames @ 24 fps, rounded to 60 Hz.
const EAR_TICKS: u64 = 23;

/// Match-local subscriber. Record event time exactly once for each hook batch;
/// drawing only samples the clock and never advances or mutates presentation.
pub(crate) struct Steppe {
    round_tick: u64,
    graze_offset: u64,
    card_offsets: [u64; 3],
    flick: Option<u64>,
    ko: Option<u64>,
}

impl Steppe {
    pub(crate) fn new(bus: &SetPieces) -> Self {
        let mut state = Self {
            round_tick: 0,
            graze_offset: 0,
            card_offsets: [0; 3],
            flick: None,
            ko: None,
        };
        state.observe(bus);
        state
    }

    pub(crate) fn observe(&mut self, bus: &SetPieces) {
        let tick = bus.elapsed_ticks();
        for hook in bus.events() {
            match hook {
                FightHook::RoundStart => {
                    self.round_tick = tick;
                    self.graze_offset = bus.schedule_sample(0x5354_5000, 0) % 205;
                    // Keep the cards continuous through lighting/round changes.
                    if bus.round_index().get() == 1 {
                        self.card_offsets = std::array::from_fn(|i| {
                            bus.schedule_sample(0x5354_5001 + i as u64, 0) % CARD_PERIODS[i]
                        });
                    }
                    self.ko = None;
                    self.flick = None;
                }
                FightHook::BigHit { .. } if self.ko.is_none() => self.flick = Some(tick),
                FightHook::Ko { .. } if self.ko.is_none() => self.ko = Some(tick),
                _ => {}
            }
        }
    }

    pub(crate) fn sample(&self, bus: &SetPieces) -> SteppeFrame {
        let tick = bus.elapsed_ticks();
        let idle = tick - self.round_tick;
        let phase = |at, offset, period| {
            ((at % period + offset % period) % period) as f32
                * (std::f32::consts::TAU / period as f32)
        };
        let graze = phase(idle, self.graze_offset, 205);
        let tail = phase(idle, self.graze_offset, 131);
        let age = self.ko.map_or(0, |at| (tick - at).min(DEPART_TICKS));
        let lift = (age as f32 / 11.0).min(1.0);
        let lift = lift * lift * (3.0 - 2.0 * lift);
        let ear = self.flick.map_or(0.0, |at| {
            let a = (tick - at).min(EAR_TICKS) as f32 / EAR_TICKS as f32;
            if a == 1.0 {
                0.0
            } else {
                0.38 * (1.0 - a) * (a * std::f32::consts::TAU * 1.5).sin()
            }
        });
        SteppeFrame {
            horse: HorsePose {
                head: (-1.21 + 0.065 * graze.sin()) * (1.0 - lift) - 0.10 * lift,
                ear: ear * (1.0 - lift),
                tail: 0.13 * tail.sin() + 0.13 * lift,
                departure: age as f32 / DEPART_TICKS as f32,
                stride: phase(age, 0, 19),
            },
            card_frames: std::array::from_fn(|i| {
                let period = CARD_PERIODS[i];
                let t = (tick % period + self.card_offsets[i]) % period;
                (t * CARD_FRAMES / period) as u8
            }),
            backdrop_rgb: bus.time_of_day().lighting().backdrop_rgb,
        }
    }
}
