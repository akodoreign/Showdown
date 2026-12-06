//! timeup_parity.rs — U1-P10c gate: Match::time_up (game.js:499-508).
//!
//! timeUp is the round-timer expiry: step()'s clock countdown (game.js:111
//! `this.clock--; if (this.clock <= 0) return this.timeUp();`) is the only
//! caller; step() itself lands with P6e. Source order, verbatim:
//!   :500 this.breakGrasp()          — game.js:311-322, ported P8b2. Pure
//!          state: early return without a grasp; WITH one, buffer/frozenEvade
//!          cleared on BOTH members unconditionally, toNeutral (idle-or-jump
//!          by y>0.01, sf 0, move null, countering false, vx 0 when idle)
//!          ONLY for members still in graspHold/grasped, grasp = null. No
//!          calls, no rng draws, no hooks.
//!   :501 this.finishRoundClothes()  — game.js:509-511: round===2 -> sprite
//!          wearDamage?.(3). RENDER-ONLY — dropped (same call, same
//!          treatment as ko()'s :488). tu.round2-no-extra-calls pins the
//!          drop: its post equals tu.p1-wins everywhere except match.round.
//!   :503 this.hud.announce('Time!', 'ko') — the ONLY recorded call.
//!   :504 const ra = a.hp / a.maxHp, rb = b.hp / b.maxHp — RATIOS, not raw hp
//!          (tu.ratio-not-raw: raw hp favors p1 900>890, the ratio favors p2
//!          0.9368>0.9 -> koWinner p2).
//!   :505 this.phase = 'ko'; this.pf = 0 — no slow/hitstop/shake (unlike ko()).
//!   :506 if (Math.abs(ra - rb) < 0.001) draw — STRICT < (tu.threshold-exact:
//!          1/1000 vs 0/950 differ by the double 0.001 EXACTLY and land on
//!          the winner branch; a <= port would draw).
//!   :507 else koWinner = ra > rb ? a : b, koLoser = the other.
//!
//! Oracle: `node rust/tools/probe_timeup.mjs` imports the REAL js/game.js
//! Match + js/roster.js over the record-sim ctx stub surface, constructs a
//! match, seeds both fighters (BASE + per-scenario setup: hp/state/vx/sf/
//! move literal/countering/buffer/frozen flags + the match seed's round and
//! a direct [attIdx, defIdx] grasp record), runs the op list (time-up /
//! seed / seed-match) and records hitSnap (31 keys — the projupdate 29 PLUS
//! buffer/frozen booleans after buffs, so breakGrasp's unconditional
//! clearing is observable), matchSnap (18 keys) and the ordered hook stream.
//! Calls are cleared after seeding so the stream belongs to the ops alone;
//! rngBefore IS kept (speakIntro's draw). timeUp draws NO rng — every vector
//! is rng-pure (1->1) and the gate asserts it on both sides.
//!
//! Port notes the gate depends on:
//!   - break_grasp takes NO hooks (P8b2: pure state) — time_up's only hook
//!     is announce, so every vector's call stream is exactly one tuple.
//!   - The probe's seed-match grasp ([attIdx, defIdx]) maps to Grasp{att,
//!     def, press: None, break_press: false} — timeUp/breakGrasp never read
//!     the press buffers (they belong to updateGrasp/tryGrab).
//!   - The move literal {name:'seed'} (tu.with-grasp f0) is Move::blank on
//!     the gate side — the gate compares Some/None + name only (the probe's
//!     resolveMove spreads a bare literal; no defSpecial/effects involved).
//!   - to_neutral zeroes vx ONLY in Idle (y > 0.01 -> Jump keeps vx); both
//!     members are seeded at y 0, so the idle path (vx 0) is what fires.
//!
//! The gate replays each vector's ops against the Rust port and compares
//! key-order-sensitively with to_bits() numbers (check_val):
//!   - both fighters' hitSnap (31 keys), the matchSnap (18 keys) and the
//!     exact call stream — every field, every key order, every payload.
//!   - rngBefore/rngAfter (replay asserts both sides).
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::fighter::{BufferedIntent, Fighter, Intent, Move, State};
use rokugan_sim::matchsim::{EmitPayload, Grasp, Match, MatchHooks, MatchOpts, Pillar, Projectile};

