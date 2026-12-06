//! hit_parity.rs — U1-P7 gate: Match::hit (game.js:336-439) — the whole
//! landing pipeline: phase guard, wasHurt, toss, once-per-swing ledger,
//! invuln/Ko returns, counter redirect, razor projectile evade, evade roll
//! (the ONE rng draw, game.js:350), direction, material, the guard branch
//! (guardBreak / blockstun + chip + rage + recoil + block emit), the damage
//! branch (counterHit 1.25, armor buff/move-window, hp/flash/combo/gainRage,
//! heavy threshold, punch, shakeHit, impact sfx, hurt voice, hitstop, heavy
//! presentation, effects poison/blind/text, super disarm, grasp break, KO
//! return, armored 3-key emit return, pull, stun/knockdown/hitstun reaction,
//! combo chain, firstBlood, main 5-key emit).
//!
//! Oracle: `node rust/tools/probe_hit.mjs` imports the REAL js/game.js Match
//! + js/roster.js over the record-sim ctx stub surface (probe_hit.mjs:95-140),
//! constructs a match, seeds both fighters (probe BASE + per-scenario setup:
//! position/state/mf/hitDoneFrame/buffs/intent/generalInvuln/countering/
//! disarmed/hidden/hp/rage + seeded moves THROW_MOVE / COUNTER_MOVE /
//! defArmor / defStartup / MD literals), runs an op list (hit / spawn / seed /
//! seed-match) and records hitSnap (27 keys, probe_hit.mjs:148-160), matchSnap
//! (19 keys, :165-179 — projectiles via the 17-key projSnap with owner as a
//! SIDE, drops {x,z,t,f:side}, grasp {att,def} sides) and the ordered hook
//! stream. Calls are cleared after seeding so the stream belongs to the ops
//! alone (:260); rngBefore IS kept (the constructor's speakIntro draw).
//! The 37 vectors were re-derived line-by-line by an independent Python
//! script (mulberry32 + faithful re-implementation of game.js:336-439 incl.
//! counterStrike/disarm/gainRage/ko/breakGrasp/toNeutral/hurtRaw/blocking/
//! damageOf, audio.js:4-56, body-scale.js combatScale) BEFORE this gate was
//! written — all 37 bit-exact (verify_hit.py, EXIT 0).
//!
//! Port notes the gate depends on:
//!   - hit reads `m.stop ?? 8` (:406) — the Rust Move.stop is a plain f64 and
//!     the `?? 8` is baked into move construction (matchsim.rs:1416-1418).
//!     The probe's stop-less literals (THROW_MOVE/COUNTER_MOVE/defArmor/
//!     defStartup) are SEEDED moves only — never incoming hit sources — so
//!     the blank 0.0 can never be read at :406. MD/MD_NODEF carry stop 8.
//!   - `m.effect || proj?.effect` (:410-411): the synthesized projectile move
//!     carries NO effect (spawn_projectile), so the projectile is the carrier
//!     — pinned by the powder (blind) and net (pull+stun) vectors. A hit op
//!     carrying proj uses the PROJECTILE's move (probe :276), so effects must
//!     ride the proj — scenario 22 was re-scoped to chihaya thrownet for
//!     exactly this reason.
//!   - `hud.callout`/`hud.comboCount` (:434-437) are HUD no-op stubs in the
//!     probe (probe_hit.mjs:124) — NOT sunk into MatchHooks; the gate asserts
//!     the first_blood STATE write, never a callout call.
//!   - `sfx` volume args (:391 0.42/0.32, default 1) are audio-internal and
//!     never recorded — MatchHooks::sfx takes the name only.
//!   - sprites/hasPlates/'armorHit' (:389-392), dmgTaken/burst/wearDamage
//!     (:395-405), rumble (:408-409), visualHitRole/visualHeadHit (:426/:429)
//!     and trainFrames (:368/:431, train null outside training) are render-
//!     only or deferred — the record harness stubs sprites empty, so the
//!     oracle never fires them either.
//!   - reversalMove (:436) is absent from the Rust Fighter; the else-if chain
//!     collapses to the counterHit branch (no vector seeds it).
//!
//! The gate replays each vector's ops against the Rust port and compares
//! key-order-sensitively with to_bits() numbers (check_val):
//!   - both fighters' hitSnap (27 keys), the matchSnap (19 keys) and the
//!     exact call stream — every field, every key order, every payload.
//!   - rngBefore/rngAfter (replay asserts both sides; only :350 and the
//!     disarm/super paths draw — buff-always/never 1→2, toss-skip/taunt-skip
//!     1→1).
//! Coverage pins the discriminators per branch: which reaction won
//! (stunned via effect vs knockdown via launch/airborne/heavy+special vs
//! hitstun defaults), the ledger ordering (written before invuln/KO returns,
//! skipped for proj+throw-guard, once-per-swing no-op), the guard branch
//! (blockstun + bs/push defaults, chip floor, guardBreak ASSIGN 10 + stunned
//! 45, unblockable, low-vs-standing vs high-vs-crouch), the armored 3-key RAW
//! emit with early return (grasp HELD, move-window no-multiply), the counter
//! redirect's full counterStrike stream, the razor projectile evade (dead
//! flag), pull + stun via the projectile effect, the KO early return (no main
//! emit, firstBlood stays false), the heavy threshold (punch 1, hitstop +6,
//! shake 8, flash 0.35, voice 0.9, rounded emit), the rage cap stream
//! ordering (gainRage BEFORE impact/voice/emit), combo chain (wasHurt ->
//! combo[0] 2), counterHit (x1.25 + hitstop +4), defaults (bs ?? 12,
//! hs ?? 16, push ?? 0.8), the dir mirror (knockback sign flip, magnitudes
//! identical to melee) and the start-state seeds (taunt/ko/phase-ko
//! no-ops).
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::data;
use rokugan_sim::fighter::{Buff, BuffKind, Fighter, Intent, Move, State};
use rokugan_sim::matchsim::{EmitPayload, Grasp, Match, MatchHooks, MatchOpts, Projectile};
use rokugan_sim::model::{Effect, Special};

