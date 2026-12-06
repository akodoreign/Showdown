//! clash_parity.rs — U1-P7 gate: Match::clash (game.js:324-334).
//!
//! Oracle: `node rust/tools/probe_clash.mjs` imports the REAL js/game.js Match
//! + js/roster.js over the record-sim ctx stub surface, constructs a match,
//! plants both fighters' facing + a minimal move, calls clash() once and records
//! the post-call fighter/match state + the ordered hook call stream (calls
//! cleared after construction so the stream belongs to clash alone).
//!
//! clash():
//!   const clashSound = [a,b].some(f => attackMaterial(f, f.move) === 'wood')
//!     ? 'woodGuard' : 'clang';
//!   this.audio.sfx(clashSound); this.hitstop = 18; this.shake(8);
//!   this.punch = 0.6; this.hud.flash(0.3);
//!   this.hud.announce('鍔迫り合い Clash!', 'small');
//!   for (const f of this.f) { f.toNeutral(); f.state='blockstun'; f.stun=16;
//!     f.vx = -f.facing * 5 / 60; }
//!   this.emit('clash', {});
//!
//! attackMaterial's move branch returns 'wood' only for a bo/yumi weapon with a
//! non-kick / non-throw / non-breath move (roster wood: gendo, haruki — both
//! bo). The gate pairs the probe's planted JS move { name:'clashTest', kick,
//! guard:'mid', breath:null } with Move::blank("clashTest") — the blank defaults
//! already match on name/guard/breath, so only `kick` is planted per scenario.
//!
//! clash draws NO rng (shake() only writes shakeT/shakeMag), so rngBefore ===
//! rngAfter in every vector. fx.sparks/ring/impact are render-only — dropped.
//! The gate rebuilds each scenario with the Rust port (matchsim.rs) and
//! compares, numbers by to_bits():
//!   - clang (neither material wood): sfx('clang').
//!   - woodGuard (either material wood): sfx('woodGuard').
//!   - discriminator: a bo weapon carrying a KICK move is material 'body', so
//!     the clash is 'clang' — catches a port that ignores m.kick.
//!   - both fighters end in blockstun (sf 0, stun 16, move null, countering
//!     false) with pushback vx = -facing * 5 / 60 (sign flips with facing).
//!   - hitstop 18, shakeT 8, shakeMag 0.096, punch 0.6; stream
//!     [sfx, flash, announce, emit('clash', {})] in source order.
//!
//! Regenerate after ANY change to js/game.js, js/roster.js or js/audio.js.

use rokugan_sim::fighter::Move;
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};

// ---------------------------------------------------------------- JSON reader
// Copied from gainrage_parity.rs (P7 gate) — the clash vectors carry the calls
// array-of-arrays + nested post object, so Obj + Arr + the scalar variants and
// the utf-8-aware string parser (the 鍔迫り合い announce literal) are all needed.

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

/// Deep equality for recorded hook calls. Numbers compare by to_bits(); strings
/// byte-for-byte (this is what pins the 鍔迫り合い Clash! literal across the
/// round trip) and the empty Clash payload object compares field-count-wise.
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
/// pushes, so the gate compares the streams element-for-element. clash reaches
/// sfx/flash/announce/emit directly; the other eight sinks are implemented (the
/// trait requires them) but never reached — if clash ever grew a call into one,
/// the probe would record it and the streams would mismatch, surfacing the
/// change. voice returns None (the record-sim harness stub returns undefined);
/// clash ignores the return.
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

/// The probe plants `{ name: 'clashTest', kick, guard: 'mid', breath: null }`.
/// Move::blank("clashTest") already matches on name/guard/breath (blank guard is
/// "mid", breath None, and "clashTest" contains no 'kick'), so only `kick` is
/// planted — the single field that can flip attackMaterial's material branch.
fn build_clash_move(kick: bool) -> Move {
    let mut m = Move::blank("clashTest");
    m.kick = kick;
    m
}

// ------------------------------------------------------------------- the gate

