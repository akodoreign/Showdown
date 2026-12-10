use crate::{MatchRuntime, NullInput, StartParams, runtime::StageMode};
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, Training};
use std::path::Path;

use super::{BIG_HIT_DAMAGE, Daylight, FightHook, LIGHT_BLEND_TICKS, RoundIndex};
use crate::hooks::{Counts, HudState, TickHooks};

fn start(seed: u32, cpu: [bool; 2], hooks: &mut impl MatchHooks) -> MatchRuntime {
    // An asset-free match exercises the app's real sim/hook path with no renderer.
    let path = Path::new("/showdown-setpiece-test-no-assets");
    MatchRuntime::start(
        StartParams {
            root: path,
            motion_root: path,
            fighters: ["natsuko".into(), "sayo".into()],
            arena: None,
            stage_mode: StageMode::default(),
            seed,
            difficulty: 2.0,
            cpu,
            training: Training::Off,
            renderer: None,
            aspect: 16.0 / 9.0,
        },
        hooks,
    )
    .unwrap()
}

#[test]
fn first_round_is_published_at_match_creation() {
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut rt = start(7, [false; 2], &mut hooks);
    let state = rt.setpieces();
    let round = state.round_index();
    assert_eq!(round, RoundIndex::FIRST);
    assert_eq!(state.elapsed_ticks(), 0);
    assert_eq!(
        state.events(),
        &[FightHook::RoundIndex(round), FightHook::RoundStart]
    );
    rt.tick(&mut NullInput, &mut hooks);
    assert!(rt.setpieces().events().is_empty());
    assert_eq!(rt.setpieces().elapsed_ticks(), 1);
    assert_eq!(
        counts.round_start, 1,
        "existing sinks still get the original event"
    );
}

#[test]
fn steppe_round_light_reaches_the_scene_after_the_blend() {
    let root = crate::app_root().unwrap();
    let missing_motion = root.join("no-test-motion-pack");
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut rt = MatchRuntime::start(StartParams {
        root: &root,
        motion_root: &missing_motion,
        fighters: ["natsuko".into(), "sayo".into()],
        arena: Some("unicorn_steppe"),
        stage_mode: StageMode::default(),
        seed: 7,
        difficulty: 2.0,
        cpu: [false; 2],
        training: Training::Off,
        renderer: None,
        aspect: 16.0 / 9.0,
    }, &mut hooks).unwrap();
    let env = |rt: &MatchRuntime| rt.scene(Default::default(), &[], 0.0).environment;
    let afternoon = env(&rt);
    for (i, target) in [Daylight::LateAfternoon, Daylight::Dusk].into_iter().enumerate() {
        let before = env(&rt);
        rt.step_sim(&mut hooks, |_, h| h.emit(EmitPayload::RoundStart { round: (i + 2) as f64 }));
        assert_eq!(env(&rt).key_color, before.key_color);
        for _ in 0..LIGHT_BLEND_TICKS {
            rt.step_sim(&mut hooks, |_, _| {});
        }
        assert_eq!(env(&rt).key_color, afternoon.key_color * target.lighting().key_rgb);
        assert_eq!(env(&rt).fog, afternoon.fog * target.lighting().fog_rgb);
    }
}

fn hit(dmg: f64) -> EmitPayload {
    EmitPayload::Hit {
        attacker: "natsuko".into(),
        defender: "sayo".into(),
        dmg,
        move_name: None,
        is_super: None,
        counter: None,
    }
}

