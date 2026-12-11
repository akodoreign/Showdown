//! matchsim.rs — the Match (game.js `Match` class), ported unit by unit.
//!
//! U1-P6 establishes the skeleton: the sim state, the constructor, `startRound`
//! and `speakIntro`. The design rule carried over from Fighter (P3-P5): Match
//! holds **only simulation state** — every method takes its output sink as a
//! `hooks: &mut impl MatchHooks` parameter, so the crate stays free of
//! renderer/audio/HUD concerns and the parity probe can record every call.
//!
//! Parity-critical RNG sites in this slice (the shared `Match.rng` stream,
//! ADR-007):
//!   - `speakIntro` draws exactly once (game.js:46) — the intro gesture index.
//!   - `render()` draws twice per call while `shakeT > 0` (game.js:706) and
//!     bumps `drop.t` (game.js:672); those land with the step/render port (P6e).
//!
//! The CPU opponents (U2, js/ai.js) live in [`crate::ai`]; `Match.ai` holds
//! them, step() routes CPU sides to `AI::think` (:116), readHumans skips them
//! (:185) and the block branch reports to `noteBlock` (:367). dummyIntent
//! (b7) landed as U1-P6f. Landed since this note
//! was first written: drops (P9), koStep's winner/quote state (P10d), the
//! KO-flow state (ko_winner/ko_loser/punch/shake_enabled, P10a), grasp
//! (P8b2), the projectile list + spawn leaf (P9b), the hit resolution leaf
//! (P7 hit group), the projectile UPDATE/puff/cancel + pillar leaf (P9),
//! timeUp (P10c), the training record + trainInput/trainFrames + their
//! hit() wiring (P10e), and the step/input layer — CommandReader + the
//! readers field, readHumans, held(), resolveHits, the contact loop, the
//! SimHooks routing adapter and step()'s inline training blocks
//! (:81 call site, :110 clock guard, :119 regen/rage, :150-157 info
//! tracking) (P6e).

use crate::ai::AI;
use crate::data;
use crate::fighter::{
    overlap, Box2, Breath, Buff, BuffKind, Contact, Fighter, HitRole, Intent, Move, NoopHooks,
    SimHooks, State,
};
use crate::input::{CommandReader, InputSource, PressedButtons, RawPad, ReaderIntent};
use crate::jsmath;
use crate::model::{Effect, Proj, Special};
use crate::rng::Rng;
use crate::iuchiban::{self, Cast};
use crate::sound::{attack_material, attack_material_projectile, guard_sound, impact_sound, release_sound, weapon_material};

/// Round numerals for the round stamp (game.js:61). Beyond the seventh round
/// the stamp falls back to the arabic numeral (game.js:62 `?? this.round`).
const ROUND_NUMERALS: [&str; 7] = ["壱", "弐", "参", "肆", "伍", "陸", "漆"];

/// Match construction options (game.js:24 `this.opts = { rounds: 2, timer: 60,
/// difficulty: 2, ...opts }`). The JS merge applies defaults for anything the
/// caller omits; `MatchOpts::new` reproduces that so a partial spec behaves
/// exactly like the JS spread.
#[derive(Clone, Debug)]
pub struct MatchOpts {
    /// Fighter ids from the roster (js/roster.js); resolved via data::fighter_def.
    /// Held as String so a probe can build opts from parsed JSON ids (the JS
    /// `opts.p1/p2` are def objects; the id is the sim-relevant half).
    pub p1: String,
    pub p2: String,
    pub seed: u32,
    pub rounds: f64,
    pub timer: f64,
    pub difficulty: f64,
    /// `false` / `true` / `'rage'` in JS (game.js:37, :119). Modelled as an
    /// enum. P10e: drives the `train` record (Off → None, game.js:37) and
    /// the trainInput/trainFrames methods; step()'s inline training blocks
    /// (:110 clock guard, :119 regen + rage burn) land with P6e.
    pub training: Training,
    /// AI-controlled sides (game.js:31). Consumed by the AI port (P11/U2);
    /// held here so the constructor shape stays faithful.
    pub cpu1: bool,
    pub cpu2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Training {
    Off,
    Basic,
    Rage,
}

impl MatchOpts {
    /// Defaults mirror game.js:24 (`rounds: 2, timer: 60, difficulty: 2`).
    pub fn new(p1: impl Into<String>, p2: impl Into<String>, seed: u32) -> MatchOpts {
        MatchOpts {
            p1: p1.into(),
            p2: p2.into(),
            seed,
            rounds: 2.0,
            timer: 60.0,
            difficulty: 2.0,
            training: Training::Off,
            cpu1: false,
            cpu2: false,
        }
    }
}

/// The payload of a `this.events(kind, payload)` emission (game.js:41). Each
/// variant mirrors one object literal the JS game emits; [`EmitPayload::kind`]
/// is the event name. The enum is Sized, so `MatchHooks` stays object-safe.
/// Landed so far: roundStart, ko, super, matchEnd, clash, hit (both the
/// damage-branch and the armored call sites), block and throwBreak
/// (game.js:291, fired by update_grasp).
#[derive(Clone, Debug, PartialEq)]
pub enum EmitPayload {
    /// `emit('roundStart', { round })` (game.js:72).
    RoundStart { round: f64 },
    /// `emit('ko', { winner, loser, super })` (game.js:497). The JS key is
    /// `super`; the field is `is_super` (`super` is a Rust keyword).
    Ko { winner: String, loser: String, is_super: bool },
    /// `emit('super', { fighter, move })` (game.js:548) — the super activation
    /// banner event. The JS key is `move`; the field is `move_name`.
    Super { fighter: String, move_name: String },
    /// `emit('matchEnd', {...})` (game.js:536-537) — the match resolves. The JS
    /// keys p1Wins/p2Wins/p1Hp/p2Hp map to snake_case fields; `winner` is the
    /// winner's def.id or null (draw); `side` is the winner's side or 0.
    MatchEnd {
        winner: Option<String>,
        side: i32,
        p1_wins: f64,
        p2_wins: f64,
        p1_hp: f64,
        p2_hp: f64,
        rounds: f64,
    },
    /// `emit('clash', {})` (game.js:333) — both armed normal attacks met on the
    /// same frame; the empty object payload carries no fields.
    Clash,
    /// `emit('block', { attacker, defender })` (game.js:369) — a guarded hit.
    /// Both values are def.id strings; the JS key order is attacker then
    /// defender (jcmp is order-sensitive).
    Block { attacker: String, defender: String },
    /// `emit('hit', {...})` — a landed hit. The JS object literal differs per
    /// call site: armored (game.js:419) carries only `{attacker, defender,
    /// dmg}`; the normal damage branch (:438) adds `{move, super}`;
    /// counterStrike (:470) adds `{move, counter}`; tryGrab (:635) adds
    /// `{move}`. The optional fields are `None` when a site omits the key, so
    /// serialization reproduces each site's exact key set AND key order
    /// (attacker, defender, dmg, move, super, counter) — jcmp is order-sensitive.
    Hit {
        attacker: String,
        defender: String,
        dmg: f64,
        /// JS key `move` — the move/special id (renamed; `move` is fine in Rust
        /// but `move_name` keeps the EmitPayload field naming consistent).
        move_name: Option<String>,
        /// JS key `super` (`super` is a Rust keyword).
        is_super: Option<bool>,
        /// JS key `counter` — set only by counterStrike (:470).
        counter: Option<bool>,
    },
    /// `emit('throwBreak', { attacker, defender, side })` (game.js:291) — the
    /// defender broke a live grasp ('A' inside the window, or the input-loop
    /// latch). `side` is the DEFENDER's side; the JS key order is attacker,
    /// defender, side (jcmp is order-sensitive).
    ThrowBreak { attacker: String, defender: String, side: i32 },
}

impl EmitPayload {
    /// The first argument of `this.events(kind, payload)`.
    pub fn kind(&self) -> &'static str {
        match self {
            EmitPayload::RoundStart { .. } => "roundStart",
            EmitPayload::Ko { .. } => "ko",
            EmitPayload::Super { .. } => "super",
            EmitPayload::MatchEnd { .. } => "matchEnd",
            EmitPayload::Clash => "clash",
            EmitPayload::Block { .. } => "block",
            EmitPayload::Hit { .. } => "hit",
            EmitPayload::ThrowBreak { .. } => "throwBreak",
        }
    }
}

/// Match-level output sinks (game.js `this.audio` / `this.hud` / `this.events`,
/// reached through the ctx that `Object.assign(this, ctx)` installs at :25).
/// Fighter-level effects travel through `fighter::SimHooks` instead — this
/// trait is only what Match itself emits around the sim.
///
/// Object-safe by construction (scalar/`&str` args only), so a probe can hold
/// `Box<dyn MatchHooks>` if it ever needs to.
pub trait MatchHooks {
    /// `audio.voice(id, line, side, chance, index)` (game.js:48). Returns the
    /// line length in seconds; `None` is JS `undefined`, which `speakIntro`
    /// coalesces to 0 (`?? 0`). The headless harness stubs this to undefined,
    /// pinning replyFrame=16 / fightFrame=100 for the recorded baselines.
    /// `index` is an Option because audio.js:139's parameter is optional —
    /// ko's three-argument `voice(id, 'ko', side)` (game.js:496) leaves it
    /// undefined (`None`); `chance` carries audio.js's default of 1, passed
    /// explicitly by every call site.
    fn voice(&mut self, id: &str, line: &str, side: i32, chance: f64, index: Option<f64>) -> Option<f64>;
    /// `audio.sfx(name)` (game.js:64 'taiko', :104 'fight', :495 'ko').
    fn sfx(&mut self, name: &str);
    /// `hud.stamp(big, small)` (game.js:62) — the round hanko.
    fn stamp(&mut self, big: &str, small: &str);
    /// `hud.victoryOff?.()` (game.js:59) — optional chain; always called here.
    fn victory_off(&mut self);
    /// `this.events(kind, payload)` (game.js:41) — the payload variant carries
    /// both the event name and the object literal (see [`EmitPayload`]).
    fn emit(&mut self, payload: EmitPayload);
    /// `hud.popup(side, text, color)` (game.js:649 `popup()` → `hud.popup`). The
    /// floating combat text — a shout floats its 'ROAR'/'SHAKEN' over the victim.
    /// `color` is the 0xRRGGBB tint the caller coalesced (absent source → white).
    fn popup(&mut self, side: i32, text: &str, color: u32);
    /// `hud.comboEnd?.(side)` (game.js:132) — the combo-break cue. Optional
    /// chain in JS; record-sim's hud stub defines it as a no-op
    /// (record-sim.mjs:125), so the app-case baselines never observe it.
    /// Default no-op: the leaf gates never call step() (:132 lives in step),
    /// so they cannot fire it — the P6e step gate overrides to record.
    fn combo_end(&mut self, _side: i32) {}
    /// `hud.announce(text, kind)` (game.js:494 '一本！ Ippon!' / '一閃 ISSEN',
    /// :503 'Time!') — the round-ending banner.
    fn announce(&mut self, text: &str, kind: &str);
    /// `hud.flash(amount)` (game.js:495 — 0.9 on the KO) — the screen flash.
    fn flash(&mut self, amount: f64);
    /// `audio.duck?.(level, sec)` (game.js:495 — 0.25/2.4 on the KO) — dips the
    /// music under the KO call. Optional chain in JS; the port's sink always
    /// exists, so this is always called (same treatment as `victory_off`).
    fn duck(&mut self, level: f64, sec: f64);
    /// `hud.cutIn(f.def, sp.name)` (game.js:545) — the super activation cut-in.
    /// The def object's sim-relevant half is its id; the HUD stub records that.
    fn cut_in(&mut self, fighter_id: &str, move_name: &str);
    /// `hud.victory?.(winner.def, this.quote, perfect)` (game.js:524) — the
    /// match-win victory screen. `quote` is `None` when the winner has no line
    /// (defensive; every roster fighter carries three). Optional chain in JS;
    /// the port's sink always exists.
    fn victory(&mut self, fighter_id: &str, quote: Option<&str>, perfect: bool);
    /// `hud.wipe?.()` (game.js:528) — the screen wipe on a no-decision KO.
    /// Optional chain in JS; the port's sink always exists.
    fn wipe(&mut self);
}

/// A dropped-weapon record (game.js:478 `const d = { mesh, x, z: def.z, f: def,
/// t: 0, x0: def.x }`). `mesh` (game.js:476-477 `view.dropped?.() ??
/// fx.dropWeapon(...)`) and `x0` (read only by the render drop-arc at :674) are
/// render-only — deliberately absent. `t` advances ONLY in render()
/// (:672 `d.t = Math.min(1, d.t + 1/30)`, which the record harness never
/// calls), so it stays 0.0 in the sim; the field exists for the frozen frame
/// schema (record-sim.mjs:169 records `{x, z, t, f: d.f.side}`).
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    /// Monotonic record id. JS has no id — it uses object identity
    /// (`def.weaponDrop = d`, `drops.filter(x => x !== d)`); the id is the
    /// faithful stand-in (Fighter.weapon_drop is `Option<u64>` per
    /// fighter.rs:491-492) and never enters the recorded schema
    /// (`weaponDrop: !!f.weaponDrop`), so its scheme is free.
    pub id: u64,
    pub x: f64,
    pub z: f64,
    pub t: f64,
    /// Index into `Match.f` of the disarmed fighter (JS `d.f`; the recorder
    /// dumps `d.f.side`).
    pub owner: usize,
}

/// An active throw grasp (game.js:268 `this.grasp = {att, def}`). JS holds the
/// two fighter objects; the port holds indices into `Match::f` — record-sim
/// converts to sides at record time (record-sim.mjs:170). JS leaves the field
/// `undefined` until the first catchGrasp (the constructor never sets it);
/// `Option::None` mirrors that. Cleared by startRound (:52), breakGrasp (:321)
/// and the release path (:299 — [`Match::update_grasp`], P8).
///
/// `press`/`break_press` are the input-loop latches (game.js:83-88): while a
/// grasp is live, the attacker's 'C' intent is stored as `press` and the
/// defender's 'A' sets `break_press` — updateGrasp reads them at :288/:294.
/// catchGrasp (:268) creates the record WITHOUT them (JS leaves the fields
/// `undefined`; the falsy defaults mirror that) and the step() wiring that
/// sets them lands with P6e. Neither is recorded — the schema dumps the
/// {att, def} sides only (record-sim.mjs:170).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grasp {
    pub att: usize,
    pub def: usize,
    /// The attacker's latched 'C' intent (game.js:85) — only `.x` is read
    /// (:300, the release direction). None mirrors JS `undefined`.
    pub press: Option<Intent>,
    /// The defender's 'A' latch (game.js:86) — false mirrors `undefined`.
    pub break_press: bool,
}

/// A live projectile (game.js:555-560 `const p = {...}`, spawned by
/// [`Match::spawn_projectile`]). Render-only fields are deliberately absent:
///   - `mesh` (:561 `sprites[..].projectile?.() ?? fx.projectileMesh` +
///     :562 `fx.dressProjectile` + :563 `scale.x = -1`) — pure view state;
///   - `sourceMove: owner.move` (:556) — its ONLY reader is hit's
///     `spr.wearDamage?.(undefined, proj?.sourceMove ?? m)` (game.js:404),
///     render-only garment damage (dropped across the P7 group);
///   - `returnWeapon` (:558) — its only readers are weapon-mesh visibility
///     checks (live-fighter.js:1058, anim/natsuko-yari.js:256), render-only;
///     the sim-side effect (`owner.hidden = false`, :566) is applied at
///     spawn, so the field itself never needs to exist.
/// `dead` has no counterpart in the spawn literal — it is set by
/// updateProjectiles' cancel/hit-exhaustion paths (game.js:581, :583,
/// :588-590; landed with P9); the recorded schema never contains it.
#[derive(Clone, Debug)]
pub struct Projectile {
    /// Index into `Match.f` of the thrower (JS `owner`; record-sim dumps
    /// `owner.side` — record-sim.mjs:151).
    pub owner: usize,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    /// P.kind (game.js:557) — also the synthesized move's name and the
    /// release-sound key (audio.js:5-10).
    pub kind: &'static str,
    pub dmg: f64,
    /// Resolved `P.hits ?? 1` (game.js:557).
    pub hits: f64,
    pub hit_count: f64,
    pub cd: f64,
    /// `(P.life ?? 1.5) * 60` frames (game.js:557). The generator guarantees
    /// `life`/`size` on every roster proj (data.rs P1/P2 parity), so the
    /// `??` defaults never fire.
    pub life: f64,
    pub size: f64,
    pub ground: bool,
    pub low: bool,
    pub arc: bool,
    /// P.effect — hit reads `m.effect || proj?.effect` (game.js:411) and the
    /// synthesized move carries NO effect, so the projectile is the carrier
    /// for poison/blind/stun on this path.
    pub effect: Option<Effect>,
    pub color: u32,
    /// JS `super: isSuper` (game.js:558; Rust keyword clash).
    pub super_move: bool,
    /// Set by updateProjectiles (super-cancel / hit exhaustion); false at
    /// spawn. Not in the recorded schema.
    pub dead: bool,
    /// The synthesized hit move (game.js:559). See [`Match::spawn_projectile`]
    /// for the field-by-field classification.
    pub move_: Move,
}

/// [`Match::hit`]'s `proj` argument — JS passes the live object, which is
/// either a member of `Match.projectiles` (game.js:580 `this.hit(p.owner,
/// target, p.move, p)`) or the pillar's anonymous literal `{ x: p.x, y: 1,
/// vx: 0 }` (game.js:609). `y` is never read by hit. The kind-less Bare form
/// falls through every list in audio.js:23-26, so its material is 'element'
/// (audio.js:27); :349's razor evasion marks `proj.dead = true` — a no-op on
/// the discarded literal — while still popping up and returning.
#[derive(Clone, Copy, Debug)]
pub enum ProjArg {
    /// Index into `Match.projectiles`.
    List(usize),
    /// The pillar's bare literal — x/vx feed the :351 direction read
    /// (`def.x - (proj.x - proj.vx)`).
    Bare { x: f64, vx: f64 },
}

/// A live taint pillar (game.js:601 — spawned by [`Match::spawn_pillar`],
/// fired by [`Match::update_pillars`]). `owner` is the index into `Match.f`
/// of the caster (JS stores the fighter object and re-resolves the target by
/// side at fire time); `x`/`z` are the TARGET's position frozen at spawn;
/// `t` counts down from the special's `delay` and fires at exactly 0 (then
/// the `t > 0` filter removes it); `sp` is the pillar special — the roster's
/// only `type: 'pillar'` is taint (katsuo, roster.js:320-321).
#[derive(Clone, Debug)]
pub struct Pillar {
    pub owner: usize,
    pub x: f64,
    pub z: f64,
    pub t: f64,
    pub sp: &'static Special,
}

// --- P10e: the training dojo (game.js:37 record, :161-180 methods) ---

/// One input-history entry (game.js:167 `{ tok, f }` — the token and the
/// frames it has been held).
#[derive(Clone, Debug)]
pub struct HistEntry {
    pub tok: String,
    pub f: f64,
}

/// The frame-advantage value (game.js:174): the STRING 'KD' or a number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Adv {
    /// `def.state === 'knockdown'` — the string 'KD'.
    KD,
    /// `(def.stun ?? 0) - left`.
    Num(f64),
}

/// The frame-data panel record (game.js:154). step()'s info tracking BUILDS
/// it (P6e); trainFrames (:171-180) reads/updates onBlock/onHit/dmg; the
/// P10e gate seeds it directly. `name` is always a static roster/move name
/// (`m.def?.name ?? m.name`).
#[derive(Clone, Debug)]
pub struct TrainInfo {
    pub name: &'static str,
    /// `m.startup + 1` (:154).
    pub startup: f64,
    pub active: f64,
    pub recovery: f64,
    pub on_block: Option<Adv>,
    pub on_hit: Option<Adv>,
    /// `Math.round(dmg)` (:178) — the ROUNDED display value; the RAW dmg
    /// accumulates in [`TrainState::combo_dmg`].
    pub dmg: f64,
}

/// The train record (game.js:37). `lastMove` is NOT a field: an object
/// identity reference read only by step()'s info tracking (:152) — it lands
/// with P6e (mirrored with a per-fighter construction counter). dummy /
/// dummy_t / boxes are the dummyIntent inputs (game.js:196+, b7) — held at
/// constructor defaults and snapshotted to pin the record shape.
#[derive(Clone, Debug)]
pub struct TrainState {
    /// Newest first, capped at 16 (:167).
    pub hist: Vec<HistEntry>,
    /// Null until step()'s info tracking builds it (:154; P6e).
    pub info: Option<TrainInfo>,
    /// The last pushed token (`''` initially — :37/:166-167).
    pub last: String,
    /// Train-panel combo hit count (:177-178).
    pub combo: f64,
    /// Combo damage — accumulates the RAW dmg (:178).
    pub combo_dmg: f64,
    /// Frames since the record was created (:162 — the ++ runs BEFORE the
    /// null-intent guard, so it ticks even without an intent).
    pub t: f64,
    /// The dummy behaviour — 'none' unless a dummy vector sets it (the
    /// ctor/record-sim default); dummy_intent reads it (b7).
    pub dummy: &'static str,
    pub dummy_t: f64,
    pub boxes: bool,
    /// JS leaves this UNINITIALIZED in the constructor (:37 — undefined ≡
    /// falsy): read at :177, written at :156 (P6e) and :178.
    pub combo_ended: bool,
    /// `lastMove` (:37 — null until step()'s info tracking first builds
    /// info at :152-153). JS compares move OBJECT identity; the port compares
    /// [`Fighter::move_serial`](crate::fighter::Fighter::move_serial) — a
    /// fresh counter value per activation, so two activations of the same
    /// move are distinct, exactly like the JS literals. None ≡ null.
    pub last_move_serial: Option<u64>,
}

