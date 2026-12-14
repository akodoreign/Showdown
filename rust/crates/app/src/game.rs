//! Windowed game: winit loop + fixed 60 Hz sim + composite presentation +
//! the host half of the mode machine.
//!
//! Loop shape (per redraw): drain wall-clock into fixed ticks (input poll →
//! sim step → anim update, audio hooks firing inside the step), then present
//! once: ui render from an [`AppFlow`] snapshot → headless 3D render →
//! readback blit + egui paint → swap.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rokugan_audio::hooks::AudioMatchHooks;
use rokugan_audio::{AudioEngine, MenuSound};
use rokugan_input::{InputHub, MenuNav};
use rokugan_render::Renderer;
use rokugan_sim::matchsim::Training;
use rokugan_ui::{AppFlow, MatchSetup, Mode, Screen, Settings, TrainingAction, Ui, egui, egui_winit};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::cli::Cli;
use crate::composite::Composite;
use crate::flow::{Flow, FlowEffect};
use crate::hooks::{Counts, HudState, TickHooks};
use crate::runtime::{MatchRuntime, RenderCache, StartParams};
use crate::save::{SaveFile, save_path};
use crate::{app_root, motion_root};
use crate::boss::BossBout;
use rokugan_story::{EndingKind, iuchiban::{ActiveForm, BossSetup}};
mod menu;
mod tour;
mod encounter_player;
use encounter_player::EncounterPlayer;
use menu::Menus;

/// One fixed sim tick (seconds). The sim is deterministic per tick; wall-clock
/// only decides how many ticks run per presented frame.
const TICK: f64 = 1.0 / 60.0;
/// Max ticks per frame before the backlog is dropped (spiral-of-death guard).
const MAX_TICKS_PER_FRAME: usize = 8;

/// What a windowed session did — printed by `main`, used by `--window-secs`.
#[derive(Clone, Debug)]
pub struct Report {
    pub frames: u64,
    pub ticks: u64,
    pub secs: f64,
}

impl Report {
    pub fn summary(&self) -> String {
        format!(
            "window: {} frames in {:.2}s ({:.1} fps), {} sim ticks",
            self.frames,
            self.secs,
            self.frames as f64 / self.secs.max(1e-9),
            self.ticks
        )
    }
}

/// Open the window and run until closed (or `--window-secs` elapses).
pub fn run_windowed(cli: &Cli) -> Result<Report, String> {
    let mut app = GameApp::new(cli)?;
    let el = EventLoop::new().map_err(|e| format!("event loop: {e}"))?;
    el.set_control_flow(ControlFlow::Poll);
    el.run_app(&mut app).map_err(|e| format!("event loop run: {e}"))?;
    // Shutdown guard: any delta retained by a final skipped paint must not trip
    // epaint's unapplied-delta Drop assertion when `app` goes out of scope.
    app.pending_delta.clear();
    match app.error {
        Some(e) => Err(e),
        None => Ok(app.report()),
    }
}

// The callback owns the player; dropping it stops playback and destroys the
// child window. The opener is the only native dependency of the host handoff.
type EncounterPoll = Box<dyn FnMut() -> bool>;
type OpenEncounter = fn(Option<&Window>, &std::path::Path, &str, f32) -> Option<EncounterPoll>;

fn open_native_encounter(
    window: Option<&Window>, root: &std::path::Path, movie: &str, volume: f32,
) -> Option<EncounterPoll> {
    let mut player = EncounterPlayer::open(window?, root, movie, volume)?;
    Some(Box::new(move || player.update()))
}

// Keep the bridge's physical state current without delivering movie commands.
fn encounter_ui_state_event(event: &WindowEvent) -> bool {
    matches!(event, WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Released)
        || matches!(event, WindowEvent::MouseInput { state: ElementState::Released, .. }
            | WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. }
            | WindowEvent::ModifiersChanged(_) | WindowEvent::Focused(_))
}

struct GameApp {
    cli: Cli,
    root: PathBuf,
    save: SaveFile,
    save_file: Option<PathBuf>,
    flow: Flow,
    menus: Menus,
    boss: Option<BossBout>,
    hub: InputHub,
    engine: AudioEngine<kira::DefaultBackend>,
    ui: Ui,
    // Drop the player before its owning HWND. No runtime is started until
    // playback ends (or is skipped / fails).
    encounter: Option<(EncounterPoll, MatchSetup)>,
    open_encounter: OpenEncounter,
    encounter_skip_key: Option<KeyCode>,
    window: Option<Arc<Window>>,
    composite: Option<Composite>,
    /// Headless 3D target; the [`Composite`] reads it back each frame.
    renderer: Option<Renderer>,
    render_cache: RenderCache,
    scene_player: crate::runtime::story_stage::ScenePlayer,
    staged_overlay: bool,
    story_hold: Option<(usize, u8)>,
    story_enter_held: bool,
    bridge: Option<egui_winit::State>,
    runtime: Option<MatchRuntime>,
    hud: HudState,
    counts: Counts,
    /// Menu pulses OR-accumulated between draws (README: consume once).
    pending_nav: MenuNav,
    key_edge: Option<KeyCode>,
    discard_ui_edges: bool,
    /// UI texture deltas that outlive a skipped paint. epaint debug-asserts when
    /// a non-empty `TexturesDelta` is dropped, so retained deltas must be merged
    /// here and their (never-consumed) `free` entries cleared by the composite.
    pending_delta: egui::epaint::textures::TexturesDelta,
    tick_count: u64,
    acc: f64,
    last: Instant,
    start: Instant,
    frames: u64,
    tour: tour::Tour,
    showcase: Option<tour::showcase::Showcase>,
    window_activity: bool,
    current_seed: u32,
    step_request: bool,
    render_warned: bool,
    quit_requested: bool,
    error: Option<String>,
}

