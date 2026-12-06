//! superflash_parity.rs — U1-P10b gate: Match::super_flash (game.js:543-549).
//!
//! Oracle: `node rust/tools/probe_superflash.mjs` imports the REAL js/game.js
//! Match + js/roster.js over the record-sim ctx stub surface, constructs a
//! match, plants a pre-call freeze, calls superFlash(f, sp) and records the
//! post-call state + the ordered hook call stream (calls cleared after
//! construction so the stream belongs to superFlash alone).
//!
//! The gate rebuilds each scenario with the Rust port (matchsim.rs) and
//! compares, numbers by to_bits():
//!   - freeze = 48 (game.js:544). The freeze-overwrite vector plants freeze=60
//!     (> 48) so the result MUST come back as exactly 48 — a max(freeze, 48)
//!     port would keep 60 and this gate fails it. That pins plain assignment.
//!   - the caster is strictly read-only: the full snap (x/y/z/v*/facing/state/
//!     sf/mf/hp/maxHp/wins/rage/rageT/stun/focus/moveNull) matches its
//!     post-construction value, proving superFlash writes nothing to the
//!     fighter (the rage reset at fighter.js:282 belongs to move construction,
//!     not this method).
//!   - stream safety: superFlash draws NO rng (rngAfter === rngBefore === 1).
//!   - the four-call presentation stream in source order: cutIn (def.id,
//!     sp.name), sfx 'superFlash', duck .35/1.1, emit 'super' {fighter, move}.
//!   - cutIn's fighter id and emit's `fighter`/`move` all carry sp.name / the
//!     caster's def.id — the two real-roster vectors pin the em-dash name
//!     ('Veil of Spirits — Twin Whirl', U+2014), exercising the gate's UTF-8
//!     string parser on a non-ASCII hook argument.
//!
//! fx.ring (:547) is render-only and emits no call (its absence from the
//! stream is the pin).
//!
//! Regenerate after ANY change to js/game.js, js/roster.js or js/fighter.js.

use rokugan_sim::fighter::Fighter;
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};

// ---------------------------------------------------------------- JSON reader
// Copied from ko_parity.rs (P10a gate) — the superflash vectors carry the calls
// array-of-arrays AND the emit payload object, so both Arr and Obj are needed.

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

/// Deep equality for recorded hook calls. Objects compare in field order —
/// both sides build the emit payload {fighter, move} in the JS literal's order
/// (game.js:548), so order-sensitive comparison is the stricter, faithful
/// check. Numbers compare by to_bits().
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
/// pushes, so the gate compares the streams element-for-element. cut_in IS
/// recorded here (superFlash's whole point); voice returns None (the record-sim
/// harness stub returns undefined); superFlash ignores the return.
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
    fn victory(&mut self, _fighter_id: &str, _quote: Option<&str>, _perfect: bool) {}
    fn wipe(&mut self) {}
}

fn load_vectors(name: &str) -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

// ------------------------------------------------------------- snap compare

/// Compare the caster snapshot. superFlash writes NOTHING to the fighter, so
/// every field must match its post-construction value — this is the read-only
/// proof. (No visualGroundKO: the probe's superflash snap omits it, since
/// superFlash never touches it.)
fn compare_caster_snap(ctx: &str, snap: &J, f: &Fighter) {
    check_num(ctx, "x", as_num(jget(snap, "x")), f.x);
    check_num(ctx, "y", as_num(jget(snap, "y")), f.y);
    check_num(ctx, "z", as_num(jget(snap, "z")), f.z);
    check_num(ctx, "vx", as_num(jget(snap, "vx")), f.vx);
    check_num(ctx, "vy", as_num(jget(snap, "vy")), f.vy);
    check_num(ctx, "vz", as_num(jget(snap, "vz")), f.vz);
    check_num(ctx, "facing", as_num(jget(snap, "facing")), f.facing);
    check_str(ctx, "state", as_str(jget(snap, "state")), f.state.as_str());
    check_num(ctx, "sf", as_num(jget(snap, "sf")), f.sf);
    check_num(ctx, "mf", as_num(jget(snap, "mf")), f.mf);
    check_num(ctx, "hp", as_num(jget(snap, "hp")), f.hp);
    check_num(ctx, "maxHp", as_num(jget(snap, "maxHp")), f.max_hp);
    check_num(ctx, "wins", as_num(jget(snap, "wins")), f.wins);
    check_num(ctx, "rage", as_num(jget(snap, "rage")), f.rage);
    check_num(ctx, "rageT", as_num(jget(snap, "rageT")), f.rage_t);
    check_num(ctx, "stun", as_num(jget(snap, "stun")), f.stun);
    check_num(ctx, "focus", as_num(jget(snap, "focus")), f.focus);
    assert_eq!(as_bool(jget(snap, "moveNull")), f.move_.is_none(), "{ctx}: moveNull");
}

// ------------------------------------------------------------------- the gate