#[test]
fn bus_uses_inclusive_reported_damage_and_preserves_sim_order() {
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut rt = start(7, [false; 2], &mut hooks);
    rt.step_sim(&mut hooks, |m, h| {
        m.super_flash(0, "fixture super", h);
        h.emit(hit(BIG_HIT_DAMAGE - 0.25));
        h.emit(EmitPayload::Block {
            attacker: "natsuko".into(),
            defender: "sayo".into(),
        });
        h.emit(hit(BIG_HIT_DAMAGE));
        h.emit(hit(BIG_HIT_DAMAGE + 0.25));
        m.ko(0, 1, None, h);
    });
    let [
        FightHook::SuperFlash { fighter, move_name },
        FightHook::BigHit { damage: equal, .. },
        FightHook::BigHit { damage: higher, .. },
        FightHook::Ko { winner, loser, .. },
    ] = rt.setpieces().events()
    else {
        panic!("wrong hook sequence: {:?}", rt.setpieces().events());
    };
    assert_eq!(
        (fighter.as_str(), move_name.as_str()),
        ("natsuko", "fixture super")
    );
    assert_eq!((*equal, *higher), (BIG_HIT_DAMAGE, BIG_HIT_DAMAGE + 0.25));
    assert_eq!((winner.as_str(), loser.as_str()), ("natsuko", "sayo"));
    assert_eq!((counts.hit, counts.block, counts.ko), (3, 1, 1));
}

#[test]
fn holds_clock_and_suppresses_hooks_through_each_freeze_countdown() {
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut rt = start(7, [false; 2], &mut hooks);
    rt.step_sim(&mut hooks, |m, h| m.super_flash(0, "fixture super", h));
    assert!(matches!(
        rt.setpieces().events(),
        [FightHook::SuperFlash { .. }]
    ));
    assert_eq!(rt.setpieces().elapsed_ticks(), 1);
    let freeze = rt.m.freeze as u64;
    assert!(freeze > 0);
    for _ in 0..freeze {
        rt.step_sim(&mut hooks, |m, h| {
            m.step(&mut NullInput, h);
            h.emit(hit(BIG_HIT_DAMAGE));
        });
        assert!(rt.setpieces().events().is_empty());
        assert_eq!(rt.setpieces().elapsed_ticks(), 1);
    }
    assert_eq!(rt.m.freeze, 0.0);
    rt.tick(&mut NullInput, &mut hooks);
    assert_eq!(rt.setpieces().elapsed_ticks(), 2);

    rt.step_sim(&mut hooks, |m, h| m.ko(0, 1, None, h));
    assert!(matches!(rt.setpieces().events(), [FightHook::Ko { .. }]));
    assert_eq!(rt.setpieces().elapsed_ticks(), 3);
    let mut contacts = freeze;
    while rt.m.hitstop > 0.0 || rt.m.slow > 0.0 {
        let pf = rt.m.pf;
        rt.step_sim(&mut hooks, |m, h| {
            m.step(&mut NullInput, h);
            if m.pf > pf {
                // The sim really runs on those slow ticks. Even if it emits
                // a hit, audio/HUD receive it but stage subscribers do not.
                h.emit(hit(BIG_HIT_DAMAGE));
                contacts += 1;
            }
        });
        assert!(rt.setpieces().events().is_empty());
        assert_eq!(rt.setpieces().elapsed_ticks(), 3);
    }
    assert!(contacts > freeze, "slow motion must include full sim steps");
    rt.tick(&mut NullInput, &mut hooks);
    assert_eq!(rt.setpieces().elapsed_ticks(), 4);
    rt.m.hitstop = 1.0;
    rt.tick(&mut NullInput, &mut hooks);
    assert_eq!(
        rt.setpieces().elapsed_ticks(),
        5,
        "ordinary hitstop is not a set-piece pause"
    );
    assert_eq!(
        counts.hit, contacts,
        "stage suppression must not mute existing hooks"
    );
}