// ---------------------------------------------------------------- JSON reader
// Copied from projectile_parity.rs (P9b gate). The hit vectors exercise
// every variant: setup/post objects, ops + calls + projectiles + drops +
// buffs arrays, booleans, strings (ids, states, move names, popup texts incl.
// the CJK-free 'Venom!'), numbers and null (move null, koWinner/koLoser/grasp
// null, voice index null).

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

fn check_str(ctx: &str, field: &str, expected: &str, actual: &str) {
    assert_eq!(expected, actual, "{ctx}: {field}");
}

fn check_bool(ctx: &str, field: &str, expected: bool, actual: bool) {
    assert_eq!(expected, actual, "{ctx}: {field}");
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
/// probe pushes (probe_hit.mjs:95-140), so the gate compares the streams
/// element-for-element. hit reaches voice/sfx/emit/popup/flash directly and
/// announce/duck via ko(); the trait demands every arm, and a stray emit
/// anywhere would fail the stream comparison loudly instead of silently.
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
/// data_parity tests). Specials first, then the super.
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
// Move.name / Move.guard / counter_anim / effect text are &'static str in
// Rust (the E0597 lesson from grasp_parity.rs:546 — JSONL strings are owned,
// so every literal the vectors can contain gets an explicit arm).

fn static_name(s: &str) -> &'static str {
    match s {
        "probeHit" => "probeHit",
        "probeGrab" => "probeGrab",
        "Razor's Edge" => "Razor's Edge",
        "defArmor" => "defArmor",
        "defStartup" => "defStartup",
        other => panic!("unknown move name in vector: {other}"),
    }
}

fn static_guard(s: &str) -> &'static str {
    match s {
        "mid" => "mid",
        "low" => "low",
        "high" => "high",
        "throw" => "throw",
        other => panic!("unknown guard in vector: {other}"),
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

/// JS state strings (record-sim schema) -> Rust State. 'graspHold' is the one
/// camelCase string in the schema (fighter.js state names).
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

/// A move literal from the vectors (MD / MD_NODEF / COUNTER_MOVE /
/// THROW_MOVE / defArmor / defStartup). Absent fields keep the Move::blank
/// defaults — which mirror the JS undefined reads: hs/bs/push stay None (the
/// `?? 16` / `?? 12` / `?? 0.8` fallbacks live at the READ sites), the bools
/// stay false, stop stays 0.0 (never read for the stop-less seeded moves —
/// see the header). `defSpecial: 'fighter.id'` resolves to the real roster
/// Special exactly like the probe's resolveMove (probe_hit.mjs:194-203).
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

/// FIELDS — the probe's seedable fighter keys (probe_hit.mjs:182-183), in
/// seed order.
const FIELDS: [&str; 20] = [
    "x", "y", "z", "vx", "vy", "vz", "facing", "state", "sf", "mf", "stun",
    "hitCount", "lastHitF", "hitDoneFrame", "flash", "combo", "afterimage",
    "hp", "rage", "rageT",
];

/// Mirror of seedFighter (probe_hit.mjs:205-214): FIELDS subset, move
/// (resolveMove or null), buffs (whole-object replace), intent (x/up/down
/// only — the JS replacement wipes the rest), generalInvuln, countering,
/// disarmed, hidden.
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

/// Mirror of applyMatchSeed (probe_hit.mjs:216-225): phase, round, grasp
/// ([attIdx, defIdx] -> indices, recorded as sides), hitstop, punch, combo.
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

/// BUFF_KEYS — the probe's record order (probe_hit.mjs:143). The probe
/// FILTERS by this order (not insertion order), so re-setting a buff kind
/// never moves it in the snapshot: blind sorts before poison even when the
/// hit wrote poison first (game.js:412-413).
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

/// hitSnap (probe_hit.mjs:148-160) — 27 keys, exact order. The probe's
/// undefined normalizations (hitDoneFrame -1, hitShake 0, punch 0) equal the
/// Rust field initials (fighter.rs:555/:572, matchsim.rs:348), so the raw
/// fields record identically. weaponDrop is `!!f.weaponDrop` -> the Rust
/// Option<u64> id's is_some().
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

/// projSnap (probe_hit.mjs:163) — record-sim's 16 fields + dead. owner is
/// the projectile's fighter SIDE (p.owner is the Rust index into Match.f).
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

/// matchSnap (probe_hit.mjs:165-179) — 19 keys, exact order. koWinner/
/// koLoser record the fighter SIDE (null when unset); drops record
/// {x, z, t, f:side}; grasp records {att, def} sides or null.
fn match_snap(m: &Match) -> J {
    let projectiles = J::Arr(m.projectiles.iter().map(|p| proj_snap(p, m.f[p.owner].side)).collect());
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
        ("drops".into(), drops),
        ("grasp".into(), grasp),
    ])
}

// ------------------------------------------------------------------ replay

/// Replay one vector's ops against the Rust port (shared by the oracle and
/// the coverage tests): construct, clear the constructor's call traffic,
/// seed both fighters + the match seed, run the ops (hit / spawn / seed /
/// seed-match — probe_hit.mjs:273-287), assert the rng counts on both sides.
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
            "hit" => {
                let att = as_num(jget(op, "att")) as usize;
                let def = as_num(jget(op, "def")) as usize;
                let proj_idx = match jget(op, "proj") {
                    J::Null => None,
                    other => Some(as_num(other) as usize),
                };
                // probe :276 — a hit op carrying proj uses the PROJECTILE's
                // synthesized move (cloned out to end the borrow); otherwise
                // the move literal. A null move with no proj mirrors JS
                // `!m` (game.js:337) — a total no-op (no vector does this).
                let mv: Option<Move> = if let Some(pi) = proj_idx {
                    Some(m.projectiles[pi].move_.clone())
                } else {
                    match jget(op, "move") {
                        J::Null => None,
                        other => Some(move_from_json(other, vid)),
                    }
                };
                if let Some(mv) = mv {
                    m.hit(att, def, &mv, proj_idx.map(rokugan_sim::matchsim::ProjArg::List), &mut hooks);
                }
            }
            "spawn" => {
                let who = as_num(jget(op, "who")) as usize;
                let owner_id = m.f[who].def.id;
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
            "seed" => {
                let who = as_num(jget(op, "who")) as usize;
                seed_fighter(&mut m.f[who], jget(op, "fields"), &format!("{vid}/seed{who}"));
            }
            "seed-match" => {
                apply_match_seed(&mut m, jget(op, "fields"), &format!("{vid}/seed-match"));
            }
            other => panic!("{vid}: unknown op {other}"),
        }
    }
    assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{vid}: rng after ops");
    (m, hooks)
}

