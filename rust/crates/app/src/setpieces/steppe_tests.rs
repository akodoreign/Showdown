use super::{BIG_HIT_DAMAGE, FightHook, LIGHT_BLEND_TICKS};
use crate::{
    MatchRuntime, NullInput, StartParams,
    hooks::{Counts, HudState, TickHooks},
    runtime::StageMode,
};
use rokugan_render::steppe::{CARD_FRAMES, DEPART_TICKS, ID, SteppeFrame};
use rokugan_sim::matchsim::{EmitPayload, MatchHooks, Training};
use std::collections::BTreeSet;

fn start(
    seed: u32,
    cpu: bool,
    stage: &str,
    mode: StageMode,
    hooks: &mut impl MatchHooks,
) -> MatchRuntime {
    let root = crate::app_root().unwrap();
    MatchRuntime::start(
        StartParams {
            root: &root,
            motion_root: &root.join("no-test-motion-pack"),
            fighters: ["natsuko".into(), "sayo".into()],
            arena: Some(stage),
            stage_mode: mode,
            seed,
            difficulty: 2.0,
            cpu: [cpu; 2],
            training: Training::Off,
            renderer: None,
            aspect: 16.0 / 9.0,
        },
        hooks,
    )
    .unwrap()
}

fn sample(rt: &MatchRuntime) -> SteppeFrame {
    rt.steppe_frame()
        .expect("pinned Steppe resolves to layered art")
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
fn steppe_hook_reactions_hold_during_super_and_ko_then_reset_next_round() {
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut rt = start(7, false, ID, StageMode::Painted, &mut hooks);
    let initial = sample(&rt);
    assert_eq!(initial.horse.ear, 0.0);
    assert_eq!(initial.horse.departure, 0.0);
    rt.step_sim(&mut hooks, |_, h| h.emit(hit(BIG_HIT_DAMAGE - 1.0)));
    rt.step_sim(&mut hooks, |_, _| {});
    assert_eq!(sample(&rt).horse.ear, 0.0);
    rt.step_sim(&mut hooks, |_, h| h.emit(hit(BIG_HIT_DAMAGE)));
    for _ in 0..4 {
        rt.step_sim(&mut hooks, |_, _| {});
    }
    assert!(sample(&rt).horse.ear.abs() > 0.20);
    rt.step_sim(&mut hooks, |m, h| m.super_flash(0, "fixture super", h));
    let frozen = sample(&rt);
    while rt.m.freeze > 0.0 {
        rt.step_sim(&mut hooks, |m, h| {
            m.step(&mut NullInput, h);
            h.emit(hit(BIG_HIT_DAMAGE));
        });
        assert_eq!(sample(&rt), frozen);
    }
    for _ in 0..24 {
        rt.step_sim(&mut hooks, |_, _| {});
    }
    assert_eq!(sample(&rt).horse.ear, 0.0);
    rt.step_sim(&mut hooks, |m, h| {
        m.f[1].hp = 0.0;
        m.ko(0, 1, None, h);
    });
    let ko = sample(&rt);
    assert_eq!(ko.horse.departure, 0.0, "no travel on the cue tick");
    let mut paused = 0;
    while rt.m.slow > 0.0 || rt.m.hitstop > 0.0 {
        rt.tick(&mut NullInput, &mut hooks);
        assert_eq!(sample(&rt), ko);
        paused += 1;
        assert!(paused <= 200);
    }
    for n in 1..=DEPART_TICKS {
        rt.tick(&mut NullInput, &mut hooks);
        assert_eq!(sample(&rt).horse.departure, n as f32 / DEPART_TICKS as f32);
    }
    assert_eq!(sample(&rt).horse.head, -0.10);
    let mut round_reset = false;
    for _ in 0..320 {
        rt.tick(&mut NullInput, &mut hooks);
        if rt.setpieces().round_index().get() == 2 {
            assert_eq!(sample(&rt).horse.departure, 0.0);
            assert!(sample(&rt).horse.head < -1.0);
            assert_eq!(sample(&rt).backdrop_rgb, initial.backdrop_rgb);
            round_reset = true;
            break;
        }
        assert_eq!(sample(&rt).horse.departure, 1.0);
    }
    assert!(round_reset);
    for _ in 0..LIGHT_BLEND_TICKS {
        rt.tick(&mut NullInput, &mut hooks);
    }
    assert!(sample(&rt).backdrop_rgb.y < initial.backdrop_rgb.y);
}

#[test]
fn steppe_same_seed_replay_matches_the_draw_samples_and_visits_every_card_frame() {
    let mut hud = [HudState::default(), HudState::default()];
    let mut counts = [Counts::default(), Counts::default()];
    let [ha, hb] = &mut hud;
    let [ca, cb] = &mut counts;
    let mut ha = TickHooks::<kira::DefaultBackend>::new(None, ha, ca, 0);
    let mut hb = TickHooks::<kira::DefaultBackend>::new(None, hb, cb, 0);
    let mut a = start(7, true, ID, StageMode::Painted, &mut ha);
    let mut b = start(7, true, ID, StageMode::Painted, &mut hb);
    let mut frames: [BTreeSet<u8>; 3] = Default::default();
    let mut markers = [None; 4];
    for n in 0..=12_000 {
        let frame = sample(&a);
        assert_eq!(frame, sample(&b), "tick {n}");
        assert_eq!(frame, sample(&a), "sampling is read-only");
        assert_eq!(a.m.rng.calls, b.m.rng.calls);
        for (seen, id) in frames.iter_mut().zip(frame.card_frames) {
            seen.insert(id);
        }
        if frame.horse.ear.abs() > 0.14 {
            markers[0].get_or_insert(n);
        }
        if a.setpieces()
            .events()
            .iter()
            .any(|e| matches!(e, FightHook::Ko { .. }))
        {
            markers[1].get_or_insert(n);
        }
        if frame.horse.departure >= 0.38 && frame.horse.departure <= 0.65 {
            markers[2].get_or_insert(n);
        }
        if a.setpieces().round_index().get() >= 3 && frame.backdrop_rgb.y < 0.92 {
            markers[3].get_or_insert(n);
        }
        if a.over() {
            break;
        }
        a.tick(&mut NullInput, &mut ha);
        b.tick(&mut NullInput, &mut hb);
    }
    assert!(frames.iter().all(|f| f.len() as u64 == CARD_FRAMES));
    assert!(
        markers[..3].iter().all(Option::is_some),
        "replay must cover reactions: {markers:?}"
    );
    eprintln!("Steppe --seed 7 smoke markers [ear, KO, canter, round-3 tint]: {markers:?}");
}

#[test]
fn steppe_pilot_does_not_activate_on_other_stages_or_diorama() {
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    assert!(
        start(7, false, "kaiu_wall", StageMode::Painted, &mut hooks)
            .steppe_frame()
            .is_none()
    );
    assert!(
        start(7, false, ID, StageMode::Diorama, &mut hooks)
            .steppe_frame()
            .is_none()
    );
}
