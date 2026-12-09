//! The story data model: everything the app renders or steps through, serde-serializable
//! and versioned. Spec: docs/story-mode/00-overview.md ("The scene model").
//!
//! Where the spec is silent this crate decides sensibly; every such decision is marked
//! DECISION and repeated in the module report.

use serde::Serialize;

/// Schema version of everything in this crate's data (story content, shots, saves share it).
/// Bump on any incompatible change; loaders MUST reject older versions (ADR-006: fresh saves,
/// no migration tooling).
pub const SCHEMA_VERSION: u32 = 1;

/// A fighter id that exists in the sim roster (`rokugan_sim::data::ROSTER`). Validated at
/// test/validate time — this crate never fabricates ids.
pub type FighterId = &'static str;

// ---------------------------------------------------------------------------
// speakers & lines
// ---------------------------------------------------------------------------

/// Who speaks a dialogue line. Fighters resolve to portrait + voice assets when present;
/// NPCs (Norie, the Commander, ...) have no bust yet and fall back to the app default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Speaker {
    /// A roster fighter id (playable or boss-only). `"iuchiban"` is the Heartless himself
    /// (a.k.a. Lord Kamen pre-reveal) — never playable, only scripted.
    Fighter(FighterId),
    /// A named non-roster character, e.g. "Norie", "Commander", "Old woman".
    Npc(&'static str),
    /// Voice-over / narration card.
    Narrator,
}

impl Speaker {
    /// The fighter id this speaker resolves to, if any (for portrait/voice lookups).
    pub fn fighter_id(self) -> Option<FighterId> {
        match self {
            Self::Fighter(id) => Some(id),
            _ => None,
        }
    }

    /// Display name: roster names for fighters, the raw npc string otherwise. Iuchiban is not in
    /// the sim roster (non-playable everywhere), so he gets his story-side titles here.
    pub fn display_name(self) -> String {
        match self {
            Self::Fighter(crate::roster::IUCHIBAN_ID) => "Lord Kamen".to_string(),
            Self::Fighter(id) => rokugan_sim::data::fighter_def(id).name.to_string(),
            Self::Npc(name) => name.to_string(),
            Self::Narrator => "—".to_string(),
        }
    }
}

/// Pacing hint for one line. The spec calls out `Slow` explicitly for the P6 box exchange;
/// everything else is normal speed with an optional extra hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Pace {
    Normal,
    /// "Play the line slower; the crowd goes quiet." (P6) — app doubles the dwell time.
    Slow,
}

/// Camera cue for a staged beat. The talk default is two-shot → singles on each line →
/// back to two-shot (01-bracket-and-match-talks.md); specials below override per line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CameraCue {
    /// Both fighters in frame (talk default; also "back to the two-shot" after singles).
    TwoShot,
    /// Cut to the current speaker alone.
    Single,
    /// Tight on face/mask/props.
    CloseUp,
    /// Slow push toward the subject (reveal moments, e.g. P3's Iron Box beat).
    PushIn,
    /// Wide establishing reveal (arena, hall, crowd).
    WideReveal,
    /// Hard camera nudge on the true-form landing (02-iuchiban.md step 5).
    HardNudge,
    /// Shadow figure leads the speaker by exactly 1 frame (P19 staging note).
    ShadowLeadOneFrame,
}

/// One dialogue line inside a talk or scene.
///
/// Box limit: the spec caps lines at ~90 chars ("Max ~90 characters per line"). Source bullets
/// longer than that are split across consecutive `Line`s of the same speaker (wording kept
/// verbatim); `validate` enforces `MAX_LINE_CHARS`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Line {
    pub speaker: Speaker,
    /// Dialogue text. Never longer than `MAX_LINE_CHARS` (validate-enforced).
    pub text: &'static str,
    /// Gesture/animation cue — a roster anim id (`sheathe`, `roar`, `pray`, ...) or a talk
    /// gesture from `TALK_GESTURES`. Shown as "[anim]" staging while the line plays.
    pub anim: Option<&'static str>,
    /// Bust expression when a portrait is shown ("neutral" | "happy" | "angry" | "hurt" |
    /// "determined" — the five moods in assets/busts/<id>/). None = app picks a default.
    pub portrait: Option<&'static str>,
    pub camera: Option<CameraCue>,
    /// Extra dwell after the line (frames), on top of text-length pacing.
    pub wait_frames: Option<u32>,
    pub pace: Pace,
    /// Free-form staging note carried through from the spec ("masks_down_fast",
    /// "shadow_lead_1f", ...). Informational for the app; never required to render.
    pub staging: Option<&'static str>,
}

