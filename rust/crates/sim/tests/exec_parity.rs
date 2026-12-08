//! exec_parity.rs — U1-P5b execution-layer gate: `runMove` per-frame traffic
//! and the effect calls it fires, mirrored from the JS oracle.
//!
//! Oracle: `node rust/tools/probe_moves.mjs` (GROUP 4) imports the REAL
//! js/fighter.js Fighter + js/roster.js, runs every roster special and super
//! tick-by-tick, and emits into tests/move-vectors.jsonl:
//!
//!   frame tokens — {id: "<prefix>.f<N>", t: "frame", f, mf, state, ctr, act,
//!                   vx, vy, y, hp, focus, invuln, hitCount, buffs}
//!   call  tokens — {id: "<prefix>", t: "call", f, name, args: [...]}
//!                   (f=0 = construction-time traffic: voice/superFlash)
//!   tail  tokens — "<prefix>.moved" (bool), ".endState" (str), ".endMf" (num)
//!
//! Scenarios: `exec.sp.<fid>.<i>` (60), `exec.super.<fid>` (15), plus `.land`
//! variants (13) for rise/leap specials — runMove never integrates y, so the
//! probe plants the fighter on the ground (y=0, vy=0) at frame startup+3 to
//! exercise the :395-400 grounded branch; the pure variant pins the :399
//! hold-recovery branch instead.
//!
//! This gate rebuilds each scenario with the Rust port and a RecordingHooks
//! sink (same call names/args/order as the probe mock), replays the identical
//! loop, and compares every token. Numbers compare by to_bits(); the buffs
//! string compares as text (JS `String()` and Rust `Display` agree on the
//! small integer/decimal values roster buffs carry).
//!
//! Regenerate the vectors after ANY change to js/fighter.js, js/roster.js,
//! js/audio.js, js/evasion.js or js/body-scale.js.

use rokugan_sim::data;
use rokugan_sim::fighter::{Breath, Fighter, State};
use rokugan_sim::model::{Proj, Special};

// ---------------------------------------------------------------- JSON reader

#[derive(Debug, Clone)]
enum J {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Arr(Vec<J>),
}

/// Flat-JSON object parser; values are scalars or arrays of scalars (call
/// args). Numbers parse via str::parse (core, correctly rounded).
fn parse_obj(line: &str) -> Vec<(String, J)> {
    let b = line.as_bytes();
    let mut i = 0;
    skip_ws(b, &mut i);
    assert_eq!(b[i], b'{', "not an object: {line}");
    i += 1;
    let mut out = Vec::new();
    skip_ws(b, &mut i);
    if b[i] == b'}' {
        return out;
    }
    loop {
        skip_ws(b, &mut i);
        assert_eq!(b[i], b'"', "expected key quote at {i}: {line}");
        let (k, ni) = parse_string(b, i);
        i = ni;
        skip_ws(b, &mut i);
        assert_eq!(b[i], b':', "expected ':' after key {k}");
        i += 1;
        skip_ws(b, &mut i);
        let (v, ni) = parse_value(b, i);
        i = ni;
        out.push((k, v));
        skip_ws(b, &mut i);
        match b[i] {
            b',' => i += 1,
            b'}' => break,
            other => panic!("expected ',' or '}}' at {i} (got {}): {line}", other as char),
        }
    }
    out
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && (b[*i] == b' ' || b[*i] == b'\t' || b[*i] == b'\n' || b[*i] == b'\r') {
        *i += 1;
    }
}

fn parse_value(b: &[u8], mut i: usize) -> (J, usize) {
    match b[i] {
        b'"' => {
            let (s, ni) = parse_string(b, i);
            (J::Str(s), ni)
        }
        b'[' => {
            i += 1;
            let mut arr = Vec::new();
            skip_ws(b, &mut i);
            if b[i] == b']' {
                return (J::Arr(arr), i + 1);
            }
            loop {
                skip_ws(b, &mut i);
                let (v, ni) = parse_value(b, i);
                arr.push(v);
                i = ni;
                skip_ws(b, &mut i);
                match b[i] {
                    b',' => i += 1,
                    b']' => return (J::Arr(arr), i + 1),
                    other => panic!("expected ',' or ']' at {i} (got {})", other as char),
                }
            }
        }
        b't' => {
            assert_eq!(&b[i..i + 4], b"true", "bad literal");
            (J::Bool(true), i + 4)
        }
        b'f' => {
            assert_eq!(&b[i..i + 5], b"false", "bad literal");
            (J::Bool(false), i + 5)
        }
        b'n' => {
            assert_eq!(&b[i..i + 4], b"null", "bad literal");
            (J::Null, i + 4)
        }
        _ => {
            let start = i;
            while i < b.len() && matches!(b[i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                i += 1;
            }
            let s = std::str::from_utf8(&b[start..i]).unwrap();
            (J::Num(s.parse::<f64>().unwrap_or_else(|e| panic!("bad number {s:?}: {e}"))), i)
        }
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
                b'n' => s.push('\n'),
                b't' => s.push('\t'),
                b'r' => s.push('\r'),
                other => s.push(other as char),
            }
        } else {
            s.push(b[i] as char);
        }
        i += 1;
    }
    (s, i + 1)
}

