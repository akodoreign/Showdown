//! Headless run integration: use real sim decisions to drive the app flow.
use rokugan_app::{
    Flow, FlowEffect, NullInput, SaveFile,
    hooks::{Counts, HudState, TickHooks},
    story::{Page, travelers},
};
use rokugan_sim::matchsim::{Match, MatchOpts};
use rokugan_story::{
    EndingKind, bracket,
    content::BOSS_STAGE,
    progress::StorySave,
    roster::{BOSS_ONLY_ROSTER, IUCHIBAN_ID},
    talks,
};
use rokugan_ui::Screen;

fn decision(setup: &rokugan_ui::MatchSetup, player_wins: bool) -> Option<usize> {
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut h = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut opts = MatchOpts::new(&setup.fighters[0], &setup.fighters[1], 7);
    if setup.arena == BOSS_STAGE {
        opts.rounds = 1.0;
    }
    let mut m = Match::new(&mut h, opts);
    for _ in 0..1400 {
        if m.phase == "fight" {
            // Set up a decisive timeout, then let the real sim resolve rounds,
            // select a winner and emit MatchEnd. No GPU, RNG outcomes or test cheats in production.
            m.clock = 0.0;
            m.f[usize::from(player_wins)].hp = 1.0;
        }
        m.step(&mut NullInput, &mut h);
        if m.over {
            break;
        }
    }
    assert!(m.over);
    assert_eq!(counts.match_end, 1);
    m.winner
}

fn execute(effect: FlowEffect, save: &mut SaveFile) -> Option<rokugan_ui::MatchSetup> {
    match effect {
        FlowEffect::StoryTransition { next, watched } => {
            if let Some(id) = watched {
                save.story.mark_dialogue_seen(id);
            }
            execute(*next, save)
        }
        FlowEffect::StoryClear {
            fighter,
            ending,
            watched,
        } => {
            if let Some(id) = watched {
                save.story.mark_dialogue_seen(id);
            }
            save.story.mark_run_completed(fighter, ending);
            None
        }
        FlowEffect::StartMatch(s) => Some(s),
        _ => None,
    }
}

#[test]
fn every_chapter_reaches_its_own_ending_in_bracket_order() {
    let chapters: Vec<_> = travelers().collect();
    assert_eq!(chapters.len(), 10);
    for chapter in chapters {
        let player = chapter.fighter;
        let bracket = bracket::run_for(player).unwrap();
        let mut flow = Flow::new();
        let mut save = SaveFile::default();
        assert!(matches!(flow.start_story(player), FlowEffect::StopMatch));
        let mut matches = Vec::new();
        let mut retried = false;
        for _ in 0..250 {
            let Some(run) = flow.story.as_ref() else {
                break;
            };
            if let Some(Page::Bracket(visible)) = run.page() {
                assert_eq!(visible.entrants(), bracket.entrants());
            }
            if flow.screen == Screen::Match {
                panic!("an emitted match was not handled");
            }
            let effect = flow.advance_story();
            if let Some(setup) = execute(effect, &mut save) {
                assert_eq!(setup.fighters[0], player);
                assert!(flow.sim_active());
                let boss = setup.arena == BOSS_STAGE;
                if player == "natsuko" && !retried {
                    flow.story_match_over(decision(&setup, false));
                    assert_eq!(flow.screen, Screen::Results);
                    assert!(save.story.completed_runs.is_empty());
                    retried = true;
                    continue;
                }
                matches.push((setup.fighters[1].clone(), boss));
                if !boss {
                    let (opponent, talk) = bracket.player_path()[matches.len() - 1];
                    assert_eq!(setup.fighters[1], opponent);
                    let talk = talk.unwrap();
                    assert_eq!(talks::for_pair(player, opponent).unwrap().id, talk);
                    assert!(save.story.dialogue_seen.contains(talk));
                }
                assert_eq!(
                    save.story.completed_runs.len(),
                    0,
                    "must finish the ending, not just the fight"
                );
                flow.story_match_over(decision(&setup, true));
                assert_eq!(flow.screen, Screen::Results);
                assert!(!flow.story.as_ref().unwrap().retry);
            }
        }
        assert!(flow.story.is_none());
        assert_eq!(matches.len(), 4);
        assert_eq!(matches[3], (bracket.final_opponent().into(), true));
        assert_eq!(
            save.story.completed_runs[0].ending_kind,
            chapter.ending_kind
        );
        assert!(save.story.dialogue_seen.contains(chapter.ending.id));
        assert!(save.story.unlocks.tomb_stage_versus);
        assert_eq!(save.story.unlocks.credits, player == "mitsue");
    }
}

#[test]
fn scene_skip_stops_at_the_bracket_and_then_the_first_fight() {
    let mut flow = Flow::new();
    let mut save = SaveFile::default();
    flow.start_story("natsuko");
    execute(flow.skip_story_scene(), &mut save);
    assert!(matches!(
        flow.story.as_ref().unwrap().page(),
        Some(Page::Bracket(_))
    ));
    assert!(matches!(flow.skip_story_scene(), FlowEffect::None));
    execute(flow.advance_story(), &mut save);
    let setup = execute(flow.skip_story_scene(), &mut save).unwrap();
    assert_eq!(setup.fighters, ["natsuko", "mitsue"]);
    assert!(flow.sim_active());
    assert!(matches!(flow.skip_story_scene(), FlowEffect::None));
}

#[test]
fn all_boss_ids_are_excluded_from_chapter_selection_and_brackets() {
    for id in BOSS_ONLY_ROSTER.into_iter().chain([IUCHIBAN_ID]) {
        let mut flow = Flow::new();
        assert!(matches!(flow.start_story(id), FlowEffect::None));
        assert!(flow.story.is_none());
        assert!(!travelers().any(|c| c.fighter == id));
        assert!(
            !bracket::all()
                .iter()
                .any(|run| run.entrants().contains(&id))
        );
    }
}

#[test]
fn settings_path_round_trip_preserves_story_and_fresh_version_semantics() {
    let scratch = std::env::var_os("ROKUGAN_TEST_SCRATCH")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    let path = scratch
        .join(format!("rokugan-story-test-{}", std::process::id()))
        .join("settings.json");
    let mut save = SaveFile::default();
    save.settings.audio.music = 0.24;
    for fighter in ["yosai", "natsuko", "natsuko"] {
        save.story.mark_run_completed(
            fighter,
            if fighter == "yosai" {
                EndingKind::Bad
            } else {
                EndingKind::Personal
            },
        );
    }
    assert!(!save.story.unlocks.box_hint_on_mitsue_card);
    assert!(!save.story.unlocks.credits);
    save.story
        .mark_run_completed("sachiko", EndingKind::Personal);
    assert!(save.story.unlocks.box_hint_on_mitsue_card);
    save.story.mark_dialogue_seen("P16");
    save.save(&path).unwrap();
    let restored = SaveFile::load(&path);
    assert_eq!(restored.story, save.story);
    assert_eq!(restored.settings.audio.music, 0.24);
    save.story.schema_version += 1;
    save.save(&path).unwrap();
    let reset = SaveFile::load(&path);
    assert_eq!(reset.story, StorySave::fresh());
    assert_eq!(reset.settings.audio.music, 0.24);
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}