// ---------------------------------------------------------------- JSON reader
// Copied from projectile_update_parity.rs (P9 gate). The timeup vectors
// exercise every variant: setup/post objects, ops + calls + combo arrays
// (calls is array-of-arrays), booleans (firstBlood/countering/buffer/
// frozen), strings (ids, states, the 'Time!' announce text, move names),
// numbers (hp, seed, rng counts, the float hp 474.5) and null (move null,
// koWinner/koLoser null, grasp null).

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

/// Optional field read — the probe's seeding checks `s[k] !== undefined`, so
/// every seed/setup field is optional in the recorded JSON.
fn jget_opt<'a>(obj: &'a J, key: &str) -> Option<&'a J> {
    match obj {
        J::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        other => panic!("expected object for jget_opt({key}), got {other:?}"),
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

/// Recursive, field-level comparison: numbers by to_bits(), strings
/// byte-for-byte, objects/arrays key- and element-ORDER sensitive (the
/// snapshots' field order and the call tuples are part of the recorded
/// contract). Panics name the exact path and both bits.
fn check_val(ctx: &str, expected: &J, actual: &J) {
    match (expected, actual) {
        (J::Num(x), J::Num(y)) => assert!(
            num_eq(*x, *y),
            "{ctx}: expected {x} (bits {:#018x}), got {y} (bits {:#018x})",
            x.to_bits(),
            y.to_bits()
        ),
        (J::Str(x), J::Str(y)) => assert_eq!(x, y, "{ctx}"),
        (J::Bool(x), J::Bool(y)) => assert_eq!(x, y, "{ctx}"),
        (J::Null, J::Null) => {}
        (J::Obj(e), J::Obj(a)) => {
            assert_eq!(e.len(), a.len(), "{ctx}: field count — expected {} keys, got {}", e.len(), a.len());
            for ((ek, ev), (ak, av)) in e.iter().zip(a.iter()) {
                assert_eq!(ek, ak, "{ctx}: key order — expected {ek}, got {ak}");
                check_val(&format!("{ctx}.{ek}"), ev, av);
            }
        }
        (J::Arr(e), J::Arr(a)) => {
            assert_eq!(e.len(), a.len(), "{ctx}: array length");
            for (i, (ev, av)) in e.iter().zip(a.iter()).enumerate() {
                check_val(&format!("{ctx}[{i}]"), ev, av);
            }
        }
        (e2, a2) => panic!("{ctx}: type mismatch — expected {e2:?}, got {a2:?}"),
    }
}

// ------------------------------------------------------------- recording sink
/// Records every MatchHooks call as the same normalized tuple arrays the
/// probe pushes, so the gate compares the streams element-for-element.
/// timeUp reaches ONLY announce (breakGrasp takes no hooks, finishRound-
/// Clothes is dropped) — the trait still demands every arm, and a stray
/// voice/sfx/emit/popup anywhere would fail the stream comparison loudly
/// instead of silently.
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

fn load_vectors(name: &str) -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

fn find<'a>(vectors: &'a [J], id: &str) -> &'a J {
    vectors
        .iter()
        .find(|v| as_str(jget(v, "id")) == id)
        .unwrap_or_else(|| panic!("vector {id} missing"))
}

// ------------------------------------------------------- static string maps
// Move.name is &'static str in Rust (the E0597 lesson from grasp_parity.rs —
// JSONL strings are owned, so every literal the vectors can contain gets an
// explicit arm; anything else panics loudly). The ONLY move literal the
// timeup vectors seed is tu.with-grasp's {name:'seed'} — the grasp gate's
// placeholder (Move::blank("seed")); the gate compares Some/None + name.

fn static_name(s: &str) -> &'static str {
    match s {
        "seed" => "seed",
        other => panic!("unknown move name in vector: {other}"),
    }
}

