//! drops_parity.rs — U1-P9 gate: Match::disarm + Match::on_pickup (game.js:473-485).
//!
//! Oracle: `node rust/tools/probe_drops.mjs` imports the REAL js/game.js
//! Match + js/roster.js over the record-sim ctx stub surface, constructs a
//! match, plants fighters, runs a list of match-level steps (disarm /
//! on_pickup / the fighter.js:182 caller-side `disarmed = false` write) and
//! records the post-step state of both fighters + Match.drops + the ordered
//! hook call stream (calls cleared after placement so the stream belongs to
//! the steps alone). Vectors were hand-verified against an independent Python
//! mulberry32 re-derivation of game.js:475 before this gate was written.
//!
//! disarm(def): disarmed = true; the drop lands at
//!   x = clamp(def.x - def.facing * (2 + rng*1.5), -(STAGE_HALF-0.5), STAGE_HALF-0.5)
//!   — ONE rng draw (the first rng-drawing Match method ported); a record
//!   {x, z, t: 0, owner} is pushed; weapon_drop points at it; popup 'Disarmed!'
//!   0xffe0a0. The mesh (view.dropped / fx.dropWeapon) and x0 are render-only;
//!   t advances ONLY in render (game.js:672) — the harness steps alone — so it
//!   is 0.0 in every vector. No guard inside disarm (the `!def.disarmed` check
//!   lives at the call site, game.js:416): calling it twice pushes two records.
//! onPickup(f): removes the record weapon_drop points at (JS identity filter;
//!   the port's unique ids make retain-by-id equivalent), weapon_drop = null,
//!   popup 'Weapon recovered' (default white), sfx 'pickup'. Does NOT touch
//!   disarmed — the caller clears it (fighter.js:182). popup/sfx fire even with
//!   no record. Draws no rng. Neither method emits.
//!
//! The gate replays each vector's steps against the Rust port and compares,
//! numbers by to_bits():
//!   - both fighters' disarmed/weaponDrop booleans.
//!   - the drops list (x, z, t, f-side) in order.
//!   - the hook call stream (popup/sfx only — no emit ever).
//!   - rngBefore/rngAfter: exactly one draw per disarm, none for on_pickup.
//! Coverage pins the discriminators: the wall clamp (5.7 exactly,
//! rng-independent), the facing-sign flip, the side-2 owner mapping, the
//! double-disarm (no guard), the identity filter (other-record), the
//! stays-disarmed contract, and the no-record unconditional popup/sfx.
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};
use rokugan_sim::rng::Rng;

// ---------------------------------------------------------------- JSON reader
// Copied from counterstrike_parity.rs (P7 gate). The drops vectors exercise
// every variant in BOTH directions: setup/setup2 objects (setup2 is Null in
// most vectors), steps + drops + calls arrays (calls is array-of-arrays),
// booleans (disarmed/weaponDrop), strings (ids, op names, popup texts),
// numbers (positions, rng counts, colors).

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

/// Deep equality for recorded hook calls and drops entries. Numbers compare by
/// to_bits(); strings byte-for-byte; object keys are order-sensitive (jcmp
/// zips in order — the probe's {x, z, t, f} key order is part of the contract).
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
/// pushes, so the gate compares the streams element-for-element. disarm and
/// on_pickup reach popup/sfx only — the full emit serialization below is never
/// exercised by these vectors (neither method emits), but the trait demands
/// every arm, and a stray emit anywhere would fail the stream comparison loudly
/// instead of passing silently.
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

// ------------------------------------------------------------------- helpers

/// The probe's placement step: {fIdx, x, z, facing} onto match.f[fIdx].
fn place(m: &mut Match, s: &J) {
    let fi = as_num(jget(s, "fIdx")) as usize;
    m.f[fi].x = as_num(jget(s, "x"));
    m.f[fi].z = as_num(jget(s, "z"));
    m.f[fi].facing = as_num(jget(s, "facing"));
}

/// One probe step, mirrored: disarm / on_pickup / the fighter.js:182
/// caller-side `disarmed = false` write (clear_disarmed records no hook call).
fn run_step(m: &mut Match, hooks: &mut RecHooks, s: &J) {
    let op = as_str(jget(s, "op"));
    let fi = as_num(jget(s, "f")) as usize;
    match op {
        "disarm" => m.disarm(fi, hooks),
        "on_pickup" => m.on_pickup(fi, hooks),
        "clear_disarmed" => m.f[fi].disarmed = false,
        other => panic!("unknown op {other}"),
    }
}

