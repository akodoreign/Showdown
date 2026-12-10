//! Headless GPU reproduction of the native Tomb fixture QA notes
//! (C:/Users/akodo/Showdown-QA/iuchiban-tomb-d4fa67c/TOMB-GPU-QA.md, five visual
//! items triaged at 9ed1754).
//!
//! Why this exists: the d4fa67c fixture drove `GameApp` in a window and captured
//! via PrintWindow. The raw GPU readback was pixel-identical to the window at the
//! seam rows, so the same frames can be reproduced headless through the
//! production path — `BossBout` + `MatchRuntime::start_inner` with a real
//! `Renderer::headless` — and the 3D pass below mirrors `game.rs::draw` exactly
//! (tell camera kick, boss tint/flash, blood mist). egui overlay is excluded by
//! design; every note under triage lives in the GPU frame.
//!
//! Run (exclusive GPU slot; writes evidence PNGs + trace.txt into TOMB_QA_DIR):
//! ```text
//! TOMB_QA_DIR=C:/path/to/out cargo test --locked --offline -p rokugan-app \
//!     --release tomb_fixture_gpu_qa_markers -- --ignored --nocapture
//! ```
//!
//! Marker semantics follow the QA report: mirror idle, true-form tell (camera
//! kick peak), morph completion (post-morph lockout), Heartless Grasp hold,
//! Blood Script with a live sim projectile, Box of Faces. The loop advances the
//! fight camera once per tick at dt=1/60 exactly like a steady 60 fps window, so
//! smoothing matches the fixture's frame-for-frame camera history.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use glam::{Vec2, Vec3};
use rokugan_render::{Camera, Renderer, TextureImage};
use rokugan_sim::{
    fighter::State,
    input::{InputSource, RawPad},
    matchsim::Training,
};
use rokugan_story::{content::BOSS_STAGE, iuchiban::{ActiveForm, BossSetup}};

use crate::boss::BossBout;
use crate::hooks::{Counts, HudState, TickHooks};
use crate::runtime::{MatchRuntime, StageMode, StartParams};
use crate::{app_root, motion_root};

const W: u32 = 1920;
const H: u32 = 1080;
const ASPECT: f32 = W as f32 / H as f32;
const DT: f32 = 1.0 / 60.0;
/// Hard cap on the driven bout (~50 s of sim). Deterministic inputs, so a marker
/// that does not land inside the cap is a harness or production regression.
const MAX_TICKS: u64 = 3000;

/// Marker bits into `done`: mirror idle, tell, morph complete, grasp, blood
/// script, box of faces — the six QA contact-sheet frames.
const MIRROR: usize = 0;
const TELL: usize = 1;
const COMPLETE: usize = 2;
const GRASP: usize = 3;
const BLOOD: usize = 4;
const BOX: usize = 5;

struct Neutral;
impl InputSource for Neutral {
    fn pressed(&mut self, _: i32, _: &str) -> bool {
        false
    }
    fn cur(&mut self, _: i32) -> RawPad {
        RawPad::default()
    }
}

/// The tell push as FIXED (QA note 2), mirrored from `game.rs::draw`: a pure
/// rigid truck of eye+target. The d4fa67c formula pulled `target` toward the
/// boss's feet, tilting the optical axis down until both heads left the top of
/// frame at peak kick (measured head y -0.013 vs 0.335 without). Before/after
/// evidence: the OLD-formula frames live in the `before` dir.
fn apply_tell_kick_new(camera: &mut Camera, kick: f32) {
    let push = Vec3::new(kick * 0.15, kick * 0.09, 0.0);
    camera.eye += push;
    camera.target += push;
}

fn fmt_pt(p: Option<Vec2>) -> String {
    p.map(|v| format!("({:.4},{:.4})", v.x, v.y))
        .unwrap_or_else(|| "behind".into())
}