impl GameApp {
    fn new(cli: &Cli) -> Result<Self, String> {
        let root = app_root().ok_or_else(|| "repo root not found (set ROKUGAN_ROOT)".to_string())?;
        let save_file = save_path();
        // ADR-006 fresh saves: with no file yet, seed the defaults from the CLI.
        let save = match save_file.as_deref() {
            Some(p) if p.exists() => SaveFile::load(p),
            _ => {
                let mut s = SaveFile::default();
                s.difficulty = cli.difficulty;
                s.seed = cli.seed;
                s.last_p1 = cli.fighters[0].clone();
                s.last_p2 = cli.fighters[1].clone();
                if let Some(mode) = cli.stage_mode { s.stage_mode = mode; }
                s
            }
        };
        let hub = InputHub::new(save.settings.input.clone());
        Self::from_session(cli, root, save_file, save, hub)
    }

    fn from_session(
        cli: &Cli,
        root: PathBuf,
        save_file: Option<PathBuf>,
        save: SaveFile,
        hub: InputHub,
    ) -> Result<Self, String> {
        let asset_root = rokugan_audio::AssetRoot::discover();
        let engine = if cli.silent() {
            AudioEngine::headless(save.settings.audio.clone(), asset_root)
        } else {
            AudioEngine::new(save.settings.audio.clone(), asset_root)
        };
        if let Some(d) = engine.degraded() {
            eprintln!("app: audio degraded to silent: {d}");
        }
        let ui = Ui::init(&root).map_err(|e| format!("ui init: {}", e.0))?;
        let current_seed = save.seed;
        let showcase = cli.tour.then(|| tour::showcase::Showcase::new(cli, &root, ui.context()));
        Ok(Self {
            cli: cli.clone(),
            root,
            save,
            save_file: if cli.tour { None } else { save_file },
            showcase,
            flow: Flow::new(),
            menus: Menus::default(),
            boss: None,
            hub,
            engine,
            ui,
            encounter: None,
            open_encounter: open_native_encounter,
            encounter_skip_key: None,
            window: None,
            composite: None,
            renderer: None,
            render_cache: RenderCache::default(),
            scene_player: Default::default(),
            staged_overlay: false,
            story_hold: None,
            story_enter_held: false,
            bridge: None,
            runtime: None,
            hud: HudState::default(),
            counts: Counts::default(),
            pending_nav: MenuNav::default(),
            key_edge: None,
            discard_ui_edges: false,
            pending_delta: Default::default(),
            tick_count: 0,
            acc: 0.0,
            last: Instant::now(),
            start: Instant::now(),
            frames: 0,
            tour: tour::Tour::default(),
            window_activity: false,
            current_seed,
            step_request: false,
            render_warned: false,
            quit_requested: false,
            error: None,
        })
    }

    fn report(&self) -> Report {
        Report { frames: self.frames, ticks: self.tick_count, secs: self.start.elapsed().as_secs_f64() }
    }

    // ---- window bootstrap ----

