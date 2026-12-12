//! Rust-native tests for the U3 animation runtime (no JS oracle needed).
//!
//! Coverage required by the unit brief:
//! * every sim state maps to a clip (or a documented gap) for every one of the
//!   15 fighters, and every produced pose is a full 65-bone finite frame;
//! * blending stays normalized (quaternions unit-length through slerp/nlerp);
//! * feet are grounded within tolerance on idle/walk (nativePose rules);
//! * a short headless sim run (crates/sim Match, two CPU fighters) drives the
//!   controller without panics;
//! * move-frame → clip-second mappings line up startup/active/recovery with the
//!   manifest gameplay rows and the four-kicks / leg-sweep source-second tables.

use glam::Quat;
use rokugan_anim::controller::{
    AnimationController, GAP_ATTACK, GAP_GRASP, GAP_NOTES, HitRole, MatchContext,
};
use rokugan_anim::library::{MotionLibrary, RosterReceipt};
use rokugan_anim::pose::{blend_quat, PoseFrame};
use rokugan_scene::rig::Rig;
use rokugan_sim::data;
use rokugan_sim::fighter::{Fighter, Move, State};
use rokugan_sim::input::{InputSource, RawPad};
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};
use std::path::PathBuf;
use std::sync::Arc;

#[path = "controller/impact.rs"]
mod impact;
#[path = "controller/fight_motion.rs"]
mod fight_motion;
#[path = "controller/local_heavies.rs"]
mod local_heavies;
#[path = "controller/local_posture.rs"]
mod local_posture;
#[path = "controller/local_specials.rs"]
mod local_specials;

// Independent test oracle: the anim modules from 0dc485c91d03296100113fcca4c5e57dfbf14c6a,
// the parent of the special sampler. Keep them at crate root so their original
// crate:: paths (including restricted visibility) do not reach the live crate.
#[path = "controller/pre_special/controller/mod.rs"]
pub mod controller;
#[path = "controller/pre_special/library.rs"]
pub mod library;
#[path = "controller/pre_special/native.rs"]
pub mod native;
#[path = "controller/pre_special/pose.rs"]
pub mod pose;
#[path = "controller/pre_special/track.rs"]
pub mod track;

// --- helpers ------------------------------------------------------------------

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn pack_root() -> PathBuf {
    repo_root().join("js/anim/local-motions-pack")
}

fn art_root() -> PathBuf {
    repo_root().join("art/True3d")
}

fn open_lib() -> MotionLibrary {
    MotionLibrary::open(pack_root()).expect("motion pack opens")
}

/// Load a roster fighter's base GLB, roster-scaled exactly like the renderer
/// will (size_to_height before binding — native-motion.js:9-10).
fn load_rig(id: &str) -> Rig {
    let path = art_root().join(id).join(format!("{id}_base.glb"));
    let mut rig = Rig::load(&path).unwrap_or_else(|e| panic!("rig {id}: {e}"));
    rig.size_to_height(data::standing_height(id) as f32);
    rig.update_world();
    rig
}

fn bind(id: &str) -> AnimationController {
    let mut ctrl = AnimationController::new(id, open_lib()).expect("controller");
    ctrl.bind(&load_rig(id)).expect("bind");
    ctrl
}

fn make_fighter(id: &str, side: i32) -> Fighter {
    Fighter::new(data::fighter_def(id), side)
}

fn mv(name: &'static str, startup: f64, active: f64, recovery: f64) -> Move {
    let mut m = Move::blank(name);
    m.normal = true;
    m.startup = startup;
    m.active = active;
    m.recovery = recovery;
    m.total = startup + active + recovery;
    m
}

/// Assert a frame is a full, finite 65-bone pose and its selection is coherent.
fn expect_pose(ctrl: &AnimationController, frame: &PoseFrame, label: &str) {
    assert_eq!(frame.bones.len(), 65, "{label}: bone count");
    assert_eq!(frame.skinning.len(), 65, "{label}: skinning count");
    assert!(frame.is_finite(), "{label}: non-finite pose");
    let sel = ctrl.selection();
    if sel.gap {
        assert!(GAP_NOTES.contains(&sel.note), "{label}: unknown gap note {:?}", sel.note);
    } else if frame.clip.starts_with("impact:") {
        assert_eq!(sel.folder, "-");
        assert_eq!(sel.source, frame.clip);
    } else if frame.clip.starts_with("fight:") || frame.clip.starts_with("stance:")
        || matches!(frame.clip.as_str(), "attack:crHeavy" | "attack:jHeavy" | "attack:crLight" | "attack:crMedium" | "attack:jLight" | "attack:jKick" | "attack:risingMid")
        || (sel.folder == "-" && frame.clip.strip_prefix("attack:").is_some_and(|cue| {
            let def = data::fighter_def(ctrl.fighter_id());
            def.specials.iter().chain(std::iter::once(&def.super_move)).any(|s| {
                cue == s.id || (s.mv_type == "counter" && cue.strip_suffix("-counter") == Some(s.id))
            })
        })) {
        assert_eq!(sel.source, frame.clip, "{label}: procedural playback receipt");
    } else if sel.folder == "-" {
        assert!(sel.source.starts_with("neutral-base"), "{label}: only procedural neutral can be gap-free without a donor");
    } else {
        assert!(!sel.source.is_empty(), "{label}: gap-free selection must have a source key");
        assert!(
            ctrl.library().manifest().entry(&sel.folder).is_some(),
            "{label}: selected folder {} missing from manifest",
            sel.folder
        );
    }
}

