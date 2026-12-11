//! step_parity.rs — U1-P6e gate: the step() ORCHESTRATION frame.
//!
//! step() (game.js:76-160) is the orchestrator of the leaves that landed and
//! gated in P4-P10 (update / hit / grasp / projectiles / pillars / koStep /
//! timeUp / train). This gate proves the FRAME ORDER, the input plumbing
//! (readHumans/held), resolveHits, the contact loop, the knockdown/combo
//! bookkeeping, the taunt exit, the train info tracking and the sim-observable
//! slice of render() (hitShake jitter, drop tick + landing sfx, camera lerps,
//! shake rng draws, punch decay) all agree between JS and the Rust port.
//!
//! Oracle: `node rust/tools/probe_step.mjs` imports the REAL js/game.js Match
//! + js/roster.js over the record-sim ctx stub surface, builds a match with
//! cpu [false,false] (SCRIPTED HUMAN input — a per-frame padState the probe's
//! input stub reads), seeds both fighters (probe BASE + per-scenario setup)
//! and the match (phase/pf/clock/time/hitstop/freeze/slow/shakeT/shakeMag/
//! punch/camX/camZ/camDepth/combo/firstBlood/koWinner/koLoser/grasp), seeds
//! drops, then drives step() once per script frame snapshotting the rich
//! frameSnap (28 keys) + the ordered hook stream. Calls are cleared after
//! seeding so each frame's stream belongs to that step() alone; rngBefore is
//! kept (the constructor's speakIntro draw) and rngAfter asserted. The vectors
//! were re-derived line-by-line by an independent Python script (verify_step.py)
//! BEFORE this gate was written.
//!
//! Scope (what is NOT here, by design):
//!   - The AI branch (game.js:116 `if (this.ai[i]) return this.ai[i].think()`)
//!     — cpu is [false,false] on every step/dummy vector; the U2 AI vectors
//!       (ai-vectors.jsonl, ai-soak-vectors.jsonl) drive CPU sides.
//!     frame_intent's null-human arm is therefore unreachable here.
//!   - setup.train seeding — every step vector carries train null (the train
//!     RECORD is seeded and gated by train_parity.rs / P10e); the replay
//!     asserts null so a future vector that seeds it fails loudly.
//!   - Pure-render calls (particles, camera cosmetics, sprite visuals) are
//!     dropped, not recorded; only the sim-observable render() slice (the
//!     shake rng draws, drop tick/landing, punch decay, cam lerps, hitShake
//!     jitter) is observable and compared.
//!
//! The gate replays each vector's script against the Rust port and compares
//! key-order-sensitively with to_bits() numbers (check_val): the full frameSnap
//! (both fighters' fSnap, projectiles, pillars, drops, grasp, train, the match
//! fields and the exact per-frame call stream) — every field, every key order.
//! rngBefore/rngAfter asserted on both sides; the stepped-frame count pinned.
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

#![allow(dead_code)]

use rokugan_sim::fighter::{Buff, BuffKind, Fighter, Intent, State};
use rokugan_sim::input::{InputSource, RawPad};
use rokugan_sim::matchsim::{
    Adv, Drop, EmitPayload, Grasp, Match, MatchHooks, MatchOpts, Projectile, Training,
};

// ---------------------------------------------------------------- JSON reader
// Copied verbatim from train_parity.rs (the P10e gate). The step vectors
// exercise the same surface: setup/post objects, the script + frames
// arrays, booleans, strings (ids, states, move names, popup texts),
// numbers and null (move null, koWinner/koLoser/grasp/train null).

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

// ------------------------------------------------------------ accessors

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

fn as_arr(j: &J) -> &Vec<J> {
    match j {
        J::Arr(a) => a,
        other => panic!("expected array, got {other:?}"),
    }
}


// ------------------------------------------------------- comparison

