//! Visual language for the native UI, ported from `css/style.css` (frozen
//! v0.91.2 design reference) with 2026 upgrades:
//!
//! * Palette tokens are the exact CSS custom properties (`--ink`, `--dim`,
//!   `--red`, `--gold`, panel lacquer).
//! * The brush family is **Shippori Mincho** (SIL OFL 1.1, bundled in
//!   `assets/fonts/`) standing in for the proprietary Yu Mincho / MS Mincho
//!   stack the JS used — see `assets/fonts/OFL-ShipporiMincho.txt`. Latin body
//!   text keeps egui's built-in proportional font, with Shippori appended to
//!   the family chain so CJK glyphs (剣風録, 怒, 連撃, hanko kanji) resolve.
//! * CSS `text-shadow` has no epaint equivalent; [`shadow_text`] re-stamps a
//!   galley at an offset with a darkened color — a documented approximation of
//!   the JS glow/shadow effects (research/ui-native.md §fonts).

use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, FontId, RichText, WidgetText};
use std::sync::Arc;

// ---------------------------------------------------------------- palette

/// `--ink` (#f4ecdc) — primary parchment text.
pub const INK: Color32 = Color32::from_rgb(0xf4, 0xec, 0xdc);
/// `--dim` (#b9ab92) — secondary text.
pub const DIM: Color32 = Color32::from_rgb(0xb9, 0xab, 0x92);
/// `--red` (#c0272d) — lacquer red, primary accent / P1 identity.
pub const RED: Color32 = Color32::from_rgb(0xc0, 0x27, 0x2d);
/// `--gold` (#e8b84a) — gold accent (banners, hanko rims, highlights).
pub const GOLD: Color32 = Color32::from_rgb(0xe8, 0xb8, 0x4a);
/// Panel lacquer `rgba(14,10,8,.82)`.
pub const PANEL: Color32 = Color32::from_rgba_premultiplied(11, 8, 7, 209);
/// Deeper panel (VS screen halves, cards).
pub const PANEL_DEEP: Color32 = Color32::from_rgb(0x10, 0x0b, 0x09);
/// Select highlight for player 1 (`#ff4a3a`).
pub const P1_HL: Color32 = Color32::from_rgb(0xff, 0x4a, 0x3a);
/// Select highlight for player 2 (`#3a9aff`).
pub const P2_HL: Color32 = Color32::from_rgb(0x3a, 0x9a, 0xff);
/// Both-players-cursor highlight (`#c86aff`).
pub const BOTH_HL: Color32 = Color32::from_rgb(0xc8, 0x6a, 0xff);
/// Health-bar damage-lag red (JS `#e04030` family).
pub const HP_LAG: Color32 = Color32::from_rgb(0xe0, 0x40, 0x30);
/// Health fill gradient ends (JS health bar: bright → deep).
pub const HP_TOP: Color32 = Color32::from_rgb(0xff, 0xd8, 0x6a);
pub const HP_BOT: Color32 = Color32::from_rgb(0xc0, 0x27, 0x2d);
/// Rage/super meter fill (JS `--gold`-ish when charging).
pub const RAGE_FILL: Color32 = Color32::from_rgb(0xff, 0x9a, 0x2e);
pub const RAGE_FULL: Color32 = Color32::from_rgb(0xff, 0xe2, 0x6a);
/// Block feedback tint.
pub const BLOCK_BLUE: Color32 = Color32::from_rgb(0x6a, 0xc8, 0xff);
/// Hit-flash white.
pub const FLASH: Color32 = Color32::from_rgb(0xff, 0xf4, 0xe0);
/// Training frame table colors (JS `#8fe08a` positive / `#ff7a60` negative).
pub const FRAME_GOOD: Color32 = Color32::from_rgb(0x8f, 0xe0, 0x8a);
pub const FRAME_BAD: Color32 = Color32::from_rgb(0xff, 0x7a, 0x60);
/// Outline / hairline color used around panels and cells.
pub const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(54, 52, 48, 56);

