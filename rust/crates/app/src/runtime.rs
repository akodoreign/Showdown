//! The running bout: [`Match`] plus per-fighter assets/animation controllers,
//! camera framing and scene assembly — everything the game loop needs each
//! frame beyond raw sim state.
//!
//! Tick order inside [`MatchRuntime::tick`] mirrors the host contract:
//! sim step (audio hooks fire through the caller's `MatchHooks`) first, then
//! animation updates from the fresh fighter state.

use std::{collections::HashMap, path::Path};

use glam::{Mat4, Vec3};

use rokugan_anim::controller::{AnimationController, MatchContext};
use rokugan_anim::library::MotionLibrary;
use rokugan_anim::pose::PoseFrame;
use rokugan_render::arenas::{ArenaDef, Environment, arena_def};
use rokugan_render::assets::{ArenaAsset, ArenaSubmesh, FighterAsset, LaneSupport, StaticVertex, TextureImage};
use rokugan_render::backdrop::{ArenaDim, FarEffectFrame, StageBackdrop};
use rokugan_render::camera::{Camera, FightCamera, FighterFrame, Framing, frame_fighters};
use rokugan_render::garment::FallState;
use rokugan_render::gpu::{ArenaId, FighterId, FighterInstance, FrameScene, Renderer};
use rokugan_render::ponytail::PonytailState;
use rokugan_render::skin::test_pose;
use rokugan_sim::data::{STAGE_DEPTH, STAGE_HALF};
use rokugan_sim::input::{InputSource, RawPad};
use rokugan_sim::matchsim::{Match, MatchHooks, MatchOpts, Training};
use serde::{Deserialize, Serialize};

mod held_prop;
use held_prop::HeldProp;
mod head_hit;
use crate::boss_visual::TrueFormBody;
use crate::setpieces::{ObserveHooks, SetPieces, steppe::Steppe};
use rokugan_render::steppe::{ID as STEPPE_ID, SteppeFrame};

pub mod preview;
pub(crate) mod story_stage;
mod blood_script;
mod dragon_fx;
pub(crate) mod wardrobe;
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

/// Backdrop style for one bout — the native equivalent of the JS game's
/// `?stage=` switch (js/arena.js). Painted 2.5D stages are the default; the
/// Hunyuan3D dioramas are opt-in and remain the automatic fallback whenever a
/// painted set fails to load.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StageMode {
    /// Authored layers first, then calibrated depth parallax over the same bounds.
    #[default]
    Painted,
    /// Draw the Hunyuan3D diorama mesh (the pre-port stage look).
    Diorama,
}

impl StageMode {
    /// Accepted spellings for `--stage-mode` and saved settings, mirroring the
    /// JS game's `?stage=paint` / `?stage=3d` values.
    pub fn parse(value: &str) -> Result<StageMode, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "paint" | "painted" => Ok(StageMode::Painted),
            "3d" | "diorama" => Ok(StageMode::Diorama),
            other => Err(format!("expected paint or 3d, got {other:?}")),
        }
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
    /// Backdrop style for this bout (default painted; `--stage-mode 3d` opts
    /// into the dioramas). A painted set that fails to load always degrades
    /// to the diorama regardless of this field.
    pub stage_mode: StageMode,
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
    setpieces: SetPieces,
    steppe: Option<Steppe>,
    kaiu: Option<crate::setpieces::kaiu::Kaiu>,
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
    head_hits: [Option<head_hit::HeadHit>; 2],
    wardrobe_falls: [FallState; 2],
    ponytails: [PonytailState; 2],
    camera: FightCamera,
    /// Seconds of animation time (drives the fallback pose).
    anim_t: f32,
    far_effect_ticks: u64,
    arena_dim: Option<ArenaDim>,
    tomb_wake: f32,
    blood_script: blood_script::BloodScript,
    dragon_fx: dragon_fx::DragonGraphics,
    scenery_half: f32,
    floor: Option<LaneSupport>,
    held_props: [Option<HeldProp>; 2],
    drop_poses: [Option<held_prop::DropPose>; 2],
    morph_bodies: Vec<Body>,
    true_form: Option<TrueFormBody>,
    show_true_form: bool,
}

