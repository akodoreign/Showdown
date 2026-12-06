//! grasp_parity.rs — U1-P8b2 gate: Match::catch_grasp + align_grasp +
//! break_grasp (game.js:264-281, :311-322) + the startRound grasp clear (:52).
//!
//! Oracle: `node rust/tools/probe_grasp.mjs` imports the REAL js/game.js
//! Match + js/roster.js over the record-sim ctx stub surface, constructs a
//! match, seeds BOTH fighters with non-default state (live move, buffer,
//! frozenEvade, countering, sf, velocities, invuln) so every assignment is
//! observable, runs an op list (catch / break / start-round / seed-f /
//! seed-buffer) and records the post state of both fighters + Match.grasp
//! (as SIDES, the record-sim.mjs:170 schema) + the ordered hook call stream.
//! Calls are cleared after seeding so the stream belongs to the ops alone.
//! Vectors were re-derived line-by-line by an independent Python script
//! (mulberry32 + pure re-implementation of game.js:264-281/:311-322/:51-73)
//! BEFORE this gate was written — all 18 bit-exact.
//!
//! catchGrasp(att, def): guards phase === 'fight', def.grounded, !def.invuln
//!   (taunt -> 0; dodge [1,7) / roll [3,11) windows; else generalInvuln),
//!   def.state not in {knockdown, down, getup, ko}, gap = (def.x - att.x) *
//!   att.facing in (0, 0.95) EXCLUSIVE. On a catch: states graspHold/grasped,
//!   def.move = null, then for BOTH fighters sf/y/vx/vy/vz = 0, buffer = null,
//!   countering = false — then alignGrasp slides the pair: offset =
//!   att.facing * 0.56 (read BEFORE the flip), def.x = clamp(att.x + offset,
//!   ±6.2), att.x = def.x - offset, def.z = att.z, def.facing = -att.facing.
//!   No rng, no emit, no hooks. `f.frame = f.pickFrame()` (:271) is
//!   render-only and dropped.
//! breakGrasp(): early return with NO grasp. For both grasp members: buffer /
//!   frozenEvade cleared UNCONDITIONALLY; toNeutral (idle-or-jump, sf 0, move
//!   null, countering false, vx 0 when idle) ONLY for members still in
//!   graspHold/grasped — the partial vector pins the conditional (att re-set
//!   to 'attack' keeps state+move, loses buffer). grasp = null. No rng, no
//!   emit, no hooks. The CommandReader rebuild (:315) is input plumbing and
//!   pickFrame (:318) render-only — the port drops both.
//! startRound (:52): grasp = null is the FIRST statement, then the fighter
//!   reset (x = ∓2.2, facing = ±1, state intro, sf 0, velocities 0, buffer /
//!   move / countering cleared), phase intro, and the intro stream:
//!   victoryOff, stamp 壱/'Round 1', sfx taiko, voice (ONE rng draw, index =
//!   floor(draw * 2.0)), emit roundStart {round}.
//!
//! The gate replays each vector's ops against the Rust port and compares,
//! numbers by to_bits():
//!   - phase + Match.grasp (sides, key order att/def — jcmp is order-
//!     sensitive; the probe records {att, def}).
//!   - both fighters' 12 recorded fields (x, z, y, facing, state, sf, vx, vy,
//!     vz, buffer/frozen/move as Some/None, countering).
//!   - the hook call stream — EMPTY for every catch/break vector (the methods
//!     take no hooks at all; asserted on every non-start-round vector), and
//!     the exact 5-call intro stream for start-round.
//!   - rngBefore/rngAfter: the constructor's speakIntro draws 1; catch/break
//!     draw NONE; start-round draws exactly 1 more.
//! Coverage pins the discriminators: the gap bounds (0.95 rejected / 0.94
//! caught / 0 and negative rejected), every rejection guard leaving ALL
//! planted state untouched, the wall SLIDE (att.x = 6.2 - 0.56, an f64
//! artifact asserted as an expression, never the literal 5.64), the facing
//! mirror (normal.b.x == -facing_left.b.x bit-for-bit; att.x round-trips to
//! exactly -1.0 / 1.0), the def-only move clear, the unconditional buffer
//! clear vs the conditional toNeutral (break.both / no-grasp / partial), and
//! the start-round reset + re-derived voice index.
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::fighter::{BufferedIntent, Intent, Move, State};
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};
use rokugan_sim::rng::Rng;

// ---------------------------------------------------------------- JSON reader
// Copied from drops_parity.rs (P9 gate). The grasp vectors exercise every
// variant in BOTH directions: setup/post objects, ops + calls arrays
// (calls is array-of-arrays), booleans (buffer/frozen/countering/move),
// strings (ids, states, op names, call names, the 壱 stamp), numbers
// (positions, rng counts, sides, the voice index), and null (grasp when
// uncaught).

#[derive(Debug, Clone)]
enum J {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Obj(Vec<(String, J)>),
    Arr(Vec<J>),
}

fn parse_obj(line: &str) -> J {
    let b = line.as_bytes();
    let mut i = 0;
    let (v, _) = parse_value(b, &mut i);
    match v {
        J::Obj(fields) => J::Obj(fields),
        other => panic!("top level is not an object: {other:?}"),
    }
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && (b[*i] == b' ' || b[*i] == b'\t' || b[*i] == b'\n' || b[*i] == b'\r') {
        *i += 1;
    }
}