#[test]
fn round_transitions_blend_light_from_the_prior_sample_without_a_cut() {
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut rt = start(7, [false; 2], &mut hooks);
    let mut prior = Daylight::Afternoon;
    for (i, target) in [Daylight::LateAfternoon, Daylight::Dusk]
        .into_iter()
        .enumerate()
    {
        rt.step_sim(&mut hooks, |m, h| {
            m.f[i ^ 1].hp = 0.0;
            m.ko(i, i ^ 1, None, h);
        });
        let old_index = rt.setpieces().round_index();
        for _ in 0..500 {
            rt.tick(&mut NullInput, &mut hooks);
            if rt.setpieces().round_index() != old_index {
                break;
            }
        }
        let bus = rt.setpieces();
        assert_eq!(bus.round_index().get(), i as u32 + 2);
        assert_eq!(
            bus.events(),
            &[
                FightHook::RoundIndex(bus.round_index()),
                FightHook::RoundStart
            ]
        );
        assert_eq!(bus.time_of_day().target(), target);
        assert_eq!(bus.time_of_day().lighting(), prior.lighting());
        rt.m.freeze = 1.0;
        rt.tick(&mut NullInput, &mut hooks);
        assert_eq!(rt.setpieces().time_of_day().lighting(), prior.lighting());
        for _ in 0..LIGHT_BLEND_TICKS / 2 {
            rt.tick(&mut NullInput, &mut hooks);
        }
        let half = rt.setpieces().time_of_day().lighting();
        assert!(
            half.key_rgb.abs_diff_eq(
                prior
                    .lighting()
                    .key_rgb
                    .lerp(target.lighting().key_rgb, 0.5),
                1e-6
            )
        );
        assert!(
            half.fog_rgb.abs_diff_eq(
                prior
                    .lighting()
                    .fog_rgb
                    .lerp(target.lighting().fog_rgb, 0.5),
                1e-6
            )
        );
        assert!(
            half.backdrop_rgb.abs_diff_eq(
                prior
                    .lighting()
                    .backdrop_rgb
                    .lerp(target.lighting().backdrop_rgb, 0.5),
                1e-6
            )
        );
        for _ in 0..LIGHT_BLEND_TICKS / 2 {
            rt.tick(&mut NullInput, &mut hooks);
        }
        assert_eq!(rt.setpieces().time_of_day().lighting(), target.lighting());
        prior = target;
    }
}

#[test]
fn seeded_cpu_replay_matches_and_sampling_does_not_touch_sim_rng() {
    let mut hud_a = HudState::default();
    let mut hud_b = HudState::default();
    let mut hud_control = HudState::default();
    let mut counts_a = Counts::default();
    let mut counts_b = Counts::default();
    let mut counts_control = Counts::default();
    let mut ha = TickHooks::<kira::DefaultBackend>::new(None, &mut hud_a, &mut counts_a, 0);
    let mut hb = TickHooks::<kira::DefaultBackend>::new(None, &mut hud_b, &mut counts_b, 0);
    let mut hc =
        TickHooks::<kira::DefaultBackend>::new(None, &mut hud_control, &mut counts_control, 0);
    let mut a = start(7, [true; 2], &mut ha);
    let mut b = start(7, [true; 2], &mut hb);
    let mut control = Match::new(&mut hc, a.m.opts.clone());
    let same_seed_first = a.setpieces().schedule_sample(3, 0);
    assert_ne!(
        same_seed_first,
        start(8, [true; 2], &mut hc)
            .setpieces()
            .schedule_sample(3, 0)
    );
    let mut reactions = 0;
    for n in 0..4_000 {
        let pa = a.setpieces();
        let pb = b.setpieces();
        assert_eq!(pa.events(), pb.events());
        assert_eq!(pa.elapsed_ticks(), pb.elapsed_ticks());
        assert_eq!(pa.time_of_day(), pb.time_of_day());
        let sample = pa.schedule_sample(3, n);
        let _ = pa.schedule_sample(4, n + 9);
        assert_eq!(sample, pb.schedule_sample(3, n));
        assert_eq!(sample, pa.schedule_sample(3, n));
        reactions += pa
            .events()
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    FightHook::SuperFlash { .. } | FightHook::BigHit { .. } | FightHook::Ko { .. }
                )
            })
            .count();
        assert_eq!(a.m.rng.calls, control.rng.calls);
        assert_eq!(a.m.rng.clone().next(), control.rng.clone().next());
        assert_eq!(
            a.m.f.each_ref().map(|f| (f.hp, f.x, f.z, f.state)),
            control.f.each_ref().map(|f| (f.hp, f.x, f.z, f.state))
        );
        if control.over {
            break;
        }
        a.tick(&mut NullInput, &mut ha);
        b.tick(&mut NullInput, &mut hb);
        control.step(&mut NullInput, &mut hc);
    }
    assert!(
        reactions > 0,
        "the replay must cover combat hooks, not just the intro"
    );
}
