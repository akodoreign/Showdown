//! Integration tests for rokugan-app. GPU-free by default; the PNG smoke is
//! env-gated (`ROKUGAN_GPU=1`) per the workspace convention for GPU tests.

use rokugan_app::headless::{run_smoke, smoke_ready};
use rokugan_app::hooks::{Counts, HudState, TickHooks};
use rokugan_app::runtime::{MatchRuntime, NullInput, StageMode, StartParams};
use rokugan_app::{Cli, app_root, motion_root};
use rokugan_input::{InputConfig, InputHub};
use rokugan_sim::matchsim::Training;

/// A full CPU-vs-CPU bout through the same tick shape the game loop uses:
/// frames advance, poses stay finite, audio-shaped events fire, and the match
/// concludes without panics.
#[test]
fn cpu_vs_cpu_runs_to_conclusion_with_events_and_finite_poses() {
    if !smoke_ready() {
        eprintln!("skip: repo assets missing");
        return;
    }
    let root = app_root().unwrap();
    let motion = motion_root(&root);
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let params = StartParams {
        root: &root,
        motion_root: &motion,
        fighters: ["natsuko".into(), "haruki".into()],
        arena: rokugan_render::ARENAS.first().map(|d| d.id),
        stage_mode: StageMode::default(),
        seed: 7,
        difficulty: 2.0,
        cpu: [true, true],
        training: Training::Off,
        renderer: None,
        aspect: 16.0 / 9.0,
    };
    let mut rt = MatchRuntime::start(
        params,
        &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0),
    )
    .expect("runtime start");

    let cap = 24_000u64; // ~6.7 min of sim: rounds (60 s) + decisions fit well inside
    let mut ticks = 0u64;
    while ticks < cap && !rt.over() {
        rt.tick(
            &mut NullInput,
            &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, ticks + 1),
        );
        ticks += 1;
        if ticks % 60 == 0 {
            for i in 0..2 {
                if let Some(p) = rt.poses[i].as_ref() {
                    assert!(p.is_finite(), "non-finite pose side {i} at tick {ticks}");
                }
            }
        }
    }

    assert!(rt.over(), "match did not conclude within {cap} ticks (phase {})", rt.m.phase);
    assert!(ticks > 0);
    assert!(counts.round_start >= 1, "no RoundStart emitted");
    assert!(counts.audio_events() > 0, "no audio-shaped events fired");
    // With the motion pack present at least one side must be producing real
    // animation poses (not just the procedural fallback).
    if motion.join("manifest.json").exists() {
        assert!(
            rt.poses[0].is_some() || rt.poses[1].is_some(),
            "no animation poses produced despite a motion pack"
        );
    }
}

/// Keyboard plumbing: the hub turns fresh presses into menu pulses (the shape
/// the game loop OR-accumulates and hands to `AppFlow.nav`).
#[test]
fn hub_key_drives_menu_nav() {
    let mut hub = InputHub::headless(InputConfig::default());
    // P1 light attack (KeyJ) is a fresh-press confirm in menus.
    hub.on_key_code(winit::keyboard::KeyCode::KeyJ, true, false);
    hub.poll();
    assert!(hub.menu_nav().confirm, "KeyJ press should pulse menu confirm");
    hub.on_key_code(winit::keyboard::KeyCode::KeyJ, false, false);
    hub.poll();
    assert!(!hub.menu_nav().confirm, "confirm must be a pulse, not a hold");
    // Escape (P1 start) pulses pause.
    hub.on_key_code(winit::keyboard::KeyCode::Escape, true, false);
    hub.poll();
    assert!(hub.menu_nav().pause, "Escape press should pulse menu pause");
}

/// The ui seam itself: `Ui::init` on the real manifests + one title frame
/// renders and reports an action without panicking.
#[test]
fn ui_renders_title_frame_without_panics() {
    if !smoke_ready() {
        eprintln!("skip: repo assets missing");
        return;
    }
    let root = app_root().unwrap();
    let mut ui = rokugan_ui::Ui::init(&root).expect("ui init");
    ui.resize([1280, 720], 1.0);
    use rokugan_ui::{AppFlow, Screen};
    let flow = AppFlow {
        screen: Screen::Title,
        nav: Default::default(),
        bout: None,
        feedback: [None, None],
        tour_segment: 0,
        arcade_next: false,
        mode: None,
        key_pressed: None,
        settings: Some(&rokugan_ui::Settings::default()),
    };
    let _action = ui.render(&flow);
    // No GPU painter in this test, so nothing consumes the atlas delta; epaint
    // debug-asserts when a non-empty `TexturesDelta` is dropped. Clearing
    // explicitly is the sanctioned escape (epaint textures.rs Drop message).
    if let Some(mut out) = ui.take_output() {
        out.textures_delta.clear();
    }
}

/// Env-gated GPU run (workspace convention): the CLI smoke path end-to-end,
/// including the PNG write through the headless renderer.
#[test]
fn gpu_smoke_writes_png() {
    if std::env::var_os("ROKUGAN_GPU").is_none() {
        eprintln!("skip: set ROKUGAN_GPU=1 for the GPU png smoke");
        return;
    }
    if !smoke_ready() {
        eprintln!("skip: repo assets missing");
        return;
    }
    let mut path = std::env::temp_dir();
    path.push(format!("rokugan_app_smoke_{}.png", std::process::id()));
    let cli = Cli { smoke_frames: Some(120), png: Some(path.clone()), ..Cli::default() };
    let report = run_smoke(&cli).expect("smoke run");
    assert!(report.ticks > 0, "no ticks ran");
    assert!(report.png.is_some(), "png missing from report");
    let meta = std::fs::metadata(&path).expect("png file exists");
    assert!(meta.len() > 0, "png is empty");
    std::fs::remove_file(&path).ok();
}
