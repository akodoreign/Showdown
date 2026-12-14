//! A small driver shared by the showcase example: loads fighters + arena,
//! poses them (procedural test pose until the anim unit lands), frames
//! them with [`FightCamera`] and renders either headless (PNG) or in a
//! winit window.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use glam::{Mat4, Vec3};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::arenas::{Environment, arena_def};
use crate::assets::{ArenaAsset, FighterAsset};
use crate::camera::{FightCamera, FighterFrame, Framing};
use crate::gpu::{ArenaId, FighterId, FighterInstance, FrameScene, RenderError, Renderer};
use crate::skin::test_pose;

pub type BoxError = Box<dyn std::error::Error>;

/// Fighters standing on an arena, framed by the side camera.
pub struct Showcase {
    pub fighters: Vec<FighterAsset>,
    ids: Vec<FighterId>,
    arena: Option<ArenaId>,
    pub environment: Environment,
    /// Feet positions (world); fighter 0 faces +X, the rest face -X.
    pub positions: Vec<Vec3>,
    pub camera: FightCamera,
    /// Freeze the test pose at this time (headless stills) instead of animating.
    pub pose_time: Option<f32>,
}

impl Showcase {
    /// Load `fighter_ids` (1 or more) and an optional arena id into `renderer`.
    pub fn load(renderer: &mut Renderer, root: &Path, fighter_ids: &[String], arena: Option<&str>) -> Result<Showcase, BoxError> {
        let mut fighters = Vec::new();
        let mut ids = Vec::new();
        for id in fighter_ids {
            let f = FighterAsset::load_id(root, id).map_err(|e| format!("fighter {id}: {e}"))?;
            ids.push(renderer.add_fighter(&f)?);
            fighters.push(f);
        }
        let (arena, environment, half, asset) = match arena {
            Some(a) => {
                let def = arena_def(a).ok_or_else(|| format!("unknown arena {a:?}"))?;
                let asset = ArenaAsset::load_id(root, def).map_err(|e| format!("arena {a}: {e}"))?;
                let half = asset.max.x.min(-asset.min.x).max(4.0);
                (Some(renderer.add_arena(&asset)), Environment::for_arena(def), half, Some(asset))
            }
            None => (None, Environment::neutral(), 8.0, None),
        };
        let n = fighters.len();
        let positions = (0..n).map(|i| {
            let x = if n == 1 { 0.0 } else { -1.5 + 3.0 * i as f32 / (n - 1) as f32 };
            let y = asset.as_ref().and_then(|a| a.lane_support(x, 0.0)).unwrap_or(0.0);
            Vec3::new(x, y, 0.0)
        }).collect();
        let framing = Framing { scenery_half_width: half, ..Framing::default() };
        let mut s = Showcase { fighters, ids, arena, environment, positions, camera: FightCamera::new(framing, &[], renderer.aspect()), pose_time: None };
        s.camera = FightCamera::new(framing, &s.frames(), renderer.aspect());
        Ok(s)
    }

    fn frames(&self) -> Vec<FighterFrame> {
        self.fighters.iter().zip(&self.positions).map(|(f, p)| FighterFrame { position: *p, height: f.height }).collect()
    }

    /// Advance the camera by `dt` and render the frame at time `t`.
    pub fn draw(&mut self, renderer: &mut Renderer, t: f32, dt: f32) -> Result<(), RenderError> {
        let pt = self.pose_time.unwrap_or(t);
        let palettes: Vec<Vec<Mat4>> = self.fighters.iter().enumerate().map(|(i, f)| test_pose(&f.rig, pt + i as f32 * 0.7)).collect();
        let instances: Vec<FighterInstance> = self
            .fighters
            .iter()
            .enumerate()
            .map(|(i, f)| FighterInstance {
                fighter: self.ids[i],
                transform: f.placement(self.positions[i], if i == 0 { 1.0 } else { -1.0 }),
                palette: &palettes[i],
                tint: Vec3::ONE,
                flash: 0.0,
                wardrobe_offset: Vec3::ZERO,
            })
            .collect();
        let frames = self.frames();
        let camera = self.camera.update(&frames, renderer.aspect(), dt);
        let scene = FrameScene { camera, fighters: &instances, arena: self.arena, environment: self.environment, time: t,
            far_effects: crate::backdrop::FarEffectFrame { seconds: t, ..Default::default() },
            dragons: [None; 2], blood_script: Default::default() };
        renderer.render(&scene)
    }
}

