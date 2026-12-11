//! super_finish.rs — the round-scoped super-finish discriminator lane.
//!
//! The frozen JS announces 一閃 ISSEN only when the lethal move carried `m.super`
//! and 一本！ Ippon! for an ordinary lethal blow (js/game.js:494), but it keeps
//! that cause event-only: the announce call and the `ko` emit payload. The port
//! mirrored both, yet never RETAINED the cause on `Match` — so a super KO and an
//! ordinary-launch KO produced identical complete `Debug` snapshots (both clear
//! `visual_ground_ko`) and a snapshot-only renderer could not tell them apart.
//!
//! `Match::super_finish` is the retained discriminator: written beside
//! `ko_winner`/`ko_loser` in `ko()`, cleared by `start_round()`, forced false by
//! `time_up()`. These gates pin, determinism-first:
//!   - a super-KO and an ordinary-launch-KO replay differ in the retained
//!     snapshot EXACTLY at the discriminator line — every other Match field,
//!     hook call and rng draw stays bit-identical;
//!   - two identical runs of either scenario are bit-identical (stepped through
//!     real `Match::step` ticks, not just direct probe calls);
//!   - the round transition clears the discriminator (both via the ko_step
//!     resolution frame and a direct start_round call);
//!   - the timeout path is unchanged and never carries a super finish (direct
//!     time_up plus a full end-to-end stepped clock-out replay);
//!   - delayed projectile KOs attribute to the projectile's FROZEN cast move —
//!     the same `m` js/game.js:580 passes to hit()/ko() — not to the attacker's
//!     possibly-changed current move, in both directions.
//!
//! No oracle vectors are touched: the discriminator is a native-only retention,
//! absent from the recorded frame schema (record-sim's snap keys never include
//! it), so every parity gate keeps comparing exactly what the JS produced.

use rokugan_sim::fighter::Move;
use rokugan_sim::input::{InputSource, RawPad};
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts, Projectile};

// ---------------------------------------------------------------- hook sink

/// Records only what these gates assert on: the announce stream and the `ko`
/// emit payloads. Everything else is a no-op (voice returns None like the
/// record harness stub; ko ignores the return).
#[derive(Default)]
struct Recorder {
    announces: Vec<(String, String)>,
    kos: Vec<(String, String, bool)>,
}

impl MatchHooks for Recorder {
    fn voice(&mut self, _id: &str, _line: &str, _side: i32, _chance: f64, _index: Option<f64>) -> Option<f64> {
        None
    }
    fn sfx(&mut self, _name: &str) {}
    fn stamp(&mut self, _big: &str, _small: &str) {}
    fn victory_off(&mut self) {}
    fn emit(&mut self, payload: EmitPayload) {
        if let EmitPayload::Ko { winner, loser, is_super } = payload {
            self.kos.push((winner, loser, is_super));
        }
    }
    fn popup(&mut self, _side: i32, _text: &str, _color: u32) {}
    fn announce(&mut self, text: &str, kind: &str) {
        self.announces.push((text.to_string(), kind.to_string()));
    }
    fn flash(&mut self, _amount: f64) {}
    fn duck(&mut self, _level: f64, _sec: f64) {}
    fn cut_in(&mut self, _fighter_id: &str, _move_name: &str) {}
    fn victory(&mut self, _fighter_id: &str, _quote: Option<&str>, _perfect: bool) {}
    fn wipe(&mut self) {}
}

/// Neutral held pad — the replay never presses anything.
struct NullInput;

impl InputSource for NullInput {
    fn pressed(&mut self, _player: i32, _btn: &str) -> bool {
        false
    }
    fn cur(&mut self, _player: i32) -> RawPad {
        RawPad::default()
    }
}

fn move_with(launch: bool, sup: bool) -> Move {
    let mut m = Move::blank("probe");
    m.launch = launch;
    m.super_move = sup;
    m
}

/// Pretty-Debug line diff between two matches: every line pair that differs.
fn differing_lines(a: &Match, b: &Match) -> Vec<(String, String)> {
    let da = format!("{a:#?}");
    let db = format!("{b:#?}");
    let la: Vec<&str> = da.lines().collect();
    let lb: Vec<&str> = db.lines().collect();
    assert_eq!(la.len(), lb.len(), "snapshot line counts differ");
    la.iter()
        .zip(&lb)
        .filter(|(x, y)| x != y)
        .map(|(x, y)| ((*x).to_string(), (*y).to_string()))
        .collect()
}

// ------------------------------------------------------------------- the gate

