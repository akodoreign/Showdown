//! Native roster wardrobe: browse without equipping, then confirm per side and fighter.
use std::{collections::HashMap, path::Path};

use glam::{Mat3, Vec2, Vec3};
use rokugan_render::assets::FighterAsset;
use rokugan_ui::data::OutfitRow;

use super::*;
use crate::runtime::wardrobe;

#[derive(Default)]
pub(super) struct WardrobeMenu {
    equipped: [HashMap<String, String>; 2],
    side: usize,
    subject: Option<(&'static str, usize)>,
    candidate: usize,
    preview: Option<Preview>,
}

impl WardrobeMenu {
    pub(super) fn enter(&mut self) {
        self.subject = None;
    }

    pub(super) fn picks(&self, fighters: &[String; 2]) -> [Option<String>; 2] {
        std::array::from_fn(|side| self.equipped[side].get(&fighters[side]).cloned())
    }
}

struct Preview {
    fighter: &'static str,
    outfit: Option<String>,
    texture: Option<egui::TextureHandle>,
    available: bool,
}

impl Preview {
    fn load(ui: &egui::Ui, root: &Path, fighter: &'static str, row: Option<&OutfitRow>) -> Self {
        let outfit = row.map(|r| r.id.clone());
        let asset = wardrobe::load(root, fighter, row).ok();
        let available = asset
            .as_ref()
            .is_some_and(|a| a.outfit_id() == outfit.as_deref());
        let texture = asset.map(|a| {
            ui.ctx()
                .load_texture("wardrobe/look", thumbnail(&a), egui::TextureOptions::LINEAR)
        });
        Self {
            fighter,
            outfit,
            texture,
            available,
        }
    }
}

impl GameApp {
    pub(super) fn wardrobe(&mut self, ui: &mut egui::Ui, nav: MenuNav) {
        use rokugan_ui::{
            egui::{Align2, Color32, Rect, RichText, pos2, vec2},
            theme,
        };
        let (mut roster, mut look, scale) = wardrobe_layout(self, ui);
        let screen = ui.max_rect();
        let back = Rect::from_center_size(
            screen.center() + vec2(0., 254. * scale),
            vec2(154., 30.) * scale,
        );
        let b = menu_theme::control(
            ui,
            back,
            ui.scope_id().with("wardrobe-back"),
            "Back to title",
            false,
        );
        theme::lacquer(
            ui.painter(),
            back,
            theme::CONTROL_FILL,
            if b.hovered() {
                theme::GOLD
            } else {
                theme::CONTROL_RIM
            },
        );
        ui.painter().text(
            back.center(),
            Align2::CENTER_CENTER,
            "Back to title",
            theme::sans(14. * scale),
            theme::INK,
        );
        if nav.back || menu_theme::activated(&b, nav) {
            self.apply_ui_action(FrameAction::Navigate(Screen::Title));
            return;
        }
        let ids: Vec<_> = travelers().map(|c| c.fighter).collect();
        let names: Vec<_> = ids
            .iter()
            .map(|id| rokugan_sim::data::fighter_def(id).name)
            .collect();
        wardrobe_roster(self, &mut roster, &ids, &names, nav, scale);
        let id = ids[self.menus.cursor];
        let w = &mut self.menus.wardrobe;
        let ui = &mut look;
        ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(rokugan_sim::data::fighter_def(id).name)
                    .font(theme::brush(22. * scale))
                    .color(theme::INK),
            );
        });
        if theme::lacquer_button(
            ui,
            &format!("Player {} · Switch slot (Start)", w.side + 1),
            false,
        )
        .clicked()
            || nav.pause
        {
            w.side ^= 1;
        }
        let catalog = self.ui.outfits();
        let rows = if catalog.version == 1 {
            catalog.outfits_for(id)
        } else {
            &[]
        };
        let active = w.equipped[w.side].get(id);
        if w.subject != Some((id, w.side)) {
            w.subject = Some((id, w.side));
            w.candidate = active
                .and_then(|value| rows.iter().position(|r| r.id == *value))
                .map_or(0, |i| i + 1);
        }
        let (left, right) = ui
            .horizontal(|ui| {
                ui.label(
                    RichText::new("Outfit")
                        .font(theme::sans(13. * scale))
                        .color(theme::DIM),
                );
                (
                    theme::lacquer_button(ui, "‹  Previous", false).clicked(),
                    theme::lacquer_button(ui, "Next  ›", false).clicked(),
                )
            })
            .inner;
        let step = i32::from(right || nav.right) - i32::from(left || nav.left);
        w.candidate = (w.candidate as i32 + step).rem_euclid(rows.len() as i32 + 1) as usize;
        let candidate = w.candidate.checked_sub(1).and_then(|i| rows.get(i));
        let key = candidate.map(|r| r.id.as_str());
        let (field, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), 27. * scale),
            egui::Sense::hover(),
        );
        theme::lacquer(ui.painter(), field, theme::FIELD_FILL, theme::GOLD);
        ui.painter().text(
            field.left_center() + vec2(8. * scale, 0.),
            Align2::LEFT_CENTER,
            candidate.map_or("Stock", |row| row.name.as_str()),
            theme::sans(14. * scale),
            theme::GOLD,
        );
        if w.preview
            .as_ref()
            .is_none_or(|p| p.fighter != id || p.outfit.as_deref() != key)
        {
            w.preview = Some(Preview::load(ui, &self.root, id, candidate));
        }
        let preview = w.preview.as_ref().unwrap();
        if let Some(tex) = &preview.texture {
            let (mount, _) = ui.allocate_exact_size(
                vec2(ui.available_width(), 200. * scale),
                egui::Sense::hover(),
            );
            let color = self
                .ui
                .roster()
                .get(id)
                .map_or(theme::DIM, |f| theme::hex_rgb(f.color));
            theme::gradient(
                ui.painter(),
                mount,
                &[
                    (
                        0.,
                        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 96),
                    ),
                    (1., theme::FIELD_FILL),
                ],
                true,
            );
            ui.painter().image(
                tex.id(),
                Rect::from_center_size(mount.center(), vec2(200., 200.) * scale),
                Rect::from_min_max(egui::Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
            if !preview.available {
                ui.label("Outfit unavailable · showing Stock");
            }
        } else {
            ui.label("Fighter preview unavailable");
        }
        let already = key == active.map(String::as_str);
        let can_equip = !already && (key.is_none() || preview.available);
        let button = if already {
            ui.label(
                RichText::new("✓ Equipped")
                    .font(theme::sans_bold(14. * scale))
                    .color(theme::GOLD),
            );
            false
        } else {
            ui.add_enabled_ui(can_equip, |ui| theme::lacquer_button(ui, "Equip", true))
                .inner
                .clicked()
        };
        if can_equip && (button || nav.confirm) {
            if let Some(key) = key {
                w.equipped[w.side].insert(id.into(), key.into());
            } else {
                w.equipped[w.side].remove(id);
            }
        }
    }
}

