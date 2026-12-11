use super::*;
use glam::Vec3;

fn joint(r: &Rig, p: &PoseFrame, n: &str) -> Vec3 {
    let i = r.bone_index(n).unwrap();
    let local = (p.skinning[i] * r.bones[i].world).w_axis.truncate();
    p.root.position + Vec3::new(p.root.facing, 1., 1.) * (Quat::from_rotation_y(p.root.yaw) * local)
}

#[test]
fn block_height_comes_from_the_defenders_latched_guard() {
    for id in ["natsuko", "akuro", "sachiko", "rensei"] {
        let r = load_rig(id);
        for facing in [-1., 1.] {
            let sample = |low| {
                let mut c = bind(id);
                let mut f = make_fighter(id, 1);
                f.state = State::Blockstun;
                f.facing = facing;
                f.crouch_guard = low;
                f.intent.down = !low; // The post-contact pad is NOT the guard latch.
                f.stun = 4.;
                let mut fr = None;
                for sf in 0..=6 {
                    f.sf = sf as f64;
                    fr = Some(
                        c.update(&f, &ctx("fight", f.sf, HitRole::Standing))
                            .unwrap(),
                    );
                }
                fr.unwrap()
            };
            let (hi, lo) = (sample(false), sample(true));
            let dy = joint(&r, &hi, "Hips").y - joint(&r, &lo, "Hips").y;
            assert!(
                dy > 0.13,
                "{id}/{facing} low guard must bend the legs; hip delta {dy}"
            );
            assert!(joint(&r, &hi, "RightHand").y - joint(&r, &lo, "RightHand").y > 0.10);
        }
    }
}

#[test]
fn backhop_apex_uses_back_jump_pelvis_not_retreat_walk() {
    // Independent pelvis-axis oracle: signed X direction in the bundled bank at sf6/15.
    let manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(repo_root().join("js/anim/humanoid-motions.json")).unwrap(),
    )
    .unwrap();
    let e = manifest
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == 468)
        .unwrap();
    let bank = std::fs::read(repo_root().join("js/anim/humanoid-motions.bin")).unwrap();
    let at = e["offset"].as_u64().unwrap() as usize;
    let keys: Vec<_> = bank[at..]
        .chunks_exact(59)
        .take(e["count"].as_u64().unwrap() as usize)
        .collect();
    let ms = 0.4 * e["duration"].as_f64().unwrap() * 1000.;
    let time = |k: &[u8]| u32::from_le_bytes(k[..4].try_into().unwrap()) as f64;
    let pair = keys
        .windows(2)
        .find(|p| time(p[0]) <= ms && time(p[1]) >= ms)
        .unwrap();
    let axis =
        |k: &[u8]| Vec3::new(k[8] as i8 as f32, k[9] as i8 as f32, k[10] as i8 as f32).normalize();
    let expected = Quat::from_rotation_y(0.72)
        * axis(pair[0])
            .lerp(
                axis(pair[1]),
                ((ms - time(pair[0])) / (time(pair[1]) - time(pair[0]))) as f32,
            )
            .normalize();
    for face in [-1., 1.] {
        let r = load_rig("akuro");
        let mut c = bind("akuro");
        let mut f = make_fighter("akuro", 1);
        f.state = State::Backstep;
        f.facing = face;
        for sf in 0..=16 {
            f.sf = sf as f64;
            f.x = -face * (sf + 1) as f64 / 12.;
            f.vy = (7. - f.sf) / 120.;
            f.y = ((sf + 1) as f64 * (16. - f.sf)) / 240.;
            let cx = ctx("fight", f.sf, HitRole::Standing);
            let p = c.update(&f, &cx).unwrap();
            assert_eq!(p.bones, c.update(&f, &cx).unwrap().bones);
            assert!((p.root.position.x - f.x as f32).abs() < 1e-5);
            if sf == 6 {
                let floor = world_min_y(&c, &p);
                assert!(
                    (floor - f.y as f32).abs() < 0.03,
                    "displayed sole must ride the sim arc, floor={floor} at y={}",
                    f.y
                );
                let i = r.bone_index("Hips").unwrap();
                let q = (p.skinning[i] * r.bones[i].world)
                    .to_scale_rotation_translation()
                    .1;
                let actual = Quat::from_rotation_y(p.root.yaw) * q * Vec3::X;
                assert!(
                    actual.dot(expected) > 0.998,
                    "hop apex must follow #468 across-axis, dot {}",
                    actual.dot(expected)
                );
            }
        }
    }
}