/// Render one still to `out` (PNG) at `width` x `height`.
pub fn render_png(root: &Path, fighter_ids: &[String], arena: Option<&str>, width: u32, height: u32, out: &Path) -> Result<String, BoxError> {
    let mut r = Renderer::headless(width, height)?;
    r.shadows = std::env::var_os("ROKUGAN_NO_SHADOWS").is_none();
    r.lane_cut = std::env::var_os("ROKUGAN_NO_LANE_CUT").is_none();
    r.debug_view = std::env::var("ROKUGAN_DEBUG_VIEW").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut s = Showcase::load(&mut r, root, fighter_ids, arena)?;
    s.pose_time = Some(0.8);
    s.draw(&mut r, 0.8, 0.0)?;
    let img = r.read_pixels()?;
    image::save_buffer_with_format(out, &img.rgba, img.width, img.height, image::ColorType::Rgba8, image::ImageFormat::Png)?;
    Ok(format!("{} msaa x{}", r.adapter_description(), r.msaa_samples()))
}

struct WindowApp {
    root: std::path::PathBuf,
    fighter_ids: Vec<String>,
    arena: Option<String>,
    quit_after: Option<f32>,
    state: Option<(Arc<Window>, Renderer, Showcase)>,
    start: Instant,
    last: Instant,
    frames: u64,
    held: std::collections::HashSet<KeyCode>,
    error: Option<BoxError>,
}

impl WindowApp {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<(), BoxError> {
        let attrs = Window::default_attributes().with_title("Rokugan Showdown — renderer showcase").with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(el.create_window(attrs)?);
        let mut renderer = Renderer::new(window.clone())?;
        let s = Showcase::load(&mut renderer, &self.root, &self.fighter_ids, self.arena.as_deref())?;
        eprintln!("window renderer: {} msaa x{}", renderer.adapter_description(), renderer.msaa_samples());
        window.request_redraw();
        self.state = Some((window, renderer, s));
        self.start = Instant::now();
        self.last = self.start;
        Ok(())
    }
}

impl ApplicationHandler for WindowApp {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.state.is_none() {
            if let Err(e) = self.init(el) {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some((window, renderer, show)) = &mut self.state else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => renderer.resize(size.width, size.height),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if event.state == ElementState::Pressed {
                        if code == KeyCode::Escape {
                            el.exit();
                        }
                        self.held.insert(code);
                    } else {
                        self.held.remove(&code);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - self.last).as_secs_f32().min(0.1);
                self.last = now;
                let t = (now - self.start).as_secs_f32();
                // Move fighter 0 with A/D, the last fighter with the arrows:
                // watch the camera pan and zoom with separation.
                let speed = 3.0 * dt;
                let last = show.positions.len() - 1;
                let axis = |neg: KeyCode, pos: KeyCode| (self.held.contains(&pos) as i32 - self.held.contains(&neg) as i32) as f32;
                show.positions[0].x += axis(KeyCode::KeyA, KeyCode::KeyD) * speed;
                show.positions[last].x += axis(KeyCode::ArrowLeft, KeyCode::ArrowRight) * speed;
                for p in &mut show.positions {
                    p.x = p.x.clamp(-7.0, 7.0);
                }
                if let Err(e) = show.draw(renderer, t, dt) {
                    self.error = Some(e.into());
                    el.exit();
                    return;
                }
                self.frames += 1;
                if self.quit_after.is_some_and(|q| t >= q) {
                    eprintln!("window: {} frames in {:.2}s ({:.1} fps)", self.frames, t, self.frames as f32 / t.max(1e-3));
                    el.exit();
                }
                window.request_redraw();
            }
            _ => {}
        }
    }
}

/// Open an interactive window (A/D and arrow keys move the fighters,
/// Esc quits). `quit_after` closes it after that many seconds (smoke tests).
pub fn run_window(root: &Path, fighter_ids: &[String], arena: Option<&str>, quit_after: Option<f32>) -> Result<(), BoxError> {
    let el = EventLoop::new()?;
    el.set_control_flow(ControlFlow::Poll);
    let mut app = WindowApp {
        root: root.to_path_buf(),
        fighter_ids: fighter_ids.to_vec(),
        arena: arena.map(str::to_string),
        quit_after,
        state: None,
        start: Instant::now(),
        last: Instant::now(),
        frames: 0,
        held: Default::default(),
        error: None,
    };
    el.run_app(&mut app)?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
