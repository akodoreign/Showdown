//! ko_parity.rs — U1-P10a gate: Match::ko + Match::shake (game.js:487-498, :652).
//!
//! Oracle: `node rust/tools/probe_ko.mjs` imports the REAL js/game.js Match +
//! js/roster.js over the record-sim ctx stub surface, constructs a match,
//! plants pre-call state, calls ko(att, def, m) and records the post-call
//! state + the ordered hook call stream (calls cleared after construction so
//! the stream belongs to ko alone). The probe's voice stub mirrors audio.js:139's
//! signature defaults (`side = 0, chance = 1`) so the recorded voice call pins
//! the EFFECTIVE args the real audio system receives.
//!
//! The gate rebuilds each scenario with the Rust port (matchsim.rs) and
//! compares, numbers by to_bits():
//!   - visualGroundKO: grounded && !launch && !super — sampled BEFORE the state
//!     overwrite; airborne/launch/super pin the false branches, the rest true.
//!     Present on the defender's snap only (JS leaves the attacker's undefined;
//!     the gate asserts the attacker's key is ABSENT).
//!   - knockback vx = sign(def.x - att.x || 1) * 4/60 — right/left/same-x pin
//!     the `|| 1` coalesce (sign(0)=0 is falsy).
//!   - state knockdown, sf 0, vy 6/60, move null (a planted live move proves
//!     the clear), hp untouched; the attacker's full snap proves ko is
//!     read-only on the attacker.
//!   - phase/pf/slow/hitstop/punch/koWinner/koLoser.
//!   - shake(16): fresh (16/0.192), pre-max keeps (20/0.5), partial-max takes
//!     both channels (16/0.192 over 10/0.05), disabled writes nothing.
//!   - the six-call presentation stream in source order: announce (一本！ Ippon!
//!     / 一閃 ISSEN), sfx 'ko', duck .25/2.4, flash .9, voice (id,'ko',side,1,
//!     null), emit 'ko' {winner, loser, super}.
//!   - stream safety: ko draws NO rng (rngBefore === rngAfter === 1).
//!
//! finishRoundClothes() + fx.impact are render-only and emit no calls (the
//! probe's fx/scene stubs are no-ops) — their absence from the stream is the
//! pin.
//!
//! Regenerate after ANY change to js/game.js, js/roster.js or js/fighter.js.

use rokugan_sim::fighter::{Fighter, Move, State};
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};

// ---------------------------------------------------------------- JSON reader
// Copied from shout_parity.rs (P8a gate) — the ko vectors carry the calls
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
/// both sides build the emit payload {winner, loser, super} in the JS literal's
/// order (game.js:497), so order-sensitive comparison is the stricter, faithful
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

// ------------------------------------------------------------- recording sink

/// Records every MatchHooks call as the same normalized tuple arrays the probe
/// pushes, so the gate compares the streams element-for-element. voice returns
/// None (the record-sim harness stub returns undefined); ko ignores the return.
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
    fn cut_in(&mut self, _fighter_id: &str, _move_name: &str) {}
    fn victory(&mut self, _fighter_id: &str, _quote: Option<&str>, _perfect: bool) {}
    fn wipe(&mut self) {}
}

// ------------------------------------------------------------- scenario setup

/// Build the `m` argument's Move. ko reads only `launch`/`super`; the name is
/// observationally irrelevant (tryGrab's synthetic `{name: sp.id}`, game.js:632,
/// carries no launch/super either). `Move::blank` wants a `&'static str`, so the
/// descriptor's name is dropped — the probe's plain-object `m` and this blank
/// Move are observationally identical to ko.
fn build_m(desc: &J) -> Move {
    let mut m = Move::blank("probe");
    if let Some(v) = jget_opt(desc, "launch") {
        m.launch = as_bool(v);
    }
    if let Some(v) = jget_opt(desc, "super") {
        m.super_move = as_bool(v);
    }
    m
}

/// Apply a setup descriptor. Only fields present are written — mirrors the
/// probe's `applySetup()` exactly (same key names, same optionality).
fn apply_setup(m: &mut Match, att_idx: usize, def_idx: usize, setup: &J) {
    if let Some(v) = jget_opt(setup, "attX") {
        m.f[att_idx].x = as_num(v);
    }
    if let Some(v) = jget_opt(setup, "defX") {
        m.f[def_idx].x = as_num(v);
    }
    if let Some(v) = jget_opt(setup, "defY") {
        m.f[def_idx].y = as_num(v);
    }
    if let Some(v) = jget_opt(setup, "defVy") {
        m.f[def_idx].vy = as_num(v);
    }
    if let Some(v) = jget_opt(setup, "defState") {
        m.f[def_idx].state = State::from_data(as_str(v));
    }
    if let Some(v) = jget_opt(setup, "defSf") {
        m.f[def_idx].sf = as_num(v);
    }
    if let Some(v) = jget_opt(setup, "defHp") {
        m.f[def_idx].hp = as_num(v);
    }
    if let Some(v) = jget_opt(setup, "defMove") {
        let mut mv = Move::blank("planted");
        if let Some(s) = jget_opt(v, "startup") {
            mv.startup = as_num(s);
        }
        if let Some(a) = jget_opt(v, "active") {
            mv.active = as_num(a);
        }
        if let Some(d) = jget_opt(v, "dmg") {
            mv.dmg = as_num(d);
        }
        m.f[def_idx].move_ = Some(mv);
    }
    if let Some(v) = jget_opt(setup, "shakeT") {
        m.shake_t = as_num(v);
    }
    if let Some(v) = jget_opt(setup, "shakeMag") {
        m.shake_mag = as_num(v);
    }
    if let Some(v) = jget_opt(setup, "shakeEnabled") {
        m.shake_enabled = as_bool(v);
    }
}

