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
use rokugan_app::runtime::{MatchRuntime, NullInput, StageMode, StartParams};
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

fn start(root: &std::path::Path, motion: &std::path::Path, a: &str, b: &str, arena: Option<&str>, mode: StageMode) -> MatchRuntime {
    let mut hud = HudState::default();
    let mut counts = Default::default();
    MatchRuntime::start(
        StartParams {
            root,
            motion_root: motion,
            fighters: [a.to_string(), b.to_string()],
            arena,
            stage_mode: mode,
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
    let mut rt = start(root, motion, a, b, None, StageMode::Painted);
    rt.rid = [0, 1].map(|i| Some(rokugan_render::gpu::FighterId(i)));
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
        for instance in rt.instances() {
            let i = instance.fighter.0;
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
            let new_t = instance.transform;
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

#[test]
fn instances_add_visible_support_without_changing_sim_or_anim_root() {
    if !rokugan_app::headless::smoke_ready() { return; }
    let Some(root) = rokugan_app::app_root() else { return };
    let motion = rokugan_app::motion_root(&root);
    let mut failures = Vec::new();
    let mut supported = [[0; 2]; 2]; // [procedural/animated][far/near]
    let mut arena_gaps = 0;
    let mut fallback_samples = 0;
    let mut worst_error = 0.0f32;
    let mut max_lift = 0.0f32;
    for (arena, animated) in [
        ("kaiu_wall", true),
        ("kakita_garden", true),
        ("phoenix_temple", false),
        ("tomb_of_iuchiban", false),
    ] {
        let asset = rokugan_render::arenas::arena_def(arena)
            .map(|d| ArenaAsset::load_id(&root, d).expect("arena asset"));
        let missing_motion = root.join("__missing_motion_pack__");
        // Explicit diorama mode: this gate pins the mesh-terrain lift contract.
        // The painted default seats on the analytic Y=0 plane instead and is
        // gated by `painted_stages_seat_fighters_on_the_ground_plane` below.
        let mut rt = start(&root, if animated { &motion } else { &missing_motion }, "natsuko", "akuro", Some(arena), StageMode::Diorama);
        // IDs only route the instances; no GPU or duplicate placement code in the draw path.
        rt.rid = [0, 1].map(|i| Some(rokugan_render::gpu::FighterId(i)));
        let mut hud = HudState::default();
        let mut counts = Default::default();
        for t in 1..=150 {
            rt.tick(&mut NullInput, &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, t));
        }
        for (band, z) in [-1.25, 1.25].into_iter().enumerate() {
            for x in [-2.13, 0.17, 2.29] {
                for f in &mut rt.m.f {
                    f.x = x;
                    f.z = z;
                }
                // The controller deliberately reuses its last pose for the same tick.
                rt.m.pf += 1.0;
                rt.update_anim();
                let instances = rt.instances();
                assert_eq!(instances.len(), 2);
                for instance in instances {
                    let i = instance.fighter.0;
                    let fighter = rt.assets[i].as_ref().unwrap();
                    assert!(if i == 0 { fighter.feet_y < -0.5 } else { fighter.feet_y.abs() < 0.05 });
                    assert_eq!(rt.poses[i].is_some(), animated);
                    assert_eq!(rt.m.f[i].y, 0.0);
                    let sole = instance.transform.transform_point3(Vec3::Y * fighter.feet_y);
                    assert!((sole.x - x as f32).abs() < 1e-4 && (sole.z - z as f32).abs() < 1e-4);
                    let support = asset.as_ref().and_then(|a| a.lane_support(sole.x, sole.z));
                    if support.is_some() {
                        supported[usize::from(animated)][band] += 1;
                    } else if asset.is_some() {
                        arena_gaps += 1;
                    } else {
                        fallback_samples += 1;
                    }
                    let unlifted_sole = rt.poses[i].as_ref().map_or(0.0, |p| p.root.position.y + fighter.feet_y);
                    let want = support.unwrap_or(0.0);
                    let actual = sole.y - unlifted_sole;
                    let error = (actual - want).abs();
                    max_lift = max_lift.max(want.abs());
                    worst_error = worst_error.max(error);
                    if error > 0.002 {
                        failures.push(format!("{arena} {} x={:.2} z={:.2}: lift={actual:.3}, support={support:?}", rt.fighters[i], sole.x, sole.z));
                    }
                }
            }
        }
    }
    println!("support samples [procedural/animated][far/near]: {supported:?}; mesh gaps: {arena_gaps}; fallback: {fallback_samples}; max floor offset: {max_lift:.4} m; worst lift error: {worst_error:.6} m");
    assert!(supported.into_iter().flatten().all(|n| n > 0));
    assert!(arena_gaps > 0 && fallback_samples == 12);
    assert!(failures.is_empty(), "grounding regressions:\n{}", failures.join("\n"));
}

/// Painted stages are the default presentation: their visible floor is the
/// backdrop shader's analytic Y=0 plane, not diorama terrain, so fighters must
/// seat exactly on that plane — no lane-support lift (js/arena.js painted mode
/// likewise holds `floorY = 0`). The posed_min_y clamp stays armed; idle and
/// test stances sit below its 2 cm gate. Same differenced metric as the diorama
/// gate above, so pose breathing and foot shift cancel out.
#[test]
fn painted_stages_seat_fighters_on_the_ground_plane() {
    if !rokugan_app::headless::smoke_ready() { return; }
    let Some(root) = rokugan_app::app_root() else { return };
    let motion = rokugan_app::motion_root(&root);
    let mut failures = Vec::new();
    let mut checked = 0usize;
    let mut arenas = 0usize;
    for (arena, animated) in [
        ("kaiu_wall", true),
        ("kakita_garden", true),
        ("phoenix_temple", false),
        ("tomb_of_iuchiban", false),
    ] {
        // The layered default does not require the depth fallback to be installed.
        let has_paint = root.join(format!("assets/stages/{arena}_middle.webp")).is_file()
            && root.join(format!("assets/stages/{arena}_far.webp")).is_file();
        if !has_paint {
            eprintln!("SKIP {arena}: painted set absent");
            continue;
        }
        arenas += 1;
        let missing_motion = root.join("__missing_motion_pack__");
        let mut rt = start(&root, if animated { &motion } else { &missing_motion }, "natsuko", "akuro", Some(arena), StageMode::Painted);
        rt.rid = [0, 1].map(|i| Some(rokugan_render::gpu::FighterId(i)));
        let mut hud = HudState::default();
        let mut counts = Default::default();
        for t in 1..=150 {
            rt.tick(&mut NullInput, &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, t));
        }
        for z in [-1.25, 1.25] {
            for x in [-2.13, 0.17, 2.29] {
                for f in &mut rt.m.f {
                    f.x = x;
                    f.z = z;
                }
                // The controller deliberately reuses its last pose for the same tick.
                rt.m.pf += 1.0;
                rt.update_anim();
                let instances = rt.instances();
                assert_eq!(instances.len(), 2);
                for instance in instances {
                    let i = instance.fighter.0;
                    let fighter = rt.assets[i].as_ref().unwrap();
                    let sole = instance.transform.transform_point3(Vec3::Y * fighter.feet_y);
                    let unlifted = rt.poses[i].as_ref().map_or(0.0, |p| p.root.position.y + fighter.feet_y);
                    let lift = sole.y as f64 - unlifted as f64;
                    checked += 1;
                    if lift.abs() > 0.002 {
                        failures.push(format!(
                            "{arena} x={x:.2} z={z:.2}: painted lift {lift:+.4} m (must seat on the Y=0 plane)"
                        ));
                    }
                }
            }
        }
    }
    println!("painted seating: {checked} samples over {arenas} arenas, 2 mm gate");
    assert_eq!(checked, arenas * 12);
    assert!(failures.is_empty(), "painted seating regressions:\n{}", failures.join("\n"));
}
