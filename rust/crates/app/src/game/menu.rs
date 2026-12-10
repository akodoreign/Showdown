//! Host menus that require story progress or a filtered roster. Options,
//! Controls, Tour, and ordinary match HUDs still run through rokugan-ui.
use super::*;
use crate::{
    story::{Page, travelers},
    story_ui::{StoryUi, buttons, heading, panel, read_nav},
};
use rokugan_story::{content::BOSS_STAGE, progress::StorySave};
use rokugan_ui::FrameAction;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Menu {
    #[default]
    Title,
    Chapters,
    Credits,
}

#[derive(Default)]
pub(super) struct Menus {
    menu: Menu,
    cursor: usize,
    last_screen: Option<Screen>,
    side: usize,
    fighters: [String; 2],
    wardrobe: wardrobe::WardrobeMenu,
    story_ui: StoryUi,
    road_unavailable: bool,
}

impl Menus {
    fn open(&mut self, menu: Menu) {
        self.menu = menu;
        self.cursor = 0;
    }
    /// Only the main title menu can idle into a demo (not chapters or credits).
    pub(super) fn on_main_menu(&self) -> bool {
        self.menu == Menu::Title
    }

    pub(super) fn finish_story(&mut self, credits: bool) {
        self.open(if credits {
            Menu::Credits
        } else {
            Menu::Chapters
        });
    }
}

pub(super) fn selectable_stages(
    save: &StorySave,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    rokugan_render::ARENAS.iter().map(|a| (a.id, a.name)).chain(
        save.unlocks
            .tomb_stage_versus
            .then_some((BOSS_STAGE, "Tomb of Iuchiban")),
    )
}

mod road_ui;
mod wardrobe;
#[cfg(test)]
mod road_tests;
#[cfg(test)]
mod story_end_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wardrobe_equip_survives_title_round_trip_and_reaches_training_setup() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let cli = Cli { no_audio: true, ..Cli::default() };
        let save = SaveFile::default();
        let hub = InputHub::headless(save.settings.input.clone());
        let mut app = GameApp::from_session(&cli, root, None, save, hub).unwrap();
        let fighter = travelers().next().unwrap().fighter;
        let look = app.ui.outfits().outfits_for(fighter)[0].id.clone();
        let ctx = app.ui.context().clone();
        let frame = |app: &mut GameApp, nav| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.app_menu(ui, nav));
            output.textures_delta.clear(); // no painter in this CPU test
            assert!(!output.shapes.is_empty());
        };
        let confirm = MenuNav { confirm: true, ..Default::default() };
        let back = MenuNav { back: true, ..Default::default() };

        app.apply_ui_action(FrameAction::Navigate(Screen::Wardrobe));
        frame(&mut app, MenuNav { right: true, ..Default::default() });
        frame(&mut app, confirm);
        frame(&mut app, back);
        frame(&mut app, MenuNav::default()); // render Title, including its cursor reset
        app.apply_ui_action(FrameAction::Navigate(Screen::Wardrobe));
        frame(&mut app, MenuNav::default());
        frame(&mut app, MenuNav { right: true, ..Default::default() }); // browse, but do not equip
        frame(&mut app, back);
        app.apply_ui_action(FrameAction::Navigate(Screen::Characters(Mode::Training)));
        frame(&mut app, confirm);
        frame(&mut app, confirm);
        frame(&mut app, confirm); // stage confirm runs the CPU-only loader
        let setup = app.flow.setup.as_ref().unwrap();
        assert_eq!(setup.fighters[0], fighter);
        assert_eq!(setup.outfits, [Some(look.clone()), None]);
        let runtime = app.runtime.as_ref().unwrap();
        let seed = runtime.m.opts.seed;
        assert_eq!(runtime.assets[0].as_ref().unwrap().outfit_id(), Some(look.as_str()));
        app.apply_ui_action(FrameAction::Restart);
        let replay = app.runtime.as_ref().unwrap();
        assert_eq!(replay.m.opts.seed, seed);
        assert_eq!(replay.assets[0].as_ref().unwrap().outfit_id(), Some(look.as_str()));
    }

    #[test]
    fn first_story_clear_adds_tomb_to_regular_stage_list() {
        let mut save = StorySave::fresh();
        assert!(!selectable_stages(&save).any(|(id, _)| id == BOSS_STAGE));
        save.mark_run_completed("natsuko", EndingKind::Personal);
        assert_eq!(
            selectable_stages(&save).last(),
            Some((BOSS_STAGE, "Tomb of Iuchiban"))
        );
        assert!(!save.unlocks.credits);
    }
}