#[test]
fn superflash_matches_oracle() {
    let vectors = load_vectors("superflash-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        n += 1;
        let id = as_str(jget(v, "id")).to_string();
        let ctx = id.as_str();
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let seed = as_num(jget(v, "seed")) as u32;
        let f_idx = as_num(jget(v, "fIdx")) as usize;
        let sp_name = as_str(jget(v, "spName"));

        let mut hooks = RecHooks::default();
        let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, seed));
        // Plant the pre-call freeze when the vector pins it (null = leave the
        // constructor's 0). Mirrors the probe's `match.freeze = freezePre`.
        if let Some(fp) = jget_opt(v, "freezePre") {
            match fp {
                J::Null => {}
                J::Num(n) => m.freeze = *n,
                other => panic!("{ctx}: freezePre must be number or null, got {other:?}"),
            }
        }
        // The constructor's traffic is not part of the superFlash stream — the
        // probe clears `calls` before superFlash too.
        hooks.calls.clear();
        assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{ctx}: rng before super_flash");

        m.super_flash(f_idx, sp_name, &mut hooks);

        // --- the one sim write: freeze = 48 (assignment; the freeze-overwrite
        // vector's 60->48 is what pins it against a max()).
        check_num(ctx, "freeze", as_num(jget(v, "freeze")), m.freeze);

        // --- stream safety: superFlash draws nothing from the shared stream
        assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{ctx}: rng after super_flash (must draw nothing)");

        // --- caster snapshot proves superFlash is read-only on the fighter
        compare_caster_snap(ctx, jget(v, "caster"), &m.f[f_idx]);

        // --- the four-call presentation stream, in source order
        let expected = jget(v, "calls");
        assert!(
            jcmp(expected, &J::Arr(hooks.calls.clone())),
            "{ctx}: calls mismatch\n  expected {expected:?}\n  got      {:?}",
            hooks.calls
        );
    }
    assert_eq!(n, 4, "superflash vector count");
}

#[test]
fn superflash_coverage() {
    let vectors = load_vectors("superflash-vectors.jsonl");
    assert_eq!(vectors.len(), 4, "total superflash vector count");

    // Both fighter indices observed (fIdx 1 = the side-2 caster, rensei).
    let f0 = vectors.iter().filter(|v| as_num(jget(v, "fIdx")) == 0.0).count();
    let f1 = vectors.iter().filter(|v| as_num(jget(v, "fIdx")) == 1.0).count();
    assert_eq!(f0, 3, "fIdx==0 count");
    assert_eq!(f1, 1, "fIdx==1 count");

    // Non-ASCII (em-dash U+2014) super names: the two real-roster natsuko
    // vectors, exercising the gate's UTF-8 string parser on a hook argument.
    let nonascii = vectors
        .iter()
        .filter(|v| as_str(jget(v, "spName")).chars().any(|c| !c.is_ascii()))
        .count();
    assert_eq!(nonascii, 2, "non-ASCII spName count");

    // freeze overwrite (assignment, not max): exactly one vector plants a
    // pre-value ABOVE 48 and must come back as exactly 48.
    let overwrite = vectors
        .iter()
        .filter(|v| {
            matches!(jget_opt(v, "freezePre"), Some(J::Num(n)) if *n > 48.0)
        })
        .count();
    assert_eq!(overwrite, 1, "freeze-overwrite (pre>48) count");

    // Per-vector invariants: freeze ends at 48, rng unchanged, the 4-call
    // stream in order with consistent cutIn/emit args.
    for v in &vectors {
        let id = as_str(jget(v, "id"));
        check_num(id, "freeze", 48.0, as_num(jget(v, "freeze")));
        assert_eq!(as_num(jget(v, "rngBefore")), as_num(jget(v, "rngAfter")), "{id}: rng drift across super_flash");

        let sp_name = as_str(jget(v, "spName"));
        let calls = as_arr(jget(v, "calls"));
        assert_eq!(calls.len(), 4, "{id}: call count");

        let ci = as_arr(&calls[0]);
        assert_eq!(as_str(&ci[0]), "cutIn", "{id}: call 1");
        assert_eq!(as_str(&ci[2]), sp_name, "{id}: cutIn name");

        let sfx = as_arr(&calls[1]);
        assert_eq!(as_str(&sfx[0]), "sfx", "{id}: call 2");
        assert_eq!(as_str(&sfx[1]), "superFlash", "{id}: sfx name");

        let duck = as_arr(&calls[2]);
        assert_eq!(as_str(&duck[0]), "duck", "{id}: call 3");
        check_num(id, "duck level", 0.35, as_num(&duck[1]));
        check_num(id, "duck sec", 1.1, as_num(&duck[2]));

        let em = as_arr(&calls[3]);
        assert_eq!(as_str(&em[0]), "emit", "{id}: call 4");
        assert_eq!(as_str(&em[1]), "super", "{id}: emit kind");
        assert_eq!(as_str(jget(&em[2], "fighter")), as_str(&ci[1]), "{id}: emit fighter == cutIn id");
        assert_eq!(as_str(jget(&em[2], "move")), sp_name, "{id}: emit move == spName");
    }
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("superflash-vectors.jsonl");
    assert_eq!(vectors.len(), 4, "total superflash vector count");
    // Every id is unique — a duplicate would silently double-count a scenario.
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
}