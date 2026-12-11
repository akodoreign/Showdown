//! The browser's roster bosses use ordinary lacquer vitals. Story preserves
//! its own stable name, shared HP pool, mask identity and transform warnings.
use super::*;
use egui::{Align2, Color32, Mesh, Painter, Stroke, pos2, vec2};

#[derive(Default)]
pub(super) struct DamageTrail {
    last: Option<(u64, u64)>,
    hp: [f32; 2],
    until: [u64; 2],
}
impl DamageTrail {
    fn sample(&mut self, m: &Match) -> [f32; 2] {
        let tick = (m.time * 60.).round() as u64;
        let round = m.round as u64;
        let now =
            m.f.each_ref()
                .map(|f| (f.hp / f.max_hp.max(1.)).clamp(0., 1.) as f32);
        let last = match self.last {
            Some((r, t)) if r == round && t <= tick => t,
            _ => {
                self.hp = now;
                self.until = [tick; 2];
                tick
            }
        };
        for (i, hp) in now.into_iter().enumerate() {
            if hp < self.hp[i] && m.f[i].flash > 0. {
                self.until[i] = tick + 29;
            }
            let drain = tick.saturating_sub(last.max(self.until[i]));
            self.hp[i] = hp.max(self.hp[i] - drain as f32 * 0.006);
        }
        self.last = Some((round, tick));
        self.hp
    }
}