    fn init_window(&mut self, el: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title("Rokugan Showdown")
            .with_inner_size(LogicalSize::new(
                self.save.settings.video.resolution[0] as f64,
                self.save.settings.video.resolution[1] as f64,
            ));
        let window = match el.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.error = Some(format!("window: {e}"));
                el.exit();
                return;
            }
        };
        let size = window.inner_size();
        let (w, h) = (size.width.max(16), size.height.max(16));
        let renderer = Renderer::headless(w, h).map(|mut renderer| {
            renderer.shadows = std::env::var_os("ROKUGAN_NO_SHADOWS").is_none() && self.save.settings.video.shadows;
            renderer.lane_cut = std::env::var_os("ROKUGAN_NO_LANE_CUT").is_none();
            renderer.debug_view = std::env::var("ROKUGAN_DEBUG_VIEW").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            renderer
        }).map_err(|e| eprintln!("app: 3D renderer unavailable ({e}); using UI-only presentation")).ok();
        let composite = match Composite::new(&window, self.save.settings.video.vsync) {
            Ok(c) => c,
            Err(e) => {
                self.error = Some(format!("composite: {e}"));
                el.exit();
                return;
            }
        };
        let bridge = egui_winit::State::new(
            self.ui.context().clone(),
            egui::ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        eprintln!("app: window {w}x{h}; 3D via headless renderer + readback composite");
        self.ui.resize([w, h], window.scale_factor() as f32);
        self.window = Some(window);
        self.renderer = renderer;
        self.composite = Some(composite);
        self.bridge = Some(bridge);
        self.start_cli_match();
        self.start = Instant::now();
        self.last = self.start;
        if let Some(win) = &self.window {
            win.request_redraw();
        }
    }

    fn start_cli_match(&mut self) {
        if self.cli.tour {
            self.start_showcase();
        } else if self.cli.training {
            self.apply_ui_action(rokugan_ui::FrameAction::Start(MatchSetup {
                mode: Mode::Training,
                fighters: self.cli.fighters.clone(),
                outfits: [None, None],
                arena: self.cli.arena.clone().unwrap_or_default(),
            }));
        }
    }

    fn resize_chain(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if let Some(r) = self.renderer.as_mut() {
            r.resize(w, h);
        }
        if let Some(c) = self.composite.as_mut() {
            c.resize(w, h);
        }
        let scale = self.window.as_ref().map(|w| w.scale_factor() as f32).unwrap_or(1.0);
        self.ui.resize([w, h], scale);
    }

    // ---- match lifecycle ----

    fn ignore_skip_repeat(&mut self, code: KeyCode, state: ElementState, repeat: bool, synthetic: bool) -> bool {
        if self.encounter_skip_key != Some(code) { return false; }
        if state == ElementState::Pressed && (repeat || synthetic) { return true; }
        // Let key-up reach egui. A new physical press also rearms after a lost key-up.
        if !synthetic { self.encounter_skip_key = None; }
        false
    }

    fn start_new_match(&mut self, setup: MatchSetup) {
        if let Some(movie) = crate::encounter::winter_court_video(&setup)
            && let Some(player) = (self.open_encounter)(
                self.window.as_deref(), &self.root, movie, self.encounter_volume(),
            )
        {
            self.engine.stop_music();
            self.engine.reset_bout_voices();
            self.runtime = None;
            self.boss = None;
            self.clear_encounter_inputs();
            if let Some(window) = &self.window {
                window.set_title("Rokugan Showdown — Esc or Space to skip movie");
            }
            self.encounter = Some((player, setup));
            return;
        }
        self.start_match(&setup, 0);
    }

    fn encounter_volume(&self) -> f32 {
        let audio = &self.save.settings.audio;
        if self.cli.silent() || audio.voice_lang == rokugan_audio::VoiceLang::Off {
            0.0
        } else {
            audio.voice
        }
    }

    fn clear_encounter_inputs(&mut self) {
        self.hub.on_blur();
        // Blur clears held keys but not sub-frame tap latches. Reapply the
        // *live* map and sample once so held pad buttons are not fresh edges.
        self.hub.set_config(self.hub.config().clone());
        self.hub.poll();
        self.pending_nav = MenuNav::default();
        self.key_edge = None;
        self.story_enter_held = false;
        self.story_hold = None;
        self.discard_ui_edges = true;
        self.step_request = false;
    }

    /// EOS and decoder failure both return false from the player. A skip
    /// takes the same one-shot continuation without polling the player again.
    fn advance_encounter(&mut self, skip: bool) -> bool {
        let Some((player, setup)) = self.encounter.take_if(|(poll, _)| skip || !poll()) else {
            return false;
        };
        drop(player); // Stop the film and its sound before fight music/voice.
        if let Some(window) = &self.window {
            window.set_title("Rokugan Showdown");
            window.request_redraw();
        }
        self.clear_encounter_inputs();
        self.start_match(&setup, 0);
        self.acc = 0.0;
        self.last = Instant::now();
        true
    }

    fn start_match(&mut self, setup: &MatchSetup, seed_bump: u32) {
        let seed = if let Some(run) = &self.flow.road {
            // A new/continued road bout consumes a session seed; pause/restart replays it.
            self.engine.reset_bout_voices();
            self.current_seed = rokugan_sim::rng::next_seed(run.seed);
            run.seed
        } else {
            let seed = self.current_seed.wrapping_add(seed_bump);
            self.current_seed = seed;
            self.save.seed = seed;
            seed
        };
        // Story and the Road both tag ordinary human vs CPU combat as Arcade.
        let cpu = [false, matches!(setup.mode, Mode::VersusCpu | Mode::Arcade)];
        let training = if matches!(setup.mode, Mode::Training) { Training::Basic } else { Training::Off };
        let arena = (!setup.arena.is_empty()).then_some(setup.arena.as_str());
        self.engine.load_voices(&setup.fighters[0]);
        self.engine.load_voices(&setup.fighters[1]);
        self.engine.reseed(seed);
        self.launch(&setup.fighters, Some(&setup.outfits), arena, seed, cpu, training);
    }

    /// Launch a fresh AI-vs-AI demo without changing the saved match seed,
    /// difficulty, story or player selection.
    fn start_tour_demo(&mut self, demo: tour::Demo) {
        self.runtime = None;
        for fighter in demo.fighters {
            self.engine.load_voices(fighter);
        }
        self.engine.reseed(demo.seed);
        let fighters = demo.fighters.map(str::to_owned);
        self.launch(
            &fighters,
            None,
            Some(demo.arena),
            demo.seed,
            [true, true],
            Training::Off,
        );
    }

    /// Build a fresh [`MatchRuntime`]; asset failures degrade inside (warn).
    fn launch(&mut self, fighters: &[String; 2], outfits: Option<&[Option<String>; 2]>, arena: Option<&str>, seed: u32, cpu: [bool; 2], training: Training) {
        let motion = motion_root(&self.root);
        let aspect = self.renderer.as_ref().map(|r| r.aspect()).unwrap_or(16.0 / 9.0);
        let params = StartParams {
            root: &self.root,
            motion_root: &motion,
            fighters: fighters.clone(),
            arena,
            // The CLI flag overrides the saved preference for this launch only.
            stage_mode: self.cli.stage_mode.unwrap_or(self.save.stage_mode),
            seed,
            difficulty: if self.flow.screen == Screen::Tour { 4.0 } else {
                self.flow.road.as_ref().map_or(self.save.difficulty, |r| r.difficulty(self.save.difficulty))
            },
            cpu,
            training,
            renderer: self.renderer.as_mut(),
            aspect,
        };
        let run = self.flow.story.as_ref().filter(|run| matches!(run.page(), Some(crate::story::Page::Fight { slot: None, .. })));
        self.boss = run.map(|run| BossBout::new(run.bracket));
        let boss_setup = run.map(|run| BossSetup::for_run(run.bracket));
        if let Some(setup) = &boss_setup {
            for id in setup.mask_forms() { self.engine.load_voices(id); }
        }
        self.hud = HudState::default();
        let res = {
            let ah = AudioMatchHooks::new(&mut self.engine);
            let mut th = TickHooks::new(Some(ah), &mut self.hud, &mut self.counts, self.tick_count);
            MatchRuntime::start_equipped(params, &mut th, boss_setup.as_ref(), Some(&mut self.render_cache),
                outfits.map(|picks| (self.ui.outfits(), picks)))
        };
        match res {
            Ok(mut rt) => {
                if self.flow.story.is_some() { rt.disable_arena_dim(); }
                self.runtime = Some(rt);
            }
            Err(e) => self.error = Some(format!("match start: {e}")),
        }
    }

    fn handle_effect(&mut self, eff: FlowEffect) {
        match eff {
            FlowEffect::None => {}
            FlowEffect::StorySfx(cue) => self.engine.on_sim_sfx(cue),
            FlowEffect::StoryTransition { next, watched } => {
                if let Some(id) = watched {
                    self.save.story.mark_dialogue_seen(id);
                    self.persist();
                }
                self.handle_effect(*next);
            }
            FlowEffect::StoryClear { fighter, ending, watched } => {
                if let Some(id) = watched { self.save.story.mark_dialogue_seen(id); }
                self.save.story.mark_run_completed(fighter, ending);
                self.persist();
                self.menus.finish_story(ending == EndingKind::True);
            }
            FlowEffect::StartMatch(setup) => self.start_new_match(setup),
            FlowEffect::RestartMatch { fresh } => {
                if let Some(s) = self.flow.setup.clone() {
                    // fresh = new seed (Rematch/ArcadeNext); same seed replays.
                    self.start_match(&s, u32::from(fresh));
                }
            }
            FlowEffect::StopMatch => {
                self.runtime = None;
                self.boss = None;
            }
            FlowEffect::ApplySettings(s) => self.apply_settings(*s),
            FlowEffect::Training(t) => match t {
                TrainingAction::CycleDummy => {
                    if let Some(rt) = self.runtime.as_mut() {
                        rt.cycle_dummy();
                    }
                }
                TrainingAction::ToggleHitboxes => {
                    if let Some(rt) = self.runtime.as_mut() {
                        rt.toggle_boxes();
                    }
                }
                // "Advance exactly one fixed tick and return to hold".
                TrainingAction::Step => self.step_request = true,
            },
        }
    }

    fn apply_settings(&mut self, s: Settings) {
        self.engine.apply_settings(s.audio.clone());
        self.hub.set_config(s.input.clone());
        if let Some(r) = self.renderer.as_mut() {
            r.shadows = s.video.shadows;
        }
        if let Some(c) = self.composite.as_mut() {
            c.set_vsync(s.video.vsync);
        }
        if let Some(w) = self.window.as_ref() {
            // GAP (documented): winit 0.30 removed runtime Window::set_inner_size;
            // the resolution setting applies at window creation (next launch).
            // Fullscreen applies live below.
            let _ = w.set_fullscreen(if s.video.fullscreen {
                Some(winit::window::Fullscreen::Borderless(None))
            } else {
                None
            });
        }
        self.save.settings = s;
        self.persist();
    }

    fn persist(&self) {
        if let Some(p) = self.save_file.as_ref() {
            if let Err(e) = self.save.save(p) {
                eprintln!("app: save failed: {e}");
            }
        }
    }

    // ---- fixed tick ----

    fn sim_tick(&mut self) {
        if self.cli.tour {
            self.tick_showcase();
            self.tick_count += 1;
            return;
        }
        self.hub.poll();
        let nav = self.hub.menu_nav();
        let window_activity = std::mem::take(&mut self.window_activity);
        let main_menu = self.flow.screen == Screen::Title
            && self.flow.story.is_none() && self.flow.road.is_none()
            && self.menus.on_main_menu();
        let activity = window_activity
            || self.hub.pad_activity()
            || (main_menu && (self.hub.has_held_input() || !nav.is_idle()));
        let over = self.runtime.as_ref().is_some_and(MatchRuntime::over);
        match self.tour.tick(self.flow.screen, main_menu, activity, over) {
            tour::Tick::Stay => {}
            tour::Tick::Launch(demo) => {
                self.flow.screen = Screen::Tour;
                self.pending_nav = MenuNav::default();
                self.start_tour_demo(demo);
            }
            tour::Tick::Exit => {
                self.pending_nav = MenuNav::default();
                self.key_edge = None;
                self.apply_ui_action(rokugan_ui::FrameAction::Navigate(Screen::Title));
                self.tick_count += 1;
                return;
            }
        }
        let nav = if self.flow.screen == Screen::Tour { MenuNav::default() } else { nav };
        self.pending_nav.up |= nav.up;
        self.pending_nav.down |= nav.down;
        self.pending_nav.left |= nav.left;
        self.pending_nav.right |= nav.right;
        self.pending_nav.confirm |= nav.confirm;
        self.pending_nav.back |= nav.back;
        self.pending_nav.pause |= nav.pause;

        // Pause pulse during live combat (FrameAction has no Pause variant, so
        // the host owns this transition — README item 4).
        if nav.pause && self.flow.note_pause_pulse() {
            self.pending_nav = MenuNav::default();
            self.discard_ui_edges = true;
            self.engine.menu(MenuSound::Pause);
        }
        // Tap still advances a line. A held confirm skips only its original
        // group; crossing a bracket or a cut never arms a second skip.
        let held_confirm = self.story_enter_held || [1,2].iter().any(|&side| {
            let p = self.hub.cur_state(side); p.a || p.c
        });
        if !held_confirm { self.story_hold = None; }
        else if self.flow.screen == Screen::Title
            && let Some(crate::story::Page::Scene { group, .. }) = self.flow.story.as_ref().and_then(|r|r.page()) {
            let (origin, ticks) = self.story_hold.get_or_insert((*group,0));
            if origin == group {
                *ticks = ticks.saturating_add(1);
                if *ticks == 45 {
                    self.pending_nav = MenuNav::default();
                    self.discard_ui_edges = true;
                    let effect = self.flow.skip_story_scene();
                    self.handle_effect(effect);
                }
            }
        }
        if !self.pending_nav.confirm && !self.pending_nav.back {
            let effect = self.flow.tick_story();
            self.handle_effect(effect);
        }

        let over = self.runtime.as_ref().is_some_and(|r| r.over());
        let forced = std::mem::replace(&mut self.step_request, false);
        let active = (self.flow.sim_active() && !over) || forced;
        if active && self.runtime.is_some() {
            {
                let ah = AudioMatchHooks::new(&mut self.engine);
                let mut th = TickHooks::new(Some(ah), &mut self.hud, &mut self.counts, self.tick_count + 1);
                if let Some(rt) = self.runtime.as_mut() {
                    if self.flow.screen == Screen::Tour {
                        rt.tick(&mut crate::runtime::NullInput, &mut th);
                    } else if let Some(boss) = self.boss.as_mut() {
                        boss.tick(rt, &mut self.hub, &mut th);
                    } else {
                        rt.tick(&mut self.hub, &mut th);
                    }
                }
            }
            if let Some(rt) = self.runtime.as_ref() {
                // Stereo pan follows the fighters (real audio seam).
                self.engine.set_fighter_positions(rt.m.f[0].x as f32, rt.m.f[1].x as f32);
                if rt.over() && self.flow.road.is_some() && self.flow.screen == Screen::Match {
                    self.pending_nav = MenuNav::default();
                    self.discard_ui_edges = true;
                    self.flow.road_match_over(rt.m.winner);
                }
            }
        }
        self.tick_count += 1;
    }

    // ---- presentation ----

    // Resolve the first post-bout frame before consuming its menu inputs.
    // Kept at the redraw boundary; this step does not need a window or painter.
    fn resolve_results(&mut self) {
        if let Some(rt) = self.runtime.as_ref().filter(|r| r.over()) {
            if self.flow.story.is_some() {
                if self.flow.screen == Screen::Match {
                    self.pending_nav = MenuNav::default();
                    self.discard_ui_edges = true; // Discard combat edges on the first post-bout draw.
                    self.flow.story_match_over(rt.m.winner);
                }
            } else {
                self.flow.note_match_over();
            }
        }
    }

    fn draw(&mut self, el: &ActiveEventLoop) {
        let Some(window) = self.window.clone() else { return };
        let now = Instant::now();
        if self.encounter.is_some() {
            if self.quit_requested || self.cli.window_secs.is_some_and(|s| now.duration_since(self.start).as_secs_f64() >= s) {
                self.encounter = None;
                el.exit();
                return;
            }
            self.hub.poll();
            let nav = self.hub.menu_nav();
            if self.advance_encounter(nav.back || nav.pause) {
                el.set_control_flow(ControlFlow::Poll);
            } else {
                el.set_control_flow(ControlFlow::WaitUntil(now + Duration::from_millis(16)));
            }
            return;
        }
        let dt = (now - self.last).as_secs_f64().clamp(0.0, 0.25);
        self.last = now;

        // Fixed-step accumulator: the sim is deterministic per tick; the
        // display rate only decides how many ticks run per frame.
        self.acc += dt;
        let mut steps = 0;
        while self.acc >= TICK && steps < MAX_TICKS_PER_FRAME {
            self.sim_tick();
            self.acc -= TICK;
            steps += 1;
        }
        if steps == MAX_TICKS_PER_FRAME {
            self.acc = 0.0;
        }

        if !self.cli.tour { self.resolve_results(); }

        // Menu pulses outside combat get host-side sounds (the ui is silent).
        let nav = std::mem::take(&mut self.pending_nav);
        if !matches!(self.flow.screen, Screen::Match) {
            if nav.confirm {
                self.engine.menu(MenuSound::Confirm);
            } else if nav.back {
                self.engine.menu(MenuSound::Back);
            } else if nav.up || nav.down || nav.left || nav.right {
                self.engine.menu(MenuSound::Move);
            }
        }
        let key = self.key_edge.take();

        // Render before dispatching overlay input: the sampled camera, actor and
        // dialogue all belong to the same playhead, even if Next starts a fight.
        let frame = self.flow.story.as_ref().filter(|_| self.flow.screen == Screen::Title && self.renderer.is_some())
            .and_then(|run| run.staged_frame());
        let story_img = self.scene_player.present(&self.root, frame, |world,frame| {
            world.render(frame,&self.root,self.renderer.as_mut().expect("renderer checked"),&mut self.render_cache)
        });
        self.staged_overlay = story_img.is_some();
        if self.cli.tour { self.showcase_portrait(); }

        // Feed egui, then render the ui from a snapshot of host state.
        let mut raw = self.bridge.as_mut().map(|b| b.take_egui_input(&window)).unwrap_or_default();
        if self.cli.tour {
            raw.events.clear();
        }
        if self.flow.story.is_some() {
            raw.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Enter, repeat: true, .. }));
        }
        if std::mem::take(&mut self.discard_ui_edges) {
            raw.events.retain(|e| !matches!(e, egui::Event::Key { pressed: true, .. }));
        }
        let out = if self.uses_app_overlay() {
            Some(self.app_overlay(raw, nav, &window, story_img.as_ref().map_or(&[], |(_,m)|m.as_slice())))
        } else {
        self.ui.set_raw_input(raw);
        let (id0, id1) = match &self.runtime {
            Some(rt) => (rt.fighters[0].as_str(), rt.fighters[1].as_str()),
            None => ("", ""),
        };
        let feedback = self.hud.feedback(self.tick_count, [id0, id1]);
        let flow = AppFlow {
            screen: self.flow.screen,
            nav,
            bout: self.runtime.as_ref().map(|r| &r.m),
            feedback,
            tour_segment: self.tour.index(),
            arcade_next: false,
            mode: self.flow.mode,
            key_pressed: key,
            settings: Some(&self.save.settings),
        };
        let action = self.ui.render(&flow);
        let out = self.ui.take_output();
        if !self.cli.tour { self.apply_ui_action(action); }
        out
        };

        if self.encounter.is_some() {
            // Retain egui updates for the first post-film frame, but never
            // present a game/backdrop frame over the native video child.
            if let Some(mut o) = out {
                merge_delta(&mut self.pending_delta, &mut o.textures_delta);
                o.textures_delta.clear();
            }
            window.request_redraw();
            return;
        }

        // 3D pass: headless render → readback (the composite blits it).
        let dt32 = dt.min(0.1) as f32;
        let img = if self.showcase_select() { None } else if let Some((image,_)) = story_img { Some(image) } else if let (Some(rt), Some(r)) = (self.runtime.as_mut(), self.renderer.as_mut()) {
            let mut camera = rt.update_camera(r.aspect(), dt32);
            let (mut instances, body_count) = rt.render_instances();
            let mut blood_mist = None;
            if let Some(boss) = &self.boss {
                let kick = boss.kick();
                // QA note 2 fix: a pure rigid truck. The old push pulled
                // `target` toward the boss's FEET, tilting the optical axis
                // down until both heads left the top of frame at peak tell
                // (measured head y 0.335 -> -0.013, feet line 0.83 -> 0.47).
                // Translating eye and target by the same offset keeps the
                // axis — and the framing — intact; the sim stays untouched.
                let push = glam::Vec3::new(kick * 0.15, kick * 0.09, 0.0);
                camera.eye += push;
                camera.target += push;
                if boss.form() == ActiveForm::TrueForm && rt.shows_true_form() {
                    blood_mist = Some(rt.fighter_frames()[1].position);
                }
                if (rt.shows_true_form() || rt.rid[1].is_some()) && let Some(body) = instances[..body_count].last_mut() {
                    body.tint = match boss.form() {
                        ActiveForm::Stolen { .. } => glam::Vec3::new(1.15, 0.66, 0.68),
                        ActiveForm::Mirror => glam::Vec3::new(0.70, 0.79, 1.20),
                        ActiveForm::TrueForm if rt.shows_true_form() => glam::Vec3::ONE,
                        ActiveForm::TrueForm => glam::Vec3::new(1.35, 0.38, 0.46),
                    };
                    body.flash = kick * 0.65;
                }
            }
            let scene = rt.scene(camera, &instances, self.tick_count as f32 / 60.0);
            let boxes = rt.training_boxes();
            match r
                .render_with_wire_overlay(&scene, blood_mist, rt.steppe_frame().as_ref(), &boxes)
                .and_then(|()| r.read_pixels())
            {
                Ok(i) => Some(i),
                Err(e) => {
                    if !self.render_warned {
                        self.render_warned = true;
                        eprintln!("app: 3D render failed ({e}); showing backdrop");
                    }
                    None
                }
            }
        } else {
            None
        };

        // UI pass + present (one encoder: blit under egui, then swap).
        match out {
            Some(mut o) => {
                if let (Some(b), Some(w)) = (self.bridge.as_mut(), self.window.as_ref()) {
                    b.handle_platform_output(w, o.platform_output);
                }
                let prims = self.ui.context().tessellate(o.shapes, o.pixels_per_point);
                let ppp = o.pixels_per_point;
                merge_delta(&mut self.pending_delta, &mut o.textures_delta);
                // `from` is drained; clear the (now-empty) original so its Drop
                // assertion never sees leftovers if a paint was skipped above.
                o.textures_delta.clear();
                if let Some(c) = self.composite.as_mut() {
                    if let Err(e) = c.frame(img.as_ref(), Some((&prims, ppp)), &mut self.pending_delta) {
                        self.warn_composite(e);
                    }
                }
            }
            None => {
                if let Some(c) = self.composite.as_mut() {
                    if let Err(e) = c.frame(img.as_ref(), None, &mut self.pending_delta) {
                        self.warn_composite(e);
                    }
                }
            }
        }

        self.frames += 1;
        if self.quit_requested { el.exit(); return; }
        if let Some(q) = self.cli.window_secs {
            if now.duration_since(self.start).as_secs_f64() >= q {
                // main() prints the final summary from the returned Report.
                el.exit();
                return;
            }
        }
        window.request_redraw();
    }

    fn warn_composite(&mut self, e: String) {
        if !self.render_warned {
            self.render_warned = true;
            eprintln!("app: composite failed ({e}); dropping frames until fixed");
        }
    }
}

