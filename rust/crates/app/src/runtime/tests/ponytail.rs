use super::*;
use crate::hooks::{Counts, HudState, TickHooks};

fn bout(side: usize) -> MatchRuntime {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut fighters = ["chihaya".into(), "gendo".into()];
    fighters.swap(0, side);
    let mut rt = MatchRuntime::start(
        StartParams {
            root: &root,
            motion_root: &crate::motion_root(&root),
            fighters,
            arena: None,
            stage_mode: StageMode::Painted,
            seed: 7,
            difficulty: 0.,
            cpu: [false, false],
            training: Training::Off,
            renderer: None,
            aspect: 1.,
        },
        &mut TickHooks::<kira::DefaultBackend>::new(
            None,
            &mut HudState::default(),
            &mut Counts::default(),
            0,
        ),
    )
    .unwrap();
    rt.rid = [Some(FighterId(0)), Some(FighterId(1))];
    rt.m.phase = "fight";
    rt
}

fn spine(rt: &mut MatchRuntime, side: usize, yaw: f32, time: f64) {
    for i in 0..2 {
        let a = rt.assets[i].as_ref().unwrap();
        let mut palette = vec![Mat4::IDENTITY; a.joint_count()];
        let ci = a.rig.bone_index("Spine2").unwrap();
        palette[ci] = Mat4::from_rotation_y(yaw);
        rt.stills[i] = Some(palette);
    }
    rt.m.f[side].facing = if side == 0 { 1. } else { -1. };
    rt.m.time = time;
    rt.finish_ponytails();
}

fn lag(rt: &MatchRuntime, side: usize) -> Vec3 {
    let (draws, count) = rt.render_instances();
    assert_eq!(count, 2);
    let a = rt.assets[side].as_ref().unwrap();
    let packet = draws[side].palette;
    assert_eq!(draws[side].fighter, FighterId(side));
    assert_eq!(
        packet.len(),
        a.joint_count() + 3,
        "PonyFall is still rigidly head-weighted; no spring transform in packet"
    );
    packet[a.joint_count() + 2].w_axis.truncate() / a.bind_scale()
}

#[test]
fn chihaya_packet_spring_lags_reversals_clamps_and_settles_in_both_facings() {
    let dt = 1. / 60.;
    for side in 0..2 {
        let mut rt = bout(side);
        spine(&mut rt, side, 0., 0.);
        assert_eq!(lag(&rt, side), Vec3::ZERO);
        spine(&mut rt, side, 0.9, dt);
        let turning = lag(&rt, side);
        assert!(turning.length() > 0.004, "turn must produce an impulse");
        spine(&mut rt, side, -0.9, 2. * dt);
        let reversing = lag(&rt, side);
        assert!(reversing.length() > 0.004 && turning.distance(reversing) > 0.001);
        spine(&mut rt, side, -0.9, 3. * dt);
        let following = lag(&rt, side);
        assert!(
            reversing.distance(following) > 0.001,
            "same spine must keep moving the free end on the following tick"
        );
        spine(&mut rt, side, -0.9, 3. * dt);
        assert_eq!(
            lag(&rt, side),
            following,
            "duplicate time must not integrate again"
        );

        let mut peak = 0_f32;
        for tick in 4..34 {
            // In addition to the angular reversal, move the Head less than the teleport threshold.
            rt.m.f[side].x += if tick % 5 == 0 { -0.51 } else { 0.12 };
            spine(
                &mut rt,
                side,
                if tick % 8 < 4 { 0.9 } else { -0.9 },
                tick as f64 * dt,
            );
            let length = lag(&rt, side).length();
            assert!(length <= 0.03201, "length {length} exceeded JS clamp");
            peak = peak.max(length);
        }
        assert!(peak > 0.022, "stress case too weak: {peak}");
        eprintln!(
            "facing side {side}: turn={turning:?}, reverse={reversing:?}, next={following:?}, peak={peak:.8}"
        );
        for tick in 34..180 {
            spine(&mut rt, side, -0.9, tick as f64 * dt);
        }
        assert!(lag(&rt, side).length() < 1e-6);

        spine(&mut rt, side, 0.9, 180. * dt);
        assert!(lag(&rt, side).length() > 0.004);
        rt.m.f[side].x += 0.61;
        spine(&mut rt, side, -0.9, 181. * dt);
        assert_eq!(
            lag(&rt, side),
            Vec3::ZERO,
            "anchor displacement > .6 resets"
        );
        spine(&mut rt, side, 0.9, 182. * dt);
        assert!(lag(&rt, side).length() > 0.004);
        spine(&mut rt, side, -0.9, 190. * dt);
        assert_eq!(lag(&rt, side), Vec3::ZERO, "gap > .125 s resets");
        spine(&mut rt, side, 0.9, 189. * dt);
        assert_eq!(lag(&rt, side), Vec3::ZERO, "backwards time resets");
    }
}

#[test]
fn chihaya_packet_does_not_change_the_body_palette_or_other_fighter_draw() {
    for side in 0..2 {
        let mut rt = bout(side);
        let mut hud = HudState::default();
        let mut counts = Counts::default();
        let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        for _ in 0..3 {
            rt.tick(&mut NullInput, &mut hooks);
        }
        let _ = lag(&rt, side); // Production update_anim reached the draw packet.
        let (draws, n) = rt.render_instances();
        assert_eq!(n, 2);
        for i in 0..2 {
            let a = rt.assets[i].as_ref().unwrap();
            let (model, rig_palette) = rt.seated_actor_pose(i, a).unwrap();
            let d = draws[i];
            assert_eq!(model, d.transform);
            assert_eq!(rig_palette, &d.palette[..a.joint_count()]);
            if i != side {
                assert_eq!(d.palette, rig_palette);
                assert_eq!(d.wardrobe_offset, Vec3::ZERO);
            }
        }
    }
}
