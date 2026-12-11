use super::*;
use egui::{Color32, Pos2, Stroke, StrokeKind, pos2, vec2};

impl Ui {
    pub(crate) fn pause(
        &mut self,
        root: &mut egui::Ui,
        flow: &AppFlow<'_>,
        nav: MenuNav,
    ) -> FrameAction {
        use FrameAction::*;
        if nav.back || nav.pause {
            return Resume;
        }
        let rows: &[(&str, FrameAction)] = if flow.mode == Some(Mode::Training) {
            &[
                ("Resume", Resume),
                ("Step one frame", Training(TrainingAction::Step)),
                ("Options", Navigate(Screen::Options)),
                ("Restart", Restart),
                ("Quit to Title", Navigate(Screen::Title)),
            ]
        } else {
            &[
                ("Resume", Resume),
                ("Options", Navigate(Screen::Options)),
                ("Restart", Restart),
                ("Quit to Title", Navigate(Screen::Title)),
            ]
        };
        let labels: Vec<_> = rows.iter().map(|(label, _)| *label).collect();
        match theme::pause_panel(root, "Paused", &labels, &mut self.cursor, nav).map(|i| &rows[i].1)
        {
            Some(Resume) => Resume,
            Some(Training(command)) => Training(*command),
            Some(Navigate(screen)) => Navigate(*screen),
            Some(Restart) => Restart,
            _ => None,
        }
    }

    pub(crate) fn results(
        &mut self,
        root: &mut egui::Ui,
        flow: &AppFlow<'_>,
        nav: MenuNav,
    ) -> FrameAction {
        use FrameAction::*;
        let mode = flow.mode.unwrap_or(if flow.arcade_next {
            Mode::Arcade
        } else {
            Mode::Versus
        });
        if nav.back {
            return Navigate(Screen::Title);
        }
        let first = if flow.arcade_next {
            "Next opponent"
        } else {
            "Rematch"
        };
        let rect = self.results_ribbon(root, flow.bout, Option::None, 3);
        match result_rows(
            root,
            rect,
            &[first, "Character select", "Title"],
            &mut self.cursor,
            nav,
        ) {
            Some(0) if flow.arcade_next => ArcadeNext,
            Some(0) => Rematch,
            Some(1) => Navigate(Screen::Characters(mode)),
            Some(2) => Navigate(Screen::Title),
            _ => None,
        }
    }

    fn clan(&self, id: &str) -> Color32 {
        self.roster
            .get(id)
            .map_or(Color32::GRAY, |f| theme::hex_rgb(f.color))
    }

    fn expression(&mut self, id: &str, defeat: bool) -> Option<TextureHandle> {
        let index = self.roster.fighters.iter().position(|f| f.id == id)?;
        let mood = if defeat { "hurt" } else { "happy" };
        let root = &self.art_root;
        let texture = self.expressions.entry((index, defeat)).or_insert_with(|| {
            let path =
                data::bust_path(root, id, mood).or_else(|| data::bust_path(root, id, "neutral"));
            if defeat {
                let mut rgba = image::open(path?).ok()?.thumbnail(512, 512).into_rgba8();
                for px in rgba.pixels_mut() {
                    let gray = 0.213 * f32::from(px[0])
                        + 0.715 * f32::from(px[1])
                        + 0.072 * f32::from(px[2]);
                    for c in &mut px.0[..3] {
                        *c = (f32::from(*c) * 0.4 + gray * 0.6).round() as u8;
                    }
                }
                Some(self.ctx.load_texture(
                    format!("result-{id}-hurt"),
                    egui::ColorImage::from_rgba_unmultiplied(
                        [rgba.width() as usize, rgba.height() as usize],
                        rgba.as_raw(),
                    ),
                    egui::TextureOptions::LINEAR,
                ))
            } else {
                Self::texture(&self.ctx, &format!("result-{id}-happy"), path, 512)
            }
        });
        texture.clone().or_else(|| self.busts[index].clone())
    }