#[test]
fn clash_matches_oracle() {
    let vectors = load_vectors("clash-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        n += 1;
        let id = as_str(jget(v, "id")).to_string();
        let ctx = id.as_str();
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let seed = as_num(jget(v, "seed")) as u32;
        let facing = as_arr(jget(v, "facing"));
        assert_eq!(facing.len(), 2, "{ctx}: facing must have 2 entries");
        let kick_a = as_bool(jget(v, "kickA"));
        let kick_b = as_bool(jget(v, "kickB"));

        let mut hooks = RecHooks::default();
        let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, seed));
        // plant the pre-clash state, mirroring the probe's scenario().
        m.f[0].facing = as_num(&facing[0]);
        m.f[1].facing = as_num(&facing[1]);
        m.f[0].move_ = Some(build_clash_move(kick_a));
        m.f[1].move_ = Some(build_clash_move(kick_b));
        // The constructor's traffic is not part of the clash stream — the probe
        // clears `calls` before clash too.
        hooks.calls.clear();
        assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{ctx}: rng before clash");

        m.clash(&mut hooks);

        // --- post-call match state.
        let post = jget(v, "post");
        check_num(ctx, "hitstop", as_num(jget(post, "hitstop")), m.hitstop);
        check_num(ctx, "shakeT", as_num(jget(post, "shakeT")), m.shake_t);
        check_num(ctx, "shakeMag", as_num(jget(post, "shakeMag")), m.shake_mag);
        check_num(ctx, "punch", as_num(jget(post, "punch")), m.punch);

        // --- post-call fighter state (both), in blockstun with pushback vx.
        for (key, fi) in [("f0", 0usize), ("f1", 1)] {
            let pf = jget(post, key);
            let f = &m.f[fi];
            check_str(ctx, &format!("{key}.state"), as_str(jget(pf, "state")), f.state.as_str());
            check_num(ctx, &format!("{key}.sf"), as_num(jget(pf, "sf")), f.sf);
            check_num(ctx, &format!("{key}.stun"), as_num(jget(pf, "stun")), f.stun);
            check_num(ctx, &format!("{key}.vx"), as_num(jget(pf, "vx")), f.vx);
            assert_eq!(as_bool(jget(pf, "countering")), f.countering, "{ctx}: {key}.countering");
            // toNeutral() cleared the move.
            assert!(matches!(jget(pf, "move"), J::Null), "{ctx}: {key}.move must be null in the oracle");
            assert!(f.move_.is_none(), "{ctx}: {key}.move_ must be None after clash");
        }

        // --- stream safety: clash draws no rng.
        assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{ctx}: rng after clash");

        // --- the hook call stream, in source order.
        let expected = jget(v, "calls");
        assert!(
            jcmp(expected, &J::Arr(hooks.calls.clone())),
            "{ctx}: calls mismatch\n  expected {expected:?}\n  got      {:?}",
            hooks.calls
        );
    }
    assert_eq!(n, 6, "clash vector count");
}

