//! Fixed-tick coverage of the native Training overlay; no renderer/device.
use rokugan_app::app_root;
use rokugan_app::hooks::{Counts, HudState, TickHooks};
use rokugan_app::runtime::{MatchRuntime, StageMode, StartParams};
use rokugan_input::ScriptedInput;
use rokugan_render::{ArenaAsset, WireRect, arena_def};
use rokugan_sim::{fighter::State, input::RawPad, matchsim::Training};

fn runtime(training: Training, arena: Option<&str>) -> MatchRuntime {
    let root = app_root().unwrap();
    MatchRuntime::start(
        StartParams {
            root: &root,
            motion_root: &root.join("missing-motion-pack"),
            fighters: ["natsuko".into(), "haruki".into()],
            arena,
            stage_mode: if arena.is_some() {
                StageMode::Diorama
            } else {
                StageMode::default()
            },
            seed: 7,
            difficulty: 2.0,
            cpu: [false, false],
            training,
            renderer: None,
            aspect: 16.0 / 9.0,
        },
        &mut TickHooks::<kira::DefaultBackend>::new(
            None,
            &mut HudState::default(),
            &mut Counts::default(),
            0,
        ),
    )
    .unwrap()
}

fn tick(rt: &mut MatchRuntime, input: &mut ScriptedInput) {
    input.commit();
    rt.tick(
        input,
        &mut TickHooks::<kira::DefaultBackend>::new(
            None,
            &mut HudState::default(),
            &mut Counts::default(),
            0,
        ),
    );
}

fn enter_fight(rt: &mut MatchRuntime, input: &mut ScriptedInput) {
    for _ in 0..100 {
        tick(rt, input);
    }
    assert_eq!(rt.m.phase, "fight");
}

fn check_rect(rect: &WireRect, bounds: [f32; 5], srgb: [u8; 3]) {
    let actual = [rect.min[0], rect.min[1], rect.max[0], rect.max[1], rect.z];
    for (a, b) in actual.into_iter().zip(bounds) {
        assert!((a - b).abs() < 1e-6, "got {actual:?}, wanted {bounds:?}");
    }
    assert_eq!((rect.srgb, rect.alpha), (srgb, 0.95));
}

const HURT: [u8; 3] = [0x39, 0xd7, 0xff];
const HIT: [u8; 3] = [0xff, 0x33, 0x55];
const NATSUKO: f32 = 1.905 / 1.78;
const HARUKI: f32 = 1.6764 / 1.78;

#[test]
fn boxes_are_opt_in_and_fight_only() {
    let mut input = ScriptedInput::new();
    let mut versus = runtime(Training::Off, None);
    enter_fight(&mut versus, &mut input);
    versus.toggle_boxes();
    assert!(versus.training_boxes().is_empty());

    let mut dojo = runtime(Training::Basic, None);
    dojo.toggle_boxes();
    assert!(dojo.training_boxes().is_empty(), "intro");
    dojo.toggle_boxes();
    enter_fight(&mut dojo, &mut input);
    assert!(dojo.training_boxes().is_empty(), "off");
    dojo.toggle_boxes();
    let boxes = dojo.training_boxes();
    assert_eq!(boxes.len(), 2);
    check_rect(&boxes[0], [-2.48, 0.0, -1.92, 1.72 * NATSUKO, 0.02], HURT);
    check_rect(&boxes[1], [1.92, 0.0, 2.48, 1.72 * HARUKI, 0.02], HURT);
    assert_eq!(dojo.training_boxes(), boxes, "same tick is read-only");
    dojo.toggle_boxes();
    assert!(
        dojo.training_boxes().is_empty(),
        "disabled without a sim tick"
    );
}

