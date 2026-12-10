//! A single continuous run. Only menu inputs and P1 key edges drive the game;
//! Match, the opponent, boss thresholds, winner and save are never staged.
use super::*;
use rokugan_story::{Beat, bracket::MatchSlot, iuchiban::TELEGRAPH_FRAMES};
use std::fs;

// One menu press/release through the default keyboard map. Use CPU egui frames
// at the navigation seam (no native event loop or wall-clock pacing).
fn menu(app: &mut GameApp, key: KeyCode) {
    assert!(app.uses_app_overlay());
    app.hub.on_key_code(key, true, false);
    app.hub.poll();
    let nav = app.hub.menu_nav();
    let ctx = app.ui.context().clone();
    let mut out = ctx.run_ui(Default::default(), |ui| app.app_menu(ui, nav));
    out.textures_delta.clear();
    app.hub.on_key_code(key, false, false);
    app.hub.poll();
}

fn confirm(app: &mut GameApp) {
    menu(app, KeyCode::KeyJ);
}

// One real quarter-circle-forward + Light (Mitsue's Shuriken Fan). Follow the
// opponent's lane, releasing pressure at each threshold to give the mask a
// clean morph boundary. Nothing on P2's side is an input to the hub.
fn fight(app: &mut GameApp) {
    use KeyCode::{KeyA, KeyD, KeyF, KeyJ, KeyR, KeyS};
    let keys = [KeyS, KeyA, KeyD, KeyJ, KeyR, KeyF];
    let mut held = [false; 6];
    let mut tell = None;
    let mut phases = Vec::new();
    let is_boss = app.boss.is_some();
    let rt = app.runtime.as_ref().unwrap();
    assert_eq!(rt.m.ai[1].as_ref().unwrap().view().d, 1.0);
    assert!(rt.m.ai[0].is_none());
    assert_eq!(rt.m.opts.training, Training::Off);
    if let Some(boss) = &app.boss {
        assert_eq!(boss.form(), ActiveForm::Stolen { fighter: "gendo" });
        assert!(!rt.shows_true_form());
    }
    for tick in 0..16_000 {
        let rt = app.runtime.as_ref().unwrap();
        let [p, enemy] = &rt.m.f;
        let wait = app.boss.as_ref().is_some_and(|boss| match boss.form() {
            ActiveForm::Stolen { .. } => enemy.hp <= enemy.max_hp * 0.60,
            ActiveForm::Mirror => enemy.hp <= enemy.max_hp * 0.30,
            ActiveForm::TrueForm => false,
        });
        let t = tick % 12;
        let forward = t == 1 || t == 2;
        let dz = enemy.z - p.z;
        let wanted = if wait || rt.m.phase != "fight" {
            [false; 6]
        } else {
            [
                t < 2,
                forward && p.facing < 0.0,
                forward && p.facing > 0.0,
                t == 2,
                dz < -0.2,
                dz > 0.2,
            ]
        };
        for i in 0..keys.len() {
            if wanted[i] != held[i] {
                app.hub.on_key_code(keys[i], wanted[i], false);
            }
        }
        held = wanted;
        app.sim_tick();
        app.resolve_results(); // same post-tick seam as GameApp::draw
        let rt = app.runtime.as_ref().unwrap();
        if let Some(boss) = &app.boss {
            if boss.telegraphing() {
                tell.get_or_insert((tick, boss.form()));
            } else if let Some((start, from)) = tell.take() {
                assert_eq!(tick - start, TELEGRAPH_FRAMES);
                assert_ne!(boss.form(), from);
                eprintln!("Tomb {from:?} -> {:?}: tell {start}..{tick}", boss.form());
                match boss.form() {
                    ActiveForm::Mirror => assert_eq!(rt.m.f[1].def.id, "mitsue"),
                    ActiveForm::TrueForm => {
                        assert_eq!(rt.m.f[1].def.id, rokugan_sim::iuchiban::TRUE_FORM.id)
                    }
                    _ => (),
                }
                if !matches!(boss.form(), ActiveForm::Stolen { .. }) {
                    phases.push(boss.form());
                }
            }
            assert_eq!(rt.shows_true_form(), boss.form() == ActiveForm::TrueForm);
        }
        if rt.over() {
            eprintln!(
                "{:?} winner={:?} wins={:?} ticks={}",
                rt.m.opts.p2,
                rt.m.winner,
                rt.m.f.each_ref().map(|f| f.wins),
                tick + 1
            );
            assert_eq!(rt.m.winner, Some(0), "lost to {}", rt.m.opts.p2);
            if is_boss {
                assert_eq!(phases, [ActiveForm::Mirror, ActiveForm::TrueForm]);
            }
            assert_eq!(app.flow.screen, Screen::Results);
            assert!(app.flow.story.as_ref().unwrap().won_bout);
            return;
        }
        app.pending_nav = MenuNav::default(); // redraw consumes this tick's combat edges
    }
    panic!("bout did not resolve");
}

