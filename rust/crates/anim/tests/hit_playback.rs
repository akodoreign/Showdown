//! Private-pack comparison at the native controller packet seam. No renderer or sim contact claim.
use glam::{Quat, Vec3};
use rokugan_anim::{
    controller::{AnimationController, HitRole, MatchContext},
    library::MotionLibrary,
    native::is_upper_body,
    pose::PoseFrame,
};
use rokugan_scene::rig::Rig;
use rokugan_sim::{
    data,
    fighter::{Fighter, State},
};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

fn chord(a: Quat, b: Quat) -> f32 {
    let (a, b) = (a.normalize(), b.normalize());
    (a - if a.dot(b) < 0. { -b } else { b }).length()
}
fn degrees(a: Quat, b: Quat) -> f32 {
    (4. * (chord(a, b) / 2.).clamp(0., 1.).asin()).to_degrees()
}
fn arena(r: &Rig, p: &PoseFrame, i: usize) -> Vec3 {
    let joint = (p.skinning[i] * r.bones[i].inverse_bind.inverse())
        .w_axis
        .truncate();
    p.root.position + Vec3::new(p.root.facing, 1., 1.) * (Quat::from_rotation_y(p.root.yaw) * joint)
}
// Same-toolchain regression witness; input integrity is checked separately by SHA-256.
fn packet_id(p: &PoseFrame) -> String {
    let mut hash = 14695981039346656037u64;
    let mut push = |x: f32| {
        for b in x.to_le_bytes() {
            hash = (hash ^ u64::from(b)).wrapping_mul(1099511628211);
        }
    };
    for t in &p.bones {
        for x in t
            .translation
            .to_array()
            .into_iter()
            .chain(t.rotation.to_array())
            .chain(t.scale.to_array())
        {
            push(x);
        }
    }
    for m in &p.skinning {
        for x in m.to_cols_array() {
            push(x);
        }
    }
    for x in p
        .root
        .position
        .to_array()
        .into_iter()
        .chain([p.root.facing, p.root.yaw])
    {
        push(x);
    }
    format!("{hash:016x}")
}
fn duplicate(a: &PoseFrame, b: &PoseFrame) {
    assert_eq!(a.bones, b.bones);
    assert_eq!(a.root, b.root);
    assert_eq!(a.skinning, b.skinning);
    assert_eq!(a.clip, b.clip);
}
fn control(root: &Path, lane: &str, a: &str, r: &Rig) -> AnimationController {
    let mut c = AnimationController::new(a, MotionLibrary::open(root.join(lane)).unwrap()).unwrap();
    c.bind(r).unwrap();
    c
}