fn jget<'a>(obj: &'a [(String, J)], key: &str) -> &'a J {
    obj.iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .unwrap_or_else(|| panic!("missing field {key}"))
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

// ------------------------------------------------------- recording hooks sink

/// One recorded call argument, mirroring the probe's fmtArg output shape.
#[derive(Debug, Clone)]
enum Arg {
    Num(f64),
    Str(String),
    Bool(bool),
    Null,
}

#[derive(Debug, Clone)]
struct RecCall {
    name: String,
    args: Vec<Arg>,
}

/// SimHooks that records every effect call — the Rust mirror of the probe's
/// recording game mock (same names, same arg shapes, same order).
#[derive(Default)]
struct RecHooks {
    calls: Vec<RecCall>,
}

impl RecHooks {
    fn push(&mut self, name: &str, args: Vec<Arg>) {
        self.calls.push(RecCall { name: name.to_string(), args });
    }
    fn drain_all(&mut self) -> Vec<RecCall> {
        std::mem::take(&mut self.calls)
    }
}

impl rokugan_sim::fighter::SimHooks for RecHooks {
    fn dust(&mut self, x: f64, y: f64, dir: f64, z: f64) {
        self.push("dust", vec![Arg::Num(x), Arg::Num(y), Arg::Num(dir), Arg::Num(z)]);
    }
    fn sfx(&mut self, name: &str, delay: f64, vol: f64) {
        self.push("sfx", vec![Arg::Str(name.to_string()), Arg::Num(delay), Arg::Num(vol)]);
    }
    fn weapon_pickup(&mut self, _f: &mut Fighter) {
        // The probe mock's onPickup records nothing; pickup never fires in exec.
    }
    fn drop_pos(&self, _id: u64) -> Option<(f64, f64)> {
        None
    }
    fn voice(&mut self, id: &str, line: &str, side: i32, chance: f64) {
        self.push(
            "voice",
            vec![Arg::Str(id.to_string()), Arg::Str(line.to_string()), Arg::Num(side as f64), Arg::Num(chance)],
        );
    }
    fn aura(&mut self, f: &Fighter, color: u32, frames: f64) {
        self.push("aura", vec![Arg::Num(f.side as f64), Arg::Num(color as f64), Arg::Num(frames)]);
    }
    fn popup(&mut self, f: &Fighter, text: &str, color: Option<u32>) {
        self.push(
            "popup",
            vec![
                Arg::Num(f.side as f64),
                Arg::Str(text.to_string()),
                match color {
                    Some(c) => Arg::Num(c as f64),
                    None => Arg::Null,
                },
            ],
        );
    }
    fn notes(&mut self, f: &Fighter) {
        self.push("notes", vec![Arg::Num(f.side as f64)]);
    }
    fn heal_numbers(&mut self, f: &Fighter, n: f64) {
        self.push("healNumbers", vec![Arg::Num(f.side as f64), Arg::Num(n)]);
    }
    fn quake(&mut self, x: f64, color: u32, z: f64) {
        self.push("quake", vec![Arg::Num(x), Arg::Num(color as f64), Arg::Num(z)]);
    }
    fn shake(&mut self, mag: f64) {
        self.push("shake", vec![Arg::Num(mag)]);
    }
    fn breath_fx(&mut self, f: &Fighter, breath: Breath) {
        self.push(
            "breath",
            vec![
                Arg::Num(f.side as f64),
                Arg::Num(breath.range),
                match breath.color {
                    Some(c) => Arg::Num(c as f64),
                    None => Arg::Null,
                },
                Arg::Bool(breath.dragon),
            ],
        );
    }
    fn super_flash(&mut self, f: &Fighter, sp: &Special) {
        self.push("superFlash", vec![Arg::Num(f.side as f64), Arg::Str(sp.id.to_string())]);
    }
    fn spawn_projectile(&mut self, f: &mut Fighter, proj: &Proj, strength: f64, is_super: bool, return_weapon: bool) {
        self.push(
            "spawnProjectile",
            vec![
                Arg::Num(f.side as f64),
                Arg::Str(proj.kind.to_string()),
                Arg::Num(strength),
                Arg::Bool(is_super),
                Arg::Bool(return_weapon),
            ],
        );
    }
    fn spawn_pillar(&mut self, f: &Fighter, sp: &'static Special) {
        self.push("spawnPillar", vec![Arg::Num(f.side as f64), Arg::Str(sp.id.to_string())]);
    }
    fn teleport_behind(&mut self, f: &mut Fighter) {
        self.push("teleportBehind", vec![Arg::Num(f.side as f64)]);
    }
}

