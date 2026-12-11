//! The 0.8-second super *activation*, not the super-KO announcement.
use super::*;
use egui::{Align2, Color32, Mesh, Pos2, epaint::Vertex, pos2};

impl Ui {
    pub(super) fn fight_portrait(
        &mut self,
        id: &'static str,
        mood: &'static str,
    ) -> Option<TextureHandle> {
        let index = self.roster.fighters.iter().position(|f| f.id == id)?;
        if mood == "neutral" {
            return self.busts[index].clone();
        }
        self.fight_moods
            .entry((id, mood))
            .or_insert_with(|| {
                Self::texture(
                    &self.ctx,
                    &format!("fight-{id}-{mood}"),
                    data::bust_path(&self.art_root, id, mood),
                    512,
                )
            })
            .clone()
            .or_else(|| self.busts[index].clone())
    }

    pub(super) fn cut_in(&mut self, root: &egui::Ui, bout: &Match) {
        if bout.phase != "fight" || bout.freeze <= 0. || bout.freeze >= 48. {
            return;
        }
        // A previous super may still be in recovery when the other fighter
        // activates. Only the newly begun move owns this freeze. Sim updates
        // P1 then P2; a simultaneous P2 activation replaces P1's DOM cut-in.
        let Some((f, sp)) = bout.f.iter().rev().find_map(|f| {
            let mv = f.move_.as_ref()?;
            (mv.super_move && f.mf <= 1.).then_some((f, mv.def?))
        }) else {
            return;
        };
        let t = 1. - bout.freeze as f32 / 48.;
        let enter = theme::ease_out(t / 0.15);
        let alpha = enter * (1. - theme::ease_out((t - 0.8) / 0.2));
        let tint = |c: Color32| c.gamma_multiply(alpha);
        let screen = root.max_rect();
        if !screen.is_positive() {
            return;
        }
        let w = screen.width();
        let h = screen.height() * 0.25;
        let center = screen.top() + screen.height() * 0.215;
        let xy = |x: f32, y: f32| pos2(screen.left() + x * w, center + (y - 0.5) * h * enter);
        let edge = |x: f32| 0.18 * (1. - x);
        let p = root.painter();
        let clan = self
            .roster
            .get(f.def.id)
            .map_or(theme::RED, |r| theme::hex_rgb(r.color));
        let mix = |v: f32| {
            Color32::from_rgb(
                (clan.r() as f32 * v) as u8,
                (clan.g() as f32 * v) as u8,
                (clan.b() as f32 * v) as u8,
            )
        };
        let mut mesh = Mesh::default();
        for (i, (x, c)) in [
            (0., Color32::TRANSPARENT),
            (0.15, mix(0.75)),
            (0.85, mix(0.55)),
            (1., Color32::TRANSPARENT),
        ]
        .into_iter()
        .enumerate()
        {
            mesh.colored_vertex(xy(x, edge(x)), tint(c));
            mesh.colored_vertex(xy(x, edge(x) + 0.82), tint(c));
            if i > 0 {
                let k = (i * 2) as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k + 1, k);
            }
        }
        p.add(egui::Shape::mesh(mesh));
        if let Some(tex) = self.fight_portrait(f.def.id, "angry") {
            let size = tex.resolution_vec2();
            let iw = 1.5 * h * size.x / size.y / w;
            let left = 0.06 - 0.4 * iw * (1. - theme::ease_out(t));
            let mut mesh = Mesh::with_texture(tex.id());
            for x in [left.max(0.), (left + iw).min(1.)] {
                for y in [edge(x), edge(x) + 0.82] {
                    mesh.vertices.push(Vertex {
                        pos: xy(x, y),
                        uv: pos2((x - left) / iw, (y + 0.06) / 1.5),
                        color: tint(Color32::WHITE),
                    });
                }
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 3, 2);
            p.add(egui::Shape::mesh(mesh));
        }
        // Lines are clipped by the very same two oblique edges as the bust.
        let scale = (w / 1280.).min(screen.height() / 720.);
        let step = 44. * scale;
        let mut x = (-200. * scale * (1. - t)).rem_euclid(step) - step - h * 0.18;
        let skew = -h * 0.176 / w;
        while x < w + h * 0.18 {
            let solve = |offset: f32, low: f32| {
                let q = (x + offset) / w;
                let y = (0.18 * (1. - q) + low) / (1. + 0.18 * skew);
                xy(q + y * skew, y)
            };
            p.add(egui::Shape::convex_polygon(
                vec![
                    solve(0., 0.),
                    solve(4. * scale, 0.),
                    solve(4. * scale, 0.82),
                    solve(0., 0.82),
                ],
                Color32::from_white_alpha((18. * alpha) as u8),
                egui::Stroke::NONE,
            ));
            x += step;
        }
        // Shippori has wider metrics than the browser fallback serif.
        let font = theme::brush(54. * scale);
        let width = p
            .layout_no_wrap(sp.name.into(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let font = theme::brush(font.size * (0.7 * w / width).min(1.));
        let clip = Rect::from_min_max(xy(0., 0.14), xy(1., 0.83));
        theme::shadow_text(
            &p.with_clip_rect(clip.intersect(screen)),
            Pos2::new(screen.right() - w * 0.08, center),
            Align2::RIGHT_CENTER,
            sp.name,
            &font,
            tint(Color32::WHITE),
        );
    }
}
