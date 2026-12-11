use super::*;
use rokugan_audio::{AudioSettings, VoiceLang};
use rokugan_input::{InputConfig, PadPreset};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub fullscreen: bool,
    pub resolution: [u32; 2],
    pub vsync: bool,
    pub shadows: bool,
    pub screen_flash: bool,
}
impl Default for Video {
    fn default() -> Self {
        Self {
            fullscreen: false,
            resolution: [1280, 720],
            vsync: true,
            shadows: true,
            screen_flash: true,
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub video: Video,
    pub audio: AudioSettings,
    pub input: InputConfig,
}
const KEYS: [(KeyAction, &str); 13] = [
    (KeyAction::DepthAway, "Depth away"),
    (KeyAction::DepthNear, "Depth near"),
    (KeyAction::Up, "Jump"),
    (KeyAction::Down, "Crouch"),
    (KeyAction::Left, "Left"),
    (KeyAction::Right, "Right"),
    (KeyAction::Evade, "Evade"),
    (KeyAction::Hk, "Heavy kick"),
    (KeyAction::A, "Light"),
    (KeyAction::B, "Medium"),
    (KeyAction::C, "Heavy"),
    (KeyAction::D, "Kick"),
    (KeyAction::Start, "Start"),
];
const RES: [[u32; 2]; 5] = [
    [960, 540],
    [1280, 720],
    [1600, 900],
    [1920, 1080],
    [2560, 1440],
];
const FIXED: usize = 12;
const APPLY: usize = FIXED + KEYS.len() * 2;

impl Ui {
    pub(crate) fn options(
        &mut self,
        root: &mut egui::Ui,
        nav: MenuNav,
        key: Option<KeyCode>,
        live: bool,
    ) -> FrameAction {
        if !live && self.options_plate.is_none() {
            self.options_plate = Self::texture(
                &self.ctx,
                "options-plate",
                data::stage_thumb_path(&self.art_root, "plains_of_thunder"),
                1280,
            );
        }
        if !live && let Some(plate) = &self.options_plate {
            let rect = root.max_rect();
            let image = plate.resolution_vec2();
            let cover = (rect.width() / image.x).max(rect.height() / image.y);
            let uv_size = rect.size() / (image * cover);
            let uv = Rect::from_center_size(egui::pos2(0.5, 0.5), uv_size);
            root.painter()
                .image(plate.id(), rect, uv, egui::Color32::WHITE);
        }
        theme::scrim(root, 153);
        let screen = root.max_rect();
        let rect = Rect::from_center_size(
            screen.center(),
            egui::vec2(
                452.0_f32.min(screen.width() - 16.),
                638.0_f32.min(screen.height() * 0.90),
            ),
        );
        // The high-contrast title plate sits behind compact text and controls.
        // Keep its highlights legible through the frame, not through the labels.
        let fill = egui::Color32::from_rgba_unmultiplied(14, 10, 8, 235);
        theme::lacquer(root.painter(), rect, fill, theme::PANEL_RIM);
        root.painter().text(
            egui::pos2(rect.center().x, rect.top() + 29.),
            egui::Align2::CENTER_CENTER,
            "Options",
            theme::brush(24.),
            theme::INK,
        );
        let body = Rect::from_min_max(
            rect.min + egui::vec2(27., 55.),
            rect.max - egui::vec2(22., 77.),
        );
        let mut content = root.new_child(
            egui::UiBuilder::new()
                .id_salt("options-rows")
                .max_rect(body),
        );
        content.set_clip_rect(body.intersect(root.clip_rect()));
        if let Some((side, action)) = self.bind {
            content.label(egui::RichText::new("Press a physical key").font(theme::brush(20.)));
            if self.bind_error {
                content.label(
                    egui::RichText::new("Key is reserved or already used.")
                        .font(theme::sans(14.))
                        .color(theme::FRAME_BAD),
                );
            }
            if nav.back || theme::lacquer_button(&mut content, "Cancel binding", false).clicked() {
                self.bind = None;
                return FrameAction::None;
            }
            if let Some(key) = key {
                let resolved = self.settings.input.resolve();
                let duplicate = resolved.keys.iter().enumerate().any(|(s, keys)| {
                    keys.actions()
                        .any(|(a, codes)| (s != side || a != action) && codes.contains(&key))
                });
                if duplicate
                    || rokugan_input::bindings::RESERVED_KEYS.contains(&key)
                    || key == KeyCode::Escape
                {
                    self.bind_error = true;
                } else {
                    let target = if side == 0 {
                        &mut self.settings.input.keys_p1
                    } else {
                        &mut self.settings.input.keys_p2
                    };
                    target.insert(action, vec![key]);
                    self.bind = None;
                }
            }
            return FrameAction::None;
        }
        if nav.back {
            return FrameAction::Navigate(self.options_return);
        }
        let movement = Self::vertical(nav);
        self.move_cursor(movement, APPLY + 2);
        let mut rows = OptionsNav {
            cursor: &mut self.cursor,
            moved: movement != 0,
            nav,
        };
        egui::ScrollArea::vertical()
            .id_salt("option-sections")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .max_height(body.height())
            .auto_shrink([false, false])
            .show(&mut content, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                let a = &mut self.settings.audio;
                section(ui, "Audio");
                for (i, (label, value)) in [
                    ("Music", &mut a.music),
                    ("Sound effects", &mut a.sfx),
                    ("Voices", &mut a.voice),
                    ("Interface", &mut a.ui),
                ]
                .into_iter()
                .enumerate()
                {
                    rows.slider(ui, i, label, value);
                }
                let (hit, d) = rows.choice(
                    ui,
                    4,
                    "Voice language",
                    match a.voice_lang {
                        VoiceLang::Ja => "日本語 Japanese",
                        VoiceLang::En => "English",
                        VoiceLang::Off => "Off",
                    },
                );
                if hit || d != 0 {
                    let langs = [VoiceLang::Ja, VoiceLang::En, VoiceLang::Off];
                    let i = langs.iter().position(|x| *x == a.voice_lang).unwrap_or(0);
                    a.voice_lang = langs[cycle(i, d, hit, 3)];
                }

                section(ui, "Video");
                let v = &mut self.settings.video;
                let (hit, d) = rows.choice(
                    ui,
                    5,
                    "Display",
                    if v.fullscreen {
                        "Fullscreen"
                    } else {
                        "Windowed"
                    },
                );
                if hit || d != 0 {
                    v.fullscreen = !v.fullscreen;
                }
                let (hit, d) = rows.choice(
                    ui,
                    6,
                    "Resolution",
                    &format!("{} × {}", v.resolution[0], v.resolution[1]),
                );
                if hit || d != 0 {
                    let i = RES.iter().position(|p| *p == v.resolution).unwrap_or(1);
                    v.resolution = RES[cycle(i, d, hit, RES.len())];
                }
                rows.toggle(ui, 7, "VSync", &mut v.vsync);
                rows.toggle(ui, 8, "Shadows", &mut v.shadows);
                rows.toggle(ui, 9, "Screen flash", &mut v.screen_flash);

                section(ui, "Gameplay");
                let input = &mut self.settings.input;
                let (hit, d) =
                    rows.choice(ui, 10, "Pad preset", &format!("{:?}", input.pad_preset));
                if hit || d != 0 {
                    let presets = [PadPreset::Modern, PadPreset::Classic, PadPreset::Custom];
                    let i = presets
                        .iter()
                        .position(|x| *x == input.pad_preset)
                        .unwrap_or(0);
                    input.pad_preset =
                        presets[cycle(i, d, hit, if input.custom_pad.is_some() { 3 } else { 2 })];
                }
                if rows.choice(ui, 11, "Keyboard bindings", "Reset").0 {
                    input.keys_p1.clear();
                    input.keys_p2.clear();
                }
                let resolved = input.resolve();
                for side in 0..2 {
                    section(
                        ui,
                        if side == 0 {
                            "Player one · Keyboard"
                        } else {
                            "Player two · Keyboard"
                        },
                    );
                    for (i, (key, label)) in KEYS.iter().enumerate() {
                        let keys = resolved.keys[side].codes(*key);
                        if rows
                            .choice(
                                ui,
                                FIXED + side * KEYS.len() + i,
                                label,
                                &format!("{keys:?}"),
                            )
                            .0
                        {
                            self.bind = Some((side, *key));
                            self.bind_error = false;
                        }
                    }
                }
            });
        let p = root.painter();
        p.text(
            egui::pos2(rect.center().x, rect.bottom() - 56.),
            egui::Align2::CENTER_CENTER,
            "Apply to save · ↑ ↓ select  /  ← → adjust",
            theme::sans(12.),
            theme::DIM,
        );
        let start = egui::pos2(rect.center().x, rect.bottom() - 28.);
        let apply = Rect::from_center_size(start + egui::vec2(-39., 0.), egui::vec2(132., 33.));
        let back = Rect::from_center_size(start + egui::vec2(70., 0.), egui::vec2(74., 33.));
        let a = root.interact(apply, root.scope_id().with("options-apply"), egui::Sense::click());
        let b = root.interact(back, root.scope_id().with("options-back"), egui::Sense::click());
        a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Apply settings"));
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Back"));
        theme::lacquer(
            p,
            apply,
            theme::GOLD,
            if *rows.cursor == APPLY || a.hovered() {
                theme::INK
            } else {
                theme::GOLD
            },
        );
        theme::lacquer(
            p,
            back,
            theme::CONTROL_FILL,
            if *rows.cursor == APPLY + 1 || b.hovered() {
                theme::GOLD
            } else {
                theme::CONTROL_RIM
            },
        );
        p.text(
            apply.center(),
            egui::Align2::CENTER_CENTER,
            "Apply settings",
            theme::sans_bold(14.),
            theme::PANEL_DEEP,
        );
        p.text(
            back.center(),
            egui::Align2::CENTER_CENTER,
            "Back",
            theme::sans(14.),
            theme::INK,
        );
        if a.clicked_by(egui::PointerButton::Primary)
            || (!nav.confirm && a.clicked())
            || nav.confirm && *rows.cursor == APPLY
        {
            FrameAction::ApplySettings(Box::new(self.settings.clone()))
        } else if b.clicked_by(egui::PointerButton::Primary)
            || (!nav.confirm && b.clicked())
            || nav.confirm && *rows.cursor == APPLY + 1
        {
            FrameAction::Navigate(self.options_return)
        } else {
            FrameAction::None
        }
    }
}

struct OptionsNav<'a> {
    cursor: &'a mut usize,
    moved: bool,
    nav: MenuNav,
}