fn ctx<'a>(phase: &'a str, pf: f64, hit_role: HitRole) -> MatchContext<'a> {
    MatchContext { phase, pf, fight_frame: 100.0, ko_winner: None, ko_loser: None, hit_role }
}

/// Advance one playfield-frame tick and sample a checked pose; returns the new
/// `pf`. Free function (not a closure) so callers keep `pf` in their own scope —
/// a closure capturing it collides with the read at every call site.
fn step_at(ctrl: &mut AnimationController, f: &mut Fighter, pf: f64, phase: &str, role: HitRole, label: &str) -> f64 {
    let pf = pf + 1.0;
    f.sf += 1.0;
    let frame = ctrl.update(f, &ctx(phase, pf, role)).unwrap_or_else(|e| panic!("{label}: {e}"));
    expect_pose(ctrl, &frame, label);
    pf
}

// --- the motion library ---------------------------------------------------------

#[test]
fn library_parses_manifest_lazy_lru_and_receipt() {
    let mut lib = open_lib();
    assert_eq!(lib.manifest().entries.len(), 68, "manifest entry count");
    assert_eq!(lib.cached(), 0, "nothing parsed before first clip request");
    assert_eq!(lib.loads, 0);

    // Lazy parse + cache hit.
    let clip = lib.clip("fighting-idle", "natsuko").expect("clip loads");
    assert_eq!(lib.loads, 1, "one disk parse");
    assert_eq!(lib.cached(), 1);
    assert!(clip.duration > 0.0 && clip.bind_leg_length > 0.0);
    let again = lib.clip("fighting-idle", "natsuko").expect("cache hit");
    assert_eq!(lib.loads, 1, "cached clip does not re-parse");
    assert!(Arc::ptr_eq(&clip, &again), "cache hands out the same Arc");

    // Unavailable content is an error, not a panic.
    assert!(lib.clip("no-such-clip", "natsuko").is_err());

    // LRU eviction: capacity 2 keeps the cache bounded; callers holding the
    // Arc keep playing regardless (the controller does exactly this).
    let mut lib = open_lib().with_capacity(2);
    for folder in ["fighting-idle", "knife-idle", "mma-kick"] {
        assert!(lib.clip(folder, "natsuko").is_ok(), "{folder} loads");
    }
    assert_eq!(lib.cached(), 2, "LRU evicts beyond capacity");

    // Receipt gate: every record was baked for the current or previous body.
    let receipt = RosterReceipt::load(art_root().join("roster-receipt.json")).expect("receipt");
    assert_eq!(receipt.hashes.len(), 15, "receipt covers the roster");
    let mut lib = open_lib();
    for def in &data::ROSTER {
        let clip = lib.clip("fighting-idle", def.id).unwrap_or_else(|e| panic!("{}: {e}", def.id));
        let check = receipt.check(def.id, &clip.target_sha256);
        assert!(
            matches!(check, rokugan_anim::library::TargetCheck::Current | rokugan_anim::library::TargetCheck::Previous),
            "{}: record target {:?} is neither current nor previous",
            def.id,
            check
        );
    }
}

// --- every state × every fighter ---------------------------------------------------

