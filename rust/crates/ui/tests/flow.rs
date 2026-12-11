use rokugan_input::MenuNav;
use rokugan_ui::{AppFlow, FrameAction, Mode, Screen, Ui, data};

#[test]
fn title_to_match_through_keyboard_or_pad_actions() {
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    ui.resize([1280, 720], 1.25);
    let nav = MenuNav {
        confirm: true,
        ..Default::default()
    };
    let mut flow = AppFlow {
        nav,
        ..Default::default()
    };
    assert!(matches!(
        ui.render(&flow),
        FrameAction::Navigate(Screen::Characters(Mode::Arcade))
    ));
    flow.screen = Screen::Characters(Mode::Arcade);
    flow.nav = MenuNav::default();
    assert!(matches!(ui.render(&flow), FrameAction::None));
    flow.nav = nav;
    assert!(matches!(
        ui.render(&flow),
        FrameAction::Navigate(Screen::Stages(Mode::Arcade))
    ));
    flow.screen = Screen::Stages(Mode::Arcade);
    let FrameAction::Start(setup) = ui.render(&flow) else {
        panic!("expected match setup")
    };
    assert_eq!(setup.mode, Mode::Arcade);
    assert!(ui.arenas().get(&setup.arena).is_some());
    assert!(
        setup
            .fighters
            .iter()
            .all(|id| ui.roster().get(id).is_some())
    );
    let mut frame = ui.take_output().unwrap();
    assert_eq!(frame.pixels_per_point, 1.25);
    frame.textures_delta.clear();
    assert!(
        !ui.context()
            .tessellate(frame.shapes, frame.pixels_per_point)
            .is_empty()
    );
}

fn label_rect(frame: &rokugan_ui::egui::FullOutput, label: &str) -> rokugan_ui::egui::Rect {
    use rokugan_ui::egui::{Rect, Shape};
    fn find(shape: &Shape, label: &str) -> Option<Rect> {
        match shape {
            Shape::Text(t) if t.galley.text() == label => {
                Some(Rect::from_min_size(t.pos, t.galley.size()))
            }
            Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, label)),
            _ => None,
        }
    }
    frame
        .shapes
        .iter()
        .find_map(|item| find(&item.shape, label))
        .unwrap_or_else(|| panic!("label not laid out: {label}"))
}

#[test]
fn title_layout_and_scripted_options_click() {
    use rokugan_ui::egui::{Event, Modifiers, PointerButton, RawInput, pos2};
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    let flow = AppFlow::default();
    let a = ui.render(&flow);
    assert!(matches!(a, FrameAction::None));
    let mut frame = ui.take_output().unwrap();
    frame.textures_delta.clear();
    let title = label_rect(&frame, "Rokugan Showdown");
    let arcade = label_rect(&frame, "Arcade  ·  Road of Blades");
    let options = label_rect(&frame, "Options");
    // Geometry golden (logical points with tolerant bounds, not font raster pixels).
    assert!(
        (title.min.x - 16.).abs() < 2. && (title.min.y - 38.).abs() < 12.,
        "{title:?}"
    );
    assert!(title.max.y < arcade.min.y && arcade.min.y + 170. < options.min.y);
    let pos = options.center();
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    ui.set_raw_input(RawInput {
        events: vec![Event::PointerMoved(pos2(pos.x, pos.y)), button(true)],
        ..Default::default()
    });
    assert!(matches!(ui.render(&flow), FrameAction::None));
    ui.set_raw_input(RawInput {
        events: vec![button(false)],
        ..Default::default()
    });
    assert!(matches!(
        ui.render(&flow),
        FrameAction::Navigate(Screen::Options)
    ));
    let mut flow = AppFlow {
        screen: Screen::Options,
        nav: MenuNav {
            down: true,
            ..Default::default()
        },
        ..Default::default()
    };
    for _ in 0..5 {
        ui.render(&flow);
    } // Audio precedes Video
    flow.nav = MenuNav {
        confirm: true,
        ..Default::default()
    };
    assert!(matches!(ui.render(&flow), FrameAction::None)); // toggle fullscreen
    flow.nav = MenuNav {
        down: true,
        ..Default::default()
    };
    for _ in 0..4 {
        ui.render(&flow); // navigate to Screen flash in the Video section
    }
    flow.nav = MenuNav {
        confirm: true,
        ..Default::default()
    };
    assert!(matches!(ui.render(&flow), FrameAction::None)); // disable flash
    flow.nav = MenuNav {
        up: true,
        ..Default::default()
    };
    for _ in 0..9 {
        ui.render(&flow); // return to Music
    }
    ui.render(&flow); // wrap to Back
    ui.render(&flow); // Apply
    flow.nav = MenuNav {
        confirm: true,
        ..Default::default()
    };
    let FrameAction::ApplySettings(settings) = ui.render(&flow) else {
        panic!("expected settings commit");
    };
    assert!(settings.video.fullscreen);
    assert!(!settings.video.screen_flash);
    let json = serde_json::to_string(&settings).unwrap();
    let round_trip: rokugan_ui::Settings = serde_json::from_str(&json).unwrap();
    assert!(!round_trip.video.screen_flash);
    assert_eq!(round_trip.audio, settings.audio);
}

