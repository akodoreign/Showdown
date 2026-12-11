//! Per-frame FAR-layer inputs and schedules. Compute events once, not per pixel.

use super::layered::FarSlot;
use bytemuck::{Pod, Zeroable};

/// Seconds of unfrozen match time and the story Tomb's current phase intensity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FarEffectFrame {
    pub seconds: f32,
    pub tomb_wake: f32,
    pub hand: Option<crate::kaiu::HandFrame>,
}

const TOMBS: usize = 36;
const STONES: usize = 3;
const ARROWS: usize = 13;
const BURSTS: usize = 2;
const INACTIVE_TRAP: f32 = 3.0;

/// Matches the trailing `effect` and `samples` fields of WGSL `LayeredFrame`.
/// WGSL uniform arrays have 16-byte stride, so group scalars by fours.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct FarEffectUniform {
    header: [f32; 4],
    samples: [[f32; 4]; TOMBS / 4],
}

impl FarSlot {
    pub(crate) fn uniform(self, frame: FarEffectFrame) -> FarEffectUniform {
        let time = frame.seconds.max(0.0);
        let wake = frame.tomb_wake.clamp(0.0, 1.0);
        let mut samples = [0.0; TOMBS];
        match self {
            Self::Plain => (),
            Self::Tomb => samples = tomb_ages(f64::from(time), f64::from(wake)),
            Self::Kaiu => {
                kaiu_samples(f64::from(time), &mut samples);
                if let Some(hand) = frame.hand {
                    samples[18] = hand.anchor();
                    samples[19] = hand.pose()[2];
                }
            }
        }
        FarEffectUniform {
            header: [time, wake, 0.0, 0.0],
            samples: std::array::from_fn(|i| samples[4 * i..4 * i + 4].try_into().unwrap()),
        }
    }
}

fn kaiu_samples(t: f64, out: &mut [f32; TOMBS]) {
    // Travel fractions (>= 1 is the quiet part of the cycle), then burst ages in seconds.
    for (i, x) in out[..STONES].iter_mut().enumerate() {
        let n = i as f64;
        let period = 5.2 + n * 0.9;
        *x = ((t + n * 2.1).rem_euclid(period) / (period * 0.62)) as f32;
    }
    for (i, x) in out[STONES..STONES + ARROWS].iter_mut().enumerate() {
        *x = ((t + 0.07 * i as f64 + 1.65).rem_euclid(7.4) / (7.4 * 0.36)) as f32;
    }
    for (i, x) in out[STONES + ARROWS..STONES + ARROWS + BURSTS]
        .iter_mut()
        .enumerate()
    {
        let n = i as f64;
        *x = (t + 1.7 + 3.3 * n).rem_euclid(8.7 + 0.7 * n) as f32;
    }
}

fn tomb_hash(n: f64) -> f64 {
    // The authored WGSL hash, in CPU precision; WGSL fract (including for negatives).
    let x = (n * 127.1 + 311.7).sin() * 43_758.545_3;
    x - x.floor()
}

fn tomb_ages(t: f64, wake: f64) -> [f32; TOMBS] {
    let mut ages = [INACTIVE_TRAP; TOMBS];
    let mut fire = |anchor: usize, at: f64| {
        let age = t - at;
        if age >= 0.0 {
            ages[anchor] = ages[anchor].min(age as f32);
        }
    };
    let chain_period = 9.0 - 4.5 * wake;
    let lone_period = 3.2 - 1.6 * wake;
    // Include the previous chain and lone fire so ongoing traps can finish across
    // a period boundary. Even at full wake the longest live tail cannot reach back two cycles.
    for back in [1.0, 0.0] {
        let id = (t / chain_period).floor() - back;
        let start = (tomb_hash(id * 7.7) * TOMBS as f64) as i32;
        let dir = if tomb_hash(id * 5.3) > 0.5 { 1 } else { -1 };
        let len = 6 + (tomb_hash(id * 9.1) * 7.0) as i32;
        let t0 = id * chain_period + tomb_hash(id * 3.1) * chain_period * 0.35;
        for step in 0..len {
            let anchor = (start + dir * step).rem_euclid(TOMBS as i32) as usize;
            fire(anchor, t0 + f64::from(step) * 0.3);
        }
        let id = (t / lone_period).floor() - back;
        let anchor = (tomb_hash(id * 2.9) * TOMBS as f64) as usize;
        fire(anchor, id * lone_period + tomb_hash(id * 4.3) * 0.5);
    }
    ages
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 1e-5, "{actual} != {expected}");
    }

    #[test]
    fn kaiu_schedule_keeps_js_offsets_and_quiet_windows_in_the_gpu_packet() {
        let frame = |seconds| {
            FarSlot::Kaiu.uniform(FarEffectFrame {
                seconds,
                tomb_wake: 0.0,
                hand: None,
            })
        };
        let opening = frame(0.0);
        let open = opening.samples.as_flattened();
        close(open[0], 0.0);
        close(open[1], 0.555_261_8);
        close(open[2], 0.967_741_9);
        close(open[STONES], 0.619_369_4);
        close(open[STONES + ARROWS - 1], 0.934_684_7);
        close(open[STONES + ARROWS], 1.7);
        close(open[STONES + ARROWS + 1], 5.0);
        let quiet = frame(3.25);
        assert!(
            quiet.samples.as_flattened()[STONES..STONES + ARROWS]
                .iter()
                .all(|&x| x >= 1.0)
        );
        assert!(quiet.samples[0][0] >= 1.0 && quiet.samples[0][2] < 1.0);
        let burst = frame(8.0);
        close(burst.samples[4][0], 1.0);
        close(burst.samples[4][1], 3.6);
        assert_eq!(burst.header, [8.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn tomb_schedule_walks_wraps_and_accelerates_at_story_wake() {
        let calm = tomb_ages(3.4, 0.0);
        close(calm[29], 0.819_168_1);
        close(calm[30], 0.519_168_1);
        close(calm[31], 0.219_168_1);
        close(calm[10], 0.183_863_98); // independent lone trap
        assert_eq!(calm[32], INACTIVE_TRAP);
        assert_eq!(tomb_ages(3.4, 0.0)[0], INACTIVE_TRAP);
        close(tomb_ages(4.0, 1.0)[0], 0.609_584); // wrapped 35 -> 0
        assert!(tomb_ages(2.2, 1.0)[30] < tomb_ages(2.2, 0.0)[30]);
        let packet = FarSlot::Tomb.uniform(FarEffectFrame {
            seconds: 3.4,
            tomb_wake: 0.0,
            hand: None,
        });
        close(packet.samples[7][1], calm[29]);
    }

    #[test]
    fn repeated_clock_and_wake_produce_identical_packets_without_rng_state() {
        for slot in [FarSlot::Plain, FarSlot::Tomb, FarSlot::Kaiu] {
            for n in 0..1200 {
                let frame = FarEffectFrame {
                    seconds: n as f32 / 60.0,
                    tomb_wake: (n % 3) as f32 / 2.0,
                    hand: None,
                };
                let before = slot.uniform(frame);
                let after = slot.uniform(FarEffectFrame {
                    seconds: frame.seconds + 20.0,
                    ..frame
                });
                let again = slot.uniform(frame);
                assert_eq!(bytemuck::bytes_of(&before), bytemuck::bytes_of(&again));
                assert_ne!(bytemuck::bytes_of(&before), bytemuck::bytes_of(&after));
            }
        }
    }
}
