use super::{blade_tests::fixture, *};
use crate::hooks::{Counts, HudState, TickHooks};
use rokugan_sim::fighter::NoopHooks;

struct JumpPad(usize, bool);
impl InputSource for JumpPad {
    fn pressed(&mut self, _player: i32, _btn: &str) -> bool {
        false
    }
    fn cur(&mut self, player: i32) -> RawPad {
        RawPad {
            up: self.1 && player == self.0 as i32 + 1,
            ..RawPad::default()
        }
    }
}

fn begin(rt: &mut MatchRuntime, i: usize, name: &'static str, face: f64) -> usize {
    for (j, f) in rt.m.f.iter_mut().enumerate() {
        f.to_neutral();
        f.facing = if i == j { face } else { -face };
        f.x = -f.facing * 2.2;
    }
    rt.m.pf += 1.;
    rt.update_anim();
    let f = &mut rt.m.f[i];
    if name == "jHeavy" {
        f.y = 1.;
        f.vy = 0.02;
    }
    f.start_normal(name, 1., &mut NoopHooks);
    f.move_.as_ref().unwrap().total as usize
}

fn frame(rt: &mut MatchRuntime, i: usize, k: usize) {
    rt.m.f[i].mf = k as f64;
    rt.m.pf += 1.;
    rt.update_anim();
}

fn packets(rt: &MatchRuntime, i: usize) -> (FighterInstance<'_>, Mat4) {
    let (mut draws, n) = rt.render_instances();
    let prop = rt.held_props[i].as_ref().unwrap();
    let mut primary = draws[n..].iter().filter(|d| d.fighter == prop.art.handle);
    let matrix = primary.next().expect("primary packet").transform;
    assert!(primary.next().is_none());
    (draws.remove(i), matrix)
}

fn joint(rt: &MatchRuntime, i: usize, body: &FighterInstance<'_>, name: &str) -> Mat4 {
    body.transform
        * Socket::new(rt.assets[i].as_ref().unwrap(), name)
            .unwrap()
            .at(body)
            .unwrap()
}
fn palm(rt: &MatchRuntime, i: usize, b: &FighterInstance<'_>, left: bool, w: f32) -> Vec3 {
    let (h, m) = if left {
        ("LeftHand", "LeftHandMiddle1")
    } else {
        ("RightHand", "RightHandMiddle1")
    };
    joint(rt, i, b, h)
        .w_axis
        .truncate()
        .lerp(joint(rt, i, b, m).w_axis.truncate(), w)
}
fn shaft(m: Mat4) -> Vec3 {
    m.y_axis.truncate().normalize()
}

#[test]
fn natsuko_heavy_mount_packets_left_both_right_and_own_air_palms() {
    for (i, face) in [(0, 1.), (1, -1.)] {
        let mut rt = fixture("natsuko", "akuro", i);
        let total = begin(&mut rt, i, "crHeavy", face);
        let active = rt.m.f[i].move_.as_ref().unwrap().startup as usize + 1;
        let mut samples = Vec::new();
        for k in 0..total {
            frame(&mut rt, i, k);
            if ![9, active, total - 1].contains(&k) {
                continue;
            }
            let (b, p) = packets(&rt, i);
            let local = b.transform.inverse() * p;
            let a = rt.assets[i].as_ref().unwrap();
            let scale = a.bind_scale();
            let right = joint(&rt, i, &b, "RightHand").transform_point3(YARI_GRIP * scale);
            let left = joint(&rt, i, &b, "LeftHand")
                .transform_point3(Vec3::new(0.019, -0.110023, 0.037861) * scale);
            let origin = p.transform_point3(Vec3::Y * -0.04);
            samples.push((
                origin.distance(right),
                origin.distance(
                    left - shaft(p) * (0.27 + 0.03 * smooth(k as f64 / (active - 1) as f64) as f32),
                ),
                shaft(local),
            ));
        }
        let [
            (early_r, early_l, _),
            (hit_r, hit_l, hit_axis),
            (end_r, end_l, end_axis),
        ] = samples.as_slice()
        else {
            panic!("missing beats")
        };
        assert!(
            *early_l < 0.035 && *early_r > 0.045,
            "left lead: {samples:?}"
        );
        assert!(
            *hit_l < 0.035 && *hit_r < 0.015 && hit_axis.y < -0.3,
            "low wide two palms: {samples:?}"
        );
        assert!(
            *end_r < 0.015 && *end_l > 0.045 && end_axis.z < -0.78 && end_axis.y > 0.5,
            "rear release: {samples:?}"
        );
        let total = begin(&mut rt, i, "jHeavy", face);
        for k in 0..total {
            frame(&mut rt, i, k);
            let (b, p) = packets(&rt, i);
            let r = palm(&rt, i, &b, false, 0.76);
            let l = palm(&rt, i, &b, true, 0.76);
            assert!(p.w_axis.truncate().distance(r) < 1e-4);
            assert!(shaft(p).dot((l - r).normalize()) > 0.9999);
        }
    }
}

