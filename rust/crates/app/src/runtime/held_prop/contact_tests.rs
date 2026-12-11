use super::{blade_tests::fixture, *};
use crate::hooks::{Counts, HudState, TickHooks};
use rokugan_sim::fighter::NoopHooks;

fn joint(rt: &MatchRuntime, slot: usize, body: &FighterInstance<'_>, name: &str) -> Mat4 {
    body.transform
        * Socket::new(rt.assets[slot].as_ref().unwrap(), name)
            .unwrap()
            .at(body)
            .unwrap()
}
fn palm(rt: &MatchRuntime, slot: usize, body: &FighterInstance<'_>, left: bool) -> Vec3 {
    let (hand, middle) = if left {
        ("LeftHand", "LeftHandMiddle1")
    } else {
        ("RightHand", "RightHandMiddle1")
    };
    joint(rt, slot, body, hand)
        .w_axis
        .truncate()
        .lerp(joint(rt, slot, body, middle).w_axis.truncate(), 0.72)
}
fn start(id: &str, opponent: &str, slot: usize, face: f64, gap: f64) -> MatchRuntime {
    let mut rt = fixture(id, opponent, slot);
    for (i, f) in rt.m.f.iter_mut().enumerate() {
        f.to_neutral();
        f.facing = if i == slot { face } else { -face };
        f.x = -f.facing * gap / 2.;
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
fn at(m: Mat4) -> Vec3 {
    m.w_axis.truncate()
}
fn axis(m: Mat4) -> Vec3 {
    m.transform_vector3(Vec3::Y).normalize()
}

#[test]
fn heavy_contact_targets_current_opponent_chest_or_whiff_and_keeps_mounted_finish() {
    let mut checks = Vec::new();
    for (slot, face) in [(0, 1.), (1, -1.)] {
        for (range, depth) in [(4.4, 0.), (1.35, 0.), (1.35, 0.50)] {
            let mut rt = start("sachiko", "yasurugi", slot, face, range);
            rt.m.f[slot].start_normal("heavy", 1., &mut NoopHooks);
            let m = rt.m.f[slot].move_.clone().unwrap();
            let (impact, peak) = (m.startup + 1., m.total - 12.);
            rt.update_anim();
            let mut previous = None;
            let mut seen = [false; 2];
            for _ in 0..90 {
                let f = &rt.m.f[slot];
                if f.state != State::Attack {
                    break;
                }
                let mf = f.mf;
                if previous == Some(mf) {
                    tick(&mut rt);
                    continue;
                }
                // Match the decision boundary with a same-tick defender pose,
                // without sim movement or hitstop masking the reach gate.
                if mf == impact && range < 2. {
                    let o = &mut rt.m.f[1 - slot];
                    o.state = State::Crouch;
                    o.sf += 1.;
                    o.z = depth;
                    rt.update_anim();
                }
                let (ds, n) = rt.render_instances();
                assert_eq!(n, 2);
                assert_eq!(ds.len(), n + 1);
                let r = palm(&rt, slot, &ds[slot], false);
                let l = palm(&rt, slot, &ds[slot], true);
                let mid = r.lerp(l, 0.5);
                let d = axis(ds[n].transform);
                let f = &rt.m.f[slot];
                let chest = at(joint(&rt, slot, &ds[slot], "Spine2"));
                let other_chest = at(joint(&rt, 1 - slot, &ds[1 - slot], "Spine2"));
                let fallback = Vec3::new((f.x + face * 1.2) as f32, (f.y + 1.2) as f32, f.z as f32);
                let target = if range < 2. && depth < 0.50 {
                    other_chest
                } else {
                    fallback
                };
                if [0., 11., impact, 21., 32., peak, 53.].contains(&mf) {
                    eprintln!(
                        "heavy,{slot},{face},{range},{depth},{mf},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5}",
                        d.y.asin().to_degrees(),
                        d.x * face as f32,
                        r.distance(l),
                        mid.y,
                        d.dot((target - mid).normalize()),
                        mid.distance(chest + Vec3::new(face as f32 * 0.34, 0.04, 0.))
                    );
                    snapshot(
                        &rt,
                        slot,
                        &ds,
                        n,
                        &format!("sachiko-{slot}-{range}-{depth}-{mf}"),
                    );
                }
                if mf == 21. && range == 4.4 {
                    // Frozen JS slot: forward +0.541, palm gap 0.178 m.
                    assert!(
                        (d.x * face as f32 - 0.541).abs() < 0.20
                            && (0.129..=0.221).contains(&r.distance(l))
                    );
                    assert!(
                        (at(joint(&rt, slot, &ds[slot], "Neck"))
                            - at(joint(&rt, slot, &ds[slot], "Hips")))
                        .dot(Vec3::new(face as f32, -30f32.to_radians().tan(), 0.))
                            < 1e-4
                    );
                }
                if mf == impact || mf == peak {
                    let expected = if mf == impact {
                        (target - mid).normalize()
                    } else {
                        Vec3::new(face as f32 * 0.62, 0.785, 0.).normalize()
                    };
                    let gap = r.distance(l);
                    checks.push((slot, range, depth, mf, d.dot(expected), gap));
                    seen[usize::from(mf == peak)] = true;
                    if mf == peak {
                        assert!(
                            mid.distance(chest + Vec3::new(face as f32 * 0.34, 0.04, 0.)) < 0.03
                        );
                    }
                    assert!(ds[n].transform.transform_point3(Vec3::Y * 0.15).distance(r) < 1e-4);
                }
                previous = Some(mf);
                tick(&mut rt);
            }
            assert_eq!(seen, [true; 2]);
        }
    }
    for (slot, range, depth, mf, dot, gap) in checks {
        assert!(
            dot > 0.97 && (0.129..=0.221).contains(&gap),
            "{slot}/{range}/{depth} mf{mf} target alignment {dot:.5} gap {gap:.5}"
        );
    }
}

#[test]
fn tetsubo_reuses_last_valid_axis_in_current_primary_wrist_space() {
    for face in [-1., 1.] {
        let mut rt = start("sachiko", "yasurugi", 0, face, 4.4);
        let (ds, n) = rt.render_instances();
        let wrist = joint(&rt, 0, &ds[0], "RightHand");
        let expected = wrist
            .inverse()
            .transform_vector3(axis(ds[n].transform))
            .normalize();
        let right = palm(&rt, 0, &ds[0], false);
        let body = ds[0].transform;
        let fixture = |rt: &mut MatchRuntime, gap: f32, turn: f32| {
            let asset = rt.assets[0].as_ref().unwrap();
            let pose = rt.poses[0].as_mut().unwrap();
            let left = right + Vec3::X * gap;
            for name in ["LeftHand", "LeftHandMiddle1"] {
                let j = asset.rig.bone_index(name).unwrap();
                pose.skinning[j] = Mat4::from_translation(body.inverse().transform_point3(left))
                    * asset.rig.bones[j].inverse_bind;
            }
            let j = asset.rig.bone_index("RightHand").unwrap();
            let wrist = body.inverse() * wrist;
            let turned = wrist * Mat4::from_rotation_z(turn);
            pose.skinning[j] = turned * asset.rig.bones[j].inverse_bind;
        };
        for (gap, turn) in [(0., 0.4), (0.55, -0.8)] {
            fixture(&mut rt, gap, turn);
            let (ds, n) = rt.render_instances();
            let wrist = joint(&rt, 0, &ds[0], "RightHand");
            let actual = wrist
                .inverse()
                .transform_vector3(axis(ds[n].transform))
                .normalize();
            let dot = expected.dot(actual);
            assert!(
                dot > 0.9999,
                "{face} invalid gap={gap:.4} wrist axis dot={dot:.4}"
            );
            assert_eq!(rt.render_instances().0[n].transform, ds[n].transform);
        }
    }
}

#[test]
fn rensei_idle_seats_visible_hilt_at_the_hip_in_runtime_packets() {
    let mut offsets = Vec::new();
    for face in [-1., 1.] {
        let mut rt = start("rensei", "natsuko", 0, face, 4.4);
        for _ in 0..33 {
            tick(&mut rt);
        }
        let (ds, n) = rt.render_instances();
        assert_eq!(ds.len(), n + 2);
        let hip = at(joint(&rt, 0, &ds[0], "Hips"));
        let sheath = ds[n].transform;
        let blade = ds[n + 1].transform;
        assert!(sheath.abs_diff_eq(blade, 1e-5), "blade is still seated");
        let delta = at(sheath) - hip;
        let d = axis(sheath);
        eprintln!(
            "rensei,{face},{},{delta:?},{d:?},hip={hip:?},seat={:?}",
            rt.m.f[0].sf,
            at(sheath)
        );
        snapshot(&rt, 0, &ds, n, &format!("rensei-{face}"));
        let mut hilt_clear = 0;
        for y in [-0.13, -0.10, -0.07] {
            let p = blade.transform_point3(Vec3::Y * y);
            if body_camera_depth(&rt, &ds[0], p) <= p.z + 0.012 {
                hilt_clear += 1;
            }
        }
        offsets.push((face, delta, d, hilt_clear));
    }
    for (face, delta, d, clear) in offsets {
        assert!(
            delta.x * face as f32 > 0.10 && delta.y > 0.005 && d.x * (face as f32) < -0.7,
            "{face}: hip offset {delta:?}, saya tip ray {d:?}"
        );
        assert!(
            clear >= 2,
            "{face}: only {clear}/3 hilt grip stations visible from arena side"
        );
    }
}

fn body_camera_depth(rt: &MatchRuntime, body: &FighterInstance<'_>, p: Vec3) -> f32 {
    let g = &rt.assets[0].as_ref().unwrap().rig.geometry;
    let vertices: Vec<Vec3> = g
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let posed = (0..4)
                .map(|j| {
                    body.palette[g.joints[i][j] as usize].transform_point3(*p) * g.weights[i][j]
                })
                .sum();
            body.transform.transform_point3(posed)
        })
        .collect();
    g.indices
        .chunks_exact(3)
        .fold(f32::NEG_INFINITY, |max, tri| {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| vertices[i as usize]);
            let (b, c, q) = (b - a, c - a, p - a);
            let den = b.x * c.y - b.y * c.x;
            if den.abs() < 1e-8 {
                return max;
            }
            let u = (q.x * c.y - q.y * c.x) / den;
            let v = (b.x * q.y - b.y * q.x) / den;
            if u >= 0. && v >= 0. && u + v <= 1. {
                max.max(a.z + u * b.z + v * c.z)
            } else {
                max
            }
        })
}