/// JS state strings (record-sim schema) -> Rust State. 'graspHold'/'grasped'
/// are the camelCase strings the with-grasp vector seeds (fighter.js state
/// names); 'idle' is what to_neutral leaves both members in.
fn state_from(s: &str) -> State {
    match s {
        "intro" => State::Intro,
        "idle" => State::Idle,
        "walk" => State::Walk,
        "crouch" => State::Crouch,
        "jump" => State::Jump,
        "attack" => State::Attack,
        "dodge" => State::Dodge,
        "roll" => State::Roll,
        "dash" => State::Dash,
        "backstep" => State::Backstep,
        "blockstun" => State::Blockstun,
        "hitstun" => State::Hitstun,
        "stunned" => State::Stunned,
        "knockdown" => State::Knockdown,
        "down" => State::Down,
        "getup" => State::Getup,
        "ko" => State::Ko,
        "taunt" => State::Taunt,
        "graspHold" => State::GraspHold,
        "grasped" => State::Grasped,
        "win" => State::Win,
        other => panic!("unknown state in vector: {other}"),
    }
}

fn state_str(s: State) -> &'static str {
    match s {
        State::Intro => "intro",
        State::Idle => "idle",
        State::Walk => "walk",
        State::Crouch => "crouch",
        State::Jump => "jump",
        State::Attack => "attack",
        State::Dodge => "dodge",
        State::Roll => "roll",
        State::Dash => "dash",
        State::Backstep => "backstep",
        State::Blockstun => "blockstun",
        State::Hitstun => "hitstun",
        State::Stunned => "stunned",
        State::Knockdown => "knockdown",
        State::Down => "down",
        State::Getup => "getup",
        State::Ko => "ko",
        State::Taunt => "taunt",
        State::GraspHold => "graspHold",
        State::Grasped => "grasped",
        State::Win => "win",
    }
}

// ------------------------------------------------------------------ seeding

/// The FIELDS the probe's seedFighter copies (probe_timeup.mjs, the
/// projupdate list verbatim). BASE seeds x/y/z/vx/vy/vz/facing/state/sf/mf;
/// the scenarios add hp/state/vx/sf/countering/move/buffer/frozen.
const FIELDS: [&str; 20] = [
    "x", "y", "z", "vx", "vy", "vz", "facing", "state", "sf", "mf", "stun",
    "hitCount", "lastHitF", "hitDoneFrame", "flash", "combo", "afterimage",
    "hp", "rage", "rageT",
];

/// Mirror of the probe's seedFighter, TRIMMED to the fields the timeup
/// vectors actually seed (the zero-warnings bar: no unexercised branches'
/// helpers). The buffer/frozen shapes are grasp_parity's seedF ones
/// (grasp_parity.rs:503-508) — the gate compares Some/None only; the probe
/// seeds {x:1,btn:'A',t:5} / {x:1,evade:true}.
fn seed_fighter(f: &mut Fighter, s: &J, ctx: &str) {
    for key in FIELDS {
        let Some(v) = jget_opt(s, key) else { continue };
        match key {
            "x" => f.x = as_num(v),
            "y" => f.y = as_num(v),
            "z" => f.z = as_num(v),
            "vx" => f.vx = as_num(v),
            "vy" => f.vy = as_num(v),
            "vz" => f.vz = as_num(v),
            "facing" => f.facing = as_num(v),
            "state" => f.state = state_from(as_str(v)),
            "sf" => f.sf = as_num(v),
            "mf" => f.mf = as_num(v),
            "stun" => f.stun = as_num(v),
            "hitCount" => f.hit_count = as_num(v),
            "lastHitF" => f.last_hit_f = as_num(v),
            "hitDoneFrame" => f.hit_done_frame = as_num(v),
            "flash" => f.flash = as_num(v),
            "combo" => f.combo = as_num(v),
            "afterimage" => f.afterimage = as_num(v),
            "hp" => f.hp = as_num(v),
            "rage" => f.rage = as_num(v),
            "rageT" => f.rage_t = as_num(v),
            other => panic!("{ctx}: unexpected seed field {other}"),
        }
    }
    if let Some(mv) = jget_opt(s, "move") {
        f.move_ = if matches!(mv, J::Null) {
            None
        } else {
            Some(Move::blank(static_name(as_str(jget(mv, "name")))))
        };
    }
    if let Some(v) = jget_opt(s, "countering") {
        f.countering = as_bool(v);
    }
    if let Some(v) = jget_opt(s, "buffer") {
        f.buffer = as_bool(v).then(|| BufferedIntent {
            intent: Intent { x: 1.0, btn: Some("A"), ..Intent::neutral() },
            t: 5.0,
            rising: false,
        });
    }
    if let Some(v) = jget_opt(s, "frozen") {
        f.frozen_evade = as_bool(v).then(|| Intent { x: 1.0, evade: true, ..Intent::neutral() });
    }
}