#[test]
fn holding_mapped_confirm_skips_one_group_without_opening_the_bracket() {
    let cli = Cli {
        no_audio: true,
        ..Default::default()
    };
    let save = SaveFile::default();
    let hub = InputHub::headless(save.settings.input.clone());
    let mut app = GameApp::from_session(&cli, crate::app_root().unwrap(), None, save, hub).unwrap();
    confirm(&mut app);
    confirm(&mut app);
    app.hub.on_key_code(KeyCode::KeyJ, true, false);
    for _ in 0..45 {
        app.sim_tick();
    }
    assert!(matches!(
        app.flow.story.as_ref().unwrap().page(),
        Some(Page::Bracket(_))
    ));
    assert!(!app.pending_nav.confirm);
    for _ in 0..45 {
        app.sim_tick();
    }
    assert!(matches!(
        app.flow.story.as_ref().unwrap().page(),
        Some(Page::Bracket(_))
    ));
}

#[test]
fn quarterfinal_keys_drive_the_scene_presenter_from_bracket_to_fight() {
    use rokugan_story::model::CameraCue;
    let cli = Cli {
        no_audio: true,
        ..Default::default()
    };
    let save = SaveFile::default();
    let hub = InputHub::headless(save.settings.input.clone());
    let mut app = GameApp::from_session(&cli, crate::app_root().unwrap(), None, save, hub).unwrap();
    let sample = |app: &mut GameApp| {
        let frame = app.flow.story.as_ref().and_then(|r| r.staged_frame());
        // Replace only GPU submission/readback with observation of its actual CPU input.
        let result = app.scene_player.present(&app.root, frame, |world, frame| {
            Ok((
                frame.shot,
                frame.speaker,
                world.sample(frame, 16. / 9.).camera,
            ))
        });
        app.staged_overlay = result.is_some();
        result
    };
    confirm(&mut app);
    confirm(&mut app);
    while matches!(
        app.flow.story.as_ref().unwrap().page(),
        Some(Page::Scene { .. })
    ) {
        confirm(&mut app);
    }
    assert!(sample(&mut app).is_none()); // bracket
    confirm(&mut app);
    let (wide, _, establish) = sample(&mut app).unwrap();
    assert_eq!(wide, CameraCue::TwoShot);
    let mut cameras = vec![];
    for speaker in [0, 1, 0, 1, 0, 1] {
        for _ in 0..24 {
            app.sim_tick();
        }
        let snap = sample(&mut app).unwrap();
        assert_eq!(snap, sample(&mut app).unwrap());
        assert_eq!((snap.0, snap.1), (CameraCue::Single, Some(speaker)));
        assert_ne!(snap.2, establish);
        cameras.push(snap.2);
        assert!(app.runtime.is_none());
        confirm(&mut app);
    }
    assert_eq!(cameras[0], cameras[2]);
    assert_ne!(cameras[0], cameras[1]);
    assert!(sample(&mut app).is_none());
    assert_eq!(app.flow.screen, Screen::Match);
    assert_eq!(
        app.runtime.as_ref().unwrap().fighters,
        ["natsuko", "mitsue"]
    );
    assert!(app.save.story.dialogue_seen.contains("P16"));
}

