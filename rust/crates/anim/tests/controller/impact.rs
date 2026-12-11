use super::*;
use glam::{Mat4, Vec3};
use rokugan_anim::pose::RigSnapshot;

fn sample(
    c: &mut AnimationController,
    f: &mut Fighter,
    state: State,
    sf: i32,
    pf: i32,
) -> PoseFrame {
    f.state = state;
    f.sf = sf.into();
    c.update(f, &ctx("fight", pf.into(), HitRole::Standing))
        .unwrap()
}
fn delta(a: &PoseFrame, b: &PoseFrame) -> f32 {
    a.bones
        .iter()
        .zip(&b.bones)
        .map(|(a, b)| 1. - a.rotation.dot(b.rotation).abs())
        .fold(0., f32::max)
}
fn position(s: &RigSnapshot, p: &PoseFrame, name: &str) -> Vec3 {
    let mut w = vec![Mat4::IDENTITY; s.bone_count];
    s.compose_worlds(&p.bones, &mut w);
    let v = Quat::from_rotation_y(p.root.yaw) * w[s.bone_index(name).unwrap()].w_axis.truncate();
    p.root.position + v * Vec3::new(p.root.facing, 1., 1.)
}
#[test]
fn knockdown_carries_touchdown_through_supine_to_seated() {
    for face in [-1., 1.] {
        let id = "akuro";
        let rig = load_rig(id);
        let s = RigSnapshot::new(&rig).unwrap();
        let mut c = bind(id);
        let mut f = make_fighter(id, 1);
        f.facing = face;
        let mut prior = sample(&mut c, &mut f, State::Idle, 15, 15);
        f.vy = 0.075;
        for t in 0..=17 {
            let p = sample(&mut c, &mut f, State::Knockdown, t, 16 + t);
            assert!(!c.selection().gap, "tick {t}: {:?}", c.selection());
            if t == 0 {
                assert!(delta(&prior, &p) < 1e-5);
            } else {
                assert!(delta(&prior, &p) > 1e-5, "frozen at {t}");
            }
            assert!(p.clip.starts_with("impact:"));
            prior = p;
            f.vy += data::GRAV;
            f.y = (f.y + f.vy).max(0.);
            f.x -= face * 3.2 / 60.;
        }
        let ray = position(&s, &prior, "LeftShoulder") - position(&s, &prior, "RightShoulder");
        assert!(
            ray.z < -0.01 && ray.x.abs() < 0.002,
            "incorrect reflected impact heading {ray:?}"
        );
        let land = sample(&mut c, &mut f, State::Down, 0, 34);
        assert!(delta(&land, &prior) < 1e-5);
        let rest = sample(&mut c, &mut f, State::Down, 13, 47);
        assert!(delta(&land, &rest) > 0.01);
        let held = sample(&mut c, &mut f, State::Down, 16, 50);
        assert!(delta(&rest, &held) < 1e-5);
        let seat = sample(&mut c, &mut f, State::Down, 36, 70);
        assert!(delta(&rest, &seat) > 0.01);
        let wake = sample(&mut c, &mut f, State::Getup, 0, 71);
        assert!(delta(&seat, &wake) < 1e-5);
    }
}
#[test]
fn getup_rises_from_stand_up_anchors_without_an_idle_take() {
    for id in ["natsuko", "rensei", "akuro"] {
        let rig = load_rig(id);
        let s = RigSnapshot::new(&rig).unwrap();
        let mut mirrored = None;
        for face in [-1., 1.] {
            let mut c = AnimationController::new(id, MotionLibrary::empty()).unwrap();
            c.bind(&rig).unwrap();
            let mut f = make_fighter(id, 1);
            f.facing = face;
            let mut head = vec![];
            for t in [0, 4, 9, 13, 18, 22] {
                let p = sample(&mut c, &mut f, State::Getup, t, t);
                assert!(
                    !c.selection().gap && p.clip.starts_with("impact:"),
                    "{id} {t}: {:?}",
                    c.selection()
                );
                let h = position(&s, &p, "Head");
                head.push(Vec3::new((h.x - f.x as f32) * face as f32, h.y, h.z));
            }
            assert!(head[5].y - head[0].y > 0.23, "did not rise: {id} {head:?}");
            if let Some(prev) = mirrored.as_ref() {
                let p: &Vec<Vec3> = prev;
                for (a, b) in head.iter().zip(p) {
                    assert!(a.distance(*b) < 1e-4);
                }
            }
            mirrored = Some(head);
            let p = sample(&mut c, &mut f, State::Idle, 0, 23);
            assert!(!p.clip.starts_with("impact:"));
        }
    }
}
#[test]
fn knockdown_rehit_relatches_midair_without_advancing_on_freeze() {
    let mut c = bind("rensei");
    let mut f = make_fighter("rensei", 1);
    f.vy = 0.075;
    let _ = sample(&mut c, &mut f, State::Knockdown, 0, 0);
    let first = sample(&mut c, &mut f, State::Knockdown, 8, 8);
    f.y = 0.4;
    f.vy = 7. / 60.;
    let restart = sample(&mut c, &mut f, State::Knockdown, 0, 8);
    assert!(delta(&first, &restart) < 1e-5);
    let repeat = sample(&mut c, &mut f, State::Knockdown, 0, 8);
    assert_eq!(repeat.skinning, restart.skinning);
    let loaded = sample(&mut c, &mut f, State::Knockdown, 4, 12);
    assert!(loaded.clip.contains("#7"));
    assert!(delta(&loaded, &restart) > 0.001);
}