fn num_eq(a: f64, b: f64) -> bool {
    if a.is_nan() && b.is_nan() {
        return true;
    }
    // JSON cannot represent negative zero (JSON.stringify(-0) === "0"), so a
    // recorded 0.0 is the ground truth whether the oracle held +0 or -0. The sim
    // legitimately produces -0 (e.g. intent.x = 0.0 * facing with facing = -1,
    // input.js:193 / input.rs:155), and -0/+0 are behaviourally identical here,
    // so treat the two zeros as equal — the sign is unobservable through JSONL.
    if a == 0.0 && b == 0.0 {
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
/// step() reaches voice/sfx/emit/popup/flash/announce/duck/cut_in/
/// stamp/victory/victoryOff/wipe directly and combo_end via the :132
/// combo-break; the trait demands every arm, and a stray emit anywhere
/// would fail the stream comparison loudly instead of silently.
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
    /// `hud.comboEnd?.(side)` (game.js:132) — the combo-break cue. The
    /// combo-break scenario fires it; recorded for the step call stream.
    fn combo_end(&mut self, side: i32) {
        self.calls.push(J::Arr(vec![J::Str("comboEnd".into()), J::Num(side as f64)]));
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

fn phase_static(s: &str) -> &'static str {
    match s {
        "intro" => "intro",
        "fight" => "fight",
        "ko" => "ko",
        other => panic!("unknown phase in vector: {other}"),
    }
}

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

/// Map the vector's dummy-behaviour string to the `&'static str` TrainState
/// stores. The behaviour set is closed (game.js:204-212). Mirrors phase_static
/// — an unknown value is a vector bug.
fn dummy_static(s: &str) -> &'static str {
    match s {
        "none" => "none",
        "crouch" => "crouch",
        "block" => "block",
        "jump" => "jump",
        "attack" => "attack",
        other => panic!("unknown dummy behaviour in vector: {other}"),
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

// ------------------------------------------------------------ fSnap (P6e)

/// fSnap (probe_step.mjs:97-110) — record-sim's snap(f) plus hitShake (the
/// render() jit, game.js:657), the held()-latched fields (buffer/frozenEvade)
/// and prevState (:130 knockdown). Key order mirrors the probe exactly
/// (check_val is order-sensitive). `invuln` is the JS getter (fighter.js:70,
/// invulnAgainst(null)) -> the Rust [`Fighter::invuln`] method. `move` records
/// the move NAME or null; moveSpecial/moveSuper read the move's flags.
fn f_snap(f: &Fighter) -> J {
    J::Obj(vec![
        ("hp".into(), J::Num(f.hp)),
        ("maxHp".into(), J::Num(f.max_hp)),
        ("rage".into(), J::Num(f.rage)),
        ("rageT".into(), J::Num(f.rage_t)),
        ("x".into(), J::Num(f.x)),
        ("y".into(), J::Num(f.y)),
        ("z".into(), J::Num(f.z)),
        ("vx".into(), J::Num(f.vx)),
        ("vy".into(), J::Num(f.vy)),
        ("vz".into(), J::Num(f.vz)),
        ("facing".into(), J::Num(f.facing)),
        ("state".into(), J::Str(state_str(f.state).into())),
        (
            "prevState".into(),
            f.prev_state.map_or(J::Null, |s| J::Str(state_str(s).into())),
        ),
        ("sf".into(), J::Num(f.sf)),
        ("mf".into(), J::Num(f.mf)),
        ("move".into(), f.move_.as_ref().map_or(J::Null, |m| J::Str(m.name.into()))),
        ("moveSpecial".into(), J::Bool(f.move_.as_ref().is_some_and(|m| m.special))),
        ("moveSuper".into(), J::Bool(f.move_.as_ref().is_some_and(|m| m.super_move))),
        ("stun".into(), J::Num(f.stun)),
        ("invuln".into(), J::Num(f.invuln())),
        ("buffs".into(), buffs_snap(f)),
        ("focus".into(), J::Num(f.focus)),
        ("disarmed".into(), J::Bool(f.disarmed)),
        ("weaponDrop".into(), J::Bool(f.weapon_drop.is_some())),
        ("wins".into(), J::Num(f.wins)),
        ("combo".into(), J::Num(f.combo)),
        ("hitCount".into(), J::Num(f.hit_count)),
        ("lastHitF".into(), J::Num(f.last_hit_f)),
        ("flash".into(), J::Num(f.flash)),
        ("afterimage".into(), J::Num(f.afterimage)),
        ("riseTicks".into(), J::Num(f.rise_ticks)),
        ("riseDown".into(), J::Bool(f.rise_down)),
        ("airAttackUsed".into(), J::Bool(f.air_attack_used)),
        ("countering".into(), J::Bool(f.countering)),
        (
            "buffer".into(),
            f.buffer
                .as_ref()
                .map_or(J::Null, |b| b.intent.btn.map_or(J::Null, |s| J::Str(s.into()))),
        ),
        ("frozenEvade".into(), J::Bool(f.frozen_evade.is_some())),
        ("hidden".into(), J::Bool(f.hidden)),
        ("hitShake".into(), J::Num(f.hit_shake)),
        (
            "intent".into(),
            J::Obj(vec![
                ("x".into(), J::Num(f.intent.x)),
                ("up".into(), J::Bool(f.intent.up)),
                ("down".into(), J::Bool(f.intent.down)),
            ]),
        ),
    ])
}

/// frameSnap (probe_step.mjs:132-147) — the rich per-frame record: the match
/// fields (pf/phase/round/clock/time/hitstop/freeze/slow/shakeT/shakeMag/
/// punch/camX/camZ/camDepth/combo/firstBlood/koWinner/koLoser/rngCalls/over),
/// both fSnap, projectiles/pillars/drops/grasp, the train record and the
/// per-frame calls stream. koWinner/koLoser/grasp/pillars/drops record the
/// fighter SIDE (p.owner/d.owner/g.att are the Rust index into Match.f).
/// probe_ai.mjs `aiSnap` — the AI decision state, key order fixed.
fn ai_snap(a: &rokugan_sim::ai::AI) -> J {
    let v = a.view();
    let hold = v.hold.map_or(J::Null, |(x, down)| {
        let mut o = vec![("x".into(), J::Num(x))];
        if let Some(d) = down {
            o.push(("down".into(), J::Bool(d)));
        }
        J::Obj(o)
    });
    J::Obj(vec![
        ("d".into(), J::Num(v.d)),
        ("style".into(), J::Num(v.style)),
        ("hold".into(), hold),
        ("holdT".into(), J::Num(v.hold_t)),
        ("guardT".into(), J::Num(v.guard_t)),
        ("guardLow".into(), J::Bool(v.guard_low)),
        ("queued".into(), v.queued.map_or(J::Null, |b| J::Str(b.into()))),
        ("opBlocks".into(), J::Num(v.op_blocks)),
        ("superCd".into(), J::Num(v.super_cd)),
        ("graspWalk".into(), J::Num(v.grasp_walk)),
        ("lateralRead".into(), J::Num(v.lateral_read)),
        ("cancelled".into(), J::Bool(v.cancelled)),
        ("flankZ".into(), v.flank_z.map_or(J::Null, J::Num)),
        ("flankTicks".into(), J::Num(v.flank_ticks)),
        ("cd".into(), J::Obj(v.cd.iter().map(|(k, x)| ((*k).to_string(), J::Num(*x))).collect())),
        ("last".into(), v.last.map_or(J::Null, |it| {
            J::Obj(vec![
                ("x".into(), J::Num(it.x)),
                ("up".into(), J::Bool(it.up)),
                ("down".into(), J::Bool(it.down)),
                ("btn".into(), it.btn.map_or(J::Null, |b| J::Str(b.into()))),
                ("motion".into(), it.motion.map_or(J::Null, |b| J::Str(b.into()))),
                ("strength".into(), J::Num(it.strength)),
                ("dash".into(), J::Num(it.dash)),
                ("superReq".into(), J::Bool(it.super_req)),
                ("evade".into(), J::Bool(it.evade)),
                ("depth".into(), it.depth.map_or(J::Null, J::Num)),
            ])
        })),
    ])
}

fn frame_snap(m: &Match, calls: &[J]) -> J {
    let projectiles = J::Arr(
        m.projectiles
            .iter()
            .map(|p| proj_snap(p, m.f[p.owner].side))
            .collect(),
    );
    let pillars = J::Arr(
        m.pillars
            .iter()
            .map(|p| {
                J::Obj(vec![
                    ("x".into(), J::Num(p.x)),
                    ("z".into(), J::Num(p.z)),
                    ("t".into(), J::Num(p.t)),
                    ("owner".into(), J::Num(m.f[p.owner].side as f64)),
                ])
            })
            .collect(),
    );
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
    let mut snap = vec![
        ("pf".into(), J::Num(m.pf)),
        ("phase".into(), J::Str(m.phase.into())),
        ("round".into(), J::Num(m.round)),
        ("clock".into(), J::Num(m.clock)),
        ("time".into(), J::Num(m.time)),
        ("hitstop".into(), J::Num(m.hitstop)),
        ("freeze".into(), J::Num(m.freeze)),
        ("slow".into(), J::Num(m.slow)),
        ("shakeT".into(), J::Num(m.shake_t)),
        ("shakeMag".into(), J::Num(m.shake_mag)),
        ("punch".into(), J::Num(m.punch)),
        ("camX".into(), J::Num(m.cam_x)),
        ("camZ".into(), J::Num(m.cam_z)),
        ("camDepth".into(), J::Num(m.cam_depth)),
        ("combo".into(), J::Arr(vec![J::Num(m.combo[0]), J::Num(m.combo[1])])),
        ("firstBlood".into(), J::Bool(m.first_blood)),
        ("koWinner".into(), ko_winner),
        ("koLoser".into(), ko_loser),
        ("rngCalls".into(), J::Num(m.rng.calls as f64)),
        ("over".into(), J::Bool(m.over)),
        ("a".into(), f_snap(&m.f[0])),
        ("b".into(), f_snap(&m.f[1])),
        ("projectiles".into(), projectiles),
        ("pillars".into(), pillars),
        ("drops".into(), drops),
        ("grasp".into(), grasp),
        ("train".into(), train_snap(m)),
        ("calls".into(), J::Arr(calls.to_vec())),
    ];
    // U2: the AI decision state, present only when a side is CPU
    // (probe_ai.mjs appends it last; step/dummy vectors never carry it).
    if m.ai.iter().any(Option::is_some) {
        snap.push(("ai".into(), J::Arr(m.ai.iter().map(|a| a.as_ref().map_or(J::Null, ai_snap)).collect())));
    }
    J::Obj(snap)
}

// ------------------------------------------------------------- seeding

/// The step probe's seedFighter field list (probe_step.mjs:150-152) — record-
/// sim's 20 plus hitShake/focus/wins (the render() jit + the round bookkeeping
/// the step stream observes). setupResolved merges the probe BASE defaults, so
/// every vector's f0/f1 carries x/y/z/vx/vy/vz/facing/state/sf/mf at minimum.
const FIELDS: [&str; 23] = [
    "x", "y", "z", "vx", "vy", "vz", "facing", "state", "sf", "mf", "stun", "hitCount",
    "lastHitF", "hitDoneFrame", "flash", "combo", "afterimage", "hp", "rage", "rageT",
    "hitShake", "focus", "wins",
];

/// Mirror of seedFighter (probe_step.mjs:159-166): the FIELDS above (set only
/// when present — `s[k] !== undefined`), then buffs/intent/disarmed/hidden/
/// countering. Unlike the leaf gates this does NOT seed `move` or
/// `generalInvuln` (the step probe never seeds them; moves come from the
/// fighter's own state machine during step()).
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
            "hitShake" => f.hit_shake = as_num(v),
            "focus" => f.focus = as_num(v),
            "wins" => f.wins = as_num(v),
            other => panic!("{ctx}: unexpected seed field {other}"),
        }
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
    if let Some(v) = jget_opt(s, "disarmed") {
        f.disarmed = as_bool(v);
    }
    if let Some(v) = jget_opt(s, "hidden") {
        f.hidden = as_bool(v);
    }
    if let Some(v) = jget_opt(s, "countering") {
        f.countering = as_bool(v);
    }
}

/// Mirror of applyMatchSeed (probe_step.mjs:173-195) — the full match seed:
/// phase/round/pf/clock/time/hitstop/freeze/slow/shakeT/shakeMag/punch/
/// camX/camZ/camDepth/combo/firstBlood/koWinner/koLoser/grasp. koWinner/
/// koLoser are seeded as a SIDE (1/2 -> the Match.f index side-1); grasp is
/// [attIdx, defIdx] (Match.f indices). Every field is optional (`!== undefined`).
fn apply_match_seed(m: &mut Match, s: &J, ctx: &str) {
    if let Some(v) = jget_opt(s, "phase") {
        m.phase = phase_static(as_str(v));
    }
    if let Some(v) = jget_opt(s, "round") {
        m.round = as_num(v);
    }
    if let Some(v) = jget_opt(s, "pf") {
        m.pf = as_num(v);
    }
    if let Some(v) = jget_opt(s, "clock") {
        m.clock = as_num(v);
    }
    if let Some(v) = jget_opt(s, "time") {
        m.time = as_num(v);
    }
    if let Some(v) = jget_opt(s, "hitstop") {
        m.hitstop = as_num(v);
    }
    if let Some(v) = jget_opt(s, "freeze") {
        m.freeze = as_num(v);
    }
    if let Some(v) = jget_opt(s, "slow") {
        m.slow = as_num(v);
    }
    if let Some(v) = jget_opt(s, "shakeT") {
        m.shake_t = as_num(v);
    }
    if let Some(v) = jget_opt(s, "shakeMag") {
        m.shake_mag = as_num(v);
    }
    if let Some(v) = jget_opt(s, "punch") {
        m.punch = as_num(v);
    }
    if let Some(v) = jget_opt(s, "camX") {
        m.cam_x = as_num(v);
    }
    if let Some(v) = jget_opt(s, "camZ") {
        m.cam_z = as_num(v);
    }
    if let Some(v) = jget_opt(s, "camDepth") {
        m.cam_depth = as_num(v);
    }
    if let Some(v) = jget_opt(s, "combo") {
        let a = as_arr(v);
        assert_eq!(a.len(), 2, "{ctx}: combo must be [c0, c1]");
        m.combo = [as_num(&a[0]), as_num(&a[1])];
    }
    if let Some(v) = jget_opt(s, "firstBlood") {
        m.first_blood = as_bool(v);
    }
    if let Some(v) = jget_opt(s, "koWinner") {
        m.ko_winner = if matches!(v, J::Null) {
            None
        } else {
            Some(as_num(v) as usize - 1)
        };
    }
    if let Some(v) = jget_opt(s, "koLoser") {
        m.ko_loser = if matches!(v, J::Null) {
            None
        } else {
            Some(as_num(v) as usize - 1)
        };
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

/// Mirror of seedDrops (probe_step.mjs:197-199): the probe REPLACES m.drops
/// with {x, z, t, f:side} entries. The Rust Drop carries an `id` the JS drop
/// lacks (mesh/pickup bookkeeping) — the landing tick reads only `t` and the
/// landing sfx only the owner's weapon, so the id is inert here; the array
/// index is used for determinism. `f` is a SIDE (1/2 -> Match.f index f-1).
fn seed_drops(m: &mut Match, drops: &J, ctx: &str) {
    let arr = as_arr(drops);
    m.drops.clear();
    for (i, d) in arr.iter().enumerate() {
        let side = as_num(jget(d, "f"));
        assert!(
            side >= 1.0 && side <= 2.0,
            "{ctx}: drop[{i}].f must be side 1 or 2, got {side}"
        );
        m.drops.push(Drop {
            id: i as u64,
            x: as_num(jget(d, "x")),
            z: as_num(jget(d, "z")),
            t: as_num(jget(d, "t")),
            owner: side as usize - 1,
        });
    }
}

/// Mirror of seedTrain (probe_step.mjs:201-210 + the b7 dummy fields). The
/// dummy vectors seed only { dummy, dummyT, boxes }; everything else stays at
/// the ctor default (pinned by train_parity.rs / step.training-rage). Fail
/// loudly on any other key so a future vector can't silently diverge.
fn seed_train(m: &mut Match, s: &J, ctx: &str) {
    let t = m.train.as_mut().unwrap_or_else(|| {
        panic!("{ctx}: setup.train seeded but m.train is None (training must be on)")
    });
    if let J::Obj(fields) = s {
        for (k, _) in fields {
            assert!(
                matches!(k.as_str(), "dummy" | "dummyT" | "boxes"),
                "{ctx}: seed_train handles dummy/dummyT/boxes only, got {k:?}"
            );
        }
    }
    if let Some(v) = jget_opt(s, "dummy") {
        t.dummy = dummy_static(as_str(v));
    }
    if let Some(v) = jget_opt(s, "dummyT") {
        t.dummy_t = as_num(v);
    }
    if let Some(v) = jget_opt(s, "boxes") {
        t.boxes = as_bool(v);
    }
}

// ------------------------------------------------------------- scripted input

/// The scripted-human InputSource (probe_step.mjs:224-229, :259-264). Each
/// frame the probe rebinds padState to {1:{raw,pressed}, 2:{raw,pressed}} and
/// points input.cur[p] at the raw pad; `pressed(p, name)` reads the scripted
/// edge map. This replays that exactly: `k` selects the script frame, and the
/// two trait methods read the recorded pad for the queried player.
struct ScriptInput<'a> {
    script: &'a [J],
    k: usize,
}

impl<'a> InputSource for ScriptInput<'a> {
    fn pressed(&mut self, player: i32, btn: &str) -> bool {
        let sc = &self.script[self.k];
        let pkey = if player == 1 { "p1" } else { "p2" };
        match jget_opt(sc, pkey)
            .and_then(|p| jget_opt(p, "pressed"))
            .and_then(|pr| jget_opt(pr, btn))
        {
            Some(v) => as_bool(v),
            None => false,
        }
    }
    fn cur(&mut self, player: i32) -> RawPad {
        let sc = &self.script[self.k];
        let pkey = if player == 1 { "p1" } else { "p2" };
        let raw = jget_opt(sc, pkey).and_then(|p| jget_opt(p, "raw"));
        raw_to_pad(raw)
    }
}

/// Build a RawPad from the recorded raw object. Every step vector records an
/// EMPTY raw (`{}`) — the scenarios drive buttons through the pressed map, not
/// held directions — so this yields the all-false default pad the reader sees
/// as neutral. The field names mirror the JS raw pad (input.js); `hkPressed`
/// is the JS camelCase key for the Rust `hk_pressed`.
fn raw_to_pad(raw: Option<&J>) -> RawPad {
    let mut pad = RawPad::default();
    if let Some(J::Obj(fields)) = raw {
        for (k, v) in fields {
            match k.as_str() {
                "up" => pad.up = as_bool(v),
                "down" => pad.down = as_bool(v),
                "left" => pad.left = as_bool(v),
                "right" => pad.right = as_bool(v),
                "a" => pad.a = as_bool(v),
                "b" => pad.b = as_bool(v),
                "c" => pad.c = as_bool(v),
                "d" => pad.d = as_bool(v),
                "hk" => pad.hk = as_bool(v),
                "evade" => pad.evade = as_bool(v),
                "start" => pad.start = as_bool(v),
                "costume" => pad.costume = as_bool(v),
                "back" => pad.back = as_bool(v),
                "hkPressed" => pad.hk_pressed = as_bool(v),
                "depth" => pad.depth = Some(as_num(v)),
                _ => {}
            }
        }
    }
    pad
}

// ------------------------------------------------------------------ replay

/// Replay one vector's script against the Rust port (probe_step.mjs:220-274):
/// construct with the recorded opts, clear the constructor's call traffic,
/// seed the fighters (unless seedFighters=false) + the match seed + drops,
/// assert the rng count on entry, then drive step() once per script frame —
/// snapshotting frameSnap + splicing the call stream after each — until the
/// script ends or the match is over. Asserts the stepped-frame count and the
/// rng count on exit. Panics (via check_val) on the first field mismatch.
fn replay_step(v: &J) {
    let vid = as_str(jget(v, "id")).to_string();
    let p1 = as_str(jget(v, "p1")).to_string();
    let p2 = as_str(jget(v, "p2")).to_string();
    let seed = as_num(jget(v, "seed")) as u32;
    let rounds = as_num(jget(v, "rounds"));
    let timer = as_num(jget(v, "timer"));
    let difficulty = as_num(jget(v, "difficulty"));
    // training: the probe records the RAW opt (false | 'basic' | 'rage'); the
    // JS constructor takes false | true | 'rage' (game.js:249 -> :37).
    let training = match jget(v, "training") {
        J::Str(s) => match s.as_str() {
            "rage" => Training::Rage,
            "basic" => Training::Basic,
            "off" => Training::Off,
            other => panic!("{vid}: unknown training {other}"),
        },
        J::Bool(false) => Training::Off,
        J::Bool(true) => Training::Basic,
        other => panic!("{vid}: unknown training {other:?}"),
    };
    let cpu = as_arr(jget(v, "cpu"));
    assert_eq!(cpu.len(), 2, "{vid}: cpu must be [cpu1, cpu2]");
    let cpu1 = as_bool(&cpu[0]);
    let cpu2 = as_bool(&cpu[1]);

    let mut hooks = RecHooks::default();
    let mut opts = MatchOpts::new(p1, p2, seed);
    opts.rounds = rounds;
    opts.timer = timer;
    opts.difficulty = difficulty;
    opts.training = training;
    opts.cpu1 = cpu1;
    opts.cpu2 = cpu2;
    let mut m = Match::new(&mut hooks, opts);

    let setup = jget(v, "setup");
    // seedFighters=false (intro-fight) keeps the constructor state — this ALSO
    // pins Match::new/startRound's initial state.
    if as_bool(jget(v, "seedFighters")) {
        seed_fighter(&mut m.f[0], jget(setup, "f0"), &format!("{vid}/f0"));
        seed_fighter(&mut m.f[1], jget(setup, "f1"), &format!("{vid}/f1"));
    }
    apply_match_seed(&mut m, jget(setup, "match"), &format!("{vid}/match"));
    seed_drops(&mut m, jget(setup, "drops"), &format!("{vid}/drops"));
    // The train RECORD: null for the plain step vectors (its seeding + gating
    // is train_parity.rs's domain, P10e). The b7 dummy vectors seed it here
    // ({ dummy, dummyT }) so step()'s dummy-intent override (:81) has a
    // behaviour to synthesize — seed_train mirrors probe_dummy.mjs's seedTrain.
    match jget(setup, "train") {
        J::Null => {}
        other => seed_train(&mut m, other, &format!("{vid}/train")),
    }

    // The constructor's traffic (intro voice/stamp/sfx/emit + startRound) is
    // not part of the step stream; rngBefore IS (speakIntro's one draw).
    hooks.calls.clear();
    assert_eq!(
        m.rng.calls,
        as_num(jget(v, "rngBefore")) as u64,
        "{vid}: rng before step"
    );

    let script = as_arr(jget(v, "script"));
    let frames = as_arr(jget(v, "frames"));
    let mut input = ScriptInput { script, k: 0 };
    // probe_step.mjs:257 — `for (k = 0; k < script.length && !m.over; k++)`.
    let mut k = 0;
    while k < script.len() && !m.over {
        input.k = k;
        m.step(&mut input, &mut hooks);
        let gate_frame = frame_snap(&m, &hooks.calls);
        hooks.calls.clear(); // calls.splice(0)
        check_val(&format!("{vid}/frames[{k}]"), &frames[k], &gate_frame);
        k += 1;
    }
    assert_eq!(
        k,
        frames.len(),
        "{vid}: stepped {k} frames, oracle recorded {}",
        frames.len()
    );
    assert_eq!(
        m.rng.calls,
        as_num(jget(v, "rngAfter")) as u64,
        "{vid}: rng after step"
    );
}

// ------------------------------------------------------------------- tests

/// The oracle: all 14 vectors, every recorded field bit-exact — both
/// fighters' fSnap, the match fields, projectiles/pillars/drops/grasp, the
/// train record and the per-frame call stream, key order included.
#[test]
fn step_matches_oracle() {
    let vectors = load_vectors("step-vectors.jsonl");
    assert_eq!(
        vectors.len(),
        14,
        "step vector count — regenerate probe_step.mjs if this changed"
    );
    for v in &vectors {
        replay_step(v);
    }
}

/// The vector id set is exact (no silent add/drop/rename).
#[test]
fn step_vector_ids_exact() {
    let vectors = load_vectors("step-vectors.jsonl");
    let ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    assert_eq!(
        ids,
        vec![
            "step.intro-fight",
            "step.combat",
            "step.clash",
            "step.freeze-held",
            "step.hitstop",
            "step.slow",
            "step.shake-punch",
            "step.ko",
            "step.drop-land",
            "step.training-rage",
            "step.taunt",
            "step.timeup",
            "step.combo-break",
            "step.grasp-break",
        ],
        "step vector id set"
    );
}

/// Coverage discriminators — each scenario must actually exercise the
/// branch it claims (a vector that silently degrades to neutral would still
/// "pass" the oracle, so these pin the observable that proves the branch ran).
#[test]
fn step_coverage_discriminators() {
    let vectors = load_vectors("step-vectors.jsonl");

    // intro-fight: the ctor state runs the intro -> fight transition. The last
    // frame must be in the fight phase with pf reset past the intro and clock
    // ticking down from the timer.
    let intro = find(&vectors, "step.intro-fight");
    let intro_frames = as_arr(jget(intro, "frames"));
    let last = jget(intro_frames.last().unwrap(), "phase");
    assert_eq!(as_str(last), "fight", "intro-fight must reach the fight phase");
    assert!(
        !as_bool(jget(intro, "seedFighters")),
        "intro-fight must keep the ctor state (seedFighters=false)"
    );

    // combat: p1's heavy must actually CONNECT (the defender leaves idle and
    // takes a hitstun/knockdown reaction) — proves the contact loop + resolveHits.
    let combat = find(&vectors, "step.combat");
    let combat_frames = as_arr(jget(combat, "frames"));
    let hurt = combat_frames.iter().any(|f| {
        let b = jget(f, "b");
        matches!(as_str(jget(b, "state")), "hitstun" | "knockdown" | "down" | "ko")
    });
    assert!(hurt, "combat: p2 must take a hit (contact loop exercised)");

    // ko: f1 starts at hp 1 and must end KO'd with a winner recorded. The KO'd
    // fighter enters 'knockdown' (not the 'ko' State) inside the script window,
    // so the KO is proven by the match-level phase, the recorded winner, and the
    // loser's hp reaching 0.
    let ko = find(&vectors, "step.ko");
    let ko_frames = as_arr(jget(ko, "frames"));
    let ko_phase = ko_frames.iter().any(|f| as_str(jget(f, "phase")) == "ko");
    let ko_winner = ko_frames.iter().any(|f| !matches!(jget(f, "koWinner"), J::Null));
    let hp_zero = ko_frames.iter().any(|f| as_num(jget(jget(f, "b"), "hp")) <= 0.0);
    assert!(
        ko_phase && ko_winner && hp_zero,
        "ko: the match must reach the ko phase with a winner and p2 at 0 hp"
    );

    // taunt: p1's A+B edge must put p1 in the taunt state, then exit back.
    let taunt = find(&vectors, "step.taunt");
    let taunt_frames = as_arr(jget(taunt, "frames"));
    let taunted = taunt_frames
        .iter()
        .any(|f| as_str(jget(jget(f, "a"), "state")) == "taunt");
    assert!(taunted, "taunt: p1 must enter the taunt state");

    // combo-break: the seeded combo [2,0] must reset and fire comboEnd(1).
    let combo = find(&vectors, "step.combo-break");
    let combo_frames = as_arr(jget(combo, "frames"));
    let fired = combo_frames.iter().any(|f| {
        as_arr(jget(f, "calls")).iter().any(|c| {
            matches!(c, J::Arr(items) if matches!(items.first(), Some(J::Str(s)) if s == "comboEnd"))
        })
    });
    assert!(fired, "combo-break: hud.comboEnd must fire");

    // grasp-break: the seeded grasp is broken on the FIRST stepped frame (the
    // defender's A override), so it is never snapshotted as present — the break
    // is proven by the throwBreak popup/emit in the call stream instead.
    let grasp = find(&vectors, "step.grasp-break");
    let grasp_frames = as_arr(jget(grasp, "frames"));
    let threw = grasp_frames.iter().any(|f| {
        as_arr(jget(f, "calls")).iter().any(|c| {
            matches!(c, J::Arr(items)
                if items.iter().any(|it| matches!(it, J::Str(s) if s == "throwBreak" || s == "Throw Break!")))
        })
    });
    assert!(threw, "grasp-break: the throw-break popup/emit must fire");

    // drop-land: the two seeded drops must tick to a landing (t reaches 1).
    let drop = find(&vectors, "step.drop-land");
    let drop_frames = as_arr(jget(drop, "frames"));
    let landed = drop_frames.iter().any(|f| {
        as_arr(jget(f, "drops"))
            .iter()
            .any(|d| as_num(jget(d, "t")) >= 1.0)
    });
    assert!(landed, "drop-land: a drop must reach t=1 (landing)");

    // training-rage: the train record must be present (training='rage') and
    // f0's hp must regen above the seeded 400.
    let train = find(&vectors, "step.training-rage");
    let train_frames = as_arr(jget(train, "frames"));
    assert!(
        !matches!(jget(train_frames.first().unwrap(), "train"), J::Null),
        "training-rage: the train record must exist"
    );
    let hp0 = as_num(jget(jget(train_frames.first().unwrap(), "a"), "hp"));
    assert!(hp0 > 400.0, "training-rage: f0 hp must regen above 400 (got {hp0})");

    // shake-punch: the shake frames must draw rng (rngCalls climbs by 2/frame).
    let shake = find(&vectors, "step.shake-punch");
    let shake_frames = as_arr(jget(shake, "frames"));
    let rng0 = as_num(jget(shake_frames.first().unwrap(), "rngCalls"));
    let rng1 = as_num(jget(shake_frames.get(1).unwrap(), "rngCalls"));
    assert!(rng1 > rng0, "shake-punch: rngCalls must climb during the shake");

    // timeup: pf=119 clock=1 -> the clock hits 0 (timeUp path).
    let timeup = find(&vectors, "step.timeup");
    let timeup_frames = as_arr(jget(timeup, "frames"));
    let clock0 = timeup_frames.iter().any(|f| as_num(jget(f, "clock")) <= 0.0);
    assert!(clock0, "timeup: the clock must reach 0");
}

// ================================================================ dummy (b7)

/// The dummy oracle: all 4 dummy vectors, every recorded field bit-exact.
/// Replays through the SAME harness as the step vectors (replay_step) — the
/// only difference is setup.train carries { dummy, dummyT }, which seed_train
/// applies so step()'s dummy-intent override (:81) fires.
#[test]
fn dummy_matches_oracle() {
    let vectors = load_vectors("dummy-vectors.jsonl");
    assert_eq!(
        vectors.len(),
        4,
        "dummy vector count — regenerate probe_dummy.mjs if this changed"
    );
    for v in &vectors {
        replay_step(v);
    }
}

/// The dummy vector id set is exact (no silent add/drop/rename).
#[test]
fn dummy_vector_ids_exact() {
    let vectors = load_vectors("dummy-vectors.jsonl");
    let ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    assert_eq!(
        ids,
        vec!["dummy.attack", "dummy.block", "dummy.crouch", "dummy.jump"],
        "dummy vector id set"
    );
}

/// Coverage discriminators — each dummy behaviour must actually run (a vector
/// that silently degraded to a neutral p2 would still "pass" the oracle, so
/// these pin the observable that proves the override fired + the behaviour
/// synthesized). The dummy is f[1] (b); p1 (a) stays neutral.
#[test]
fn dummy_coverage_discriminators() {
    let vectors = load_vectors("dummy-vectors.jsonl");

    // attack: the light fires on the first stepped frame (dummyT 0 -> 1, and
    // 1 % 70 === 1), so b must leave idle into the attack state with the light
    // move — proving the synthesised A-press reached the side-2 reader.
    let attack = find(&vectors, "dummy.attack");
    let a_frames = as_arr(jget(attack, "frames"));
    let swung = a_frames.iter().any(|f| {
        let b = jget(f, "b");
        as_str(jget(b, "state")) == "attack" && as_str(jget(b, "move")) == "light"
    });
    assert!(swung, "dummy.attack: the dummy must throw the light (override fired)");

    // block: down HELD with the away direction — b crouches AND its intent
    // carries a horizontal component (intent.x != 0), which the plain crouch
    // behaviour never produces. Proves the < 2.6 proximity guard + away dir.
    let block = find(&vectors, "dummy.block");
    let b_frames = as_arr(jget(block, "frames"));
    let guarded = b_frames.iter().any(|f| {
        let b = jget(f, "b");
        as_str(jget(b, "state")) == "crouch"
            && as_bool(jget(jget(b, "intent"), "down"))
            && as_num(jget(jget(b, "intent"), "x")) != 0.0
    });
    assert!(guarded, "dummy.block: the dummy must crouch-guard with the away direction");

    // crouch: down held with NO direction — b crouches and intent.x stays 0.
    // (Together with block, this pins that the away direction is the only
    // difference between the two behaviours.)
    let crouch = find(&vectors, "dummy.crouch");
    let c_frames = as_arr(jget(crouch, "frames"));
    let sat = c_frames
        .iter()
        .all(|f| {
            let b = jget(f, "b");
            as_str(jget(b, "state")) == "crouch"
                && as_bool(jget(jget(b, "intent"), "down"))
                && as_num(jget(jget(b, "intent"), "x")) == 0.0
        });
    assert!(sat, "dummy.crouch: the dummy must hold crouch with no direction");

    // jump: up is held while dummyT % 150 < 8, launching the jump — b must
    // leave the ground (state jump + y above the floor).
    let jump = find(&vectors, "dummy.jump");
    let j_frames = as_arr(jget(jump, "frames"));
    let airborne = j_frames.iter().any(|f| {
        let b = jget(f, "b");
        as_str(jget(b, "state")) == "jump" && as_num(jget(b, "y")) > 0.0
    });
    assert!(airborne, "dummy.jump: the dummy must leave the ground");

    // dummyT ticks once per stepped frame (the :81 override runs before the
    // freeze/hitstop early returns) — pinned on the block vector's first two.
    let dts: Vec<f64> = b_frames
        .iter()
        .take(2)
        .map(|f| as_num(jget(jget(f, "train"), "dummyT")))
        .collect();
    assert_eq!(dts, vec![1.0, 2.0], "dummy.block: dummyT must tick 1 then 2");
}

// ------------------------------------------------------------------ U2: AI

const AI_IDS: [&str; 9] = [
    "ai.cpu-cpu.full-a",
    "ai.cpu-cpu.full-b",
    "ai.cpu-cpu.keepaway-power",
    "ai.cpu-cpu.rush-keepaway",
    "ai.cpu2.vs-turtle",
    "ai.cpu1.vs-masher",
    "ai.cpu-cpu.rage",
    "ai.cpu2.urgent",
    "ai.cpu-cpu.super",
];

/// U2 — the CPU opponent (js/ai.js) inside Match.step, frame-for-frame:
/// fighters, the shared rng count, the calls stream, AND each AI's decision
/// state + returned intent (probe_ai.mjs `aiSnap`). ADR-012: one whiffed
/// trackingStrike changes full-a from frame 296. Only the fields predicted by
/// the independent guard rule in fixtures/ai-reengagement-reference.mjs move.
#[test]
fn ai_matches_oracle() {
    let mut vectors = load_vectors("ai-vectors.jsonl");
    assert_eq!(vectors.len(), AI_IDS.len(), "frozen AI vector count");
    let edits = load_vectors("fixtures/ai-reengagement-step.jsonl");
    let (header, runs) = edits.split_first().unwrap();
    let v = &mut vectors[0];
    assert_eq!(as_str(jget(v, "id")), "ai.cpu-cpu.full-a");
    check_val("native step delta id", jget(v, "id"), jget(header, "id"));
    *field_mut(v, "rngAfter") = jget(header, "rngAfter").clone();
    let J::Arr(frames) = field_mut(v, "frames") else { panic!("expected frames") };
    let guard = |frame: &J| as_num(jget(&as_arr(jget(frame, "ai"))[0], "guardT"));
    assert_eq!(guard(&frames[296]), 24.0, "frozen Rensei keeps walking back");
    for run in runs {
        let first = as_num(jget(run, "first")) as usize;
        assert!(first >= 296, "the prefix still belongs to the frozen oracle");
        for (i, value) in as_arr(jget(run, "values")).iter().enumerate() {
            let mut slot = &mut frames[first + i];
            for key in as_arr(jget(run, "path")) {
                slot = match key {
                    J::Str(k) => field_mut(slot, k),
                    J::Num(k) => match slot {
                        J::Arr(xs) => &mut xs[*k as usize],
                        _ => panic!("expected array at index {k}"),
                    },
                    _ => panic!("bad step delta path: {key:?}"),
                };
            }
            *slot = value.clone();
        }
    }
    assert_eq!(guard(&frames[296]), 0.0, "Rensei releases the whiff guard");
    assert_eq!(as_str(jget(jget(&frames[296], "a"), "move")), "iaistrike");
    for v in &vectors {
        replay_step(v);
    }
}

fn field_mut<'a>(obj: &'a mut J, key: &str) -> &'a mut J {
    let J::Obj(fields) = obj else { panic!("expected object for {key}") };
    &mut fields.iter_mut().find(|(k, _)| k == key).unwrap().1
}