impl TrainState {
    /// The :37 constructor literal.
    fn new() -> TrainState {
        TrainState {
            hist: Vec::new(),
            info: None,
            last: String::new(),
            combo: 0.0,
            combo_dmg: 0.0,
            t: 0.0,
            dummy: "none",
            dummy_t: 0.0,
            boxes: false,
            combo_ended: false,
            // :37 `lastMove: null`
            last_move_serial: None,
        }
    }
}

/// The intent slice trainInput reads (game.js:165). The reader's full intent
/// (input.js:197) carries more fields; step() projects (P6e). Absent keys
/// are JS undefined: dir → `?? 5`, taunt/evade/depth → falsy, btn → falsy.
#[derive(Clone, Copy, Debug)]
pub struct TrainIntent {
    /// Numpad 1-9 (input.js:195 `5 + x + y*3`); None ≡ undefined → 5.
    pub dir: Option<f64>,
    pub taunt: bool,
    pub btn: Option<&'static str>,
    pub evade: bool,
    /// Depth sign: > 0 ' near', < 0 ' far', 0/-0 falsy → no suffix.
    pub depth: f64,
}

/// game.js:164's ARROW map. The reader only produces dir ∈ 1..=9
/// (input.js:195); any other key is JS `undefined`, which string-concats as
/// "undefined" — unreachable from a faithful step().
fn arrow_token(dir: f64) -> &'static str {
    match dir {
        1.0 => "↙",
        2.0 => "↓",
        3.0 => "↘",
        4.0 => "←",
        5.0 => "●",
        6.0 => "→",
        7.0 => "↖",
        8.0 => "↑",
        9.0 => "↗",
        _ => "undefined",
    }
}

/// The Match simulation state. Renderer/ctx fields (scene, camera, fx, sprites,
/// arena) are deliberately absent — they are output concerns, not sim state.
#[derive(Debug)]
pub struct Match {
    /// Seeded stream shared with both AI instances (game.js:26, ADR-007).
    pub rng: Rng,
    /// Seconds elapsed (game.js:27, += 1/60 each step).
    pub time: f64,
    /// Side 1 then side 2 (game.js:28).
    pub f: [Fighter; 2],

    // round / flow state (game.js:33-35, :58-66)
    pub round: f64,
    pub hitstop: f64,
    pub freeze: f64,
    pub slow: f64,
    pub shake_t: f64,
    pub shake_mag: f64,
    /// Mirror of `settings.shake` (js/settings.js DEFAULTS `{ shake: true,
    /// flash: true }`), gating `shake()` (game.js:652). JS reads the module
    /// global live inside shake(); the port has no globals, and the record
    /// harness pins this true (record-sim.mjs:112 — "pin stream-affecting
    /// presentation settings").
    pub shake_enabled: bool,
    /// 'intro' | 'fight' | 'ko' (game.js:58, :106).
    pub phase: &'static str,
    /// Phase frame counter (game.js:58).
    pub pf: f64,
    /// Round clock in seconds (game.js:58).
    pub clock: f64,
    pub first_blood: bool,
    /// Per-side combo hit counts (game.js:63).
    pub combo: [f64; 2],
    /// Intro pacing (game.js:65-66, :69-70).
    pub fight_frame: f64,
    pub reply_frame: f64,
    pub over: bool,
    /// KO flow (game.js:491): winner/loser indices into `self.f`. JS stores the
    /// fighter objects; `None` is JS `undefined`/`null` (timeUp's draw sets
    /// null — P10c; koStep reads them, P10d).
    pub ko_winner: Option<usize>,
    pub ko_loser: Option<usize>,
    /// Round-scoped super-finish discriminator — native-only retention with no
    /// JS field behind it. `ko()` writes the lethal move's `super_move` here
    /// (JS keeps that cause event-only: the game.js:494 branch between 一閃
    /// ISSEN and 一本！Ippon! never lands on the object), `start_round()`
    /// clears it and `time_up()` forces it false. It never enters the recorded
    /// frame schema, so every parity gate still compares exactly what JS
    /// produced — while a snapshot-only renderer can tell a super finish from
    /// an ordinary lethal KO without an event tap.
    pub super_finish: bool,
    /// Match-end winner index (game.js:534 `this.winner = w || null`). JS leaves
    /// it `undefined` until the match resolves; `None` mirrors that.
    pub winner: Option<usize>,
    /// Win quote shown at match end (game.js:522 `this.quote = quotes[index]`).
    /// `None` is JS `undefined` (set only when the winner speaks at pf 140).
    pub quote: Option<String>,
    /// Camera punch-in (game.js:492 ko 1.4; :330 clash 0.6; :387 hit; decayed
    /// by render at :707-708). JS leaves this `undefined` until the first
    /// write and render coalesces `?? 0` — 0.0 is the effective default.
    pub punch: f64,

    // camera state (game.js:34; the render-side lens/aim land with P6e/P12)
    pub cam_x: f64,
    pub cam_z: f64,
    pub cam_depth: f64,

    // --- P9: dropped weapons (game.js:32, :473-485) ---
    /// Dropped-weapon records (game.js:32 `this.drops = []`); startRound
    /// clears the list (:55). See [`Drop`] for the field classification.
    pub drops: Vec<Drop>,
    /// Monotonic drop-record id — not a JS field (JS uses object identity);
    /// the id never enters the recorded schema (`weaponDrop: !!f.weaponDrop`),
    /// so the scheme is free. Private: pure bookkeeping for [`Match::disarm`].
    next_drop_id: u64,

    // --- P8b2: the throw/grasp machine (game.js:264-322) ---
    /// The active grasp (game.js:268). `None` is JS `undefined` before the
    /// first catchGrasp; startRound clears it (:52). See [`Grasp`].
    pub grasp: Option<Grasp>,

    // --- P9: projectiles + pillars (game.js:32, :550-613) ---
    /// Live projectiles (game.js:32 `this.projectiles = []`); startRound
    /// clears the list (:55). See [`Projectile`] for the field classification.
    pub projectiles: Vec<Projectile>,

    /// Live pillars (game.js:32 `this.pillars = []`); startRound clears the
    /// list (:55). See [`Pillar`].
    pub pillars: Vec<Pillar>,

    // --- P10e: the training dojo (game.js:37) ---
    /// The training record; `None` is JS `null` (opts.training falsy —
    /// game.js:37). See [`TrainState`].
    pub train: Option<TrainState>,

    // --- P6e: the input readers (game.js:30) ---
    /// One [`CommandReader`] per side (game.js:30 — constructed in the ctor
    /// next to the fighters). Grasp break REPLACES the reader rather than
    /// resetting it (game.js:315 `new CommandReader()`); [`Match::break_grasp`]
    /// mirrors the identity swap with a fresh [`CommandReader::new`].
    pub readers: [CommandReader; 2],

    // --- U2: the CPU opponents (game.js:31) ---
    /// One optional [`AI`] per side (game.js:31 `this.ai = [opts.cpu?.[1] ?
    /// new AI(this, 0, ...) : null, ...]`). Both share `self.rng` (ADR-007).
    pub ai: [Option<AI>; 2],

    pub opts: MatchOpts,
}

impl Match {
    /// `new Match(opts, ctx)` (game.js:23-39). `ctx`'s output surface is the
    /// `hooks` parameter; the sprite/AI construction lines (:29, :31) are
    /// render/AI concerns that land with their own units — the reader
    /// construction (:30) lands with P6e.
    pub fn new(hooks: &mut impl MatchHooks, opts: MatchOpts) -> Match {
        // :26 the shared stream; :31 the AI ctors each draw once (`style`)
        // BEFORE startRound (:38) — side 1's AI first.
        let mut rng = Rng::new(opts.seed);
        let ai = [
            if opts.cpu1 { Some(AI::new(0, opts.difficulty, &mut rng)) } else { None },
            if opts.cpu2 { Some(AI::new(1, opts.difficulty, &mut rng)) } else { None },
        ];
        let mut m = Match {
            rng,
            time: 0.0,
            f: [
                Fighter::new(data::fighter_def(&opts.p1), 1),
                Fighter::new(data::fighter_def(&opts.p2), 2),
            ],
            round: 1.0,
            hitstop: 0.0,
            freeze: 0.0,
            slow: 0.0,
            shake_t: 0.0,
            shake_mag: 0.0,
            shake_enabled: true,
            phase: "intro",
            pf: 0.0,
            clock: opts.timer,
            first_blood: false,
            combo: [0.0, 0.0],
            fight_frame: 100.0,
            reply_frame: 0.0,
            over: false,
            ko_winner: None,
            ko_loser: None,
            // Native-only retention; round-scoped (see the field docs).
            super_finish: false,
            winner: None,
            quote: None,
            punch: 0.0,
            cam_x: 0.0,
            cam_z: 12.6,
            cam_depth: 0.0,
            drops: Vec::new(),
            next_drop_id: 0,
            grasp: None,
            projectiles: Vec::new(),
            pillars: Vec::new(),
            // :37 `this.train = this.opts.training ? { ... } : null;`
            train: if opts.training == Training::Off {
                None
            } else {
                Some(TrainState::new())
            },
            // :30 `this.readers = [new CommandReader(), new CommandReader()];`
            readers: [CommandReader::new(), CommandReader::new()],
            ai,
            opts,
        };
        m.start_round(hooks);
        m
    }

    /// `startRound()` (game.js:51-73).
    ///
    /// The mesh teardown (:53-54) is render-only and omitted. The grasp field
    /// (:52), the projectiles list, the pillar list and the drops list (:55)
    /// ARE cleared (P8b2/P9b/P9/P9).
    pub fn start_round(&mut self, hooks: &mut impl MatchHooks) {
        // this.grasp = null;  (game.js:52 — first statement of startRound)
        self.grasp = None;
        // this.projectiles = []; this.pillars = []; this.drops = [];
        // (game.js:55 — the line's order: projectiles, pillars, drops)
        self.projectiles.clear();
        self.pillars.clear();
        // (:54 scene.remove loops are render-only)
        self.drops.clear();
        // Native-only (no JS counterpart): the finish discriminator is
        // round-scoped — a fresh round never inherits the previous KO's cause.
        self.super_finish = false;
        self.f[0].reset(-2.2);
        self.f[1].reset(2.2);
        // emoteCue is a render cue (game.js:57) — not modelled (P12).
        self.phase = "intro";
        self.pf = 0.0;
        self.clock = self.opts.timer;
        hooks.victory_off();
        let final_round = self.f.iter().all(|f| f.wins == self.opts.rounds - 1.0) && self.opts.rounds > 1.0;
        let round_num = format!("{}", self.round as i64);
        let big = if final_round {
            "決"
        } else {
            ROUND_NUMERALS
                .get((self.round as usize).saturating_sub(1))
                .copied()
                .unwrap_or(round_num.as_str())
        };
        let small_owned = format!("Round {}", self.round as i64);
        let small = if final_round { "Final Round" } else { small_owned.as_str() };
        hooks.stamp(big, small);
        self.first_blood = false;
        self.combo = [0.0, 0.0];
        hooks.sfx("taiko");
        self.fight_frame = 100.0;
        self.reply_frame = 0.0;
        if self.round == 1.0 {
            let seconds = self.speak_intro(hooks, 0);
            self.reply_frame = 16.0_f64.max((seconds * 60.0).ceil() + 9.0);
            self.fight_frame = 100.0_f64.max(self.reply_frame + 35.0);
        }
        hooks.emit(EmitPayload::RoundStart { round: self.round });
    }

    /// `speakIntro(f)` (game.js:45-49). Draws ONE value from the shared stream
    /// (the intro gesture index) and returns the voice line length in seconds
    /// (`?? 0`). `f.emoteCue` is a render cue and is not modelled.
    fn speak_intro(&mut self, hooks: &mut impl MatchHooks, idx: usize) -> f64 {
        let (id, side, mult) = {
            let f = &self.f[idx];
            (f.def.id, f.side, if f.def.id == "yasurugi" { 1.0 } else { 2.0 })
        };
        let index = (self.rng.next() * mult).floor();
        hooks.voice(id, "intro", side, 1.0, Some(index)).unwrap_or(0.0)
    }

    // ---------------------------------------------------- P7a primitives
    // faceEachOther / pushApart / damageOf (game.js:215-262, 450-452). Pure
    // simulation math — no MatchHooks traffic — so the fight core's geometry
    // and damage primitives are proven before hit() leans on them (P7c).

    /// `faceEachOther()` (game.js:215-220). A grounded, actionable fighter —
    /// `free` (idle/walk/crouch) or still holding the intro pose — turns toward
    /// the other side. Mirrors the JS two-pass loop: each pass reads the OTHER
    /// fighter's x and writes only `facing`, so both passes see pre-call x
    /// (x is never touched here).
    pub fn face_each_other(&mut self) {
        for idx in [0usize, 1usize] {
            let (turn, x, ox) = {
                let f = &self.f[idx];
                let o = &self.f[1 - idx];
                ((f.free() || f.state == State::Intro) && f.grounded(), f.x, o.x)
            };
            if turn {
                self.f[idx].facing = if ox >= x { 1.0 } else { -1.0 };
            }
        }
    }

    /// `pushApart()` (game.js:221-238). Resolves body overlap and keeps both
    /// fighters on stage. `this.grasp` is null until P8, so the grab guard never
    /// fires in this slice. A through-move's active window or a down/ko state
    /// blocks the push; otherwise overlapping bodies separate symmetrically
    /// (clamped to the stage) and a wider-than-8.4 span is re-centred.
    pub fn push_apart(&mut self) {
        if is_through(&self.f[0]) || is_through(&self.f[1]) {
            return;
        }
        if matches!(self.f[0].state, State::Down | State::Ko)
            || matches!(self.f[1].state, State::Down | State::Ko)
        {
            return;
        }
        let dx = self.f[1].x - self.f[0].x;
        let dz = self.f[1].z - self.f[0].z;
        // .55 ** 2 in JS is the same correctly-rounded product as 0.55 * 0.55.
        let min = (0.55 * 0.55 - dz * dz).max(0.0).sqrt();
        if dx.abs() < min && (self.f[0].y - self.f[1].y).abs() < 1.3 {
            let push = (min - dx.abs()) / 2.0 * (if dx >= 0.0 { 1.0 } else { -1.0 });
            self.f[0].x -= push;
            self.f[1].x += push;
            for f in self.f.iter_mut() {
                f.x = (-data::STAGE_HALF).max(data::STAGE_HALF.min(f.x));
            }
        }
        // keep both on screen
        let span = 8.4;
        if self.f[1].x - self.f[0].x > span {
            let c = (self.f[0].x + self.f[1].x) / 2.0;
            self.f[0].x = c - span / 2.0;
            self.f[1].x = c + span / 2.0;
        }
        if self.f[0].x - self.f[1].x > span {
            let c = (self.f[0].x + self.f[1].x) / 2.0;
            self.f[1].x = c - span / 2.0;
            self.f[0].x = c + span / 2.0;
        }
    }

    /// `damageOf(att, def, m)` (game.js:450-452): per-hit damage scaled by the
    /// attacker's damage multiplier over the defender's defense. The `|| 0` /
    /// `|| 1` mirror JS falsy-coalescing (0, -0 and NaN take the fallback);
    /// multiplication order is left-to-right exactly as written.
    pub fn damage_of(&self, att: &Fighter, def: &Fighter, m: &Move) -> f64 {
        let dmg = if m.dmg != 0.0 && !m.dmg.is_nan() { m.dmg } else { 0.0 };
        let hits = if m.hits != 0.0 && !m.hits.is_nan() { m.hits } else { 1.0 };
        dmg / hits * att.dmg_mul() / def.def.stats.defense
    }

    // ------------------------------------------------------------- P8: shout
    // shout(f, sp) (game.js:637-647). A Shout special is an area "voice attack":
    // a ring of effect that damages, debuffs, pushes and stuns the opponent when
    // they stand inside `sp.range`, then floats `sp.text` over them. Two fidelity
    // notes:
    //   - the `fx.ring` particle (game.js:640) is render-only; the sim port emits
    //     no particles, so the parity gate compares sim state + the popup call.
    //   - unlike its grasp sibling tryGrab (which can `ko` the victim), shout
    //     floors hp at 1 (`Math.max(1, …)`) — a shout never kills, so this slice
    //     carries no ko()/hit() coupling.
    // Every optional field gates on JS truthiness (0 / -0 / NaN / "" / absent all
    // skip their branch), mirrored with the same `!= 0.0 && !is_nan()` idiom
    // `damage_of` uses.

    /// `shout(f, sp)` (game.js:637-647). `att_idx` is the attacker's index in
    /// `self.f`; the victim is the other fighter (`o_idx = 1 - att_idx`). The
    /// attacker is strictly read-only — every mutation lands on the victim.
    pub fn shout(&mut self, att_idx: usize, sp: &Special, hooks: &mut impl MatchHooks) {
        if self.phase == "ko" {
            return;
        }
        let o_idx = 1 - att_idx;
        // Read the attacker's contributions first so the victim's mutable borrow
        // below is the only live borrow of `self.f`.
        let (ax, az, afacing, apower) = {
            let f = &self.f[att_idx];
            (f.x, f.z, f.facing, f.dmg_mul())
        };
        // Guard: out of range, invulnerable, or already down — nothing lands.
        let range = sp.range.unwrap_or(2.5);
        {
            let o = &self.f[o_idx];
            if jsmath::js_hypot(o.x - ax, o.z - az) > range || o.invuln() > 0.0 || o.state == State::Ko {
                return;
            }
        }
        let o = &mut self.f[o_idx];
        // if (sp.dmg) { d = sp.dmg * f.dmgMul() / o.def.stats.defense; o.hp = max(1, o.hp - d); o.flash = 4; }
        if let Some(dmg) = sp.dmg {
            if dmg != 0.0 && !dmg.is_nan() {
                let d = dmg * apower / o.def.stats.defense;
                o.hp = 1.0_f64.max(o.hp - d);
                o.flash = 4.0;
            }
        }
        // if (sp.debuff?.atkdown) o.buffs.atkdown = { t: sp.debuff.atkdown, mag: 0.7 };
        if let Some(db) = sp.debuff {
            if let Some(atkdown) = db.atkdown {
                if atkdown != 0.0 && !atkdown.is_nan() {
                    o.set_buff(BuffKind::Atkdown, Buff { t: atkdown, mag: 0.7 });
                }
            }
        }
        // if (sp.push) o.vx = f.facing * sp.push / 60;
        if let Some(push) = sp.push {
            if push != 0.0 && !push.is_nan() {
                o.vx = afacing * push / 60.0;
            }
        }
        // if (sp.stun && o.grounded && (o.state === 'taunt' || !o.buff('armor'))) { o.move = null; o.state = 'stunned'; o.stun = sp.stun; o.sf = 0; }
        if let Some(stun) = sp.stun {
            if stun != 0.0
                && !stun.is_nan()
                && o.grounded()
                && (o.state == State::Taunt || o.buff(BuffKind::Armor).is_none())
            {
                o.move_ = None;
                o.state = State::Stunned;
                o.stun = stun;
                o.sf = 0.0;
            }
        }
        // if (sp.text) this.popup(o, sp.text, sp.color); — popup() defaults color to white.
        if let Some(text) = sp.text {
            if !text.is_empty() {
                let color = sp.color.unwrap_or(0xffffff);
                hooks.popup(o.side, text, color);
            }
        }
    }

    // -------------------------------------------------------------- P10a: ko
    // ko(att, def, m) (game.js:487-498) + shake(n) (game.js:652). The
    // round-ending blow: the loser goes down, the match enters the 'ko' phase,
    // and the KO presentation fires in source order. Fidelity notes:
    //   - finishRoundClothes() (:488 → :509-511, sprite.wearDamage on round 2)
    //     and fx.impact (:493) are render-only; the sim port emits neither
    //     (deliberate drops, same as shout's fx.ring).
    //   - `m` is read only for `launch`/`super`. tryGrab's synthetic
    //     `{ name: sp.id }` (game.js:632) is observationally `None` here — ko
    //     never reads name, and both forms lack launch/super.
    //   - shakeT/shakeMag ARE in the frozen frame schema (record-sim.mjs:164),
    //     so shake() is sim-observable state, not pure presentation.

    /// `shake(n)` (game.js:652). The camera kick, gated by the user's shake
    /// setting (`Match::shake_enabled`; settings.js defaults true and the
    /// record harness pins it true). Both amplitudes take the max with the
    /// current value, so repeated kicks never stack.
    pub fn shake(&mut self, n: f64) {
        Self::shake_fields(self.shake_enabled, &mut self.shake_t, &mut self.shake_mag, n);
    }

    /// game.js:652-656 — the max-based camera-shake kick. Split out so the
    /// P6e [`SimMatchHooks`] adapter (which cannot reach `&mut Match` while a
    /// fighter is mutably borrowed by `update`) routes through the SAME code.
    fn shake_fields(enabled: bool, shake_t: &mut f64, shake_mag: &mut f64, n: f64) {
        if !enabled {
            return;
        }
        *shake_t = (*shake_t).max(n);
        *shake_mag = (*shake_mag).max(n * 0.012);
    }

