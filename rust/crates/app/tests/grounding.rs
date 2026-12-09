//! Grounding gate: an idle fighter's rendered sole must sit on the ground plane
//! the sim says they are standing on, for rigs on both sides of the origin
//! convention.
//!
//! Why this exists: `AnimationController` already folds the rig's feet offset
//! into `PoseFrame::root.position` (seated clips use `fy - lowest_skinned_y`,
//! everything else `fy - floor`). Passing that root through
//! `FighterAsset::placement_with_yaw` subtracts `feet_y` a *second* time, which
//! is invisible for foot-origin rigs (akuro, `feet_y = 0.0`) and lifts
//! hip-origin rigs about a metre (natsuko, `feet_y = -0.9644`) — the "floating
//! fighters" defect in the first app smoke PNG. The app now uses
//! `FighterAsset::placement_from_anim_root`, which does not re-compensate.
//!
//! Fighters are driven with no input (`cpu: [false, false]` + `NullInput`) so
//! both hold their idle stance: deterministic, and the exact case the renderer's
//! showcase path already verified visually. AI-driven crouched, kicking and
//! downed poses are deliberately excluded — there the mesh's lowest vertex is
//! legitimately away from the bind floor, so the sole datum is not a contact
//! measure. Both the fixed and the old (buggy) transform are printed so the size
//! of the error stays visible in CI logs.

use glam::Vec3;

use rokugan_app::hooks::{HudState, TickHooks};
use rokugan_app::runtime::{MatchRuntime, NullInput, StartParams};
use rokugan_render::assets::ArenaAsset;
use rokugan_sim::matchsim::Training;

/// Upright idle ticks to sample.
const SAMPLE_TICKS: [u64; 3] = [5, 20, 60];
/// Tolerance in metres: loose enough for idle-stance breathing and foot shift,
/// far tighter than the ~97 cm double-compensation error this gate was written
/// for.
const TOLERANCE: f64 = 0.10;

/// Rigs on both sides of the origin convention, plus two more pairs so one
/// rig's quirk cannot mask the bug.
const PAIRS: [(&str, &str); 4] = [
    ("natsuko", "akuro"),
    ("akuro", "natsuko"),
    ("sayo", "mitsue"),
    ("shizue", "yosai"),
];

fn start(root: &std::path::Path, motion: &std::path::Path, a: &str, b: &str) -> MatchRuntime {
    let mut hud = HudState::default();
    let mut counts = Default::default();
    MatchRuntime::start(
        StartParams {
            root,
            motion_root: motion,
            fighters: [a.to_string(), b.to_string()],
            arena: rokugan_render::ARENAS.first().map(|d| d.id),
            seed: 7,
            difficulty: 2.0,
            // No AI and no input: both fighters hold their idle stance, which is
            // what this gate measures.
            cpu: [false, false],
            training: Training::Off,
            renderer: None,
            aspect: 16.0 / 9.0,
        },
        &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0),
    )
    .expect("runtime start")
}

/// Per-side worst |sole Y - sim ground Y| for the fixed transform, the same
/// figure for the old double-compensating one, and the sample count.
fn sole_offsets(root: &std::path::Path, motion: &std::path::Path, a: &str, b: &str) -> ([f64; 2], [f64; 2], usize) {
    let mut rt = start(root, motion, a, b);
    let mut hud = HudState::default();
    let mut counts = Default::default();
    let mut fixed = [0.0f64; 2];
    let mut old = [0.0f64; 2];
    let mut samples = 0usize;
    let last = SAMPLE_TICKS[SAMPLE_TICKS.len() - 1];
    for t in 1..=last {
        rt.tick(
            &mut NullInput,
            &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, t),
        );
        if !SAMPLE_TICKS.contains(&t) {
            continue;
        }
        for i in 0..2 {
            let (Some(asset), Some(pose)) = (rt.assets[i].as_ref(), rt.poses[i].as_ref()) else {
                continue;
            };
            if !rt.m.f[i].grounded() {
                continue;
            }
            samples += 1;
            // The renderer's own sole datum: model-space (0, feet_y, 0) pushed
            // through the instance transform (crates/render/src/gpu.rs).
            let ground = rt.m.f[i].y as f64;
            let new_t = asset.placement_from_anim_root(pose.root.position, pose.root.facing, pose.root.yaw);
            let old_t = asset.placement_with_yaw(pose.root.position, pose.root.facing, pose.root.yaw);
            fixed[i] = fixed[i].max((new_t.transform_point3(Vec3::Y * asset.feet_y).y as f64 - ground).abs());
            old[i] = old[i].max((old_t.transform_point3(Vec3::Y * asset.feet_y).y as f64 - ground).abs());
        }
    }
    (fixed, old, samples)
}

#[test]
fn grounded_soles_match_the_ground_plane() {
    let Some(root) = rokugan_app::app_root() else {
        eprintln!("SKIP: repo root not found");
        return;
    };
    if !(root.join("assets").join("arenas").is_dir() && root.join("art").join("True3d").is_dir()) {
        eprintln!("SKIP: assets absent");
        return;
    }
    let motion = rokugan_app::motion_root(&root);
    let mut failures = Vec::new();
    for (a, b) in PAIRS {
        let (fixed, old, samples) = sole_offsets(&root, &motion, a, b);
        println!(
            "{a} vs {b}: fixed sole offset [{:.4}, {:.4}] m (old buggy path [{:.4}, {:.4}] m) over {samples} samples",
            fixed[0], fixed[1], old[0], old[1]
        );
        if samples == 0 {
            failures.push(format!("{a} vs {b}: no idle grounded samples"));
        }
        if fixed[0] > TOLERANCE || fixed[1] > TOLERANCE {
            failures.push(format!(
                "{a} vs {b}: sole {:.3}/{:.3} m off the ground plane (tolerance {TOLERANCE})",
                fixed[0], fixed[1]
            ));
        }
    }
    assert!(failures.is_empty(), "grounding regressions:\n{}", failures.join("\n"));
}

/// Report-only: how far each arena's visual floor (`lane_support`) sits from the
/// sim's ground plane. Not asserted — closing that gap means threading the
/// loaded `ArenaAsset` through `MatchRuntime` so fighters can be seated on the
/// visible floor instead of the abstract plane. Tracked in HANDOFF.
#[test]
fn print_sim_plane_vs_arena_floor() {
    let Some(root) = rokugan_app::app_root() else { return };
    for def in rokugan_render::ARENAS.iter() {
        let Ok(asset) = ArenaAsset::load_id(&root, def) else { continue };
        let ys: Vec<String> = [-2.0f32, 0.0, 2.0]
            .iter()
            .map(|x| asset.lane_support(*x, 0.0).map_or("none".to_string(), |y| format!("{y:+.3}")))
            .collect();
        println!("arena {:<22} lane_support at x=-2/0/+2: {}", def.id, ys.join(" "));
    }
}
