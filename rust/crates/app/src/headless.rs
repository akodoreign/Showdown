//! Headless smoke runner: N fixed sim ticks with no window, optional PNG of
//! the final frame. This is the CLI `--smoke-frames`/`--png` path; the
//! integration tests drive [`MatchRuntime`] directly for finer assertions.

use std::path::PathBuf;

use rokugan_render::Renderer;
use rokugan_sim::matchsim::Training;

use crate::cli::Cli;
use crate::hooks::{Counts, HudState, TickHooks};
use crate::runtime::{MatchRuntime, NullInput, StartParams};
use crate::{app_root, motion_root};

/// What a smoke run did — printed by the executable and asserted in tests.
#[derive(Clone, Debug)]
pub struct SmokeReport {
    /// Fixed ticks actually executed.
    pub ticks: u64,
    /// Target from the CLI.
    pub frames: u64,
    /// Whether the bout concluded (KO/decision) before the cap.
    pub over: bool,
    pub phase: String,
    pub hp: [f64; 2],
    pub wins: [f64; 2],
    pub counts: Counts,
    /// World-space dojo overlay at the final tick (None for an ordinary bout).
    pub training_boxes: Option<Vec<rokugan_render::WireRect>>,
    /// PNG written (None when skipped: no `--png`, or no GPU).
    pub png: Option<PathBuf>,
    pub notes: Vec<String>,
}

impl SmokeReport {
    pub fn summary(&self) -> String {
        let mut s = format!(
            "smoke: {} ticks (target {}), over={}, phase={}, hp=[{:.1}, {:.1}], wins=[{}, {}]\n",
            self.ticks,
            self.frames,
            self.over,
            self.phase,
            self.hp[0],
            self.hp[1],
            self.wins[0] as i32,
            self.wins[1] as i32
        );
        s.push_str(&format!(
            "       events: voice={} sfx={} emit={} (hit={} block={} ko={} match_end={})\n",
            self.counts.voice,
            self.counts.sfx,
            self.counts.emit,
            self.counts.hit,
            self.counts.block,
            self.counts.ko,
            self.counts.match_end
        ));
        if let Some(boxes) = &self.training_boxes {
            s.push_str(&format!("       training: {} overlay boxes\n", boxes.len()));
        }
        if let Some(p) = &self.png {
            s.push_str(&format!("       png: {}\n", p.display()));
        }
        for n in &self.notes {
            s.push_str(&format!("       note: {n}\n"));
        }
        s
    }
}

