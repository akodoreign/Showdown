//! Host-side screen/mode machine — the pure half of the U8 glue.
//!
//! `Ui::render` reports [`FrameAction`]s; [`Flow`] mirrors them into a
//! [`Screen`]/[`Mode`] state and returns the [`FlowEffect`] the game must
//! execute (build/stop/restart a match, apply settings, advance the tour).
//! Keeping the transition table here — no winit, no GPU, no assets — makes the
//! mode machine unit-testable headlessly (see `tests` below).

use rokugan_ui::{FrameAction, MatchSetup, Mode, Screen, Settings, TrainingAction};

/// What the game loop must do after a [`Flow::apply`] transition.
#[derive(Debug)]
pub enum FlowEffect {
    /// Nothing.
    None,
    /// Begin a bout with this setup (`FrameAction::Start`).
    StartMatch(MatchSetup),
    /// Rebuild the retained setup. `fresh` = new seed (Rematch/ArcadeNext);
    /// same seed = deterministic replay (Restart).
    RestartMatch { fresh: bool },
    /// Tear the current bout down (`Quit`).
    StopMatch,
    /// Options were applied: wire audio buses + keybinds + video and persist.
    ApplySettings(Box<Settings>),
    /// Attract tour: advance to the next demo segment.
    TourNext,
    /// Dojo control from the training screen.
    Training(TrainingAction),
    StorySfx(&'static str),
    StoryTransition { next: Box<FlowEffect>, watched: Option<&'static str> },
    StoryClear { fighter: &'static str, ending: rokugan_story::EndingKind, watched: Option<&'static str> },
}

/// Screen + mode mirror holding the retained [`MatchSetup`] (ui README item 4:
/// "Retain last `MatchSetup` for restart/rematch").
#[derive(Default)]
pub struct Flow {
    pub screen: Screen,
    pub mode: Option<Mode>,
    /// Last `Start` payload; None until the first match is requested.
    pub setup: Option<MatchSetup>,
    pub story: Option<crate::story::StoryRun>,
}

impl Flow {
    pub fn start_story(&mut self, fighter: &'static str) -> FlowEffect {
        let Some(run) = crate::story::StoryRun::new(fighter) else { return FlowEffect::None; };
        self.story = Some(run);
        self.mode = Some(Mode::Arcade);
        self.setup = None;
        self.screen = Screen::Title; // Story cards are an app overlay, not a ui::Screen.
        FlowEffect::StopMatch
    }

    pub fn story_match_over(&mut self, winner: Option<usize>) {
        if let Some(run) = self.story.as_mut() && self.screen == Screen::Match {
            run.retry = winner != Some(0);
            run.won_bout = !run.retry;
            self.screen = Screen::Results;
        }
    }

    pub fn tick_story(&mut self) -> FlowEffect {
        if self.screen == Screen::Title && self.story.as_mut().is_some_and(|run| run.tick()) {
            return self.advance_story();
        }
        FlowEffect::None
    }

    /// Skip the current scripted scene or talk, never a fight or bracket.
    pub fn skip_story_scene(&mut self) -> FlowEffect {
        let Some(run) = self.story.as_mut().filter(|_| self.screen == Screen::Title) else { return FlowEffect::None; };
        if let Some(crate::story::Page::Scene { group, .. }) = run.page() {
            let group = *group;
            while run.next_in_group(group) { run.advance(); }
            return self.advance_story();
        }
        FlowEffect::None
    }

    pub fn advance_story(&mut self) -> FlowEffect {
        let Some(run) = self.story.as_mut() else { return FlowEffect::None; };
        let watched = match self.screen {
            Screen::Results if run.retry => {
                run.rewind_talk();
                None
            }
            Screen::Results if run.won_bout => run.advance(),
            Screen::Title => run.advance(),
            _ => return FlowEffect::None,
        };
        self.screen = Screen::Title;
        let Some(page) = run.page() else {
            let (fighter, ending) = (run.chapter.fighter, run.chapter.ending_kind);
            self.story = None;
            return FlowEffect::StoryClear { fighter, ending, watched };
        };
        let next = if let Some(setup) = run.setup() {
            self.screen = Screen::Match;
            self.setup = Some(setup.clone());
            FlowEffect::StartMatch(setup)
        } else if let crate::story::Page::Scene { beat: rokugan_story::Beat::Sfx(cue), .. } = page {
            FlowEffect::StorySfx(cue)
        } else {
            FlowEffect::StopMatch
        };
        FlowEffect::StoryTransition { next: Box::new(next), watched }
    }

    pub fn quit_story(&mut self) -> FlowEffect {
        self.story = None;
        self.mode = None;
        self.setup = None;
        self.screen = Screen::Title;
        FlowEffect::StopMatch
    }
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one [`FrameAction`] from `Ui::render`; get back the effect to run.
    pub fn apply(&mut self, action: FrameAction) -> FlowEffect {
        match action {
            FrameAction::None => FlowEffect::None,
            FrameAction::Navigate(screen) => {
                if let Screen::Characters(m) | Screen::Stages(m) = screen {
                    self.mode = Some(m);
                }
                self.screen = screen;
                FlowEffect::None
            }
            FrameAction::Start(setup) => {
                self.mode = Some(setup.mode);
                self.setup = Some(setup.clone());
                self.screen = Screen::Match;
                FlowEffect::StartMatch(setup)
            }
            FrameAction::Quit => self.quit_story(),
            FrameAction::Resume => {
                if self.screen == Screen::Pause {
                    self.screen = Screen::Match;
                }
                FlowEffect::None
            }
            FrameAction::Restart => {
                self.screen = Screen::Match;
                FlowEffect::RestartMatch { fresh: false }
            }
            // ArcadeNext is the story-crate ladder route (not wired in U8 part
            // 1); until then it behaves as a rematch with a fresh seed.
            FrameAction::Rematch | FrameAction::ArcadeNext => {
                self.screen = Screen::Match;
                FlowEffect::RestartMatch { fresh: true }
            }
            FrameAction::Training(t) => FlowEffect::Training(t),
            FrameAction::TourAdvance => FlowEffect::TourNext,
            FrameAction::ApplySettings(s) => FlowEffect::ApplySettings(s),
        }
    }

    /// A Start/Escape pulse during live combat pauses the bout (host-owned
    /// transition — `FrameAction` has no Pause variant). True on the rising
    /// edge only; pulses while already paused are the ui's to consume.
    pub fn note_pause_pulse(&mut self) -> bool {
        if self.screen == Screen::Match {
            self.screen = Screen::Pause;
            true
        } else {
            false
        }
    }

    /// Drive `Screen::Results` once the bout is over (ui README item 4).
    pub fn note_match_over(&mut self) {
        if self.screen == Screen::Match {
            self.screen = Screen::Results;
        }
    }

    /// The sim steps only on the Match screen (Pause freezes it, Results are
    /// post-bout, everything else has no bout running).
    pub fn sim_active(&self) -> bool {
        self.screen == Screen::Match
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(mode: Mode) -> MatchSetup {
        MatchSetup {
            mode,
            fighters: ["natsuko".into(), "haruki".into()],
            outfits: [None, None],
            arena: String::new(),
        }
    }

    #[test]
    fn title_to_select_to_match() {
        let mut f = Flow::new();
        assert_eq!(f.screen, Screen::Title);
        assert!(!f.sim_active());
        assert!(matches!(f.apply(FrameAction::Navigate(Screen::Characters(Mode::VersusCpu))), FlowEffect::None));
        assert_eq!(f.mode, Some(Mode::VersusCpu));
        assert!(matches!(f.apply(FrameAction::Start(setup(Mode::VersusCpu))), FlowEffect::StartMatch(_)));
        assert_eq!(f.screen, Screen::Match);
        assert!(f.sim_active());
        assert!(f.setup.is_some(), "setup must be retained for restart/rematch");
    }

    #[test]
    fn pause_resume_round_trip() {
        let mut f = Flow::new();
        f.apply(FrameAction::Start(setup(Mode::Versus)));
        assert!(f.note_pause_pulse(), "first pause pulse during Match must latch");
        assert_eq!(f.screen, Screen::Pause);
        assert!(!f.sim_active());
        assert!(!f.note_pause_pulse(), "no second rising edge while paused");
        f.apply(FrameAction::Resume);
        assert_eq!(f.screen, Screen::Match);
        assert!(f.sim_active());
    }

    #[test]
    fn quit_stops_and_returns_to_title() {
        let mut f = Flow::new();
        f.apply(FrameAction::Start(setup(Mode::Training)));
        assert!(matches!(f.apply(FrameAction::Quit), FlowEffect::StopMatch));
        assert_eq!(f.screen, Screen::Title);
    }

    #[test]
    fn restart_replays_and_rematch_fresh_seeds() {
        let mut f = Flow::new();
        f.apply(FrameAction::Start(setup(Mode::VersusCpu)));
        assert!(matches!(f.apply(FrameAction::Restart), FlowEffect::RestartMatch { fresh: false }));
        assert!(matches!(f.apply(FrameAction::Rematch), FlowEffect::RestartMatch { fresh: true }));
        assert!(matches!(f.apply(FrameAction::ArcadeNext), FlowEffect::RestartMatch { fresh: true }));
        assert_eq!(f.screen, Screen::Match);
    }

    #[test]
    fn training_and_tour_and_settings_pass_through() {
        let mut f = Flow::new();
        assert!(matches!(f.apply(FrameAction::Training(TrainingAction::Step)), FlowEffect::Training(TrainingAction::Step)));
        assert!(matches!(f.apply(FrameAction::TourAdvance), FlowEffect::TourNext));
        let s = Box::new(Settings::default());
        match f.apply(FrameAction::ApplySettings(s.clone())) {
            FlowEffect::ApplySettings(got) => assert_eq!(got.video.resolution, s.video.resolution),
            other => panic!("expected ApplySettings, got {other:?}"),
        }
    }

    #[test]
    fn results_only_from_match_screen() {
        let mut f = Flow::new();
        f.note_match_over(); // not in a match yet
        assert_eq!(f.screen, Screen::Title);
        f.apply(FrameAction::Start(setup(Mode::Versus)));
        f.note_match_over();
        assert_eq!(f.screen, Screen::Results);
        f.note_match_over(); // idempotent
        assert_eq!(f.screen, Screen::Results);
    }

    #[test]
    fn flow_effect_is_debug() {
        // The game logs effects on unexpected transitions; keep Debug alive.
        let e = FlowEffect::Training(TrainingAction::CycleDummy);
        assert!(!format!("{e:?}").is_empty());
    }
}
