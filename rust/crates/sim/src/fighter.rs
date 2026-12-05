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
use crate::model::{Effect, FighterDef, Special, Weapon};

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
}

impl Move {
    /// An inert move — used by tests and by states that only need a placeholder.
    /// P5 builds real moves via start_normal/start_special.
    pub fn blank(name: &'static str) -> Move {
        Move {
            name,
            normal: false,
            special: false,
            super_move: false,
            mv_type: None,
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
    pub mf: f64,
    pub hit_count: f64,
    pub last_hit_f: f64,
    /// begin() flags (fighter.js:354) — once-per-move hit bookkeeping (P7).
    pub hit_done: bool,
    pub hit_done_frame: f64,

    // stun / invuln (fighter.js:45)
    pub stun: f64,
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
            mf: 0.0,
            hit_count: 0.0,
            last_hit_f: -99.0,
            hit_done: false,
            hit_done_frame: -1.0,
            stun: 0.0,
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
        // them), prev_state, crouch_guard, hit_shake, hidden or wins — the
        // gaps are faithful and the probe vectors pin them.
        self.stun = 0.0;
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

    /// `heal(n)` (fighter.js:427) — the fx.healNumbers call is a renderer sink.
    pub fn heal(&mut self, n: f64) {
        self.hp = self.max_hp.min(self.hp + n);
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
}