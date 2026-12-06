//! shout_parity.rs — U1-P8 gate: Match.shout (game.js:637-647).
//!
//! Oracle: `node rust/tools/probe_shout.mjs` imports the REAL js/game.js Match +
//! js/roster.js over the record-sim ctx stub surface, builds a match, overrides
//! the two fighters' sim fields, calls Match.shout(attacker, sp), and records
//! the victim's post-state + every hud.popup call. shout emits no audio; the
//! fx.ring particle is render-only and is NOT recorded. Four real roster shout
//! specials (interrogate / soulroar / wordspeace / soulsroar) plus synthetic sp
//! configs drive 18 scenarios covering every branch:
//!   - the phase 'ko' early return;
//!   - the range / invuln / ko guard;
//!   - sp.dmg truthiness (incl. wordspeace's dmg 0) and the Math.max(1, …) floor;
//!   - sp.debuff.atkdown -> the atkdown buff;
//!   - sp.push (both facing signs);
//!   - the stun block: taunt / grounded-unarmored / armor-blocked / airborne /
//!     no-stun, including the move=null + sf=0 clears (planted on a live move);
//!   - sp.text -> the popup (victim's side, and the 0xffffff color default);
//!   - the attacker on side 1 (o_idx = 1 - att_idx).
//!
//! Regenerate after ANY change to js/game.js, js/roster.js or js/fighter.js.

use rokugan_sim::fighter::{Buff, BuffKind, Fighter, Move, State};
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};
use rokugan_sim::model::{Debuff, EMPTY_SPECIAL, Special};

// ---------------------------------------------------------------- JSON reader
// Copied from p7a_parity.rs with J::Arr added back — the shout vectors carry the
// popups array-of-arrays, which the P7a reader (no arrays) does not model.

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

// ------------------------------------------------------------- recording hook

/// shout emits exactly one kind of MatchHooks traffic — hud.popup (via
/// popup()). This sink records those and no-ops the rest (the constructor's
/// victoryOff/stamp/sfx/voice/emit are irrelevant to the comparison).
struct RecHooks {
    popups: Vec<(i32, String, u32)>,
}
impl RecHooks {
    fn new() -> RecHooks {
        RecHooks { popups: Vec::new() }
    }
}
impl MatchHooks for RecHooks {
    fn voice(&mut self, _id: &str, _line: &str, _side: i32, _chance: f64, _index: Option<f64>) -> Option<f64> {
        None
    }
    fn sfx(&mut self, _name: &str) {}
    fn stamp(&mut self, _big: &str, _small: &str) {}
    fn victory_off(&mut self) {}
    fn emit(&mut self, _payload: EmitPayload) {}
    fn popup(&mut self, side: i32, text: &str, color: u32) {
        self.popups.push((side, text.to_string(), color));
    }
    fn announce(&mut self, _text: &str, _kind: &str) {}
    fn flash(&mut self, _amount: f64) {}
    fn duck(&mut self, _level: f64, _sec: f64) {}
    fn cut_in(&mut self, _fighter_id: &str, _move_name: &str) {}
    fn victory(&mut self, _fighter_id: &str, _quote: Option<&str>, _perfect: bool) {}
    fn wipe(&mut self) {}
}

// ------------------------------------------------------------- sp construction

/// An optional numeric field: absent or JSON null both mean None.
fn num_field(desc: &J, k: &str) -> Option<f64> {
    match jget_opt(desc, k) {
        None | Some(J::Null) => None,
        Some(v) => Some(as_num(v)),
    }
}
fn u32_field(desc: &J, k: &str) -> Option<u32> {
    num_field(desc, k).map(|n| n as u32)
}
/// An optional string field, leaked to &'static str (the Special.text type).
/// Tests may leak; the gate runs once per `cargo test`.
fn str_field(desc: &J, k: &str) -> Option<&'static str> {
    match jget_opt(desc, k) {
        None | Some(J::Null) => None,
        Some(J::Str(s)) => Some(Box::leak(s.clone().into_boxed_str())),
        Some(other) => panic!("expected string for {k}, got {other:?}"),
    }
}

/// Rebuild the Special shout reads from the probe's uniform sp config. Only the
/// six fields shout consults are set; everything else stays at EMPTY_SPECIAL's
/// inert default (shout never reads id/name/type/timing).
fn build_special(desc: &J) -> Special {
    let debuff_atkdown = num_field(desc, "debuff_atkdown");
    Special {
        dmg: num_field(desc, "dmg"),
        range: num_field(desc, "range"),
        stun: num_field(desc, "stun"),
        push: num_field(desc, "push"),
        text: str_field(desc, "text"),
        color: u32_field(desc, "color"),
        debuff: debuff_atkdown.map(|a| Debuff { atkdown: Some(a) }),
        ..EMPTY_SPECIAL
    }
}

// ------------------------------------------------------------- scenario setup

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

/// Apply a fighter descriptor — mirrors the probe's setup() exactly. shout's
/// scenarios additionally plant hp (floor test), invuln (guard) and armor
/// (stun-block); `move` carries a stub object so the stun branch's move-clear
/// is observable rather than trivially null.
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
    if let Some(v) = jget_opt(desc, "hp") {
        f.hp = as_num(v);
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
    if let Some(v) = jget_opt(desc, "invuln") {
        f.set_invuln(as_num(v));
    }
    if let Some(v) = jget_opt(desc, "armor") {
        if as_bool(v) {
            f.set_buff(BuffKind::Armor, Buff { t: 5.0, mag: 1.0 });
        }
    }
}