#[test]
fn tier_one_story_keys_reach_true_form_ending_credits_and_saved_unlocks() {
    struct Profile(PathBuf);
    impl Drop for Profile {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let dir = std::env::temp_dir().join(format!("rokugan-story-end-{}", std::process::id()));
    fs::create_dir(&dir).unwrap(); // never reuse an existing profile
    let profile = Profile(dir);
    let path = profile.0.join("settings.json");
    let cli = Cli::parse(["--difficulty", "1", "--no-audio"].map(str::to_owned)).unwrap();
    let mut save = SaveFile {
        seed: cli.seed,
        difficulty: cli.difficulty,
        ..SaveFile::default()
    };
    // Intro duration must not depend on the audio bark overlap wall clock.
    save.settings.audio.voice_lang = rokugan_audio::VoiceLang::Off;
    let hub = InputHub::headless(save.settings.input.clone());
    let mut app = GameApp::from_session(
        &cli,
        crate::app_root().unwrap(),
        Some(path.clone()),
        save,
        hub,
    )
    .unwrap();
    confirm(&mut app);
    assert_eq!(app.menus.menu, Menu::Chapters);
    for _ in 0..travelers().position(|c| c.fighter == "mitsue").unwrap() {
        menu(&mut app, KeyCode::KeyS);
    }
    confirm(&mut app);
    let mut slots = Vec::new();
    let mut traveler_card = false;
    for _ in 0..250 {
        let Some(run) = &app.flow.story else { break };
        assert_eq!(run.chapter.fighter, "mitsue");
        match run.page().unwrap() {
            Page::Fight { slot, .. } => {
                slots.push(*slot);
                assert_eq!(app.flow.screen, Screen::Match);
                let setup = app.flow.setup.as_ref().unwrap();
                assert_eq!(setup.arena == BOSS_STAGE, slot.is_none());
                assert_eq!(
                    setup.fighters[1],
                    ["rensei", "shizue", "gendo", "gendo"][slots.len() - 1]
                );
                assert_eq!(app.boss.is_some(), slot.is_none());
                fight(&mut app);
            }
            Page::Scene {
                id: Some("mitsue.ending"),
                ..
            } if matches!(run.beat(), Some(Beat::Card(_))) => {
                assert_eq!(
                    run.beat(),
                    Some(&Beat::Card(
                        "The Iron Box goes north. Continue in Traveler."
                    ))
                );
                assert_eq!(app.flow.screen, Screen::Title);
                assert_eq!(slots.len(), 4);
                assert!(SaveFile::load(&path).story.completed_runs.is_empty());
                traveler_card = true;
            }
            _ => assert_eq!(app.flow.screen, Screen::Title),
        }
        confirm(&mut app);
    }
    assert!(traveler_card && app.flow.story.is_none());
    assert_eq!(
        slots,
        [
            Some(MatchSlot::Qf1),
            Some(MatchSlot::Sf1),
            Some(MatchSlot::Final),
            None
        ]
    );
    assert_eq!(app.menus.menu, Menu::Credits);
    confirm(&mut app); // render credits and use Return to title
    assert!(app.menus.on_main_menu());
    let saved = SaveFile::load(&path);
    assert_eq!(saved.difficulty, 1.0);
    assert_eq!(saved.story.completed_runs.len(), 1);
    let clear = &saved.story.completed_runs[0];
    assert_eq!(
        (clear.fighter.as_str(), clear.ending_kind),
        ("mitsue", EndingKind::True)
    );
    assert!(saved.story.dialogue_seen.contains("mitsue.ending"));
    assert!(saved.story.unlocks.credits && !saved.story.unlocks.box_hint_on_mitsue_card);
    assert!(selectable_stages(&saved.story).any(|(id, _)| id == BOSS_STAGE));
    eprintln!("reloaded {:?}, unlocks={:?}", clear, saved.story.unlocks);
    // The persisted flag also exposes the credits entry on a fresh title menu.
    drop(app);
    let hub = InputHub::headless(saved.settings.input.clone());
    let mut reloaded =
        GameApp::from_session(&cli, crate::app_root().unwrap(), Some(path), saved, hub).unwrap();
    menu(&mut reloaded, KeyCode::KeyW); // wrap from Story Mode to Quit
    menu(&mut reloaded, KeyCode::KeyW); // Story credits, immediately above Quit
    confirm(&mut reloaded);
    assert_eq!(reloaded.menus.menu, Menu::Credits);
}
