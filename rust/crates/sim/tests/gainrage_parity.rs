//! gainrage_parity.rs — U1-P7 gate: Match::gain_rage (game.js:441-448).
//!
//! Oracle: `node rust/tools/probe_gainrage.mjs` imports the REAL js/game.js
//! Match + js/roster.js over the record-sim ctx stub surface, constructs a
//! match, plants a fighter's rage/rageT directly, calls gainRage(f, amount)
//! once and records the post-call rage state + the ordered hook call stream
//! (calls cleared after construction so the stream belongs to gainRage alone).
//!
//! gainRage(f, amount):
//!   if (f.raging) return;                    // rageT > 0 -> no-op
//!   f.rage = Math.min(100, f.rage + amount);
//!   if (f.rage < 100) return;                // below threshold -> no rage
//!   f.rageT = 600;
//!   this.popup(f, '怒り RAGE', 0xff3020);     // hud.popup(side, text, color)
//!   this.audio.sfx('rage');
//!   this.audio.voice(f.def.id, 'rage', f.side); // chance=1, index=undefined
//!   this.input.rumble(f.side, 0.9, 400);     // haptics — DROPPED (not recorded)
//!
//! gainRage draws NO rng, so rngBefore === rngAfter in every vector. The Rust
//! port drops input.rumble, so the probe's input.rumble stub is a no-op and the
//! recorded `calls` stream holds only popup/sfx/voice — exactly what the port
//! emits. The gate rebuilds each scenario with the Rust port (matchsim.rs) and
//! compares, numbers by to_bits():
//!   - below-threshold (rage + amount < 100): rage climbs, rageT stays 0, no calls.
//!   - already-raging (rageT > 0): early return — rage/rageT untouched, no calls.
//!   - arm (rage reaches 100): rage clamps to 100, rageT = 600, then
//!     popup(side, '怒り RAGE', 0xff3020) + sfx('rage') + voice(id, 'rage', side,
//!     1, None) in source order.
//!   - boundary: rage already 100 with rageT 0 and amount 0 re-arms (rage < 100
//!     is false at exactly 100).
//!   - both sides: side 1 (p1 natsuko) and side 2 (p2 akuro) carry the right
//!     popup side + voice id.
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};

// ---------------------------------------------------------------- JSON reader
// Copied from kostep_parity.rs (P10d gate) — the gainrage vectors carry the
// calls array-of-arrays, so Arr + the scalar variants are all needed.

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

/// Deep equality for recorded hook calls. Numbers compare by to_bits(); strings
/// byte-for-byte (this is what pins the 怒り RAGE literal across the round trip).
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
/// pushes, so the gate compares the streams element-for-element. gainRage
/// reaches popup/sfx/voice directly; the other nine sinks are implemented (the
/// trait requires them) but never reached — if gainRage ever grew a call into
/// one, the probe would record it and the streams would mismatch, surfacing the
/// change. voice returns None (the record-sim harness stub returns undefined);
/// gainRage ignores the return.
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

fn load_vectors(name: &str) -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

// ------------------------------------------------------------------- the gate

#[test]
fn gainrage_matches_oracle() {
    let vectors = load_vectors("gainrage-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        n += 1;
        let id = as_str(jget(v, "id")).to_string();
        let ctx = id.as_str();
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let seed = as_num(jget(v, "seed")) as u32;
        let f_idx = as_num(jget(v, "fIdx")) as usize;
        let rage_pre = as_num(jget(v, "ragePre"));
        let rage_t_pre = as_num(jget(v, "rageTPre"));
        let amount = as_num(jget(v, "amount"));

        let mut hooks = RecHooks::default();
        let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, seed));
        // plant the pre-call rage state, mirroring the probe's scenario().
        m.f[f_idx].rage = rage_pre;
        m.f[f_idx].rage_t = rage_t_pre;
        // The constructor's traffic is not part of the gainRage stream — the
        // probe clears `calls` before gainRage too.
        hooks.calls.clear();
        assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{ctx}: rng before gain_rage");

        m.gain_rage(f_idx, amount, &mut hooks);

        // --- post-call rage state
        check_num(ctx, "rage", as_num(jget(v, "rage")), m.f[f_idx].rage);
        check_num(ctx, "rageT", as_num(jget(v, "rageT")), m.f[f_idx].rage_t);
        check_num(ctx, "side", as_num(jget(v, "side")), m.f[f_idx].side as f64);
        check_str(ctx, "fighterId", as_str(jget(v, "fighterId")), m.f[f_idx].def.id);
        // --- stream safety: gainRage draws no rng.
        assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{ctx}: rng after gain_rage");

        // --- the hook call stream, in source order
        let expected = jget(v, "calls");
        assert!(
            jcmp(expected, &J::Arr(hooks.calls.clone())),
            "{ctx}: calls mismatch\n  expected {expected:?}\n  got      {:?}",
            hooks.calls
        );
    }
    assert_eq!(n, 9, "gainrage vector count");
}