fn parse_value(b: &[u8], i: &mut usize) -> (J, usize) {
    skip_ws(b, i);
    match b[*i] {
        b'"' => {
            let (s, ni) = parse_string(b, *i);
            *i = ni;
            (J::Str(s), ni)
        }
        b'{' => {
            *i += 1;
            let mut obj = Vec::new();
            skip_ws(b, i);
            if b[*i] == b'}' {
                *i += 1;
                return (J::Obj(obj), *i);
            }
            loop {
                skip_ws(b, i);
                assert_eq!(b[*i], b'"', "expected key quote at {i}");
                let (k, ni) = parse_string(b, *i);
                *i = ni;
                skip_ws(b, i);
                assert_eq!(b[*i], b':', "expected ':' after key {k}");
                *i += 1;
                let (v, _) = parse_value(b, i);
                obj.push((k, v));
                skip_ws(b, i);
                match b[*i] {
                    b',' => *i += 1,
                    b'}' => {
                        *i += 1;
                        return (J::Obj(obj), *i);
                    }
                    other => panic!("expected ',' or '}}' at {i} (got {})", other as char),
                }
            }
        }
        b'[' => {
            *i += 1;
            let mut arr = Vec::new();
            skip_ws(b, i);
            if b[*i] == b']' {
                *i += 1;
                return (J::Arr(arr), *i);
            }
            loop {
                let (v, _) = parse_value(b, i);
                arr.push(v);
                skip_ws(b, i);
                match b[*i] {
                    b',' => *i += 1,
                    b']' => {
                        *i += 1;
                        return (J::Arr(arr), *i);
                    }
                    other => panic!("expected ',' or ']' at {i} (got {})", other as char),
                }
            }
        }
        b't' => {
            assert_eq!(&b[*i..*i + 4], b"true");
            *i += 4;
            (J::Bool(true), *i)
        }
        b'f' => {
            assert_eq!(&b[*i..*i + 5], b"false");
            *i += 5;
            (J::Bool(false), *i)
        }
        b'n' => {
            assert_eq!(&b[*i..*i + 4], b"null");
            *i += 4;
            (J::Null, *i)
        }
        _ => {
            let start = *i;
            while *i < b.len() && matches!(b[*i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                *i += 1;
            }
            let s = std::str::from_utf8(&b[start..*i]).unwrap();
            (J::Num(s.parse::<f64>().unwrap_or_else(|e| panic!("bad number {s:?}: {e}"))), *i)
        }
    }
}

fn utf8_width(b0: u8) -> usize {
    if b0 < 0x80 {
        1
    } else if b0 >> 5 == 0b110 {
        2
    } else if b0 >> 4 == 0b1110 {
        3
    } else if b0 >> 3 == 0b11110 {
        4
    } else {
        5
    }
}

fn parse_string(b: &[u8], mut i: usize) -> (String, usize) {
    assert_eq!(b[i], b'"');
    i += 1;
    let mut s = String::new();
    while b[i] != b'"' {
        if b[i] == b'\\' {
            i += 1;
            match b[i] {
                b'n' => {
                    s.push('\n');
                    i += 1;
                }
                b't' => {
                    s.push('\t');
                    i += 1;
                }
                b'r' => {
                    s.push('\r');
                    i += 1;
                }
                b'u' => {
                    let hex = std::str::from_utf8(&b[i + 1..i + 5]).unwrap();
                    let cp = u32::from_str_radix(hex, 16).unwrap();
                    s.push(char::from_u32(cp).unwrap());
                    i += 5;
                }
                other => {
                    s.push(other as char);
                    i += 1;
                }
            }
        } else {
            let w = utf8_width(b[i]);
            let chunk = std::str::from_utf8(&b[i..i + w]).unwrap_or_else(|e| panic!("bad utf-8 in string: {e}"));
            s.push_str(chunk);
            i += w;
        }
    }
    (s, i + 1)
}

fn jget<'a>(obj: &'a J, key: &str) -> &'a J {
    match obj {
        J::Obj(fields) => fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .unwrap_or_else(|| panic!("missing field {key}")),
        other => panic!("expected object for jget({key}), got {other:?}"),
    }
}
fn as_num(j: &J) -> f64 {
    match j {
        J::Num(n) => *n,
        other => panic!("expected number, got {other:?}"),
    }
}
fn as_str(j: &J) -> &str {
    match j {
        J::Str(s) => s,
        other => panic!("expected string, got {other:?}"),
    }
}
fn as_bool(j: &J) -> bool {
    match j {
        J::Bool(b) => *b,
        other => panic!("expected bool, got {other:?}"),
    }
}
fn as_arr(j: &J) -> &Vec<J> {
    match j {
        J::Arr(a) => a,
        other => panic!("expected array, got {other:?}"),
    }
}

fn num_eq(a: f64, b: f64) -> bool {
    if a.is_nan() && b.is_nan() {
        return true;
    }
    a.to_bits() == b.to_bits()
}

fn check_num(ctx: &str, field: &str, expected: f64, actual: f64) {
    assert!(
        num_eq(expected, actual),
        "{ctx}: {field}: expected {expected} (bits {:#018x}), got {actual} (bits {:#018x})",
        expected.to_bits(),
        actual.to_bits()
    );
}

fn check_str(ctx: &str, field: &str, expected: &str, actual: &str) {
    assert_eq!(expected, actual, "{ctx}: {field}");
}

fn check_bool(ctx: &str, field: &str, expected: bool, actual: bool) {
    assert_eq!(expected, actual, "{ctx}: {field}");
}

/// Deep equality for recorded hook calls and grasp entries. Numbers compare
/// by to_bits(); strings byte-for-byte; object keys are order-sensitive (jcmp
/// zips in order — the probe's {att, def} and {round} key orders are part of
/// the contract).
fn jcmp(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Str(x), J::Str(y)) => x == y,
        (J::Num(x), J::Num(y)) => num_eq(*x, *y),
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Null, J::Null) => true,
        (J::Obj(x), J::Obj(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|((k1, v1), (k2, v2))| k1 == k2 && jcmp(v1, v2))
        }
        (J::Arr(x), J::Arr(y)) => x.len() == y.len() && x.iter().zip(y.iter()).all(|(v1, v2)| jcmp(v1, v2)),
        _ => false,
    }
}

// ------------------------------------------------------------- recording sink

