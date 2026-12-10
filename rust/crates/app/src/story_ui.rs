//! App-owned menus and narrative overlay, using the same egui context and painter as combat.
use crate::story::{Page, StoryRun};
use rokugan_input::MenuNav;
use rokugan_story::{
    Beat,
    model::{Line, MAX_LINE_CHARS, Speaker},
    progress::StorySave,
};
use rokugan_ui::{
    egui,
    theme::{DIM, GOLD, PANEL_DEEP},
};
use std::{collections::HashMap, path::Path};

#[derive(Default)]
pub(crate) struct StoryUi {
    textures: HashMap<String, Option<egui::TextureHandle>>,
}

pub(crate) fn buttons(
    ui: &mut egui::Ui,
    nav: MenuNav,
    cursor: &mut usize,
    labels: &[impl AsRef<str>],
) -> Option<usize> {
    if labels.is_empty() {
        return None;
    }
    let movement = i32::from(nav.down || nav.right) - i32::from(nav.up || nav.left);
    *cursor = (*cursor as i32 + movement).rem_euclid(labels.len() as i32) as usize;
    let mut selection = nav.confirm.then_some(*cursor);
    for (i, label) in labels.iter().enumerate() {
        let b = ui.add(
            egui::Button::new(label.as_ref())
                .selected(i == *cursor)
                .min_size(egui::vec2(248.0, 30.0)),
        );
        if i == *cursor && movement != 0 {
            b.scroll_to_me(None);
        }
        if b.clicked() {
            selection = Some(i);
        }
    }
    selection
}

impl StoryUi {
    fn image(
        &mut self,
        ui: &mut egui::Ui,
        key: String,
        path: Option<std::path::PathBuf>,
        size: egui::Vec2,
    ) {
        let texture = self.textures.entry(key.clone()).or_insert_with(|| {
            let img = image::open(path?).ok()?.thumbnail(512, 512).into_rgba8();
            Some(ui.ctx().load_texture(
                key,
                egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            ))
        });
        if let Some(tex) = texture {
            ui.add(egui::Image::from_texture(&*tex).max_size(size));
        }
    }

    pub(crate) fn portrait(&mut self, ui: &mut egui::Ui, root: &Path, id: &str, mood: &str) {
        self.bust(ui, root, id, mood, 208.0);
    }

    fn bust(&mut self, ui: &mut egui::Ui, root: &Path, id: &str, mood: &str, size: f32) {
        let path = rokugan_ui::data::bust_path(root, id, mood)
            .or_else(|| rokugan_ui::data::bust_path(root, id, "neutral"));
        self.image(
            ui,
            format!("story/{id}/{mood}"),
            path,
            egui::Vec2::splat(size),
        );
    }

    pub(crate) fn stage(&mut self, ui: &mut egui::Ui, root: &Path, id: &str) {
        self.image(
            ui,
            format!("story/stage/{id}"),
            rokugan_ui::data::stage_thumb_path(root, id),
            egui::vec2(420.0, 185.0),
        );
    }

    pub(crate) fn dialogue(
        &mut self,
        ui: &mut egui::Ui,
        root: &Path,
        line: &Line,
        name: Option<&str>,
        staged: bool,
    ) {
        ui.horizontal(|ui| {
            if let Some(id) = line.speaker.fighter_id() {
                self.bust(
                    ui,
                    root,
                    id,
                    line.portrait.unwrap_or("neutral"),
                    if staged { 64.0 } else { 208.0 },
                );
            }
            ui.vertical(|ui| {
                let display = line.speaker.display_name();
                ui.colored_label(GOLD, name.unwrap_or(&display));
                for part in bounded_lines(line.text) {
                    ui.label(egui::RichText::new(part).size(22.0));
                }
                if !staged && let Some(cue) = line.anim.filter(|cue| *cue != "idle_talk") {
                    // The bust stays neutral; script gestures are stage directions, not sim moves.
                    ui.colored_label(
                        DIM,
                        egui::RichText::new(format!("[{}]", cue.replace('_', " "))).italics(),
                    );
                }
            });
        });
    }