fn load_vectors(name: &str) -> Vec<J> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines().filter(|l| !l.trim().is_empty()).map(parse_obj).collect()
}

// ------------------------------------------------------------- snap compare

/// The defender's snap (ko writes visualGroundKO there); `is_defender` selects
/// which side of the vector to compare against.
fn def_snap(v: &J) -> &J {
    if as_num(jget(v, "defIdx")) == 1.0 {
        jget(v, "b")
    } else {
        jget(v, "a")
    }
}

fn calls_of(v: &J) -> &Vec<J> {
    as_arr(jget(v, "calls"))
}

/// Compare one fighter snapshot. visualGroundKO: the defender's snap MUST carry
/// it (ko writes it); the attacker's MUST NOT (JS leaves the attacker's flag
/// `undefined`, JSON.stringify drops the key, and the port keeps the default
/// `false` — both falsy, and the only reader, humanoid-playback.js:755, checks
/// `koLoser` first). hitShake is absent from the probe's snap on purpose (JS
/// leaves it undefined until shakeHit writes).
fn compare_snap(ctx: &str, snap: &J, f: &Fighter, is_defender: bool) {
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
    match jget_opt(snap, "visualGroundKO") {
        Some(v) => {
            assert!(is_defender, "{ctx}: attacker snap must NOT carry visualGroundKO (ko writes the loser only)");
            assert_eq!(as_bool(v), f.visual_ground_ko, "{ctx}: visualGroundKO");
        }
        None => assert!(!is_defender, "{ctx}: defender snap must carry visualGroundKO"),
    }
}

// ------------------------------------------------------------------- the gate

#[test]
fn ko_matches_oracle() {
    let vectors = load_vectors("ko-vectors.jsonl");
    let mut n = 0;
    for v in &vectors {
        n += 1;
        let id = as_str(jget(v, "id")).to_string();
        let ctx = id.as_str();
        let p1 = as_str(jget(v, "p1")).to_string();
        let p2 = as_str(jget(v, "p2")).to_string();
        let seed = as_num(jget(v, "seed")) as u32;
        let att_idx = as_num(jget(v, "attIdx")) as usize;
        let def_idx = as_num(jget(v, "defIdx")) as usize;

        let mut hooks = RecHooks::default();
        let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, seed));
        apply_setup(&mut m, att_idx, def_idx, jget(v, "setup"));
        // The constructor's traffic (victoryOff/stamp/sfx/voice/emit) is not
        // part of the ko stream — the probe clears `calls` before ko too.
        hooks.calls.clear();
        assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{ctx}: rng before ko");

        let m_move = match jget(v, "m") {
            J::Null => None,
            J::Obj(_) => Some(build_m(jget(v, "m"))),
            other => panic!("{ctx}: m must be object or null, got {other:?}"),
        };
        m.ko(att_idx, def_idx, m_move.as_ref(), &mut hooks);

        // --- match-level state
        check_str(ctx, "phase", as_str(jget(v, "phase")), m.phase);
        check_num(ctx, "pf", as_num(jget(v, "pf")), m.pf);
        check_num(ctx, "slow", as_num(jget(v, "slow")), m.slow);
        check_num(ctx, "hitstop", as_num(jget(v, "hitstop")), m.hitstop);
        check_num(ctx, "punch", as_num(jget(v, "punch")), m.punch);
        check_num(ctx, "shakeT", as_num(jget(v, "shakeT")), m.shake_t);
        check_num(ctx, "shakeMag", as_num(jget(v, "shakeMag")), m.shake_mag);
        cmp_opt_idx(ctx, "koWinner", jget(v, "koWinner"), m.ko_winner);
        cmp_opt_idx(ctx, "koLoser", jget(v, "koLoser"), m.ko_loser);

        // --- stream safety: ko draws nothing from the shared stream
        assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{ctx}: rng after ko (ko must draw nothing)");

        // --- fighter snapshots (full snaps also prove ko is read-only on the
        // attacker: every attacker field matches its post-construction value)
        compare_snap(ctx, jget(v, "a"), &m.f[0], def_idx == 0);
        compare_snap(ctx, jget(v, "b"), &m.f[1], def_idx == 1);
        // The attacker's visualGroundKO stays at the port default (JS: undefined,
        // dropped from the snap — both falsy; see compare_snap).
        assert!(!m.f[att_idx].visual_ground_ko, "{ctx}: attacker visualGroundKO must stay false");

        // --- the six-call presentation stream, in source order
        let expected = jget(v, "calls");
        assert!(
            jcmp(expected, &J::Arr(hooks.calls.clone())),
            "{ctx}: calls mismatch\n  expected {expected:?}\n  got      {:?}",
            hooks.calls
        );
    }
    assert_eq!(n, 14, "ko vector count");
}

