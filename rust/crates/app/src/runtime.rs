//! The running bout: [`Match`] plus per-fighter assets/animation controllers,
//! camera framing and scene assembly — everything the game loop needs each
//! frame beyond raw sim state.
//!
//! Tick order inside [`MatchRuntime::tick`] mirrors the host contract:
//! sim step (audio hooks fire through the caller's `MatchHooks`) first, then
//! animation updates from the fresh fighter state.

use std::{collections::HashMap, path::Path};

use glam::{Mat4, Vec3};

use rokugan_anim::controller::{AnimationController, HitRole, MatchContext};
use rokugan_anim::library::MotionLibrary;
use rokugan_anim::pose::PoseFrame;
use rokugan_render::arenas::{Environment, arena_def};
use rokugan_render::assets::{ArenaAsset, FighterAsset, LaneSupport};
use rokugan_render::camera::{Camera, FightCamera, FighterFrame, Framing};
use rokugan_render::gpu::{ArenaId, FighterId, FighterInstance, FrameScene, Renderer};
use rokugan_render::skin::test_pose;
use rokugan_sim::data::{STAGE_DEPTH, STAGE_HALF};
use rokugan_sim::input::{InputSource, RawPad};
use rokugan_sim::matchsim::{Match, MatchHooks, MatchOpts, Training};

use crate::boss_visual::TrueFormBody;

#[cfg(test)]
mod tests;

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
    floor: Option<LaneSupport>,
    morph_bodies: Vec<Body>,
    true_form: Option<TrueFormBody>,
    show_true_form: bool,
}

/// GPU handles belong to one renderer; reuse them across bouts in that window.
#[derive(Default)]
pub(crate) struct RenderCache {
    fighters: HashMap<String, FighterId>,
    arenas: HashMap<String, ArenaId>,
}

fn upload_fighter(renderer: &mut Renderer, asset: &FighterAsset, cache: Option<&mut RenderCache>) -> Result<FighterId, String> {
    if let Some(cache) = cache {
        if let Some(id) = cache.fighters.get(&asset.id) { return Ok(*id); }
        let id = renderer.add_fighter(asset).map_err(|e| e.to_string())?;
        cache.fighters.insert(asset.id.clone(), id);
        Ok(id)
    } else {
        renderer.add_fighter(asset).map_err(|e| e.to_string())
    }
}

fn upload_arena(renderer: &mut Renderer, asset: &ArenaAsset, cache: Option<&mut RenderCache>) -> ArenaId {
    match cache {
        Some(c) => *c.arenas.entry(asset.id.clone()).or_insert_with(|| renderer.add_arena(asset)),
        None => renderer.add_arena(asset),
    }
}

struct Body {
    id: &'static str,
    asset: Option<FighterAsset>,
    handle: Option<FighterId>,
    controller: Option<AnimationController>,
}

/// Lowest skinned world-y across every vertex of a posed fighter mesh. The anim
/// controller seats PROBE vertices to the sim plane only; this is the full-mesh
/// extent [`MatchRuntime::instances`] clamps against (QA note 3). Mirrors the
/// seating `TrueFormBody::pose` applies to the patron body.
fn posed_min_y(asset: &FighterAsset, palette: &[Mat4], transform: Mat4) -> f32 {
    let mut lo = f32::INFINITY;
    for v in &asset.vertices {
        let base = Vec3::from_array(v.position);
        let mut pos = Vec3::ZERO;
        for (&j, &w) in v.joints.iter().zip(v.weights.iter()) {
            if w > 0.0 {
                pos += palette[j as usize].transform_point3(base) * w;
            }
        }
        lo = lo.min(transform.transform_point3(pos).y);
    }
    lo
}

impl MatchRuntime {
    /// Build opts, create the `Match`, load assets/controllers/arena and seed
    /// the camera. Asset failures degrade (warn on stderr) — the sim always
    /// runs; a missing mesh just draws nothing for that side.
    pub fn start(p: StartParams, hooks: &mut impl MatchHooks) -> Result<MatchRuntime, String> {
        Self::start_inner(p, hooks, None, None)
    }