/// Mirror of the probe's applyMatchSeed, TRIMMED to the fields the timeup
/// vectors seed: round (tu.round2-no-extra-calls) and grasp ([attIdx,
/// defIdx] -> the live record with the press buffers cleared — timeUp/
/// breakGrasp never read them; they belong to updateGrasp/tryGrab).
fn apply_match_seed(m: &mut Match, s: &J, ctx: &str) {
    if let Some(v) = jget_opt(s, "round") {
        m.round = as_num(v);
    }
    if let Some(v) = jget_opt(s, "grasp") {
        m.grasp = if matches!(v, J::Null) {
            None
        } else {
            let pair = as_arr(v);
            assert_eq!(pair.len(), 2, "{ctx}: grasp must be [attIdx, defIdx]");
            Some(Grasp {
                att: as_num(&pair[0]) as usize,
                def: as_num(&pair[1]) as usize,
                press: None,
                break_press: false,
            })
        };
    }
}

// --------------------------------------------------------------- snapshots

const BUFF_KEYS: [&str; 10] = ["armor", "atk", "atkdown", "blind", "deduce", "evade", "focus", "poison", "regen", "speed"];

fn buffs_snap(f: &Fighter) -> J {
    let mut out = Vec::new();
    for k in BUFF_KEYS {
        if let Some((_, b)) = f.buffs.iter().find(|(kind, _)| kind.as_str() == k) {
            if b.t > 0.0 {
                out.push(J::Arr(vec![J::Str(k.into()), J::Num(b.t), J::Num(b.mag)]));
            }
        }
    }
    J::Arr(out)
}

/// hitSnap (probe_timeup.mjs) — the projupdate gate's 29 keys PLUS buffer/
/// frozen booleans after buffs (31 keys, exact order), so breakGrasp's
/// unconditional clearing of both members is observable.
fn hit_snap(f: &Fighter) -> J {
    J::Obj(vec![
        ("hp".into(), J::Num(f.hp)),
        ("rage".into(), J::Num(f.rage)),
        ("rageT".into(), J::Num(f.rage_t)),
        ("x".into(), J::Num(f.x)),
        ("y".into(), J::Num(f.y)),
        ("z".into(), J::Num(f.z)),
        ("vx".into(), J::Num(f.vx)),
        ("vy".into(), J::Num(f.vy)),
        ("facing".into(), J::Num(f.facing)),
        ("state".into(), J::Str(state_str(f.state).into())),
        ("sf".into(), J::Num(f.sf)),
        ("mf".into(), J::Num(f.mf)),
        ("move".into(), f.move_.as_ref().map_or(J::Null, |m| J::Str(m.name.into()))),
        (
            "moveGraspRelease".into(),
            f.move_.as_ref().and_then(|m| m.grasp_release).map_or(J::Null, J::Num),
        ),
        ("moveLaunch".into(), J::Bool(f.move_.as_ref().map_or(false, |m| m.launch))),
        ("stun".into(), J::Num(f.stun)),
        ("hitCount".into(), J::Num(f.hit_count)),
        ("lastHitF".into(), J::Num(f.last_hit_f)),
        ("hitDoneFrame".into(), J::Num(f.hit_done_frame)),
        ("flash".into(), J::Num(f.flash)),
        ("combo".into(), J::Num(f.combo)),
        ("afterimage".into(), J::Num(f.afterimage)),
        ("countering".into(), J::Bool(f.countering)),
        ("disarmed".into(), J::Bool(f.disarmed)),
        ("hidden".into(), J::Bool(f.hidden)),
        ("hitShake".into(), J::Num(f.hit_shake)),
        ("weaponDrop".into(), J::Bool(f.weapon_drop.is_some())),
        ("crouchGuard".into(), J::Bool(f.crouch_guard)),
        ("buffs".into(), buffs_snap(f)),
        ("buffer".into(), J::Bool(f.buffer.is_some())),
        ("frozen".into(), J::Bool(f.frozen_evade.is_some())),
    ])
}