#[test]
fn rebinding_ignores_reserved_key_and_applies_physical_key() {
    use rokugan_input::KeyAction;
    use winit::keyboard::KeyCode;
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    let mut flow = AppFlow {
        screen: Screen::Options,
        nav: MenuNav {
            down: true,
            ..Default::default()
        },
        ..Default::default()
    };
    // The new Screen flash row lives before the input bindings.
    for _ in 0..12 {
        ui.render(&flow);
    }
    flow.nav = MenuNav {
        confirm: true,
        ..Default::default()
    };
    ui.render(&flow);
    flow.nav = MenuNav::default();
    flow.key_pressed = Some(KeyCode::KeyQ);
    ui.render(&flow);
    flow.key_pressed = Some(KeyCode::F12);
    ui.render(&flow);
    flow.key_pressed = None;
    flow.nav = MenuNav {
        down: true,
        ..Default::default()
    };
    for _ in 0..26 {
        ui.render(&flow);
    }
    flow.nav = MenuNav {
        confirm: true,
        ..Default::default()
    };
    let FrameAction::ApplySettings(settings) = ui.render(&flow) else {
        panic!("did not apply keymap");
    };
    assert_eq!(
        settings.input.resolve().keys[0].codes(KeyAction::DepthAway),
        &[KeyCode::F12]
    );
}

#[test]
fn training_hud_renders_bout_data_and_emits_pause() {
    use rokugan_audio::{AudioEngine, AudioSettings, hooks::AudioMatchHooks};
    use rokugan_sim::matchsim::{Match, MatchOpts, Training};
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    let mut audio = AudioEngine::headless(AudioSettings::default(), None);
    let mut opts = MatchOpts::new("natsuko", "sachiko", 42);
    opts.training = Training::Basic;
    let mut bout = Match::new(&mut AudioMatchHooks::new(&mut audio), opts);
    bout.f[0].rage = 100.;
    bout.combo[0] = 3.;
    let mut flow = AppFlow {
        screen: Screen::Match,
        mode: Some(Mode::Training),
        bout: Some(&bout),
        feedback: [None, Some(rokugan_ui::Feedback::Block)],
        ..Default::default()
    };
    assert!(matches!(ui.render(&flow), FrameAction::None));
    let mut frame = ui.take_output().unwrap();
    frame.textures_delta.clear();
    for label in ["ROUND 1", "SUPER READY", "3  HITS", "BLOCK"] {
        assert!(label_rect(&frame, label).is_positive());
    }
    flow.nav = MenuNav {
        pause: true,
        ..Default::default()
    };
    assert!(matches!(
        ui.render(&flow),
        FrameAction::Navigate(Screen::Pause)
    ));
}

#[test]
fn wave3_pause_centers_actions_and_preserves_resume() {
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    let mut flow = AppFlow {
        screen: Screen::Pause,
        mode: Some(Mode::Training),
        ..Default::default()
    };
    ui.render(&flow);
    let mut frame = ui.take_output().unwrap();
    frame.textures_delta.clear();
    let title = label_rect(&frame, "Paused");
    let resume = label_rect(&frame, "Resume");
    assert!(
        (title.center().x - 640.).abs() < 3. && title.min.y > 120.,
        "{title:?}"
    );
    assert!((resume.center().x - 640.).abs() < 3. && title.max.y < resume.min.y);
    flow.nav = MenuNav {
        back: true,
        ..Default::default()
    };
    assert!(matches!(ui.render(&flow), FrameAction::Resume));
}

