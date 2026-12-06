//! match_parity.rs — U1-P6 Match-skeleton gate.
//!
//! Oracle: `node rust/tools/probe_match.mjs` imports the REAL js/game.js Match
//! + js/roster.js, constructs matches with the record-sim ctx stub surface, and
//! emits tests/match-vectors.jsonl — one vector per scenario capturing the
//! post-construction state and the ordered MatchHooks call stream.
//!
//! This gate rebuilds each scenario with the Rust port (matchsim.rs) and a
//! recording MatchHooks sink, then compares:
//!   - rng.calls (the shared stream — speakIntro draws exactly once),
//!   - every Match field the constructor/startRound set,
//!   - both fighter snapshots (reset placement: x ±2.2, state intro, facing ±1),
//!   - the call stream (victoryOff → stamp → sfx → voice → emit) by structure,
//!     numbers by to_bits().
//!
//! It pins the two parity-critical intro behaviours: the Yasurugi single-line
//! case (voice index always 0, mult 1) vs the normal case (mult 2), and the
//! replyFrame/fightFrame math off the voice length (seconds ?? 0).
//!
//! Regenerate after ANY change to js/game.js, js/roster.js or js/fighter.js.

use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};

// ---------------------------------------------------------------- JSON reader

#[derive(Debug, Clone)]
enum J {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Arr(Vec<J>),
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
                    // \uXXXX — decode a BMP code point (the stamp numeral 壱)
                    let hex = std::str::from_utf8(&b[i + 1..i + 5]).unwrap();
                    let cp = u32::from_str_radix(hex, 16).unwrap();
                    s.push(char::from_u32(cp).unwrap());
                    i += 5; // skip \u + the 4 hex digits
                }
                other => {
                    s.push(other as char);
                    i += 1;
                }
            }
        } else {
            // Decode a whole UTF-8 character. The JSONL is UTF-8 (Node's
            // JSON.stringify does not escape non-ASCII) and the round stamp
            // carries multi-byte numerals (壱 U+58F1); pushing single bytes
            // would mangle them into Latin-1.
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

/// Structural J equality (numbers by to_bits, strings/bools by value).
fn j_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Num(x), J::Num(y)) => num_eq(*x, *y),
        (J::Str(x), J::Str(y)) => x == y,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Null, J::Null) => true,
        (J::Arr(x), J::Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| j_eq(p, q)),
        (J::Obj(x), J::Obj(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|((k1, v1), (k2, v2))| k1 == k2 && j_eq(v1, v2))
        }
        _ => false,
    }
}

// ------------------------------------------------------- recording hook sink

/// MatchHooks that records every call as a J array (name + scalar args), the
/// Rust mirror of the probe's recording ctx. `voice_return` is the configured
/// audio.voice length (None = JS undefined => speakIntro coalesces to 0).
#[derive(Default)]
struct RecMatchHooks {
    calls: Vec<J>,
    voice_return: Option<f64>,
}

impl RecMatchHooks {
    fn push(&mut self, call: Vec<J>) {
        self.calls.push(J::Arr(call));
    }
}

