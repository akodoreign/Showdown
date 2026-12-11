use super::*;
use crate::{
    boss::BossBout,
    game::GameApp,
    hooks::{HudState, TickHooks},
    runtime::{MatchRuntime, NullInput, StageMode, StartParams},
    story::{Page, StoryRun},
};
use glam::Vec3;
use rokugan_audio::hooks::AudioMatchHooks;
use rokugan_render::Camera;
use rokugan_sim::matchsim::Training;
use rokugan_story::{
    Beat,
    iuchiban::{ActiveForm, BossSetup},
};
use rokugan_ui::{MatchSetup, Mode, Screen};

pub(super) const BOUT_TICKS: u32 = 24 * 60;
const BOUT_TIMER: f64 = 15.;
const MENU_TICKS: u32 = 3 * 60;
const MIN_CLIP_TICKS: u32 = 90;
const STEPPE_TICKS: u32 = 10 * 60;
const TOMB_TICKS: u32 = 24 * 60;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum MenuShot {
    Title,
    Select,
    Stages,
    Versus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SetPiece {
    Steppe,
    Cards,
    Tomb { start: u32, live: u32 },
}

pub(super) struct Gallery {
    actors: Vec<(&'static str, Vec<String>)>,
    stage: &'static str,
    actor: usize,
    clip: usize,
    ticks: u32,
    live: Option<preview::LiveClip>,
    exhausted: bool,
}

impl Gallery {
    fn new(s: &Schedule) -> Self {
        let (actors, stage) = if let Some(pick) = s
            .spotlight
            .as_ref()
            .filter(|_| s.segment == Segment::Spotlight)
        {
            (vec![(pick.fighter, pick.clips.clone())], pick.stage)
        } else {
            (
                s.demo
                    .fighters
                    .into_iter()
                    .map(|id| (id, gallery_clips(id)))
                    .collect(),
                s.demo.arena,
            )
        };
        Self {
            actors,
            stage,
            actor: 0,
            clip: 0,
            ticks: 0,
            live: None,
            exhausted: false,
        }
    }

    fn tick(&mut self, app: &mut GameApp, seed: u32) -> bool {
        if self.ticks >= MIN_CLIP_TICKS && self.exhausted {
            self.clip += 1;
            let next_actor = self.clip == self.actors[self.actor].1.len();
            if next_actor {
                self.actor += 1;
                self.clip = 0;
                if self.actor == self.actors.len() {
                    return true;
                }
                app.runtime = None;
            }
            self.ticks = 0;
            self.exhausted = false;
        }
        let (id, keys) = &self.actors[self.actor];
        let key = &keys[self.clip];
        if self.ticks == 0 && app.runtime.is_none() {
            app.showcase_bout([id, preview::dummy_id(id)], self.stage, seed, false, None);
        }
        let Some(rt) = app.runtime.as_mut() else {
            self.exhausted = true;
            self.ticks += 1;
            return false;
        };
        let mut hooks = TickHooks::new(
            Some(AudioMatchHooks::new(&mut app.engine)),
            &mut app.hud,
            &mut app.counts,
            app.tick_count + 1,
        );
        if self.ticks == 0 {
            self.live = match preview::LiveClip::begin(rt, key, &mut hooks) {
                Ok(clip) => Some(clip),
                Err(e) => {
                    eprintln!("app: tour {id}/{key}: {e}");
                    None
                }
            };
        }
        if let Some(clip) = &mut self.live {
            match clip.tick(rt, &mut hooks) {
                Ok(true) => {}
                Ok(false) => self.live = None,
                Err(e) => {
                    eprintln!("app: tour {id}/{key}: {e}");
                    self.live = None;
                }
            }
        }
        self.exhausted = self.live.is_none();
        self.ticks += 1;
        false
    }

    fn caption(&self) -> String {
        let (id, keys) = &self.actors[self.actor];
        format!(
            "{id} · {} ({}/{}) · {}",
            keys[self.clip],
            self.clip + 1,
            keys.len(),
            self.stage
        )
    }
}

fn gallery_clips(id: &str) -> Vec<String> {
    let def = ROSTER
        .iter()
        .find(|f| f.id == id)
        .expect("pinned tour roster");
    let special = def
        .specials
        .iter()
        .find(|s| s.mv_type != "counter")
        .or_else(|| def.specials.first())
        .map_or("super", |s| s.id);
    [
        "idle",
        "walk-forward",
        "dash",
        "backstep",
        "light",
        "heavy",
        special,
        "super",
        "block-high",
        "hit-heavy",
        "knockdown",
        "getup",
    ]
    .map(str::to_owned)
    .to_vec()
}

impl Showcase {
    fn enter(&mut self, app: &mut GameApp) {
        app.runtime = None;
        app.boss = None;
        app.flow = crate::Flow::new();
        app.pending_nav = Default::default();
        app.engine.stop_music();
        let demo = self.schedule.demo;
        match self.schedule.segment {
            Segment::Spotlight | Segment::Gallery => {
                self.gallery = Some(Gallery::new(&self.schedule));
                self.gallery.as_mut().unwrap().tick(app, demo.seed);
            }
            Segment::Bout => {
                app.flow.screen = Screen::Match;
                app.showcase_bout(demo.fighters, demo.arena, demo.seed, true, None);
                if let Some(rt) = app.runtime.as_mut() {
                    // The JS quick demo is a real single round with a 15s clock.
                    rt.m.opts.rounds = 1.;
                    rt.m.opts.timer = BOUT_TIMER;
                    rt.m.clock = BOUT_TIMER;
                }
            }
            Segment::Menus => app.showcase_reset_menus(),
            Segment::Story => app.flow.story = StoryRun::new("natsuko"),
            Segment::SetPiece => {
                self.set_piece = SetPiece::Steppe;
                app.flow.screen = Screen::Match;
                app.showcase_bout(
                    ["tamotsu", "haruki"],
                    rokugan_render::steppe::ID,
                    demo.seed,
                    true,
                    None,
                );
            }
        }
        self.publish(app);
    }

    fn tick(&mut self, app: &mut GameApp) {
        self.elapsed += 1;
        let done = if std::mem::take(&mut self.skip) {
            true
        } else {
            match self.schedule.segment {
                Segment::Spotlight | Segment::Gallery => self
                    .gallery
                    .as_mut()
                    .unwrap()
                    .tick(app, self.schedule.demo.seed),
                Segment::Bout => {
                    app.showcase_combat_tick();
                    self.elapsed >= BOUT_TICKS
                        || app.runtime.as_ref().is_some_and(MatchRuntime::over)
                }
                Segment::Menus => self.tick_menus(app),
                Segment::Story => app.showcase_story_tick(),
                Segment::SetPiece => self.tick_set_piece(app),
            }
        };
        if done {
            self.move_to_next();
            self.enter(app);
        } else {
            self.publish(app);
        }
    }

    fn tick_menus(&mut self, app: &mut GameApp) -> bool {
        let setup = self.menu_setup();
        match self.menu_shot() {
            Some(MenuShot::Select) => {
                if self.elapsed == MENU_TICKS {
                    app.flow.screen = Screen::Characters(Mode::VersusCpu);
                    let id = ROSTER
                        .iter()
                        .find(|f| f.id == setup.fighters[0])
                        .unwrap()
                        .id;
                    app.showcase_bout(
                        [id, preview::dummy_id(id)],
                        &setup.arena,
                        self.schedule.demo.seed,
                        false,
                        None,
                    );
                    if let Some(rt) = app.runtime.as_mut() {
                        let mut hud = HudState::default();
                        let mut counts = Default::default();
                        let mut hooks =
                            TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
                        match preview::LiveClip::begin(rt, "idle", &mut hooks) {
                            Ok(live) => {
                                // For the portrait the idle is continuous, not a one-shot clip.
                                drop(live);
                                rt.update_anim();
                            }
                            Err(e) => eprintln!("app: tour portrait: {e}"),
                        }
                    }
                } else if let Some(rt) = app.runtime.as_mut() {
                    let mut hud = HudState::default();
                    let mut counts = Default::default();
                    let mut hooks =
                        TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
                    rt.m.step(&mut NullInput, &mut hooks);
                    rt.update_anim();
                }
            }
            Some(MenuShot::Stages | MenuShot::Versus) => {
                app.flow.screen = Screen::Stages(Mode::VersusCpu);
                app.runtime = None;
                self.portrait = None;
            }
            _ => {}
        }
        self.elapsed >= 4 * MENU_TICKS
    }

    fn tick_set_piece(&mut self, app: &mut GameApp) -> bool {
        match self.set_piece {
            SetPiece::Steppe => {
                app.showcase_combat_tick();
                if self.elapsed >= STEPPE_TICKS {
                    app.runtime = None;
                    app.flow.screen = Screen::Title;
                    app.flow.story = StoryRun::showcase_steppe();
                    self.set_piece = SetPiece::Cards;
                }
            }
            SetPiece::Cards => {
                if app.showcase_story_tick() {
                    app.flow.story = None;
                    app.flow.screen = Screen::Match;
                    // The standard Tomb roster, real phase machine and true-form body.
                    let run = rokugan_story::bracket::run_for("mitsue").expect("Mitsue's bracket");
                    app.showcase_bout(
                        [run.player, run.final_opponent()],
                        rokugan_story::content::BOSS_STAGE,
                        self.schedule.demo.seed,
                        true,
                        Some(BossSetup::for_run(run)),
                    );
                    app.boss = Some(BossBout::new(run));
                    self.set_piece = SetPiece::Tomb {
                        start: self.elapsed,
                        live: 0,
                    };
                }
            }
            SetPiece::Tomb { start, mut live } => {
                // Two scripted health cues fit the gauntlet in one glance. Never
                // force the form: the native clean boundary, tell, swaps and AI own it.
                if let (Some(rt), Some(boss)) = (&mut app.runtime, &app.boss)
                    && rt.m.phase == "fight"
                    && !rt.m.over
                {
                    live += 1;
                    let hp = &mut rt.m.f[1];
                    match boss.form() {
                        ActiveForm::Stolen { .. } if live == 240 => {
                            hp.hp = hp.hp.min(hp.max_hp * 0.58)
                        }
                        ActiveForm::Mirror if live >= 510 => hp.hp = hp.hp.min(hp.max_hp * 0.28),
                        _ => {}
                    }
                }
                self.set_piece = SetPiece::Tomb { start, live };
                app.showcase_combat_tick();
                return self.elapsed - start >= TOMB_TICKS
                    || app.runtime.as_ref().is_some_and(MatchRuntime::over);
            }
        }
        false
    }

    fn publish(&mut self, app: &GameApp) {
        let note = match self.schedule.segment {
            Segment::Spotlight => self.schedule.spotlight.as_ref().map(|s| s.note.as_str()),
            _ => None,
        };
        let detail = match self.schedule.segment {
            Segment::Gallery | Segment::Spotlight => self.gallery.as_ref().unwrap().caption(),
            Segment::Bout => {
                let d = self.schedule.demo;
                format!("{} vs {} · {}", d.fighters[0], d.fighters[1], d.arena)
            }
            Segment::Menus => match self.menu_shot() {
                Some(MenuShot::Select) => "Character select",
                Some(MenuShot::Stages) => "Stage select",
                Some(MenuShot::Versus) => "VS screen",
                _ => "Title",
            }
            .into(),
            Segment::Story => "Hiruma Natsuko · Prologue".into(),
            Segment::SetPiece => match self.set_piece {
                SetPiece::Steppe => "Unicorn Steppe · Persimmon",
                SetPiece::Cards => "Persimmon / Wan story cards",
                SetPiece::Tomb { .. } => "Tomb of Iuchiban · Gauntlet",
            }
            .into(),
        };
        self.overlay.update(
            app.tick_count,
            self.schedule.segment.caption(),
            &detail,
            note,
        );
    }

    pub(in crate::game) fn menu_shot(&self) -> Option<MenuShot> {
        (self.schedule.segment == Segment::Menus).then(|| match self.elapsed / MENU_TICKS {
            0 => MenuShot::Title,
            1 => MenuShot::Select,
            2 => MenuShot::Stages,
            _ => MenuShot::Versus,
        })
    }

    pub(in crate::game) fn menu_time(&self) -> f32 {
        (self.elapsed % MENU_TICKS) as f32 / 60.
    }

    pub(in crate::game) fn menu_setup(&self) -> MatchSetup {
        let demo = self.schedule.demo;
        let mut fighters = demo.fighters;
        for slot in 0..2 {
            if !rokugan_story::roster::is_playable(fighters[slot])
                || fighters[slot] == fighters[1 - slot]
            {
                fighters[slot] = ROSTER
                    .iter()
                    .find(|d| {
                        d.id != fighters[1 - slot] && rokugan_story::roster::is_playable(d.id)
                    })
                    .unwrap()
                    .id;
            }
        }
        MatchSetup {
            mode: Mode::VersusCpu,
            fighters: fighters.map(str::to_owned),
            outfits: [None, None],
            arena: demo.arena.to_owned(),
        }
    }
}

impl GameApp {
    pub(in crate::game) fn start_showcase(&mut self) {
        let mut show = self.showcase.take().expect("CLI tour session");
        show.enter(self);
        self.showcase = Some(show);
    }

    pub(in crate::game) fn tick_showcase(&mut self) {
        let Some(mut show) = self.showcase.take() else {
            return;
        };
        show.tick(self);
        self.showcase = Some(show);
    }

    pub(in crate::game) fn skip_showcase(&mut self) {
        if let Some(show) = self.showcase.as_mut() {
            show.skip = true;
        }
    }

    pub(in crate::game) fn showcase_gallery(&self) -> bool {
        self.showcase
            .as_ref()
            .is_some_and(|s| matches!(s.schedule.segment, Segment::Gallery | Segment::Spotlight))
    }

    pub(in crate::game) fn showcase_select(&self) -> bool {
        self.showcase.as_ref().and_then(Showcase::menu_shot) == Some(MenuShot::Select)
    }

    fn showcase_bout(
        &mut self,
        ids: [&str; 2],
        arena: &str,
        seed: u32,
        cpu: bool,
        boss: Option<BossSetup>,
    ) {
        let motion = crate::motion_root(&self.root);
        let aspect = self.renderer.as_ref().map_or(16. / 9., |r| r.aspect());
        let params = StartParams {
            root: &self.root,
            motion_root: &motion,
            fighters: ids.map(str::to_owned),
            arena: Some(arena),
            stage_mode: StageMode::Painted,
            seed,
            difficulty: 4.,
            cpu: [cpu; 2],
            training: Training::Off,
            renderer: self.renderer.as_mut(),
            aspect,
        };
        self.hud = HudState::default();
        self.engine.reset_bout_voices();
        if !self.cli.silent() {
            for id in ids {
                self.engine.load_voices(id);
            }
            if let Some(b) = &boss {
                for id in b.mask_forms() {
                    self.engine.load_voices(id);
                }
            }
        }
        self.engine.reseed(seed);
        let audio = cpu.then(|| AudioMatchHooks::new(&mut self.engine));
        let mut hooks = TickHooks::new(audio, &mut self.hud, &mut self.counts, self.tick_count);
        self.runtime = match MatchRuntime::start_inner(
            params,
            &mut hooks,
            boss.as_ref(),
            Some(&mut self.render_cache),
        ) {
            Ok(rt) => Some(rt),
            Err(e) => {
                eprintln!("app: tour {arena}: {e}");
                None
            }
        };
    }

    fn showcase_combat_tick(&mut self) {
        if let Some(rt) = self.runtime.as_mut().filter(|rt| !rt.over()) {
            let mut hooks = TickHooks::new(
                Some(AudioMatchHooks::new(&mut self.engine)),
                &mut self.hud,
                &mut self.counts,
                self.tick_count + 1,
            );
            if let Some(boss) = self.boss.as_mut() {
                boss.tick(rt, &mut NullInput, &mut hooks);
            } else {
                rt.tick(&mut NullInput, &mut hooks);
            }
            self.engine
                .set_fighter_positions(rt.m.f[0].x as f32, rt.m.f[1].x as f32);
        }
    }

    fn showcase_story_tick(&mut self) -> bool {
        let Some(run) = self.flow.story.as_mut() else {
            return true;
        };
        let Some(Page::Scene { group, .. }) = run.page() else {
            return true;
        };
        let group = *group;
        if !run.tick() {
            return false;
        }
        if !run.next_in_group(group) {
            return true;
        }
        // Presentation only: do not call Flow::advance_story / mark progress.
        run.advance();
        if let Some(Beat::Sfx(cue)) = run.beat() {
            self.engine.on_sim_sfx(cue);
        }
        false
    }

    pub(in crate::game) fn showcase_portrait(&mut self) {
        if !self.showcase_select() {
            return;
        }
        let (Some(rt), Some(renderer)) = (&self.runtime, &mut self.renderer) else {
            return;
        };
        let (mut instances, body_count) = rt.render_instances();
        if rt.rid[0].is_none() || body_count == 0 {
            return;
        }
        // Stage side-on with the first fighter centered in a portrait crop.
        // Keep all equipment instances: a foe and their prop are outside the crop.
        if body_count > 1 {
            instances.remove(1);
        }
        let x = rt.m.f[0].x as f32;
        let camera = Camera {
            eye: Vec3::new(x, 1.20, 4.3),
            target: Vec3::new(x, 1.05, 0.),
            fov_y: 35f32.to_radians(),
            ..Camera::default()
        };
        let scene = rt.scene(camera, &instances, self.tick_count as f32 / 60.);
        let Ok(img) = renderer
            .render(&scene)
            .and_then(|()| renderer.read_pixels())
        else {
            return;
        };
        let h = img.height as usize;
        let w = img.width as usize;
        let crop = (h * 3 / 4).clamp(1, w);
        let mut colors = Vec::with_capacity(270 * 360 * 4);
        for row in 0..360 {
            for col in 0..270 {
                let at = (row * h / 360 * w + (w - crop) / 2 + col * crop / 270) * 4;
                colors.extend_from_slice(&img.rgba[at..at + 4]);
            }
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([270, 360], &colors);
        let show = self.showcase.as_mut().unwrap();
        if let Some(tex) = &mut show.portrait {
            tex.set(image, egui::TextureOptions::LINEAR);
        } else {
            show.portrait = Some(self.ui.context().load_texture(
                "tour/live portrait",
                image,
                egui::TextureOptions::LINEAR,
            ));
        }
    }
}