#[test]
fn wave3_options_shows_audio_video_and_gameplay_in_one_panel() {
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    ui.render(&AppFlow {
        screen: Screen::Options,
        ..Default::default()
    });
    let mut frame = ui.take_output().unwrap();
    frame.textures_delta.clear();
    let title = label_rect(&frame, "Options");
    let audio = label_rect(&frame, "Audio");
    let video = label_rect(&frame, "Video");
    let flash = label_rect(&frame, "Screen flash");
    let gameplay = label_rect(&frame, "Gameplay");
    assert!((title.center().x - 640.).abs() < 3.);
    assert!(title.max.y < audio.min.y && audio.max.y < video.min.y);
    assert!(video.max.y < flash.min.y && flash.max.y < gameplay.min.y && gameplay.min.y < 640.);

    use rokugan_ui::egui::{Event, Modifiers, PointerButton, RawInput, pos2};
    let pos = pos2(670., label_rect(&frame, "Music").center().y);
    let mut flow = AppFlow {
        screen: Screen::Options,
        ..Default::default()
    };
    for pressed in [true, false] {
        ui.set_raw_input(RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        });
        assert!(matches!(ui.render(&flow), FrameAction::None));
    }
    flow.nav.up = true;
    ui.render(&flow); // Music -> Back
    ui.render(&flow); // Back -> Apply
    flow.nav = MenuNav {
        confirm: true,
        ..Default::default()
    };
    let FrameAction::ApplySettings(settings) = ui.render(&flow) else {
        panic!("expected Apply");
    };
    assert!(
        (0.20..=0.35).contains(&settings.audio.music),
        "{}",
        settings.audio.music
    );
}