const LACQUER: Color32 = Color32::from_rgb(18, 12, 6);
const PIPING: Color32 = Color32::from_rgb(200, 154, 72);
fn life_strip(p: &Painter, r: Rect, slant: f32, stops: &[(f32, Color32)]) {
    if !r.is_positive() {
        return;
    }
    let mut mesh = Mesh::default();
    for (i, &(y, c)) in stops.iter().enumerate() {
        let dy = r.height() * y;
        let dx = (y - 0.5) * slant * r.height();
        for x in [r.left(), r.right()] {
            mesh.colored_vertex(pos2(x + dx, r.top() + dy), c);
        }
        if i > 0 {
            let k = (2 * i) as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

impl Ui {
    pub(super) fn boss_vitals(&mut self, root: &egui::Ui, m: &Match, phase: &str) {
        let p = root.painter();
        let screen = root.max_rect();
        let s = (screen.width() / 680.)
            .min(screen.height() / 400.)
            .clamp(0.01, 1.);
        let w = screen.width();
        let h = screen.height();
        let point = |x, y| screen.min + vec2(x, y);
        let trail = self.boss_trail.sample(m);
        let gold = Color32::from_rgb(246, 226, 168);
        for (i, f) in m.f.iter().enumerate() {
            let rhs = i == 1;
            let x = |from_left: f32| if rhs { w - from_left } else { from_left };
            let anchor = if rhs {
                Align2::RIGHT_TOP
            } else {
                Align2::LEFT_TOP
            };
            let rect = |left: f32, right: f32, top: f32, height: f32| {
                Rect::from_two_pos(point(x(left), top), point(x(right), top + height))
            };
            let edge = w * 0.02;
            let portrait = rect(edge, edge + 74. * s, 10. * s, 92. * s);
            let clan = self
                .roster
                .get(f.def.id)
                .map_or(theme::RED, |r| theme::hex_rgb(r.color));
            p.rect_filled(portrait.expand(2. * s), 0., clan);
            p.rect_filled(portrait, 0., LACQUER);
            let hp = (f.hp / f.max_hp.max(1.)).clamp(0., 1.) as f32;
            let mood = if hp < 0.30 {
                "hurt"
            } else if f.raging() {
                "angry"
            } else {
                "neutral"
            };
            if let Some(t) = self.fight_portrait(f.def.id, mood) {
                let inner = portrait.shrink(3. * s);
                let size = t.resolution_vec2();
                let ratio = size.x / size.y * inner.height() / inner.width();
                let half = (0.5 / ratio).min(0.5);
                let dir = if rhs { -1. } else { 1. };
                p.image(
                    t.id(),
                    inner,
                    Rect {
                        min: pos2(0.5 - half * dir, 0.),
                        max: pos2(0.5 + half * dir, ratio.min(1.)),
                    },
                    Color32::WHITE,
                );
            } else {
                // No authored true-form bust: a blank, cracked lacquer mask;
                // do not show the retired donor or invent a roster entry.
                // Code-level polish only (no new art): a dark rim ring seats
                // the disc in the portrait slot like painted bone instead of a
                // flat sticker, a top-lit mid-tone breaks up the two-tone
                // block, and the crack becomes a wide-under/dark-core tapered
                // pass with a hairline branch so it reads at sheet scale.
                let center = portrait.center();
                let r = 25. * s;
                p.circle_filled(center, r + 1.8 * s, Color32::from_rgb(58, 14, 10));
                p.circle_filled(center, r, Color32::from_rgb(215, 196, 174));
                p.circle_filled(
                    center + vec2(0., -r * 0.22),
                    r * 0.68,
                    Color32::from_rgba_unmultiplied(244, 231, 210, 70),
                );
                let crack = [[-2., -23.], [4., -8.], [-1., 1.], [7., 13.], [4., 23.]]
                    .map(|[x, y]| center + vec2(x, y) * s)
                    .to_vec();
                p.add(egui::Shape::line(
                    crack.clone(),
                    Stroke::new(3.6 * s, Color32::from_rgb(74, 16, 12)),
                ));
                p.add(egui::Shape::line(
                    crack,
                    Stroke::new(1.5 * s, Color32::from_rgb(196, 30, 26)),
                ));
                p.add(egui::Shape::line(
                    [[4., -8.], [10.5, -3.5], [13.5, 3.]]
                        .map(|[x, y]| center + vec2(x, y) * s)
                        .to_vec(),
                    Stroke::new(1.1 * s, Color32::from_rgb(122, 24, 18)),
                ));
            }
            let life = rect(edge + 84. * s, w * 0.43, 24. * s, 26. * s);
            let slant = if rhs { 0.325 } else { -0.325 };
            let solid = |r, c| life_strip(p, r, slant, &[(0., c), (1., c)]);
            solid(life.expand(2. * s), PIPING);
            solid(life, LACQUER);
            let inner = life.shrink(3. * s);
            solid(inner, Color32::from_rgb(26, 10, 10));
            let portion = |v: f32| {
                if rhs {
                    inner.with_max_x(inner.left() + inner.width() * v)
                } else {
                    inner.with_min_x(inner.right() - inner.width() * v)
                }
            };
            solid(portion(trail[i]), Color32::from_rgb(200, 32, 32));
            let (top, mid, bottom) = if hp < 0.25 {
                (0xffb0a0, 0xfc7956, 0xe84020)
            } else {
                (0xfff4a0, 0xe8b020, 0xb07010)
            };
            let rgb = |n: u32| {
                let [_, r, g, b] = n.to_be_bytes();
                Color32::from_rgb(r, g, b)
            };
            life_strip(
                p,
                portion(hp),
                slant,
                &[
                    (0., rgb(top)),
                    (0.10, rgb(top)),
                    (0.11, Color32::WHITE),
                    (0.32, rgb(top)),
                    (0.60, rgb(mid)),
                    (1., rgb(bottom)),
                ],
            );
            let label = |y: f32, text: &str, font: &egui::FontId, ink| {
                let at = point(x(edge + 88. * s), y * s);
                for (dx, dy) in [(-1.5, -1.), (1.5, -1.), (-1.5, 2.), (1.5, 2.)] {
                    p.text(at + vec2(dx, dy) * s, anchor, text, font.clone(), LACQUER);
                }
                p.text(at, anchor, text, font.clone(), ink);
            };
            label(
                52.,
                if rhs { "Iuchiban" } else { f.def.name },
                &theme::brush(21. * s),
                gold,
            );
            if rhs {
                label(80., phase, &theme::sans_bold(15. * s), gold);
            } else if m.phase == "intro" {
                label(80., "The Tomb of Iuchiban", &theme::sans(15. * s), gold);
            }
            for n in 0..(m.opts.rounds as usize).min(9) {
                let at = point(x(w * 0.43 - (6. + n as f32 * 13.) * s), 65. * s);
                p.circle(
                    at,
                    4.6 * s,
                    if (n as f64) < f.wins {
                        PIPING
                    } else {
                        Color32::TRANSPARENT
                    },
                    Stroke::new(s, Color32::from_rgb(105, 101, 87)),
                );
            }
            let rage = rect(0.03 * w, 0.33 * w, h - 42. * s, 16. * s);
            let hot = f.raging();
            let rail = if hot { rgb(0xff6040) } else { rgb(0x8a6038) };
            p.rect_filled(rage.expand(2. * s), 0., rail);
            p.rect_filled(rage, 0., LACQUER);
            let track = rage.shrink(3. * s);
            p.rect_filled(track, 0., rgb(0x1a1010));
            let value = (if hot { f.rage_t / 600. } else { f.rage / 100. }).clamp(0., 1.) as f32;
            let fill = if rhs {
                track.with_min_x(track.right() - track.width() * value)
            } else {
                track.with_max_x(track.left() + track.width() * value)
            };
            if fill.is_positive() {
                theme::gradient(p, fill, &[(0., rgb(0x801010)), (1., rgb(0xff4020))], false);
            }
            theme::shadow_text(
                p,
                point(x(0.03 * w), rage.top() - 25. * s),
                anchor,
                "怒",
                &theme::brush(20. * s),
                rail,
            );
        }
        let center = point(w * 0.5, 37. * s);
        let poly = [
            [-35., -35.],
            [35., -35.],
            [46., -14.],
            [46., 14.],
            [35., 35.],
            [-35., 35.],
            [-46., 14.],
            [-46., -14.],
        ]
        .map(|[x, y]| center + vec2(x, y) * s);
        p.add(egui::Shape::convex_polygon(
            poly.to_vec(),
            Color32::from_rgb(35, 16, 10),
            Stroke::new(2. * s, LACQUER),
        ));
        let untimed = m.opts.timer <= 0.;
        let clock = if untimed {
            "∞".into()
        } else {
            format!("{}", m.clock.ceil().max(0.) as u32)
        };
        theme::shadow_text(
            p,
            center,
            Align2::CENTER_CENTER,
            &clock,
            &if untimed {
                theme::sans(46. * s)
            } else {
                theme::brush(50. * s)
            },
            if !untimed && m.clock <= 10. {
                theme::P1_HL
            } else {
                gold
            },
        );
    }
}
