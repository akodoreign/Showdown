//! Rokugan Showdown — U8 application layer.
//!
//! Wires the six engine crates into one playable window:
//!
//! ```text
//! InputHub ──> sim::Match (fixed 60 Hz, deterministic)
//!                 │ MatchHooks
//!                 ▼
//!           TickHooks ──> AudioEngine (via AudioMatchHooks) + HUD memory
//!                 │ AnimationController::update per fighter
//!                 ▼
//!           PoseFrame ──> skinning palette into render::FrameScene
//!                 ▼
//!           Renderer (headless target) ──read_pixels──> app composite
//!                 ▼                                    │ blit + egui Painter
//!           winit window surface <─────────────────────┘
//! ```
//!
//! Frame order per fixed tick: input poll → sim step (audio hooks fire inside)
//! → anim update. Rendering runs as fast as the window asks for frames.
//!
//! The ui crate renders from an [`rokugan_ui::AppFlow`] snapshot and reports
//! [`rokugan_ui::FrameAction`]s; [`flow::Flow`] owns the host-side screen
//! machine and [`game`] consumes the resulting effects. Settings persist as
//! serde JSON under `%LOCALAPPDATA%\RokuganShowdown\` (ADR-006 fresh saves).
//!
//! Run: `cargo run -p rokugan-app --release` (windowed) or
//! `cargo run -p rokugan-app --release -- --smoke-frames 600 --png out.png`.

pub mod cli;
pub mod composite;
pub mod encounter;
pub mod flow;
pub mod game;
pub mod headless;
pub mod hooks;
pub use runtime::preview;
pub mod runtime;
pub mod save;
pub mod setpieces;
pub mod story;
mod story_ui;
mod boss;
mod boss_visual;
#[cfg(test)]
mod tomb_qa;

pub use cli::Cli;
pub use flow::{Flow, FlowEffect};
pub use game::{Report, run_windowed};
pub use headless::{SmokeReport, run_smoke};
pub use hooks::{Counts, HudState, TickHooks};
pub use runtime::{MatchRuntime, NullInput, StartParams};
pub use save::SaveFile;

use std::path::{Path, PathBuf};

/// Repository root: `$ROKUGAN_ROOT` when set, else three levels up from this
/// crate's manifest directory (baked in at compile time) — the same fallback
/// chain `rokugan_render::repo_root` uses, resolved here so tests and the
/// executable agree without an env var.
pub fn app_root() -> Option<PathBuf> {
    if let Ok(r) = std::env::var("ROKUGAN_ROOT") {
        return Some(PathBuf::from(r));
    }
    let mut p = Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf();
    for _ in 0..3 {
        p = p.parent()?.to_path_buf();
    }
    Some(p)
}

/// Motion-pack root (the frozen JS pack; the anim crate reads its manifest).
pub fn motion_root(root: &Path) -> PathBuf {
    root.join("js").join("anim").join("local-motions-pack")
}

