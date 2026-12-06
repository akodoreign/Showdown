//! projectile_update_parity.rs — U1-P9 gate: Match::update_projectiles
//! (game.js:569-595) + puff (:596) + spawn_pillar (:597-602) +
//! update_pillars (:603-613), and the ProjArg widening of hit (:336-439)
//! that the projectile/pillar contact paths drive.
//!
//! update_projectiles: per projectile — x += vx; if arc { vy += -18/3600;
//! y += vy; if (y <= 0.15) { life = 0; sparks; if (effect?.poison) puff } };
//! life--; if (cd > 0) cd--; then the contact scan (target BY SIDE, hb from
//! the POST-motion x/y, cd <= 0 AND |p.z - target.z| < size + .25 AND
//! overlap(hb, hurtbox) -> hitCount++, cd = 6, hit(owner, target, move, p),
//! then hitCount >= hits -> dead); then |x| > STAGE_HALF + 3 || life <= 0 ->
//! dead. Then the pairwise CANCEL pass over the LIVE list (ordered pairs
//! i != j, skip either-dead INCLUDING this pass's marks): p.owner !==
//! q.owner && |dz| < p.size+q.size && |dx| < p.size+q.size && |dy| < 0.8 ->
//! super eats non-super else both die; sfx impactDust(element) / block(edge)
//! / woodGuard. Then filter dead.
//! puff (game.js:596): 20 particles x TWO rng draws = 40 draws per puff
//! (render-only emit, but the STREAM advance is sim-observable — pinned by
//! the sayo bitterroot arc+poison ground vector; poison 0 is falsy -> no
//! puff, rng pure).
//! spawn_pillar (game.js:597-602): x/z = the TARGET's position frozen at
//! spawn (target BY SIDE), t = sp.delay, record {owner, x, z, t, sp}.
//! update_pillars (game.js:603-613): --p.t === 0 (EXACT) -> sfx 'pillar' +
//! shake(5) + (|p.z - target.z| < .8 AND overlap({x0:p.x-.55,x1:p.x+.55,
//! y0:0,y1:2.2}, hurtbox) -> hit(owner, target, {literal}, {x:p.x,y:1,vx:0}
//! — the BARE proj literal, material 'element', razor-evade dead-mark is a
//! no-op)); filter t > 0.
//!
//! Oracle: `node rust/tools/probe_projupdate.mjs` imports the REAL js/game.js
//! Match + js/roster.js over the record-sim ctx stub surface, constructs a
//! match, seeds both fighters (BASE + per-scenario setup: position/state/hp/
//! countering/move literal/buffs), runs an op list (spawn / seed-proj /
//! update-projectiles / update-pillars / tick / spawn-pillar / seed-pillar /
//! seed / seed-match / start-round) and records hitSnap (29 keys), projSnap
//! (17), pillarSnap (5), matchSnap (18 keys, pillars between projectiles and
//! drops) and the ordered hook stream. Calls are cleared after seeding so the
//! stream belongs to the ops alone; rngBefore IS kept (speakIntro's draw).
//!
//! Port notes the gate depends on:
//!   - hit's proj param is `Option<ProjArg>`: List(idx) indexes the live list
//!     (razor-evade marks it dead); Bare{x,vx} is the pillar's synthetic
//!     pseudo-proj (no ledger spend, invulnAgainst(null), no counter
//!     intercept, material 'element', razor CAN evade — the dead-mark on a
//!     Bare literal is a discarded no-op).
//!   - overlap(a, Option<b>) (game.js:17) is a free fn in fighter.rs: strict
//!     <, None never overlaps.
//!   - The cancel pass reads dead marks AS IT GOES (pu.cancel.triple: A+B
//!     cancel -> both die, then C skips the dead A/B and survives).
//!   - puff draws 40 from Match.rng (20 particles x 2) — the stream advance
//!     is the sim effect; the sparks emit is render-only.
//!   - The contact scan reads the POST-motion x/y (x += vx and the arc y
//!     update happen BEFORE the hurtbox test), so a seeded projectile is
//!     tested one tick advanced.
//!
//! The gate replays each vector's ops against the Rust port and compares
//! key-order-sensitively with to_bits() numbers (check_val):
//!   - both fighters' hitSnap (29 keys), the matchSnap (18 keys — projectiles
//!     + pillars + drops + grasp) and the exact call stream — every field,
//!     every key order, every payload.
//!   - rngBefore/rngAfter (replay asserts both sides).
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::data;
use rokugan_sim::fighter::{Buff, BuffKind, Fighter, Intent, Move, State};
use rokugan_sim::matchsim::{EmitPayload, Grasp, Match, MatchHooks, MatchOpts, Pillar, Projectile};
use rokugan_sim::model::{Effect, Special};

