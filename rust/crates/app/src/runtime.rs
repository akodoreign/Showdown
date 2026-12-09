//! The running bout: [`Match`] plus per-fighter assets/animation controllers,
//! camera framing and scene assembly — everything the game loop needs each
//! frame beyond raw sim state.
//!
//! Tick order inside [`MatchRuntime::tick`] mirrors the host contract:
//! sim step (audio hooks fire through the caller's `MatchHooks`) first, then
//! animation updates from the fresh fighter state.

use std::path::Path;

use glam::{Mat4, Vec3};

use rokugan_anim::controller::{AnimationController, HitRole, MatchContext};
use rokugan_anim::library::MotionLibrary;
use rokugan_anim::pose::PoseFrame;
use rokugan_render::arenas::{Environment, arena_def};
use rokugan_render::assets::{ArenaAsset, FighterAsset};
use rokugan_render::camera::{Camera, FightCamera, FighterFrame, Framing};
use rokugan_render::gpu::{ArenaId, FighterId, FighterInstance, FrameScene, Renderer};
use rokugan_render::skin::test_pose;
use rokugan_sim::input::{InputSource, RawPad};
use rokugan_sim::matchsim::{Match, MatchHooks, MatchOpts, Training};

/// Input source for AI-only matches (attract tour, CPU demos): nothing held.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullInput;

impl InputSource for NullInput {
    fn pressed(&mut self, _player: i32, _btn: &str) -> bool {
        false
    }
    fn cur(&mut self, _player: i32) -> RawPad {
        RawPad::default()
    }
}

/// Everything [`MatchRuntime::start`] needs. `renderer` is `Some` in the
/// windowed game and in PNG smoke runs; `None` keeps the runtime sim+anim
/// only (the pure headless test shape).
pub struct StartParams<'a> {
    /// Repo root (art + assets live under it).
    pub root: &'a Path,
    /// Motion-pack root containing `manifest.json`.
    pub motion_root: &'a Path,
    pub fighters: [String; 2],
    /// Arena id; unknown/None falls back to the neutral stage.
    pub arena: Option<&'a str>,
    pub seed: u32,
    pub difficulty: f64,
    /// Per-side CPU flags handed to `MatchOpts` (sim drives AI internally).
    pub cpu: [bool; 2],
    pub training: Training,
    pub renderer: Option<&'a mut Renderer>,
    /// Render aspect for camera framing.
    pub aspect: f32,
}

/// One loaded bout: sim state, presentation assets, animation controllers and
/// the fight camera. Built once per match; stepped every fixed tick.
pub struct MatchRuntime {
    pub m: Match,
    pub fighters: [String; 2],
    pub arena_name: Option<String>,
    pub assets: [Option<FighterAsset>; 2],
    /// Renderer handles (Some when a renderer was supplied at start).
    pub rid: [Option<FighterId>; 2],
    pub arena_id: Option<ArenaId>,
    pub environment: Environment,
    ctrls: [Option<AnimationController>; 2],
    /// Latest pose per side (None when no controller/asset is available).
    pub poses: [Option<PoseFrame>; 2],
    /// Procedural fallback palettes so a missing motion pack still draws.
    stills: [Option<Vec<Mat4>>; 2],
    camera: FightCamera,
    /// Seconds of animation time (drives the fallback pose).
    anim_t: f32,
    scenery_half: f32,
}