/// GPU handles belong to one renderer; reuse them across bouts in that window.
#[derive(Default)]
pub(crate) struct RenderCache {
    held_props: HashMap<String, held_prop::Uploaded>,
    fighters: HashMap<(String, Option<String>), FighterId>,
    arenas: HashMap<(String, PaintTier), ArenaId>,
}

#[derive(Copy, Clone, PartialEq, Eq, Hash)]
enum PaintTier { Layered, Depth, Diorama }

fn upload_fighter(renderer: &mut Renderer, asset: &FighterAsset, cache: Option<&mut RenderCache>) -> Result<FighterId, String> {
    if let Some(cache) = cache {
        let key = (asset.id.clone(), asset.outfit_id().map(str::to_owned));
        if let Some(id) = cache.fighters.get(&key) { return Ok(*id); }
        let id = renderer.add_fighter(asset).map_err(|e| e.to_string())?;
        cache.fighters.insert(key, id);
        Ok(id)
    } else {
        renderer.add_fighter(asset).map_err(|e| e.to_string())
    }
}

/// What a stage resolved to for one bout, before GPU upload: which geometry
/// carries the arena handle (bounds source, debug-view mesh, drawn fallback),
/// the optional painted pass layered over it, and where fighters seat.
pub(crate) struct StageResolution {
    pub asset: ArenaAsset,
    /// `Some` ⇒ the painted pipeline replaces the mesh draw; the mesh remains
    /// the shadow-debug-view geometry and the automatic fallback.
    pub art: Option<StageBackdrop>,
    /// Seat fighters on this asset's lane floor. Painted stages present their
    /// analytic Y=0 plane as the visible floor, so they never lift (the Tomb
    /// pilot's rule).
    pub lift: bool,
    /// Camera framing half-width derived from the resolved bounds.
    pub scenery_half: f32,
    /// Fallback reasons for stderr; empty on the happy path.
    pub warnings: Vec<String>,
}

impl StageResolution {
    fn new(asset: ArenaAsset, art: Option<StageBackdrop>, lift: bool, mut warnings: Vec<String>) -> Self {
        if let Some(StageBackdrop::Depth { layer_error, .. }) = &art {
            warnings.push(format!("app: {} layers unavailable ({layer_error}); using calibrated depth", asset.id));
        }
        let scenery_half = asset.max.x.min(-asset.min.x).max(4.0);
        Self { asset, art, lift, scenery_half, warnings }
    }
}

/// Lane-scale synthetic bounds for a painted stage whose diorama GLB is absent:
/// keeps the painted floor projection and depth writes inside the fight lane.
fn lane_bounds_asset(id: &str) -> ArenaAsset {
    ArenaAsset {
        id: id.into(),
        min: Vec3::new(-8.0, 0.0, -7.0),
        max: Vec3::new(8.0, 12.0, 8.0),
        floor: Some(0.0),
        submeshes: Vec::new(),
    }
}

