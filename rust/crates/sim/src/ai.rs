//! CPU opponent (js/ai.js) — the AI port (P11/U2).
//!
//! Based on the `AI` class. The JS AI holds `this.m = match`
//! and reads `m.f` / `m.projectiles` / `m.rng` / `m.opts` / `m.clock`; a Rust
//! [`Match`] cannot hold an AI that borrows it back, so [`AI::think`] takes the
//! fields it reads as parameters and mutates only AI-local state. The shared
//! per-match rng (ADR-007) is threaded through as `&mut Rng`. Native decisions
//! can diverge from the original replay, but remain seeded.
//!
//! `Intent::neutral()` (fighter.rs) is the ai.js:62 base intent (`strength: 1`).

use std::collections::HashMap;

use crate::data;
use crate::fighter::{Fighter, Intent, State};
use crate::matchsim::{MatchOpts, Projectile};
use crate::model::Special;
use crate::rng::Rng;

/// The opponent threat already judged — one roll per move / per projectile /
/// per punish window (ai.js:21 `this.judged`). JS stores the move or projectile
/// OBJECT (identity compare) or a `'p'+mf+name` string; the Rust stand-ins are
/// the move serial, the projectile slot, and the (mf, name) pair.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Judged {
    None,
    Move(u64),
    Proj(usize),
    Punish(f64, &'static str),
}

/// A held footsie decision (ai.js:250 `pick`): a walk direction + optional crouch.
#[derive(Clone, Copy, Debug)]
struct Hold {
    x: f64,
    /// `None` = the JS hold object carries no `down` key, so re-applying it
    /// (`{ ...it, ...this.hold }`) leaves the base intent's `down` untouched.
    down: Option<bool>,
}

/// An action queued while the AI could not act, fired the moment it can
/// (ai.js:94 punish, :227 meaty). `why` selects the meaty re-fire at :230.
#[derive(Clone, Copy, Debug)]
struct Queued {
    btn: &'static str,
    why: &'static str,
    #[allow(dead_code)]
    t: f64,
}

/// A game plan from the fighter's weapon and kit (ai.js:35-48).
#[derive(Clone, Copy, Debug)]
struct Plan {
    name: &'static str,
    tip: f64,
    crowd: f64,
    proj: f64,
    dash: f64,
    jump: f64,
    heavy: f64,
    poke: f64,
}

/// Snapshot of [`AI`]'s decision state (see [`AI::view`]). `hold` is
/// `(x, down)` with `down: None` when the JS hold has no `down` key.
#[derive(Clone, Debug)]
pub struct AiView {
    pub d: f64,
    pub style: f64,
    pub hold: Option<(f64, Option<bool>)>,
    pub hold_t: f64,
    pub guard_t: f64,
    pub guard_low: bool,
    pub queued: Option<&'static str>,
    pub op_blocks: f64,
    pub super_cd: f64,
    pub grasp_walk: f64,
    pub lateral_read: f64,
    pub cancelled: bool,
    pub flank_z: Option<f64>,
    pub flank_ticks: f64,
    pub cd: Vec<(&'static str, f64)>,
    /// The intent the last `think()` returned (`None` before the first).
    pub last: Option<Intent>,
}

#[derive(Clone, Debug)]
pub struct AI {
    i: usize,
    #[allow(dead_code)]
    d: f64,
    react: f64,
    block_p: f64,
    punish_p: f64,
    anti_air_p: f64,
    cancel_p: f64,
    style: f64,
    hold: Option<Hold>,
    hold_t: f64,
    guard_t: f64,
    /// Set only for a guard read on a normal with no incoming projectile.
    guarded_normal: Option<u64>,
    guard_low: bool,
    judged: Judged,
    cd: HashMap<&'static str, f64>,
    queued: Option<Queued>,
    op_blocks: f64,
    super_cd: f64,
    plan: Option<Plan>,
    grasp_walk: f64,
    lateral_read: f64,
    // ai.js fields first assigned mid-think (not in the ctor):
    cancelled: bool,
    evade_read: Option<u64>,
    flank_z: Option<f64>,
    flank_ticks: f64,
    /// The last decision (`think()`'s return), kept for the parity probe /
    /// debug overlays — never read by the decision logic.
    last: Option<Intent>,
}

impl AI {
    /// ai.js:9-29. `difficulty | 0 || 2` truncates to int, maps 0/NaN to 2,
    /// then clamps to 1..=4. Consumes ONE rng draw (the per-match `style`).
    pub fn new(idx: usize, difficulty: f64, rng: &mut Rng) -> AI {
        let t = difficulty.trunc();
        let d = if t == 0.0 || t.is_nan() { 2.0 } else { t };
        let d = d.clamp(1.0, 4.0);
        let di = (d - 1.0) as usize;
        AI {
            i: idx,
            d,
            react: [22.0, 15.0, 11.0, 8.0][di],
            block_p: [0.3, 0.55, 0.75, 0.88][di],
            punish_p: [0.25, 0.5, 0.75, 0.92][di],
            anti_air_p: [0.2, 0.45, 0.65, 0.82][di],
            cancel_p: [0.1, 0.3, 0.55, 0.75][di],
            style: 0.3 + rng.next() * 0.5,
            hold: None,
            hold_t: 0.0,
            guard_t: 0.0,
            guarded_normal: None,
            guard_low: false,
            judged: Judged::None,
            cd: HashMap::new(),
            queued: None,
            op_blocks: 0.0,
            super_cd: 0.0,
            plan: None,
            grasp_walk: 0.0,
            lateral_read: 0.0,
            cancelled: false,
            evade_read: None,
            flank_z: None,
            flank_ticks: 0.0,
            last: None,
        }
    }

