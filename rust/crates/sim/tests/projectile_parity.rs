//! projectile_parity.rs — U1-P9b gate: Match::spawn_projectile
//! (game.js:550-568) + the Projectile record + the startRound projectiles
//! clear (game.js:55).
//!
//! Oracle: `node rust/tools/probe_projectile.mjs` imports the REAL js/game.js
//! Match + js/roster.js over the record-sim ctx stub surface, constructs a
//! match, seeds both fighters (x/y/z/facing + hidden — hidden SEEDED true so
//! the :566 `owner.hidden = false` write is observable), runs an op list
//! (spawn / start-round) and records Match.projectiles via the record-sim
//! projSnap schema (record-sim.mjs:151 — 16 fields, exact order, owner as a
//! SIDE), both fighters' hidden flags and the ordered hook call stream.
//! Calls are cleared after seeding so the stream belongs to the ops alone.
//! The 12 vectors were re-derived line-by-line by an independent Python
//! script (mulberry32 + faithful re-implementation of game.js:550-568/:55,
//! pick :18 including the SCALAR-speed path, combatScale via
//! body-scale.js:3-9, RELEASES via audio.js:5-10) BEFORE this gate was
//! written — all 12 bit-exact.
//!
//! spawnProjectile: count = P.count ?? 1 (shuriken only: 3); per i:
//!   speed = pick(P.speed, s)/60 — pick (game.js:18) is PURE (zero rng) and
//!   returns a scalar as-is (katsuo tide: speed 9); the port indexes the
//!   generator-normalized [f64; 3] (model.rs:78-79) with the pick_dist
//!   clamp precedent (fighter.rs:1774). y = P.ground ? 0.35 :
//!   (owner.y + 1.2*owner.scale) + (count>1 ? (i-(count-1)/2)*P.spread : 0);
//!   x = owner.x + owner.facing*0.6; z = owner.z; vx = owner.facing*speed;
//!   vy = P.arc ? 5.5/60 : 0; life = (P.life ?? 1.5)*60; hitCount/cd = 0;
//!   hits = P.hits ?? 1 (bowater/bartercoin/shuriken/metsubishi carry no
//!   hits — the wave vector pins the default). The synthesized move
//!   (:559) carries dmg/hits/guard(P.low?'low':'mid')/hs 20/bs 14/push 1/
//!   stop(isSuper?12:8)/knock(isSuper||P.dmg>=90)/special/super — NO effect
//!   (hit reads `m.effect || proj?.effect`, :411, so the PROJECTILE is the
//!   carrier — the powder vector pins it) and NO def beyond {color}
//!   (render-only readers). After the loop: `if (returnWeapon)
//!   owner.hidden = false` (:566); `sfx(releaseSound(P.kind))` (:567) fires
//!   OUTSIDE the loop — one call per spawn, pinned by the count3 vector.
//!   mesh/dressProjectile/scale.x flip (:561-563) are render-only; the
//!   sourceMove/returnWeapon FIELDS are absent (render-only readers —
//!   game.js:404, live-fighter.js:1058, natsuko-yari.js:256).
//! startRound (:55) clears the list — and the fighter reset never touches
//! hidden, so the start-round vector (spawned with returnWeapon FALSE)
//! pins both facts in one vector.
//!
//! The gate replays each vector's ops against the Rust port and compares,
//! numbers by to_bits():
//!   - every recorded projSnap (16 fields, key ORDER sensitive — jcmp zips).
//!   - the hidden pair + the exact call stream (spawn vectors: one sfx with
//!     the RELEASES name; start-round: sfx + the 5-call intro stream).
//!   - rngBefore/rngAfter: NO spawn call draws rng (rng 1→1 on every
//!     spawn-only vector, asserted); start-round draws exactly 1 more.
//!   - struct-only invariants absent from the recorded schema: hits
//!     resolution, dead=false, and the full synthesized-move field set.
//! Coverage pins the discriminators: the ground branch (y == 0.35 with
//! owner.y PLANTED at 1.7), the arc branch (vy == 5.5/60), the three
//! strength tiers (speeds[0]/[1]/[2] distinct), the facing mirror (x and
//! vx flip sign with the same magnitudes), the count/spread fan (three
//! projectiles, offsets (i-1)*0.32 as expressions, ONE sfx), the scalar
//! speed normalization (tide [9,9,9]), the super flags (stop 12, knock),
//! the returnWeapon write in BOTH directions, the effect carrier on the
//! projectile (blind) vs the move (None), the color copy, the two-call
//! accumulation order, and the start-round clear.
//!
//! Regenerate after ANY change to js/game.js or js/roster.js.

