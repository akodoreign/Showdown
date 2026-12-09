use super::*;
use egui::{Align2, Color32, FontId, Stroke, pos2, vec2};
use rokugan_sim::fighter::State;

impl Ui {
    pub(crate) fn draw_hud(&mut self, root: &egui::Ui, flow: &AppFlow<'_>) {
        let Some(bout) = flow.bout else {
            return;
        };
        let screen = root.max_rect();
        let p = root.painter();
        let width = ((screen.width() - 90.) * 0.5).clamp(1.0, 540.0);
        let top = screen.min.y + 25.;
        let center = screen.center().x;
        let clock = bout.clock.ceil().max(0.) as u32;
        let clock_rect = Rect::from_center_size(pos2(center, top + 24.), vec2(76., 54.));
        theme::panel(p, clock_rect, 6.0);
        p.text(
            clock_rect.center(),
            Align2::CENTER_CENTER,
            if bout.train.is_some() || bout.opts.timer <= 0.0 {
                "∞".into()
            } else {
                format!("{clock:02}")
            },
            theme::brush(36.),
            if clock <= 10 && bout.train.is_none() && bout.opts.timer > 0.0 {
                theme::P1_HL
            } else {
                theme::INK
            },
        );
        for (i, f) in bout.f.iter().enumerate() {
            let flipped = i == 1;
            let x = if flipped {
                center + 45.
            } else {
                center - 45. - width
            };
            let bar = Rect::from_min_size(pos2(x, top + 25.), vec2(width, 15.));
            let hp = (f.hp / f.max_hp.max(1.)) as f32;
            let badge = flow.feedback[i].or(match f.state {
                State::Blockstun => Some(Feedback::Block),
                State::Hitstun => Some(Feedback::Hit),
                _ => None,
            });
            let health_color = if f.flash > 0. {
                theme::FLASH
            } else if hp < 0.25 {
                theme::P1_HL
            } else {
                theme::HP_TOP
            };
            meter(p, bar, hp, flipped, health_color);
            let meter_color = if f.raging() || f.rage >= 100. {
                theme::RAGE_FULL
            } else {
                theme::RAGE_FILL
            };
            meter(
                p,
                bar.translate(vec2(0., 21.)).with_max_y(bar.max.y + 14.),
                if f.raging() {
                    (f.rage_t / 600.) as f32
                } else {
                    (f.rage / 100.) as f32
                },
                flipped,
                meter_color,
            );
            let edge = if flipped { bar.right() } else { bar.left() };
            let anchor = if flipped {
                Align2::RIGHT_CENTER
            } else {
                Align2::LEFT_CENTER
            };
            p.text(
                pos2(edge, top + 11.),
                anchor,
                f.def.name,
                FontId::proportional(18.),
                theme::INK,
            );
            p.text(
                pos2(edge, top + 57.),
                anchor,
                if f.raging() {
                    "RAGE ACTIVE"
                } else if f.rage >= 100. {
                    "SUPER READY"
                } else {
                    "RAGE"
                },
                FontId::monospace(10.),
                meter_color,
            );
            for n in 0..(bout.opts.rounds as usize).min(9) {
                let px = if flipped {
                    bar.left() + 8. + n as f32 * 13.
                } else {
                    bar.right() - 8. - n as f32 * 13.
                };
                p.circle(
                    pos2(px, top + 57.),
                    4.,
                    if (n as f64) < f.wins {
                        theme::GOLD
                    } else {
                        theme::PANEL_DEEP
                    },
                    Stroke::new(1., theme::GOLD),
                );
            }
            if let Some(b) = badge {
                let (s, c) = match b {
                    Feedback::Block => ("BLOCK", theme::BLOCK_BLUE),
                    Feedback::Hit => ("HIT", theme::P1_HL),
                    Feedback::Counter => ("COUNTER", theme::GOLD),
                    Feedback::Punish => ("PUNISH", theme::GOLD),
                };
                p.text(pos2(edge, top + 84.), anchor, s, FontId::monospace(15.), c);
            }
            if bout.combo[i] >= 2. {
                p.text(
                    pos2(edge, top + 108.),
                    anchor,
                    format!("{}  HITS", bout.combo[i] as u32),
                    theme::brush(24.),
                    theme::INK,
                );
            }
        }
        let banner = match bout.phase {
            "intro" if bout.round >= bout.opts.rounds * 2.0 - 1.0 && bout.opts.rounds > 1.0 => {
                Some("FINAL ROUND".into())
            }
            "intro" => Some(format!("ROUND {}", bout.round)),
            "fight" if (100.0..116.0).contains(&bout.pf) => Some("FIGHT".into()),
            "ko" => Some(if bout.ko_winner.is_some() {
                "K.O.".into()
            } else {
                "DRAW".into()
            }),
            _ => None,
        };
        if let Some(banner) = banner {
            let r = Rect::from_center_size(screen.center(), vec2(screen.width() * 0.55, 90.));
            theme::panel(p, r, 8.);
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                banner,
                theme::brush(48.),
                theme::GOLD,
            );
        }
    }
    pub(crate) fn match_actions(
        &mut self,
        root: &mut egui::Ui,
        flow: &AppFlow<'_>,
        nav: MenuNav,
    ) -> FrameAction {
        if nav.pause || nav.back {
            return FrameAction::Navigate(Screen::Pause);
        }
        let Some(train) = flow.bout.and_then(|b| b.train.as_ref()) else {
            return FrameAction::None;
        };
        let actions = [
            ("Cycle dummy", TrainingAction::CycleDummy),
            ("Hitboxes", TrainingAction::ToggleHitboxes),
            ("Step frame", TrainingAction::Step),
            ("Pause", TrainingAction::Step),
        ];
        self.move_cursor(Self::horizontal(nav) + Self::vertical(nav), actions.len());
        let keys = root.input(|i| {
            [
                i.key_pressed(egui::Key::T),
                i.key_pressed(egui::Key::G),
                i.key_pressed(egui::Key::F),
            ]
        });
        let mut action = FrameAction::None;
        egui::Area::new(egui::Id::unique("rokugan-ui-dojo"))
            .anchor(Align2::LEFT_BOTTOM, vec2(12., -12.))
            .show(root.ctx(), |ui| {
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(9)
                    .corner_radius(6)
                    .show(ui, |ui| {
                        ui.colored_label(theme::GOLD, "TRAINING DOJO");
                        ui.label(format!(
                            "Dummy: {}   ·   {} hits / {:.0} damage",
                            train.dummy, train.combo, train.combo_dmg
                        ));
                        if let Some(info) = &train.info {
                            ui.label(format!(
                                "{}   ·   startup {} / active {} / recovery {}",
                                info.name, info.startup, info.active, info.recovery
                            ));
                            ui.label(format!(
                                "On hit: {}   ·   On block: {}",
                                advantage(info.on_hit.as_ref()),
                                advantage(info.on_block.as_ref())
                            ));
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Input:");
                            for entry in train.hist.iter().take(8) {
                                ui.monospace(&entry.tok);
                            }
                        });
                        ui.label(if train.boxes {
                            "Hitboxes on"
                        } else {
                            "Hitboxes off"
                        });
                        for (i, (label, command)) in actions.into_iter().enumerate() {
                            if Self::button(ui, label, self.cursor == i).clicked()
                                || nav.confirm && self.cursor == i
                                || keys.get(i) == Some(&true)
                            {
                                action = if i == 3 {
                                    FrameAction::Navigate(Screen::Pause)
                                } else {
                                    FrameAction::Training(command)
                                };
                            }
                        }
                    });
            });
        action
    }
}
fn meter(p: &egui::Painter, r: Rect, value: f32, reverse: bool, tint: Color32) {
    p.rect_filled(r, 3, theme::PANEL_DEEP);
    let w = r.width() * value.clamp(0., 1.);
    if w > 0. {
        let x = if reverse { r.max.x - w } else { r.min.x };
        p.rect_filled(
            Rect::from_min_size(pos2(x, r.min.y), vec2(w, r.height())),
            3,
            tint,
        );
    }
    p.rect_stroke(
        r,
        3,
        Stroke::new(1., theme::HAIRLINE),
        egui::StrokeKind::Inside,
    );
}

fn advantage(adv: Option<&rokugan_sim::matchsim::Adv>) -> String {
    use rokugan_sim::matchsim::Adv;
    match adv {
        Some(Adv::KD) => "KD".into(),
        Some(Adv::Num(n)) => format!("{n:+}"),
        None => "—".into(),
    }
}
