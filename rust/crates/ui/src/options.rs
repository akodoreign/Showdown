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
impl Ui {
    pub(crate) fn options(
        &mut self,
        ui: &mut egui::Ui,
        nav: MenuNav,
        key: Option<KeyCode>,
    ) -> FrameAction {
        Self::title(ui, "PREFERENCES  /  SYSTEM", "Options");
        if let Some((side, action)) = self.bind {
            ui.heading("Press a physical key");
            if self.bind_error {
                ui.colored_label(theme::RED, "Key is reserved or already used.");
            }
            if nav.back || ui.button("Cancel binding").clicked() {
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
        let apply = FIXED + KEYS.len() * 2;
        self.move_cursor(movement, apply + 2);
        let delta = Self::horizontal(nav);
        let mut activate = |ui: &mut egui::Ui, i, label: egui::WidgetText| {
            let r = Self::button(ui, label, self.cursor == i);
            if self.cursor == i && movement != 0 {
                r.scroll_to_me(None);
            }
            if r.clicked() {
                self.cursor = i;
            }
            (
                r.clicked() || self.cursor == i && nav.confirm,
                if self.cursor == i { delta } else { 0 },
            )
        };
        ui.label("↑ ↓ Select  ·  ← → Adjust  ·  Confirm to change / bind");
        ui.heading("Video");
        let v = &mut self.settings.video;
        let (hit, d) = activate(
            ui,
            0,
            format!(
                "Display  ·  {}",
                if v.fullscreen {
                    "Fullscreen"
                } else {
                    "Windowed"
                }
            )
            .into(),
        );
        if hit || d != 0 {
            v.fullscreen = !v.fullscreen;
        }
        let (hit, d) = activate(
            ui,
            1,
            format!("Resolution  ·  {} × {}", v.resolution[0], v.resolution[1]).into(),
        );
        if hit || d != 0 {
            let i = RES.iter().position(|p| *p == v.resolution).unwrap_or(1);
            v.resolution = RES[cycle(i, d, hit, RES.len())];
        }
        let (hit, d) = activate(ui, 2, format!("VSync  ·  {}", yes(v.vsync)).into());
        if hit || d != 0 {
            v.vsync = !v.vsync;
        }
        let (hit, d) = activate(ui, 3, format!("Shadows  ·  {}", yes(v.shadows)).into());
        if hit || d != 0 {
            v.shadows = !v.shadows;
        }
        let (hit, d) = activate(ui, 4, format!("Screen flash  ·  {}", yes(v.screen_flash)).into());
        if hit || d != 0 {
            v.screen_flash = !v.screen_flash;
        }
        ui.heading("Audio");
        let a = &mut self.settings.audio;
        for (i, (name, value)) in [
            ("Music", &mut a.music),
            ("Effects", &mut a.sfx),
            ("Voice", &mut a.voice),
            ("Interface", &mut a.ui),
        ]
        .into_iter()
        .enumerate()
        {
            let (hit, d) = activate(
                ui,
                i + 5,
                format!("{name}  ·  {:.0}%", *value * 100.).into(),
            );
            if hit || d != 0 {
                *value = if hit && d == 0 && *value >= 0.999 {
                    0.0
                } else {
                    (*value + (if d == 0 { 1 } else { d }) as f32 * 0.05).clamp(0.0, 1.0)
                };
            }
        }
        let (hit, d) = activate(
            ui,
            9,
            format!("Voice language  ·  {:?}", a.voice_lang).into(),
        );
        if hit || d != 0 {
            let langs = [VoiceLang::Ja, VoiceLang::En, VoiceLang::Off];
            let i = langs.iter().position(|x| *x == a.voice_lang).unwrap_or(0);
            a.voice_lang = langs[cycle(i, d, hit, 3)];
        }
        ui.heading("Input");
        let input = &mut self.settings.input;
        let (hit, d) = activate(
            ui,
            10,
            format!("Pad preset  ·  {:?}", input.pad_preset).into(),
        );
        if hit || d != 0 {
            let presets = [PadPreset::Modern, PadPreset::Classic, PadPreset::Custom];
            let i = presets
                .iter()
                .position(|x| *x == input.pad_preset)
                .unwrap_or(0);
            input.pad_preset =
                presets[cycle(i, d, hit, if input.custom_pad.is_some() { 3 } else { 2 })];
        }
        let (hit, _) = activate(ui, 11, "Reset keyboard bindings".into());
        if hit {
            input.keys_p1.clear();
            input.keys_p2.clear();
        }
        let resolved = input.resolve();
        for side in 0..2 {
            ui.label(if side == 0 {
                "PLAYER ONE"
            } else {
                "PLAYER TWO"
            });
            for (i, (key, label)) in KEYS.iter().enumerate() {
                let keys = resolved.keys[side].codes(*key);
                if activate(
                    ui,
                    FIXED + side * KEYS.len() + i,
                    format!("{label}  ·  {keys:?}").into(),
                )
                .0
                {
                    self.bind = Some((side, *key));
                    self.bind_error = false;
                }
            }
        }
        if activate(ui, apply, "Apply settings".into()).0 {
            return FrameAction::ApplySettings(Box::new(self.settings.clone()));
        }
        if activate(ui, apply + 1, "Back".into()).0 {
            return FrameAction::Navigate(self.options_return);
        }
        FrameAction::None
    }
}
fn yes(value: bool) -> &'static str {
    if value { "On" } else { "Off" }
}
fn cycle(i: usize, d: i32, hit: bool, n: usize) -> usize {
    (i as i32 + if d == 0 { i32::from(hit) } else { d }).rem_euclid(n as i32) as usize
}
