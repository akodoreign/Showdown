//! train_parity.rs — U1-P10e gate: the training-dojo mechanics —
//! trainInput (game.js:161-169, the P1 input-history tokens) and
//! trainFrames (:171-180, the frame-data panel's advantage/combo
//! bookkeeping), plus their hit() wiring at :368 (block branch) and :431
//! (damage branch), both `!proj` guarded.
//!
//! Oracle: `node rust/tools/probe_train.mjs` imports the REAL js/game.js
//! Match + js/roster.js over the record-sim ctx stub surface, constructs a
//! match with the training opt (false | true | 'rage' — game.js:249 → :37),
//! seeds both fighters (probe BASE + per-scenario setup: position/state/
//! mf/stun/hp/intent) AND the train record (info/combo/comboDmg/comboEnded/
//! t/last/hist — lastMove is NOT seedable: object identity, P6e), runs an op
//! list (train-input / train-frames / hit / spawn / seed / seed-match /
//! seed-train) and records trainSnap (10 keys, probe_train.mjs), hitSnap
//! (27 keys), matchSnap (17 keys) and the ordered hook stream. Calls are
//! cleared after seeding so the stream belongs to the ops alone; rngBefore
//! IS kept (the constructor's speakIntro draw). All 28 vectors are
//! rng-pure (1→1): trainInput/trainFrames never draw and the wired hits
//! here never reach an rng branch. The vectors were re-derived line-by-line
//! by an independent Python script (verify_train.py) BEFORE this gate was
//! written — all 28 bit-exact (EXIT 0).
//!
//! Scope (what is NOT here, by design):
//!   - The inline step() training blocks — :81 (the trainInput call site +
//!     dummy override), :110 (clock guard), :119 (regen + rage burn),
//!     :150-157 (info tracking / lastMove identity) — are step()'s body;
//!     they land with P6e. This gate drives the directly-callable methods,
//!     exactly like hit_parity.rs drives hit().
//!   - dummyIntent (game.js:196+) is the training-dummy AI — b7. The dummy
//!     record fields (dummy/dummyT/boxes, :37) are snapshotted at their
//!     constructor defaults on every vector to pin the record shape.
//!   - trainFrames' adv reads the POST-reaction stun on the wired path:
//!     :368 runs after blockstun+bs (:360), :431 after the hitstun+hs /
//!     knockdown machine (:423-427) — pinned by tf.wired-block (bs 12 -
//!     left 15 = -3) and tf.wired-hit (hs 16 - left 15 = +1). The ko
//!     (:418) and armored (:419) early returns happen BEFORE :431 — those
//!     hits never feed the panel (tf.wired-ko-noop).
//!   - Math.round semantics: info.dmg is js_round(dmg) (halves UP —
//!     tf.onhit-continue pins round(2.5) = 3) while comboDmg accumulates
//!     the RAW dmg (tf.onhit-reset pins 12.4 raw vs 12 rounded;
//!     tf.wired-hit pins the raw damageOf 60/0.95 vs rounded 63).
//!   - The `!proj` guard (:368/:431): tf.wired-proj-noop lands a powder
//!     hit with the panel untouched.
//!
//! The gate replays each vector's ops against the Rust port and compares
//! key-order-sensitively with to_bits() numbers (check_val): both
//! fighters' hitSnap, the matchSnap, the trainSnap and the exact call
//! stream — every field, every key order, every payload. rngBefore/
//! rngAfter asserted on both sides. Coverage pins the discriminators per
//! branch: the token grammar (arrows/taunt/beats-btn/evade depth sign/
//! dir ?? 5), the push-vs-tick rule (`tok !== last || btn`), the 16-cap,
//! the null-intent t++-before-guard, the four trainFrames no-op guards
//! (no-train/side-2/no-info/no-move), left clamping, the 'KD' string path,
//! the combo reset disjunction (`!wasHurt || comboEnded`), raw-vs-rounded
//! dmg, and the three no-feed hit paths (proj / ko / side-2 attacker).
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::data;
use rokugan_sim::fighter::{Buff, BuffKind, Fighter, Intent, Move, State};
use rokugan_sim::matchsim::{
    Adv, EmitPayload, Grasp, HistEntry, Match, MatchHooks, MatchOpts, Projectile, TrainInfo,
    TrainIntent, Training,
};
use rokugan_sim::model::{Effect, Special};

// ---------------------------------------------------------------- JSON reader
// Copied from projectile_parity.rs (P9b gate). The hit vectors exercise
// every variant: setup/post objects, ops + calls + projectiles + drops +
// buffs arrays, booleans, strings (ids, states, move names, popup texts incl.
// the CJK-free 'Venom!'), numbers and null (move null, koWinner/koLoser/grasp
// null, voice index null).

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

fn check_str(ctx: &str, field: &str, expected: &str, actual: &str) {
    assert_eq!(expected, actual, "{ctx}: {field}");
}

fn check_bool(ctx: &str, field: &str, expected: bool, actual: bool) {
    assert_eq!(expected, actual, "{ctx}: {field}");
}