#[test]
fn every_sim_state_maps_for_every_fighter() {
    for def in &data::ROSTER {
        let id = def.id;
        let mut ctrl = bind(id);
        let mut f = make_fighter(id, 1);
        f.x = 0.0;
        let mut pf = 0.0f64;

        // Grounded neutral + locomotion (fight phase).
        f.state = State::Idle;
        for _ in 0..12 {
            pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/idle"));
        }
        let idle_folder = ctrl.selection().folder.clone();

        // The donor (if any) is selected by the equipped upper-body table.
        let expected_idle: &str = if id == "tamotsu" {
            "pro-sword-and-shield--sword-and-shield-idle"
        } else if def.weapon == "fists" && (id == "akuro" || id == "yosai") {
            "downloads--boxing-1-978fbe6d93"
        } else {
            match def.weapon {
                "fists" => "fighting-idle",
                "katana" => "great-sword--great-sword-idle",
                "nodachi" | "tetsubo" => "2hand-idle",
                "yari" | "bo" => "-",
                "tanto" => "knife-idle",
                "kodachi" => "pro-sword-and-shield--sword-and-shield-idle-4",
                _ => "fighting-idle",
            }
        };
        assert_eq!(idle_folder, expected_idle, "{id}: weapon idle take");

        f.state = State::Walk;
        f.vx = 0.09;
        f.intent.x = 1.0;
        for _ in 0..8 {
            pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/walk"));
        }
        assert_eq!(ctrl.selection().source, "fight:walk-forward", "{id}: advance walk");
        assert_eq!(ctrl.selection().folder, if id == "sachiko" { "great-sword--great-sword-walk" } else { "-" });

        f.intent.x = -1.0;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/retreat"));
        assert_eq!(ctrl.selection().source, "fight:walk-back", "{id}: retreat walk");
        assert_eq!(ctrl.selection().folder, if id == "sachiko" { "great-sword--great-sword-walk-2" } else { "-" });

        f.vx = 0.0;
        f.vz = 0.06;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/strafe-near"));
        assert_eq!(ctrl.selection().source, "fight:walk-near", "{id}: near strafe");
        assert_eq!(ctrl.selection().folder, if id == "sachiko" { "great-sword--great-sword-strafe-2" } else { "-" });

        f.vz = -0.06;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/strafe-far"));
        assert_eq!(ctrl.selection().source, "fight:walk-far", "{id}: far strafe");
        assert_eq!(ctrl.selection().folder, if id == "sachiko" { "great-sword--great-sword-strafe" } else { "-" });

        f.state = State::Dash;
        f.vx = 0.3;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/dash"));
        assert_eq!(ctrl.selection().source, "fight:dash", "{id}: dash");
        assert_eq!(ctrl.selection().folder, if id == "sachiko" { "great-sword--great-sword-run-2" } else { "-" });

        // Attacks: kick routes + sweep are name-routed for everyone.
        f.state = State::Attack;
        f.vx = 0.0;
        f.vz = 0.0;
        f.move_ = Some(mv("kick", 8.0, 5.0, 14.0));
        f.mf = 3.0;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/kick"));
        assert_eq!(ctrl.selection().folder, "mma-kick", "{id}: kick route");

        f.move_ = Some(mv("crKick", 7.0, 4.0, 12.0));
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/crKick"));
        assert_eq!(ctrl.selection().folder, "downloads--kicking-2-97f5df12d5", "{id}: crKick route");

        f.move_ = Some(mv("heavyKick", 10.0, 6.0, 16.0));
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/heavyKick"));
        assert_eq!(ctrl.selection().folder, "downloads--kicking-1a57d8c175", "{id}: heavyKick route");

        f.move_ = Some(mv("sweep", 7.0, 6.0, 15.0));
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/sweep"));
        assert_eq!(ctrl.selection().folder, "downloads--leg-sweep-1e185c8609", "{id}: sweep route");

        // Weapon light: mapped when the manifest has a row, else the unarmed
        // punch role, else the documented unmapped-attack gap.
        f.move_ = Some(mv("light", 6.0, 4.0, 12.0));
        f.mf = 2.0;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/light"));
        let sel = ctrl.selection();
        if !sel.gap {
            assert!(!sel.folder.is_empty(), "{id}: light must pick a folder");
        } else {
            assert_eq!(sel.note, GAP_ATTACK, "{id}: unexpected light gap");
        }

        // Evades.
        f.move_ = None;
        f.state = State::Dodge;
        f.evade_dir = 1.0;
        f.sf = 2.0;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/dodge"));
        assert_eq!(ctrl.selection().folder, "pro-longbow--standing-dodge-right", "{id}: dodge right");

        f.state = State::Roll;
        f.sf = 4.0;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/roll"));
        assert_eq!(ctrl.selection().folder, "downloads--running-dive-roll-b46b9a1f49", "{id}: roll");

        // Stun family.
        f.state = State::Blockstun;
        for _ in 0..6 {
            pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/blockstun"));
        }
        assert_eq!(ctrl.selection().source, "fight:block-high", "{id}: blockstun guard clip");
        assert_eq!(ctrl.selection().folder, if id == "sachiko" { "great-sword--great-sword-blocking" } else { "-" });

        for role in [HitRole::Standing, HitRole::Low, HitRole::Side] {
            f.state = State::Hitstun;
            f.stun = 12.0;
            f.sf = 3.0;
            pf = step_at(&mut ctrl, &mut f, pf, "fight", role, &format!("{{id}}/hitstun"));
            assert!(!ctrl.selection().gap, "{id}/{role:?}: hitstun must map to a reaction clip");
        }

        // Grounded knockdown family.
        f.state = State::Knockdown;
        f.sf = 5.0;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/knockdown"));
        assert!(ctrl.selection().source.starts_with("impact:fall"), "{id}: knockdown composite");

        f.state = State::Down;
        f.sf = 40.0;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/down"));
        assert_eq!(ctrl.selection().source, "impact:down-supine-to-#350", "{id}: seated wake");

        f.state = State::Getup;
        f.sf = 10.0;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/getup"));
        assert_eq!(ctrl.selection().source, "impact:rise-#350-seat-to-kneel", "{id}: getup selection");

        f.state = State::Taunt;
        f.sf = 30.0;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/taunt"));
        assert_eq!(ctrl.selection().folder, "taunt", "{id}: taunt clip (victory-taunt role)");

        // Active crouch stance; the documented gaps below still hold.
        f.state = State::Crouch;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/crouch"));
        assert_eq!(ctrl.selection().source, "stance:crouch", "{id}: crouch stance");
        assert!(!ctrl.selection().gap);

        f.state = State::Stunned;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/stunned"));
        assert_eq!(ctrl.selection().note, rokugan_anim::controller::GAP_STUNNED, "{id}: stunned gap");

        f.state = State::GraspHold;
        pf = step_at(&mut ctrl, &mut f, pf, "fight", HitRole::Standing, &format!("{id}/grasp"));
        assert_eq!(ctrl.selection().note, rokugan_anim::controller::GAP_GRASP, "{id}: grasp gap");

        // Airborne: active air base + sim-owned root Y.
        f.state = State::Jump;
        f.y = 0.6;
        f.vy = 0.05;
        let frame = {
            pf += 1.0;
            let fr = ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("air");
            expect_pose(&ctrl, &fr, &format!("{id}/jump"));
            fr
        };
        assert_eq!(ctrl.selection().source, "stance:air", "{id}: air base");
        assert!(!ctrl.selection().gap);
        let floor = ctrl.snapshot().unwrap().floor;
        assert!((frame.root.position.y - (0.6 - floor)).abs() < 1e-4, "{id}: airborne root follows the sim arc relative to the bind floor");

        // Intro + KO round poses (phase-driven; separate contexts).
        f.state = State::Intro;
        f.y = 0.0;
        f.vy = 0.0;
        f.disarmed = false;
        f.visual_ground_ko = false;
        pf += 1.0;
        let frame = ctrl.update(&f, &MatchContext { phase: "intro", pf, fight_frame: 100.0, ..Default::default() }).expect("intro");
        expect_pose(&ctrl, &frame, &format!("{id}/intro"));

        // KO loser on the ground (hp 0) → ground-ko role; winner → victory-taunt.
        f.state = State::Idle;
        f.hp = 0.0;
        f.visual_ground_ko = true;
        pf += 1.0;
        let frame = ctrl
            .update(&f, &MatchContext { phase: "ko", pf, ko_loser: Some(0), fight_frame: 100.0, ..Default::default() })
            .expect("ground ko");
        expect_pose(&ctrl, &frame, &format!("{id}/ground-ko"));
        assert_eq!(ctrl.selection().folder, "standing-death-left-01", "{id}: ground-ko role folder");

        f.state = State::Win;
        f.hp = 100.0;
        f.visual_ground_ko = false;
        pf += 1.0;
        let frame = ctrl
            .update(&f, &MatchContext { phase: "ko", pf, ko_winner: Some(0), fight_frame: 100.0, ..Default::default() })
            .expect("win");
        expect_pose(&ctrl, &frame, &format!("{id}/win"));
        assert_eq!(ctrl.selection().folder, "taunt", "{id}: win role folder");
    }
}