// ------------------------------------------------------------------- tests

/// The oracle: all 37 vectors, every recorded field bit-exact — both
/// fighters' hitSnap, the matchSnap and the call stream, key order included.
#[test]
fn hit_matches_oracle() {
    let vectors = load_vectors("hit-vectors.jsonl");
    assert_eq!(vectors.len(), 37, "hit vector count — regenerate probe_hit.mjs if this changed");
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

/// Every emit call in the stream, in order.
fn emit_calls(hooks: &RecHooks) -> Vec<&J> {
    hooks
        .calls
        .iter()
        .filter(|c| match c {
            J::Arr(a) => a.first().map_or(false, |f| matches!(f, J::Str(s) if s.as_str() == "emit")),
            _ => false,
        })
        .collect()
}
fn emit_kind(c: &J) -> &str {
    as_str(&as_arr(c)[1])
}
fn emit_payload(c: &J) -> &J {
    &as_arr(c)[2]
}

/// Coverage: the branch discriminators, as signed relations and arithmetic
/// expressions (never decimal literals for derived values). The oracle test
/// above already pins every recorded field; this pins WHY each branch fired.
#[test]
fn hit_coverage_branches() {
    let vectors = load_vectors("hit-vectors.jsonl");
    assert_eq!(vectors.len(), 37);

    // damageOf reference: natsuko power 1.0 vs rensei defense 0.95.
    let dmg60 = 60.0 / 1.0 * 1.0 / 0.95;

    // 1. hit.basic.melee — the canonical landing: hitstun + hs + pushback,
    //    ledger written, punch 0.35, hitstop 8, firstBlood, combo[0] 1,
    //    5-key emit with the ROUNDED dmg.
    {
        let (m, hooks) = replay(find(&vectors, "hit.basic.melee"));
        let f0 = &m.f[0];
        let f1 = &m.f[1];
        check_str("melee", "f1.state", "hitstun", state_str(f1.state));
        check_num("melee", "f1.stun", 16.0, f1.stun); // m.hs
        check_num("melee", "f1.vx", 1.0 * 0.8 * 4.0 / 60.0, f1.vx); // dir * push * 4/60
        check_num("melee", "f1.hp", 950.0 - dmg60, f1.hp);
        check_num("melee", "f0.hit_count", 1.0, f0.hit_count);
        check_num("melee", "f0.last_hit_f", f0.mf, f0.last_hit_f);
        check_num("melee", "f0.hit_done_frame", f0.mf, f0.hit_done_frame);
        check_num("melee", "match.punch", 0.35, m.punch);
        check_num("melee", "match.hitstop", 8.0, m.hitstop); // m.stop 8, not heavy
        check_bool("melee", "match.first_blood", true, m.first_blood);
        check_num("melee", "match.combo0", 1.0, m.combo[0]);
        check_num("melee", "match.combo1", 0.0, m.combo[1]);
        let emits = emit_calls(&hooks);
        assert_eq!(emits.len(), 1, "melee: exactly one emit");
        check_str("melee", "emit kind", "hit", emit_kind(emits[0]));
        check_val(
            "melee",
            &J::Obj(vec![
                ("attacker".into(), J::Str("natsuko".into())),
                ("defender".into(), J::Str("rensei".into())),
                ("dmg".into(), J::Num(dmg60.round())),
                ("move".into(), J::Str("probeHit".into())),
                ("super".into(), J::Bool(false)),
            ]),
            emit_payload(emits[0]),
        );
        // The hurt voice fires at chance 0.45 (not heavy).
        let voice = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "voice").expect("melee: a voice call");
        check_num("melee", "voice chance", 0.45, as_num(&as_arr(voice)[4]));
    }

    // 2. hit.basic.blocked — the guard branch: blockstun + bs, NO damage,
    //    rage +2, hitstop max(0,5), attacker recoil (att seeded 'attack'),
    //    block emit, and the early return skips combo/firstBlood.
    {
        let (m, hooks) = replay(find(&vectors, "hit.basic.blocked"));
        let f0 = &m.f[0];
        let f1 = &m.f[1];
        check_str("blocked", "f1.state", "blockstun", state_str(f1.state));
        check_num("blocked", "f1.stun", 12.0, f1.stun); // m.bs
        check_num("blocked", "f1.hp", 950.0, f1.hp); // no damage
        check_num("blocked", "f1.rage", 2.0, f1.rage); // :362 direct +2
        check_num("blocked", "match.hitstop", 5.0, m.hitstop); // max(0, 5)
        check_num("blocked", "f0.vx", -f0.facing * 1.5 / 60.0, f0.vx); // :366 recoil
        check_bool("blocked", "match.first_blood", false, m.first_blood);
        check_num("blocked", "match.combo0", 0.0, m.combo[0]);
        let emits = emit_calls(&hooks);
        assert_eq!(emits.len(), 1, "blocked: exactly one emit");
        check_str("blocked", "emit kind", "block", emit_kind(emits[0]));
        check_val(
            "blocked",
            &J::Obj(vec![
                ("attacker".into(), J::Str("natsuko".into())),
                ("defender".into(), J::Str("rensei".into())),
            ]),
            emit_payload(emits[0]),
        );
    }

    // 3. hit.guard.chip-special — a blocked SPECIAL chips max(2, dmg*0.12)
    //    through hurtRaw (floor 1 — chip can never kill). No recoil: att is
    //    idle (not 'attack').
    {
        let (m, _hooks) = replay(find(&vectors, "hit.guard.chip-special"));
        check_str("chip", "f1.state", "blockstun", state_str(m.f[1].state));
        check_num("chip", "f1.hp", 950.0 - (dmg60 * 0.12).max(2.0), m.f[1].hp);
        check_num("chip", "f0.vx", 0.0, m.f[0].vx); // no recoil from idle
    }

    // 4. hit.guard.guard-break — toNeutral then stunned 45, gold popup,
    //    'break' sfx, hitstop ASSIGN 10, no damage, no emit.
    {
        let (m, hooks) = replay(find(&vectors, "hit.guard.guard-break"));
        check_str("break", "f1.state", "stunned", state_str(m.f[1].state));
        check_num("break", "f1.stun", 45.0, m.f[1].stun);
        check_num("break", "f1.hp", 950.0, m.f[1].hp);
        check_num("break", "match.hitstop", 10.0, m.hitstop);
        assert!(emit_calls(&hooks).is_empty(), "break: no emit");
        let popup = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "popup").expect("break: a popup");
        check_str("break", "popup text", "Guard Break!", as_str(&as_arr(popup)[2]));
        check_num("break", "popup color", 0xffd34a as f64, as_num(&as_arr(popup)[3]));
        let sfx = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "sfx").expect("break: an sfx");
        check_str("break", "sfx", "break", as_str(&as_arr(sfx)[1]));
    }

    // 5-7. guard geometry: low REQUIRES crouch (standing guard eats damage),
    //      high only FORBIDS crouch (standing guard blocks, crouching guard
    //      eats damage), unblockable ignores the guard entirely.
    {
        let (m, _) = replay(find(&vectors, "hit.guard.low-vs-standing"));
        check_str("low-vs-standing", "f1.state", "hitstun", state_str(m.f[1].state));
        check_num("low-vs-standing", "f1.hp", 950.0 - dmg60, m.f[1].hp);
    }
    {
        let (m, _) = replay(find(&vectors, "hit.guard.high-vs-standing"));
        check_str("high-vs-standing", "f1.state", "blockstun", state_str(m.f[1].state));
        check_num("high-vs-standing", "f1.hp", 950.0, m.f[1].hp);
    }
    {
        let (m, _) = replay(find(&vectors, "hit.guard.high-vs-crouch"));
        check_str("high-vs-crouch", "f1.state", "hitstun", state_str(m.f[1].state));
        check_num("high-vs-crouch", "f1.hp", 950.0 - dmg60, m.f[1].hp);
    }
    {
        let (m, _) = replay(find(&vectors, "hit.guard.unblockable-move"));
        check_str("unblockable", "f1.state", "hitstun", state_str(m.f[1].state));
        check_num("unblockable", "f1.hp", 950.0 - dmg60, m.f[1].hp);
    }

    // 8. hit.proj.spear-throw-ledger — projectile + throw-guarded att.move:
    //    the ledger is SKIPPED (:343), the projectile survives (updateProjectiles
    //    owns dead flags, not hit), and the synthesized move's knock (dmg >= 90)
    //    lands the victim in knockdown.
    {
        let (m, hooks) = replay(find(&vectors, "hit.proj.spear-throw-ledger"));
        check_num("spear-ledger", "f0.hit_count", 0.0, m.f[0].hit_count);
        check_eq_proj(&m, 0, "spear-ledger");
        check_str("spear-ledger", "f1.state", "knockdown", state_str(m.f[1].state));
        assert!(m.f[1].hp < 950.0, "spear-ledger: the projectile hit landed");
        assert_eq!(emit_calls(&hooks).len(), 1, "spear-ledger: one main emit");
    }

    // 9. hit.ledger.once-per-swing — first hit is a NO-OP (hitDoneFrame
    //    seeded == mf), the mf bump lets the second land, and the ledger IS
    //    written despite the throw guard (the `!proj` clause at :343).
    {
        let (m, _) = replay(find(&vectors, "hit.ledger.once-per-swing"));
        check_num("ledger", "f0.hit_count", 1.0, m.f[0].hit_count);
        check_num("ledger", "f0.last_hit_f", 1.0, m.f[0].last_hit_f); // the bumped mf
        check_num("ledger", "f1.hp", 950.0 - dmg60, m.f[1].hp); // exactly ONE landed hit
    }

    // 10-11. the invuln/Ko returns come AFTER the ledger (:344 precedes
    //        :346): ledger written, no damage, no calls, no rng.
    {
        let (m, hooks) = replay(find(&vectors, "hit.invuln.general"));
        check_num("invuln-general", "f0.hit_count", 1.0, m.f[0].hit_count);
        check_num("invuln-general", "f1.hp", 950.0, m.f[1].hp);
        assert!(hooks.calls.is_empty(), "invuln-general: silent return");
    }
    {
        let (m, hooks) = replay(find(&vectors, "hit.invuln.ko-state"));
        check_num("invuln-ko", "f0.hit_count", 1.0, m.f[0].hit_count);
        check_num("invuln-ko", "f1.hp", 950.0, m.f[1].hp);
        check_str("invuln-ko", "f1.state", "ko", state_str(m.f[1].state));
        assert!(hooks.calls.is_empty(), "invuln-ko: silent return");
    }

    // 12. hit.phase.ko-noop — the :337 guard is a TOTAL no-op: not even the
    //     ledger, no calls, match state untouched.
    {
        let (m, hooks) = replay(find(&vectors, "hit.phase.ko-noop"));
        check_num("phase-ko", "f0.hit_count", 0.0, m.f[0].hit_count);
        check_num("phase-ko", "f1.hp", 950.0, m.f[1].hp);
        check_str("phase-ko", "phase", "ko", m.phase);
        check_num("phase-ko", "hitstop", 0.0, m.hitstop);
        assert!(hooks.calls.is_empty(), "phase-ko: silent no-op");
    }

    // 13. hit.counter.redirect — def.countering eats the hit (ledger written
    //     first) and counterStrike runs: the victim becomes the attacker
    //     (counter-variant move at mf 3), the ORIGINAL attacker is knocked
    //     down, hitstop 18, and the emit carries counter:true.
    {
        let (m, hooks) = replay(find(&vectors, "hit.counter.redirect"));
        check_num("counter", "f0.hit_count", 1.0, m.f[0].hit_count); // ledger written before the redirect
        check_str("counter", "f1.move", "Razor's Edge", m.f[1].move_.as_ref().map(|mv| mv.name).unwrap_or(""));
        check_str("counter", "f0.state", "knockdown", state_str(m.f[0].state));
        assert!(m.f[0].hp < 1000.0, "counter: natsuko (hp 1000) took the counter hit");
        check_num("counter", "match.hitstop", 18.0, m.hitstop);
        check_bool("counter", "match.first_blood", false, m.first_blood); // early return
        let emits = emit_calls(&hooks);
        assert_eq!(emits.len(), 1, "counter: exactly one emit");
        check_str("counter", "emit kind", "hit", emit_kind(emits[0]));
        let payload = emit_payload(emits[0]);
        let keys: Vec<&str> = match payload {
            J::Obj(fields) => fields.iter().map(|(k, _)| k.as_str()).collect(),
            other => panic!("counter: emit payload is not an object: {other:?}"),
        };
        assert_eq!(keys, vec!["attacker", "defender", "dmg", "move", "counter"], "counter: 5-key payload");
        check_str("counter", "emit move", "Razor's Edge", as_str(jget(payload, "move")));
        check_bool("counter", "emit counter", true, as_bool(jget(payload, "counter")));
    }

    // 14. hit.counter.razor-proj-evade — razor evades a LIVE projectile:
    //     popup 'Evaded', the projectile goes dead, ledger written (proj +
    //     att.move None), no damage, no emit.
    {
        let (m, hooks) = replay(find(&vectors, "hit.counter.razor-proj-evade"));
        check_eq_proj_dead(&m, 0, true, "razor-evade");
        check_num("razor-evade", "f0.hit_count", 1.0, m.f[0].hit_count);
        check_num("razor-evade", "f1.hp", 950.0, m.f[1].hp);
        let popup = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "popup").expect("razor-evade: a popup");
        check_str("razor-evade", "popup", "Evaded", as_str(&as_arr(popup)[2]));
        assert!(emit_calls(&hooks).is_empty(), "razor-evade: no emit");
    }

    // 15-16. the evade roll (:350 — hit's ONLY rng draw): mag 1 always
    //        succeeds (rng 1->2), mag 0 still DRAWS then fails (rng 1->2,
    //        damage proceeds).
    {
        let (m, hooks) = replay(find(&vectors, "hit.evade.buff-always"));
        check_num("evade-always", "f1.afterimage", 12.0, m.f[1].afterimage);
        check_num("evade-always", "f1.hp", 950.0, m.f[1].hp);
        check_num("evade-always", "f0.hit_count", 1.0, m.f[0].hit_count); // ledger precedes
        let popup = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "popup").expect("evade-always: a popup");
        check_str("evade-always", "popup", "Evade!", as_str(&as_arr(popup)[2]));
        assert!(emit_calls(&hooks).is_empty(), "evade-always: no emit");
    }
    {
        let (m, _hooks) = replay(find(&vectors, "hit.evade.buff-never"));
        check_str("evade-never", "f1.state", "hitstun", state_str(m.f[1].state));
        check_num("evade-never", "f1.hp", 950.0 - dmg60, m.f[1].hp);
        check_num("evade-never", "f1.afterimage", 0.0, m.f[1].afterimage);
    }

    // 17. hit.evade.toss-skip — graspRelease makes it a TOSS: the evade draw
    //     is suppressed (rng stays 1->1, asserted by replay) AND the armor
    //     buff is suppressed (:376 !toss) — full damage, hitstun, buffs intact.
    {
        let (m, _hooks) = replay(find(&vectors, "hit.evade.toss-skip"));
        check_str("toss-skip", "f1.state", "hitstun", state_str(m.f[1].state));
        check_num("toss-skip", "f1.hp", 950.0 - dmg60, m.f[1].hp); // NO armor halving
        check_num("toss-skip", "f1.afterimage", 0.0, m.f[1].afterimage);
        assert_eq!(m.f[1].buffs.len(), 2, "toss-skip: both buffs survive");
    }

    // 18. hit.evade.taunt-skip — taunt short-circuits the roll BEFORE the
    //     draw (rng 1->1) and invulnAgainst returns 0 for taunt — the hit
    //     lands and taunt becomes hitstun.
    {
        let (m, _hooks) = replay(find(&vectors, "hit.evade.taunt-skip"));
        check_str("taunt-skip", "f1.state", "hitstun", state_str(m.f[1].state));
        check_num("taunt-skip", "f1.hp", 950.0 - dmg60, m.f[1].hp);
    }

    // 19. hit.heavy.threshold-dmg300 — dmg > 120 makes it HEAVY: punch
    //     floors at 1 over the seeded 0.5, hitstop MAXES over the seeded 2
    //     (8+6=14), shake 8, flash 0.35, hitShake 10, voice chance 0.9,
    //     emit rounds the multiplied damage.
    {
        let (m, hooks) = replay(find(&vectors, "hit.heavy.threshold-dmg300"));
        check_num("heavy", "match.punch", 1.0, m.punch); // max(0.5, 1)
        check_num("heavy", "match.hitstop", 14.0, m.hitstop); // max(2, 8+6)
        check_num("heavy", "match.shake_t", 8.0, m.shake_t); // heavy, not super
        check_num("heavy", "f1.hit_shake", 10.0, m.f[1].hit_shake);
        let flash = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "flash").expect("heavy: a flash");
        check_num("heavy", "flash", 0.35, as_num(&as_arr(flash)[1]));
        let voice = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "voice").expect("heavy: a voice");
        check_num("heavy", "voice chance", 0.9, as_num(&as_arr(voice)[4]));
        let emits = emit_calls(&hooks);
        check_num("heavy", "emit dmg", (300.0_f64 / 0.95).round(), as_num(jget(emit_payload(emits[0]), "dmg")));
    }

    // 20. hit.effects.poison-blind-text — poison + blind buffs (mag 1) in
    //     BUFF_KEYS record order (blind BEFORE poison — the probe filters by
    //     key order, not insertion), 'Blinded' popup (white) then the text
    //     popup (gold), in source order.
    {
        let (m, hooks) = replay(find(&vectors, "hit.effects.poison-blind-text"));
        let snap = buffs_snap(&m.f[1]);
        check_val(
            "effects",
            &J::Arr(vec![
                J::Arr(vec![J::Str("blind".into()), J::Num(60.0), J::Num(1.0)]),
                J::Arr(vec![J::Str("poison".into()), J::Num(120.0), J::Num(1.0)]),
            ]),
            &snap,
        );
        let popups: Vec<&J> = hooks.calls.iter().filter(|c| as_str(&as_arr(c)[0]) == "popup").collect();
        assert_eq!(popups.len(), 2, "effects: Blinded then Venom!");
        check_str("effects", "popup 1", "Blinded", as_str(&as_arr(popups[0])[2]));
        check_num("effects", "popup 1 color", 0xffffff as f64, as_num(&as_arr(popups[0])[3]));
        check_str("effects", "popup 2", "Venom!", as_str(&as_arr(popups[1])[2]));
        check_num("effects", "popup 2 color", 0xffd34a as f64, as_num(&as_arr(popups[1])[3]));
        check_str("effects", "f1.state", "hitstun", state_str(m.f[1].state)); // no stun effect
    }

    // 21. hit.effects.stun — the stun effect wins the reaction chain:
    //     STUNNED (not hitstun) with the effect's tick count.
    {
        let (m, _hooks) = replay(find(&vectors, "hit.effects.stun"));
        check_str("stun-effect", "f1.state", "stunned", state_str(m.f[1].state));
        check_num("stun-effect", "f1.stun", 30.0, m.f[1].stun);
    }

    // 22. hit.effects.pull-projectile — the pull rides the PROJECTILE's
    //     effect (chihaya thrownet, :411 fallback): the victim is yanked to
    //     the attacker's face (x = att.x + att.facing*0.9, z = att.z) and
    //     the stun effect still wins the reaction chain.
    {
        let (m, _hooks) = replay(find(&vectors, "hit.effects.pull-projectile"));
        let f0 = &m.f[0];
        let f1 = &m.f[1];
        check_num("pull", "f1.x", f0.x + f0.facing * 0.9, f1.x);
        check_num("pull", "f1.z", f0.z, f1.z);
        check_str("pull", "f1.state", "stunned", state_str(f1.state));
        check_num("pull", "f1.stun", 30.0, f1.stun);
        check_eq_proj_dead(&m, 0, false, "pull"); // the net survives its hit
    }

    // 23. hit.super.disarm — a landed super disarms (rng draw + drop, clamped
    //     x), heavy&&special -> KNOCKDOWN, super presentation (punch 1,
    //     hitstop 8+6, shake 14, flash 0.7, voice 0.9).
    {
        let (m, hooks) = replay(find(&vectors, "hit.super.disarm"));
        check_bool("disarm", "f1.disarmed", true, m.f[1].disarmed);
        check_bool("disarm", "f1.weapon_drop", true, m.f[1].weapon_drop.is_some());
        assert_eq!(m.drops.len(), 1, "disarm: one drop record");
        let dx = m.drops[0].x;
        assert!(dx.abs() <= 5.7, "disarm: drop x {} within the +-5.7 clamp", dx);
        check_str("disarm", "f1.state", "knockdown", state_str(m.f[1].state)); // heavy && special
        check_num("disarm", "match.punch", 1.0, m.punch); // heavy super
        check_num("disarm", "match.hitstop", 14.0, m.hitstop); // 8 + 6
        check_num("disarm", "match.shake_t", 14.0, m.shake_t); // heavy && super
        let flash = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "flash").expect("disarm: a flash");
        check_num("disarm", "flash", 0.7, as_num(&as_arr(flash)[1]));
        let voice = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "voice").expect("disarm: a voice");
        check_num("disarm", "voice chance", 0.9, as_num(&as_arr(voice)[4]));
        let emits = emit_calls(&hooks);
        check_bool("disarm", "emit super", true, as_bool(jget(emit_payload(emits[0]), "super")));
    }

    // 24. hit.grasp.breaks-on-hit — an active grasp breaks (:417, !armored):
    //     grasp null, both fighters neutralized by breakGrasp (att
    //     graspHold -> idle), then the normal hitstun reaction.
    {
        let (m, _hooks) = replay(find(&vectors, "hit.grasp.breaks-on-hit"));
        assert!(m.grasp.is_none(), "grasp-break: the grasp is gone");
        check_str("grasp-break", "f0.state", "idle", state_str(m.f[0].state)); // toNeutral, grounded
        check_str("grasp-break", "f1.state", "hitstun", state_str(m.f[1].state)); // reaction after break
        check_num("grasp-break", "f1.hp", 950.0 - dmg60, m.f[1].hp);
    }

    // 25. hit.grasp.armor-holds — an ARMORED victim holds the grasp (:417):
    //     the armor buff halves the damage, the 3-key RAW emit fires and
    //     returns early — the victim keeps 'grasped', no combo/firstBlood.
    {
        let (m, hooks) = replay(find(&vectors, "hit.grasp.armor-holds"));
        assert!(m.grasp.is_some(), "armor-holds: the grasp SURVIVES");
        check_str("armor-holds", "f1.state", "grasped", state_str(m.f[1].state));
        check_num("armor-holds", "f1.hp", 950.0 - dmg60 * 0.5, m.f[1].hp); // armor mag 0.5
        check_bool("armor-holds", "match.first_blood", false, m.first_blood);
        check_num("armor-holds", "match.combo0", 0.0, m.combo[0]);
        let emits = emit_calls(&hooks);
        assert_eq!(emits.len(), 1, "armor-holds: exactly one emit");
        check_str("armor-holds", "emit kind", "hit", emit_kind(emits[0]));
        let payload = emit_payload(emits[0]);
        let keys: Vec<&str> = match payload {
            J::Obj(fields) => fields.iter().map(|(k, _)| k.as_str()).collect(),
            other => panic!("armor-holds: emit payload is not an object: {other:?}"),
        };
        assert_eq!(keys, vec!["attacker", "defender", "dmg"], "armor-holds: 3-key RAW payload");
        check_num("armor-holds", "emit dmg RAW", dmg60 * 0.5, as_num(jget(payload, "dmg")));
    }

    // 26. hit.armor.move-window — armor from the MOVE (no buff): armored,
    //     NO damage multiply (the buff-only branch), early return keeps the
    //     victim's attack state AND its move (:420 is after the :419 return).
    {
        let (m, hooks) = replay(find(&vectors, "hit.armor.move-window"));
        check_str("move-window", "f1.state", "attack", state_str(m.f[1].state));
        check_str("move-window", "f1.move", "defArmor", m.f[1].move_.as_ref().map(|mv| mv.name).unwrap_or(""));
        check_num("move-window", "f1.hp", 950.0 - dmg60, m.f[1].hp); // NO halving
        let emits = emit_calls(&hooks);
        assert_eq!(emits.len(), 1, "move-window: exactly one emit");
        let keys: Vec<&str> = match emit_payload(emits[0]) {
            J::Obj(fields) => fields.iter().map(|(k, _)| k.as_str()).collect(),
            other => panic!("move-window: emit payload is not an object: {other:?}"),
        };
        assert_eq!(keys, vec!["attacker", "defender", "dmg"], "move-window: 3-key payload");
    }

    // 27. hit.knock.launch — launch: knockdown with vy 7/60; the knockdown
    //     branch never writes stun.
    {
        let (m, _hooks) = replay(find(&vectors, "hit.knock.launch"));
        check_str("launch", "f1.state", "knockdown", state_str(m.f[1].state));
        check_num("launch", "f1.vy", 7.0 / 60.0, m.f[1].vy);
        check_num("launch", "f1.stun", 0.0, m.f[1].stun);
    }

    // 28. hit.knockdown.airborne — an airborne victim (!grounded) is knocked
    //     down even without knock/launch; vy 4.5/60 overwrites the seeded
    //     0.05.
    {
        let (m, _hooks) = replay(find(&vectors, "hit.knockdown.airborne"));
        check_str("airborne", "f1.state", "knockdown", state_str(m.f[1].state));
        check_num("airborne", "f1.vy", 4.5 / 60.0, m.f[1].vy);
        check_num("airborne", "f1.stun", 0.0, m.f[1].stun);
    }

    // 29a/29b. defaults — hs/bs/push ABSENT from the incoming move: bs ?? 12,
    //          hs ?? 16, push ?? 0.8.
    {
        let (m, _hooks) = replay(find(&vectors, "hit.defaults.block-bs-push"));
        check_str("defaults-block", "f1.state", "blockstun", state_str(m.f[1].state));
        check_num("defaults-block", "f1.stun", 12.0, m.f[1].stun);
        check_num("defaults-block", "f1.vx", 1.0 * 0.8 * 4.0 / 60.0, m.f[1].vx);
    }
    {
        let (m, _hooks) = replay(find(&vectors, "hit.defaults.hitstun-hs-push"));
        check_str("defaults-hitstun", "f1.state", "hitstun", state_str(m.f[1].state));
        check_num("defaults-hitstun", "f1.stun", 16.0, m.f[1].stun);
        check_num("defaults-hitstun", "f1.vx", 1.0 * 0.8 * 4.0 / 60.0, m.f[1].vx);
    }

    // 30. hit.combo.chain-washurt — two landed hits (mf bump between): the
    //     second lands while def is in hitstun (wasHurt) so combo[0] = 2 and
    //     the victim's own combo counter reaches 2.
    {
        let (m, _hooks) = replay(find(&vectors, "hit.combo.chain-washurt"));
        check_num("chain", "match.combo0", 2.0, m.combo[0]);
        check_num("chain", "f1.combo", 2.0, m.f[1].combo);
        check_num("chain", "f0.hit_count", 2.0, m.f[0].hit_count);
        check_num("chain", "f1.hp", 950.0 - dmg60 * 2.0, m.f[1].hp);
    }

    // 31. hit.counterhit.startup — def caught in its own startup: dmg * 1.25,
    //     hitstop + 4, emit rounds the multiplied damage.
    {
        let (m, hooks) = replay(find(&vectors, "hit.counterhit.startup"));
        check_num("counterhit", "f1.hp", 950.0 - dmg60 * 1.25, m.f[1].hp);
        check_num("counterhit", "match.hitstop", 12.0, m.hitstop); // 8 + 4
        let emits = emit_calls(&hooks);
        check_num("counterhit", "emit dmg", (dmg60 * 1.25).round(), as_num(jget(emit_payload(emits[0]), "dmg")));
    }

    // 32. hit.rage.cap-rage — seeded rage 99 + gainRage(dmg*0.3) caps at 100
    //     (rageT 600) and the RAGE stream fires BEFORE the impact sfx and
    //     hurt voice (:381 precedes :391/:393).
    {
        let (m, hooks) = replay(find(&vectors, "hit.rage.cap-rage"));
        check_num("rage-cap", "f1.rage", 100.0, m.f[1].rage);
        check_num("rage-cap", "f1.rage_t", 600.0, m.f[1].rage_t);
        assert_eq!(hooks.calls.len(), 6, "rage-cap: RAGE stream (3) + impact + voice + emit");
        let last3: Vec<&str> = hooks.calls[hooks.calls.len() - 3..]
            .iter()
            .map(|c| as_str(&as_arr(c)[0]))
            .collect();
        assert_eq!(last3, vec!["sfx", "voice", "emit"], "rage-cap: impact, voice, emit close the stream");
    }

    // 33. hit.ko.lethal — the killing blow: ko() runs its full gated stream
    //     and hit RETURNS — no main emit, no combo/firstBlood writes, and the
    //     hurt voice is SILENT (hp 0 at :393).
    {
        let (m, hooks) = replay(find(&vectors, "hit.ko.lethal"));
        check_num("ko", "f1.hp", 0.0, m.f[1].hp);
        check_str("ko", "phase", "ko", m.phase);
        assert_eq!(m.ko_winner, Some(0), "ko: natsuko wins");
        assert_eq!(m.ko_loser, Some(1), "ko: rensei loses");
        check_num("ko", "match.punch", 1.4, m.punch);
        check_num("ko", "match.slow", 120.0, m.slow);
        check_num("ko", "match.shake_t", 16.0, m.shake_t);
        check_bool("ko", "match.first_blood", false, m.first_blood); // early return at :418
        check_num("ko", "match.combo0", 0.0, m.combo[0]);
        let kinds: Vec<&str> = hooks.calls.iter().map(|c| as_str(&as_arr(c)[0])).collect();
        assert_eq!(kinds, vec!["sfx", "announce", "sfx", "duck", "flash", "voice", "emit"], "ko: the gated stream");
        let emits = emit_calls(&hooks);
        assert_eq!(emits.len(), 1, "ko: only the ko emit");
        check_str("ko", "emit kind", "ko", emit_kind(emits[0]));
        check_val(
            "ko",
            &J::Obj(vec![
                ("winner".into(), J::Str("natsuko".into())),
                ("loser".into(), J::Str("rensei".into())),
                ("super".into(), J::Bool(false)),
            ]),
            emit_payload(emits[0]),
        );
        // The hurt voice (:393) is gated on hp > 0 — silent on the killing blow.
        assert!(
            !hooks.calls.iter().any(|c| as_str(&as_arr(c)[0]) == "voice" && as_str(&as_arr(c)[2]) == "hurt"),
            "ko: no hurt voice at hp 0"
        );
    }

    // 34. hit.proj.powder-body — projectile material 'body' (mitsue
    //     metsubishi): impact sfx 'punch' and the projectile's OWN blind
    //     effect is the hit's effect fallback (:411) -> blind buff + 'Blinded'
    //     popup; the synthesized move carries no effect.
    {
        let (m, hooks) = replay(find(&vectors, "hit.proj.powder-body"));
        check_eq_proj(&m, 0, "powder");
        let blind = m.f[1].buffs.iter().find(|(k, _)| *k == BuffKind::Blind).map(|(_, b)| b.t);
        check_num("powder", "blind t", 3.5, blind.expect("powder: a blind buff"));
        let popup = hooks.calls.iter().find(|c| as_str(&as_arr(c)[0]) == "popup").expect("powder: a popup");
        check_str("powder", "popup", "Blinded", as_str(&as_arr(popup)[2]));
        let emits = emit_calls(&hooks);
        check_str("powder", "emit move", "powder", as_str(jget(emit_payload(emits[0]), "move")));
    }

    // 35. hit.dir.knockback-mirror — the :351 dir mirror: attacker seeded on
    //     the RIGHT (f0 x 1.2, f1 x -1.2), sign(def.x - att.x) = -1 flips the
    //     knockback direction while every magnitude stays identical to
    //     hit.basic.melee. The facing pins prove the mirrored seed took
    //     (the constructor's face-each-other default is the opposite).
    {
        let (m, _hooks) = replay(find(&vectors, "hit.dir.knockback-mirror"));
        let f0 = &m.f[0];
        let f1 = &m.f[1];
        check_num("mirror", "f1.vx", -1.0 * 0.8 * 4.0 / 60.0, f1.vx); // dir = -1
        check_str("mirror", "f1.state", "hitstun", state_str(f1.state));
        check_num("mirror", "f1.hp", 950.0 - dmg60, f1.hp); // same damage as melee
        check_num("mirror", "f0.facing", -1.0, f0.facing);
        check_num("mirror", "f1.facing", 1.0, f1.facing);
    }
}