/// Recursive, field-level comparison: numbers by to_bits(), strings
/// byte-for-byte, objects/arrays key- and element-ORDER sensitive (the
/// snapshots' field order and the emit payload key order are part of the
/// recorded contract). Panics name the exact path and both bits.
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
/// probe pushes (probe_hit.mjs:95-140), so the gate compares the streams
/// element-for-element. hit reaches voice/sfx/emit/popup/flash directly and
/// announce/duck via ko(); the trait demands every arm, and a stray emit
/// anywhere would fail the stream comparison loudly instead of silently.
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
                // The four JS call sites carry different key sets (game.js:419
                // armored {attacker,defender,dmg}; :438 normal adds {move,
                // super}; :470 counterStrike adds {move,counter}; :635
                // tryGrab adds {move} — the P8 try_grasp emit carries exactly
                // that set). Optional fields are
                // appended only when Some, reproducing each site's exact key
                // set AND order — check_val is order-sensitive.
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

/// The special lookup the probe's findSpecial does against js/roster.js —
/// mirrored against data.rs (roster equality is pinned by the 14
/// data_parity tests). Specials first, then the super.
fn find_special(fighter_id: &str, sp_id: &str) -> &'static Special {
    let def = data::fighter_def(fighter_id);
    if let Some(sp) = def.specials.iter().find(|s| s.id == sp_id) {
        return sp;
    }
    if def.super_move.id == sp_id {
        return &def.super_move;
    }
    panic!("special {sp_id} not found on {fighter_id}");
}

// ------------------------------------------------------- static string maps
// Move.name / Move.guard / counter_anim / effect text are &'static str in
// Rust (the E0597 lesson from grasp_parity.rs:546 — JSONL strings are owned,
// so every literal the vectors can contain gets an explicit arm).

fn static_name(s: &str) -> &'static str {
    match s {
        "probeHit" => "probeHit",
        "probeGrab" => "probeGrab",
        "Razor's Edge" => "Razor's Edge",
        "defArmor" => "defArmor",
        "defStartup" => "defStartup",
        // P10e (probe_train.mjs): the synthetic trainFrames move, the
        // seeded panel info name, and the intent btn tokens the token
        // grammar carries (game.js:165 `' ' + it.btn`).
        "tfMove" => "tfMove",
        "probeInfo" => "probeInfo",
        "A" => "A",
        "C" => "C",
        other => panic!("unknown move name in vector: {other}"),
    }
}

fn static_guard(s: &str) -> &'static str {
    match s {
        "mid" => "mid",
        "low" => "low",
        "high" => "high",
        "throw" => "throw",
        other => panic!("unknown guard in vector: {other}"),
    }
}

fn static_anim(s: &str) -> &'static str {
    match s {
        "spin" => "spin",
        other => panic!("unknown counterAnim in vector: {other}"),
    }
}

fn static_text(s: &str) -> &'static str {
    match s {
        "Venom!" => "Venom!",
        other => panic!("unknown effect text in vector: {other}"),
    }
}

fn phase_static(s: &str) -> &'static str {
    match s {
        "intro" => "intro",
        "fight" => "fight",
        "ko" => "ko",
        other => panic!("unknown phase in vector: {other}"),
    }
}

/// JS state strings (record-sim schema) -> Rust State. 'graspHold' is the one
/// camelCase string in the schema (fighter.js state names).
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

// ------------------------------------------------------------- move seeding

fn effect_from_json(j: &J) -> Effect {
    Effect {
        poison: jget_opt(j, "poison").map(as_num),
        blind: jget_opt(j, "blind").map(as_num),
        stun: jget_opt(j, "stun").map(as_num),
        text: jget_opt(j, "text").map(|t| static_text(as_str(t))),
        pull: jget_opt(j, "pull").map(as_bool),
    }
}

/// A move literal from the vectors (MD / MD_NODEF / COUNTER_MOVE /
/// THROW_MOVE / defArmor / defStartup). Absent fields keep the Move::blank
/// defaults — which mirror the JS undefined reads: hs/bs/push stay None (the
/// `?? 16` / `?? 12` / `?? 0.8` fallbacks live at the READ sites), the bools
/// stay false, stop stays 0.0 (never read for the stop-less seeded moves —
/// see the header). `defSpecial: 'fighter.id'` resolves to the real roster
/// Special exactly like the probe's resolveMove (probe_hit.mjs:194-203).
fn move_from_json(j: &J, ctx: &str) -> Move {
    let name = static_name(as_str(jget(j, "name")));
    let mut m = Move::blank(name);
    if let Some(v) = jget_opt(j, "dmg") {
        m.dmg = as_num(v);
    }
    if let Some(v) = jget_opt(j, "hits") {
        m.hits = as_num(v);
    }
    if let Some(v) = jget_opt(j, "guard") {
        m.guard = static_guard(as_str(v));
    }
    if let Some(v) = jget_opt(j, "hs") {
        m.hs = Some(as_num(v));
    }
    if let Some(v) = jget_opt(j, "bs") {
        m.bs = Some(as_num(v));
    }
    if let Some(v) = jget_opt(j, "push") {
        m.push = Some(as_num(v));
    }
    if let Some(v) = jget_opt(j, "stop") {
        m.stop = as_num(v);
    }
    if let Some(v) = jget_opt(j, "startup") {
        m.startup = as_num(v);
    }
    if let Some(v) = jget_opt(j, "active") {
        m.active = as_num(v);
    }
    if let Some(v) = jget_opt(j, "recovery") {
        m.recovery = as_num(v);
    }
    if let Some(v) = jget_opt(j, "total") {
        m.total = as_num(v);
    }
    if let Some(v) = jget_opt(j, "heavy") {
        m.heavy = as_bool(v);
    }
    if let Some(v) = jget_opt(j, "special") {
        m.special = as_bool(v);
    }
    if let Some(v) = jget_opt(j, "super") {
        m.super_move = as_bool(v);
    }
    if let Some(v) = jget_opt(j, "knock") {
        m.knock = as_bool(v);
    }
    if let Some(v) = jget_opt(j, "launch") {
        m.launch = as_bool(v);
    }
    if let Some(v) = jget_opt(j, "kick") {
        m.kick = as_bool(v);
    }
    if let Some(v) = jget_opt(j, "unblockable") {
        m.unblockable = as_bool(v);
    }
    if let Some(v) = jget_opt(j, "guardBreak") {
        m.guard_break = as_bool(v);
    }
    if let Some(v) = jget_opt(j, "armor") {
        m.armor = as_bool(v);
    }
    if let Some(v) = jget_opt(j, "graspRelease") {
        m.grasp_release = Some(as_num(v));
    }
    if let Some(v) = jget_opt(j, "counterDmg") {
        m.counter_dmg = Some(as_num(v));
    }
    if let Some(v) = jget_opt(j, "counterAnim") {
        m.counter_anim = Some(static_anim(as_str(v)));
    }
    if let Some(v) = jget_opt(j, "effect") {
        m.effect = Some(effect_from_json(v));
    }
    if let Some(v) = jget_opt(j, "defSpecial") {
        let s = as_str(v);
        let (fid, sp_id) = s
            .split_once('.')
            .unwrap_or_else(|| panic!("{ctx}: defSpecial {s} is not 'fighter.id'"));
        m.def = Some(find_special(fid, sp_id));
    }
    m
}