// ---------------------------------------------------------------- JSON reader
// Copied from hit_parity.rs (P7h gate). The grab vectors exercise every
// variant: setup/post objects, ops + calls + buffs arrays, booleans,
// strings (ids, states, move names, popup texts, the CJK '一本！ Ippon!'
// announce), numbers and null (move null, koWinner/koLoser/grasp null,
// voice index null, grasp.press null).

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
/// probe pushes (probe_grab.mjs:98-123), so the gate compares the streams
/// element-for-element. update_grasp reaches popup/emit directly and hit
/// reaches voice/sfx/emit/popup/flash; try_grasp reaches popup/sfx/emit and
/// ko() announce/duck/flash/shake/voice; the trait demands every arm, and a
/// stray emit anywhere would fail the stream comparison loudly instead of
/// silently.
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
            // throwBreak fires only from updateGrasp (game.js:291) — the
            // ug.break.* vectors pin its exact key order + defender side.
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
                // tryGrab adds {move} — the tg vectors pin that 4-key set).
                // Optional fields are appended only when Some, reproducing
                // each site's exact key set AND order — check_val is
                // order-sensitive.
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
/// data_parity tests). The grab vectors resolve trollbreaker (natsuko) and
/// drainblood (katsuo); specialOf null falls back to the attacker's own def.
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
// Move.name / Move.guard / counter_anim / effect text / Intent.btn are
// &'static str in Rust (the E0597 lesson from grasp_parity.rs — JSONL
// strings are owned, so every literal the vectors can contain gets an
// explicit arm; anything else panics loudly).

fn static_name(s: &str) -> &'static str {
    match s {
        // The razor counter literal the projupdate vectors seed (defender
        // countering + razor move; hit :349 reads move.def.id === 'razor').
        "razor" => "razor",
        other => panic!("unknown move name in vector: {other}"),
    }
}

fn static_guard(s: &str) -> &'static str {
    match s {
        "throw" => "throw",
        other => panic!("unknown guard in vector: {other}"),
    }
}