    pub(crate) fn start_inner(
        mut p: StartParams,
        hooks: &mut impl MatchHooks,
        boss: Option<&rokugan_story::iuchiban::BossSetup>,
        mut cache: Option<&mut RenderCache>,
    ) -> Result<MatchRuntime, String> {
        let mut opts = MatchOpts::new(&p.fighters[0], &p.fighters[1], p.seed);
        opts.difficulty = p.difficulty;
        opts.cpu1 = p.cpu[0];
        opts.cpu2 = p.cpu[1];
        opts.training = p.training;
        if boss.is_some() { opts.rounds = 1.0; }
        let mut m = Match::new(hooks, opts);
        if boss.is_some() {
            m.f[1].max_hp = rokugan_story::iuchiban::SHARED_HP_POOL;
            m.f[1].hp = m.f[1].max_hp;
        }

        let mut assets: [Option<FighterAsset>; 2] = [None, None];
        let mut rid: [Option<FighterId>; 2] = [None, None];
        for i in 0..2 {
            match FighterAsset::load_id(p.root, &p.fighters[i]) {
                Ok(a) => {
                    if let Some(r) = p.renderer.as_mut() {
                        match upload_fighter(r, &a, cache.as_deref_mut()) {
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
        let mut morph_bodies = Vec::new();
        if let Some(setup) = boss {
            for id in setup.mask_forms().into_iter().skip(1).chain([setup.player]) {
                let asset = if id == setup.player { assets[0].clone() } else { FighterAsset::load_id(p.root, id).ok() };
                let handle = if id == setup.player { rid[0] } else {
                    asset.as_ref().and_then(|a| upload_fighter(p.renderer.as_mut()?, a, cache.as_deref_mut()).ok())
                };
                let controller = asset.as_ref().and_then(|a| {
                    let mut c = AnimationController::new(id, MotionLibrary::open(p.motion_root.to_path_buf()).ok()?).ok()?;
                    c.bind(&a.rig).ok()?;
                    Some(c)
                });
                morph_bodies.push(Body { id, asset, handle, controller });
            }
        }
        let true_form = boss.and_then(|_| {
            let loaded = FighterAsset::load_iuchiban_true_form(p.root)
                .map_err(|e| e.to_string()).and_then(|asset| {
                    let handle = p.renderer.as_mut()
                        .map(|r| upload_fighter(r, &asset, cache.as_deref_mut())).transpose()?;
                    Ok(TrueFormBody::new(asset, handle))
                });
            loaded.map_err(|e| eprintln!("app: Iuchiban true-form visual unavailable ({e}); keeping mirror body")).ok()
        });
        // Retain only a CPU support index after uploading the arena mesh.
        let (arena_id, environment, scenery_half, floor) = match p.arena.and_then(arena_def) {
            Some(def) => match ArenaAsset::load_id(p.root, def) {
                Ok(a) => {
                    let half = a.max.x.min(-a.min.x).max(4.0);
                    let id = p.renderer.as_mut().map(|r| upload_arena(r, &a, cache.as_deref_mut()));
                    let floor = a.index_lane_support(STAGE_HALF as f32, STAGE_DEPTH as f32);
                    (id, Environment::for_arena(def), half, Some(floor))
                }
                Err(e) => {
                    eprintln!("app: arena asset {:?}: {e}", def.id);
                    (None, Environment::neutral(), 8.0, None)
                }
            },
            None if p.arena == Some(rokugan_story::content::BOSS_STAGE) => {
                let id = p.renderer.as_mut().map(|r| {
                    if let Some(id) = cache.as_ref().and_then(|c| c.arenas.get(crate::boss::TOMB.id)) { return *id; }
                    let (diorama, paint) = crate::boss::tomb_stage(p.root);
                    let id = match paint {
                        Ok(paint) => r.add_painted_arena(&diorama, &paint),
                        Err(e) => {
                            eprintln!("app: {e}; using Tomb diorama");
                            r.add_arena(&diorama)
                        }
                    };
                    if let Some(c) = cache {
                        c.arenas.insert(diorama.id, id);
                    }
                    id
                });
                (id, Environment::for_arena(&crate::boss::TOMB), 14.0, None)
            }
            None => (None, Environment::neutral(), 8.0, None),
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
            floor,
            morph_bodies,
            true_form,
            show_true_form: false,
        })
    }

    /// Called at a clean morph boundary. Swap the roster definition and its
    /// bound render body without resetting HP, position, rage, or the match.
    pub(crate) fn swap_boss_body(&mut self, id: &'static str) {
        let f = &mut self.m.f[1];
        if f.def.id == id { return; }
        let Some(body) = self.morph_bodies.iter_mut().find(|b| b.id == id) else { return; };
        body.id = f.def.id;
        f.def = rokugan_sim::data::fighter_def(id);
        f.move_ = None;
        f.buffer = None;
        self.fighters[1] = id.into();
        std::mem::swap(&mut self.assets[1], &mut body.asset);
        std::mem::swap(&mut self.rid[1], &mut body.handle);
        std::mem::swap(&mut self.ctrls[1], &mut body.controller);
        self.poses[1] = None;
        self.stills[1] = None;
    }

    pub(crate) fn show_true_form(&mut self) {
        self.show_true_form = self.true_form.is_some();
    }

    pub(crate) fn shows_true_form(&self) -> bool {
        self.show_true_form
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
        if self.show_true_form && let Some(body) = &mut self.true_form {
            let donor = self.assets[1].as_ref().zip(self.poses[1].as_ref());
            let gap = self.ctrls[1].as_ref().is_none_or(|c| c.selection().gap);
            body.pose(&self.m.f[1], donor, gap, self.anim_t);
        }
    }

    /// Camera framing targets from live sim positions.
    pub fn fighter_frames(&self) -> [FighterFrame; 2] {
        let mut frames = Self::frames_of(&self.m, &self.assets);
        if self.show_true_form && let Some(body) = &self.true_form {
            frames[1].height = body.asset.height;
        }
        frames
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
            if i == 1 && self.show_true_form && let Some(body) = &self.true_form {
                if let Some(fighter) = body.handle && !body.skinning.is_empty() {
                    out.push(FighterInstance { fighter, transform: body.transform,
                        palette: &body.skinning, tint: Vec3::ONE, flash: 0.0 });
                }
                continue;
            }
            let (Some(a), Some(rid)) = (&self.assets[i], self.rid[i]) else { continue };
            let (mut transform, palette) = match &self.poses[i] {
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
            // Apply the visual floor in world space after either placement
            // path. Never reseat the animation root or move the sim plane.
            let mut ground = self.m.f[i].y as f32;
            if let Some(floor) = &self.floor {
                let sole = transform.transform_point3(Vec3::Y * a.feet_y);
                if let Some(y) = floor.at(sole.x, sole.z) {
                    transform.w_axis.y += y;
                    ground += y;
                }
            }
            // QA note 3: seat the VISIBLE pose, like TrueFormBody::pose does.
            // The anim controller grounds probe vertices only, so the fall-flat
            // knockdown take can hang ~1 m of non-probe geometry below the
            // floor plane the painted backdrop then depth-occludes (measured:
            // min_y -0.985 during Heartless Grasp vs -0.0001 standing). The sim
            // alone supplies launch height, so clamp to `ground`, never above.
            // Gated at 2 cm: correctly seated poses keep mm-level probe-seating
            // residuals that tests/grounding.rs holds to a 2 mm lift contract —
            // only a visibly sunken pose lifts.
            let deficit = ground - posed_min_y(a, palette, transform);
            if deficit > 0.02 {
                transform.w_axis.y += deficit;
            }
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
