//! Typed data model for the sim (U1-P1/P2), hand-written.
//!
//! The literal data itself is GENERATED — see `data.rs` and
//! `rust/tools/gen_roster.mjs` (regenerate: `node rust/tools/gen_roster.mjs`).
//! The generator reads js/roster.js, js/fighter.js, js/evasion.js and
//! js/body-scale.js directly, so there is no hand transcription of numbers.
//!
//! Float rule (ADR-007 / rust-anything-cli-parity): every numeric field is an
//! `f64` emitted from JS `Number.prototype.toString()` (shortest round-trip).
//! Rust `str::parse::<f64>()` is correctly rounded, so a generated literal
//! parses back to the identical f64 the JS sim holds. Frame counts are f64 too
//! (JS has no int/float split); cast to `usize`/`i32` only at Rust integer
//! boundaries (array index, loop bound).
//!
//! Naming: JS `type` -> `mv_type` and JS `super` -> `super_move` (`type`/`super`
//! are Rust keywords). `dist`/`speed` scalars are normalized to `[v, v, v]` so
//! `pick(v, s) = v[min(s, len-1)]` always yields `v` — identical to the JS
//! scalar branch.

/// js/roster.js WEAPONS. `hand` is only present on the yumi ('L').
#[derive(Clone, Copy, Debug)]
pub struct Weapon {
    pub len: f64,
    pub reach: f64,
    pub grip: f64,
    pub two_hand: bool,
    pub speed: f64,
    pub power: f64,
    pub sheath: bool,
    pub hand: Option<&'static str>,
}