#[test]
fn super_ko_and_ordinary_launch_ko_differ_only_in_the_retained_cause() {
    let mut ha = Recorder::default();
    let mut a = Match::new(&mut ha, MatchOpts::new("natsuko", "sachiko", 42));
    let mut hb = Recorder::default();
    let mut b = Match::new(&mut hb, MatchOpts::new("natsuko", "sachiko", 42));
    // The lane's counterexample: an ordinary LAUNCH ko and a super ko. Both
    // clear visual_ground_ko (grounded && !launch && !super), so nothing but
    // the retained discriminator can tell them apart afterwards.
    a.ko(0, 1, Some(&move_with(true, false)), &mut ha);
    b.ko(0, 1, Some(&move_with(false, true)), &mut hb);

    // The event-level presentation is unchanged from the parity pins: the
    // announce stream and the ko emit payload still carry the JS causes.
    assert_eq!(ha.announces, vec![("一本！ Ippon!".to_string(), "ko".to_string())]);
    assert_eq!(hb.announces, vec![("一閃 ISSEN".to_string(), "ko".to_string())]);
    assert_eq!(ha.kos, vec![("natsuko".to_string(), "sachiko".to_string(), false)]);
    assert_eq!(hb.kos, vec![("natsuko".to_string(), "sachiko".to_string(), true)]);

    // Every other piece of retained round state is identical…
    assert_eq!((a.phase, a.pf, a.slow, a.hitstop, a.punch), (b.phase, b.pf, b.slow, b.hitstop, b.punch));
    assert_eq!(a.ko_winner, b.ko_winner);
    assert_eq!(a.ko_loser, b.ko_loser);
    assert_eq!(a.rng.calls, b.rng.calls, "the retention must not touch the shared stream");
    // …and the discriminator is retained: super true, ordinary false.
    assert!(!a.super_finish, "ordinary launch KO must not carry a super finish");
    assert!(b.super_finish, "super KO must retain its finish cause");

    // Distinguishable complete snapshots — and the discriminator line is the
    // ONLY difference (all other Match behavior stays bit-identical).
    let diffs = differing_lines(&a, &b);
    assert_eq!(diffs.len(), 1, "only super_finish may differ between the two KOs: {diffs:?}");
    assert!(diffs[0].0.contains("super_finish: false"), "{}", diffs[0].0);
    assert!(diffs[0].1.contains("super_finish: true"), "{}", diffs[0].1);
}

#[test]
fn stepped_replays_are_deterministic_and_stay_separable() {
    // One replay: plant the finish, then run real step() ticks through the
    // hitstop decay, the slowed KO frames and the pf gates (staying inside
    // the ko phase — 150 ticks reaches pf ≈ 41, well before the pf-110 pose).
    let replay = |launch: bool, sup: bool| {
        let mut hooks = Recorder::default();
        let mut m = Match::new(&mut hooks, MatchOpts::new("natsuko", "sachiko", 7));
        m.ko(0, 1, Some(&move_with(launch, sup)), &mut hooks);
        let mut input = NullInput;
        for _ in 0..150 {
            m.step(&mut input, &mut hooks);
        }
        (m, hooks)
    };
    let (a1, ha1) = replay(true, false);
    let (a2, ha2) = replay(true, false);
    let (b1, hb1) = replay(false, true);
    let (b2, hb2) = replay(false, true);

    // Two identical runs are bit-identical — for both causes.
    assert_eq!(format!("{:?}", a1), format!("{:?}", a2), "ordinary-launch replay drifted");
    assert_eq!(format!("{:?}", b1), format!("{:?}", b2), "super replay drifted");
    assert_eq!(ha1.announces, ha2.announces);
    assert_eq!(hb1.announces, hb2.announces);

    // Still in the ko phase with the causes retained and still distinguishable
    // at exactly one snapshot line after the stepped traffic.
    assert_eq!(a1.phase, "ko");
    assert_eq!(b1.phase, "ko");
    assert!(!a1.super_finish && b1.super_finish);
    let diffs = differing_lines(&a1, &b1);
    assert_eq!(diffs.len(), 1, "stepped replays must differ only in super_finish: {diffs:?}");
    assert!(diffs[0].0.contains("super_finish: false"), "{}", diffs[0].0);
    assert!(diffs[0].1.contains("super_finish: true"), "{}", diffs[0].1);
}

#[test]
fn round_transition_clears_the_retained_cause() {
    let mut hooks = Recorder::default();
    let mut m = Match::new(&mut hooks, MatchOpts::new("natsuko", "sachiko", 42));
    // Three-round bout so the round KO does not resolve the match.
    m.opts.rounds = 3.0;
    m.ko(0, 1, Some(&move_with(false, true)), &mut hooks);
    assert!(m.super_finish);
    // The quote-none resolution frame: wins 0+1 < 3 -> round++ / start_round.
    m.pf = 220.0;
    m.ko_step(&mut hooks);
    assert!(!m.over);
    assert_eq!(m.round, 2.0);
    assert_eq!(m.phase, "intro");
    assert!(!m.super_finish, "start_round must clear the previous round's discriminator");

    // The same clearance via the direct probe-level call.
    m.ko(0, 1, Some(&move_with(false, true)), &mut hooks);
    assert!(m.super_finish);
    m.start_round(&mut hooks);
    assert!(!m.super_finish);
}