// --------------------------------------------------------------- seeding

/// FIELDS — the probe's seedable fighter keys (probe_hit.mjs:182-183), in
/// seed order.
const FIELDS: [&str; 20] = [
    "x", "y", "z", "vx", "vy", "vz", "facing", "state", "sf", "mf", "stun",
    "hitCount", "lastHitF", "hitDoneFrame", "flash", "combo", "afterimage",
    "hp", "rage", "rageT",
];

/// Mirror of seedFighter (probe_hit.mjs:205-214): FIELDS subset, move
/// (resolveMove or null), buffs (whole-object replace), intent (x/up/down
/// only — the JS replacement wipes the rest), generalInvuln, countering,
/// disarmed, hidden.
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
        f.move_ = if matches!(mv, J::Null) { None } else { Some(move_from_json(mv, ctx)) };
    }
    if let Some(buffs) = jget_opt(s, "buffs") {
        let mut v: Vec<(BuffKind, Buff)> = Vec::new();
        if let J::Obj(fields) = buffs {
            for (k, val) in fields {
                v.push((
                    BuffKind::from_data(k),
                    Buff {
                        t: as_num(jget(val, "t")),
                        mag: as_num(jget(val, "mag")),
                    },
                ));
            }
        } else {
            panic!("{ctx}: buffs must be an object");
        }
        f.buffs = v;
    }
    if let Some(iv) = jget_opt(s, "intent") {
        f.intent = Intent {
            x: jget_opt(iv, "x").map_or(0.0, as_num),
            up: jget_opt(iv, "up").map_or(false, as_bool),
            down: jget_opt(iv, "down").map_or(false, as_bool),
            ..Intent::neutral()
        };
    }
    if let Some(v) = jget_opt(s, "generalInvuln") {
        f.general_invuln = as_num(v);
    }
    if let Some(v) = jget_opt(s, "countering") {
        f.countering = as_bool(v);
    }
    if let Some(v) = jget_opt(s, "disarmed") {
        f.disarmed = as_bool(v);
    }
    if let Some(v) = jget_opt(s, "hidden") {
        f.hidden = as_bool(v);
    }
}

/// Mirror of applyMatchSeed (probe_hit.mjs:216-225): phase, round, grasp
/// ([attIdx, defIdx] -> indices, recorded as sides), hitstop, punch, combo.
fn apply_match_seed(m: &mut Match, s: &J, ctx: &str) {
    if let Some(v) = jget_opt(s, "phase") {
        m.phase = phase_static(as_str(v));
    }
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
    if let Some(v) = jget_opt(s, "hitstop") {
        m.hitstop = as_num(v);
    }
    if let Some(v) = jget_opt(s, "punch") {
        m.punch = as_num(v);
    }
    if let Some(v) = jget_opt(s, "combo") {
        let a = as_arr(v);
        assert_eq!(a.len(), 2, "{ctx}: combo must be [c0, c1]");
        m.combo = [as_num(&a[0]), as_num(&a[1])];
    }
}

// ------------------------------------------------------- train seeding

