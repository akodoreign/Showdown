//! Headless parity gallery. Bout instances and smoke PNG readback with the stock
//! JS fight camera composition. No window, AI, wardrobe override or audio device.
use super::*;
use crate::hooks::{Counts, HudState, TickHooks};
use rokugan_sim::{data::ROSTER, model::FighterDef};
use std::{fs, path::PathBuf};
mod catalog;
mod playback;
mod live;
pub(crate) use live::{LiveClip, dummy_id, validate_clips};
mod weapons;
pub use catalog::Request;
pub use weapons::capture_from_args;
use catalog::{Catalog, Cue, Facing};
const ASPECT: f32 = 1280. / 720.;
fn stage(
    root: &Path,
    def: &'static FighterDef,
    r: Option<&mut Renderer>,
) -> Result<MatchRuntime, String> {
    MatchRuntime::start(
        StartParams {
            root,
            motion_root: &crate::motion_root(root),
            fighters: [def.id.into(), playback::dummy(def.id).into()],
            arena: Some("kakita_garden"),
            stage_mode: StageMode::Painted,
            seed: 0x8765,
            difficulty: 0.,
            cpu: [false, false],
            training: Training::Off,
            renderer: r,
            aspect: ASPECT,
        },
        &mut TickHooks::<kira::DefaultBackend>::new(
            None,
            &mut HudState::default(),
            &mut Counts::default(),
            0,
        ),
    )
}
fn filename(idx: u32) -> String {
    format!("frame_{idx:04}.png")
}
fn phase(i: u32, n: u32) -> f64 {
    i as f64 / n.saturating_sub(1).max(1) as f64
}
fn frame_slots(n: u32, last: u32) -> Vec<u32> {
    (0..n)
        .map(|i| (phase(i, n) * last as f64).round() as u32)
        .collect()
}
fn path_for(base: &Path, id: &str, f: Facing, key: &str) -> PathBuf {
    base.join(id).join(f.label()).join(key)
}