fn static_btn(s: &str) -> &'static str {
    match s {
        // The fighter.js button set; the grab vectors use 'A' (def break,
        // :288) and 'C' (att release, :294).
        "A" => "A",
        "B" => "B",
        "C" => "C",
        "D" => "D",
        "HK" => "HK",
        other => panic!("unknown btn in vector: {other}"),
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

/// JS state strings (record-sim schema) -> Rust State. 'graspHold'/'grasped'
/// are the camelCase strings the grasp vectors seed (fighter.js state names).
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

/// A move literal from the vectors — the THROW literal (probe_grab.mjs:211-
/// 220) and its effect-carrying variants (stun-exit). Absent fields keep the
/// Move::blank defaults. The literal's `frames` key is render-only (JS
/// pickFrame's crash guard, game.js:308) and is never read. `defSpecial:
/// 'fighter.id'` resolves to the real roster Special exactly like the
/// probe's resolveMove (probe_grab.mjs:174-183) — no grab vector uses it.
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

/// FIELDS — the probe's seedable fighter keys (probe_grab.mjs:164-165), in
/// seed order.
const FIELDS: [&str; 20] = [
    "x", "y", "z", "vx", "vy", "vz", "facing", "state", "sf", "mf", "stun",
    "hitCount", "lastHitF", "hitDoneFrame", "flash", "combo", "afterimage",
    "hp", "rage", "rageT",
];

/// Mirror of seedFighter (probe_grab.mjs:185-194): FIELDS subset, move
/// (resolveMove or null), buffs (whole-object replace), intent — WITH btn
/// (:189 `btn: s.intent.btn ?? null`; update_grasp reads it at :288/:294 —
/// the one divergence from probe_hit's seeder, which drops btn) —
/// generalInvuln, countering, disarmed, hidden.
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
            btn: jget_opt(iv, "btn").filter(|b| !matches!(b, J::Null)).map(|b| static_btn(as_str(b))),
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

/// Mirror of applyMatchSeed (probe_grab.mjs:196-205): phase, round, grasp
/// ([attIdx, defIdx] -> indices with the press/breakPress buffers cleared,
/// recorded as sides), hitstop, punch, combo. The set-press/set-breakpress
/// ops write the buffers afterwards.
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

// --------------------------------------------------------------- snapshots

/// BUFF_KEYS — the probe's record order (probe_grab.mjs:126). The probe
/// FILTERS by this order (not insertion order), so re-setting a buff kind
/// never moves it in the snapshot.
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

/// hitSnap (probe_projupdate.mjs) — the 27 record-sim keys PLUS the two
/// move-mutation fields after "move" (29 keys, exact order):
/// moveGraspRelease = f.move.graspRelease with undefined/null normalized to
/// null (:136), moveLaunch = !!(f.move && f.move.launch) (:137). The port's
/// Move.grasp_release is Option<f64> (None mirrors undefined/null) and
/// Move.launch a plain bool, so the raw fields record identically. The
/// probe's other undefined normalizations (hitDoneFrame -1, hitShake 0,
/// punch 0) equal the Rust field initials, as in the hit gate.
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
        (
            "moveGraspRelease".into(),
            f.move_.as_ref().and_then(|m| m.grasp_release).map_or(J::Null, J::Num),
        ),
        ("moveLaunch".into(), J::Bool(f.move_.as_ref().map_or(false, |m| m.launch))),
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

/// projSnap (probe_projupdate.mjs) — record-sim's 16 fields + dead (17).
/// owner is the projectile's fighter SIDE (p.owner is the Rust index into
/// Match.f). The projupdate vectors spawn + mutate live projectiles, so this
/// mapper records every projectile the update pass leaves behind.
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

/// pillarSnap (probe_projupdate.mjs) — {owner SIDE, x, z, t, id}. owner is
/// the pillar's fighter SIDE (p.owner is the Rust index into Match.f); id is
/// the special's id (katsuo taint). Field order is part of the contract.
fn pillar_snap(p: &Pillar, owner_side: i32) -> J {
    J::Obj(vec![
        ("owner".into(), J::Num(owner_side as f64)),
        ("x".into(), J::Num(p.x)),
        ("z".into(), J::Num(p.z)),
        ("t".into(), J::Num(p.t)),
        ("id".into(), J::Str(p.sp.id.into())),
    ])
}

/// matchSnap (probe_projupdate.mjs) — 18 keys, exact order (pillars sits
/// between projectiles and drops). koWinner/
/// koLoser record the fighter SIDE (null when unset); drops record
/// {x, z, t, f:side}; grasp records {att, def} sides or null — the press/
/// breakPress buffers are gate-internal (the probe's JS object carries them
/// but matchSnap never records them; the set-press/set-breakpress ops
/// reproduce their effect).
fn match_snap(m: &Match) -> J {
    let projectiles = J::Arr(m.projectiles.iter().map(|p| proj_snap(p, m.f[p.owner].side)).collect());
    let pillars = J::Arr(m.pillars.iter().map(|p| pillar_snap(p, m.f[p.owner].side)).collect());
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
        ("pillars".into(), pillars),
        ("drops".into(), drops),
        ("grasp".into(), grasp),
    ])
}