// Native-only page. Borrow the browser select's dark stage, clan tiles,
// lacquer/gold outfit field and equipped mark without changing equip logic.
fn wardrobe_layout(app: &mut GameApp, root: &mut egui::Ui) -> (egui::Ui, egui::Ui, f32) {
    use super::menu_theme::Plate;
    use rokugan_ui::{
        egui::{Align2, Rect, pos2, vec2},
        theme,
    };
    let screen = root.max_rect();
    let p = root.painter();
    app.menus
        .painted
        .plate(p, &app.root, screen, Plate::Characters);
    let scale = (screen.width() / 960.).min(screen.height() / 565.).min(1.);
    let center = screen.center();
    let at = |x, y| center + vec2(x, y) * scale;
    let heading = at(0., -253.);
    theme::shadow_text(
        p,
        heading,
        Align2::CENTER_CENTER,
        "Wardrobe",
        &theme::brush(29. * scale),
        theme::INK,
    );
    let roster = Rect::from_min_max(at(-436., -212.), at(56., 187.));
    let preview = Rect::from_min_max(at(79., -212.), at(436., 187.));
    for rect in [roster, preview] {
        theme::lacquer(p, rect, theme::PANEL, theme::PANEL_RIM);
    }
    p.text(
        pos2(center.x, at(0., 218.).y),
        Align2::CENTER_CENTER,
        "↑ ↓ Fighter   ·   ← → Outfit   ·   Start: switch player   ·   Confirm: equip",
        theme::sans(13. * scale),
        theme::DIM,
    );
    let mut area = |rect: Rect, id| {
        root.new_child(
            egui::UiBuilder::new()
                .id_salt(id)
                .max_rect(rect.shrink(12. * scale)),
        )
    };
    (
        area(roster, "wardrobe-roster"),
        area(preview, "wardrobe-look"),
        scale,
    )
}