/// A complete directory is published in one rename. Never mix old and new samples.
fn publish(dir: &Path, write: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let io = |e: std::io::Error| format!("{}: {e}", dir.display());
    if dir.exists() {
        return Err(format!(
            "strip already exists: {} (choose a fresh output root)",
            dir.display()
        ));
    }
    let parent = dir.parent().ok_or("no strip parent")?;
    fs::create_dir_all(parent).map_err(io)?;
    let temp = parent.join(format!(
        ".partial-{}-{}",
        std::process::id(),
        dir.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir(&temp).map_err(io)?;
    let result = write(&temp).and_then(|()| fs::rename(&temp, dir).map_err(io));
    if result.is_err() {
        let _ = fs::remove_dir_all(temp);
    }
    result
}

// Match already advances the JS camera pan, depth and zoom every simulation tick.
// Only the vertical filters/lens are presentation-only (js/game.js::render).
struct GalleryView {
    eye_y: f32,
    aim_y: f32,
}
impl GalleryView {
    fn new() -> Self {
        Self {
            eye_y: 1.7,
            aim_y: 1.15,
        }
    }
    fn tick(&mut self, m: &Match) {
        let air = m.f[0].y.max(m.f[1].y) as f32;
        let lean = if m.phase == "ko" && m.ko_loser.is_some() && m.pf < 110. {
            (m.pf as f32 / 25.).min(1.) * 0.25
        } else {
            0.
        };
        self.eye_y += (1.7 + air * 0.68 - lean - self.eye_y) * 0.1;
        self.aim_y += (1.15 + air * 0.73 - lean - self.aim_y) * 0.23;
    }
    fn camera(&self, x: f32, depth: f32, distance: f32) -> Camera {
        Camera {
            eye: Vec3::new(x, self.eye_y, depth + distance),
            target: Vec3::new(x, self.aim_y, depth),
            fov_y: 36f32.to_radians(),
            lens_shift: -0.38,
            ..Camera::default()
        }
    }
    fn fight(&self, m: &Match) -> Camera {
        self.camera(
            m.cam_x as f32,
            m.cam_depth as f32,
            (m.cam_z * (1. - 0.07 * m.punch)) as f32,
        )
    }
}

fn strip(
    rt: &mut MatchRuntime,
    def: &'static FighterDef,
    face: Facing,
    cue: &Cue,
    n: u32,
    mut capture: impl FnMut(&MatchRuntime, u32, f32, Camera) -> Result<(), String>,
) -> Result<(), String> {
    for ctrl in &mut rt.ctrls {
        ctrl.as_mut().ok_or("missing bound actor")?.reset_playback();
    }
    if let Cue::Take(folder) = cue {
        for (i, f) in rt.m.f.iter_mut().enumerate() {
            f.facing = if i == 0 { face.sign() } else { -face.sign() };
            f.x = -2.2 * f.facing;
            f.y = 0.;
            f.z = 0.;
        }
        let [subject, other] = &mut rt.ctrls;
        let c = subject.as_mut().unwrap();
        let clip = c
            .library_mut()
            .clip(folder, def.id)
            .map_err(|e| e.to_string())?;
        let d = other.as_mut().unwrap();
        let idle = d.scene_clip(None).ok_or("dummy idle take missing")?;
        for i in 0..n {
            let t = phase(i, n) as f32 * clip.duration;
            for (side, record, sec) in [(0, &clip, t), (1, &idle, 0.)] {
                let f = &rt.m.f[side];
                rt.poses[side] = rt.ctrls[side].as_mut().unwrap().clip_pose_at(
                    record,
                    sec,
                    Vec3::X * f.x as f32,
                    f.facing as f32,
                );
            }
            // A root-in-place audition uses the settled stock 4.4-unit spacing.
            capture(
                rt,
                i,
                t,
                GalleryView::new().camera(0., 0., (6.3 + 2.2 * 0.7) * 2.),
            )?;
        }
    } else {
        let idle_ticks = rt.ctrls[0]
            .as_mut()
            .and_then(|c| c.scene_clip(None))
            .map_or(150, |c| (c.duration * 60.).round().max(1.) as u32);
        let length = playback::play(rt, def, face, cue, idle_ticks, |_, _| Ok(()))?;
        let slots = frame_slots(n, length - 1);
        let mut next = 0;
        let mut view = GalleryView::new();
        playback::play(rt, def, face, cue, idle_ticks, |rt, tick| {
            view.tick(&rt.m);
            rt.update_anim();
            if let Some(tick) = tick {
                while slots.get(next) == Some(&tick) {
                    capture(rt, next as u32, tick as f32 / 60., view.fight(&rt.m))?;
                    next += 1;
                }
            }
            Ok(())
        })?;
        if next != slots.len() {
            return Err("preview replay did not reach every frame".into());
        }
    }
    Ok(())
}

pub fn run(req: &Request) -> Result<u64, String> {
    let root = crate::app_root().ok_or("set ROKUGAN_ROOT to an asset tree")?;
    let lib = MotionLibrary::open(crate::motion_root(&root)).map_err(|e| e.to_string())?;
    let mut count = 0;
    for def in &ROSTER {
        if req.one.as_ref().is_some_and(|(id, _)| id != def.id) {
            continue;
        }
        let catalog = Catalog::new(def, lib.manifest());
        let jobs: Vec<_> = match &req.one {
            Some((_, key)) => vec![catalog.resolve(key)?],
            None => catalog
                .grid
                .iter()
                .filter(|(_, c)| !matches!(c, Cue::Take(_)))
                .collect(),
        };
        // Drop the device and its uploads at actor boundaries: no roster-sized GPU cache.
        let mut renderer =
            Renderer::headless(1280, 720).map_err(|e| format!("headless renderer: {e}"))?;
        renderer.shadows = std::env::var_os("ROKUGAN_NO_SHADOWS").is_none();
        let mut rt = stage(&root, def, Some(&mut renderer))?;
        if rt.rid.iter().any(Option::is_none) {
            return Err(format!("{}: actor upload failed", def.id));
        }
        for &face in &req.facing {
            for &(key, cue) in &jobs {
                if key.is_empty()
                    || !key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err(format!("unsafe clip component {key:?}"));
                }
                let dir = path_for(&req.png_dir, def.id, face, key);
                publish(&dir, |tmp| {
                    let mut frames = Vec::with_capacity(req.frames as usize);
                    strip(&mut rt, def, face, cue, req.frames, |rt, i, t, camera| {
                        if !rt
                            .poses
                            .iter()
                            .all(|p| p.as_ref().is_some_and(PoseFrame::is_finite))
                        {
                            return Err("missing or non-finite preview pose".into());
                        }
                        let (instances, _) = rt.render_instances();
                        let scene = rt.scene(camera, &instances, t);
                        renderer
                            .render_to_png(&scene, &tmp.join(filename(i)))
                            .map_err(|e| e.to_string())?;
                        let raw = matches!(cue, Cue::Take(_));
                        let f = &rt.m.f[0];
                        let sel = rt.ctrls[0].as_ref().unwrap().selection();
                        frames.push(serde_json::json!({
                            "file":filename(i), "seconds":t, "world":[f.x,f.y,f.z], "facing":f.facing,
                            "state":if raw { "audition" } else { f.state.as_str() },
                            "move_frame":(!raw && f.move_.is_some()).then_some(f.mf),
                            "source":rt.poses[0].as_ref().unwrap().clip,
                            "clip_seconds":if raw {t} else {sel.clip_time}, "gap":!raw && sel.gap,
                            "note":if raw {""} else {sel.note}
                        }));
                        Ok(())
                    })?;
                    let receipt = serde_json::json!({"fighter":def.id,"dummy":rt.fighters[1],"clip":key,
                        "initial_facing":face.label(),"size":[1280,720],"stage":"kakita_garden","frames":frames});
                    fs::write(tmp.join("strip.json"), serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())
                })
                .map_err(|e| format!("{}: {e}", dir.display()))?;
                count += req.frames as u64;
            }
        }
    }
    Ok(count)
}
#[cfg(test)]
mod tests;