#[test]
fn kick_boxes_follow_both_facings_only_on_active_ticks() {
    let mut dojo = runtime(Training::Basic, None);
    let mut input = ScriptedInput::new();
    enter_fight(&mut dojo, &mut input);
    dojo.toggle_boxes();
    // Natsuko's yari gives her one extra startup tick; stagger the presses
    // so both facings enter the 3-tick active window together.
    let kick = RawPad {
        d: true,
        ..RawPad::default()
    };
    input.set_frame(1, kick);
    tick(&mut dojo, &mut input);
    assert_eq!(dojo.training_boxes().len(), 2, "first press");
    input.set_frame(2, kick);
    for _ in 1..8 {
        tick(&mut dojo, &mut input);
        assert_eq!(dojo.training_boxes().len(), 2, "startup");
    }
    for mf in 8..=10 {
        tick(&mut dojo, &mut input);
        assert_eq!(dojo.m.f[0].mf, f64::from(mf));
        assert_eq!(dojo.m.f[1].mf, f64::from(mf - 1));
        let boxes = dojo.training_boxes();
        assert_eq!(boxes.len(), 4, "active: mf={mf}");
        check_rect(
            &boxes[1],
            [
                -2.05,
                0.7 * NATSUKO,
                -2.2 + 0.95 * NATSUKO,
                1.5 * NATSUKO,
                0.02,
            ],
            HIT,
        );
        check_rect(
            &boxes[3],
            [2.2 - 0.95 * HARUKI, 0.7 * HARUKI, 2.05, 1.5 * HARUKI, 0.02],
            HIT,
        );
    }
    tick(&mut dojo, &mut input);
    assert_eq!(dojo.training_boxes().len(), 2, "recovery");
}

#[test]
fn crouch_and_dodge_use_live_hurtboxes_in_their_own_lanes() {
    let mut dojo = runtime(Training::Basic, None);
    let mut input = ScriptedInput::new();
    enter_fight(&mut dojo, &mut input);
    dojo.toggle_boxes();
    input.set_frame(
        1,
        RawPad {
            down: true,
            ..RawPad::default()
        },
    );
    input.set_frame(
        2,
        RawPad {
            evade: true,
            depth: Some(1.0),
            ..RawPad::default()
        },
    );
    tick(&mut dojo, &mut input);
    tick(&mut dojo, &mut input);
    assert_eq!(dojo.m.f[1].state, State::Dodge);
    let boxes = dojo.training_boxes();
    assert_eq!(boxes.len(), 1, "evade i-frames omit the hurtbox");
    check_rect(&boxes[0], [-2.48, 0.0, -1.92, 1.1 * NATSUKO, 0.02], HURT);
    for _ in 0..9 {
        tick(&mut dojo, &mut input);
    }
    let boxes = dojo.training_boxes();
    assert_eq!(boxes.len(), 2, "hurtbox returns once i-frames end");
    check_rect(&boxes[1], [1.92, 0.0, 2.48, 1.72 * HARUKI, 0.80], HURT);
}

#[test]
fn diorama_support_translates_boxes_without_resizing_them() {
    let stage = "kaiu_wall";
    let mut dojo = runtime(Training::Basic, Some(stage));
    let mut input = ScriptedInput::new();
    enter_fight(&mut dojo, &mut input);
    dojo.toggle_boxes();
    let arena = ArenaAsset::load_id(&app_root().unwrap(), arena_def(stage).unwrap()).unwrap();
    let mut lifted = false;
    for (x, z) in [(-2.13, -1.25), (0.17, 1.25), (2.29, -1.25)] {
        // Move the test fixture through both lanes without changing its pose.
        dojo.m.f[0].x = x;
        dojo.m.f[0].z = z;
        let support = arena.lane_support(x as f32, z as f32).unwrap_or(0.0);
        lifted |= support.abs() > 0.002;
        check_rect(
            &dojo.training_boxes()[0],
            [
                x as f32 - 0.28,
                support,
                x as f32 + 0.28,
                support + 1.72 * NATSUKO,
                z as f32 + 0.02,
            ],
            HURT,
        );
        assert_eq!(dojo.m.f[0].y, 0.0);
    }
    assert!(lifted, "test must exercise nonzero visible floor support");
}
