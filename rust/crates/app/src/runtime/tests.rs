use super::*;
use crate::{
    app_root,
    hooks::{Counts, HudState, TickHooks},
    motion_root,
};
use rokugan_sim::{
    fighter::State,
    iuchiban::{Cast, TRUE_FORM},
};
use rokugan_story::{bracket::run_for, iuchiban::BossSetup};

mod ponytail;

#[test]
fn far_effect_clock_holds_during_freeze_hitstop_and_ko_slow() {
    let root = app_root().unwrap();
    let motion = motion_root(&root);
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut rt = MatchRuntime::start(StartParams {
        root: &root,
        motion_root: &motion,
        fighters: ["natsuko".into(), "haruki".into()],
        arena: Some("kaiu_wall"),
        stage_mode: StageMode::Painted,
        seed: 7,
        difficulty: 2.0,
        cpu: [false, false],
        training: Training::Off,
        renderer: None,
        aspect: 16.0 / 9.0,
    }, &mut hooks).unwrap();
    let sampled = |rt: &MatchRuntime| rt.scene(Camera::default(), &[], 123.0).far_effects;
    assert_eq!(sampled(&rt).seconds, 0.0);
    rt.tick(&mut NullInput, &mut hooks);
    let before = sampled(&rt);
    assert_eq!(before.seconds, 1.0 / 60.0);
    rt.m.freeze = 2.0;
    rt.m.hitstop = 3.0;
    rt.m.slow = 6.0;
    for _ in 0..11 {
        rt.tick(&mut NullInput, &mut hooks);
        assert_eq!(sampled(&rt), before);
    }
    rt.tick(&mut NullInput, &mut hooks);
    assert_eq!(sampled(&rt).seconds, 2.0 / 60.0);
    assert_eq!(sampled(&rt).tomb_wake, 0.0);
    assert_eq!(rt.scene(Camera::default(), &[], 123.0).time, 123.0);
}

#[test]
fn arena_dim_tracks_post_step_freeze_and_ordinary_ko_during_held_ticks() {
    let root = app_root().unwrap();
    let motion = motion_root(&root);
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut start = |stage_mode| MatchRuntime::start(StartParams {
        root: &root,
        motion_root: &motion,
        fighters: ["natsuko".into(), "haruki".into()],
        arena: Some("kakita_garden"),
        stage_mode,
        seed: 1,
        difficulty: 2.0,
        cpu: [false, false],
        training: Training::Off,
        renderer: None,
        aspect: 16.0 / 9.0,
    }, &mut hooks).unwrap();
    let mut rt = start(StageMode::Painted);
    let mut diorama = start(StageMode::Diorama);
    let sample = |rt: &MatchRuntime, t| rt.scene(Camera::default(), &[], t).environment.paint_dim;
    let assert_mix = |rt: &MatchRuntime, expected: f32| {
        let mix = sample(rt, 0.0);
        assert!((mix - expected).abs() < 1e-6, "got {mix}, expected {expected}");
        assert_eq!(mix.to_bits(), sample(rt, 123.0).to_bits());
    };
    let mut step = |rt: &mut MatchRuntime| rt.tick(&mut NullInput, &mut hooks);

    step(&mut rt);
    assert_eq!(sample(&rt, 0.0), 0.0);
    rt.m.phase = "ko";
    rt.m.freeze = 2.0;
    rt.m.hitstop = 1.0;
    rt.m.slow = 2.0;
    assert!(!rt.m.super_finish); // Dim is not conditional on a super lethal move.
    step(&mut rt);
    assert_eq!((rt.m.freeze, rt.m.hitstop, rt.m.slow), (1.0, 1.0, 2.0));
    assert_mix(&rt, 0.125);
    step(&mut rt); // Last held freeze tick: post-step freeze == 0.
    assert_mix(&rt, 0.195_833_33);
    step(&mut rt); // Hitstop expires, but KO dim already ramps.
    assert_eq!((rt.m.hitstop, rt.m.slow), (0.0, 2.0));
    assert_mix(&rt, 0.254_861_12);
    step(&mut rt); // Slow 2 -> 1, skips full combat.
    assert_mix(&rt, 0.304_050_92);
    step(&mut rt); // Slow 1 -> 0, begins release while phase is still KO.
    assert_eq!((rt.m.phase, rt.m.slow), ("ko", 0.0));
    assert_mix(&rt, 0.253_375_77);
    for _ in 0..8 { step(&mut rt); }
    assert!(sample(&rt, 0.0) < 0.06);

    rt.disable_arena_dim();
    for outside in [&mut rt, &mut diorama] {
        outside.m.freeze = 48.0;
        step(outside);
        assert_eq!(sample(outside, 0.0), 0.0);
    }
}

