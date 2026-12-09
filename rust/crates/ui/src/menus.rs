use super::*;

const TOUR: &[&str] = &[
    "Title",
    "Character select",
    "Stage select",
    "Versus CPU",
    "Arcade final",
    "Arcade ending",
    "Training Dojo",
];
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
            Screen::Pause => {
                Self::title(ui, "INTERMISSION", "Paused");
                if nav.back || nav.pause {
                    return Resume;
                }
                if flow.mode == Some(Mode::Training) {
                    &[
                        ("Resume", |_| Resume),
                        ("Step one frame", |_| Training(TrainingAction::Step)),
                        ("Restart", |_| Restart),
                        ("Options", |_| Navigate(Screen::Options)),
                        ("Title", |_| Navigate(Screen::Title)),
                    ]
                } else {
                    &[
                        ("Resume", |_| Resume),
                        ("Restart", |_| Restart),
                        ("Options", |_| Navigate(Screen::Options)),
                        ("Title", |_| Navigate(Screen::Title)),
                    ]
                }
            }
            Screen::Results => {
                Self::title(ui, "FINAL SCORE", "Match results");
                if let Some(bout) = flow.bout {
                    ui.label(format!(
                        "{}   {} — {}   {}",
                        bout.f[0].def.name, bout.f[0].wins, bout.f[1].wins, bout.f[1].def.name
                    ));
                    if let Some(f) = bout.winner.and_then(|i| bout.f.get(i)) {
                        ui.heading(format!("{} wins", f.def.name));
                        if let Some(tex) = self.busts[self.roster.index_of(f.def.id)].as_ref() {
                            ui.add(egui::Image::from_texture(tex).max_size(egui::vec2(160., 160.)));
                        }
                        if let Some(q) = bout.quote.as_deref() {
                            ui.label(q);
                        }
                    } else {
                        ui.heading("Draw");
                    }
                }
                if nav.back {
                    return Navigate(Screen::Title);
                }
                if flow.arcade_next {
                    &[
                        ("Next opponent", |_| ArcadeNext),
                        ("Character select", |f| {
                            Navigate(Screen::Characters(f.mode.unwrap_or(Mode::Arcade)))
                        }),
                        ("Title", |_| Navigate(Screen::Title)),
                    ]
                } else {
                    &[
                        ("Rematch", |_| Rematch),
                        ("Character select", |f| {
                            Navigate(Screen::Characters(f.mode.unwrap_or(Mode::Versus)))
                        }),
                        ("Title", |_| Navigate(Screen::Title)),
                    ]
                }
            }
            Screen::Tour => {
                Self::title(ui, "DEMONSTRATION", "Attract tour");
                if let Some(segment) = TOUR.get(flow.tour_segment) {
                    ui.label(format!(
                        "{:02} / {:02}   ·   {segment}",
                        flow.tour_segment + 1,
                        TOUR.len()
                    ));
                }
                if nav.back {
                    return Navigate(Screen::Title);
                }
                &[
                    ("Skip segment", |_| TourAdvance),
                    ("Exit tour", |_| Navigate(Screen::Title)),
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