/// seedTrain (probe_train.mjs) — the P10e slice of the train record.
/// lastMove is NOT seedable (object identity, P6e). info/hist are built
/// fresh from the vector (no aliasing). A null record (training off) is a
/// silent no-op, mirroring the probe's `if (!m.train) return;`.
fn seed_train(m: &mut Match, s: &J, ctx: &str) {
    let Some(t) = m.train.as_mut() else {
        return;
    };
    if let Some(v) = jget_opt(s, "info") {
        t.info = if matches!(v, J::Null) {
            None
        } else {
            Some(TrainInfo {
                name: static_name(as_str(jget(v, "name"))),
                startup: as_num(jget(v, "startup")),
                active: as_num(jget(v, "active")),
                recovery: as_num(jget(v, "recovery")),
                on_block: adv_from_json(jget(v, "onBlock"), ctx),
                on_hit: adv_from_json(jget(v, "onHit"), ctx),
                dmg: as_num(jget(v, "dmg")),
            })
        };
    }
    if let Some(v) = jget_opt(s, "combo") {
        t.combo = as_num(v);
    }
    if let Some(v) = jget_opt(s, "comboDmg") {
        t.combo_dmg = as_num(v);
    }
    if let Some(v) = jget_opt(s, "comboEnded") {
        t.combo_ended = as_bool(v);
    }
    if let Some(v) = jget_opt(s, "t") {
        t.t = as_num(v);
    }
    if let Some(v) = jget_opt(s, "last") {
        t.last = as_str(v).to_string();
    }
    if let Some(v) = jget_opt(s, "hist") {
        t.hist = as_arr(v)
            .iter()
            .map(|h| HistEntry {
                tok: as_str(jget(h, "tok")).to_string(),
                f: as_num(jget(h, "f")),
            })
            .collect();
    }
}

/// The :174 advantage value: the STRING 'KD' or a number; null = absent.
fn adv_from_json(j: &J, ctx: &str) -> Option<Adv> {
    match j {
        J::Null => None,
        J::Str(s) => {
            assert_eq!(s, "KD", "{ctx}: adv string must be 'KD', got {s:?}");
            Some(Adv::KD)
        }
        J::Num(n) => Some(Adv::Num(*n)),
        other => panic!("{ctx}: adv must be 'KD', a number or null, got {other:?}"),
    }
}

/// The intent slice trainInput reads (game.js:165). Absent keys are JS
/// undefined: dir → `?? 5`, taunt/evade → falsy, btn → falsy (null too),
/// depth → falsy (0.0). The probe writes exactly the keys each vector uses.
fn intent_from_json(j: &J, ctx: &str) -> TrainIntent {
    let dir = match jget_opt(j, "dir") {
        Some(J::Num(n)) => Some(*n),
        None | Some(J::Null) => None,
        Some(other) => panic!("{ctx}: intent.dir must be a number, got {other:?}"),
    };
    let bool_field = |key: &str| match jget_opt(j, key) {
        Some(J::Bool(b)) => *b,
        None | Some(J::Null) => false,
        Some(other) => panic!("{ctx}: intent.{key} must be a bool, got {other:?}"),
    };
    let btn = match jget_opt(j, "btn") {
        Some(J::Str(s)) => Some(static_name(s)),
        None | Some(J::Null) => None,
        Some(other) => panic!("{ctx}: intent.btn must be a string or null, got {other:?}"),
    };
    let depth = match jget_opt(j, "depth") {
        Some(J::Num(n)) => *n,
        None | Some(J::Null) => 0.0,
        Some(other) => panic!("{ctx}: intent.depth must be a number, got {other:?}"),
    };
    TrainIntent {
        dir,
        taunt: bool_field("taunt"),
        btn,
        evade: bool_field("evade"),
        depth,
    }
}
// --------------------------------------------------------------- snapshots

/// BUFF_KEYS — the probe's record order (probe_hit.mjs:143). The probe
/// FILTERS by this order (not insertion order), so re-setting a buff kind
/// never moves it in the snapshot: blind sorts before poison even when the
/// hit wrote poison first (game.js:412-413).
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

/// hitSnap (probe_hit.mjs:148-160) — 27 keys, exact order. The probe's
/// undefined normalizations (hitDoneFrame -1, hitShake 0, punch 0) equal the
/// Rust field initials (fighter.rs:555/:572, matchsim.rs:348), so the raw
/// fields record identically. weaponDrop is `!!f.weaponDrop` -> the Rust
/// Option<u64> id's is_some().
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
    ])
}

/// projSnap (probe_hit.mjs:163) — record-sim's 16 fields + dead. owner is
/// the projectile's fighter SIDE (p.owner is the Rust index into Match.f).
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

/// matchSnap (probe_hit.mjs:165-179) — 19 keys, exact order. koWinner/
/// koLoser record the fighter SIDE (null when unset); drops record
/// {x, z, t, f:side}; grasp records {att, def} sides or null.
fn match_snap(m: &Match) -> J {
    let projectiles = J::Arr(m.projectiles.iter().map(|p| proj_snap(p, m.f[p.owner].side)).collect());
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
        ("drops".into(), drops),
        ("grasp".into(), grasp),
    ])
}

// ------------------------------------------------------------ train snap

/// trainSnap (probe_train.mjs) — the P10e slice of the :37 record. Key
/// order mirrors the probe exactly (check_val is order-sensitive). `None`
/// (training off) snapshots as J::Null.
fn train_snap(m: &Match) -> J {
    let Some(t) = m.train.as_ref() else {
        return J::Null;
    };
    let hist = J::Arr(
        t.hist
            .iter()
            .map(|h| {
                J::Obj(vec![
                    ("tok".into(), J::Str(h.tok.clone())),
                    ("f".into(), J::Num(h.f)),
                ])
            })
            .collect(),
    );
    let info = t.info.as_ref().map_or(J::Null, |i| {
        J::Obj(vec![
            ("name".into(), J::Str(i.name.into())),
            ("startup".into(), J::Num(i.startup)),
            ("active".into(), J::Num(i.active)),
            ("recovery".into(), J::Num(i.recovery)),
            ("onBlock".into(), adv_to_json(i.on_block)),
            ("onHit".into(), adv_to_json(i.on_hit)),
            ("dmg".into(), J::Num(i.dmg)),
        ])
    });
    J::Obj(vec![
        ("t".into(), J::Num(t.t)),
        ("last".into(), J::Str(t.last.clone())),
        ("combo".into(), J::Num(t.combo)),
        ("comboDmg".into(), J::Num(t.combo_dmg)),
        ("comboEnded".into(), J::Bool(t.combo_ended)),
        ("hist".into(), hist),
        ("info".into(), info),
        ("dummy".into(), J::Str(t.dummy.into())),
        ("dummyT".into(), J::Num(t.dummy_t)),
        ("boxes".into(), J::Bool(t.boxes)),
    ])
}