impl MatchRuntime {
    /// Build opts, create the `Match`, load assets/controllers/arena and seed
    /// the camera. Asset failures degrade (warn on stderr) — the sim always
    /// runs; a missing mesh just draws nothing for that side.
    pub fn start(mut p: StartParams, hooks: &mut impl MatchHooks) -> Result<MatchRuntime, String> {
        let mut opts = MatchOpts::new(&p.fighters[0], &p.fighters[1], p.seed);
        opts.difficulty = p.difficulty;
        opts.cpu1 = p.cpu[0];
        opts.cpu2 = p.cpu[1];
        opts.training = p.training;
        let m = Match::new(hooks, opts);

        let mut assets: [Option<FighterAsset>; 2] = [None, None];
        let mut rid: [Option<FighterId>; 2] = [None, None];
        for i in 0..2 {
            match FighterAsset::load_id(p.root, &p.fighters[i]) {
                Ok(a) => {
                    if let Some(r) = p.renderer.as_mut() {
                        match r.add_fighter(&a) {
                            Ok(id) => rid[i] = Some(id),
                            Err(e) => eprintln!("app: add_fighter {}: {e}", p.fighters[i]),
                        }
                    }
                    assets[i] = Some(a);
                }
                Err(e) => eprintln!("app: fighter asset {} failed ({e}); sim continues without a mesh", p.fighters[i]),
            }
        }

        // Animation controllers. The library is opened per side (it is not
        // Clone); a missing/corrupt pack degrades to the procedural still.
        let mut ctrls: [Option<AnimationController>; 2] = [None, None];
        for i in 0..2 {
            if assets[i].is_none() {
                continue;
            }
            match MotionLibrary::open(p.motion_root.to_path_buf()) {
                Ok(lib) => match AnimationController::new(&p.fighters[i], lib) {
                    Ok(mut c) => {
                        if let Err(e) = c.bind(&assets[i].as_ref().unwrap().rig) {
                            eprintln!("app: bind {}: {e}", p.fighters[i]);
                        } else {
                            ctrls[i] = Some(c);
                        }
                    }
                    Err(e) => eprintln!("app: controller {}: {e}", p.fighters[i]),
                },
                Err(e) => eprintln!("app: motion library: {e} (procedural pose fallback)"),
            }
        }

        // Arena + environment. Bounds feed the camera framing; the asset stays
        // inside the renderer once added.
        let (arena_id, environment, scenery_half) = match p.arena.and_then(arena_def) {
            Some(def) => match ArenaAsset::load_id(p.root, def) {
                Ok(a) => {
                    let half = a.max.x.min(-a.min.x).max(4.0);
                    let id = p.renderer.as_mut().map(|r| r.add_arena(&a));
                    (id, Environment::for_arena(def), half)
                }
                Err(e) => {
                    eprintln!("app: arena asset {:?}: {e}", def.id);
                    (None, Environment::neutral(), 8.0)
                }
            },
            None => (None, Environment::neutral(), 8.0),
        };

        let frames0 = Self::frames_of(&m, &assets);
        let camera = FightCamera::new(
            Framing { scenery_half_width: scenery_half, ..Framing::default() },
            &frames0,
            p.aspect.max(0.1),
        );

        Ok(MatchRuntime {
            m,
            fighters: [p.fighters[0].clone(), p.fighters[1].clone()],
            arena_name: p.arena.map(str::to_string),
            assets,
            rid,
            arena_id,
            environment,
            ctrls,
            poses: [None, None],
            stills: [None, None],
            camera,
            anim_t: 0.0,
            scenery_half,
        })
    }

    fn frames_of(m: &Match, assets: &[Option<FighterAsset>; 2]) -> [FighterFrame; 2] {
        [0, 1].map(|i| FighterFrame {
            position: Vec3::new(m.f[i].x as f32, m.f[i].y as f32, m.f[i].z as f32),
            height: assets[i].as_ref().map(|a| a.height).unwrap_or(1.8),
        })
    }

    /// One fixed tick: sim step (hooks fire inside), then animation updates.
    pub fn tick(&mut self, input: &mut impl InputSource, hooks: &mut impl MatchHooks) {
        self.m.step(input, hooks);
        self.update_anim();
    }