/// projSnap (probe_timeup.mjs inlines it) — record-sim's 16 fields + dead
/// (17). owner is the projectile's fighter SIDE. Every timeup vector keeps
/// the list empty; the mapper exists so matchSnap's shape stays identical to
/// the oracle's.
fn proj_snap(p: &Projectile, owner_side: i32) -> J {
    J::Obj(vec![
        ("x".into(), J::Num(p.x)),
        ("y".into(), J::Num(p.y)),
        ("z".into(), J::Num(p.z)),
        ("vx".into(), J::Num(p.vx)),
        ("vy".into(), J::Num(p.vy)),
        ("life".into(), J::Num(p.life)),
        ("hitCount".into(), J::Num(p.hit_count)),
        ("cd".into(), J::Num(p.cd)),
        ("owner".into(), J::Num(owner_side as f64)),
        ("kind".into(), J::Str(p.kind.into())),
        ("dmg".into(), J::Num(p.dmg)),
        ("size".into(), J::Num(p.size)),
        ("super".into(), J::Bool(p.super_move)),
        ("ground".into(), J::Bool(p.ground)),
        ("low".into(), J::Bool(p.low)),
        ("arc".into(), J::Bool(p.arc)),
        ("dead".into(), J::Bool(p.dead)),
    ])
}

/// pillarSnap (probe_timeup.mjs inlines it) — {owner SIDE, x, z, t, id}.
fn pillar_snap(p: &Pillar, owner_side: i32) -> J {
    J::Obj(vec![
        ("owner".into(), J::Num(owner_side as f64)),
        ("x".into(), J::Num(p.x)),
        ("z".into(), J::Num(p.z)),
        ("t".into(), J::Num(p.t)),
        ("id".into(), J::Str(p.sp.id.into())),
    ])
}

/// matchSnap (probe_timeup.mjs) — 18 keys, exact order. koWinner/koLoser
/// record the fighter SIDE (null when unset); grasp records {att, def} sides
/// or null. timeUp must leave hitstop/freeze/slow/shake/punch/combo/
/// firstBlood/projectiles/pillars/drops untouched — the snapshot pins all of
/// them at their seeded/initial values.
fn match_snap(m: &Match) -> J {
    let projectiles = J::Arr(m.projectiles.iter().map(|p| proj_snap(p, m.f[p.owner].side)).collect());
    let pillars = J::Arr(m.pillars.iter().map(|p| pillar_snap(p, m.f[p.owner].side)).collect());
    let drops = J::Arr(
        m.drops
            .iter()
            .map(|d| {
                J::Obj(vec![
                    ("x".into(), J::Num(d.x)),
                    ("z".into(), J::Num(d.z)),
                    ("t".into(), J::Num(d.t)),
                    ("f".into(), J::Num(m.f[d.owner].side as f64)),
                ])
            })
            .collect(),
    );
    let grasp = m.grasp.map_or(J::Null, |g| {
        J::Obj(vec![
            ("att".into(), J::Num(m.f[g.att].side as f64)),
            ("def".into(), J::Num(m.f[g.def].side as f64)),
        ])
    });
    let ko_winner = m.ko_winner.map_or(J::Null, |i| J::Num(m.f[i].side as f64));
    let ko_loser = m.ko_loser.map_or(J::Null, |i| J::Num(m.f[i].side as f64));
    J::Obj(vec![
        ("phase".into(), J::Str(m.phase.into())),
        ("round".into(), J::Num(m.round)),
        ("pf".into(), J::Num(m.pf)),
        ("hitstop".into(), J::Num(m.hitstop)),
        ("freeze".into(), J::Num(m.freeze)),
        ("slow".into(), J::Num(m.slow)),
        ("shakeT".into(), J::Num(m.shake_t)),
        ("shakeMag".into(), J::Num(m.shake_mag)),
        ("punch".into(), J::Num(m.punch)),
        ("combo".into(), J::Arr(vec![J::Num(m.combo[0]), J::Num(m.combo[1])])),
        ("firstBlood".into(), J::Bool(m.first_blood)),
        ("koWinner".into(), ko_winner),
        ("koLoser".into(), ko_loser),
        ("rngCalls".into(), J::Num(m.rng.calls as f64)),
        ("projectiles".into(), projectiles),
        ("pillars".into(), pillars),
        ("drops".into(), drops),
        ("grasp".into(), grasp),
    ])
}