fn wardrobe_roster(
    app: &mut GameApp,
    ui: &mut egui::Ui,
    ids: &[&str],
    names: &[&str],
    nav: MenuNav,
    scale: f32,
) {
    use super::menu_theme::{
        Art, CELL_RIM, TILE_LABEL, activated, control, portrait, tile_lacquer,
    };
    use rokugan_ui::{
        egui::{Align2, Color32, Rect, Stroke, StrokeKind, vec2},
        theme,
    };
    let origin = ui.max_rect().min;
    ui.painter().text(
        origin + vec2(0., 4.) * scale,
        Align2::LEFT_TOP,
        "Choose a fighter",
        theme::brush(21. * scale),
        theme::INK,
    );
    let cols = 4;
    let gap = 6.;
    let width = (ui.max_rect().width() / scale - gap * (cols as f32 - 1.)) / cols as f32;
    let step = i32::from(nav.down) - i32::from(nav.up);
    let cursor = &mut app.menus.cursor;
    *cursor = (*cursor as i32 + step).rem_euclid(ids.len() as i32) as usize;
    let mut clicked = None;
    let side = if app.menus.wardrobe.side == 0 {
        theme::P1_HL
    } else {
        theme::P2_HL
    };
    for (i, (&fighter, &name)) in ids.iter().zip(names).enumerate() {
        let min = origin
            + vec2(
                (i % cols) as f32 * (width + gap),
                40. + (i / cols) as f32 * 112.,
            ) * scale;
        let tile = Rect::from_min_size(min, vec2(width, 104.) * scale);
        let b = control(ui, tile, ui.scope_id().with(fighter), name, *cursor == i);
        if activated(&b, nav) {
            clicked = Some(i);
        }
        let color = app
            .ui
            .roster()
            .get(fighter)
            .map_or(theme::DIM, |f| theme::hex_rgb(f.color));
        let p = ui.painter();
        tile_lacquer(p, tile, color);
        if let Some(tex) = app.menus.painted.get(p, &app.root, Art::Bust(fighter)) {
            portrait(
                &p.with_clip_rect(tile.shrink(2.)),
                tex,
                tile.shrink(2.),
                false,
                Color32::WHITE,
            );
        }
        let caption = tile.with_min_y(tile.bottom() - 21. * scale);
        p.rect_filled(caption, 0., TILE_LABEL);
        p.text(
            caption.center(),
            Align2::CENTER_CENTER,
            name,
            theme::sans(12. * scale),
            theme::INK,
        );
        p.rect_stroke(
            tile,
            0.,
            Stroke::new(
                2.,
                if *cursor == i {
                    side
                } else if b.hovered() {
                    theme::GOLD
                } else {
                    CELL_RIM
                },
            ),
            StrokeKind::Inside,
        );
    }
    if let Some(i) = clicked {
        *cursor = i;
    }
}

const SIZE: usize = 192;