fn check_eq_proj(m: &Match, pi: usize, ctx: &str) {
    assert_eq!(m.projectiles.len(), 1, "{ctx}: one projectile");
    check_num(ctx, "proj.dead", 0.0, if m.projectiles[pi].dead { 1.0 } else { 0.0 });
}

fn check_eq_proj_dead(m: &Match, pi: usize, dead: bool, ctx: &str) {
    assert_eq!(m.projectiles.len(), 1, "{ctx}: one projectile");
    check_bool(ctx, "proj.dead", dead, m.projectiles[pi].dead);
}

/// The 37 vector ids, in probe order — the consumption contract: the emitter
/// and the gate must agree exactly (a dropped or renamed scenario fails here
/// and in the count assert).
#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("hit-vectors.jsonl");
    assert_eq!(vectors.len(), 37, "hit vector count");
    let expected = [
        "hit.basic.melee",
        "hit.basic.blocked",
        "hit.guard.chip-special",
        "hit.guard.guard-break",
        "hit.guard.low-vs-standing",
        "hit.guard.high-vs-standing",
        "hit.guard.high-vs-crouch",
        "hit.guard.unblockable-move",
        "hit.proj.spear-throw-ledger",
        "hit.ledger.once-per-swing",
        "hit.invuln.general",
        "hit.invuln.ko-state",
        "hit.phase.ko-noop",
        "hit.counter.redirect",
        "hit.counter.razor-proj-evade",
        "hit.evade.buff-always",
        "hit.evade.buff-never",
        "hit.evade.toss-skip",
        "hit.evade.taunt-skip",
        "hit.heavy.threshold-dmg300",
        "hit.effects.poison-blind-text",
        "hit.effects.stun",
        "hit.effects.pull-projectile",
        "hit.super.disarm",
        "hit.grasp.breaks-on-hit",
        "hit.grasp.armor-holds",
        "hit.armor.move-window",
        "hit.knock.launch",
        "hit.knockdown.airborne",
        "hit.defaults.block-bs-push",
        "hit.defaults.hitstun-hs-push",
        "hit.combo.chain-washurt",
        "hit.counterhit.startup",
        "hit.rage.cap-rage",
        "hit.ko.lethal",
        "hit.proj.powder-body",
        "hit.dir.knockback-mirror",
    ];
    let ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    assert_eq!(ids.len(), expected.len(), "id count");
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), expected.len(), "vector ids must be unique");
    let mut exp = expected.to_vec();
    exp.sort_unstable();
    assert_eq!(sorted, exp, "vector id set drift — regenerate the probe");
}