#[test]
fn retreat_settles_at_a_blocked_rail_without_marching_in_place() {
    for face in [-1., 1.] {
        let id = "akuro";
        let rig = load_rig(id);
        let mut c = bind(id);
        let mut f = make_fighter(id, 1);
        f.state = State::Walk;
        f.facing = face;
        f.intent.x = -1.;
        f.vx = -0.035 * face;
        let mut first = None;
        let mut rear_moves = false;
        for tick in 0..58 {
            f.sf = tick as f64;
            if tick < 31 {
                f.x += f.vx;
            } // vx remains nonzero at rail
            let cx = ctx("fight", f.sf, HitRole::Standing);
            let p = c.update(&f, &cx).unwrap();
            assert_eq!(c.update(&f, &cx).unwrap().bones, p.bones);
            let feet = ["LeftFoot", "RightFoot"].map(|n| joint(&rig, &p, n));
            if tick == 0 || tick == 38 {
                first = Some(feet);
            }
            let a = first.unwrap();
            if tick == 4 {
                let rear = usize::from((a[0].x - a[1].x) * face as f32 > 0.);
                rear_moves = (feet[rear].x - a[rear].x) * (face as f32) < -0.04
                    && (feet[1 - rear].x - a[1 - rear].x).abs() < 0.012;
            }
            if tick > 38 {
                for i in 0..2 {
                    assert!(
                        (feet[i] - a[i]).length() < 0.014,
                        "rail drift {} at {tick}",
                        (feet[i] - a[i]).length()
                    );
                }
            }
        }
        assert!(
            rear_moves,
            "retreat must lead away with the displayed rear ankle"
        );
    }
}

#[test]
fn walk_and_dash_keep_equipped_arm_and_walk_plants_a_world_foot() {
    for face in [-1., 1.] {
        for state in [State::Walk, State::Dash] {
            let id = "natsuko";
            let r = load_rig(id);
            let mut armed = bind(id);
            let mut bare = bind(id);
            let mut f = make_fighter(id, 1);
            f.state = state;
            f.facing = face;
            f.intent.x = 1.;
            f.vx = 0.035 * face;
            let mut last = None;
            let mut plants = 0;
            let mut swings = 0;
            for sf in 0..48 {
                f.sf = sf as f64;
                f.x += f.vx;
                let cx = ctx("fight", f.sf, HitRole::Standing);
                f.disarmed = false;
                let p = armed.update(&f, &cx).unwrap();
                f.disarmed = true;
                let q = bare.update(&f, &cx).unwrap();
                if sf >= 8 {
                    let delta = joint(&r, &q, "RightHand").y - joint(&r, &p, "RightHand").y;
                    assert!(
                        delta > 0.12,
                        "{state:?}/{face}: unarmed guard did not replace low carry: {delta}"
                    );
                }
                let feet = ["LeftFoot", "RightFoot"].map(|n| joint(&r, &p, n));
                if let Some(prev) = last as Option<[Vec3; 2]> {
                    let d = [0, 1].map(|i| (feet[i] - prev[i]).with_y(0.).length());
                    if d[0].min(d[1]) < 0.006 {
                        plants += 1;
                    }
                    if d[0].max(d[1]) > 0.025 {
                        swings += 1;
                    }
                }
                last = Some(feet);
            }
            if state == State::Walk {
                assert!(
                    plants >= 38 && swings >= 25,
                    "{face} walk: {plants} planted / {swings} moving ticks"
                );
            }
        }
    }
}

