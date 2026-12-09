use super::*;
use egui::{Align2, Color32, FontId, RichText, Sense, Stroke, StrokeKind, pos2, vec2};

fn image_card(
    ui: &mut egui::Ui,
    size: Vec2,
    image: Option<&TextureHandle>,
    mark: &str,
    tint: Color32,
    selected: bool,
    label: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 5, tint.gamma_multiply(0.40));
    let art = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y - 24.0));
    if let Some(img) = image {
        let scale =
            (art.width() / img.resolution_vec2().x).min(art.height() / img.resolution_vec2().y);
        p.image(
            img.id(),
            Rect::from_center_size(art.center(), img.resolution_vec2() * scale),
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
    } else {
        p.text(
            art.center(),
            Align2::CENTER_CENTER,
            mark,
            theme::brush(40.0),
            tint,
        );
    }
    p.rect_filled(
        Rect::from_min_max(pos2(rect.min.x, art.max.y), rect.max),
        0,
        theme::PANEL_DEEP,
    );
    p.text(
        rect.center_bottom() - vec2(0., 12.),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        theme::INK,
    );
    p.rect_stroke(
        rect,
        5,
        Stroke::new(
            if selected { 2. } else { 1. },
            if selected {
                theme::GOLD
            } else if response.hovered() {
                theme::INK
            } else {
                theme::HAIRLINE
            },
        ),
        StrokeKind::Inside,
    );
    response.on_hover_text(label)
}