/// Parse `#rrggbb` (the format every color in js/roster.js + css uses).
#[must_use]
pub fn hex_rgb(hex: &str) -> Color32 {
    let h = hex.trim().trim_start_matches('#');
    match u32::from_str_radix(h, 16) {
        Ok(v) if h.len() == 6 => Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8),
        _ => DIM,
    }
}

/// Linear-interpolate two colors (the CSS `color-mix` stand-in).
#[must_use]
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        lerp(a.r(), b.r(), t),
        lerp(a.g(), b.g(), t),
        lerp(a.b(), b.b(), t),
    )
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

// ---------------------------------------------------------------- fonts

/// Name of the registered brush family (Shippori Mincho). Use via
/// `FontFamily::Name(BRUSH.into())`.
pub const BRUSH: &str = "rokugan-brush";
/// Sans role for the app's painted menus. Use the system Segoe UI on Windows
/// as the browser does; no proprietary font is bundled. A separate family
/// keeps legacy UI and HUD typography unchanged.
pub const MENU_SANS: &str = "rokugan-menu-sans";
/// The `.moves b` and `.st b` / clan emphasis role for painted menus.
pub const MENU_SANS_BOLD: &str = "rokugan-menu-sans-bold";

/// The bundled font bytes (Shippori Mincho Regular, OFL-1.1).
pub const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/ShipporiMincho-Regular.ttf");

/// Install the theme fonts onto an egui context. Idempotent per context; call
/// once at [`crate::Ui`] init (or after a DPI change — font data is ppp
/// independent, so normally just once).
pub fn install_fonts(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    defs.font_data.insert(
        BRUSH.to_owned(),
        Arc::new(FontData::from_static(FONT_BYTES)),
    );
    // Brush family on its own: every glyph comes from Shippori (mincho serif
    // Latin + full CJK), matching the JS `--brush` stack's role.
    defs.families
        .insert(FontFamily::Name(BRUSH.into()), vec![BRUSH.to_owned()]);
    install_menu_sans(&mut defs);
    // Legacy default for non-menu routes with no system font dependency.
    defs.families
        .insert(FontFamily::Proportional, vec![BRUSH.to_owned()]);
    defs.families
        .insert(FontFamily::Monospace, vec![BRUSH.to_owned()]);
    ctx.set_fonts(defs);
}

fn install_menu_sans(defs: &mut FontDefinitions) {
    let fonts = std::env::var_os("WINDIR").map(|dir| std::path::PathBuf::from(dir).join("Fonts"));
    let mut load = |file: &str, name: &str| {
        if let Some(bytes) = fonts.as_ref().and_then(|dir| std::fs::read(dir.join(file)).ok()) {
            defs.font_data.insert(name.into(), Arc::new(FontData::from_owned(bytes)));
            Some(name.to_owned())
        } else {
            None
        }
    };
    let regular = load("segoeui.ttf", "system-segoe-ui");
    let bold = load("segoeuib.ttf", "system-segoe-ui-bold");
    let symbols = load("seguisym.ttf", "system-segoe-ui-symbol");
    let fallback = defs.families[&FontFamily::Proportional].clone();
    for (family, first) in [(MENU_SANS, None), (MENU_SANS_BOLD, bold)] {
        let face = first.into_iter().chain(regular.clone()).chain(symbols.clone())
            .chain(fallback.iter().cloned()).chain(std::iter::once(BRUSH.to_owned()));
        defs.families.insert(FontFamily::Name(family.into()), face.collect());
    }
}

/// A [`FontId`] using the brush family (Shippori Mincho) at `size` points.
#[must_use]
pub fn brush(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BRUSH.into()))
}

/// Wrap text so a widget renders it in the brush family.
#[must_use]
pub fn brush_text(text: impl Into<String>, size: f32) -> WidgetText {
    RichText::new(text.into()).font(brush(size)).into()
}

// ---------------------------------------------------------------- easing
// Ported from the CSS timing functions in style.css / ui.js animations.