#[test]
fn haruki_heavy_mount_packets_two_real_bindings_only_on_grounded_crouch() {
    for (i, face) in [(0, 1.), (1, -1.)] {
        let mut rt = fixture("haruki", "akuro", i);
        for name in ["crHeavy", "jHeavy"] {
            let total = begin(&mut rt, i, name, face);
            for k in 0..total {
                frame(&mut rt, i, k);
                let (b, p) = packets(&rt, i);
                let r = joint(&rt, i, &b, "RightHand")
                    .transform_point3(Vec3::new(-0.027117, -0.092249, 0.022275));
                let l = joint(&rt, i, &b, "LeftHand")
                    .transform_point3(Vec3::new(0.032326, -0.108586, 0.016907));
                assert!(p.w_axis.truncate().distance(r) < 1e-4);
                let guide = p.transform_point3(Vec3::Y * 0.27).distance(l) < 0.008;
                assert_eq!(
                    1 + usize::from(guide),
                    if name == "crHeavy" { 2 } else { 1 },
                    "{face}/{name}/{k}"
                );
            }
        }
    }
}

#[test]
fn sachiko_heavy_mount_packets_own_palm_gap_and_crouch_floor() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let club =
        RigidAsset::load(&root.join("art/True3d/sachiko/weapons/sachiko_tetsubo.glb")).unwrap();
    for (i, face) in [(0, 1.), (1, -1.)] {
        let mut rt = fixture("sachiko", "akuro", i);
        for name in ["crHeavy", "jHeavy"] {
            let total = begin(&mut rt, i, name, face);
            for k in 0..total {
                frame(&mut rt, i, k);
                let (b, p) = packets(&rt, i);
                let r = palm(&rt, i, &b, false, 0.72);
                let l = palm(&rt, i, &b, true, 0.72);
                let gap = r.distance(l);
                assert!(p.transform_point3(Vec3::Y * 0.15).distance(r) < 1e-4);
                assert!(gap > 0.045 && gap < 0.49, "{face}/{name}/{k}: {gap}");
                assert!(shaft(p).dot((r - l) / gap) > 0.9999);
                if name == "crHeavy" {
                    let low = club.bounds_with_transform(p).0.y;
                    assert!(low >= -0.002, "{face}/{name}/{k}: floor {low}");
                }
                if k == 19 {
                    let old = &rt.m.f[1 - i];
                    let (x, y, z) = (old.x, old.y, old.z);
                    let other = &mut rt.m.f[1 - i];
                    other.x = -x + face * 1.1;
                    other.y = y + 0.42;
                    other.z = z + 0.44;
                    rt.update_anim(); // Same move tick, different eventual opponent station.
                    assert!(p.abs_diff_eq(packets(&rt, i).1, 1e-6));
                    let other = &mut rt.m.f[1 - i];
                    (other.x, other.y, other.z) = (x, y, z);
                }
            }
        }
    }
}

#[test]
fn tamotsu_heavy_mount_packets_keeps_one_scimitar_and_stock_bow() {
    for (i, face) in [(0, 1.), (1, -1.)] {
        let mut rt = fixture("tamotsu", "akuro", i);
        for name in ["crHeavy", "jHeavy"] {
            let total = begin(&mut rt, i, name, face);
            for k in 0..total {
                frame(&mut rt, i, k);
                let (b, p) = packets(&rt, i);
                let raw_grip = Vec3::new(0.5801109, 0.5987015, 0.02270549);
                assert!(
                    p.transform_point3(raw_grip)
                        .distance(palm(&rt, i, &b, false, 0.83))
                        < 2e-5
                );
                let prop = rt.held_props[i].as_ref().unwrap();
                assert!(p.abs_diff_eq(
                    b.transform * prop.grip.at(&b).unwrap() * prop.art.source,
                    2e-5
                ));
            }
        }
        let shot = rt.m.f[i]
            .def
            .specials
            .iter()
            .find(|s| s.id == "horsearcher")
            .unwrap();
        rt.m.f[i].to_neutral();
        rt.m.f[i].start_special(shot, 1., false, &mut NoopHooks);
        let total = rt.m.f[i].move_.as_ref().unwrap().total as usize;
        for k in 0..total {
            frame(&mut rt, i, k);
            let (draws, n) = rt.render_instances();
            let ids: Vec<_> = draws[n..].iter().map(|d| d.fighter.0).collect();
            assert_eq!(
                ids,
                if (k as f64) < shot.startup {
                    vec![5, 3, 4]
                } else {
                    vec![5, 3]
                }
            );
        }
    }
}