#[test]
fn ai_vector_ids_exact() {
    let vectors = load_vectors("ai-vectors.jsonl");
    let ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    assert_eq!(ids, AI_IDS.to_vec(), "ai vector id set");
}

/// Coverage discriminators — the vectors must actually exercise the branches
/// the gate claims (a CPU that silently idled would still match an idle
/// oracle). Counted over every AI side of every frame.
#[test]
fn ai_coverage_discriminators() {
    let vectors = load_vectors("ai-vectors.jsonl");
    let (mut btn, mut sup, mut flank, mut queued, mut evade, mut depth, mut hold_down) = (0, 0, 0, 0, 0, 0, 0);
    let mut max_op_blocks = 0.0_f64;
    let mut ctor_draws = true;
    for v in &vectors {
        let cpu = as_arr(jget(v, "cpu"));
        let n_cpu = cpu.iter().filter(|c| as_bool(c)).count() as f64;
        // the ctor draws once per AI (style, ai.js:18) — plus speakIntro's one
        ctor_draws &= as_num(jget(v, "rngBefore")) == n_cpu + 1.0;
        for f in as_arr(jget(v, "frames")) {
            for a in as_arr(jget(f, "ai")) {
                if matches!(a, J::Null) {
                    continue;
                }
                max_op_blocks = max_op_blocks.max(as_num(jget(a, "opBlocks")));
                if !matches!(jget(a, "flankZ"), J::Null) {
                    flank += 1;
                }
                if !matches!(jget(a, "queued"), J::Null) {
                    queued += 1;
                }
                if let J::Obj(h) = jget(a, "hold") {
                    if h.len() == 2 {
                        hold_down += 1;
                    }
                }
                let last = jget(a, "last");
                if matches!(last, J::Null) {
                    continue;
                }
                if !matches!(jget(last, "btn"), J::Null) {
                    btn += 1;
                }
                if as_bool(jget(last, "superReq")) {
                    sup += 1;
                }
                if as_bool(jget(last, "evade")) {
                    evade += 1;
                }
                if !matches!(jget(last, "depth"), J::Null) {
                    depth += 1;
                }
            }
        }
    }
    assert!(ctor_draws, "rngBefore must be 1 (speakIntro) + one style draw per AI");
    assert!(btn > 20, "AI pressed buttons ({btn})");
    assert!(sup > 0, "the Rage super branch fired ({sup})");
    assert!(flank > 0, "a flank was taken ({flank})");
    assert!(queued > 0, "an action was queued ({queued})");
    assert!(evade > 0, "an evade was chosen ({evade})");
    assert!(depth > 0, "a depth step was chosen ({depth})");
    assert!(hold_down > 0, "a sit-in-guard hold carried down ({hold_down})");
    assert!(max_op_blocks >= 2.0, "noteBlock counted blocks ({max_op_blocks})");
}