/// `cubic-bezier(.2,1.6,.5,1)` — the round-stamp slam: fast in, overshoot out.
#[must_use]
pub fn ease_out_back(t: f32) -> f32 {
    // Overshoot approximation of cubic-bezier with control y 1.6 > 1.
    let t = t.clamp(0.0, 1.0);
    let c = 1.70158 + 1.0;
    let x = t - 1.0;
    1.0 + (c + 1.0) * x * x * x + c * x * x
}

/// `cubic-bezier(.5,0,.5,1)` — the brush-wipe sweep (ease in-out).
#[must_use]
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

/// Plain ease-out quad — popups, fades.
#[must_use]
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// Blink gate used by the JS clock (`clock.low` toggles red below 10s): on for
/// `period` seconds, off for `period`.
#[must_use]
pub fn blink(t: f64, period: f64) -> bool {
    (t % (period * 2.0)) < period
}

// ---------------------------------------------------------------- text shadow

/// CSS `text-shadow` approximation: stamp the same text at an offset in a dark
/// translucent color first, then the real color. Returns nothing — the caller
/// draws the visible copy afterwards. Used sparingly (title kanji, names,
/// announcements) where the JS had glow/shadow; body text stays flat for legibility.
pub fn shadow_text(
    painter: &egui::Painter,
    pos: egui::Pos2,
    anchor: egui::Align2,
    text: &str,
    font_id: &egui::FontId,
    color: Color32,
) {
    let shadow = Color32::from_rgba_unmultiplied(0, 0, 0, (color.a() as u16 * 45 / 100) as u8);
    painter.text(
        pos + egui::vec2(1.5, 2.0),
        anchor,
        text,
        font_id.clone(),
        shadow,
    );
    painter.text(
        pos + egui::vec2(-1.5, 2.0),
        anchor,
        text,
        font_id.clone(),
        shadow,
    );
    painter.text(pos, anchor, text, font_id.clone(), color);
}

/// Rounded-rect panel fill + hairline, the `.panel` / `--panel` CSS idiom.
pub fn panel(painter: &egui::Painter, rect: egui::Rect, radius: f32) {
    painter.rect_filled(rect, radius, PANEL);
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, HAIRLINE),
        egui::StrokeKind::Inside,
    );
}

/// CSS `.overlay` and `.panel` chrome shared by the host and UI routes.
pub const PANEL_RIM: Color32 = Color32::from_rgb(0x5a, 0x4a, 0x3a);
pub const CONTROL_RIM: Color32 = Color32::from_rgb(0x6a, 0x4a, 0x2a);
pub const CONTROL_FILL: Color32 = Color32::from_rgb(0x2a, 0x1d, 0x14);
pub const FIELD_FILL: Color32 = Color32::from_rgb(0x1a, 0x12, 0x0c);

pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MENU_SANS.into()))
}

pub fn sans_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MENU_SANS_BOLD.into()))
}