// --- blending ---------------------------------------------------------------------

#[test]
fn blending_stays_normalized() {
    let a = Quat::from_rotation_y(0.3);
    let b = Quat::from_rotation_y(2.4) * Quat::from_rotation_x(0.7);
    for t in [0.0f64, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0] {
        let q = blend_quat(a, b, t);
        assert!((q.length() - 1.0).abs() < 1e-5, "slerp norm at t={t}: {}", q.length());
    }
    // Endpoints reproduce the inputs (normalized).
    assert!((blend_quat(a, b, 0.0).dot(a.normalize()) - 1.0).abs() < 1e-5);
    assert!((blend_quat(a, b, 1.0).dot(b.normalize()) - 1.0).abs() < 1e-5);
    // Antipodal input takes the shortest arc and stays normalized.
    let anti = blend_quat(a, a * -1.0, 0.5);
    assert!((anti.length() - 1.0).abs() < 1e-5, "antipodal norm");
    // Near-parallel inputs go through the nlerp branch and renormalize.
    let near = Quat::from_rotation_z(0.0001);
    let q = blend_quat(a, a * near, 0.5);
    assert!((q.length() - 1.0).abs() < 1e-5, "nlerp norm");

    // Over live controller frames (idle loop + seam + crossfade), every bone
    // quaternion stays unit length and everything finite.
    let mut ctrl = bind("sachiko");
    let mut f = make_fighter("sachiko", 1);
    f.state = State::Idle;
    let mut pf = 0.0;
    for _ in 0..40 {
        pf += 1.0;
        f.sf += 1.0;
        let frame = ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("idle");
        assert!(frame.is_finite());
        for (i, bnd) in frame.bones.iter().enumerate() {
            assert!((bnd.rotation.length() - 1.0).abs() < 1e-4, "bone {i} quat norm {}", bnd.rotation.length());
        }
    }
}

// --- full pose + renderer contract ---------------------------------------------------

