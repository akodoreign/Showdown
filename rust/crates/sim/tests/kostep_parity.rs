//! kostep_parity.rs — U1-P10d gate: Match::ko_step (game.js:512-540).
//!
//! Oracle: `node rust/tools/probe_kostep.mjs` imports the REAL js/game.js Match
//! + js/roster.js over the record-sim ctx stub surface, constructs a match,
//! plants the pre-call KO state directly (koWinner/wins/hp/round/quote/pf),
//! calls koStep() once and records the post-call state + the ordered hook call
//! stream (calls cleared after construction so the stream belongs to koStep
//! alone). koStep is frame-gated, so each vector plants one pf and the state
//! that branch reads — every branch is exercised in isolation.
//!
//! The gate rebuilds each scenario with the Rust port (matchsim.rs) and
//! compares, numbers by to_bits():
//!   - pf 110 (+koWinner): winner state=win, sf=0; popup '完勝 Perfect'
//!     (0xffd34a) only when hp >= maxHp (perfect vs not-perfect vectors).
//!   - pf 140: not-matchwin (wins+1 < rounds) is a no-op; matchwin draws ONE
//!     rng value for the quote index (rng 1->2), sets quote, then victory +
//!     voice (index carried). The quote string pins the exact draw.
//!   - pf 188: wipe fires when nobody is about to win and it is not a final
//!     draw; the about-to-win vector blocks it.
//!   - pf (quote ? 320 : 220): winner.wins++ (when koWinner), then match-end
//!     (over/winner + matchEnd emit) or round++/startRound (the nextround
//!     vector pins the reset: round 2, pf 0, hp back to max, the 弐 stamp and
//!     the roundStart emit; round 2 skips speakIntro so no rng draw).
//!   - matchEnd emit: winner def.id or null (draw), side, p1Wins/p2Wins,
//!     p1Hp/p2Hp (hp/maxHp), rounds.
//!   - Every emoteCue write is a render cue (game.js:57) and emits no call —
//!     its absence from the stream is the pin.
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::fighter::Fighter;
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};

// ---------------------------------------------------------------- JSON reader
// Copied from ko_parity.rs (P10a gate) — the kostep vectors carry the calls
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
/// both sides build the matchEnd payload in the JS literal's order
/// (game.js:536-537), so order-sensitive comparison is the stricter, faithful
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

fn cmp_opt_idx(ctx: &str, field: &str, expected: &J, actual: Option<usize>) {
    match expected {
        J::Null => assert_eq!(actual, None, "{ctx}: {field}"),
        J::Num(n) => assert_eq!(actual, Some(*n as usize), "{ctx}: {field}"),
        other => panic!("{ctx}: {field} must be null or number, got {other:?}"),
    }
}

fn cmp_opt_str(ctx: &str, field: &str, expected: &J, actual: &Option<String>) {
    match expected {
        J::Null => assert!(actual.is_none(), "{ctx}: {field}: expected null, got {actual:?}"),
        J::Str(s) => assert_eq!(actual.as_deref(), Some(s.as_str()), "{ctx}: {field}"),
        other => panic!("{ctx}: {field} must be null or string, got {other:?}"),
    }
}

// ------------------------------------------------------------- recording sink

/// Records every MatchHooks call as the same normalized tuple arrays the probe
/// pushes, so the gate compares the streams element-for-element. koStep reaches
/// popup/victory/voice/wipe/emit directly and victoryOff/stamp/sfx/emit via the
/// startRound it may call (the nextround branch). voice returns None (the
/// record-sim harness stub returns undefined); koStep ignores the return.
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

// ------------------------------------------------------------- snap compare

/// The fields koStep writes or reads: state/sf (pose), wins (the resolution
/// increment), hp/maxHp (the perfect check and matchEnd's p1Hp/p2Hp).
fn cmp_snap(ctx: &str, snap: &J, f: &Fighter) {
    check_str(ctx, "state", as_str(jget(snap, "state")), f.state.as_str());
    check_num(ctx, "sf", as_num(jget(snap, "sf")), f.sf);
    check_num(ctx, "wins", as_num(jget(snap, "wins")), f.wins);
    check_num(ctx, "hp", as_num(jget(snap, "hp")), f.hp);
    check_num(ctx, "maxHp", as_num(jget(snap, "maxHp")), f.max_hp);
}

/// Plant the pre-call state from the vector's setup descriptor, mirroring the
/// probe's `scenario()` exactly (same keys, same optionality).
fn apply_setup(m: &mut Match, v: &J) {
    m.pf = as_num(jget(v, "pf"));
    let setup = jget(v, "setup");
    match jget_opt(setup, "koWinner") {
        Some(J::Null) | None => m.ko_winner = None,
        Some(J::Num(n)) => m.ko_winner = Some(*n as usize),
        Some(other) => panic!("koWinner must be null or number, got {other:?}"),
    }
    let wins = as_arr(jget(setup, "wins"));
    m.f[0].wins = as_num(&wins[0]);
    m.f[1].wins = as_num(&wins[1]);
    if let Some(hp) = jget_opt(setup, "hp") {
        if !matches!(hp, J::Null) {
            let hp = as_arr(hp);
            m.f[0].hp = as_num(&hp[0]);
            m.f[1].hp = as_num(&hp[1]);
        }
    }
    m.round = as_num(jget(setup, "round"));
    match jget_opt(setup, "quote") {
        Some(J::Null) | None => m.quote = None,
        Some(J::Str(s)) => m.quote = Some(s.clone()),
        Some(other) => panic!("quote must be null or string, got {other:?}"),
    }
}

// ------------------------------------------------------------------- the gate