/// Records every MatchHooks call as the same normalized tuple arrays the
/// probe pushes, so the gate compares the streams element-for-element. The
/// catch/break methods reach NO hook at all (they take no hooks parameter —
/// asserted on every non-start-round vector); start_round reaches the five
/// intro calls. The full emit serialization below is only exercised by the
/// RoundStart arm here, but the trait demands every arm, and a stray emit
/// anywhere would fail the stream comparison loudly instead of passing
/// silently.
#[derive(Default)]
struct RecHooks {
    calls: Vec<J>,
}
impl MatchHooks for RecHooks {
    fn voice(&mut self, id: &str, line: &str, side: i32, chance: f64, index: Option<f64>) -> Option<f64> {
        self.calls.push(J::Arr(vec![
            J::Str("voice".into()),
            J::Str(id.into()),
            J::Str(line.into()),
            J::Num(side as f64),
            J::Num(chance),
            index.map_or(J::Null, J::Num),
        ]));
        None
    }
    fn sfx(&mut self, name: &str) {
        self.calls.push(J::Arr(vec![J::Str("sfx".into()), J::Str(name.into())]));
    }
    fn stamp(&mut self, big: &str, small: &str) {
        self.calls.push(J::Arr(vec![J::Str("stamp".into()), J::Str(big.into()), J::Str(small.into())]));
    }
    fn victory_off(&mut self) {
        self.calls.push(J::Arr(vec![J::Str("victoryOff".into())]));
    }
    fn emit(&mut self, payload: EmitPayload) {
        let kind = payload.kind();
        match payload {
            // The probe records the RAW JS payload object — game.js:72 emits
            // { round }, so the arm serializes an Obj, not a bare number.
            EmitPayload::RoundStart { round } => {
                self.calls.push(J::Arr(vec![
                    J::Str("emit".into()),
                    J::Str(kind.into()),
                    J::Obj(vec![("round".into(), J::Num(round))]),
                ]));
            }
            EmitPayload::Ko { winner, loser, is_super } => {
                self.calls.push(J::Arr(vec![
                    J::Str("emit".into()),
                    J::Str(kind.into()),
                    J::Obj(vec![
                        ("winner".into(), J::Str(winner)),
                        ("loser".into(), J::Str(loser)),
                        ("super".into(), J::Bool(is_super)),
                    ]),
                ]));
            }
            EmitPayload::Super { fighter, move_name } => {
                self.calls.push(J::Arr(vec![
                    J::Str("emit".into()),
                    J::Str(kind.into()),
                    J::Obj(vec![
                        ("fighter".into(), J::Str(fighter)),
                        ("move".into(), J::Str(move_name)),
                    ]),
                ]));
            }
            EmitPayload::MatchEnd { winner, side, p1_wins, p2_wins, p1_hp, p2_hp, rounds } => {
                self.calls.push(J::Arr(vec![
                    J::Str("emit".into()),
                    J::Str(kind.into()),
                    J::Obj(vec![
                        ("winner".into(), winner.map_or(J::Null, J::Str)),
                        ("side".into(), J::Num(side as f64)),
                        ("p1Wins".into(), J::Num(p1_wins)),
                        ("p2Wins".into(), J::Num(p2_wins)),
                        ("p1Hp".into(), J::Num(p1_hp)),
                        ("p2Hp".into(), J::Num(p2_hp)),
                        ("rounds".into(), J::Num(rounds)),
                    ]),
                ]));
            }
            EmitPayload::Clash => {
                self.calls.push(J::Arr(vec![J::Str("emit".into()), J::Str(kind.into()), J::Obj(vec![])]));
            }
            EmitPayload::Block { attacker, defender } => {
                self.calls.push(J::Arr(vec![
                    J::Str("emit".into()),
                    J::Str(kind.into()),
                    J::Obj(vec![
                        ("attacker".into(), J::Str(attacker)),
                        ("defender".into(), J::Str(defender)),
                    ]),
                ]));
            }
            // throwBreak fires only from updateGrasp (game.js:291) — exhaustiveness arm.
            EmitPayload::ThrowBreak { attacker, defender, side } => {
                self.calls.push(J::Arr(vec![
                    J::Str("emit".into()),
                    J::Str(kind.into()),
                    J::Obj(vec![
                        ("attacker".into(), J::Str(attacker)),
                        ("defender".into(), J::Str(defender)),
                        ("side".into(), J::Num(side as f64)),
                    ]),
                ]));
            }
            EmitPayload::Hit { attacker, defender, dmg, move_name, is_super, counter } => {
                let mut obj: Vec<(String, J)> = vec![
                    ("attacker".into(), J::Str(attacker)),
                    ("defender".into(), J::Str(defender)),
                    ("dmg".into(), J::Num(dmg)),
                ];
                if let Some(mv) = move_name {
                    obj.push(("move".into(), J::Str(mv)));
                }
                if let Some(s) = is_super {
                    obj.push(("super".into(), J::Bool(s)));
                }
                if let Some(c) = counter {
                    obj.push(("counter".into(), J::Bool(c)));
                }
                self.calls.push(J::Arr(vec![
                    J::Str("emit".into()),
                    J::Str(kind.into()),
                    J::Obj(obj),
                ]));
            }
        }
    }
    fn popup(&mut self, side: i32, text: &str, color: u32) {
        self.calls.push(J::Arr(vec![
            J::Str("popup".into()),
            J::Num(side as f64),
            J::Str(text.into()),
            J::Num(color as f64),
        ]));
    }
    fn announce(&mut self, text: &str, kind: &str) {
        self.calls.push(J::Arr(vec![J::Str("announce".into()), J::Str(text.into()), J::Str(kind.into())]));
    }
    fn flash(&mut self, amount: f64) {
        self.calls.push(J::Arr(vec![J::Str("flash".into()), J::Num(amount)]));
    }
    fn duck(&mut self, level: f64, sec: f64) {
        self.calls.push(J::Arr(vec![J::Str("duck".into()), J::Num(level), J::Num(sec)]));
    }
    fn cut_in(&mut self, fighter_id: &str, move_name: &str) {
        self.calls.push(J::Arr(vec![
            J::Str("cutIn".into()),
            J::Str(fighter_id.into()),
            J::Str(move_name.into()),
        ]));
    }
    fn victory(&mut self, fighter_id: &str, quote: Option<&str>, perfect: bool) {
        self.calls.push(J::Arr(vec![
            J::Str("victory".into()),
            J::Str(fighter_id.into()),
            quote.map_or(J::Null, |q| J::Str(q.to_string())),
            J::Bool(perfect),
        ]));
    }
    fn wipe(&mut self) {
        self.calls.push(J::Arr(vec![J::Str("wipe".into())]));
    }
}