    /// Drive every bound controller from the fresh fighter state. Pose errors
    /// (or a missing pack) fall back to the procedural still so the scene
    /// never blanks mid-match.
    pub fn update_anim(&mut self) {
        self.anim_t += 1.0 / 60.0;
        for i in 0..2 {
            let ctx = MatchContext {
                phase: self.m.phase,
                pf: self.m.pf,
                fight_frame: self.m.fight_frame,
                ko_winner: self.m.ko_winner,
                ko_loser: self.m.ko_loser,
                hit_role: HitRole::Standing,
            };
            let f = &self.m.f[i];
            if let Some(c) = self.ctrls[i].as_mut() {
                match c.update(f, &ctx) {
                    Ok(p) => self.poses[i] = Some(p),
                    Err(e) => {
                        eprintln!("app: pose update {}: {e}", self.fighters[i]);
                        self.poses[i] = None;
                    }
                }
            } else {
                self.poses[i] = None;
            }
            if self.poses[i].is_none() {
                if let Some(a) = &self.assets[i] {
                    self.stills[i] = Some(test_pose(&a.rig, self.anim_t + i as f32 * 0.7));
                }
            }
        }
    }

    /// Camera framing targets from live sim positions.
    pub fn fighter_frames(&self) -> [FighterFrame; 2] {
        Self::frames_of(&self.m, &self.assets)
    }

    /// Advance the fight camera and return the frame's [`Camera`].
    pub fn update_camera(&mut self, aspect: f32, dt: f32) -> Camera {
        self.camera.update(&self.fighter_frames(), aspect.max(0.1), dt)
    }

    /// Build render instances from the latest poses (or stills). Sides without
    /// a renderer handle are skipped.
    pub fn instances(&self) -> Vec<FighterInstance<'_>> {
        let mut out = Vec::with_capacity(2);
        for i in 0..2 {
            let (Some(a), Some(rid)) = (&self.assets[i], self.rid[i]) else { continue };
            let (transform, palette) = match &self.poses[i] {
                // The anim root already carries the rig's feet compensation
                // (`fy - lowest_skinned_y`), so it must NOT go through
                // `placement_with_yaw`, which subtracts `feet_y` again and
                // lifts hip-origin rigs (natsuko, feet_y=-0.964) ~1 m into the
                // air. See `FighterAsset::placement_from_anim_root`.
                Some(p) => (
                    a.placement_from_anim_root(p.root.position, p.root.facing, p.root.yaw),
                    &p.skinning[..],
                ),
                None => match &self.stills[i] {
                    Some(s) => (
                        a.placement(
                            Vec3::new(self.m.f[i].x as f32, self.m.f[i].y as f32, self.m.f[i].z as f32),
                            if self.m.f[i].facing >= 0.0 { 1.0 } else { -1.0 },
                        ),
                        &s[..],
                    ),
                    None => continue,
                },
            };
            out.push(FighterInstance { fighter: rid, transform, palette, tint: Vec3::ONE, flash: 0.0 });
        }
        out
    }

    /// Assemble a renderable scene from an advanced camera + built instances.
    pub fn scene<'a>(&'a self, camera: Camera, instances: &'a [FighterInstance<'a>], time: f32) -> FrameScene<'a> {
        FrameScene { camera, fighters: instances, arena: self.arena_id, environment: self.environment, time }
    }

    pub fn over(&self) -> bool {
        self.m.over
    }

    /// Dojo dummy cycle (README: none → crouch → block → jump → attack).
    /// `TrainState::dummy` is a `&'static str` behaviour tag.
    pub fn cycle_dummy(&mut self) {
        let Some(t) = self.m.train.as_mut() else { return };
        t.dummy = match t.dummy {
            "none" => "crouch",
            "crouch" => "block",
            "block" => "jump",
            "jump" => "attack",
            _ => "none",
        };
        t.dummy_t = 0.0;
    }

    /// Toggle training hitbox display. The sim tracks the flag; drawing the
    /// boxes is a documented gap (no render seam for debug volumes yet).
    pub fn toggle_boxes(&mut self) {
        if let Some(t) = self.m.train.as_mut() {
            t.boxes = !t.boxes;
        }
    }

    /// Scenery half-width used for camera framing (arena bounds aware).
    pub fn scenery_half_width(&self) -> f32 {
        self.scenery_half
    }
}