#[test]
fn gainrage_coverage() {
    let vectors = load_vectors("gainrage-vectors.jsonl");
    assert_eq!(vectors.len(), 9, "total gainrage vector count");

    let fires = |v: &&J| !as_arr(jget(v, "calls")).is_empty();
    let fire = vectors.iter().filter(|v| fires(v)).count();
    let nocall = vectors.iter().filter(|v| !fires(v)).count();
    assert_eq!(fire, 5, "arm vector count");
    assert_eq!(nocall, 4, "no-call vector count");

    // The already-raging no-op is the only one with rageT > 0 pre-call.
    let raging_noop = vectors
        .iter()
        .filter(|v| !fires(v) && as_num(jget(v, "rageTPre")) > 0.0)
        .count();
    assert_eq!(raging_noop, 1, "already-raging no-op count");
    // Below-threshold no-ops: rageT pre == 0 and rage stays < 100 post.
    let below = vectors
        .iter()
        .filter(|v| !fires(v) && as_num(jget(v, "rageTPre")) == 0.0 && as_num(jget(v, "rage")) < 100.0)
        .count();
    assert_eq!(below, 3, "below-threshold no-op count");

    // Every arm vector: rage == 100, rageT == 600, calls == [popup, sfx, voice].
    for v in vectors.iter().filter(|v| fires(v)) {
        let ctx = as_str(jget(v, "id"));
        check_num(ctx, "rage", 100.0, as_num(jget(v, "rage")));
        check_num(ctx, "rageT", 600.0, as_num(jget(v, "rageT")));
        let names: Vec<&str> = as_arr(jget(v, "calls")).iter().map(|c| as_str(&as_arr(c)[0])).collect();
        assert_eq!(names, vec!["popup", "sfx", "voice"], "{ctx}: arm call names");
    }

    // Both sides exercised: exactly one vector carries side 2 (gr.side2).
    let side2 = vectors.iter().filter(|v| as_num(jget(v, "side")) == 2.0).count();
    assert_eq!(side2, 1, "side-2 vector count");

    // The clamp vector proves rage caps at 100 (90 + 50 -> 100, not 140).
    let clamp = vectors.iter().find(|v| as_str(jget(v, "id")) == "gr.clamp").expect("gr.clamp");
    check_num("gr.clamp", "rage", 100.0, as_num(jget(clamp, "rage")));

    // The CJK popup literal survives the round trip byte-for-byte.
    let rage_popup = vectors.iter().any(|v| {
        as_arr(jget(v, "calls")).iter().any(|c| {
            let c = as_arr(c);
            as_str(&c[0]) == "popup" && as_str(&c[2]) == "怒り RAGE"
        })
    });
    assert!(rage_popup, "怒り RAGE popup must be present");

    // gainRage draws no rng: rngBefore === rngAfter in every vector.
    assert!(
        vectors.iter().all(|v| as_num(jget(v, "rngBefore")) == as_num(jget(v, "rngAfter"))),
        "gainRage must not draw rng"
    );
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("gainrage-vectors.jsonl");
    assert_eq!(vectors.len(), 9, "total gainrage vector count");
    // Every id is unique — a duplicate would silently double-count a scenario.
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
}