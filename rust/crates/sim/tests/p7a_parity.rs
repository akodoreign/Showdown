//! p7a_parity.rs — U1-P7a primitive gate: faceEachOther / pushApart / damageOf.
//!
//! Oracle: `node rust/tools/probe_p7a.mjs` imports the REAL js/game.js Match +
//! js/roster.js over the record-sim ctx stub surface, builds a match, overrides
//! the two fighters' sim fields directly, then calls the three pure Match
//! methods (game.js:215-262, 450-452) and records the result. These functions
//! emit NO MatchHooks traffic, so this gate compares sim state only — the
//! no-op hook sink below exists purely so `Match::new` can run its constructor.
//!
//! The gate rebuilds each scenario with the Rust port (matchsim.rs) and
//! compares, numbers by to_bits():
//!   - face: both fighters' `facing` after faceEachOther (grounded+free/intro
//!     turn toward the other's x; attack/airborne keep facing; `>=` is
//!     inclusive so same-x turns both to +1).
//!   - push: both fighters' `x` after pushApart (overlap separates symmetrically
//!     and clamps to ±STAGE_HALF; a >8.4 span re-centres; a through-move's
//!     active window or down/ko blocks the push; z/y separation skips it).
//!   - damage: damageOf's per-hit result ((dmg||0)/(hits||1) * att.dmgMul() /
//!     def.defense) across power/rage/disarm/multi-hit/zero-falsy compositions.
//!
//! Regenerate after ANY change to js/game.js, js/roster.js or js/fighter.js.

use rokugan_sim::fighter::{Fighter, Move, State};
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};

// ---------------------------------------------------------------- JSON reader
// Copied verbatim from match_parity.rs (the P6 gate) — the P7a vectors carry
// nested fighter/move/out objects, so the flat scalar parser will not do.

#[derive(Debug, Clone)]
enum J {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Obj(Vec<(String, J)>),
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
        1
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

// ------------------------------------------------------------- no-op hook sink

/// P7a functions emit no MatchHooks traffic; this sink exists only so
/// `Match::new` can run its constructor (startRound → victoryOff/stamp/sfx/
/// voice/emit). voice returns None (JS undefined) so the constructor's intro
/// pacing coalesces to 0 — irrelevant to the P7a comparisons.
struct NoopMatchHooks;
impl MatchHooks for NoopMatchHooks {
    fn voice(&mut self, _id: &str, _line: &str, _side: i32, _chance: f64, _index: Option<f64>) -> Option<f64> {
        None
    }
    fn sfx(&mut self, _name: &str) {}
    fn stamp(&mut self, _big: &str, _small: &str) {}
    fn victory_off(&mut self) {}
    fn emit(&mut self, _payload: EmitPayload) {}
    fn popup(&mut self, _side: i32, _text: &str, _color: u32) {}
    fn announce(&mut self, _text: &str, _kind: &str) {}
    fn flash(&mut self, _amount: f64) {}
    fn duck(&mut self, _level: f64, _sec: f64) {}
    fn cut_in(&mut self, _fighter_id: &str, _move_name: &str) {}
    fn victory(&mut self, _fighter_id: &str, _quote: Option<&str>, _perfect: bool) {}
    fn wipe(&mut self) {}
}

// ------------------------------------------------------------- scenario setup

/// Build a Move from a descriptor, setting only the fields present. The probe's
/// push scenarios carry `{through, startup, active}`; the damage scenarios carry
/// `{dmg, hits}`. Everything else stays at `Move::blank`'s inert zero.
fn build_move(desc: &J) -> Move {
    let mut m = Move::blank("probe");
    if let Some(v) = jget_opt(desc, "through") {
        m.through = as_bool(v);
    }
    if let Some(v) = jget_opt(desc, "startup") {
        m.startup = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "active") {
        m.active = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "dmg") {
        m.dmg = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "hits") {
        m.hits = as_num(v);
    }
    m
}

/// Apply a fighter descriptor. Only fields present are written, so a damage
/// scenario can leave position/state at construction defaults on both sides.
/// Mirrors the probe's `setup()` exactly (same field names, same optionality).
fn setup_fighter(f: &mut Fighter, desc: &J) {
    if let Some(v) = jget_opt(desc, "state") {
        f.state = State::from_data(as_str(v));
    }
    if let Some(v) = jget_opt(desc, "x") {
        f.x = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "y") {
        f.y = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "z") {
        f.z = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "facing") {
        f.facing = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "vx") {
        f.vx = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "vy") {
        f.vy = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "vz") {
        f.vz = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "mf") {
        f.mf = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "sf") {
        f.sf = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "rageT") {
        f.rage_t = as_num(v);
    }
    if let Some(v) = jget_opt(desc, "disarmed") {
        f.disarmed = as_bool(v);
    }
    if let Some(v) = jget_opt(desc, "move") {
        f.move_ = match v {
            J::Null => None,
            J::Obj(_) => Some(build_move(v)),
            other => panic!("move descriptor must be object or null, got {other:?}"),
        };
    }
}

fn load_vectors(name: &str) -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

const SEED: u32 = 12345; // the probe's build() seed (P7a funcs read no rng).

fn build(p1: &str, p2: &str) -> Match {
    let mut hooks = NoopMatchHooks;
    Match::new(&mut hooks, MatchOpts::new(p1, p2, SEED))
}

// ------------------------------------------------------------------- the gate

#[test]
fn face_each_other_matches_oracle() {
    let vectors = load_vectors("p7a-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        if as_str(jget(v, "func")) != "face" {
            continue;
        }
        n += 1;
        let id = as_str(jget(v, "id"));
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let mut m = build(&p1, &p2);
        setup_fighter(&mut m.f[0], jget(v, "f0"));
        setup_fighter(&mut m.f[1], jget(v, "f1"));
        m.face_each_other();
        let out = jget(v, "out");
        check_num(id, "facing0", as_num(jget(out, "facing0")), m.f[0].facing);
        check_num(id, "facing1", as_num(jget(out, "facing1")), m.f[1].facing);
    }
    assert_eq!(n, 7, "face vector count");
}