// ------------------------------------------------------- projectile seeding

/// PROJ_FIELDS — the Projectile record keys the seed-proj op writes (the
/// probe's seedProj, probe_projupdate.mjs). `hits`/`cd`/`hitCount` are the
/// contact-scan state; `effect` is handled separately (Option<Effect>).
const PROJ_FIELDS: [&str; 10] = ["x", "y", "z", "vx", "vy", "life", "cd", "hitCount", "size", "hits"];

/// Mirror of seedProj (probe_projupdate.mjs): write the scalar fields, then
/// the effect (whole-Option replace). The probe seeds a LIVE projectile
/// (spawned by an earlier spawn op) to place it for a contact/cancel/ground
/// test — the update pass then reads these post-motion fields.
fn seed_proj(p: &mut Projectile, fields: &J, ctx: &str) {
    for key in PROJ_FIELDS {
        let Some(v) = jget_opt(fields, key) else { continue };
        let n = as_num(v);
        match key {
            "x" => p.x = n,
            "y" => p.y = n,
            "z" => p.z = n,
            "vx" => p.vx = n,
            "vy" => p.vy = n,
            "life" => p.life = n,
            "cd" => p.cd = n,
            "hitCount" => p.hit_count = n,
            "size" => p.size = n,
            "hits" => p.hits = n,
            other => panic!("{ctx}: unexpected seed-proj field {other}"),
        }
    }
    if let Some(eff) = jget_opt(fields, "effect") {
        p.effect = Some(effect_from_json(eff));
    }
}

// ------------------------------------------------------------------ replay

