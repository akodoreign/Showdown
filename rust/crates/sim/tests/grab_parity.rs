//! grab_parity.rs — U1-P8 gate: Match::update_grasp (game.js:283-309) +
//! Match::try_grasp (game.js:622-636) — the two halves of the grasp system.
//! update_grasp is the per-tick hold/release machine: the state guard
//! (graspHold/grasped, :285), alignGrasp (:286 -> :276-281, the pair slides
//! together at a wall — def.x clamped, att.x NOT), the defender's break
//! window (def.sf <= GRASP_BREAK_TICKS 10, :288 — btn 'A' or the latched
//! grasp.breakPress) with its popup-then-throwBreak-emit order (:289-291),
//! the attacker's release (:294-307 — press = intent when btn 'C' else the
//! grasp.press latch; none -> hold, silent break at att.sf >= 45; else
//! grasp nulled, dir = Math.sign(press.x) || 1, x-pivot swap on dir < 0
//! INCLUDING at a wall, facings, m.graspRelease/m.launch := true, attack
//! state with mf = sf = startup + active, hit() — and the :307 knockdown
//! overwrite read AFTER hit (the last writer even over ko physics)), the
//! render-only pickFrame drop (:308). try_grasp is the 'grab' specials'
//! contact callback: the phase-ko guard (:623), the opponent BY SIDE (:624),
//! the five guards (:625 — depth |dz| >= MELEE_DEPTH 0.50 exclusive, range
//! |dx| > (sp.range ?? 1), !grounded, invuln > 0, the unthrowable states
//! knockdown/down/getup/ko), dmg = sp.dmg * dmgMul / defense (:626) with hp
//! max(0) + flash 6 (:627), the drain heal (:629 — JS truthiness, clamped at
//! maxHp by fighter.js:427), popup (:630), sfx slam + shake 10 + hitstop
//! ASSIGN 12 (:631), the lethal path returning through ko() with the
//! {name: sp.id} literal (:632), else the knockdown + reposition (:633-634)
//! and the 4-key hit emit (:635 — no super/counter keys).
//!
//! Oracle: `node rust/tools/probe_grab.mjs` imports the REAL js/game.js Match
//! + js/roster.js over the record-sim ctx stub surface (probe_grab.mjs:98-123),
//! constructs a match, seeds both fighters (BASE + per-scenario setup:
//! position/state/sf/mf/move literals/intent WITH btn/generalInvuln/hp) and
//! the grasp buffer, runs an op list (update-grasp / try-grab / set-press /
//! set-breakpress / seed / seed-match) and records hitSnap + the two
//! move-mutation fields (29 keys, probe_grab.mjs:131-145), matchSnap (17
//! keys, :149-161) and the ordered hook stream. Calls are cleared after
//! seeding so the stream belongs to the ops alone (:241); rngBefore IS kept
//! (the constructor's speakIntro draw). set-press writes grasp.press =
//! {x, btn} (:258); set-breakpress writes grasp.breakPress (:260); try-grab
//! resolves the special via findSpecial(specialOf ?? own def.id, special)
//! (:256) — the two roster grab specials are trollbreaker (natsuko,
//! roster.js:35-36) and drainblood (katsuo, roster.js:316-317).
//! The 34 vectors were re-derived line-by-line by an independent Python
//! script (mulberry32 + faithful re-implementation of game.js:276-309/
//! :311-322/:336-439/:441-498/:622-636 incl. alignGrasp/breakGrasp/
//! toNeutral/hurtRaw/blocking/damageOf/gainRage/ko, audio.js:4-54,
//! roster.js specials) BEFORE this gate was written — all 34 bit-exact
//! (verify_grab.py, EXIT 0).
//!
//! Port notes the gate depends on:
//!   - `Math.sign(press.x) || 1` (:300): ±0 and NaN coalesce to +1, so the
//!     Rust port's `press.x < 0.0` is the only -1 branch (matchsim.rs:1358).
//!   - The :301 swap has NO clamp — alignGrasp (:279) already clamped def.x;
//!     the pivot can carry either fighter outside the stage (wall-pivot
//!     vector: def.x -6.76).
//!   - `m.graspRelease = dir; m.launch = true` (:304) mutates the attacker's
//!     move IN PLACE before hit reads it — the port clones the mutated move
//!     for the hit call and the ledger reads Fighter.move_ itself
//!     (matchsim.rs:1385-1389). The clones carry grasp_release Some(dir) +
//!     launch true, which is what the 29-key snapshot's moveGraspRelease/
//!     moveLaunch keys record (probe_grab.mjs:136-137).
//!   - `m.launch = true` makes hit's :423 knockdown branch fire for EVERY
//!     release (launch-forces-knockdown vector: m.knock false still
//!     knocks down via the launch arm); :424's vy 7/60 + dir*3.2/60 are
//!     then overwritten by :307 (vx att.facing*6/60, vy 6/60). The :307
//!     FALSE branch is reachable only through hit's earlier exits — pinned
//!     by stun-exit (effect.stun -> 'stunned', velocities stay planted 0/0)
//!     and lethal (ko's vx dir*4/60 overwritten to att.facing*6/60 — the
//!     overwrite is the LAST writer).
//!   - The THROW literal carries `frames` ONLY so JS's render-only pickFrame
//!     (:308) cannot crash on the attack state; the port drops :308 and the
//!     gate's move builder never reads the key.
//!   - `att.move` is guaranteed by the seeded states (JS would THROW on a
//!     moveless attacker at :304 — unreachable; the port documents the
//!     expect, matchsim.rs:1370-1376).
//!   - try_grasp's `o.invuln > 0` reads the GETTER (fighter.js:70 ->
//!     invulnAgainst(null)); the Rust Fighter::invuln() mirrors it
//!     (fighter.rs:712). generalInvuln is the only live path (tg.invuln.
//!     general vector); no vector seeds a dodge/evade state.
//!   - `if (sp.drain)` (:629) is JS truthiness — undefined/0/NaN skip; the
//!     port mirrors it with Some + != 0 + !NaN (matchsim.rs:1464-1468).
//!   - hitstop is ASSIGN 12 (:631), not hit's max() — a grab landing during
//!     hitstop resets it (no vector mixes them; the assign is pinned by
//!     tg.normal).
//!   - The lethal ko literal {name: sp.id} carries no launch/super — the
//!     port passes Move::blank(sp.id), whose falsy mirrors are pinned by the
//!     ko gate; ko's announce picks 'Ippon' (tg.lethal stream).
//!   - wearDamage (:628), fx.sparks (:631) and the heal's fx.healNumbers
//!     (fighter.js:427) are render-only — dropped; the hp clamp is the sim
//!     effect (drain.clamp: katsuo 1059 + 83.37 -> 1060).
//!   - hud.callout/comboCount and input.rumble are HUD no-op stubs in the
//!     probe — NOT sunk into MatchHooks; sfx volume args are dropped.
//!
//! The gate replays each vector's ops against the Rust port and compares
//! key-order-sensitively with to_bits() numbers (check_val):
//!   - both fighters' grabSnap (29 keys), the matchSnap (17 keys) and the
//!     exact call stream — every field, every key order, every payload.
//!   - rngBefore/rngAfter (replay asserts both sides). Every grab vector is
//!     rng-pure 1->1: the toss flag suppresses hit's evade roll (:350), no
//!     vector disarms, the voice stub never draws, ko draws nothing.
//! Coverage pins the discriminators: the :307 conditional both ways (stun
//! exit keeps planted velocities; lethal overwrites ko's vx), the wall
//! pivot's missing clamp, the silent timeout break, the align-only hold,
//! the break's popup-then-emit order + defender side, every try_grasp
//! guard as a zero-call no-op, the 4-key emit + hitstop 12 + shake 10, the
//! drain clamp and the global rng purity.
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::data;
use rokugan_sim::fighter::{Buff, BuffKind, Fighter, Intent, Move, State};
use rokugan_sim::matchsim::{EmitPayload, Grasp, Match, MatchHooks, MatchOpts, Projectile};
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
        // The probe's THROW literal (probe_grab.mjs:211-220) — the only
        // move literal the grab vectors seed.
        "probeGrab" => "probeGrab",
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