// ------------------------------------------------------------------ replay

/// Replay one vector's ops against the Rust port: construct, clear the
/// constructor's call traffic, seed both fighters + the match seed, run the
/// ops (time-up / seed / seed-match — probe_timeup.mjs), assert the rng
/// counts on both sides (timeUp draws nothing — purity is the assertion).
fn replay(v: &J) -> (Match, RecHooks) {
    let vid = as_str(jget(v, "id"));
    let p1 = as_str(jget(v, "p1")).to_string();
    let p2 = as_str(jget(v, "p2")).to_string();
    let seed = as_num(jget(v, "seed")) as u32;
    let mut hooks = RecHooks::default();
    let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, seed));
    // The constructor's traffic (intro voice/stamp/sfx/emit) is not part of
    // the ops' stream; rngBefore IS (speakIntro's one draw).
    hooks.calls.clear();
    assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{vid}: rng before ops");

    for (fi, key) in [(0usize, "f0"), (1usize, "f1")] {
        let s = jget(jget(v, "setup"), key);
        seed_fighter(&mut m.f[fi], s, &format!("{vid}/{key}"));
    }
    apply_match_seed(&mut m, jget(jget(v, "setup"), "match"), &format!("{vid}/match"));

    for op in as_arr(jget(v, "ops")) {
        match as_str(jget(op, "op")) {
            // time-up — game.js:499-508.
            "time-up" => {
                m.time_up(&mut hooks);
            }
            "seed" => {
                let who = as_num(jget(op, "who")) as usize;
                seed_fighter(&mut m.f[who], jget(op, "fields"), &format!("{vid}/seed{who}"));
            }
            "seed-match" => {
                apply_match_seed(&mut m, jget(op, "fields"), &format!("{vid}/seed-match"));
            }
            other => panic!("{vid}: unknown op {other}"),
        }
    }
    assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{vid}: rng after ops");
    (m, hooks)
}

// ------------------------------------------------------------------- tests

/// The oracle: all 11 vectors, every recorded field bit-exact — both
/// fighters' hitSnap (31 keys), the matchSnap (18 keys) and the call stream
/// (exactly one announce per vector), key order included.
#[test]
fn timeup_matches_oracle() {
    let vectors = load_vectors("timeup-vectors.jsonl");
    assert_eq!(vectors.len(), 11, "vector count");
    for v in &vectors {
        let vid = as_str(jget(v, "id"));
        let (m, hooks) = replay(v);
        let post = jget(v, "post");
        let post_f = as_arr(jget(post, "f"));
        assert_eq!(post_f.len(), 2, "{vid}: post.f must hold both snapshots");
        check_val(&format!("{vid}.f[0]"), &post_f[0], &hit_snap(&m.f[0]));
        check_val(&format!("{vid}.f[1]"), &post_f[1], &hit_snap(&m.f[1]));
        check_val(&format!("{vid}.match"), jget(post, "match"), &match_snap(&m));
        check_val(&format!("{vid}.calls"), jget(post, "calls"), &J::Arr(hooks.calls.clone()));
    }
}