/// Last-resort stage box when neither painting nor diorama loads: the authored
/// still staged behind a grounded floor lane, or solid fog colours when the
/// still is missing too — the native equivalent of js/arena.js's plain-stage
/// fallback. Bounds mirror the Tomb still quads; the floor follows the same
/// `fog * 0.55` ground convention as [`Environment`].
fn stage_still(root: &Path, def: &ArenaDef) -> ArenaAsset {
    let path = root.join(format!("assets/stages/{}.webp", def.id));
    let backdrop = image::ImageReader::open(&path)
        .ok()
        .and_then(|mut reader| {
            reader.set_format(image::ImageFormat::WebP);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            reader.limits(limits);
            reader.decode().ok()
        })
        .map(|img| {
            let img = img.into_rgba8();
            TextureImage { width: img.width(), height: img.height(), rgba: img.into_raw() }
        })
        .unwrap_or_else(|| {
            let channel = |shift: u32| ((def.fog >> shift) & 0xff) as u8;
            TextureImage::solid([channel(16), channel(8), channel(0), 255])
        });
    let floor = {
        let dim = |shift: u32| ((def.fog >> shift) & 0xff) as u32 * 55 / 100;
        TextureImage::solid([dim(16) as u8, dim(8) as u8, dim(0) as u8, 255])
    };
    let quad = |positions: [[f32; 3]; 4], normal, base_color| ArenaSubmesh {
        vertices: positions
            .into_iter()
            .zip([[0., 1.], [1., 1.], [1., 0.], [0., 0.]])
            .map(|(position, uv)| StaticVertex { position, normal, uv })
            .collect(),
        indices: vec![0, 1, 2, 0, 2, 3],
        base_color,
    };
    ArenaAsset {
        id: def.id.into(),
        min: Vec3::new(-14., 0., -7.),
        max: Vec3::new(14., 12., 8.),
        floor: Some(0.),
        submeshes: vec![
            quad([[-14., 0., -7.], [14., 0., -7.], [14., 12., -7.], [-14., 12., -7.]], [0., 0., 1.], backdrop),
            quad([[-14., 0., 8.], [14., 0., 8.], [14., 0., -7.], [-14., 0., -7.]], [0., 1., 0.], floor),
        ],
    }
}

/// Resolve authored layers, then calibrated depth, over hidden diorama bounds.
/// If neither paint set is usable, or 3D was explicitly requested, draw the mesh.
pub(crate) fn catalog_stage(root: &Path, def: &ArenaDef, mode: StageMode) -> StageResolution {
    let glb = ArenaAsset::load_id(root, def);
    let mut warnings = Vec::new();
    if mode == StageMode::Painted {
        match StageBackdrop::load(&root.join("assets/stages"), def.id) {
            Ok(art) => {
                let base = match glb {
                    Ok(asset) => asset,
                    Err(e) => {
                        warnings.push(format!("app: {} diorama unavailable ({e}); painting the lane bounds", def.id));
                        lane_bounds_asset(def.id)
                    }
                };
                return StageResolution::new(base, Some(art), false, warnings);
            }
            Err(e) => warnings.push(format!(
                "app: {} painted backdrop unavailable ({e}); using the diorama", def.id
            )),
        }
    }
    match glb {
        Ok(asset) => StageResolution::new(asset, None, true, warnings),
        Err(e) => {
            warnings.push(format!("app: {} diorama unavailable ({e})", def.id));
            StageResolution::new(stage_still(root, def), None, true, warnings)
        }
    }
}

/// Resolve the Tomb boss stage. No Tomb GLB ships, so the diorama fallback is
/// always the authored still + floor quads; fighters never lift on this stage
/// in any mode (the pilot's rule).
pub(crate) fn boss_stage(root: &Path, mode: StageMode) -> StageResolution {
    if mode == StageMode::Diorama {
        return StageResolution::new(crate::boss::tomb_still(root), None, false, Vec::new());
    }
    let (asset, paint) = crate::boss::tomb_stage(root);
    match paint {
        Ok(art) => StageResolution::new(asset, Some(art), false, Vec::new()),
        Err(e) => StageResolution::new(asset, None, false, vec![format!("app: {e}; using Tomb diorama")]),
    }
}