#[test]
fn sampled_pose_is_full_and_skinning_matches_applied_rig() {
    let mut ctrl = bind("natsuko");
    let mut f = make_fighter("natsuko", 1);
    f.state = State::Idle;
    let mut pf = 0.0;
    let mut frame = None;
    for _ in 0..30 {
        pf += 1.0;
        f.sf += 1.0;
        frame = Some(ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("idle"));
    }
    let frame = frame.unwrap();
    expect_pose(&ctrl, &frame, "natsuko idle");
    assert_eq!(frame.bones.len(), 65, "mixamorig: 65-joint rigs");

    // The renderer contract: applying the frame to a live rig and reading its
    // skin matrices must agree with the frame's precomputed `skinning`.
    let mut rig = load_rig("natsuko");
    frame.apply(&mut rig);
    let live = PoseFrame::skin_matrices(&rig);
    for (i, (l, p)) in live.iter().zip(&frame.skinning).enumerate() {
        let d = (l - p).abs_diff_max();
        assert!(d < 2e-3, "bone {i} skinning mismatch {d}");
    }
}

trait AbsDiffMax {
    fn abs_diff_max(&self) -> f32;
}
impl AbsDiffMax for glam::Mat4 {
    fn abs_diff_max(&self) -> f32 {
        self.to_cols_array().iter().map(|x| x.abs()).fold(0.0f32, f32::max)
    }
}

// --- foot grounding --------------------------------------------------------------------

/// World-space minimum skinned Y under the sole probes for a frame.
fn world_min_y(ctrl: &AnimationController, frame: &PoseFrame) -> f32 {
    let snap = ctrl.snapshot().expect("bound");
    let low = snap.skinned_min_y(&frame.bones, &snap.foot_probes).unwrap_or(f32::NAN);
    low + frame.root.position.y
}

#[test]
fn feet_are_grounded_on_idle_and_walk() {
    // Idle: the loop clip's own contact flags seat the pose (nativePose rules);
    // grounded frames must neither float nor sink beyond tolerance.
    let mut ctrl = bind("sachiko");
    let mut f = make_fighter("sachiko", 1);
    f.state = State::Idle;
    let mut pf = 0.0;
    let mut floats: Vec<f32> = Vec::new();
    for _ in 0..150 {
        pf += 1.0;
        f.sf += 1.0;
        let frame = ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("idle");
        if pf < 20.0 {
            continue; // crossfade-in settle
        }
        let w = world_min_y(&ctrl, &frame);
        assert!(w.is_finite(), "non-finite probe min");
        assert!(w > -0.03, "idle frame {pf}: sole penetrates floor by {} m", -w);
        if w.abs() < 0.1 {
            floats.push(w.abs());
        }
    }
    let mean: f32 = floats.iter().sum::<f32>() / floats.len().max(1) as f32;
    eprintln!("idle grounded-frame mean |min_y| = {mean:.5} over {} frames", floats.len());
    assert!(floats.len() > 100, "idle must be seated most frames ({} of 130)", floats.len());
    assert!(mean < 0.02, "idle seating mean too high: {mean}");

    // Walk: distance-locked gait phase; feet stay locked within tolerance and
    // the phase actually advances with travel.
    let mut ctrl = bind("natsuko");
    let mut f = make_fighter("natsuko", 1);
    f.state = State::Walk;
    f.vx = 0.09;
    f.intent.x = 1.0;
    let mut pf = 0.;
    let rig = load_rig("natsuko");
    let left = rig.bone_index("LeftFoot").unwrap();
    let right = rig.bone_index("RightFoot").unwrap();
    let mut previous = None;
    let mut advancing = 0;
    let mut pairs = 0;
    for _ in 0..150 {
        pf += 1.0;
        f.sf += 1.0;
        // Travel with the walk speed so the sim and animation agree.
        f.x += f.vx; // sim velocity is already in arena units/tick
        let frame = ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("walk");
        if pf < 20.0 {
            continue;
        }
        let w = world_min_y(&ctrl, &frame);
        assert!(w.is_finite());
        assert!(w > -0.03, "walk frame {pf}: sole penetrates floor by {} m", -w);
        let feet = [left,right].map(|i| (frame.skinning[i] * rig.bones[i].world).w_axis.truncate());
        if let Some(old) = previous as Option<[glam::Vec3;2]> {
            if feet[0].distance(old[0]).max(feet[1].distance(old[1])) > 0.002 { advancing += 1; }
            pairs += 1;
        }
        previous = Some(feet);
    }
    eprintln!("walk phase advanced on {advancing}/{pairs} frame pairs");
    assert!(advancing as f32 / pairs.max(1) as f32 > 0.75, "gait phase must advance with travel");
}

// --- headless match run ------------------------------------------------------------------

#[derive(Default)]
struct NullHooks;
impl MatchHooks for NullHooks {
    fn voice(&mut self, _id: &str, _line: &str, _side: i32, _chance: f64, _index: Option<f64>) -> Option<f64> {
        None
    }
    fn sfx(&mut self, _name: &str) {}
    fn stamp(&mut self, _big: &str, _small: &str) {}
    fn victory_off(&mut self) {}
    fn emit(&mut self, _payload: EmitPayload) {}
    fn popup(&mut self, _side: i32, _text: &str, _color: u32) {}
    fn announce(&mut self, _text: &str, _kind: &str) {}
    fn flash(&mut self, _amount: f64) {}
    fn duck(&mut self, _level: f64, _sec: f64) {}
    fn cut_in(&mut self, _fighter_id: &str, _move_name: &str) {}
    fn victory(&mut self, _fighter_id: &str, _quote: Option<&str>, _perfect: bool) {}
    fn wipe(&mut self) {}
}

