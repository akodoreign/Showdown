//! `rokugan-story` — U8 story mode content and logic for Rokugan Showdown.
//!
//! Spec: `rust/docs/story-mode/` (00-overview, 01-bracket-and-match-talks, 02-iuchiban,
//! 03-lore-reference, fighters/*) + `rust/MAP-u8-story.md`. Traveler repo docs are the lore
//! reference (read-only); tie-ins used here were verified against them (Iron Box carried by
//! Shosuro Mitsue under Norie; destruction at Tamori's Furnace hands off to Traveler's
//! crossroads — `docs/story/02-travelers.md`, `03-crossroads-and-finale.md`,
//! `05-chapter-outlines.md` Scorpion Ch4 "The Eve").
//!
//! # What this crate is
//!
//! Pure data + pure logic. No GPU, no window, no I/O beyond the optional asset checks in
//! [`validate`]. The app (`rokugan-app`, another unit) consumes:
//!
//! - [`roster`] — the 10 playable fighters; boss-only exclusions; Iuchiban is nowhere near any
//!   player-facing list (he is not even in the sim roster).
//! - [`content`] — ten chapters (prologue / beat1 / beat2 / reveal / ending), one per fighter,
//!   with stage choices; Mitsue carries the TRUE ending, Yosai the BAD ending.
//! - [`talks`] — all 20 pre-fight match talks keyed by pair, with win lines and run variants.
//! - [`bracket`] — the 10 fixed 8-fighter brackets + the run sequence the app steps through.
//! - [`iuchiban`] — boss data + [`iuchiban::PhaseMachine`]: deterministic, sim-state-driven morph
//!   phases (shared HP pool, reverse-order stolen faces, mirror of the player, true form with a
//!   stolen-special rotation) emitting events the app/audio/ui render. No RNG anywhere in it.
//! - [`wan`] — the Wan 2.2 lore-clip shot lists as data (`data/wan_shots.json`), rendered later
//!   on the shared GPU; every clip is optional with a documented fallback.
//! - [`progress`] — versioned serde JSON saves with ADR-006 fresh-save semantics and the spec's
//!   unlock rules (3-run Box hint, credits only via Mitsue's true ending, Tomb stage unlock).
//! - [`validate`] — one-call whole-crate consistency check the app/CI can run at startup.
//!
//! # Decisions where the spec is silent (all marked DECISION in-module)
//!
//! 1. Shared HP pool = 1600 (~1.6x the 1000 baseline fighter). (`iuchiban`)
//! 2. Phase-1 "after each knockdown" counts knockdowns the BOSS lands, not ones he receives.
//! 3. After the third stolen face, phase-1 cycling wraps back to the first. (`iuchiban`)
//! 4. Threshold boundaries: masks while hp% > 60, mirror while > 30, true form at <= 30; phases
//!    never regress. (`iuchiban`)
//! 5. Telegraph completion additionally requires a clean state (no combo on the boss, boss not in
//!    hitstun/down) so a def swap can never land mid-combo. (`iuchiban`)
//! 6. Signature stolen special per fighter is curated (one recognizable offensive move each).
//! 7. Bracket matches all use `scorpion_rooftops` (the tournament's one venue: Ryoko Owari);
//!    the Iuchiban fight and Mitsue's inner hall use `tomb_of_iuchiban`; prologues/ends use home
//!    stages where the scene is clearly there. (`content`)
//! 8. Dialogue lines are split at sentence/(beat) boundaries to respect the ~90-char box cap;
//!    wording stays verbatim. (`model::MAX_LINE_CHARS`, validate-enforced)
//! 9. Wan shot start frames are TBD data (`image_todo` notes with candidate sources); nothing is
//!    rendered here — the GPU belongs to the user's batch runs. (`wan`)
//! 10. Yosai's clear counts as a generic story clear (Tomb unlock, 3-run hint progress) but
//!     unlocks nothing special, per the spec's "unlocks nothing" note. (`progress`)

pub mod bracket;
pub mod content;
pub mod iuchiban;
pub mod model;
pub mod progress;
pub mod roster;
pub mod talks;
pub mod validate;
pub mod wan;

pub use content::{Chapter, EndingKind};
pub use model::{Beat, Line, MatchTalk, Scene, SCHEMA_VERSION, Speaker};

/// Crate-level schema stamp (single source: [`SCHEMA_VERSION`]).
pub const fn schema_version() -> u32 {
    SCHEMA_VERSION
}
