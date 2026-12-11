//! The animation controller: rokugan-sim fighter state in, [`PoseFrame`] out.
//!
//! Design reference: js/anim/humanoid-playback.js (`combatPlayback`,
//! `clubLayer`, `playNeutral`, `playUpper`), with js/anim/local-motions.js
//! (`nativePose`, `motionAvailable`) and js/anim/four-kicks.js / leg-sweep.js /
//! evasion-pose.js for the move tables. Fight-phase standing neutral uses a
//! procedural equipped stance plus eligible upper-body-only motion. Other
//! states retain the authored full-body source, including the previous-source
//! fallback; nodachi hold-guard overlays upper bones over locomotion.
//! Deliberate deviations (ADR-012 upgrade-first), verified against JS:
//!
//! * Walk/dash use arena-space stepping with the fighter's equipped guard.
//!   Only Sachiko uses the sword locomotion takes, on upper rotations only.
//!   Blockstun reads the defender's guard latch over a grounded two-leg stance.
//! * **Hitstun default.** JS skips the reaction overlay when `visualHitRole`
//!   is unset (:970); here [`MatchContext::hit_role`] defaults to Standing so
//!   every hitstun maps to a clip.
//! * **Full-body scene fallback.** Non-fight presentations and the
//!   previous-source gap path retain the former stand-in `2hand-idle` where
//!   applicable. Fight-phase neutral does not use it for yari or bo.
//! * **Uniform foot grounding.** JS seats only inside specific layers; here
//!   every grounded source is seated with the record's own per-frame contact
//!   flags and `support` field, using the exact `nativePose` probe rules
//!   (local-motions.js:88-118).
//! * **Documented gaps** (no suitable clip exists in the 68-entry pack; each
//!   falls back to holding the previous source frozen — JS shows its
//!   procedural base pose): crouch, ordinary jump arcs, air attacks, unmapped
//!   attacks (e.g. katana `heavy` outside Sachiko), stunned and grasp states.
//!   Living knockdown/down/getup instead evaluate the bundled ImpactRecovery
//!   anchors and body support. `Backstep` mixes bank #468 into the procedural air pose. [`SelInfo`] exposes folder/source/time/gap for tests and
//!   renderer debug overlays.
//!
//! Root motion policy: combat clips bind with `travel: false` — horizontal
//! pelvis travel is consumed into [`MotionClip::hips_in_place`] (library.rs)
//! and the match owns placement ([`RootPlacement`] carries the sim position).
//! The one JS exception is kept: the unarmed intro (`role: unarmed-intro`)
//! samples with `travel: true` so its authored drift survives. Facing mirroring
//! and the 1.02 presentation yaw stay renderer-side (see [`crate::pose`]).
//!
//! Timing parity: every move-frame → clip-second mapping is ported from the JS
//! source lines noted at each branch (piecewise lerps between the manifest's
//! gameplay start/event/secondEvent/end, the kick and sweep source-second
//! tables, per-role hitstun peaks), so startup/active/recovery land on the sim
//! frames. Crossfades use the club layer's rate (+1/5 per tick, :918) unless a
//! source carries an authored envelope (attacks, reactions, evades, round
//! poses), which replaces it exactly like the JS `weight` does.

use crate::library::{MotionClip, MotionLibrary};
use crate::native::MotionError;
use crate::pose::{MODEL_YAW, PoseFrame, RigSnapshot, RootPlacement, blend_transform};
use glam::{Quat, Vec3};
use neutral::{LocalHeavy, LocalPosture, Motion};
use rokugan_scene::rig::{Rig, Transform};
use rokugan_sim::data;
use rokugan_sim::fighter::{Fighter, Move, State};
use rokugan_sim::model::FighterDef;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

mod neutral;

/// Crossfade length in sim ticks — the JS club layer's `clubBlend += .20`
/// (humanoid-playback.js:918). Sources with an authored envelope ignore it.
pub const FADE_TICKS: f32 = 5.0;

// --- content tables (verified against js/anim sources; see branch comments) --

/// Native kick routes: move name → folder + source seconds
/// `start, first, last, end` (four-kicks.js — pickup, first/last useful
/// contact and release, in source seconds, not game frames).
const KICK_ROUTES: [(&str, &str, f32, f32, f32, f32); 3] = [
    ("kick", "mma-kick", 0.30, 0.647, 0.70, 1.07),
    ("crKick", "downloads--kicking-2-97f5df12d5", 0.37, 0.67, 0.735, 0.86),
    ("heavyKick", "downloads--kicking-1a57d8c175", 0.64, 1.14, 1.20, 1.53),
];

/// Leg sweep folder (leg-sweep.js) and its private-route landmarks: pickup and
/// the t0/t1 contact window in source seconds.
const SWEEP_FOLDER: &str = "downloads--leg-sweep-1e185c8609";
const SWEEP_PICKUP: f64 = 0.62;
const SWEEP_T0: f64 = 0.956;
const SWEEP_T1: f64 = 1.14;

/// Evade clips (evasion-pose.js). The roll time is reversed for retreats and
/// trimmed to [0.05, 1.55] s; the dodge side follows `evadeDir`.
const DODGE_RIGHT: &str = "pro-longbow--standing-dodge-right";
const DODGE_LEFT: &str = "pro-longbow--standing-dodge-left";
const ROLL_FOLDER: &str = "downloads--running-dive-roll-b46b9a1f49";

/// Locomotion clips (`clubEntries`, humanoid-playback.js:662-671), for
/// Sachiko's equipped upper body. Retreat is `walk-2`.
const GAIT_ADVANCE: &str = "great-sword--great-sword-walk";
const GAIT_RETREAT: &str = "great-sword--great-sword-walk-2";
const GAIT_FAR: &str = "great-sword--great-sword-strafe";
const GAIT_NEAR: &str = "great-sword--great-sword-strafe-2";
const GAIT_DASH: &str = "great-sword--great-sword-run-2";
const GUARD_CLIP: &str = "great-sword--great-sword-blocking";

/// One-shot prone fallback for grounded Down/Knockdown outside the round poses
/// (body-supported; JS settles procedurally with ImpactRecovery — documented
/// gap approximation).
const DOWN_FOLDER: &str = "fall-flat";

/// The captured lead-fist full-extension second (humanoid-playback.js:967-969:
/// "reaches full extension at 0.433 s and retracts by 1.0 s").
const PUNCH_EXTEND_S: f64 = 0.433_333;

// --- gap notes ([`SelInfo::note`]) -------------------------------------------

pub const GAP_CROUCH: &str = "no crouch clip in the local pack; holding previous source (JS: procedural base pose)";
pub const GAP_AIR: &str = "no airborne clip in the local pack; holding previous source, root follows the sim arc (JS: bank airKick / procedural base)";
pub const GAP_ATTACK: &str = "attack move has no gameplay-tagged or routed clip; holding previous source (JS: procedural base pose)";
pub const GAP_STUNNED: &str = "no stunned clip in the local pack; holding previous source (JS: procedural base pose)";
pub const GAP_GRASP: &str = "no grasp clips in the local pack; holding previous source (JS: procedural base pose)";
pub const GAP_CONTENT: &str = "manifest entry unavailable for this fighter; holding previous source";
pub const GAP_DISARMED_INTRO: &str = "disarmed fighters skip the intro round pose (humanoid-playback.js:758); holding";

/// Every gap note this runtime can produce — tests assert notes come from here.
pub const GAP_NOTES: [&str; 7] = [GAP_CROUCH, GAP_AIR, GAP_ATTACK, GAP_STUNNED, GAP_GRASP, GAP_CONTENT, GAP_DISARMED_INTRO];

// --- math helpers (three.js MathUtils semantics) ------------------------------

