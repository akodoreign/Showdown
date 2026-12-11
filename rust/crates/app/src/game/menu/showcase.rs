//! Read-only views of the production menus/story card, driven by tour ticks.
use super::*;
use crate::game::tour::showcase::MenuShot;

impl GameApp {
    pub(in crate::game) fn showcase_reset_menus(&mut self) {
        self.menus.open(Menu::Title);
        self.menus.last_screen = None;
        self.menus.versus = None;
    }

    pub(in crate::game) fn draw_showcase_page(
        &mut self,
        ui: &mut egui::Ui,
        masks: &[crate::runtime::story_stage::MaskMark],
    ) -> bool {
        let Some(show) = self.showcase.as_ref() else {
            return false;
        };
        let nav = MenuNav::default();
        if self.showcase_gallery() {
            return true; // No fight HUD or title art over a move clip.
        }
        if let Some(run) = self.flow.story.as_ref() {
            if self.staged_overlay {
                crate::story_ui::masks(ui, masks);
                egui::Panel::bottom("story-dialogue")
                    .frame(
                        egui::Frame::new()
                            .fill(rokugan_ui::theme::PANEL_DEEP)
                            .inner_margin(10),
                    )
                    .show(ui, |ui| {
                        self.menus
                            .story_ui
                            .card(ui, &self.root, run, &self.save.story, true)
                    });
            } else {
                panel(ui, |ui| {
                    self.menus
                        .story_ui
                        .card(ui, &self.root, run, &self.save.story, false)
                });
            }
            return true;
        }
        let Some(shot) = show.menu_shot() else {
            return false;
        };
        let time = show.menu_time();
        let setup = show.menu_setup();
        match shot {
            MenuShot::Title => self.title_menu(ui, nav),
            MenuShot::Select => {
                let idx = |id: &str| {
                    rokugan_sim::data::ROSTER
                        .iter()
                        .position(|d| d.id == id)
                        .unwrap()
                };
                self.menus.cursor = idx(&setup.fighters[0]);
                self.menus.opponent_cursor = Some(idx(&setup.fighters[1]));
                self.menus.side = 0;
                self.choose_fighter(ui, nav, Mode::VersusCpu);
            }
            MenuShot::Stages => {
                self.menus.cursor = selectable_stages(&self.save.story)
                    .position(|(id, _)| id == setup.arena)
                    .unwrap_or(0)
                    + 1;
                self.choose_stage(ui, nav, Mode::VersusCpu);
            }
            MenuShot::Versus => painted::draw_versus(
                ui,
                &self.root,
                &mut self.menus.painted,
                self.ui.roster(),
                self.ui.arenas(),
                &painted::VersusIntro::showcase(setup),
                time,
                false,
            ),
        }
        true
    }
}
