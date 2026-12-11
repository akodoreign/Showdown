//! Port of `js/fighter.js` — the sim core (U1-P3 and following parts).
//!
//! This file currently carries the P3 slice: the Fighter struct + every type the
//! sim needs (State, BuffKind, Intent, Move, Hook, Contact, Box2), the
//! constructor/reset, and the pure-query methods (getters, dmgMul/speedMul, the
//! invuln suite, hurtbox/hitbox, sampleButtons, heal/hurtRaw, blocking,
//! toNeutral). `update`/`neutralInput`/`runEvade` land in P4, the move
//! constructors in P5, and Match-driven effects are wired when P6 lands.
//!
//! Fidelity rules (same as model.rs / data.rs):
//! * every number is f64 (JS has no int/float split); frame counters are
//!   integer-valued floats and only cast at Rust integer boundaries;
//! * JS `undefined` on a field that is only read for truthiness maps to the
//!   type's zero/None (e.g. `generalInvuln` undefined ≡ 0.0);
//! * fields JS reads with `?? default` stay `Option` and the default is applied
//!   at the read site (see model.rs);
//! * multiplication/addition order is preserved exactly — floats are not
//!   associative and the 13-case replay gate compares bits.
//!
//! Render-only fields deliberately NOT modeled (they never reach the frozen
//! JSONL and never drive sim state): `frame` (pickFrame), `emoteCue`,
//! `visualHeadHit`, `reversalMove`. `hitShake` IS kept (set by hit(), read by
//! the render jitter) but is not recorded.

use crate::data;
use crate::model::{Effect, FighterDef, Proj, Special, Weapon};

// ---------------------------------------------------------------- state machine

/// JS `fighter.state` (fighter.js:43 and every assignment site).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Intro,
    Idle,
    Walk,
    Crouch,
    Jump,
    Attack,
    Dodge,
    Roll,
    Dash,
    Backstep,
    Blockstun,
    Hitstun,
    Stunned,
    Knockdown,
    Down,
    Getup,
    Ko,
    Taunt,
    GraspHold,
    Grasped,
    Win,
}

impl State {
    /// The JS string, for the P12 recorder and EVADE lookups.
    pub fn as_str(self) -> &'static str {
        match self {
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

    /// Inverse of [`State::as_str`]: maps a JS `fighter.state` string back to
    /// the enum. Used by parity gates that seed fighters from recorded vector
    /// descriptors. Panics on an unknown string — the oracle owns the state
    /// vocabulary, so this can only mean fighter.js grew a new state.
    pub fn from_data(s: &str) -> State {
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
            other => panic!("unknown fighter state: {other}"),
        }
    }
}

/// JS `visualHitRole`, determined at contact and read only by presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HitRole {
    #[default]
    Standing,
    Low,
    Side,
}

impl HitRole {
    /// game.js:426 — low wins; a heavy projectile does not use the side take.
    pub fn derive(guard: &str, heavy: bool, projectile: bool) -> Self {
        if guard == "low" {
            Self::Low
        } else if heavy && !projectile {
            Self::Side
        } else {
            Self::Standing
        }
    }
}

// ---------------------------------------------------------------- buffs

/// The ten buff keys the sim can hold: six from roster data (`sp.buff.kind`),
/// four applied at runtime (game.js:412-413 poison/blind, :643 atkdown,
/// fighter.js:320 regen).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuffKind {
    Atk,
    Deduce,
    Speed,
    Armor,
    Evade,
    Focus,
    Poison,
    Blind,
    Atkdown,
    Regen,
}

impl BuffKind {
    pub fn as_str(self) -> &'static str {
        match self {
            BuffKind::Atk => "atk",
            BuffKind::Deduce => "deduce",
            BuffKind::Speed => "speed",
            BuffKind::Armor => "armor",
            BuffKind::Evade => "evade",
            BuffKind::Focus => "focus",
            BuffKind::Poison => "poison",
            BuffKind::Blind => "blind",
            BuffKind::Atkdown => "atkdown",
            BuffKind::Regen => "regen",
        }
    }

    /// Map a roster-data `buff.kind` string. Panics on an unknown kind — the
    /// generator owns the data, so this can only mean roster.js grew a kind.
    pub fn from_data(kind: &str) -> BuffKind {
        match kind {
            "atk" => BuffKind::Atk,
            "deduce" => BuffKind::Deduce,
            "speed" => BuffKind::Speed,
            "armor" => BuffKind::Armor,
            "evade" => BuffKind::Evade,
            "focus" => BuffKind::Focus,
            "poison" => BuffKind::Poison,
            "blind" => BuffKind::Blind,
            "atkdown" => BuffKind::Atkdown,
            "regen" => BuffKind::Regen,
            other => panic!("unknown buff kind: {other}"),
        }
    }
}

/// A live buff (fighter.js:59 `buff(k)` reads `.t`; :109 ticks it). Every
/// creation site sets `mag` explicitly (applyBuff `?? 1`, poison `{t, mag: 1}`,
/// atkdown `{t, mag: 0.7}`, regen `{t: 4, mag: sp.regen}`, focus `{t, mag: n}`),
/// so mag is a plain f64 here.
#[derive(Clone, Copy, Debug)]
pub struct Buff {
    /// Seconds remaining (ticked by 1/60 per frame in update).
    pub t: f64,
    pub mag: f64,
}

// ---------------------------------------------------------------- input

/// One frame's intent — the shape `AI.think()` returns (ai.js:62) and
/// CommandReader produces for humans. Fields are exactly what fighter.js and
/// game.js read; anything else the JS objects carry (train HUD `dir`, AI
/// `queued` extras) is render/layer-only and not modeled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Intent {
    /// Horizontal direction: -1 / 0 / +1 (AI sets ±1; readers produce the same).
    pub x: f64,
    pub up: bool,
    pub down: bool,
    /// 'A' | 'B' | 'C' | 'D' | 'HK' — JS null when absent.
    pub btn: Option<&'static str>,
    /// Motion input string (e.g. "236") or null.
    pub motion: Option<&'static str>,
    /// JS `superReq`.
    pub super_req: bool,
    /// JS `strength` — special-move strength tier (1..3), used by `pick`.
    pub strength: f64,
    /// JS `dash`: > 0 dash forward, < 0 backstep, 0 none.
    pub dash: f64,
    pub evade: bool,
    /// JS `depth` — sidestep lane direction; null when absent (`?? 0` at read).
    pub depth: Option<f64>,
    pub taunt: bool,
}

impl Intent {
    /// The constructor's initial intent (fighter.js:51) and the AI base
    /// (ai.js:62): all-zero/false/null.
    pub const fn neutral() -> Intent {
        Intent {
            x: 0.0,
            up: false,
            down: false,
            btn: None,
            motion: None,
            strength: 1.0,
            dash: 0.0,
            super_req: false,
            evade: false,
            depth: None,
            taunt: false,
        }
    }

    /// game.js:115 `{ x: 0 }` — the dead intent handed to `update` outside the
    /// fight phase. Every other key is JS `undefined`; the sim-side stand-ins
    /// are the falsy defaults. `strength: 0.0` (not neutral's 1.0) mirrors the
    /// undefined-is-falsy reads: nothing reads `intent.strength` directly —
    /// the buffered strength always comes from a reader intent (input.js:215,
    /// which always sets 0/1/2) or the AI base (P11) — and the recorded
    /// schema keeps only `{x, up, down}` (record-sim.mjs:148).
    pub const fn nonfight() -> Intent {
        Intent {
            x: 0.0,
            up: false,
            down: false,
            btn: None,
            motion: None,
            strength: 0.0,
            dash: 0.0,
            super_req: false,
            evade: false,
            depth: None,
            taunt: false,
        }
    }
}

/// `this.buffer` (fighter.js:99) — a copy of the intent plus the countdown and
/// the rising-B tag. Sampled during hitstop with `frozen = true` (t = 10).
#[derive(Clone, Copy, Debug)]
pub struct BufferedIntent {
    pub intent: Intent,
    pub t: f64,
    pub rising: bool,
}

// ---------------------------------------------------------------- boxes

/// Axis-aligned {x0,x1,y0,y1} — the JS hurtbox/hitbox/projectile box shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box2 {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

/// overlap(a, b) (game.js:17) — the AABB test every contact read uses
/// (resolveHits' melee scan, updateProjectiles' projectile boxes,
/// updatePillars' pillar boxes). JS's `a && b &&` null-safety: a missing
/// hurtbox (Option::None) never overlaps. Strict inequalities — touching
/// edges do NOT overlap.
pub fn overlap(a: &Box2, b: Option<&Box2>) -> bool {
    match b {
        Some(b) => a.x0 < b.x1 && a.x1 > b.x0 && a.y0 < b.y1 && a.y1 > b.y0,
        None => false,
    }
}

// ---------------------------------------------------------------- moves

/// rising special takeoff (fighter.js:307).
#[derive(Clone, Copy, Debug)]
pub struct Rise {
    pub vy: f64,
    pub vx: f64,
}

/// leap special arc (fighter.js:303); `landed` is set on touchdown (:398).
#[derive(Clone, Copy, Debug)]
pub struct Leap {
    pub dist: f64,
    pub landed: bool,
}

