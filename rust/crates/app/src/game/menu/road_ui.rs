//! Cards use the native busts, not a second match or a story-mode chapter.
use super::*;
use crate::flow::road::{Road, RoadPage};

impl GameApp {
    pub(super) fn choose_road(&mut self, player: &str) {
        // Receipt membership is JS's availability check. Also skip missing base meshes
        // rather than starting a bout against an invisible opponent in a partial install.
        let available = self
            .ui
            .roster()
            .fighters
            .iter()
            .filter(|f| rokugan_render::assets::fighter_path(&self.root, &f.id).is_file());
        if let Some(run) = Road::draw(player, self.current_seed, available) {
            let effect = self.flow.start_road(run);
            self.handle_effect(effect);
        } else {
            self.apply_ui_action(FrameAction::Quit);
            self.menus.road_unavailable = true;
        }
    }

    pub(super) fn road_card(&mut self, ui: &mut egui::Ui, nav: MenuNav) {
        let Some(run) = &self.flow.road else {
            return;
        };
        let setup = run.setup();
        let player = rokugan_sim::data::fighter_def(&setup.fighters[0]);
        let opponent = rokugan_sim::data::fighter_def(&setup.fighters[1]);
        let (page, stage, total) = (run.page, run.number(), run.total());
        let choices: &[&str] = match page {
            RoadPage::FinalIntro => {
                heading(ui, "The final opponent");
                self.menus
                    .story_ui
                    .portrait(ui, &self.root, opponent.id, "neutral");
                ui.heading(opponent.name);
                ui.label(opponent.quotes[0]);
                &["Fight on the Plains of Thunder"]
            }
            RoadPage::Ending => {
                heading(ui, "The Road of Blades is walked");
                self.menus
                    .story_ui
                    .portrait(ui, &self.root, player.id, "win");
                ui.heading(player.name);
                for line in player.quotes {
                    ui.label(line);
                }
                &["Return to title"]
            }
            RoadPage::Won | RoadPage::Lost => {
                heading(ui, &format!("Road of Blades · Stage {stage} / {total}"));
                if let Some(rt) = &self.runtime {
                    let m = &rt.m;
                    ui.label(format!(
                        "{}  {} — {}  {}",
                        player.name, m.f[0].wins, m.f[1].wins, opponent.name
                    ));
                    if let Some(w) = m.winner {
                        ui.heading(format!("{} wins", m.f[w].def.name));
                    } else {
                        ui.heading("Draw");
                    }
                    if let Some(q) = &m.quote {
                        ui.label(q);
                    }
                }
                if page == RoadPage::Lost {
                    &["Continue", "Give up"]
                } else if stage == total {
                    &["The road is walked"]
                } else {
                    &["Next opponent"]
                }
            }
            RoadPage::Fighting => return,
        };
        let choice = buttons(ui, nav, &mut self.menus.cursor, choices);
        if page == RoadPage::Lost && (choice == Some(1) || nav.back) {
            self.apply_ui_action(FrameAction::Quit);
        } else if choice == Some(0)
            || (nav.back && matches!(page, RoadPage::Ending | RoadPage::FinalIntro))
        {
            self.menus.cursor = 0;
            self.apply_ui_action(FrameAction::ArcadeNext);
        }
    }
}