struct NoInput;
impl InputSource for NoInput {
    fn pressed(&mut self, _player: i32, _btn: &str) -> bool {
        false
    }
    fn cur(&mut self, _player: i32) -> RawPad {
        RawPad::default()
    }
}

#[test]
fn headless_cpu_match_drives_both_controllers() {
    let mut opts = MatchOpts::new("natsuko", "sachiko", 7);
    opts.cpu1 = true;
    opts.cpu2 = true;
    let mut hooks = NullHooks;
    let mut m = Match::new(&mut hooks, opts);
    let mut c1 = bind("natsuko");
    let mut c2 = bind("sachiko");
    let mut input = NoInput;

    let mut states: Vec<&'static str> = Vec::new();
    let mut ko_frames_seen = 0usize;
    let max_frames = 1500;
    for frame_no in 0..max_frames {
        m.step(&mut input, &mut hooks);
        if m.over {
            break;
        }
        let hit_role = HitRole::Standing;
        for idx in 0..2usize {
            let ctrl = if idx == 0 { &mut c1 } else { &mut c2 };
            let f = &m.f[idx];
            states.push(f.state.as_str());
            let c = MatchContext {
                phase: m.phase,
                pf: m.pf,
                fight_frame: m.fight_frame,
                ko_winner: m.ko_winner,
                ko_loser: m.ko_loser,
                hit_role,
            };
            let frame = ctrl.update(f, &c).unwrap_or_else(|e| panic!("frame {frame_no} side {idx}: {e}"));
            expect_pose(ctrl, &frame, &format!("match f{frame_no} s{idx} {}", f.state.as_str()));
            if m.phase == "ko" {
                ko_frames_seen += 1;
            }
        }
    }

    assert!(m.pf > 300.0, "match should progress well past the intro (pf={})", m.pf);
    // The AI must produce real combat traffic within a few hundred frames.
    for needed in ["idle", "walk", "attack"] {
        assert!(states.contains(&needed), "AI never reached state {needed:?} in {max_frames} frames");
    }
    let distinct = states.iter().collect::<std::collections::HashSet<_>>().len();
    eprintln!("observed {distinct} distinct states; ko frames: {ko_frames_seen}; final pf {}", m.pf);
    if ko_frames_seen > 0 {
        // Round poses were exercised live (no panic is the assertion).
        assert!(states.contains(&"win") || states.contains(&"ko") || m.over, "ko phase should present win/ko states");
    }
}

// --- round poses + KO flow details --------------------------------------------------------

#[test]
fn round_poses_and_ko_clock() {
    let mut ctrl = bind("sachiko");
    let mut f = make_fighter("sachiko", 2);

    // Timeout loss: loser alive, idle → `defeated` (timeout-loss role).
    f.state = State::Idle;
    f.hp = 30.0;
    let frame = ctrl.update(&f, &MatchContext { phase: "ko", pf: 40.0, ko_loser: Some(1), ..Default::default() }).expect("loss");
    expect_pose(&ctrl, &frame, "timeout loss");
    assert_eq!(ctrl.selection().folder, "defeated");

    // Ground KO: prone one-shot with the 24-frame impact ramp.
    f.state = State::Idle;
    f.hp = 0.0;
    f.visual_ground_ko = true;
    let frame = ctrl.update(&f, &MatchContext { phase: "ko", pf: 12.0, ko_loser: Some(1), ..Default::default() }).expect("gko");
    expect_pose(&ctrl, &frame, "ground ko mid-ramp");
    assert_eq!(ctrl.selection().folder, "standing-death-left-01");
    let t_ramp = ctrl.selection().clip_time;
    assert!((t_ramp - 1.13 * 12.0 / 24.0).abs() < 0.02, "ground-ko ramp time {t_ramp}");

    // Disarmed fighters skip the intro round pose (humanoid-playback.js:753/758:
    // `intro = phase==='intro' && state==='intro'`, gated on `!fighter.disarmed`).
    f.state = State::Intro;
    f.disarmed = true;
    let frame = ctrl.update(&f, &MatchContext { phase: "intro", pf: 10.0, ..Default::default() }).expect("disarmed intro");
    expect_pose(&ctrl, &frame, "disarmed intro");
    assert_eq!(ctrl.selection().note, rokugan_anim::controller::GAP_DISARMED_INTRO);

    // Tetsubo HAS the two-hand-intro role (humanoid-playback.js:620-621) → its
    // manifest folder. pf must advance: step 3 ran at pf 10 with the same sf,
    // and update() is idempotent per (pf, sf) — a repeated key returns the
    // cached frame (the disarmed-intro hold), not a fresh resolve.
    f.disarmed = false;
    let frame = ctrl.update(&f, &MatchContext { phase: "intro", pf: 20.0, ..Default::default() }).expect("tetsubo intro");
    expect_pose(&ctrl, &frame, "tetsubo intro");
    assert_eq!(ctrl.selection().folder, "2hand-idle", "two-hand-intro role folder");

    // Katana has no JS introRole; our documented fallback is the weapon idle.
    let mut ctrl_k = bind("rensei");
    let mut fk = make_fighter("rensei", 1);
    fk.state = State::Intro;
    let frame = ctrl_k.update(&fk, &MatchContext { phase: "intro", pf: 10.0, ..Default::default() }).expect("katana intro");
    expect_pose(&ctrl_k, &frame, "katana intro");
    assert_eq!(ctrl_k.selection().folder, "great-sword--great-sword-idle", "katana intro falls back to the weapon idle take");
}

