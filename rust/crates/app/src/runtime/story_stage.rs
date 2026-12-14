//! Presentation-only actors: same GLBs, clip sampler, stage uploader and frame scene as a bout.
//! Never create a Match, advance an AI, play an intro bark, or debit a session seed.
use super::*;
use crate::story::{SceneFrame, StoryScene};
use rokugan_anim::library::MotionClip;
use rokugan_story::model::{CameraCue, Speaker};
use std::{rc::Rc, sync::Arc};

struct Actor {
    asset: FighterAsset,
    handle: Option<FighterId>,
    tint: Vec3,
    ctrl: Option<AnimationController>,
    // Cache failures too: don't retry reading a missing record on every redraw.
    clips: HashMap<Option<&'static str>, Option<Arc<MotionClip>>>,
}

struct Sample {
    transform: Mat4,
    palette: Vec<Mat4>,
    #[cfg(test)]
    clip: Option<String>,
}

impl Actor {
    fn load(root: &Path, speaker: Speaker) -> Result<Self, String> {
        let (body, tint) = match speaker {
            Speaker::Fighter(rokugan_story::roster::IUCHIBAN_ID) => {
                ("shogen", Vec3::new(0.29, 0.12, 0.19))
            }
            Speaker::Fighter(id) => (id, Vec3::ONE),
            Speaker::Npc("Mother" | "Norie" | "Old woman" | "All of the Mitsues") => {
                ("mitsue", Vec3::new(0.20, 0.19, 0.28))
            }
            Speaker::Npc(_) => ("gendo", Vec3::new(0.19, 0.23, 0.26)),
            Speaker::Narrator => return Err("narration has no body".into()),
        };
        let asset = FighterAsset::load_id(root, body).map_err(|e| e.to_string())?;
        let ctrl = MotionLibrary::open(crate::motion_root(root))
            .ok()
            .and_then(|lib| {
                let mut ctrl = AnimationController::new(body, lib).ok()?;
                ctrl.bind(&asset.rig).ok()?;
                Some(ctrl)
            });
        Ok(Self {
            asset,
            tint,
            ctrl,
            handle: None,
            clips: HashMap::new(),
        })
    }

    fn sample(&mut self, cue: Option<&'static str>, tick: u32, feet: Vec3, facing: f32) -> Sample {
        if let Some(ctrl) = &mut self.ctrl {
            let clip = self
                .clips
                .entry(cue)
                .or_insert_with(|| ctrl.scene_clip(cue));
            if let Some(p) = clip
                .as_ref()
                .and_then(|c| ctrl.scene_pose(c, tick, feet, facing))
            {
                return Sample {
                    transform: self.asset.placement_from_anim_root(
                        p.root.position,
                        facing,
                        p.root.yaw,
                    ),
                    palette: p.skinning,
                    #[cfg(test)]
                    clip: Some(p.clip),
                };
            }
        }
        Sample {
            transform: self.asset.placement(feet, facing),
            palette: test_pose(&self.asset.rig, tick as f32 / 60.0),
            #[cfg(test)]
            clip: None,
        }
    }
}

/// Projection of a lacquer-mask cutout anchored to the posed Head, in viewport fractions.
/// Size is relative to viewport height (the overlay stays in register on resize/HiDPI).
#[derive(Clone, Copy)]
pub(crate) struct MaskMark {
    pub center: glam::Vec2,
    pub size: f32,
    pub lift: f32,
    pub facing: f32,
}

pub(crate) struct StagedShot {
    pub(crate) camera: Camera,
    pub masks: Vec<MaskMark>,
    actors: Vec<(usize, Sample)>,
}

pub(crate) struct SceneWorld {
    actors: Vec<Actor>,
    stage: Option<StageResolution>, // CPU staging images released immediately after upload
    arena: Option<ArenaId>,
    environment: Environment,
    half: f32,
}

