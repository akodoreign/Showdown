//! Native Showdown UI. See README.md for the U8 contract.
pub mod data;
mod boss_vitals;
mod cut_in;
mod hud;
mod menus;
mod options;
mod painter;
mod presentation;
mod select;
pub mod theme;
use data::{ArenaTable, DataError, OutfitCatalog, RosterData};
pub use egui;
use egui::{Context, FullOutput, RawInput, Rect, TextureHandle, Vec2};
#[cfg(feature = "winit-bridge")]
pub use egui_winit;
pub use options::{Settings, Video};
pub use painter::Painter;
pub use presentation::result_rows;
use rokugan_input::{KeyAction, MenuNav};
use rokugan_sim::matchsim::Match;
use std::path::Path;
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Arcade,
    Versus,
    VersusCpu,
    Training,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Screen {
    #[default]
    Title,
    Characters(Mode),
    Stages(Mode),
    Match,
    Pause,
    Results,
    Options,
    Wardrobe,
    Tour,
    Controls,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchSetup {
    pub mode: Mode,
    pub fighters: [String; 2],
    pub outfits: [Option<String>; 2],
    pub arena: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrainingAction {
    CycleDummy,
    ToggleHitboxes,
    Step,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feedback {
    Hit,
    Block,
    Counter,
    Punish,
}
#[derive(Debug, Default)]
pub enum FrameAction {
    #[default]
    None,
    Navigate(Screen),
    Start(MatchSetup),
    Quit,
    Resume,
    Restart,
    Rematch,
    ArcadeNext,
    Training(TrainingAction),
    ApplySettings(Box<Settings>),
}
#[derive(Default)]
pub struct AppFlow<'a> {
    pub screen: Screen,
    /// InputHub pulses, consumed once per render (not held button state).
    pub nav: MenuNav,
    pub bout: Option<&'a Match>,
    pub feedback: [Option<Feedback>; 2],
    pub tour_segment: usize,
    pub arcade_next: bool,
    pub mode: Option<Mode>,
    /// Fresh physical key edge during rebinding.
    pub key_pressed: Option<KeyCode>,
    pub settings: Option<&'a Settings>,
}

pub struct Ui {
    ctx: Context,
    raw: RawInput,
    output: Option<FullOutput>,
    size: [u32; 2],
    dpi: f32,
    roster: RosterData,
    arenas: ArenaTable,
    outfits: OutfitCatalog,
    busts: Vec<Option<TextureHandle>>,
    art_root: std::path::PathBuf,
    expressions: std::collections::HashMap<(usize, bool), Option<TextureHandle>>,
    boss_trail: boss_vitals::DamageTrail,
    fight_moods: std::collections::HashMap<(&'static str, &'static str), Option<TextureHandle>>,
    options_plate: Option<TextureHandle>,
    stages: Vec<Option<TextureHandle>>,
    screen: Option<Screen>,
    cursor: usize,
    selected: [usize; 2],
    outfit: [usize; 2],
    fighter_side: usize,
    pick_count: usize,
    arena: usize,
    wardrobe_pick: [usize; 2],
    settings: Settings,
    bind: Option<(usize, KeyAction)>,
    bind_error: bool,
    options_return: Screen,
}
impl Ui {
    pub fn init(root: &Path) -> Result<Self, DataError> {
        let roster = RosterData::load(root)?;
        let arenas = ArenaTable::load(root)?;
        let outfits = OutfitCatalog::load(root)?;
        if roster.fighters.len() < 2 || arenas.arenas.is_empty() {
            return Err(DataError("need at least two fighters and one arena".into()));
        }
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        let mut style = egui::Style::default();
        style.visuals = egui::Visuals::dark();
        style.visuals.selection.bg_fill = egui::Color32::from_rgb(99, 56, 36);
        style.visuals.selection.stroke.color = theme::GOLD;
        ctx.set_style_of(egui::Theme::Dark, style);
        ctx.set_theme(egui::Theme::Dark);
        ctx.options_mut(|o| o.max_passes = std::num::NonZeroUsize::MIN);
        let busts = roster
            .fighters
            .iter()
            .map(|f| Self::texture(&ctx, &f.id, data::bust_path(root, &f.id, "neutral"), 256))
            .collect();
        let stages = arenas
            .arenas
            .iter()
            .map(|a| Self::texture(&ctx, &a.id, data::stage_thumb_path(root, &a.id), 384))
            .collect();
        Ok(Self {
            ctx,
            raw: RawInput::default(),
            output: None,
            size: [1280, 720],
            dpi: 1.0,
            roster,
            arenas,
            outfits,
            busts,
            art_root: root.to_owned(),
            expressions: Default::default(),
            boss_trail: Default::default(),
            fight_moods: Default::default(),
            options_plate: None,
            stages,
            screen: None,
            cursor: 0,
            selected: [0, 1],
            outfit: [0, 0],
            fighter_side: 0,
            pick_count: 0,
            arena: 0,
            wardrobe_pick: [0, 0],
            settings: Settings::default(),
            bind: None,
            bind_error: false,
            options_return: Screen::Title,
        })
    }
    fn texture(
        ctx: &Context,
        name: &str,
        path: Option<std::path::PathBuf>,
        limit: u32,
    ) -> Option<TextureHandle> {
        let img = image::open(path?)
            .ok()?
            .thumbnail(limit, limit)
            .into_rgba8();
        Some(ctx.load_texture(
            name,
            egui::ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        ))
    }
    pub fn context(&self) -> &Context {
        &self.ctx
    }
    pub fn roster(&self) -> &RosterData {
        &self.roster
    }
    pub fn arenas(&self) -> &ArenaTable {
        &self.arenas
    }
    pub fn outfits(&self) -> &OutfitCatalog {
        &self.outfits
    }
    pub fn resize(&mut self, physical: [u32; 2], native_pixels_per_point: f32) {
        self.size = physical;
        self.dpi = if native_pixels_per_point.is_finite() {
            native_pixels_per_point.max(0.1)
        } else {
            1.0
        };
    }
    pub fn set_raw_input(&mut self, raw: RawInput) {
        self.raw = raw;
    }
    pub fn take_output(&mut self) -> Option<FullOutput> {
        self.output.take()
    }
    pub fn render(&mut self, flow: &AppFlow<'_>) -> FrameAction {
        if self.screen != Some(flow.screen) {
            if flow.screen == Screen::Options {
                self.options_return = if self.screen == Some(Screen::Pause) && flow.bout.is_some() {
                    Screen::Pause
                } else {
                    Screen::Title
                };
                if let Some(settings) = flow.settings {
                    self.settings = settings.clone();
                }
            }
            if let Screen::Characters(mode) = flow.screen {
                self.fighter_side = 0;
                self.pick_count = usize::from(mode != Mode::Arcade) + 1;
            }
            self.screen = Some(flow.screen);
            self.cursor = match flow.screen {
                Screen::Characters(_) => self.selected[0],
                Screen::Stages(_) => self.arena,
                _ => 0,
            };
            self.bind = None;
            self.bind_error = false;
        }
        let mut raw = std::mem::take(&mut self.raw);
        raw.viewports
            .entry(raw.viewport_id)
            .or_default()
            .native_pixels_per_point = Some(self.dpi);
        raw.screen_rect.get_or_insert_with(|| {
            Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(self.size[0] as f32, self.size[1] as f32)
                    / (self.dpi * self.ctx.zoom_factor()),
            )
        });
        let mut nav = flow.nav;
        let mut action = FrameAction::None;
        let ctx = self.ctx.clone();
        let output = ctx.run_ui(raw, |root| {
            root.input(|i| {
                use egui::Key::*;
                if self.bind.is_none() {
                    nav.up |= i.key_pressed(ArrowUp);
                    nav.down |= i.key_pressed(ArrowDown);
                    nav.left |= i.key_pressed(ArrowLeft);
                    nav.right |= i.key_pressed(ArrowRight);
                    nav.confirm |= i.key_pressed(Enter);
                }
                nav.back |= i.key_pressed(Escape);
            });
            if matches!(flow.screen, Screen::Match | Screen::Pause | Screen::Tour)
                || flow.screen == Screen::Options && self.options_return == Screen::Pause
            {
                self.draw_hud(root, flow);
                if flow.screen != Screen::Match {
                    self.training_tools(root, flow, None);
                }
            }
            match flow.screen {
                Screen::Pause => {
                    action = self.pause(root, flow, nav);
                    return;
                }
                Screen::Options => {
                    action = self.options(root, nav, flow.key_pressed, flow.bout.is_some());
                    return;
                }
                Screen::Results => {
                    action = self.results(root, flow, nav);
                    return;
                }
                _ => {}
            }
            if flow.screen == Screen::Match {
                action = self.match_actions(root, flow, nav);
                return;
            }
            if flow.screen == Screen::Tour {
                egui::Panel::bottom("attract-status")
                    .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(8))
                    .show(root, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(theme::GOLD, format!("Attract tour · Bout {}", flow.tour_segment.saturating_add(1)));
                            ui.label("CPU vs CPU · Any input returns to title");
                        });
                    });
                return;
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme::PANEL_DEEP).inner_margin(16))
                .show(root, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(flow.screen)
                        .show(ui, |ui| {
                            action = match flow.screen {
                                Screen::Characters(mode) => self.characters(ui, nav, mode),
                                Screen::Stages(mode) => self.stage_select(ui, nav, mode),
                                Screen::Wardrobe => self.wardrobe(ui, nav),
                                _ => self.menu(ui, flow, nav),
                            };
                        });
                });
        });
        if let Some(prior) = &mut self.output {
            prior.append(output);
        } else {
            self.output = Some(output);
        }
        action
    }
    fn move_cursor(&mut self, delta: i32, length: usize) {
        self.cursor = (self.cursor as i32 + delta).rem_euclid(length as i32) as usize;
    }
    fn title(ui: &mut egui::Ui, kicker: &str, title: &str) {
        ui.colored_label(theme::GOLD, kicker);
        ui.label(theme::brush_text(title, 36.0));
        ui.separator();
    }
    fn button(
        ui: &mut egui::Ui,
        label: impl Into<egui::WidgetText>,
        selected: bool,
    ) -> egui::Response {
        ui.add(
            egui::Button::new(label)
                .selected(selected)
                .min_size(Vec2::new(144.0, 32.0)),
        )
    }
    fn vertical(nav: MenuNav) -> i32 {
        i32::from(nav.down) - i32::from(nav.up)
    }
    fn horizontal(nav: MenuNav) -> i32 {
        i32::from(nav.right) - i32::from(nav.left)
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        if let Some(frame) = &mut self.output {
            frame.textures_delta.clear();
        }
    }
}