/// Run the smoke bout described by `cli`. Never opens a window; opens no audio
/// device (events are counted only). A GPU is required solely for `--png` —
/// without `--png` this runs on any machine.
pub fn run_smoke(cli: &Cli) -> Result<SmokeReport, String> {
    let root = app_root().ok_or_else(|| "repo root not found (set ROKUGAN_ROOT)".to_string())?;
    let motion = motion_root(&root);
    let mut notes = Vec::new();

    // Default the stage to the first catalog arena so PNGs are representative;
    // an explicit `--arena` always wins.
    let default_arena: Option<&str> = rokugan_render::ARENAS.first().map(|d| d.id);
    let arena: Option<&str> = match &cli.arena {
        Some(a) if a.is_empty() => None,
        Some(a) => Some(a.as_str()),
        None => default_arena,
    };

    // The GPU is only needed for the PNG; skip constructing it otherwise so
    // the smoke path works on machines without an adapter.
    let mut renderer = match cli.png {
        Some(_) => Some(
            Renderer::headless(cli.width.max(16), cli.height.max(16))
                .map_err(|e| format!("headless renderer: {e}"))?,
        ),
        None => None,
    };

    if let Some(r) = renderer.as_mut() {
        notes.push(format!("adapter {}",r.adapter_description()));
        r.shadows = std::env::var_os("ROKUGAN_NO_SHADOWS").is_none();
    }

    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let params = StartParams {
        root: &root,
        motion_root: &motion,
        fighters: cli.fighters.clone(),
        arena,
        stage_mode: cli.stage_mode.unwrap_or_default(),
        seed: cli.seed,
        difficulty: cli.difficulty,
        cpu: [true, true],
        training: if cli.training { Training::Basic } else { Training::Off },
        renderer: renderer.as_mut(),
        aspect: cli.width.max(16) as f32 / cli.height.max(16) as f32,
    };
    let mut rt = MatchRuntime::start(
        params,
        &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0),
    )?;

    let target = cli.smoke_frames.unwrap_or(600);
    let mut ticks: u64 = 0;
    // Optional contact sheet from a single natural smoke replay. Reuse the
    // exact final-PNG camera, draw list and painted renderer at each beat.
    let strip = std::env::var_os("ROKUGAN_SMOKE_KAIU_STRIP").map(PathBuf::from);
    if let Some(dir) = &strip {
        if renderer.is_none() || arena != Some("kaiu_wall") || !dir.is_absolute() ||
            dir.read_dir().map_err(|e| e.to_string())?.next().is_some() {
            return Err("Kaiu strip needs --arena kaiu_wall, --png and an absolute empty directory".into());
        }
    }
    let trace = strip.is_some() || std::env::var_os("ROKUGAN_SMOKE_KAIU_TRACE").is_some();
    let mut captured = std::collections::BTreeSet::new();
    while ticks < target {
        rt.tick(
            &mut NullInput,
            &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, ticks + 1),
        );
        ticks += 1;
        if trace && let Some(f) = rt.kaiu_frame() && matches!(f.age, 0|18|36|45|54|100|144|168|191) && captured.insert(f.age) {
            notes.push(format!("kaiu tick={ticks} age={} right={}", f.age, f.right));
            if let (Some(dir), Some(r)) = (&strip, renderer.as_mut()) {
                let camera = rt.smoke_camera(r.aspect());
                let (bodies, _) = rt.render_instances();
                let mut scene = rt.scene(camera, &bodies, ticks as f32 / 60.0);
                r.render_to_png(&scene, &dir.join(format!("age-{:03}.png", f.age))).map_err(|e|e.to_string())?;
                // Same tick, same foreground. Turn off only this stage draw and its dust.
                scene.far_effects.hand = None;
                r.render_to_png(&scene, &dir.join(format!("without-{:03}.png", f.age))).map_err(|e|e.to_string())?;
            }
        }
        // Pose finiteness is part of the smoke contract: a NaN pose would mean
        // the anim seam broke silently.
        for i in 0..2 {
            if let Some(p) = rt.poses[i].as_ref() {
                if !p.is_finite() {
                    return Err(format!("non-finite pose side {i} at tick {ticks}"));
                }
            }
        }
        if rt.over() {
            break;
        }
    }

    // Headless witness only: `on` records the natural mix; `off` changes only
    // the uploaded color factor, not the runtime or selected replay tick.
    let dim_witness = match std::env::var("ROKUGAN_SMOKE_ARENA_DIM").as_deref() {
        Ok("on") => Some(true),
        Ok("off") => Some(false),
        Ok(_) => return Err("ROKUGAN_SMOKE_ARENA_DIM: expected on or off".into()),
        Err(_) => None,
    };
    if let Some(on) = dim_witness {
        notes.push(format!("arena dim: mode={} factor={:.9} freeze={} hitstop={} slow={} super_finish={}",
            if on { "on" } else { "off" }, if on { rt.arena_dim() } else { 0.0 },
            rt.m.freeze, rt.m.hitstop, rt.m.slow, rt.m.super_finish));
    }
    let mut png = None;
    if let (Some(r), Some(path)) = (renderer.as_mut(), cli.png.as_ref()) {
        let camera = rt.smoke_camera(r.aspect());
        let (instances, _) = rt.render_instances();
        let mut scene = rt.scene(camera, &instances, ticks as f32 / 60.0);
        if dim_witness == Some(false) { scene.environment.paint_dim = 0.0; }
        match r.render_to_png_with_steppe(&scene, path, rt.steppe_frame().as_ref()) {
            Ok(img) => {
                png = Some(path.clone());
                notes.push(format!("png {}x{}", img.width, img.height));
            }
            Err(e) => notes.push(format!("png render failed: {e}")),
        }
    }

    // Sample the debug display only after the last tick; no render or input
    // is needed, and enabling boxes cannot affect the simulated bout.
    let training_boxes = if let Some(train) = rt.m.train.as_mut() {
        train.boxes = true;
        Some(rt.training_boxes())
    } else {
        None
    };
    Ok(SmokeReport {
        ticks,
        frames: target,
        over: rt.over(),
        phase: rt.m.phase.to_string(),
        hp: [rt.m.f[0].hp, rt.m.f[1].hp],
        wins: [rt.m.f[0].wins, rt.m.f[1].wins],
        counts,
        training_boxes,
        png,
        notes,
    })
}