    pub(crate) fn card(
        &mut self,
        ui: &mut egui::Ui,
        root: &Path,
        run: &StoryRun,
        save: &StorySave,
        staged: bool,
    ) {
        match run.page() {
            Some(Page::Scene {
                title,
                scene,
                id,
                ordinal,
                ..
            }) => {
                if staged {
                    ui.colored_label(DIM, *title);
                } else {
                    heading(ui, title);
                }
                if id.is_some_and(|id| save.dialogue_seen.contains(id)) {
                    ui.colored_label(DIM, "Previously seen");
                }
                if !staged && let Some(stage) = scene.stage {
                    self.stage(ui, root, stage);
                }
                match &scene.beats[*ordinal] {
                    Beat::Line(l) => self.dialogue(ui, root, l, None, staged),
                    Beat::Direction(text) => {
                        ui.label(egui::RichText::new(*text).size(20.0).italics());
                    }
                    Beat::Card(text) => {
                        ui.label(egui::RichText::new(*text).size(26.0));
                    }
                    Beat::WanClip { clip } => {
                        ui.label(egui::RichText::new(clip_caption(clip)).size(20.0).italics());
                    }
                    Beat::Sfx(_) => {}
                }
            }
            Some(Page::Bracket(run)) => {
                heading(ui, "Tournament bracket");
                let name = |id| Speaker::Fighter(id).display_name();
                egui::Grid::new("story-bracket")
                    .spacing([24.0, 9.0])
                    .show(ui, |ui| {
                        ui.strong("Quarterfinal");
                        ui.strong("Semifinal");
                        ui.strong("Final");
                        ui.end_row();
                        ui.colored_label(
                            GOLD,
                            format!("{} vs {}", name(run.player), name(run.qf1_opponent)),
                        );
                        ui.label(format!("QF 1 vs QF 2 ({})", name(run.sf1_opponent())));
                        ui.label(format!("SF 1 vs SF 2 ({})", name(run.final_opponent())));
                        ui.end_row();
                        for (i, bout) in run.qf234.iter().enumerate() {
                            ui.label(format!("{} vs {}", name(bout.winner), name(bout.loser)));
                            if i == 1 {
                                ui.label(format!(
                                    "{} vs {}",
                                    name(run.sf2.winner),
                                    name(run.sf2.loser)
                                ));
                            }
                            ui.end_row();
                        }
                    });
                ui.colored_label(
                    DIM,
                    format!(
                        "Out in qualifiers: {} and {}",
                        name(run.qualifiers_out[0]),
                        name(run.qualifiers_out[1])
                    ),
                );
            }
            _ => {}
        }
    }
}

/// Flat cutouts are intentional: no new rig/mesh asset. The geometry is anchored
/// by the same camera and sampled head joint as the fighter below this UI pass.
pub(crate) fn masks(ui: &egui::Ui, marks: &[crate::runtime::story_stage::MaskMark]) {
    let rect = ui.max_rect();
    for m in marks {
        let c = rect.min + egui::vec2(m.center.x * rect.width(), m.center.y * rect.height());
        let h = m.size * rect.height();
        let w = h * (0.38 - 0.12 * m.lift);
        let pt = |x: f32, y: f32| c + egui::vec2(x * w * m.facing, y * h);
        let lacquer = egui::Color32::from_rgb(211, 179, 128);
        let ink = egui::Color32::from_rgb(73, 38, 41);
        let mut points = [
            (-0.7, -0.49),
            (0.7, -0.46),
            (0.98, -0.15),
            (0.75, 0.25),
            (0.12, 0.51),
            (-0.55, 0.36),
            (-0.95, -0.04),
        ]
        .map(|(x, y)| pt(x, y))
        .to_vec();
        if m.facing < 0. {
            points.reverse();
        }
        ui.painter().add(egui::Shape::convex_polygon(
            points,
            lacquer,
            egui::Stroke::new((h * 0.035).max(0.7), ink),
        ));
        for x in [-0.40, 0.42] {
            ui.painter().line_segment(
                [pt(x - 0.23, -0.13), pt(x + 0.20, -0.08)],
                egui::Stroke::new((h * 0.08).max(1.), ink),
            );
        }
    }
}

pub(crate) fn heading(ui: &mut egui::Ui, title: &str) {
    ui.colored_label(GOLD, "ROKUGAN SHOWDOWN   /   TOURNAMENT OF MASKS");
    ui.label(egui::RichText::new(title).size(32.0));
    ui.separator();
}

pub(crate) fn panel(root: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(PANEL_DEEP).inner_margin(20))
        .show(root, |ui| {
            egui::ScrollArea::vertical().show(ui, draw);
        });
}

pub(crate) fn read_nav(root: &egui::Ui, mut nav: MenuNav) -> MenuNav {
    root.input(|i| {
        use egui::Key::*;
        nav.up |= i.key_pressed(ArrowUp);
        nav.down |= i.key_pressed(ArrowDown);
        nav.left |= i.key_pressed(ArrowLeft);
        nav.right |= i.key_pressed(ArrowRight);
        nav.confirm |= i.key_pressed(Enter);
        nav.back |= i.key_pressed(Escape);
    });
    nav
}

fn bounded_lines(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty()
            && current.chars().count() + 1 + word.chars().count() > MAX_LINE_CHARS
        {
            parts.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        for c in word.chars() {
            if current.chars().count() == MAX_LINE_CHARS {
                parts.push(std::mem::take(&mut current));
            }
            current.push(c);
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

fn clip_caption(clip: &str) -> &'static str {
    use rokugan_story::wan::*;
    match clip {
        MASKS_SWIRL => "The stolen masks take flight around the Heartless.",
        HALL_OF_MIRRORS => "A hall of mirrors holds one face too many.",
        IUCHIBAN_HISTORY => "Long ago, the Bloodspeaker's heart was sealed away.",
        IRON_BOX => "An iron box lies still in the dark.",
        FACELESS_ENTRANTS => "The entrants file past, their faces gone.",
        _ => "The scene fades to black.",
    }
}