use rokugan_sim::data;
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts, Projectile};
use rokugan_sim::model::Special;

// ---------------------------------------------------------------- JSON reader
// Copied from grasp_parity.rs (P8b2 gate). The projectile vectors exercise
// every variant: setup/post objects, ops + calls + projectiles arrays
// (calls/projectiles are array-of-arrays/objects), booleans (hidden,
// isSuper, returnWeapon, ground/low/arc/super), strings (ids, kinds, the
// 壱 stamp, sfx names), numbers (positions, rng counts, sides) and null
// (never produced here — the parser supports it anyway).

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

/// Deep equality for recorded hook calls and projectile snaps. Numbers
/// compare by to_bits(); strings byte-for-byte; object keys are
/// order-sensitive (jcmp zips in order — the probe's projSnap field order
/// and the {round} key order are part of the contract).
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

/// Records every MatchHooks call as the same normalized tuple arrays the
/// probe pushes, so the gate compares the streams element-for-element.
/// spawn_projectile reaches exactly ONE hook (sfx, :567 — outside the count
/// loop); start_round reaches the five intro calls. The full emit
/// serialization below is only exercised by the RoundStart arm here, but
/// the trait demands every arm, and a stray emit anywhere would fail the
/// stream comparison loudly instead of passing silently.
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
            // The probe records the RAW JS payload object — game.js:72 emits
            // { round }, so the arm serializes an Obj, not a bare number.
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
/// data_parity tests). Specials first, then the super (katsuo tide).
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

/// Replay one vector's ops against the Rust port (shared by the oracle and
/// the coverage tests): construct, clear the constructor's call traffic,
/// seed both fighters (probe_projectile.mjs seedF: x/y/z/facing/hidden),
/// run the ops, assert the rng counts on both sides.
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
        let f = &mut m.f[fi];
        f.x = as_num(jget(s, "x"));
        f.y = as_num(jget(s, "y"));
        f.z = as_num(jget(s, "z"));
        f.facing = as_num(jget(s, "facing"));
        f.hidden = as_bool(jget(s, "hidden"));
    }

    for op in as_arr(jget(v, "ops")) {
        match as_str(jget(op, "op")) {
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
            "start-round" => {
                m.start_round(&mut hooks);
            }
            other => panic!("{vid}: unknown op {other}"),
        }
    }
    assert_eq!(m.rng.calls, as_num(jget(v, "rngAfter")) as u64, "{vid}: rng after ops");
    (m, hooks)
}

/// The recorded projectile schema (record-sim.mjs:151) rebuilt from the
/// Rust record — field ORDER is part of the contract (jcmp is
/// order-sensitive).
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
    ])
}

/// The synthesized-move invariants (game.js:559) — asserted on every
/// projectile of every vector, since the move never enters the recorded
/// schema.
fn check_synth_move(ctx: &str, p: &Projectile) {
    let mv = &p.move_;
    check_str(ctx, "move.name", p.kind, mv.name);
    check_bool(ctx, "move.special", true, mv.special);
    check_bool(ctx, "move.super_move", p.super_move, mv.super_move);
    check_num(ctx, "move.dmg", p.dmg, mv.dmg);
    check_num(ctx, "move.hits", p.hits, mv.hits);
    let guard_exp = if p.low { "low" } else { "mid" };
    check_str(ctx, "move.guard", guard_exp, mv.guard);
    assert_eq!(mv.hs, Some(20.0), "{ctx}: move.hs (game.js:559 hs: 20)");
    assert_eq!(mv.bs, Some(14.0), "{ctx}: move.bs (game.js:559 bs: 14)");
    assert_eq!(mv.push, Some(1.0), "{ctx}: move.push (game.js:559 push: 1)");
    let stop_exp = if p.super_move { 12.0 } else { 8.0 };
    check_num(ctx, "move.stop", stop_exp, mv.stop);
    let knock_exp = p.super_move || p.dmg >= 90.0;
    check_bool(ctx, "move.knock", knock_exp, mv.knock);
    // JS `def: { color: P.color }` — render-only readers; the port keeps
    // None and the projectile carries its own color.
    assert!(mv.def.is_none(), "{ctx}: move.def must be None");
    assert!(mv.mv_type.is_none(), "{ctx}: move.mv_type must be None");
    // hit reads `m.effect || proj?.effect` (game.js:411) — the move
    // carries NO effect; the projectile is the carrier.
    assert!(mv.effect.is_none(), "{ctx}: move.effect must be None");
    // Absent in the JS literal, unread on this path:
    check_num(ctx, "move.startup", 0.0, mv.startup);
    check_num(ctx, "move.active", 0.0, mv.active);
    check_num(ctx, "move.recovery", 0.0, mv.recovery);
    check_num(ctx, "move.total", 0.0, mv.total);
    check_num(ctx, "move.strength", 0.0, mv.strength);
    assert!(mv.hooks.is_empty(), "{ctx}: move.hooks must be empty");
    // Record-internal state:
    check_num(ctx, "hit_count", 0.0, p.hit_count);
    check_num(ctx, "cd", 0.0, p.cd);
    check_bool(ctx, "dead", false, p.dead);
}

