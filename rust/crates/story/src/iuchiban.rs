//! Iuchiban the Heartless — final boss DATA plus a deterministic morph/phase machine.
//! Spec: docs/story-mode/02-iuchiban.md (+ 03-lore-reference.md, fighters/mitsue.md,
//! fighters/yosai.md). Non-playable everywhere: he is NOT in the sim roster and never enters
//! select/arcade lists; everything here is story-side data the app drives.
//!
//! Fight shape (spec): one shared health bar (~1.6x a normal fighter) across all forms.
//! - Phase 1 "the masks" (100% -> 60%): he fights as the three opponents the player beat, in
//!   REVERSE order (Final opponent first, Quarterfinal opponent last), switching every ~12 s or
//!   after each knockdown, wearing that fighter's full moveset + red tint + cracked mask.
//! - Phase 2 "the mirror" (60% -> 30%): he becomes the player's own fighter, palette inverted,
//!   cracked mask; taunt on entering ("Let us see who wears you better." + Mitsue/Yosai variants).
//! - Phase 3 "the true form" (30% -> 0): patron's robes, blank lacquer face, red mist. Steals one
//!   signature special each from the WHOLE run's eliminated fighters (rotating), plus his own
//!   three moves: Heartless Grasp, Blood Script, Box of Faces.
//! - Morph telegraph (fairness rule): every form change has a 30-frame tell (mask cracks, red
//!   flash, hard camera nudge — events below); invulnerable during it; cannot attack for 10
//!   frames after; morphs never happen mid-combo against him.
//! - Determinism: form order and morph timing are driven ONLY from sim state (timer, health,
//!   knockdown count). This machine holds no RNG of any kind.

use serde::Serialize;

use crate::bracket::BracketRun;
use crate::model::{Beat, CameraCue, FighterId, Line, Speaker, beat, f, line};

// ---------------------------------------------------------------------------
// constants (spec values)
// ---------------------------------------------------------------------------

/// Shared health pool for the whole fight. Spec: "about 1.6x a normal fighter's". Normal
/// fighters sit at 950-1060 hp; DECISION: pool = 1600 (1.6 x the 1000 baseline). The app keeps
/// this on the boss side across form swaps (spec implementation note: swap the active fighter
/// definition while keeping shared health, position and meter).
pub const SHARED_HP_POOL: f64 = 1600.0;

/// Morph telegraph length in frames (mask crack + red flash + hard camera nudge).
pub const TELEGRAPH_FRAMES: u64 = 30;

/// After a morph completes, the boss cannot attack for this many frames.
pub const POST_MORPH_LOCKOUT_FRAMES: u64 = 10;

/// Phase-1 form switching cadence: ~12 s at 60 fps.
pub const PHASE1_SWITCH_FRAMES: u64 = 720;

/// hp fraction thresholds (spec ranges "100% -> 60%", "60% -> 30%", "30% -> 0"). DECISION on
/// boundaries: masks while frac > 0.60, mirror while 0.30 < frac <= 0.60, true form at
/// frac <= 0.30 — a threshold is crossed when health DROPS TO OR BELOW it. Phases never regress
/// (hp cannot rise in the sim; if it ever did, the machine ignores it).
pub const MIRROR_THRESHOLD: f64 = 0.60;
pub const TRUE_FORM_THRESHOLD: f64 = 0.30;

// ---------------------------------------------------------------------------
// forms & phases
// ---------------------------------------------------------------------------

/// Which body/moveset Iuchiban is wearing right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ActiveForm {
    /// A beaten roster fighter: that fighter's full moveset/model, red-tinted, cracked
    /// tournament mask on the face (phase 1).
    Stolen { fighter: FighterId },
    /// The player's own fighter: mirror match, inverted palette, cracked mask (phase 2).
    Mirror,
    /// The true form: tall shape in the patron's robes, blank lacquer face, red mist (phase 3).
    TrueForm,
}