// ------------------------------------------------------------- U2: AI soak

/// FNV-1a 32 over f64 bit patterns — probe_ai_soak.mjs's `frameHash`
/// primitives, byte for byte (tags: 1 num, 2 str, 3/4 bool, 0xff null).
struct Fnv(u32);
impl Fnv {
    fn byte(&mut self, b: u8) {
        self.0 = (self.0 ^ b as u32).wrapping_mul(16777619);
    }
    fn num(&mut self, v: f64) {
        self.byte(1);
        let v = if v == 0.0 { 0.0 } else { v };
        for b in v.to_bits().to_le_bytes() {
            self.byte(b);
        }
    }
    fn nul(&mut self) {
        self.byte(0xff);
    }
    fn str(&mut self, t: &str) {
        self.byte(2);
        for c in t.encode_utf16() {
            self.byte((c & 0xff) as u8);
        }
        self.byte(0);
    }
    fn bool(&mut self, v: bool) {
        self.byte(if v { 3 } else { 4 });
    }
}

/// Neutral pads on both sides (both sides are CPU; readHumans skips them).
struct NoInput;
impl InputSource for NoInput {
    fn pressed(&mut self, _player: i32, _btn: &str) -> bool {
        false
    }
    fn cur(&mut self, _player: i32) -> RawPad {
        RawPad::default()
    }
}