    /// `ko(att, def, m)` (game.js:487-498). `att_idx`/`def_idx` index
    /// `self.f` — JS passes the fighter objects and stores them in
    /// `koWinner`/`koLoser`; the port stores indices. The attacker is strictly
    /// read-only — every fighter mutation lands on the loser.
    pub fn ko(&mut self, att_idx: usize, def_idx: usize, m: Option<&Move>, hooks: &mut impl MatchHooks) {
        // finishRoundClothes() (game.js:488) — sprite wear is render-only; dropped.
        let (launch, is_super) = match m {
            Some(mv) => (mv.launch, mv.super_move),
            None => (false, false),
        };
        // Read both fighters' contributions before the loser's mutable borrow:
        // att.x/def.x give the knockback direction, def.grounded is sampled
        // BEFORE the state overwrite (game.js:489-490 order), and the ids/side
        // feed the voice + emit calls.
        let (att_x, att_id, def_id, def_side, def_grounded, def_x) = {
            let att = &self.f[att_idx];
            let def = &self.f[def_idx];
            (att.x, att.def.id, def.def.id, def.side, def.grounded(), def.x)
        };
        {
            let def = &mut self.f[def_idx];
            // def.visualGroundKO = def.grounded && !m?.launch && !m?.super;
            def.visual_ground_ko = def_grounded && !launch && !is_super;
            def.state = State::Knockdown;
            def.sf = 0.0;
            def.vy = 6.0 / 60.0;
            // (Math.sign(def.x - att.x) || 1) * 4 / 60 — sign of ±0 and NaN
            // coalesces to +1 (JS `|| 1`), so `< 0.0` is the only -1 branch.
            def.vx = (if def_x - att_x < 0.0 { -1.0 } else { 1.0 }) * 4.0 / 60.0;
            def.move_ = None;
        }
        self.phase = "ko";
        self.pf = 0.0;
        self.slow = 120.0;
        self.ko_winner = Some(att_idx);
        self.ko_loser = Some(def_idx);
        // Native-only retention (no JS counterpart — game.js leaves the cause
        // event-only): keep the finish discriminator beside ko_winner/ko_loser.
        // Pure field write: no rng draw, no hook traffic — the announce below
        // still reads `is_super` exactly as before, so the ko parity pins hold.
        self.super_finish = is_super;
        self.hitstop = 26.0;
        self.punch = 1.4;
        // fx.impact (game.js:493) — render-only particle; dropped.
        hooks.announce(if is_super { "一閃 ISSEN" } else { "一本！ Ippon!" }, "ko");
        hooks.sfx("ko");
        hooks.duck(0.25, 2.4);
        hooks.flash(0.9);
        self.shake(16.0);
        // audio.voice(def.def.id, 'ko', def.side) — audio.js:139 defaults:
        // chance 1, index undefined.
        hooks.voice(def_id, "ko", def_side, 1.0, None);
        hooks.emit(EmitPayload::Ko {
            winner: att_id.to_string(),
            loser: def_id.to_string(),
            is_super,
        });
    }

    // ---------------------------------------------------------- P10c: timeUp
    /// `timeUp()` (game.js:499-508) — the round timer ran out. step()'s
    /// clock countdown (game.js:111 `this.clock--; if (this.clock <= 0)
    /// return this.timeUp();`) is the only caller; step() itself lands with
    /// P6e.
    ///
    /// Fidelity notes (source order preserved):
    ///   - :500 `this.breakGrasp()` — pure state (P8b2): no grasp -> early
    ///     return; with one, buffer/frozenEvade cleared on BOTH members,
    ///     toNeutral only for members still in graspHold/grasped, grasp =
    ///     null. No calls, no rng draws, no hooks.
    ///   - :501 `this.finishRoundClothes()` (game.js:509-511) — round===2
    ///     sprite wearDamage is render-only; dropped (the fourth Match
    ///     method to drop a JS call rather than hook it, after shout's
    ///     fx.ring, ko's finishRoundClothes/fx.impact and superFlash's
    ///     fx.ring). The tu.round2-no-extra-calls vector pins the drop.
    ///   - :503 `this.hud.announce('Time!', 'ko')` — the ONLY recorded call.
    ///   - :504-507 the winner is by HP RATIO (`hp / maxHp`), NOT raw hp:
    ///     `Math.abs(ra - rb) < 0.001` is a STRICT < (the exact-0.001 pair
    ///     natsuko hp 1 vs rensei hp 0 lands on the winner branch, pinning
    ///     < against <=) -> draw with koWinner/koLoser null; else the higher
    ///     ratio wins. :505 phase 'ko', pf 0 — no slow/hitstop/shake,
    ///     unlike ko().
    ///
    /// Draws no rng (breakGrasp draws none, announce draws none) — the gate
    /// asserts purity on every vector.
    pub fn time_up(&mut self, hooks: &mut impl MatchHooks) {
        // this.breakGrasp(); — game.js:500. Pure state, no hooks (P8b2).
        self.break_grasp();
        // this.finishRoundClothes(); — game.js:501 + :509-511. Sprite
        // clothing wear (round===2) is render-only; dropped, same as ko()'s
        // :488.
        // Native-only (no JS counterpart): a timeout is never a super finish —
        // force the retained discriminator false so no stale KO cause can leak
        // into the Time! plate.
        self.super_finish = false;
        // this.hud.announce('Time!', 'ko'); — game.js:503.
        hooks.announce("Time!", "ko");
        // const [a, b] = this.f;
        // const ra = a.hp / a.maxHp, rb = b.hp / b.maxHp; — game.js:504.
        let ra = self.f[0].hp / self.f[0].max_hp;
        let rb = self.f[1].hp / self.f[1].max_hp;
        // this.phase = 'ko'; this.pf = 0; — game.js:505.
        self.phase = "ko";
        self.pf = 0.0;
        // if (Math.abs(ra - rb) < 0.001) { this.koWinner = this.koLoser = null; }
        // else { this.koWinner = ra > rb ? a : b; this.koLoser = ra > rb ? b : a; }
        if (ra - rb).abs() < 0.001 {
            self.ko_winner = None;
            self.ko_loser = None;
        } else if ra > rb {
            self.ko_winner = Some(0);
            self.ko_loser = Some(1);
        } else {
            self.ko_winner = Some(1);
            self.ko_loser = Some(0);
        }
    }

    // ------------------------------------------------- P10e: training dojo

    /// `trainInput(it)` (game.js:161-169) — P1's input-history tokens.
    ///
    /// `T.t++` runs BEFORE the null-intent guard (:162-163): a frame without
    /// an intent still ticks the counter. The call site (:81) is guarded by
    /// `if (this.train)` — JS would throw on a null record, so the internal
    /// `None -> return` is unreachable from a faithful step() (P6e).
    pub fn train_input(&mut self, it: Option<&TrainIntent>) {
        let Some(t) = self.train.as_mut() else {
            return;
        };
        t.t += 1.0; // :162 `const T = this.train; T.t++;`
        let Some(it) = it else {
            return; // :163 `if (!it) return;`
        };
        // :164-165 ARROW[it.dir ?? 5] + (it.taunt ? ' A+B' : it.btn ? ' ' + it.btn : '')
        //         + (it.evade ? ' Evade' + (it.depth ? it.depth > 0 ? ' near' : ' far' : '') : '')
        let mut tok = String::with_capacity(12);
        tok.push_str(arrow_token(it.dir.unwrap_or(5.0)));
        if it.taunt {
            tok.push_str(" A+B");
        } else if let Some(b) = it.btn {
            tok.push(' ');
            tok.push_str(b);
        }
        if it.evade {
            tok.push_str(" Evade");
            // JS truthiness: depth 0 / -0 is falsy → no suffix.
            if it.depth != 0.0 {
                tok.push_str(if it.depth > 0.0 { " near" } else { " far" });
            }
        }
        // :166-168 — a changed token OR any btn pushes a new entry (cap 16,
        // newest first); otherwise the head entry's held-frame counter ticks.
        if tok != t.last || it.btn.is_some() {
            // The clone: JS reads `tok` twice (:167 unshift + `T.last = tok`);
            // the entry takes the clone, `last` takes the original — the
            // statement order matches the source exactly.
            t.hist.insert(0, HistEntry { tok: tok.clone(), f: 0.0 });
            if t.hist.len() > 16 {
                t.hist.pop();
            }
            t.last = tok;
        } else if let Some(head) = t.hist.first_mut() {
            head.f += 1.0;
        }
    }

    /// `trainFrames(att, def, m, blocked, dmg, wasHurt)` (game.js:171-180) —
    /// the frame-data panel's advantage + combo bookkeeping.
    ///
    /// Called from hit() at :368 (block branch) and :431 (damage branch),
    /// both `!proj` guarded — and both AFTER the defender's reaction is
    /// written (:360 blockstun+bs / :423-427 hitstun+hs / knockdown), so
    /// `adv` reads the POST-reaction stun. `m` is `Option` only to pin :172's
    /// `!m` guard for direct calls; hit() can never pass null (:337 guards).
    pub fn train_frames(
        &mut self,
        att: usize,
        def: usize,
        m: Option<&Move>,
        blocked: bool,
        dmg: f64,
        was_hurt: bool,
    ) {
        // :172 `const T = this.train; if (!T || att.side !== 1 || !T.info || !m) return;`
        let Some(t) = self.train.as_mut() else {
            return;
        };
        if self.f[att].side != 1 {
            return;
        }
        let Some(info) = t.info.as_mut() else {
            return;
        };
        let Some(m) = m else {
            return;
        };
        // :173 `const left = Math.max(0, (m.total ?? 0) - att.mf);` — the
        // port's Move.total is a plain f64 (0.0 ≡ undefined for this
        // subtraction). JS Math.max(0, NaN) = NaN vs f64::max ignoring NaN —
        // total/mf are finite by construction (the documented divergence).
        let left = (m.total - self.f[att].mf).max(0.0);
        // :174 `const adv = def.state === 'knockdown' ? 'KD' : (def.stun ?? 0) - left;`
        let adv = if self.f[def].state == State::Knockdown {
            Adv::KD
        } else {
            Adv::Num(self.f[def].stun - left)
        };
        // :175 `if (blocked) T.info.onBlock = adv; else T.info.onHit = adv;`
        if blocked {
            info.on_block = Some(adv);
        } else {
            info.on_hit = Some(adv);
        }
        // :176-179 — the on-hit combo bookkeeping. comboDmg accumulates the
        // RAW dmg; info.dmg is the rounded display value (js_round: halves
        // UP like JS Math.round).
        if !blocked {
            if !was_hurt || t.combo_ended {
                t.combo = 0.0;
                t.combo_dmg = 0.0;
            }
            t.combo += 1.0;
            t.combo_dmg += dmg;
            t.combo_ended = false;
            info.dmg = jsmath::js_round(dmg);
        }
    }

    // --------------------------------------------------------- P10b: superFlash
    // superFlash(f, sp) (game.js:543-549). The super activation flash, called
    // from the fighter's move construction on isSuper (fighter.js:283
    // `this.game.superFlash(this, sp)`). Straight-line: one sim write (freeze)
    // and four hook calls. Fidelity notes:
    //   - fx.ring (:547) reads f.x/f.y/f.z and def.super?.color — all
    //     render-only; dropped (third Match method to drop a JS call rather
    //     than hook it, after shout's fx.ring and ko's finishRoundClothes/
    //     fx.impact).
    //   - The fighter is strictly read-only here (the rage reset at
    //     fighter.js:282 belongs to the move construction, not this method).
    //   - fighter.rs's SimHooks::super_flash is a no-op placeholder; wiring it
    //     to this method lands with step() (P6e).

    /// `superFlash(f, sp)` (game.js:543-549). `f_idx` indexes `self.f`;
    /// `sp_name` is the super's display name (`sp.name`).
    pub fn super_flash(&mut self, f_idx: usize, sp_name: &str, hooks: &mut impl MatchHooks) {
        Self::super_flash_fields(&mut self.freeze, self.f[f_idx].def.id, sp_name, hooks);
    }

    /// game.js:545-548 — the super-freeze flash. Split out so the P6e
    /// [`SimMatchHooks`] adapter routes through the SAME code (JS reads
    /// `f.def.id` after the freeze write; the two touch disjoint state, so
    /// the port's read-before-write order is observationally identical).
    fn super_flash_fields(
        freeze: &mut f64,
        f_id: &str,
        sp_name: &str,
        hooks: &mut impl MatchHooks,
    ) {
        // this.freeze = 48;
        *freeze = 48.0;
        hooks.cut_in(f_id, sp_name);
        hooks.sfx("superFlash");
        hooks.duck(0.35, 1.1);
        // fx.ring (game.js:547) — render-only; dropped.
        hooks.emit(EmitPayload::Super {
            fighter: f_id.to_string(),
            move_name: sp_name.to_string(),
        });
    }

    // ------------------------------------------------------------- P10d: koStep
    // koStep() (game.js:512-540). The frame-gated KO flow, called from step()
    // when phase=='ko' (P6e); gated here via direct probe calls at each pf.
    // Reads self.pf and runs the branch for that frame:
    //   - pf 110 (+ koWinner): winner poses (state win, sf 0); popup '完勝
    //     Perfect' when hp >= maxHp. The roundWin emoteCue is a render cue,
    //     dropped.
    //   - pf 140 (+ koWinner, wins+1 >= rounds): the match is won — the winner
    //     speaks. Draws ONE rng value for the quote index (stream-affecting),
    //     sets quote, then victory + voice hooks (voice only when quote exists).
    //     The win emoteCue is a render cue, dropped.
    //   - pf 188 (!quote, nobody about to win, not a final draw): hud.wipe.
    //   - pf (quote ? 320 : 220): winner.wins++ (when koWinner), then match-end
    //     (over/winner + matchEnd emit + emoteCue null) or round++/startRound.
    // Every emoteCue write is a render cue (game.js:57) and not modelled.

    /// `koStep()` (game.js:512-540). Frame-gated; the probe plants `pf` and the
    /// pre-call state, then calls this once per branch.
    pub fn ko_step(&mut self, hooks: &mut impl MatchHooks) {
        // pf === 110 && koWinner: the winner strikes the pose.
        if self.pf == 110.0 {
            if let Some(wi) = self.ko_winner {
                self.f[wi].state = State::Win;
                self.f[wi].sf = 0.0;
                // winner.emoteCue = {kind:'roundWin', ...} (wins+1 < rounds) —
                // render cue, dropped (game.js:57).
                if self.f[wi].hp >= self.f[wi].max_hp {
                    let side = self.f[wi].side;
                    hooks.popup(side, "完勝 Perfect", 0xffd34a);
                }
            }
        }
        // pf === 140 && koWinner && wins+1 >= rounds: the match is won — the
        // winner speaks (one rng draw for the quote index).
        if self.pf == 140.0 {
            if let Some(wi) = self.ko_winner {
                if self.f[wi].wins + 1.0 >= self.opts.rounds {
                    let quotes = self.f[wi].def.quotes;
                    let index = (self.rng.next() * quotes.len() as f64).floor() as usize;
                    self.quote = Some(quotes[index].to_string());
                    // winner.emoteCue = {kind:'win', ...} — render cue, dropped.
                    let perfect = self.f[wi].hp >= self.f[wi].max_hp;
                    let fid = self.f[wi].def.id;
                    hooks.victory(fid, self.quote.as_deref(), perfect);
                    if self.quote.is_some() {
                        hooks.voice(fid, "win", 0, 1.0, Some(index as f64));
                    }
                }
            }
        }
        // pf === 188 && !quote && nobody about to win && not a final draw: wipe.
        if self.pf == 188.0 && self.quote.is_none() {
            let any_about_to_win = self.f.iter().enumerate().any(|(i, f)| {
                let inc = if self.ko_winner == Some(i) { 1.0 } else { 0.0 };
                f.wins + inc >= self.opts.rounds
            });
            let final_draw = self.ko_winner.is_none() && self.round >= self.opts.rounds * 2.0 - 1.0;
            if !any_about_to_win && !final_draw {
                hooks.wipe();
            }
        }
        // pf === (quote ? 320 : 220): resolve the round / the match.
        let target = if self.quote.is_some() { 320.0 } else { 220.0 };
        if self.pf == target {
            if let Some(wi) = self.ko_winner {
                self.f[wi].wins += 1.0;
            }
            let w = self.f.iter().position(|f| f.wins >= self.opts.rounds);
            let draw = self.ko_winner.is_none();
            if w.is_some() || (draw && self.round >= self.opts.rounds * 2.0 - 1.0) {
                self.over = true;
                self.winner = w;
                // for (const f of this.f) f.emoteCue = null — render cue, dropped.
                let winner_id = w.map(|i| self.f[i].def.id.to_string());
                let side = w.map(|i| self.f[i].side).unwrap_or(0);
                let p1_wins = self.f[0].wins;
                let p2_wins = self.f[1].wins;
                let p1_hp = self.f[0].hp / self.f[0].max_hp;
                let p2_hp = self.f[1].hp / self.f[1].max_hp;
                let rounds = self.round;
                hooks.emit(EmitPayload::MatchEnd {
                    winner: winner_id,
                    side,
                    p1_wins,
                    p2_wins,
                    p1_hp,
                    p2_hp,
                    rounds,
                });
            } else {
                self.round += 1.0;
                self.start_round(hooks);
            }
        }
    }

    // ----------------------------------------------------------- P7: gainRage
    // gainRage(f, amount) (game.js:441-448). Rage accumulates from landed
    // damage (hit :381, `dmg * 0.3`) and passively each fight-phase frame
    // (step :143, `+15`). Reaching 100 makes the fighter RAGE: rageT is set to
    // 600 and the rage presentation fires in source order. Fidelity notes:
    //   - `if (f.raging) return` gates on `rageT > 0` (fighter.js:58) — a
    //     raging fighter gains nothing more, so rageT never re-arms mid-rage.
    //   - `this.input.rumble(side, 0.9, 400)` (:447) is controller haptics —
    //     presentation only, dropped (after shout's fx.ring, ko's
    //     finishRoundClothes/fx.impact and superFlash's fx.ring).
    //   - voice carries the audio.js:139 defaults (chance=1, index=undefined),
    //     exactly as ko/superFlash do.

    /// `gainRage(f, amount)` (game.js:441-448). `f_idx` indexes `self.f`; JS
    /// passes the fighter object. Rage is capped at 100; crossing it arms
    /// `rage_t = 600` and fires popup + sfx + voice in source order.
    pub fn gain_rage(&mut self, f_idx: usize, amount: f64, hooks: &mut impl MatchHooks) {
        let f = &mut self.f[f_idx];
        // if (f.raging) return;
        if f.raging() {
            return;
        }
        // f.rage = Math.min(100, f.rage + amount);  (rage/amount always finite)
        f.rage = (f.rage + amount).min(100.0);
        // if (f.rage < 100) return;
        if f.rage < 100.0 {
            return;
        }
        // f.rageT = 600;
        f.rage_t = 600.0;
        // Copy the two read-only fields out so the `self.f` borrow ends before
        // the hooks calls (side is i32, id is &'static str — both Copy).
        let (side, id) = (f.side, f.def.id);
        // this.popup(f, '怒り RAGE', 0xff3020); this.audio.sfx('rage');
        hooks.popup(side, "怒り RAGE", 0xff3020);
        hooks.sfx("rage");
        // this.audio.voice(f.def.id, 'rage', f.side); — chance/index defaults.
        hooks.voice(id, "rage", side, 1.0, None);
        // this.input.rumble(f.side, 0.9, 400) — dropped (presentation).
    }

    // ---------------------------------------------------------------- P7: clash
    // clash() (game.js:324-334). Both armed normal (non-kick, non-fists,
    // non-disarmed) attacks meet on the same frame (resolveHits :256-258); the
    // blades clash: a clang (woodGuard against a wood weapon) sfx, hitstop 18,
    // shake 8, punch 0.6, flash 0.3 and the '鍔迫り合い Clash!' announce, then
    // BOTH fighters go to blockstun (stun 16) and are pushed back. Fidelity:
    //   - the clash sound is 'woodGuard' if EITHER fighter's move material is
    //     'wood' (attackMaterial, the P5a move branch), else 'clang'.
    //   - fx.sparks/ring/impact (:327-328) are render-only — dropped.
    //   - emit('clash', {}) carries an EMPTY object payload (EmitPayload::Clash).
    //   - toNeutral() runs before the blockstun assignment, so the pushback
    //     velocity uses the post-neutral facing.

    /// `clash()` (game.js:324-334). Both armed attacks met — see the section
    /// comment. `hooks` carries sfx/flash/announce/emit.
    pub fn clash(&mut self, hooks: &mut impl MatchHooks) {
        // const clashSound = [a,b].some(f => attackMaterial(f, f.move) === 'wood')
        //   ? 'woodGuard' : 'clang';  (clash is only reached with both moves set)
        let wood = self
            .f
            .iter()
            .any(|f| f.move_.as_ref().map_or(false, |m| attack_material(f, m) == "wood"));
        // this.audio.sfx(clashSound);
        hooks.sfx(if wood { "woodGuard" } else { "clang" });
        // this.hitstop = 18; this.shake(8); this.punch = 0.6; this.hud.flash(0.3);
        self.hitstop = 18.0;
        self.shake(8.0);
        self.punch = 0.6;
        hooks.flash(0.3);
        // this.hud.announce('鍔迫り合い Clash!', 'small');
        hooks.announce("鍔迫り合い Clash!", "small");
        // for (const f of this.f) { f.toNeutral(); f.state = 'blockstun'; f.stun = 16; f.vx = -f.facing * 5 / 60; }
        for f in self.f.iter_mut() {
            f.to_neutral();
            f.state = State::Blockstun;
            f.stun = 16.0;
            f.vx = -(f.facing as f64) * 5.0 / 60.0;
        }
        // this.emit('clash', {});
        hooks.emit(EmitPayload::Clash);
    }