// A bind-pose color preview of the same material batches uploaded in bouts.
// Keep the stock bounds as the framing anchor so browsing does not move the body.
fn thumbnail(asset: &FighterAsset) -> egui::ColorImage {
    let view = Mat3::from_rotation_y(-0.28);
    let bounds = asset.rig.bounds();
    let center = view * ((bounds.min + bounds.max) * 0.5);
    let scale = SIZE as f32 * 0.86 / (bounds.max - bounds.min).max_element();
    let mut depth = vec![f32::NEG_INFINITY; SIZE * SIZE];
    let mut rgba = vec![0; SIZE * SIZE * 4];
    let screen = |p| {
        let q = view * Vec3::from_array(p) - center;
        Vec3::new(
            q.x * scale + SIZE as f32 * 0.5,
            -q.y * scale + SIZE as f32 * 0.5,
            q.z,
        )
    };
    let light = Vec3::new(-0.35, 0.65, 0.68).normalize();
    for part in asset.surfaces() {
        let points: Vec<_> = part.vertices.iter().map(|v| screen(v.position)).collect();
        let tex = part.base_color;
        for tri in part.indices.chunks_exact(3) {
            let ids = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let [a, b, c] = ids.map(|i| points[i]);
            let edge =
                |p: Vec3, q: Vec3, r: Vec3| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
            let area = edge(a, b, c);
            if area.abs() < 0.0001 || (!part.garment && area > 0.0) {
                continue;
            }
            let min = a.min(b).min(c).floor().max(Vec3::ZERO);
            let max = a.max(b).max(c).ceil().min(Vec3::splat(SIZE as f32 - 1.0));
            let [ua, ub, uc] = ids.map(|i| Vec2::from_array(part.vertices[i].uv));
            let [na, nb, nc] = ids.map(|i| view * Vec3::from_array(part.vertices[i].normal));
            for y in min.y as usize..=max.y as usize {
                for x in min.x as usize..=max.x as usize {
                    let p = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.0);
                    let u = edge(b, c, p) / area;
                    let v = edge(c, a, p) / area;
                    let w = 1.0 - u - v;
                    if u.min(v).min(w) < 0.0 {
                        continue;
                    }
                    let z = u * a.z + v * b.z + w * c.z;
                    let i = y * SIZE + x;
                    if z <= depth[i] {
                        continue;
                    }
                    let uv = u * ua + v * ub + w * uc;
                    let tx = ((uv.x.rem_euclid(1.0) * tex.width as f32) as u32).min(tex.width - 1);
                    let ty =
                        ((uv.y.rem_euclid(1.0) * tex.height as f32) as u32).min(tex.height - 1);
                    let off = ((ty * tex.width + tx) * 4) as usize;
                    if part.garment && tex.rgba[off + 3] < 128 {
                        continue;
                    }
                    let n = (u * na + v * nb + w * nc).normalize_or_zero();
                    let front = if area < 0.0 { n } else { -n };
                    let shade = 0.6 + 0.4 * front.dot(light).max(0.0);
                    depth[i] = z;
                    for j in 0..3 {
                        rgba[4 * i + j] = (f32::from(tex.rgba[off + j]) * shade).round() as u8;
                    }
                    rgba[4 * i + 3] = 255;
                }
            }
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wardrobe_thumbnail_contains_actual_garment_pixels() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let catalog = rokugan_ui::data::OutfitCatalog::load(&root).unwrap();
        let stock = thumbnail(&wardrobe::load(&root, "gendo", None).unwrap());
        let row = wardrobe::find(&catalog, "gendo", "01-pine-black-haori").unwrap();
        let dressed = thumbnail(&wardrobe::load(&root, "gendo", Some(row)).unwrap());
        assert!(stock.pixels().iter().filter(|p| p.a() == 255).count() > 500);
        assert!(
            dressed
                .pixels()
                .iter()
                .zip(stock.pixels())
                .filter(|(a, b)| a != b)
                .count()
                > 500
        );
    }
}
