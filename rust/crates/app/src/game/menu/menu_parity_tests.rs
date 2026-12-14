use super::*;

fn fixture() -> GameApp {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let cli = Cli {
        no_audio: true,
        ..Default::default()
    };
    let save = SaveFile::default();
    let hub = InputHub::headless(save.settings.input.clone());
    GameApp::from_session(&cli, root, None, save, hub).unwrap()
}

fn frame(app: &mut GameApp, nav: MenuNav, events: Vec<egui::Event>) -> (Vec<String>, usize) {
    frame_at(app, nav, events, None)
}

fn frame_at(
    app: &mut GameApp,
    nav: MenuNav,
    events: Vec<egui::Event>,
    time: Option<f64>,
) -> (Vec<String>, usize) {
    let ctx = app.ui.context().clone();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 720.),
        )),
        events,
        time,
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| app.draw_app_overlay(ui, nav, &[]));
    fn inspect(shape: &egui::Shape, labels: &mut Vec<String>, images: &mut usize) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| inspect(s, labels, images)),
            egui::Shape::Text(text) => labels.push(text.galley.job.text.clone()),
            egui::Shape::Mesh(mesh) if matches!(mesh.texture_id, egui::TextureId::Managed(i) if i > 0) => {
                *images += 1
            }
            _ => {}
        }
    }
    let mut labels = Vec::new();
    let mut images = 0;
    for shape in &out.shapes {
        inspect(&shape.shape, &mut labels, &mut images);
    }
    out.textures_delta.clear();
    (labels, images)
}

#[test]
fn title_draws_painted_plate_and_pointer_takes_mode_cursor() {
    let mut app = fixture();
    let (labels, images) = frame(&mut app, MenuNav::default(), vec![]);
    assert!(labels.iter().any(|s| s == "剣風録"));
    for title in [
        "Arcade — Road of Blades",
        "Versus — 2 Players",
        "Story Mode",
        "Wardrobe",
        "Attract tour",
        "Quit",
    ] {
        assert!(
            labels.iter().any(|s| s == title),
            "missing title row {title}"
        );
    }
    assert!(
        images >= 3,
        "expected a painted plate and both static travelers"
    );
    frame(
        &mut app,
        MenuNav::default(),
        vec![egui::Event::PointerMoved(egui::pos2(640., 350.))],
    );
    assert_eq!(app.menus.cursor, 3, "hover should activate Versus CPU");
    frame(
        &mut app,
        MenuNav {
            confirm: true,
            ..Default::default()
        },
        vec![],
    );
    assert_eq!(app.flow.screen, Screen::Characters(Mode::VersusCpu));
}

#[test]
fn character_grid_moves_by_five_and_keeps_locked_traveler_visible() {
    let mut app = fixture();
    app.apply_ui_action(FrameAction::Navigate(Screen::Characters(Mode::VersusCpu)));
    let count = rokugan_sim::data::ROSTER.len();
    let (grid, images) = frame(
        &mut app,
        MenuNav {
            down: true,
            ..Default::default()
        },
        vec![],
    );
    assert_eq!(
        images,
        1 + count + 2,
        "expected all 15 grid tiles, backdrop and both busts"
    );
    assert_eq!(grid.iter().filter(|s| *s == "BOSS").count(), 5);
    assert!(grid.iter().any(|s| s == "Yasurugi"));
    assert!(grid.iter().any(|s| s == "Num0"));
    assert!(!grid.iter().any(|s| s.contains("Move: stick") || s == "蟹"));
    assert_eq!(app.menus.cursor, 5);
    frame(
        &mut app,
        MenuNav {
            confirm: true,
            ..Default::default()
        },
        vec![],
    );
    let (labels, _) = frame(&mut app, MenuNav::default(), vec![]);
    assert_eq!(app.menus.fighters[0], "mitsue");
    assert!(labels.iter().any(|s| s == "✔"));
    assert!(
        labels
            .iter()
            .any(|s| s == &app.ui.roster().get("mitsue").unwrap().name)
    );
    frame(
        &mut app,
        MenuNav {
            back: true,
            ..Default::default()
        },
        vec![],
    );
    assert_eq!(app.menus.cursor, 5);
}