#[test]
fn push_apart_matches_oracle() {
    let vectors = load_vectors("p7a-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        if as_str(jget(v, "func")) != "push" {
            continue;
        }
        n += 1;
        let id = as_str(jget(v, "id"));
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let mut m = build(&p1, &p2);
        setup_fighter(&mut m.f[0], jget(v, "f0"));
        setup_fighter(&mut m.f[1], jget(v, "f1"));
        m.push_apart();
        let out = jget(v, "out");
        check_num(id, "x0", as_num(jget(out, "x0")), m.f[0].x);
        check_num(id, "x1", as_num(jget(out, "x1")), m.f[1].x);
    }
    assert_eq!(n, 10, "push vector count");
}

#[test]
fn damage_of_matches_oracle() {
    let vectors = load_vectors("p7a-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        if as_str(jget(v, "func")) != "damage" {
            continue;
        }
        n += 1;
        let id = as_str(jget(v, "id"));
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let att_side = as_num(jget(v, "attSide")) as usize;
        let mut m = build(&p1, &p2);
        setup_fighter(&mut m.f[0], jget(v, "f0"));
        setup_fighter(&mut m.f[1], jget(v, "f1"));
        let mv = build_move(jget(v, "move"));
        let dmg = m.damage_of(&m.f[att_side], &m.f[1 - att_side], &mv);
        check_num(id, "dmg", as_num(jget(jget(v, "out"), "dmg")), dmg);
    }
    assert_eq!(n, 10, "damage vector count");
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("p7a-vectors.jsonl");
    assert_eq!(vectors.len(), 27, "total P7a vector count (7 face + 10 push + 10 damage)");
    let faces = vectors.iter().filter(|v| as_str(jget(v, "func")) == "face").count();
    let pushes = vectors.iter().filter(|v| as_str(jget(v, "func")) == "push").count();
    let damages = vectors.iter().filter(|v| as_str(jget(v, "func")) == "damage").count();
    assert_eq!((faces, pushes, damages), (7, 10, 10), "per-function vector split");
    // Every id is unique — a duplicate would silently double-count a scenario.
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
}