    /// CSS `.results .win`: draw above the existing world, and return the menu
    /// slot to the owner of the result actions (Versus, Road or Story).
    pub fn results_ribbon(
        &mut self,
        root: &egui::Ui,
        bout: Option<&Match>,
        note: Option<&str>,
        rows: usize,
    ) -> Rect {
        theme::scrim(root, 140);
        let p = root.painter();
        let screen = root.max_rect();
        let scale = (screen.width() / 960.).min(screen.height() / 600.).min(1.);
        let winner = bout.and_then(|b| b.winner.and_then(|i| b.f.get(i)));
        let loser = bout.and_then(|b| b.winner.filter(|i| *i < 2).map(|i| &b.f[1 - i]));
        let happy = winner.and_then(|f| self.expression(f.def.id, false));
        let hurt = loser.and_then(|f| self.expression(f.def.id, true));
        let happy_h = (screen.height() * 0.5).min(360. * scale);
        let hurt_h = (screen.height() * 0.26).min(187. * scale);
        let size = |tex: &TextureHandle, height| {
            vec2(
                height * tex.resolution_vec2().x / tex.resolution_vec2().y,
                height,
            )
        };
        let title = winner.map_or_else(|| "Draw".to_owned(), |f| format!("{} wins", f.def.name));
        let quote = bout.and_then(|b| b.quote.as_deref()).unwrap_or("");
        let left = happy
            .as_ref()
            .map_or(0., |t| size(t, happy_h).x + 20. * scale);
        let right = hurt
            .as_ref()
            .map_or(0., |t| size(t, hurt_h).x + 20. * scale);
        let measure =
            |text: &str, font| p.layout_no_wrap(text.to_owned(), font, theme::INK).size().x;
        let text_w = measure(&title, theme::brush(44. * scale))
            .max(measure(quote, theme::sans(22. * scale)))
            .clamp(320. * scale, 520. * scale)
            .min(screen.width() - left - right - 76. * scale);
        let ribbon_h = if winner.is_some() {
            happy_h.max(155. * scale) + 20. * scale
        } else {
            130. * scale
        };
        let menu_h = (rows as f32 * 47. - 4.) * scale;
        let top = screen.center().y - (ribbon_h + menu_h + 18. * scale) * 0.5;
        let ribbon = Rect::from_center_size(
            pos2(screen.center().x, top + ribbon_h * 0.5),
            vec2(left + text_w + right + 60. * scale, ribbon_h),
        );
        let color = winner.map_or(Color32::GRAY, |f| self.clan(f.def.id));
        theme::gradient(
            p,
            ribbon,
            &[
                (
                    0.,
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 128),
                ),
                (1., Color32::TRANSPARENT),
            ],
            false,
        );
        let bottom = ribbon.bottom() - 10. * scale;
        let start = ribbon.left() + 30. * scale;
        if let Some(t) = happy.as_ref() {
            image(
                p,
                t,
                pos2(start, bottom - happy_h),
                size(t, happy_h),
                false,
                Color32::WHITE,
            );
        }
        if let Some(t) = hurt.as_ref() {
            image(
                p,
                t,
                pos2(start + left + text_w + 20. * scale, bottom - hurt_h),
                size(t, hurt_h),
                true,
                Color32::from_white_alpha(153),
            );
        }
        let x = start + left;
        let mut y = bottom;
        if !quote.is_empty() {
            y = text_bottom(
                p,
                x,
                y,
                quote,
                theme::sans(22. * scale),
                theme::INK,
                true,
                text_w,
            ) - 8. * scale;
        }
        y = text_bottom(
            p,
            x,
            y,
            &title,
            theme::brush(44. * scale),
            theme::INK,
            false,
            text_w,
        );
        if let Some(b) = bout {
            let score = format!(
                "{}   {} — {}   {}",
                b.f[0].def.name, b.f[0].wins, b.f[1].wins, b.f[1].def.name
            );
            y = text_bottom(
                p,
                x,
                y - 3. * scale,
                &score,
                theme::sans(13. * scale),
                theme::DIM,
                false,
                text_w,
            );
        }
        if let Some(note) = note {
            text_bottom(
                p,
                x,
                y - 4. * scale,
                note,
                theme::sans_bold(13. * scale),
                theme::GOLD,
                false,
                text_w,
            );
        }
        Rect::from_min_size(
            pos2(
                screen.center().x - 160. * scale,
                ribbon.bottom() + 18. * scale,
            ),
            vec2(320. * scale, menu_h),
        )
    }

    pub(crate) fn victory_quote(&mut self, root: &egui::Ui, bout: &Match) {
        if bout.phase != "ko" || bout.over || bout.pf < 140. {
            return;
        }
        let Some((f, quote)) = bout
            .ko_winner
            .and_then(|i| bout.f.get(i))
            .zip(bout.quote.as_deref())
        else {
            return;
        };
        let portrait = self.expression(f.def.id, false);
        let screen = root.max_rect();
        let width = 820.0_f32.min(screen.width() * 0.86);
        let scale = (width / 820.).sqrt().min(1.);
        let progress = theme::ease_out(((bout.pf - 140.) / 24.) as f32);
        let alpha = |color: Color32| color.gamma_multiply(progress);
        let h = 130. * scale;
        let rect = Rect::from_min_size(
            pos2(
                screen.center().x - width / 2.,
                screen.bottom() - screen.height() * 0.07 - h + 18. * (1. - progress),
            ),
            vec2(width, h),
        );
        let p = root.painter();
        theme::gradient(
            p,
            rect,
            &[
                (0., alpha(Color32::from_rgba_unmultiplied(30, 10, 8, 235))),
                (1., alpha(Color32::from_rgba_unmultiplied(12, 6, 4, 235))),
            ],
            true,
        );
        p.rect_stroke(
            rect,
            0.,
            Stroke::new(2., alpha(theme::GOLD)),
            StrokeKind::Inside,
        );
        p.rect_stroke(
            rect.shrink(2.),
            0.,
            Stroke::new(3., alpha(theme::PANEL_DEEP)),
            StrokeKind::Inside,
        );
        let inset = rect.min + vec2(10., 10.) * scale;
        let inner = Rect::from_min_size(inset, vec2(110., 110.) * scale);
        if let Some(tex) = portrait.as_ref() {
            let ratio = tex.resolution_vec2().x / tex.resolution_vec2().y;
            let uv = Rect::from_min_max(
                pos2(((1. - 1. / ratio) * 0.5).max(0.), 0.),
                pos2((0.5 + 0.5 / ratio).min(1.), ratio.min(1.)),
            );
            p.image(tex.id(), inner, uv, alpha(Color32::WHITE));
        }
        p.rect_stroke(
            inner,
            0.,
            Stroke::new(2., alpha(self.clan(f.def.id))),
            StrokeKind::Inside,
        );
        let name = if f.hp >= f.max_hp {
            format!("{} · 完勝 Perfect", f.def.name)
        } else {
            f.def.name.to_owned()
        };
        let x = inner.right() + 18. * scale;
        // The JS plaque renders this line inside a <q> and css/style.css:209
        // sets quotes: '“' '”' — the browser wraps it in curly glyphs. Match
        // that plate language here (the results ribbon keeps its bare
        // blockquote line, ui.js results()).
        let text = styled_text(
            p,
            &format!("“{quote}”"),
            theme::sans(20. * scale),
            alpha(theme::INK),
            true,
            rect.right() - x - 22. * scale,
        );
        let name = styled_text(
            p,
            &name,
            theme::brush(28. * scale),
            alpha(theme::GOLD),
            false,
            rect.right() - x - 22. * scale,
        );
        let top = rect.center().y - (name.size().y + text.size().y + 4.) * 0.5;
        let text_y = top + name.size().y + 4.;
        p.galley(pos2(x, top), name, alpha(theme::GOLD));
        p.galley(pos2(x, text_y), text, alpha(theme::INK));
    }
}