/// `THREE.MathUtils.smoothstep(x, min, max)` — JS argument order.
pub fn smoothstep(x: f64, min: f64, max: f64) -> f64 {
    let t = ((x - min) / (max - min)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub use rokugan_sim::fighter::HitRole;

/// Manifest role and reaction peak seconds (humanoid-playback.js:970-976).
fn hit_reaction(role: HitRole) -> (&'static str, f64) {
    match role {
        HitRole::Standing => ("standing-reaction", 0.4),
        HitRole::Low => ("low-reaction", 0.8),
        HitRole::Side => ("side-reaction", 0.533),
    }
}

/// The match-side state the controller needs beyond the fighter itself — JS
/// reads these off `fighter.game` (humanoid-playback.js:751-760). KO winner/loser
/// indices are positions in `Match::f` (`side - 1`).
#[derive(Clone, Copy)]
pub struct MatchContext<'a> {
    /// `game.phase`: "intro" | "fight" | "ko".
    pub phase: &'a str,
    /// `game.pf` — the match frame clock; resets to 0 when a KO/timeout phase
    /// starts (game.js:491/505), so it doubles as the round-pose phase clock.
    pub pf: f64,
    /// `game.fightFrame` — intro fade-out anchor (JS pins 100 with the headless
    /// voice stub; the app passes the real value).
    pub fight_frame: f64,
    /// `game.koWinner` index into `Match::f`, if any.
    pub ko_winner: Option<usize>,
    /// `game.koLoser` index into `Match::f`, if any.
    pub ko_loser: Option<usize>,
    /// Presentation role for the current hitstun, recorded on the defender at
    /// contact (`visualHitRole` in JS). Defaults to [`HitRole::Standing`] for
    /// callers without a hit event.
    pub hit_role: HitRole,
}

impl Default for MatchContext<'_> {
    fn default() -> Self {
        MatchContext { phase: "fight", pf: 0.0, fight_frame: 100.0, ko_winner: None, ko_loser: None, hit_role: HitRole::Standing }
    }
}

/// What the last [`AnimationController::update`] selected — tests and renderer
/// debug overlays read this.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelInfo {
    /// Manifest folder of the playing source; `"-"` when at rest with no source.
    pub folder: String,
    /// Change-detection key: unique per authored selection (`"round:..."`,
    /// `"gait:..."`, `"mapped:..."`, ...); `""` for a bare rest pose.
    pub source: String,
    /// Clip or procedural source seconds sampled at this frame.
    pub clip_time: f32,
    /// True when no animation source covers the state (see [`SelInfo::note`]).
    pub gap: bool,
    /// Documented fallback reason for gaps; empty for authored sources.
    pub note: &'static str,
}

/// Which probe set seats the pose (nativePose support rules).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seat {
    /// Foot-weighted sole probes, gated on the record's contact flags.
    Feet,
    /// Whole-body probes (`support: "body"`), always seated.
    Body,
    /// `support: "ledge-fall"` — body probes only inside [5.5, 8] s, like
    /// nativePose (local-motions.js:107).
    LedgeFall,
}

/// One resolved source for this frame.
#[derive(Clone)]
struct Pick {
    /// Change-detection key (unique per authored selection).
    id: String,
    clip: Option<Arc<MotionClip>>,
    /// Clip seconds to sample (clamped inside the sampler).
    t: f32,
    /// Authored blend-weight envelope; used when `has_env`.
    env: f64,
    has_env: bool,
    /// Sample `Hips.position` raw instead of in-place (unarmed intro only).
    travel: bool,
    seat: Seat,
    /// Idle loop seam (slerp toward `seam_t` by `seam_w` over the clip's end)
    /// so the `% duration` wrap does not pop.
    seam_t: Option<f32>,
    seam_w: f64,
    /// Gameplay lead-in composite (tamotsu horsearcher draw; :988-994).
    lead: Option<(Arc<MotionClip>, f32, f64)>,
    /// True when no clip covers the state: reuse the last real pick (frozen).
    hold: bool,
    gap_note: &'static str,
}

impl Pick {
    fn gap(note: &'static str) -> Pick {
        Pick {
            id: String::new(),
            clip: None,
            t: 0.0,
            env: 1.0,
            has_env: false,
            travel: false,
            seat: Seat::Feet,
            seam_t: None,
            seam_w: 0.0,
            lead: None,
            hold: true,
            gap_note: note,
        }
    }
}

/// PF-keyed clocks (humanoid-playback.js gates every accumulating clock on a
/// new `game.pf`, so hitstop / repeated renders never double-advance).
#[derive(Default)]
struct Clocks {
    pf_seen: Option<f64>,
    neutral_folder: String,
    neutral_age: f64,
    gait_folder: String,
    gait_phase: f32,
    guard_ticks: f64,
}

type GuardSample = (Arc<MotionClip>, f32, f64);

// Standing neutral is a display pose, not the input to legacy fallback / attack
// blends. The old current pose is a pure function of this pick, the source
// entry snapshot (`from`) and weight. Defer evaluating it until a non-neutral
// source needs that snapshot, so we never sample the full donor on an idle tick.
struct DeferredNeutral {
    pick: Pick,
    guard: Option<GuardSample>,
    weight: f64,
    swap_before: bool,
}

/// Per-fighter animation state machine driving a bound rig.
pub struct AnimationController {
    fighter_id: String,
    def: &'static FighterDef,
    library: MotionLibrary,
    /// Shared (Rc) so the resolve pass (&mut self) and the sampling/grounding
    /// passes can coexist; snapshot internals are immutable.
    snap: Option<Rc<RigSnapshot>>,
    /// Canonical bone name -> rig index (built at bind).
    bone_ix: HashMap<String, usize>,
    // Blender state.
    src: String,
    from: Vec<Transform>,
    current: Vec<Transform>,
    buf_out: Vec<Transform>,
    ramp: f32,
    // Clocks + pick memory.
    clocks: Clocks,
    frozen: Option<Pick>,
    last_key: Option<(u64, u64, State, HitRole, u64, Option<neutral::SpecialTick>)>,
    cached: Option<PoseFrame>,
    sel: SelInfo,
    neutral: Option<neutral::NeutralPose>,
    deferred: Vec<DeferredNeutral>,
    // Scratch (reused across frames).
    a: Vec<Transform>,
    b: Vec<Transform>,
}

impl AnimationController {
    /// Create a controller for a roster fighter. The library owns the parsed
    /// manifest and the lazy LRU of records; one instance per controller keeps
    /// `update` free of shared-borrow puzzles (the manifest is ~60 KB).
    pub fn new(fighter_id: &str, library: MotionLibrary) -> Result<AnimationController, MotionError> {
        let def = data::ROSTER.iter().find(|d| d.id == fighter_id).ok_or_else(|| MotionError(format!("unknown fighter {fighter_id}")))?;
        Ok(AnimationController {
            fighter_id: fighter_id.to_owned(),
            def,
            library,
            snap: None,
            bone_ix: HashMap::new(),
            src: String::new(),
            from: Vec::new(),
            current: Vec::new(),
            buf_out: Vec::new(),
            ramp: 1.0,
            clocks: Clocks::default(),
            frozen: None,
            last_key: None,
            cached: None,
            sel: SelInfo::default(),
            neutral: None,
            deferred: Vec::new(),
            a: Vec::new(),
            b: Vec::new(),
        })
    }

    /// Bind to a loaded (and roster-scaled) rig. The snapshot copies rest
    /// locals, hierarchy maths and grounding probes; call `size_to_height`
    /// before binding so the leg-length ratio scale matches what the record was
    /// baked against (native-motion.js:9-10).
    pub fn bind(&mut self, rig: &Rig) -> Result<(), MotionError> {
        let snap = RigSnapshot::new(rig)?;
        for needed in ["Hips", "LeftLeg", "LeftFoot"] {
            if snap.bone_index(needed).is_none() {
                return Err(MotionError(format!("{}: rig lacks {needed}", self.fighter_id)));
            }
        }
        self.bone_ix.clear();
        for (name, i) in &snap.index {
            self.bone_ix.insert(name.clone(), *i);
        }
        let n = snap.bone_count;
        self.from = snap.rest.clone();
        self.current = snap.rest.clone();
        // Crossfade output buffer: same length as `current` (they are swapped
        // every frame, so both must be allocated here).
        self.buf_out = snap.rest.clone();
        self.a = vec![snap.rest[0]; n];
        self.b = vec![snap.rest[0]; n];
        self.neutral = Some(neutral::NeutralPose::new(&snap));
        self.deferred.clear();
        self.snap = Some(Rc::new(snap));
        self.src.clear();
        self.ramp = 1.0;
        Ok(())
    }