#[test]
fn time_up_never_carries_a_super_finish() {
    // Direct seam handling: even a stale retention cannot survive time_up.
    let mut hooks = Recorder::default();
    let mut m = Match::new(&mut hooks, MatchOpts::new("natsuko", "sachiko", 42));
    m.super_finish = true;
    m.time_up(&mut hooks);
    assert!(!m.super_finish, "time_up must force the discriminator false");
    assert_eq!(hooks.announces.last(), Some(&("Time!".to_string(), "ko".to_string())));
    assert_eq!(m.phase, "ko");
    assert_eq!(m.ko_winner, None, "full hp vs full hp is a draw");

    // The winner branch keeps the same guarantee (and the unchanged ratio rule).
    let mut hooks2 = Recorder::default();
    let mut m2 = Match::new(&mut hooks2, MatchOpts::new("natsuko", "sachiko", 42));
    m2.super_finish = true;
    m2.f[1].hp = 1.0;
    m2.time_up(&mut hooks2);
    assert!(!m2.super_finish);
    assert_eq!(m2.ko_winner, Some(0));
    assert_eq!(m2.ko_loser, Some(1));
}

#[test]
fn timeout_replay_announces_time_and_keeps_the_cause_false() {
    // End-to-end: the untouched timeout path, stepped to the clock-out. The
    // round timer runs one decrement per 60 fight ticks (pf % 60 == 0), so the
    // 60-second default expires after roughly 3700 neutral steps.
    let mut hooks = Recorder::default();
    let mut m = Match::new(&mut hooks, MatchOpts::new("natsuko", "sachiko", 42));
    let mut input = NullInput;
    for _ in 0..5000 {
        if m.phase == "ko" {
            break;
        }
        m.step(&mut input, &mut hooks);
    }
    assert_eq!(m.phase, "ko", "the round clock must run out");
    assert!(hooks.announces.contains(&("Time!".to_string(), "ko".to_string())));
    assert!(!m.super_finish, "a timeout is never a super finish");
    assert_eq!(m.ko_winner, None, "equal hp times out to a draw");
}

#[test]
fn delayed_projectile_ko_attributes_the_cast_moves_cause() {
    // Plant a lingering projectile at contact range over a near-dead target
    // whose caster has already moved on, then run the REAL update_projectiles
    // contact leaf (the same clone-and-hit call game.js:580 makes).
    let bout = |proj_super: bool, current_super: bool| {
        let mut hooks = Recorder::default();
        let mut m = Match::new(&mut hooks, MatchOpts::new("natsuko", "sachiko", 42));
        m.phase = "fight";
        // The caster's CURRENT move has moved on from the cast — an ordinary
        // swing in one direction, a fresh super in the other. Neither may be
        // read for the finish cause.
        let mut current = Move::blank("current");
        current.dmg = 5.0;
        current.super_move = current_super;
        m.f[0].move_ = Some(current);
        // The frozen cast move rides on the projectile record (spawn's
        // classification: super_move mirrors the casting special).
        let mut cast = Move::blank("cast");
        cast.dmg = 250.0;
        cast.hits = 1.0;
        cast.super_move = proj_super;
        m.projectiles.push(Projectile {
            owner: 0,
            x: m.f[1].x,
            y: 1.0,
            z: m.f[1].z,
            vx: 0.0,
            vy: 0.0,
            kind: "probe",
            dmg: 250.0,
            hits: 1.0,
            hit_count: 0.0,
            cd: 0.0,
            life: 60.0,
            size: 0.5,
            ground: false,
            low: false,
            arc: false,
            effect: None,
            color: 0xffffff,
            super_move: proj_super,
            dead: false,
            move_: cast,
        });
        m.f[1].hp = 1.0;
        m.update_projectiles(&mut hooks);
        (m, hooks)
    };

    // A lingering SUPER projectile kills -> ISSEN cause retained, even though
    // the attacker's current move is an ordinary swing.
    let (m, hooks) = bout(true, false);
    assert_eq!(m.phase, "ko");
    assert!(m.super_finish, "the cause rides the projectile's frozen cast move, not the attacker's current move");
    assert!(hooks.announces.contains(&("一閃 ISSEN".to_string(), "ko".to_string())));
    assert_eq!(hooks.kos, vec![("natsuko".to_string(), "sachiko".to_string(), true)]);

    // The mirror: an ordinary lingering projectile kills -> Ippon, even though
    // the attacker currently carries a super.
    let (m, hooks) = bout(false, true);
    assert_eq!(m.phase, "ko");
    assert!(!m.super_finish, "the current move must not leak into the finish cause");
    assert!(hooks.announces.contains(&("一本！ Ippon!".to_string(), "ko".to_string())));
    assert_eq!(hooks.kos, vec![("natsuko".to_string(), "sachiko".to_string(), false)]);
}