fn upload_stage(renderer: &mut Renderer, root: &Path, res: &StageResolution, cache: Option<&mut RenderCache>) -> ArenaId {
    let asset = &res.asset;
    let art = res.art.as_ref();
    let tier = match art {
        Some(StageBackdrop::Layered(_)) => PaintTier::Layered,
        Some(StageBackdrop::Depth { .. }) => PaintTier::Depth,
        None => PaintTier::Diorama,
    };
    let mut add = || match art {
        Some(StageBackdrop::Layered(a)) => {
            let id = renderer.add_layered_arena(asset, a);
            if asset.id == "kaiu_wall" && let Err(e) = renderer.install_kaiu(id, root, a) {
                eprintln!("app: Kaiu hand unavailable ({e}); keeping painted siege");
            }
            if asset.id == STEPPE_ID
                && let Err(e) = renderer.install_steppe_pilot(id, root, a)
            {
                eprintln!("app: Steppe set pieces unavailable ({e}); keeping the authored backdrop");
            }
            id
        }
        Some(StageBackdrop::Depth { art, .. }) => renderer.add_painted_arena(asset, art),
        None => renderer.add_arena(asset),
    };
    match cache {
        Some(c) => *c.arenas.entry((asset.id.clone(), tier)).or_insert_with(add),
        None => add(),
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
        p: StartParams,
        hooks: &mut impl MatchHooks,
        boss: Option<&rokugan_story::iuchiban::BossSetup>,
        cache: Option<&mut RenderCache>,
    ) -> Result<MatchRuntime, String> {
        Self::start_equipped(p, hooks, boss, cache, None)
    }

    pub(crate) fn start_equipped(
        mut p: StartParams,
        hooks: &mut impl MatchHooks,
        boss: Option<&rokugan_story::iuchiban::BossSetup>,
        mut cache: Option<&mut RenderCache>,
        wardrobe: Option<(&rokugan_ui::data::OutfitCatalog, &[Option<String>; 2])>,
    ) -> Result<MatchRuntime, String> {
        let mut opts = MatchOpts::new(&p.fighters[0], &p.fighters[1], p.seed);
        opts.difficulty = p.difficulty;
        opts.cpu1 = p.cpu[0];
        opts.cpu2 = p.cpu[1];
        opts.training = p.training;
        if boss.is_some() { opts.rounds = 1.0; }
        let mut setpieces = SetPieces::new(p.seed);
        let mut m = Match::new(&mut ObserveHooks::new(hooks, Some(&mut setpieces)), opts);
        if boss.is_some() {
            m.f[1].max_hp = rokugan_story::iuchiban::SHARED_HP_POOL;
            m.f[1].hp = m.f[1].max_hp;
        }

        let mut assets: [Option<FighterAsset>; 2] = [None, None];
        let mut rid: [Option<FighterId>; 2] = [None, None];
        for i in 0..2 {
            let id = &p.fighters[i];
            let outfit = wardrobe.and_then(|(catalog, picks)| picks[i].as_deref()
                .and_then(|name| wardrobe::find(catalog, id, name)));
            match wardrobe::load(p.root, id, outfit) {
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
            let lib = MotionLibrary::open(p.motion_root.to_path_buf()).unwrap_or_else(|e| {
                eprintln!("app: motion library: {e} (procedural pose fallback)");
                MotionLibrary::empty()
            });
            match AnimationController::new(&p.fighters[i], lib) {
                Ok(mut c) => match c.bind(&assets[i].as_ref().unwrap().rig) {
                    Ok(()) => ctrls[i] = Some(c),
                    Err(e) => eprintln!("app: bind {}: {e}", p.fighters[i]),
                },
                Err(e) => eprintln!("app: controller {}: {e}", p.fighters[i]),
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
        // Resolve the stage for this bout: painted 2.5D is the default
        // presentation and the diorama both an opt-in switch and the automatic
        // fallback. Retain only a CPU support index after uploading the mesh.
        let mut kaiu = None;
        let mut steppe = None;
        let mut arena_dim = None;
        let (arena_id, environment, scenery_half, floor) = match p.arena.and_then(arena_def) {
            Some(def) => {
                let res = catalog_stage(p.root, def, p.stage_mode);
                if res.art.is_some() && boss.is_none() { arena_dim = Some(ArenaDim::default()); }
                for warning in &res.warnings { eprintln!("{warning}"); }
                if def.id == "kaiu_wall" && matches!(res.art, Some(StageBackdrop::Layered(_))) {
                    kaiu = Some(crate::setpieces::kaiu::Kaiu::new(&setpieces));
                }
                if def.id == STEPPE_ID && matches!(res.art, Some(StageBackdrop::Layered(_))) {
                    steppe = Some(Steppe::new(&setpieces));
                }
                let id = p.renderer.as_mut().map(|r| upload_stage(r, p.root, &res, cache.as_deref_mut()));
                let floor = res.lift.then(|| res.asset.index_lane_support(STAGE_HALF as f32, STAGE_DEPTH as f32));
                (id, Environment::for_arena(def), res.scenery_half, floor)
            }
            None if p.arena == Some(rokugan_story::content::BOSS_STAGE) => {
                // Boss-stage constants do not depend on the assets; skip a
                // reload when the handle is already uploaded.
                let tier = if p.stage_mode == StageMode::Diorama { PaintTier::Diorama } else { PaintTier::Layered };
                let cached = cache.as_ref().and_then(|c| c.arenas.get(&(crate::boss::TOMB.id.to_owned(), tier))).copied();
                match (p.renderer.as_mut(), cached) {
                    (_, Some(id)) => (Some(id), Environment::for_arena(&crate::boss::TOMB), 14.0, None),
                    (Some(r), None) => {
                        let res = boss_stage(p.root, p.stage_mode);
                        for warning in &res.warnings { eprintln!("{warning}"); }
                        let id = upload_stage(r, p.root, &res, cache.as_deref_mut());
                        (Some(id), Environment::for_arena(&crate::boss::TOMB), res.scenery_half, None)
                    }
                    (None, None) => (None, Environment::for_arena(&crate::boss::TOMB), 14.0, None),
                }
            }
            None => (None, Environment::neutral(), 8.0, None),
        };

        let mut held_props = [None, None];
        for i in 0..2 {
            let f = &m.f[i];
            if HeldProp::supported(f)
                && let (Some(a), Some(r)) = (&assets[i], p.renderer.as_deref_mut()) {
                match HeldProp::load(p.root, a, f, r, cache.as_deref_mut()) {
                    Ok(mut prop) => {
                        if let Some(c) = &mut ctrls[i] {
                            prop.preload_scimitar(c, a);
                        }
                        held_props[i] = Some(prop);
                    }
                    Err(e) => eprintln!("app: {} equipment unavailable ({e}); drawing the fighter without it", f.def.id),
                }
            }
        }

        let frames0 = Self::frames_of(&m, &assets);
        let camera = FightCamera::new(
            Framing { scenery_half_width: scenery_half, ..Framing::default() },
            &frames0,
            p.aspect.max(0.1),
        );

        Ok(MatchRuntime {
            m,
            setpieces,
            steppe,
            kaiu,
            fighters: [p.fighters[0].clone(), p.fighters[1].clone()],
            arena_name: p.arena.map(str::to_string),
            assets,
            rid,
            arena_id,
            environment,
            ctrls,
            poses: [None, None],
            stills: [None, None],
            head_hits: [None;2],
            wardrobe_falls: Default::default(),
            ponytails: Default::default(),
            camera,
            anim_t: 0.0,
            far_effect_ticks: 0,
            arena_dim,
            tomb_wake: 0.0,
            blood_script: blood_script::BloodScript::new(p.seed),
            dragon_fx: dragon_fx::DragonGraphics::from_env(),
            scenery_half,
            floor,
            held_props,
            drop_poses: [None; 2],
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
        self.wardrobe_falls[1] = FallState::default();
        self.ponytails[1] = PonytailState::default();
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

    /// Set-piece events for match creation or the latest sim tick, and the
    /// pause-aware presentation clock and lighting state.
    pub fn setpieces(&self) -> &SetPieces {
        &self.setpieces
    }

    pub(crate) fn steppe_frame(&self) -> Option<SteppeFrame> {
        self.steppe.as_ref().map(|steppe| steppe.sample(&self.setpieces))
    }

    pub(crate) fn kaiu_frame(&self) -> Option<rokugan_render::kaiu::HandFrame> {
        self.kaiu.as_ref().and_then(|k| k.frame())
    }

    /// One fixed tick: sim step (hooks fire inside), then animation updates.
    pub fn tick(&mut self, input: &mut impl InputSource, hooks: &mut impl MatchHooks) {
        self.tick_far_effects(0.0);
        self.step_sim(hooks, |m, hooks| m.step(input, hooks));
        self.update_anim();
    }

    /// Sample the pre-step counters; the last frozen tick decrements to zero
    /// without being an advancing tick. KO slow holds scenery even on its
    /// every-third-tick combat advance. Render calls never move this clock.
    pub(crate) fn tick_far_effects(&mut self, tomb_wake: f32) {
        if self.m.freeze <= 0.0 && self.m.hitstop <= 0.0 && self.m.slow <= 0.0 {
            self.far_effect_ticks += 1;
            self.tomb_wake = tomb_wake;
        }
    }

    pub(crate) fn step_sim<H: MatchHooks>(
        &mut self,
        hooks: &mut H,
        step: impl FnOnce(&mut Match, &mut ObserveHooks<'_, H>),
    ) {
        // Test the entry state: the initiating Super/KO tick still publishes
        // its cue, while even the final countdown tick (and KO's 1-in-3
        // full sim ticks) cannot advance the background.
        let paused = self.m.freeze > 0.0 || self.m.slow > 0.0;
        let hold_blood_script = paused || self.m.hitstop > 0.0;
        self.setpieces.begin_step(paused);
        {
            let mut observed = ObserveHooks::new(hooks, (!paused).then_some(&mut self.setpieces));
            self.dragon_fx.step(&mut self.m, self.floor.as_ref(), &mut observed, step);
        }
        // Read entry AND newly raised holds. A last-countdown tick cannot
        // advance, and a contact cannot spawn sound under a new flash/KO.
        if !hold_blood_script && self.m.freeze <= 0.0 && self.m.slow <= 0.0
            && let Some(hand) = &mut self.kaiu {
            if self.m.phase == "fight" {
                let final_round = self.m.f.iter().all(|f| f.wins + 1.0 >= self.m.opts.rounds);
                // Reserve the last five seconds plus the complete 3.2 s exit.
                let permit = self.m.train.is_some() || self.m.opts.timer <= 0.0 || !final_round || self.m.clock > 9.0;
                let flash = self.setpieces.events().iter().any(|e| matches!(e, crate::setpieces::FightHook::SuperFlash { .. }));
                if !flash && hand.tick(&self.setpieces, permit) {
                    hooks.sfx(if hand.frame().unwrap().right { "kaiuGripRight" } else { "kaiuGripLeft" });
                }
            } else {
                hand.end_round();
            }
        }
        // Independent of the suspended far-effects clock: JS eases even on
        // held frames and reads the counters after they have decremented.
        if let Some(dim) = &mut self.arena_dim {
            dim.advance(self.m.freeze > 0.0, self.m.phase == "ko" && self.m.slow > 0.0);
        }
        self.advance_drops();
        if !hold_blood_script {
            self.blood_script.advance(&self.m, self.floor.as_ref());
        }
        if let Some(steppe) = self.steppe.as_mut() {
            steppe.observe(&self.setpieces);
        }
    }

    /// Drive every bound controller from the fresh fighter state. Pose errors
    /// (or a missing pack) fall back to the procedural still so the scene
    /// never blanks mid-match.
    pub fn update_anim(&mut self) {
        self.anim_t += 1.0 / 60.0;
        for i in 0..2 {
            let f = &self.m.f[i];
            let ctx = MatchContext {
                phase: self.m.phase,
                pf: self.m.pf,
                fight_frame: self.m.fight_frame,
                ko_winner: self.m.ko_winner,
                ko_loser: self.m.ko_loser,
                hit_role: f.visual_hit_role,
            };
            let heavy_equipment = self.allow_heavy_equipment_underlay(i);
            if let Some(c) = self.ctrls[i].as_mut().filter(|c| !c.library().manifest().entries.is_empty() || heavy_equipment || (f.state == rokugan_sim::fighter::State::Hitstun && f.grounded())) {
                let attacker_low = self.m.f[1-i].move_.as_ref().is_some_and(|m| m.crouch || m.guard == "low");
                match c.update_with_hit_height(f, &ctx, attacker_low) {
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
            if let Some(asset) = &self.assets[i]
                && let Some((joint, bind)) = asset.wardrobe_neck()
                && let Some((model, palette)) = self.actor_pose(i, asset)
            {
                // Follow the posed neck, not the sim hip or the draw cadence.
                // Stage-specific mesh-floor corrections are not neck impulses.
                let neck = palette[joint].transform_point3(bind);
                self.wardrobe_falls[i].update(ctx.pf, f.facing < 0.0, model, neck, asset.height);
            }
        }
        self.apply_idle_equipment();
        self.apply_mitsue_heavy_arm();
        self.apply_club_contact();
        self.apply_head_hits();
        self.apply_heavy_equipment();
        self.sync_club_grips();
        self.finish_ponytails();
        if self.show_true_form && let Some(body) = &mut self.true_form {
            let donor = self.assets[1].as_ref().zip(self.poses[1].as_ref());
            let gap = self.ctrls[1].as_ref().is_none_or(|c| c.selection().gap);
            body.pose(&self.m.f[1], donor, gap, self.anim_t);
        }
    }

    fn finish_ponytails(&mut self) {
        for i in 0..2 {
            let Some(asset) = &self.assets[i] else { continue };
            let Some(rig) = asset.ponytail_rig() else { continue };
            let mut flow = std::mem::take(&mut self.ponytails[i]);
            if let Some((model, base)) = self.seated_actor_pose(i, asset) {
                flow.update(rig, self.m.time, model, base);
            }
            self.ponytails[i] = flow;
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

    /// Frame a one-shot smoke capture at the final fighter positions. This is
    /// the fixed point of `FightCamera::update`, with the same arena clamp but
    /// without easing from spawn or advancing the bout.
    pub(crate) fn smoke_camera(&self, aspect: f32) -> Camera {
        frame_fighters(&self.camera.framing, &self.fighter_frames(), aspect.max(0.1)).camera()
    }

    fn actor_pose(&self, i: usize, asset: &FighterAsset) -> Option<(Mat4, &[Mat4])> {
        if let Some(p) = &self.poses[i] {
            // The animation root already carries feet compensation. Do not
            // run it through `placement`, which subtracts `feet_y` again.
            return Some((
                asset.placement_from_anim_root(p.root.position, p.root.facing, p.root.yaw),
                &p.skinning,
            ));
        }
        let f = &self.m.f[i];
        self.stills[i].as_deref().map(|s| (
            asset.placement(
                Vec3::new(f.x as f32, f.y as f32, f.z as f32),
                if f.facing >= 0.0 { 1.0 } else { -1.0 },
            ),
            s,
        ))
    }

    // Use the same model placement for paired sockets and actual draws, including
    // the stage and visible-geometry floor corrections. The sim plane is untouched.
    fn seated_actor_pose(&self, i: usize, a: &FighterAsset) -> Option<(Mat4, &[Mat4])> {
        let (mut transform, palette) = self.actor_pose(i, a)?;
        let mut ground = self.m.f[i].y as f32;
        if let Some(floor) = &self.floor {
            let sole = transform.transform_point3(Vec3::Y * a.feet_y);
            if let Some(y) = floor.at(sole.x, sole.z) {
                transform.w_axis.y += y;
                ground += y;
            }
        }
        // Anim grounds probe vertices; a visibly sunken full mesh must not
        // disappear through the painted plane. Leave ≤2 cm residuals alone.
        let deficit = ground - posed_min_y(a, palette, transform);
        if deficit > 0.02 {
            transform.w_axis.y += deficit;
        }
        Some((transform, palette))
    }

    /// Build render instances from the latest poses (or stills). Sides without
    /// a renderer handle are skipped.
    pub fn instances(&self) -> Vec<FighterInstance<'_>> {
        self.collect_instances(false).0
    }

    /// Full draw list, with the body count kept separate for the boss overlay.
    /// Preview and all fight draw paths use this same post-seating placement.
    pub(crate) fn render_instances(&self) -> (Vec<FighterInstance<'_>>, usize) {
        self.collect_instances(true)
    }

    fn collect_instances(&self, with_props: bool) -> (Vec<FighterInstance<'_>>, usize) {
        let mut out = Vec::with_capacity(2);
        let mut carried = Vec::new();
        for i in 0..2 {
            if i == 1 && self.show_true_form && let Some(body) = &self.true_form {
                if let Some(fighter) = body.handle && !body.skinning.is_empty() {
                    out.push(FighterInstance { fighter, transform: body.transform,
                        palette: &body.skinning, tint: Vec3::ONE, flash: 0.0, wardrobe_offset: Vec3::ZERO });
                }
                continue;
            }
            let (Some(a), Some(rid)) = (&self.assets[i], self.rid[i]) else { continue; };
            let Some((transform, palette)) = self.seated_actor_pose(i, a) else { continue; };
            let body = FighterInstance {
                fighter: rid, transform, palette, tint: Vec3::ONE, flash: 0.0,
                wardrobe_offset: self.wardrobe_falls[i].offset(),
            };
            if with_props { self.collect_props(i, &body, &mut carried); }
            let palette = if a.ponytail_rig().is_some() { self.ponytails[i].draw_palette(palette) } else { palette };
            out.push(FighterInstance { palette, ..body });
        }
        let body_count = out.len();
        out.extend(carried);
        if with_props { self.collect_stock_flights(&mut out); }
        (out, body_count)
    }

    pub(crate) fn disable_arena_dim(&mut self) {
        self.arena_dim = None;
    }

    pub(crate) fn arena_dim(&self) -> f32 {
        self.arena_dim.as_ref().map_or(0.0, ArenaDim::factor)
    }

    /// Assemble a renderable scene from an advanced camera + built instances.
    pub fn scene<'a>(&'a self, camera: Camera, instances: &'a [FighterInstance<'a>], time: f32) -> FrameScene<'a> {
        let mut environment = self.environment;
        environment.paint_dim = self.arena_dim();
        if self.steppe.is_some() {
            let light = self.setpieces.time_of_day().lighting();
            environment.key_color *= light.key_rgb;
            environment.fog *= light.fog_rgb;
        }
        FrameScene {
            camera,
            fighters: instances,
            arena: self.arena_id,
            environment,
            time,
            dragons: self.dragon_frames(instances),
            blood_script: self.blood_script.frame(),
            far_effects: FarEffectFrame { seconds: self.far_effect_ticks as f32 / 60.0, tomb_wake: self.tomb_wake, hand: self.kaiu_frame() },
        }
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

    /// Read the current dojo rectangles without advancing or modifying the sim.
    pub fn training_boxes(&self) -> Vec<rokugan_render::WireRect> {
        if self.m.phase != "fight" || !self.m.train.as_ref().is_some_and(|t| t.boxes) {
            return Vec::new();
        }

        let mut boxes = Vec::with_capacity(4);
        for f in &self.m.f {
            // The native diorama seats fighters on physical stage support.
            // Apply only that visual translation, not pose or rig offsets.
            let ground = self.floor.as_ref()
                .and_then(|floor| floor.at(f.x as f32, f.z as f32))
                .unwrap_or(0.0);
            let z = (f.z + 0.02) as f32;
            // TrainViz shows the neutral hurtbox and the full same-lane reach,
            // not a box adjusted for this opponent's move or depth gap.
            let hit = if f.is_active() { f.hitbox(0.0) } else { None };
            for (bounds, srgb) in [(f.hurtbox(None), [0x39, 0xd7, 0xff]), (hit, [0xff, 0x33, 0x55])] {
                if let Some(b) = bounds {
                    boxes.push(rokugan_render::WireRect {
                        min: [b.x0 as f32, b.y0 as f32 + ground],
                        max: [b.x1 as f32, b.y1 as f32 + ground],
                        z,
                        srgb,
                        alpha: 0.95,
                    });
                }
            }
        }
        boxes
    }

    /// Toggle training hitbox display; the render hook reads this flag.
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