// --- move-frame alignment -------------------------------------------------------------------

#[test]
fn mapped_move_frames_line_up_with_manifest_seconds() {
    // Sachiko's fighter-specific `light` row (manifest ground truth): the
    // tetsubo take, start .19 / event .45 / end .85 s. startup 6 / active 4 /
    // recovery 12 → the contact frame (startup+1, normal=true) must land on
    // .45 and total must land on .85 — the mf→seconds mapping is exact at both
    // ends and monotonic between.
    let mut ctrl = bind("sachiko");
    let mut f = make_fighter("sachiko", 1);
    f.state = State::Attack;
    let expect_folder = "great-sword--great-sword-attack";

    let m = mv("light", 6.0, 4.0, 12.0);
    f.move_ = Some(m.clone());
    let mut pf = 0.0;
    let mut prev_t = -1.0f32;
    for mf in 0..=m.total as i64 {
        pf += 1.0;
        f.mf = mf as f64;
        f.sf = mf as f64;
        let frame = ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("mapped");
        expect_pose(&ctrl, &frame, &format!("mapped mf{mf}"));
        let sel = ctrl.selection();
        assert!(!sel.gap, "sachiko light must map (mf {mf}), note: {}", sel.note);
        assert_eq!(sel.folder, expect_folder, "stable source across the move");
        assert!(sel.clip_time >= prev_t - 1e-4, "clip time must not regress (mf {mf}: {} < {prev_t})", sel.clip_time);
        prev_t = sel.clip_time;
        if mf as f64 == m.startup + 1.0 {
            assert!((sel.clip_time as f64 - 0.45).abs() < 0.02, "event frame lands on the manifest event second: {} vs 0.45", sel.clip_time);
        }
        if mf as f64 == m.total {
            assert!((sel.clip_time as f64 - 0.85).abs() < 0.02, "recovery end lands on the manifest end second: {} vs 0.85", sel.clip_time);
        }
    }

    // Weapon-class routing: rensei (katana) `light` → stable-sword-inward-slash
    // (manifest ground truth): start .98 / event 1.183333 / end 1.48 s.
    // startup 5 → contact at mf 6, total 17.
    let mut ctrl2 = bind("rensei");
    let mut f2 = make_fighter("rensei", 1);
    f2.state = State::Attack;
    let m2 = mv("light", 5.0, 3.0, 9.0);
    f2.move_ = Some(m2.clone());
    for mf in 0..=m2.total as i64 {
        pf += 1.0;
        f2.mf = mf as f64;
        let frame = ctrl2.update(&f2, &ctx("fight", pf, HitRole::Standing)).expect("katana light");
        expect_pose(&ctrl2, &frame, &format!("katana light mf{mf}"));
        let sel = ctrl2.selection();
        assert!(!sel.gap, "rensei light must map via the weapon-class row (mf {mf}), note: {}", sel.note);
        assert_eq!(sel.folder, "stable-sword-inward-slash", "weapon-class routing");
        if mf as f64 == 6.0 {
            assert!((sel.clip_time as f64 - 1.183_333).abs() < 0.02, "katana event second: {}", sel.clip_time);
        }
        if mf as f64 == m2.total as f64 {
            assert!((sel.clip_time as f64 - 1.48).abs() < 0.02, "katana end second: {}", sel.clip_time);
        }
    }
}

