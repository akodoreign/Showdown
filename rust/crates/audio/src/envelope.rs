//! The music-duck envelope: js/audio.js `duck(level, sec)` ported to run on
//! kira's audio thread.
//!
//! JS dipped `music.volume` to `level × full`, held for `sec`, then walked it
//! back to full linearly over 0.6 s on a 50 ms `setInterval`. Kira cannot
//! express that with two `set_volume` tween writes: the command channel keeps
//! only the newest write per audio tick (`command.rs`: "newer values will
//! overwrite older values"), and the snap-down + delayed-restore pair lands in
//! the same tick. So the envelope lives in a custom [`Modulator`] whose state
//! machine advances on the audio thread; the game thread only posts requests
//! through an `Arc<DuckShared>` of atomics. The bgm sub-track's volume is
//! `Value::from_modulator` with an identity dB mapping (see
//! [`duck_mapping`]), which also gives us the -60 dB floor for free.
//!
//! ADR-010 note: this modulator drives the *bgm* track only — stingers ride
//! the parent `music` bus unducked ("stingers over ducked BGM", event.rs).

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use kira::modulator::{Modulator, ModulatorBuilder};
use kira::{Decibels, Easing, Mapping, Value};

/// js/audio.js duck(): the linear walk-back duration after the hold.
pub const DUCK_RECOVER_SECS: f64 = 0.6;
/// Envelope output floor in dB (maps to kira's SILENCE).
pub const DUCK_FLOOR_DB: f64 = -60.0;

/// Pure envelope math: duck gain in dB at `elapsed` seconds into a request.
///
/// - `elapsed < hold` → the dipped level (`level` is a linear amplitude 0..1)
/// - `hold ≤ elapsed` → linear walk from `level` back to 1.0 over
///   [`DUCK_RECOVER_SECS`] (js: each 50 ms tick added a fixed step)
/// - after the walk completes callers should read [`IDENTITY_DB`]; this
///   function keeps returning it for larger `elapsed`.
#[must_use]
pub fn duck_gain_db(elapsed: f64, hold: f64, level: f32) -> f64 {
    let level = (level as f64).clamp(0.0, 1.0);
    let amp = if elapsed < hold {
        level
    } else {
        let r = ((elapsed - hold) / DUCK_RECOVER_SECS).clamp(0.0, 1.0);
        level + (1.0 - level) * r
    };
    if amp <= 0.001 {
        DUCK_FLOOR_DB
    } else {
        (20.0 * amp.log10()).max(DUCK_FLOOR_DB)
    }
}

/// The modulator's idle output: identity (0 dB — no ducking).
pub const IDENTITY_DB: f64 = 0.0;

/// Game-thread → audio-thread request channel for [`DuckModulator`].
///
/// `request()` publishes (level, hold) then bumps the epoch; the modulator
/// notices the new epoch on its next `update` and restarts the envelope —
/// which is exactly js/audio.js's `clearInterval(this.duckT)` + fresh timer
/// when a second duck lands mid-recovery (super flash over a KO dip).
#[derive(Debug, Default)]
pub struct DuckShared {
    epoch: AtomicU64,
    level_bits: AtomicU32,
    hold_ms: AtomicU64,
}

impl DuckShared {
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Post a duck request. `level` is the linear amplitude the music dips to
    /// (js KO call: 0.25 for 2.4 s; super flash: 0.35 for 1.1 s).
    pub fn request(&self, level: f32, hold: Duration) {
        self.level_bits.store(level.to_bits(), Ordering::SeqCst);
        self.hold_ms.store(hold.as_millis() as u64, Ordering::SeqCst);
        self.epoch.fetch_add(1, Ordering::SeqCst);
    }

    /// (epoch, level, hold) — test/inspection snapshot.
    #[must_use]
    pub fn snapshot(&self) -> (u64, f32, Duration) {
        (
            self.epoch.load(Ordering::SeqCst),
            f32::from_bits(self.level_bits.load(Ordering::SeqCst)),
            Duration::from_millis(self.hold_ms.load(Ordering::SeqCst)),
        )
    }
}

/// The audio-thread envelope. `value()` returns dB (0 = identity); the bgm
/// track maps it 1:1 through [`duck_mapping`].
pub struct DuckModulator {
    shared: Arc<DuckShared>,
    seen_epoch: u64,
    active: bool,
    elapsed: f64,
    level: f32,
    hold: f64,
}

impl DuckModulator {
    /// Advance the envelope by one audio chunk. Split out from [`Modulator::update`]
    /// so unit tests can drive it without a kira runtime (they never need `Info`).
    pub fn advance(&mut self, dt: f64) {
        let epoch = self.shared.epoch.load(Ordering::SeqCst);
        if epoch != self.seen_epoch {
            self.seen_epoch = epoch;
            let (_, level, hold) = self.shared.snapshot();
            self.level = level;
            self.hold = hold.as_secs_f64();
            self.elapsed = 0.0;
            self.active = true;
        }
        if self.active {
            self.elapsed += dt;
            if self.elapsed >= self.hold + DUCK_RECOVER_SECS {
                // Envelope complete: park at identity until the next request.
                self.active = false;
            }
        }
    }

    #[must_use]
    pub fn new(shared: Arc<DuckShared>) -> Self {
        Self {
            seen_epoch: shared.epoch.load(Ordering::SeqCst),
            shared,
            active: false,
            elapsed: 0.0,
            level: 1.0,
            hold: 0.0,
        }
    }
}

impl Modulator for DuckModulator {
    fn update(&mut self, dt: f64, _info: &kira::info::Info) {
        self.advance(dt);
    }

