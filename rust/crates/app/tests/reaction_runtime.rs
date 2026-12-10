use rokugan_app::{
    hooks::{HudState, TickHooks},
    runtime::{MatchRuntime, StageMode, StartParams},
};
use rokugan_sim::{
    fighter::{HitRole, NoopHooks, State},
    matchsim::Training,
};
fn runtime(missing: bool) -> MatchRuntime {
    let root = rokugan_app::app_root().unwrap();
    let motion = if missing {
        root.join("__no_reaction_pack__")
    } else {
        rokugan_app::motion_root(&root)
    };
    MatchRuntime::start(
        StartParams {
            root: &root,
            motion_root: &motion,
            fighters: ["natsuko".into(), "rensei".into()],
            arena: None,
            stage_mode: StageMode::Painted,
            seed: 7,
            difficulty: 2.,
            cpu: [false; 2],
            training: Training::Off,
            renderer: None,
            aspect: 16. / 9.,
        },
        &mut TickHooks::<kira::DefaultBackend>::new(
            None,
            &mut HudState::default(),
            &mut Default::default(),
            0,
        ),
    )
    .unwrap()
}
#[test]
fn missing_pack_keeps_procedural_hit_but_not_a_fake_overlay() {
    let mut rt = runtime(true);
    rt.m.phase = "fight";
    rt.m.f[0].to_neutral();
    rt.update_anim();
    assert!(rt.poses[0].is_none());
    rt.m.f[0].state = State::Hitstun;
    rt.m.f[0].sf = 0.;
    rt.m.f[0].stun = 28.;
    rt.update_anim();
    let p = rt.poses[0]
        .as_ref()
        .expect("hit base without any pack")
        .clone();
    assert_eq!(p.clip, "-");
    rt.m.f[0].sf = 11.;
    rt.m.f[0].stun = 17.;
    rt.update_anim();
    let next = rt.poses[0].as_ref().unwrap();
    assert!(next.is_finite());
    assert_ne!(p.bones, next.bones);
    rt.m.f[0].to_neutral();
    rt.update_anim();
    assert!(rt.poses[0].is_none());
}
#[test]
fn same_tick_centered_head_cue_is_directional_and_freeze_safe() {
    let sample = |z: f64, role: HitRole, idle: bool| {
        let mut rt = runtime(false);
        rt.m.phase = "fight";
        let [f, o] = &mut rt.m.f;
        f.to_neutral();
        o.to_neutral();
        f.x = 0.;
        f.z = 0.;
        o.x = 0.30;
        o.z = z;
        o.start_normal("heavy", 1., &mut NoopHooks);
        if idle {
            o.to_neutral();
        }
        f.state = State::Hitstun;
        f.stun = 28.;
        f.visual_hit_role = role;
        f.sf = 0.;
        f.hit_shake = 10.;
        f.flash = 4.;
        rt.update_anim();
        let p = rt.poses[0].clone().unwrap();
        rt.update_anim();
        assert_eq!(rt.poses[0].as_ref().unwrap().bones, p.bones);
        let r = &rt.assets[0].as_ref().unwrap().rig;
        ["Neck", "Spine2", "Hips"].map(|n| p.bones[r.bone_index(n).unwrap()].rotation)
    };
    let a = sample(-1., HitRole::Side, false);
    let b = sample(1., HitRole::Side, false);
    assert!(a[0].dot(b[0]).abs() < 0.9999);
    assert_eq!(a[1..], b[1..]);
    assert_eq!(
        sample(-1., HitRole::Low, false),
        sample(1., HitRole::Low, false)
    );
}