/// The drops list as the probe records it: [{x, z, t, f(side)}] in order.
fn drops_as_json(m: &Match) -> J {
    J::Arr(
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
    )
}

fn load_vectors(name: &str) -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

// ------------------------------------------------------------------- the gate

#[test]
fn drops_matches_oracle() {
    let vectors = load_vectors("drops-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        n += 1;
        let id = as_str(jget(v, "id")).to_string();
        let ctx = id.as_str();
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let seed = as_num(jget(v, "seed")) as u32;

        let mut hooks = RecHooks::default();
        let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, seed));
        // plant the fighters (setup2 is Null in the single-fighter vectors).
        let setup = jget(v, "setup");
        if !matches!(setup, J::Null) {
            place(&mut m, setup);
        }
        let setup2 = jget(v, "setup2");
        if !matches!(setup2, J::Null) {
            place(&mut m, setup2);
        }
        // The constructor's traffic is not part of the steps' stream.
        hooks.calls.clear();
        assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{ctx}: rng before steps");

        for s in as_arr(jget(v, "steps")) {
            run_step(&mut m, &mut hooks, s);
        }

        // --- stream safety: exactly one rng draw per disarm step, none else.
        assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{ctx}: rng after steps");

        // --- post state: both fighters.
        let post = jget(v, "post");
        for (key, fi) in [("a", 0usize), ("b", 1usize)] {
            let f = &m.f[fi];
            let pf = jget(post, key);
            check_bool(ctx, &format!("{key}.disarmed"), as_bool(jget(pf, "disarmed")), f.disarmed);
            check_bool(ctx, &format!("{key}.weaponDrop"), as_bool(jget(pf, "weaponDrop")), f.weapon_drop.is_some());
        }

        // --- the drops list, in order, keys {x, z, t, f}.
        let expected_drops = jget(post, "drops");
        let got_drops = drops_as_json(&m);
        assert!(
            jcmp(expected_drops, &got_drops),
            "{ctx}: drops mismatch\n  expected {expected_drops:?}\n  got      {got_drops:?}"
        );

        // --- the hook call stream.
        let expected = jget(post, "calls");
        assert!(
            jcmp(expected, &J::Arr(hooks.calls.clone())),
            "{ctx}: calls mismatch\n  expected {expected:?}\n  got      {:?}",
            hooks.calls
        );
    }
    assert_eq!(n, 9, "drops vector count");
}