#[test]
fn ko_coverage() {
    let vectors = load_vectors("ko-vectors.jsonl");
    assert_eq!(vectors.len(), 14, "total ko vector count");

    // visualGroundKO branch coverage: 10 true / 4 false
    // (false = airborne, launch, super, launch-super).
    let vgo = vectors.iter().filter(|v| as_bool(jget(def_snap(v), "visualGroundKO"))).count();
    assert_eq!(vgo, 10, "visualGroundKO true count");

    // Both announce variants, kind 'ko' on every vector: 12 Ippon / 2 ISSEN.
    let ippon = vectors
        .iter()
        .filter(|v| {
            let c = as_arr(&calls_of(v)[0]);
            as_str(&c[1]) == "一本！ Ippon!" && as_str(&c[2]) == "ko"
        })
        .count();
    assert_eq!(ippon, 12, "Ippon announce count");
    let issen = vectors
        .iter()
        .filter(|v| {
            let c = as_arr(&calls_of(v)[0]);
            as_str(&c[1]) == "一閃 ISSEN" && as_str(&c[2]) == "ko"
        })
        .count();
    assert_eq!(issen, 2, "ISSEN announce count");

    // emit super flag: 2 true (super, launch-super) / 12 false.
    let sup = vectors
        .iter()
        .filter(|v| as_bool(jget(&as_arr(&calls_of(v)[5])[2], "super")))
        .count();
    assert_eq!(sup, 2, "emit super=true count");

    // Knockback direction: both signs observed (negative = left, swap).
    let neg = vectors.iter().filter(|v| as_num(jget(def_snap(v), "vx")) < 0.0).count();
    assert_eq!(neg, 2, "negative vx count");

    // shake(): 12 fresh (16), 1 pre-max keeps (20), 1 disabled (0).
    let fresh = vectors.iter().filter(|v| as_num(jget(v, "shakeT")) == 16.0).count();
    assert_eq!(fresh, 12, "shakeT==16 count");
    let pre = vectors.iter().filter(|v| as_num(jget(v, "shakeT")) == 20.0).count();
    assert_eq!(pre, 1, "shakeT==20 count");
    let dis = vectors.iter().filter(|v| as_num(jget(v, "shakeT")) == 0.0).count();
    assert_eq!(dis, 1, "shakeT==0 count");
    // The disabled vector is exactly the one whose setup pins shakeEnabled=false.
    let dis_setup = vectors
        .iter()
        .filter(|v| match jget_opt(jget(v, "setup"), "shakeEnabled") {
            Some(b) => !as_bool(b),
            None => false,
        })
        .count();
    assert_eq!(dis_setup, 1, "shakeEnabled=false setup count");

    // Planted observable state: a live move (proves the move-null clear), a
    // non-knockdown state (proves the state overwrite), and hp 0 (proves ko
    // never touches hp).
    let planted_move = vectors.iter().filter(|v| jget_opt(jget(v, "setup"), "defMove").is_some()).count();
    assert_eq!(planted_move, 1, "defMove planted count");
    let planted_state = vectors.iter().filter(|v| jget_opt(jget(v, "setup"), "defState").is_some()).count();
    assert_eq!(planted_state, 1, "defState planted count");
    let hp0 = vectors.iter().filter(|v| as_num(jget(def_snap(v), "hp")) == 0.0).count();
    assert_eq!(hp0, 1, "hp==0 count");

    // Stream safety: construction draws exactly once (speakIntro) and ko draws
    // nothing, on every vector.
    for v in &vectors {
        let id = as_str(jget(v, "id"));
        assert_eq!(as_num(jget(v, "rngBefore")), 1.0, "{id}: rng after construction");
        assert_eq!(as_num(jget(v, "rngBefore")), as_num(jget(v, "rngAfter")), "{id}: rng drift across ko");
        // Every voice call: line 'ko', effective chance 1, index null.
        let vc = as_arr(&calls_of(v)[4]);
        assert_eq!(as_str(&vc[0]), "voice", "{id}: call 5 must be voice");
        assert_eq!(as_str(&vc[2]), "ko", "{id}: voice line");
        check_num(id, "voice chance", 1.0, as_num(&vc[4]));
        assert!(matches!(vc[5], J::Null), "{id}: voice index must be null");
    }
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("ko-vectors.jsonl");
    assert_eq!(vectors.len(), 14, "total ko vector count");
    // Every id is unique — a duplicate would silently double-count a scenario.
    let mut ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
}