#[test]
fn stage_grid_draws_all_painted_tiles_and_random_respects_unlocks() {
    let mut app = fixture();
    app.apply_ui_action(FrameAction::Navigate(Screen::Stages(Mode::Versus)));
    let (labels, images) = frame(&mut app, MenuNav::default(), vec![]);
    assert!(labels.iter().any(|s| s == "運"));
    assert!(labels.iter().any(|s| s == "Random: pick the first tile"));
    assert!(!labels.iter().any(|s| s.contains("Clear a story chapter")));
    assert!(labels.iter().any(|s| s == "Crab battlements at dusk"));
    assert_eq!(images, 1 + rokugan_render::ARENAS.len());
    frame(
        &mut app,
        MenuNav {
            down: true,
            ..Default::default()
        },
        vec![],
    );
    assert_eq!(app.menus.cursor, 4);
    assert!(!labels.iter().any(|s| s == "Tomb of Iuchiban"));
    app.save.story.unlocks.tomb_stage_versus = true;
    let (unlocked, images) = frame(&mut app, MenuNav::default(), vec![]);
    assert!(unlocked.iter().any(|s| s == "Tomb of Iuchiban"));
    assert_eq!(images, 2 + rokugan_render::ARENAS.len());
}

#[test]
fn boss_tiles_are_visible_without_expanding_the_traveler_pool() {
    let mut app = fixture();
    app.apply_ui_action(FrameAction::Navigate(Screen::Characters(Mode::Arcade)));
    let idle = MenuNav::default();
    let (labels, _) = frame(&mut app, idle, vec![]);
    assert_eq!(labels.iter().filter(|s| *s == "BOSS").count(), 5);
    let pos = egui::pos2(420., 516.);
    frame(
        &mut app,
        idle,
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    frame(
        &mut app,
        idle,
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(app.menus.cursor, 0);
    assert!(app.flow.road.is_none());
    frame(&mut app, MenuNav { up: true, ..idle }, vec![]);
    assert_eq!(
        app.menus.cursor, 5,
        "keyboard must wrap among the two playable rows"
    );
}

#[test]
fn stage_confirm_presents_versus_and_loading_before_combat() {
    let mut app = fixture();
    let mode = Mode::VersusCpu;
    let idle = MenuNav::default();
    app.apply_ui_action(FrameAction::Navigate(Screen::Stages(mode)));
    app.menus.fighters = ["natsuko".into(), "haruki".into()];
    frame_at(
        &mut app,
        MenuNav {
            right: true,
            confirm: true,
            ..idle
        },
        vec![],
        Some(10.),
    );
    assert!(
        app.runtime.is_none(),
        "stage confirmation must not block on the loader before VS is drawn"
    );
    assert!(!app.flow.sim_active());
    let (opening, art) = frame_at(&mut app, idle, vec![], Some(10.5));
    for item in ["VS", "Hiruma Natsuko", "Isawa Haruki", "The Kaiu Wall"] {
        assert!(opening.iter().any(|s| s == item), "missing VS label {item}");
    }
    assert_eq!(art, 3, "arena plate plus two portraits");
    let (loading, _) = frame_at(&mut app, idle, vec![], Some(10.65));
    assert!(loading.iter().any(|s| s == "Loading…"));
    assert!(
        app.runtime.is_none(),
        "a loading frame must draw before synchronous startup"
    );
    frame_at(&mut app, idle, vec![], Some(10.85));
    assert!(app.runtime.is_some());
    assert!(
        !app.flow.sim_active(),
        "loaded runtime must not tick behind the transition"
    );
    let (ready, _) = frame_at(&mut app, idle, vec![], Some(11.));
    assert!(ready.iter().any(|s| s == "Ready"));
    frame_at(&mut app, idle, vec![], Some(12.61));
    assert_eq!(app.flow.screen, Screen::Match);
    assert_eq!(app.flow.setup.as_ref().unwrap().arena, "kaiu_wall");
    assert_eq!(app.runtime.as_ref().unwrap().m.pf, 0.);
}

#[test]
fn encounter_handoff_retires_the_painted_intro_and_starts_once() {
    // Inject only the native opener/poll result. The painted menu, Flow, input
    // hub and match allocation/ticks are real; no media file or HWND needed.
    enum Exit { Missing, Ended, ErrorBeforePlay, Skip }
    for exit in [Exit::Missing, Exit::Ended, Exit::ErrorBeforePlay, Exit::Skip] {
        let mut app = fixture();
        app.open_encounter = match exit {
            Exit::Missing => |_, _, _, _| None,
            Exit::Ended => |_, _, movie, _| {
                assert_eq!(movie, crate::encounter::WINTER_COURT);
                let mut playing = true;
                Some(Box::new(move || std::mem::take(&mut playing)))
            },
            Exit::ErrorBeforePlay => |_, _, _, _| Some(Box::new(|| false)),
            Exit::Skip => |_, _, _, _| Some(Box::new(|| true)),
        };
        let setup = MatchSetup {
            mode: Mode::VersusCpu,
            fighters: ["natsuko".into(), "rensei".into()],
            outfits: [Some("03-miko".into()), Some("kabuki".into())],
            arena: "kaiu_wall".into(),
        };
        app.apply_ui_action(FrameAction::Navigate(Screen::Stages(setup.mode)));
        app.menus.versus = Some(painted::VersusIntro::preview(setup.clone(), 0.));
        let idle = MenuNav::default();
        frame_at(&mut app, idle, vec![], Some(0.65));
        frame_at(&mut app, idle, vec![], Some(0.85));
        if matches!(exit, Exit::Missing) {
            assert!(app.encounter.is_none() && app.runtime.is_some());
            assert_eq!(app.flow.screen, Screen::Stages(setup.mode));
            let (labels, _) = frame_at(&mut app, idle, vec![], Some(1.));
            assert!(labels.iter().any(|s| s == "Ready"));
            frame_at(&mut app, idle, vec![], Some(2.6));
            assert_eq!(app.flow.screen, Screen::Match);
            continue;
        }
        assert!(app.encounter.is_some() && app.runtime.is_none());
        assert!(app.menus.versus.is_none(), "film must not leave a failed VS card");
        assert_eq!(app.flow.screen, Screen::Match);
        if !matches!(exit, Exit::ErrorBeforePlay) {
            assert!(!app.advance_encounter(false), "still playing");
        }
        app.pending_nav.pause = true;
        app.key_edge = Some(KeyCode::Escape);
        app.hub.on_key_code(KeyCode::Escape, true, false);
        assert!(app.advance_encounter(matches!(exit, Exit::Skip)), "skip or terminal player update");
        assert!(app.pending_nav.is_idle() && app.key_edge.is_none() && app.discard_ui_edges);
        app.sim_tick();
        assert_eq!(app.flow.screen, Screen::Match, "stale Escape must not pause");
        assert!(app.flow.sim_active());
        let rt = app.runtime.as_ref().unwrap();
        assert_eq!(rt.fighters, setup.fighters);
        assert_eq!(app.flow.setup.as_ref().unwrap().outfits, setup.outfits);
        let time = rt.m.pf;
        assert!(time > 0., "first playable tick must advance the bout");
        assert!(!app.advance_encounter(true), "late completion must not relaunch");
        assert_eq!(app.runtime.as_ref().unwrap().m.pf, time);
        app.hub.on_key_code(KeyCode::Escape, true, false);
        app.sim_tick();
        assert_eq!(app.flow.screen, Screen::Pause, "fresh input still works");
        app.open_encounter = |_, _, _, _| panic!("restart must not reopen the movie");
        app.apply_ui_action(FrameAction::Restart);
        assert_eq!(app.flow.screen, Screen::Match);
        assert_eq!(app.runtime.as_ref().unwrap().m.pf, 0.);
    }
}

#[test]
fn encounter_skip_repeat_cannot_pause_but_a_fresh_press_can() {
    let mut app = fixture();
    use ElementState::{Pressed, Released};
    for skip in [KeyCode::Escape, KeyCode::Enter, KeyCode::Space] {
        app.encounter_skip_key = Some(skip);
        assert!(!app.ignore_skip_repeat(KeyCode::ArrowRight, Pressed, false, false));
        assert!(app.ignore_skip_repeat(skip, Pressed, true, false));
        assert!(app.ignore_skip_repeat(skip, Pressed, false, true));
        assert!(!app.ignore_skip_repeat(skip, Released, false, false));
        assert!(!app.ignore_skip_repeat(skip, Pressed, false, false));
        assert!(app.encounter_skip_key.is_none());
        app.encounter_skip_key = Some(skip);
        assert!(!app.ignore_skip_repeat(skip, Pressed, false, false), "lost key-up must not eat a new press");
    }
}

#[test]
fn encounter_volume_honors_both_mute_controls() {
    let mut app = fixture();
    app.save.settings.audio.voice = 0.375;
    for lang in [rokugan_audio::VoiceLang::Ja, rokugan_audio::VoiceLang::En, rokugan_audio::VoiceLang::Off] {
        app.save.settings.audio.voice_lang = lang;
        app.cli.no_audio = true;
        assert_eq!(app.encounter_volume(), 0.);
        app.cli.no_audio = false;
        assert_eq!(app.encounter_volume(), if lang == rokugan_audio::VoiceLang::Off { 0. } else { 0.375 });
    }
}

#[test]
fn hud_lethal_ko_draws_the_high_brush_without_a_center_panel() {
    let mut app = fixture();
    app.apply_ui_action(FrameAction::Start(MatchSetup {
        mode: Mode::Versus,
        fighters: ["natsuko".into(), "haruki".into()],
        outfits: [None, None],
        arena: "kaiu_wall".into(),
    }));
    let bout = &mut app.runtime.as_mut().unwrap().m;
    bout.f[1].hp = 0.;
    let mut hooks = TickHooks::new(
        Some(AudioMatchHooks::new(&mut app.engine)),
        &mut app.hud,
        &mut app.counts,
        0,
    );
    bout.ko(0, 1, None, &mut hooks);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 720.));
    let flash = |app: &mut GameApp, settings: &Settings| {
        app.ui.render(&AppFlow {
            screen: Screen::Match,
            bout: app.runtime.as_ref().map(|rt| &rt.m),
            settings: Some(settings),
            ..Default::default()
        });
        let mut out = app.ui.take_output().unwrap();
        let hit = out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.rect == screen && r.fill.a() > 200 && r.fill.r() == r.fill.g()));
        out.textures_delta.clear();
        hit
    };
    let off: Settings =
        serde_json::from_value(serde_json::json!({"video": {"screen_flash": false}})).unwrap();
    let flashed = flash(&mut app, &Settings::default());
    let opted_out = !flash(&mut app, &off);
    for _ in 0..25 {
        app.sim_tick();
    }
    let bout = &app.runtime.as_ref().unwrap().m;
    app.ui.render(&AppFlow {
        screen: Screen::Match,
        bout: Some(bout),
        ..Default::default()
    });
    let mut out = app.ui.take_output().unwrap();
    let center = screen.center();
    let mut brush = egui::Rect::NOTHING;
    let mut wash = false;
    let mut centered = None;
    for entry in &out.shapes {
        match &entry.shape {
            egui::Shape::Text(g) if g.galley.job.text == "一本！ Ippon!" => {
                brush = brush.union(g.visual_bounding_rect());
            }
            egui::Shape::Rect(r) if r.rect == screen && r.fill.a() > 0 => wash = true,
            egui::Shape::Rect(r) if r.rect.contains(center) && r.rect.width() < screen.width() => {
                centered = Some(r.rect);
            }
            _ => {}
        }
    }
    out.textures_delta.clear();
    assert!(
        centered.is_none(),
        "a panel still covers the fighters at screen center: {centered:?}"
    );
    assert!(
        brush.is_positive() && brush.top() >= 75. && brush.bottom() <= 225.,
        "Ippon ink must stay in the upper strip (including the Latin descenders): {brush:?}"
    );
    assert!(wash, "the slow-motion wash must be separate from the brush");
    assert!(
        flashed && opted_out,
        "the first KO frame must flash only when enabled"
    );
}