pub fn result_rows(
    root: &mut egui::Ui,
    rect: Rect,
    labels: &[&str],
    cursor: &mut usize,
    nav: MenuNav,
) -> Option<usize> {
    let row = (rect.height() + 4.) / labels.len() as f32 - 4.;
    let mut list = root.new_child(egui::UiBuilder::new().id_salt("result-list").max_rect(rect));
    theme::menu_rows(&mut list, labels, cursor, nav, rect.width(), row)
}

fn image(
    p: &egui::Painter,
    texture: &TextureHandle,
    start: Pos2,
    size: Vec2,
    mirror: bool,
    tint: Color32,
) {
    let uv = if mirror {
        Rect {
            min: pos2(1., 0.),
            max: pos2(0., 1.),
        }
    } else {
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))
    };
    p.image(texture.id(), Rect::from_min_size(start, size), uv, tint);
}

fn styled_text(
    p: &egui::Painter,
    text: &str,
    font: egui::FontId,
    ink: Color32,
    italic: bool,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, ink, width);
    job.sections[0].format.italics = italic;
    p.layout_job(job)
}

fn text_bottom(
    p: &egui::Painter,
    x: f32,
    y: f32,
    text: &str,
    font: egui::FontId,
    ink: Color32,
    italic: bool,
    width: f32,
) -> f32 {
    let galley = styled_text(p, text, font, ink, italic, width);
    let y = y - galley.size().y;
    p.galley(pos2(x, y), galley, ink);
    y
}