#[test]
fn drops_coverage() {
    let vectors = load_vectors("drops-vectors.jsonl");
    assert_eq!(vectors.len(), 9, "total drops vector count");

    // Invariants across EVERY vector.
    for v in vectors.iter() {
        let ctx = as_str(jget(v, "id"));
        let post = jget(v, "post");
        // The constructor's speakIntro draws exactly one rng value.
        check_num(ctx, "rngBefore", 1.0, as_num(jget(v, "rngBefore")));
        // Exactly one draw per disarm step; on_pickup and clear_disarmed none.
        let n_disarm = as_arr(jget(v, "steps"))
            .iter()
            .filter(|s| as_str(jget(s, "op")) == "disarm")
            .count();
        check_num(ctx, "rng delta", n_disarm as f64, as_num(jget(v, "rngAfter")) - as_num(jget(v, "rngBefore")));
        // t is render-advanced only (game.js:672) — the harness never renders,
        // so every recorded drop sits at t = 0.
        for d in as_arr(jget(post, "drops")) {
            check_num(ctx, "drop t", 0.0, as_num(jget(d, "t")));
        }
        // Neither method emits.
        for c in as_arr(jget(post, "calls")) {
            let name = as_str(&as_arr(c)[0]);
            assert_ne!(name, "emit", "{ctx}: neither disarm nor on_pickup emits");
        }
    }

    let by_id = |want: &str| vectors.iter().find(|v| as_str(jget(v, "id")) == want).expect("vector present");

    // --- disarm.normal: x = 1.0 - 1.0*(2 + r*1.5), r = the 2nd mulberry32 draw
    // for seed 4242 (the 1st is speakIntro's). Re-derived here from the port's
    // Rng so the FORMULA (offset 2+1.5r, facing multiply, clamp) is pinned
    // independently of the disarm() code path; the Python verify script pinned
    // the same value against js/rng.js directly.
    {
        let v = by_id("drops.disarm.normal");
        let seed = as_num(jget(v, "seed")) as u32;
        let mut rng = Rng::new(seed);
        rng.next(); // speakIntro
        let r = rng.next(); // disarm's draw
        let setup = jget(v, "setup");
        let raw = as_num(jget(setup, "x")) - as_num(jget(setup, "facing")) * (2.0 + r * 1.5);
        let upper = 6.2f64 - 0.5;
        let exp = (-6.2f64 + 0.5).max(upper.min(raw));
        let d0 = &as_arr(jget(jget(v, "post"), "drops"))[0];
        check_num("normal", "drop x", exp, as_num(jget(d0, "x")));
        check_num("normal", "drop z", 0.3, as_num(jget(d0, "z")));
        check_num("normal", "drop f", 1.0, as_num(jget(d0, "f")));
        assert!(as_num(jget(d0, "x")) < 0.0, "normal: the drop lands BEHIND (facing +1)");
        // the exact stream: one 'Disarmed!' popup over side 1.
        let expected = J::Arr(vec![J::Arr(vec![
            J::Str("popup".into()),
            J::Num(1.0),
            J::Str("Disarmed!".into()),
            J::Num(16769184.0), // 0xffe0a0
        ])]);
        assert!(jcmp(&expected, jget(jget(v, "post"), "calls")), "normal: exact stream");
    }

    // --- disarm.facing-left: the facing sign flips the landing side — same
    // |offset| mirrored to +x (x = -1.0 facing -1 -> in [1.0, 2.5]).
    {
        let v = by_id("drops.disarm.facing-left");
        let d0 = &as_arr(jget(jget(v, "post"), "drops"))[0];
        let x = as_num(jget(d0, "x"));
        assert!(x > 1.0 && x < 2.5, "facing-left: x {x} not in (1.0, 2.5)");
        let nrm = &as_arr(jget(jget(by_id("drops.disarm.normal"), "post"), "drops"))[0];
        // Same |offset| mirrored: normal.x == -facing.x bit-for-bit (the draws
        // are identical — same seed, same position in the stream — and
        // round-to-nearest is sign-symmetric: fl(1.0 - s) == -fl(s - 1.0)).
        check_num("facing-left", "normal x == -x", -x, as_num(jget(nrm, "x")));
    }

    // --- disarm.wall: raw 6.2 + (2+r*1.5) in [8.2, 9.7] -> clamped to
    // STAGE_HALF - 0.5 = 5.7 EXACTLY (rng-independent — the clamp fires for
    // every r, which is what makes this the discriminating scenario).
    {
        let v = by_id("drops.disarm.wall");
        let d0 = &as_arr(jget(jget(v, "post"), "drops"))[0];
        check_num("wall", "drop x", 6.2 - 0.5, as_num(jget(d0, "x")));
    }

    // --- disarm.side2: owner side 2 mapping + z passthrough + f0 untouched.
    {
        let v = by_id("drops.disarm.side2");
        let post = jget(v, "post");
        let d0 = &as_arr(jget(post, "drops"))[0];
        let x = as_num(jget(d0, "x"));
        assert!(x > -5.5 && x < -4.0, "side2: x {x} not in (-5.5, -4.0)");
        check_num("side2", "drop z", -0.2, as_num(jget(d0, "z")));
        check_num("side2", "drop f", 2.0, as_num(jget(d0, "f")));
        check_bool("side2", "a.disarmed", false, as_bool(jget(jget(post, "a"), "disarmed")));
        check_bool("side2", "a.weaponDrop", false, as_bool(jget(jget(post, "a"), "weaponDrop")));
        check_bool("side2", "b.disarmed", true, as_bool(jget(jget(post, "b"), "disarmed")));
        check_bool("side2", "b.weaponDrop", true, as_bool(jget(jget(post, "b"), "weaponDrop")));
        // the popup floats over side 2.
        let c0 = &as_arr(jget(jget(v, "post"), "calls"))[0];
        check_num("side2", "popup side", 2.0, as_num(&as_arr(c0)[1]));
    }

    // --- disarm.double: no guard inside disarm (game.js:416 owns it) — two
    // records with DISTINCT x (fresh draw each), both f:1, handle on the last.
    {
        let v = by_id("drops.disarm.double");
        let post = jget(v, "post");
        let ds = as_arr(jget(post, "drops"));
        assert_eq!(ds.len(), 2, "double: two records");
        assert!(
            !num_eq(as_num(jget(&ds[0], "x")), as_num(jget(&ds[1], "x"))),
            "double: the two draws must differ"
        );
        for d in ds {
            check_num("double", "drop f", 1.0, as_num(jget(d, "f")));
        }
        check_bool("double", "a.disarmed", true, as_bool(jget(jget(post, "a"), "disarmed")));
        check_bool("double", "a.weaponDrop", true, as_bool(jget(jget(post, "a"), "weaponDrop")));
        check_num("double", "rng delta", 2.0, as_num(jget(v, "rngAfter")) - as_num(jget(v, "rngBefore")));
    }

    // --- pickup.with-record: the real sequence — disarm, caller-side
    // disarmed=false (fighter.js:182), on_pickup: record removed, handle
    // cleared, popup+sfx fire, no extra rng.
    {
        let v = by_id("drops.pickup.with-record");
        let post = jget(v, "post");
        assert!(as_arr(jget(post, "drops")).is_empty(), "with-record: drops empty");
        check_bool("with-record", "a.disarmed", false, as_bool(jget(jget(post, "a"), "disarmed")));
        check_bool("with-record", "a.weaponDrop", false, as_bool(jget(jget(post, "a"), "weaponDrop")));
        let calls = as_arr(jget(post, "calls"));
        assert_eq!(calls.len(), 3, "with-record: popup+popup+sfx");
        check_str("with-record", "call 0", "popup", as_str(&as_arr(&calls[0])[0]));
        check_str("with-record", "popup 0 text", "Disarmed!", as_str(&as_arr(&calls[0])[2]));
        check_str("with-record", "call 1", "popup", as_str(&as_arr(&calls[1])[0]));
        check_str("with-record", "popup 1 text", "Weapon recovered", as_str(&as_arr(&calls[1])[2]));
        check_num("with-record", "popup 1 color", 16777215.0, as_num(&as_arr(&calls[1])[3])); // default white
        check_str("with-record", "call 2", "sfx", as_str(&as_arr(&calls[2])[0]));
        check_str("with-record", "sfx name", "pickup", as_str(&as_arr(&calls[2])[1]));
    }

    // --- pickup.no-record: onPickup with no drop — popup+sfx STILL fire (JS:
    // outside the `if (d)`), rng untouched.
    {
        let v = by_id("drops.pickup.no-record");
        check_num("no-record", "rng unchanged", as_num(jget(v, "rngBefore")), as_num(jget(v, "rngAfter")));
        let post = jget(v, "post");
        assert!(as_arr(jget(post, "drops")).is_empty(), "no-record: drops empty");
        check_bool("no-record", "a.disarmed", false, as_bool(jget(jget(post, "a"), "disarmed")));
        let expected = J::Arr(vec![
            J::Arr(vec![
                J::Str("popup".into()),
                J::Num(1.0),
                J::Str("Weapon recovered".into()),
                J::Num(16777215.0),
            ]),
            J::Arr(vec![J::Str("sfx".into()), J::Str("pickup".into())]),
        ]);
        assert!(jcmp(&expected, jget(post, "calls")), "no-record: exact stream");
    }

    // --- pickup.other-record: the identity filter — only f0's record goes;
    // f1's record + handle survive; on_pickup does NOT clear f0's disarmed.
    {
        let v = by_id("drops.pickup.other-record");
        let post = jget(v, "post");
        let ds = as_arr(jget(post, "drops"));
        assert_eq!(ds.len(), 1, "other-record: one record survives");
        check_num("other-record", "survivor f", 2.0, as_num(jget(&ds[0], "f")));
        check_num("other-record", "survivor z", 0.4, as_num(jget(&ds[0], "z")));
        check_bool("other-record", "a.disarmed stays", true, as_bool(jget(jget(post, "a"), "disarmed")));
        check_bool("other-record", "a.weaponDrop", false, as_bool(jget(jget(post, "a"), "weaponDrop")));
        check_bool("other-record", "b.disarmed", true, as_bool(jget(jget(post, "b"), "disarmed")));
        check_bool("other-record", "b.weaponDrop", true, as_bool(jget(jget(post, "b"), "weaponDrop")));
        check_num("other-record", "rng delta", 2.0, as_num(jget(v, "rngAfter")) - as_num(jget(v, "rngBefore")));
    }

    // --- pickup.stays-disarmed: on_pickup does NOT touch disarmed (the caller
    // clears it, fighter.js:182) — the record is gone but disarmed stays true.
    {
        let v = by_id("drops.pickup.stays-disarmed");
        let post = jget(v, "post");
        check_bool("stays-disarmed", "a.disarmed stays", true, as_bool(jget(jget(post, "a"), "disarmed")));
        check_bool("stays-disarmed", "a.weaponDrop", false, as_bool(jget(jget(post, "a"), "weaponDrop")));
        assert!(as_arr(jget(post, "drops")).is_empty(), "stays-disarmed: record removed");
    }
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("drops-vectors.jsonl");
    assert_eq!(vectors.len(), 9, "total drops vector count");
    // Every id is unique — a duplicate would silently double-count a scenario.
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
}