use super::{blade_tests::fixture, *};
use crate::hooks::{Counts, HudState, TickHooks};

fn playback(id: &str, dummy: &str, face: f64) -> MatchRuntime {
    let mut rt = fixture(id, dummy, 0);
    for (i, f) in rt.m.f.iter_mut().enumerate() {
        f.to_neutral();
        f.facing = if i == 0 { face } else { -face };
        f.x = -2.2 * f.facing;
    }
    for _ in 0..15 {
        tick(&mut rt);
    }
    rt
}
fn tick(rt: &mut MatchRuntime) {
    rt.tick(
        &mut NullInput,
        &mut TickHooks::<kira::DefaultBackend>::new(
            None,
            &mut HudState::default(),
            &mut Counts::default(),
            0,
        ),
    );
}
fn sample(
    rt: &mut MatchRuntime,
    tick_id: usize,
    mut visit: impl FnMut(&MatchRuntime, &[FighterInstance<'_>], usize),
) {
    for _ in 0..tick_id {
        tick(rt);
    }
    let (ds, n) = rt.render_instances();
    assert_eq!(n, 2);
    visit(rt, &ds, n);
}
fn joint(rt: &MatchRuntime, body: &FighterInstance<'_>, name: &str) -> Mat4 {
    body.transform
        * Socket::new(rt.assets[0].as_ref().unwrap(), name)
            .unwrap()
            .at(body)
            .unwrap()
}
fn grip(rt: &MatchRuntime, body: &FighterInstance<'_>, side: &str, fract: f32) -> Vec3 {
    joint(rt, body, &format!("{side}Hand"))
        .w_axis
        .truncate()
        .lerp(
            joint(rt, body, &format!("{side}HandMiddle1"))
                .w_axis
                .truncate(),
            fract,
        )
}
fn mount(ds: &[FighterInstance<'_>], n: usize, handle: usize) -> Mat4 {
    let mut draws = ds[n..].iter().filter(|d| d.fighter == FighterId(handle));
    let draw = draws
        .next()
        .expect("authored prop missing from actual draw list");
    assert!(draws.next().is_none(), "duplicate held prop");
    assert_eq!(draw.palette, &[Mat4::IDENTITY]);
    draw.transform
}
fn report(
    rt: &MatchRuntime,
    label: &str,
    at_tick: usize,
    body: &FighterInstance<'_>,
    m: Mat4,
    a: f32,
    b: f32,
) -> Vec3 {
    let f = &rt.m.f[0];
    let facing = f.facing as f32;
    let world = m.transform_vector3(Vec3::Y).normalize();
    let local = body.transform.inverse() * m;
    let signed = world * Vec3::new(facing, 1., 1.);
    eprintln!(
        "{label},{facing},{at_tick},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:?},{:?},{:?},{:?},{:?},{:?},{:?}",
        rt.ctrls[0].as_ref().unwrap().selection().folder,
        world.y.asin().to_degrees(),
        signed.x,
        signed.z,
        m.transform_point3(Vec3::Y * a).y,
        m.transform_point3(Vec3::Y * b).y,
        local.w_axis.truncate(),
        local.transform_vector3(Vec3::Y).normalize(),
        grip(rt, body, "Left", 0.72),
        grip(rt, body, "Right", 0.72),
        joint(rt, body, "Spine2").w_axis.truncate(),
        joint(rt, body, "Head").w_axis.truncate(),
        joint(rt, body, "Hips").w_axis.truncate()
    );
    signed
}

#[test]
fn haruki_idle_bo_crosses_torso_with_both_bindings_occupied() {
    let mut faults = Vec::new();
    for face in [-1., 1.] {
        let mut rt = playback("haruki", "mitsue", face);
        for (delta, t) in [(0, 0), (30, 30), (28, 58), (2, 60), (54, 114)] {
            sample(&mut rt, delta, |rt, ds, n| {
                let m = mount(ds, n, 2);
                let body = &ds[0];
                let heading = report(rt, "haruki-bo", t, body, m, -0.66, 1.14);
                snapshot(rt, ds, n, t);
                let head = m.transform_point3(Vec3::Y * 1.14).y - joint(rt, body, "Head").w_axis.y;
                let hips =
                    joint(rt, body, "Hips").w_axis.y - m.transform_point3(Vec3::Y * (-0.66)).y;
                if !(heading.y > 0.64 && heading.x > 0.45 && head > 0.1 && hips > 0.1) {
                    faults.push(format!(
                        "{face}/{t} staff axis={heading:?}, tip/head={head:.3}, butt/hips={hips:.3}"
                    ));
                }
                for (side, station, off) in [
                    ("Right", 0., Vec3::new(-0.027_117, -0.092_249, 0.022_275)),
                    ("Left", 0.27, Vec3::new(0.032_326, -0.108_586, 0.016_907)),
                ] {
                    let dist = joint(rt, body, &format!("{side}Hand"))
                        .transform_point3(off)
                        .distance(m.transform_point3(Vec3::Y * station));
                    if dist >= 0.003 {
                        faults.push(format!(
                            "{face}/{t} {side} grip missed its finite binding by {dist:.4} m"
                        ));
                    }
                }
            });
        }
        check_disarm_and_pickup(rt, 1);
    }
    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn sachiko_idle_club_extends_behind_raised_grip_in_both_facings() {
    let mut poses = Vec::new();
    for face in [-1., 1.] {
        let mut rt = playback("sachiko", "yasurugi", face);
        for (delta, t) in [(30, 30), (30, 60), (54, 114), (3, 117)] {
            sample(&mut rt, delta, |rt, ds, n| {
                let body = &ds[0];
                let m = mount(ds, n, 2);
                let d = report(rt, "sachiko-tetsubo", t, body, m, -0.16, 1.3405);
                snapshot(rt, ds, n, t);
                let right = grip(rt, body, "Right", 0.72);
                let left = grip(rt, body, "Left", 0.72);
                let gap = right.distance(left);
                assert!(m.transform_point3(Vec3::Y * 0.15).distance(right) < 1e-4);
                poses.push((
                    face,
                    t,
                    d,
                    gap,
                    right.lerp(left, 0.5).y - joint(rt, body, "Hips").w_axis.y,
                ));
            });
        }
        check_disarm_and_pickup(rt, 1);
    }
    for (face, t, d, gap, height) in poses {
        assert!(
            d.x < -0.66 && d.y > 0.15 && (0.12..0.32).contains(&gap) && height > 0.20,
            "{face}/{t} club should point back and up from raised paired hands: {d:?}, gap={gap}, height above hips={height}"
        );
    }
}

fn check_disarm_and_pickup(mut rt: MatchRuntime, held_count: usize) {
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    rt.m.disarm(0, &mut hooks);
    rt.update_anim();
    for _ in 0..30 {
        rt.advance_drops();
    }
    let (ds, n) = rt.render_instances();
    assert_eq!(ds.len() - n, 1, "sim disarm drops only the primary");
    assert_eq!(ds[n].fighter, FighterId(2));
    let d = &rt.m.drops[0];
    rt.m.f[0].x = d.x;
    rt.m.f[0].z = d.z;
    rt.tick(&mut NullInput, &mut hooks);
    assert!(!rt.m.f[0].disarmed && rt.m.drops.is_empty());
    let (ds, n) = rt.render_instances();
    assert_eq!(ds.len() - n, held_count);
}

fn snapshot(rt: &MatchRuntime, ds: &[FighterInstance<'_>], n: usize, tick: usize) {
    let Some(out) = std::env::var_os("MOUNT_PACKET_DIR") else {
        return;
    };
    let f = &rt.m.f[0];
    let folder = Path::new(&out).join(format!("{}-{}-{tick}", f.def.id, f.facing));
    std::fs::create_dir_all(&folder).unwrap();
    let a = rt.assets[0].as_ref().unwrap();
    let body = &ds[0];
    let center = Vec3::new(f.x as f32, 0., f.z as f32);
    for (i, s) in a.surfaces().enumerate() {
        let bytes = s
            .vertices
            .iter()
            .flat_map(|v| {
                let p = Vec3::from_array(v.position);
                let v = (0..4)
                    .map(|j| body.palette[v.joints[j] as usize].transform_point3(p) * v.weights[j])
                    .sum();
                (body.transform.transform_point3(v) - center)
                    .to_array()
                    .into_iter()
                    .flat_map(f32::to_le_bytes)
            })
            .collect::<Vec<_>>();
        std::fs::write(folder.join(format!("{i}.f32")), bytes).unwrap();
        std::fs::write(
            folder.join(format!("{i}.u32")),
            s.indices
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap();
    }
    let draws:Vec<_>=ds[n..].iter().map(|d|serde_json::json!({"handle":d.fighter.0,"mat":(Mat4::from_translation(-center)*d.transform).to_cols_array()})).collect();
    std::fs::write(
        folder.join("draws.json"),
        serde_json::to_vec(&draws).unwrap(),
    )
    .unwrap();
}