impl Ui {
    pub(crate) fn characters(
        &mut self,
        ui: &mut egui::Ui,
        nav: MenuNav,
        mode: Mode,
    ) -> FrameAction {
        Self::title(
            ui,
            if self.fighter_side == 0 {
                "01  /  PLAYER ONE"
            } else {
                "01  /  PLAYER TWO"
            },
            "Choose your fighter",
        );
        let count = self.roster.fighters.len();
        let columns = ((ui.available_width() / 157.0) as usize).clamp(1, 5);
        let movement = Self::horizontal(nav) + Self::vertical(nav) * columns as i32;
        self.move_cursor(movement, count);
        let side = self.fighter_side;
        let mut confirm = nav.confirm;
        let previous = self.selected[side];
        let width = ((ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32)
            .clamp(40.0, 180.0);
        for row in (0..count).step_by(columns) {
            ui.horizontal(|ui| {
                for i in row..(row + columns).min(count) {
                    let f = &self.roster.fighters[i];
                    let r = image_card(
                        ui,
                        vec2(width, 92.),
                        self.busts[i].as_ref(),
                        f.mon,
                        theme::hex_rgb(f.color),
                        self.cursor == i,
                        &f.name,
                    );
                    if self.cursor == i && movement != 0 {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() {
                        self.cursor = i;
                        confirm = true;
                    }
                }
            });
        }
        self.selected[side] = self.cursor;
        if previous != self.cursor {
            self.outfit[side] = 0;
        }
        let f = &self.roster.fighters[self.cursor];
        ui.label(RichText::new(f.title).color(theme::GOLD));
        ui.label(format!(
            "{}  ·  {}  ·  {}",
            f.clan,
            f.weapon,
            f.height_label()
        ));
        let outfits = self.outfits.outfits_for(&f.id);
        let mut adjust = 0;
        ui.horizontal_wrapped(|ui| {
            if ui.button("◀ Outfit").clicked() {
                adjust -= 1;
            }
            ui.label(outfit_name(outfits, self.outfit[side]));
            if ui.button("Outfit ▶").clicked() {
                adjust += 1;
            }
        });
        ui.label("Arrow keys / D-pad: fighter   ·   PgUp / PgDn or pad Start: outfit");
        adjust += ui.input(|i| {
            i32::from(i.key_pressed(egui::Key::PageDown))
                - i32::from(i.key_pressed(egui::Key::PageUp))
        });
        // Up/down + confirm is not required: pad can reach the dedicated wardrobe picker from Title.
        if nav.pause {
            adjust += 1;
        }
        self.outfit[side] = wrap(self.outfit[side], adjust, outfits.len() + 1);
        let mut back = nav.back;
        ui.horizontal_wrapped(|ui| {
            confirm |= Self::button(ui, "Lock fighter", false).clicked();
            back |= Self::button(ui, "Back", false).clicked();
        });
        if back {
            if side == 0 {
                return FrameAction::Navigate(Screen::Title);
            }
            self.fighter_side = 0;
            self.cursor = self.selected[0];
        } else if confirm {
            if side + 1 == self.pick_count {
                return FrameAction::Navigate(Screen::Stages(mode));
            }
            self.fighter_side += 1;
            self.cursor = self.selected[self.fighter_side];
        }
        FrameAction::None
    }
    pub(crate) fn stage_select(
        &mut self,
        ui: &mut egui::Ui,
        nav: MenuNav,
        mode: Mode,
    ) -> FrameAction {
        Self::title(ui, "02  /  BATTLEFIELD", "Choose your arena");
        let count = self.arenas.arenas.len();
        let columns = ((ui.available_width() / 177.0) as usize).clamp(1, 5);
        let movement = Self::horizontal(nav) + Self::vertical(nav) * columns as i32;
        self.move_cursor(movement, count);
        let mut confirm = nav.confirm;
        let width =
            ((ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32).clamp(40., 210.);
        for row in (0..count).step_by(columns) {
            ui.horizontal(|ui| {
                for i in row..(row + columns).min(count) {
                    let a = &self.arenas.arenas[i];
                    let r = image_card(
                        ui,
                        vec2(width, 100.),
                        self.stages[i].as_ref(),
                        "地",
                        theme::hex_rgb(a.sky.1),
                        self.cursor == i,
                        a.name,
                    );
                    if self.cursor == i && movement != 0 {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() {
                        self.cursor = i;
                        confirm = true;
                    }
                }
            });
        }
        self.arena = self.cursor;
        let a = &self.arenas.arenas[self.arena];
        ui.colored_label(theme::GOLD, a.name);
        ui.label(a.sub);
        let mut back = nav.back;
        ui.horizontal_wrapped(|ui| {
            confirm |= Self::button(ui, "Start match", false).clicked();
            back |= Self::button(ui, "Back", false).clicked();
        });
        if back {
            return FrameAction::Navigate(Screen::Characters(mode));
        }
        if confirm {
            let selected = if mode == Mode::Arcade && self.selected[0] == self.selected[1] {
                [
                    self.selected[0],
                    (self.selected[0] + 1) % self.roster.fighters.len(),
                ]
            } else {
                self.selected
            };
            return FrameAction::Start(MatchSetup {
                mode,
                arena: a.id.clone(),
                fighters: selected.map(|i| self.roster.fighters[i].id.clone()),
                outfits: std::array::from_fn(|i| {
                    self.outfits
                        .outfits_for(&self.roster.fighters[selected[i]].id)
                        .get(self.outfit[i].wrapping_sub(1))
                        .map(|o| o.id.clone())
                }),
            });
        }
        FrameAction::None
    }
    pub(crate) fn wardrobe(&mut self, ui: &mut egui::Ui, nav: MenuNav) -> FrameAction {
        Self::title(ui, "ARCHIVE  /  EQUIPMENT", "Wardrobe");
        let [mut f, mut o] = self.wardrobe_pick;
        let mut df = Self::vertical(nav);
        let mut d_o = Self::horizontal(nav) + i32::from(nav.confirm);
        ui.horizontal_wrapped(|ui| {
            if ui.button("↑ Previous fighter").clicked() {
                df -= 1;
            }
            if ui.button("↓ Next fighter").clicked() {
                df += 1;
            }
        });
        if df != 0 {
            f = wrap(f, df, self.roster.fighters.len());
            o = 0;
        }
        let row = &self.roster.fighters[f];
        let outfits = self.outfits.outfits_for(&row.id);
        ui.label(&row.name);
        image_card(
            ui,
            vec2(180., 180.),
            self.busts[f].as_ref(),
            row.mon,
            theme::hex_rgb(row.color),
            false,
            &row.name,
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("◀ Outfit").clicked() {
                d_o -= 1;
            }
            if ui.button("Outfit ▶").clicked() {
                d_o += 1;
            }
        });
        o = wrap(o, d_o, outfits.len() + 1);
        ui.heading(outfit_name(outfits, o));
        if let Some(item) = outfits.get(o.wrapping_sub(1)) {
            ui.label(format!("{}  ·  {}", item.status, item.slots.join(", ")));
            ui.label("Portrait shows the fighter, not the outfit mesh.");
        }
        self.wardrobe_pick = [f, o];
        if nav.back || Self::button(ui, "Back", false).clicked() {
            FrameAction::Navigate(Screen::Title)
        } else {
            FrameAction::None
        }
    }
}
fn wrap(value: usize, delta: i32, len: usize) -> usize {
    (value as i32 + delta).rem_euclid(len as i32) as usize
}
fn outfit_name(outfits: &[data::OutfitRow], index: usize) -> &str {
    outfits
        .get(index.wrapping_sub(1))
        .map_or("Stock", |o| &o.name)
}