#[test]
fn tamotsu_heavy_mount_packets_source_seconds_support_and_clearance() {
    for (i, face) in [(0, 1.), (1, -1.)] {
        let mut rt = fixture("tamotsu", "akuro", i);
        let pack = rt.ctrls[i].as_mut().unwrap().library_mut();
        let clip = pack.clip(tamotsu::FOLDER, "tamotsu").unwrap();
        let spine = rt.assets[i]
            .as_ref()
            .unwrap()
            .rig
            .bone_index("Spine2")
            .unwrap();
        let source = clip
            .tracks
            .iter()
            .find(|t| t.name == "Spine2.quaternion")
            .unwrap();
        for (name, first, last, end) in [("crHeavy", 14, 18, 45), ("jHeavy", 9, 14, 21)] {
            let mut hud = HudState::default();
            let mut counts = Counts::default();
            let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
            for (j, f) in rt.m.f.iter_mut().enumerate() {
                f.to_neutral();
                f.facing = if i == j { face } else { -face };
                f.x = -f.facing * 2.2;
            }
            for _ in 0..15 {
                rt.tick(&mut NullInput, &mut hooks);
            }
            if name == "jHeavy" {
                for t in 0..8 {
                    rt.tick(&mut JumpPad(i, t == 0), &mut hooks);
                }
                assert!(!rt.m.f[i].grounded());
            }
            rt.m.f[i].start_normal(name, 1., &mut NoopHooks);
            assert_eq!(rt.m.f[i].move_.as_ref().unwrap().total as usize, end + 1);
            rt.update_anim();
            let mut tilts = Vec::new();
            let mut entry = None;
            for k in 0..=end {
                assert_eq!((rt.m.f[i].state, rt.m.f[i].mf), (State::Attack, k as f64));
                let prop = rt.held_props[i].as_ref().unwrap();
                let (seconds, weight, tilt) = prop
                    .scimitar
                    .as_ref()
                    .unwrap()
                    .sampled
                    .expect("stock bound record");
                if tilt > 1e-5 {
                    tilts.push((k, tilt));
                }
                let checkpoints = [(0, 2.64), (first, 3.016667), (last, 3.10), (end, 3.78)];
                for (_, expected) in checkpoints.into_iter().filter(|(frame, _)| *frame == k) {
                    assert!((seconds - expected).abs() < 1e-8);
                }
                assert_eq!(weight == 0., k == 0 || k == end);
                if weight == 1. {
                    let mut q = [0.; 4];
                    source.evaluate(seconds, &mut q);
                    let actual = rt.poses[i].as_ref().unwrap().bones[spine].rotation;
                    assert!(actual.dot(Quat::from_array(q).normalize()).abs() > 0.99999);
                }
                let (b, sword) = packets(&rt, i);
                let ankle = ["LeftFoot", "RightFoot"].map(|n| {
                    (b.transform.inverse() * joint(&rt, i, &b, n))
                        .w_axis
                        .truncate()
                });
                let origin = *entry.get_or_insert(ankle);
                if name == "crHeavy" {
                    assert!(
                        ankle
                            .into_iter()
                            .zip(origin)
                            .all(|(a, b)| a.distance(b) < 0.12),
                        "{face}/{k}: ankle={ankle:?} entry={origin:?}"
                    );
                }
                let tip = sword.transform_point3(Vec3::new(-0.86701231, -0.99123644, -0.01425133));
                assert!(
                    tip.y >= rt.m.f[i].y as f32 + 0.09 - 1e-4,
                    "{face}/{name}/{k}: tip={tip:?}"
                );
                if name == "jHeavy" && k == first {
                    let f = &rt.m.f[i];
                    let ctx = MatchContext {
                        phase: rt.m.phase,
                        pf: rt.m.pf,
                        fight_frame: rt.m.fight_frame,
                        ko_winner: rt.m.ko_winner,
                        ko_loser: rt.m.ko_loser,
                        hit_role: f.visual_hit_role,
                    };
                    let mut underlay = rt.ctrls[i]
                        .as_mut()
                        .unwrap()
                        .update_with_hit_height(f, &ctx, false)
                        .unwrap();
                    let mut fitted = rt.poses[i].as_ref().unwrap().clone();
                    let asset = rt.assets[i].as_ref().unwrap();
                    let base = heavy_mounts::Pose {
                        asset,
                        frame: &mut underlay,
                    };
                    let result = heavy_mounts::Pose {
                        asset,
                        frame: &mut fitted,
                    };
                    for name in ["LeftUpLeg", "RightUpLeg", "LeftFoot", "RightFoot"] {
                        let j = base.index(name);
                        assert!(
                            base.rot(j).dot(result.rot(j)).abs() > 0.99999,
                            "air {name} changed"
                        );
                    }
                    for name in ["LeftLeg", "RightLeg", "LeftToeBase", "RightToeBase"] {
                        let j = base.index(name);
                        assert!(
                            base.frame.bones[j]
                                .rotation
                                .dot(result.frame.bones[j].rotation)
                                .abs()
                                > 0.99999
                        );
                    }
                }
                rt.tick(&mut NullInput, &mut hooks);
            }
            eprintln!("tamotsu,{face},{name},tilts={tilts:?}");
            if name == "crHeavy" {
                assert_eq!(
                    tilts.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
                    [20, 21, 22, 23]
                );
                for ((_, actual), expected) in
                    tilts.iter().zip([0.054364, 0.214783, 0.218944, 0.091862])
                {
                    assert!(
                        (actual - expected).abs() < 0.012,
                        "floor tilt {actual} != reference {expected}"
                    );
                }
            } else {
                assert!(
                    tilts.is_empty(),
                    "air must compare against the root-relative floor: {tilts:?}"
                );
            }
        }
    }
}

