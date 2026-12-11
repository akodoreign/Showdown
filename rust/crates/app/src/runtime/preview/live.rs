//! Incremental, window-friendly adapter over the same preview IDs and fixtures.
use super::*;
use playback::Playback;
use rokugan_anim::library::MotionClip;
use std::sync::Arc;

pub(crate) fn dummy_id(id: &str) -> &'static str {
    playback::dummy(id)
}

pub(crate) fn validate_clips(
    root: &Path,
    def: &'static FighterDef,
    keys: &[String],
) -> Result<(), String> {
    let lib =
        MotionLibrary::open(crate::motion_root(root)).unwrap_or_else(|_| MotionLibrary::empty());
    let catalog = Catalog::new(def, lib.manifest());
    for key in keys {
        catalog.resolve(key)?;
    }
    Ok(())
}

pub(crate) struct LiveClip {
    source: Source,
    sampled: bool,
}

enum Source {
    Fight(Playback),
    Take {
        clip: Arc<MotionClip>,
        idle: Arc<MotionClip>,
        tick: u32,
    },
}

impl LiveClip {
    pub(crate) fn begin(
        rt: &mut MatchRuntime,
        key: &str,
        hooks: &mut impl MatchHooks,
    ) -> Result<Self, String> {
        let def = rt.m.f[0].def;
        for c in rt.ctrls.iter_mut().flatten() {
            c.reset_playback();
        }
        let manifest = rt.ctrls[0]
            .as_ref()
            .map(|c| c.library().manifest().clone())
            .unwrap_or_else(|| MotionLibrary::empty().manifest().clone());
        let catalog = Catalog::new(def, &manifest);
        let (_, cue) = catalog.resolve(key)?;
        let source = if let Cue::Take(folder) = cue {
            let [subject, dummy] = &mut rt.ctrls;
            let clip = subject
                .as_mut()
                .ok_or("subject rig unavailable")?
                .library_mut()
                .clip(folder, def.id)
                .map_err(|e| e.to_string())?;
            let idle = dummy
                .as_mut()
                .and_then(|c| c.scene_clip(None))
                .ok_or("dummy idle unavailable")?;
            let mut hud = HudState::default();
            let mut counts = Counts::default();
            let mut quiet = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
            rt.m = Match::new(
                &mut quiet,
                MatchOpts {
                    cpu1: false,
                    cpu2: false,
                    ..MatchOpts::new(def.id, dummy_id(def.id), 0x8765)
                },
            );
            rt.m.phase = "fight";
            for (i, f) in rt.m.f.iter_mut().enumerate() {
                f.facing = if i == 0 { 1. } else { -1. };
                f.x = -2.2 * f.facing;
                f.to_neutral();
            }
            Source::Take {
                clip,
                idle,
                tick: 0,
            }
        } else {
            let ticks = rt.ctrls[0]
                .as_mut()
                .and_then(|c| c.scene_clip(None))
                .map_or(150, |c| (c.duration * 60.).round().max(1.) as u32);
            Source::Fight(playback::begin(
                rt,
                def,
                Facing::Right,
                cue,
                ticks,
                hooks,
                |rt| {
                    rt.update_anim();
                    Ok(())
                },
            )?)
        };
        Ok(Self {
            source,
            sampled: false,
        })
    }

    /// Sample at 60 Hz. The render path sees the same match state as the pose.
    /// Returns false after the animation interval, leaving a settled pose.
    pub(crate) fn tick(
        &mut self,
        rt: &mut MatchRuntime,
        hooks: &mut impl MatchHooks,
    ) -> Result<bool, String> {
        let active = match &mut self.source {
            Source::Fight(play) => {
                if self.sampled {
                    play.advance(rt, hooks);
                }
                let active = play.active(rt)?;
                rt.update_anim();
                active
            }
            Source::Take { clip, idle, tick } => {
                let t = *tick as f32 / 60.;
                if t > clip.duration && *tick > 0 {
                    return Ok(false);
                }
                for (side, record, sec) in
                    [(0, &**clip, t), (1, &**idle, t % idle.duration.max(0.001))]
                {
                    let f = &rt.m.f[side];
                    rt.poses[side] = rt.ctrls[side]
                        .as_mut()
                        .expect("raw fixture bound both rigs")
                        .clip_pose_at(record, sec, Vec3::X * f.x as f32, f.facing as f32);
                }
                *tick += 1;
                true
            }
        };
        self.sampled = true;
        Ok(active)
    }
}