    // ---------------------------------------------------------------- P9: teleportBehind
    // teleportBehind(f) (game.js:614-621). A teleport special relocates f behind
    // the opponent: nx = o.x - o.facing*0.9, flipped to o.x + o.facing*0.9 when
    // that lands past the stage wall (|nx| > STAGE_HALF). f adopts the opponent's
    // z and faces them (o.x > f.x ? 1 : -1, read AFTER f.x = nx). Both fx.aura
    // calls are render-only (the first tints by the teleport special's color) —
    // dropped; only sfx('vanish') is simulation-relevant. Draws no rng.

    /// `teleportBehind(f)` (game.js:614-621). `f_idx` teleports behind the
    /// opponent. `hooks` carries sfx only.
    pub fn teleport_behind(&mut self, f_idx: usize, hooks: &mut impl MatchHooks) {
        // const o = this.f[f.side === 1 ? 1 : 0];
        let opp_idx = if self.f[f_idx].side == 1 { 1 } else { 0 };
        // Read the opponent's fields (all Copy) so that borrow ends before f is
        // mutated; opp_idx is always != f_idx, but the locals make it moot.
        let (o_x, o_z, o_facing) = (self.f[opp_idx].x, self.f[opp_idx].z, self.f[opp_idx].facing);
        Self::teleport_into(&mut self.f[f_idx], o_x, o_z, o_facing, hooks);
    }

    /// game.js:624-635 — the behind-the-back reposition, split out so the P6e
    /// [`SimMatchHooks::teleport_behind`] (opponent held by reference) routes
    /// through the same code.
    fn teleport_into(
        f: &mut Fighter,
        o_x: f64,
        o_z: f64,
        o_facing: f64,
        hooks: &mut impl MatchHooks,
    ) {
        // let nx = o.x + o.facing * -0.9;   (== o.x - o.facing*0.9, bit-identical)
        let mut nx = o_x - o_facing * 0.9;
        // if (Math.abs(nx) > STAGE_HALF) nx = o.x + o.facing * 0.9;
        if nx.abs() > data::STAGE_HALF {
            nx = o_x + o_facing * 0.9;
        }
        // this.fx.aura(f, ..., 30) x2 — render-only, dropped.
        // f.x = nx; f.z = o.z; f.facing = o.x > f.x ? 1 : -1;
        f.x = nx;
        f.z = o_z;
        f.facing = if o_x > f.x { 1.0 } else { -1.0 };
        // this.audio.sfx('vanish');
        hooks.sfx("vanish");
    }

    // ---------------------------------------------------------------- P7: counterStrike
    // counterStrike(def, att) (game.js:454-471). The counter-attacker's payoff:
    // `def` is the fighter who was counting (def.countering), `att` the one who
    // got read and now eats the counter. def is repositioned just past att
    // (att.x - att.facing*0.2, clamped to the stage, then +att.facing*0.9),
    // turned to face att, and its move is rebuilt into the counter-attack
    // (counter cleared, total 22, startup 2, active 4, recovery 16, dmg 0; the
    // frames list is render-only — Move has no frames field). att takes
    // counterDmg * def.dmgMul() / att.defense, flashes, drops its move. A
    // lethal counter ends the round via ko(def, att, m) — note the SWAPPED
    // roles: def wins, att loses. Otherwise att is knocked down and a 'hit'
    // event fires with attacker=def.def.id / defender=att.def.id / counter:true.
    // wearDamage + fx.sparks/ring/blood are render-only — dropped. No rng.

    /// `counterStrike(def, att)` (game.js:454-471). `def_idx` is the
    /// counter-attacker, `att_idx` the fighter being countered. `hooks` carries
    /// popup/sfx/flash/emit (+ ko's sinks on the lethal path).
    pub fn counter_strike(&mut self, def_idx: usize, att_idx: usize, hooks: &mut impl MatchHooks) {
        // const m = def.move;  — cloned: def.move_ is rebuilt below. A counter
        // special always carries a move; JS would throw on undefined.
        let m = self
            .f[def_idx]
            .move_
            .clone()
            .expect("counterStrike: def must be mid-move (a counter special)");
        // this.popup(def, m.def.name, 0xffffff);  — m.def is Some for a counter
        // special; JS would throw on undefined, so unwrap_or is unreachable for
        // well-formed input (the probe/gate always attach a special).
        let sp_name: &'static str = m.def.map(|sp| sp.name).unwrap_or("");
        // Read every field counterStrike touches into locals so the def/att
        // mutable borrows below never overlap (JS interleaves them freely).
        let def_side = self.f[def_idx].side;
        let def_id = self.f[def_idx].def.id;
        let att_x = self.f[att_idx].x;
        let att_facing = self.f[att_idx].facing;
        let att_id = self.f[att_idx].def.id;
        let att_defense = self.f[att_idx].def.stats.defense;

        // this.popup(def, m.def.name, 0xffffff);
        hooks.popup(def_side, sp_name, 0xffffff);
        // this.fx.sparks(...); this.fx.ring(...);  — render-only, dropped.
        // this.audio.sfx('counter');
        hooks.sfx("counter");
        // this.hitstop = 18;
        self.hitstop = 18.0;
        // this.shake(8);
        self.shake(8.0);
        // this.hud.flash(0.5);
        hooks.flash(0.5);

        // def.countering = false;
        self.f[def_idx].countering = false;
        // def.x = att.x - att.facing * 0.2; def.x = clamp(def.x + att.facing * 0.9);
        let mut nx = att_x - att_facing * 0.2;
        nx = (-data::STAGE_HALF).max(data::STAGE_HALF.min(nx + att_facing * 0.9));
        // def.facing = att.x > def.x ? 1 : -1;  (def.x is nx now)
        let def_facing = if att_x > nx { 1.0 } else { -1.0 };
        self.f[def_idx].x = nx;
        self.f[def_idx].facing = def_facing;
        // def.move = { ...m, counter: null, frames: [...], total: 22, startup: 2,
        //              active: 4, recovery: 16, dmg: 0 };
        // `frames` is render-only (pickFrame) — Move has no frames field, so it
        // is dropped; every sim-relevant override lands on the clone.
        let mut nm = m.clone();
        nm.counter = None;
        nm.total = 22.0;
        nm.startup = 2.0;
        nm.active = 4.0;
        nm.recovery = 16.0;
        nm.dmg = 0.0;
        self.f[def_idx].move_ = Some(nm);
        // def.mf = 3;
        self.f[def_idx].mf = 3.0;

        // const dmg = m.counterDmg * def.dmgMul() / att.def.stats.defense;
        // (m.counterDmg is Some for a counter special; undefined would poison
        // dmg to NaN in JS — the probe/gate always set it.) Read AFTER the move
        // rebuild, matching the JS statement order.
        let dmg = m.counter_dmg.unwrap_or(0.0) * self.f[def_idx].dmg_mul() / att_defense;
        // att.hp = Math.max(0, att.hp - dmg); att.flash = 6; att.move = null;
        let att_hp = self.f[att_idx].hp;
        self.f[att_idx].hp = (att_hp - dmg).max(0.0);
        self.f[att_idx].flash = 6.0;
        self.f[att_idx].move_ = None;
        // if (dmg>0) this.sprites[att.side-1].wearDamage?.(undefined, m);  — render, dropped.
        // this.fx.blood(...);  — render-only, dropped.

        // if (att.hp <= 0) return this.ko(def, att, m);
        // SWAPPED roles: def (the counter-attacker) wins, att loses.
        if self.f[att_idx].hp <= 0.0 {
            self.ko(def_idx, att_idx, Some(&m), hooks);
            return;
        }
        // att.state = 'knockdown'; att.sf = 0; att.vy = 5 / 60; att.vx = def.facing * 3 / 60;
        // (def.facing is the local def_facing set above — nothing mutates it since.)
        self.f[att_idx].state = State::Knockdown;
        self.f[att_idx].sf = 0.0;
        self.f[att_idx].vy = 5.0 / 60.0;
        self.f[att_idx].vx = def_facing * 3.0 / 60.0;
        // this.emit('hit', { attacker: def.def.id, defender: att.def.id,
        //                    dmg: Math.round(dmg), move: m.name, counter: true });
        hooks.emit(EmitPayload::Hit {
            attacker: def_id.to_string(),
            defender: att_id.to_string(),
            dmg: jsmath::js_round(dmg),
            move_name: Some(m.name.to_string()),
            is_super: None,
            counter: Some(true),
        });
    }

    // ---------------------------------------------------------------- P9: drops
    // disarm(def) (game.js:473-481) + onPickup(f) (:482-485) — the dropped-weapon
    // records behind the super-hit disarm (game.js:416, inside hit) and the
    // fighter-side pickup (fighter.js:180-183, ported at fighter.rs:1081-1095
    // behind the SimHooks drop_pos/weapon_pickup pair; the wiring that routes
    // weapon_pickup back into on_pickup lands with P6e). Render-only and
    // dropped: the sprite `view.dropped?.()` / `fx.dropWeapon` mesh (:476-477)
    // and `scene.remove(d.mesh)` (:483). `d.x0` (the drop-arc start, read only
    // by render at :674) is absent; `d.t` advances ONLY in render (:672, never
    // called by the record harness — record-sim.mjs:159-173 steps alone), so it
    // stays 0.0 in the sim and exists for the frozen schema (record-sim.mjs:169
    // records `{x, z, t, f: d.f.side}`). disarm draws exactly one rng value;
    // onPickup draws none. Neither emits — no MatchHooks growth needed.

    /// `disarm(def)` (game.js:473-481). `def_idx` loses its weapon: a drop
    /// record lands at `def.x - def.facing * (2 + rng*1.5)` clamped to
    /// ±(STAGE_HALF - 0.5), `def.weapon_drop` points at it, and 'Disarmed!'
    /// floats over the victim. The ONLY call site is a landed super on a
    /// non-fists fighter that is not already disarmed (game.js:416) — the
    /// guard lives at the CALL SITE, so this method itself has none: calling
    /// it twice pushes two records and re-points weapon_drop, mirroring JS.
    pub fn disarm(&mut self, def_idx: usize, hooks: &mut impl MatchHooks) {
        // def.disarmed = true;
        self.f[def_idx].disarmed = true;
        // Read the fields the x expression touches into locals (all Copy) so
        // the rng draw and the drops push never overlap a borrow of self.f.
        // JS evaluates def.x, then def.facing, then the rng draw — no side
        // effects between them, so the local reads are observationally
        // identical.
        let (def_x, def_z, def_facing, def_side) = {
            let d = &self.f[def_idx];
            (d.x, d.z, d.facing, d.side)
        };
        // const x = Math.max(-STAGE_HALF + 0.5, Math.min(STAGE_HALF - 0.5,
        //              def.x - def.facing * (2 + this.rng.next() * 1.5)));
        // (-(STAGE_HALF - 0.5) == -STAGE_HALF + 0.5 bit-for-bit: round-to-
        // nearest is sign-symmetric. Values are finite, so the f64 min/max
        // NaN-semantics divergence (fighter.rs:1069-1071) cannot bite.)
        let r = self.rng.next();
        let bound = data::STAGE_HALF - 0.5;
        let x = (-bound).max(bound.min(def_x - def_facing * (2.0 + r * 1.5)));
        // const d = { mesh, x, z: def.z, f: def, t: 0, x0: def.x };
        //   — mesh + x0 render-only (section comment above); t stays 0.0.
        let id = self.next_drop_id;
        self.next_drop_id += 1;
        self.drops.push(Drop { id, x, z: def_z, t: 0.0, owner: def_idx });
        // def.weaponDrop = d;
        self.f[def_idx].weapon_drop = Some(id);
        // this.popup(def, 'Disarmed!', 0xffe0a0);
        hooks.popup(def_side, "Disarmed!", 0xffe0a0);
    }

    /// `onPickup(f)` (game.js:482-485). Reached from the fighter's own pickup
    /// check (fighter.js:180-183, which clears `disarmed` BEFORE calling —
    /// this method does NOT touch it). Removes the drop record, clears
    /// `weapon_drop`, floats 'Weapon recovered' (popup()'s default white) and
    /// plays 'pickup'. JS filters by object identity; unique ids make
    /// retain-by-id equivalent. `scene.remove(d.mesh)` (:483) is render-only —
    /// dropped. Fires the popup/sfx even with no record (JS does too — they
    /// sit outside the `if (d)`). Draws no rng, emits nothing.
    pub fn on_pickup(&mut self, f_idx: usize, hooks: &mut impl MatchHooks) {
        Self::on_pickup_into(&mut self.drops, &mut self.f[f_idx], hooks);
    }

    /// game.js:482-485 — the weapon-recovery payoff. Split out so the P6e
    /// [`SimMatchHooks::weapon_pickup`] (fired from inside `Fighter::update`,
    /// which holds the fighter borrow) routes through the SAME code.
    fn on_pickup_into(drops: &mut Vec<Drop>, f: &mut Fighter, hooks: &mut impl MatchHooks) {
        // const d = f.weaponDrop; if (d) { this.scene.remove(d.mesh);
        //                                 this.drops = this.drops.filter(x => x !== d); }
        // (scene.remove is render-only; dropped.)
        let wd = f.weapon_drop;
        if let Some(id) = wd {
            drops.retain(|d| d.id != id);
        }
        // f.weaponDrop = null;
        f.weapon_drop = None;
        let side = f.side;
        // this.popup(f, 'Weapon recovered');  — popup()'s default color 0xffffff
        hooks.popup(side, "Weapon recovered", 0xffffff);
        // this.audio.sfx('pickup');
        hooks.sfx("pickup");
    }

    // ------------------------------------------------- P8b2: grasp machine
    // catchGrasp / alignGrasp / breakGrasp (game.js:264-281, :311-322) — the
    // setup and teardown halves of the throw machine. Pure state: no rng
    // draws, no emits, no MatchHooks traffic (the methods take no hooks
    // parameter at all). updateGrasp (:283-309) and tryGrab (:622+) land with
    // the hit group: updateGrasp's release path calls hit() (:306) and
    // tryGrab calls ko()/hit(); both are blocked on Match::hit.
    //
    // One JS line remains dropped as render plumbing per the port skill's
    // classify-every-call rule (documented, not silent):
    //   - `f.frame = f.pickFrame()` (:271, :318) — `frame` is the render-only
    //     sprite name (fighter.rs header); never recorded, never sim-read.
    // The reader swap `this.readers[f.side - 1] = new CommandReader()` (:315)
    // LANDED with P6e — see [`Match::break_grasp`]; the buffer/frozenEvade
    // clear below was already ported.

    /// `catchGrasp(att, def)` (game.js:264-274). The guard order mirrors JS:
    /// phase must be 'fight', the defender must be grounded, not invulnerable
    /// (the `invuln` getter — `invulnAgainst(null)`), and not in one of the
    /// four unthrowable states. The gap is the defender's position RELATIVE
    /// to the attacker's facing, exclusive at both ends (0, 0.95). On a catch
    /// the pair is frozen: states set, defender's move dropped, then both
    /// fighters' motion/buffer/counter state zeroed — the zeroing is planted
    /// non-default in the gate so the assignments are observable.
    pub fn catch_grasp(&mut self, att_idx: usize, def_idx: usize) {
        // if (this.phase !== 'fight' || !def.grounded || def.invuln ||
        //     ['knockdown','down','getup','ko'].includes(def.state)) return;
        if self.phase != "fight" {
            return;
        }
        {
            let def = &self.f[def_idx];
            if !def.grounded()
                || def.invuln() > 0.0
                || matches!(def.state, State::Knockdown | State::Down | State::Getup | State::Ko)
            {
                return;
            }
        }
        // const gap = (def.x - att.x) * att.facing;
        // if (gap <= 0 || gap >= .95) return;
        let gap = (self.f[def_idx].x - self.f[att_idx].x) * self.f[att_idx].facing;
        if gap <= 0.0 || gap >= 0.95 {
            return;
        }
        // this.grasp = {att, def}; — press/breakPress start undefined/false
        // (the input loop, game.js:83-88, latches them while the grasp lives).
        self.grasp = Some(Grasp { att: att_idx, def: def_idx, press: None, break_press: false });
        // att.state = 'graspHold'; def.state = 'grasped'; def.move = null;
        self.f[att_idx].state = State::GraspHold;
        self.f[def_idx].state = State::Grasped;
        self.f[def_idx].move_ = None;
        // for (const f of [att, def]) { f.sf = 0; f.y = f.vx = f.vy = f.vz = 0;
        //   f.buffer = null; f.countering = false; f.frame = f.pickFrame(); }
        for i in [att_idx, def_idx] {
            let f = &mut self.f[i];
            f.sf = 0.0;
            f.y = 0.0;
            f.vx = 0.0;
            f.vy = 0.0;
            f.vz = 0.0;
            f.buffer = None;
            f.countering = false;
            // f.frame = f.pick_frame() — render-only, dropped (section note).
        }
        // this.alignGrasp(att, def);
        self.align_grasp(att_idx, def_idx);
    }

    /// `alignGrasp(att, def)` (game.js:276-281). Slide the pair together at a
    /// wall rather than clamping the victim onto the attacker: def is placed
    /// at `att.x + facing * 0.56` clamped to the stage, THEN att is pulled
    /// back so the pair keeps the offset (the wall scenario in the vectors
    /// proves the slide — att.x moves). Private: updateGrasp (:286) calls it
    /// every frame once the hit group lands.
    fn align_grasp(&mut self, att_idx: usize, def_idx: usize) {
        let att_facing = self.f[att_idx].facing;
        // const offset = att.facing * .56;
        let offset = att_facing * 0.56;
        // def.x = Math.max(-STAGE_HALF, Math.min(STAGE_HALF, att.x + offset));
        let att_x = self.f[att_idx].x;
        let def_x = (-data::STAGE_HALF).max(data::STAGE_HALF.min(att_x + offset));
        // att.x = def.x - offset; def.z = att.z; def.facing = -att.facing;
        self.f[def_idx].x = def_x;
        self.f[att_idx].x = def_x - offset;
        self.f[def_idx].z = self.f[att_idx].z;
        self.f[def_idx].facing = -att_facing;
    }

    /// `breakGrasp()` (game.js:311-322). No-op without an active grasp — the
    /// early return means a stray break never touches buffers (the
    /// no-grasp vector proves it). With a grasp: both fighters lose their
    /// buffer/frozenEvade, and ONLY those still in a grasp state go neutral
    /// (the release path sets att.state='attack' before hit()→breakGrasp(),
    /// so the thrower keeps the throw — the partial vector pins the
    /// conditional). The CommandReader rebuild (:315) is input plumbing,
    /// dropped; `f.frame = f.pickFrame()` (:318) is render-only, dropped.
    pub fn break_grasp(&mut self) {
        // if (!this.grasp) return;
        let Some(g) = self.grasp else {
            return;
        };
        // for (const f of [this.grasp.att, this.grasp.def]) { ... }
        for i in [g.att, g.def] {
            // this.readers[f.side - 1] = new CommandReader();  (game.js:315 —
            // P6e: the FRESH reader replaces the old one; direction history,
            // dash taps and the reader frame counter all reset with it.)
            self.readers[(self.f[i].side - 1) as usize] = CommandReader::new();
            // f.buffer = f.frozenEvade = null;
            self.f[i].buffer = None;
            self.f[i].frozen_evade = None;
            // if (f.state === 'graspHold' || f.state === 'grasped') {
            //   f.toNeutral(); f.frame = f.pickFrame(); }
            if matches!(self.f[i].state, State::GraspHold | State::Grasped) {
                self.f[i].to_neutral();
                // f.frame = f.pick_frame() — render-only, dropped.
            }
        }
        // this.grasp = null;
        self.grasp = None;
    }

    // --- P8: updateGrasp + tryGrab (game.js:283-309, :622-636) -------------