#[test]
#[ignore = "requires private, independently digest-checked bank6 packs"]
fn real_record_history() {
    let root = PathBuf::from(std::env::var_os("HITPLAY_FIXTURE").expect("no fixture"));
    for (actor, idle) in [
        ("yasurugi", "great-sword--great-sword-idle"),
        ("sachiko", "2hand-idle"),
    ] {
        let mut rig = Rig::load(root.join(format!("art/True3d/{actor}/{actor}_base.glb"))).unwrap();
        rig.size_to_height(data::standing_height(actor) as f32);
        rig.update_world();
        assert_eq!(rig.bones.len(), 65);
        let ix = |s: &str| rig.bone_index(s).unwrap();
        for (role, slug, folder, n, peak) in [
            (HitRole::Standing, "standing-reaction", "reaction", 14, 0.4),
            (HitRole::Side, "side-reaction", "big-side-hit", 28, 0.533),
            (HitRole::Low, "low-reaction", "kick-to-the-groin", 13, 0.8),
        ] {
            for face in [-1, 1] {
                for exit in ["idle", "gap"] {
                    let mut f =
                        Fighter::new(data::fighter_def(actor), if face == 1 { 1 } else { 2 });
                    f.facing = f64::from(face);
                    let mut fresh = control(&root, "fresh", actor, &rig);
                    let mut hist = control(&root, "historical", actor, &rig);
                    let mut base = control(&root, "withheld", actor, &rig);
                    for (c, num) in [(&mut fresh, 66), (&mut hist, 63)] {
                        let clip = c.library_mut().clip(folder, actor).unwrap();
                        assert_eq!(clip.tracks.len(), num);
                        assert!(
                            clip.tracks.iter().any(|t| t.name == "Spine.quaternion"),
                            "BIND_RED missing canonical Spine.quaternion {actor}/{folder}"
                        );
                        let count = c.library().loads;
                        assert!(Arc::ptr_eq(
                            &clip,
                            &c.library_mut().clip(folder, actor).unwrap()
                        ));
                        assert_eq!(c.library().loads, count);
                    }
                    let mut last: Option<(PoseFrame, PoseFrame)> = None;
                    let mut tick = 0;
                    for (phase, len) in [
                        ("pre", 15),
                        ("hit", n),
                        ("gap", if exit == "gap" { 2 } else { 0 }),
                        ("idle", 12),
                    ] {
                        for sf in 0..len {
                            f.state = match phase {
                                "hit" => State::Hitstun,
                                "gap" => State::Stunned,
                                _ => State::Idle,
                            };
                            f.sf = f64::from(sf);
                            f.stun = if phase == "hit" {
                                f64::from(n - sf)
                            } else {
                                0.
                            };
                            let ctx = MatchContext {
                                pf: f64::from(tick + 1),
                                hit_role: role,
                                ..Default::default()
                            };
                            let p = fresh.update(&f, &ctx).unwrap();
                            let h = hist.update(&f, &ctx).unwrap();
                            let b = base.update(&f, &ctx).unwrap();
                            for q in [&p, &h, &b] {
                                assert!(q.is_finite());
                                assert_eq!(q.root.facing, face as f32);
                                assert!(q.root.yaw.is_finite());
                            }
                            let sel = fresh.selection().clone();
                            assert_eq!(sel, *hist.selection());
                            let loads = fresh.library().loads;
                            duplicate(&p, &fresh.update(&f, &ctx).unwrap());
                            assert_eq!(sel, *fresh.selection());
                            assert_eq!(loads, fresh.library().loads);
                            if phase == "hit" {
                                assert!(
                                    !sel.gap
                                        && sel.folder == folder
                                        && sel.source == format!("hitstun:{slug}")
                                );
                                assert_eq!(base.selection().folder, "-");
                                assert_eq!(base.selection().source, sel.source);
                                let u = f.sf / f64::from(n);
                                let t = if u < 0.45 {
                                    peak * u / 0.45
                                } else {
                                    peak + 0.5 * (u - 0.45) / 0.55
                                };
                                assert!((f64::from(sel.clip_time) - t).abs() < 1e-6);
                                assert_eq!(p.root, b.root);
                                assert_eq!(p.root, h.root);
                            } else if phase == "gap" {
                                assert!(sel.gap);
                                let prior = &last.as_ref().unwrap().0;
                                assert_eq!(p.bones, prior.bones);
                                assert_eq!(p.skinning, prior.skinning);
                            } else {
                                assert!(
                                    !sel.gap
                                        && sel.folder == idle
                                        && sel.source == format!("neutral:{idle}")
                                );
                            }
                            let mut loc = 0_f32;
                            let mut world = 0_f32;
                            let mut step = 0_f32;
                            let mut hstep = 0_f32;
                            for (i, bone) in rig.bones.iter().enumerate() {
                                let name = bone.canonical.as_str();
                                let (x, y, z) = (&p.bones[i], &h.bones[i], &b.bones[i]);
                                if phase == "hit" {
                                    assert_eq!(x.translation, z.translation);
                                    assert_eq!(x.scale, z.scale);
                                    if !is_upper_body(name) {
                                        assert_eq!(x.rotation, z.rotation);
                                    }
                                    if sf == 0 {
                                        assert!(
                                            chord(
                                                x.rotation,
                                                last.as_ref().unwrap().0.bones[i].rotation
                                            ) < 4e-5,
                                            "entry {actor}/{name}"
                                        );
                                        assert!(chord(x.rotation, z.rotation) < 4e-5);
                                    }
                                }
                                if ["HeadTop_End", "LeftToe_End", "RightToe_End"].contains(&name) {
                                    continue;
                                }
                                loc = loc
                                    .max(chord(x.rotation, y.rotation))
                                    .max(x.translation.distance(y.translation))
                                    .max(x.scale.distance(y.scale));
                                let (wp, wh) = (arena(&rig, &p, i), arena(&rig, &h, i));
                                world = world.max(wp.distance(wh));
                                if let Some((l, lh)) = &last {
                                    step = step.max(wp.distance(arena(&rig, l, i)));
                                    hstep = hstep.max(wh.distance(arena(&rig, lh, i)));
                                }
                            }
                            let spine = degrees(
                                p.bones[ix("Spine")].rotation,
                                h.bones[ix("Spine")].rotation,
                            );
                            let signal = degrees(
                                p.bones[ix("RightArm")].rotation,
                                b.bones[ix("RightArm")].rotation,
                            );
                            let hist: Vec<_> = ["Hips", "Neck", "RightHand"]
                                .into_iter()
                                .flat_map(|s| arena(&rig, &h, ix(s)).to_array())
                                .collect();
                            println!(
                                "HITPLAY {}",
                                json!({"actor":actor,"folder":folder,"face":face,"exit":exit,"tick":tick,"phase":phase,"sf":sf,"loc":loc,"world":world,"root":p.root.position.distance(h.root.position),"spine":spine,"signal":signal,"hist":hist,"histId":packet_id(&h),"baseId":packet_id(&b),"step":step,"histStep":hstep,"source":sel.source,"seconds":sel.clip_time})
                            );
                            last = Some((p, h));
                            tick += 1;
                        }
                    }
                }
            }
        }
    }
}