#[test]
fn wave3_wardrobe_distinguishes_browsing_from_equipping() {
    let mut app = fixture();
    let fighter = travelers().next().unwrap().fighter;
    let fighters = [fighter.to_owned(), fighter.to_owned()];
    let look = app.ui.outfits().outfits_for(fighter)[0].clone();
    app.apply_ui_action(FrameAction::Navigate(Screen::Wardrobe));
    let (labels, images) = frame(&mut app, MenuNav::default(), vec![]);
    for title in ["Choose a fighter", "Outfit", "Stock", "✓ Equipped"] {
        assert!(
            labels.iter().any(|s| s == title),
            "missing wardrobe label {title}"
        );
    }
    assert!(
        images >= 4,
        "painted stage, roster busts and software preview"
    );
    let (labels, _) = frame(
        &mut app,
        MenuNav {
            right: true,
            ..Default::default()
        },
        vec![],
    );
    assert!(labels.iter().any(|s| s == &look.name));
    assert_eq!(app.menus.wardrobe.picks(&fighters), [None, None]);
    frame(
        &mut app,
        MenuNav {
            confirm: true,
            ..Default::default()
        },
        vec![],
    );
    assert_eq!(app.menus.wardrobe.picks(&fighters), [Some(look.id), None]);
}

fn boss_fixture() -> GameApp {
    let mut app = fixture();
    let run = rokugan_story::bracket::run_for("natsuko").unwrap();
    app.apply_ui_action(FrameAction::Start(MatchSetup {
        mode: Mode::Versus,
        fighters: [run.player.into(), run.final_opponent().into()],
        arena: BOSS_STAGE.into(),
        outfits: [None, None],
    }));
    app.boss = Some(BossBout::new(run));
    let m = &mut app.runtime.as_mut().unwrap().m;
    m.phase = "fight";
    m.f[1].max_hp = rokugan_story::iuchiban::SHARED_HP_POOL;
    m.f[1].hp = m.f[1].max_hp;
    app
}