#[test]
fn wave3_training_shows_live_tables_and_keeps_hitbox_hotkey() {
    use rokugan_audio::{AudioEngine, AudioSettings, hooks::AudioMatchHooks};
    use rokugan_sim::matchsim::{Adv, HistEntry, Match, MatchOpts, TrainInfo, Training};
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    let mut audio = AudioEngine::headless(AudioSettings::default(), None);
    let mut opts = MatchOpts::new("natsuko", "sachiko", 42);
    opts.training = Training::Basic;
    let mut bout = Match::new(&mut AudioMatchHooks::new(&mut audio), opts);
    let train = bout.train.as_mut().unwrap();
    train.boxes = true;
    train.hist.push(HistEntry {
        tok: "6 A".into(),
        f: 11.,
    });
    train.info = Some(TrainInfo {
        name: "Measured strike",
        startup: 8.,
        active: 3.,
        recovery: 13.,
        on_block: Some(Adv::Num(-4.)),
        on_hit: Some(Adv::Num(7.)),
        dmg: 23.,
    });
    let flow = AppFlow {
        screen: Screen::Match,
        bout: Some(&bout),
        ..Default::default()
    };
    for _ in 0..2 {
        ui.render(&flow);
    }
    let mut frame = ui.take_output().unwrap();
    frame.textures_delta.clear();
    let history = label_rect(&frame, "6 A");
    assert!((125. ..170.).contains(&history.min.y));
    assert!(history.min.x < label_rect(&frame, "Measured strike").min.x);
    for text in ["12", "−4", "+7", "Boxes: on", "Hurt", "Hit"] {
        label_rect(&frame, text);
    }
    use rokugan_ui::egui::{Event, Key, Modifiers, RawInput};
    ui.set_raw_input(RawInput {
        events: vec![Event::Key {
            key: Key::G,
            physical_key: Some(Key::G),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    });
    assert!(matches!(
        ui.render(&flow),
        FrameAction::Training(rokugan_ui::TrainingAction::ToggleHitboxes)
    ));
}

#[test]
fn wave3_final_quote_rises_before_results_and_results_keep_rematch() {
    use rokugan_audio::{AudioEngine, AudioSettings, hooks::AudioMatchHooks};
    use rokugan_sim::matchsim::{Match, MatchOpts};
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    let mut audio = AudioEngine::headless(AudioSettings::default(), None);
    let mut hooks = AudioMatchHooks::new(&mut audio);
    let mut bout = Match::new(&mut hooks, MatchOpts::new("natsuko", "sachiko", 42));
    bout.phase = "ko";
    bout.ko_winner = Some(0);
    bout.f[0].wins = bout.opts.rounds - 1.;
    bout.pf = 140.;
    bout.ko_step(&mut hooks);
    bout.pf = 167.;
    // The Match-screen plaque wraps the winner's quote in the JS glyphs: js/ui.js
    // victory() renders the line in a <q> and css/style.css:209 sets
    // quotes: '“' '”'. The results ribbon keeps the bare blockquote line (ui.js
    // results()).
    let raw_quote = bout.quote.clone().unwrap();
    let quote = format!("“{raw_quote}”");
    ui.render(&AppFlow {
        screen: Screen::Match,
        bout: Some(&bout),
        ..Default::default()
    });
    let mut frame = ui.take_output().unwrap();
    frame.textures_delta.clear();
    assert!(label_rect(&frame, &quote).min.y > 520.);
    bout.pf = 320.;
    bout.ko_step(&mut hooks);
    let mut flow = AppFlow {
        screen: Screen::Results,
        bout: Some(&bout),
        ..Default::default()
    };
    ui.render(&flow);
    let mut frame = ui.take_output().unwrap();
    frame.textures_delta.clear();
    let rematch = label_rect(&frame, "Rematch");
    assert!((rematch.center().x - 640.).abs() < 3.);
    assert!(label_rect(&frame, &raw_quote).max.y < rematch.min.y);
    let character_select = label_rect(&frame, "Character select").center();
    flow.nav.confirm = true;
    assert!(matches!(ui.render(&flow), FrameAction::Rematch));
    flow.nav = MenuNav::default();
    // First mouse entry has a PointerMoved event even when egui has no
    // previous cursor position from which to compute a non-zero delta.
    ui.set_raw_input(rokugan_ui::egui::RawInput {
        events: vec![rokugan_ui::egui::Event::PointerMoved(character_select)],
        ..Default::default()
    });
    assert!(matches!(ui.render(&flow), FrameAction::None));
    flow.nav.confirm = true;
    assert!(matches!(
        ui.render(&flow),
        FrameAction::Navigate(Screen::Characters(Mode::Versus))
    ));
}

#[test]
fn super_cut_in_uses_activating_slot_and_expires_with_freeze() {
    use rokugan_audio::{AudioEngine, AudioSettings, hooks::AudioMatchHooks};
    use rokugan_sim::{
        fighter::{BufferedIntent, Intent},
        matchsim::{Match, MatchOpts},
    };
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    let mut audio = AudioEngine::headless(AudioSettings::default(), None);
    let mut hooks = AudioMatchHooks::new(&mut audio);
    for slot in 0..2 {
        let mut m = Match::new(&mut hooks, MatchOpts::new("natsuko", "yasurugi", 42));
        m.phase = "fight";
        let sp = &m.f[slot].def.super_move;
        let f = &mut m.f[slot];
        f.to_neutral();
        f.rage_t = 600.;
        f.rage = 100.;
        f.buffer = Some(BufferedIntent {
            intent: Intent {
                super_req: true,
                btn: Some("C"),
                ..Intent::neutral()
            },
            t: 10.,
            rising: false,
        });
        let mut input = rokugan_input::ScriptedInput::new();
        input.commit();
        m.step(&mut input, &mut hooks);
        assert_eq!(m.freeze, 48.);
        assert_eq!(
            m.f[slot].move_.as_ref().and_then(|mv| mv.def).unwrap().name,
            sp.name
        );
        for elapsed in 0..=48 {
            if elapsed != 0 {
                input.commit();
                m.step(&mut input, &mut hooks);
            }
            let freeze = m.freeze;
            let visible = freeze > 0. && freeze < 48.;
            if ![48., 47., 30., 1., 0.].contains(&freeze) {
                continue;
            }
            ui.render(&AppFlow {
                screen: Screen::Match,
                bout: Some(&m),
                ..Default::default()
            });
            let mut out = ui.take_output().unwrap();
            out.textures_delta.clear();
            let title = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    rokugan_ui::egui::Shape::Text(t) if t.galley.text() == sp.name => Some(t),
                    _ => None,
                })
                .last();
            assert_eq!(
                title.is_some(),
                visible,
                "slot {slot} freeze {freeze}: {}",
                sp.name
            );
            if let Some(t) = title {
                assert!(t.pos.y > 65. && t.pos.y < 246.);
            }
        }
    }
}