#[test]
fn clash_coverage() {
    let vectors = load_vectors("clash-vectors.jsonl");
    assert_eq!(vectors.len(), 6, "total clash vector count");

    // clash draws no rng: rngBefore === rngAfter in every vector.
    assert!(
        vectors.iter().all(|v| as_num(jget(v, "rngBefore")) == as_num(jget(v, "rngAfter"))),
        "clash must not draw rng"
    );

    // Every vector ends with both fighters in blockstun, move cleared.
    for v in vectors.iter() {
        let ctx = as_str(jget(v, "id"));
        let post = jget(v, "post");
        for key in ["f0", "f1"] {
            let pf = jget(post, key);
            check_str(ctx, &format!("{key}.state"), "blockstun", as_str(jget(pf, "state")));
            check_num(ctx, &format!("{key}.sf"), 0.0, as_num(jget(pf, "sf")));
            check_num(ctx, &format!("{key}.stun"), 16.0, as_num(jget(pf, "stun")));
            assert!(matches!(jget(pf, "move"), J::Null), "{ctx}: {key}.move must be null");
        }
        // Match state is constant across scenarios.
        check_num(ctx, "hitstop", 18.0, as_num(jget(post, "hitstop")));
        check_num(ctx, "shakeT", 8.0, as_num(jget(post, "shakeT")));
        check_num(ctx, "punch", 0.6, as_num(jget(post, "punch")));
    }

    // clashSound distribution: 3 clang, 3 woodGuard.
    let sound_of = |v: &J| {
        let calls = as_arr(jget(v, "calls"));
        // calls[0] is ['sfx', name].
        as_str(&as_arr(&calls[0])[1]).to_string()
    };
    let clang = vectors.iter().filter(|v| sound_of(v) == "clang").count();
    let wood = vectors.iter().filter(|v| sound_of(v) == "woodGuard").count();
    assert_eq!(clang, 3, "clang vector count");
    assert_eq!(wood, 3, "woodGuard vector count");

    // woodGuard comes from a bo/yumi weapon: gendo / haruki (both bo).
    for v in vectors.iter().filter(|v| sound_of(v) == "woodGuard") {
        let p1 = as_str(jget(v, "p1"));
        let p2 = as_str(jget(v, "p2"));
        assert!(
            p1 == "gendo" || p1 == "haruki" || p2 == "gendo" || p2 == "haruki",
            "woodGuard needs a bo weapon: {} vs {}",
            p1,
            p2
        );
    }

    // Discriminator: gendo (bo) + a KICK move is material 'body', so clang.
    let kick = vectors.iter().find(|v| as_str(jget(v, "id")) == "clash.wood-weapon-kick").expect("kick vector");
    assert!(as_bool(jget(kick, "kickA")), "kick discriminator must plant kickA");
    assert_eq!(sound_of(kick), "clang", "bo + kick move must clash as clang, not woodGuard");

    // Facing flip: mirrored facing swaps the pushback vx signs.
    let flip = vectors.iter().find(|v| as_str(jget(v, "id")) == "clash.facing-flip").expect("flip vector");
    let flip_facing = as_arr(jget(flip, "facing"));
    assert_eq!(as_num(&flip_facing[0]), -1.0, "flip facing[0]");
    assert_eq!(as_num(&flip_facing[1]), 1.0, "flip facing[1]");
    let base = vectors.iter().find(|v| as_str(jget(v, "id")) == "clash.clang").expect("clang vector");
    let base_vx0 = as_num(jget(jget(jget(base, "post"), "f0"), "vx"));
    let flip_vx0 = as_num(jget(jget(jget(flip, "post"), "f0"), "vx"));
    assert!(num_eq(base_vx0, -flip_vx0), "facing flip must negate f0.vx ({base_vx0} vs {flip_vx0})");

    // The CJK announce literal survives the round trip byte-for-byte.
    let announce_ok = vectors.iter().any(|v| {
        as_arr(jget(v, "calls")).iter().any(|c| {
            let c = as_arr(c);
            as_str(&c[0]) == "announce" && as_str(&c[1]) == "鍔迫り合い Clash!" && as_str(&c[2]) == "small"
        })
    });
    assert!(announce_ok, "鍔迫り合い Clash! announce must be present");

    // Every vector emits the empty Clash payload: ['emit', 'clash', {}].
    let emit_ok = vectors.iter().all(|v| {
        as_arr(jget(v, "calls")).iter().any(|c| {
            let c = as_arr(c);
            as_str(&c[0]) == "emit" && as_str(&c[1]) == "clash" && matches!(c.get(2), Some(J::Obj(o)) if o.is_empty())
        })
    });
    assert!(emit_ok, "every vector must emit ['emit','clash',{{}}]");
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("clash-vectors.jsonl");
    assert_eq!(vectors.len(), 6, "total clash vector count");
    // Every id is unique — a duplicate would silently double-count a scenario.
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
}