// ------------------------------------------------------------------- helpers

/// The probe's seedF (probe_grasp.mjs:123-132): every field explicit so the
/// vectors are self-describing. The JS buffer/frozenEvade/move objects are
/// minimal ({x,btn,t} / {x,evade} / {name:'seed',...}); the port's
/// BufferedIntent/Move::blank carry the same observable shape — the gate
/// compares Some/None only. The invuln write goes through the setter
/// (fighter.js:71) -> generalInvuln.
fn seed_f(m: &mut Match, fi: usize, s: &J) {
    let f = &mut m.f[fi];
    f.x = as_num(jget(s, "x"));
    f.z = as_num(jget(s, "z"));
    f.y = as_num(jget(s, "y"));
    f.facing = as_num(jget(s, "facing"));
    f.state = State::from_data(as_str(jget(s, "state")));
    f.sf = as_num(jget(s, "sf"));
    f.vx = as_num(jget(s, "vx"));
    f.vy = as_num(jget(s, "vy"));
    f.vz = as_num(jget(s, "vz"));
    f.buffer = as_bool(jget(s, "buffer")).then(|| BufferedIntent {
        intent: Intent { x: 1.0, btn: Some("A"), ..Intent::neutral() },
        t: 5.0,
        rising: false,
    });
    f.frozen_evade = as_bool(jget(s, "frozen")).then(|| Intent { x: 1.0, evade: true, ..Intent::neutral() });
    f.countering = as_bool(jget(s, "countering"));
    f.move_ = as_bool(jget(s, "move")).then(|| Move::blank("seed"));
    f.set_invuln(as_num(jget(s, "invuln")));
}

/// One probe op, mirrored (probe_grasp.mjs:137-145).
fn run_op(m: &mut Match, hooks: &mut RecHooks, op: &J) {
    match as_str(jget(op, "op")) {
        "catch" => m.catch_grasp(0, 1),
        "break" => m.break_grasp(),
        "start-round" => m.start_round(hooks),
        "seed-buffer" => {
            for f in m.f.iter_mut() {
                f.buffer = Some(BufferedIntent {
                    intent: Intent { x: 1.0, btn: Some("B"), ..Intent::neutral() },
                    t: 5.0,
                    rising: false,
                });
                f.frozen_evade = Some(Intent { x: -1.0, evade: true, ..Intent::neutral() });
            }
        }
        "seed-f" => {
            let who = as_num(jget(op, "who")) as usize;
            m.f[who].state = State::from_data(as_str(jget(op, "state")));
        }
        other => panic!("unknown op {other}"),
    }
}

/// Match.grasp as the probe records it: {att: side, def: side} in that key
/// order, or null (record-sim.mjs:170 schema — sides, not indices; the port
/// stores indices, the mapping is what the gate compares).
fn grasp_as_json(m: &Match) -> J {
    match m.grasp {
        None => J::Null,
        Some(g) => J::Obj(vec![
            ("att".into(), J::Num(m.f[g.att].side as f64)),
            ("def".into(), J::Num(m.f[g.def].side as f64)),
        ]),
    }
}

/// alignGrasp's clamp (game.js:278): Math.max(-STAGE_HALF, Math.min(STAGE_HALF, x)).
fn clamp_stage(v: f64) -> f64 {
    (-6.2f64).max(v.min(6.2f64))
}

fn load_vectors(name: &str) -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

// ------------------------------------------------------------------- the gate