#[test]
fn ko_brush_tracks_the_retained_finish_cause() {
    // The KO brush language is event-sourced in JS (game.js announces 一閃 ISSEN
    // only for m.super finishes); the port retains the cause on Match so a
    // snapshot-only HUD can tell the three plates apart. Same brush geometry and
    // color family as menu_parity_tests' ippon-ink gate — same slot, new text.
    use rokugan_audio::{AudioEngine, AudioSettings, hooks::AudioMatchHooks};
    use rokugan_sim::matchsim::{Match, MatchOpts};
    fn labels_for(bout: &Match) -> Vec<String> {
        let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
        ui.render(&AppFlow {
            screen: Screen::Match,
            bout: Some(bout),
            ..Default::default()
        });
        let mut out = ui.take_output().unwrap();
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                rokugan_ui::egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }
    // Super finish -> 一閃 ISSEN (never the Ippon brush). hitstop 1 puts the
    // cue at elapsed 25/60 s — mid-brush, alpha 1, same window the app-side
    // ippon-ink gate renders in.
    let mut m = Match::new(
        &mut AudioMatchHooks::new(&mut AudioEngine::headless(AudioSettings::default(), None)),
        MatchOpts::new("natsuko", "sachiko", 42),
    );
    m.phase = "ko";
    m.ko_winner = Some(0);
    m.super_finish = true;
    m.hitstop = 1.;
    let labels = labels_for(&m);
    assert!(labels.iter().any(|l| l == "一閃 ISSEN"), "{labels:?}");
    assert!(!labels.iter().any(|l| l.contains("Ippon")), "{labels:?}");

    // Ordinary lethal finish -> 一本！ Ippon! (unchanged).
    let mut m = Match::new(
        &mut AudioMatchHooks::new(&mut AudioEngine::headless(AudioSettings::default(), None)),
        MatchOpts::new("natsuko", "sachiko", 42),
    );
    m.phase = "ko";
    m.ko_winner = Some(0);
    m.hitstop = 1.;
    let labels = labels_for(&m);
    assert!(labels.iter().any(|l| l == "一本！ Ippon!"), "{labels:?}");
    assert!(!labels.iter().any(|l| l.contains("ISSEN")), "{labels:?}");

    // Timeout draw -> Time! (unchanged): a dead clock makes the cue non-lethal,
    // which reads elapsed from pf — 30 fight frames put it fully entered.
    let mut m = Match::new(
        &mut AudioMatchHooks::new(&mut AudioEngine::headless(AudioSettings::default(), None)),
        MatchOpts::new("natsuko", "sachiko", 42),
    );
    m.phase = "ko";
    m.ko_winner = None;
    m.clock = 0.;
    m.pf = 30.;
    let labels = labels_for(&m);
    assert!(labels.iter().any(|l| l == "Time!"), "{labels:?}");
}

#[test]
fn victory_plate_wraps_the_winner_quote_in_the_js_glyphs() {
    // js/ui.js victory() renders the winner's line inside a <q>, and
    // css/style.css:209 sets quotes: '“' '”' — the native plate must match,
    // while the results ribbon keeps the bare blockquote line (ui.js results()).
    use rokugan_audio::{AudioEngine, AudioSettings, hooks::AudioMatchHooks};
    use rokugan_sim::matchsim::{Match, MatchOpts};
    let mut ui = Ui::init(&data::repo_root().unwrap()).unwrap();
    let mut audio = AudioEngine::headless(AudioSettings::default(), None);
    let mut hooks = AudioMatchHooks::new(&mut audio);
    let mut m = Match::new(&mut hooks, MatchOpts::new("natsuko", "sachiko", 42));
    m.phase = "ko";
    m.ko_winner = Some(0);
    m.pf = 167.;
    m.quote = Some("The Wall stands.".into());
    ui.render(&AppFlow {
        screen: Screen::Match,
        bout: Some(&m),
        ..Default::default()
    });
    let mut out = ui.take_output().unwrap();
    out.textures_delta.clear();
    let labels: Vec<String> = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            rokugan_ui::egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    assert!(labels.iter().any(|l| l == "“The Wall stands.”"), "{labels:?}");
}