// ------------------------------------------------------------------- the gate

#[test]
fn projectile_matches_oracle() {
    let vectors = load_vectors("projectile-vectors.jsonl");
    assert_eq!(vectors.len(), 12, "vector count");
    for v in &vectors {
        let vid = as_str(jget(v, "id")).to_string();
        let ctx = vid.clone();
        let (m, hooks) = replay(v);

        // --- projectiles: the recorded projSnap, field order included.
        let post = jget(v, "post");
        let rec_prjs = as_arr(jget(post, "projectiles"));
        assert_eq!(m.projectiles.len(), rec_prjs.len(), "{ctx}: projectile count");
        for (j, rec) in rec_prjs.iter().enumerate() {
            let p = &m.projectiles[j];
            let snap = proj_snap(p, m.f[p.owner].side);
            assert!(
                jcmp(&snap, rec),
                "{ctx}: proj[{j}] mismatch\n  rust: {snap:?}\n  rec:  {rec:?}"
            );
            check_synth_move(&format!("{ctx}: proj[{j}]"), p);
        }

        // --- hidden pair (record-sim.mjs:148 records !!f.hidden).
        let rec_hidden = as_arr(jget(post, "hidden"));
        assert_eq!(rec_hidden.len(), 2, "{ctx}: hidden arity");
        check_bool(&ctx, "hidden[0]", m.f[0].hidden, as_bool(&rec_hidden[0]));
        check_bool(&ctx, "hidden[1]", m.f[1].hidden, as_bool(&rec_hidden[1]));

        // --- the exact call stream.
        let rec_calls = jget(post, "calls");
        let got_calls = J::Arr(hooks.calls.clone());
        assert!(
            jcmp(&got_calls, rec_calls),
            "{ctx}: calls mismatch\n  rust: {got_calls:?}\n  rec:  {rec_calls:?}"
        );
    }
}