// ------------------------------------------------------------- scenario model

#[derive(Debug)]
struct FrameExp {
    f: f64,
    mf: f64,
    state: String,
    ctr: bool,
    act: bool,
    vx: f64,
    vy: f64,
    y: f64,
    hp: f64,
    focus: f64,
    invuln: f64,
    hit_count: f64,
    buffs: String,
}

#[derive(Debug)]
struct CallExp {
    f: f64,
    name: String,
    args: Vec<J>,
}

#[derive(Debug)]
enum Event {
    Frame(FrameExp),
    Call(CallExp),
    Moved(bool),
    EndState(String),
    EndMf(f64),
}

struct Scenario {
    prefix: String,
    fid: String,
    /// Some(i) = specials[i]; None = the super.
    idx: Option<usize>,
    land: bool,
    events: Vec<Event>,
}

/// `<prefix>.f<N>` -> prefix (frame tokens only).
fn strip_frame_suffix(id: &str) -> Option<&str> {
    let pos = id.rfind(".f")?;
    let (pre, num) = id.split_at(pos);
    let digits = &num[2..];
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(pre)
}

fn load_scenarios() -> Vec<Scenario> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/move-vectors.jsonl");
    let text = std::fs::read_to_string(path).expect("read move-vectors.jsonl (run: node rust/tools/probe_moves.mjs)");
    let mut order: Vec<String> = Vec::new();
    let mut map: std::collections::HashMap<String, Scenario> = std::collections::HashMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let obj = parse_obj(line);
        let t = as_str(jget(&obj, "t")).to_string();
        let id = as_str(jget(&obj, "id")).to_string();
        if !id.starts_with("exec.") {
            continue;
        }
        let (prefix, event) = match t.as_str() {
            "frame" => {
                let prefix = strip_frame_suffix(&id)
                    .unwrap_or_else(|| panic!("frame token id without .f<N> suffix: {id}"))
                    .to_string();
                let ev = Event::Frame(FrameExp {
                    f: as_num(jget(&obj, "f")),
                    mf: as_num(jget(&obj, "mf")),
                    state: as_str(jget(&obj, "state")).to_string(),
                    ctr: as_bool(jget(&obj, "ctr")),
                    act: as_bool(jget(&obj, "act")),
                    vx: as_num(jget(&obj, "vx")),
                    vy: as_num(jget(&obj, "vy")),
                    y: as_num(jget(&obj, "y")),
                    hp: as_num(jget(&obj, "hp")),
                    focus: as_num(jget(&obj, "focus")),
                    invuln: as_num(jget(&obj, "invuln")),
                    hit_count: as_num(jget(&obj, "hitCount")),
                    buffs: as_str(jget(&obj, "buffs")).to_string(),
                });
                (prefix, ev)
            }
            "call" => {
                let ev = Event::Call(CallExp {
                    f: as_num(jget(&obj, "f")),
                    name: as_str(jget(&obj, "name")).to_string(),
                    args: as_arr(jget(&obj, "args")).clone(),
                });
                (id.clone(), ev)
            }
            "bool" if id.ends_with(".moved") => {
                (id.trim_end_matches(".moved").to_string(), Event::Moved(as_bool(jget(&obj, "v"))))
            }
            "str" if id.ends_with(".endState") => {
                (id.trim_end_matches(".endState").to_string(), Event::EndState(as_str(jget(&obj, "v")).to_string()))
            }
            "num" if id.ends_with(".endMf") => {
                (id.trim_end_matches(".endMf").to_string(), Event::EndMf(as_num(jget(&obj, "v"))))
            }
            _ => continue, // non-exec scalars belong to other gates
        };
        let entry = map.entry(prefix.clone()).or_insert_with(|| {
            order.push(prefix.clone());
            let (fid, idx, land) = parse_prefix(&prefix);
            Scenario { prefix: prefix.clone(), fid, idx, land, events: Vec::new() }
        });
        entry.events.push(event);
    }
    let mut out: Vec<Scenario> = order.iter().map(|p| map.remove(p).unwrap()).collect();
    // Roster order is the probe's emission order; sort by prefix for a stable,
    // readable failure order.
    out.sort_by(|a, b| a.prefix.cmp(&b.prefix));
    out
}