/// The three boss phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum BossPhase {
    Masks,
    Mirror,
    TrueForm,
}

impl ActiveForm {
    /// The roster fighter whose moveset/model this form wears, when it is a roster body.
    pub fn fighter_id(self) -> Option<FighterId> {
        match self {
            Self::Stolen { fighter } => Some(fighter),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// setup (per run) & stolen-move data
// ---------------------------------------------------------------------------

/// Everything the phase machine needs about ONE run. Built from the fixed bracket.
#[derive(Debug, Clone)]
pub struct BossSetup {
    /// The player's fighter (phase 2 mirrors them).
    pub player: FighterId,
    /// The three opponents the player beat, in defeat order [QF, SF, Final].
    pub defeated: [FighterId; 3],
    /// Every entrant eliminated across the canonical run (7 fighters, deterministic order):
    /// the stolen-special pool for the true form.
    pub eliminated: Vec<FighterId>,
}

impl BossSetup {
    /// Build from a fixed bracket run.
    pub fn for_run(run: &BracketRun) -> Self {
        let path = run.player_path();
        Self {
            player: run.player,
            defeated: [path[0].0, path[1].0, path[2].0],
            eliminated: run.eliminated(),
        }
    }

    /// Phase-1 mask forms in fight order: reverse of the defeat path (Final opponent first,
    /// Quarterfinal opponent last — spec).
    pub fn mask_forms(&self) -> [FighterId; 3] {
        [self.defeated[2], self.defeated[1], self.defeated[0]]
    }
}

/// One stolen special in the true form's rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StolenSpecial {
    /// The eliminated fighter it was taken from.
    pub source: FighterId,
    /// Special id on that fighter's sim data (validated against crates/sim).
    pub id: &'static str,
    /// Display name from sim data.
    pub name: &'static str,
}

/// Curated "signature special" per playable fighter — the one move Iuchiban steals from them.
/// DECISION: spec says "signature specials ... (one special each, rotating)" without naming
/// them; these picks are each fighter's most recognizable offensive special. `validate` checks
/// every id exists on that fighter in sim data.
pub const SIGNATURE_SPECIALS: [(&str, &str); 10] = [
    ("natsuko", "spearthrow"),   // Hiruma Spear Throw — the Wall scout's signature
    ("sachiko", "tetsubocrush"), // the tetsubo has a plan too
    ("rensei", "iaistrike"),     // Iaijutsu: one cut
    ("gendo", "deduce"),         // the magistrate deduces
    ("shizue", "lioncharge"),    // Akodo charge
    ("haruki", "tempest"),       // Phoenix storm magic
    ("mitsue", "vanish"),        // she vanishes mid-talk (P13)
    ("tamotsu", "horsearcher"),  // mounted archer — Persimmon
    ("sayo", "wolfsbite"),       // her hardest hitter
    ("yosai", "dragonbreath"),   // fire breath
];

/// Resolve the stolen-special pool for a set of eliminated fighters (order preserved, one per
/// fighter). Panics only on unknown ids — validate/tests guarantee the data is sound first.
pub fn stolen_pool(eliminated: &[FighterId]) -> Vec<StolenSpecial> {
    eliminated
        .iter()
        .map(|&src| {
            let def = rokugan_sim::data::fighter_def(src);
            let (_, sid) = SIGNATURE_SPECIALS
                .iter()
                .find(|(f, _)| *f == src)
                .unwrap_or_else(|| panic!("no signature special curated for {src}"));
            let sp = def
                .specials
                .iter()
                .find(|s| s.id == *sid)
                .unwrap_or_else(|| panic!("{src} has no special {sid} in sim data"));
            StolenSpecial { source: src, id: sp.id, name: sp.name }
        })
        .collect()
}

/// Iuchiban's own three true-form moves. DECISION: the sim roster does not (and must not) carry
/// him, so these are story-side move DESCRIPTIONS for the app/future sim work to wire; kinds map
/// onto the sim's vocabulary (command grab / projectile / super).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BossMove {
    pub id: &'static str,
    pub name: &'static str,
    /// "command_grab" | "projectile" | "super" (sim mv_type vocabulary).
    pub kind: &'static str,
    pub desc: &'static str,
}

/// Heartless Grasp — command grab that steals the player's super meter.
pub const HEARTLESS_GRASP: BossMove = BossMove {
    id: "heartless_grasp",
    name: "Heartless Grasp",
    kind: "command_grab",
    desc: "Command grab: steals the player's super meter (rage) on connect.",
};

/// Blood Script — floor-hugging red-kanji projectile.
pub const BLOOD_SCRIPT: BossMove = BossMove {
    id: "blood_script",
    name: "Blood Script",
    kind: "projectile",
    desc: "A line of red kanji that travels along the floor.",
};

/// Box of Faces — super; masks orbit and strike in sequence.
pub const BOX_OF_FACES: BossMove = BossMove {
    id: "box_of_faces",
    name: "Box of Faces",
    kind: "super",
    desc: "Masks orbit and strike in sequence; each mask hit uses a different fighter's hit sound.",
};

/// His three signature moves, true-form phase.
pub const BOSS_MOVES: [BossMove; 3] = [HEARTLESS_GRASP, BLOOD_SCRIPT, BOX_OF_FACES];

// ---------------------------------------------------------------------------
// events (app/audio/ui consume these)
// ---------------------------------------------------------------------------

/// Emitted by [`PhaseMachine::tick`], in order. The app maps them to presentation:
/// - `TelegraphStart`: mask crack + red flash + hard camera nudge; boss invulnerable until the
///   matching `MorphComplete`.
/// - `MorphComplete`: swap the boss side's active fighter definition HERE (spec implementation
///   note: keep shared health/position/meter); boss cannot attack for 10 frames.
/// - `PhaseEnter`: phase boundary crossed (after the morph lands).
/// - `MirrorTaunt`: phase-2 entry lines, per-player variants (mitsue/yosai have written ones).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum BossEvent {
    TelegraphStart { to: ActiveForm, frames: u64 },
    MorphComplete { from: ActiveForm, to: ActiveForm },
    PhaseEnter { phase: BossPhase },
    MirrorTaunt(Vec<Line>),
}

