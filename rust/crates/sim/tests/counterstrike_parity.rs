//! counterstrike_parity.rs — U1-P7 gate: Match::counter_strike (game.js:454-471).
//!
//! Oracle: `node rust/tools/probe_counterstrike.mjs` imports the REAL js/game.js
//! Match + js/roster.js over the record-sim ctx stub surface, constructs a
//! match, plants the counter-attacker (def) with natsuko's razor counter move +
//! the countered fighter (att), calls counterStrike(def, att) once and records
//! the post-call state of both fighters + the Match + the ordered hook call
//! stream (calls cleared after construction so the stream belongs to
//! counterStrike/ko alone).
//!
//! counterStrike(def, att): def is the COUNTER-ATTACKER, att the one read.
//! def is repositioned past att (att.x - att.facing*0.2, clamped to the stage,
//! +att.facing*0.9), turned to face att (o.x > f.x read after f.x = nx), and its
//! move is rebuilt (counter null, total 22, startup 2, active 4, recovery 16,
//! dmg 0; frames render-only). att takes counterDmg * def.dmgMul() / att.defense.
//! A lethal counter ends the round via ko(def, att, m) — SWAPPED roles (def
//! wins). Otherwise att is knocked down (vy 5/60) and a 'hit' event fires with
//! attacker=def.def.id / defender=att.def.id / counter:true. popup uses
//! m.def.name ("Razor's Edge"). wearDamage + fx.* are render-only — dropped.
//! counterStrike draws NO rng.
//!
//! The gate rebuilds each scenario with the Rust port (matchsim.rs) and
//! compares, numbers by to_bits():
//!   - reposition + wall clamp + facing outcome.
//!   - the move rebuild (name/special/super preserved; total/startup/active/
//!     recovery/dmg/counter overwritten).
//!   - att damage + knockdown (vy 5/60) OR the lethal ko path (vy 6/60,
//!     hitstop 26, shakeT 16, shakeMag 0.192, swapped-role ko stream).
//!   - the hit emit's exact key set/order (attacker, defender, dmg, move, counter).
//!   - the raging 1.3x dmgMul discriminator (dmg 151 vs 116).
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::data;
use rokugan_sim::fighter::Move;
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};
use rokugan_sim::model::Special;

// ---------------------------------------------------------------- JSON reader
// Copied from teleport_parity.rs (P9 gate). The counterstrike vectors carry the
// calls array-of-arrays (emit payloads are objects), so Obj + Arr + scalars all
// appear.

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

/// Deep equality for recorded hook calls. Numbers compare by to_bits(); strings
/// byte-for-byte; object keys are order-sensitive (the emit payload key order
/// is part of the contract — jcmp zips in order).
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

/// Records every MatchHooks call as the same normalized tuple arrays the probe
/// pushes, so the gate compares the streams element-for-element. counterStrike
/// reaches popup/sfx/flash/emit; the lethal path reaches ko's announce/sfx/duck/
/// flash/voice/emit. The Hit arm serializes the optional move/super/counter keys
/// in JS insertion order (attacker, defender, dmg, move, super, counter), omitting
/// the None ones — matching each emit site's exact key set.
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
                self.calls.push(J::Arr(vec![J::Str("emit".into()), J::Str(kind.into()), J::Num(round)]));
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

// ------------------------------------------------------------------- scenario

/// natsuko's razor counter special, referenced by id from the static roster —
/// the same record the probe's counterMove() attaches as the move's `def`
/// (counterStrike reads m.def.name for the popup). 'static because ROSTER is.
fn razor() -> &'static Special {
    data::ROSTER
        .iter()
        .find(|f| f.id == "natsuko")
        .and_then(|f| f.specials.iter().find(|s| s.id == "razor"))
        .expect("natsuko.razor must exist in the roster")
}

/// Rebuild the probe's counterMove(): Move::blank("razor") with the four fields
/// counterStrike reads/observes set (def=razor for the popup name, special=true,
/// counterDmg=110, counterAnim="spin"). super_move stays at blank's false. The
/// rebuild inside counter_strike overwrites total/startup/active/recovery/dmg/
/// counter, so their pre-values here are irrelevant.
fn build_counter_move() -> Move {
    let mut mv = Move::blank("razor");
    mv.def = Some(razor());
    mv.special = true;
    mv.counter_dmg = Some(110.0);
    mv.counter_anim = Some("spin");
    mv
}

fn load_vectors(name: &str) -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