fn parse_prefix(prefix: &str) -> (String, Option<usize>, bool) {
    let parts: Vec<&str> = prefix.split('.').collect();
    assert_eq!(parts[0], "exec", "bad scenario prefix {prefix}");
    match parts[1] {
        "sp" => {
            assert!(parts.len() == 4 || parts.len() == 5, "bad sp prefix {prefix}");
            let land = parts.len() == 5;
            (parts[2].to_string(), Some(parts[3].parse().unwrap()), land)
        }
        "super" => {
            assert!(parts.len() == 3 || parts.len() == 4, "bad super prefix {prefix}");
            let land = parts.len() == 4;
            (parts[2].to_string(), None, land)
        }
        other => panic!("unknown scenario kind {other} in {prefix}"),
    }
}

// ------------------------------------------------------------------- replay

fn arg_eq(ctx: &str, i: usize, expected: &J, actual: &Arg) {
    match (expected, actual) {
        (J::Num(a), Arg::Num(b)) => check_num(ctx, &format!("args[{i}]"), *a, *b),
        (J::Str(a), Arg::Str(b)) => assert_eq!(a.as_str(), b.as_str(), "{ctx}: args[{i}]"),
        (J::Bool(a), Arg::Bool(b)) => assert_eq!(a, b, "{ctx}: args[{i}]"),
        (J::Null, Arg::Null) => {}
        _ => panic!("{ctx}: args[{i}] type mismatch: expected {expected:?}, got {actual:?}"),
    }
}