/// The exact vector set — a dropped or renamed vector fails loudly (a floor
/// passes silently when a vector disappears).
#[test]
fn timeup_vector_ids_exact() {
    let vectors = load_vectors("timeup-vectors.jsonl");
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    ids.sort();
    let mut expected: Vec<&str> = vec![
        "tu.both-zero-draw",
        "tu.draw-equal",
        "tu.no-grasp-counter-survives",
        "tu.p1-wins",
        "tu.p2-wins",
        "tu.ratio-not-raw",
        "tu.round2-no-extra-calls",
        "tu.threshold-exact",
        "tu.threshold-just-over",
        "tu.threshold-just-under",
        "tu.with-grasp",
    ];
    expected.sort();
    assert_eq!(ids, expected, "vector ids");
}

/// The coverage discriminators — each pins one semantic the vector set
/// exists for, so a silently-dropped scenario or a loosened port fails:
///   (a) every vector: exactly one announce, rng-pure, phase ko, pf 0;
///   (b) threshold-exact: |ra-rb| is the double 0.001 EXACTLY and the winner
///       branch fires (STRICT < — a <= port draws here);
///   (c) ratio-not-raw: raw hp favors p1 but the ratio favors p2;
///   (d) with-grasp: every planted field flips (buffer/frozen/countering/
///       move/sf/vx/state/grasp) — the conditional to_neutral is observed;
///   (e) no-grasp-counter-survives: the early return precedes ALL writes;
///   (f) round2: finishRoundClothes (render-only, dropped) adds no traffic —
///       post equals p1-wins everywhere except match.round;
///   (g) draws: koWinner/koLoser null on all three draw vectors;
///   (h) winners: koWinner/koLoser are the expected sides.
#[test]
fn timeup_coverage_discriminators() {
    let vectors = load_vectors("timeup-vectors.jsonl");

    // (a) stream purity + rng purity + phase/pf on EVERY vector.
    let one_announce = J::Arr(vec![J::Arr(vec![
        J::Str("announce".into()),
        J::Str("Time!".into()),
        J::Str("ko".into()),
    ])]);
    for v in &vectors {
        let vid = as_str(jget(v, "id"));
        let (m, hooks) = replay(v);
        check_val(&format!("{vid}.calls"), &one_announce, &J::Arr(hooks.calls.clone()));
        assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{vid}: rng purity");
        assert_eq!(m.phase, "ko", "{vid}: phase");
        check_num(vid, "pf", 0.0, m.pf);
        check_num(vid, "hitstop", 0.0, m.hitstop);
        check_num(vid, "slow", 0.0, m.slow);
    }

    // (b) the exact-threshold pair: |ra - rb| == 0.001 (bits) -> NOT a draw.
    let v = find(&vectors, "tu.threshold-exact");
    let (m, _) = replay(v);
    let ra = m.f[0].hp / m.f[0].max_hp;
    let rb = m.f[1].hp / m.f[1].max_hp;
    check_num("tu.threshold-exact", "|ra-rb| bits", 0.001, (ra - rb).abs());
    assert_eq!(m.ko_winner, Some(0), "exact 0.001 must land on the winner branch (strict <)");
    assert_eq!(m.ko_loser, Some(1));

    // (c) ratio beats raw hp: 900 > 890 raw, but 0.9 < 890/950 -> p2 wins.
    let v = find(&vectors, "tu.ratio-not-raw");
    let (m, _) = replay(v);
    assert!(m.f[0].hp > m.f[1].hp, "raw hp must favor p1 (900 > 890)");
    assert_eq!(m.ko_winner, Some(1), "the RATIO must favor p2 (0.9368 > 0.9)");
    assert_eq!(m.ko_loser, Some(0));

    // (d) with-grasp: every planted field flips; breakGrasp adds no calls.
    let v = find(&vectors, "tu.with-grasp");
    let (m, hooks) = replay(v);
    assert!(m.grasp.is_none(), "grasp cleared");
    assert_eq!(hooks.calls.len(), 1, "breakGrasp + timeUp reach only the announce");
    for (i, f) in m.f.iter().enumerate() {
        assert!(f.buffer.is_none(), "f{i}: buffer cleared (unconditional)");
        assert!(f.frozen_evade.is_none(), "f{i}: frozenEvade cleared (unconditional)");
        assert!(!f.countering, "f{i}: countering cleared via to_neutral");
        assert!(f.move_.is_none(), "f{i}: move cleared via to_neutral");
        check_num("tu.with-grasp", &format!("f{i}.sf"), 0.0, f.sf);
        check_num("tu.with-grasp", &format!("f{i}.vx"), 0.0, f.vx);
        assert_eq!(state_str(f.state), "idle", "f{i}: to_neutral leaves idle (y 0)");
    }
    assert_eq!(m.ko_winner, Some(0), "ratio winner (600/1000 = 0.6 > 500/950)");

    // (e) no grasp: the early return precedes ALL writes — planted flags live.
    let v = find(&vectors, "tu.no-grasp-counter-survives");
    let (m, _) = replay(v);
    assert!(m.f[1].countering, "no grasp -> countering SURVIVES");
    assert!(m.f[1].buffer.is_some(), "no grasp -> buffer SURVIVES");
    assert!(m.f[1].frozen_evade.is_some(), "no grasp -> frozenEvade SURVIVES");
    assert_eq!(m.ko_winner, Some(1), "ratio winner p2 (0.3 < 400/950)");

    // (f) round-2 drop proof: identical to p1-wins except match.round, and
    // the stream is still the single announce (finishRoundClothes dropped).
    let v_r2 = find(&vectors, "tu.round2-no-extra-calls");
    let v_p1 = find(&vectors, "tu.p1-wins");
    let (m_r2, h_r2) = replay(v_r2);
    let (m_p1, h_p1) = replay(v_p1);
    check_num("tu.round2-no-extra-calls", "round", 2.0, m_r2.round);
    assert_eq!(h_r2.calls.len(), 1, "round 2 adds no finishRoundClothes traffic");
    assert_eq!(h_p1.calls.len(), 1);
    for i in 0..2 {
        check_val(
            &format!("f[{i}] round2 == p1-wins"),
            &hit_snap(&m_p1.f[i]),
            &hit_snap(&m_r2.f[i]),
        );
    }
    let (J::Obj(a), J::Obj(b)) = (match_snap(&m_p1), match_snap(&m_r2)) else {
        panic!("matchSnap must be an object");
    };
    assert_eq!(a.len(), b.len(), "matchSnap key count");
    for ((ek, ev), (ak, av)) in a.iter().zip(b.iter()) {
        assert_eq!(ek, ak, "matchSnap key order");
        if ek != "round" {
            check_val(&format!("match.{ek} round2 == p1-wins"), ev, av);
        }
    }

    // (g) draws: both winner slots null.
    for id in ["tu.draw-equal", "tu.threshold-just-under", "tu.both-zero-draw"] {
        let (m, _) = replay(find(&vectors, id));
        assert_eq!(m.ko_winner, None, "{id}: draw");
        assert_eq!(m.ko_loser, None, "{id}: draw");
    }

    // (h) winners: the expected sides (index form; matchSnap's side form is
    // covered by the oracle test).
    for id in ["tu.p1-wins", "tu.threshold-just-over"] {
        let (m, _) = replay(find(&vectors, id));
        assert_eq!(m.ko_winner, Some(0), "{id}");
        assert_eq!(m.ko_loser, Some(1), "{id}");
    }
    for id in ["tu.p2-wins"] {
        let (m, _) = replay(find(&vectors, id));
        assert_eq!(m.ko_winner, Some(1), "{id}");
        assert_eq!(m.ko_loser, Some(0), "{id}");
    }
}