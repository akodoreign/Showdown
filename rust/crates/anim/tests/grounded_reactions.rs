use rokugan_anim::{
    controller::{AnimationController, HitRole, MatchContext, smoothstep},
    library::MotionLibrary,
    pose::RigSnapshot,
};
use rokugan_scene::rig::Rig;
use rokugan_sim::{
    data,
    fighter::{Fighter, State},
};
use std::path::PathBuf;
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn pack() -> MotionLibrary {
    MotionLibrary::open(root().join("js/anim/local-motions-pack")).unwrap()
}
fn rig(id: &str) -> Rig {
    let mut r = Rig::load(&root().join(format!("art/True3d/{id}/{id}_base.glb"))).unwrap();
    r.size_to_height(data::standing_height(id) as f32);
    r.update_world();
    r
}
fn ctrl(id: &str, r: &Rig, lib: MotionLibrary) -> AnimationController {
    let mut c = AnimationController::new(id, lib).unwrap();
    c.bind(r).unwrap();
    c
}
fn settle(c: &mut AnimationController, f: &mut Fighter) {
    f.state = State::Idle;
    for i in 1..=15 {
        f.sf = i as f64;
        c.update(
            f,
            &MatchContext {
                pf: f.sf,
                ..Default::default()
            },
        )
        .unwrap();
    }
}
fn hit(f: &mut Fighter, sf: u32, n: u32, role: HitRole) -> MatchContext<'static> {
    f.state = State::Hitstun;
    f.sf = sf as f64;
    f.stun = (n - sf) as f64;
    MatchContext {
        pf: 15. + f.sf,
        hit_role: role,
        ..Default::default()
    }
}
#[test]
fn grounded_heavy_tracks_js_upright_recoil() {
    let mut misses = vec![];
    for (id, want) in [
        ("natsuko", [5.85, 9.19]),
        ("rensei", [9.37, 12.52]),
        ("akuro", [5.18, 8.50]),
    ] {
        let r = rig(id);
        for facing in [-1., 1.] {
            for (role, n) in [(HitRole::Side, 28), (HitRole::Standing, 14)] {
                let mut f = Fighter::new(data::fighter_def(id), 1);
                f.facing = facing;
                let mut c = ctrl(id, &r, pack());
                settle(&mut c, &mut f);
                for sf in 0..n {
                    let ctx = hit(&mut f, sf, n, role);
                    let frame = c.update(&f, &ctx).unwrap();
                    let joint = |name| {
                        let i = r.bone_index(name).unwrap();
                        (frame.skinning[i] * r.bones[i].inverse_bind.inverse())
                            .w_axis
                            .truncate()
                    };
                    let d = glam::Quat::from_rotation_y(frame.root.yaw)
                        * (joint("Neck") - joint("Hips"));
                    let pitch = d.x.atan2(d.y).to_degrees();
                    if std::env::var_os("REACTION_TRACE").is_some() {
                        println!(
                            "POSE,{id},{facing},{role:?},{sf},{pitch:.5},{:.6},{:.6},{:.6}",
                            joint("Hips").y + frame.root.position.y,
                            joint("LeftFoot").y + frame.root.position.y,
                            joint("RightFoot").y + frame.root.position.y
                        );
                    }
                    if role == HitRole::Side
                        && [11, 16].contains(&sf)
                        && (pitch - want[usize::from(sf == 16)]).abs() > 5.
                    {
                        misses.push((id, facing, sf, pitch));
                    }
                }
            }
        }
    }
    assert!(
        misses.is_empty(),
        "signed hips→neck pitch outside JS ±5°: {misses:?}"
    );
}
#[test]
fn side_take_uses_bilateral_upper_rotation_mask() {
    let r = rig("natsuko");
    let s = RigSnapshot::new(&r).unwrap();
    let clip = pack().clip("big-side-hit", "natsuko").unwrap();
    let on = |name| s.upper_mask[r.bone_index(name).unwrap()];
    for n in ["RightShoulder", "RightHandThumb1", "LeftHandPinky4"] {
        assert!(on(n), "{n}");
    }
    for n in ["Hips", "RightUpLeg", "LeftToeBase"] {
        assert!(!on(n), "{n}");
    }
    assert_eq!(clip.tracks.len(), 63);
    assert_eq!(
        clip.tracks
            .iter()
            .filter_map(|t| t.name.strip_suffix(".quaternion"))
            .filter(|n| on(n))
            .count(),
        53
    );
}
#[test]
fn grounded_overlay_preserves_dynamic_base_lower_and_unkeyed_locals() {
    let id = "natsuko";
    let r = rig(id);
    let mut c = ctrl(id, &r, pack());
    let dir = std::env::temp_dir().join(format!("reaction-empty-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), "[]").unwrap();
    let mut base = ctrl(id, &r, MotionLibrary::open(&dir).unwrap());
    std::fs::remove_dir_all(dir).unwrap();
    let mut f = Fighter::new(data::fighter_def(id), 1);
    settle(&mut c, &mut f);
    settle(&mut base, &mut f);
    let raw = pack().clip("big-side-hit", id).unwrap();
    let mut heights = Vec::new();
    for sf in 0..28 {
        let ctx = hit(&mut f, sf, 28, HitRole::Side);
        let a = c.update(&f, &ctx).unwrap();
        let b = base.update(&f, &ctx).unwrap();
        assert_eq!(a.root, b.root);
        let w = smoothstep(f.sf, 0., 2.) * smoothstep(f.stun, 0., 4.);
        assert_eq!(a.bones, c.update(&f, &ctx).unwrap().bones);
        assert!(!base.selection().gap);
        heights.push(b.bones[r.bone_index("Hips").unwrap()].translation.y);
        for (i, bone) in r.bones.iter().enumerate() {
            let name = bone.canonical.as_str();
            assert_eq!(
                a.bones[i].translation, b.bones[i].translation,
                "{sf}/{name}"
            );
            assert_eq!(a.bones[i].scale, b.bones[i].scale);
            if name == "Neck" {
                continue;
            }
            let track = raw.tracks.iter().find(|t| {
                t.name.strip_suffix(".quaternion") == Some(name)
                    && rokugan_anim::native::is_upper_body(name)
            });
            let expected = track.map_or(b.bones[i].rotation, |t| {
                let mut q = [0.; 4];
                t.evaluate(c.selection().clip_time as f64, &mut q);
                rokugan_anim::pose::blend_quat(
                    b.bones[i].rotation,
                    glam::Quat::from_array(q).normalize(),
                    w,
                )
            });
            assert!(
                expected.dot(a.bones[i].rotation).abs() > 0.99999,
                "{sf}/{name}"
            );
        }
    }
    assert!((heights[11] - heights[0]).abs() > 0.001);
}

#[test]
fn standing_and_low_use_their_own_legacy_recoil() {
    let mut misses = vec![];
    // Frozen Match.render, sf 5 / 8. Standing crLight is not the light fixture:
    // crLight selects the low-reaction upper take AND the waist legacy underlay.
    for (id, high, low) in [
        ("natsuko", [-9.9573, -7.1860], [22.3400, 24.1316]),
        ("rensei", [-6.9941, -4.2520], [26.2006, 28.2669]),
        ("akuro", [-10.9511, -8.0913], [21.4811, 23.2420]),
    ] {
        let r = rig(id);
        for facing in [-1., 1.] {
            for (role, n, target) in [(HitRole::Standing, 14, high), (HitRole::Low, 13, low)] {
                let mut c = ctrl(id, &r, pack());
                let mut f = Fighter::new(data::fighter_def(id), 1);
                f.facing = facing;
                settle(&mut c, &mut f);
                for sf in 0..n {
                    let ctx = hit(&mut f, sf, n, role);
                    let p = c.update(&f, &ctx).unwrap();
                    let joint = |name| {
                        let i = r.bone_index(name).unwrap();
                        (p.skinning[i] * r.bones[i].inverse_bind.inverse())
                            .w_axis
                            .truncate()
                    };
                    let d =
                        glam::Quat::from_rotation_y(p.root.yaw) * (joint("Neck") - joint("Hips"));
                    let angle = d.x.atan2(d.y).to_degrees();
                    if std::env::var_os("REACTION_TRACE").is_some() {
                        println!("ROLE,{id},{facing},{role:?},{sf},{angle:.5}");
                    }
                    if [5, 8].contains(&sf) && (angle - target[usize::from(sf == 8)]).abs() > 1.0 {
                        misses.push((id, facing, role, sf, angle));
                    }
                }
            }
        }
    }
    assert!(
        misses.is_empty(),
        "light/low stock-JS torso outside ±1°: {misses:?}"
    );
}