    fn value(&self) -> f64 {
        if !self.active {
            return IDENTITY_DB;
        }
        duck_gain_db(self.elapsed, self.hold, self.level)
    }

    /// Never — kira removes finished modulators from the resource pool, and
    /// this one lives as long as the engine.
    fn finished(&self) -> bool {
        false
    }
}

/// Builder for [`DuckModulator`]; its handle is the [`kira::modulator::ModulatorId`]
/// used to wire `Value::from_modulator`.
#[derive(Clone)]
pub struct DuckModulatorBuilder {
    shared: Arc<DuckShared>,
}

impl DuckModulatorBuilder {
    #[must_use]
    pub fn new(shared: Arc<DuckShared>) -> Self {
        Self { shared }
    }
}

impl ModulatorBuilder for DuckModulatorBuilder {
    type Handle = kira::modulator::ModulatorId;

    fn build(self, id: kira::modulator::ModulatorId) -> (Box<dyn Modulator>, Self::Handle) {
        (Box::new(DuckModulator::new(self.shared)), id)
    }
}

/// Identity-in-dB mapping with a -60 dB floor: the modulator's raw value is
/// already dB, so input and output ranges coincide (clamping happens at the
/// floor via `map`'s range clamp).
#[must_use]
pub fn duck_mapping() -> Mapping<Decibels> {
    Mapping {
        input_range: (DUCK_FLOOR_DB, IDENTITY_DB),
        output_range: (Decibels(DUCK_FLOOR_DB as f32), Decibels::IDENTITY),
        easing: Easing::Linear,
    }
}

/// Build the bgm track volume value from a modulator id.
#[must_use]
pub fn duck_value(id: kira::modulator::ModulatorId) -> Value<Decibels> {
    Value::from_modulator(id, duck_mapping())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: f64 = 128.0 / 44100.0; // one internal buffer at 44.1 kHz

    fn modulator() -> (Arc<DuckShared>, DuckModulator) {
        let shared = DuckShared::new();
        let m = DuckModulator::new(Arc::clone(&shared));
        (shared, m)
    }

    #[test]
    fn envelope_phases() {
        let (shared, mut m) = modulator();
        assert_eq!(m.value(), IDENTITY_DB);
        // js KO duck: level 0.25 held 2.4 s, then a 0.6 s linear walk-back.
        shared.request(0.25, Duration::from_secs_f64(2.4));
        m.advance(TICK);
        // Immediately after the request: dipped to the level (-12.04 dB).
        assert!((m.value() - duck_gain_db(TICK, 2.4, 0.25)).abs() < 1e-9);
        assert!((m.value() + 12.041).abs() < 0.01);
        // Still dipped near the end of the hold (~2.3 s elapsed).
        for _ in 0..((2.3 / TICK) as u64) {
            m.advance(TICK);
        }
        assert!((m.value() + 12.041).abs() < 0.01);
        // Recovery: monotone walk-back to identity over DUCK_RECOVER_SECS
        // (with margin past the end so the envelope parks).
        let mut prev = m.value();
        for _ in 0..(((DUCK_RECOVER_SECS + 0.1) / TICK) as u64) {
            m.advance(TICK);
            let v = m.value();
            assert!(v >= prev, "recovery must be monotone: {prev} -> {v}");
            prev = v;
        }
        // Parked at identity once hold + recovery elapsed.
        assert_eq!(m.value(), IDENTITY_DB);
        for _ in 0..1000 {
            m.advance(TICK);
        }
        assert_eq!(m.value(), IDENTITY_DB);
    }

    #[test]
    fn floor_at_zero_level() {
        assert_eq!(duck_gain_db(0.0, 1.0, 0.0), DUCK_FLOOR_DB);
        assert!(duck_gain_db(0.0, 1.0, 0.001) >= DUCK_FLOOR_DB);
    }

    #[test]
    fn restart_on_new_request() {
        let (shared, mut m) = modulator();
        shared.request(0.25, Duration::from_secs_f64(2.4));
        // Advance past hold + recovery → parked at identity.
        for _ in 0..((3.2 / TICK) as u64) {
            m.advance(TICK);
        }
        assert_eq!(m.value(), IDENTITY_DB);
        // A second duck (KO over a recovering super flash) snaps back down.
        shared.request(0.5, Duration::from_secs_f64(0.5));
        m.advance(TICK);
        assert!((m.value() - (-6.02)).abs() < 0.01);
    }

    #[test]
    fn late_builder_sees_prior_requests_as_idle() {
        // A request posted before the modulator exists must not fire a stale
        // envelope on startup: `new` seeds seen_epoch from the shared state.
        let shared = DuckShared::new();
        shared.request(0.25, Duration::from_secs_f64(2.4));
        let m = DuckModulator::new(Arc::clone(&shared));
        assert_eq!(m.value(), IDENTITY_DB);
    }

    #[test]
    fn shared_snapshot_roundtrip() {
        let shared = DuckShared::new();
        assert_eq!(shared.snapshot().0, 0);
        shared.request(0.35, Duration::from_millis(1100));
        let (epoch, level, hold) = shared.snapshot();
        assert_eq!(epoch, 1);
        assert!((level - 0.35).abs() < 1e-6);
        assert_eq!(hold, Duration::from_millis(1100));
    }

    #[test]
    fn mapping_is_identity_with_floor() {
        let map = duck_mapping();
        // Modulator output is already dB; the mapping must pass it through.
        assert!((map.clone().map(-12.0).0 + 12.0).abs() < 1e-4);
        assert_eq!(map.map(-80.0), Decibels::SILENCE); // clamped at the floor
        assert_eq!(map.map(5.0), Decibels::IDENTITY); // clamped at identity
    }
}