fn soak_frame_hash(h: &mut Fnv, m: &Match, calls: &[J]) {
    h.num(m.rng.calls as f64);
    h.num(m.pf);
    h.str(m.phase);
    h.num(m.round);
    h.num(m.clock);
    h.num(m.hitstop);
    h.bool(m.over);
    for f in &m.f {
        for v in [f.x, f.y, f.z, f.vx, f.vy, f.vz, f.facing, f.hp, f.rage, f.rage_t, f.sf, f.mf, f.stun, f.wins] {
            h.num(v);
        }
        h.str(f.state.as_str());
        match &f.move_ {
            Some(mv) => h.str(mv.name),
            None => h.nul(),
        }
    }
    h.num(m.projectiles.len() as f64);
    for p in &m.projectiles {
        h.num(p.x);
        h.num(p.z);
    }
    for a in &m.ai {
        let Some(a) = a else {
            h.nul();
            continue;
        };
        let v = a.view();
        for x in [v.hold_t, v.guard_t, v.op_blocks, v.super_cd, v.grasp_walk, v.lateral_read] {
            h.num(x);
        }
        match v.flank_z {
            Some(z) => h.num(z),
            None => h.nul(),
        }
        let Some(r) = v.last else {
            h.nul();
            continue;
        };
        h.num(r.x);
        h.bool(r.up);
        h.bool(r.down);
        match r.btn {
            Some(b) => h.str(b),
            None => h.nul(),
        }
        match r.motion {
            Some(b) => h.str(b),
            None => h.nul(),
        }
        h.num(r.strength);
        h.num(r.dash);
        h.bool(r.super_req);
        h.bool(r.evade);
        match r.depth {
            Some(d) => h.num(d),
            None => h.nul(),
        }
    }
    h.num(calls.len() as f64);
    for c in calls {
        let J::Arr(parts) = c else { panic!("call is not an array") };
        let kind = as_str(&parts[0]);
        h.str(kind);
        if kind == "sfx" {
            h.str(as_str(&parts[1]));
        }
    }
}