#[test]
fn grasp_matches_oracle() {
    let vectors = load_vectors("grasp-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        n += 1;
        let id = as_str(jget(v, "id")).to_string();
        let ctx = id.as_str();
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let seed = as_num(jget(v, "seed")) as u32;

        let mut hooks = RecHooks::default();
        let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, seed));
        // The constructor's traffic (intro voice/stamp/sfx/emit) is not part
        // of the ops' stream; rngBefore IS (speakIntro's one draw).
        hooks.calls.clear();
        assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{ctx}: rng before ops");

        // The probe sets phase, then seeds both fighters (probe_grasp.mjs:122).
        // phase is &'static str in the port; the vector vocabulary is the
        // three documented literals (matchsim.rs:256) — unknown panics.
        let ph = as_str(jget(v, "phase"));
        m.phase = match ph {
            "intro" => "intro",
            "fight" => "fight",
            "ko" => "ko",
            other => panic!("unknown phase {other}"),
        };
        seed_f(&mut m, 0, jget(jget(v, "setup"), "f0"));
        seed_f(&mut m, 1, jget(jget(v, "setup"), "f1"));

        for op in as_arr(jget(v, "ops")) {
            run_op(&mut m, &mut hooks, op);
        }

        // --- stream safety: catch/break draw nothing; start-round one.
        assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{ctx}: rng after ops");

        // --- post state.
        let post = jget(v, "post");
        check_str(ctx, "phase", as_str(jget(post, "phase")), m.phase);
        let expected_grasp = jget(post, "grasp");
        let got_grasp = grasp_as_json(&m);
        assert!(
            jcmp(expected_grasp, &got_grasp),
            "{ctx}: grasp mismatch\n  expected {expected_grasp:?}\n  got      {got_grasp:?}"
        );
        for (key, fi) in [("a", 0usize), ("b", 1usize)] {
            let f = &m.f[fi];
            let pf = jget(post, key);
            check_num(ctx, &format!("{key}.x"), as_num(jget(pf, "x")), f.x);
            check_num(ctx, &format!("{key}.z"), as_num(jget(pf, "z")), f.z);
            check_num(ctx, &format!("{key}.y"), as_num(jget(pf, "y")), f.y);
            check_num(ctx, &format!("{key}.facing"), as_num(jget(pf, "facing")), f.facing);
            check_str(ctx, &format!("{key}.state"), as_str(jget(pf, "state")), f.state.as_str());
            check_num(ctx, &format!("{key}.sf"), as_num(jget(pf, "sf")), f.sf);
            check_num(ctx, &format!("{key}.vx"), as_num(jget(pf, "vx")), f.vx);
            check_num(ctx, &format!("{key}.vy"), as_num(jget(pf, "vy")), f.vy);
            check_num(ctx, &format!("{key}.vz"), as_num(jget(pf, "vz")), f.vz);
            check_bool(ctx, &format!("{key}.buffer"), as_bool(jget(pf, "buffer")), f.buffer.is_some());
            check_bool(ctx, &format!("{key}.frozen"), as_bool(jget(pf, "frozen")), f.frozen_evade.is_some());
            check_bool(ctx, &format!("{key}.countering"), as_bool(jget(pf, "countering")), f.countering);
            check_bool(ctx, &format!("{key}.move"), as_bool(jget(pf, "move")), f.move_.is_some());
        }

        // --- the hook call stream.
        let expected = jget(post, "calls");
        assert!(
            jcmp(expected, &J::Arr(hooks.calls.clone())),
            "{ctx}: calls mismatch\n  expected {expected:?}\n  got      {:?}",
            hooks.calls
        );
    }
    assert_eq!(n, 18, "grasp vector count");
}