#[test]
fn kick_and_sweep_routes_hit_their_source_seconds() {
    let mut ctrl = bind("rensei");
    let mut f = make_fighter("rensei", 1);
    f.state = State::Attack;

    // Kick route: pickup .30 → first contact .647 at startup+1, last .70,
    // release 1.07 (four-kicks.js table for `mma-kick`).
    let m = mv("kick", 8.0, 5.0, 14.0); // first=9, last=13, total=27
    f.move_ = Some(m.clone());
    let mut pf = 0.0;
    let mut prev_t = -1.0f32;
    for mf in 0..=m.total as i64 {
        pf += 1.0;
        f.mf = mf as f64;
        let frame = ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("kick");
        expect_pose(&ctrl, &frame, &format!("kick mf{mf}"));
        let sel = ctrl.selection();
        assert_eq!(sel.folder, "mma-kick");
        assert!(sel.clip_time >= prev_t - 1e-4, "kick time regresses at mf {mf}");
        prev_t = sel.clip_time;
        match mf {
            0 => assert!((sel.clip_time - 0.30).abs() < 0.01, "kick pickup second: {}", sel.clip_time),
            9 => assert!((sel.clip_time - 0.647).abs() < 0.01, "kick first contact: {}", sel.clip_time),
            13 => assert!((sel.clip_time - 0.70).abs() < 0.01, "kick last contact: {}", sel.clip_time),
            27 => assert!((sel.clip_time - 1.07).abs() < 0.01, "kick release: {}", sel.clip_time),
            _ => {}
        }
    }

    // Sweep private route: pickup .62 → t0 .956 → t1 1.14 (leg-sweep.js).
    let m = mv("sweep", 7.0, 6.0, 15.0); // first=8, last=13, total=28
    f.move_ = Some(m.clone());
    pf = 0.0;
    for mf in 0..=m.total as i64 {
        pf += 1.0;
        f.mf = mf as f64;
        let frame = ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("sweep");
        expect_pose(&ctrl, &frame, &format!("sweep mf{mf}"));
        let sel = ctrl.selection();
        assert_eq!(sel.folder, "downloads--leg-sweep-1e185c8609");
        if mf == 13 {
            assert!((sel.clip_time - 1.14).abs() < 0.01, "sweep t1 contact: {}", sel.clip_time);
        }
    }

    // Unarmed light punch landmarks (humanoid-playback.js:962-969) — only for
    // a fists fighter (runtime-checked so the table stays honest).
    let fists_id = data::ROSTER.iter().find(|d| d.weapon == "fists").expect("a fists fighter").id;
    let mut ctrl2 = bind(fists_id);
    let mut f2 = make_fighter(fists_id, 1);
    f2.state = State::Attack;
    let m = mv("light", 5.0, 3.0, 8.0); // contact=6, total=16
    f2.move_ = Some(m.clone());
    let mut pf = 0.0;
    for mf in [0.0f64, 3.0, 6.0, 10.0, 16.0] {
        pf += 1.0;
        f2.mf = mf;
        let frame = ctrl2.update(&f2, &ctx("fight", pf, HitRole::Standing)).expect("punch");
        expect_pose(&ctrl2, &frame, &format!("punch mf{mf}"));
        let sel = ctrl2.selection();
        assert!(!sel.gap, "fists light must map (mf {mf}), note: {}", sel.note);
        if mf == 6.0 {
            assert!((sel.clip_time as f64 - 0.433_333).abs() < 0.01, "punch full extension landmark: {}", sel.clip_time);
        }
        if mf == 16.0 {
            assert!((sel.clip_time as f64 - 1.0).abs() < 0.01, "punch retraction end: {}", sel.clip_time);
        }
    }
}

// --- gap fallback behaviour -------------------------------------------------------------------

#[test]
fn gap_states_hold_the_previous_source_and_converge() {
    let mut ctrl = bind("rensei"); // katana: `heavy` has no row → unmapped attack gap
    let mut f = make_fighter("rensei", 1);
    f.state = State::Idle;
    let mut pf = 0.0;
    for _ in 0..40 {
        pf += 1.0;
        f.sf += 1.0;
        ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("idle");
    }
    let idle_t = ctrl.selection().clip_time;
    let idle_folder = ctrl.selection().folder.clone();
    assert!(!ctrl.selection().gap);

    // A remaining documented gap holds the idle source frozen and converges.
    f.state = State::Grasped;
    let mut last_head = Quat::IDENTITY;
    for _ in 0..40 {
        pf += 1.0;
        f.sf += 1.0;
        let frame = ctrl.update(&f, &ctx("fight", pf, HitRole::Standing)).expect("grasped");
        expect_pose(&ctrl, &frame, "grasp hold");
        assert_eq!(ctrl.selection().note, GAP_GRASP);
        assert_eq!(ctrl.selection().folder, idle_folder, "hold keeps the previous source");
        assert!((ctrl.selection().clip_time - idle_t).abs() < 1e-3, "hold freezes clip time");
        last_head = frame.bones[ctrl.snapshot().unwrap().bone_index("Head").unwrap()].rotation;
    }
    // Convergence: the frozen target stops moving the pose.
    let frame = ctrl.update(&f, &ctx("fight", pf + 1.0, HitRole::Standing)).expect("crouch settle");
    let head_now = frame.bones[ctrl.snapshot().unwrap().bone_index("Head").unwrap()].rotation;
    assert!((head_now.dot(last_head) - 1.0).abs() < 1e-3, "held pose converges (dot {})", head_now.dot(last_head));

    // Unmapped attack: same hold semantics with the attack gap note.
    f.state = State::Attack;
    f.move_ = Some(mv("heavy", 8.0, 5.0, 16.0));
    f.mf = 4.0;
    let frame = ctrl.update(&f, &ctx("fight", pf + 2.0, HitRole::Standing)).expect("unmapped");
    expect_pose(&ctrl, &frame, "unmapped attack");
    assert_eq!(ctrl.selection().note, GAP_ATTACK);
    assert_eq!(ctrl.selection().folder, idle_folder);
}