    /// Start an independent audition while retaining the bound rig and record LRU.
    pub fn reset_playback(&mut self) {
        if let Some(snap) = &self.snap {
            self.from.clone_from(&snap.rest);
            self.current.clone_from(&snap.rest);
            self.neutral = Some(neutral::NeutralPose::new(snap));
        }
        self.deferred.clear();
        self.src.clear();
        self.ramp = 1.;
        self.clocks = Clocks::default();
        self.last_key = None;
        self.cached = None;
        self.frozen = None;
        self.sel = SelInfo::default();
    }

    pub fn fighter_id(&self) -> &str {
        &self.fighter_id
    }

    pub fn library(&self) -> &MotionLibrary {
        &self.library
    }

    pub fn library_mut(&mut self) -> &mut MotionLibrary {
        &mut self.library
    }

    /// What the last update selected (tests / debug overlays).
    pub fn selection(&self) -> &SelInfo {
        &self.sel
    }

    /// The bind snapshot (test helpers: grounding verification).
    pub fn snapshot(&self) -> Option<&RigSnapshot> {
        self.snap.as_deref()
    }

    /// Sample one clip into `out` at clip time `t`: rest locals overwritten by
    /// the clip's tracks (canonical bone names), hips scaled by the rig-scale
    /// ratio and travel-consumed per [`MotionClip::hips_in_place`] unless
    /// `travel` keeps the raw channel (native-motion.js bind + sample).
    fn sample_clip(snap: &RigSnapshot, bone_ix: &HashMap<String, usize>, clip: &MotionClip, t: f32, travel: bool, out: &mut [Transform]) {
        out.copy_from_slice(&snap.rest);
        let scale = snap.clip_scale(clip.bind_leg_length as f64) as f32;
        let mut qbuf = [0.0f32; 4];
        let mut vbuf = [0.0f32; 3];
        for track in &clip.tracks {
            let Some((bone, prop)) = track.name.split_once('.') else { continue };
            let Some(&ix) = bone_ix.get(bone) else { continue };
            match prop {
                "quaternion" if matches!(track.kind, crate::track::TrackKind::Quaternion) => {
                    track.evaluate(t as f64, &mut qbuf);
                    out[ix].rotation = Quat::from_array(qbuf).normalize();
                }
                "position" if track.name == "Hips.position" => {
                    let src = if travel { Some(track) } else { clip.hips_in_place.as_ref() };
                    let src = src.unwrap_or(track);
                    src.evaluate(t as f64, &mut vbuf);
                    out[ix].translation = Vec3::from(vbuf) * scale;
                }
                _ => {} // The pack carries no bone-scale channels (library validates track types).
            }
        }
    }

    /// Load a folder for this fighter, or None when the manifest says the clip
    /// is unavailable / the record fails to parse (content gaps, not errors).
    fn load(&mut self, folder: &str) -> Option<Arc<MotionClip>> {
        self.library.clip(folder, &self.fighter_id).ok()
    }

    /// Resolve a story cue once at a cut. Use only per-actor records the manifest
    /// allows; an absent/corrupt gesture degrades to speech, then a neutral idle.
    /// None means listening (never animate both actors as speakers).
    pub fn scene_clip(&mut self, gesture: Option<&str>) -> Option<Arc<MotionClip>> {
        use crate::library::{actor_casting, Casting};
        let take = match gesture {
            Some("walk_in") => Some(GAIT_ADVANCE),
            Some("bow") => Some("quick-informal-bow"),
            Some("sheathe") => Some("sheathing-sword"),
            Some("point" | "command") => Some("pointing-forward"),
            Some("roar") => Some("downloads--standing-taunt-chest-thump-365d5fda37"),
            _ => None,
        };
        take.and_then(|id| self.load(id)).or_else(|| {
            gesture?;
            self.load(if actor_casting(&self.fighter_id) == Some(Casting::Female) {
                "downloads--humanf-talk01-c52ef25486"
            } else { "downloads--humanm-talk01-0d9add69c8" })
        }).or_else(|| self.load(self.neutral_take()))
    }

    /// Absolute scene ticks, no combat state/crossfade memory or root travel.
    pub fn scene_pose(&mut self, clip: &MotionClip, tick: u32, feet: Vec3, facing: f32) -> Option<PoseFrame> {
        let sec = tick as f32 / 60.0;
        let t = match clip.folder.as_str() {
            "quick-informal-bow" | "pointing-forward" | "sheathing-sword" | "downloads--standing-taunt-chest-thump-365d5fda37" => sec.min(clip.duration),
            _ => sec % clip.duration.max(1.0 / 60.0),
        };
        self.clip_pose_at(clip, t, feet, facing)
    }

    /// Sample absolute clip seconds, with the final key reachable (no loop wrap).
    /// Like scene_pose, sampling does not advance any fight or animation clocks.
    pub fn clip_pose_at(&mut self, clip: &MotionClip, t: f32, feet: Vec3, facing: f32) -> Option<PoseFrame> {
        let snap = self.snap.as_ref()?;
        let t = t.clamp(0.0, clip.duration);
        Self::sample_clip(snap, &self.bone_ix, clip, t, false, &mut self.a);
        let floor = snap.skinned_min_y(&self.a, &snap.foot_probes).unwrap_or(snap.floor);
        Some(PoseFrame { bones: self.a.clone(), skinning: snap.skin_from(&self.a),
            root: RootPlacement { position: feet - Vec3::Y * floor, facing, yaw: MODEL_YAW }, clip: clip.folder.clone() })
    }