#[test]
fn catalog_painted_ladder_and_explicit_diorama_use_the_right_floor() {
    use std::fs;
    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let dir = Fixture(std::env::temp_dir().join(format!("showdown-catalog-ladder-{}", std::process::id())));
    let stages = dir.0.join("assets/stages");
    fs::create_dir_all(&stages).unwrap();
    fs::create_dir_all(dir.0.join("assets/arenas")).unwrap();
    let def = arena_def("kakita_garden").unwrap();
    let glb = "assets/arenas/kakita_garden.glb";
    fs::copy(root.join(glb), dir.0.join(glb)).unwrap();
    for name in ["stages.json", "kakita_garden_middle.webp", "kakita_garden_far.webp", "kakita_garden.webp", "kakita_garden_depth.png"] {
        fs::copy(root.join("assets/stages").join(name), stages.join(name)).unwrap();
    }
    let resolve = |mode| catalog_stage(&dir.0, def, mode);
    let layers = resolve(StageMode::default());
    assert!(matches!(layers.art, Some(StageBackdrop::Layered(_))) && !layers.lift && layers.warnings.is_empty());
    let explicit = resolve(StageMode::Diorama);
    assert!(explicit.art.is_none() && explicit.lift && explicit.warnings.is_empty());
    fs::remove_file(stages.join("kakita_garden_far.webp")).unwrap();
    let depth = resolve(StageMode::Painted);
    assert!(matches!(depth.art, Some(StageBackdrop::Depth { .. })) && !depth.lift);
    assert!(depth.warnings.iter().any(|s| s.contains("using calibrated depth")));
    fs::remove_file(stages.join("kakita_garden_depth.png")).unwrap();
    let fallback = resolve(StageMode::Painted);
    assert!(fallback.art.is_none() && fallback.lift && !fallback.asset.submeshes.is_empty());
    assert!(fallback.warnings.iter().any(|s| s.contains("using the diorama")));
    assert!(resolve(StageMode::Diorama).warnings.is_empty());
}

