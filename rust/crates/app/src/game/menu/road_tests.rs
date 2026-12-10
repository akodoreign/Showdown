use super::*;

fn session(seed: u32) -> GameApp {
    let cli = Cli {
        no_audio: true,
        ..Cli::default()
    };
    let save = SaveFile {
        seed,
        difficulty: 2.0,
        ..SaveFile::default()
    };
    let hub = InputHub::headless(save.settings.input.clone());
    GameApp::from_session(&cli, crate::app_root().unwrap(), None, save, hub).unwrap()
}

// Exercise the production title/select/results widgets with real egui frames, no painter.
fn menu(app: &mut GameApp, nav: MenuNav) {
    let ctx = app.ui.context().clone();
    let mut out = ctx.run_ui(Default::default(), |ui| app.app_menu(ui, nav));
    out.textures_delta.clear(); // no device or painter in this test
}
fn ok() -> MenuNav {
    MenuNav {
        confirm: true,
        ..Default::default()
    }
}
fn back() -> MenuNav {
    MenuNav {
        back: true,
        ..Default::default()
    }
}
fn down() -> MenuNav {
    MenuNav {
        down: true,
        ..Default::default()
    }
}
fn select_road(app: &mut GameApp) {
    menu(app, down());
    menu(app, ok());
    assert_eq!(app.flow.screen, Screen::Characters(Mode::Arcade));
}
#[test]
fn road_title_select_and_return_rearm() {
    let mut app = session(123);
    select_road(&mut app);
    menu(&mut app, back());
    assert_eq!(app.flow.screen, Screen::Title);
    select_road(&mut app);
    menu(&mut app, ok());
    assert_eq!(app.flow.screen, Screen::Match);
    let rt = app.runtime.as_ref().unwrap();
    assert!(!rt.m.opts.cpu1 && rt.m.opts.cpu2);
    assert_eq!(rt.fighters[0], "natsuko");
    assert_eq!(rt.m.opts.difficulty, 2.0);
    app.flow.note_pause_pulse();
    app.apply_ui_action(FrameAction::Quit);
    assert_eq!(app.flow.screen, Screen::Title);
    assert!(app.runtime.is_none() && app.flow.setup.is_none());
    select_road(&mut app);
    menu(&mut app, ok());
    assert_eq!(app.flow.screen, Screen::Match);
    assert_eq!(app.flow.road.as_ref().unwrap().number(), 1);
    // The no-winner branch offers the same two choices as a loss. Exercise Give up.
    app.flow.road_match_over(None);
    menu(&mut app, down());
    menu(&mut app, ok());
    assert_eq!(app.flow.screen, Screen::Title);
    assert!(app.flow.road.is_none() && app.runtime.is_none());
    assert_eq!(app.save.seed, 123);
    select_road(&mut app);
}

#[derive(Debug, PartialEq)]
struct Tick {
    phase: &'static str,
    clock: u64,
    round: u64,
    rng_calls: u64,
    fighters: [[u64; 7]; 2],
    winner: Option<usize>,
}

fn bout(app: &mut GameApp, staged_win: bool) -> Vec<Tick> {
    let mut ticks = Vec::new();
    for _ in 0..16000 {
        let m = &mut app.runtime.as_mut().unwrap().m;
        // One natural hands-off loss; the other bouts use decisive timeouts
        // after the CPU has had time to act. Never assign a winner or MatchEnd.
        if staged_win && m.phase == "fight" && m.clock < 59.0 {
            m.f[1].hp = 1.0;
            m.clock = 0.0;
        }
        app.sim_tick();
        let m = &app.runtime.as_ref().unwrap().m;
        ticks.push(Tick {
            phase: m.phase,
            clock: m.clock.to_bits(),
            round: m.round.to_bits(),
            rng_calls: m.rng.calls,
            winner: m.winner,
            fighters: m
                .f
                .each_ref()
                .map(|f| [f.hp, f.rage, f.wins, f.x, f.y, f.z, f.sf].map(f64::to_bits)),
        });
        if m.over {
            assert_eq!(app.flow.screen, Screen::Results);
            assert_eq!(m.winner, Some(if staged_win { 0 } else { 1 }));
            return ticks;
        }
    }
    panic!("bout never finished");
}

fn replay() -> Vec<(MatchSetup, u32, Vec<Tick>)> {
    let mut app = session(137);
    select_road(&mut app);
    menu(&mut app, ok());
    let mut trace = Vec::new();
    let mut opponents = std::collections::HashSet::new();
    for stage in 1..=7 {
        let setup = app.flow.setup.clone().unwrap();
        let rt = app.runtime.as_ref().unwrap();
        let seed = rt.m.opts.seed;
        assert_eq!(rt.m.opts.difficulty, if stage >= 6 { 3.0 } else { 2.0 });
        assert!(opponents.insert(setup.fighters[1].clone()));
        if stage < 7 {
            assert!(!["natsuko", "akuro"].contains(&setup.fighters[1].as_str()));
            assert_eq!(
                setup.arena,
                app.ui.roster().get(&setup.fighters[1]).unwrap().home
            );
        } else {
            assert_eq!(setup.fighters[1], "akuro");
            assert_eq!(setup.arena, "plains_of_thunder");
            // No second final intro on Continue. A loss does not roll a new road.
            trace.push((setup.clone(), seed, bout(&mut app, false)));
            menu(&mut app, ok());
            assert_eq!(app.flow.screen, Screen::Match);
            assert_eq!(app.flow.setup.as_ref(), Some(&setup));
            assert_ne!(app.runtime.as_ref().unwrap().m.opts.seed, seed);
        }
        let seed = app.runtime.as_ref().unwrap().m.opts.seed;
        trace.push((setup, seed, bout(&mut app, true)));
        let count = app.counts.match_end;
        app.sim_tick();
        assert_eq!(app.counts.match_end, count);
        menu(&mut app, ok());
        if stage >= 6 {
            assert_eq!(app.flow.screen, Screen::Title); // final introduction or ending card
            assert!(app.runtime.is_none());
            menu(&mut app, ok());
        }
    }
    assert_eq!(app.flow.screen, Screen::Title);
    assert!(app.flow.mode.is_none() && app.flow.setup.is_none());
    assert!(app.save.story.completed_runs.is_empty());
    assert_eq!(app.save.difficulty, 2.0);
    select_road(&mut app);
    trace
}

#[test]
fn road_replays_all_seven_bouts_and_a_loss_tick_for_tick() {
    let first = replay();
    let second = replay();
    for (i, ((a, sa, ta), (b, sb, tb))) in first.iter().zip(&second).enumerate() {
        assert_eq!((a, sa, ta.len()), (b, sb, tb.len()), "bout {i}");
        for (j, (x, y)) in ta.iter().zip(tb).enumerate() {
            assert_eq!(x, y, "bout {i}, tick {j}");
        }
    }
    assert_eq!((first.len(), second.len()), (8, 8));
}