// ---------------------------------------------------------------------------
// the phase machine
// ---------------------------------------------------------------------------

/// One frame of boss-side sim state, supplied by the app/harness each tick. Everything here is
/// derived from `rokugan_sim` match state — the machine itself owns no randomness.
#[derive(Debug, Clone, Copy)]
pub struct BossFrame {
    /// Shared pool current hp.
    pub hp: f64,
    /// Shared pool max (use [`SHARED_HP_POOL`]).
    pub max_hp: f64,
    /// Monotonic frame counter for the fight.
    pub frame: u64,
    /// Cumulative knockdowns the BOSS has scored on the player (monotonic). DECISION: spec's
    /// "after each knockdown" counts knockdowns HE lands — a knockdown he receives is the
    /// player's reward and must not shuffle his face.
    pub knockdowns_scored_by_boss: u32,
    /// The player's current combo hit counter against the boss (sim `Match.combo[player_side]`).
    /// Morphs are deferred while this is > 0 or while the boss is busy (mid-combo rule).
    pub combo_on_boss: f64,
    /// Boss is in Hitstun/Knockdown/Down/Getup/Stunned — cannot morph or be swapped right now.
    pub boss_busy: bool,
}

#[derive(Debug, Clone, Copy)]
struct Pending {
    to: ActiveForm,
    start_frame: u64,
}