// ------------------------------------------------------------------- the gate

#[test]
fn counterstrike_matches_oracle() {
    let vectors = load_vectors("counterstrike-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        n += 1;
        let id = as_str(jget(v, "id")).to_string();
        let ctx = id.as_str();
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let seed = as_num(jget(v, "seed")) as u32;
        let def_idx = as_num(jget(v, "defIdx")) as usize;
        let att_idx = as_num(jget(v, "attIdx")) as usize;
        let setup = jget(v, "setup");
        let ax = as_num(jget(setup, "ax"));
        let az = as_num(jget(setup, "az"));
        let afacing = as_num(jget(setup, "afacing"));
        let ahp = as_num(jget(setup, "ahp"));
        let dx = as_num(jget(setup, "dx"));
        let dz = as_num(jget(setup, "dz"));
        let dfacing = as_num(jget(setup, "dfacing"));
        let draging = as_bool(jget(setup, "draging"));

        let mut hooks = RecHooks::default();
        let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, seed));
        // plant the countered fighter (att) — scoped so the borrow ends.
        {
            let att = &mut m.f[att_idx];
            att.x = ax;
            att.z = az;
            att.facing = afacing;
            att.hp = ahp;
        }
        // plant the counter-attacker (def): mid a razor counter, countering armed.
        {
            let def = &mut m.f[def_idx];
            def.x = dx;
            def.z = dz;
            def.facing = dfacing;
            def.move_ = Some(build_counter_move());
            def.countering = true;
            if draging {
                def.rage_t = 600.0;
                def.rage = 100.0;
            }
        }
        // The constructor's traffic is not part of the counterStrike stream.
        hooks.calls.clear();
        assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{ctx}: rng before counter_strike");

        m.counter_strike(def_idx, att_idx, &mut hooks);

        // --- post-call state.
        let post = jget(v, "post");
        let def = &m.f[def_idx];
        let att = &m.f[att_idx];
        check_num(ctx, "defX", as_num(jget(post, "defX")), def.x);
        check_num(ctx, "defZ", as_num(jget(post, "defZ")), def.z);
        check_num(ctx, "defFacing", as_num(jget(post, "defFacing")), def.facing);
        check_bool(ctx, "defCountering", as_bool(jget(post, "defCountering")), def.countering);
        check_num(ctx, "defMf", as_num(jget(post, "defMf")), def.mf);
        // the rebuilt move.
        let dm = def.move_.as_ref().expect("def.move_ rebuilt by counter_strike");
        check_str(ctx, "defMoveName", as_str(jget(post, "defMoveName")), dm.name);
        check_bool(ctx, "defMoveSpecial", as_bool(jget(post, "defMoveSpecial")), dm.special);
        check_bool(ctx, "defMoveSuper", as_bool(jget(post, "defMoveSuper")), dm.super_move);
        check_num(ctx, "defMoveTotal", as_num(jget(post, "defMoveTotal")), dm.total);
        check_num(ctx, "defMoveStartup", as_num(jget(post, "defMoveStartup")), dm.startup);
        check_num(ctx, "defMoveActive", as_num(jget(post, "defMoveActive")), dm.active);
        check_num(ctx, "defMoveRecovery", as_num(jget(post, "defMoveRecovery")), dm.recovery);
        check_num(ctx, "defMoveDmg", as_num(jget(post, "defMoveDmg")), dm.dmg);
        check_bool(ctx, "defMoveCounterNull", as_bool(jget(post, "defMoveCounterNull")), dm.counter.is_none());
        // att.
        check_num(ctx, "attHp", as_num(jget(post, "attHp")), att.hp);
        check_num(ctx, "attFlash", as_num(jget(post, "attFlash")), att.flash);
        match jget(post, "attMove") {
            J::Null => assert!(att.move_.is_none(), "{ctx}: att.move should be null"),
            other => check_str(ctx, "attMove", as_str(other), att.move_.as_ref().map_or("", |mv| mv.name)),
        }
        check_str(ctx, "attState", as_str(jget(post, "attState")), att.state.as_str());
        check_num(ctx, "attSf", as_num(jget(post, "attSf")), att.sf);
        check_num(ctx, "attVy", as_num(jget(post, "attVy")), att.vy);
        check_num(ctx, "attVx", as_num(jget(post, "attVx")), att.vx);
        // Match.
        check_num(ctx, "hitstop", as_num(jget(post, "hitstop")), m.hitstop);
        check_num(ctx, "shakeT", as_num(jget(post, "shakeT")), m.shake_t);
        check_num(ctx, "shakeMag", as_num(jget(post, "shakeMag")), m.shake_mag);
        // --- stream safety: counterStrike draws no rng.
        assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{ctx}: rng after counter_strike");

        // --- the hook call stream.
        let expected = jget(v, "calls");
        assert!(
            jcmp(expected, &J::Arr(hooks.calls.clone())),
            "{ctx}: calls mismatch\n  expected {expected:?}\n  got      {:?}",
            hooks.calls
        );
    }
    assert_eq!(n, 5, "counterstrike vector count");
}