fn load_vectors(name: &str) -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

const SEED: u32 = 12345; // the probe's build() seed (shout reads no rng).

// ------------------------------------------------------------------- the gate

#[test]
fn shout_matches_oracle() {
    let vectors = load_vectors("shout-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        n += 1;
        let id = as_str(jget(v, "id"));
        let p1 = as_str(jget(v, "p1"));
        let p2 = as_str(jget(v, "p2"));
        let att_side = as_num(jget(v, "attSide")) as usize;
        let phase = as_str(jget(v, "phase"));
        let sp = build_special(jget(v, "sp"));
        let mut hooks = RecHooks::new();
        let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, SEED));
        setup_fighter(&mut m.f[0], jget(v, "f0"));
        setup_fighter(&mut m.f[1], jget(v, "f1"));
        m.phase = match phase {
            "ko" => "ko",
            "fight" => "fight",
            "intro" => "intro",
            other => panic!("{id}: unknown phase {other}"),
        };
        m.shout(att_side, &sp, &mut hooks);

        let o = &m.f[1 - att_side];
        let out = jget(v, "out");
        check_num(id, "hp", as_num(jget(out, "hp")), o.hp);
        check_num(id, "flash", as_num(jget(out, "flash")), o.flash);
        check_num(id, "vx", as_num(jget(out, "vx")), o.vx);
        assert_eq!(as_str(jget(out, "state")), o.state.as_str(), "{id}: state");
        check_num(id, "stun", as_num(jget(out, "stun")), o.stun);
        check_num(id, "sf", as_num(jget(out, "sf")), o.sf);
        assert_eq!(as_bool(jget(out, "moveNull")), o.move_.is_none(), "{id}: moveNull");

        // atkdown buff: expected {t, mag} or absent.
        let exp_atk: Option<(f64, f64)> = match jget_opt(out, "atkdown") {
            None | Some(J::Null) => None,
            Some(obj) => Some((as_num(jget(obj, "t")), as_num(jget(obj, "mag")))),
        };
        let got_atk: Option<(f64, f64)> = o.buff(BuffKind::Atkdown).map(|b| (b.t, b.mag));
        match (exp_atk, got_atk) {
            (None, None) => {}
            (Some((et, em)), Some((gt, gm))) => {
                check_num(id, "atkdown.t", et, gt);
                check_num(id, "atkdown.mag", em, gm);
            }
            (e, g) => panic!("{id}: atkdown mismatch: expected {e:?}, got {g:?}"),
        }

        // popups: ordered [side, text, color] triples.
        let exp_popups: Vec<(i32, String, u32)> = match jget(out, "popups") {
            J::Arr(arr) => arr
                .iter()
                .map(|p| match p {
                    J::Arr(a) => (as_num(&a[0]) as i32, as_str(&a[1]).to_string(), as_num(&a[2]) as u32),
                    other => panic!("{id}: popup entry not an array: {other:?}"),
                })
                .collect(),
            other => panic!("{id}: popups not an array: {other:?}"),
        };
        assert_eq!(exp_popups.len(), hooks.popups.len(), "{id}: popup count");
        for (i, (e, g)) in exp_popups.iter().zip(hooks.popups.iter()).enumerate() {
            assert_eq!(e.0, g.0, "{id}: popup[{i}].side");
            assert_eq!(e.1, g.1, "{id}: popup[{i}].text");
            assert_eq!(e.2, g.2, "{id}: popup[{i}].color");
        }
    }
    assert_eq!(n, 18, "shout vector count");
}

#[test]
fn all_vectors_consumed_and_branches_covered() {
    let vectors = load_vectors("shout-vectors.jsonl");
    assert_eq!(vectors.len(), 18, "total shout vector count");
    assert!(
        vectors.iter().all(|v| as_str(jget(v, "func")) == "shout"),
        "all vectors are shout"
    );
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");

    // Branch-coverage invariants: each observable must appear in BOTH states so a
    // silently-dropped scenario (or a port that stops flipping a field) fails.
    let phase_ko = vectors.iter().filter(|v| as_str(jget(v, "phase")) == "ko").count();
    let move_null: Vec<bool> = vectors.iter().map(|v| as_bool(jget(jget(v, "out"), "moveNull"))).collect();
    let stunned = vectors
        .iter()
        .filter(|v| as_str(jget(jget(v, "out"), "state")) == "stunned")
        .count();
    let atkdown_present = vectors
        .iter()
        .filter(|v| matches!(jget_opt(jget(v, "out"), "atkdown"), Some(J::Obj(_))))
        .count();
    let popup_nonempty = vectors
        .iter()
        .filter(|v| match jget(jget(v, "out"), "popups") {
            J::Arr(a) => !a.is_empty(),
            _ => false,
        })
        .count();
    let hp_floor = vectors
        .iter()
        .filter(|v| as_num(jget(jget(v, "out"), "hp")) == 1.0)
        .count();

    assert!(phase_ko >= 1, "a phase='ko' early-return scenario");
    assert!(
        move_null.contains(&true) && move_null.contains(&false),
        "moveNull observed both ways (stun clears a planted move; no-stun keeps it)"
    );
    assert!(stunned >= 1, "at least one stunned victim");
    assert!(atkdown_present >= 1, "at least one atkdown debuff applied");
    assert!(popup_nonempty >= 1, "at least one popup fired");
    assert!(hp_floor >= 1, "the Math.max(1, …) hp floor is exercised");
}