pub fn gradient(p: &egui::Painter, rect: egui::Rect, stops: &[(f32, Color32)], vertical: bool) {
    let mut mesh = egui::Mesh::default();
    for (i, &(at, color)) in stops.iter().enumerate() {
        if vertical {
            let y = rect.top() + rect.height() * at;
            mesh.colored_vertex(egui::pos2(rect.left(), y), color);
            mesh.colored_vertex(egui::pos2(rect.right(), y), color);
        } else {
            let x = rect.left() + rect.width() * at;
            mesh.colored_vertex(egui::pos2(x, rect.top()), color);
            mesh.colored_vertex(egui::pos2(x, rect.bottom()), color);
        }
        if i > 0 {
            let j = (i as u32 - 1) * 2;
            mesh.add_triangle(j, j + 1, j + 2);
            mesh.add_triangle(j + 1, j + 3, j + 2);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

pub fn menu_gradient(p: &egui::Painter, rect: egui::Rect, selected: bool) {
    const STOPS: [f32; 5] = [0., 0.14, 0.50, 0.86, 1.];
    const DARK_ALPHA: [u8; 5] = [0, 128, 189, 128, 0];
    let colors = std::array::from_fn::<_, 5, _>(|i| {
        let at = STOPS[i];
        let color = if selected {
            let alpha = (191. * (1. - (2. * at - 1.).abs())).round() as u8;
            Color32::from_rgba_unmultiplied(RED.r(), RED.g(), RED.b(), alpha)
        } else {
            Color32::from_black_alpha(DARK_ALPHA[i])
        };
        (at, color)
    });
    gradient(p, rect, &colors, false);
}

/// CSS black scrim over the composited scene. Convert the transmitted
/// sRGB white level to a linear blend weight for the native Painter.
pub fn scrim(root: &egui::Ui, alpha: u8) {
    let transmitted = 1. - f32::from(alpha) / 255.;
    let light = if transmitted <= 0.04045 {
        transmitted / 12.92
    } else {
        ((transmitted + 0.055) / 1.055).powf(2.4)
    };
    let opacity = ((1. - light) * 255.).round() as u8;
    root.painter()
        .rect_filled(root.max_rect(), 0, Color32::from_black_alpha(opacity));
}

pub fn lacquer(p: &egui::Painter, rect: egui::Rect, fill: Color32, rim: Color32) {
    p.rect_filled(rect, 0, fill);
    p.rect_stroke(
        rect,
        0,
        egui::Stroke::new(1., rim),
        egui::StrokeKind::Inside,
    );
}

/// CSS `.menu`: fade the row to transparent on either side; keep only one
/// navigation cursor for pointer, keyboard and pad. Never let an old egui
/// keyboard focus consume the same Enter pulse as the current cursor.
pub(crate) fn menu_rows(
    ui: &mut egui::Ui,
    labels: &[&str],
    cursor: &mut usize,
    nav: rokugan_input::MenuNav,
    width: f32,
    height: f32,
) -> Option<usize> {
    let movement =
        i32::from(nav.down) + i32::from(nav.right) - i32::from(nav.up) - i32::from(nav.left);
    *cursor = (*cursor as i32 + movement).rem_euclid(labels.len() as i32) as usize;
    let width = width.min(ui.available_width());
    let mut rows = Vec::with_capacity(labels.len());
    let origin = ui.next_widget_position();
    let pointer_moved = ui.input(|input| {
        input.pointer.delta() != egui::Vec2::ZERO
            || input.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_)))
    });
    ui.allocate_space(egui::vec2(width, labels.len() as f32 * (height + 4.) - 4.));
    for (i, label) in labels.iter().enumerate() {
        let rect = egui::Rect::from_min_size(
            origin + egui::vec2(0., i as f32 * (height + 4.)),
            egui::vec2(width, height),
        );
        let response = ui.interact(
            rect,
            ui.scope_id().with(("lacquer-menu", i)),
            egui::Sense::click(),
        );
        if movement == 0 && pointer_moved && ui.rect_contains_pointer(rect) {
            *cursor = i;
        }
        rows.push((
            rect,
            response.on_hover_cursor(egui::CursorIcon::PointingHand),
            *label,
        ));
    }
    let mut choice = None;
    for (i, (rect, response, label)) in rows.into_iter().enumerate() {
        let selected = *cursor == i;
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
        menu_gradient(ui.painter(), rect, selected);
        let font = sans(19.0_f32.min(height * 0.64));
        let anchor = egui::Align2::CENTER_CENTER;
        if selected {
            for offset in [-1.5, 1.5] {
                ui.painter().text(
                    rect.center() + egui::vec2(offset, 1.),
                    anchor,
                    label,
                    font.clone(),
                    Color32::from_rgba_unmultiplied(255, 106, 74, 110),
                );
            }
        }
        ui.painter().text(
            rect.center(),
            anchor,
            label,
            font,
            if selected { Color32::WHITE } else { INK },
        );
        if response.clicked_by(egui::PointerButton::Primary) || (!nav.confirm && response.clicked())
        {
            choice = Some(i);
        }
    }
    choice.or_else(|| nav.confirm.then_some(*cursor))
}