#[test]
fn grasp_coverage() {
    let vectors = load_vectors("grasp-vectors.jsonl");
    assert_eq!(vectors.len(), 18, "total grasp vector count");

    // Invariants across EVERY vector.
    for v in vectors.iter() {
        let ctx = as_str(jget(v, "id"));
        let post = jget(v, "post");
        // The constructor's speakIntro draws exactly one rng value.
        check_num(ctx, "rngBefore", 1.0, as_num(jget(v, "rngBefore")));
        let has_sr = as_arr(jget(v, "ops"))
            .iter()
            .any(|o| as_str(jget(o, "op")) == "start-round");
        // catch/break draw NO rng and touch NO hooks; start-round draws 1.
        check_num(
            ctx,
            "rng delta",
            if has_sr { 1.0 } else { 0.0 },
            as_num(jget(v, "rngAfter")) - as_num(jget(v, "rngBefore")),
        );
        if !has_sr {
            assert!(as_arr(jget(post, "calls")).is_empty(), "{ctx}: catch/break must not touch hooks");
        }
    }

    let by_id = |want: &str| vectors.iter().find(|v| as_str(jget(v, "id")) == want).expect("vector present");
    // The setup reader: v -> setup -> f0/f1 -> field.
    let setup_x = |v: &J, f: &str, k: &str| as_num(jget(jget(jget(v, "setup"), f), k));

    // --- catch.normal: the full catch. align as EXPRESSIONS (never decimal
    // literals): def.x = att.x + facing*0.56 = -1.0 + 0.56 =
    // -0.43999999999999995 in f64; att.x = def.x - offset round-trips to
    // EXACTLY -1.0 (the recorded value is the integer -1).
    {
        let v = by_id("grasp.catch.normal");
        let post = jget(v, "post");
        let g = jget(post, "grasp");
        check_num("normal", "grasp att side", 1.0, as_num(jget(g, "att")));
        check_num("normal", "grasp def side", 2.0, as_num(jget(g, "def")));
        check_str("normal", "a.state", "graspHold", as_str(jget(jget(post, "a"), "state")));
        check_str("normal", "b.state", "grasped", as_str(jget(jget(post, "b"), "state")));
        let off = setup_x(v, "f0", "facing") * 0.56;
        let def_x = clamp_stage(setup_x(v, "f0", "x") + off);
        check_num("normal", "b.x", def_x, as_num(jget(jget(post, "b"), "x")));
        check_num("normal", "a.x", def_x - off, as_num(jget(jget(post, "a"), "x")));
        check_num("normal", "a.x round trip", -1.0, as_num(jget(jget(post, "a"), "x")));
        // def.facing planted +1 (same as att) -> the -att.facing flip is seen.
        check_num("normal", "b.facing flip", -1.0, as_num(jget(jget(post, "b"), "facing")));
        // def.z planted 0.3 vs att.z 0.1 -> def.z = att.z is seen.
        check_num("normal", "b.z = att.z", 0.1, as_num(jget(jget(post, "b"), "z")));
        // The zeroing: planted sf 9/7, vx 0.7/2.0, buffer, countering — all
        // observable because the seed is non-default.
        for key in ["a", "b"] {
            let pf = jget(post, key);
            check_num("normal", &format!("{key}.sf"), 0.0, as_num(jget(pf, "sf")));
            check_num("normal", &format!("{key}.vx"), 0.0, as_num(jget(pf, "vx")));
            check_num("normal", &format!("{key}.vy"), 0.0, as_num(jget(pf, "vy")));
            check_num("normal", &format!("{key}.vz"), 0.0, as_num(jget(pf, "vz")));
            check_num("normal", &format!("{key}.y"), 0.0, as_num(jget(pf, "y")));
            check_bool("normal", &format!("{key}.buffer cleared"), false, as_bool(jget(pf, "buffer")));
            check_bool("normal", &format!("{key}.countering cleared"), false, as_bool(jget(pf, "countering")));
        }
        // def.move cleared (game.js:269); att.move SURVIVES the catch.
        check_bool("normal", "a.move survives", true, as_bool(jget(jget(post, "a"), "move")));
        check_bool("normal", "b.move cleared", false, as_bool(jget(jget(post, "b"), "move")));
    }

    // --- the gap bounds: 0.95 EXACTLY rejected (>= exclusive), 0.94 caught,
    // 0 rejected, negative rejected. x = 0.0/0.95 keeps the f64 gap exact.
    {
        let v = by_id("grasp.catch.gap-95");
        let post = jget(v, "post");
        assert!(matches!(jget(post, "grasp"), J::Null), "gap-95: must be rejected");
        check_num("gap-95", "b.x untouched", 0.95, as_num(jget(jget(post, "b"), "x")));
        check_str("gap-95", "b.state untouched", "walk", as_str(jget(jget(post, "b"), "state")));
        check_num("gap-95", "b.sf untouched", 3.0, as_num(jget(jget(post, "b"), "sf")));

        let v = by_id("grasp.catch.gap-94");
        let post = jget(v, "post");
        check_num("gap-94", "grasp att", 1.0, as_num(jget(jget(post, "grasp"), "att")));
        check_num("gap-94", "grasp def", 2.0, as_num(jget(jget(post, "grasp"), "def")));
        let off = setup_x(v, "f0", "facing") * 0.56;
        let def_x = clamp_stage(setup_x(v, "f0", "x") + off);
        check_num("gap-94", "b.x", def_x, as_num(jget(jget(post, "b"), "x")));
        check_num("gap-94", "a.x", def_x - off, as_num(jget(jget(post, "a"), "x")));
        check_num("gap-94", "b.facing", -1.0, as_num(jget(jget(post, "b"), "facing")));
        check_num("gap-94", "b.z", 0.1, as_num(jget(jget(post, "b"), "z")));

        let v = by_id("grasp.catch.behind");
        let post = jget(v, "post");
        assert!(matches!(jget(post, "grasp"), J::Null), "behind: rejected");
        check_num("behind", "b.x untouched", -0.5, as_num(jget(jget(post, "b"), "x")));

        // gap-zero: rejected AND nothing zeroed — the planted walk/sf/vx/
        // buffer on def prove the early return fires before ANY assignment.
        let v = by_id("grasp.catch.gap-zero");
        let b = jget(jget(v, "post"), "b");
        check_str("gap-zero", "b.state", "walk", as_str(jget(b, "state")));
        check_num("gap-zero", "b.sf", 3.0, as_num(jget(b, "sf")));
        check_num("gap-zero", "b.vx", 1.5, as_num(jget(b, "vx")));
        check_bool("gap-zero", "b.buffer", true, as_bool(jget(b, "buffer")));
    }

    // --- facing-left: att faces -1 -> offset = -0.56, def slides to
    // 1.0 - 0.56 = 0.43999999999999995, att round-trips to EXACTLY 1.0.
    // Mirror of catch.normal bit-for-bit (round-to-nearest is sign
    // symmetric, same seed, same stream position).
    {
        let v = by_id("grasp.catch.facing-left");
        let post = jget(v, "post");
        let off = setup_x(v, "f0", "facing") * 0.56;
        let def_x = clamp_stage(setup_x(v, "f0", "x") + off);
        check_num("facing-left", "b.x", def_x, as_num(jget(jget(post, "b"), "x")));
        check_num("facing-left", "a.x", def_x - off, as_num(jget(jget(post, "a"), "x")));
        check_num("facing-left", "a.x round trip", 1.0, as_num(jget(jget(post, "a"), "x")));
        let nrm = by_id("grasp.catch.normal");
        let xn = as_num(jget(jget(jget(nrm, "post"), "b"), "x"));
        let xl = as_num(jget(jget(post, "b"), "x"));
        check_num("mirror", "normal b.x == -facing-left b.x", -xl, xn);
        // b.facing = -att.facing = +1 — planted +1, so the flip is invisible
        // HERE; catch.normal's planted +1 -> -1 is the visible one.
        check_num("facing-left", "b.facing", 1.0, as_num(jget(jget(post, "b"), "facing")));
    }

    // --- wall: att 6.0, def 6.5 -> raw def target 6.56 clamps to 6.2
    // EXACTLY, and the pair SLIDES: att.x = 6.2 - 0.56 (f64
    // 5.640000000000001 — asserted as the expression, never the literal). A
    // port that clamps the victim without sliding the attacker would leave
    // att.x at the planted 6.0. def.z planted 0.4 -> att.z 0 wins.
    {
        let v = by_id("grasp.catch.wall");
        let post = jget(v, "post");
        check_num("wall", "b.x clamped", 6.2, as_num(jget(jget(post, "b"), "x")));
        check_num("wall", "a.x slid", 6.2 - 0.56, as_num(jget(jget(post, "a"), "x")));
        assert!(!num_eq(as_num(jget(jget(post, "a"), "x")), 6.0), "wall: the attacker must slide off 6.0");
        check_num("wall", "b.z = att.z", 0.0, as_num(jget(jget(post, "b"), "z")));
        check_num("wall", "b.facing", -1.0, as_num(jget(jget(post, "b"), "facing")));
    }

    // --- the rejection guards: each leaves ALL planted state untouched.
    {
        // def-invuln: generalInvuln 5 planted -> the invuln guard rejects.
        let v = by_id("grasp.catch.def-invuln");
        let post = jget(v, "post");
        assert!(matches!(jget(post, "grasp"), J::Null), "def-invuln: rejected");
        let b = jget(post, "b");
        check_num("def-invuln", "b.x untouched", 0.5, as_num(jget(b, "x")));
        check_str("def-invuln", "b.state untouched", "idle", as_str(jget(b, "state")));
        check_num("def-invuln", "b.sf untouched", 3.0, as_num(jget(b, "sf")));
        check_bool("def-invuln", "b.buffer untouched", true, as_bool(jget(b, "buffer")));

        // def-airborne: y = 1.0 -> grounded() false -> rejected; y survives.
        let v = by_id("grasp.catch.def-airborne");
        let post = jget(v, "post");
        assert!(matches!(jget(post, "grasp"), J::Null), "def-airborne: rejected");
        check_num("def-airborne", "b.y untouched", 1.0, as_num(jget(jget(post, "b"), "y")));
        check_str("def-airborne", "b.state untouched", "idle", as_str(jget(jget(post, "b"), "state")));

        // The four unthrowable states each reject and keep their state.
        for (id, st) in [
            ("grasp.catch.state-knockdown", "knockdown"),
            ("grasp.catch.state-down", "down"),
            ("grasp.catch.state-getup", "getup"),
            ("grasp.catch.state-ko", "ko"),
        ] {
            let v = by_id(id);
            let post = jget(v, "post");
            assert!(matches!(jget(post, "grasp"), J::Null), "{id}: rejected");
            check_str(id, "b.state kept", st, as_str(jget(jget(post, "b"), "state")));
            check_num(id, "b.x kept", 0.5, as_num(jget(jget(post, "b"), "x")));
        }

        // phase-ko: the FIRST guard (phase !== 'fight') rejects; phase stays.
        let v = by_id("grasp.catch.phase-ko");
        check_str("phase-ko", "phase kept", "ko", as_str(jget(jget(v, "post"), "phase")));
        assert!(matches!(jget(jget(v, "post"), "grasp"), J::Null), "phase-ko: rejected");
    }

    // --- break.both: catch, seed-buffer, break. Both members were in grasp
    // states -> to_neutral runs for BOTH (idle since y = 0, sf 0, move +
    // countering cleared); buffer/frozen cleared by the loop (they were
    // planted by seed-buffer). Positions keep the aligned pose — to_neutral
    // never moves x/z/facing.
    {
        let v = by_id("grasp.break.both");
        let post = jget(v, "post");
        assert!(matches!(jget(post, "grasp"), J::Null), "both: grasp cleared");
        for key in ["a", "b"] {
            let pf = jget(post, key);
            check_str("both", &format!("{key}.state"), "idle", as_str(jget(pf, "state")));
            check_num("both", &format!("{key}.sf"), 0.0, as_num(jget(pf, "sf")));
            check_bool("both", &format!("{key}.move"), false, as_bool(jget(pf, "move")));
            check_bool("both", &format!("{key}.buffer"), false, as_bool(jget(pf, "buffer")));
            check_bool("both", &format!("{key}.frozen"), false, as_bool(jget(pf, "frozen")));
            check_bool("both", &format!("{key}.countering"), false, as_bool(jget(pf, "countering")));
        }
        let off = setup_x(v, "f0", "facing") * 0.56;
        let def_x = clamp_stage(setup_x(v, "f0", "x") + off);
        check_num("both", "a.x", setup_x(v, "f0", "x"), as_num(jget(jget(post, "a"), "x")));
        check_num("both", "b.x", def_x, as_num(jget(jget(post, "b"), "x")));
        check_num("both", "b.z", setup_x(v, "f0", "z"), as_num(jget(jget(post, "b"), "z")));
        check_num("both", "b.facing", -1.0, as_num(jget(jget(post, "b"), "facing")));
    }

    // --- break.no-grasp: NO grasp -> breakGrasp returns at the guard. The
    // planted walk states, sf, vx, buffer AND frozen ALL survive. A port
    // missing `if (!this.grasp) return` would clear buffer/frozen and
    // to_neutral both fighters — every assertion here would fail.
    {
        let v = by_id("grasp.break.no-grasp");
        let post = jget(v, "post");
        assert!(matches!(jget(post, "grasp"), J::Null), "no-grasp: still null");
        for key in ["a", "b"] {
            let pf = jget(post, key);
            check_str("no-grasp", &format!("{key}.state"), "walk", as_str(jget(pf, "state")));
            check_bool("no-grasp", &format!("{key}.buffer"), true, as_bool(jget(pf, "buffer")));
            check_bool("no-grasp", &format!("{key}.frozen"), true, as_bool(jget(pf, "frozen")));
        }
        check_num("no-grasp", "a.sf", 3.0, as_num(jget(jget(post, "a"), "sf")));
        check_num("no-grasp", "b.sf", 5.0, as_num(jget(jget(post, "b"), "sf")));
        check_num("no-grasp", "a.vx", 1.2, as_num(jget(jget(post, "a"), "vx")));
        check_bool("no-grasp", "a.move", true, as_bool(jget(jget(post, "a"), "move")));
    }

    // --- break.partial: seed-f puts att back into 'attack' AFTER the catch,
    // so at break time att is NOT in a grasp state: to_neutral does NOT run
    // (state 'attack' + move survive), but the buffer/frozen clear is
    // UNCONDITIONAL for both grasp members. def was 'grasped' -> idle.
    {
        let v = by_id("grasp.break.partial");
        let post = jget(v, "post");
        let a = jget(post, "a");
        let b = jget(post, "b");
        check_str("partial", "a.state kept", "attack", as_str(jget(a, "state")));
        check_bool("partial", "a.move kept", true, as_bool(jget(a, "move")));
        check_bool("partial", "a.buffer cleared", false, as_bool(jget(a, "buffer")));
        check_bool("partial", "a.frozen cleared", false, as_bool(jget(a, "frozen")));
        check_str("partial", "b.state neutral", "idle", as_str(jget(b, "state")));
        check_bool("partial", "b.move cleared", false, as_bool(jget(b, "move")));
        check_bool("partial", "b.buffer cleared", false, as_bool(jget(b, "buffer")));
        // catch zeroed sf on both; break only re-zeroes via to_neutral (def).
        check_num("partial", "a.sf", 0.0, as_num(jget(a, "sf")));
        check_num("partial", "b.sf", 0.0, as_num(jget(b, "sf")));
    }

    // --- start-round-clears: catch, then startRound -> grasp null (:52, the
    // FIRST statement), fighters reset to the round-start pose, phase intro,
    // ONE more rng draw, and the exact 5-call intro stream.
    {
        let v = by_id("grasp.start-round-clears");
        let post = jget(v, "post");
        check_str("start-round", "phase", "intro", as_str(jget(post, "phase")));
        assert!(matches!(jget(post, "grasp"), J::Null), "start-round: grasp cleared");
        // The reset pose (fighter.js:39-52): x = ∓2.2, facing = ±1.
        check_num("start-round", "a.x", -2.2, as_num(jget(jget(post, "a"), "x")));
        check_num("start-round", "b.x", 2.2, as_num(jget(jget(post, "b"), "x")));
        check_num("start-round", "a.facing", 1.0, as_num(jget(jget(post, "a"), "facing")));
        check_num("start-round", "b.facing", -1.0, as_num(jget(jget(post, "b"), "facing")));
        for key in ["a", "b"] {
            let pf = jget(post, key);
            check_str("start-round", &format!("{key}.state"), "intro", as_str(jget(pf, "state")));
            check_num("start-round", &format!("{key}.sf"), 0.0, as_num(jget(pf, "sf")));
            check_num("start-round", &format!("{key}.y"), 0.0, as_num(jget(pf, "y")));
            check_num("start-round", &format!("{key}.vx"), 0.0, as_num(jget(pf, "vx")));
            check_bool("start-round", &format!("{key}.buffer"), false, as_bool(jget(pf, "buffer")));
            check_bool("start-round", &format!("{key}.frozen"), false, as_bool(jget(pf, "frozen")));
            check_bool("start-round", &format!("{key}.countering"), false, as_bool(jget(pf, "countering")));
            check_bool("start-round", &format!("{key}.move"), false, as_bool(jget(pf, "move")));
        }
        // The exact stream: victoryOff, stamp, sfx taiko, voice, emit.
        let calls = as_arr(jget(post, "calls"));
        assert_eq!(calls.len(), 5, "start-round: five calls");
        check_str("start-round", "call0", "victoryOff", as_str(&as_arr(&calls[0])[0]));
        check_str("start-round", "call1", "stamp", as_str(&as_arr(&calls[1])[0]));
        check_str("start-round", "stamp big", "\u{58f1}", as_str(&as_arr(&calls[1])[1])); // 壱
        check_str("start-round", "stamp small", "Round 1", as_str(&as_arr(&calls[1])[2]));
        check_str("start-round", "call2", "sfx", as_str(&as_arr(&calls[2])[0]));
        check_str("start-round", "taiko", "taiko", as_str(&as_arr(&calls[2])[1]));
        check_str("start-round", "call3", "voice", as_str(&as_arr(&calls[3])[0]));
        check_str("start-round", "voice id", "natsuko", as_str(&as_arr(&calls[3])[1]));
        check_str("start-round", "voice line", "intro", as_str(&as_arr(&calls[3])[2]));
        check_num("start-round", "voice side", 1.0, as_num(&as_arr(&calls[3])[3]));
        check_num("start-round", "voice chance", 1.0, as_num(&as_arr(&calls[3])[4]));
        // The voice index is RE-DERIVED here from the port's Rng: draw 1 =
        // the constructor's speakIntro, draw 2 = this startRound's; index =
        // floor(draw2 * 2.0) (natsuko's voice mult). The Python verifier
        // pinned the same value against js/rng.js directly.
        let mut rng = Rng::new(4242);
        rng.next(); // constructor speakIntro
        let r = rng.next(); // this startRound's speakIntro
        let idx = (r * 2.0).floor();
        check_num("start-round", "voice index (re-derived)", idx, as_num(&as_arr(&calls[3])[5]));
        check_str("start-round", "call4", "emit", as_str(&as_arr(&calls[4])[0]));
        check_str("start-round", "emit kind", "roundStart", as_str(&as_arr(&calls[4])[1]));
        // The payload is the JS object { round } — key AND value, in order.
        let obj = &as_arr(&calls[4])[2];
        let fields = match obj {
            J::Obj(f) => f,
            other => panic!("roundStart payload is not an object: {other:?}"),
        };
        assert_eq!(fields.len(), 1, "roundStart payload: one key");
        check_str("start-round", "roundStart key", "round", &fields[0].0);
        check_num("start-round", "roundStart value", 1.0, as_num(&fields[0].1));
    }
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("grasp-vectors.jsonl");
    assert_eq!(vectors.len(), 18, "total grasp vector count");
    // Every id is unique — a duplicate would silently double-count a scenario.
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
    // The exact id set — a renamed scenario must not pass silently.
    let mut expected = [
        "grasp.catch.normal",
        "grasp.catch.gap-zero",
        "grasp.catch.gap-95",
        "grasp.catch.gap-94",
        "grasp.catch.behind",
        "grasp.catch.facing-left",
        "grasp.catch.wall",
        "grasp.catch.def-invuln",
        "grasp.catch.def-airborne",
        "grasp.catch.state-knockdown",
        "grasp.catch.state-down",
        "grasp.catch.state-getup",
        "grasp.catch.state-ko",
        "grasp.catch.phase-ko",
        "grasp.break.both",
        "grasp.break.no-grasp",
        "grasp.break.partial",
        "grasp.start-round-clears",
    ]
    .to_vec();
    expected.sort_unstable();
    assert_eq!(ids, expected, "vector id set");
}