/// Replay one vector's ops against the Rust port (shared by the oracle and
/// the coverage tests): construct, clear the constructor's call traffic,
/// seed both fighters + the match seed, run the ops (spawn / seed-proj /
/// update-projectiles / update-pillars / tick / spawn-pillar / seed-pillar /
/// seed / seed-match / start-round — probe_projupdate.mjs), assert the rng
/// counts on both sides.
fn replay(v: &J) -> (Match, RecHooks) {
    let vid = as_str(jget(v, "id"));
    let p1 = as_str(jget(v, "p1")).to_string();
    let p2 = as_str(jget(v, "p2")).to_string();
    let seed = as_num(jget(v, "seed")) as u32;
    let mut hooks = RecHooks::default();
    let mut m = Match::new(&mut hooks, MatchOpts::new(p1, p2, seed));
    // The constructor's traffic (intro voice/stamp/sfx/emit) is not part of
    // the ops' stream; rngBefore IS (speakIntro's one draw).
    hooks.calls.clear();
    assert_eq!(m.rng.calls, as_num(jget(v, "rngBefore")) as u64, "{vid}: rng before ops");

    for (fi, key) in [(0usize, "f0"), (1usize, "f1")] {
        let s = jget(jget(v, "setup"), key);
        seed_fighter(&mut m.f[fi], s, &format!("{vid}/{key}"));
    }
    apply_match_seed(&mut m, jget(jget(v, "setup"), "match"), &format!("{vid}/match"));

    for op in as_arr(jget(v, "ops")) {
        match as_str(jget(op, "op")) {
            // spawn — resolve the special off the OWNER's def (who==0 -> p1),
            // copy its Proj out and call spawn_projectile (projectile_parity's
            // pattern). The release sfx fires inside spawn_projectile.
            "spawn" => {
                let who = as_num(jget(op, "who")) as usize;
                let owner_id = if who == 0 { as_str(jget(v, "p1")) } else { as_str(jget(v, "p2")) };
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
            // spawn-pillar — the taint pillar special (katsuo); spawn_pillar
            // freezes the TARGET's x/z and t = sp.delay. No proj involved.
            "spawn-pillar" => {
                let who = as_num(jget(op, "who")) as usize;
                let owner_id = if who == 0 { as_str(jget(v, "p1")) } else { as_str(jget(v, "p2")) };
                let sp = find_special(owner_id, as_str(jget(op, "special")));
                m.spawn_pillar(who, sp);
            }
            // seed-proj — mutate a LIVE projectile (spawned earlier) to place
            // it for a contact/cancel/ground test.
            "seed-proj" => {
                let idx = as_num(jget(op, "idx")) as usize;
                seed_proj(&mut m.projectiles[idx], jget(op, "fields"), &format!("{vid}/seed-proj{idx}"));
            }
            // seed-pillar — mutate a LIVE pillar's t/x/z.
            "seed-pillar" => {
                let idx = as_num(jget(op, "idx")) as usize;
                let p = &mut m.pillars[idx];
                let fields = jget(op, "fields");
                for key in ["t", "x", "z"] {
                    if let Some(v) = jget_opt(fields, key) {
                        let n = as_num(v);
                        match key {
                            "t" => p.t = n,
                            "x" => p.x = n,
                            "z" => p.z = n,
                            other => panic!("{vid}: unexpected seed-pillar field {other}"),
                        }
                    }
                }
            }
            // update-projectiles — one full game.js:569-595 pass (motion +
            // contact + cancel + filter); n defaults to 1.
            "update-projectiles" => {
                let n = jget_opt(op, "n").map_or(1.0, as_num) as usize;
                for _ in 0..n {
                    m.update_projectiles(&mut hooks);
                }
            }
            // update-pillars — one full game.js:603-613 pass.
            "update-pillars" => {
                let n = jget_opt(op, "n").map_or(1.0, as_num) as usize;
                for _ in 0..n {
                    m.update_pillars(&mut hooks);
                }
            }
            // tick — the :138-140 step order: updateProjectiles THEN
            // updatePillars, n times. Pins the cross-system ordering.
            "tick" => {
                let n = jget_opt(op, "n").map_or(1.0, as_num) as usize;
                for _ in 0..n {
                    m.update_projectiles(&mut hooks);
                    m.update_pillars(&mut hooks);
                }
            }
            "seed" => {
                let who = as_num(jget(op, "who")) as usize;
                seed_fighter(&mut m.f[who], jget(op, "fields"), &format!("{vid}/seed{who}"));
            }
            "seed-match" => {
                apply_match_seed(&mut m, jget(op, "fields"), &format!("{vid}/seed-match"));
            }
            "start-round" => {
                m.start_round(&mut hooks);
            }
            other => panic!("{vid}: unknown op {other}"),
        }
    }
    assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{vid}: rng after ops");
    (m, hooks)
}

// ------------------------------------------------------------------- tests

/// The oracle: all 32 vectors, every recorded field bit-exact — both
/// fighters' hitSnap (29 keys), the matchSnap (18 keys, projectiles +
/// pillars + drops + grasp) and the call stream, key order included.
#[test]
fn projupdate_matches_oracle() {
    let vectors = load_vectors("projectile-update-vectors.jsonl");
    assert_eq!(vectors.len(), 32, "projupdate vector count — regenerate probe_projupdate.mjs if this changed");
    for v in &vectors {
        let vid = as_str(jget(v, "id"));
        let (m, hooks) = replay(v);
        let post = jget(v, "post");
        let rec_f = as_arr(jget(post, "f"));
        assert_eq!(rec_f.len(), 2, "{vid}: post.f must hold both fighters");
        check_val(&format!("{vid}.f0"), &rec_f[0], &hit_snap(&m.f[0]));
        check_val(&format!("{vid}.f1"), &rec_f[1], &hit_snap(&m.f[1]));
        check_val(&format!("{vid}.match"), jget(post, "match"), &match_snap(&m));
        check_val(&format!("{vid}.calls"), jget(post, "calls"), &J::Arr(hooks.calls.clone()));
    }
}

/// The vector id list, in order — the contract verify_projupdate.py pins too.
const EXPECTED_IDS: [&str; 32] = [
    "pu.fly.straight",
    "pu.fly.life-expiry",
    "pu.oob.under",
    "pu.oob.over",
    "pu.arc.gravity",
    "pu.arc.multi-tick",
    "pu.arc.ground-impact",
    "pu.arc.ground-poison-puff",
    "pu.arc.ground-poison-zero",
    "pu.hit.single",
    "pu.hit.exhausts",
    "pu.hit.cd-gate",
    "pu.hit.cd-countdown",
    "pu.hit.z-miss",
    "pu.hit.y-miss",
    "pu.hit.poison-blind",
    "pu.hit.razor-evade",
    "pu.hit.evade-roll",
    "pu.hit.ko",
    "pu.cancel.wood-guard",
    "pu.cancel.edge-beats-wood",
    "pu.cancel.element-beats-edge",
    "pu.cancel.same-owner",
    "pu.cancel.y-gap",
    "pu.cancel.triple",
    "pu.pillar.countdown",
    "pu.pillar.fire-hit",
    "pu.pillar.fire-miss-z",
    "pu.pillar.fire-miss-x",
    "pu.pillar.fire-razor",
    "pu.pillar.start-round-clears",
    "pu.tick.order"
];

#[test]
fn projupdate_vector_ids_exact() {
    let vectors = load_vectors("projectile-update-vectors.jsonl");
    let ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    assert_eq!(ids, EXPECTED_IDS, "vector id order/set mismatch");
}

/// Coverage pins the discriminators per branch — the 40-draw poison puff vs
/// the poison-zero falsy path, the contact hit + exhaustion + cd gate +
/// z/y miss, the razor evade (List dead-mark) vs the evade roll (rng, proj
/// survives), the ko-through-projectile, the cancel pass sfx by material
/// pair + the triple mark-reading, the pillar countdown vs fire, and the
/// tick order (projectiles before pillars).
#[test]
fn projupdate_coverage_discriminators() {
    fn sfx_names(hooks: &RecHooks) -> Vec<String> {
        hooks
            .calls
            .iter()
            .filter_map(|c| match c {
                J::Arr(a) if a.len() == 2 && as_str(&a[0]) == "sfx" => Some(as_str(&a[1]).to_string()),
                _ => None,
            })
            .collect()
    }
    fn rng_delta(v: &J, m: &Match) -> f64 {
        m.rng.calls as f64 - as_num(jget(v, "rngBefore"))
    }
    fn has_popup(calls: &[J], text: &str) -> bool {
        calls.iter().any(|c| match c {
            J::Arr(a) if a.len() >= 3 && as_str(&a[0]) == "popup" && as_str(&a[2]) == text => true,
            _ => false,
        })
    }

    let vectors = load_vectors("projectile-update-vectors.jsonl");

    // Straight flight: x advances, life 72 -> 71, only the spawn release sfx
    // (spearSwing); the update pass itself emits nothing.
    let (m, hooks) = replay(find(&vectors, "pu.fly.straight"));
    assert_eq!(m.projectiles.len(), 1);
    check_num("fly.straight", "life", 71.0, m.projectiles[0].life);
    assert_eq!(hooks.calls.len(), 1, "only the spawn release sfx");
    check_val(
        "fly.straight.sfx",
        &J::Arr(vec![J::Str("sfx".into()), J::Str("spearSwing".into())]),
        &hooks.calls[0],
    );

    // Life expiry -> dead -> filtered (empty list).
    let (m, _) = replay(find(&vectors, "pu.fly.life-expiry"));
    assert!(m.projectiles.is_empty(), "life 1 -> 0 must kill the projectile");

    // Oob under (9.19) survives; over (9.21) dies — the STAGE_HALF + 3 bound.
    let (m, _) = replay(find(&vectors, "pu.oob.under"));
    assert_eq!(m.projectiles.len(), 1, "9.19 must stay in bounds");
    let (m, _) = replay(find(&vectors, "pu.oob.over"));
    assert!(m.projectiles.is_empty(), "9.21 must die out of bounds");

    // Arc gravity: vy -= 18/3600 per tick, y falls from the seeded 2.0.
    let (m, _) = replay(find(&vectors, "pu.arc.gravity"));
    check_num("arc.gravity", "vy", -18.0 / 3600.0, m.projectiles[0].vy);
    check_num("arc.gravity", "y", 1.995, m.projectiles[0].y);

    // Ground impact WITHOUT poison (coin stun): dead, rng PURE (no puff).
    let v = find(&vectors, "pu.arc.ground-impact");
    let (m, _) = replay(v);
    assert!(m.projectiles.is_empty());
    check_num("ground-impact", "rng delta", 0.0, rng_delta(v, &m));

    // Ground impact WITH poison (sayo bitterroot): dead, rng +40 (the puff's
    // 20 particles x 2 draws) — the stream advance is the sim effect.
    let v = find(&vectors, "pu.arc.ground-poison-puff");
    let (m, _) = replay(v);
    assert!(m.projectiles.is_empty());
    check_num("puff", "rng delta", 40.0, rng_delta(v, &m));

    // poison ZERO is falsy -> NO puff, rng pure (the truthiness discriminator).
    let v = find(&vectors, "pu.arc.ground-poison-zero");
    let (m, _) = replay(v);
    assert!(m.projectiles.is_empty());
    check_num("poison-zero", "rng delta", 0.0, rng_delta(v, &m));

    // Contact hit: rensei takes dmg (950 -> 850), the spear (hits 2) survives
    // at hitCount 1 / cd 6.
    let (m, _) = replay(find(&vectors, "pu.hit.single"));
    check_num("hit.single", "rensei hp", 850.0, m.f[1].hp);
    assert_eq!(m.projectiles.len(), 1, "hits 2 -> one hit does not exhaust");
    check_num("hit.single", "hitCount", 1.0, m.projectiles[0].hit_count);
    check_num("hit.single", "cd", 6.0, m.projectiles[0].cd);

    // Razor evade (List proj): the tanto is marked dead -> empty; natsuko
    // untouched (hp 1000); popup 'Evaded'; the attacker's ledger still moves.
    let (m, hooks) = replay(find(&vectors, "pu.hit.razor-evade"));
    assert!(m.projectiles.is_empty(), "razor evade must mark the proj dead");
    check_num("razor", "natsuko hp", 1000.0, m.f[1].hp);
    assert!(has_popup(&hooks.calls, "Evaded"), "razor evade pops 'Evaded'");

    // Evade roll (rng): 1 draw, the projectile SURVIVES (hitCount 1, cd 6 —
    // :350 returns before any dead mark), rensei untouched, afterimage 12.
    let v = find(&vectors, "pu.hit.evade-roll");
    let (m, hooks) = replay(v);
    check_num("evade-roll", "rng delta", 1.0, rng_delta(v, &m));
    assert_eq!(m.projectiles.len(), 1, "evade roll must NOT kill the projectile");
    check_num("evade-roll", "rensei hp", 950.0, m.f[1].hp);
    check_num("evade-roll", "afterimage", 12.0, m.f[1].afterimage);
    assert!(has_popup(&hooks.calls, "Evade!"), "evade roll pops 'Evade!'");

    // KO through a projectile: phase ko, rensei hp 0, the (hits 2) spear
    // survives the KO tick (hitCount 1 < 2).
    let (m, _) = replay(find(&vectors, "pu.hit.ko"));
    assert_eq!(m.phase, "ko");
    check_num("ko", "rensei hp", 0.0, m.f[1].hp);
    assert_eq!(m.projectiles.len(), 1);

    // Cancel pass sfx by material pair: woodGuard / block / impactDust.
    let (_, h) = replay(find(&vectors, "pu.cancel.wood-guard"));
    assert!(sfx_names(&h).iter().any(|s| s == "woodGuard"), "spear+arrow -> woodGuard");
    let (_, h) = replay(find(&vectors, "pu.cancel.edge-beats-wood"));
    assert!(sfx_names(&h).iter().any(|s| s == "block"), "spear+tanto -> block");
    let (m, h) = replay(find(&vectors, "pu.cancel.element-beats-edge"));
    assert!(sfx_names(&h).iter().any(|s| s == "impactDust"), "tide+tanto -> impactDust");
    assert_eq!(m.projectiles.len(), 1, "the super (tide) eats the tanto and survives");

    // Same owner + y-gap: NO cancel (both survive, no cancel sfx).
    let (m, h) = replay(find(&vectors, "pu.cancel.same-owner"));
    assert_eq!(m.projectiles.len(), 2, "same owner never cancels");
    assert!(!sfx_names(&h).iter().any(|s| s == "woodGuard" || s == "block" || s == "impactDust"));
    let (m, h) = replay(find(&vectors, "pu.cancel.y-gap"));
    assert_eq!(m.projectiles.len(), 2, "|dy| 0.8 is not < 0.8");
    assert!(!sfx_names(&h).iter().any(|s| s == "woodGuard" || s == "block" || s == "impactDust"));

    // Triple mark-reading: A(spear,o0)+B(tanto,o1) cancel -> both die (block);
    // C(spear,o0) skips the dead A/B and SURVIVES — the pass reads marks live.
    let (m, h) = replay(find(&vectors, "pu.cancel.triple"));
    assert_eq!(m.projectiles.len(), 1, "triple: only C survives");
    assert_eq!(m.projectiles[0].kind, "spear");
    assert!(sfx_names(&h).iter().any(|s| s == "block"), "A+B cancel pops block");

    // Pillar countdown (t 26 -> 21, silent) vs fire (removed, sfx pillar,
    // shake 5, rensei hurt).
    let (m, hooks) = replay(find(&vectors, "pu.pillar.countdown"));
    assert_eq!(m.pillars.len(), 1);
    check_num("pillar.countdown", "t", 21.0, m.pillars[0].t);
    assert!(hooks.calls.is_empty(), "countdown must be silent");
    let (m, hooks) = replay(find(&vectors, "pu.pillar.fire-hit"));
    assert!(m.pillars.is_empty(), "the fired pillar (t 0) is filtered");
    check_num("pillar.fire", "shakeT", 5.0, m.shake_t);
    assert!(sfx_names(&hooks).iter().any(|s| s == "pillar"), "fire pops sfx 'pillar'");
    assert!(m.f[1].hp < 950.0, "the pillar hit hurts rensei");

    // Pillar fire miss (z): the pillar still fires (sfx + shake) but the
    // |dz| >= .8 guard spares rensei (hp 950).
    let (m, hooks) = replay(find(&vectors, "pu.pillar.fire-miss-z"));
    assert!(m.pillars.is_empty());
    assert!(sfx_names(&hooks).iter().any(|s| s == "pillar"));
    check_num("pillar.miss-z", "rensei hp", 950.0, m.f[1].hp);

    // Tick order: the spear hits katsuo in updateProjectiles BEFORE the pillar
    // (owner katsuo, t seeded to 1) fires in updatePillars and hits natsuko.
    let (m, _) = replay(find(&vectors, "pu.tick.order"));
    assert!(m.pillars.is_empty(), "the t=1 pillar fires on the tick");
    assert!(m.f[1].hp < 1060.0, "katsuo (spear target) must be hurt");
    assert!(m.f[0].hp < 1000.0, "natsuko (pillar target) must be hurt");
}