    /// `updateGrasp()` (game.js:283-309) — the per-frame grasp machine, run
    /// from step() behind `if (this.grasp)` (:134 — the P6e wiring). The
    /// caller's guard is an invariant: JS destructures `undefined` and throws
    /// at :284, so the port `expect`s instead of returning silently.
    ///
    /// Flow: state-mismatch guard → breakGrasp (:285); alignGrasp (:286); the
    /// defender's break window (:288 — `def.sf <= GRASP_BREAK_TICKS` AND
    /// ('A' this frame OR the input-loop latch); def wins simultaneous
    /// decisions even out of hitstop) → breakGrasp + 'Throw Break!' popup +
    /// throwBreak emit (:289-291, order pinned); the attacker's press (:294 —
    /// the live 'C' intent, else the latched `grasp.press`); no press → hold,
    /// or timeout-break at `att.sf >= GRASP_HOLD_TICKS` (:295-298); else the
    /// RELEASE (:299-308): grasp nulled, `dir = Math.sign(press.x) || 1`
    /// (±0/NaN coalesce to +1 — the ko :687-689 precedent), a negative dir
    /// PIVOTS the pair by swapping x (no clamp — "including at a wall", :301),
    /// the facings flip (:302), the throw move is mutated (`graspRelease =
    /// dir`, `launch = true`, :304), att jumps to the release frame
    /// (`state 'attack'`, `mf = startup + active`, `sf = mf`, :305), hit()
    /// resolves the TOSS (:306 — the toss suppresses the evade roll at :350
    /// and the armor halving at :376 via :339), and a knockdown victim gets
    /// its vx/vy OVERWRITTEN (:307 — `att.facing * 6/60` and `6/60`, read
    /// AFTER hit).
    ///
    /// Dropped render-only: `att.frame = att.pickFrame(); def.frame =
    /// def.pickFrame()` (:308). JS throws on a moveless attacker at :303-304
    /// (`m.graspRelease` of undefined) — unreachable by construction (the
    /// grasp is only entered from a throw move); the port `expect`s.
    pub fn update_grasp(&mut self, hooks: &mut impl MatchHooks) {
        // const {att, def} = this.grasp;
        let g = self.grasp.expect("update_grasp: grasp active — step() guards the call (game.js:134)");
        let (att_i, def_i) = (g.att, g.def);
        // if (att.state !== 'graspHold' || def.state !== 'grasped') return this.breakGrasp();
        if self.f[att_i].state != State::GraspHold || self.f[def_i].state != State::Grasped {
            self.break_grasp();
            return;
        }
        // this.alignGrasp(att, def);
        self.align_grasp(att_i, def_i);
        // if (def.sf <= GRASP_BREAK_TICKS && (def.intent.btn === 'A' || this.grasp.breakPress)) {
        let def_breaks = self.f[def_i].sf <= data::GRASP_BREAK_TICKS
            && (self.f[def_i].intent.btn == Some("A") || g.break_press);
        if def_breaks {
            //   this.breakGrasp();
            //   this.popup(def, 'Throw Break!');
            //   this.emit('throwBreak', { attacker: att.def.id, defender: def.def.id, side: def.side });
            //   return;
            self.break_grasp();
            let (def_side, def_id, att_id) = {
                let d = &self.f[def_i];
                (d.side, d.def.id, self.f[att_i].def.id)
            };
            hooks.popup(def_side, "Throw Break!", 0xffffff);
            hooks.emit(EmitPayload::ThrowBreak {
                attacker: att_id.to_string(),
                defender: def_id.to_string(),
                side: def_side,
            });
            return;
        }
        // const press = att.intent.btn === 'C' ? att.intent : this.grasp.press;
        let press: Option<Intent> = if self.f[att_i].intent.btn == Some("C") {
            Some(self.f[att_i].intent)
        } else {
            self.grasp.and_then(|gg| gg.press)
        };
        // if (!press) { if (att.sf >= GRASP_HOLD_TICKS) this.breakGrasp(); return; }
        let Some(press) = press else {
            if self.f[att_i].sf >= data::GRASP_HOLD_TICKS {
                self.break_grasp();
            }
            return;
        };
        // this.grasp = null;
        self.grasp = None;
        // const dir = Math.sign(press.x) || 1; — sign of ±0 and NaN coalesces
        // to +1 (JS `|| 1`), so `< 0.0` is the only -1 branch.
        let dir = if press.x < 0.0 { -1.0 } else { 1.0 };
        // if (dir < 0) [att.x, def.x] = [def.x, att.x]; — pivot around the
        // pair, including at a wall (no clamp: alignGrasp already clamped).
        if dir < 0.0 {
            let tmp = self.f[att_i].x;
            self.f[att_i].x = self.f[def_i].x;
            self.f[def_i].x = tmp;
        }
        // att.facing *= dir; def.facing = -att.facing;
        self.f[att_i].facing *= dir;
        self.f[def_i].facing = -self.f[att_i].facing;
        // const m = att.move; m.graspRelease = dir; m.launch = true;
        // (JS throws on a moveless attacker — unreachable, see the doc block.)
        let (startup, active) = {
            let m = self
                .f[att_i]
                .move_
                .as_mut()
                .expect("update_grasp: attacker carries the throw move (game.js:303)");
            m.grasp_release = Some(dir);
            m.launch = true;
            (m.startup, m.active)
        };
        // att.state = 'attack'; att.mf = m.startup + m.active; att.sf = att.mf;
        self.f[att_i].state = State::Attack;
        self.f[att_i].mf = startup + active;
        self.f[att_i].sf = startup + active;
        // this.hit(att, def, m); — the clone ends the borrow; hit only READS
        // the move (the ledger reads self.f[att].move_ itself, game.js:343),
        // and the clone carries the :304 mutations.
        let m = self.f[att_i].move_.clone().expect("update_grasp: attacker carries the throw move");
        self.hit(att_i, def_i, &m, None, hooks);
        // if (def.state === 'knockdown') { def.vx = att.facing * 6 / 60; def.vy = 6 / 60; }
        // — read AFTER hit: the toss knockdown's vx/vy are overwritten here.
        if self.f[def_i].state == State::Knockdown {
            let att_facing = self.f[att_i].facing;
            self.f[def_i].vx = att_facing * 6.0 / 60.0;
            self.f[def_i].vy = 6.0 / 60.0;
        }
        // att.frame = att.pickFrame(); def.frame = def.pickFrame(); — render-only.
    }

    /// `tryGrab(f, sp)` (game.js:622-636) — the 'grab' specials' contact
    /// callback (fighter.js:326-329 `m.contact = () => this.game.tryGrab(this,
    /// sp)`, fired on the startup frame by step's contact loop, game.js:137 —
    /// the P6e wiring; the gate calls the method directly). `f_idx` indexes
    /// `self.f`; `sp` is the roster Special (trollbreaker / drainblood).
    ///
    /// Flow: phase-ko no-op (:623); the opponent BY SIDE (:624 — `f.side === 1
    /// ? 1 : 0`; side is 1-based, fighter.js:33-34); five guards (:625 —
    /// depth |dz| >= MELEE_DEPTH, range |dx| > (sp.range ?? 1), !grounded,
    /// invuln > 0, the unthrowable states knockdown/down/getup/ko); dmg =
    /// sp.dmg * dmgMul / defense (:626) with hp max(0) + flash 6 (:627); the
    /// drain heal (:629); the popup (:630); sfx 'slam' + shake(10) + hitstop
    /// ASSIGN 12 (:631); the lethal path returns through ko() with the
    /// `{name: sp.id}` literal (:632); else the victim is knocked down and
    /// repositioned in front of the grabber (:633-634) and the 4-key hit emit
    /// fires (:635 — {attacker, defender, dmg rounded, move: sp.id}, no
    /// super/counter keys).
    ///
    /// Dropped render-only: `sprites[o.side-1].wearDamage?.(undefined,
    /// f.move)` (:628) and `fx.sparks` (:631). The heal's `fx.healNumbers`
    /// sink is render-only and never recorded — NoopHooks carries it (the P3
    /// heal/hurtRaw precedent, fighter.rs:1785-1788); the hp clamp is the sim
    /// effect.
    ///
    /// `sp.dmg` is undefined-free by roster (both grab specials carry it);
    /// undefined would poison the dmg to NaN in JS — the probe/gate always
    /// sets it (the counterStrike precedent at hit's :1049-1052).
    pub fn try_grasp(&mut self, f_idx: usize, sp: &'static Special, hooks: &mut impl MatchHooks) {
        // if (this.phase === 'ko') return;
        if self.phase == "ko" {
            return;
        }
        // const o = this.f[f.side === 1 ? 1 : 0]; — side is 1-based.
        let o_idx = if self.f[f_idx].side == 1 { 1 } else { 0 };
        // if (Math.abs(o.z - f.z) >= MELEE_DEPTH || Math.abs(o.x - f.x) > (sp.range ?? 1)
        //     || !o.grounded || o.invuln > 0
        //     || ['knockdown', 'down', 'getup', 'ko'].includes(o.state)) return;
        {
            let f = &self.f[f_idx];
            let o = &self.f[o_idx];
            if (o.z - f.z).abs() >= data::MELEE_DEPTH
                || (o.x - f.x).abs() > sp.range.unwrap_or(1.0)
                || !o.grounded()
                || o.invuln() > 0.0
                || matches!(o.state, State::Knockdown | State::Down | State::Getup | State::Ko)
            {
                return;
            }
        }
        // const dmg = sp.dmg * f.dmgMul() / o.def.stats.defense;
        // (sp.dmg is Some for both grab specials; undefined would poison dmg
        // to NaN in JS — the probe/gate always sets it, counterStrike precedent.)
        let dmg = {
            let power = self.f[f_idx].dmg_mul();
            let defense = self.f[o_idx].def.stats.defense;
            sp.dmg.unwrap_or(0.0) * power / defense
        };
        // o.hp = Math.max(0, o.hp - dmg); o.flash = 6;
        {
            let o = &mut self.f[o_idx];
            o.hp = (o.hp - dmg).max(0.0);
            o.flash = 6.0;
        }
        if sp.id == iuchiban::HEARTLESS_GRASP.id {
            let stolen = std::mem::take(&mut self.f[o_idx].rage);
            self.f[o_idx].rage_t = 0.0;
            if stolen > 0.0 {
                self.gain_rage(f_idx, stolen, hooks);
            }
        }
        // if (sp.drain) f.heal(dmg * sp.drain); — JS truthiness: undefined/0/NaN skip.
        if let Some(drain) = sp.drain {
            if drain != 0.0 && !drain.is_nan() {
                self.f[f_idx].heal(dmg * drain, &mut NoopHooks);
            }
        }
        // this.popup(o, sp.name, sp.color ?? 0xffffff);
        let (o_side, o_id, f_id) = {
            let o = &self.f[o_idx];
            (o.side, o.def.id, self.f[f_idx].def.id)
        };
        hooks.popup(o_side, sp.name, sp.color.unwrap_or(0xffffff));
        // this.fx.sparks(...) — render-only; audio.sfx('slam'); this.shake(10); this.hitstop = 12;
        hooks.sfx("slam");
        self.shake(10.0);
        self.hitstop = 12.0;
        // if (o.hp <= 0) return this.ko(f, o, { name: sp.id }); — the literal
        // carries only the name; ko reads launch/super (both falsy on JS
        // undefined) and Move::blank mirrors them (fighter.rs:383).
        if self.f[o_idx].hp <= 0.0 {
            let blank = Move::blank(sp.id);
            self.ko(f_idx, o_idx, Some(&blank), hooks);
            return;
        }
        // o.move = null; o.state = 'knockdown'; o.sf = 0; o.vy = 6/60; o.vx = f.facing * 2/60;
        // o.x = f.x + f.facing * 0.6; o.z = f.z; — f's fields read first (borrow split).
        let (f_facing, f_x, f_z) = {
            let f = &self.f[f_idx];
            (f.facing, f.x, f.z)
        };
        {
            let o = &mut self.f[o_idx];
            o.move_ = None;
            o.state = State::Knockdown;
            o.sf = 0.0;
            o.vy = 6.0 / 60.0;
            o.vx = f_facing * 2.0 / 60.0;
            o.x = f_x + f_facing * 0.6;
            o.z = f_z;
        }
        // this.emit('hit', { attacker, defender, dmg: Math.round(dmg), move: sp.id });
        hooks.emit(EmitPayload::Hit {
            attacker: f_id.to_string(),
            defender: o_id.to_string(),
            dmg: jsmath::js_round(dmg),
            move_name: Some(sp.id.to_string()),
            is_super: None,
            counter: None,
        });
    }

    // --- P9b: projectile spawn (game.js:550-568) ---------------------------

    /// `spawnProjectile(owner, P, s, isSuper, returnWeapon)` (game.js:550-568).
    ///
    /// `pick` (game.js:18) is PURE — `pick(P.speed, s)` is the strength-tier
    /// selector and draws zero rng, so this method draws nothing from the
    /// shared stream (the spawn vectors pin rng 1→1). The strength index
    /// mirrors [`Fighter::pick_dist`]'s precedent (fighter.rs:1774): JS
    /// `Math.min(s, len - 1)` with integer-valued s upstream (AI specials
    /// 1..3, super path 2); a fractional s would index undefined in JS —
    /// unreachable by construction. `count` is integer-valued in the roster
    /// (shuriken: 3); the `as usize` truncation diverges from JS only on
    /// fractional counts the generator cannot produce.
    ///
    /// The `sfx(releaseSound(P.kind))` (:567) fires OUTSIDE the count loop:
    /// one sfx per spawn call, not per projectile (the shuriken vector pins
    /// it — 3 projectiles, 1 call).
    ///
    /// Dropped as render-only (see [`Projectile`]): `p.mesh` (:561),
    /// `fx.dressProjectile` (:562) and the `scale.x = -1` flip (:563). The
    /// `sourceMove`/`returnWeapon` FIELDS are absent; the returnWeapon
    /// ARGUMENT still drives the one sim write (:566 `owner.hidden = false`).
    pub fn spawn_projectile(
        &mut self,
        owner_idx: usize,
        p: &Proj,
        strength: f64,
        is_super: bool,
        return_weapon: bool,
        hooks: &mut impl MatchHooks,
    ) {
        // Disjoint field borrows (projectiles list + owner fighter) so the
        // P6e SimMatchHooks adapter — which runs WHILE `update` holds the
        // fighter borrow — routes through the same construction code.
        let Self { projectiles, f, .. } = self;
        Self::spawn_projectile_into(
            hooks,
            projectiles,
            &mut f[owner_idx],
            owner_idx,
            p,
            strength,
            is_super,
            return_weapon,
        );
    }

    /// game.js:550-567 — the projectile construction loop, split out of
    /// [`Match::spawn_projectile`] (single source of truth; the P6e
    /// [`SimMatchHooks::spawn_projectile`] calls it with the adapter's field
    /// references and the owner fighter `update` passed to the hook).
    fn spawn_projectile_into(
        hooks: &mut impl MatchHooks,
        projectiles: &mut Vec<Projectile>,
        owner: &mut Fighter,
        owner_idx: usize,
        p: &Proj,
        strength: f64,
        is_super: bool,
        return_weapon: bool,
    ) {
        // const count = P.count ?? 1;  (game.js:551)
        let count = p.count.unwrap_or(1.0);
        // Owner reads are hoisted: the loop never mutates the owner, so
        // reading once is observationally identical to the JS per-iteration
        // reads (and avoids holding a & borrow across the &mut push).
        // (game.js:556-557: x = owner.x + owner.facing * 0.6; z = owner.z)
        let (ox, oy, oz, ofacing) = {
            let o = &*owner;
            (o.x, o.y, o.z, o.facing)
        };
        // owner.scale — get scale() (fighter.js:54) = combatScale(def.id).
        let oscale = owner.scale();
        // for (let i = 0; i < count; i++) {  (game.js:552)
        for i in 0..count as usize {
            // const speed = pick(P.speed, s) / 60;  (game.js:553)
            let speed = p.speed[strength.clamp(0.0, 2.0) as usize] / 60.0;
            // const y = P.ground ? 0.35 : (owner.y + 1.2 * owner.scale) +
            //   (count > 1 ? (i - (count - 1) / 2) * P.spread : 0);  (:554)
            // count/spread are shuriken-only (model.rs:89-92) and the roster
            // always pairs them, so unwrap_or(0.0) diverges from JS NaN only
            // on inputs the generator cannot produce.
            let y = if p.ground {
                0.35
            } else {
                (oy + 1.2 * oscale)
                    + if count > 1.0 {
                        (i as f64 - (count - 1.0) / 2.0) * p.spread.unwrap_or(0.0)
                    } else {
                        0.0
                    }
            };
            // const p = { ... move: {...} };  (game.js:555-560). The
            // synthesized move carries NO effect — hit reads
            // `m.effect || proj?.effect` (:411), so the PROJECTILE is the
            // effect carrier on this path. `def` stays None: the JS
            // `def: { color: P.color }` has only render-only readers (hit
            // sparks/puff); the projectile keeps its own `color`.
            // startup/active/recovery/total stay 0.0 — absent in the JS
            // literal and unread on this path (trainFrames' `m.total` is
            // training-only, P10e); `strength` stays 0.0 ≡ JS undefined.
            let mut mv = Move::blank(p.kind);
            mv.dmg = p.dmg;
            mv.hits = p.hits.unwrap_or(1.0);
            mv.guard = if p.low { "low" } else { "mid" };
            mv.hs = Some(20.0);
            mv.bs = Some(14.0);
            mv.push = Some(1.0);
            mv.stop = if is_super { 12.0 } else { 8.0 };
            mv.knock = is_super || p.dmg >= 90.0;
            mv.special = true;
            mv.super_move = is_super;
            // this.projectiles.push(p);  (game.js:564 — field order mirrors
            // the JS literal :556-559)
            projectiles.push(Projectile {
                owner: owner_idx,
                z: oz,
                x: ox + ofacing * 0.6,
                y,
                vx: ofacing * speed,
                vy: if p.arc { 5.5 / 60.0 } else { 0.0 },
                kind: p.kind,
                dmg: p.dmg,
                hits: p.hits.unwrap_or(1.0),
                hit_count: 0.0,
                cd: 0.0,
                life: p.life * 60.0,
                size: p.size,
                ground: p.ground,
                low: p.low,
                arc: p.arc,
                effect: p.effect,
                color: p.color,
                super_move: is_super,
                dead: false,
                move_: mv,
            });
        }
        // if (returnWeapon) owner.hidden = false;  (game.js:566 — hidden is
        // recorded (record-sim.mjs:148); nothing in the sim ever sets it
        // true, so the probe seeds it to make the write observable.)
        if return_weapon {
            owner.hidden = false;
        }
        // this.audio.sfx(releaseSound(P.kind));  (game.js:567 — outside the
        // loop; audio.js:5-10 RELEASES table, 'throw' fallback.)
        hooks.sfx(release_sound(p.kind));
    }

    // --- P9: projectile update + pillars (game.js:569-613) -----------------