impl MatchHooks for RecMatchHooks {
    fn voice(&mut self, id: &str, line: &str, side: i32, chance: f64, index: Option<f64>) -> Option<f64> {
        self.push(vec![
            J::Str("voice".into()),
            J::Str(id.into()),
            J::Str(line.into()),
            J::Num(side as f64),
            J::Num(chance),
            index.map_or(J::Null, J::Num),
        ]);
        self.voice_return
    }
    fn sfx(&mut self, name: &str) {
        self.push(vec![J::Str("sfx".into()), J::Str(name.into())]);
    }
    fn stamp(&mut self, big: &str, small: &str) {
        self.push(vec![J::Str("stamp".into()), J::Str(big.into()), J::Str(small.into())]);
    }
    fn victory_off(&mut self) {
        self.push(vec![J::Str("victoryOff".into())]);
    }
    fn emit(&mut self, payload: EmitPayload) {
        let kind = payload.kind();
        match payload {
            EmitPayload::RoundStart { round } => {
                self.push(vec![J::Str("emit".into()), J::Str(kind.into()), J::Num(round)]);
            }
            EmitPayload::Ko { winner, loser, is_super } => {
                self.push(vec![
                    J::Str("emit".into()),
                    J::Str(kind.into()),
                    J::Obj(vec![
                        ("winner".into(), J::Str(winner)),
                        ("loser".into(), J::Str(loser)),
                        ("super".into(), J::Bool(is_super)),
                    ]),
                ]);
            }
            EmitPayload::Super { fighter, move_name } => {
                self.push(vec![
                    J::Str("emit".into()),
                    J::Str(kind.into()),
                    J::Obj(vec![
                        ("fighter".into(), J::Str(fighter)),
                        ("move".into(), J::Str(move_name)),
                    ]),
                ]);
            }
            EmitPayload::MatchEnd { winner, side, p1_wins, p2_wins, p1_hp, p2_hp, rounds } => {
                self.push(vec![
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
                ]);
            }
            EmitPayload::Clash => {
                self.push(vec![J::Str("emit".into()), J::Str(kind.into()), J::Obj(vec![])]);
            }
            // Hit is never emitted by the method under test — exhaustiveness arm.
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
            EmitPayload::Hit { .. } => {}
        }
    }
    fn popup(&mut self, side: i32, text: &str, color: u32) {
        self.push(vec![
            J::Str("popup".into()),
            J::Num(side as f64),
            J::Str(text.into()),
            J::Num(color as f64),
        ]);
    }
    fn announce(&mut self, text: &str, kind: &str) {
        self.push(vec![J::Str("announce".into()), J::Str(text.into()), J::Str(kind.into())]);
    }
    fn flash(&mut self, amount: f64) {
        self.push(vec![J::Str("flash".into()), J::Num(amount)]);
    }
    fn duck(&mut self, level: f64, sec: f64) {
        self.push(vec![J::Str("duck".into()), J::Num(level), J::Num(sec)]);
    }
    fn cut_in(&mut self, fighter_id: &str, move_name: &str) {
        self.push(vec![J::Str("cutIn".into()), J::Str(fighter_id.into()), J::Str(move_name.into())]);
    }
    fn victory(&mut self, fighter_id: &str, quote: Option<&str>, perfect: bool) {
        self.push(vec![
            J::Str("victory".into()),
            J::Str(fighter_id.into()),
            quote.map_or(J::Null, |q| J::Str(q.to_string())),
            J::Bool(perfect),
        ]);
    }
    fn wipe(&mut self) {
        self.push(vec![J::Str("wipe".into())]);
    }
}

// ---------------------------------------------------------------- comparison

fn check_fighter(ctx: &str, snap: &J, f: &rokugan_sim::fighter::Fighter) {
    check_num(ctx, "x", as_num(jget(snap, "x")), f.x);
    check_num(ctx, "y", as_num(jget(snap, "y")), f.y);
    check_num(ctx, "z", as_num(jget(snap, "z")), f.z);
    check_num(ctx, "vx", as_num(jget(snap, "vx")), f.vx);
    check_num(ctx, "vy", as_num(jget(snap, "vy")), f.vy);
    check_num(ctx, "vz", as_num(jget(snap, "vz")), f.vz);
    check_num(ctx, "facing", as_num(jget(snap, "facing")), f.facing);
    assert_eq!(as_str(jget(snap, "state")), f.state.as_str(), "{ctx}: state");
    check_num(ctx, "sf", as_num(jget(snap, "sf")), f.sf);
    check_num(ctx, "mf", as_num(jget(snap, "mf")), f.mf);
    check_num(ctx, "hp", as_num(jget(snap, "hp")), f.hp);
    check_num(ctx, "maxHp", as_num(jget(snap, "maxHp")), f.max_hp);
    check_num(ctx, "wins", as_num(jget(snap, "wins")), f.wins);
    check_num(ctx, "rage", as_num(jget(snap, "rage")), f.rage);
    check_num(ctx, "rageT", as_num(jget(snap, "rageT")), f.rage_t);
    check_num(ctx, "stun", as_num(jget(snap, "stun")), f.stun);
    check_num(ctx, "focus", as_num(jget(snap, "focus")), f.focus);
}