/// js/fighter.js NORMALS — the universal command normals.
#[derive(Clone, Copy, Debug)]
pub struct Normal {
    pub frames: [&'static str; 2],
    pub startup: f64,
    pub active: f64,
    pub recovery: f64,
    pub dmg: f64,
    /// Absolute reach override (risingMid/kick/heavyKick/trackingStrike/sweep/crKick/throw).
    pub reach: Option<f64>,
    /// Multiplier on weapon reach when `reach` is absent (light/medium/heavy/crLight/crMedium/crHeavy/jLight/jHeavy).
    pub reach_mul: Option<f64>,
    pub y: [f64; 2],
    pub guard: &'static str,
    /// Hitstun on hit — game.js:427 reads `m.hs ?? 16`. Absent on `throw`.
    pub hs: Option<f64>,
    /// Blockstun on guard — game.js:360 reads `m.bs ?? 12`. Absent on `throw`.
    pub bs: Option<f64>,
    /// Knockback — game.js:360/427 read `m.push ?? 0.8`. Absent on `throw`.
    pub push: Option<f64>,
    /// Hitstop — game.js:406 reads `m.stop ?? 8`; every normal carries it.
    pub stop: f64,
    pub kick: bool,
    pub heavy: bool,
    pub crouch: bool,
    pub knock: bool,
    pub air: bool,
    /// trackingStrike only — elliptical reach falloff across lanes.
    pub depth_arc: Option<f64>,
}

/// js/evasion.js EVADE — dodge / roll frame windows.
#[derive(Clone, Copy, Debug)]
pub struct EvadeDef {
    pub frames: f64,
    pub invuln_start: f64,
    pub invuln_end: f64,
    pub travel_frames: f64,
    pub distance: f64,
}

/// A special-move projectile template (js/roster.js `specials[].proj` / `super.proj`).
#[derive(Clone, Copy, Debug)]
pub struct Proj {
    pub kind: &'static str,
    /// Normalized to 3 elements (scalar speed -> [v, v, v]).
    pub speed: [f64; 3],
    pub dmg: f64,
    /// Absent on some projectiles (thrown_tanto); sim defaults to 1.
    pub hits: Option<f64>,
    pub life: f64,
    pub size: f64,
    pub color: u32,
    pub ground: bool,
    pub low: bool,
    pub arc: bool,
    /// shuriken only.
    pub count: Option<f64>,
    /// shuriken only.
    pub spread: Option<f64>,
    pub effect: Option<Effect>,
}

/// A status-effect payload carried by a projectile (metsubishi blind, poisonededge
/// poison, bartercoin stun/text, thrownet pull/stun, bitterroot poison, bloodink poison).
#[derive(Clone, Copy, Debug)]
pub struct Effect {
    pub poison: Option<f64>,
    pub blind: Option<f64>,
    pub stun: Option<f64>,
    pub text: Option<&'static str>,
    pub pull: Option<bool>,
}

/// tamotsu wordspeace `debuff: { atkdown: 6 }`.
#[derive(Clone, Copy, Debug)]
pub struct Debuff {
    pub atkdown: Option<f64>,
}

/// A buff template (focus/deduce/speed/armor/evade/atk).
#[derive(Clone, Copy, Debug)]
pub struct Buff {
    pub kind: &'static str,
    pub dur: f64,
    pub mag: Option<f64>,
    pub stacks: Option<f64>,
}

/// js/roster.js `specials[]` entry AND `super` (startSpecial reads the same shape;
/// the super is simply invoked with isSuper=true). Optional fields mirror the JS
/// "absent means off" semantics.
#[derive(Clone, Copy, Debug)]
pub struct Special {
    pub id: &'static str,
    pub name: &'static str,
    /// Motion input — specials only. The super is triggered by C+D (`superReq`),
    /// so it has no input; `specials.find(s => s.input === …)` never scans it.
    pub input: Option<&'static str>,
    /// Button — specials only ('S' slash / 'D' kick). Absent on the super.
    pub btn: Option<&'static str>,
    /// JS `type`: projectile | counter | rising | grab | buff | heal | teleport |
    /// rush | leap | shout | breath | song | pillar.
    pub mv_type: &'static str,
    pub anim: &'static str,
    pub startup: f64,
    pub active: Option<f64>,
    pub recovery: f64,
    pub dmg: Option<f64>,
    /// Normalized to 3 elements (scalar dist -> [v, v, v]); None when the move has no dash.
    pub dist: Option<[f64; 3]>,
    pub hits: Option<f64>,
    pub vy: Option<f64>,
    pub vx: Option<f64>,
    pub invuln: Option<f64>,
    pub range: Option<f64>,
    pub window: Option<f64>,
    pub stun: Option<f64>,
    pub push: Option<f64>,
    pub text: Option<&'static str>,
    pub heal: Option<f64>,
    pub amount: Option<f64>,
    pub regen: Option<f64>,
    pub delay: Option<f64>,
    /// Top-level `kind` — only the taint pillar carries one (proj.kind is separate).
    pub kind: Option<&'static str>,
    pub self_dmg: Option<f64>,
    pub drain: Option<f64>,
    pub to: Option<&'static str>,
    pub counter_anim: Option<&'static str>,
    pub return_weapon: Option<bool>,
    pub uses_focus: Option<bool>,
    pub armor: Option<bool>,
    pub guard_break: Option<bool>,
    pub through: Option<bool>,
    pub unblockable: Option<bool>,
    pub color: Option<u32>,
    pub dragon: Option<bool>,
    pub proj: Option<Proj>,
    pub buff: Option<Buff>,
    pub effect: Option<Effect>,
    pub debuff: Option<Debuff>,
}

/// All-default special — the generated literals override only present fields and
/// struct-update with this (`..EMPTY_SPECIAL`) to stay compact and const-friendly.
pub const EMPTY_SPECIAL: Special = Special {
    id: "",
    name: "",
    input: None,
    btn: None,
    mv_type: "",
    anim: "",
    startup: 0.0,
    active: None,
    recovery: 0.0,
    dmg: None,
    dist: None,
    hits: None,
    vy: None,
    vx: None,
    invuln: None,
    range: None,
    window: None,
    stun: None,
    push: None,
    text: None,
    heal: None,
    amount: None,
    regen: None,
    delay: None,
    kind: None,
    self_dmg: None,
    drain: None,
    to: None,
    counter_anim: None,
    return_weapon: None,
    uses_focus: None,
    armor: None,
    guard_break: None,
    through: None,
    unblockable: None,
    color: None,
    dragon: None,
    proj: None,
    buff: None,
    effect: None,
    debuff: None,
};

/// js/roster.js `stats`.
#[derive(Clone, Copy, Debug)]
pub struct Stats {
    pub hp: f64,
    pub walk: f64,
    pub power: f64,
    pub defense: f64,
}

/// A roster entry. Presentation-only fields (title, clan, mon, color, home,
/// scale, build, look, boss, offhand, oneHand) are intentionally NOT modeled —
/// the sim reads only id, name, weapon, stats, specials, super, quotes.
#[derive(Clone, Copy, Debug)]
pub struct FighterDef {
    pub id: &'static str,
    pub name: &'static str,
    pub weapon: &'static str,
    pub stats: Stats,
    pub specials: [Special; 4],
    /// JS `def.super` (all 15 fighters have one).
    pub super_move: Special,
    pub quotes: [&'static str; 3],
}