#[test]
fn counterstrike_coverage() {
    let vectors = load_vectors("counterstrike-vectors.jsonl");
    assert_eq!(vectors.len(), 5, "total counterstrike vector count");

    for v in vectors.iter() {
        let ctx = as_str(jget(v, "id"));
        let post = jget(v, "post");
        // counterStrike draws no rng.
        assert_eq!(as_num(jget(v, "rngBefore")), as_num(jget(v, "rngAfter")), "{ctx}: rng invariant");
        // The move rebuild is identical in every scenario (counter cleared, the
        // five fixed timings, name/special/super preserved from the razor move).
        check_str(ctx, "defMoveName", "razor", as_str(jget(post, "defMoveName")));
        check_bool(ctx, "defMoveSpecial", true, as_bool(jget(post, "defMoveSpecial")));
        check_bool(ctx, "defMoveSuper", false, as_bool(jget(post, "defMoveSuper")));
        check_num(ctx, "defMoveTotal", 22.0, as_num(jget(post, "defMoveTotal")));
        check_num(ctx, "defMoveStartup", 2.0, as_num(jget(post, "defMoveStartup")));
        check_num(ctx, "defMoveActive", 4.0, as_num(jget(post, "defMoveActive")));
        check_num(ctx, "defMoveRecovery", 16.0, as_num(jget(post, "defMoveRecovery")));
        check_num(ctx, "defMoveDmg", 0.0, as_num(jget(post, "defMoveDmg")));
        check_bool(ctx, "defMoveCounterNull", true, as_bool(jget(post, "defMoveCounterNull")));
        // countering is always cleared, mf always 3, att always flash 6 + knocked down.
        check_bool(ctx, "defCountering", false, as_bool(jget(post, "defCountering")));
        check_num(ctx, "defMf", 3.0, as_num(jget(post, "defMf")));
        check_num(ctx, "attFlash", 6.0, as_num(jget(post, "attFlash")));
        check_str(ctx, "attState", "knockdown", as_str(jget(post, "attState")));
        assert!(matches!(jget(post, "attMove"), J::Null), "{ctx}: att.move null");
    }

    let by_id = |want: &str| vectors.iter().find(|v| as_str(jget(v, "id")) == want).expect("vector present");

    // normal: att faces left (-1) -> def.x = (2.0 - (-1.0*0.2)) + (-1.0*0.9),
    // clamped (no-op), facing +1, non-lethal knockdown (vy 5/60), hitstop 18,
    // shakeT 8, shakeMag 0.096, hit emit dmg 116. NOTE: the two-step f64 result
    // is 1.3000000000000003, NOT the decimal 1.3 — the expression reproduces the
    // port's exact operation order so the to_bits() comparison is exact.
    let n = by_id("counterstrike.normal");
    let p = jget(n, "post");
    check_num("normal", "defX", (2.0 - (-1.0 * 0.2)) + (-1.0 * 0.9), as_num(jget(p, "defX")));
    check_num("normal", "defFacing", 1.0, as_num(jget(p, "defFacing")));
    check_num("normal", "attVy", 5.0 / 60.0, as_num(jget(p, "attVy")));
    check_num("normal", "attVx", 1.0 * 3.0 / 60.0, as_num(jget(p, "attVx")));
    check_num("normal", "hitstop", 18.0, as_num(jget(p, "hitstop")));
    check_num("normal", "shakeT", 8.0, as_num(jget(p, "shakeT")));
    check_num("normal", "shakeMag", 0.096, as_num(jget(p, "shakeMag")));
    assert!(as_num(jget(p, "attHp")) > 0.0, "normal: rensei survives");
    // the hit emit: attacker=def, defender=att, dmg=round(115.79)=116, move, counter.
    let hit = &as_arr(jget(n, "calls"))[3];
    check_str("normal", "hit kind", "hit", as_str(&as_arr(hit)[1]));
    // calls[3] is ["emit","hit",{...}] — the payload object sits at index 2,
    // keys in JS insertion order: attacker, defender, dmg, move, counter.
    let obj = match as_arr(hit).get(2) {
        Some(J::Obj(o)) => o,
        other => panic!("expected hit payload object, got {other:?}"),
    };
    check_str("normal", "hit attacker", "natsuko", as_str(&obj[0].1));
    check_str("normal", "hit defender", "rensei", as_str(&obj[1].1));
    check_num("normal", "hit dmg", 116.0, as_num(&obj[2].1));
    check_str("normal", "hit move key", "move", &obj[3].0);
    check_str("normal", "hit move val", "razor", as_str(&obj[3].1));
    check_str("normal", "hit counter key", "counter", &obj[4].0);
    check_bool("normal", "hit counter val", true, as_bool(&obj[4].1));

    // facing-left: att faces right (+1) -> def.x = 2.7, facing -1, attVx -0.05.
    let fl = by_id("counterstrike.facing-left");
    let p = jget(fl, "post");
    check_num("facing-left", "defX", 2.7, as_num(jget(p, "defX")));
    check_num("facing-left", "defFacing", -1.0, as_num(jget(p, "defFacing")));
    check_num("facing-left", "attVx", -1.0 * 3.0 / 60.0, as_num(jget(p, "attVx")));

    // clamp: raw def.x 6.7 > STAGE_HALF -> clamped to 6.2.
    let cl = by_id("counterstrike.clamp");
    check_num("clamp", "defX", 6.2, as_num(jget(jget(cl, "post"), "defX")));

    // lethal: att hp 50 -> 0; ko path (vy 6/60, hitstop 26, shakeT 16, shakeMag
    // 0.192) and the swapped-role ko stream (winner natsuko, loser rensei).
    let lt = by_id("counterstrike.lethal");
    let p = jget(lt, "post");
    check_num("lethal", "attHp", 0.0, as_num(jget(p, "attHp")));
    check_num("lethal", "attVy", 6.0 / 60.0, as_num(jget(p, "attVy")));
    check_num("lethal", "hitstop", 26.0, as_num(jget(p, "hitstop")));
    check_num("lethal", "shakeT", 16.0, as_num(jget(p, "shakeT")));
    check_num("lethal", "shakeMag", 0.192, as_num(jget(p, "shakeMag")));
    // the stream ends with the ko emit (swapped roles) — 9 calls total.
    let calls = as_arr(jget(lt, "calls"));
    assert_eq!(calls.len(), 9, "lethal: counterStrike(3) + ko(6) calls");
    let ko_emit = as_arr(&calls[8]);
    check_str("lethal", "last call", "emit", as_str(&ko_emit[0]));
    check_str("lethal", "ko kind", "ko", as_str(&ko_emit[1]));
    let ko_obj = match &ko_emit[2] {
        J::Obj(o) => o,
        other => panic!("expected ko payload, got {other:?}"),
    };
    check_str("lethal", "ko winner", "natsuko", as_str(&ko_obj[0].1));
    check_str("lethal", "ko loser", "rensei", as_str(&ko_obj[1].1));
    check_bool("lethal", "ko super", false, as_bool(&ko_obj[2].1));

    // raging: dmgMul 1.3 -> dmg round(150.53)=151 (> normal's 116).
    let rg = by_id("counterstrike.raging");
    let p = jget(rg, "post");
    check_num("raging", "attHp", 950.0 - 110.0 * 1.3 / 0.95, as_num(jget(p, "attHp")));
    let hit = &as_arr(jget(rg, "calls"))[3];
    let obj = match as_arr(hit).get(2) {
        Some(J::Obj(o)) => o,
        other => panic!("expected hit payload object, got {other:?}"),
    };
    check_num("raging", "hit dmg", 151.0, as_num(&obj[2].1));

    // Exactly one facing -1 (facing-left) and one clamp (defX 6.2); the other
    // three land facing +1.
    let fneg = vectors.iter().filter(|v| as_num(jget(jget(v, "post"), "defFacing")) == -1.0).count();
    assert_eq!(fneg, 2, "facing -1 count (facing-left + clamp)");
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("counterstrike-vectors.jsonl");
    assert_eq!(vectors.len(), 5, "total counterstrike vector count");
    // Every id is unique — a duplicate would silently double-count a scenario.
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
}