/// grabSnap (probe_grab.mjs:131-145) — hitSnap's 27 keys PLUS the two
/// move-mutation fields after "move" (29 keys, exact order):
/// moveGraspRelease = f.move.graspRelease with undefined/null normalized to
/// null (:136), moveLaunch = !!(f.move && f.move.launch) (:137). The port's
/// Move.grasp_release is Option<f64> (None mirrors undefined/null) and
/// Move.launch a plain bool, so the raw fields record identically. The
/// probe's other undefined normalizations (hitDoneFrame -1, hitShake 0,
/// punch 0) equal the Rust field initials, as in the hit gate.
fn grab_snap(f: &Fighter) -> J {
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

/// projSnap (probe_grab.mjs:147) — record-sim's 16 fields + dead. The grab
/// vectors never spawn, so matchSnap's projectiles list is always empty; the
/// mapper stays for schema fidelity. owner is the projectile's fighter SIDE
/// (p.owner is the Rust index into Match.f).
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

/// matchSnap (probe_grab.mjs:149-161) — 17 keys, exact order. koWinner/
/// koLoser record the fighter SIDE (null when unset); drops record
/// {x, z, t, f:side}; grasp records {att, def} sides or null — the press/
/// breakPress buffers are gate-internal (the probe's JS object carries them
/// but matchSnap never records them; the set-press/set-breakpress ops
/// reproduce their effect).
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
/// seed both fighters + the match seed, run the ops (update-grasp / try-grab
/// / set-press / set-breakpress / seed / seed-match — probe_grab.mjs:252-
/// 268), assert the rng counts on both sides.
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
            "update-grasp" => {
                m.update_grasp(&mut hooks);
            }
            "try-grab" => {
                let who = as_num(jget(op, "who")) as usize;
                // probe :256 — findSpecial(op.specialOf ?? m.f[op.who].def.id,
                // op.special): specialOf null falls back to the attacker's own
                // def (tg.side2.attacker resolves trollbreaker ACROSS fighters:
                // rensei attacks with natsuko's special).
                let special_of = match jget(op, "specialOf") {
                    J::Null => m.f[who].def.id,
                    other => as_str(other),
                };
                let sp = find_special(special_of, as_str(jget(op, "special")));
                m.try_grasp(who, sp, &mut hooks);
            }
            "set-press" => {
                // probe :258 — m.grasp.press = { x: op.x ?? 0, btn: op.btn ??
                // null }; the recorded op is normalized (x/btn always present,
                // btn may be null).
                let g = m
                    .grasp
                    .as_mut()
                    .unwrap_or_else(|| panic!("{vid}: set-press without a seeded grasp"));
                g.press = Some(Intent {
                    x: jget_opt(op, "x").filter(|v| !matches!(v, J::Null)).map_or(0.0, as_num),
                    btn: jget_opt(op, "btn").filter(|b| !matches!(b, J::Null)).map(|b| static_btn(as_str(b))),
                    ..Intent::neutral()
                });
            }
            "set-breakpress" => {
                // probe :260 — m.grasp.breakPress = true (the latched break:
                // update_grasp :288 reads it even when def.intent.btn is absent).
                m.grasp
                    .as_mut()
                    .unwrap_or_else(|| panic!("{vid}: set-breakpress without a seeded grasp"))
                    .break_press = true;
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

/// The oracle: all 34 vectors, every recorded field bit-exact — both
/// fighters' grabSnap (29 keys), the matchSnap (17 keys) and the call
/// stream, key order included.
#[test]
fn grab_matches_oracle() {
    let vectors = load_vectors("grab-vectors.jsonl");
    assert_eq!(vectors.len(), 34, "grab vector count — regenerate probe_grab.mjs if this changed");
    for v in &vectors {
        let vid = as_str(jget(v, "id"));
        let (m, hooks) = replay(v);
        let post = jget(v, "post");
        let rec_f = as_arr(jget(post, "f"));
        assert_eq!(rec_f.len(), 2, "{vid}: post.f must hold both fighters");
        check_val(&format!("{vid}.f0"), &rec_f[0], &grab_snap(&m.f[0]));
        check_val(&format!("{vid}.f1"), &rec_f[1], &grab_snap(&m.f[1]));
        check_val(&format!("{vid}.match"), jget(post, "match"), &match_snap(&m));
        check_val(&format!("{vid}.calls"), jget(post, "calls"), &J::Arr(hooks.calls.clone()));
    }
}

/// The vector id list, in order — the contract verify_grab.py pins too.
const EXPECTED_IDS: [&str; 34] = [
    "ug.hold.noop",
    "ug.break.a-btn",
    "ug.break.latch",
    "ug.break.edge-10",
    "ug.break.expired-11",
    "ug.timeout.edge-44",
    "ug.timeout.edge-45",
    "ug.release.plus",
    "ug.release.minus",
    "ug.release.zero-x",
    "ug.release.latch-minus",
    "ug.release.def-wins",
    "ug.release.launch-forces-knockdown",
    "ug.release.stun-exit",
    "ug.release.lethal",
    "ug.state-mismatch",
    "ug.release.wall-pivot",
    "tg.normal.trollbreaker",
    "tg.range.at-edge",
    "tg.range.over",
    "tg.range.sp-1-1",
    "tg.depth.edge-50",
    "tg.depth.pass-49",
    "tg.grounded.air",
    "tg.invuln.general",
    "tg.state.knockdown",
    "tg.state.down",
    "tg.state.getup",
    "tg.state.ko",
    "tg.phase-ko",
    "tg.lethal",
    "tg.side2.attacker",
    "tg.drain.normal",
    "tg.drain.clamp",
];

#[test]
fn grab_vector_ids_exact() {
    let vectors = load_vectors("grab-vectors.jsonl");
    let ids: Vec<&str> = vectors.iter().map(|v| as_str(jget(v, "id"))).collect();
    assert_eq!(ids, EXPECTED_IDS, "vector id order/set mismatch");
}

/// Coverage pins the discriminators per branch — the :307 overwrite both
/// ways (stun exit keeps the planted velocities; lethal overwrites ko's
/// vx — the overwrite is the last writer), the wall pivot's missing clamp,
/// the silent timeout break, the align-only hold, the break's
/// popup-then-emit order + defender side, every try_grasp guard as a
/// zero-call no-op, the 4-key emit + hitstop ASSIGN 12 + shake 10, the
/// drain clamp and the global rng purity.
#[test]
fn grab_coverage_discriminators() {
    let vectors = load_vectors("grab-vectors.jsonl");

    // :307 FALSE branch — hit's stun exit (:422) leaves def NOT knockdown,
    // so the planted 0/0 velocities survive (an unconditional overwrite
    // would show 0.1/0.1).
    let (m, _) = replay(find(&vectors, "ug.release.stun-exit"));
    assert_eq!(m.f[1].state, State::Stunned);
    check_num("stun-exit", "f1.vx", 0.0, m.f[1].vx);
    check_num("stun-exit", "f1.vy", 0.0, m.f[1].vy);

    // :307 TRUE branch over ko physics — hit's lethal exit (:418) returns
    // through ko(), which sets vx dir*4/60 = 0.0667; the overwrite then
    // makes it att.facing * 6/60 = 0.1 (the LAST writer).
    let (m, _) = replay(find(&vectors, "ug.release.lethal"));
    assert_eq!(m.phase, "ko");
    check_num("lethal", "f1.vx", 6.0 / 60.0, m.f[1].vx);
    check_num("lethal", "f1.vy", 6.0 / 60.0, m.f[1].vy);

    // The :301 pivot has NO clamp — alignGrasp clamped def.x, but the swap
    // can carry the pair outside the stage (def.x -6.76 < -6.2).
    let (m, _) = replay(find(&vectors, "ug.release.wall-pivot"));
    assert!(m.f[1].x < -6.2, "wall-pivot: f1.x {} must sit outside the stage", m.f[1].x);

    // The silent timeout break — att.sf 45 >= GRASP_HOLD_TICKS, no press:
    // grasp cleared, both neutral, ZERO calls (:295-297).
    let (m, hooks) = replay(find(&vectors, "ug.timeout.edge-45"));
    assert!(m.grasp.is_none());
    assert_eq!(m.f[0].state, State::Idle);
    assert_eq!(m.f[1].state, State::Idle);
    assert!(hooks.calls.is_empty(), "timeout break must be silent");

    // The align-only hold — no press, no break: def slides to att.x +
    // facing * 0.56 (clamped), z follows, facing mirrors; zero calls.
    let (m, hooks) = replay(find(&vectors, "ug.hold.noop"));
    assert!(m.grasp.is_some());
    check_num("hold", "f1.x", -1.0 + 0.56, m.f[1].x);
    check_num("hold", "f1.z", 0.1, m.f[1].z);
    assert_eq!(m.f[1].facing, -1.0);
    assert!(hooks.calls.is_empty(), "hold must be silent");

    // The break — popup BEFORE the throwBreak emit, side = the DEFENDER's
    // (:289-291 order; the gate's sink reproduces the exact key order).
    let (_, hooks) = replay(find(&vectors, "ug.break.a-btn"));
    let calls = hooks.calls;
    assert_eq!(calls.len(), 2, "break must fire exactly popup + emit");
    check_val(
        "break.call0",
        &J::Arr(vec![
            J::Str("popup".into()),
            J::Num(2.0),
            J::Str("Throw Break!".into()),
            J::Num(16777215.0),
        ]),
        &calls[0],
    );
    check_val(
        "break.call1",
        &J::Arr(vec![
            J::Str("emit".into()),
            J::Str("throwBreak".into()),
            J::Obj(vec![
                ("attacker".into(), J::Str("natsuko".into())),
                ("defender".into(), J::Str("rensei".into())),
                ("side".into(), J::Num(2.0)),
            ]),
        ]),
        &calls[1],
    );

    // try_grasp's five guards + the phase guard — every one is a zero-call
    // no-op (positions, hp and states untouched).
    for id in [
        "tg.range.over",
        "tg.depth.edge-50",
        "tg.grounded.air",
        "tg.invuln.general",
        "tg.state.knockdown",
        "tg.state.down",
        "tg.state.getup",
        "tg.state.ko",
        "tg.phase-ko",
    ] {
        let (m, hooks) = replay(find(&vectors, id));
        assert!(hooks.calls.is_empty(), "{id}: guard must be silent");
        check_num(id, "f1.hp", 950.0, m.f[1].hp);
        assert!(m.grasp.is_none(), "{id}: no grasp may appear");
    }

    // The normal grab — hitstop ASSIGN 12 (:631, not hit's max()), shake 10,
    // and the 4-key hit emit {attacker, defender, dmg, move} (:635 — no
    // super/counter keys).
    let (m, hooks) = replay(find(&vectors, "tg.normal.trollbreaker"));
    check_num("tg.normal", "hitstop", 12.0, m.hitstop);
    check_num("tg.normal", "shakeT", 10.0, m.shake_t);
    check_val(
        "tg.normal.emit",
        &J::Arr(vec![
            J::Str("emit".into()),
            J::Str("hit".into()),
            J::Obj(vec![
                ("attacker".into(), J::Str("natsuko".into())),
                ("defender".into(), J::Str("rensei".into())),
                ("dmg".into(), J::Num(158.0)),
                ("move".into(), J::Str("trollbreaker".into())),
            ]),
        ]),
        &hooks.calls[2],
    );

    // The drain clamp — heal is capped at maxHp (fighter.js:427): katsuo
    // 1059 + 83.37 -> 1060.
    let (m, _) = replay(find(&vectors, "tg.drain.clamp"));
    check_num("drain.clamp", "f0.hp", 1060.0, m.f[0].hp);

    // rng purity — no vector draws beyond the ctor's speakIntro draw: the
    // toss flag suppresses hit's evade roll (:350), no vector disarms, the
    // voice stub never draws, ko draws nothing.
    for v in &vectors {
        let (m, _) = replay(v);
        assert_eq!(m.rng.calls, 1, "{}: rng drew beyond the ctor", as_str(jget(v, "id")));
    }
}