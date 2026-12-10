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