impl OptionsNav<'_> {
    fn row(&self, ui: &mut egui::Ui, i: usize, label: &str) -> (Rect, Rect) {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 23.), egui::Sense::hover());
        if *self.cursor == i {
            ui.painter().rect_filled(
                rect,
                0,
                egui::Color32::from_rgba_unmultiplied(232, 184, 74, 26),
            );
            if self.moved {
                ui.scroll_to_rect(rect, None);
            }
        }
        ui.painter().text(
            rect.left_center() + egui::vec2(4., 0.),
            egui::Align2::LEFT_CENTER,
            label,
            theme::sans(14.),
            theme::INK,
        );
        let right = rect.right() - 5.;
        (
            rect,
            rect.with_min_x(right - 230.0_f32.min(rect.width() * 0.57))
                .with_max_x(right),
        )
    }

    fn keyboard(&self, i: usize) -> (bool, i32) {
        if *self.cursor == i {
            (self.nav.confirm, Ui::horizontal(self.nav))
        } else {
            (false, 0)
        }
    }

    fn click(&mut self, i: usize, r: &egui::Response) -> (bool, i32) {
        let (confirm, delta) = self.keyboard(i);
        let click =
            r.clicked_by(egui::PointerButton::Primary) || (!self.nav.confirm && r.clicked());
        if click {
            *self.cursor = i;
        }
        (confirm || click, delta)
    }

    fn choice(&mut self, ui: &mut egui::Ui, i: usize, label: &str, value: &str) -> (bool, i32) {
        let (_, field) = self.row(ui, i, label);
        let p = ui.painter();
        let galley = p.layout_no_wrap(value.into(), theme::sans(13.), theme::INK);
        let width = (galley.size().x + 24.).min(field.width());
        let rect = field.with_min_x(field.right() - width);
        let r = ui.interact(rect, ui.scope_id().with(("option", i)), egui::Sense::click());
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{label}: {value}"))
        });
        theme::lacquer(
            p,
            rect,
            theme::CONTROL_FILL,
            if r.hovered() {
                theme::GOLD
            } else {
                theme::CONTROL_RIM
            },
        );
        let clip = p.with_clip_rect(rect.shrink2(egui::vec2(4., 0.)).intersect(ui.clip_rect()));
        clip.galley(rect.center() - galley.size() * 0.5, galley, theme::INK);
        self.click(i, &r)
    }

    fn slider(&mut self, ui: &mut egui::Ui, i: usize, label: &str, value: &mut f32) {
        let (_, field) = self.row(ui, i, label);
        let track = field.shrink2(egui::vec2(7., 0.));
        let r = ui.interact(
            field,
            ui.scope_id().with(("option", i)),
            egui::Sense::click_and_drag(),
        );
        let (hit, d) = self.keyboard(i);
        if hit || d != 0 {
            *value = if hit && d == 0 && *value >= 0.999 {
                0.
            } else {
                (*value + if d == 0 { 0.05 } else { d as f32 * 0.05 }).clamp(0., 1.)
            };
        }
        if (r.clicked_by(egui::PointerButton::Primary)
            || r.dragged_by(egui::PointerButton::Primary))
            && let Some(at) = r.interact_pointer_pos()
        {
            *self.cursor = i;
            *value = (((at.x - track.left()) / track.width()).clamp(0., 1.) * 20.).round() / 20.;
        }
        r.widget_info(|| egui::WidgetInfo::slider(true, f64::from(*value), label));
        let p = ui.painter();
        let x = track.left() + track.width() * value.clamp(0., 1.);
        let y = track.center().y;
        let rail = Rect::from_min_max(
            egui::pos2(track.left(), y - 3.),
            egui::pos2(track.right(), y + 3.),
        );
        theme::lacquer(p, rail, theme::FIELD_FILL, theme::CONTROL_RIM);
        p.rect_filled(rail.with_max_x(x), 2., theme::GOLD);
        p.circle_filled(
            egui::pos2(x, y),
            7.,
            if r.hovered() { theme::INK } else { theme::GOLD },
        );
    }

    fn toggle(&mut self, ui: &mut egui::Ui, i: usize, label: &str, value: &mut bool) {
        let (row, field) = self.row(ui, i, label);
        let r = ui.interact(row, ui.scope_id().with(("option", i)), egui::Sense::click());
        let (hit, delta) = self.click(i, &r);
        if hit || delta != 0 {
            *value = !*value;
        }
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *value, label));
        let rect = Rect::from_center_size(
            field.right_center() - egui::vec2(9., 0.),
            egui::vec2(18., 18.),
        );
        let p = ui.painter();
        theme::lacquer(
            p,
            rect,
            if *value {
                theme::GOLD
            } else {
                theme::FIELD_FILL
            },
            if r.hovered() {
                theme::INK
            } else {
                theme::CONTROL_RIM
            },
        );
        if *value {
            p.add(egui::Shape::line(
                vec![
                    rect.left_center() + egui::vec2(4., 0.),
                    rect.center() + egui::vec2(-1., 4.),
                    rect.right_center() + egui::vec2(-4., -4.),
                ],
                egui::Stroke::new(2., theme::PANEL_DEEP),
            ));
        }
    }
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(4.);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.), egui::Sense::hover());
    ui.painter().text(
        rect.left_center() + egui::vec2(4., 0.),
        egui::Align2::LEFT_CENTER,
        title,
        theme::brush(17.),
        theme::GOLD,
    );
    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        egui::Stroke::new(1., theme::PANEL_RIM),
    );
}

fn cycle(i: usize, d: i32, hit: bool, n: usize) -> usize {
    (i as i32 + if d == 0 { i32::from(hit) } else { d }).rem_euclid(n as i32) as usize
}