    /// ai.js:49-50 — the AI's fighter and its opponent.
    #[inline]
    fn me<'a>(&self, f: &'a [Fighter; 2]) -> &'a Fighter {
        &f[self.i]
    }
    #[inline]
    fn op<'a>(&self, f: &'a [Fighter; 2]) -> &'a Fighter {
        &f[1 - self.i]
    }

    /// ai.js:51 — the first special whose type is one of `kinds`.
    fn sp<'a>(&self, me: &'a Fighter, kinds: &[&str]) -> Option<&'a Special> {
        me.def.specials.iter().find(|s| kinds.contains(&s.mv_type))
    }

    /// ai.js:52 — `!(this.cd[k] > 0)`; an absent key is ready.
    fn ready(&self, k: &str) -> bool {
        self.cd.get(k).map_or(true, |&v| !(v > 0.0))
    }
    /// ai.js:53.
    fn cool(&mut self, k: &'static str, n: f64) {
        self.cd.insert(k, n);
    }

    /// ai.js:55 — apply `{ btn: ['A','B','C'][strength] ?? 'B', motion: s.input,
    /// strength }` onto the intent (the `{ ...it, ...this.special(s, n) }` spreads).
    fn special(it: &mut Intent, s: &Special, strength: f64) {
        it.btn = Some(match strength {
            0.0 => "A",
            1.0 => "B",
            2.0 => "C",
            _ => "B",
        });
        it.motion = s.input;
        it.strength = strength;
    }

    /// ai.js:35-48 — the game plan, cached on first call.
    fn game_plan(&mut self, me: &Fighter) -> Plan {
        if let Some(p) = self.plan {
            return p;
        }
        let w = me.def.weapon;
        let has_proj = me
            .def
            .specials
            .iter()
            .any(|s| s.mv_type == "projectile" || s.mv_type == "pillar");
        let kind = if ["yari", "yumi", "bo"].contains(&w) || (has_proj && me.weapon().reach >= 1.6)
        {
            "keepaway"
        } else if ["tanto", "kodachi", "fists"].contains(&w) {
            "rushdown"
        } else if ["tetsubo", "nodachi"].contains(&w) {
            "power"
        } else {
            "duelist"
        };
        let p = match kind {
            "keepaway" => Plan { name: "keepaway", tip: 0.98, crowd: 0.6, proj: 1.5, dash: 0.4, jump: 0.5, heavy: 1.0, poke: 0.8 },
            "rushdown" => Plan { name: "rushdown", tip: 0.7, crowd: 0.0, proj: 0.5, dash: 2.2, jump: 1.6, heavy: 0.6, poke: 1.4 },
            "power" => Plan { name: "power", tip: 0.95, crowd: 0.4, proj: 0.8, dash: 0.6, jump: 0.4, heavy: 2.0, poke: 0.7 },
            _ => Plan { name: "duelist", tip: 0.9, crowd: 0.2, proj: 1.0, dash: 1.0, jump: 0.8, heavy: 1.2, poke: 1.0 },
        };
        self.plan = Some(p);
        p
    }

    /// A read-only view of the decision state, for the parity probe
    /// (probe_ai.mjs `aiSnap`). Cooldowns are sorted by key.
    pub fn view(&self) -> AiView {
        let mut cd: Vec<(&'static str, f64)> = self.cd.iter().map(|(k, v)| (*k, *v)).collect();
        cd.sort_by(|a, b| a.0.cmp(b.0));
        AiView {
            d: self.d,
            style: self.style,
            hold: self.hold.map(|h| (h.x, h.down)),
            hold_t: self.hold_t,
            guard_t: self.guard_t,
            guard_low: self.guard_low,
            queued: self.queued.map(|q| q.btn),
            op_blocks: self.op_blocks,
            super_cd: self.super_cd,
            grasp_walk: self.grasp_walk,
            lateral_read: self.lateral_read,
            cancelled: self.cancelled,
            flank_z: self.flank_z,
            flank_ticks: self.flank_ticks,
            cd,
            last: self.last,
        }
    }

    /// The AI's live flank target (ai.js `flankZ`) — read by the sibling
    /// AI's flank gate (ai.js:190).
    pub fn flank_z(&self) -> Option<f64> {
        self.flank_z
    }

    /// ai.js:300-301 — the match reports guards so the CPU can open a turtle
    /// with throws. `defender_side` is the blocked fighter's side index.
    pub fn note_block(&mut self, defender_side: usize) {
        if defender_side == 1 - self.i {
            self.op_blocks += 1.0;
        }
    }

    /// ai.js:57-298 — one decision. Returns the frame intent.
    ///
    /// `opp_flank_z` is the sibling AI's `flankZ` (ai.js:190 reads
    /// `this.m.ai[1 - i].flankZ`); a Rust `Match` cannot hand `think` a borrow
    /// of the sibling AI while `self` is mutably borrowed, so the caller passes
    /// the value. `None` covers "no sibling AI" and "sibling not flanking".
    #[allow(clippy::too_many_arguments)]
    pub fn think(
        &mut self,
        f: &[Fighter; 2],
        projectiles: &[Projectile],
        rng: &mut Rng,
        opts: &MatchOpts,
        clock: f64,
        opp_flank_z: Option<f64>,
    ) -> Intent {
        let it = think(self, f, projectiles, rng, opts, clock, opp_flank_z);
        self.last = Some(it);
        it
    }
}