impl ApplicationHandler for GameApp {
    fn new_events(&mut self, _el: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) && self.encounter.is_some()
            && let Some(window) = &self.window
        {
            window.request_redraw();
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_none() && self.error.is_none() {
            self.init_window(el);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let WindowEvent::KeyboardInput { event, is_synthetic, .. } = &event
            && let PhysicalKey::Code(code) = event.physical_key
            && self.ignore_skip_repeat(code, event.state, event.repeat, *is_synthetic)
        {
            // A held skip key must not auto-repeat Escape into the match HUD.
            return;
        }
        if self.encounter.is_some() {
            if encounter_ui_state_event(&event)
                && let (Some(bridge), Some(window)) = (&mut self.bridge, &self.window)
            {
                // No egui frame drains this queue during a film. Keep the latest
                // contiguous move, but don't cross a release, leave or modifier edge.
                let events = &mut bridge.egui_input_mut().events;
                if matches!(event, WindowEvent::CursorMoved { .. })
                    && matches!(events.last(), Some(egui::Event::PointerMoved(_)))
                {
                    events.pop();
                }
                let _ = bridge.on_window_event(window, &event);
            }
            match event {
                WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                    self.encounter = None;
                    el.exit();
                }
                WindowEvent::KeyboardInput { event, is_synthetic: false, .. }
                    if event.state == ElementState::Pressed && !event.repeat => {
                    if let PhysicalKey::Code(code @ (KeyCode::Escape | KeyCode::Space | KeyCode::Enter)) = event.physical_key {
                        self.encounter_skip_key = Some(code);
                        if self.advance_encounter(true) { el.set_control_flow(ControlFlow::Poll); }
                    }
                }
                WindowEvent::Focused(false) => self.hub.on_blur(),
                WindowEvent::Resized(size) => self.resize_chain(size.width, size.height),
                WindowEvent::ScaleFactorChanged { .. } => {
                    if let Some(size) = self.window.as_ref().map(|w| w.inner_size()) {
                        self.resize_chain(size.width, size.height);
                    }
                }
                WindowEvent::RedrawRequested => self.draw(el),
                _ => {}
            }
            return;
        }
        if self.cli.tour && let WindowEvent::KeyboardInput { event, is_synthetic, .. } = &event {
            if !is_synthetic && event.state == ElementState::Pressed && !event.repeat
                && matches!(event.physical_key, PhysicalKey::Code(KeyCode::Space | KeyCode::ArrowRight))
            {
                self.skip_showcase();
            }
            return;
        }
        let command = match &event {
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                !is_synthetic && event.state == ElementState::Pressed && !event.repeat
            }
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
            WindowEvent::MouseWheel { .. } | WindowEvent::Touch(_) => true,
            _ => false,
        };
        self.window_activity |= command || matches!(event, WindowEvent::CursorMoved { .. });
        // Dismissal is consumed here, not delivered as a title action. Still
        // forward cursor positions and key releases so input state stays sane.
        if self.flow.screen == Screen::Tour
            && (command || matches!(&event, WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed))
        {
            return;
        }
        if let (Some(b), Some(w)) = (self.bridge.as_mut(), self.window.as_ref()) {
            let _ = b.on_window_event(w, &event);
        }
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => el.exit(),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    self.hub.on_key_code(code, pressed, event.repeat);
                    if code == KeyCode::Enter { self.story_enter_held = pressed; }
                    if pressed && !event.repeat {
                        self.key_edge = Some(code);
                    }
                }
            }
            WindowEvent::Focused(false) => { self.hub.on_blur(); self.story_enter_held = false; self.story_hold = None; }
            WindowEvent::Resized(size) => self.resize_chain(size.width, size.height),
            WindowEvent::ScaleFactorChanged { .. } => {
                let sz = self.window.as_ref().map(|w| w.inner_size());
                if let Some(s) = sz {
                    self.resize_chain(s.width, s.height);
                }
            }
            WindowEvent::RedrawRequested => self.draw(el),
            _ => {}
        }
    }
}