fn replay(vector: &J) {
    let id = as_str(jget(vector, "id"));
    let p1 = as_str(jget(vector, "p1"));
    let p2 = as_str(jget(vector, "p2"));
    let seed = as_num(jget(vector, "seed")) as u32;
    let rounds = as_num(jget(vector, "rounds"));
    let voice_secs = match jget(vector, "voiceSecs") {
        J::Null => None,
        other => Some(as_num(other)),
    };

    let mut opts = MatchOpts::new(p1, p2, seed);
    opts.rounds = rounds;
    let mut hooks = RecMatchHooks { calls: Vec::new(), voice_return: voice_secs };
    let m = Match::new(&mut hooks, opts);

    // RNG consumption: speakIntro draws exactly once at construction.
    assert_eq!(m.rng.calls, as_num(jget(vector, "rngCalls")) as u64, "{id}: rngCalls");
    assert_eq!(m.phase, as_str(jget(vector, "phase")), "{id}: phase");
    check_num(id, "pf", as_num(jget(vector, "pf")), m.pf);
    check_num(id, "clock", as_num(jget(vector, "clock")), m.clock);
    check_num(id, "replyFrame", as_num(jget(vector, "replyFrame")), m.reply_frame);
    check_num(id, "fightFrame", as_num(jget(vector, "fightFrame")), m.fight_frame);
    assert_eq!(as_bool(jget(vector, "firstBlood")), m.first_blood, "{id}: firstBlood");
    assert_eq!(as_bool(jget(vector, "over")), m.over, "{id}: over");
    check_num(id, "round", as_num(jget(vector, "round")), m.round);
    check_num(id, "camX", as_num(jget(vector, "camX")), m.cam_x);
    check_num(id, "camZ", as_num(jget(vector, "camZ")), m.cam_z);
    check_num(id, "camDepth", as_num(jget(vector, "camDepth")), m.cam_depth);
    let combo = as_arr(jget(vector, "combo"));
    assert_eq!(combo.len(), 2, "{id}: combo length");
    check_num(id, "combo[0]", as_num(&combo[0]), m.combo[0]);
    check_num(id, "combo[1]", as_num(&combo[1]), m.combo[1]);

    check_fighter(&format!("{id}.a"), jget(vector, "a"), &m.f[0]);
    check_fighter(&format!("{id}.b"), jget(vector, "b"), &m.f[1]);

    // Call stream, in order.
    let want = as_arr(jget(vector, "calls"));
    assert_eq!(want.len(), hooks.calls.len(), "{id}: call count (want {} got {})", want.len(), hooks.calls.len());
    for (i, (w, g)) in want.iter().zip(hooks.calls.iter()).enumerate() {
        assert!(j_eq(w, g), "{id}: call[{i}] mismatch:\n  want {w:?}\n  got  {g:?}");
    }
}

fn load_vectors() -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/match-vectors.jsonl");
    let text = std::fs::read_to_string(path).expect("read match-vectors.jsonl (run: node rust/tools/probe_match.mjs > rust/crates/sim/tests/match-vectors.jsonl)");
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

#[test]
fn match_construction_matches() {
    let vectors = load_vectors();
    // 9 scenarios: Yasurugi single-line (mult 1) vs normal (mult 2), the
    // replyFrame/fightFrame math off voice length, a second seed, and both
    // side placements for Yasurugi.
    assert!(vectors.len() >= 9, "only {} match vectors — regenerate", vectors.len());
    let mut yasurugi_side1 = 0;
    let mut yasurugi_side2 = 0;
    for v in &vectors {
        if as_str(jget(v, "p1")) == "yasurugi" {
            yasurugi_side1 += 1;
        }
        if as_str(jget(v, "p2")) == "yasurugi" {
            yasurugi_side2 += 1;
        }
        replay(v);
    }
    assert!(yasurugi_side1 >= 1 && yasurugi_side2 >= 1, "need Yasurugi on both sides (got {yasurugi_side1}/{yasurugi_side2})");
}

#[test]
fn speak_intro_index_pins_yasurugi_mult() {
    // The voice call's 5th arg is the intro gesture index: floor(rng * mult),
    // mult = 1 for Yasurugi (one line) else 2. Yasurugi vectors must all carry
    // index 0; the recorded non-Yasurugi index proves the mult-2 branch ran.
    let vectors = load_vectors();
    for v in &vectors {
        let id = as_str(jget(v, "id"));
        let p1 = as_str(jget(v, "p1"));
        let calls = as_arr(jget(v, "calls"));
        let voice = calls.iter().find(|c| {
            matches!(c, J::Arr(a) if a.first().map(|n| matches!(n, J::Str(s) if s == "voice")).unwrap_or(false))
        });
        let voice = voice.unwrap_or_else(|| panic!("{id}: no voice call"));
        let args = as_arr(voice);
        assert_eq!(args.len(), 6, "{id}: voice call arity");
        let index = as_num(&args[5]);
        if p1 == "yasurugi" {
            assert!(num_eq(index, 0.0), "{id}: Yasurugi index must be 0 (single line), got {index}");
        }
        // call = [name, id, line, side, chance, index]: line args[2], side args[3], chance args[4]
        assert_eq!(as_str(&args[2]), "intro", "{id}: voice line");
        assert!(num_eq(as_num(&args[3]), 1.0), "{id}: voice side");
        assert!(num_eq(as_num(&args[4]), 1.0), "{id}: voice chance");
    }
}