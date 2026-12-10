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
        heading(ui, "Wardrobe");
        if nav.back || ui.button("Back to title").clicked() {
            self.apply_ui_action(FrameAction::Navigate(Screen::Title));
            return;
        }
        ui.label("Equip looks for Versus and Training. Up / down: fighter · Left / right: outfit");
        let ids: Vec<_> = travelers().map(|c| c.fighter).collect();
        let names: Vec<_> = ids
            .iter()
            .map(|id| rokugan_sim::data::fighter_def(id).name)
            .collect();
        let w = &mut self.menus.wardrobe;
        ui.horizontal_top(|ui| {
            egui::ScrollArea::vertical()
                .id_salt("wardrobe-roster")
                .max_height(390.0)
                .show(ui, |ui| {
                    let roster_nav = MenuNav {
                        left: false,
                        right: false,
                        confirm: false,
                        ..nav
                    };
                    if let Some(i) = buttons(ui, roster_nav, &mut self.menus.cursor, &names) {
                        self.menus.cursor = i;
                    }
                });
            ui.vertical(|ui| {
                let id = ids[self.menus.cursor];
                if ui
                    .button(format!("Player {} · Switch slot (Start)", w.side + 1))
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
                    .horizontal(|ui| (ui.button("Previous").clicked(), ui.button("Next").clicked()))
                    .inner;
                let step = i32::from(right || nav.right) - i32::from(left || nav.left);
                w.candidate =
                    (w.candidate as i32 + step).rem_euclid(rows.len() as i32 + 1) as usize;
                let candidate = w.candidate.checked_sub(1).and_then(|i| rows.get(i));
                let key = candidate.map(|r| r.id.as_str());
                ui.heading(candidate.map_or("Stock", |row| row.name.as_str()));
                if w.preview
                    .as_ref()
                    .is_none_or(|p| p.fighter != id || p.outfit.as_deref() != key)
                {
                    w.preview = Some(Preview::load(ui, &self.root, id, candidate));
                }
                let preview = w.preview.as_ref().unwrap();
                if let Some(tex) = &preview.texture {
                    ui.add(egui::Image::from_texture(tex).max_size(egui::vec2(188.0, 188.0)));
                    if !preview.available {
                        ui.label("Outfit unavailable · showing Stock");
                    }
                } else {
                    ui.label("Fighter preview unavailable");
                }
                let already = key == active.map(String::as_str);
                let can_equip = !already && (key.is_none() || preview.available);
                let button = ui.add_enabled(
                    can_equip,
                    egui::Button::new(if already { "Equipped" } else { "Equip" }),
                );
                if can_equip && (button.clicked() || nav.confirm) {
                    if let Some(key) = key {
                        w.equipped[w.side].insert(id.into(), key.into());
                    } else {
                        w.equipped[w.side].remove(id);
                    }
                }
            });
        });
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