#[test]
fn kostep_matches_oracle() {
    let vectors = load_vectors("kostep-vectors.jsonl");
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
        apply_setup(&mut m, v);
        // The constructor's traffic is not part of the koStep stream — the probe
        // clears `calls` before koStep too.
        hooks.calls.clear();
        assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{ctx}: rng before ko_step");

        m.ko_step(&mut hooks);

        // --- match-level state
        check_num(ctx, "round", as_num(jget(v, "round")), m.round);
        check_str(ctx, "phase", as_str(jget(v, "phase")), m.phase);
        check_num(ctx, "pfAfter", as_num(jget(v, "pfAfter")), m.pf);
        assert_eq!(as_bool(jget(v, "over")), m.over, "{ctx}: over");
        cmp_opt_idx(ctx, "winner", jget(v, "winner"), m.winner);
        cmp_opt_str(ctx, "quote", jget(v, "quote"), &m.quote);
        cmp_opt_idx(ctx, "koWinner", jget(v, "koWinner"), m.ko_winner);
        cmp_opt_idx(ctx, "koLoser", jget(v, "koLoser"), m.ko_loser);

        // --- fighter snapshots (state/sf/wins/hp/maxHp)
        cmp_snap(ctx, jget(v, "a"), &m.f[0]);
        cmp_snap(ctx, jget(v, "b"), &m.f[1]);

        // --- stream safety: only the pf-140 matchwin branch draws (the quote
        // index); every other vector leaves the shared stream untouched.
        assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{ctx}: rng after ko_step");

        // --- the hook call stream, in source order
        let expected = jget(v, "calls");
        assert!(
            jcmp(expected, &J::Arr(hooks.calls.clone())),
            "{ctx}: calls mismatch\n  expected {expected:?}\n  got      {:?}",
            hooks.calls
        );
    }
    assert_eq!(n, 9, "kostep vector count");
}

#[test]
fn kostep_coverage() {
    let vectors = load_vectors("kostep-vectors.jsonl");
    assert_eq!(vectors.len(), 9, "total kostep vector count");

    // Every pf branch is exercised: 110 (x2), 140 (x2), 188 (x2), 220 (x2), 320 (x1).
    let pf_count = |pf: f64| vectors.iter().filter(|v| as_num(jget(v, "pf")) == pf).count();
    assert_eq!(pf_count(110.0), 2, "pf 110 count");
    assert_eq!(pf_count(140.0), 2, "pf 140 count");
    assert_eq!(pf_count(188.0), 2, "pf 188 count");
    assert_eq!(pf_count(220.0), 2, "pf 220 count");
    assert_eq!(pf_count(320.0), 1, "pf 320 count");

    // The popup '完勝 Perfect' fires only on the perfect vector.
    let popup = vectors
        .iter()
        .filter(|v| as_arr(jget(v, "calls")).iter().any(|c| as_str(&as_arr(c)[0]) == "popup"))
        .count();
    assert_eq!(popup, 1, "popup vector count");

    // victory + voice fire only on the matchwin vector (the one rng draw).
    let victory = vectors
        .iter()
        .filter(|v| as_arr(jget(v, "calls")).iter().any(|c| as_str(&as_arr(c)[0]) == "victory"))
        .count();
    assert_eq!(victory, 1, "victory vector count");
    let drew = vectors.iter().filter(|v| as_num(jget(v, "rngAfter")) > as_num(jget(v, "rngBefore"))).count();
    assert_eq!(drew, 1, "rng-draw vector count (only the quote draw)");

    // wipe fires on exactly one vector (the about-to-win vector blocks it).
    let wipe = vectors
        .iter()
        .filter(|v| as_arr(jget(v, "calls")).iter().any(|c| as_str(&as_arr(c)[0]) == "wipe"))
        .count();
    assert_eq!(wipe, 1, "wipe vector count");

    // matchEnd emits on exactly two vectors (the match-win and the draw).
    let match_end = vectors.iter()
        .filter(|v| {
            as_arr(jget(v, "calls")).iter().any(|c| {
                let c = as_arr(c);
                as_str(&c[0]) == "emit" && as_str(&c[1]) == "matchEnd"
            })
        })
        .count();
    assert_eq!(match_end, 2, "matchEnd vector count");

    // The draw vector has winner null + side 0; the match-win has winner set.
    let draw = vectors.iter().filter(|v| matches!(jget(v, "winner"), J::Null) && as_bool(jget(v, "over"))).count();
    assert_eq!(draw, 1, "draw match-end vector count");

    // The nextround vector is the only one that advances the round (startRound).
    let nextround = vectors.iter().filter(|v| as_num(jget(v, "round")) == 2.0).count();
    assert_eq!(nextround, 1, "nextround vector count");

    // Both CJK literals survive the round trip: '完勝 Perfect' and the 弐 stamp.
    let perfect_popup = vectors.iter().any(|v| {
        as_arr(jget(v, "calls")).iter().any(|c| {
            let c = as_arr(c);
            as_str(&c[0]) == "popup" && as_str(&c[2]) == "完勝 Perfect"
        })
    });
    assert!(perfect_popup, "完勝 Perfect popup must be present");
    let ni_stamp = vectors.iter().any(|v| {
        as_arr(jget(v, "calls")).iter().any(|c| {
            let c = as_arr(c);
            as_str(&c[0]) == "stamp" && as_str(&c[1]) == "弐"
        })
    });
    assert!(ni_stamp, "弐 round-2 stamp must be present");
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("kostep-vectors.jsonl");
    assert_eq!(vectors.len(), 9, "total kostep vector count");
    // Every id is unique — a duplicate would silently double-count a scenario.
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
}