impl SceneWorld {
    fn load(root: &Path, scene: &StoryScene) -> Result<Self, String> {
        let id = scene.stage.ok_or("location has no painted stage")?;
        let (stage, env) = if id == rokugan_story::content::BOSS_STAGE {
            (
                boss_stage(root, StageMode::Painted),
                Environment::for_arena(&crate::boss::TOMB),
            )
        } else {
            let def = arena_def(id).ok_or_else(|| format!("unknown stage: {id}"))?;
            (
                catalog_stage(root, def, StageMode::Painted),
                Environment::for_arena(def),
            )
        };
        if stage.art.is_none() {
            return Err(format!("no painted art for {id}"));
        }
        let actors = scene
            .actors
            .iter()
            .map(|&s| Actor::load(root, s))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            actors,
            half: stage.scenery_half,
            stage: Some(stage),
            arena: None,
            environment: env,
        })
    }

    fn blocking(&self) -> Vec<FighterFrame> {
        let mid = self.actors.len().saturating_sub(1) as f32 / 2.;
        self.actors
            .iter()
            .enumerate()
            .map(|(i, a)| FighterFrame {
                position: Vec3::X * (i as f32 - mid) * 2.6,
                height: a.asset.height,
            })
            .collect()
    }

    fn shot(
        &self,
        frame: &SceneFrame,
        aspect: f32,
        actors: &[FighterFrame],
    ) -> (Camera, Option<usize>) {
        let single = frame
            .speaker
            .filter(|_| !matches!(frame.shot, CameraCue::TwoShot | CameraCue::WideReveal));
        let framing = Framing {
            scenery_half_width: self.half,
            feet_screen_y: 0.72,
            fighter_screen_frac: 0.48,
            ..Default::default()
        };
        let camera = if let Some(i) = single {
            // Pin the speaker's head above the dialogue strip. An imaginary lower
            // feet line crops to a medium shot without tilting the painted floor.
            let mut rig = frame_fighters(
                &Framing {
                    feet_screen_y: 0.97,
                    fighter_screen_frac: 0.84,
                    side_margin: 0.36,
                    min_distance: 2.3,
                    ..framing
                },
                &actors[i..=i],
                aspect,
            );
            let zoom = match frame.shot {
                CameraCue::CloseUp => 0.73,
                CameraCue::PushIn => 1.0 - 0.20 * (frame.line_tick.min(100) as f32 / 100.),
                _ => 1.0,
            };
            // Zoom about the eye line, not the floor.
            rig.eye_height = actors[i].height * 0.79;
            rig.distance *= zoom;
            rig.lens_shift = 0.25;
            rig.camera()
        } else {
            frame_fighters(&framing, actors, aspect).camera()
        };
        (camera, single)
    }

    pub(crate) fn sample(&mut self, frame: &SceneFrame, aspect: f32) -> StagedShot {
        let mut positions = self.blocking();
        let arriving = frame.scene.match_talk && frame.tick < 24;
        if arriving {
            let remaining = (24 - frame.tick) as f32 / 24.;
            for p in &mut positions {
                p.position.x += p.position.x.signum() * 0.42 * remaining;
            }
        }
        let (camera, single) = self.shot(frame, aspect, &positions);
        let actors: Vec<(usize, Sample)> = self
            .actors
            .iter_mut()
            .enumerate()
            .filter(|(i, _)| single.is_none_or(|s| s == *i))
            .map(|(i, actor)| {
                let speaking = frame.speaker == Some(i);
                let feet = positions[i].position;
                let cue = if arriving {
                    Some("walk_in")
                } else {
                    speaking.then_some(frame.gesture.unwrap_or("idle_talk"))
                };
                let first_line = frame.scene.match_talk && frame.line_tick == frame.tick;
                let tick = if speaking && !arriving {
                    frame
                        .line_tick
                        .saturating_sub(if first_line { 24 } else { 0 })
                } else {
                    frame.tick
                };
                let sample = actor.sample(cue, tick, feet, if feet.x <= 0. { 1. } else { -1. });
                (i, sample)
            })
            .collect();
        let masks = actors
            .iter()
            .filter(|_| frame.scene.match_talk)
            .filter_map(|(i, p)| {
                let asset = &self.actors[*i].asset;
                let j = asset.rig.bone_index("Head")?;
                let bind = asset.rig.bones[j].inverse_bind.inverse().w_axis.truncate();
                let head = p
                    .transform
                    .transform_point3(p.palette[j].transform_point3(bind));
                let facing = if *i == 0 { 1.0 } else { -1.0 };
                // Opponent yields first and slightly more slowly. Lower both at the closing cut.
                let lift = if let Some(left) = frame.closing_ticks.filter(|&n| n <= 18) {
                    left.saturating_sub(1) as f32 / 17.
                } else {
                    ((frame.tick as f32 - if *i == 0 { 14. } else { 7. })
                        / if *i == 0 { 10. } else { 16. })
                    .clamp(0., 1.)
                };
                let h = asset.height;
                let face = head
                    + Vec3::new(facing * (0.035 - 0.09 * lift), 0.05 + 0.035 * lift, 0.055) * h;
                let center = camera.project(face, aspect)?;
                let top = camera.project(face + Vec3::Y * h * 0.14, aspect)?;
                Some(MaskMark {
                    center,
                    size: (center.y - top.y).abs(),
                    facing,
                    lift,
                })
            })
            .collect();
        StagedShot {
            camera,
            actors,
            masks,
        }
    }

    pub(crate) fn render(
        &mut self,
        frame: &SceneFrame,
        root: &Path,
        r: &mut Renderer,
        cache: &mut RenderCache,
    ) -> Result<(TextureImage, Vec<MaskMark>), String> {
        if let Some(stage) = self.stage.take() {
            self.arena = Some(upload_stage(r, root, &stage, Some(cache)));
            for actor in &mut self.actors {
                actor.handle = Some(upload_fighter(r, &actor.asset, Some(cache))?);
            }
        }
        let StagedShot {
            camera,
            actors,
            masks,
        } = self.sample(frame, r.aspect());
        let instances: Vec<_> = actors
            .iter()
            .map(|(i, p)| FighterInstance {
                fighter: self.actors[*i].handle.expect("all actors uploaded"),
                transform: p.transform,
                palette: &p.palette,
                tint: self.actors[*i].tint,
                flash: 0.,
                wardrobe_offset: Vec3::ZERO,
            })
            .collect();
        let time = frame.tick as f32 / 60.;
        r.render(&FrameScene {
            camera,
            fighters: &instances,
            arena: self.arena,
            environment: self.environment,
            time,
            far_effects: FarEffectFrame {
                seconds: time,
                tomb_wake: 0.,
                ..Default::default()
            },
            dragons: [None; 2], blood_script: Default::default(),
        })
        .and_then(|()| r.read_pixels())
        .map(|image| (image, masks))
        .map_err(|e| e.to_string())
    }
}