    /// The neutral idle take for this fighter (humanoid-playback.js:674-682):
    /// tamotsu's canon exception, then the weapon table. JS has no entry for
    /// yari/bo/tetsubo; they get `2hand-idle` here (documented upgrade).
    fn neutral_take(&self) -> &'static str {
        if self.def.id == "tamotsu" {
            return "pro-sword-and-shield--sword-and-shield-idle";
        }
        match self.def.weapon {
            "fists" => "fighting-idle",
            "katana" => "great-sword--great-sword-idle",
            "nodachi" | "yari" | "bo" | "tetsubo" => "2hand-idle",
            "tanto" => "knife-idle",
            "kodachi" => "pro-sword-and-shield--sword-and-shield-idle-4",
            _ => "fighting-idle",
        }
    }

    /// `boxingGuard` (humanoid-playback.js:681-682): Boxing(1) is the guard
    /// loop take for akuro/yosai; the separate "boxing" take owns the straight
    /// punch role.
    fn boxing_guard(&self) -> Option<&'static str> {
        if self.def.weapon == "fists" && (self.def.id == "akuro" || self.def.id == "yosai") {
            Some("downloads--boxing-1-978fbe6d93")
        } else {
            None
        }
    }

    /// The idle/neutral folder for a live fighter (disarmed → fighting-idle,
    /// humanoid-playback.js:854-855).
    fn idle_folder(&self, f: &Fighter) -> &'static str {
        if f.disarmed {
            "fighting-idle"
        } else {
            self.boxing_guard().unwrap_or_else(|| self.neutral_take())
        }
    }

    /// `introRole` (humanoid-playback.js:620-621) as a manifest role name.
    fn intro_role(&self) -> Option<&'static str> {
        if self.def.weapon == "fists" {
            Some("unarmed-intro")
        } else if self.def.id == "gendo" {
            Some("elder-intro")
        } else if self.def.weapon == "tanto" {
            Some("knife-intro")
        } else if self.def.weapon == "nodachi" || self.def.weapon == "tetsubo" {
            Some("two-hand-intro")
        } else {
            None
        }
    }

    fn seat_of(entry_support: Option<&str>) -> Seat {
        match entry_support {
            Some("body") => Seat::Body,
            Some("ledge-fall") => Seat::LedgeFall,
            _ => Seat::Feet,
        }
    }

    /// Drive the animation from one sim frame. `f` is the fighter to pose;
    /// `ctx` carries match-side state (phase/pf/KO/hit role). Repeated calls
    /// with the same `(pf, sf)` return the cached frame — a repeated render or
    /// hitstop must not advance any clock (the JS guards its layers identically,
    /// humanoid-playback.js:264-270, :918).
    pub fn update(&mut self, f: &Fighter, ctx: &MatchContext) -> Result<PoseFrame, MotionError> {
        self.update_with_hit_height(f, ctx, ctx.hit_role == HitRole::Low)
    }

    /// Live playback has the opponent's actual move. For the legacy bank, a
    /// crouching move can select waist recoil independently of its upper role.
    pub fn update_with_hit_height(&mut self, f: &Fighter, ctx: &MatchContext, attacker_low: bool) -> Result<PoseFrame, MotionError> {
        let snap = match &self.snap {
            Some(s) => s.clone(),
            None => return Err(MotionError(format!("{}: not bound", self.fighter_id))),
        };
        // Idempotent re-render guard.
        let previous_key = self.last_key;
        let special = neutral::SpecialRoute::select(f);
        let key = (ctx.pf.to_bits(), f.sf.to_bits(), f.state, ctx.hit_role,
            if f.state == State::Hitstun { f.hp.to_bits() } else { u64::from(f.state == State::Blockstun && f.crouch_guard) },
            special.map(|route| route.receipt(f)));
        if self.last_key == Some(key) {
            if let Some(cached) = &self.cached {
                return Ok(cached.clone());
            }
        }
        self.last_key = Some(key);
        self.neutral.as_mut().unwrap().sample_yari(f, ctx.pf);
        let new_tick = self.clocks.pf_seen != Some(ctx.pf);
        self.clocks.pf_seen = Some(ctx.pf);

        // --- resolve the source ----------------------------------------------
        let mut pick = self.resolve(f, ctx, new_tick, special);
        let special = special.filter(|route| pick.id == route.source ||
            pick.clip.as_ref().is_some_and(|clip| Some(clip.folder.as_str()) == route.overlay));
        // Nodachi guard overlay params (clock ticks every frame like the JS
        // playUpper pass, :935-945); applied to the sampled target below.
        let guard_ov = self.guard_overlay(f, new_tick);
        if !matches!(f.state, State::Walk | State::Dash) { self.neutral.as_mut().unwrap().leave_gait(); }
        // A gap immediately following a reaction holds the composed frame, not the raw donor.
        if pick.hold && (self.src.starts_with("hitstun:") || self.src.starts_with("fight:")) && let Some(mut frame) = self.cached.clone() {
            let floor = if f.grounded() || self.src.starts_with("fight:") { snap.skinned_min_y(&self.current, &snap.foot_probes).unwrap_or(snap.floor) } else { 0. };
            frame.root.position = Vec3::new(f.x as f32, f.y as f32 - floor, f.z as f32);
            frame.root.facing = f.facing as f32;
            self.sel.gap = true;
            self.sel.note = pick.gap_note;
            self.cached = Some(frame.clone());
            return Ok(frame);
        }

        // HOLD: a gap state reuses the last real pick verbatim (frozen time and
        // envelope) so the fighter converges to the last authored pose; with no
        // prior source this degrades to the rest pose.
        if pick.hold {
            if let Some(prev) = self.frozen.clone() {
                pick.id = prev.id;
                pick.clip = prev.clip;
                pick.t = prev.t;
                pick.env = prev.env;
                pick.has_env = prev.has_env;
                pick.travel = prev.travel;
                pick.seat = prev.seat;
                pick.seam_t = prev.seam_t;
                pick.seam_w = prev.seam_w;
            }
        } else if pick.clip.is_some() && special.is_none() {
            // A masked record must never be retained as a full-body gap fallback.
            self.frozen = Some(pick.clone());
        }

        let motion = Motion::select(f).filter(|m| m.key() == pick.id);
        let local_heavy = LocalHeavy::select(f).filter(|m| m.key() == pick.id);
        let local_posture = LocalPosture::select(f).filter(|m| m.key() == pick.id);
        let guard_ov = guard_ov.filter(|(_, _, w)| *w > 0.0
            && matches!(f.state, State::Idle | State::Walk | State::Blockstun)
            && (motion.is_some() || pick.clip.is_some())
            && pick.gap_note.is_empty()
            && !pick.id.starts_with("round:"));
        let equipped_idle = ctx.phase == "fight" && f.state == State::Idle && f.grounded() && !f.hidden;
        if !equipped_idle {
            self.neutral.as_mut().unwrap().leave();
            // Materialize legacy history only after neutral stops displaying.
            let mut history = std::mem::take(&mut self.deferred);
            for previous in history.drain(..) {
                if previous.swap_before {
                    std::mem::swap(&mut self.from, &mut self.current);
                }
                self.sample_target(&snap, &previous.pick, previous.guard.as_ref());
                self.blend_target(previous.weight);
            }
            self.deferred = history;
        }
        let changed = pick.id != self.src;
        if changed {
            if self.deferred.is_empty() {
                std::mem::swap(&mut self.from, &mut self.current);
            }
            self.ramp = 0.0;
            self.src = pick.id.clone();
        }
        if new_tick {
            self.neutral.as_mut().unwrap().tick();
            // JS: clubBlend advances +0.20 per new pf (:918), including the
            // capture frame itself (clubState reset at :917 happens first).
            self.ramp = (self.ramp + 1.0 / FADE_TICKS).min(1.0);
        }
        let w = if pick.has_env { pick.env.clamp(0.0, 1.0) } else { smoothstep(f64::from(self.ramp), 0.0, 1.0) };
        if equipped_idle {
            self.neutral.as_mut().unwrap().remember_calm(f);
            let frame = self.equipped_idle(f, &snap, new_tick, guard_ov.as_ref());
            let swap_before = if changed { !self.deferred.is_empty() }
                else { self.deferred.pop().is_some_and(|old| old.swap_before) };
            self.deferred.push(DeferredNeutral { pick, guard: guard_ov, weight: w, swap_before });
            self.cached = Some(frame.clone());
            return Ok(frame);
        }
        let reaction = f.state == State::Hitstun && f.grounded() && pick.id.starts_with("hitstun:");
        let mut hit_offset = Vec3::ZERO;
        let mut support = None;
        let mut composite = None;
        if pick.id == "impact-recovery" {
            let entering = changed || (f.state == State::Knockdown && previous_key.is_none_or(|k| k.2 != State::Knockdown || f.sf < f64::from_bits(k.1)));
            let (offset, phase) = self.neutral.as_mut().unwrap().recovery(f, entering, self.cached.as_ref(), &snap, &self.bone_ix, &mut self.current);
            hit_offset = offset;
            support = Some(snap.skinned_min_y(&self.current, snap.impact_probes()).unwrap_or(snap.floor));
            composite = Some(phase);
            self.frozen = None;
        } else if reaction {
            let entering = previous_key.is_none_or(|k| k.2 != State::Hitstun || f.sf < f64::from_bits(k.1) || k.4 != f.hp.to_bits() || k.3 != ctx.hit_role);
            let neutral = self.neutral.as_mut().unwrap();
            let px = neutral.hit_base(f, ctx.hit_role, entering, &snap, &self.bone_ix, &mut self.current);
            hit_offset = neutral.legacy_hit(f, attacker_low, entering, self.cached.as_ref(), px, &snap, &self.bone_ix, &mut self.current);
            support = Some(snap.skinned_min_y(&self.current, snap.impact_probes()).unwrap_or(snap.floor));
            if let Some(clip) = pick.clip.as_ref().filter(|_| pick.env > 0.) {
                neutral.hit_overlay(f, &snap, &self.bone_ix, clip, pick.t, pick.env, &mut self.current);
            }
            // The previous-source gap must never re-sample a full-body hit take.
            self.frozen = None;
        } else if let Some(mode) = motion {
            let n = self.neutral.as_mut().unwrap();
            n.movement(mode, f, &snap, &self.bone_ix, self.cached.as_ref(), &mut self.current);
            if let Some(clip) = &pick.clip {
                neutral::club_arms(clip, pick.t, f64::from(self.ramp), &self.bone_ix, &mut self.current);
            }
            if let Some((clip, t, weight)) = &guard_ov {
                neutral::guard(clip, *t, *weight, &self.bone_ix, &mut self.current);
            }
            if f.grounded() && !f.crouching() && matches!(f.state, State::Walk | State::Blockstun) {
                n.correct_standing_back(f, &snap, &self.bone_ix, &mut self.current);
            }
            support = snap.skinned_min_y(&self.current, &snap.foot_probes);
            composite = Some(mode.key());
            self.frozen = None;
        } else if let Some(mode) = local_heavy {
            self.neutral.as_ref().unwrap().local_heavy(mode, f, &snap, &self.bone_ix, &mut self.current);
            // JS ordinary attack entry: smooth(1/2) on the first tick, fully
            // on the move on the second. Do not blend the held-idle air gap
            // into jHeavy: its own velocity-driven air home is the entry.
            if mode == LocalHeavy::Crouch && f.mf == 0. && let Some(previous) = &self.cached {
                for (to, from) in self.current.iter_mut().zip(&previous.bones) {
                    *to = blend_transform(from, to, 0.5);
                }
            }
            // Only a grounded pose is seated; the sim owns the jump arc.
            if f.grounded() {
                support = snap.skinned_min_y(&self.current, &snap.foot_probes);
            }
            composite = Some(mode.key());
        } else if let Some(mode) = local_posture {
            self.neutral.as_mut().unwrap().local_posture(mode, f, changed, self.cached.as_ref(), &snap, &self.bone_ix, &mut self.current);
            if f.grounded() {
                support = snap.skinned_min_y(&self.current, &snap.foot_probes);
            }
            composite = Some(mode.key());
        } else if let Some(route) = special {
            let n = self.neutral.as_mut().unwrap();
            n.local_special(route, f, self.cached.as_ref(), &snap, &self.bone_ix, &mut self.current);
            if f.grounded() {
                support = snap.skinned_min_y(&self.current, &snap.foot_probes);
            }
            if let Some(clip) = &pick.clip {
                n.special_overlay(route, clip, pick.t, pick.env, pick.lead.as_ref(), &snap, &self.bone_ix, &mut self.current);
            } else {
                composite = Some(route.source);
            }
        } else if let Some((heavy, clip)) = neutral::standing_heavy(f).zip(pick.clip.as_deref()).filter(|_| !pick.hold) {
            let idle = (f.mf >= heavy.total - 10.).then(|| self.load("2hand-idle")).flatten();
            let previous = self.cached.as_ref();
            let entering = changed || previous_key.is_none_or(|k| k.2 != State::Attack || f.sf < f64::from_bits(k.1));
            self.neutral.as_mut().unwrap().heavy_upper(f, heavy, &snap, &self.bone_ix,
                (clip, pick.t, w), idle.as_deref(), previous, entering, &mut self.current);
            support = snap.skinned_min_y(&self.current, &snap.foot_probes);
        } else {
            self.sample_target(&snap, &pick, guard_ov.as_ref());
            self.blend_target(w);
        }
        let sampled = pick.clip.as_ref();

        // --- grounding (nativePose rules; local-motions.js:100-118) ---------------
        let fy = f.y as f32;
        let root_y = if let Some(floor) = support {
            fy - floor
        } else if !f.grounded() {
            // Flight uses only the sim arc. The new air keys are model-local,
            // so carry the same fixed bind-floor offset as animateBase, even
            // for hip-origin rigs; do not seat the moving feet in flight.
            if local_posture.is_some() || special.is_some() { fy - snap.floor } else { fy }
        } else {
            match &sampled {
                Some(clip) => {
                    let on_body = match pick.seat {
                        Seat::Body => true,
                        Seat::LedgeFall => (5.5..=8.0).contains(&(f64::from(pick.t))),
                        Seat::Feet => false,
                    };
                    let probes: &[usize] = if on_body { &snap.body_probes } else { &snap.foot_probes };
                    // nativePose: body-supported clips always seat; otherwise
                    // only when the record's own flags say a foot is planted.
                    let seated = on_body || clip.foot_contact(pick.t);
                    if seated {
                        snap.skinned_min_y(&self.current, probes).map(|low| fy - low).unwrap_or(fy)
                    } else {
                        fy - snap.floor
                    }
                }
                None => fy - snap.floor,
            }
        };

        // --- finalize ----------------------------------------------------------------
        let mut displayed = self.current.clone();
        if f.def.id == "sachiko" && f.state == State::Attack {
            self.neutral.as_mut().unwrap().club_finish(f, &snap, &self.bone_ix, &mut displayed);
        }
        let skinning = snap.skin_from(&displayed);
        let folder = pick.clip.as_ref().map(|c| c.folder.clone()).unwrap_or_else(|| "-".to_owned());
        self.sel = SelInfo {
            folder: folder.clone(),
            source: composite.unwrap_or(&pick.id).to_owned(),
            clip_time: if sampled.is_some() || local_heavy.is_some() || local_posture.is_some() || special.is_some() { pick.t } else { 0.0 },
            gap: pick.gap_note != "",
            note: pick.gap_note,
        };
        let frame = PoseFrame {
            bones: displayed,
            skinning,
            root: RootPlacement { position: Vec3::new(f.x as f32, root_y, f.z as f32) + hit_offset, facing: f.facing as f32, yaw: MODEL_YAW },
            clip: composite.map_or(folder, str::to_owned),
        };
        self.cached = Some(frame.clone());
        Ok(frame)
    }

    /// Match-only equipment pass after *both* actors have a current pose. The
    /// caller converts the chosen same-frame world target to this body's model
    /// space (including ground seating). Keep contact and finish out of history.
    pub fn apply_sachiko_heavy_contact(&mut self, f: &Fighter, frame: &mut PoseFrame, target: Vec3) {
        let Some(m) = neutral::standing_heavy(f) else { return };
        let Some((snap, n)) = self.snap.as_ref().zip(self.neutral.as_mut()) else { return };
        let impact = m.startup + 1.;
        let w = smoothstep(f.mf, 0.15 * impact, impact)
            * (1. - smoothstep(f.mf, impact + m.active - 1., m.total - 1.));
        if w <= 0. || self.sel.gap { return; }
        // Start before the late finish: during the overlap the two layers
        // compose in JS order, and the independent mf42 lift still wins.
        frame.bones.clone_from(&self.current);
        n.align_club(snap, &self.bone_ix, &mut frame.bones, target, w as f32);
        n.club_finish(f, snap, &self.bone_ix, &mut frame.bones);
        frame.skinning = snap.skin_from(&frame.bones);
    }

    /// Finger curl belongs to the mounted equipment, not animation history.
    pub fn apply_sachiko_club_grip(&mut self, frame: &mut PoseFrame) {
        if let Some((snap, n)) = self.snap.as_ref().zip(self.neutral.as_mut()) {
            n.curl_club_hands(snap, &self.bone_ix, &mut frame.bones);
            frame.skinning = snap.skin_from(&frame.bones);
        }
    }

    /// Display-only armed idle, using the original right-wrist mount and the
    /// staff's finite support mark. Do not capture it in the donor cache.
    pub fn apply_haruki_idle_staff(&mut self, frame: &mut PoseFrame, bind_scale: f32) {
        if let Some((snap, n)) = self.snap.as_ref().zip(self.neutral.as_mut())
            && n.haruki_idle_staff(snap, &self.bone_ix, &mut frame.bones, bind_scale)
        {
            frame.skinning = snap.skin_from(&frame.bones);
        }
    }

    fn equipped_idle(&mut self, f: &Fighter, snap: &RigSnapshot, new_tick: bool, guard: Option<&GuardSample>) -> PoseFrame {
        let donor = self.boxing_guard().filter(|_| !f.disarmed).and_then(|folder| self.load(folder).map(|clip| (folder, clip)))
            .or_else(|| neutral::donor_folder(f).and_then(|folder| self.load(folder).map(|clip| (folder, clip))));
        let neutral = self.neutral.as_mut().unwrap();
        neutral.base(f, snap, &self.bone_ix, &mut self.a);
        let t = neutral.overlay(f, donor.as_ref().map(|(folder, clip)| (*folder, &**clip)), self.cached.as_ref(), new_tick, snap, &self.bone_ix, &mut self.a);
        if let Some((clip, time, weight)) = guard {
            neutral::guard(clip, *time, *weight, &self.bone_ix, &mut self.a);
        }
        neutral.correct_stowed_arm(f, snap, &self.bone_ix, &mut self.a);
        neutral.correct_standing_back(f, snap, &self.bone_ix, &mut self.a);
        // The base always owns both feet. Donor foot-contact flags therefore
        // have no bearing on ground seating, including at a donor loop seam.
        let floor = snap.skinned_min_y(&self.a, &snap.foot_probes).unwrap_or(snap.floor);
        let folder = donor.as_ref().map_or("-", |(folder, _)| *folder);
        self.sel = SelInfo {
            folder: folder.into(),
            source: if donor.is_some() { format!("neutral:{folder}") } else { neutral::base_key(f).into() },
            clip_time: t,
            gap: false,
            note: "",
        };
        PoseFrame {
            bones: self.a.clone(),
            skinning: snap.skin_from(&self.a),
            root: RootPlacement { position: Vec3::new(f.x as f32, f.y as f32 - floor, f.z as f32), facing: f.facing as f32, yaw: MODEL_YAW },
            clip: folder.into(),
        }
    }

    /// The existing full-body target, used by non-neutral playback only.
    fn sample_target(&mut self, snap: &RigSnapshot, pick: &Pick, guard: Option<&GuardSample>) {
        if let Some(clip) = &pick.clip {
            Self::sample_clip(snap, &self.bone_ix, clip, pick.t, pick.travel, &mut self.a);
            if let Some(st) = pick.seam_t.filter(|_| pick.seam_w > 0.0) {
                Self::sample_clip(snap, &self.bone_ix, clip, st, pick.travel, &mut self.b);
                for (a, b) in self.a.iter_mut().zip(&self.b) {
                    *a = blend_transform(a, b, pick.seam_w);
                }
            }
            if let Some((lead_clip, lead_t, lead_w)) = pick.lead.as_ref().filter(|(_, _, w)| *w > 0.0) {
                Self::sample_clip(snap, &self.bone_ix, lead_clip, *lead_t, false, &mut self.b);
                for (a, b) in self.a.iter_mut().zip(&self.b) {
                    *a = blend_transform(a, b, *lead_w);
                }
            }
        } else {
            self.a.copy_from_slice(&snap.rest);
        }
        if let Some((clip, time, weight)) = guard {
            Self::sample_clip(snap, &self.bone_ix, clip, *time, false, &mut self.b);
            for i in 0..snap.bone_count {
                // The legacy nodachi guard previously omitted the right arm. Its
                // separate guard lane owns that silhouette; only hit overlays use
                // the full bilateral mask in this change. `index` is in rig order.
                if snap.upper_mask[i] && !snap.index[i].0.starts_with("Right") {
                    self.a[i] = blend_transform(&self.a[i], &self.b[i], *weight);
                }
            }
        }
    }

    fn blend_target(&mut self, weight: f64) {
        for i in 0..self.current.len() {
            self.buf_out[i] = blend_transform(&self.from[i], &self.a[i], weight);
        }
        std::mem::swap(&mut self.current, &mut self.buf_out);
    }

    /// The state → source resolution ladder. Order provenance:
    /// `combatPlayback` (round poses → grounded kicks/sweep → evades), then
    /// mapped moves/punch/hitstun/guard overlays (`playUpper`), then
    /// locomotion + idle (`clubLayer`/`playNeutral`).
    fn resolve(&mut self, f: &Fighter, ctx: &MatchContext, new_tick: bool, special: Option<neutral::SpecialRoute>) -> Pick {
        let idx = (f.side.max(1) - 1) as usize;

        // Disarmed fighters skip the intro round pose (humanoid-playback.js:758
        // reads `!fighter.disarmed`); hold the previous source instead.
        if ctx.phase == "intro" && f.state == State::Intro && f.disarmed {
            return Pick::gap(GAP_DISARMED_INTRO);
        }

        // --- round poses (humanoid-playback.js:752-773) -------------------------
        let loss = ctx.phase == "ko" && ctx.ko_loser == Some(idx) && f.hp > 0.0 && f.state == State::Idle;
        let intro = ctx.phase == "intro" && f.state == State::Intro;
        let win = ctx.phase == "ko" && ctx.ko_winner == Some(idx) && f.state == State::Win;
        let ground_ko = ctx.phase == "ko" && ctx.ko_loser == Some(idx) && f.hp <= 0.0 && f.visual_ground_ko;
        let role: Option<&'static str> = if ground_ko {
            Some("ground-ko")
        } else if loss {
            Some("timeout-loss")
        } else if win {
            Some("victory-taunt")
        } else if intro && !f.disarmed {
            self.intro_role()
        } else {
            None
        };
        // Round-pose folder. katana/kodachi/yari/bo have no JS introRole
        // (humanoid-playback.js:620-621 — the JS shows its procedural base on
        // the card); our documented fallback is the weapon neutral take so they
        // still present a stance during the intro.
        let folder: Option<String> = match role {
            Some(role_name) => self.library.manifest().by_role(role_name).map(|e| e.folder.clone()),
            None if intro && !f.disarmed => Some(self.idle_folder(f).to_owned()),
            None => None,
        };
        if let Some(folder) = folder {
            // Gate: JS `(groundKO || fighter.grounded)`; the disarmed-intro
            // skip is already folded into `role`.
            if ground_ko || f.grounded() {
                if let Some(clip) = self.load(&folder) {
                    // pf is phase-local (resets to 0 at ko start — game.js:491/505).
                    let frame = ctx.pf;
                    let sample_t = if ground_ko {
                        if frame < 24.0 {
                            1.13 * frame / 24.0
                        } else {
                            1.13 + (frame - 24.0) / 60.0
                        }
                    } else {
                        frame / 60.0
                    };
                    let dur = clip.duration as f64;
                    let t = if intro { (sample_t % dur.max(1e-6)) as f32 } else { (sample_t.min(dur)) as f32 };
                    let mut env = smoothstep(frame, 0.0, 10.0);
                    if intro {
                        // Fade the pose out over the last 12 ticks before the fight.
                        env *= smoothstep(ctx.fight_frame - frame, 0.0, 12.0);
                    }
                    let support = self.library.manifest().entry(&folder).and_then(|e| e.support.as_deref());
                    return Pick {
                        id: format!("round:{}", role.unwrap_or("intro-idle")),
                        clip: Some(clip),
                        t,
                        env,
                        has_env: true,
                        // Only the unarmed intro keeps its authored root drift.
                        travel: matches!(role, Some("unarmed-intro")),
                        seat: Self::seat_of(support),
                        seam_t: None,
                        seam_w: 0.0,
                        lead: None,
                        hold: false,
                        gap_note: "",
                    };
                }
            }
        }

        // --- grounded dodge / roll (evasion-pose.js:224-238) -----------------------
        if f.grounded() && (f.state == State::Dodge || f.state == State::Roll) {
            let is_roll = f.state == State::Roll;
            if let Some(evade_def) = data::evade(if is_roll { "roll" } else { "dodge" }) {
                let right = f.evade_dir >= 0.0;
                let slug = if is_roll { ROLL_FOLDER } else if right { DODGE_RIGHT } else { DODGE_LEFT };
                let last = (evade_def.frames - 1.0).max(1.0);
                let phase = if is_roll {
                    0.94 * smoothstep(f.sf, 0.0, evade_def.travel_frames + 2.0) + 0.06 * smoothstep(f.sf, evade_def.travel_frames, last)
                } else {
                    (f.sf / last).clamp(0.0, 1.0)
                };
                if let Some(clip) = self.load(slug) {
                    let t = if is_roll {
                        lerp(0.05, 1.55, if right { phase } else { 1.0 - phase }) as f32
                    } else {
                        (clip.duration as f64 * phase) as f32
                    };
                    let env = smoothstep(f.sf, 0.0, 3.0) * smoothstep(last - f.sf, 0.0, 4.0);
                    return self.mk_pick(format!("evade:{slug}"), clip, t, Some(env), false);
                }
            }
        }

        // These two tagged normals are authored key poses, not idle holds or
        // mapped pack clips. Resolve before either the grounded or air gap.
        if let Some(mode) = LocalHeavy::select(f) {
            return Pick { id: mode.key().into(), t: (f.mf / 60.) as f32, hold: false, ..Pick::gap("") };
        }

        // Only the two base states and the five tagged normals use this layer.
        // In particular, do not claim airborne reactions or unknown air moves.
        if let Some(mode) = LocalPosture::select(f) {
            return Pick { id: mode.key().into(), t: (mode.clock(f) / 60.) as f32, hold: false, ..Pick::gap("") };
        }

        // Named stock specials share the move-clock base, in air as well as
        // on the ground. Only the six audited donors use the mapped branch.
        if let Some(route) = special {
            if f.grounded() && route.overlay.is_some()
                && let Some(pick) = self.resolve_mapped(f, f.move_.as_ref().unwrap())
                && pick.clip.as_ref().is_some_and(|clip| Some(clip.folder.as_str()) == route.overlay)
            {
                return pick;
            }
            return Pick { id: route.source.into(), t: (f.mf / 60.) as f32, hold: false, ..Pick::gap("") };
        }

        // --- grounded attacks (four-kicks / leg-sweep / gameplay / punch) ----------
        if f.state == State::Attack && f.grounded() {
            if let Some(m) = f.move_.as_ref() {
                if let Some(pick) = self.resolve_kick(f, m) {
                    return pick;
                }
                if m.name == "sweep" {
                    if let Some(pick) = self.resolve_sweep(f, m) {
                        return pick;
                    }
                }
                if !f.disarmed {
                    if let Some(pick) = self.resolve_mapped(f, m) {
                        return pick;
                    }
                }
                if (f.disarmed || self.def.weapon == "fists") && m.name == "light" {
                    if let Some(pick) = self.resolve_punch_light(f, m) {
                        return pick;
                    }
                }
                // Unmapped attack (or a special with no gameplay row): JS shows
                // the procedural base; we hold the previous source.
                return Pick::gap(GAP_ATTACK);
            }
        }

        // --- hitstun (humanoid-playback.js:970-976) ----------------------------------
        if f.state == State::Hitstun && f.grounded() {
            let (role, peak) = hit_reaction(ctx.hit_role);
            let folder = self.library.manifest().by_role(role).map(|e| e.folder.clone());
            if let Some(folder) = folder {
                if let Some(clip) = self.load(&folder) {
                    let phase = f.sf / (f.stun + f.sf).max(1.0);
                    let t = if phase < 0.45 {
                        lerp(0.0, peak, phase / 0.45)
                    } else {
                        lerp(peak, peak + 0.5, (phase - 0.45) / 0.55)
                    } as f32;
                    let env = smoothstep(f.sf, 0.0, 2.0) * smoothstep(f.stun, 0.0, 4.0);
                    return self.mk_pick(format!("hitstun:{role}"), clip, t, Some(env), false);
                }
            }
            return Pick { id: format!("hitstun:{role}"), hold: false, gap_note: "", ..Pick::gap(GAP_CONTENT) };
        }

        if let Some(mode) = Motion::select(f) {
            let mut pick = Pick { id: mode.key().into(), hold: false, ..Pick::gap("") };
            if f.def.id == "sachiko" && !f.disarmed && mode != Motion::Hop {
                if matches!(mode, Motion::High | Motion::Low) {
                    if let Some(clip) = self.load(GUARD_CLIP) {
                        pick.t = ((f.sf as f32 + 1.) / 30.).min(clip.duration);
                        pick.clip = Some(clip);
                    }
                } else {
                    let folder = match mode { Motion::Near => GAIT_NEAR, Motion::Far => GAIT_FAR,
                        Motion::Retreat => GAIT_RETREAT, Motion::Dash => GAIT_DASH, _ => GAIT_ADVANCE };
                    if self.src != mode.key() { self.clocks.gait_folder.clear(); }
                    let upper = self.resolve_gait(folder, f, new_tick);
                    pick.clip = upper.clip;
                    pick.t = upper.t;
                }
            }
            return pick;
        }
        match f.state {
            // Getup never advances the neutral clock.
            State::Idle if f.grounded() && !f.hidden && ctx.phase != "intro" => {
                let folder = self.idle_folder(f);
                if let Some(clip) = self.load(folder) {
                    if new_tick {
                        if self.clocks.neutral_folder != folder {
                            self.clocks.neutral_folder = folder.to_owned();
                            self.clocks.neutral_age = 0.0;
                        }
                        self.clocks.neutral_age += 1.0;
                    }
                    let age = self.clocks.neutral_age;
                    let dur = clip.duration as f64;
                    let time = (age / 60.0) % dur.max(1e-6);
                    // Seam blend into the loop start over the last min(.18, dur/4) s
                    // so the `% duration` wrap does not pop.
                    let seam_w = smoothstep(time, dur - dur.min(0.18).min(dur / 4.0), dur);
                    let env = smoothstep(age, 0.0, 10.0);
                    return Pick {
                        id: format!("neutral:{folder}"),
                        clip: Some(clip),
                        t: time as f32,
                        env,
                        has_env: true,
                        travel: false,
                        seat: Seat::Feet,
                        seam_t: Some(0.0),
                        seam_w,
                        lead: None,
                        hold: false,
                        gap_note: "",
                    };
                }
                Pick::gap(GAP_CONTENT)
            }
            // Mid-fight taunt: the win-pose clip scaled over the sim's
            // TAUNT_TICKS window (JS shows its procedural base here).
            State::Taunt => {
                let folder = self.library.manifest().by_role("victory-taunt").map(|e| e.folder.clone());
                match folder.and_then(|folder| self.load(&folder)) {
                    Some(clip) => {
                        let t = ((f.sf / data::TAUNT_TICKS).min(1.0) * clip.duration as f64) as f32;
                        self.mk_pick("taunt-state".to_owned(), clip, t, None, false)
                    }
                    None => Pick::gap(GAP_CONTENT),
                }
            }
            // Round takes have priority above. Leave lethal fallback choreography alone.
            State::Knockdown | State::Down | State::Getup if f.hp > 0. => Pick {
                id: "impact-recovery".into(), hold: false, ..Pick::gap("")
            },
            State::Knockdown | State::Down | State::Ko if f.grounded() => {
                if let Some(clip) = self.load(DOWN_FOLDER) {
                    let t = ((f.sf / 60.0).min(1.0) * clip.duration as f64) as f32;
                    return self.mk_pick("down".to_owned(), clip, t, None, false);
                }
                Pick::gap(GAP_CONTENT)
            }
            State::Crouch => Pick::gap(GAP_CROUCH),
            State::Stunned => Pick::gap(GAP_STUNNED),
            State::GraspHold | State::Grasped => Pick::gap(GAP_GRASP),
            // Jump arcs, air attacks, airborne hitstun/knockdown, ... — hold.
            _ => Pick::gap(GAP_AIR),
        }
    }

    fn mk_pick(&mut self, id: String, clip: Arc<MotionClip>, t: f32, env: Option<f64>, travel: bool) -> Pick {
        let (env, has_env) = match env {
            Some(e) => (e, true),
            None => (1.0, false),
        };
        // Manifest support upgrades the seating policy for foot-seated picks.
        let seat = Self::seat_of(self.library.manifest().entry(&clip.folder).and_then(|e| e.support.as_deref()));
        Pick { id, clip: Some(clip), t, env, has_env, travel, seat, seam_t: None, seam_w: 0.0, lead: None, hold: false, gap_note: "" }
    }

    /// Distance-locked locomotion phase (clubLayer humanoid-playback.js:919-925):
    /// one stride cycle per `travel_distance · scale` metres of real travel, so
    /// feet stay locked to ground truth at any walk speed. A folder change
    /// resets the phase (the JS clubState switch does).
    fn resolve_gait(&mut self, folder: &str, f: &Fighter, new_tick: bool) -> Pick {
        if let Some(clip) = self.load(folder) {
            if self.clocks.gait_folder != folder {
                self.clocks.gait_folder = folder.to_owned();
                self.clocks.gait_phase = 0.0;
            }
            if new_tick {
                let scale = match &self.snap {
                    Some(s) => s.clip_scale(clip.bind_leg_length as f64),
                    None => 1.0,
                };
                let stride = (clip.travel_distance() as f64 * scale).max(0.1);
                let speed = (f.vx * f.vx + f.vz * f.vz).sqrt();
                let dur = clip.duration as f64;
                self.clocks.gait_phase = ((f64::from(self.clocks.gait_phase) + speed * dur / stride) % dur.max(1e-6)) as f32;
            }
            self.mk_pick(format!("gait:{folder}"), clip, self.clocks.gait_phase, None, false)
        } else {
            Pick::gap(GAP_CONTENT)
        }
    }

    /// Nodachi hold-guard overlay params (humanoid-playback.js:940-945 clock,
    /// :978-982 role/time/weight). The JS composites the guard clip over the
    /// locomotion take as an UPPER-BODY-ONLY slerp — the legs keep walking
    /// underneath (mask `^(Spine|Neck|Head|(Left|Right)(Shoulder|Arm|ForeArm|Hand))`,
    /// :843/:986-995). Ticks +1/pf while a grounded nodachi holds back
    /// (`intent.x < 0`) in idle/walk — blockstun accumulates too (:941) — and
    /// decays -2 otherwise. Returns None until weight has accumulated;
    /// [`Self::update`] applies it to the sampled target, never to gaps or
    /// round poses.
    fn guard_overlay(&mut self, f: &Fighter, new_tick: bool) -> Option<(Arc<MotionClip>, f32, f64)> {
        let guarding = self.def.weapon == "nodachi" && !f.disarmed && f.intent.x < 0.0 && !f.intent.down
            && matches!(f.state, State::Idle | State::Walk | State::Blockstun);
        if f.grounded() && new_tick {
            self.clocks.guard_ticks = (self.clocks.guard_ticks + if guarding { 1.0 } else { -2.0 }).clamp(0.0, 12.0);
        }
        let gt = self.clocks.guard_ticks;
        if gt <= 0.0 || !f.grounded() {
            return None;
        }
        let clip = self.load(GUARD_CLIP)?;
        Some((clip, (0.50 * gt / 12.0) as f32, smoothstep(gt, 0.0, 4.0)))
    }

    /// Kick routes with the four-kicks.js frame→source-second mapping. JS drives
    /// only the kicking chain through IK; we play the full authored record (its
    /// upper body already carries the counter-motion), same timing tables.
    fn resolve_kick(&mut self, f: &Fighter, m: &Move) -> Option<Pick> {
        let route = KICK_ROUTES.iter().find(|r| r.0 == m.name)?;
        let clip = self.load(route.1)?;
        let first = m.startup + 1.0;
        let last = m.startup + m.active;
        let frame = f.mf;
        let startup_frac = (frame / first).clamp(0.0, 1.0);
        let recovery = ((frame - last) / m.recovery.max(1.0)).clamp(0.0, 1.0);
        let t = if frame < first {
            lerp(route.2 as f64, route.3 as f64, startup_frac)
        } else if frame <= last {
            lerp(route.3 as f64, route.4 as f64, (frame - first) / (last - first).max(1.0))
        } else {
            lerp(route.4 as f64, route.5 as f64, recovery)
        } as f32;
        // The JS `load` curve doubles as our blend envelope.
        let env = smoothstep(startup_frac, 0.0, 0.86) * (1.0 - smoothstep(recovery, 0.18, 0.96));
        Some(self.mk_pick(format!("kick:{}", route.1), clip, t, Some(env), false))
    }

    /// Leg sweep with the leg-sweep.js private-route mapping (source seconds).
    fn resolve_sweep(&mut self, f: &Fighter, m: &Move) -> Option<Pick> {
        let clip = self.load(SWEEP_FOLDER)?;
        let first = m.startup + 1.0;
        let last = m.startup + m.active;
        let frame = f.mf;
        let u = (frame / first).clamp(0.0, 1.0);
        let a = ((frame - first) / (last - first).max(1.0)).clamp(0.0, 1.0);
        let r = if m.recovery > 0.0 {
            ((frame - last) / m.recovery).clamp(0.0, 1.0)
        } else if frame > last {
            1.0
        } else {
            0.0
        };
        let wind = if u < 0.38 { lerp(0.0, SWEEP_PICKUP, u / 0.38) } else { lerp(SWEEP_PICKUP, SWEEP_T0, (u - 0.38) / 0.62) };
        let dur = clip.duration as f64;
        let t = if frame < first {
            wind
        } else if frame <= last {
            lerp(SWEEP_T0, SWEEP_T1, a)
        } else if r < 0.48 {
            lerp(SWEEP_T1, 1.04, r / 0.48)
        } else {
            lerp(1.04, dur, (r - 0.48) / 0.52)
        } as f32;
        // The JS `low` curve doubles as our blend envelope.
        let env = smoothstep(u, 0.20, 0.90) * (1.0 - smoothstep(r, 0.12, 0.86));
        Some(self.mk_pick("sweep".to_owned(), clip, t, Some(env), false))
    }

    /// Gameplay-timed moves (manifest `gameplay` rows): the piecewise
    /// mf→seconds mapping of humanoid-playback.js:946-961 including the
    /// second-event branch (:951-955), bowShot windows (:957-959) and the
    /// lead-in prelude (:988-994).
    fn resolve_mapped(&mut self, f: &Fighter, m: &Move) -> Option<Pick> {
        let found = self.library.manifest().gameplay_for(m.name, self.def.id, self.def.weapon)?;
        let g = found.gameplay.clone()?;
        let folder = found.folder.clone();
        let clip = self.load(&folder)?;
        let event = m.startup + if g.normal || g.second_event.is_some() { 1.0 } else { 0.0 };
        let end = m.total;
        let frame = f.mf;
        let mut t = if frame <= event {
            lerp(g.start as f64, g.event as f64, frame / event.max(1e-6))
        } else {
            lerp(g.event as f64, g.end as f64, (frame - event) / (end - event).max(1.0))
        };
        if let Some(se) = g.second_event {
            // JS: `next = event + f.move.hitInterval`; a move without the field
            // would produce NaN there — we keep the plain event→end mapping.
            if let Some(hi) = m.hit_interval {
                if frame > event {
                    let next = event + hi;
                    t = if frame <= next {
                        lerp(g.event as f64, se as f64, (frame - event) / (next - event).max(1e-6))
                    } else {
                        lerp(se as f64, g.end as f64, (frame - next) / (end - next).max(1.0))
                    };
                }
            }
        }
        // The archer's shot anchors both blend windows to the event (JS bowShot).
        let bow_shot = self.def.id == "tamotsu" && m.name == "horsearcher";
        let enter = if bow_shot { event } else { 3.0 };
        let leave = if bow_shot { end - event } else { 4.0 };
        let mut env = smoothstep(frame, 0.0, enter) * (1.0 - smoothstep(frame, end - leave, end));
        if g.startup_only {
            env *= 1.0 - smoothstep(frame, event, event + 1.0);
        }
        // Lead-in prelude (horsearcher draw): sample window + weight envelope.
        let lead = if bow_shot && frame < m.startup && m.startup > 0.0 {
            match &g.lead_in {
                Some(lead_folder) => self.load(lead_folder).map(|lead_clip| {
                    let lt = lerp(g.lead_start as f64, g.lead_end as f64, frame / m.startup) as f32;
                    let lw = 1.0 - smoothstep(frame, m.startup - 4.0, m.startup);
                    (lead_clip, lt, lw)
                }),
                None => None,
            }
        } else {
            None
        };
        let mut pick = self.mk_pick(format!("mapped:{folder}"), clip, t as f32, Some(env), false);
        pick.lead = lead;
        Some(pick)
    }

    /// Unarmed light punch → the `straight-punch` role clip with the captured
    /// lead-fist landmarks (humanoid-playback.js:962-969).
    fn resolve_punch_light(&mut self, f: &Fighter, m: &Move) -> Option<Pick> {
        let folder = self.library.manifest().by_role("straight-punch")?.folder.clone();
        let clip = self.load(&folder)?;
        let contact = m.startup + 1.0;
        let end = m.total;
        let frame = f.mf;
        let t = if frame <= contact {
            lerp(0.20, PUNCH_EXTEND_S, frame / contact.max(1e-6))
        } else {
            lerp(PUNCH_EXTEND_S, 1.0, (frame - contact) / (end - contact).max(1.0))
        } as f32;
        let env = smoothstep(frame, 0.0, contact.min(3.0)) * (1.0 - smoothstep(frame, end - 4.0, end));
        Some(self.mk_pick("punch-light".to_owned(), clip, t, Some(env), false))
    }
}
