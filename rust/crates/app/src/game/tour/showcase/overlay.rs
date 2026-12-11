//! Tour-only egui layer shared by the stock HUD, menus and staged story. It
//! never registers an egui callback or reads a status file in ordinary play.
use super::*;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub(super) struct Text {
    pub caption: String,
    pub detail: String,
    pub note: Option<String>,
    pub build: String,
    pub failure: Option<String>,
}

pub(super) struct Overlay {
    text: Arc<Mutex<Text>>,
    status: PathBuf,
    status_at: Option<u64>,
}

#[derive(Deserialize)]
struct Status {
    schema_version: u32,
    status: String,
    sha: String,
    message: String,
}

fn failure(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    let status = serde_json::from_slice::<Status>(&data).ok()?;
    (status.schema_version == 1
        && status.status == "failed"
        && matches!(status.sha.len(), 40 | 64)
        && status.sha.bytes().all(|b| b.is_ascii_hexdigit())
        && !status.message.trim().is_empty())
    .then_some(status.message)
}

impl Overlay {
    pub(super) fn new(ctx: &egui::Context, status: PathBuf) -> Self {
        let build = format!(
            "{} · {}\nBuilt {}",
            env!("ROKUGAN_TOUR_SHA"),
            env!("ROKUGAN_TOUR_SUBJECT"),
            env!("ROKUGAN_TOUR_BUILT")
        );
        let text = Arc::new(Mutex::new(Text {
            build,
            ..Text::default()
        }));
        let displayed = Arc::clone(&text);
        ctx.on_end_pass(
            "native-tour-overlay",
            Arc::new(move |ctx| paint(ctx, &displayed.lock().unwrap())),
        );
        Self {
            text,
            status,
            status_at: None,
        }
    }

    pub(super) fn update(&mut self, tick: u64, caption: &str, detail: &str, note: Option<&str>) {
        let update_status = self
            .status_at
            .is_none_or(|last| tick.saturating_sub(last) >= 60);
        let status = update_status.then(|| failure(&self.status));
        let mut text = self.text.lock().unwrap();
        if let Some(line) = status {
            self.status_at = Some(tick);
            text.failure = line;
        }
        if text.caption != caption {
            text.caption = caption.into();
        }
        if text.detail != detail {
            text.detail = detail.into();
        }
        if text.note.as_deref() != note {
            text.note = note.map(str::to_owned);
        }
    }

    #[cfg(test)]
    pub(super) fn snapshot(&self) -> Text {
        self.text.lock().unwrap().clone()
    }
}

fn paint(ctx: &egui::Context, text: &Text) {
    use egui::{Color32, FontId, Order, Pos2, Rect, vec2};
    if text.caption.is_empty() {
        return;
    }
    let p = ctx.layer_painter(egui::LayerId::new(
        Order::Tooltip,
        egui::Id::unique("native-tour-overlay"),
    ));
    let screen = ctx.content_rect();
    let max = ((screen.width() - 48.) * 0.5).clamp(80., 380.);
    let gold = Color32::from_rgb(244, 196, 107);
    let white = Color32::from_rgb(248, 239, 222);
    let dim = Color32::from_rgb(209, 192, 170);
    let cap = format!("{}   ·   Space / → Next", text.caption);
    let offset = if text.caption == "CPU VS CPU"
        || text.detail.starts_with("Tomb")
        || text.detail == "Unicorn Steppe · Persimmon"
    {
        (screen.height() * 0.16).clamp(48., 110.)
    } else {
        12.
    };
    let panels = [
        (
            false,
            [
                Some((cap.as_str(), gold, 14.)),
                Some((text.detail.as_str(), white, 13.)),
                text.note.as_deref().map(|n| (n, gold, 14.)),
            ],
        ),
        (
            true,
            [
                Some((text.build.as_str(), dim, 12.)),
                text.failure
                    .as_deref()
                    .map(|s| (s, Color32::LIGHT_RED, 13.)),
                None,
            ],
        ),
    ];
    for (right, lines) in panels {
        let galleys: Vec<_> = lines
            .into_iter()
            .flatten()
            .map(|(s, c, size)| p.layout(s.into(), FontId::proportional(size), c, max))
            .collect();
        let width = galleys.iter().map(|g| g.size().x).fold(0., f32::max);
        let height: f32 = galleys.iter().map(|g| g.size().y + 2.).sum();
        let size = vec2(width + 16., height + 12.);
        let x = if right {
            screen.right() - 12. - size.x
        } else {
            screen.left() + 12.
        };
        let pos = Pos2::new(x, screen.top() + offset);
        p.rect_filled(
            Rect::from_min_size(pos, size),
            4,
            Color32::from_black_alpha(218),
        );
        let mut at = pos + vec2(8., 6.);
        for g in galleys {
            let y = g.size().y + 2.;
            p.galley(at, g, white);
            at.y += y;
        }
    }
}