/// The deterministic phase machine. Pure over its input stream: same setup + same frame
/// sequence => same event sequence, always (no RNG fields exist).
#[derive(Debug, Clone)]
pub struct PhaseMachine {
    setup: BossSetup,
    mask_forms: [FighterId; 3],
    stolen_pool: Vec<StolenSpecial>,
    phase: BossPhase,
    active: ActiveForm,
    /// Index into `mask_forms` (phase-1 cycling position).
    form_index: usize,
    pending: Option<Pending>,
    /// Boss may not attack before this frame (telegraph + 10-frame post-morph lockout).
    lockout_until: u64,
    last_knockdowns: u32,
    form_start_frame: u64,
    frame_base: Option<u64>,
}

impl PhaseMachine {
    /// Start a fight. The boss spawns already wearing the FINAL opponent's face (reverse order).
    pub fn new(setup: BossSetup) -> Self {
        let mask_forms = setup.mask_forms();
        let stolen_pool = stolen_pool(&setup.eliminated);
        Self {
            setup,
            mask_forms,
            stolen_pool,
            phase: BossPhase::Masks,
            active: ActiveForm::Stolen { fighter: mask_forms[0] },
            form_index: 0,
            pending: None,
            lockout_until: 0,
            last_knockdowns: 0,
            form_start_frame: 0,
            frame_base: None,
        }
    }

    pub fn setup(&self) -> &BossSetup {
        &self.setup
    }
    pub fn phase(&self) -> BossPhase {
        self.phase
    }
    pub fn active_form(&self) -> ActiveForm {
        self.active
    }
    /// True while a morph telegraph is playing — the app renders mask-crack + red flash + camera
    /// nudge and treats the boss as invulnerable.
    pub fn is_telegraphing(&self) -> bool {
        self.pending.is_some()
    }
    /// Frames left in the current telegraph (None when not telegraphing).
    pub fn telegraph_remaining(&self, frame: u64) -> Option<u64> {
        let p = self.pending?;
        Some(p.start_frame + TELEGRAPH_FRAMES.saturating_sub(frame))
    }
    /// True during a telegraph or the 10-frame post-morph lockout: the boss cannot attack.
    pub fn can_act(&self, frame: u64) -> bool {
        self.pending.is_none() && frame >= self.lockout_until
    }
    /// The stolen-special rotation for the true form: one special per eliminated fighter in
    /// elimination order, cycling. `call` = how many stolen specials used so far (app counts).
    pub fn next_stolen_special(&self, call: u64) -> Option<&StolenSpecial> {
        if self.stolen_pool.is_empty() {
            None
        } else {
            Some(&self.stolen_pool[(call as usize) % self.stolen_pool.len()])
        }
    }