fn adv_to_json(a: Option<Adv>) -> J {
    match a {
        None => J::Null,
        Some(Adv::KD) => J::Str("KD".into()),
        Some(Adv::Num(n)) => J::Num(n),
    }
}
// ------------------------------------------------------------------ replay

/// Replay one vector's ops against the Rust port (shared by the oracle and
/// the coverage tests): construct, clear the constructor's call traffic,
/// seed both fighters + the match seed, run the ops (hit / spawn / seed /
/// seed-match — probe_hit.mjs:273-287), assert the rng counts on both sides.
fn replay(v: &J) -> (Match, RecHooks) {
    let vid = as_str(jget(v, "id"));
    let p1 = as_str(jget(v, "p1")).to_string();
    let p2 = as_str(jget(v, "p2")).to_string();
    let seed = as_num(jget(v, "seed")) as u32;
    let mut hooks = RecHooks::default();
    // training: 'off' | 'basic' | 'rage' (probe_train.mjs scenario) — the
    // JS constructor takes false | true | 'rage' (game.js:249 → :37).
    let training = match as_str(jget(v, "training")) {
        "off" => Training::Off,
        "basic" => Training::Basic,
        "rage" => Training::Rage,
        other => panic!("{vid}: unknown training {other}"),
    };
    let mut opts = MatchOpts::new(p1, p2, seed);
    opts.training = training;
    let mut m = Match::new(&mut hooks, opts);
    // The constructor's traffic (intro voice/stamp/sfx/emit) is not part of
    // the ops' stream; rngBefore IS (speakIntro's one draw).
    hooks.calls.clear();
    assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{vid}: rng before ops");

    for (fi, key) in [(0usize, "f0"), (1usize, "f1")] {
        let s = jget(jget(v, "setup"), key);
        seed_fighter(&mut m.f[fi], s, &format!("{vid}/{key}"));
    }
    apply_match_seed(&mut m, jget(jget(v, "setup"), "match"), &format!("{vid}/match"));
    // probe_train.mjs: setup.train seeds the record slice (null = no seed;
    // the training-off vector carries null).
    match jget(jget(v, "setup"), "train") {
        J::Null => {}
        other => seed_train(&mut m, other, &format!("{vid}/train")),
    }

    for op in as_arr(jget(v, "ops")) {
        match as_str(jget(op, "op")) {
            "hit" => {
                let att = as_num(jget(op, "att")) as usize;
                let def = as_num(jget(op, "def")) as usize;
                let proj_idx = match jget(op, "proj") {
                    J::Null => None,
                    other => Some(as_num(other) as usize),
                };
                // probe :276 — a hit op carrying proj uses the PROJECTILE's
                // synthesized move (cloned out to end the borrow); otherwise
                // the move literal. A null move with no proj mirrors JS
                // `!m` (game.js:337) — a total no-op (no vector does this).
                let mv: Option<Move> = if let Some(pi) = proj_idx {
                    Some(m.projectiles[pi].move_.clone())
                } else {
                    match jget(op, "move") {
                        J::Null => None,
                        other => Some(move_from_json(other, vid)),
                    }
                };
                if let Some(mv) = mv {
                    m.hit(att, def, &mv, proj_idx.map(rokugan_sim::matchsim::ProjArg::List), &mut hooks);
                }
            }
            "spawn" => {
                let who = as_num(jget(op, "who")) as usize;
                let owner_id = m.f[who].def.id;
                let sp = find_special(owner_id, as_str(jget(op, "special")));
                let proj = sp.proj.unwrap_or_else(|| panic!("{vid}: {} carries no proj", sp.id));
                m.spawn_projectile(
                    who,
                    &proj,
                    as_num(jget(op, "s")),
                    as_bool(jget(op, "isSuper")),
                    as_bool(jget(op, "returnWeapon")),
                    &mut hooks,
                );
            }
            "seed" => {
                let who = as_num(jget(op, "who")) as usize;
                seed_fighter(&mut m.f[who], jget(op, "fields"), &format!("{vid}/seed{who}"));
            }
            "seed-match" => {
                apply_match_seed(&mut m, jget(op, "fields"), &format!("{vid}/seed-match"));
            }
            "seed-train" => {
                seed_train(&mut m, jget(op, "fields"), &format!("{vid}/seed-train"));
            }
            "train-input" => {
                // probe normalization: `it` is null-or-object; a null intent
                // still ticks T.t before the guard (game.js:162-163).
                let it = match jget(op, "it") {
                    J::Null => None,
                    other => Some(intent_from_json(other, vid)),
                };
                m.train_input(it.as_ref());
            }
            "train-frames" => {
                let att = as_num(jget(op, "att")) as usize;
                let def = as_num(jget(op, "def")) as usize;
                let mv: Option<Move> = match jget(op, "move") {
                    J::Null => None,
                    other => Some(move_from_json(other, vid)),
                };
                m.train_frames(
                    att,
                    def,
                    mv.as_ref(),
                    as_bool(jget(op, "blocked")),
                    as_num(jget(op, "dmg")),
                    as_bool(jget(op, "wasHurt")),
                );
            }
            other => panic!("{vid}: unknown op {other}"),
        }
    }
    assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{vid}: rng after ops");
    (m, hooks)
}