/// True when the repo root looks usable (art + assets present). Tests skip
/// gracefully rather than fail on a bare checkout.
pub fn smoke_ready() -> bool {
    app_root().is_some_and(|r| r.join("assets").join("arenas").is_dir() && r.join("art").join("True3d").is_dir())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use glam::Vec3;
    use rokugan_render::{FightCamera, Framing, frame_fighters};

    use super::*;

    #[test]
    fn training_smoke_keeps_the_versus_log_until_training_rules_diverge() {
        let run = |training: &[&str]| {
            let args = ["--smoke-frames", "120", "--seed", "7", "--arena", ""];
            let cli = Cli::parse(args.iter().chain(training).map(|s| s.to_string())).unwrap();
            run_smoke(&cli).unwrap().summary()
        };
        let versus = run(&[]);
        assert_eq!(run(&["--training", "off"]), versus);
        let dojo = run(&["--training", "on"]);
        // The fight has started, but neither fighter has taken damage. Only
        // the dojo diagnostic line may differ; compare both sim lines verbatim.
        assert!(versus.contains("phase=fight"));
        assert_eq!(dojo, format!("{versus}       training: 2 overlay boxes\n"));
    }

    #[test]
    fn training_smoke_replays_contact_and_reports_finite_world_boxes() {
        let args = ["--smoke-frames", "600", "--seed", "1", "--arena", ""];
        let versus = run_smoke(&Cli::parse(args.map(str::to_owned)).unwrap()).unwrap();
        let cli = Cli::parse(args.into_iter().chain(["--training", "on"]).map(str::to_owned)).unwrap();
        let mut dojo = run_smoke(&cli).unwrap();
        let replay = run_smoke(&cli).unwrap();
        assert_eq!(dojo.summary(), replay.summary());
        assert_eq!(dojo.training_boxes, replay.training_boxes);
        let boxes = dojo.training_boxes.take().unwrap();
        assert_eq!(boxes.len(), 2);
        for b in boxes {
            assert!(b.z.is_finite());
            for (lo, hi) in b.min.into_iter().zip(b.max) {
                let extent = hi - lo;
                assert!(extent > 0.0 && extent < 4.0, "invalid world bounds: {b:?}");
            }
        }
        // This exchange includes damage and a block. Only P2's idle regen
        // changes the sim log here; do not mask any other field or event.
        assert!(dojo.counts.hit > 0 && dojo.counts.block > 0);
        assert!(dojo.hp[1] > versus.hp[1]);
        dojo.hp[1] = versus.hp[1];
        assert_eq!(dojo.summary(), versus.summary());
    }

    #[test]
    fn smoke_camera_frames_both_fighters_at_the_final_tick() {
        const ASPECT: f32 = 16.0 / 9.0;
        let no_assets = Path::new("/showdown-smoke-camera-test-no-assets");
        let mut rt = MatchRuntime::start(
            StartParams {
                root: no_assets,
                motion_root: no_assets,
                fighters: ["natsuko".into(), "sayo".into()],
                arena: None,
                stage_mode: Default::default(),
                seed: 7,
                difficulty: 2.0,
                cpu: [true, true],
                training: Training::Off,
                renderer: None,
                aspect: ASPECT,
            },
            &mut TickHooks::<kira::DefaultBackend>::new(
                None,
                &mut HudState::default(),
                &mut Counts::default(),
                0,
            ),
        )
        .unwrap();

        // Reproduce a spread, off-centre final frame without depending on
        // assets or CPU decisions. The neutral stage clamps the pan here.
        let framing = Framing::default();
        let mut spawn_camera = FightCamera::new(framing, &rt.fighter_frames(), ASPECT);
        rt.m.f[0].x = 2.0;
        rt.m.f[0].z = -0.8;
        rt.m.f[1].x = 6.6;
        rt.m.f[1].y = 0.8;
        rt.m.f[1].z = 0.8;
        let fighters = rt.fighter_frames();
        let goal = frame_fighters(&framing, &fighters, ASPECT).camera();
        assert!(goal.eye.x < (fighters[0].position.x + fighters[1].position.x) * 0.5);

        let old_camera = spawn_camera.update(&fighters, ASPECT, 1.0 / 60.0);
        assert!(old_camera.project(fighters[1].position, ASPECT).unwrap().x > 1.0);

        let camera = rt.smoke_camera(ASPECT);
        assert!(
            (camera.eye - goal.eye).length() < 1e-3,
            "eye {:?}, goal {:?}",
            camera.eye,
            goal.eye,
        );
        assert!((camera.lens_shift - goal.lens_shift).abs() < 1e-3);
        for f in fighters {
            for p in [f.position, f.position + Vec3::Y * f.height] {
                let screen = camera.project(p, ASPECT).unwrap();
                assert!(
                    (0.0..=1.0).contains(&screen.x) && (0.0..=1.0).contains(&screen.y),
                    "off-screen: {screen}",
                );
            }
        }
    }
}
