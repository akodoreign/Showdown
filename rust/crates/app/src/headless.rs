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
        training: Training::Off,
        renderer: renderer.as_mut(),
        aspect: cli.width.max(16) as f32 / cli.height.max(16) as f32,
    };
    let mut rt = MatchRuntime::start(
        params,
        &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0),
    )?;

    let target = cli.smoke_frames.unwrap_or(600);
    let mut ticks: u64 = 0;
    while ticks < target {
        rt.tick(
            &mut NullInput,
            &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, ticks + 1),
        );
        ticks += 1;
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

    let mut png = None;
    if let (Some(r), Some(path)) = (renderer.as_mut(), cli.png.as_ref()) {
        let camera = rt.smoke_camera(r.aspect());
        let instances = rt.instances();
        let scene = rt.scene(camera, &instances, ticks as f32 / 60.0);
        match r.render_to_png_with_steppe(&scene, path, rt.steppe_frame().as_ref()) {
            Ok(img) => {
                png = Some(path.clone());
                notes.push(format!("png {}x{}", img.width, img.height));
            }
            Err(e) => notes.push(format!("png render failed: {e}")),
        }
    }

    Ok(SmokeReport {
        ticks,
        frames: target,
        over: rt.over(),
        phase: rt.m.phase.to_string(),
        hp: [rt.m.f[0].hp, rt.m.f[1].hp],
        wins: [rt.m.f[0].wins, rt.m.f[1].wins],
        counts,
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