// Optional packet dump for the external CPU raster harness. No GPU/adapter.
fn snapshot(rt: &MatchRuntime, slot: usize, ds: &[FighterInstance<'_>], n: usize, name: &str) {
    let Some(out) = std::env::var_os("SACHIKO_PACKET_DIR") else {
        return;
    };
    let folder = Path::new(&out).join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let a = rt.assets[slot].as_ref().unwrap();
    let body = &ds[slot];
    let center = Vec3::new(rt.m.f[slot].x as f32, 0., rt.m.f[slot].z as f32);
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
    let draws: Vec<_> = ds[n..].iter().map(|d| serde_json::json!({"handle":d.fighter.0,"mat":(Mat4::from_translation(-center)*d.transform).to_cols_array()})).collect();
    std::fs::write(
        folder.join("draws.json"),
        serde_json::to_vec(&draws).unwrap(),
    )
    .unwrap();
}

// Positions from the actual mounted display packet, not the controller's
// pre-contact pose. The frozen JS release shows a rearward, readable club
// at entry and again at the last recovery tick, mirrored in both slots.
fn heavy_extreme_packets(mut check: impl FnMut(f64, f64, Vec3, Vec3, Vec3)) {
    for (slot, face) in [(0, 1.), (1, -1.)] {
        let mut rt = start("sachiko", "yasurugi", slot, face, 4.4);
        rt.m.f[slot].start_normal("heavy", 1., &mut NoopHooks);
        rt.update_anim();
        for tick_index in 0..=54 {
            let f = &rt.m.f[slot];
            assert_eq!(f.facing, face);
            if tick_index == 54 {
                assert_eq!((f.state, f.sf), (State::Idle, 0.));
            } else {
                assert_eq!((f.state, f.mf), (State::Attack, f64::from(tick_index)));
            }
            let (ds, n) = rt.render_instances();
            assert_eq!((n, ds.len()), (2, 3));
            let right = palm(&rt, slot, &ds[slot], false);
            let left = palm(&rt, slot, &ds[slot], true);
            let club = ds[n].transform;
            assert!(club.transform_point3(Vec3::Y * 0.15).distance(right) < 1e-4);
            check(face, f64::from(tick_index), axis(club), right, left);
            if tick_index != 54 {
                tick(&mut rt);
            }
        }
    }
}

#[test]
fn sachiko_heavy_winds_from_the_readable_rearward_carry() {
    heavy_extreme_packets(|face, mf, shaft, right, left| {
        // Frozen JS mf0 +22.36°, mf4 +5.63°, mf8 +3.39°, with
        // signed shaft forward −.917/−.994/−.953 respectively.
        let (forward, height) = match mf as i32 {
            0 => (-0.917, 1.124),
            4 => (-0.994, 1.231),
            8 => (-0.953, 1.448),
            _ => return,
        };
        let actual_forward = shaft.x * face as f32;
        let actual_height = right.lerp(left, 0.5).y;
        assert!(
            (actual_forward - forward).abs() < 0.18 && (actual_height - height).abs() < 0.13,
            "facing {face}, mf{mf}: forward {actual_forward:.5}, grip height {actual_height:.5}"
        );
    });
}

#[test]
fn sachiko_heavy_returns_to_a_readable_rearward_carry() {
    heavy_extreme_packets(|face, mf, shaft, right, left| {
        // Frozen JS: last recovery pose, then the first neutral pose. The club
        // must not turn edge-on again as idle picks up from the corrected pose.
        let (expected_forward, expected_pitch, expected_height) = match mf as i32 {
            53 => (-0.881, 25.86, 1.103),
            54 => (-0.919, 22.03, 1.111),
            _ => return,
        };
        let forward = shaft.x * face as f32;
        let pitch = shaft.y.asin().to_degrees();
        let height = right.lerp(left, 0.5).y;
        assert!(
            (forward - expected_forward).abs() < 0.15
                && (pitch - expected_pitch).abs() < 12.
                && (height - expected_height).abs() < 0.13,
            "facing {face}, mf{mf}: forward {forward:.5}, pitch {pitch:.3}, grip height {height:.5}"
        );
    });
}