// ------------------------------------------------------------------- tests

/// The oracle: all 28 vectors, every recorded field bit-exact — both
/// fighters' hitSnap, the matchSnap, the TRAIN snapshot and the call
/// stream, key order included.
#[test]
fn train_matches_oracle() {
    let vectors = load_vectors("train-vectors.jsonl");
    assert_eq!(vectors.len(), 28, "train vector count — regenerate probe_train.mjs if this changed");
    for v in &vectors {
        let vid = as_str(jget(v, "id"));
        let (m, hooks) = replay(v);
        let post = jget(v, "post");
        let rec_f = as_arr(jget(post, "f"));
        assert_eq!(rec_f.len(), 2, "{vid}: post.f must hold both fighters");
        check_val(&format!("{vid}.f0"), &rec_f[0], &hit_snap(&m.f[0]));
        check_val(&format!("{vid}.f1"), &rec_f[1], &hit_snap(&m.f[1]));
        check_val(&format!("{vid}.match"), jget(post, "match"), &match_snap(&m));
        check_val(&format!("{vid}.train"), jget(post, "train"), &train_snap(&m));
        check_val(&format!("{vid}.calls"), jget(post, "calls"), &J::Arr(hooks.calls.clone()));
    }
}

/// Coverage: the discriminators, as signed relations and arithmetic
/// expressions (never decimal literals for derived values). The oracle
/// test above already pins every recorded field; this pins WHY each
/// branch fired.
#[test]
fn train_coverage_discriminators() {
    let vectors = load_vectors("train-vectors.jsonl");
    assert_eq!(vectors.len(), 28);

    // damageOf reference: natsuko power 1.0 vs rensei defense 0.95
    // (the hit_parity.rs reference — game.js:450-452).
    let dmg60 = 60.0 / 1.0 * 1.0 / 0.95;

    // --- trainInput ---
    // 1. first neutral: '' ≠ '●' pushes; t ticks from the record's 0.
    {
        let (m, _hooks) = replay(find(&vectors, "ti.first-neutral"));
        let t = m.train.as_ref().unwrap();
        check_num("ti1", "t", 1.0, t.t);
        check_str("ti1", "last", "●", &t.last);
        assert_eq!(t.hist.len(), 1, "ti1: one push");
        check_str("ti1", "hist0.tok", "●", &t.hist[0].tok);
        check_num("ti1", "hist0.f", 0.0, t.hist[0].f);
    }
    // 2. hold: same token, no btn → head f++ only, NO push.
    {
        let (m, _hooks) = replay(find(&vectors, "ti.hold-fcc"));
        let t = m.train.as_ref().unwrap();
        check_num("ti2", "t", 3.0, t.t);
        assert_eq!(t.hist.len(), 1, "ti2: hold must not push");
        check_num("ti2", "hist0.f", 2.0, t.hist[0].f);
    }
    // 3. btn forces a push even with an UNCHANGED token (`|| it.btn`).
    {
        let (m, _hooks) = replay(find(&vectors, "ti.btn-forces-push"));
        let t = m.train.as_ref().unwrap();
        assert_eq!(t.hist.len(), 2, "ti3: btn must push again on an identical token");
        check_num("ti3", "hist0.f", 0.0, t.hist[0].f);
        check_num("ti3", "hist1.f", 0.0, t.hist[1].f);
        check_str("ti3", "last", "→ A", &t.last);
    }
    // 4. token cycle: every change pushes, newest first.
    {
        let (m, _hooks) = replay(find(&vectors, "ti.token-cycle"));
        let t = m.train.as_ref().unwrap();
        assert_eq!(t.hist.len(), 3, "ti4");
        check_str("ti4", "hist0.tok", "●", &t.hist[0].tok);
        check_str("ti4", "hist1.tok", "→", &t.hist[1].tok);
        check_str("ti4", "hist2.tok", "●", &t.hist[2].tok);
    }
    // 5. the taunt branch WINS over btn (:165's ternary chain).
    {
        let (m, _hooks) = replay(find(&vectors, "ti.taunt-token"));
        let t = m.train.as_ref().unwrap();
        check_str("ti5", "hist0.tok", "● A+B", &t.hist[0].tok);
        check_str("ti5", "hist1.tok", "← A+B", &t.hist[1].tok);
    }
    // 6. the depth SIGN suffix; depth 0/absent is falsy → bare ' Evade'.
    {
        let (m, _hooks) = replay(find(&vectors, "ti.evade-depth"));
        let t = m.train.as_ref().unwrap();
        check_str("ti6", "hist0.tok", "↘ Evade", &t.hist[0].tok);      // depth 0
        check_str("ti6", "hist1.tok", "↑ Evade far", &t.hist[1].tok);   // depth -1
        check_str("ti6", "hist2.tok", "↓ Evade near", &t.hist[2].tok);  // depth +1
        check_str("ti6", "hist3.tok", "● Evade", &t.hist[3].tok);      // depth absent
    }
    // 7. dir missing → `?? 5` (an AI-shaped intent never reaches :81, but
    //    the token grammar must still coalesce).
    {
        let (m, _hooks) = replay(find(&vectors, "ti.dir-missing"));
        check_str("ti7", "last", "● C", &m.train.as_ref().unwrap().last);
    }
    // 8. null intent: t++ BEFORE the guard, nothing pushed, last untouched.
    {
        let (m, _hooks) = replay(find(&vectors, "ti.null-intent"));
        let t = m.train.as_ref().unwrap();
        check_num("ti8", "t", 2.0, t.t);
        assert!(t.hist.is_empty(), "ti8: null intents push nothing");
        check_str("ti8", "last", "", &t.last);
    }
    // 9. the 16-cap: 18 alternating pushes pop the oldest two.
    {
        let (m, _hooks) = replay(find(&vectors, "ti.cap-16"));
        let t = m.train.as_ref().unwrap();
        assert_eq!(t.hist.len(), 16, "ti9: cap");
        check_num("ti9", "t", 18.0, t.t);
        check_str("ti9", "head", "→", &t.hist[0].tok);
        check_str("ti9", "tail", "●", &t.hist[15].tok);
    }
    // 10. explicit btn:null ≡ absent → the else branch (head f++).
    {
        let (m, _hooks) = replay(find(&vectors, "ti.hold-explicit-null-btn"));
        let t = m.train.as_ref().unwrap();
        assert_eq!(t.hist.len(), 1, "ti10: null btn must not push");
        check_num("ti10", "head.f", 2.0, t.hist[0].f);
    }

    // --- trainFrames direct ---
    // 11/12/19: the no-op guards (no info / side-2 attacker / no move)
    // leave EVERYTHING untouched.
    for vid in ["tf.no-info", "tf.side2-noop", "tf.no-move"] {
        let (m, _hooks) = replay(find(&vectors, vid));
        let t = m.train.as_ref().unwrap();
        let untouched = t.info.as_ref().map_or(true, |i| i.on_block.is_none() && i.on_hit.is_none());
        assert!(untouched, "{vid}: the panel must stay untouched");
        check_num(vid, "combo", 0.0, t.combo);
        check_num(vid, "comboDmg", 0.0, t.combo_dmg);
        check_num(vid, "info.dmg", 0.0, t.info.as_ref().map_or(0.0, |i| i.dmg));
    }
    // 13. blocked: onBlock = def.stun(0) - left(20-5); combo untouched.
    {
        let (m, _hooks) = replay(find(&vectors, "tf.blocked-basic"));
        let t = m.train.as_ref().unwrap();
        let info = t.info.as_ref().unwrap();
        check_val("tf13.onBlock", &J::Num(0.0 - (20.0 - 5.0)), &adv_to_json(info.on_block));
        assert!(info.on_hit.is_none(), "tf13: blocked writes onBlock only");
        check_num("tf13", "combo", 0.0, t.combo);
    }
    // 14. knockdown → the STRING 'KD' (even on the block path).
    {
        let (m, _hooks) = replay(find(&vectors, "tf.blocked-kd"));
        let info = m.train.as_ref().unwrap().info.as_ref().unwrap();
        assert!(matches!(info.on_block, Some(Adv::KD)), "tf14: onBlock must be 'KD'");
    }
    // 15. reset on !wasHurt: stale combo 7 / comboDmg 99 → combo 1;
    //     comboDmg carries the RAW 12.4; info.dmg the ROUNDED 12;
    //     onHit = 0 - (10-2).
    {
        let (m, _hooks) = replay(find(&vectors, "tf.onhit-reset"));
        let t = m.train.as_ref().unwrap();
        let info = t.info.as_ref().unwrap();
        check_num("tf15", "combo", 1.0, t.combo);
        check_num("tf15", "comboDmg", 12.4, t.combo_dmg);
        check_num("tf15", "info.dmg", 12.0, info.dmg);
        check_val("tf15.onHit", &J::Num(0.0 - (10.0 - 2.0)), &adv_to_json(info.on_hit));
        check_bool("tf15", "comboEnded", false, t.combo_ended);
    }
    // 16. continue: comboEnded false + wasHurt → no reset; Math.round(2.5)
    //     = 3 (halves UP); onHit = 9 - (20-4).
    {
        let (m, _hooks) = replay(find(&vectors, "tf.onhit-continue"));
        let t = m.train.as_ref().unwrap();
        let info = t.info.as_ref().unwrap();
        check_num("tf16", "combo", 3.0, t.combo);
        check_num("tf16", "comboDmg", 30.0 + 2.5, t.combo_dmg);
        check_num("tf16", "info.dmg", 3.0, info.dmg);
        check_val("tf16.onHit", &J::Num(9.0 - (20.0 - 4.0)), &adv_to_json(info.on_hit));
    }
    // 17. comboEnded TRUE + wasHurt TRUE → the disjunction resets anyway.
    {
        let (m, _hooks) = replay(find(&vectors, "tf.onhit-ended-reset"));
        let t = m.train.as_ref().unwrap();
        check_num("tf17", "combo", 1.0, t.combo);
        check_num("tf17", "comboDmg", 7.0, t.combo_dmg);
        check_bool("tf17", "comboEnded", false, t.combo_ended);
    }
    // 18. left clamps at 0: att mf 15 > total 10 → adv = stun - 0.
    {
        let (m, _hooks) = replay(find(&vectors, "tf.left-clamp"));
        let info = m.train.as_ref().unwrap().info.as_ref().unwrap();
        check_val(
            "tf18.onBlock",
            &J::Num(12.0 - 0.0_f64.max(10.0 - 15.0)),
            &adv_to_json(info.on_block),
        );
    }
    // 20. stun arithmetic on the on-hit path: 12 - (20-4) = -4.
    {
        let (m, _hooks) = replay(find(&vectors, "tf.stun-path"));
        let t = m.train.as_ref().unwrap();
        let info = t.info.as_ref().unwrap();
        check_val("tf20.onHit", &J::Num(12.0 - (20.0 - 4.0)), &adv_to_json(info.on_hit));
        check_num("tf20", "combo", 1.0, t.combo);
        check_num("tf20", "info.dmg", 0.0, info.dmg);
    }

    // --- the hit() wiring ---
    // 21. wired BLOCK: adv reads the POST-reaction stun (bs 12, written at
    //     :360 before the :368 call): 12 - (20-5) = -3; combo untouched.
    {
        let (m, _hooks) = replay(find(&vectors, "tf.wired-block"));
        let t = m.train.as_ref().unwrap();
        let info = t.info.as_ref().unwrap();
        check_val("tf21.onBlock", &J::Num(12.0 - (20.0 - 5.0)), &adv_to_json(info.on_block));
        assert!(info.on_hit.is_none(), "tf21: block writes onBlock only");
        check_num("tf21", "combo", 0.0, t.combo);
    }
    // 22. wired HIT: post-reaction stun = hs 16 → 16 - 15 = +1; comboDmg
    //     carries the RAW damageOf; info.dmg the rounded display value.
    {
        let (m, _hooks) = replay(find(&vectors, "tf.wired-hit"));
        let t = m.train.as_ref().unwrap();
        let info = t.info.as_ref().unwrap();
        check_val("tf22.onHit", &J::Num(16.0 - (20.0 - 5.0)), &adv_to_json(info.on_hit));
        check_num("tf22", "combo", 1.0, t.combo);
        check_num("tf22", "comboDmg", dmg60, t.combo_dmg);
        check_num("tf22", "info.dmg", rokugan_sim::jsmath::js_round(dmg60), info.dmg);
    }
    // 23. wired KNOCKDOWN → 'KD' on the on-hit path.
    {
        let (m, _hooks) = replay(find(&vectors, "tf.wired-kd"));
        let info = m.train.as_ref().unwrap().info.as_ref().unwrap();
        assert!(matches!(info.on_hit, Some(Adv::KD)), "tf23: onHit must be 'KD'");
    }
    // 24/25/26. the three no-feed paths — projectile (`!proj` guard), KO
    //     (the :418 early return) and the side-2 attacker (:172) — all
    //     leave the panel + combo untouched while the hit itself still
    //     lands (the oracle test pins the full post state).
    for vid in ["tf.wired-proj-noop", "tf.wired-ko-noop", "tf.wired-side2"] {
        let (m, _hooks) = replay(find(&vectors, vid));
        let t = m.train.as_ref().unwrap();
        let info = t.info.as_ref().unwrap();
        assert!(
            info.on_block.is_none() && info.on_hit.is_none(),
            "{vid}: the panel must stay untouched"
        );
        check_num(vid, "combo", 0.0, t.combo);
        check_num(vid, "comboDmg", 0.0, t.combo_dmg);
    }
    // 27. training OFF → the record is null (the constructor wiring).
    {
        let (m, _hooks) = replay(find(&vectors, "tf.off-null-train"));
        assert!(m.train.is_none(), "tf27: train must be null when opts.training is falsy");
    }
    // 28. training 'rage' → the same P10e record shape; a token pushes.
    {
        let (m, _hooks) = replay(find(&vectors, "tf.rage-record"));
        let t = m.train.as_ref().unwrap();
        assert_eq!(t.hist.len(), 1, "tf28");
        check_str("tf28", "last", "→ A", &t.last);
    }
}

