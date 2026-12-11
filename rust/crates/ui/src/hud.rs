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
        let ko = KoCue::from_bout(bout);
        if let Some(ko) = ko {
            ko.wash(
                p,
                screen,
                flow.settings.is_none_or(|s| s.video.screen_flash),
            );
        }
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
        if let Some(ko) = ko {
            ko.brush(p, screen);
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
// CSS .announce.ko / @keyframes ann, brush. pf stalls during hitstop
// and advances only every third slow tick; reconstruct display time from
// the three existing sim clocks, without advancing or mutating the bout.
#[derive(Clone, Copy)]
struct KoCue {
    time: f32,
    lethal: bool,
}

impl KoCue {
    fn from_bout(bout: &Match) -> Option<Self> {
        if bout.phase != "ko" {
            return None;
        }
        let lethal = bout.opts.timer <= 0. || bout.clock > 0.;
        let elapsed = if !lethal {
            bout.pf
        } else if bout.hitstop > 0. {
            26. - bout.hitstop
        } else if bout.slow > 0. {
            146. - bout.slow
        } else {
            146. + (bout.pf - 40.).max(0.)
        };
        Some(Self {
            time: elapsed.max(0.) as f32 / 60.,
            lethal,
        })
    }

    fn wash(self, p: &egui::Painter, screen: Rect, flash: bool) {
        if !self.lethal {
            return;
        }
        // The native compositor receives an already combined 3D scene.
        // Treat dimming as a scene wash under vitals, not a badge/panel over
        // the fighters. A backdrop-only mask would need a renderer seam.
        let slow_end = 146. / 60.;
        let dim = if self.time < slow_end {
            1. - (-self.time * 10.).exp()
        } else {
            (1. - (self.time - slow_end) / 0.28).max(0.).powi(2)
        };
        if dim > 0. {
            p.rect_filled(
                screen,
                0,
                Color32::from_rgba_unmultiplied(36, 4, 7, (82. * dim) as u8),
            );
        }
        if flash && self.time < 0.35 {
            let alpha = 0.9 * (1. - self.time / 0.35).powi(2);
            p.rect_filled(
                screen,
                0,
                Color32::from_white_alpha((255. * alpha).round() as u8),
            );
        }
    }

    fn brush(self, p: &egui::Painter, screen: Rect) {
        let enter = (self.time / 0.21).clamp(0., 1.);
        let exit = ((1.4 - self.time) / 0.28).clamp(0., 1.);
        let alpha = (1. - (1. - enter).powi(3)) * exit;
        if alpha <= 0. {
            return;
        }
        let grow = 1. - (1. - (self.time / 0.35).clamp(0., 1.)).powi(3);
        // The native fight framing is tighter than JS (heads sit higher).
        // Keep the brush/text in the strip immediately below the clock.
        let rect = Rect::from_min_size(
            screen.min + screen.size() * vec2(0.08, 0.135),
            screen.size() * vec2(0.84, 0.136),
        );
        p.add(egui::Shape::mesh(ko_brush_mesh(rect, grow, alpha)));
        let scale = (screen.width() / 1280.).min(screen.height() / 720.);
        let size = 110. * scale * (1. + 1.2 * (1. - enter).powi(3));
        let at = pos2(screen.center().x, screen.top() + screen.height() * 0.198);
        let text = if self.lethal {
            "一本！ Ippon!"
        } else {
            "Time!"
        };
        let font = theme::brush(size);
        for (x, y) in [(-3., 1.), (3., 1.), (0., -3.), (0., 4.)] {
            p.text(
                at + vec2(x, y) * scale,
                Align2::CENTER_CENTER,
                text,
                font.clone(),
                Color32::from_rgba_unmultiplied(129, 15, 7, (105. * alpha) as u8),
            );
        }
        p.text(
            at,
            Align2::CENTER_CENTER,
            text,
            font,
            Color32::from_white_alpha((255. * alpha) as u8),
        );
    }
}

fn ko_brush_mesh(r: Rect, grow: f32, opacity: f32) -> egui::Mesh {
    // The clip polygon's upper/lower outlines plus the CSS gradient stops.
    const TOP: [(f32, f32); 5] = [
        (0., 0.30),
        (0.06, 0.08),
        (0.40, 0.14),
        (0.70, 0.),
        (1., 0.22),
    ];
    const BOTTOM: [(f32, f32); 6] = [
        (0., 0.30),
        (0.02, 1.),
        (0.20, 0.84),
        (0.60, 0.92),
        (0.96, 0.70),
        (1., 0.22),
    ];
    const FADE: [(f32, f32); 6] = [
        (0., 0.),
        (0.03, 0.),
        (0.08, 0.85),
        (0.70, 0.85),
        (0.85, 0.5),
        (0.97, 0.),
    ];
    fn lerp(points: &[(f32, f32)], at: f32) -> f32 {
        for segment in points.windows(2) {
            let [(a, y), (b, z)] = [segment[0], segment[1]];
            if at <= b {
                return y + (z - y) * ((at - a) / (b - a)).clamp(0., 1.);
            }
        }
        points.last().unwrap().1
    }
    let mut mesh = egui::Mesh::default();
    for (i, x) in [
        0., 0.02, 0.03, 0.06, 0.08, 0.20, 0.40, 0.60, 0.70, 0.85, 0.96, 0.97, 1.,
    ]
    .into_iter()
    .enumerate()
    {
        for outline in [&TOP[..], &BOTTOM[..]] {
            let y = lerp(outline, x);
            let a = lerp(&FADE, x + (y - 0.5) * 0.017);
            mesh.colored_vertex(
                pos2(r.left() + r.width() * x * grow, r.top() + r.height() * y),
                Color32::from_rgba_unmultiplied(150, 10, 10, (255. * a * opacity) as u8),
            );
        }
        if i > 0 {
            let a = 2 * (i as u32 - 1);
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 3, a + 2);
        }
    }
    mesh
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