/// breath special cone (fighter.js:339).
#[derive(Clone, Copy, Debug)]
pub struct Breath {
    pub range: f64,
    pub color: Option<u32>,
    pub dragon: bool,
}

/// A scheduled hook — the JS `m.hooks[frame]` closures, as data so P5 can
/// build them without capturing `self`. Match executes them in `runMove` (P5).
#[derive(Clone, Copy, Debug)]
pub enum Hook {
    /// projectile: `game.spawnProjectile(this, sp.proj, s, isSuper, sp.returnWeapon)`
    SpawnProjectile { sp: &'static Special, strength: f64, is_super: bool },
    /// projectile pre-startup cost: `hurtRaw(maxHp * frac)` (fighter.js:291)
    SelfDmgFrac { frac: f64 },
    /// song: heal + fx.notes + spawnProjectile (fighter.js:295)
    Song { sp: &'static Special, strength: f64, is_super: bool },
    /// buff: `applyBuff(sp)` (fighter.js:316)
    ApplyBuff { sp: &'static Special },
    /// heal: heal + optional regen buff (fighter.js:320; aura is a sink)
    Heal { sp: &'static Special },
    /// teleport: `game.teleportBehind(this)` (fighter.js:324)
    TeleportBehind,
    /// pillar: `game.spawnPillar` + optional `hurtRaw(maxHp * selfDmg)` (:336)
    SpawnPillar { sp: &'static Special },
    /// breath self cost: `hurtRaw(sp.selfDmg)` — RAW points, not a fraction (:341)
    BreathSelfDmg { raw: f64 },
}

/// A contact callback fired by Match on the startup frame (game.js:137).
#[derive(Clone, Copy, Debug)]
pub enum Contact {
    /// grab: `game.tryGrab(this, sp)` (fighter.js:328)
    TryGrab { sp: &'static Special },
    /// shout: `game.shout(this, sp)` (fighter.js:332)
    Shout { sp: &'static Special },
}

/// The runtime move (`this.move` / `this.game`-side `m` literals built by
/// startNormal/startSpecial). Field names mirror the JS object for auditability.
/// `frames` is intentionally absent — render-only (pickFrame), never recorded.
#[derive(Clone, Debug)]
pub struct Move {
    pub name: &'static str,
    pub normal: bool,
    pub special: bool,
    /// JS `m.super` (Rust keyword clash).
    pub super_move: bool,
    /// JS `m.type` — specials only ("projectile", "rush", ...).
    pub mv_type: Option<&'static str>,
    /// JS `m.def` — specials only: the `sp` record. runMove reads
    /// `m.def?.anim === 'iai'` (drawSteel sfx) and `m.def?.color` (leap quake).
    pub def: Option<&'static Special>,
    pub startup: f64,
    pub active: f64,
    pub recovery: f64,
    /// `startup + active + recovery` (begin(), fighter.js:352).
    pub total: f64,
    pub dmg: f64,
    pub hits: f64,
    /// 'mid' | 'low' | 'high' | 'throw' | 'unblockable'.
    pub guard: &'static str,
    pub reach: [f64; 2],
    pub y: [f64; 2],
    /// Absent on `throw` — game.js reads `m.hs ?? 16` (:427).
    pub hs: Option<f64>,
    /// game.js reads `m.bs ?? 12` (:360).
    pub bs: Option<f64>,
    /// game.js reads `m.push ?? 0.8` (:360/:427).
    pub push: Option<f64>,
    pub stop: f64,
    pub kick: bool,
    pub heavy: bool,
    pub crouch: bool,
    pub air: bool,
    pub knock: bool,
    /// rising specials: gravity * 0.6 (fighter.js:171).
    pub floaty: bool,
    pub launch: bool,
    pub through: bool,
    pub chip: bool,
    pub armor: bool,
    pub guard_break: bool,
    pub unblockable: bool,
    /// trackingStrike elliptical lane falloff (fighter.js:413).
    pub depth_arc: Option<f64>,
    /// rush/leap/rising/breath multi-hit gate; read `?? 99` (fighter.js:407).
    pub hit_interval: Option<f64>,
    /// A stolen special keeps the donor weapon’s reach and material.
    pub borrowed_weapon: Option<&'static str>,
    /// Weapon materials for the three separately timed Box of Faces strikes.
    pub mask_weapons: Option<[&'static str; 3]>,
    pub strength: f64,
    /// JS `invulnTo` — specials only; undefined ≡ 0 for the truthiness read (:382).
    pub invuln_to: f64,
    /// JS `m.effect` — specials only (game.js:411 `m.effect || proj?.effect`).
    pub effect: Option<Effect>,
    pub used_focus: Option<f64>,
    /// rush dash speed; JS undefined ≡ 0.0 for the truthiness reads (:385-386).
    pub vx: f64,
    pub rise: Option<Rise>,
    pub leap: Option<Leap>,
    pub breath: Option<Breath>,
    /// counter window [from, to] (fighter.js:312).
    pub counter: Option<[f64; 2]>,
    /// counter type stores `sp.dmg` here (undefined when absent).
    pub counter_dmg: Option<f64>,
    pub counter_anim: Option<&'static str>,
    /// (frame, action) pairs, ascending — max two (projectile startup + pre-cost).
    pub hooks: Vec<(i32, Hook)>,
    pub contact: Option<Contact>,
    /// JS `m.graspRelease` — the toss direction (+-1.0, `Math.sign(press.x) || 1`)
    /// written by update_grasp's throw release (game.js:304) and
    /// read by hit for the toss flag (game.js:339 `!proj && !!m.graspRelease`).
    /// None mirrors JS absent/undefined (falsy).
    pub grasp_release: Option<f64>,
}

impl Move {
    pub(crate) fn mask_index(&self, frame: f64) -> Option<usize> {
        self.mask_weapons?;
        crate::iuchiban::MASK_FRAMES.iter().position(|offset| frame == self.startup + offset)
    }

    /// An inert move — used by tests and by states that only need a placeholder.
    /// P5 builds real moves via start_normal/start_special.
    pub fn blank(name: &'static str) -> Move {
        Move {
            name,
            normal: false,
            special: false,
            super_move: false,
            mv_type: None,
            def: None,
            startup: 0.0,
            active: 0.0,
            recovery: 0.0,
            total: 0.0,
            dmg: 0.0,
            hits: 0.0,
            guard: "mid",
            reach: [0.0, 0.0],
            y: [0.0, 0.0],
            hs: None,
            bs: None,
            push: None,
            stop: 0.0,
            kick: false,
            heavy: false,
            crouch: false,
            air: false,
            knock: false,
            floaty: false,
            launch: false,
            through: false,
            chip: false,
            armor: false,
            guard_break: false,
            unblockable: false,
            depth_arc: None,
            hit_interval: None,
            borrowed_weapon: None,
            mask_weapons: None,
            strength: 0.0,
            invuln_to: 0.0,
            effect: None,
            used_focus: None,
            vx: 0.0,
            rise: None,
            leap: None,
            breath: None,
            counter: None,
            counter_dmg: None,
            counter_anim: None,
            hooks: Vec::new(),
            contact: None,
            grasp_release: None,
        }
    }
}

// ---------------------------------------------------------------- fighter

/// The fighter sim state. Field names mirror the JS properties (snake_cased);
/// the doc comment on each gives the js/fighter.js line it comes from.
#[derive(Debug)]
pub struct Fighter {
    pub def: &'static FighterDef,
    /// 1 or 2 (side 1 = player 1, spawns at x -2.2 facing +1).
    pub side: i32,

    // position / velocity (fighter.js:40-41)
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    /// 1.0 or -1.0 (fighter.js:41).
    pub facing: f64,

    // vitals (fighter.js:35, 42)
    pub max_hp: f64,
    pub hp: f64,
    pub rage: f64,
    pub rage_t: f64,
    pub wins: f64,

    // state machine (fighter.js:43)
    pub state: State,
    /// State frame counter (integer-valued float).
    pub sf: f64,
    /// JS `prevState` — set by Match after the first step; None before.
    pub prev_state: Option<State>,
    /// Evasion direction (fighter.js:43, set in neutralInput).
    pub evade_dir: f64,
    /// JS `frozenEvade` — an intent held during hitstop (game.js:90).
    pub frozen_evade: Option<Intent>,

    // move (fighter.js:44)
    pub move_: Option<Move>,
    /// Per-fighter activation counter — the stand-in for the JS move OBJECT
    /// identity that `train`'s info tracking compares (game.js:152
    /// `f.move !== this.train.lastMove`). JS builds a fresh move literal per
    /// activation, so two activations of the SAME move are distinct objects;
    /// a value comparison in Rust would wrongly suppress the rebuild. Bumped
    /// in `begin` (the single `move_ = Some(m)` site); never reset (JS's
    /// `lastMove` also survives round resets — the record is ctor-only, :37).
    pub move_serial: u64,
    pub mf: f64,
    pub hit_count: f64,
    pub last_hit_f: f64,
    /// begin() flags (fighter.js:354) — once-per-move hit bookkeeping (P7).
    pub hit_done: bool,
    pub hit_done_frame: f64,

    // stun / invuln (fighter.js:45)
    pub stun: f64,
    /// Presentation-only role of the last hit to put this fighter in hitstun.
    pub visual_hit_role: HitRole,
    /// Backing field of the `invuln` setter (fighter.js:71).
    pub general_invuln: f64,
    pub armor_t: f64,

    // buffs (fighter.js:46) — insertion-ordered: the recorder dumps
    // `Object.entries(buffs)` and JSON key order is insertion order, so the
    // Rust side must preserve it (re-setting a kind updates in place).
    pub buffs: Vec<(BuffKind, Buff)>,
    pub focus: f64,

    // weapon (fighter.js:47)
    pub disarmed: bool,
    /// ID of the dropped-weapon record in Match's drops list (P9 owns it).
    pub weapon_drop: Option<u64>,

    // combo / misc (fighter.js:48-51)
    pub combo: f64,
    pub air_attack_used: bool,
    pub countering: bool,
    pub buffer: Option<BufferedIntent>,
    pub rise_down: bool,
    pub rise_ticks: f64,
    pub flash: f64,
    pub afterimage: f64,
    /// JS `hidden` — recorded but never set true anywhere in the sim (the
    /// spear-throw hiding was replaced by `disarmed`); kept for schema fidelity.
    pub hidden: bool,
    /// Set by shakeHit (game.js:651); read only by the render jitter.
    pub hit_shake: f64,
    /// Set by ko() (game.js:489): whether the KO went down grounded (vs.
    /// launched or supered). Read only by the KO animation pick
    /// (humanoid-playback.js:755); JS reset() does not clear it.
    pub visual_ground_ko: bool,
    /// Whether the player is holding crouch-guard (blocking() side effect).
    pub crouch_guard: bool,
    /// The fighter's own intent, set at the top of update (fighter.js:104).
    pub intent: Intent,
}

impl Fighter {
    /// `new Fighter(def, side, game)` (fighter.js:33-38). The `game` reference
    /// is not stored — Match drives effects (audio/fx/pickup) around the pure
    /// sim methods, which keeps the crate free of renderer concerns.
    pub fn new(def: &'static FighterDef, side: i32) -> Fighter {
        let x = if side == 1 { -2.2 } else { 2.2 };
        let mut f = Fighter {
            def,
            side,
            max_hp: def.stats.hp,
            hp: def.stats.hp,
            wins: 0.0,
            x,
            y: 0.0,
            z: 0.0,
            vx: 0.0,
            vy: 0.0,
            vz: 0.0,
            facing: if side == 1 { 1.0 } else { -1.0 },
            rage: 0.0,
            rage_t: 0.0,
            state: State::Intro,
            sf: 0.0,
            prev_state: None,
            evade_dir: 0.0,
            frozen_evade: None,
            move_: None,
            move_serial: 0,
            mf: 0.0,
            hit_count: 0.0,
            last_hit_f: -99.0,
            hit_done: false,
            hit_done_frame: -1.0,
            stun: 0.0,
            visual_hit_role: HitRole::Standing,
            general_invuln: 0.0,
            armor_t: 0.0,
            buffs: Vec::new(),
            focus: 0.0,
            disarmed: false,
            weapon_drop: None,
            combo: 0.0,
            air_attack_used: false,
            countering: false,
            buffer: None,
            rise_down: false,
            rise_ticks: 0.0,
            flash: 0.0,
            afterimage: 0.0,
            hidden: false,
            hit_shake: 0.0,
            visual_ground_ko: false,
            crouch_guard: false,
            intent: Intent::neutral(),
        };
        // reset() re-applies the positional/state half (fighter.js:37, 39-52);
        // the literal above already matches it — kept explicit so reset stays
        // the single source of truth when P4 lands.
        f.reset(x);
        f
    }

    /// `reset(x)` (fighter.js:39-52) — full state wipe between rounds.
    pub fn reset(&mut self, x: f64) {
        self.x = x;
        self.y = 0.0;
        self.z = 0.0;
        self.vz = 0.0;
        self.vx = 0.0;
        self.vy = 0.0;
        self.facing = if self.side == 1 { 1.0 } else { -1.0 };
        self.hp = self.max_hp;
        self.rage = 0.0;
        self.rage_t = 0.0;
        self.state = State::Intro;
        self.sf = 0.0;
        self.evade_dir = 0.0;
        self.frozen_evade = None;
        self.move_ = None;
        self.mf = 0.0;
        self.hit_count = 0.0;
        self.last_hit_f = -99.0;
        // NB: JS reset() does NOT touch hitDone/hitDoneFrame (begin() owns
        // them), prev_state, crouch_guard, hit_shake, visual_ground_ko, hidden
        // or wins — the gaps are faithful and the probe vectors pin them.
        self.stun = 0.0;
        self.visual_hit_role = HitRole::Standing;
        // JS `this.invuln = 0` goes through the setter -> generalInvuln = 0.
        self.general_invuln = 0.0;
        self.armor_t = 0.0;
        self.buffs.clear();
        self.focus = 0.0;
        self.disarmed = false;
        self.weapon_drop = None;
        self.combo = 0.0;
        self.air_attack_used = false;
        self.countering = false;
        self.buffer = None;
        self.rise_down = false;
        self.rise_ticks = 0.0;
        self.flash = 0.0;
        self.afterimage = 0.0;
        self.intent = Intent::neutral();
    }

    // ------------------------------------------------------------- getters

    /// `get weapon()` (fighter.js:53).
    pub fn weapon(&self) -> &'static Weapon {
        if self.disarmed {
            data::weapon("fists")
        } else {
            data::weapon(self.def.weapon)
        }
    }

    /// `get scale()` (fighter.js:54).
    pub fn scale(&self) -> f64 {
        data::combat_scale(self.def.id)
    }

    /// `get grounded()` (fighter.js:55).
    pub fn grounded(&self) -> bool {
        self.y <= 0.0001 && self.vy <= 0.0
    }

    /// `get free()` (fighter.js:56).
    pub fn free(&self) -> bool {
        matches!(self.state, State::Idle | State::Walk | State::Crouch)
    }

    /// `get crouching()` (fighter.js:57).
    pub fn crouching(&self) -> bool {
        self.state == State::Crouch
            || (self.move_.as_ref().is_some_and(|m| m.crouch) && self.state == State::Attack)
            || (self.state == State::Blockstun && self.crouch_guard)
    }

    /// `get raging()` (fighter.js:58).
    pub fn raging(&self) -> bool {
        self.rage_t > 0.0
    }

    /// `buff(k)` (fighter.js:59) — the live buff only while t > 0.
    pub fn buff(&self, kind: BuffKind) -> Option<&Buff> {
        self.buffs
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, b)| b)
            .filter(|b| b.t > 0.0)
    }

    /// Set a buff, updating in place when the kind exists (JS object property
    /// semantics — re-assignment keeps the insertion position, which the
    /// recorder's `Object.entries` order depends on).
    pub fn set_buff(&mut self, kind: BuffKind, buff: Buff) {
        match self.buffs.iter_mut().find(|(k, _)| *k == kind) {
            Some(slot) => slot.1 = buff,
            None => self.buffs.push((kind, buff)),
        }
    }

    /// `dmgMul()` (fighter.js:60-66). Multiplication order is load-bearing.
    pub fn dmg_mul(&self) -> f64 {
        let mut m = self.def.stats.power;
        if self.raging() {
            m *= 1.3;
        }
        if self.disarmed {
            m *= 0.6;
        }
        if let Some(b) = self.buff(BuffKind::Atk) {
            m *= b.mag;
        }
        if let Some(b) = self.buff(BuffKind::Deduce) {
            m *= b.mag;
        }
        if self.buff(BuffKind::Atkdown).is_some() {
            m *= 0.7;
        }
        m
    }

    /// `speedMul()` (fighter.js:67) — `buff('speed')?.mag ?? 1`.
    pub fn speed_mul(&self) -> f64 {
        self.buff(BuffKind::Speed).map_or(1.0, |b| b.mag)
    }

    // ------------------------------------------------------------- invuln

    /// `get invuln()` (fighter.js:70) — the derived value the recorder dumps.
    pub fn invuln(&self) -> f64 {
        self.invuln_against(None)
    }

    /// `set invuln(ticks)` (fighter.js:71) — replaces the general counter.
    pub fn set_invuln(&mut self, ticks: f64) {
        self.general_invuln = ticks;
    }

    /// `invulnAgainst(move)` (fighter.js:72-78). `incoming_move` is the JS
    /// `move?.name` of the incoming attack (only 'trackingStrike' is read).
    pub fn invuln_against(&self, incoming_move: Option<&str>) -> f64 {
        if self.state == State::Taunt {
            return 0.0;
        }
        let evade = data::evade(self.state.as_str());
        let evade_frame =
            evade.is_some_and(|e| self.sf >= e.invuln_start && self.sf < e.invuln_end);
        let tracked = self.state == State::Dodge && incoming_move == Some("trackingStrike");
        // JS: `this.generalInvuln || Number(!!evadeFrame && !tracked)`
        if self.general_invuln != 0.0 {
            self.general_invuln
        } else if evade_frame && !tracked {
            1.0
        } else {
            0.0
        }
    }

    // ------------------------------------------------------------- boxes

    /// `hurtbox(move)` (fighter.js:80-88). Null = no box (evading i-frames,
    /// or down/ko/getup). `incoming_move` is the attacker's move name.
    pub fn hurtbox(&self, incoming_move: Option<&str>) -> Option<Box2> {
        let s = self.scale();
        // A miss, not contact: a lingering swing or projectile can catch recovery.
        if (self.state == State::Dodge || self.state == State::Roll)
            && self.invuln_against(incoming_move) > 0.0
        {
            return None;
        }
        if matches!(self.state, State::Down | State::Ko | State::Getup) {
            return None;
        }
        if self.y > 0.05 || self.state == State::Jump {
            return Some(Box2 {
                x0: self.x - 0.26,
                x1: self.x + 0.26,
                y0: self.y + 0.2 * s,
                y1: self.y + 1.6 * s,
            });
        }
        let h = if self.crouching() { 1.1 } else { 1.72 };
        Some(Box2 {
            x0: self.x - 0.28,
            x1: self.x + 0.28,
            y0: 0.0,
            y1: h * s,
        })
    }

    /// `hitbox(depthGap)` (fighter.js:409-416). Elliptical sweep: reaching
    /// farther across lanes costs forward reach. None when no move is active
    /// (JS would throw; callers only invoke during an attack).
    pub fn hitbox(&self, depth_gap: f64) -> Option<Box2> {
        let m = self.move_.as_ref()?;
        let r = m.reach;
        let s = self.scale();
        // JS: `m.depthArc ? Math.sqrt(Math.max(0, 1 - (depthGap / m.depthArc) ** 2)) : 1`
        // (`x ** 2` and `x * x` are both the correctly-rounded square.)
        let arc = match m.depth_arc {
            Some(da) => {
                let q = depth_gap / da;
                (1.0 - q * q).max(0.0).sqrt()
            }
            None => 1.0,
        };
        let xa = self.x + self.facing * r[0] * arc;
        let xb = self.x + self.facing * r[1] * arc;
        Some(Box2 {
            x0: xa.min(xb),
            x1: xa.max(xb),
            y0: self.y + m.y[0] * s,
            y1: self.y + m.y[1] * s,
        })
    }

    // ------------------------------------------------------------- input sampling

    /// `sampleButtons(it, frozen)` (fighter.js:92-100). Tags the B edge at
    /// sampling time so an older held/buffered B cannot become a punish merely
    /// because the player later releases down. `frozen = true` is the
    /// hitstop path (game.js:89): buffer lives 10 frames instead of 8 and a
    /// down-press does not arm the rising tag unless already crouching.
    pub fn sample_buttons(&mut self, it: Intent, frozen: bool) {
        let ready =
            self.grounded() && (self.free() || (self.state == State::Blockstun && self.crouch_guard));
        if !ready || it.down || it.up {
            self.rise_ticks = 0.0;
            if let Some(b) = self.buffer.as_mut() {
                b.rising = false;
            }
        } else if self.rise_down {
            self.rise_ticks = 6.0; // release tick plus five more
        }
        self.rise_down = ready && it.down && (self.rise_down || self.crouching() || !frozen);
        if let Some(btn) = it.btn {
            self.buffer = Some(BufferedIntent {
                intent: it,
                t: if frozen { 10.0 } else { 8.0 },
                rising: btn == "B" && self.rise_ticks > 0.0,
            });
        }
    }

    // ------------------------------------------------------------- vitals

    /// `heal(n)` (fighter.js:427) — the fx.healNumbers sink fires here exactly
    /// as JS does (every heal site gets it: regen tick, song, heal special).
    pub fn heal(&mut self, n: f64, hooks: &mut impl SimHooks) {
        self.hp = self.max_hp.min(self.hp + n);
        hooks.heal_numbers(self, n);
    }

    /// `hurtRaw(n)` (fighter.js:428) — raw damage, floor 1 (never kills;
    /// the killing blow goes through hit()/ko with a max(0) floor instead).
    pub fn hurt_raw(&mut self, n: f64) {
        self.hp = 1.0_f64.max(self.hp - n);
    }

    // ------------------------------------------------------------- guard

    /// `blocking(guard)` (fighter.js:430-441). Sets `crouchGuard` as a side
    /// effect (the crouching getter and the recorder read it).
    pub fn blocking(&mut self, guard: &str) -> bool {
        if guard == "unblockable" || guard == "throw" {
            return false;
        }
        let can_state = matches!(
            self.state,
            State::Idle | State::Walk | State::Crouch | State::Blockstun
        );
        if !can_state || !self.grounded() {
            return false;
        }
        if self.intent.x >= 0.0 && self.state != State::Blockstun {
            return false;
        }
        if self.state == State::Blockstun && self.intent.x >= 0.0 {
            return false;
        }
        let crouch = self.intent.down;
        if guard == "low" && !crouch {
            return false;
        }
        if guard == "high" && crouch {
            return false;
        }
        self.crouch_guard = crouch;
        true
    }

    // ------------------------------------------------------------- neutral

    /// `toNeutral()` (fighter.js:249-252).
    pub fn to_neutral(&mut self) {
        self.state = if self.y > 0.01 { State::Jump } else { State::Idle };
        self.sf = 0.0;
        self.move_ = None;
        self.countering = false;
        if self.state == State::Idle {
            self.vx = 0.0;
        }
    }

    // ------------------------------------------------------- P4: per-frame update

    /// `update(it, opp)` (fighter.js:103-185) — one sim frame for this fighter.
    ///
    /// `pickFrame()` (:184) is deliberately NOT ported: `frame` is a render-only
    /// sprite name that never enters the recorded schema; the P12 renderer owns it.
    pub fn update(&mut self, it: &Intent, opp: &Fighter, hooks: &mut impl SimHooks) {
        self.intent = *it;
        self.vz = 0.0;
        self.sf += 1.0;
        // Buff tick (:107-110) — insertion order matters: poison DoT and regen
        // heal apply MID-loop, so a poison+regen pair resolves in insertion
        // order (the clamp interaction makes the two orders observable).
        let n_buffs = self.buffs.len();
        for i in 0..n_buffs {
            let kind = self.buffs[i].0;
            let mut poison = false;
            let mut regen = false;
            let mut regen_mag = 0.0;
            {
                let (_, b) = &mut self.buffs[i];
                if b.t > 0.0 {
                    b.t -= 1.0 / 60.0;
                    if self.sf % 30.0 == 0.0 {
                        if kind == BuffKind::Poison && self.hp > 1.0 {
                            poison = true;
                        }
                        if kind == BuffKind::Regen {
                            regen = true;
                            regen_mag = b.mag;
                        }
                    }
                }
            }
            if poison {
                let dmg = 12.0_f64.min(self.hp - 1.0);
                self.hurt_raw(dmg);
            }
            if regen {
                self.heal(self.max_hp * regen_mag / 10.0, hooks);
            }
        }
        // Timers (:111-115). rageT clears rage only on an exact 0 landing —
        // fractional rageT never would (faithful: gainRage/training set 600).
        if self.rage_t > 0.0 {
            self.rage_t -= 1.0;
            if self.rage_t == 0.0 {
                self.rage = 0.0;
            }
        }
        if self.general_invuln > 0.0 {
            self.general_invuln -= 1.0;
        }
        if self.flash > 0.0 {
            self.flash -= 1.0;
        }
        if self.afterimage > 0.0 {
            self.afterimage -= 1.0;
        }
        if let Some(b) = self.buffer.as_mut() {
            b.t -= 1.0;
            if b.t <= 0.0 {
                self.buffer = None;
            }
        }
        self.sample_buttons(*it, false);

        match self.state {
            // (:119-121) Match settles completion after this tick's contacts.
            State::Taunt | State::GraspHold | State::Grasped => {
                self.buffer = None;
            }
            // (:122) frozen states — nothing ticks here.
            State::Intro | State::Win | State::Ko | State::Down => {}
            // (:123-125)
            State::Hitstun | State::Blockstun | State::Stunned => {
                self.stun -= 1.0;
                if self.stun <= 0.0 {
                    self.to_neutral();
                }
            }
            // (:126-131)
            State::Knockdown => {
                if self.grounded() && self.sf > 4.0 {
                    self.state = State::Down;
                    self.sf = 0.0;
                    self.vx = 0.0;
                    hooks.sfx("slam", 0.0, 0.65);
                }
            }
            // (:132-134)
            State::Getup => {
                if self.sf > 22.0 {
                    self.to_neutral();
                }
            }
            // (:135-138) — cancelInto/runMove are P5 tripwires until then.
            State::Attack => {
                if !self.cancel_into(it, hooks) {
                    self.run_move(hooks);
                }
            }
            // (:139-142)
            State::Dodge | State::Roll => {
                let frames = data::evade(self.state.as_str())
                    .map(|e| e.frames)
                    .expect("dodge/roll always have an EVADE def");
                if self.sf >= frames {
                    self.to_neutral();
                    self.neutral_input(it, opp, hooks);
                } else {
                    self.run_evade();
                }
            }
            // (:143-147)
            State::Dash => {
                self.vx = self.facing * 7.5 / 60.0 * self.speed_mul();
                if self.sf > 14.0 {
                    self.to_neutral();
                } else if it.btn.is_some() || it.motion.is_some() {
                    self.neutral_input(it, opp, hooks);
                }
            }
            // (:148-151) — `invuln = 6` goes through the setter each tick < 3.
            State::Backstep => {
                if self.sf < 3.0 {
                    self.set_invuln(6.0);
                }
                if self.grounded() && self.sf > 4.0 {
                    self.to_neutral();
                }
            }
            State::Jump => {
                // Both live and hitstop presses have already been sampled. Spend
                // the edge on startup, not again when early landing ends the move.
                if !self.air_attack_used {
                    if let Some(btn) = self.buffer.and_then(|b| b.intent.btn) {
                        self.buffer = None;
                        self.air_attack_used = true;
                        let n = if btn == "D" || btn == "HK" {
                            "jKick"
                        } else if btn == "C" {
                            "jHeavy"
                        } else {
                            "jLight"
                        };
                        let mul = if btn == "B" { 1.25 } else { 1.0 };
                        self.start_normal(n, mul, hooks);
                    }
                }
                if self.grounded() && self.sf > 2.0 {
                    self.to_neutral();
                    self.land(hooks);
                }
            }
            // (:160-161)
            State::Idle | State::Walk | State::Crouch => {
                self.neutral_input(it, opp, hooks);
            }
        }

        // (:163-168)
        if self.rise_ticks > 0.0 {
            self.rise_ticks -= 1.0;
        }
        // Evade is a press edge, not a recovery buffer (:164).
        self.frozen_evade = None;
        if self.state == State::Down {
            if self.hp <= 0.0 {
                self.state = State::Ko;
            } else if self.sf > 36.0 {
                self.state = State::Getup;
                self.sf = 0.0;
                self.set_invuln(24.0);
            }
        }

        // Physics (:169-179). `grounded` is re-evaluated AFTER the y/vy change.
        if !self.grounded() || self.vy > 0.0 {
            let floaty = self.move_.as_ref().is_some_and(|m| m.floaty);
            self.vy += data::GRAV * if floaty { 0.6 } else { 1.0 };
            self.y += self.vy;
            if self.y <= 0.0 {
                self.y = 0.0;
                if self.vy < 0.0 {
                    self.vy = 0.0;
                }
            }
        }
        self.x += self.vx;
        // JS Math.max/min propagate NaN; f64::max/min pick the non-NaN operand.
        // z/vz are always finite in the sim, so the two agree on every value
        // the sim can produce (documented divergence, unreachable input).
        self.z = (-data::STAGE_DEPTH).max(data::STAGE_DEPTH.min(self.z + self.vz));
        if self.grounded() && !matches!(self.state, State::Dash | State::Attack | State::Knockdown) {
            self.vx *= 0.7;
        }
        if self.state == State::Knockdown && self.grounded() {
            self.vx *= 0.8;
        }
        self.x = (-data::STAGE_HALF).max(data::STAGE_HALF.min(self.x));

        // Weapon pickup (:180-183). The fighter stores the drop's ID; the hook
        // resolves the live position (Match owns the records — P9) and clears
        // `weapon_drop` in `weapon_pickup` (game.js:482-485).
        if self.disarmed {
            if let Some(id) = self.weapon_drop {
                if self.grounded() && self.free() {
                    if let Some((dx, dz)) = hooks.drop_pos(id) {
                        if crate::jsmath::js_hypot(self.x - dx, self.z - dz) < 0.5 {
                            self.disarmed = false;
                            hooks.weapon_pickup(self);
                        }
                    }
                }
            }
        }
        // (:184) `this.frame = this.pickFrame()` — render-only, never recorded.
    }

    /// `runEvade()` (fighter.js:187-194) — smoothstep travel, then stationary
    /// recovery once `sf >= travelFrames` (progress saturates at 1).
    pub fn run_evade(&mut self) {
        let e = data::evade(self.state.as_str()).expect("run_evade only runs in dodge/roll");
        let progress = |frame: f64| {
            let t = 1.0_f64.min(frame / e.travel_frames);
            t * t * (3.0 - 2.0 * t)
        };
        let delta = self.evade_dir * e.distance * (progress(self.sf + 1.0) - progress(self.sf));
        self.vx = if self.state == State::Roll { self.facing * delta } else { 0.0 };
        self.vz = if self.state == State::Dodge { delta } else { 0.0 };
    }

    /// `neutralInput(it, opp)` (fighter.js:196-247).
    pub fn neutral_input(&mut self, it: &Intent, opp: &Fighter, hooks: &mut impl SimHooks) {
        if !self.grounded() {
            return;
        }
        // (:199-202) taunt — Match settles completion at TAUNT_TICKS (P6).
        if it.taunt && self.free() {
            self.state = State::Taunt;
            self.sf = 0.0;
            self.vx = 0.0;
            self.buffer = None;
            return;
        }
        // (:203-209) evade — the live press, else the copy held() stashed.
        let evade = if it.evade { Some(*it) } else { self.frozen_evade };
        if let Some(ev) = evade {
            if self.free() {
                // JS: evade.depth || !evade.x ? 'dodge' : 'roll'
                let depth_t = ev.depth.is_some_and(|d| d != 0.0);
                self.state = if depth_t || ev.x == 0.0 { State::Dodge } else { State::Roll };
                // JS: Math.sign(evade.depth || evade.x || 1) — the || chain
                // guarantees a nonzero base, so sign is ±1 (never 0/NaN).
                let base = ev
                    .depth
                    .filter(|d| *d != 0.0)
                    .unwrap_or(if ev.x != 0.0 { ev.x } else { 1.0 });
                self.evade_dir = if base > 0.0 { 1.0 } else { -1.0 };
                self.sf = 0.0;
                self.buffer = None;
                self.run_evade();
                return;
            }
        }
        // (:210) the live intent wins when a button is pressed; else the buffer.
        let want: Option<Intent> =
            if it.btn.is_some() { Some(*it) } else { self.buffer.map(|b| b.intent) };
        // (:211-212) super — every roster def has a super (generator-asserted),
        // so the JS `this.def.super` truthiness check is always true.
        if let Some(w) = &want {
            if w.super_req && self.raging() {
                self.buffer = None;
                self.start_special(&self.def.super_move, 2.0, true, hooks);
                return;
            }
        }
        // (:213-216) motion specials — `blind` blocks the start and FALLS
        // THROUGH (no buffer clear, no return).
        if let Some(w) = &want {
            if let Some(motion) = w.motion {
                if w.btn != Some("HK") {
                    let sp = self.def.specials.iter().find(|s| {
                        s.input == Some(motion)
                            && if s.btn == Some("S") { w.btn != Some("D") } else { w.btn == Some("D") }
                    });
                    if let Some(sp) = sp {
                        if self.buff(BuffKind::Blind).is_none() {
                            self.buffer = None;
                            self.start_special(sp, w.strength, false, hooks);
                            return;
                        }
                    }
                }
            }
        }
        // (:217) dash
        if it.dash > 0.0 && self.state != State::Dash {
            self.state = State::Dash;
            self.sf = 0.0;
            hooks.dust(self.x, 0.0, -self.facing, self.z);
            return;
        }
        // (:218) backstep
        if it.dash < 0.0 {
            self.state = State::Backstep;
            self.sf = 0.0;
            self.vy = 4.5 / 60.0;
            self.vx = -self.facing * 5.0 / 60.0;
            return;
        }
        // (:219-230) buttons.
        if let Some(w) = &want {
            if let Some(btn) = w.btn {
                // (:220-221) rising read BEFORE the buffer clears.
                let rising = self.buffer.as_ref().is_some_and(|b| b.rising) && self.rise_ticks > 0.0;
                self.buffer = None;
                if btn == "B" && rising {
                    self.start_normal("risingMid", 1.0, hooks);
                    return;
                }
                // (:223) close-range throw gate.
                let close = (opp.z - self.z).abs() < data::MELEE_DEPTH
                    && (opp.x - self.x).abs() < 0.95
                    && opp.grounded()
                    && !matches!(opp.state, State::Knockdown | State::Down | State::Getup);
                // (:224) — `want.x` truthiness: any nonzero direction throws.
                if btn == "C" && w.x != 0.0 && close {
                    self.start_normal("throw", 1.0, hooks);
                    return;
                }
                // (:226) — buffered heavy kick keeps the press-time direction.
                if btn == "HK" {
                    let n = if w.down {
                        "sweep"
                    } else if w.x > 0.0 {
                        "trackingStrike"
                    } else {
                        "heavyKick"
                    };
                    self.start_normal(n, 1.0, hooks);
                    return;
                }
                // (:227-229) — `cr` reads the LIVE intent's down, not want's.
                let cr = it.down;
                let n = if cr {
                    match btn {
                        "A" => "crLight",
                        "B" => "crMedium",
                        "C" => "crHeavy",
                        "D" => "crKick",
                        // JS would call startNormal(undefined) -> NORMALS[undefined]
                        // throws; buttons are A-D/HK by construction upstream.
                        other => unreachable!("button {other} in the crouch normal map"),
                    }
                } else {
                    match btn {
                        "A" => "light",
                        "B" => "medium",
                        "C" => "heavy",
                        "D" => "kick",
                        other => unreachable!("button {other} in the normal map"),
                    }
                };
                self.start_normal(n, 1.0, hooks);
                return;
            }
        }
        // (:231-235) jump
        if it.up {
            self.state = State::Jump;
            self.sf = 0.0;
            self.air_attack_used = false;
            self.vy = 10.4 / 60.0;
            self.vx = it.x * self.facing * 3.0 / 60.0 * self.speed_mul();
            return;
        }
        // (:236) crouch
        if it.down {
            self.state = State::Crouch;
            self.vx = 0.0;
            return;
        }
        // (:237-245) walk — depth defaults to 0; the diagonal uses V8's exact
        // hypot (the walk branch is where CPU intents hit it with depth 0).
        if it.x != 0.0 || it.depth.is_some_and(|d| d != 0.0) {
            self.state = State::Walk;
            let sp =
                if it.x > 0.0 { self.def.stats.walk } else { self.def.stats.walk * 0.78 } * self.speed_mul();
            let depth = it.depth.unwrap_or(0.0);
            let diagonal = 1.0_f64.max(crate::jsmath::js_hypot(it.x, depth));
            self.vx = it.x * self.facing * sp / (60.0 * diagonal);
            self.vz = depth * self.def.stats.walk * self.speed_mul() * 0.84 / (60.0 * diagonal);
            return;
        }
        // (:246)
        self.state = State::Idle;
    }

    /// `land()` (fighter.js:253) — dust + land sfx (sinks; args mirror the
    /// `fx.dust(x, 0, dir, z)` call shape).
    pub fn land(&mut self, hooks: &mut impl SimHooks) {
        hooks.dust(self.x, 0.0, 0.0, self.z);
        hooks.sfx("land", 0.0, 0.37);
    }

    // ------------------------------------------------------- P5: the moves
    // fighter.js:256-408 — startNormal / startSpecial / begin / applyBuff /
    // cancelInto / runMove / isActive. Game-side effects go through SimHooks;
    // the crate stays renderer-free.

    /// `startNormal(name, dmgMul = 1)` (fighter.js:256-268).
    pub fn start_normal(&mut self, name: &'static str, dmg_mul: f64, hooks: &mut impl SimHooks) {
        let n = data::normal(name);
        let w = self.weapon();
        // :258 — the fists speed is -1: JS Math.round(-0.5) === -0 while Rust's
        // f64::round gives -1; jsmath::js_round pins the oracle (the whole
        // disarmed startup column in the P5 gate hangs on this).
        let slow = if name == "heavy" || name == "crHeavy" {
            w.speed
        } else {
            crate::jsmath::js_round(w.speed / 2.0)
        };
        // :259 — reach override XOR reach multiplier (generator invariant).
        let reach_base = match (n.reach, n.reach_mul) {
            (Some(r), _) => r,
            (None, Some(mul)) => w.reach * mul,
            (None, None) => panic!("normal {name} has neither reach nor reachMul"),
        };
        let reach = reach_base * self.scale();
        let mut m = Move {
            name,
            normal: true,
            startup: 2.0_f64.max(n.startup + slow),
            dmg: n.dmg * w.power * dmg_mul,
            reach: [0.15, reach],
            hits: 1.0,
            active: n.active,
            recovery: n.recovery,
            y: n.y,
            guard: n.guard,
            hs: n.hs,
            bs: n.bs,
            push: n.push,
            stop: n.stop,
            kick: n.kick,
            heavy: n.heavy,
            crouch: n.crouch,
            knock: n.knock,
            air: n.air,
            depth_arc: n.depth_arc,
            ..Move::blank(name)
        };
        // :262-264 — `m.frames` is render-only (pickFrame), not ported.
        if name == "trackingStrike" && (self.disarmed || self.def.weapon == "fists") {
            m.kick = true;
        }
        // :265 — true-fists characters (yosai, akuro): throw becomes a 4-frame
        // active poke. Disarmed non-fists fighters do NOT take this branch
        // (they keep throw's active and eat the :266 exemption instead).
        if name == "throw" && self.def.weapon == "fists" {
            m.active = 4.0;
        }
        // :266 — unarmed penalty; kicks and throws are exempt. Read AFTER
        // :262 so a disarmed trackingStrike (now a kick) keeps full damage.
        if self.disarmed && !m.kick && !matches!(name, "kick" | "crKick" | "jKick" | "throw") {
            m.dmg *= 0.75;
        }
        self.begin(m, hooks);
    }

    /// `startSpecial(sp, s, isSuper)` (fighter.js:270-349).
    pub fn start_special(
        &mut self,
        sp: &'static Special,
        strength: f64,
        is_super: bool,
        hooks: &mut impl SimHooks,
    ) {
        self.start_special_from(sp, strength, is_super, None, None, hooks);
    }

    pub(crate) fn start_special_from(
        &mut self,
        sp: &'static Special,
        strength: f64,
        is_super: bool,
        source: Option<&'static crate::model::FighterDef>,
        mask_weapons: Option<[&'static str; 3]>,
        hooks: &mut impl SimHooks,
    ) {
        let w = source.map_or_else(|| self.weapon(), |d| data::weapon(d.weapon));
        let scale = source.map_or_else(|| self.scale(), |d| data::combat_scale(d.id));
        // :272-279 the base move literal. startup/recovery/type are
        // generator-asserted present on every roster special; `active` keeps
        // the JS `?? 2` default at the read site (Option in the model).
        let dmg = sp.dmg.unwrap_or_else(|| sp.proj.map_or(0.0, |p| p.dmg));
        let mut m = Move {
            name: sp.id,
            special: true,
            super_move: is_super,
            def: Some(sp),
            mv_type: Some(sp.mv_type),
            startup: sp.startup,
            active: sp.active.unwrap_or(2.0),
            recovery: sp.recovery,
            dmg,
            hits: sp.hits.unwrap_or(1.0),
            guard: if sp.unblockable.unwrap_or(false) { "unblockable" } else { "mid" },
            reach: [0.1, (w.reach + 0.2) * scale],
            y: [0.0, 1.9],
            hs: Some(22.0),
            bs: Some(14.0),
            push: Some(0.9),
            stop: if is_super { 16.0 } else { 10.0 },
            knock: true,
            invuln_to: sp.invuln.unwrap_or(0.0),
            armor: sp.armor.unwrap_or(false),
            guard_break: sp.guard_break.unwrap_or(false),
            strength,
            effect: sp.effect,
            chip: true,
            borrowed_weapon: source.map(|d| d.weapon),
            mask_weapons,
            ..Move::blank(sp.id)
        };
        // :280-284 super: frames are render-only; rage resets; superFlash is a sink.
        if is_super {
            self.rage = 0.0;
            self.rage_t = 0.0;
            hooks.super_flash(self, sp);
        }
        // :285 focus spend — `this.focus` truthiness: 0 skips.
        if sp.uses_focus.unwrap_or(false) && self.focus != 0.0 {
            m.dmg *= 1.0 + 0.35 * self.focus;
            m.used_focus = Some(self.focus);
            self.focus = 0.0;
        }
        let st = m.startup; // :286
        // Type switch (:287-343). JS stores hooks as object keys (auto-sorted
        // ascending); we keep a Vec and sort — runMove looks up by frame, so
        // order never matters. `st - 1 < 1` hooks are faithfully dead (runMove's
        // f starts at 1).
        match sp.mv_type {
            "projectile" => {
                m.active = 1.0;
                m.dmg = 0.0;
                m.hooks.push((st as i32, Hook::SpawnProjectile { sp, strength, is_super }));
                if sp.self_dmg.is_some_and(|sd| sd != 0.0) {
                    m.hooks.push(((st - 1.0) as i32, Hook::SelfDmgFrac { frac: sp.self_dmg.unwrap() }));
                }
            }
            "song" => {
                m.active = 1.0;
                m.dmg = 0.0;
                m.hooks.push((st as i32, Hook::Song { sp, strength, is_super }));
            }
            "rush" => {
                m.vx = pick_dist(sp, strength) / m.active;
                m.through = sp.through.unwrap_or(false);
                m.hit_interval = Some(2.0_f64.max((m.active / m.hits).floor()));
                m.reach = [-0.2, (w.reach * 0.85 + 0.3) * scale];
            }
            "leap" => {
                m.leap = Some(Leap { dist: pick_dist(sp, strength), landed: false });
                m.y = [-0.6, 1.6];
                m.hit_interval = Some(3.0_f64.max((m.active / m.hits).floor()));
            }
            "rising" => {
                m.rise = Some(Rise {
                    vy: sp.vy.unwrap_or(9.0) / 60.0,
                    vx: sp.vx.unwrap_or(1.0) / 60.0,
                });
                m.y = [0.4, 2.5];
                m.floaty = true;
                m.hit_interval = Some(3.0_f64.max((m.active / m.hits).floor()));
                m.launch = true;
                m.reach = [-0.1, (w.reach * 0.7 + 0.2) * scale];
            }
            "counter" => {
                let window = sp.window.expect("counter special carries window");
                m.counter = Some([st, st + window]);
                m.active = window;
                m.dmg = 0.0;
                m.counter_dmg = sp.dmg;
                m.counter_anim = sp.counter_anim;
            }
            "buff" => {
                m.active = 1.0;
                m.dmg = 0.0;
                m.hooks.push((st as i32, Hook::ApplyBuff { sp }));
            }
            "heal" => {
                m.active = 1.0;
                m.dmg = 0.0;
                m.hooks.push((st as i32, Hook::Heal { sp }));
            }
            "teleport" => {
                m.active = 1.0;
                m.dmg = 0.0;
                m.hooks.push((st as i32, Hook::TeleportBehind));
            }
            "grab" => {
                m.active = 2.0;
                m.dmg = 0.0;
                m.contact = Some(Contact::TryGrab { sp });
            }
            "shout" => {
                m.active = 1.0;
                m.dmg = 0.0;
                m.contact = Some(Contact::Shout { sp });
            }
            "pillar" => {
                m.active = 1.0;
                m.dmg = 0.0;
                m.hooks.push((st as i32, Hook::SpawnPillar { sp }));
            }
            "breath" => {
                let range = sp.range.expect("breath special carries range");
                m.breath = Some(Breath { range, color: sp.color, dragon: sp.dragon.unwrap_or(false) });
                m.reach = [0.2, range];
                m.y = [0.3, 1.9];
                m.hit_interval = Some(3.0_f64.max((m.active / m.hits).floor()));
                if sp.self_dmg.is_some_and(|sd| sd != 0.0) {
                    m.hooks.push((st as i32, Hook::BreathSelfDmg { raw: sp.self_dmg.unwrap() }));
                }
            }
            "mask_sequence" => {
                m.reach = [0.1, crate::iuchiban::BOX_RANGE];
                m.knock = false;
                m.push = Some(0.15);
                m.bs = Some(6.0); // Defender can change guard or evade between pulses.
                m.stop = 5.0;
            }
            other => panic!("unknown special type: {other}"),
        }
        m.hooks.sort_by_key(|(f, _)| *f);
        // :344 super unblockable passthrough — only while the move still has dmg.
        if is_super && m.dmg != 0.0 {
            m.unblockable = sp.unblockable.unwrap_or(false);
        }
        self.begin(m, hooks); // :345
        // :346-347 voice. indexOf is specials-only; the super is -1 but takes
        // the 'super' branch, so max(0, ·) only ever guards that case.
        let voice = source.unwrap_or(self.def);
        let si = voice
            .specials
            .iter()
            .position(|s| std::ptr::eq(s, sp))
            .map_or(0, |i| i as i32)
            .max(0);
        let line = if is_super { "super".to_string() } else { format!("special{si}") };
        hooks.voice(voice.id, &line, self.side, 1.0);
        // :348
        self.afterimage = if is_super { 60.0 } else { 20.0 };
    }

    /// `begin(m)` (fighter.js:351-357).
    fn begin(&mut self, mut m: Move, hooks: &mut impl SimHooks) {
        m.total = m.startup + m.active + m.recovery;
        // Read the flags before the move is stored (m is moved below).
        let air = m.air;
        let heavy = m.heavy;
        let special = m.special;
        let super_move = m.super_move;
        self.move_ = Some(m);
        // game.js:152 identity stand-in (see the field doc): every activation
        // is a distinct "object" for the train info tracking.
        self.move_serial += 1;
        self.mf = 0.0;
        self.state = State::Attack;
        self.sf = 0.0;
        self.hit_count = 0.0;
        self.last_hit_f = -99.0;
        self.hit_done = false;
        self.hit_done_frame = -1.0;
        if !air {
            self.vx = 0.0;
        }
        // :356 — normals only; specials voice after begin (:347).
        if !special && !super_move {
            let line = if heavy { "heavy" } else { "attack" };
            let vol = if heavy { 0.85 } else { 0.4 };
            hooks.voice(self.def.id, line, self.side, vol);
        }
    }

    /// `applyBuff(sp)` (fighter.js:418-425).
    pub fn apply_buff(&mut self, sp: &Special, hooks: &mut impl SimHooks) {
        let b = sp.buff.expect("buff-type special carries sp.buff");
        if b.kind == "focus" {
            // JS Math.min(b.stacks, focus + 1); focus templates always carry
            // stacks (roster.js:50). A missing stacks would be NaN in JS but
            // Rust's min picks the non-NaN operand — unreachable by data.
            self.focus = b.stacks.unwrap_or(f64::NAN).min(self.focus + 1.0);
            self.set_buff(BuffKind::Focus, Buff { t: b.dur, mag: self.focus });
        } else {
            let kind = BuffKind::from_data(b.kind);
            self.set_buff(kind, Buff { t: b.dur, mag: b.mag.unwrap_or(1.0) });
        }
        if b.kind == "armor" {
            self.armor_t = b.dur * 60.0;
        }
        hooks.aura(self, sp.color.unwrap_or(0xffffff), 45.0);
        hooks.popup(self, sp.name, sp.color);
    }

    /// `cancelInto(it)` (fighter.js:360-371) — a connected slash can be
    /// cancelled into a special or the super early in its recovery.
    pub fn cancel_into(&mut self, it: &Intent, hooks: &mut impl SimHooks) -> bool {
        // :361 — `(it.motion || it.superReq) ? it : this.buffer`.
        let want: Option<Intent> =
            if it.motion.is_some() || it.super_req { Some(*it) } else { self.buffer.map(|b| b.intent) };
        let Some(w) = want else { return false };
        // :362 — `!m?.normal`: no move at all is a false.
        let Some(m) = self.move_.as_ref() else { return false };
        if !m.normal || m.heavy || m.air || m.name == "throw" || self.hit_count == 0.0 || self.disarmed {
            return false;
        }
        // :363 — window: early recovery only.
        if self.mf > m.startup + m.active + 8.0 {
            return false;
        }
        // :364 — super cancel. `self.def` is a &'static copy, so the super
        // reference outlives the mutable borrow start_special needs.
        if w.super_req && self.raging() {
            self.buffer = None;
            self.start_special(&self.def.super_move, 2.0, true, hooks);
            return true;
        }
        // :365 — motion-cancel gates.
        let motion = match w.motion {
            Some(mo) if w.btn != Some("HK") && self.buff(BuffKind::Blind).is_none() => mo,
            _ => return false,
        };
        // :366 — the same lookup predicate as neutralInput.
        let sp = self.def.specials.iter().find(|s| {
            s.input == Some(motion)
                && if s.btn == Some("S") { w.btn != Some("D") } else { w.btn == Some("D") }
        });
        let Some(sp) = sp else { return false };
        // :368-370
        self.buffer = None;
        hooks.aura(self, sp.color.unwrap_or(0xffffff), 12.0);
        self.start_special(sp, w.strength, false, hooks);
        true
    }

    /// `runMove(opp)` (fighter.js:373-402). JS takes `opp` but never reads it.
    /// The move is cloned once per frame: hooks mutate `self` mid-run, and the
    /// only write-back to the move object is the leap `landed` flag (written
    /// through immediately — the landing branch below can `return`).
    pub fn run_move(&mut self, hooks: &mut impl SimHooks) {
        let m = self.move_.clone().expect("run_move only runs in attack state");
        let f = self.mf + 1.0; // :374 `const f = ++this.mf`
        self.mf = f;
        // :375 iai draw.
        if m.def.is_some_and(|d| d.anim == "iai") && f == 1.0_f64.max(m.startup - 7.0) {
            hooks.sfx("drawSteel", 0.0, 0.52);
        }
        // :376-379 swing.
        if f == 1.0_f64.max(m.startup - 3.0) && m.breath.is_none() && m.dmg != 0.0 && m.counter.is_none() {
            if let Some(swing) = crate::sound::swing_sound(self, &m) {
                let vol = if m.heavy || m.super_move { 0.81 } else { 0.56 };
                hooks.sfx(swing, 0.0, vol);
            }
        }
        // :380 breath sfx — JS calls sfx(name) with one arg; audio.js:189
        // defaults delayFrames=0, gain=1.
        if f == m.startup + 1.0 {
            if let Some(breath) = m.breath {
                hooks.sfx(if breath.dragon { "dragonBreath" } else { "fireball" }, 0.0, 1.0);
            }
        }
        // :381 scheduled hooks (sorted; lookup by frame).
        let hook: Option<Hook> = m.hooks.iter().find(|(hf, _)| *hf as f64 == f).map(|(_, h)| *h);
        if let Some(hook) = hook {
            self.run_hook(&hook, hooks);
        }
        // :382 invuln passthrough. JS reads the `invuln` getter, which during
        // an attack equals generalInvuln (evade frames need dodge/roll state).
        if m.invuln_to != 0.0 && f <= m.invuln_to {
            let g = self.general_invuln.max(1.0);
            self.set_invuln(g);
        }
        // :383-384.
        let act = f > m.startup && f <= m.startup + m.active;
        self.countering = m.counter.is_some_and(|c| f >= c[0] && f <= c[1]);
        // :385-386 rush dash.
        if m.vx != 0.0 && act {
            self.vx = self.facing * m.vx * self.speed_mul();
        } else if m.vx != 0.0 && f == m.startup + m.active + 1.0 {
            self.vx = 0.0;
        }
        // :387 rising takeoff.
        if let Some(rise) = m.rise {
            if f == m.startup + 1.0 {
                self.vy = rise.vy;
                self.vx = self.facing * rise.vx;
            }
        }
        // :388-391 leap takeoff — `t` is the full airtime for vy = 8.5/60.
        if let Some(leap) = m.leap {
            if f == m.startup + 1.0 {
                let t = 2.0 * (8.5 / 60.0) / -data::GRAV;
                self.vy = 8.5 / 60.0;
                self.vx = self.facing * leap.dist / t;
            }
        }
        // :392 breath cone fx every 3rd active frame.
        if let Some(breath) = m.breath {
            if act && f % 3.0 == 0.0 {
                hooks.breath_fx(self, breath);
            }
        }
        // :393 air normals land early.
        if m.air && self.grounded() && f > 2.0 {
            self.to_neutral();
            self.land(hooks);
            return;
        }
        // :395-400 airborne rise/leap: recover on landing, hold in the air.
        if (m.rise.is_some() || m.leap.is_some()) && f > m.startup + 2.0 {
            if self.grounded() {
                if let Some(leap) = m.leap {
                    if !leap.landed {
                        if let Some(l) = self.move_.as_mut().and_then(|mv| mv.leap.as_mut()) {
                            l.landed = true;
                        }
                        let color = m.def.and_then(|d| d.color).unwrap_or(0xaaaaaa);
                        hooks.quake(self.x, color, self.z);
                        hooks.shake(10.0);
                    }
                }
                if f > m.startup + m.active {
                    self.vx = 0.0;
                    if f >= m.total {
                        self.to_neutral();
                    }
                    return;
                }
            } else if f >= m.total {
                // :399 hold recovery until landing.
                self.mf = m.total - 1.0;
                return;
            }
        }
        if f >= m.total {
            self.to_neutral();
        }
    }

    /// Execute one scheduled `m.hooks[f]` closure (the startSpecial hook
    /// sites). Self-only effects run here; game-side effects go through the
    /// hooks sink (Match implements for real — P6/P9; the gates record).
    fn run_hook(&mut self, hook: &Hook, hooks: &mut impl SimHooks) {
        match *hook {
            Hook::SpawnProjectile { sp, strength, is_super } => {
                let proj = sp.proj.expect("projectile special carries proj");
                hooks.spawn_projectile(self, &proj, strength, is_super, sp.return_weapon.unwrap_or(false));
            }
            Hook::SelfDmgFrac { frac } => {
                self.hurt_raw(self.max_hp * frac);
            }
            Hook::Song { sp, strength, is_super } => {
                self.heal(self.max_hp * sp.heal.expect("song special carries heal"), hooks);
                hooks.notes(self);
                let proj = sp.proj.expect("song special carries proj");
                // :295 — the song call omits returnWeapon (undefined ≡ false).
                hooks.spawn_projectile(self, &proj, strength, is_super, false);
            }
            Hook::ApplyBuff { sp } => self.apply_buff(sp, hooks),
            Hook::Heal { sp } => {
                self.heal(self.max_hp * sp.amount.expect("heal special carries amount"), hooks);
                if sp.regen.is_some_and(|r| r != 0.0) {
                    self.set_buff(BuffKind::Regen, Buff { t: 4.0, mag: sp.regen.unwrap() });
                }
                hooks.aura(self, sp.color.unwrap_or(0x88ffcc), 40.0);
            }
            Hook::TeleportBehind => hooks.teleport_behind(self),
            Hook::SpawnPillar { sp } => {
                hooks.spawn_pillar(self, sp);
                if let Some(sd) = sp.self_dmg {
                    if sd != 0.0 {
                        self.hurt_raw(self.max_hp * sd);
                    }
                }
            }
            Hook::BreathSelfDmg { raw } => self.hurt_raw(raw),
        }
    }

    /// `isActive()` (fighter.js:403-408) — the multi-hit gate Match reads in
    /// resolveHits (P7).
    pub fn is_active(&self) -> bool {
        let Some(m) = self.move_.as_ref() else { return false };
        // JS `!m.dmg` — 0 is falsy.
        if self.state != State::Attack || m.dmg == 0.0 {
            return false;
        }
        let f = self.mf;
        if m.mask_weapons.is_some() {
            return m.mask_index(f).is_some();
        }
        if m.leap.is_some() {
            return f > m.startup
                && self.vy < 0.02
                && f <= m.startup + m.active + 30.0
                && self.hit_count < m.hits;
        }
        f > m.startup
            && f <= m.startup + m.active
            && self.hit_count < m.hits
            && f - self.last_hit_f >= m.hit_interval.unwrap_or(99.0)
    }
}

/// `pick(sp.dist, s)` (fighter.js:8) for the generator-normalized `[v; 3]`
/// dist arrays: JS `v[Math.min(s, v.length - 1)]`. Strength is integer-valued
/// upstream (AI specials send 1..3, the super path sends 2); a fractional
/// strength would index undefined in JS — unreachable by construction.
fn pick_dist(sp: &Special, strength: f64) -> f64 {
    let dist = sp.dist.expect("rush/leap specials carry dist");
    dist[strength.clamp(0.0, 2.0) as usize]
}

/// All-sink `SimHooks` — for gates that exercise pure sim methods without
/// recording effects (P3's heal/hurtRaw vectors) and for hosts that only care
/// about some channels.
pub struct NoopHooks;

impl SimHooks for NoopHooks {
    fn dust(&mut self, _x: f64, _y: f64, _dir: f64, _z: f64) {}
    fn sfx(&mut self, _name: &str, _delay: f64, _vol: f64) {}
    fn weapon_pickup(&mut self, _f: &mut Fighter) {}
    fn drop_pos(&self, _id: u64) -> Option<(f64, f64)> {
        None
    }
    fn voice(&mut self, _id: &str, _line: &str, _side: i32, _chance: f64) {}
    fn aura(&mut self, _f: &Fighter, _color: u32, _frames: f64) {}
    fn popup(&mut self, _f: &Fighter, _text: &str, _color: Option<u32>) {}
    fn notes(&mut self, _f: &Fighter) {}
    fn heal_numbers(&mut self, _f: &Fighter, _n: f64) {}
    fn quake(&mut self, _x: f64, _color: u32, _z: f64) {}
    fn shake(&mut self, _mag: f64) {}
    fn breath_fx(&mut self, _f: &Fighter, _breath: Breath) {}
    fn super_flash(&mut self, _f: &Fighter, _sp: &Special) {}
    fn spawn_projectile(
        &mut self,
        _f: &mut Fighter,
        _proj: &Proj,
        _strength: f64,
        _is_super: bool,
        _return_weapon: bool,
    ) {
    }
    fn spawn_pillar(&mut self, _f: &Fighter, _sp: &'static Special) {}
    fn teleport_behind(&mut self, _f: &mut Fighter) {}
}

/// Presentation/Match-side effects `update` triggers in JS through the `game`
/// reference. The crate stays renderer-agnostic: Match (P6) implements this;
/// the P4 gate uses a recording stub.
///
/// JS call sites: `game.fx.dust(...)` (fighter.js:217 dash, :253 land),
/// `game.audio.sfx(name, delay, vol)` (:129 slam, :253 land),
/// `game.onPickup(this)` (:182), and the drop record's live `.x`/`.z` (:181).
pub trait SimHooks {
    /// `fx.dust(x, y, dir, z)` — third arg is `-facing` on dash, `0` on land.
    fn dust(&mut self, x: f64, y: f64, dir: f64, z: f64);
    /// `audio.sfx(name, delay, vol)`.
    fn sfx(&mut self, name: &str, delay: f64, vol: f64);
    /// `game.onPickup(f)` — Match removes the drop record, pops up, plays sfx;
    /// the crate contract also clears `f.weapon_drop` (game.js:482-485).
    fn weapon_pickup(&mut self, f: &mut Fighter);
    /// Live position of the dropped-weapon record (fighter.js:181).
    fn drop_pos(&self, id: u64) -> Option<(f64, f64)>;

    // ---- P5: move-constructor / runMove effect sinks (fighter.js:256-408) ----

    /// `audio.voice(id, line, side, chance)` (fighter.js:347, :356).
    fn voice(&mut self, id: &str, line: &str, side: i32, chance: f64);
    /// `game.fx.aura(f, color, frames)` (fighter.js:320, :370, :424).
    fn aura(&mut self, f: &Fighter, color: u32, frames: f64);
    /// `game.popup(f, text, color)` (fighter.js:425).
    fn popup(&mut self, f: &Fighter, text: &str, color: Option<u32>);
    /// `game.fx.notes(f)` (fighter.js:295) — song special.
    fn notes(&mut self, f: &Fighter);
    /// `game.fx.healNumbers?.(f, n)` (fighter.js:428) — fires on every heal.
    fn heal_numbers(&mut self, f: &Fighter, n: f64);
    /// `game.fx.quake(x, color, z)` (fighter.js:397) — leap landing.
    fn quake(&mut self, x: f64, color: u32, z: f64);
    /// `game.shake(mag)` (fighter.js:398) — leap landing.
    fn shake(&mut self, mag: f64);
    /// breath cone fx (fighter.js:392) — every 3rd active frame.
    fn breath_fx(&mut self, f: &Fighter, breath: Breath);
    /// `game.superFlash(f, sp)` (fighter.js:283).
    fn super_flash(&mut self, f: &Fighter, sp: &Special);
    /// `game.spawnProjectile(f, sp.proj, s, isSuper, returnWeapon)` (:290, :295).
    fn spawn_projectile(
        &mut self,
        f: &mut Fighter,
        proj: &Proj,
        strength: f64,
        is_super: bool,
        return_weapon: bool,
    );
    /// `game.spawnPillar(f, sp)` (fighter.js:336).
    fn spawn_pillar(&mut self, f: &Fighter, sp: &'static Special);
    /// `game.teleportBehind(f)` (fighter.js:324).
    fn teleport_behind(&mut self, f: &mut Fighter);
}