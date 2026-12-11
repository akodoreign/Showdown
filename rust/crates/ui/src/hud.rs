use super::*;
use egui::{Align2, Color32, FontId, Stroke, pos2, vec2};
use rokugan_sim::fighter::State;

impl Ui {
    pub(crate) fn draw_hud(&mut self, root: &egui::Ui, flow: &AppFlow<'_>) {
        let Some(bout) = flow.bout else {
            return;
        };
        self.fight_hud(
            root,
            bout,
            flow.settings.is_none_or(|s| s.video.screen_flash),
            |ui| ui.ordinary_vitals(root, bout, flow),
        );
    }

    /// Paint boss vitals and the same round, cut-in, KO and victory timeline
    /// as a roster fight inside the existing Story overlay's egui pass.
    pub fn draw_boss_hud(&mut self, root: &egui::Ui, bout: &Match, phase: &str, flash: bool) {
        self.fight_hud(root, bout, flash, |ui| ui.boss_vitals(root, bout, phase));
    }

    fn fight_hud(
        &mut self,
        root: &egui::Ui,
        bout: &Match,
        flash: bool,
        vitals: impl FnOnce(&mut Self),
    ) {
        let screen = root.max_rect();
        let p = root.painter();
        let ko = KoCue::from_bout(bout);
        if let Some(ko) = ko {
            ko.wash(p, screen, flash);
        }
        vitals(self);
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
        self.cut_in(root, bout);
        if let Some(ko) = ko {
            ko.brush(p, screen);
        }
        self.victory_quote(root, bout);
    }
    fn ordinary_vitals(&self, root: &egui::Ui, bout: &Match, flow: &AppFlow<'_>) {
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
            if bout.train.is_some() || bout.opts.timer <= 0.0 {
                theme::sans(36.)
            } else {
                theme::brush(36.)
            },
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
                p.text(
                    pos2(
                        edge,
                        if bout.train.is_some() {
                            screen.top() + screen.height() * 0.46
                        } else {
                            top + 84.
                        },
                    ),
                    anchor,
                    s,
                    FontId::monospace(15.),
                    c,
                );
            }
            if bout.combo[i] >= 2. {
                p.text(
                    pos2(
                        edge,
                        if bout.train.is_some() {
                            screen.top() + screen.height() * 0.56
                        } else {
                            top + 108.
                        },
                    ),
                    anchor,
                    format!("{}  HITS", bout.combo[i] as u32),
                    theme::brush(24.),
                    theme::INK,
                );
            }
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
        self.training_tools(root, flow, Some(nav))
    }

    pub(crate) fn training_tools(
        &mut self,
        root: &mut egui::Ui,
        flow: &AppFlow<'_>,
        input: Option<MenuNav>,
    ) -> FrameAction {
        let nav = input.unwrap_or_default();
        let Some(train) = flow.bout.and_then(|b| b.train.as_ref()) else {
            return FrameAction::None;
        };
        let actions = [
            (
                format!(
                    "Dummy: {}",
                    if train.dummy == "none" {
                        "stand"
                    } else {
                        train.dummy
                    }
                ),
                "T",
                TrainingAction::CycleDummy,
            ),
            (
                format!("Boxes: {}", if train.boxes { "on" } else { "off" }),
                "G",
                TrainingAction::ToggleHitboxes,
            ),
            ("Step 1f".into(), "F", TrainingAction::Step),
            ("Pause".into(), "Esc", TrainingAction::Step),
        ];
        let keys = if input.is_some() {
            self.move_cursor(Self::horizontal(nav) + Self::vertical(nav), actions.len());
            root.input(|i| {
                [
                    i.key_pressed(egui::Key::T),
                    i.key_pressed(egui::Key::G),
                    i.key_pressed(egui::Key::F),
                ]
            })
        } else {
            [false; 3]
        };
        let p = root.painter();
        let screen = root.max_rect();
        let scale = (screen.width() / 510.).min(1.);
        let origin = screen.min + vec2(screen.width() * 0.02, 130. * scale);
        let rect = |x: f32, y: f32, w: f32, h: f32| {
            Rect::from_min_size(origin + vec2(x, y) * scale, vec2(w, h) * scale)
        };
        let font = theme::sans(13. * scale);
        let heading = theme::brush(18. * scale);
        let table_label = Color32::from_rgb(168, 144, 112);
        // The software readback through the real linear-sRGB painter showed
        // washed-out table text on bright stages at the literal CSS alpha.
        let dark = Color32::from_rgba_unmultiplied(8, 4, 2, 235);
        let rim = theme::CONTROL_RIM;
        let data_p = p.with_clip_rect(screen);
        let p = &data_p;
        let frame_h: f32 = if train.info.is_some() { 206. } else { 66. };
        let history = rect(
            0.,
            0.,
            92.,
            frame_h.max(10. + 22. * train.hist.len().max(1) as f32),
        );
        theme::lacquer(p, history, dark, rim);
        if train.hist.is_empty() {
            p.text(
                history.center(),
                Align2::CENTER_CENTER,
                "Input",
                font.clone(),
                table_label,
            );
        }
        for (i, entry) in train.hist.iter().enumerate() {
            let cell = rect(7., 5. + i as f32 * 22., 78., 22.);
            p.hline(
                cell.x_range(),
                cell.bottom(),
                Stroke::new(1., theme::CONTROL_FILL),
            );
            let tok = p.with_clip_rect(
                cell.with_max_x(cell.right() - 20. * scale)
                    .intersect(screen),
            );
            tok.text(
                cell.left_center(),
                Align2::LEFT_CENTER,
                &entry.tok,
                theme::sans_bold(13. * scale),
                theme::INK,
            );
            p.text(
                cell.right_center(),
                Align2::RIGHT_CENTER,
                format!("{:.0}", (entry.f + 1.).min(99.)),
                font.clone(),
                table_label,
            );
        }
        let frame_rect = rect(
            104.,
            0.,
            190.,
            if train.info.is_some() { 206. } else { 66. },
        );
        theme::lacquer(p, frame_rect, dark, rim);
        let title = train.info.as_ref().map_or("Frame data", |info| info.name);
        p.with_clip_rect(frame_rect.shrink(6. * scale).intersect(screen))
            .text(
                rect(113., 7., 0., 0.).min,
                Align2::LEFT_TOP,
                title,
                heading,
                Color32::from_rgb(246, 226, 168),
            );
        if let Some(info) = &train.info {
            let stats = [
                ("Startup", format!("{:.0}", info.startup), theme::INK),
                ("Active", format!("{:.0}", info.active), theme::INK),
                ("Recovery", format!("{:.0}", info.recovery), theme::INK),
                (
                    "On block",
                    advantage(info.on_block),
                    advantage_color(info.on_block),
                ),
                (
                    "On hit",
                    advantage(info.on_hit),
                    advantage_color(info.on_hit),
                ),
                (
                    "Damage",
                    if info.dmg == 0. {
                        "—".into()
                    } else {
                        format!("{:.0}", info.dmg)
                    },
                    theme::INK,
                ),
                (
                    "Combo",
                    if train.combo == 0. {
                        "—".into()
                    } else {
                        format!("{:.0} hits · {:.0}", train.combo, train.combo_dmg)
                    },
                    theme::INK,
                ),
            ];
            for (i, (label, value, color)) in stats.into_iter().enumerate() {
                let row = rect(113., 32. + i as f32 * 23., 172., 23.);
                p.hline(
                    row.x_range(),
                    row.bottom(),
                    Stroke::new(1., theme::CONTROL_FILL),
                );
                p.text(
                    row.left_center(),
                    Align2::LEFT_CENTER,
                    label,
                    font.clone(),
                    table_label,
                );
                p.text(
                    row.right_center(),
                    Align2::RIGHT_CENTER,
                    value,
                    font.clone(),
                    color,
                );
            }
        } else {
            p.text(
                rect(113., 36., 0., 0.).min,
                Align2::LEFT_TOP,
                "Attack to see it.",
                font.clone(),
                table_label,
            );
        }
        let mut action = FrameAction::None;
        for (i, (label, chip, command)) in actions.into_iter().enumerate() {
            let row = rect(306., i as f32 * 32., 158., 27.);
            let r = input.map(|_| {
                let r = root.interact(
                    row,
                    root.scope_id().with(("dojo-tool", i)),
                    egui::Sense::click(),
                );
                r.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, self.cursor == i, &label)
                });
                r
            });
            let hover = r.as_ref().is_some_and(egui::Response::hovered);
            let fill = if hover {
                Color32::from_rgba_unmultiplied(30, 18, 8, 217)
            } else {
                dark
            };
            let outline = if hover || input.is_some() && self.cursor == i {
                Color32::from_rgb(200, 160, 90)
            } else {
                rim
            };
            theme::lacquer(p, row, fill, outline);
            p.text(
                row.left_center() + vec2(8., 0.) * scale,
                Align2::LEFT_CENTER,
                label,
                font.clone(),
                theme::INK,
            );
            let key_rect = Rect::from_center_size(
                row.right_center() - vec2(18., 0.) * scale,
                vec2(22., 16.) * scale,
            );
            p.rect_filled(key_rect, 3, theme::FIELD_FILL);
            p.rect_stroke(key_rect, 3, Stroke::new(1., rim), egui::StrokeKind::Inside);
            p.text(
                key_rect.center(),
                Align2::CENTER_CENTER,
                chip,
                theme::sans(10. * scale),
                table_label,
            );
            if r.is_some_and(|r| {
                r.clicked_by(egui::PointerButton::Primary) || (!nav.confirm && r.clicked())
            }) || nav.confirm && self.cursor == i
                || keys.get(i) == Some(&true)
            {
                action = if i == 3 {
                    FrameAction::Navigate(Screen::Pause)
                } else {
                    FrameAction::Training(command)
                };
            }
        }
        if train.boxes {
            // CSS tool chrome; swatches are the frozen train-viz.js HURT/HIT
            // colors, not another collision-box draw or input binding.
            let legend = rect(306., 128., 158., 23.);
            theme::lacquer(p, legend, dark, rim);
            for (x, label, color) in [(317., "Hurt", 0x39d7ff_u32), (389., "Hit", 0xff3355)] {
                let [_, r, g, b] = color.to_be_bytes();
                let ink = Color32::from_rgb(r, g, b);
                p.rect_stroke(
                    rect(x, 135., 9., 9.),
                    0,
                    Stroke::new(1., ink),
                    egui::StrokeKind::Inside,
                );
                p.text(
                    rect(x + 14., 139.5, 0., 0.).min,
                    Align2::LEFT_CENTER,
                    label,
                    font.clone(),
                    ink,
                );
            }
        }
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
    /// The retained super-finish discriminator (Match::super_finish): picks
    /// the 一閃 ISSEN brush over 一本！Ippon! on a lethal finish. JS sources
    /// this from the announce event (game.js:494); the snapshot-only HUD reads
    /// the Match field instead — same brush language, geometry and colors.
    super_finish: bool,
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
            super_finish: bout.super_finish,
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
        let text = if !self.lethal {
            "Time!"
        } else if self.super_finish {
            "一閃 ISSEN"
        } else {
            "一本！ Ippon!"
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

fn advantage(adv: Option<rokugan_sim::matchsim::Adv>) -> String {
    use rokugan_sim::matchsim::Adv;
    match adv {
        Some(Adv::KD) => "KD".into(),
        Some(Adv::Num(n)) if n < 0. => format!("−{}", -n),
        Some(Adv::Num(n)) if n > 0. => format!("+{n}"),
        Some(Adv::Num(_)) => "0".into(),
        None => "—".into(),
    }
}

fn advantage_color(adv: Option<rokugan_sim::matchsim::Adv>) -> Color32 {
    use rokugan_sim::matchsim::Adv;
    match adv {
        Some(Adv::Num(n)) if n < 0. => theme::FRAME_BAD,
        Some(_) => theme::FRAME_GOOD,
        None => theme::DIM,
    }
}