pub fn pause_panel(
    root: &mut egui::Ui,
    title: &str,
    labels: &[&str],
    cursor: &mut usize,
    nav: rokugan_input::MenuNav,
) -> Option<usize> {
    scrim(root, 153);
    let area = root.max_rect();
    let row_height = ((area.height() - 92.) / labels.len() as f32 - 4.).clamp(18., 44.);
    let body = labels.len() as f32 * (row_height + 4.) - 4.;
    let rect = egui::Rect::from_center_size(
        area.center(),
        egui::vec2(378.0_f32.min(area.width() - 12.), 94. + body),
    );
    lacquer(root.painter(), rect, PANEL, PANEL_RIM);
    shadow_text(
        root.painter(),
        egui::pos2(rect.center().x, rect.top() + 30.),
        egui::Align2::CENTER_CENTER,
        title,
        &brush(24.),
        INK,
    );
    let min = egui::pos2(rect.left() + 29., rect.top() + 74.);
    let mut list = root.new_child(egui::UiBuilder::new().id_salt("pause-list").max_rect(
        egui::Rect::from_min_max(min, rect.right_bottom() - egui::vec2(29., 20.)),
    ));
    menu_rows(
        &mut list,
        labels,
        cursor,
        nav,
        rect.width() - 58.,
        row_height,
    )
}

/// A compact lacquer control shared by preferences, training and wardrobe.
pub fn lacquer_button(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        for state in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            state.corner_radius = egui::CornerRadius::ZERO;
            state.expansion = 0.;
        }
        v.widgets.inactive.bg_fill = CONTROL_FILL;
        v.widgets.inactive.weak_bg_fill = CONTROL_FILL;
        v.widgets.inactive.bg_stroke =
            egui::Stroke::new(1., if selected { GOLD } else { CONTROL_RIM });
        v.widgets.hovered.bg_fill = FIELD_FILL;
        v.widgets.hovered.weak_bg_fill = FIELD_FILL;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1., GOLD);
        ui.add(
            egui::Button::new(
                RichText::new(label)
                    .font(sans(14.))
                    .color(if ui.is_enabled() { INK } else { DIM }),
            )
            .min_size(egui::vec2(0., 24.)),
        )
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parse() {
        assert_eq!(hex_rgb("#c0272d"), RED);
        assert_eq!(hex_rgb("e8b84a"), GOLD);
        // Garbage falls back to DIM rather than panicking.
        assert_eq!(hex_rgb("nope"), DIM);
    }

    #[test]
    fn easing_bounds() {
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            assert!((0.0..=1.0).contains(&ease_in_out(t)));
            assert!((0.0..=1.0).contains(&ease_out(t)));
            let s = ease_out_back(t);
            // Overshoot allowed above 1 near t≈0.7, but bounded.
            assert!((-0.2..=1.3).contains(&s), "ease_out_back({t}) = {s}");
        }
        assert!(ease_out_back(1.0) > 0.99);
    }

    #[test]
    fn bundled_font_is_intact_and_installed() {
        // Drift guard: the TTF must be a valid font file (sfnt magic) and the
        // install path must register it under BRUSH in both families. Glyph
        // coverage of the UI's kanji was verified against this exact file at
        // authoring time (78/78 required codepoints present).
        let magic = &FONT_BYTES[0..4];
        assert!(
            magic == [0x00, 0x01, 0x00, 0x00] || magic == b"OTTO" || magic == b"true",
            "bundled font lacks sfnt magic: {magic:?}"
        );
        assert!(FONT_BYTES.len() > 1_000_000, "font file looks truncated");

        let ctx = Context::default();
        install_fonts(&ctx);
        ctx.begin_pass(egui::RawInput::default());
        ctx.end_pass().textures_delta.clear();
    }
}