#[test]
fn projectile_coverage() {
    let vectors = load_vectors("projectile-vectors.jsonl");

    // --- spear.normal: owner-seed-driven x/y + the returnWeapon write.
    let v = find(&vectors, "spawn.spear.normal");
    let (m, _h) = replay(v);
    let f0s = jget(jget(v, "setup"), "f0");
    let ox = as_num(jget(f0s, "x"));
    let oy = as_num(jget(f0s, "y"));
    let of = as_num(jget(f0s, "facing"));
    let p = &m.projectiles[0];
    let c = "spear.normal";
    check_num(c, "x", ox + of * 0.6, p.x);
    check_num(c, "y", oy + 1.2 * data::combat_scale("natsuko"), p.y);
    check_bool(c, "seed hidden was true", true, as_bool(jget(f0s, "hidden")));
    check_bool(c, "hidden write fired (:566)", false, m.f[0].hidden);
    check_num(c, "z passthrough", as_num(jget(f0s, "z")), p.z);

    // --- strength tiers: speeds[0] vs speeds[2], same seed state.
    let sp_spear = find_special("natsuko", "spearthrow").proj.unwrap();
    let (m0, _h0) = replay(find(&vectors, "spawn.spear.strength0"));
    let (m2, _h2) = replay(find(&vectors, "spawn.spear.strength2"));
    let (mn, _hn) = replay(v);
    check_num("strength0", "vx", sp_spear.speed[0] / 60.0, m0.projectiles[0].vx);
    check_num("strength2", "vx", sp_spear.speed[2] / 60.0, m2.projectiles[0].vx);
    assert!(!num_eq(m0.projectiles[0].vx, m2.projectiles[0].vx), "tiers must produce distinct speeds");
    assert!(num_eq(m0.projectiles[0].y, m2.projectiles[0].y), "y must NOT depend on strength");

    // --- facing-left: x and vx flip sign, magnitudes mirror.
    let vf = find(&vectors, "spawn.spear.facing-left");
    let (mf, _hf) = replay(vf);
    let fs = jget(jget(vf, "setup"), "f0");
    let pfn = &mf.projectiles[0];
    check_num("facing-left", "x", as_num(jget(fs, "x")) + as_num(jget(fs, "facing")) * 0.6, pfn.x);
    check_num("facing-left", "vx", -mn.projectiles[0].vx, pfn.vx);
    assert!(pfn.vx < 0.0, "facing-left vx must be negative");

    // --- wave.ground-low: the ground branch ignores the PLANTED owner.y.
    let vw = find(&vectors, "spawn.wave.ground-low");
    let (mw, _hw) = replay(vw);
    let ws = jget(jget(vw, "setup"), "f0");
    let pw = &mw.projectiles[0];
    let spw = find_special("haruki", "bowater").proj.unwrap();
    check_num("wave", "y ground constant", 0.35, pw.y);
    check_num("wave", "seeded y planted", 1.7, as_num(jget(ws, "y")));
    check_bool("wave", "ground", true, pw.ground);
    check_bool("wave", "low", true, pw.low);
    check_num("wave", "vx", spw.speed[1] / 60.0, pw.vx);
    check_num("wave", "life", spw.life * 60.0, pw.life);
    assert!(spw.hits.is_none(), "bowater must carry no hits (pins the ?? 1 default)");
    check_num("wave", "hits default", 1.0, pw.hits);
    check_num("wave", "move.hits default", 1.0, pw.move_.hits);

    // --- coin.arc: the arc branch.
    let vc = find(&vectors, "spawn.coin.arc");
    let (mc, _hc) = replay(vc);
    let pc = &mc.projectiles[0];
    let spc = find_special("tamotsu", "bartercoin").proj.unwrap();
    check_num("coin", "vy arc constant", 5.5 / 60.0, pc.vy);
    check_bool("coin", "arc", true, pc.arc);
    check_num("coin", "vx s2", spc.speed[2] / 60.0, pc.vx);
    check_num("coin", "hits default", 1.0, pc.hits);

    // --- shuriken.count3: the fan + ONE sfx for the whole call.
    let vs3 = find(&vectors, "spawn.shuriken.count3");
    let (ms3, hs3) = replay(vs3);
    let sps = find_special("mitsue", "shuriken").proj.unwrap();
    let count = sps.count.unwrap();
    let spread = sps.spread.unwrap();
    assert!(num_eq(count, 3.0), "shuriken count must be 3");
    assert_eq!(ms3.projectiles.len(), 3, "shuriken fan size");
    let bs = jget(jget(vs3, "setup"), "f0");
    let base = as_num(jget(bs, "y")) + 1.2 * data::combat_scale("mitsue");
    for (i, p) in ms3.projectiles.iter().enumerate() {
        check_num("shuriken", "spread y", base + (i as f64 - (count - 1.0) / 2.0) * spread, p.y);
        check_num("shuriken", "x identical", ms3.projectiles[0].x, p.x);
    }
    assert_eq!(hs3.calls.len(), 1, "sfx must fire ONCE per spawn call (:567 outside the loop)");
    check_str("shuriken", "sfx name", "shurikenThrow", as_str(&as_arr(&hs3.calls[0])[1]));

    // --- tide.super-ground: scalar speed normalization + super flags.
    let vt = find(&vectors, "spawn.tide.super-ground");
    let (mt, _ht) = replay(vt);
    let pt = &mt.projectiles[0];
    let spt = find_special("katsuo", "tide").proj.unwrap();
    assert!(num_eq(spt.speed[0], 9.0) && num_eq(spt.speed[1], 9.0) && num_eq(spt.speed[2], 9.0), "scalar speed 9 must normalize to [9,9,9]");
    check_bool("tide", "super recorded", true, pt.super_move);
    check_num("tide", "vx from normalized tier", spt.speed[1] / 60.0, pt.vx);
    check_num("tide", "life", spt.life * 60.0, pt.life);
    check_num("tide", "dmg", spt.dmg, pt.dmg);
    check_num("tide", "size", spt.size, pt.size);
    check_bool("tide", "ground", true, pt.ground);
    check_num("tide", "hits from data", spt.hits.unwrap(), pt.hits);
    check_num("tide", "move.stop super", 12.0, pt.move_.stop);
    check_bool("tide", "move.knock super", true, pt.move_.knock);
    check_bool("tide", "move.super", true, pt.move_.super_move);

    // --- return-weapon.false: the seeded hidden SURVIVES.
    let (mr, _hr) = replay(find(&vectors, "spawn.return-weapon.false"));
    check_bool("return-weapon.false", "hidden stays seeded", true, mr.f[0].hidden);

    // --- two-calls: accumulation order + tiers + sfx twice + no rng.
    let v10 = find(&vectors, "spawn.two-calls");
    let (m10, h10) = replay(v10);
    assert_eq!(m10.projectiles.len(), 2, "two-call accumulation");
    check_num("two-calls", "vx[0] s1", sp_spear.speed[1] / 60.0, m10.projectiles[0].vx);
    check_num("two-calls", "vx[1] s2", sp_spear.speed[2] / 60.0, m10.projectiles[1].vx);
    assert!(num_eq(m10.projectiles[0].x, m10.projectiles[1].x), "same seed state -> same x");
    assert_eq!(h10.calls.len(), 2, "sfx per call");
    assert_eq!(as_num(jget(v10, "rngAfter")) as u64, as_num(jget(v10, "rngBefore")) as u64, "spawns draw no rng");

    // --- powder.effect: the effect rides the PROJECTILE, not the move.
    let (mp, _hp) = replay(find(&vectors, "spawn.powder.effect"));
    let pp = &mp.projectiles[0];
    let spp = find_special("mitsue", "metsubishi").proj.unwrap();
    let e = pp.effect.expect("projectile must carry the effect");
    let de = spp.effect.expect("data must carry the effect");
    assert!(num_eq_or_none(e.blind, de.blind), "blind copy");
    assert_eq!(e.poison, de.poison, "poison copy");
    assert_eq!(e.stun, de.stun, "stun copy");
    assert_eq!(e.text, de.text, "text copy");
    assert_eq!(e.pull, de.pull, "pull copy");
    assert!(e.blind.is_some(), "metsubishi blind pinned");
    assert!(pp.move_.effect.is_none(), "the move carries NO effect (:411 fallback)");
    check_num("powder", "color copy", spp.color as f64, pp.color as f64);
    check_num("powder", "life", spp.life * 60.0, pp.life);

    // --- start-round-clears: list cleared, hidden survives the reset,
    //     and the intro stream is the exact 5 calls after the spawn sfx.
    let v12 = find(&vectors, "spawn.start-round-clears");
    let (m12, h12) = replay(v12);
    assert!(m12.projectiles.is_empty(), "startRound must clear projectiles (:55)");
    check_bool("start-round-clears", "hidden survives reset", true, m12.f[0].hidden);
    assert_eq!(h12.calls.len(), 6, "spawn sfx + 5 intro calls");
    check_str("start-round-clears", "call0", "sfx", as_str(&as_arr(&h12.calls[0])[0]));
    check_str("start-round-clears", "call1", "victoryOff", as_str(&as_arr(&h12.calls[1])[0]));
    check_str("start-round-clears", "call2", "stamp", as_str(&as_arr(&h12.calls[2])[0]));
    check_str("start-round-clears", "call3", "sfx", as_str(&as_arr(&h12.calls[3])[0]));
    check_str("start-round-clears", "call4", "voice", as_str(&as_arr(&h12.calls[4])[0]));
    check_str("start-round-clears", "call5", "emit", as_str(&as_arr(&h12.calls[5])[0]));
    assert_eq!(as_num(jget(v12, "rngAfter")) as u64, as_num(jget(v12, "rngBefore")) as u64 + 1, "start-round draws exactly 1");

    // --- EVERY spawn-only vector: rng untouched.
    for v in &vectors {
        let has_sr = as_arr(jget(v, "ops")).iter().any(|op| as_str(jget(op, "op")) == "start-round");
        if !has_sr {
            assert_eq!(
                as_num(jget(v, "rngAfter")) as u64,
                as_num(jget(v, "rngBefore")) as u64,
                "{}: spawns must draw no rng",
                as_str(jget(v, "id"))
            );
        }
    }
}

fn num_eq_or_none(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => num_eq(x, y),
        _ => false,
    }
}

#[test]
fn all_vectors_consumed() {
    let vectors = load_vectors("projectile-vectors.jsonl");
    assert_eq!(vectors.len(), 12, "vector count");
    let mut ids: Vec<&str> = Vec::new();
    for v in &vectors {
        let id = as_str(jget(v, "id"));
        assert!(!ids.contains(&id), "duplicate id {id}");
        ids.push(id);
    }
    let expected = [
        "spawn.spear.normal",
        "spawn.spear.strength0",
        "spawn.spear.strength2",
        "spawn.spear.facing-left",
        "spawn.wave.ground-low",
        "spawn.coin.arc",
        "spawn.shuriken.count3",
        "spawn.tide.super-ground",
        "spawn.return-weapon.false",
        "spawn.two-calls",
        "spawn.powder.effect",
        "spawn.start-round-clears",
    ];
    for e in expected {
        assert!(ids.contains(&e), "missing vector {e}");
    }
    assert_eq!(ids.len(), expected.len(), "id count");
}