/// ECMAScript `Math.sign`: 0 for ±0, NaN for NaN. Rust's `f64::signum` returns
/// 1.0 for +0.0, which would flip the ai.js:111 projectile-lane sign compare
/// (`Math.sign` is legitimately 0 there). The other `Math.sign` sites are
/// guard-protected non-zero, but every use goes through here for uniformity.
#[inline]
fn js_sign(x: f64) -> f64 {
    if x.is_nan() {
        x
    } else if x < 0.0 {
        -1.0
    } else if x > 0.0 {
        1.0
    } else {
        0.0
    }
}

/// ai.js:250 `pick(x, n, extra)` — store the held footsie decision and return
/// the intent with it applied. `down` is `extra.down` — `None` when the call
/// passes no extra (the spread then leaves `it.down` as it was).
#[inline]
fn pick(ai: &mut AI, it: Intent, x: f64, n: f64, down: Option<bool>) -> Intent {
    ai.hold = Some(Hold { x, down });
    ai.hold_t = n;
    let mut r = it;
    r.x = x;
    if let Some(d) = down {
        r.down = d;
    }
    r
}

/// The decision body, kept as a free function so `self` (AI state) and the
/// borrowed match fields don't fight the borrow checker inside one impl method.
fn think(
    ai: &mut AI,
    f: &[Fighter; 2],
    projectiles: &[Projectile],
    rng: &mut Rng,
    opts: &MatchOpts,
    clock: f64,
    opp_flank_z: Option<f64>,
) -> Intent {
    let me = ai.me(f);
    let op = ai.op(f);
    // ai.js:59-60 — tick every cooldown and the super cooldown.
    for v in ai.cd.values_mut() {
        *v -= 1.0;
    }
    if ai.super_cd > 0.0 {
        ai.super_cd -= 1.0;
    }
    let g = ai.game_plan(me);
    // ai.js:62 — the base intent; Intent::neutral() is exactly this shape
    // (x/up/down/btn/motion/superReq/dash falsy, strength 1).
    let mut it = Intent::neutral();
    let dz = op.z - me.z;

    // ai.js:65-69 — observe completed sim ticks for lateral habits.
    if op.state == State::Dodge && op.sf >= 3.0 {
        ai.lateral_read = 25.0;
    } else if op.free() && op.vz.abs() > 0.01 {
        ai.lateral_read = 25.0f64.min(ai.lateral_read + 2.0);
    } else {
        ai.lateral_read = 0.0f64.max(ai.lateral_read - 1.0);
    }

    // ai.js:71-76 — grasped: one release reaction at sf === 11 - 2*d.
    if me.state == State::Grasped {
        if me.sf == 11.0 - 2.0 * ai.d && rng.next() < 0.14 * ai.d {
            it.btn = Some("A");
        }
        return it;
    }
    // ai.js:77-82 — graspHold: a second Heavy toward the nearby corner.
    if me.state == State::GraspHold {
        if me.sf != 12.0 - ai.d {
            return it;
        }
        let x = if me.x.abs() > 4.0 {
            js_sign(me.x) * me.facing
        } else if rng.next() < 0.65 {
            1.0
        } else {
            -1.0
        };
        it.btn = Some("C");
        it.x = x;
        return it;
    }
    // ai.js:83
    if !me.free() || !op.free() || dz.abs() > 0.30 {
        ai.grasp_walk = 0.0;
    }
    let dist = (op.x - me.x).abs();
    let reach = me.weapon().reach * me.scale();
    let om = if op.state == State::Attack {
        op.move_.as_ref()
    } else {
        None
    };
    let op_reach = om.map_or_else(|| op.weapon().reach * op.scale(), |m| m.reach[1]);
    let op_recovering = matches!(om, Some(m) if op.mf > m.startup + m.active);
    let op_left = om.map_or(0.0, |m| m.total - op.mf);

    // ai.js:91-96 — stuck in blockstun: keep the guard up, line up a punish.
    if me.state == State::Blockstun {
        it.x = -1.0;
        it.down = me.crouch_guard;
        if let Some(m) = om {
            if (m.heavy || m.special) && m.recovery >= 18.0 && rng.next() < ai.punish_p {
                ai.queued = Some(Queued {
                    btn: "C",
                    why: "punish",
                    t: 20.0,
                });
            }
        }
        return it;
    }
    // ai.js:97
    if !me.free() && me.state != State::Attack {
        ai.guard_t = 0.0;
        return it;
    }

    // ai.js:99-108 — our own attack: cancel a connected poke into a special.
    if me.state == State::Attack {
        if let Some(m) = me.move_.as_ref() {
            if m.normal
                && !m.heavy
                && !m.air
                && me.hit_count > 0.0
                && me.mf <= m.startup + m.active + 6.0
                && !ai.cancelled
                && rng.next() < ai.cancel_p
            {
                ai.cancelled = true;
                let s = if op.state == State::Hitstun {
                    ai.sp(me, &["rush", "leap"])
                } else {
                    ai.sp(me, &["projectile", "rush"])
                };
                if let Some(s) = s {
                    AI::special(&mut it, s, 2.0);
                    return it;
                }
            }
        }
        return it;
    }
    ai.cancelled = false;

    // ai.js:111 — a projectile heading at us on our lane.
    let op_side = 1 - ai.i;
    let proj_idx = projectiles
        .iter()
        .position(|p| {
            p.owner == op_side
                && (p.z - me.z).abs() < p.size + 0.25
                && js_sign(me.x - p.x) == js_sign(p.vx)
                && (me.x - p.x).abs() < 3.2
        });

    // ai.js:112-120 — rise attack out of knockdown / wake-up.
    if (me.rise_down || me.rise_ticks > 0.0)
        && me.grounded()
        && op.grounded()
        && proj_idx.is_none()
        && op.invuln() == 0.0
        && dz.abs() <= 0.30
        && dist < 1.05 * me.scale()
        && ai.ready("rise")
        && ((op.free() && ai.guard_t <= 0.0 && ai.hold_t <= 0.0)
            || (op_recovering && op_left >= 15.0))
    {
        let strike = rng.next() < 0.25 + 0.08 * ai.d;
        ai.cool("rise", if strike { 70.0 } else { 20.0 });
        if strike {
            ai.queued = None;
            ai.guard_t = 0.0;
            ai.hold_t = 0.0;
            ai.grasp_walk = 0.0;
            it.btn = Some("B");
            return it;
        }
    }

    // ai.js:122-126 — an action queued while we could not act.
    if let Some(q) = ai.queued {
        ai.queued = None;
        if q.t > 0.0
            && dist < reach + 0.35
            && (op_recovering
                || op.state == State::Blockstun
                || op.state == State::Hitstun)
        {
            it.btn = Some(q.btn);
            return it;
        }
    }

    // ai.js:128-143 — a visible heavy/throw windup: sidestep or roll before guarding.
    let winding = matches!(om, Some(m)
        if (m.heavy || m.name == "throw")
            && m.grasp_release.is_none()
            && op.mf < m.startup
            && op.mf >= 3.0f64.max(ai.react - 9.0)
            && dist < op_reach + 0.40);
    if winding && ai.evade_read != Some(op.move_serial) && me.grounded() && me.free() {
        ai.evade_read = Some(op.move_serial);
        if ai.ready("evade") && rng.next() < 0.24 + 0.07 * ai.d {
            ai.cool("evade", 84.0);
            ai.hold_t = 0.0;
            ai.guard_t = 0.0;
            let room_behind = data::STAGE_HALF + me.x * me.facing;
            if dist < 1.65
                && room_behind >= data::EVADE_ROLL.distance
                && rng.next() < 0.4 + g.crowd * 0.35
            {
                it.evade = true;
                it.x = -1.0;
                return it;
            }
            let depth = if me.z > 0.25 {
                -1.0
            } else if me.z < -0.25 {
                1.0
            } else if rng.next() < 0.5 {
                1.0
            } else {
                -1.0
            };
            it.evade = true;
            it.depth = Some(depth);
            return it;
        }
    }

    // ai.js:144-169 — see the attack (after reaction time) and decide once.
    let threat = matches!(om, Some(m)
        if m.dmg != 0.0 && !op_recovering && op.mf >= ai.react && dist < op_reach + 0.7);
    if threat || proj_idx.is_some() {
        let judged_target = if om.is_some() {
            Judged::Move(op.move_serial)
        } else {
            Judged::Proj(
                proj_idx.expect("threat||proj with no om implies a projectile"),
            )
        };
        if ai.judged != judged_target {
            ai.judged = judged_target;
            // jump-in: knock it down
            if op.y > 0.3 && dist < 2.8 && proj_idx.is_none() && rng.next() < ai.anti_air_p {
                let rising = ai.sp(me, &["rising"]);
                if let Some(rising) = rising {
                    AI::special(&mut it, rising, 2.0);
                    return it;
                }
                if dist < reach + 0.2 {
                    it.btn = Some("C");
                    return it;
                }
            }
            // roll / sidestep the projectile
            if proj_idx.is_some()
                && me.free()
                && me.grounded()
                && ai.ready("evade")
                && rng.next() < 0.22 + 0.10 * ai.d
            {
                ai.cool("evade", 100.0);
                if g.name == "rushdown" && dist > reach && rng.next() < 0.5 {
                    it.evade = true;
                    it.x = 1.0;
                    return it;
                }
                let depth = if me.z > 0.4 {
                    -1.0
                } else if me.z < -0.4 {
                    1.0
                } else if rng.next() < 0.5 {
                    1.0
                } else {
                    -1.0
                };
                it.evade = true;
                it.depth = Some(depth);
                return it;
            }
            // hop the projectile, sometimes
            if proj_idx.is_some() && !threat && dist > 3.5 && rng.next() < 0.15 * ai.d {
                ai.guard_t = 0.0;
                it.up = true;
                it.x = 1.0;
                return it;
            }
            // counter
            let counter = ai.sp(me, &["counter"]);
            if threat
                && counter.is_some()
                && dist < 2.0
                && ai.ready("counter")
                && rng.next() < 0.06 * ai.d
            {
                ai.cool("counter", 240.0);
                if let Some(counter) = counter {
                    AI::special(&mut it, counter, 1.0);
                }
                return it;
            }
            // guard
            if rng.next() < ai.block_p {
                let guard_kind = match om {
                    Some(m) => m.guard,
                    None => {
                        if proj_idx.map_or(false, |pi| projectiles[pi].low) {
                            "low"
                        } else {
                            "mid"
                        }
                    }
                };
                ai.guard_low = guard_kind == "low";
                ai.guarded_normal = om.filter(|m| m.normal && proj_idx.is_none()).map(|_| op.move_serial);
                ai.guard_t = match om {
                    Some(m) => 8.0f64.max(m.total - op.mf + 4.0),
                    None => 20.0,
                };
            }
        }
    }
    // A normal that missed cannot hit during recovery. Let the existing lane
    // tracking / punish logic act instead of backing away until the move ends.
    if ai.guard_t > 0.0
        && ai.guarded_normal == Some(op.move_serial)
        && op_recovering
        && op.hit_count == 0.0
        && proj_idx.is_none()
    {
        ai.guard_t = 0.0;
    }
    // ai.js:170-171
    if om.is_none() && proj_idx.is_none() && ai.guard_t > 0.0 && op.state != State::Attack {
        ai.guard_t = ai.guard_t.min(3.0);
    }
    if ai.guard_t > 0.0 {
        ai.guard_t -= 1.0;
        it.x = -1.0;
        it.down = ai.guard_low;
        return it;
    }

    // ai.js:174-183 — tracking strike before walking back into alignment.
    let track = data::normal("trackingStrike");
    let track_reach = track.reach.expect("trackingStrike carries reach");
    let track_depth = track.depth_arc.expect("trackingStrike carries depthArc");
    if proj_idx.is_none()
        && me.grounded()
        && op.grounded()
        && (op.free() || op.state == State::Dodge)
        && ai.lateral_read >= 8.0
        && ai.ready("track")
        && crate::jsmath::js_hypot(
            0.0f64.max(dist - 0.18) / (track_reach * me.scale()),
            dz / track_depth,
        ) < 1.0
    {
        let swing = rng.next() < 0.25 + 0.08 * ai.d;
        ai.cool("track", if swing { 85.0 } else { 25.0 });
        if swing {
            ai.hold_t = 0.0;
            ai.grasp_walk = 0.0;
            ai.flank_z = None;
            it.x = 1.0;
            it.btn = Some("HK");
            return it;
        }
    }

    // ai.js:185-201 — take an outside line, then re-engage.
    let rear_room = data::STAGE_HALF + me.x * me.facing;
    if me.free() && me.grounded() && ai.grasp_walk == 0.0 && ai.queued.is_none() {
        if ai.flank_z.is_none()
            && om.is_none()
            && proj_idx.is_none()
            && op.free()
            && dist > 1.5
            && ai.ready("flank")
            && opp_flank_z.is_none()
            && rng.next() < (if rear_room < 1.0 { 0.10 } else { 0.025 })
        {
            let dir = if me.z.abs() > 0.4 {
                -js_sign(me.z)
            } else if rng.next() < 0.5 {
                1.0
            } else {
                -1.0
            };
            ai.flank_z = Some(dir * data::STAGE_DEPTH * (0.75 + rng.next() * 0.17));
            ai.flank_ticks = 65.0;
            ai.cool("flank", 185.0);
            ai.hold_t = 0.0;
        }
        if let Some(fz) = ai.flank_z {
            let gap = fz - me.z;
            ai.flank_ticks -= 1.0;
            if ai.flank_ticks <= 0.0
                || gap.abs() < 0.07
                || proj_idx.is_some()
                || (om.is_some() && dz.abs() < 0.5 && dist < op_reach + 0.35)
            {
                ai.flank_z = None;
            } else {
                let x = if dist > reach + 0.45 {
                    1.0
                } else if dist < reach * 0.70 && rear_room > 0.45 {
                    -1.0
                } else {
                    0.0
                };
                it.depth = Some(js_sign(gap));
                it.x = x;
                return it;
            }
        }
    } else {
        ai.flank_z = None;
    }
    if me.free() && dz.abs() > 0.30 {
        it.depth = Some(js_sign(dz));
        it.x = if dist > reach + 0.35 { 1.0 } else { 0.0 };
        return it;
    }

    // ai.js:203-215 — punish a whiff or a slow recovery.
    if let Some(om_move) = om {
        if op_recovering && ai.judged != Judged::Punish(op.mf, om_move.name) {
            ai.judged = Judged::Punish(op.mf, om_move.name);
            if op_left >= 10.0 && rng.next() < ai.punish_p {
                if me.grounded()
                    && op.grounded()
                    && op_left >= 25.0
                    && dist < 0.85 * me.scale()
                    && rng.next() < 0.3
                {
                    it.btn = Some("HK");
                    it.down = !om_move.crouch;
                    return it;
                }
                if dist < reach + 0.25 {
                    it.btn = Some(if op_left >= 20.0 { "C" } else { "B" });
                    return it;
                }
                let rush = ai.sp(me, &["rush", "leap"]);
                if let Some(rush) = rush {
                    if dist < 4.0 && op_left >= 18.0 {
                        AI::special(&mut it, rush, 2.0);
                        return it;
                    }
                }
                if dist < reach + 1.6 {
                    // ai.js:213 stores {x:0, dash:1}; the dash is overridden to 0
                    // when the hold is re-applied at ai.js:243, so it is dead.
                    ai.hold = Some(Hold { x: 0.0, down: None });
                    ai.hold_t = 1.0;
                    it.dash = 1.0;
                    it.x = 1.0;
                    return it;
                }
            }
        }
    }

    // ai.js:217-222 — Rage: spend the super on an opening, or point blank.
    // No roster super carries a falsy dist (all 22 roster dists are non-zero),
    // so the JS `dist ?` truthiness check reduces to Some/None here.
    let super_reach = match me.def.super_move.dist {
        Some(d) => reach.max(d[1] * 0.8),
        None => reach + 0.4,
    };
    // me.def.super is always present (all 15 fighters have one), so the JS
    // `me.def.super &&` truthiness check is a no-op.
    if me.raging()
        && ai.super_cd <= 0.0
        && dist < super_reach
        && ((op_recovering && op_left >= 14.0)
            || op.state == State::Stunned
            || (me.rage_t < 90.0 && rng.next() < 0.05))
    {
        ai.super_cd = 1500.0 + (rng.next() * 900.0).floor();
        it.btn = Some("C");
        it.super_req = true;
        return it;
    }

    // ai.js:224-229 — opponent on the floor: walk to the tip and wait.
    if matches!(op.state, State::Knockdown | State::Down | State::Getup) {
        if dist > reach * 0.95 {
            it.x = 1.0;
        } else if dist < reach * 0.6 {
            it.x = -1.0;
        }
        if op.state == State::Getup
            && op.sf >= 18.0
            && dist < reach
            && rng.next() < 0.25 + 0.1 * ai.d
        {
            let btn = if rng.next() < 0.5 { "B" } else { "A" };
            ai.queued = Some(Queued {
                btn,
                why: "meaty",
                t: 1.0,
            });
        }
        return it;
    }
    // ai.js:230
    if let Some(q) = ai.queued {
        if q.why == "meaty" && op.free() && dist < reach + 0.2 {
            ai.queued = None;
            it.btn = Some(q.btn);
            return it;
        }
    }

    // ai.js:232-241 — commit briefly to entering grasp range.
    let catchable =
        proj_idx.is_none() && me.grounded() && op.free() && op.grounded() && op.invuln() == 0.0;
    if !catchable || dist > 1.65 {
        ai.grasp_walk = 0.0;
    }
    if catchable
        && ai.ready("grasp")
        && (ai.grasp_walk > 0.0
            || (dist >= 0.90
                && dist <= 1.48
                && ai.ready("walkIn")
                && rng.next() < (if ai.op_blocks > 1.0 {
                    0.40
                } else if g.name == "rushdown" {
                    0.07
                } else {
                    0.035
                })))
    {
        if ai.grasp_walk == 0.0 {
            ai.grasp_walk = 20.0;
            ai.cool("walkIn", 100.0);
            ai.hold_t = 0.0;
        }
        if dist < 0.90 {
            ai.grasp_walk = 0.0;
            ai.cool("grasp", 120.0);
            ai.op_blocks = 0.0;
            it.btn = Some("C");
            it.x = 1.0;
            return it;
        }
        ai.grasp_walk -= 1.0;
        it.x = 1.0;
        return it;
    }

    // ai.js:242-243 — a held footsie decision.
    if ai.hold_t > 0.0 {
        ai.hold_t -= 1.0;
        if let Some(hold) = ai.hold {
            it.x = hold.x;
            if let Some(d) = hold.down {
                it.down = d;
            }
        }
        it.dash = 0.0;
        return it;
    }

    // ai.js:245-297 — footsies: decide what to do at this range.
    let tip = reach * g.tip;
    let urgent =
        opts.timer > 0.0 && clock < 25.0 && me.hp / me.max_hp < op.hp / op.max_hp;
    let agg = ai.style
        * (if me.raging() { 1.3 } else { 1.0 })
        * (if me.hp < op.hp * 0.6 { 1.2 } else { 1.0 })
        * (if urgent { 1.8 } else { 1.0 });
    let proj_sp = ai.sp(me, &["projectile", "pillar"]);

    // ai.js:252-257 — grasp is a point-blank mixup.
    if proj_idx.is_none()
        && me.grounded()
        && op.free()
        && op.grounded()
        && op.invuln() == 0.0
        && dist < 0.9
        && ai.ready("grasp")
        && rng.next() < (if ai.op_blocks > 1.0 {
            0.42
        } else if g.name == "rushdown" {
            0.13
        } else {
            0.09
        })
    {
        ai.cool("grasp", 120.0);
        ai.op_blocks = 0.0;
        it.btn = Some("C");
        it.x = 1.0;
        return it;
    }
    // ai.js:258-262 — keep-away: crowded inside the tip.
    if g.crowd != 0.0 && !urgent && dist < reach * g.crowd && op.free()
        && rng.next() < 0.08 * g.crowd
    {
        if rng.next() < 0.35 {
            it.dash = -1.0;
            it.x = -1.0;
            return it;
        }
        return pick(ai, it, -1.0, 8.0 + (rng.next() * 8.0).floor(), None);
    }
    // ai.js:263-271 — far.
    if dist > tip + 1.8 {
        if let Some(proj_sp) = proj_sp {
            if ai.ready("proj") && rng.next() < (0.05 + 0.02 * ai.d) * g.proj {
                ai.cool("proj", (70.0 + rng.next() * 80.0) / g.proj.sqrt());
                let strength = (rng.next() * 3.0).floor();
                AI::special(&mut it, proj_sp, strength);
                return it;
            }
        }
        let self_sp = ai.sp(me, &["buff", "heal", "song"]);
        if let Some(self_sp) = self_sp {
            if ai.ready("self")
                && (self_sp.mv_type != "heal" || me.hp < me.max_hp * 0.55)
                && rng.next() < 0.02
            {
                ai.cool("self", 600.0);
                AI::special(&mut it, self_sp, 1.0);
                return it;
            }
        }
        if rng.next() < (0.06 + 0.06 * agg) * g.dash {
            it.dash = 1.0;
            it.x = 1.0;
            return it;
        }
        if rng.next() < 0.02 * agg * g.jump {
            it.up = true;
            it.x = 1.0;
            return it;
        }
        if g.name == "keepaway" && proj_sp.is_some() && rng.next() < 0.5 {
            let x = if rng.next() < 0.5 { 0.0 } else { -1.0 };
            let n = 10.0 + (rng.next() * 12.0).floor();
            return pick(ai, it, x, n, None);
        }
        let x = if rng.next() < 0.85 { 1.0 } else { 0.0 };
        let n = 8.0 + (rng.next() * 14.0).floor();
        return pick(ai, it, x, n, None);
    }
    // ai.js:272-282 — just outside: the footsie dance.
    if dist > tip + 0.25 {
        let rush = ai.sp(me, &["rush", "leap"]);
        if let Some(rush) = rush {
            if ai.ready("rush") && dist < 3.6 && rng.next() < 0.02 + 0.03 * agg {
                ai.cool("rush", 120.0);
                let strength = (rng.next() * 3.0).floor();
                AI::special(&mut it, rush, strength);
                return it;
            }
        }
        if op.state == State::Walk && op.intent.x > 0.0 && rng.next() < 0.25 {
            it.btn = Some(if rng.next() < 0.5 { "B" } else { "D" });
            return it;
        }
        if ai.ready("jump") && rng.next() < 0.01 * agg * g.jump {
            ai.cool("jump", 240.0);
            it.up = true;
            it.x = 1.0;
            return it;
        }
        let r = rng.next();
        if g.name == "rushdown" && rng.next() < 0.12 {
            it.dash = 1.0;
            it.x = 1.0;
            return it;
        }
        let keep_mult = if g.name == "keepaway" {
            0.6
        } else if g.name == "rushdown" {
            1.3
        } else {
            1.0
        };
        if r < (0.45 + agg * 0.25) * keep_mult {
            let n = 5.0 + (rng.next() * 8.0).floor();
            return pick(ai, it, 1.0, n, None);
        }
        if r < 0.8 {
            let n = 6.0 + (rng.next() * 10.0).floor();
            return pick(ai, it, -1.0, n, None);
        }
        let n = 6.0 + (rng.next() * 10.0).floor();
        return pick(ai, it, 0.0, n, None);
    }
    // ai.js:283-295 — in range: poke, mix high / low, or back off and guard.
    if rng.next() < (0.12 + 0.18 * agg) * g.poke {
        if g.heavy > 1.0 && dist > tip * 0.75 && rng.next() < 0.12 * g.heavy {
            it.btn = Some("C");
            it.down = rng.next() < 0.25;
            return it;
        }
        let r = rng.next();
        if r < 0.26 {
            it.btn = Some("B");
            return it;
        }
        if r < 0.44 {
            it.btn = Some("B");
            it.down = true;
            return it;
        }
        if r < 0.56 {
            it.btn = Some("D");
            it.down = rng.next() < 0.4;
            return it;
        }
        if r < 0.68 {
            it.btn = Some("A");
            it.down = rng.next() < 0.3;
            return it;
        }
        if r < 0.8 && dist > tip * 0.7 {
            it.btn = Some("C");
            it.down = rng.next() < 0.3;
            return it;
        }
        let s = ai.sp(me, &["rush", "rising", "grab", "breath", "shout"]);
        if let Some(s) = s {
            if ai.ready("close") {
                ai.cool("close", 90.0);
                let strength = (rng.next() * 3.0).floor();
                AI::special(&mut it, s, strength);
                return it;
            }
        }
        it.btn = Some("B");
        return it;
    }
    // ai.js:296-297
    if rng.next() < 0.5 {
        let n = 6.0 + (rng.next() * 8.0).floor();
        return pick(ai, it, -1.0, n, None);
    }
    let gl = rng.next() < 0.4;
    ai.guard_low = gl;
    pick(ai, it, -1.0, 8.0, Some(gl))
}