    /// Advance one frame. Returns every event that fires on this frame, in order. The machine
    /// READS sim state only — it never mutates the match; def swaps happen in the app between
    /// frames at `MorphComplete` (gated to neutral by the combo/busy rules below).
    pub fn tick(&mut self, bf: &BossFrame) -> Vec<BossEvent> {
        let mut events: Vec<BossEvent> = Vec::new();

        // First frame: anchor the timer/knockdown baseline.
        if self.frame_base.is_none() {
            self.frame_base = Some(bf.frame);
            self.form_start_frame = bf.frame;
            self.last_knockdowns = bf.knockdowns_scored_by_boss;
        }

        // 1) Resolve a pending telegraph. While one is playing the machine is frozen (boss
        //    invulnerable, no new morph starts). Completion needs the full 30 frames AND a
        //    clean state (no player combo on him, boss not in hitstun/down): the def swap must
        //    never land mid-combo — spec fairness rule covers the whole morph window.
        if let Some(p) = self.pending {
            let elapsed = bf.frame >= p.start_frame + TELEGRAPH_FRAMES;
            let clean = bf.combo_on_boss == 0.0 && !bf.boss_busy;
            if elapsed && clean {
                self.pending = None;
                let from = self.active;
                self.active = p.to;
                self.lockout_until = bf.frame + POST_MORPH_LOCKOUT_FRAMES;
                self.form_start_frame = bf.frame;
                // Re-sync the knockdown baseline: a knockdown landed during the telegraph does
                // not queue an immediate second morph.
                self.last_knockdowns = bf.knockdowns_scored_by_boss;
                events.push(BossEvent::MorphComplete { from, to: p.to });
                match p.to {
                    ActiveForm::Mirror => {
                        self.phase = BossPhase::Mirror;
                        events.push(BossEvent::PhaseEnter { phase: BossPhase::Mirror });
                        events.push(BossEvent::MirrorTaunt(mirror_taunt(self.setup.player)));
                    }
                    ActiveForm::TrueForm => {
                        self.phase = BossPhase::TrueForm;
                        events.push(BossEvent::PhaseEnter { phase: BossPhase::TrueForm });
                    }
                    ActiveForm::Stolen { fighter } => {
                        // Phase-1 face cycle within the masks phase.
                        if let Some(i) = self.mask_forms.iter().position(|&m| m == fighter) {
                            self.form_index = i;
                        }
                    }
                }
            } else {
                return events; // frozen mid-tell
            }
        }

        // 2) Phase-threshold transitions (downward only). A threshold morph also gets the full
        //    30-frame tell — "every form change has a 30-frame tell".
        let frac = if bf.max_hp > 0.0 { bf.hp / bf.max_hp } else { 1.0 };
        let target = if frac > MIRROR_THRESHOLD {
            BossPhase::Masks
        } else if frac > TRUE_FORM_THRESHOLD {
            BossPhase::Mirror
        } else {
            BossPhase::TrueForm
        };
        if target > self.phase && self.pending.is_none() {
            let to = match target {
                BossPhase::Mirror => ActiveForm::Mirror,
                BossPhase::TrueForm => ActiveForm::TrueForm,
                BossPhase::Masks => return events, // unreachable (target > phase)
            };
            events.push(BossEvent::TelegraphStart { to, frames: TELEGRAPH_FRAMES });
            self.pending = Some(Pending { to, start_frame: bf.frame });
            return events;
        }

        // 3) Phase-1 form cycling: every ~12 s OR after a boss-scored knockdown, gated by the
        //    mid-combo rule (never morph while his combo is up or he is in hitstun/down).
        if self.phase == BossPhase::Masks && self.pending.is_none() {
            let knockdown = bf.knockdowns_scored_by_boss > self.last_knockdowns;
            let timer = bf.frame.saturating_sub(self.form_start_frame) >= PHASE1_SWITCH_FRAMES;
            if (knockdown || timer) && bf.combo_on_boss == 0.0 && !bf.boss_busy {
                self.last_knockdowns = bf.knockdowns_scored_by_boss;
                // DECISION: after the third stolen face, cycle wraps back to the first (spec is
                // silent; wrapping keeps phase 1 readable across a long fight).
                self.form_index = (self.form_index + 1) % self.mask_forms.len();
                let to = ActiveForm::Stolen { fighter: self.mask_forms[self.form_index] };
                events.push(BossEvent::TelegraphStart { to, frames: TELEGRAPH_FRAMES });
                self.pending = Some(Pending { to, start_frame: bf.frame });
            }
        }

        events
    }
}

// ---------------------------------------------------------------------------
// phase-2 taunt variants (spec: mitsue.md / yosai.md fight variants)
// ---------------------------------------------------------------------------

/// The mirror-entry taunt for the player's fighter. Mitsue and Yosai have written variants;
/// everyone else gets the base line ("Let us see who wears you better.").
pub fn mirror_taunt(player: FighterId) -> Vec<Line> {
    match player {
        // fighters/mitsue.md: he becomes her but chooses the WRONG face (her P8 disguise palette).
        "mitsue" => vec![
            line(f("iuchiban"), "Let us see who wears you better."),
            line(f("mitsue"), "You're wearing the one I threw away."),
        ],
        // fighters/yosai.md: when he becomes Yosai the shadow LAGS instead of leading.
        "yosai" => vec![line(
            f("iuchiban"),
            "Let us see who wears you better. ...Ah. You're not wearing it at all.",
        )],
        _ => vec![line(f("iuchiban"), "Let us see who wears you better.")],
    }
}