/// Max dialogue-box characters enforced by `validate` (spec: ~90).
pub const MAX_LINE_CHARS: usize = 100;

/// Bust expressions that exist under assets/busts/<id>/.
pub const PORTRAITS: [&str; 5] = ["angry", "determined", "happy", "hurt", "neutral"];

// ---------------------------------------------------------------------------
// scenes & beats
// ---------------------------------------------------------------------------

/// Where a staged scene takes place. `stage` names an arena/stage id from
/// assets/stages/stages.json when the scene is (backdropped by) a real stage; narrative
/// interiors that have no stage yet carry `location` instead.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SceneLoc {
    /// Stage id (validate checks it against stages.json when the caller supplies the list).
    pub stage: Option<&'static str>,
    /// Human-readable location for interiors/backdrops without a stage asset.
    pub location: Option<&'static str>,
}

impl SceneLoc {
    pub const fn new(stage: Option<&'static str>, location: Option<&'static str>) -> Self {
        Self { stage, location }
    }
}

/// What kind of scene this is — drives app flow (prologue before the bracket screen,
/// meanwhile cutaways between matches, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SceneKind {
    Prologue,
    /// The 6–8s "meanwhile" cutaway of an AI match (01: the loser's mask drops into a box).
    Meanwhile,
    Beat1,
    Beat2,
    /// Lord Kamen unmasks + winner reveal line (per-fighter; shared staging in content).
    Reveal,
    BossIntro,
    Ending,
}

/// One beat of a scene. Beats are rendered in order; the app may skip all of them at once
/// (hold confirm — spec: every scene is skippable).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Beat {
    /// A spoken line (dialogue box + optional portrait/anim/camera staging).
    Line(Line),
    /// Stage direction: in-engine action with no dialogue ("The mist turns toward the door."),
    /// shown as an italic caption while the animation plays.
    Direction(&'static str),
    /// A Wan 2.2 lore clip (image-to-video, ~5s). Rendered LATER on a shared GPU via
    /// C:\AI\wan-batch — see `wan.rs` for the shot list. `clip` is the shot name; when the
    /// clip file is absent the app MUST fall back to the still image + caption (never block).
    WanClip { clip: &'static str },
    /// A title/end card ("The Iron Box goes north. Continue in Traveler."). Full-screen text,
    /// no 90-char cap (cards are not dialogue boxes).
    Card(&'static str),
    /// Fire an sfx/voice event by name (app maps to assets/sfx, assets/voice).
    Sfx(&'static str),
}

/// A staged scene: prologues, beats, reveals, endings. Declarative script data — the app and
/// rokugan-scene/anim do the staging from these beats (in-engine fighters use existing rigs;
/// lore panels hold Wan clips).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    /// Unique id, e.g. "mitsue.prologue", "yosai.ending".
    pub id: &'static str,
    pub kind: SceneKind,
    pub loc: SceneLoc,
    pub beats: Vec<Beat>,
}

// ---------------------------------------------------------------------------
// match talks
// ---------------------------------------------------------------------------

/// The standard talk staging plan (01-bracket-and-match-talks.md): masks lift, two-shot →
/// singles on each line → back to two-shot; the loser lifts first and slower.
pub const TALK_CAMERA_PLAN: &str =
    "masks_lift; two_shot -> single per line -> two_shot; loser lifts first, slower";

/// How a talk deviates from the base rules in specific runs (spec: P3 has a Mitsue-run extra
/// line; P6 restricts itself to two lines inside meanwhile cutaways).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum TalkVariant {
    /// Extra line shown when `run` fights this talk (index = insert AFTER that 0-based line).
    RunExtraLine { run: FighterId, after_line: usize, line: Line },
    /// In meanwhile cutaways only these 0-based lines play, plus the winner's win line.
    CutawaySubset { lines: Vec<usize> },
}

/// A pre-fight match talk between two specific fighters (id "P1".."P20"). Lines are written
/// with masks OFF (both fighters lift their masks — spec); `[anim]` markers name gestures.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MatchTalk {
    pub id: &'static str,
    /// The two fighters this talk belongs to (order as written in the spec table).
    pub pair: [FighterId; 2],
    /// Human title used by the bracket UI ("Crab scout and her old Wall veteran").
    pub title: &'static str,
    pub lines: Vec<Line>,
    /// Win line per side — shown to the WINNER only. Index with `winner_side(talk)`.
    pub win_lines: [(&'static str, &'static str); 2],
    /// Staging plan note (TALK_CAMERA_PLAN unless the talk overrides it).
    pub camera_plan: &'static str,
    pub variant: Option<TalkVariant>,
}