/// Keep one cast loaded across line cuts. Only a successful draw selects the
/// dialogue strip; no renderer, bad art, missing bodies or readback errors use VN.
#[derive(Default)]
pub(crate) struct ScenePlayer {
    current: Option<(Rc<StoryScene>, Option<SceneWorld>)>,
}

impl ScenePlayer {
    pub(crate) fn present<T>(
        &mut self,
        root: &Path,
        frame: Option<SceneFrame>,
        draw: impl FnOnce(&mut SceneWorld, &SceneFrame) -> Result<T, String>,
    ) -> Option<T> {
        let Some(frame) = frame else {
            self.current = None;
            return None;
        };
        if !self
            .current
            .as_ref()
            .is_some_and(|(s, _)| Rc::ptr_eq(s, &frame.scene))
        {
            let world = SceneWorld::load(root, &frame.scene)
                .map_err(|e| eprintln!("story: {e}; using dialogue card"))
                .ok();
            self.current = Some((frame.scene.clone(), world));
        }
        let (_, world) = self.current.as_mut()?;
        match draw(world.as_mut()?, &frame) {
            Ok(result) => Some(result),
            Err(e) => {
                eprintln!("story: {e}; using dialogue card");
                *world = None;
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "story_stage_tests.rs"]
mod tests;