    /// `updateProjectiles()` (game.js:569-595) — the per-tick projectile
    /// machine: motion, arc gravity + ground impact, the life/cd countdowns,
    /// the contact scan against the opponent, the out-of-bounds/life-expiry
    /// death marks, then the pairwise cancel pass and the dead filter.
    /// Fidelity notes:
    ///   - The render-only reads are dropped: mesh position/spin (:573-574),
    ///     projTrail (:575), the ground sparks (:571) and the cancel sparks
    ///     (:589); the filter's mesh dispose (:594) too.
    ///   - The cancel pass iterates the LIVE list in order, ordered pairs
    ///     (i != j), and skips pairs either side is already dead — including
    ///     death marks from this same pass, so a third overlapping shot can
    ///     survive a 2-shot cancel (the JS `p !== q && !p.dead && !q.dead`
    ///     guard reads the marks as it goes).
    ///   - The contact scan re-resolves the target BY SIDE every tick
    ///     (:576) and reads the hurtbox live; p.z is frozen at spawn. The
    ///     hurtbox read is a pure state computation (fighter.js hurtbox), so
    ///     hoisting it ahead of the short-circuited condition is
    ///     observationally identical (same discipline as spawn_projectile's
    ///     hoisted owner reads).
    ///   - hitstop/hit presentation all ride [`Match::hit`] (:580) — the
    ///     projectile's synthesized move clone ends the borrow exactly like
    ///     the melee/grasp paths.
    pub fn update_projectiles(&mut self, hooks: &mut impl MatchHooks) {
        // for (const p of this.projectiles) {  (game.js:570)
        for i in 0..self.projectiles.len() {
            // p.x += p.vx; if (p.arc) { p.vy += -18/3600; p.y += p.vy;
            //   if (p.y <= 0.15) { p.life = 0; fx.sparks(...);
            //     if (p.effect?.poison) this.puff(p); } }  (:571)
            self.projectiles[i].x += self.projectiles[i].vx;
            if self.projectiles[i].arc {
                self.projectiles[i].vy += -18.0 / 3600.0;
                self.projectiles[i].y += self.projectiles[i].vy;
                if self.projectiles[i].y <= 0.15 {
                    self.projectiles[i].life = 0.0;
                    // fx.sparks — render-only. The poison check is JS
                    // truthiness: undefined/0/NaN skip (roster values are
                    // 5/3, so the NaN arm is belt-and-suspenders, same
                    // discipline as try_grasp's drain).
                    let poison = self.projectiles[i].effect.and_then(|e| e.poison);
                    if poison.is_some_and(|v| v != 0.0 && !v.is_nan()) {
                        self.puff();
                    }
                }
            }
            // p.life--; if (p.cd > 0) p.cd--;  (:572)
            self.projectiles[i].life -= 1.0;
            if self.projectiles[i].cd > 0.0 {
                self.projectiles[i].cd -= 1.0;
            }
            // (:573-575 mesh position / shuriken spin / projTrail — render-only)
            // const target = this.f[p.owner.side === 1 ? 1 : 0];  (:576)
            let owner_idx = self.projectiles[i].owner;
            let target = if self.f[owner_idx].side == 1 { 1 } else { 0 };
            // const hb = { x0: p.x - p.size, ... };  (:577 — post-motion box)
            let (px, py, pz, size, cd) = {
                let p = &self.projectiles[i];
                (p.x, p.y, p.z, p.size, p.cd)
            };
            let hb = Box2 {
                x0: px - size,
                x1: px + size,
                y0: py - size,
                y1: py + size,
            };
            let hurt = self.f[target].hurtbox(None);
            // if (p.cd <= 0 && |p.z - target.z| < p.size + .25 && overlap(...))
            // { p.hitCount++; p.cd = 6; hit(...); if (hitCount >= hits) dead }
            // (:578-582 — the ledger writes land BEFORE hit, the exhaustion
            // check AFTER, whatever hit did internally)
            if cd <= 0.0 && (pz - self.f[target].z).abs() < size + 0.25 && overlap(&hb, hurt.as_ref()) {
                self.projectiles[i].hit_count += 1.0;
                self.projectiles[i].cd = 6.0;
                let mv = self.projectiles[i].move_.clone();
                self.hit(owner_idx, target, &mv, Some(ProjArg::List(i)), hooks);
                if self.projectiles[i].hit_count >= self.projectiles[i].hits {
                    self.projectiles[i].dead = true;
                }
            }
            // if (|p.x| > STAGE_HALF + 3 || p.life <= 0) p.dead = true;  (:583)
            if self.projectiles[i].x.abs() > data::STAGE_HALF + 3.0 || self.projectiles[i].life <= 0.0 {
                self.projectiles[i].dead = true;
            }
        }
        // projectiles cancel each other  (:585-593)
        let n = self.projectiles.len();
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue; // p !== q — identity, and the list holds distinct records
                }
                let clash = {
                    let (p, q) = (&self.projectiles[i], &self.projectiles[j]);
                    !p.dead
                        && !q.dead
                        && p.owner != q.owner
                        && (p.z - q.z).abs() < p.size + q.size
                        && (p.x - q.x).abs() < p.size + q.size
                        && (p.y - q.y).abs() < 0.8
                };
                if !clash {
                    continue;
                }
                // :588 — the super eats the non-super; equal class, both die.
                let (si, sj) = (self.projectiles[i].super_move, self.projectiles[j].super_move);
                if si && !sj {
                    self.projectiles[j].dead = true;
                } else if sj && !si {
                    self.projectiles[i].dead = true;
                } else {
                    self.projectiles[i].dead = true;
                    self.projectiles[j].dead = true;
                }
                // (:589 fx.sparks — render-only)
                // :590-591 — both sides are real projectiles, so the kind
                // table (audio.js:22-28) is total; the sfx volume args
                // (0, .66) are never recorded.
                let mi = attack_material_projectile(self.projectiles[i].kind);
                let mj = attack_material_projectile(self.projectiles[j].kind);
                let name = if mi == "element" || mj == "element" {
                    "impactDust"
                } else if mi == "edge" || mj == "edge" {
                    "block"
                } else {
                    "woodGuard"
                };
                hooks.sfx(name);
            }
        }
        // this.projectiles = this.projectiles.filter(p => !p.dead);  (:594 —
        // the mesh dispose inside is render-only)
        self.projectiles.retain(|p| !p.dead);
    }

    /// `puff(p)` (game.js:596) — the poison-arc ground burst. Every emitted
    /// value goes to fx.norm (render-only), but JS evaluates TWO rng draws
    /// per particle before the call — 40 draws per puff — so the stream
    /// advance is sim-observable (ADR-007) even though no value enters sim
    /// state. The port advances the stream identically, two draws per
    /// particle, in source order.
    fn puff(&mut self) {
        for _ in 0..20 {
            self.rng.next();
            self.rng.next();
        }
    }

    /// `spawnPillar(owner, sp)` (game.js:597-602). fx.warn is render-only;
    /// the sim effect is the frozen record — x/z are the TARGET's position
    /// at spawn (the target re-resolves BY SIDE, live, at fire time), and
    /// `t` counts down from the special's delay. `t: sp.delay` — the
    /// roster's only pillar special (taint) always carries delay; the
    /// unwrap_or(NAN) mirrors JS undefined faithfully (--NaN never === 0,
    /// and NaN > 0 filters the pillar out on the first tick).
    pub fn spawn_pillar(&mut self, owner_idx: usize, sp: &'static Special) {
        let target = if self.f[owner_idx].side == 1 { 1 } else { 0 };
        // The pillar fires at the TARGET's live position (game.js:604-605).
        let (tx, tz) = (self.f[target].x, self.f[target].z);
        Self::push_pillar(&mut self.pillars, owner_idx, tx, tz, sp);
    }

    /// game.js:603-607 — the pillar record push, split out so the P6e
    /// [`SimMatchHooks::spawn_pillar`] (which holds the opponent by reference,
    /// not by index) routes through the same code.
    fn push_pillar(
        pillars: &mut Vec<Pillar>,
        owner_idx: usize,
        tx: f64,
        tz: f64,
        sp: &'static Special,
    ) {
        pillars.push(Pillar {
            owner: owner_idx,
            x: tx,
            z: tz,
            t: sp.delay.unwrap_or(f64::NAN),
            sp,
        });
    }

    /// `updatePillars()` (game.js:603-613) — the countdown + fire pass.
    /// Fidelity notes:
    ///   - `--p.t === 0` is EXACT equality on the pre-decrement: the pillar
    ///     fires on the tick its counter reaches 0 and the `t > 0` filter
    ///     then removes it — one fire per pillar, never a second.
    ///   - fx.pillarMesh is render-only; sfx('pillar') + shake(5) fire in
    ///     source order on the fire tick only (shake is max-based, so a
    ///     stronger existing kick survives).
    ///   - The collision box is the pillar's FROZEN x with a live target:
    ///     |p.z - target.z| < .8 (strict) and the 1.1 x 2.2 box against the
    ///     target's live hurtbox.
    ///   - The hit literal (game.js:609) carries no startup/active/recovery
    ///     (Move::blank 0.0 — unread on this path, trainFrames is P10e) and
    ///     `def: { color }` stays None (render-only readers, same
    ///     classification as spawn_projectile's synthesized move). sp.dmg's
    ///     unwrap_or(0.0) follows the try_grasp precedent — taint always
    ///     carries dmg 95.
    ///   - The proj argument is the bare { x, y: 1, vx: 0 } literal —
    ///     [`ProjArg::Bare`] (y unread); direction reads x - vx, material is
    ///     'element', and the razor evasion's dead-mark is a no-op.
    pub fn update_pillars(&mut self, hooks: &mut impl MatchHooks) {
        // for (const p of this.pillars) { if (--p.t === 0) { ... } }  (:604-605)
        for i in 0..self.pillars.len() {
            // Hoist the frozen record reads; t mutates in place.
            let (owner_idx, px, pz, sp) = {
                let p = &self.pillars[i];
                (p.owner, p.x, p.z, p.sp)
            };
            self.pillars[i].t -= 1.0;
            if self.pillars[i].t == 0.0 {
                // fx.pillarMesh — render-only (:606).
                hooks.sfx("pillar");
                self.shake(5.0);
                // const target = this.f[p.owner.side === 1 ? 1 : 0];  (:607 —
                // re-resolved LIVE at fire time)
                let target = if self.f[owner_idx].side == 1 { 1 } else { 0 };
                // if (|p.z - target.z| < .8 && overlap({x0: p.x - 0.55,
                //   x1: p.x + 0.55, y0: 0, y1: 2.2}, target.hurtbox()))
                //   this.hit(..., { x: p.x, y: 1, vx: 0 });  (:608-609)
                let pillar_box = Box2 {
                    x0: px - 0.55,
                    x1: px + 0.55,
                    y0: 0.0,
                    y1: 2.2,
                };
                let hurt = self.f[target].hurtbox(None);
                if (pz - self.f[target].z).abs() < 0.8 && overlap(&pillar_box, hurt.as_ref()) {
                    let mut mv = Move::blank(sp.id);
                    mv.dmg = sp.dmg.unwrap_or(0.0);
                    mv.hits = 1.0;
                    mv.guard = "mid";
                    mv.hs = Some(22.0);
                    mv.bs = Some(14.0);
                    mv.push = Some(0.5);
                    mv.stop = 10.0;
                    mv.knock = true;
                    mv.launch = true;
                    mv.special = true;
                    self.hit(owner_idx, target, &mv, Some(ProjArg::Bare { x: px, vx: 0.0 }), hooks);
                }
            }
        }
        // this.pillars = this.pillars.filter(p => p.t > 0);  (:612 — fired
        // pillars (t 0) and NaN-delay pillars both drop out)
        self.pillars.retain(|p| p.t > 0.0);
    }

    // ------------------------------------------------------------- P7: hit

    // `hit(att, def, m, proj = null)` (game.js:336-439) — the single damage
    // resolution leaf. Every landed contact in the game funnels through it:
    // resolveHits' melee scan (P6e), updateProjectiles' projectile contacts
    // (the update leaf), updatePillars' lane strike (the pillar leaf),
    // updateGrasp's throw release and tryGrab (P8). Callers pass the move by
    // reference — melee paths clone `att.move_`, projectile paths clone
    // `projectiles[i].move_` (JS passes the live objects; hit itself never
    // mutates the move). `proj` is a [`ProjArg`] — JS passes the live object,
    // which is either a member of `self.projectiles` (the List variant: an
    // index, this port's identity pattern — Grasp, Drop and Projectile.owner
    // all work the same way; :349's `proj.dead = true` mutates through the
    // index) or the pillar's anonymous bare literal (game.js:609 — the Bare
    // variant, whose dead-mark hits a discarded object).
    //
    // The ONE rng draw is the evade-buff roll (:350), short-circuited by
    // !toss, a non-taunt state, a live evade buff (t > 0) and a non-super
    // move; every other path draws nothing (the hurt voice uses audio.js's
    // internal Math.random, which the record harness stubs out and which
    // never touches Match.rng).
    //
    // Emits: Block (:369, new variant), the armored 3-key Hit (:419 — RAW
    // dmg, early return, the victim keeps its state), and the main 5-key Hit
    // (:438 — ROUNDED dmg + move + super). ko/counter_strike emit their own
    // payloads from inside.
    //
    // Dropped as render-only (documented at each site): pos (:341),
    // fx.sparks/impact/blood (:357/:363/:385-386), the bladed computation
    // (:384 — feeds fx only), sprites/hasPlates/'armorHit' (:389-392 — the
    // record harness stubs sprites empty, so the oracle never fires the plate
    // sound), dmgTaken/burst/wearDamage (:395-405 — not modeled), rumble
    // (:408-409), visualHitRole/visualHeadHit (:426/:429 — not modeled),
    // hud.comboCount/callout (:434-437 — the first_blood STATE write is kept,
    // the callouts are not), ai.noteBlock (:367 — P11); both trainFrames
    // calls (:368/:431) ARE wired (P10e — `!proj` guarded; train is null
    // outside training, so they no-op in every non-training replay). The sfx
    // VOLUME argument (:391) is audio-internal and
    // never recorded. `hitShake` IS kept (fighter.rs:507 — "set by shakeHit").
    //
    // Fidelity notes: `m.stop` is a plain f64 — JS's `?? 8` fallback (:406)
    // is baked into move construction (the P5 move gates pin it); a blank
    // move's 0.0 is a test placeholder and blank moves are never hit sources.
    // Math.max's NaN semantics diverge from Rust's f64::max (JS Math.max(2,
    // NaN) = NaN vs Rust 2.0.max(NaN)… Rust ignores NaN), but damage_of is
    // finite by construction (coalesced dmg/hits, finite stats) so the
    // divergence is unreachable.
    pub fn hit(&mut self, att: usize, def: usize, m: &Move, proj: Option<ProjArg>, hooks: &mut impl MatchHooks) {
        // :337 `if (!m || this.phase === 'ko') return;` — m is a &Move (cannot
        // be null); the phase guard is the live half.
        if self.phase == "ko" {
            return;
        }
        // :338 wasHurt — feeds the match-level combo bookkeeping (:433) and the
        // deferred trainFrames calls (:368/:431).
        let was_hurt = matches!(
            self.f[def].state,
            State::Hitstun | State::Knockdown | State::Stunned
        );
        // :339 `const toss = !proj && !!m.graspRelease;`
        let toss = proj.is_none() && m.grasp_release.is_some();
        // :340 one landed hit per swing — the ledger below writes hitDoneFrame.
        if proj.is_none() && self.f[att].hit_done_frame == self.f[att].mf {
            return;
        }
        // :342-345 contact ledger: `if (!proj || att.move?.guard !== 'throw')`
        // — a lingering projectile has its own ledger and never spends the new
        // grab's catch. (`!proj` is `proj.is_none()`; the throw-guard clause
        // keeps writing for a None move via map_or's default.)
        if proj.is_none() || self.f[att].move_.as_ref().map_or(true, |am| am.guard != "throw") {
            self.f[att].hit_count += 1.0;
            self.f[att].last_hit_f = self.f[att].mf;
            self.f[att].hit_done_frame = self.f[att].mf;
        }
        // :346 `if (def.invulnAgainst(proj ? null : m) > 0 || def.state === 'ko') return;`
        // — invuln_against reads only the move NAME (fighter.js:76).
        if self.f[def].invuln_against(if proj.is_some() { None } else { Some(m.name) }) > 0.0
            || self.f[def].state == State::Ko
        {
            return;
        }
        // :348 counter stances (Razor's Edge, Kakita's First Stance, Wolf's
        // Bite, When the Veil Moves) — a bare counter eats the hit and strikes
        // back. JS calls counterStrike(def, att): the counter-Holder leads.
        if self.f[def].countering && proj.is_none() {
            self.counter_strike(def, att, hooks);
            return;
        }
        // :349 Razor additionally EVADES a live projectile (the move's def is
        // the counter special; id 'razor' — natsuko, roster.js:31). The bare
        // pillar literal (game.js:609) takes the same popup+return; its
        // `proj.dead = true` marks a discarded object — nothing to mark.
        if let Some(parg) = proj {
            if self.f[def].countering
                && self.f[def].move_.as_ref().and_then(|mv| mv.def).is_some_and(|sp| sp.id == "razor")
            {
                let def_side = self.f[def].side;
                hooks.popup(def_side, "Evaded", 0xffffff);
                if let ProjArg::List(pi) = parg {
                    self.projectiles[pi].dead = true;
                }
                return;
            }
        }
        // :350 the evade-buff roll — THE ONLY rng DRAW in hit. JS short-circuits:
        // the draw happens only when !toss, the defender is not taunting, the
        // evade buff is live and the move is not a super.
        if !toss && self.f[def].state != State::Taunt && !m.super_move {
            let evade_mag = self.f[def].buff(BuffKind::Evade).map(|b| b.mag);
            if let Some(mag) = evade_mag {
                let roll = self.rng.next();
                if roll < mag {
                    let def_side = self.f[def].side;
                    hooks.popup(def_side, "Evade!", 0xffffff);
                    self.f[def].afterimage = 12.0;
                    return;
                }
            }
        }
        // :351 `Math.sign(def.x - (proj ? proj.x - proj.vx : att.x)) || att.facing`
        // — Math.sign's 0 AND NaN both fall through to att.facing (JS `||`).
        // NOTE: do NOT use f64::signum() here — on this toolchain
        // signum(+0.0) == 1.0 (verified via rustc 1.100.1 control), while JS
        // Math.sign(±0) is ±0 → falsy → the facing fallback. Comparisons put
        // ±0.0 and NaN on the fallback branch exactly like the JS `||`.
        let gap = match proj {
            Some(ProjArg::List(pi)) => {
                let p = &self.projectiles[pi];
                self.f[def].x - (p.x - p.vx)
            }
            Some(ProjArg::Bare { x, vx }) => self.f[def].x - (x - vx),
            None => self.f[def].x - self.f[att].x,
        };
        let dir = if gap > 0.0 {
            1.0
        } else if gap < 0.0 {
            -1.0
        } else {
            self.f[att].facing
        };
        // :352 material — the projectile branch is a pure function of kind
        // (audio.js:22-28); the move branch reads att (audio.js:29-34). The
        // kind-less pillar literal falls through every list (audio.js:23-26)
        // to the 'element' return (:27).
        let material = match proj {
            Some(ProjArg::List(pi)) => attack_material_projectile(self.projectiles[pi].kind),
            Some(ProjArg::Bare { .. }) => "element",
            None => attack_material(&self.f[att], m),
        };
        // ---- :354-371 GUARD BRANCH ----
        if self.f[def].blocking(m.guard) && !m.unblockable {
            // :355-359 guard break: the guard explodes — neutral, stunned 45,
            // popup, 'break' sfx, hitstop 10 — and NO damage, NO block emit.
            if m.guard_break {
                self.f[def].to_neutral();
                self.f[def].state = State::Stunned;
                self.f[def].stun = 45.0;
                let def_side = self.f[def].side;
                hooks.popup(def_side, "Guard Break!", 0xffd34a);
                // fx.sparks (:357) — render-only.
                hooks.sfx("break");
                self.hitstop = 10.0;
                return;
            }
            // :360 blockstun + pushback.
            let bs = m.bs.unwrap_or(12.0);
            let push = m.push.unwrap_or(0.8);
            self.f[def].state = State::Blockstun;
            self.f[def].sf = 0.0;
            self.f[def].stun = bs;
            self.f[def].vx = dir * push * 4.0 / 60.0;
            // :361 chip: specials and supers chip through the guard (hurtRaw
            // floors at 1 — chip can never kill, fighter.js:428).
            if m.special || m.super_move {
                let chip = (self.damage_of(&self.f[att], &self.f[def], m) * 0.12).max(2.0);
                self.f[def].hurt_raw(chip);
            }
            // :362 blocking builds rage.
            self.f[def].rage = (self.f[def].rage + 2.0).min(100.0);
            // :363 fx.impact — render-only. :364 shakeHit (fighter.rs:507).
            self.f[def].hit_shake = self.f[def].hit_shake.max(4.0);
            // :365 guard sfx + hitstop floor.
            let gs = guard_sound(material, self.f[def].disarmed, self.f[def].def.weapon);
            hooks.sfx(gs);
            self.hitstop = self.hitstop.max(5.0);
            // :366 the attacker recoils on a blocked MELEE hit.
            if self.f[att].state == State::Attack && proj.is_none() {
                let att_facing = self.f[att].facing;
                self.f[att].vx = -att_facing * 1.5 / 60.0;
            }
            // :367 `for (const ai of this.ai) ai?.noteBlock?.(def);`
            for a in self.ai.iter_mut().flatten() {
                a.note_block(def);
            }
            // :368 `if (!proj) this.trainFrames(att, def, m, true, 0, wasHurt);`
            // (P10e) — AFTER the blockstun+bs write (:360), so adv reads the
            // post-reaction stun.
            if proj.is_none() {
                self.train_frames(att, def, Some(m), true, 0.0, was_hurt);
            }
            // :369 the block emit.
            hooks.emit(EmitPayload::Block {
                attacker: self.f[att].def.id.to_string(),
                defender: self.f[def].def.id.to_string(),
            });
            return;
        }
        // ---- :373-438 DAMAGE BRANCH ----
        // :373-375 counter hit: the defender was caught in its own startup.
        let mut dmg = self.damage_of(&self.f[att], &self.f[def], m);
        let counter_hit = self.f[def].state == State::Attack
            && self.f[def].mf <= self.f[def].move_.as_ref().map_or(0.0, |dm| dm.startup);
        if counter_hit {
            dmg *= 1.25;
        }
        // :376-377 armored: the armor buff, or an armor move inside its own
        // window. Only the BUFF magnitude multiplies the damage.
        let armor_mag = self.f[def].buff(BuffKind::Armor).map(|b| b.mag);
        let armored = !toss
            && (armor_mag.is_some()
                || (self.f[def].state == State::Attack
                    && self
                        .f[def]
                        .move_
                        .as_ref()
                        .is_some_and(|dm| dm.armor && self.f[def].mf <= dm.startup + dm.active)));
        if armored {
            if let Some(mag) = armor_mag {
                dmg *= mag;
            }
        }
        // :378-381 damage, flash, combo, rage.
        self.f[def].hp = (self.f[def].hp - dmg).max(0.0);
        self.f[def].flash = 4.0;
        self.f[def].combo += 1.0;
        self.gain_rage(def, dmg * 0.3, hooks);
        // :383 heavy: move flag, super, or raw damage past 120.
        let heavy = m.heavy || m.super_move || dmg > 120.0;
        // :384-386 bladed + fx.impact/fx.blood — render-only.
        // :387 camera punch (the field exists; ko/clash write it too).
        let p_floor = if heavy { 1.0 } else { 0.35 };
        self.punch = self.punch.max(p_floor);
        // :388 shakeHit.
        self.f[def].hit_shake = self.f[def].hit_shake.max(if heavy { 10.0 } else { 6.0 });
        // :389-392 sprites/hasPlates/'armorHit' sfx — render layer; the record
        // harness stubs sprites empty, so the oracle never fires the plate
        // sound and the port models neither.
        // :391 impact sfx — the volume argument (0.42 for elemental projectile
        // hits) is audio-internal and never recorded. impact_sound maps every
        // material the two branches produce, so the None arm is unreachable
        // (sound.rs:118-120); JS would call sfx(undefined) (silence) there.
        let mask = m.mask_index(self.f[att].mf);
        let mask_weapon = mask.zip(m.mask_weapons).map(|(index, weapons)| weapons[index]);
        let impact_material = mask_weapon.map_or(material, weapon_material);
        if let Some(name) = impact_sound(impact_material, heavy, armored && mask.is_none()) {
            hooks.sfx(name);
        }
        // :393 hurt voice — hp is POST-damage; a lethal hit stays silent.
        if self.f[def].hp > 0.0 {
            let voice_id = self.f[def].def.id;
            let voice_side = self.f[def].side;
            let chance = if heavy { 0.9 } else { 0.45 };
            hooks.voice(voice_id, "hurt", voice_side, chance, None);
        }
        // :395-405 dmgTaken / burst / wearDamage — render-only, not modeled.
        // :406 hitstop: move stop + heavy + counter bonuses.
        let stop_add = m.stop + (if heavy { 6.0 } else { 0.0 }) + (if counter_hit { 4.0 } else { 0.0 });
        self.hitstop = self.hitstop.max(stop_add);
        // :407 heavy presentation: shake + HUD flash (both recorded).
        if heavy {
            let n = if m.super_move { 14.0 } else { 8.0 };
            self.shake(n);
            let fl = if m.super_move { 0.7 } else { 0.35 };
            hooks.flash(fl);
        }
        // :408-409 input.rumble — input plumbing, not modeled.
        // :411-414 effects: the move's effect wins; a projectile's effect is
        // the fallback (the synthesized projectile move carries none; the
        // bare pillar literal carries none either).
        let eff = m.effect.or(match proj {
            Some(ProjArg::List(pi)) => self.projectiles[pi].effect,
            _ => None,
        });
        if let Some(e) = eff {
            if let Some(poison) = e.poison {
                self.f[def].set_buff(BuffKind::Poison, Buff { t: poison, mag: 1.0 });
            }
            if let Some(blind) = e.blind {
                self.f[def].set_buff(BuffKind::Blind, Buff { t: blind, mag: 1.0 });
                let def_side = self.f[def].side;
                hooks.popup(def_side, "Blinded", 0xffffff);
            }
            if let Some(text) = e.text {
                let def_side = self.f[def].side;
                hooks.popup(def_side, text, 0xffd34a);
            }
        }
        // :416 a landed super disarms (Samurai Shodown weapon break) — unarmed
        // fighters keep their weapons, disarmed fighters are skipped, and a
        // KO (hp 0) skips it (the ko path owns the body).
        if m.super_move
            && self.f[def].def.weapon != "fists"
            && !self.f[def].disarmed
            && self.f[def].hp > 0.0
        {
            self.disarm(def, hooks);
        }
        // :417 a landed hit breaks an active grasp unless the victim was
        // armored (armor holds the grab; supers and lethal hits still break).
        if self.grasp.is_some() && (!armored || m.super_move || self.f[def].hp <= 0.0) {
            self.break_grasp();
        }
        // :418 the killing blow.
        if self.f[def].hp <= 0.0 {
            self.ko(att, def, Some(m), hooks);
            return;
        }
        // :419 the armored emit: the bare 3-key payload with RAW dmg, and the
        // victim keeps its state (no move clear, no hitstun — armor absorbs
        // the reaction).
        if armored && !m.super_move && self.f[def].state != State::Taunt {
            hooks.emit(EmitPayload::Hit {
                attacker: self.f[att].def.id.to_string(),
                defender: self.f[def].def.id.to_string(),
                dmg,
                move_name: None,
                is_super: None,
                counter: None,
            });
            return;
        }
        // :420-421 the reaction strip: move + counter stance cleared; a pull
        // effect on a projectile yanks the victim to the attacker's face.
        self.f[def].move_ = None;
        self.f[def].countering = false;
        if eff.map_or(false, |e| e.pull.unwrap_or(false)) && proj.is_some() {
            let att_x = self.f[att].x;
            let att_facing = self.f[att].facing;
            let att_z = self.f[att].z;
            self.f[def].x = att_x + att_facing * 0.9;
            self.f[def].z = att_z;
        }
        // :422-430 the reaction state machine: stun effect > knockdown >
        // hitstun. JS's `eff?.stun` optional chain runs the chain even without
        // an effect (None falls to the else-if), mirrored by `eff.and_then`.
        let stun_eff = eff.and_then(|e| e.stun);
        if let Some(stun_ticks) = stun_eff {
            self.f[def].state = State::Stunned;
            self.f[def].stun = stun_ticks;
            self.f[def].sf = 0.0;
        } else if m.knock || m.launch || !self.f[def].grounded()
            || mask.map_or(heavy && m.special, |index| index + 1 == iuchiban::MASK_FRAMES.len())
        {
            self.f[def].state = State::Knockdown;
            self.f[def].sf = 0.0;
            let vy = if m.launch { 7.0 } else { 4.5 };
            self.f[def].vy = vy / 60.0;
            self.f[def].vx = dir * 3.2 / 60.0;
        } else {
            // :426 Store the presentation role when the defender enters hitstun.
            self.f[def].visual_hit_role = HitRole::derive(m.guard, heavy, proj.is_some());
            self.f[def].state = State::Hitstun;
            self.f[def].sf = 0.0;
            self.f[def].stun = m.hs.unwrap_or(16.0);
            self.f[def].vx = dir * m.push.unwrap_or(0.8) * 4.0 / 60.0;
        }
        // :431 `if (!proj) this.trainFrames(att, def, m, false, dmg, wasHurt);`
        // (P10e) — AFTER the reaction state machine (:423-427 above), so adv
        // reads the post-reaction stun; the ko (:418) and armored (:419)
        // early returns happen BEFORE this line — those hits never feed the
        // panel. train is null outside training (the methods guard).
        if proj.is_none() {
            self.train_frames(att, def, Some(m), false, dmg, was_hurt);
        }
        // :432-434 match-level combo bookkeeping (the HUD callout is render).
        let ci = (self.f[att].side - 1) as usize;
        self.combo[ci] = if was_hurt { self.combo[ci] + 1.0 } else { 1.0 };
        // :435-437 first blood / reversal / counter callouts — the callouts are
        // HUD (render) and reversalMove is not modeled; the first_blood STATE
        // write is kept (the field exists).
        if !self.first_blood {
            self.first_blood = true;
        }
        // :438 the main hit emit — dmg ROUNDS here (the armored site :419 does
        // not) and carries move + super.
        hooks.emit(EmitPayload::Hit {
            attacker: self.f[att].def.id.to_string(),
            defender: self.f[def].def.id.to_string(),
            dmg: dmg.round(),
            move_name: Some(m.name.to_string()),
            is_super: Some(m.super_move),
            counter: None,
        });
    }
    // ============================================================ P6e: the frame
    // `step()` (game.js:76-160) and its plumbing — readHumans (:182-193), the
    // held() latch closure (:82-93), resolveHits (:241-262), the startup-frame
    // contact loop (:136-137), and the sim-observable slice of render()
    // (:655-722, ported as [`Match::render_sync`]). Every leaf step() calls
    // (update/hit/grasp/projectiles/pillars/koStep/timeUp/train) landed and
    // gated in P4-P10; what lands here is the 60 Hz frame order itself.

    /// `readHumans()` (game.js:182-193) — one [`ReaderIntent`] per side.
    ///
    /// The AI branch (:185 `if (this.ai[i]) return null;`) is deferred to
    /// P11: until the AI slots exist no side is AI-driven, so both slots are
    /// human and the result is always `Some`. record-sim's input stub
    /// (record-sim.mjs:130) feeds constant-false presses / empty pads — the
    /// recorded app-cases drive the AI there, so the Rust u1-gate replay
    /// wires an AI-backed [`InputSource`] when P11 lands; the P6e gate
    /// scripts human intents through this same path.
    fn read_humans(&mut self, input: &mut impl InputSource) -> [Option<ReaderIntent>; 2] {
        let mut out: [Option<ReaderIntent>; 2] = [None, None];
        for i in 0..2 {
            // :185 `if (this.ai[i]) return null;` — a CPU side reads no pad.
            if self.ai[i].is_some() {
                continue;
            }
            let p = i as i32 + 1; // :186 `const p = i + 1;` (f.side)
            // :187 — the pressed map; construction order A,B,C,D,evade
            // mirrors the JS object literal (values are all that read()
            // consumes — no stub observes call order).
            let pressed = PressedButtons {
                a: input.pressed(p, "A"),
                b: input.pressed(p, "B"),
                c: input.pressed(p, "C"),
                d: input.pressed(p, "D"),
                evade: input.pressed(p, "evade"),
            };
            let raw = input.cur(p); // :188 `inp.cur[p]`
            let facing = self.f[i].facing;
            let grasped = self.f[i].state == State::Grasped;
            let mut ri = self.readers[i].read(&raw, &pressed, facing);
            // :189-190 — while held, the A edge is the ONLY legal button,
            // even inside a chord (the reader's own pick is replaced).
            if grasped && pressed.a {
                ri.intent.btn = Some("A");
            }
            out[i] = Some(ri);
        }
        out
    }

    /// The `held()` closure (game.js:82-93) — the latch pass that runs on
    /// every freeze/hitstop/slow early-return frame, ending in render()
    /// (:92 → [`Match::render_sync`]).
    fn held(&mut self, human: &[Option<ReaderIntent>; 2], hooks: &mut impl MatchHooks) {
        for i in 0..2 {
            // :84 — `if (this.grasp)` — Grasp is Copy: the snapshot ends
            // the borrow before the as_mut() writes below.
            if let Some(g) = self.grasp {
                // :85 — the attacker's 'C' edge re-latches the press intent.
                if i == g.att {
                    if let (Some(h), Some(gr)) = (human[i], self.grasp.as_mut()) {
                        if h.intent.btn == Some("C") {
                            gr.press = Some(h.intent);
                        }
                    }
                }
                // :86 — the defender's 'A' edge sets the break latch.
                if i == g.def {
                    if let (Some(h), Some(gr)) = (human[i], self.grasp.as_mut()) {
                        if h.intent.btn == Some("A") {
                            gr.break_press = true;
                        }
                    }
                }
                // :87 — never leak buttons pressed while attached into the
                // neutral buffer (the forEach `return`).
                continue;
            }
            // :89 — sample the neutral buffer.
            if let Some(h) = human[i] {
                self.f[i].sample_buttons(h.intent, true);
                // :90 — the evade latch freezes the intent for the dodge.
                if h.intent.evade && self.phase == "fight" {
                    self.f[i].frozen_evade = Some(h.intent);
                }
            }
        }
        // :92 — render(); the sim-observable slice is render_sync.
        self.render_sync(hooks);
    }

    /// game.js:114-118 — one frame's intent for a side. Outside the fight
    /// phase every side gets `{ x: 0 }` (:115 — [`Intent::nonfight`], the
    /// falsy-default projection). CPU sides never reach here in the fight
    /// phase: step() calls `AI::think` for them (:116) before falling back.
    fn frame_intent(fight: bool, h: Option<ReaderIntent>) -> Intent {
        if !fight {
            return Intent::nonfight();
        }
        match h {
            Some(ri) => ri.intent,
            None => unreachable!(
                "a fight-phase null human intent is a CPU side — step() routes those to AI::think"
            ),
        }
    }

    /// :244-245 — `att.isActive() && dz < (att.move.depthArc ?? MELEE_DEPTH)
    /// && overlap(att.hitbox(dz), def.hurtbox(att.move))`. `att.move` feeds
    /// hurtbox as the incoming-move NAME (invuln_against reads only
    /// `move?.name === 'trackingStrike'`).
    fn reaches(att: &Fighter, def: &Fighter, dz: f64) -> bool {
        if !att.is_active() {
            return false;
        }
        let depth_arc = att
            .move_
            .as_ref()
            .map_or(data::MELEE_DEPTH, |m| m.depth_arc.unwrap_or(data::MELEE_DEPTH));
        if !(dz < depth_arc) {
            return false;
        }
        let Some(hb) = att.hitbox(dz) else {
            return false;
        };
        let hurt = def.hurtbox(att.move_.as_ref().map(|m| m.name));
        overlap(&hb, hurt.as_ref())
    }

    /// `resolveHits()` (game.js:241-262) — the per-frame hit resolution.
    ///
    /// Both `reaches` verdicts (:246) are computed BEFORE any mutation, the
    /// grab family short-circuits (:249-254), the sword clash (:255-258)
    /// pre-empts trades, and b's counter-hit uses the :259 SNAPSHOT move
    /// with a LIVE state re-check (:261 — a's hit may have put b in
    /// hitstun/ko, clearing b.move_ but not the snapshot).
    pub fn resolve_hits(&mut self, hooks: &mut impl MatchHooks) {
        // :243 dz = Math.abs(a.z - b.z)
        let dz = (self.f[0].z - self.f[1].z).abs();
        // :244-246 — reaches(a, b) and reaches(b, a), both up front.
        let a_act = {
            let (a, b) = (&self.f[0], &self.f[1]);
            Self::reaches(a, b, dz)
        };
        let b_act = {
            let (a, b) = (&self.f[0], &self.f[1]);
            Self::reaches(b, a, dz)
        };
        // :248 — aGrab/bGrab: an active 'throw'.
        let a_grab = a_act && self.f[0].move_.as_ref().is_some_and(|m| m.name == "throw");
        let b_grab = b_act && self.f[1].move_.as_ref().is_some_and(|m| m.name == "throw");
        if a_grab || b_grab {
            // :250 — simultaneous grabs: both hands land, no grasp, no
            // winner picked by player slot.
            if a_grab && b_grab {
                self.f[0].hit_count += 1.0;
                self.f[1].hit_count += 1.0;
                return;
            }
            // :251 — a reaching grab is interrupted by b's strike.
            if a_grab && b_act {
                let m = self.f[1].move_.clone().expect("b_act ⇒ move");
                self.hit(1, 0, &m, None, hooks);
                return;
            }
            // :252 — mirror.
            if b_grab && a_act {
                let m = self.f[0].move_.clone().expect("a_act ⇒ move");
                self.hit(0, 1, &m, None, hooks);
                return;
            }
            // :253 — the clean catch: grabber/victim by who grabbed.
            if a_grab {
                self.catch_grasp(0, 1);
            } else {
                self.catch_grasp(1, 0);
            }
            return;
        }
        // :255-258 — sword clash: both armed attacks meet on the same frame.
        let clash = a_act
            && b_act
            && !self.f[0].disarmed
            && !self.f[1].disarmed
            && self.f[0].move_.as_ref().is_some_and(|m| m.normal)
            && self.f[1].move_.as_ref().is_some_and(|m| m.normal)
            && !self.f[0].move_.as_ref().is_some_and(|m| m.kick)
            && !self.f[1].move_.as_ref().is_some_and(|m| m.kick)
            && self.f[0].def.weapon != "fists"
            && self.f[1].def.weapon != "fists";
        if clash {
            // :257 return this.clash()
            self.clash(hooks);
            return;
        }
        // :259 — bMove = b.move: the SNAPSHOT (a's hit below may clear it).
        let b_move = self.f[1].move_.clone();
        // :260 — if (aAct) this.hit(a, b, a.move)
        if a_act {
            let m = self.f[0].move_.clone().expect("a_act ⇒ move");
            self.hit(0, 1, &m, None, hooks);
        }
        // :261 — if (bAct && bMove && b.state === 'attack') this.hit(b, a, bMove)
        // — bMove is the snapshot; the state re-check is LIVE.
        if b_act {
            if let Some(m) = &b_move {
                if self.f[1].state == State::Attack {
                    self.hit(1, 0, m, None, hooks);
                }
            }
        }
    }

    /// The sim-observable slice of `render()` (game.js:655-722), called
    /// exactly once per step — at :159, and through [`Match::held`] at :92
    /// (the freeze/hitstop/slow early-return paths). The visual half (sprite
    /// update, the restore/apply presentation passes, camera position/
    /// lookAt/setViewOffset, arena dim, hud.update) touches bone matrices
    /// and GPU state only — those land with the U4 renderer and are dropped
    /// here per the classify-every-call rule. What STAYS is everything the
    /// recorded schemas observe:
    ///   - hitShake-- and the x wobble round-trip (:657-658/:664 — hitShake
    ///     is recorded by the probe hitSnap; the += / -= pair is NOT
    ///     bit-neutral in floating point, so x is reproduced exactly);
    ///   - the drop animation tick (:670-672 — drops.t is recorded by the
    ///     app cases; super-soak-seed42 shows 0.0333…/0.0666…/…/1.0) and
    ///     the landing sfx (:676-679);
    ///   - the camera-target math + cam_x/cam_z/cam_depth lerps (:682-709 —
    ///     the fields exist on Match; cam_y/cam_aim/lens have no field and
    ///     are never recorded, so they stay with the U4 renderer);
    ///   - the shake decay (:705-706 — shakeT/shakeMag are recorded and the
    ///     TWO rng draws per shake frame feed the rngCalls canary);
    ///   - the punch decay (:707-708 — recorded by the probe matchSnap).
    fn render_sync(&mut self, hooks: &mut impl MatchHooks) {
        // :657 — jit: the decrement IS the observable; the sign flips on
        // the DECREMENTED value (JS comma operator `(f.hitShake--, ...)`).
        let mut jit = [0.0f64; 2];
        for i in 0..2 {
            if self.f[i].hit_shake > 0.0 {
                self.f[i].hit_shake -= 1.0;
                let sign = if self.f[i].hit_shake % 2.0 != 0.0 {
                    1.0
                } else {
                    -1.0
                };
                jit[i] = sign * 0.035;
            }
        }
        // :658 — the wobble out…
        for i in 0..2 {
            self.f[i].x += jit[i];
        }
        // :659-663 — restoreYasurugiChestCap / restoreStandingBack /
        // restoreEquippedStance / restoreOpponentGaze / sprites.update — the
        // presentation layer (bone matrices; they READ fighter state and
        // never write sim fields). Dropped per the classify-every-call rule.
        // :664 — …and back in. The += / -= pair is NOT always bit-neutral,
        // so both runs happen in source order.
        for i in 0..2 {
            self.f[i].x -= jit[i];
        }
        // :665-669 — applyOpponentGaze / applyEquippedStance /
        // applyStandingBack / applyYasurugiChestCap / finishPortraitHair —
        // presentation; dropped.
        // :670-681 — the drop animation.
        for i in 0..self.drops.len() {
            // :671 const inAir = d.t < 1;
            let in_air = self.drops[i].t < 1.0;
            // :672 d.t = Math.min(1, d.t + 1 / 30);
            self.drops[i].t = (self.drops[i].t + 1.0 / 30.0).min(1.0);
            // :673-675 mesh position/rotation — render-only; dropped.
            // :676-679 — the landing thud, once, on the frame t caps at 1.
            if in_air && self.drops[i].t == 1.0 {
                // :677 const weapon = d.f.def.weapon;
                let weapon = self.f[self.drops[i].owner].def.weapon;
                // :678-679
                let name = if weapon == "tetsubo" {
                    "clubHit"
                } else if weapon == "bo" || weapon == "yumi" {
                    "woodHit"
                } else {
                    "weaponDrop"
                };
                hooks.sfx(name);
            }
        }
        // :682-689 — the camera target. ty/aim (:690-691) feed camY/camAim —
        // fields the port does not carry (camera-only, never recorded) — so
        // they stay with the U4 renderer.
        let (a_x, a_y, a_z, b_x, b_y, b_z) = {
            let (a, b) = (&self.f[0], &self.f[1]);
            (a.x, a.y, a.z, b.x, b.y, b.z)
        };
        let mid = (a_x + b_x) / 2.0;
        let dist = (a_x - b_x).abs();
        // :683 focusZ — fed to the cam_depth lerp at :709. The cutFighter
        // branch (:698-701) is dead in every harness stub (hud.cutFighter
        // is never set; record-sim.mjs), so focusZ keeps the midpoint.
        let focus_z = (a_z + b_z) / 2.0;
        // :684 airborne = Math.max(a.y, b.y)
        let airborne = a_y.max(b_y);
        // :685 tx clamp ±(STAGE_HALF - 3.2)
        let mut tx = (-data::STAGE_HALF + 3.2).max(mid.min(data::STAGE_HALF - 3.2));
        // :688 VIEW = 2.0 — user-locked camera (research/renderer-wgpu.md;
        // the feet-at-~82% composition is user-approved).
        const VIEW: f64 = 2.0;
        // :689 tz
        let mut tz = (6.3 + (dist - 2.2).max(0.0) * 0.7 + airborne * 0.38) * VIEW
            + (a_z - b_z).abs() * 0.42;
        // :692-697 — the KO lean-in on the fallen during slow motion. (The
        // ty/aim halves of :696 have no fields; the cutFighter branch
        // :698-701 is dead.)
        if self.phase == "ko" {
            if let Some(l) = self.ko_loser {
                if self.pf < 110.0 {
                    // :694 k = Math.min(1, this.pf / 25)
                    let k = (self.pf / 25.0).min(1.0);
                    let l_x = self.f[l].x;
                    // :695 — clamp (L.x * 2 + mid) / 3 to ±(STAGE_HALF - 2),
                    // ease tx toward it
                    let target = (-data::STAGE_HALF + 2.0)
                        .max(((l_x * 2.0 + mid) / 3.0).min(data::STAGE_HALF - 2.0));
                    tx += (target - tx) * k;
                    // :696 tz *= 1 - 0.38 * k
                    tz *= 1.0 - 0.38 * k;
                }
            }
        }
        // :702 — the camX/camZ lerps. (:703-704 camY/camAim — no fields.)
        self.cam_x += (tx - self.cam_x) * 0.12;
        self.cam_z += (tz - self.cam_z) * 0.08;
        // :705-706 — the shake decay. sx/sy feed camera.position (:710 —
        // not recorded); the TWO rng draws ARE recorded (the rngCalls
        // canary) and must happen in source order.
        if self.shake_t > 0.0 {
            self.shake_t -= 1.0;
            let _sx = (self.rng.next() - 0.5) * self.shake_mag;
            let _sy = (self.rng.next() - 0.5) * self.shake_mag;
            // :706 if (!this.shakeT) this.shakeMag = 0;
            if self.shake_t == 0.0 {
                self.shake_mag = 0.0;
            }
        }
        // :707-708 — the punch decay. pz (:707) is the visual push-in
        // (camera position — not recorded); the decay IS recorded (probe
        // matchSnap).
        if self.punch > 0.0 {
            self.punch = (self.punch - 0.05).max(0.0);
        }
        // :709 — the camDepth lerp.
        self.cam_depth += (focus_z - self.cam_depth) * 0.12;
        // :710-721 — camera.position/lookAt, the lens shift (:715-719),
        // arena dimTo (:720) and hud.update (:721) — render-only. Dropped.
    }

    /// `dummyIntent()` (game.js:196-214) — the training dummy (b7): build a
    /// pad state for side 2 from `train.dummy` and run it through the side-2
    /// reader, so the dummy gets the same facing-relative intent a real
    /// controller would produce. `dummyT` ticks on EVERY call (:81 runs before
    /// the freeze/hitstop early returns). The pad/press literals (:199-202)
    /// start all-neutral; `away` (:203) is the world direction that walks off
    /// the opponent (the guard direction).
    fn dummy_intent(&mut self) -> ReaderIntent {
        // :197 const T = this.train; T.dummyT++;
        let (d, beh) = {
            let t = self.train.as_mut().expect("dummy_intent: step guards the train record");
            t.dummy_t += 1.0;
            (t.dummy_t, t.dummy)
        };
        // :199-201 the fresh held-pad literal — RawPad::default is all-false /
        // depth None, and read()'s `depth ?? 0` makes None indistinguishable
        // from the JS `depth: 0`.
        let mut cur = RawPad::default();
        // :202 the fresh press map (all false).
        let mut pressed = PressedButtons::default();
        // :203 const away = f.x >= opp.x;  (f = side 2, opp = side 1)
        let away = self.f[1].x >= self.f[0].x;
        // :204-212 the behaviour synthesis.
        match beh {
            "crouch" => cur.down = true,
            "block" => {
                // :206-209 crouch guard: down + the away direction, held only
                // while the opponent is close (< 2.6) or committed to an attack.
                cur.down = true;
                if (self.f[0].x - self.f[1].x).abs() < 2.6 || self.f[0].state == State::Attack {
                    if away {
                        cur.right = true;
                    } else {
                        cur.left = true;
                    }
                }
            }
            // :210 jump — the first 8 frames of every 150-frame cycle.
            "jump" => {
                if d % 150.0 < 8.0 {
                    cur.up = true;
                }
            }
            // :211 attack — a light every 70 frames (d % 70 === 1).
            "attack" => {
                if d % 70.0 == 1.0 {
                    cur.a = true;
                    pressed.a = true;
                }
            }
            _ => {}
        }
        // :213 return this.readers[1].read(cur, pressed, f.facing);
        let facing = self.f[1].facing;
        self.readers[1].read(&cur, &pressed, facing)
    }

    /// `step()` (game.js:76-160) — one 60 Hz frame: the orchestration unit.
    ///
    /// Every leaf step() calls landed and gated in P4-P10 (update P4, hit
    /// P7, grasp P8, projectiles/pillars P9, koStep P10d, timeUp P10c,
    /// training P10e). What lands here is the frame order itself: the input
    /// plumbing (readHumans/held), the freeze/hitstop/slow early returns,
    /// the intro sequence, the round clock, the training regen, the update
    /// pair (through the [`SimMatchHooks`] adapter), the knockdown/combo
    /// bookkeeping, the contact loop, resolveHits, the projectile/pillar
    /// ticks, the taunt exit, the train info tracking, koStep and the
    /// sim-observable render slice.
    ///
    /// The AI branch of the intent map (game.js:116) is deferred to P11:
    /// the fight-phase intent comes from the human reader, and a null human
    /// intent in the fight phase is a loud tripwire until the AI slots exist.
    pub fn step(&mut self, input: &mut impl InputSource, hooks: &mut impl MatchHooks) {
        self.step_with_iuchiban(input, hooks, None);
    }

    /// Submit one unbuffered P2 true-form command. Returns true only when it
    /// actually starts; freeze, hitstop, timeout and recovery cannot spend it.
    pub fn step_with_iuchiban(
        &mut self,
        input: &mut impl InputSource,
        hooks: &mut impl MatchHooks,
        cast: Option<Cast>,
    ) -> bool {
        // :77 this.time += 1 / 60;
        self.time += 1.0 / 60.0;
        // :78-80 — sticks/buttons are read EVERY frame, hitstop included: a
        // motion or press made during the freeze is kept in the buffer and
        // comes out on the first frame they can act.
        let mut human = self.read_humans(input);
        // :81 — the training call site. dummyIntent (game.js:196-214, b7)
        // overrides side 2's intent when train.dummy is set; the ctor keeps
        // dummy 'none' (:37) and record-sim has no --dummy flag, so the
        // override only fires for the dummy vectors (probe_dummy.mjs).
        if self.train.is_some() {
            let ti = human[0].map(|h| TrainIntent {
                dir: Some(h.dir),
                taunt: h.intent.taunt,
                btn: h.intent.btn,
                evade: h.intent.evade,
                depth: h.intent.depth.unwrap_or(0.0),
            });
            self.train_input(ti.as_ref());
            if self
                .train
                .as_ref()
                .is_some_and(|t| t.dummy != "none")
                && human[1].is_some()
            {
                human[1] = Some(self.dummy_intent());
            }
        }
        // :94-96 — the freeze/hitstop/slow early returns run held() (the
        // latch pass + render) and skip the rest of the frame. The slow
        // counter still decrements; every third slowed frame (slow % 3 == 0)
        // falls through to the full body.
        if self.freeze > 0.0 {
            self.freeze -= 1.0;
            self.held(&human, hooks);
            return false;
        }
        if self.hitstop > 0.0 {
            self.hitstop -= 1.0;
            self.held(&human, hooks);
            return false;
        }
        if self.slow > 0.0 {
            self.slow -= 1.0;
            if self.slow % 3.0 != 0.0 {
                self.held(&human, hooks);
                return false;
            }
        }
        // :97
        self.pf += 1.0;
        // :98-109 — the intro.
        if self.phase == "intro" {
            if self.pf == self.reply_frame {
                // :100 f[0].emoteCue = null — render cue; dropped.
                let seconds = self.speak_intro(hooks, 1);
                // :102 fightFrame = max(100, pf + ceil(seconds * 60) + 35)
                // — the LIVE pf (the start_round seed uses the constructor
                // estimate; this recompute is what the frames observe).
                self.fight_frame = 100.0_f64.max(self.pf + (seconds * 60.0).ceil() + 35.0);
            }
            if self.pf == self.fight_frame - 30.0 {
                hooks.announce("参る！ Fight!", "fight");
                hooks.sfx("fight");
            }
            if self.pf >= self.fight_frame {
                self.phase = "fight";
                self.pf = 100.0;
                for f in self.f.iter_mut() {
                    // :107 f.emoteCue = null — render cue; dropped.
                    f.to_neutral();
                }
            }
        }
        // :110-112 — the round clock. `!this.opts.training` ≡ Training::Off.
        if self.phase == "fight"
            && self.pf % 60.0 == 0.0
            && self.opts.timer > 0.0
            && self.opts.training == Training::Off
        {
            self.clock -= 1.0;
            if self.clock <= 0.0 {
                // :111 return this.timeUp() — the timeUp frame returns
                // WITHOUT render() (the step exits here; timeUp sets no
                // camera state).
                self.time_up(hooks);
                return false;
            }
        }
        // :113-118 — the frame intents.
        let fight = self.phase == "fight";
        let true_form = self.f[1].def.id == iuchiban::TRUE_FORM.id;
        let cast = cast.filter(|c| {
            let f = &self.f[1];
            fight && !self.over && true_form && f.grounded()
                && matches!(f.state, State::Idle | State::Walk | State::Crouch)
                && (!matches!(c, Cast::BoxOfFaces(_)) || (f.rage >= 100.0 && f.rage_t > 1.0))
        });
        // The map runs side 1 then side 2, so side 2's AI sees side 1's
        // fresh flankZ (ai.js:190 reads the sibling live).
        let mut intents: [Intent; 2] = [Intent::nonfight(), Intent::nonfight()];
        for i in 0..2 {
            intents[i] = if i == 1 && cast.is_some() {
                self.f[1].buffer = None;
                Intent::neutral()
            } else if fight && self.ai[i].is_some() {
                // :116 `if (this.ai[i]) return this.ai[i].think();`
                let opp_flank_z = self.ai[1 - i].as_ref().and_then(|a| a.flank_z());
                let ai = self.ai[i].as_mut().expect("checked is_some");
                ai.think(&self.f, &self.projectiles, &mut self.rng, &self.opts, self.clock, opp_flank_z)
            } else {
                Self::frame_intent(fight, human[i])
            };
        }
        // The story director supplies the mask order; the ordinary AI/human
        // input cannot start a second, unscripted super with no masks.
        if true_form && intents[1].super_req {
            intents[1].btn = None;
            intents[1].super_req = false;
        }
        // :119 — the training regen / rage burn.
        if self.opts.training != Training::Off {
            for i in 0..2 {
                let f = &mut self.f[i];
                // :119 — idle regen +8 capped at maxHp.
                if f.hp < f.max_hp && f.state == State::Idle {
                    f.hp = f.max_hp.min(f.hp + 8.0);
                }
                // :119 — rage burn.
                if self.opts.training == Training::Rage {
                    f.rage = 100.0;
                    if !f.raging() {
                        f.rage_t = 600.0;
                    }
                }
            }
        }
        // :120-121 — a.update(intents[0], b); b.update(intents[1], a);
        // The fighters are borrowed mutably for the pair, so the SimHooks
        // the update consumes is the [`SimMatchHooks`] adapter — disjoint
        // &mut references to the match fields the hooks touch, routed
        // through the same static field helpers the Match methods use.
        let [fa, fb] = &mut self.f;
        {
            let mut sim = SimMatchHooks {
                mh: &mut *hooks,
                projectiles: &mut self.projectiles,
                pillars: &mut self.pillars,
                drops: &mut self.drops,
                freeze: &mut self.freeze,
                shake_t: &mut self.shake_t,
                shake_mag: &mut self.shake_mag,
                shake_enabled: self.shake_enabled,
                opp: &*fb,
            };
            fa.update(&intents[0], fb, &mut sim);
        }
        {
            let mut sim = SimMatchHooks {
                mh: &mut *hooks,
                projectiles: &mut self.projectiles,
                pillars: &mut self.pillars,
                drops: &mut self.drops,
                freeze: &mut self.freeze,
                shake_t: &mut self.shake_t,
                shake_mag: &mut self.shake_mag,
                shake_enabled: self.shake_enabled,
                opp: &*fa,
            };
            fb.update(&intents[1], fa, &mut sim);
            if let Some(cast) = cast {
                let (sp, source, masks) = match cast {
                    Cast::Stolen { source, special } => (special, Some(source), None),
                    Cast::HeartlessGrasp => (&iuchiban::HEARTLESS_GRASP, None, None),
                    Cast::BloodScript => (&iuchiban::BLOOD_SCRIPT, None, None),
                    Cast::BoxOfFaces(ids) => (&iuchiban::TRUE_FORM.super_move, None, Some(ids.map(|id| data::fighter_def(id).weapon))),
                };
                fb.start_special_from(sp, 1.0, masks.is_some(), source, masks, &mut sim);
            }
        }
        // :122-131 — the knockdown bookkeeping.
        for i in 0..2 {
            // :124 — a body hitting the floor.
            let floor_hit = {
                let f = &self.f[i];
                f.prev_state == Some(State::Knockdown)
                    && (f.state == State::Down || f.state == State::Ko)
            };
            if floor_hit {
                // :125 — fx.dust ×3 — render-only; dropped.
                let mag = if self.f[i].hp <= 0.0 { 9.0 } else { 4.0 };
                // :126 — this.shake(f.hp <= 0 ? 9 : 4)
                self.shake(mag);
            }
            // :128-129 — reversalMove: set here, read ONLY by the HUD
            // callout (game.js:436) — render-only; dropped (matchsim.rs
            // documents it).
            // :130 — f.prevState = f.state;
            let st = self.f[i].state;
            self.f[i].prev_state = Some(st);
        }
        // :132 — `if (this.combo)` — combo is always the array (ctor :36),
        // so the guard never skips. forEach runs i = 0 then i = 1; an
        // opponent state outside the hitstun family (KO included) ends
        // side i's combo.
        for i in 0..2 {
            let opp_state = self.f[1 - i].state;
            let hurt_family = matches!(
                opp_state,
                State::Hitstun | State::Knockdown | State::Stunned | State::Down | State::Ko
            );
            if !hurt_family && self.combo[i] != 0.0 {
                self.combo[i] = 0.0;
                // :132 — hud.comboEnd?.(i + 1)
                hooks.combo_end(i as i32 + 1);
            }
        }
        self.face_each_other(); // :133
        if self.grasp.is_some() {
            // :134 — if (this.grasp) this.updateGrasp();
            self.update_grasp(hooks);
        }
        self.push_apart(); // :135
        // :136-137 — grabs and shouts fire their contact on the startup
        // frame, seeing both fighters' current positions and i-frames
        // (resolveHits has not run yet).
        for i in 0..2 {
            let contact = {
                let f = &self.f[i];
                if f.state != State::Attack {
                    None
                } else {
                    f.move_.as_ref().and_then(|m| {
                        if f.mf == m.startup {
                            m.contact
                        } else {
                            None
                        }
                    })
                }
            };
            if let Some(c) = contact {
                match c {
                    Contact::TryGrab { sp } => self.try_grasp(i, sp, hooks),
                    Contact::Shout { sp } => self.shout(i, sp, hooks),
                }
            }
        }
        self.resolve_hits(hooks); // :138
        self.update_projectiles(hooks); // :139
        self.update_pillars(hooks); // :140
        // :141-145 — entry is tick one (sf 0); keep even the final tick
        // vulnerable until every contact resolves.
        for i in 0..2 {
            let exit = {
                let f = &self.f[i];
                f.state == State::Taunt
                    && (self.phase != "fight" || f.sf + 1.0 >= data::TAUNT_TICKS)
            };
            if exit {
                if self.phase == "fight" {
                    // :143 — this.gainRage(f, 15)
                    self.gain_rage(i, 15.0, hooks);
                }
                // :144 — f.toNeutral()
                self.f[i].to_neutral();
            }
        }
        // :146-149 — fx.rageFlame / fx.slash — render-only particle passes;
        // dropped (they read fighter state and write GPU queues only).
        // :150-157 — the train info tracking.
        if let Some(t) = self.train.as_mut() {
            // :152 — `f.move !== this.train.lastMove` is OBJECT identity;
            // the port mirrors it with move_serial (fresh per activation,
            // bumped in Fighter::begin — value equality would wrongly
            // suppress the rebuild when the same move object re-activates).
            let rebuild = {
                let f = &self.f[0];
                f.state == State::Attack
                    && f.move_.is_some()
                    && t.last_move_serial != Some(f.move_serial)
            };
            if rebuild {
                let (name, startup, active, recovery) = {
                    let m = self.f[0].move_.as_ref().expect("rebuild ⇒ move present");
                    // :154 — m.special ? (m.def?.name ?? m.name) : m.name
                    let name = if m.special {
                        m.def.map(|d| d.name).unwrap_or(m.name)
                    } else {
                        m.name
                    };
                    (name, m.startup + 1.0, m.active, m.recovery)
                };
                // :153 — lastMove = m — the serial snapshot IS the identity.
                t.last_move_serial = Some(self.f[0].move_serial);
                t.info = Some(TrainInfo {
                    name,
                    startup,
                    active,
                    recovery,
                    on_block: None,
                    on_hit: None,
                    dmg: 0.0,
                });
            }
            // :156 — comboEnded when the dummy is out of the hitstun family;
            // the `state !== 'ko'` clause is redundant with the list (ko is
            // absent from it) but kept for auditability.
            let st1 = self.f[1].state;
            if !matches!(st1, State::Hitstun | State::Knockdown | State::Stunned | State::Down)
                && st1 != State::Ko
            {
                t.combo_ended = true;
            }
        }
        if self.phase == "ko" {
            // :158 — this.koStep()
            self.ko_step(hooks);
        }
        // :159 — this.render() — the sim-observable slice.
        self.render_sync(hooks);
        cast.is_some()
    }
}

