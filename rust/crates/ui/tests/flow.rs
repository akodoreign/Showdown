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
            confirm: true,
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(matches!(ui.render(&flow), FrameAction::None)); // toggle fullscreen
    flow.nav = MenuNav { down: true, ..Default::default() };
    for _ in 0..4 {
        ui.render(&flow); // navigate to Screen flash in the Video section
    }
    flow.nav = MenuNav { confirm: true, ..Default::default() };
    assert!(matches!(ui.render(&flow), FrameAction::None)); // disable flash
    flow.nav = MenuNav {
        up: true,
        ..Default::default()
    };
    for _ in 0..4 {
        ui.render(&flow); // return to Display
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