#[test]
fn native_true_form_draws_only_for_story_and_preserves_mirror_fallback() {
    let root = app_root().unwrap();
    let motion = motion_root(&root);
    let run = run_for("natsuko").unwrap();
    let setup = BossSetup::for_run(run);
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut start = |setup| {
        MatchRuntime::start_inner(
            StartParams {
                root: &root,
                motion_root: &motion,
                fighters: [run.player.into(), run.final_opponent().into()],
                arena: Some(rokugan_story::content::BOSS_STAGE),
                stage_mode: StageMode::default(),
                seed: 7,
                difficulty: 2.0,
                cpu: [false, false],
                training: Training::Off,
                renderer: None,
                aspect: 16.0 / 9.0,
            },
            &mut hooks,
            setup,
            None,
        )
        .unwrap()
    };
    let mut plain = start(None);
    plain.show_true_form();
    assert!(!plain.shows_true_form());
    let mut story = start(Some(&setup));
    story.swap_boss_body(run.player);
    story.rid = [Some(FighterId(0)), Some(FighterId(1))];
    story.true_form.as_mut().unwrap().handle = Some(FighterId(2));
    story.update_anim();
    assert_eq!(
        story
            .instances()
            .iter()
            .map(|f| f.fighter.0)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    story.show_true_form();
    story.update_anim();
    assert_eq!(
        story
            .instances()
            .iter()
            .map(|f| f.fighter.0)
            .collect::<Vec<_>>(),
        [0, 2]
    );
    assert!(FighterAsset::load_iuchiban_true_form(&root.join("assets")).is_err());
    story.true_form = None; // Same absent candidate state as load/upload failure.
    story.show_true_form();
    assert!(!story.shows_true_form());
    assert_eq!(
        story
            .instances()
            .iter()
            .map(|f| f.fighter.0)
            .collect::<Vec<_>>(),
        [0, 1]
    );
}

#[test]
fn native_true_form_rig_and_cast_poses_use_the_exercised_body() {
    let root = app_root().unwrap();
    let motion = motion_root(&root);
    let run = run_for("natsuko").unwrap();
    let setup = BossSetup::for_run(run);
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut rt = MatchRuntime::start_inner(
        StartParams {
            root: &root,
            motion_root: &motion,
            fighters: [run.player.into(), run.final_opponent().into()],
            arena: Some(rokugan_story::content::BOSS_STAGE),
            stage_mode: StageMode::default(),
            seed: 7,
            difficulty: 2.0,
            cpu: [false, false],
            training: Training::Off,
            renderer: None,
            aspect: 16.0 / 9.0,
        },
        &mut hooks,
        Some(&setup),
        None,
    )
    .unwrap();
    rt.swap_boss_body(run.player);
    rt.m.phase = "fight";
    rt.m.f[1].def = &TRUE_FORM;
    rt.show_true_form();
    let asset = &rt.true_form.as_ref().unwrap().asset;
    assert_eq!(asset.joint_count(), 65);
    assert!(asset.rig.mixamo_report().is_ok());
    assert!(asset.rig.geometry.uvs.is_some());
    assert_eq!(
        (asset.base_color.width, asset.base_color.height),
        (1024, 768)
    );
    for (i, bone) in asset.rig.bones.iter().enumerate() {
        assert!(
            (bone.world * bone.inverse_bind).abs_diff_eq(Mat4::IDENTITY, 0.00003),
            "joint {i}"
        );
    }
    let check_pose = |body: &TrueFormBody, facing: f64| {
        let positions: Vec<_> = body
            .asset
            .vertices
            .iter()
            .map(|v| body.skin_position(v))
            .collect();
        assert!(positions.iter().all(|p| p.is_finite()));
        assert!(body.skinning.iter().all(|m| m.is_finite()));
        assert_eq!(
            body.transform.determinant().is_sign_negative(),
            facing < 0.0
        );
        let min = positions
            .iter()
            .map(|&p| body.transform.transform_point3(p).y)
            .fold(f32::INFINITY, f32::min);
        assert!(min.abs() < 0.00002, "posed body floor {min}");
        let mut stretch = 0.0_f32;
        for t in body.asset.indices.chunks_exact(3) {
            for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let a = Vec3::from(body.asset.vertices[i as usize].position);
                let b = Vec3::from(body.asset.vertices[j as usize].position);
                let len = a.distance(b);
                if len > 0.002 {
                    stretch =
                        stretch.max(positions[i as usize].distance(positions[j as usize]) / len);
                }
            }
        }
        assert!(stretch < 2.8, "extreme mesh edge stretch {stretch}");
        stretch
    };
    let mut captures = std::collections::BTreeMap::new();
    for facing in [-1.0, 1.0] {
        for (name, cast) in [
            ("heartless_grasp", Cast::HeartlessGrasp),
            ("blood_script", Cast::BloodScript),
            ("box_of_faces", Cast::BoxOfFaces(setup.mask_forms())),
        ] {
            rt.m = Match::new(&mut hooks, MatchOpts::new(run.player, run.player, 7));
            rt.m.phase = "fight";
            rt.m.ai = [None, None];
            rt.m.f[1].def = &TRUE_FORM;
            rt.m.f[0].to_neutral();
            rt.m.f[1].to_neutral();
            rt.m.f[0].x = facing * 0.42;
            rt.m.f[1].x = -facing * 0.42;
            rt.m.f[1].rage = 100.0;
            rt.m.f[1].rage_t = 590.0;
            rt.m.f[1].facing = facing;
            rt.update_anim();
            check_pose(rt.true_form.as_ref().unwrap(), facing);
            let idle = rt.true_form.as_ref().unwrap().skinning.clone();
            assert!(
                rt.m.step_with_iuchiban(&mut NullInput, &mut hooks, Some(cast)),
                "{name}"
            );
            let move_ = rt.m.f[1].move_.as_ref().unwrap();
            assert_eq!(move_.name, name);
            let (s, a, r) = (move_.startup, move_.active, move_.recovery);
            for (phase, frame) in [
                ("startup", s * 0.5),
                ("active", s),
                ("recovery", s + a + r * 0.4),
            ] {
                rt.m.f[1].mf = frame;
                rt.m.pf += 1.0;
                rt.update_anim();
                let body = rt.true_form.as_ref().unwrap();
                let stretch = check_pose(body, facing);
                let hand = body.asset.rig.bone_index("RightHand").unwrap();
                assert!(
                    !body.skinning[hand].abs_diff_eq(idle[hand], 0.01),
                    "{name}/{phase} holds idle"
                );
                println!("{facing:+} {name}/{phase} frame {frame}: max sampled edge x{stretch:.3}");
                if facing == 1.0 && phase == "active" {
                    captures.insert(
                        name,
                        body.asset
                            .vertices
                            .iter()
                            .map(|v| {
                                let mut p = body.skin_position(v);
                                p.y += body.transform.w_axis.y;
                                [v.position[0], v.position[1], v.position[2], p.x, p.y, p.z]
                            })
                            .collect::<Vec<_>>(),
                    );
                }
            }
        }
    }
    if let Some(path) = std::env::var_os("IUCHIBAN_CPU_POSE_EVIDENCE") {
        std::fs::write(path, serde_json::to_vec(&captures).unwrap()).unwrap();
    }
    assert_eq!(rt.m.f[1].state, State::Attack);
}