impl MatchTalk {
    /// True when `a`/`b` (either order) are this talk's fighters.
    pub fn matches(&self, a: FighterId, b: FighterId) -> bool {
        (self.pair[0] == a && self.pair[1] == b) || (self.pair[0] == b && self.pair[1] == a)
    }

    /// The win line for the fighter that won the pre-fight exchange, or None when neither
    /// side is in this talk's pair.
    pub fn win_line_for(&self, winner: FighterId) -> Option<&'static str> {
        self.win_lines
            .iter()
            .find(|(id, _)| *id == winner)
            .map(|(_, line)| *line)
    }

    /// The lines that play in a meanwhile cutaway for this talk (full set when no variant).
    pub fn cutaway_lines<'a>(&'a self) -> Vec<&'a Line> {
        match &self.variant {
            Some(TalkVariant::CutawaySubset { lines }) => {
                lines.iter().filter_map(|i| self.lines.get(*i)).collect()
            }
            _ => self.lines.iter().collect(),
        }
    }
}

// ---------------------------------------------------------------------------
// helpers shared by the data modules
// ---------------------------------------------------------------------------

/// Build a `Line` with every optional field at its default (content readability).
pub const fn line(speaker: Speaker, text: &'static str) -> Line {
    Line {
        speaker,
        text,
        anim: None,
        portrait: None,
        camera: None,
        wait_frames: None,
        pace: Pace::Normal,
        staging: None,
    }
}

impl Line {
    /// Set the animation cue (builder).
    #[must_use]
    pub const fn with_anim(mut self, anim: &'static str) -> Self {
        self.anim = Some(anim);
        self
    }
    /// Set the bust expression (builder).
    #[must_use]
    pub const fn with_portrait(mut self, portrait: &'static str) -> Self {
        self.portrait = Some(portrait);
        self
    }
    /// Set the camera cue (builder).
    #[must_use]
    pub const fn with_camera(mut self, camera: CameraCue) -> Self {
        self.camera = Some(camera);
        self
    }
    /// Set the pacing (builder).
    #[must_use]
    pub const fn with_pace(mut self, pace: Pace) -> Self {
        self.pace = pace;
        self
    }
    /// Attach a staging note (builder).
    #[must_use]
    pub const fn with_staging(mut self, staging: &'static str) -> Self {
        self.staging = Some(staging);
        self
    }
    /// Set extra dwell frames (builder).
    #[must_use]
    pub const fn with_wait(mut self, frames: u32) -> Self {
        self.wait_frames = Some(frames);
        self
    }
}

/// Build a `Beat::Line` — the same line builder, wrapped for scene beat lists (content modules
/// use this because scene beats mix lines with directions and Wan clips; talks keep `line()`).
pub const fn beat(speaker: Speaker, text: &'static str) -> Beat {
    Beat::Line(line(speaker, text))
}

impl Beat {
    /// Builder passthroughs onto the wrapped `Line`. Non-line beats pass through unchanged
    /// (content only chains these on `beat(...)`).
    #[must_use]
    pub const fn with_anim(self, anim: &'static str) -> Self {
        match self {
            Beat::Line(l) => Beat::Line(l.with_anim(anim)),
            b => b,
        }
    }
    #[must_use]
    pub const fn with_portrait(self, portrait: &'static str) -> Self {
        match self {
            Beat::Line(l) => Beat::Line(l.with_portrait(portrait)),
            b => b,
        }
    }
    #[must_use]
    pub const fn with_camera(self, camera: CameraCue) -> Self {
        match self {
            Beat::Line(l) => Beat::Line(l.with_camera(camera)),
            b => b,
        }
    }
    #[must_use]
    pub const fn with_pace(self, pace: Pace) -> Self {
        match self {
            Beat::Line(l) => Beat::Line(l.with_pace(pace)),
            b => b,
        }
    }
    #[must_use]
    pub const fn with_staging(self, staging: &'static str) -> Self {
        match self {
            Beat::Line(l) => Beat::Line(l.with_staging(staging)),
            b => b,
        }
    }
    #[must_use]
    pub const fn with_wait(self, frames: u32) -> Self {
        match self {
            Beat::Line(l) => Beat::Line(l.with_wait(frames)),
            b => b,
        }
    }
}

/// Speaker shorthand.
pub const fn f(id: &'static str) -> Speaker {
    Speaker::Fighter(id)
}
/// NPC speaker shorthand.
pub const fn npc(name: &'static str) -> Speaker {
    Speaker::Npc(name)
}