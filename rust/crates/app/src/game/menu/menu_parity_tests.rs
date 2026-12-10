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
    let ctx = app.ui.context().clone();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 720.),
        )),
        events,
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
    let count = travelers().count();
    let (_, images) = frame(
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
        "expected the filtered tiles, backdrop and both busts"
    );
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
