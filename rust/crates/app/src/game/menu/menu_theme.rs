//! Stock menu compositor for the app-owned title and selectors. CSS pixels
//! are egui points at the 1280x720 reference; smaller viewports fit the design
//! canvas while painted backplates still cover the actual viewport.
use std::{collections::HashMap, path::Path};

use rokugan_ui::{
    data,
    egui::{
        self, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Stroke, StrokeKind,
        TextureHandle, Vec2, pos2, vec2,
    },
    theme::{self, INK, RED},
};

const REFERENCE: Vec2 = vec2(1280., 720.);
const GROUND: Color32 = Color32::from_rgb(8, 6, 10);
const BACKPLATE: &str = "plains_of_thunder";
const TITLE_CENTER_Y: f32 = 0.60;
const TITLE_VIGNETTE: (f32, f32, f32) = (0.30, 0.90, 0.65);
const SCRIM_RGB: [u8; 3] = [6, 4, 8];
const SELECT_SCRIM: f32 = 0.72;
const STAGE_SCRIM: f32 = 0.70;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum Plate {
    Title,
    Characters,
    Stages,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum Art<'a> {
    Plate(Plate),
    Bust(&'a str),
    TitleBust(&'a str),
    VersusBust(&'a str),
    VersusPlate(&'a str),
    Stage(&'a str),
}

#[derive(Default)]
pub(super) struct MenuArt {
    textures: HashMap<String, Option<TextureHandle>>,
}

impl MenuArt {
    pub(super) fn get(&mut self, p: &Painter, root: &Path, key: Art<'_>) -> Option<&TextureHandle> {
        let label = match key {
            Art::Plate(Plate::Title) => "menu/plate/title".into(),
            Art::Plate(Plate::Characters) => "menu/plate/characters".into(),
            Art::Plate(Plate::Stages) => "menu/plate/stages".into(),
            Art::Bust(id) => format!("menu/bust/{id}"),
            Art::TitleBust(id) => format!("menu/title-bust/{id}"),
            Art::Stage(id) => format!("menu/stage/{id}"),
            Art::VersusBust(id) => format!("menu/versus/bust/{id}"),
            Art::VersusPlate(id) => format!("menu/versus/plate/{id}"),
        };
        self.textures
            .entry(label.clone())
            .or_insert_with(|| {
                let (path, limit) = match key {
                    Art::Plate(_) => (data::stage_thumb_path(root, BACKPLATE), 1600),
                    Art::Bust(id) | Art::TitleBust(id) => {
                        (data::bust_path(root, id, "neutral"), 420)
                    }
                    Art::Stage(id) => (data::stage_thumb_path(root, id), 512),
                    Art::VersusPlate(id) => (data::stage_thumb_path(root, id), 1600),
                    Art::VersusBust(id) => (
                        data::bust_path(root, id, "determined")
                            .or_else(|| data::bust_path(root, id, "neutral")),
                        640,
                    ),
                };
                let src = image::open(path?).ok()?;
                let mut pixels = src.thumbnail(limit, limit).into_rgba8();
                match key {
                    Art::Plate(plate) => shade_plate(&mut pixels, plate),
                    Art::TitleBust(_) => {
                        let height = pixels.height() as f32;
                        for (_, y, pixel) in pixels.enumerate_pixels_mut() {
                            let fade = ((1. - y as f32 / height) / 0.25).clamp(0., 1.);
                            pixel.0[3] = (pixel.0[3] as f32 * fade) as u8;
                        }
                    }
                    _ => {}
                }
                Some(p.ctx().load_texture(
                    label,
                    egui::ColorImage::from_rgba_unmultiplied(
                        [pixels.width() as usize, pixels.height() as usize],
                        &pixels,
                    ),
                    egui::TextureOptions::LINEAR,
                ))
            })
            .as_ref()
    }

    pub(super) fn plate(&mut self, p: &Painter, root: &Path, area: Rect, plate: Plate) {
        p.rect_filled(area, 0, GROUND);
        if let Some(tex) = self.get(p, root, Art::Plate(plate)) {
            cover(p, tex, area);
        }
    }
}

/// Bake the CSS sRGB scrims into the still so their visual strength doesn't
/// depend on whether the compositor negotiated a linear or sRGB surface.
fn shade_plate(pixels: &mut image::RgbaImage, plate: Plate) {
    let (w, h) = (pixels.width() as f32, pixels.height() as f32);
    for (x, y, pixel) in pixels.enumerate_pixels_mut() {
        let (rgb, alpha) = match plate {
            Plate::Title => {
                let (inner, outer, peak) = TITLE_VIGNETTE;
                let x = (x as f32 / w - 0.50) / (0.50 * std::f32::consts::SQRT_2);
                let y =
                    (y as f32 / h - TITLE_CENTER_Y) / (TITLE_CENTER_Y * std::f32::consts::SQRT_2);
                (
                    [0; 3],
                    ((x.hypot(y) - inner) / (outer - inner)).clamp(0., 1.) * peak,
                )
            }
            Plate::Characters => (SCRIM_RGB, SELECT_SCRIM),
            Plate::Stages => {
                // Keep the lightning and paved foreground visible, but leave the
                // stage card and footer text over stable darker edges.
                let edge = ((x as f32 / w - 0.5).abs() * 2.).powi(2);
                let floor = (1. - (y as f32 / h - 0.66).abs() / 0.28).max(0.);
                (SCRIM_RGB, STAGE_SCRIM + 0.045 * edge - 0.06 * floor)
            }
        };
        for (c, ink) in pixel.0[..3].iter_mut().zip(rgb) {
            *c = ((*c as f32) * (1. - alpha) + ink as f32 * alpha).round() as u8;
        }
    }
}

pub(super) fn cover(p: &Painter, tex: &TextureHandle, rect: Rect) {
    let s = tex.resolution_vec2();
    let scale = (rect.width() / s.x).max(rect.height() / s.y);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), rect.size() / (s * scale));
    p.image(tex.id(), rect, uv, Color32::WHITE);
}

pub(super) fn portrait(
    p: &Painter,
    tex: &TextureHandle,
    bounds: Rect,
    mirror: bool,
    tint: Color32,
) {
    let s = tex.resolution_vec2();
    let size = s * (bounds.width() / s.x).min(bounds.height() / s.y);
    let rect = Rect::from_min_size(pos2(bounds.center().x - size.x / 2., bounds.top()), size);
    let uv = if mirror {
        Rect {
            min: pos2(1., 0.),
            max: pos2(0., 1.),
        }
    } else {
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))
    };
    p.image(tex.id(), rect, uv, tint);
}

pub(super) struct Canvas {
    origin: Pos2,
    pub scale: f32,
}

impl Canvas {
    pub(super) fn new(area: Rect) -> Self {
        let scale = (area.width() / REFERENCE.x)
            .min(area.height() / REFERENCE.y)
            .clamp(0.001, 1.);
        Self {
            origin: area.center() - REFERENCE * scale * 0.5,
            scale,
        }
    }

    pub(super) fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(
            self.origin + vec2(x, y) * self.scale,
            vec2(w, h) * self.scale,
        )
    }

    pub(super) fn label(
        &self,
        p: &Painter,
        at: Pos2,
        align: Align2,
        text: &str,
        font: Face,
        color: Color32,
    ) -> Rect {
        let mut job =
            egui::text::LayoutJob::simple_singleline(text.into(), font.id(self.scale), color);
        job.sections[0].format.extra_letter_spacing = font.size * font.tracking * self.scale;
        let galley = p.layout_job(job);
        let rect = align.anchor_size(at, galley.size());
        p.galley(rect.min, galley, color);
        rect
    }

    pub(super) fn heading(&self, p: &Painter, text: &str) {
        let at = self.rect(640., 36., 0., 0.).min;
        self.shadow(
            p,
            at,
            Align2::CENTER_CENTER,
            text,
            Face::brush(24.).track(0.08),
            INK,
            Color32::BLACK,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn shadow(
        &self,
        p: &Painter,
        at: Pos2,
        align: Align2,
        text: &str,
        font: Face,
        ink: Color32,
        shadow: Color32,
    ) -> Rect {
        for [x, y] in [[-1., 1.], [1., 1.], [0., 2.]] {
            self.label(p, at + vec2(x, y) * self.scale, align, text, font, shadow);
        }
        self.label(p, at, align, text, font, ink)
    }

    pub(super) fn hint(&self, p: &Painter, at: Pos2, text: &str, color: Color32) {
        self.label(p, at, Align2::CENTER_CENTER, text, Face::body(13.), color);
    }

    pub(super) fn rim(&self, p: &Painter, rect: Rect, width: f32, color: Color32) {
        p.rect_stroke(
            rect,
            0,
            Stroke::new(width * self.scale, color),
            StrokeKind::Inside,
        );
    }

    pub(super) fn glow(&self, p: &Painter, rect: Rect, color: Color32) {
        const GLOW_RADIUS: u8 = 14;
        for i in (1..=GLOW_RADIUS).rev() {
            let falloff = 1. - (i - 1) as f32 / GLOW_RADIUS as f32;
            let color = Color32::from_rgba_unmultiplied(
                color.r(),
                color.g(),
                color.b(),
                (144. * falloff * falloff) as u8,
            );
            self.rim(p, rect.expand(i as f32 * self.scale), 1., color);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Face {
    size: f32,
    tracking: f32,
    family: &'static str,
}

impl Face {
    fn new(size: f32, family: &'static str) -> Self {
        Self {
            size,
            tracking: 0.,
            family,
        }
    }

    pub(super) fn body(size: f32) -> Self {
        Self::new(size, theme::MENU_SANS)
    }

    pub(super) fn bold(size: f32) -> Self {
        Self::new(size, theme::MENU_SANS_BOLD)
    }

    pub(super) fn brush(size: f32) -> Self {
        Self::new(size, theme::BRUSH)
    }

    pub(super) fn track(mut self, fraction: f32) -> Self {
        self.tracking = fraction;
        self
    }

    fn id(self, scale: f32) -> FontId {
        FontId::new(self.size * scale, FontFamily::Name(self.family.into()))
    }
}

pub(super) fn control(
    ui: &egui::Ui,
    rect: Rect,
    id: egui::Id,
    name: &str,
    selected: bool,
) -> egui::Response {
    let r = ui.interact(rect, id, egui::Sense::click());
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, name)
    });
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn activated(response: &egui::Response, nav: rokugan_input::MenuNav) -> bool {
    // Enter is already a navigation pulse. An old mouse-focused widget must
    // not steal it from the current arrow/controller cursor.
    response.clicked_by(egui::PointerButton::Primary) || (response.clicked() && !nav.confirm)
}

pub(super) fn move_cursor(
    cursor: usize,
    count: usize,
    columns: usize,
    nav: rokugan_input::MenuNav,
) -> usize {
    let horizontal = isize::from(nav.right) - isize::from(nav.left);
    let vertical = isize::from(nav.down) - isize::from(nav.up);
    (cursor as isize + horizontal + vertical * columns as isize).rem_euclid(count as isize) as usize
}

pub(super) fn row_gradient(p: &Painter, rect: Rect, selected: bool) {
    const STOPS: [f32; 5] = [0., 0.14, 0.50, 0.86, 1.];
    const DARK_ALPHA: [u8; 5] = [0, 128, 189, 128, 0];
    let mut mesh = egui::Mesh::default();
    for (i, stop) in STOPS.into_iter().enumerate() {
        let x = rect.left() + rect.width() * stop;
        let ink = if selected {
            let alpha = (191. * (1. - (2. * stop - 1.).abs())).round() as u8;
            Color32::from_rgba_unmultiplied(RED.r(), RED.g(), RED.b(), alpha)
        } else {
            Color32::from_black_alpha(DARK_ALPHA[i])
        };
        mesh.colored_vertex(pos2(x, rect.top()), ink);
        mesh.colored_vertex(pos2(x, rect.bottom()), ink);
        if i > 0 {
            let a = (i as u32 - 1) * 2;
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 3, a + 2);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

pub(super) const MENU_GLOW: Color32 = Color32::from_rgb(255, 106, 74);
pub(super) const STAGE_SUB: Color32 = Color32::from_rgb(201, 180, 142);
pub(super) const CELL_RIM: Color32 = Color32::from_rgb(58, 48, 48);
pub(super) const STAGE_RIM: Color32 = Color32::from_gray(51);
pub(super) const STAGE_EMPTY: Color32 = Color32::from_gray(34);
pub(super) const OUTFIT_FIELD: Color32 = Color32::from_rgb(26, 18, 12);
pub(super) const TILE_LABEL: Color32 = Color32::from_black_alpha(222);
pub(super) const TILE_TOP: Color32 = Color32::from_gray(17);
pub(super) const TILE_BOTTOM: Color32 = Color32::from_rgb(12, 10, 10);

pub(super) fn tile_lacquer(p: &Painter, rect: Rect, clan: Color32) {
    let top = theme::mix(TILE_TOP, clan, 0.35);
    let mut mesh = egui::Mesh::default();
    for (point, ink) in [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.left_bottom(), TILE_BOTTOM),
        (rect.right_bottom(), TILE_BOTTOM),
    ] {
        mesh.colored_vertex(point, ink);
    }
    mesh.add_triangle(0, 2, 1);
    mesh.add_triangle(1, 2, 3);
    p.add(egui::Shape::mesh(mesh));
}