/// Merge a fresh `TexturesDelta` into the retained one (uploads first, in
/// arrival order; frees unioned). Used so deltas from skipped paints survive
/// to the next successful frame instead of tripping epaint's Drop assertion.
fn merge_delta(into: &mut egui::epaint::textures::TexturesDelta, from: &mut egui::epaint::textures::TexturesDelta) {
    // `drain()` mutably borrows each field (moving a whole field out of a Drop
    // type is not allowed), so the uploads transfer without cloning.
    for (id, uploads) in from.set.drain() {
        into.set.entry(id).or_default().extend(uploads);
    }
    into.free.extend(from.free.drain());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encounter_forwards_pointer_and_modifier_state_but_not_movie_clicks() {
        use winit::{dpi::PhysicalPosition, event::{DeviceId, MouseButton}, keyboard::ModifiersState};
        let device_id = DeviceId::dummy();
        for event in [
            WindowEvent::ModifiersChanged(ModifiersState::CONTROL.into()),
            WindowEvent::CursorMoved { device_id, position: PhysicalPosition::new(120.0, 80.0) },
            WindowEvent::MouseInput { device_id, state: ElementState::Released, button: MouseButton::Left },
            WindowEvent::ModifiersChanged(ModifiersState::empty().into()),
            WindowEvent::CursorLeft { device_id },
            WindowEvent::Focused(false),
        ] { assert!(encounter_ui_state_event(&event), "lost {event:?}"); }
        assert!(!encounter_ui_state_event(&WindowEvent::MouseInput {
            device_id, state: ElementState::Pressed, button: MouseButton::Left,
        }));
    }

    #[test]
    fn headless_matching_start_and_restart_both_fall_back_to_the_bout() {
        let cli = Cli::parse(["--no-audio".to_owned()]).unwrap();
        let save = SaveFile::default();
        let hub = InputHub::headless(save.settings.input.clone());
        let mut app = GameApp::from_session(&cli, app_root().unwrap(), None, save, hub).unwrap();
        let setup = MatchSetup {
            mode: Mode::VersusCpu,
            fighters: ["natsuko".into(), "rensei".into()],
            outfits: [Some("03-miko".into()), Some("kabuki".into())],
            arena: String::new(),
        };
        assert!(crate::encounter::winter_court_video(&setup).is_some());
        app.apply_ui_action(rokugan_ui::FrameAction::Start(setup.clone()));
        assert_eq!(app.flow.screen, Screen::Match);
        assert!(app.encounter.is_none());
        assert_eq!(app.runtime.as_ref().unwrap().fighters, setup.fighters);
        app.handle_effect(FlowEffect::RestartMatch { fresh: false });
        assert!(app.encounter.is_none());
        assert_eq!(app.runtime.as_ref().unwrap().fighters, setup.fighters);
    }

    #[test]
    fn cli_training_starts_a_playable_dojo_but_does_not_override_later_modes() {
        let args = ["--training", "on", "--fighters", "sayo,natsuko", "--no-audio"];
        let cli = Cli::parse(args.map(str::to_owned)).unwrap();
        let save = SaveFile::default();
        let hub = InputHub::headless(save.settings.input.clone());
        let mut app = GameApp::from_session(&cli, app_root().unwrap(), None, save, hub).unwrap();
        app.start_cli_match(); // same startup hook as the window, but no renderer/device
        assert_eq!(app.flow.screen, Screen::Match);
        let mut setup = app.flow.setup.clone().unwrap();
        assert_eq!(setup.mode, Mode::Training);
        assert_eq!(setup.fighters, cli.fighters);
        let opts = &app.runtime.as_ref().unwrap().m.opts;
        assert_eq!(opts.training, Training::Basic);
        assert!(!opts.cpu1 && !opts.cpu2);

        app.apply_ui_action(rokugan_ui::FrameAction::Quit);
        assert_eq!(app.flow.screen, Screen::Title);
        setup.mode = Mode::VersusCpu;
        app.apply_ui_action(rokugan_ui::FrameAction::Start(setup));
        assert_eq!(app.runtime.unwrap().m.opts.training, Training::Off);
    }
}