#[test]
fn boss_overlay_pairs_stable_identity_with_mask_portraits_and_shared_ko_quote() {
    let mut app = boss_fixture();
    assert!(app.uses_app_overlay());
    let (labels, images) = frame(&mut app, MenuNav::default(), vec![]);
    assert!(
        labels.contains(&"Iuchiban".into()) && labels.contains(&app.boss.as_ref().unwrap().label())
    );
    assert_eq!(images, 2, "player and active mask portraits");
    let m = &mut app.runtime.as_mut().unwrap().m;
    m.phase = "ko";
    m.ko_winner = Some(0);
    m.pf = 160.;
    m.quote = Some("The Wall stands.".into());
    let (labels, _) = frame(&mut app, MenuNav::default(), vec![]);
    // The shared KO plate follows the JS nameplate language: quotes wrapped in
    // the “ ” glyphs around the raw winner line.
    assert!(labels.contains(&"“The Wall stands.”".into()));
}

#[test]
fn boss_shared_damage_trail_holds_and_drains_once_per_tick_not_redraw() {
    let mut app = boss_fixture();
    let ctx = app.ui.context().clone();
    let observe = |app: &mut GameApp| {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 720.),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| app.draw_app_overlay(ui, MenuNav::default(), &[]));
        out.textures_delta.clear();
        let mut xs = Vec::new();
        for s in &out.shapes {
            if let egui::Shape::Mesh(mesh) = &s.shape {
                for v in &mesh.vertices {
                    if v.pos.x > 640. && v.color == egui::Color32::from_rgb(200, 32, 32) {
                        xs.push(v.pos.x);
                    }
                }
            }
        }
        xs.into_iter()
            .reduce(f32::max)
            .expect("right-side damage trail")
    };
    observe(&mut app);
    let m = &mut app.runtime.as_mut().unwrap().m;
    m.f[1].hp *= 0.2;
    m.f[1].flash = 6.;
    m.time += 1. / 60.;
    let damaged = observe(&mut app);
    let m = &mut app.runtime.as_mut().unwrap().m;
    m.f[1].flash = 0.;
    m.time += 29. / 60.;
    assert_eq!(damaged, observe(&mut app));
    app.runtime.as_mut().unwrap().m.time += 10. / 60.;
    let drained = observe(&mut app);
    assert!(drained < damaged - 20. && drained > damaged - 35.);
    assert_eq!(drained, observe(&mut app));
}