/// Row-mean colour jumps across the left/right quarter columns only, so fighter
/// silhouettes and HUD-free backdrop edges are compared row to row. A hard
/// texture/geometry seam shows as a multi-level jump over 1-4 rows; a painted
/// gradient stays low everywhere.
fn side_seam_scan(img: &TextureImage) -> Vec<(u32, f32)> {
    let (w, h) = (img.width as usize, img.height as usize);
    let arm_end = w / 4;
    let arm_start = w - w / 4;
    let mut prev: Option<([f64; 3], usize)> = None;
    let mut jumps = Vec::new();
    for y in 40..h.saturating_sub(40) {
        let mut sums = [0f64; 3];
        let mut n = 0usize;
        for x in 0..w {
            if x >= arm_end && x < arm_start {
                continue;
            }
            let p = (y * w + x) * 4;
            sums[0] += img.rgba[p] as f64;
            sums[1] += img.rgba[p + 1] as f64;
            sums[2] += img.rgba[p + 2] as f64;
            n += 1;
        }
        let avg = [sums[0] / n as f64, sums[1] / n as f64, sums[2] / n as f64];
        if let Some((pa, py)) = prev {
            let jump = avg
                .iter()
                .zip(pa)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f64, f64::max) as f32;
            jumps.push((py as u32 + 1, jump));
        }
        prev = Some((avg, y));
    }
    jumps.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    jumps.truncate(3);
    jumps
}