/// The P6e bridge between `Fighter::update`'s [`SimHooks`] and the Match's
/// live state (game.js:120-121 — `a.update(intents[0], b)` reaches the game
/// object through `this.game`). [`Fighter::update`] takes the hooks by
/// `&mut`, and the fighters are borrowed mutably by the update pair, so the
/// adapter cannot BE the Match — it holds disjoint `&mut` references to the
/// fields the hooks touch and routes through the same static field helpers
/// the Match methods use (shake_fields / super_flash_fields / on_pickup_into
/// / spawn_projectile_into / push_pillar / teleport_into).
///
/// The presentation-only hooks (dust / aura / notes / heal_numbers / quake /
/// breath_fx) are no-ops per the classify-every-call rule: they write GPU
/// queues and DOM text, never sim state, and the recorded schemas
/// (record-sim.mjs, probe_train.mjs) do not observe them.
struct SimMatchHooks<'a, H: MatchHooks> {
    /// The step-level match hooks (announce/sfx/popup/voice/...).
    mh: &'a mut H,
    projectiles: &'a mut Vec<Projectile>,
    pillars: &'a mut Vec<Pillar>,
    drops: &'a mut Vec<Drop>,
    freeze: &'a mut f64,
    shake_t: &'a mut f64,
    shake_mag: &'a mut f64,
    /// settings.shake (record-sim.mjs:112 pins it true).
    shake_enabled: bool,
    /// The opponent — `Fighter::update`'s second argument; the teleport and
    /// pillar hooks read its position/facing (game.js:324/:336).
    opp: &'a Fighter,
}