#[test]
fn hop_launch_and_club_walk_keep_the_torso_over_the_feet() {
    for face in [-1., 1.] {
        for (id, state) in [("sachiko", State::Walk), ("natsuko", State::Backstep)] {
            let r = load_rig(id);
            let mut c = bind(id);
            let mut f = make_fighter(id, 1);
            f.facing = face;
            f.state = State::Idle;
            let mut prior = None;
            for tick in 1..=15 {
                f.sf = tick as f64;
                prior = Some(
                    c.update(&f, &ctx("fight", f.sf, HitRole::Standing))
                        .unwrap(),
                );
            }
            f.state = state;
            f.intent.x = 1.;
            f.sf = 0.;
            for tick in 0..=8 {
                f.sf = tick as f64;
                if state == State::Walk {
                    f.x += 0.03 * face;
                    f.vx = 0.03 * face;
                } else {
                    f.y = 0.067;
                    f.vy = 0.058;
                }
                let p = c
                    .update(&f, &ctx("fight", 16. + f.sf, HitRole::Standing))
                    .unwrap();
                if state == State::Backstep && tick == 0 {
                    let delta = joint(&r, &p, "Hips").y
                        - f.y as f32
                        - joint(&r, prior.as_ref().unwrap(), "Hips").y;
                    assert!(delta.abs() < 0.06, "hop enters before full tuck: {delta}");
                }
                if state == State::Walk && tick >= 5 {
                    let wrist_height = joint(&r, &p, "RightHand").y - joint(&r, &p, "Hips").y;
                    assert!(
                        wrist_height > 0.02,
                        "club carrier's hands must stay above the belt, not track the knees: {wrist_height}"
                    );
                    let spine = joint(&r, &p, "Neck") - joint(&r, &p, "Hips");
                    assert!(
                        spine.y > 0. && (spine.x / spine.y).abs() < 0.40,
                        "masked club walk folds over: {spine:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn leaving_walk_eases_into_jump_without_losing_the_rig_floor() {
    for id in ["natsuko", "akuro"] {
        let mut f = make_fighter(id, 1);
        let mut c = bind(id);
        f.state = State::Walk;
        let mut p = None;
        for i in 0..12 {
            f.sf = i as f64;
            f.x += 0.04;
            p = Some(
                c.update(&f, &ctx("fight", f.sf, HitRole::Standing))
                    .unwrap(),
            );
        }
        let p = p.unwrap();
        f.state = State::Jump;
        f.sf = 0.;
        f.y = 0.30;
        f.vy = 0.10;
        let q = c.update(&f, &ctx("fight", 12., HitRole::Standing)).unwrap();
        assert_eq!(c.selection().source, "stance:air");
        assert_ne!(p.bones, q.bones, "{id}: takeoff is not a held walk");
        // The bridge uses the model's constant bind origin, not a moving
        // floor probe; the first eased pose must still leave the stage smoothly.
        let floor = c.snapshot().unwrap().floor;
        assert_eq!(q.root.position.y, f.y as f32 - floor, "{id}: wrong bind origin");
        assert!(
            (world_min_y(&c, &q) - 0.30).abs() < 0.07,
            "{id}: takeoff foot jumped from rig origin, not floor"
        );
    }
}

#[test]
fn sachiko_heavy_finish_lifts_both_palms_forward_from_chest() {
    let r = load_rig("sachiko");
    for face in [-1., 1.] {
        let mut c = bind("sachiko");
        let mut f = make_fighter("sachiko", 1);
        f.facing = face;
        f.to_neutral();
        for pf in 0..15 {
            c.update(&f, &ctx("fight", pf as f64, HitRole::Standing))
                .unwrap();
        }
        f.start_normal("heavy", 1., &mut rokugan_sim::fighter::NoopHooks);
        let m = f.move_.clone().unwrap();
        let tick = m.total - 12.;
        for sf in 0..=tick as i32 {
            f.mf = sf as f64;
            f.sf = f.mf;
            let cx = ctx("fight", f.sf + 16., HitRole::Standing);
            let p = c.update(&f, &cx).unwrap();
            if f.mf != tick {
                continue;
            }
            let left = joint(&r, &p, "LeftHand").lerp(joint(&r, &p, "LeftHandMiddle1"), 0.72);
            let right = joint(&r, &p, "RightHand").lerp(joint(&r, &p, "RightHandMiddle1"), 0.72);
            let expected = Vec3::new(face as f32 * 0.62, 0.785, 0.).normalize();
            let dir = (right - left).normalize();
            let mid = left.lerp(right, 0.5);
            let target = joint(&r, &p, "Spine2") + Vec3::new(face as f32 * 0.34, 0.04, 0.);
            assert!(
                dir.dot(expected) > 0.99 && mid.distance(target) < 0.03,
                "{face} guide {dir:?}, center miss {}",
                mid.distance(target)
            );
            assert!((left.distance(right) - 0.19).abs() < 0.035);
            assert_eq!(p.bones, c.update(&f, &cx).unwrap().bones);
        }
    }
}