/// One evidence frame: mirrors `game.rs::draw`'s 3D pass (kick -> tint/flash ->
/// mist -> scene -> render -> readback), saves the PNG, and measures what the QA
/// notes argue about (head/foot screen positions, backdrop seam strength).
#[allow(clippy::too_many_arguments)]
fn capture(
    rt: &MatchRuntime,
    renderer: &mut Renderer,
    mut camera: Camera,
    kick: f32,
    form: ActiveForm,
    label: &str,
    tick: u64,
    out: &Path,
    shadows: bool,
    log: &mut impl Write,
) {
    let aspect = renderer.aspect();
    let frames = rt.fighter_frames();
    let pre_head = [
        camera.project(frames[0].position + Vec3::Y * frames[0].height, aspect),
        camera.project(frames[1].position + Vec3::Y * frames[1].height, aspect),
    ];

    // The tell push, applied exactly where the window applies it.
    apply_tell_kick_new(&mut camera, kick);

    let post_head = [
        camera.project(frames[0].position + Vec3::Y * frames[0].height, aspect),
        camera.project(frames[1].position + Vec3::Y * frames[1].height, aspect),
    ];
    let post_feet = [
        camera.project(frames[0].position, aspect),
        camera.project(frames[1].position, aspect),
    ];

    // game.rs:557-574 — mist + boss tint/flash.
    let mut instances = rt.instances();
    // Grounding probe (QA note 3): world-space skinned extents of side 0, from
    // the exact transform+palette the GPU drew — proves whether posed geometry
    // sinks below the floor plane that occludes it.
    if let (Some(a), Some(inst)) = (&rt.assets[0], instances.first()) {
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for v in &a.vertices {
            let base = Vec3::from_array(v.position);
            let mut pos = Vec3::ZERO;
            for (&j, &w) in v.joints.iter().zip(v.weights.iter()) {
                if w > 0.0 {
                    pos += inst.palette[j as usize].transform_point3(base) * w;
                }
            }
            let wp = inst.transform.transform_point3(pos);
            lo = lo.min(wp.y);
            hi = hi.max(wp.y);
        }
        let f0 = &rt.m.f[0];
        writeln!(
            log,
            "  geo[0] label={label} min_y={lo:.4} max_y={hi:.4} fy={:.4} state={:?} sf={:.1}",
            f0.y, f0.state, f0.sf
        )
        .unwrap();
    }
    // QA note 5 probe: posed true-form vertices near the outstretched (left)
    // hand at morph completion. Bind-space probes came back mirror-symmetric
    // with no stray geometry, so a needle that only exists when posed is a
    // donor-transfer/weighting artifact; print the farthest posed verts and
    // their joint weights to name the culprit bone.
    if label == "03_morph_complete" && let Some(inst) = instances.last() {
        if let Ok(tf) = rokugan_render::assets::FighterAsset::load_iuchiban_true_form(&app_root().unwrap()) {
            if let Some(hi) = tf.rig.bone_index("LeftHand") {
                // palette maps bind-space -> posed model space, so the posed bone
                // origin is the BIND joint position pushed through it (transforming
                // the zero vector instead gives the inverse-bind garbage).
                let hb = tf.rig.bones[hi].world.w_axis.truncate();
                let hand = inst.transform.transform_point3(inst.palette[hi].transform_point3(hb));
                let mut near: Vec<(f32, usize)> = Vec::new();
                for (vi, v) in tf.vertices.iter().enumerate() {
                    let base = Vec3::from_array(v.position);
                    let mut pos = Vec3::ZERO;
                    for (&j, &w) in v.joints.iter().zip(v.weights.iter()) {
                        if w > 0.0 {
                            pos += inst.palette[j as usize].transform_point3(base) * w;
                        }
                    }
                    let wp = inst.transform.transform_point3(pos);
                    let d = (wp - hand).length();
                    if d < 0.5 {
                        near.push((d, vi));
                    }
                }
                near.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
                writeln!(log, "  tf_hand origin=({:.3},{:.3},{:.3}) verts<0.5m={}", hand.x, hand.y, hand.z, near.len()).unwrap();
                for &(d, vi) in near.iter().take(6) {
                    let v = &tf.vertices[vi];
                    let wz: Vec<String> = v.joints.iter().zip(v.weights.iter())
                        .filter(|&(_, &w)| w > 0.01)
                        .map(|(&j, &w)| format!("{}:{:.2}", tf.rig.bones[j as usize].canonical, w))
                        .collect();
                    writeln!(log, "    d={d:.3} v{vi} joints: {}", wz.join(" ")).unwrap();
                }
            }
        }
    }
    let mut blood_mist = None;
    if form == ActiveForm::TrueForm && rt.shows_true_form() {
        blood_mist = Some(frames[1].position);
    }
    if (rt.shows_true_form() || rt.rid[1].is_some())
        && let Some(body) = instances.last_mut()
    {
        body.tint = match form {
            ActiveForm::Stolen { .. } => Vec3::new(1.15, 0.66, 0.68),
            ActiveForm::Mirror => Vec3::new(0.70, 0.79, 1.20),
            ActiveForm::TrueForm if rt.shows_true_form() => Vec3::ONE,
            ActiveForm::TrueForm => Vec3::new(1.35, 0.38, 0.46),
        };
        body.flash = kick * 0.65;
    }

    let scene = rt.scene(camera, &instances, tick as f32 / 60.0);
    renderer.shadows = shadows;
    renderer
        .render_with_blood_mist(&scene, blood_mist)
        .unwrap_or_else(|e| panic!("render {label}: {e}"));
    let img = renderer.read_pixels().unwrap_or_else(|e| panic!("readback {label}: {e}"));
    renderer.shadows = true;

    let path = out.join(format!("{label}.png"));
    image::save_buffer_with_format(
        &path,
        &img.rgba,
        img.width,
        img.height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .unwrap_or_else(|e| panic!("save {}: {e}", path.display()));

    let seams = side_seam_scan(&img);
    writeln!(
        log,
        "capture tick={tick} label={label} kick={kick:.3} png={} \
         pre_head=[{}, {}] post_head=[{}, {}] post_feet=[{}, {}] \
         seams={:?}",
        path.display(),
        fmt_pt(pre_head[0]),
        fmt_pt(pre_head[1]),
        fmt_pt(post_head[0]),
        fmt_pt(post_head[1]),
        fmt_pt(post_feet[0]),
        fmt_pt(post_feet[1]),
        seams,
    )
    .unwrap();
}

#[test]
#[ignore = "GPU pixel QA fixture; needs the exclusive GPU slot and TOMB_QA_DIR set"]
fn tomb_fixture_gpu_qa_markers() {
    let out: PathBuf = std::env::var_os("TOMB_QA_DIR")
        .expect("set TOMB_QA_DIR to an absolute evidence dir (C:/...)")
        .into();
    std::fs::create_dir_all(&out).unwrap_or_else(|e| panic!("create {}: {e}", out.display()));
    let trace_path = out.join("trace.txt");
    let mut log = BufWriter::new(File::create(&trace_path).expect("create trace.txt"));

    let root = app_root().expect("app_root");
    let motion = motion_root(&root);
    let run = rokugan_story::bracket::run_for("natsuko").unwrap();
    let setup = BossSetup::for_run(run);

    let mut renderer = Renderer::headless(W, H)
        .unwrap_or_else(|e| panic!("headless renderer (GPU slot free?): {e}"));
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);

    let mut rt = MatchRuntime::start_inner(
        StartParams {
            root: &root,
            motion_root: &motion,
            fighters: [run.player.into(), run.final_opponent().into()],
            arena: Some(BOSS_STAGE),
            stage_mode: StageMode::default(),
            seed: 7,
            difficulty: 2.0,
            cpu: [false, true],
            training: Training::Off,
            renderer: Some(&mut renderer),
            aspect: ASPECT,
        },
        &mut hooks,
        Some(&setup),
        None,
    )
    .expect("start_inner with boss setup + renderer");

    let mut bout = BossBout::new(run);
    rt.m.phase = "fight";
    rt.m.f[0].to_neutral();
    rt.m.f[1].to_neutral();
    // Fixture vitals: 900/1600 lands the mirror tell on the first clean
    // boundary; 470/1600 (29.4% <= 30%) is injected at the mirror capture to
    // start the true-form tell, exactly like apply_fixture.py.
    rt.m.f[1].hp = 900.0;
    rt.m.ai = [None, None];
    let (mut tl, mut tr) = (-0.85f64, 0.85f64);

    // Marker bits: see the MIRROR..BOX constants.
    let mut done = [false; 6];
    let mut last_serial = rt.m.f[1].move_serial;
    let mut grasp_tick: Option<u64> = None;
    let mut grasp_landed = false;
    let mut tick = 0u64;
    writeln!(log, "adapter={} samples={}", renderer.adapter_description(), renderer.msaa_samples()).unwrap();

    while tick < MAX_TICKS && !done.iter().all(|&d| d) {
        tick += 1;
        // Grasp needs TWO range gates: next_cast allows dx <= GRASP_RANGE
        // (1.12), but catch_grasp only connects for a defender gap in the
        // exclusive window (0, 0.95) along the attacker's facing — so close in
        // to dx=0.8 once the true form has landed, like the fixture did.
        if done[COMPLETE] && tl == -0.85 {
            tl = -0.4;
            tr = 0.4;
        }
        if rt.m.f[0].state == State::Idle && rt.m.f[1].state == State::Idle {
            rt.m.f[0].x = tl;
            rt.m.f[0].z = 0.0;
            rt.m.f[1].x = tr;
            rt.m.f[1].z = 0.0;
        }
        // Keep the probe alive (boss.rs replay-test pattern) and feed the box.
        rt.m.f[0].hp = 2000.0;
        if done[BLOOD] {
            rt.m.f[1].rage = 100.0;
            rt.m.f[1].rage_t = 600.0;
        }

        bout.tick(&mut rt, &mut Neutral, &mut hooks);
        // One camera advance per tick at fixed dt: the steady-60fps window rate.
        let camera = rt.update_camera(ASPECT, DT);

        if rt.m.f[1].move_serial != last_serial {
            last_serial = rt.m.f[1].move_serial;
            writeln!(
                log,
                "tick={tick} cast_start name={:?} mf={:.0}",
                rt.m.f[1].move_.as_ref().map(|m| m.name),
                rt.m.f[1].mf
            )
            .unwrap();
        }

        let form = bout.form();
        let tele = bout.telegraphing();
        let state_log = format!(
            "tick={tick} form={form:?} tele={tele} kick={:.3} lock={} \
             states=[{:?},{:?}] pos=[{:.3},{:.3}] cast={:?} mf={:.0}",
            bout.kick(),
            bout.lock_action(),
            rt.m.f[0].state,
            rt.m.f[1].state,
            rt.m.f[0].x,
            rt.m.f[1].x,
            rt.m.f[1].move_.as_ref().map(|m| m.name),
            rt.m.f[1].mf,
        );

        // 01 — mirror idle: the first-morph tell has landed, nothing pending.
        if !done[MIRROR] && form == ActiveForm::Mirror && !tele {
            capture(&rt, &mut renderer, camera, 0.0, form, "01_mirror_idle", tick, &out, true, &mut log);
            writeln!(log, "{state_log}").unwrap();
            done[MIRROR] = true;
            rt.m.f[1].hp = 470.0; // true-form threshold (29.4% <= 30%)
        }
        // 02 — true-form tell at kick peak: render with and without the push so
        // the camera's contribution is isolated in one place.
        if done[MIRROR] && !done[TELL] && tele && form == ActiveForm::Mirror && bout.kick() > 0.99 {
            capture(&rt, &mut renderer, camera, bout.kick(), form, "02_tell_push", tick, &out, true, &mut log);
            capture(&rt, &mut renderer, camera, 0.0, form, "02_tell_nokick", tick, &out, true, &mut log);
            done[TELL] = true;
        }
        // 03 — morph completion inside the post-morph lockout (QA frame 03).
        if !done[COMPLETE] && form == ActiveForm::TrueForm && rt.shows_true_form() && !tele {
            assert!(bout.lock_action(), "completion capture must land in the lockout");
            assert_eq!(rt.instances().len(), 2, "both fighters render in true form");
            capture(&rt, &mut renderer, camera, 0.0, form, "03_morph_complete", tick, &out, true, &mut log);
            capture(&rt, &mut renderer, camera, 0.0, form, "03_morph_complete_noshadow", tick, &out, false, &mut log);
            done[COMPLETE] = true;
        }
        // 04 — Heartless Grasp. try_grasp fires on the startup frame (mf==18):
        // it is a DAMAGE grab that knocks the victim down and steals their rage
        // (the graspHold/Grasped machine belongs to roster 'throw' normals, not
        // this move). QA frame 04 was captured at "move frame 18", so mirror
        // that exactly, then capture again once the victim is visibly down.
        if rt.m.f[1].move_.as_ref().is_some_and(|m| m.name == "heartless_grasp") {
            if !done[GRASP] && rt.m.f[1].mf >= 18.0 {
                writeln!(log, "{state_log} grasp_gap={:.3}", (rt.m.f[0].x - rt.m.f[1].x) * rt.m.f[1].facing).unwrap();
                capture(&rt, &mut renderer, camera, 0.0, form, "04_heartless_grasp_mf18", tick, &out, true, &mut log);
                capture(&rt, &mut renderer, camera, 0.0, form, "04_heartless_grasp_mf18_noshadow", tick, &out, false, &mut log);
                done[GRASP] = true;
                grasp_tick = Some(tick);
            } else if !grasp_landed
                && grasp_tick.is_some_and(|t0| tick > t0 + 3)
                && matches!(rt.m.f[0].state, State::Knockdown | State::Down)
            {
                writeln!(log, "{state_log} grasp_landed").unwrap();
                capture(&rt, &mut renderer, camera, 0.0, form, "04b_grasp_landed", tick, &out, true, &mut log);
                grasp_landed = true;
            }
        }
        // 05 — Blood Script with a LIVE sim projectile (QA frame 05 / note 4):
        // proves the projectile exists at the captured frame while the renderer
        // has no channel that could draw it.
        if !done[BLOOD]
            && rt.m.f[1].move_.as_ref().is_some_and(|m| m.name == "blood_script")
            && rt.m.f[1].mf >= 21.0
            && !rt.m.projectiles.is_empty()
        {
            writeln!(log, "{state_log} projectiles={:?}", rt.m.projectiles).unwrap();
            capture(&rt, &mut renderer, camera, 0.0, form, "05_blood_script", tick, &out, true, &mut log);
            done[BLOOD] = true;
        }
        // 06 — Box of Faces (contact-sheet completeness; no defect was filed).
        if !done[BOX]
            && rt.m.f[1].move_.as_ref().is_some_and(|m| m.name == "box_of_faces")
            && rt.m.f[1].mf >= 27.0
        {
            capture(&rt, &mut renderer, camera, 0.0, form, "06_box_of_faces", tick, &out, true, &mut log);
            done[BOX] = true;
        }
    }

    // Every QA marker must have landed inside the deterministic budget.
    let names = ["mirror", "tell", "complete", "grasp", "blood_script", "box_of_faces"];
    let missing: Vec<&str> = done.iter().zip(names).filter(|&(&d, _)| !d).map(|(_, n)| n).collect();
    assert!(
        missing.is_empty(),
        "markers not reached within {MAX_TICKS} ticks: {missing:?} \
         (last state: tick={tick} form={:?} states=[{:?},{:?}] cast={:?})",
        bout.form(),
        rt.m.f[0].state,
        rt.m.f[1].state,
        rt.m.f[1].move_.as_ref().map(|m| m.name),
    );
    writeln!(log, "done ticks={tick} markers=all").unwrap();
    log.flush().unwrap();
    println!("tomb fixture evidence written to {}", out.display());
}