/// The 28 vector ids, in probe order — the consumption contract: the emitter
/// and the gate must agree exactly (a dropped or renamed scenario fails here
/// and in the count assert).
#[test]
fn train_vector_ids_exact() {
    let vectors = load_vectors("train-vectors.jsonl");
    assert_eq!(vectors.len(), 28, "train vector count");
    let expected = [
        "ti.first-neutral",
        "ti.hold-fcc",
        "ti.btn-forces-push",
        "ti.token-cycle",
        "ti.taunt-token",
        "ti.evade-depth",
        "ti.dir-missing",
        "ti.null-intent",
        "ti.cap-16",
        "ti.hold-explicit-null-btn",
        "tf.no-info",
        "tf.side2-noop",
        "tf.blocked-basic",
        "tf.blocked-kd",
        "tf.onhit-reset",
        "tf.onhit-continue",
        "tf.onhit-ended-reset",
        "tf.left-clamp",
        "tf.no-move",
        "tf.stun-path",
        "tf.wired-block",
        "tf.wired-hit",
        "tf.wired-kd",
        "tf.wired-proj-noop",
        "tf.wired-ko-noop",
        "tf.wired-side2",
        "tf.off-null-train",
        "tf.rage-record",
    ];
    let ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    assert_eq!(ids.len(), expected.len(), "id count");
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), expected.len(), "vector ids must be unique");
    let mut exp = expected.to_vec();
    exp.sort_unstable();
    assert_eq!(sorted, exp, "vector id set drift — regenerate the probe");
}