/// Staging note for the mirror form's look, per player (app/anim consume as free text).
pub fn mirror_visual_note(player: FighterId) -> &'static str {
    match player {
        "mitsue" => "wrong_face: her disguise palette from P8 ('seven faces'), inverted",
        "yosai" => "shadow_lags_behind_him_instead_of_leading, inverted palette, cracked mask",
        _ => "player's palette inverted, mask cracked",
    }
}

// ---------------------------------------------------------------------------
// shared reveal staging (02-iuchiban.md steps 1-6; winner line lives in each chapter)
// ---------------------------------------------------------------------------

/// The run-independent part of the reveal scene: arena at dusk → Lord Kamen applauds → (the
/// player's reveal-line exchange is inserted by the app after this) → unmask slideshow → "My boon
/// is you." → masks pour out, walls peel, into the Tomb. Optional [WAN] clip slot: `masks_swirl`.
pub fn reveal_shared_beats() -> Vec<Beat> {
    vec![
        Beat::Direction("Empty arena at dusk. The patron's box on a stand, overfull with masks."),
        Beat::Direction("Lord Kamen steps down, applauding slowly."),
        beat(
            Speaker::Fighter(crate::roster::IUCHIBAN_ID),
            "A fine tournament. Every one of them fought for a boon. You won it.",
        )
        .with_camera(CameraCue::TwoShot),
        // (app inserts the chapter's reveal exchange — Kamen line + winner line — here)
        Beat::Direction(
            "He lifts his mask. Underneath: a slideshow of every face eliminated this run, \
             1 frame each, accelerating — then nothing. A blank lacquer face with a red crack.",
        ),
        beat(Speaker::Fighter(crate::roster::IUCHIBAN_ID), "My boon is you.")
            .with_camera(CameraCue::PushIn)
            .with_staging("red_crack_pulse"),
        Beat::Direction(
            "Masks pour out of the box and circle him like birds. The arena's walls peel away \
             like old lacquer; the fight moves into the Tomb of Iuchiban.",
        ),
        Beat::WanClip { clip: crate::wan::MASKS_SWIRL },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_for(player: FighterId) -> BossSetup {
        BossSetup::for_run(crate::bracket::run_for(player).unwrap())
    }

    #[test]
    fn spawn_wears_the_final_opponent_face() {
        let m = PhaseMachine::new(setup_for("natsuko"));
        // natsuko's path: mitsue (QF) -> gendo (SF) -> sachiko (Final); reverse => sachiko first.
        assert_eq!(m.active_form(), ActiveForm::Stolen { fighter: "sachiko" });
        assert_eq!(m.phase(), BossPhase::Masks);
        assert!(!m.is_telegraphing());
    }

    #[test]
    fn mask_forms_are_reverse_of_the_defeat_path() {
        let s = setup_for("natsuko");
        assert_eq!(s.defeated, ["mitsue", "gendo", "sachiko"]);
        assert_eq!(s.mask_forms(), ["sachiko", "gendo", "mitsue"]);
    }

    #[test]
    fn stolen_pool_is_one_curated_special_per_eliminated_fighter() {
        let s = setup_for("yosai");
        let pool = stolen_pool(&s.eliminated);
        assert_eq!(pool.len(), 7);
        for st in &pool {
            let def = rokugan_sim::data::fighter_def(st.source);
            assert!(def.specials.iter().any(|sp| sp.id == st.id), "{} lacks {}", st.source, st.id);
        }
    }

    #[test]
    fn threshold_morphs_telegraph_then_complete_exactly_30_frames_later() {
        let mut m = PhaseMachine::new(setup_for("natsuko"));
        // Frame 0 baseline; drop hp to 55% => mirror phase target.
        let ev0 = m.tick(&BossFrame {
            hp: SHARED_HP_POOL * 0.55, max_hp: SHARED_HP_POOL, frame: 0,
            knockdowns_scored_by_boss: 0, combo_on_boss: 0.0, boss_busy: false,
        });
        assert_eq!(ev0.len(), 1);
        assert!(matches!(ev0[0], BossEvent::TelegraphStart { to: ActiveForm::Mirror, frames: 30 }));
        assert!(m.is_telegraphing());
        // Frozen mid-tell: no completion before frame 30.
        let ev29 = m.tick(&BossFrame {
            hp: SHARED_HP_POOL * 0.55, max_hp: SHARED_HP_POOL, frame: 29,
            knockdowns_scored_by_boss: 0, combo_on_boss: 0.0, boss_busy: false,
        });
        assert!(ev29.is_empty());
        // Completes exactly at frame 30 with phase + taunt.
        let ev30 = m.tick(&BossFrame {
            hp: SHARED_HP_POOL * 0.55, max_hp: SHARED_HP_POOL, frame: 30,
            knockdowns_scored_by_boss: 0, combo_on_boss: 0.0, boss_busy: false,
        });
        assert_eq!(ev30.len(), 3); // MorphComplete + PhaseEnter + MirrorTaunt
        assert!(matches!(ev30[0], BossEvent::MorphComplete { to: ActiveForm::Mirror, .. }));
        assert!(!m.can_act(35)); // 10-frame lockout after morph at frame 30
        assert!(m.can_act(40));
    }

    #[test]
    fn knockdown_switch_is_gated_mid_combo_and_wraps_after_three() {
        let mut m = PhaseMachine::new(setup_for("natsuko"));
        let base = |frame, kd, combo, busy| BossFrame {
            hp: SHARED_HP_POOL * 0.9, max_hp: SHARED_HP_POOL, frame,
            knockdowns_scored_by_boss: kd, combo_on_boss: combo, boss_busy: busy,
        };
        m.tick(&base(0, 0, 0.0, false)); // baseline
        // Knockdown during a combo on the boss => deferred (mid-combo rule).
        let ev = m.tick(&base(10, 1, 3.0, false));
        assert!(ev.is_empty(), "must not morph mid-combo");
        // Combo ends => the SAME knockdown now triggers the tell at frame 20.
        let ev = m.tick(&base(20, 1, 0.0, false));
        assert!(matches!(ev[0], BossEvent::TelegraphStart { .. }));
        // Frozen mid-tell: nothing lands before start+30.
        for f in 21..=49 {
            assert!(m.tick(&base(f, 1, 0.0, false)).is_empty(), "landed early at {f}");
        }
        let ev = m.tick(&base(50, 1, 0.0, false));
        assert!(matches!(ev[0], BossEvent::MorphComplete { .. }));
        assert_eq!(m.active_form(), ActiveForm::Stolen { fighter: "gendo" });
        // Next knockdown at 60 => tell; boss busy (hitstun) through the landing window defers it.
        m.tick(&base(60, 2, 0.0, false));
        for f in 61..=94 {
            let ev = m.tick(&base(f, 2, 0.0, true)); // busy through frame 94
            if f >= 90 {
                assert!(ev.is_empty(), "busy must defer the morph at {f}");
            }
        }
        let ev = m.tick(&base(95, 2, 0.0, false));
        assert!(matches!(ev[0], BossEvent::MorphComplete { .. }), "lands once clean");
        assert_eq!(m.active_form(), ActiveForm::Stolen { fighter: "mitsue" });
        // Third knockdown => tell at 106, lands at 136, wraps to the FIRST face.
        m.tick(&base(106, 3, 0.0, false));
        for f in 107..=135 {
            assert!(m.tick(&base(f, 3, 0.0, false)).is_empty());
        }
        let ev = m.tick(&base(136, 3, 0.0, false));
        assert!(matches!(ev[0], BossEvent::MorphComplete { .. }));
        assert_eq!(m.active_form(), ActiveForm::Stolen { fighter: "sachiko" }, "wrap to first");
    }

    #[test]
    fn timer_switches_phase1_faces_at_720_frames() {
        let mut m = PhaseMachine::new(setup_for("natsuko"));
        for frame in 0..719 {
            assert!(m.tick(&BossFrame {
                hp: SHARED_HP_POOL * 0.9, max_hp: SHARED_HP_POOL, frame,
                knockdowns_scored_by_boss: 0, combo_on_boss: 0.0, boss_busy: false,
            }).is_empty(), "early switch at {frame}");
        }
        // Frame 720 trips the ~12 s timer; tell lands at 750 => second face (gendo).
        let ev = m.tick(&BossFrame {
            hp: SHARED_HP_POOL * 0.9, max_hp: SHARED_HP_POOL, frame: 720,
            knockdowns_scored_by_boss: 0, combo_on_boss: 0.0, boss_busy: false,
        });
        assert!(matches!(ev[0], BossEvent::TelegraphStart { .. }), "timer morph at 720");
        for frame in 721..750 {
            m.tick(&BossFrame {
                hp: SHARED_HP_POOL * 0.9, max_hp: SHARED_HP_POOL, frame,
                knockdowns_scored_by_boss: 0, combo_on_boss: 0.0, boss_busy: false,
            });
        }
        m.tick(&BossFrame {
            hp: SHARED_HP_POOL * 0.9, max_hp: SHARED_HP_POOL, frame: 750,
            knockdowns_scored_by_boss: 0, combo_on_boss: 0.0, boss_busy: false,
        });
        assert_eq!(m.active_form(), ActiveForm::Stolen { fighter: "gendo" });
    }

    #[test]
    fn machine_is_deterministic_same_input_same_events() {
        let run = |seed_frames: u64| -> Vec<BossEvent> {
            let mut m = PhaseMachine::new(setup_for("haruki"));
            let mut all_ev = Vec::new();
            for frame in 0..seed_frames {
                // Fully synthetic stream: hp sawtooth, periodic knockdowns, occasional combos.
                let hp = SHARED_HP_POOL * (1.0 - (frame as f64 / seed_frames as f64));
                let kd = (frame / 200) as u32;
                let combo = if frame % 97 < 5 { 2.0 } else { 0.0 };
                let busy = frame % 311 < 8;
                all_ev.extend(m.tick(&BossFrame {
                    hp, max_hp: SHARED_HP_POOL, frame,
                    knockdowns_scored_by_boss: kd, combo_on_boss: combo, boss_busy: busy,
                }));
            }
            all_ev
        };
        assert_eq!(run(3000), run(3000));
    }

    #[test]
    fn mirror_taunt_variants_per_player() {
        let t = mirror_taunt("mitsue");
        assert_eq!(t.len(), 2);
        assert_eq!(t[1].speaker.fighter_id(), Some("mitsue"));
        let y = mirror_taunt("yosai");
        assert_eq!(y.len(), 1);
        assert!(y[0].text.contains("not wearing it at all"));
        let n = mirror_taunt("natsuko");
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].text, "Let us see who wears you better.");
    }

    #[test]
    fn stolen_rotation_cycles_through_the_pool() {
        let m = PhaseMachine::new(setup_for("rensei"));
        let pool_len = m.setup().eliminated.len();
        let a = m.next_stolen_special(0).unwrap().source;
        let b = m.next_stolen_special(pool_len as u64).unwrap().source;
        assert_eq!(a, b, "rotation cycles");
    }

    #[test]
    fn reveal_beats_reference_the_wan_clip() {
        let beats = reveal_shared_beats();
        assert!(beats.iter().any(|b| matches!(b, Beat::WanClip { clip: c } if *c == crate::wan::MASKS_SWIRL)));
    }
}