impl GameApp {
    pub(super) fn uses_app_overlay(&self) -> bool {
        matches!(
            self.flow.screen,
            Screen::Title | Screen::Characters(_) | Screen::Stages(_) | Screen::Wardrobe
        ) || self.flow.story.is_some()
            && matches!(self.flow.screen, Screen::Results | Screen::Pause)
            || self.flow.road.is_some() && self.flow.screen == Screen::Results
            || self.boss.is_some() && self.flow.screen == Screen::Match
    }

    pub(super) fn apply_ui_action(&mut self, action: FrameAction) {
        if matches!(action, FrameAction::Navigate(Screen::Tour)) {
            // An egui click/key can select Tour on a redraw with no fixed
            // ticks. That input belongs to the title, not the next Tour tick.
            self.window_activity = false;
        }
        if matches!(
            action,
            FrameAction::Navigate(Screen::Title) | FrameAction::Quit
        ) {
            self.menus.open(Menu::Title);
            let eff = self.flow.quit_story();
            self.handle_effect(eff);
        } else {
            let eff = self.flow.apply(action);
            self.handle_effect(eff);
        }
    }

    pub(super) fn app_overlay(
        &mut self,
        mut raw: egui::RawInput,
        nav: MenuNav,
        window: &Window,
        masks: &[crate::runtime::story_stage::MaskMark],
    ) -> egui::FullOutput {
        let context = self.ui.context().clone();
        let dpi = window.scale_factor() as f32;
        raw.viewports
            .entry(raw.viewport_id)
            .or_default()
            .native_pixels_per_point = Some(dpi);
        let size = window.inner_size();
        raw.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(size.width as f32, size.height as f32) / (dpi * context.zoom_factor()),
        ));
        context.run_ui(raw, |root| {
            let nav = read_nav(root, nav);
            if self.boss.is_some() && self.flow.screen == Screen::Match {
                self.boss_hud(root);
            } else if self.flow.story.is_some() && self.flow.screen == Screen::Pause {
                self.story_pause(root, nav);
            } else if self.staged_overlay {
                crate::story_ui::masks(root, masks);
                egui::Panel::bottom("story-dialogue").frame(egui::Frame::new().fill(rokugan_ui::theme::PANEL_DEEP).inner_margin(10))
                    .show(root, |ui| self.app_menu(ui, nav));
            } else {
                panel(root, |ui| self.app_menu(ui, nav));
            }
        })
    }

    fn boss_hud(&mut self, root: &mut egui::Ui) {
        let (Some(boss), Some(rt)) = (&self.boss, &self.runtime) else {
            return;
        };
        let gold = rokugan_ui::theme::GOLD;
        let red = rokugan_ui::theme::RED;
        let width = root.max_rect().width();
        let bar = (width - 120.0).max(120.0) * 0.46;
        if boss.telegraphing() {
            let rect = root.max_rect();
            // A single red wash, then a persistent cracked-mask tell (no strobing).
            root.painter().rect_filled(
                rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(200, 10, 28, (boss.kick() * 110.0) as u8),
            );
            let c = rect.center() + egui::vec2(0.0, -72.0);
            root.painter().circle(
                c,
                34.0,
                egui::Color32::from_rgb(37, 15, 23),
                egui::Stroke::new(2.0, red),
            );
            root.painter().add(egui::Shape::line(
                [[-8., -34.], [3., -14.], [-4., -2.], [9., 14.], [6., 34.]]
                    .map(|[x, y]| c + egui::vec2(x, y))
                    .to_vec(),
                egui::Stroke::new(2.5, gold),
            ));
            root.painter().text(
                c + egui::vec2(0.0, 47.0),
                egui::Align2::CENTER_TOP,
                "THE MASK CRACKS",
                egui::FontId::proportional(22.0),
                gold,
            );
        }
        egui::Panel::top("boss-vitals")
            .frame(
                egui::Frame::new()
                    .fill(rokugan_ui::theme::PANEL)
                    .inner_margin(10),
            )
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    for i in 0..2 {
                        if i == 1 {
                            ui.label(
                                egui::RichText::new(format!("{:02}", rt.m.clock.ceil() as i32))
                                    .size(24.0),
                            );
                        }
                        let f = &rt.m.f[i];
                        ui.vertical(|ui| {
                            ui.colored_label(gold, if i == 0 { f.def.name } else { "Iuchiban" });
                            ui.add(
                                egui::ProgressBar::new((f.hp / f.max_hp) as f32)
                                    .desired_width(bar)
                                    .fill(if i == 0 { gold } else { red }),
                            );
                            ui.add(
                                egui::ProgressBar::new((f.rage / 100.0) as f32)
                                    .desired_width(bar)
                                    .desired_height(5.0)
                                    .fill(rokugan_ui::theme::RAGE_FILL),
                            );
                            if i == 1 {
                                ui.label(boss.label());
                            }
                        });
                    }
                });
                if rt.m.phase == "intro" {
                    ui.label("The Tomb of Iuchiban");
                }
                if rt.m.phase == "ko" {
                    ui.label("Ippon!");
                }
            });
        if let Some(l) = boss.taunt() {
            egui::Panel::bottom("boss-taunt")
                .frame(
                    egui::Frame::new()
                        .fill(rokugan_ui::theme::PANEL)
                        .inner_margin(12),
                )
                .show(root, |ui| {
                    self.menus.story_ui.dialogue(
                        ui,
                        &self.root,
                        l,
                        (l.speaker.fighter_id() == Some(rokugan_story::roster::IUCHIBAN_ID))
                            .then_some("Iuchiban"),
                        false,
                    )
                });
        }
    }

    fn story_pause(&mut self, root: &mut egui::Ui, nav: MenuNav) {
        if self.menus.last_screen != Some(Screen::Pause) {
            self.menus.last_screen = Some(Screen::Pause);
            self.menus.cursor = 0;
        }
        if nav.pause || nav.back {
            self.apply_ui_action(FrameAction::Resume);
            return;
        }
        panel(root, |ui| {
            heading(ui, "Story paused");
            let choice = buttons(
                ui,
                nav,
                &mut self.menus.cursor,
                &["Resume", "Restart bout", "Leave story run"],
            );
            match choice {
                Some(0) => self.apply_ui_action(FrameAction::Resume),
                Some(1) => self.apply_ui_action(FrameAction::Restart),
                Some(2) => self.apply_ui_action(FrameAction::Quit),
                _ => {}
            }
        });
    }

    fn app_menu(&mut self, ui: &mut egui::Ui, nav: MenuNav) {
        if self.menus.last_screen != Some(self.flow.screen) {
            self.menus.last_screen = Some(self.flow.screen);
            self.menus.cursor = 0;
            if self.flow.screen == Screen::Wardrobe { self.menus.wardrobe.enter(); }
            if matches!(self.flow.screen, Screen::Characters(_)) {
                self.menus.side = 0;
            }
        }
        if self.flow.road.is_some() && matches!(self.flow.screen, Screen::Title | Screen::Results) {
            self.road_card(ui, nav);
            return;
        }
        if let Some(run) = &self.flow.story {
            if self.flow.screen == Screen::Results {
                heading(ui, if run.retry { "Try again?" } else { "Victory" });
                let labels = if run.retry {
                    ["Retry this bout", "Leave story run"]
                } else {
                    ["Continue", "Leave story run"]
                };
                match buttons(ui, nav, &mut self.menus.cursor, &labels) {
                    _ if nav.back => self.leave_run(),
                    Some(0) => {
                        let effect = self.flow.advance_story();
                        self.handle_effect(effect);
                    }
                    Some(1) => self.leave_run(),
                    _ => {}
                }
            } else {
                self.menus
                    .story_ui
                    .card(ui, &self.root, run, &self.save.story, self.staged_overlay);
                let label = if matches!(run.page(), Some(Page::Bracket(_))) {
                    "Open the quarterfinal"
                } else {
                    "Next"
                };
                let (next,skip,cards) = ui.horizontal(|ui| {
                    let next = ui.button(label).clicked();
                    let is_scene = matches!(run.page(), Some(Page::Scene { .. }));
                    let skip = is_scene && (ui.button("Skip scene").on_hover_text("Hold confirm or press Backspace").clicked() || ui.input(|i| i.key_pressed(egui::Key::Backspace)));
                    let cards = is_scene && ui.button(if run.cards_only { "Use staged scenes" } else { "Use dialogue cards" }).clicked();
                    (next,skip,cards)
                }).inner;
                if cards {
                    let run = self.flow.story.as_mut().unwrap();
                    run.cards_only = !run.cards_only;
                } else if nav.back {
                    self.leave_run();
                } else if skip {
                    let effect = self.flow.skip_story_scene();
                    self.handle_effect(effect);
                } else if nav.confirm || next {
                    let effect = self.flow.advance_story();
                    self.handle_effect(effect);
                }
            }
            return;
        }
        match self.flow.screen {
            Screen::Title => self.title_menu(ui, nav),
            Screen::Characters(mode) => self.choose_fighter(ui, nav, mode),
            Screen::Stages(mode) => self.choose_stage(ui, nav, mode),
            Screen::Wardrobe => self.wardrobe(ui, nav),
            _ => {}
        }
    }

    fn leave_run(&mut self) {
        let effect = self.flow.quit_story();
        self.handle_effect(effect);
        self.menus.open(Menu::Chapters);
    }

    fn title_menu(&mut self, ui: &mut egui::Ui, nav: MenuNav) {
        match self.menus.menu {
            Menu::Title => {
                heading(ui, "Rokugan Showdown");
                if self.menus.road_unavailable { ui.label("Arcade opponents unavailable"); }
                let mut entries = vec![
                    "Story Mode",
                    "Arcade · Road of Blades",
                    "Versus · Two players",
                    "Versus CPU",
                    "Training Dojo",
                    "Wardrobe",
                    "Attract tour",
                    "Controls",
                    "Options",
                ];
                if self.save.story.unlocks.credits {
                    entries.push("Story credits");
                }
                entries.push("Quit");
                if let Some(index) = buttons(ui, nav, &mut self.menus.cursor, &entries) {
                    self.menus.road_unavailable = false;
                    let screen = match index {
                        0 => {
                            self.menus.open(Menu::Chapters);
                            return;
                        }
                        1 => Screen::Characters(Mode::Arcade),
                        2 => Screen::Characters(Mode::Versus),
                        3 => Screen::Characters(Mode::VersusCpu),
                        4 => Screen::Characters(Mode::Training),
                        5 => Screen::Wardrobe,
                        6 => Screen::Tour,
                        7 => Screen::Controls,
                        8 => Screen::Options,
                        i if entries[i] == "Story credits" => {
                            self.menus.open(Menu::Credits);
                            return;
                        }
                        _ => {
                            self.quit_requested = true;
                            return;
                        }
                    };
                    self.apply_ui_action(FrameAction::Navigate(screen));
                }
            }
            Menu::Chapters => {
                heading(ui, "Choose a traveler");
                let chapters: Vec<_> = travelers().collect();
                let mut labels: Vec<_> = chapters
                    .iter()
                    .map(|c| {
                        let cleared = self
                            .save
                            .story
                            .completed_runs
                            .iter()
                            .any(|r| r.fighter == c.fighter);
                        let hint = c.fighter == "mitsue"
                            && self.save.story.unlocks.box_hint_on_mitsue_card;
                        format!(
                            "{}{}{}",
                            c.title,
                            if cleared { "  ·  Cleared" } else { "" },
                            if hint { "  ·  The Box" } else { "" }
                        )
                    })
                    .collect();
                labels.push("Back".into());
                let select = buttons(ui, nav, &mut self.menus.cursor, &labels);
                if let Some(c) = chapters.get(self.menus.cursor) {
                    self.menus
                        .story_ui
                        .portrait(ui, &self.root, c.fighter, "neutral");
                }
                if nav.back || select == Some(chapters.len()) {
                    self.menus.open(Menu::Title);
                } else if let Some(c) = select.and_then(|i| chapters.get(i)) {
                    let effect = self.flow.start_story(c.fighter);
                    self.handle_effect(effect);
                }
            }
            Menu::Credits => {
                heading(ui, "Story credits");
                ui.heading("Rokugan Showdown · The Tournament of Masks");
                ui.label("Set in the world of Legend of the Five Rings.");
                ui.label("Thank you for playing.");
                if nav.back || nav.confirm || ui.button("Return to title").clicked() {
                    self.menus.open(Menu::Title);
                }
            }
        }
    }

    fn choose_fighter(&mut self, ui: &mut egui::Ui, nav: MenuNav, mode: Mode) {
        let side = self.menus.side;
        heading(
            ui,
            if mode == Mode::Arcade {
                "Road of Blades · Choose your traveler"
            } else if side == 0 {
                "Choose Player 1"
            } else if mode == Mode::VersusCpu {
                "Choose a CPU opponent"
            } else if mode == Mode::Training {
                "Choose a training partner"
            } else {
                "Choose Player 2"
            },
        );
        if nav.back {
            if side == 1 {
                self.menus.side = 0;
            } else {
                self.apply_ui_action(FrameAction::Navigate(Screen::Title));
            }
            return;
        }
        let ids: Vec<_> = travelers().map(|c| c.fighter).collect();
        let names: Vec<_> = ids
            .iter()
            .map(|id| rokugan_sim::data::fighter_def(id).name)
            .collect();
        let select = buttons(ui, nav, &mut self.menus.cursor, &names);
        self.menus
            .story_ui
            .portrait(ui, &self.root, ids[self.menus.cursor], "neutral");
        if let Some(i) = select {
            if mode == Mode::Arcade {
                self.choose_road(ids[i]);
                return;
            }
            self.menus.fighters[side] = ids[i].into();
            if side == 0 {
                self.menus.side = 1;
                self.menus.cursor = (i + 1) % ids.len();
            } else {
                self.apply_ui_action(FrameAction::Navigate(Screen::Stages(mode)));
            }
        }
    }

    fn choose_stage(&mut self, ui: &mut egui::Ui, nav: MenuNav, mode: Mode) {
        heading(ui, "Choose a stage");
        if nav.back {
            self.apply_ui_action(FrameAction::Navigate(Screen::Characters(mode)));
            return;
        }
        let stages: Vec<_> = selectable_stages(&self.save.story).collect();
        let names: Vec<_> = stages.iter().map(|&(_, name)| name).collect();
        let select = buttons(ui, nav, &mut self.menus.cursor, &names);
        self.menus
            .story_ui
            .stage(ui, &self.root, stages[self.menus.cursor].0);
        if !self.save.story.unlocks.tomb_stage_versus {
            ui.label("Clear a story chapter to unlock the Tomb of Iuchiban.");
        }
        if let Some(i) = select {
            self.apply_ui_action(FrameAction::Start(MatchSetup {
                mode,
                fighters: self.menus.fighters.clone(),
                outfits: self.menus.wardrobe.picks(&self.menus.fighters),
                arena: stages[i].0.into(),
            }));
        }
    }
}
