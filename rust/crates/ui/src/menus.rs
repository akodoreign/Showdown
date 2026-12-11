use super::*;

impl Ui {
    pub(crate) fn menu(
        &mut self,
        ui: &mut egui::Ui,
        flow: &AppFlow<'_>,
        nav: MenuNav,
    ) -> FrameAction {
        use FrameAction::*;
        let entries: &[(&str, fn(&AppFlow<'_>) -> FrameAction)] = match flow.screen {
            Screen::Title => {
                Self::title(
                    ui,
                    "剣風録   /   BLADES OF THE NINE ROADS",
                    "Rokugan Showdown",
                );
                &[
                    ("Arcade  ·  Road of Blades", |_| {
                        Navigate(Screen::Characters(Mode::Arcade))
                    }),
                    ("Versus  ·  Two players", |_| {
                        Navigate(Screen::Characters(Mode::Versus))
                    }),
                    ("Versus CPU", |_| {
                        Navigate(Screen::Characters(Mode::VersusCpu))
                    }),
                    ("Training Dojo", |_| {
                        Navigate(Screen::Characters(Mode::Training))
                    }),
                    ("Wardrobe", |_| Navigate(Screen::Wardrobe)),
                    ("Attract tour", |_| Navigate(Screen::Tour)),
                    ("Controls", |_| Navigate(Screen::Controls)),
                    ("Options", |_| Navigate(Screen::Options)),
                    ("Quit", |_| Quit),
                ]
            }
            Screen::Controls => {
                Self::title(ui, "FIELD MANUAL", "Controls");
                ui.label(
                    "A / B / C  ·  Light / medium / heavy attack
D  ·  Kick
HK  ·  Roundhouse
C + D  ·  Super at full rage
Evade + direction  ·  Sidestep or roll",
                );
                if nav.back {
                    return Navigate(Screen::Title);
                }
                &[("Back", |_| Navigate(Screen::Title))]
            }
            _ => return None,
        };
        let movement = Self::vertical(nav) + Self::horizontal(nav);
        self.move_cursor(movement, entries.len());
        let mut action = None;
        for (i, (label, choose)) in entries.iter().enumerate() {
            let r = Self::button(ui, *label, i == self.cursor);
            if i == self.cursor && movement != 0 {
                r.scroll_to_me(Option::None);
            }
            if r.clicked() || i == self.cursor && nav.confirm {
                action = choose(flow);
            }
        }
        action
    }
}
