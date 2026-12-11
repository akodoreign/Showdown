//! Explicit, seeded showcase. The menu-idle attract driver remains independent.
use std::path::{Path, PathBuf};

use rokugan_render::{ARENAS, arena_def};
use rokugan_sim::{
    data::ROSTER,
    rng::{Rng, next_seed},
};
use rokugan_ui::egui;
use serde::Deserialize;

use super::{Demo, PAIRS};
use crate::{Cli, preview};

mod host;
pub(in crate::game) use host::MenuShot;
mod overlay;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum Segment {
    Spotlight,
    Bout,
    Gallery,
    Menus,
    Story,
    SetPiece,
}

impl Segment {
    fn next(self) -> Self {
        match self {
            Self::Spotlight | Self::SetPiece => Self::Bout,
            Self::Bout => Self::Gallery,
            Self::Gallery => Self::Menus,
            Self::Menus => Self::Story,
            Self::Story => Self::SetPiece,
        }
    }

    fn caption(self) -> &'static str {
        match self {
            Self::Spotlight => "SPOTLIGHT",
            Self::Bout => "CPU VS CPU",
            Self::Gallery => "MOVE GALLERY",
            Self::Menus => "MENUS",
            Self::Story => "STORY",
            Self::SetPiece => "SET-PIECE GLANCE",
        }
    }
}

#[derive(Debug, Deserialize)]
struct SpotlightSpec {
    fighter: String,
    clips: Vec<String>,
    stage: String,
    note: String,
}

#[derive(Debug, Eq, PartialEq)]
struct Spotlight {
    fighter: &'static str,
    clips: Vec<String>,
    stage: &'static str,
    note: String,
}

fn load_spotlight(path: &Path, root: &Path) -> Result<Spotlight, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let spec: SpotlightSpec = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let def = ROSTER
        .iter()
        .find(|d| d.id == spec.fighter)
        .ok_or_else(|| format!("unknown fighter {:?}", spec.fighter))?;
    let stage = arena_def(&spec.stage)
        .map(|a| a.id)
        .or_else(|| {
            (spec.stage == rokugan_story::content::BOSS_STAGE)
                .then_some(rokugan_story::content::BOSS_STAGE)
        })
        .ok_or_else(|| format!("unknown stage {:?}", spec.stage))?;
    if spec.clips.is_empty() || spec.clips.len() > 64 || spec.note.trim().is_empty() {
        return Err("expected 1–64 clips and a non-empty note".into());
    }
    preview::validate_clips(root, def, &spec.clips)?;
    Ok(Spotlight {
        fighter: def.id,
        clips: spec.clips,
        stage,
        note: spec.note,
    })
}

/// Keep the deck separate from combat RNG. Seed selects both initial offsets;
/// each cycle advances them independently and gives the bout a fresh seed.
struct Schedule {
    segment: Segment,
    spotlight: Option<Spotlight>,
    pair_offset: usize,
    stage_offset: usize,
    cycle: usize,
    demo: Demo,
}

impl Schedule {
    fn new(seed: u32, spotlight: Option<Spotlight>) -> Self {
        let mut rng = Rng::new(seed);
        let pair_offset = rng.int(PAIRS.len() as u32) as usize;
        let stage_offset = rng.int(ARENAS.len() as u32) as usize;
        let demo = Demo {
            fighters: PAIRS[pair_offset],
            arena: ARENAS[stage_offset].id,
            seed: next_seed(seed),
        };
        Self {
            segment: if spotlight.is_some() {
                Segment::Spotlight
            } else {
                Segment::Bout
            },
            spotlight,
            pair_offset,
            stage_offset,
            cycle: 0,
            demo,
        }
    }

    fn advance(&mut self) {
        if self.segment == Segment::SetPiece {
            self.cycle = self.cycle.wrapping_add(1);
            let stage = (self.stage_offset
                + self.cycle % ARENAS.len()
                + (self.cycle / PAIRS.len()) % ARENAS.len())
                % ARENAS.len();
            self.demo = Demo {
                fighters: PAIRS[(self.pair_offset + self.cycle % PAIRS.len()) % PAIRS.len()],
                arena: ARENAS[stage].id,
                seed: next_seed(self.demo.seed),
            };
        }
        self.segment = self.segment.next();
    }
}

pub(in crate::game) struct Showcase {
    schedule: Schedule,
    overlay: overlay::Overlay,
    elapsed: u32,
    skip: bool,
    gallery: Option<host::Gallery>,
    set_piece: host::SetPiece,
    pub(in crate::game) portrait: Option<egui::TextureHandle>,
}

impl Showcase {
    pub(in crate::game) fn new(cli: &Cli, root: &Path, ctx: &egui::Context) -> Self {
        Self::load(cli, root, &root.join("rust/tour-spotlight.json"), ctx)
    }

    fn load(cli: &Cli, root: &Path, path: &Path, ctx: &egui::Context) -> Self {
        let spotlight = load_spotlight(path, root)
            .map_err(|e| {
                eprintln!(
                    "app: tour spotlight {}: {e}; using default order",
                    path.display()
                );
            })
            .ok();
        let status = cli
            .tour_status
            .clone()
            .unwrap_or_else(|| root.join("rust/tour-build-status.json"));
        Self::from_parts(cli.seed, spotlight, status, ctx)
    }

    fn from_parts(
        seed: u32,
        spotlight: Option<Spotlight>,
        status: PathBuf,
        ctx: &egui::Context,
    ) -> Self {
        Self {
            schedule: Schedule::new(seed, spotlight),
            overlay: overlay::Overlay::new(ctx, status),
            elapsed: 0,
            skip: false,
            gallery: None,
            set_piece: host::SetPiece::Steppe,
            portrait: None,
        }
    }

    fn move_to_next(&mut self) {
        self.schedule.advance();
        self.elapsed = 0;
        self.gallery = None;
        self.portrait = None;
    }
}