/// Original 30 matchups, same 9000-frame cap. Keep the frozen JS checkpoints
/// through the fork; require the independent reference's exact RNG and rolling
/// hash at every subsequent checkpoint, including the last (often partial) one.
#[test]
fn ai_soak_matches_oracle() {
    let mut vectors = load_vectors("ai-soak-vectors.jsonl");
    assert_eq!(vectors.len(), 30, "frozen soak vector count");
    let deltas = load_vectors("fixtures/ai-reengagement-soak.jsonl");
    let mut changed = std::collections::HashSet::new();
    for delta in &deltas {
        let id = as_str(jget(delta, "id"));
        assert!(changed.insert(id), "duplicate soak delta: {id}");
        let v = vectors.iter_mut().find(|v| as_str(jget(v, "id")) == id).unwrap();
        for key in ["frames", "over", "wins"] {
            *field_mut(v, key) = jget(delta, key).clone();
        }
        let first = as_num(jget(delta, "first")) as usize;
        let J::Arr(cps) = field_mut(v, "checkpoints") else { panic!("expected checkpoints") };
        assert!(first < cps.len(), "{id}: fork outside the baseline");
        cps.truncate(first);
        cps.extend_from_slice(as_arr(jget(delta, "suffix")));
    }
    assert_eq!(changed.len(), 17, "13 entire soaks still use the frozen oracle");
    let mut total = 0usize;
    for v in &vectors {
        let vid = as_str(jget(v, "id")).to_string();
        let mut opts = MatchOpts::new(as_str(jget(v, "p1")), as_str(jget(v, "p2")), as_num(jget(v, "seed")) as u32);
        opts.difficulty = as_num(jget(v, "difficulty"));
        opts.cpu1 = true;
        opts.cpu2 = true;
        let mut hooks = RecHooks::default();
        let mut m = Match::new(&mut hooks, opts);
        hooks.calls.clear();
        assert_eq!(m.rng.calls as f64, as_num(jget(v, "rngBefore")), "{vid}: rng before");
        let max = as_num(jget(v, "maxFrames")) as usize;
        let cps = as_arr(jget(v, "checkpoints"));
        let expected_frames = as_num(jget(v, "frames")) as usize;
        assert_eq!(cps.len(), expected_frames.div_ceil(50), "{vid}: checkpoint count");
        for (i, cp) in cps.iter().enumerate() {
            let frame = ((i + 1) * 50).min(expected_frames) - 1;
            assert_eq!(as_num(&as_arr(cp)[0]), frame as f64, "{vid}: missing checkpoint");
        }
        let mut ci = 0;
        let mut h = Fnv(0x811c9dc5);
        let mut input = NoInput;
        let mut k = 0usize;
        while k < max && !m.over {
            m.step(&mut input, &mut hooks);
            soak_frame_hash(&mut h, &m, &hooks.calls);
            hooks.calls.clear();
            if ci < cps.len() && as_num(&as_arr(&cps[ci])[0]) as usize == k {
                let cp = as_arr(&cps[ci]);
                assert_eq!(m.rng.calls as f64, as_num(&cp[1]), "{vid}: rngCalls at frame {k}");
                assert_eq!(h.0 as f64, as_num(&cp[2]), "{vid}: state hash diverged in frames {}..={k}", k.saturating_sub(49));
                ci += 1;
            }
            k += 1;
        }
        assert_eq!(k as f64, as_num(jget(v, "frames")), "{vid}: frame count");
        assert_eq!(ci, cps.len(), "{vid}: every checkpoint visited");
        assert_eq!(m.over, as_bool(jget(v, "over")), "{vid}: match over");
        let wins = as_arr(jget(v, "wins"));
        assert_eq!([m.f[0].wins, m.f[1].wins], [as_num(&wins[0]), as_num(&wins[1])], "{vid}: wins");
        total += k;
    }
    assert!(total > 150_000, "soak covers {total} frames");
}