/// Replay one scenario against the Rust port and compare every event.
fn replay_and_compare(sc: &Scenario) {
    let ctx = sc.prefix.as_str();
    let def = data::fighter_def(&sc.fid);
    let mut f = Fighter::new(def, 1);
    let mut hooks = RecHooks::default();
    f.state = State::Idle; // mirrors the probe's explicit pre-state
    let sp: &'static Special = match sc.idx {
        Some(i) => &def.specials[i],
        None => {
            f.rage = 50.0;
            f.rage_t = 3.0; // the super resets both — f=0 calls pin the reset
            &def.super_move
        }
    };
    let is_super = sc.idx.is_none();
    f.start_special(sp, if is_super { 2.0 } else { 1.0 }, is_super, &mut hooks);

    let mut ei = 0usize;
    // construction-time calls (f=0)
    for c in hooks.drain_all() {
        let Event::Call(exp) = &sc.events[ei] else { panic!("{ctx}: expected a call event, got {:?}", sc.events[ei]) };
        assert_eq!(exp.f, 0.0, "{ctx}: first call should be construction-time (f=0)");
        assert_eq!(exp.name, c.name, "{ctx}: call f0 name");
        assert_eq!(exp.args.len(), c.args.len(), "{ctx}: call f0 {} arg count", c.name);
        for (i, (e, a)) in exp.args.iter().zip(c.args.iter()).enumerate() {
            arg_eq(&format!("{ctx} call f0 {}", c.name), i, e, a);
        }
        ei += 1;
    }

    let m = f.move_.as_ref().expect("start_special leaves a move");
    let total = m.total.ceil();
    let startup = m.startup;
    let max_f = total + 6.0;
    let has_air = m.rise.is_some() || m.leap.is_some();
    let mut landed = false;

    let max_i = max_f as i32;
    let mut frame_i = 1i32;
    loop {
        if frame_i > max_i {
            break;
        }
        let frame = frame_i as f64;
        frame_i += 1;
        if sc.land && !landed && f.move_.is_some() && has_air && frame == startup + 3.0 {
            f.y = 0.0;
            f.vy = 0.0;
            landed = true;
        }
        if f.move_.is_none() || f.state != State::Attack {
            break;
        }
        let mark = hooks.calls.len();
        f.run_move(&mut hooks);

        // frame token
        let Some(Event::Frame(exp)) = sc.events.get(ei) else {
            panic!("{ctx}: expected a frame event at tick {frame}, got {:?} (or none left)", sc.events.get(ei));
        };
        let c = format!("{ctx} f{frame}");
        check_num(&c, "f", exp.f, frame);
        check_num(&c, "mf", exp.mf, f.mf);
        assert_eq!(exp.state, f.state.as_str(), "{c}: state");
        assert_eq!(exp.ctr, f.countering, "{c}: countering");
        assert_eq!(exp.act, f.is_active(), "{c}: isActive");
        check_num(&c, "vx", exp.vx, f.vx);
        check_num(&c, "vy", exp.vy, f.vy);
        check_num(&c, "y", exp.y, f.y);
        check_num(&c, "hp", exp.hp, f.hp);
        check_num(&c, "focus", exp.focus, f.focus);
        check_num(&c, "invuln", exp.invuln, f.general_invuln);
        check_num(&c, "hitCount", exp.hit_count, f.hit_count);
        let buffs = f
            .buffs
            .iter()
            .map(|(k, b)| format!("{}={}:{}", k.as_str(), b.t, b.mag))
            .collect::<Vec<_>>()
            .join(";");
        assert_eq!(exp.buffs, buffs, "{c}: buffs");
        ei += 1;

        // calls fired this tick
        let fired: Vec<RecCall> = hooks.calls.drain(mark..).collect();
        for call in &fired {
            let Some(Event::Call(exp)) = sc.events.get(ei) else {
                panic!("{ctx}: expected a call event at tick {frame}, got {:?} (or none left)", sc.events.get(ei));
            };
            check_num(&format!("{ctx} call f{} {}", call.name, frame), "f", exp.f, frame);
            assert_eq!(exp.name, call.name, "{ctx}: call name at f{frame}");
            assert_eq!(exp.args.len(), call.args.len(), "{ctx}: call {} arg count at f{frame}", call.name);
            for (i, (e, a)) in exp.args.iter().zip(call.args.iter()).enumerate() {
                arg_eq(&format!("{ctx} call f{frame} {}", call.name), i, e, a);
            }
            ei += 1;
        }
    }

    // tail tokens
    for (slot, event) in sc.events[ei..].iter().enumerate() {
        let c = format!("{ctx} tail[{slot}]");
        match event {
            Event::Moved(want) => assert_eq!(*want, f.move_.is_some(), "{c}: moved"),
            Event::EndState(want) => assert_eq!(want, f.state.as_str(), "{c}: endState"),
            Event::EndMf(want) => check_num(&c, "endMf", *want, f.mf),
            other => panic!("{c}: unexpected event {other:?}"),
        }
        ei += 1;
    }
    assert_eq!(ei, sc.events.len(), "{ctx}: {}/{} events consumed", ei, sc.events.len());
}

// --------------------------------------------------------------------- tests

#[test]
fn exec_specials_match() {
    let scenarios = load_scenarios();
    let sp: Vec<&Scenario> = scenarios.iter().filter(|s| s.prefix.starts_with("exec.sp.")).collect();
    // 15 fighters × 4 specials = 60 pure, + 12 rise/leap land variants.
    assert_eq!(sp.len(), 72, "exec.sp scenario count: {}", sp.len());
    let mut n_land = 0;
    for s in &sp {
        if s.land {
            n_land += 1;
        }
        replay_and_compare(s);
    }
    assert_eq!(n_land, 12, "exec.sp land-variant count: {n_land}");
}

#[test]
fn exec_supers_match() {
    let scenarios = load_scenarios();
    let su: Vec<&Scenario> = scenarios.iter().filter(|s| s.prefix.starts_with("exec.super.")).collect();
    // 15 supers, + Sachiko's leap super land variant.
    assert_eq!(su.len(), 16, "exec.super scenario count: {}", su.len());
    let mut n_land = 0;
    for s in &su {
        if s.land {
            n_land += 1;
        }
        replay_and_compare(s);
    }
    assert_eq!(n_land, 1, "exec.super land-variant count: {n_land}");
}

#[test]
fn exec_every_token_attributed() {
    // No exec frame/call/tail token may sit outside a parsed scenario, and the
    // totals must match the probe's log line.
    let scenarios = load_scenarios();
    let frames: usize = scenarios.iter().map(|s| s.events.iter().filter(|e| matches!(e, Event::Frame(_))).count()).sum();
    let calls: usize = scenarios.iter().map(|s| s.events.iter().filter(|e| matches!(e, Event::Call(_))).count()).sum();
    assert_eq!(frames, 3725, "frame token total");
    assert_eq!(calls, 230, "call token total");
    assert_eq!(scenarios.len(), 88, "scenario total");
}