#[test]
fn tamotsu_heavy_mount_packets_missing_at_entry_latches_across_late_bind() {
    let mut rt = fixture("tamotsu", "akuro", 0);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut pack = MotionLibrary::open(crate::motion_root(&root)).unwrap();
    let a = rt.assets[0].as_ref().unwrap();
    let mut late = tamotsu::Scimitar::new(&root);
    late.prepare(&mut pack, a);
    *rt.ctrls[0].as_mut().unwrap().library_mut() = MotionLibrary::empty();
    let total = begin(&mut rt, 0, "crHeavy", 1.);
    let sample = |rt: &MatchRuntime| {
        rt.held_props[0]
            .as_ref()
            .unwrap()
            .scimitar
            .as_ref()
            .unwrap()
            .sampled
    };
    frame(&mut rt, 0, 0);
    assert!(sample(&rt).is_none());
    rt.held_props[0]
        .as_mut()
        .unwrap()
        .scimitar
        .as_mut()
        .unwrap()
        .replace_prepared(late);
    let mut mounted = Vec::new();
    for k in 1..total {
        frame(&mut rt, 0, k);
        assert!(sample(&rt).is_none(), "late bind spliced into move at {k}");
        mounted.push(packets(&rt, 0).1);
    }
    assert!(
        mounted[7].y_axis.distance(mounted[13].y_axis) > 0.3,
        "fallback must animate"
    );
    // A second instance of the SAME name gets the now-ready take.
    begin(&mut rt, 0, "crHeavy", 1.);
    frame(&mut rt, 0, 0);
    assert_eq!(sample(&rt).map(|s| (s.0, s.1)), Some((2.64, 0.)));
    // Hiding/disarming never triggers the heavy fallback.
    *rt.ctrls[0].as_mut().unwrap().library_mut() = pack;
    for (hidden, disarmed) in [(true, false), (false, true)] {
        rt.m.f[0].hidden = hidden;
        rt.m.f[0].disarmed = disarmed;
        frame(&mut rt, 0, 14);
        assert!(sample(&rt).is_none());
        let (ds, n) = rt.render_instances();
        assert!(ds[n..].iter().all(|d| d.fighter != FighterId(2)));
    }
}