impl<H: MatchHooks> SimHooks for SimMatchHooks<'_, H> {
    /// fx.dust (fighter.js:217 dash / :129 slam) — render-only.
    fn dust(&mut self, _x: f64, _y: f64, _dir: f64, _z: f64) {}
    /// game.audio.sfx(name, delay, vol) — the harness stubs record the NAME
    /// only (record-sim.mjs audio stub; probe_train.mjs records
    /// ['sfx', name]), so delay/vol route nowhere.
    fn sfx(&mut self, name: &str, _delay: f64, _vol: f64) {
        self.mh.sfx(name);
    }
    /// game.onPickup (game.js:482-485) — remove the drop record, clear
    /// weaponDrop, popup + sfx.
    fn weapon_pickup(&mut self, f: &mut Fighter) {
        Match::on_pickup_into(self.drops, f, self.mh);
    }
    /// The drop lookup for the pickup path (fighter.js:181) — JS reads the
    /// drop record's position implicitly; the port resolves the id.
    fn drop_pos(&self, id: u64) -> Option<(f64, f64)> {
        self.drops.iter().find(|d| d.id == id).map(|d| (d.x, d.z))
    }
    /// game.audio.voice (fighter.js:347, :356) — the fighter-side sites
    /// never pass a quote index (only speakIntro does, via MatchHooks::voice
    /// directly), so index routes as None.
    fn voice(&mut self, id: &str, line: &str, side: i32, chance: f64) {
        let _ = self.mh.voice(id, line, side, chance, None);
    }
    /// fx.aura (fighter.js:320, :370, :424) — render-only.
    fn aura(&mut self, _f: &Fighter, _color: u32, _frames: f64) {}
    /// game.popup (game.js:649 — `color = 0xffffff` default) — the absent
    /// source coalesces to white, exactly as the JS default parameter does.
    fn popup(&mut self, f: &Fighter, text: &str, color: Option<u32>) {
        self.mh.popup(f.side, text, color.unwrap_or(0xffffff));
    }
    /// fx.notes (fighter.js:295 — song special) — render-only.
    fn notes(&mut self, _f: &Fighter) {}
    /// fx.healNumbers (fighter.js:428) — render-only.
    fn heal_numbers(&mut self, _f: &Fighter, _n: f64) {}
    /// fx.quake (fighter.js:397 — leap landing) — render-only.
    fn quake(&mut self, _x: f64, _color: u32, _z: f64) {}
    /// game.shake (game.js:652; fighter.js:398 leap landing) — routes
    /// through the static helper.
    fn shake(&mut self, mag: f64) {
        Match::shake_fields(self.shake_enabled, self.shake_t, self.shake_mag, mag);
    }
    /// breath cone fx (fighter.js:392) — render-only.
    fn breath_fx(&mut self, _f: &Fighter, _breath: Breath) {}
    /// game.superFlash (game.js:543-549; fighter.js:283) — freeze + cut-in.
    fn super_flash(&mut self, f: &Fighter, sp: &Special) {
        Match::super_flash_fields(self.freeze, f.def.id, sp.name, self.mh);
    }
    /// game.spawnProjectile (game.js:555-560; fighter.js:290/:295) — side 1
    /// → f[0], side 2 → f[1] (Match::f is side-ordered).
    fn spawn_projectile(
        &mut self,
        f: &mut Fighter,
        proj: &Proj,
        strength: f64,
        is_super: bool,
        return_weapon: bool,
    ) {
        let owner_idx = if f.side == 1 { 0 } else { 1 };
        Match::spawn_projectile_into(
            self.mh,
            self.projectiles,
            f,
            owner_idx,
            proj,
            strength,
            is_super,
            return_weapon,
        );
    }
    /// game.spawnPillar (fighter.js:336) — the pillar targets the opponent's
    /// position (the hook has no explicit target; JS spawnPillar reads the
    /// opponent off the game).
    fn spawn_pillar(&mut self, f: &Fighter, sp: &'static Special) {
        let owner_idx = if f.side == 1 { 0 } else { 1 };
        Match::push_pillar(self.pillars, owner_idx, self.opp.x, self.opp.z, sp);
    }
    /// game.teleportBehind (game.js:324; fighter.js:324) — behind the
    /// opponent.
    fn teleport_behind(&mut self, f: &mut Fighter) {
        Match::teleport_into(f, self.opp.x, self.opp.z, self.opp.facing, self.mh);
    }
}

/// `through(f)` (game.js:224): an attacker mid a through-move's active window.
/// JS short-circuits on `f.move?.through`, so a null move (or a non-attack
/// state) is false — mirrored by the `None` arm.
fn is_through(f: &Fighter) -> bool {
    if f.state != State::Attack {
        return false;
    }
    match f.move_.as_ref() {
        Some(m) => m.through && f.mf > m.startup && f.mf <= m.startup + m.active,
        None => false,
    }
}