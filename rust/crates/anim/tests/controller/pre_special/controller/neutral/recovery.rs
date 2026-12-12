//! Normal victim branch of ImpactRecovery (not the hit-role overlay or round KO).
use super::legacy_hit::Binding;
use super::*;
use glam::Mat3;
use rokugan_sim::fighter::State;

type Index = HashMap<String, usize>;
#[derive(Default)]
struct Key {
    angles: Vec<Quat>,
    offset: Vec3,
}
impl Key {
    fn capture(&mut self, pose: &[Transform], offset: Vec3) {
        self.angles.clear();
        self.angles.extend(pose.iter().map(|b| b.rotation));
        self.offset = offset;
    }
    fn mix(&self, other: &Key, t: f32, out: &mut [Transform]) -> Vec3 {
        for ((bone, &a), &b) in out.iter_mut().zip(&self.angles).zip(&other.angles) {
            bone.rotation = blend_quat(a, b, t.into());
        }
        self.offset.lerp(other.offset, t)
    }
}
#[derive(Default)]
pub(super) struct Layer {
    bank: Option<Binding<3>>,
    anchors: Vec<Key>,
    entry: Key,
    land: Key,
    rest: Option<Key>,
    base: Key,
    length: f64,
    launch: bool,
    lag: f32,
    velocity: f32,
    lean: f32,
}
macro_rules! record {
    ($id:literal) => {
        (
            include_bytes!(concat!(env!("OUT_DIR"), "/hit-", $id, ".bin")) as &[u8],
            include!(concat!(env!("OUT_DIR"), "/hit-", $id, "-duration.rs")),
        )
    };
}
fn heading(world: &[Mat4], ix: &Index) -> Vec3 {
    let ray = Quat::from_rotation_y(MODEL_YAW)
        * (world[ix["LeftShoulder"]].w_axis - world[ix["RightShoulder"]].w_axis).truncate();
    Vec3::new(ray.x, 0., ray.z)
        .try_normalize()
        .unwrap_or(Vec3::new(0.45, 0., -0.89))
}
fn rot(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}
fn fitted_rest(s: &RigSnapshot, ix: &Index, h: f32) -> Key {
    let mut p = s.rest.clone();
    for b in &mut p {
        b.rotation = Quat::IDENTITY;
    }
    let hip = ix["Hips"];
    let basis = Quat::from_mat3(&Mat3::from_cols(-Vec3::Z, -Vec3::X, Vec3::Y));
    set_rotation(
        s,
        &mut p,
        hip,
        Quat::from_rotation_y(-MODEL_YAW) * basis * rot(0., 0.1, 0.),
    );
    let mut set = |n: &str, x, y, z| p[ix[n]].rotation = rot(x, y, z);
    set("Spine", 0.015, 0., 0.);
    set("Neck", -0.045, 0.08, 0.);
    set("Head", -0.035, 0.11, 0.035);
    for (side, sign, bend) in [("Left", 1., 0.13), ("Right", -1., 0.24)] {
        for (joint, x, y, z) in [
            ("UpLeg", -bend, sign * 0.09, sign * 0.035),
            ("Leg", 2. * bend, 0., 0.),
            ("Foot", -0.12, sign * 0.12, 0.),
            ("Arm", -0.07, sign * 0.09, sign * 0.17),
            ("ForeArm", -0.12, sign * 0.08, sign * 0.035),
            ("Hand", 0.09, 0., 0.),
        ] {
            set(&format!("{side}{joint}"), x, y, z);
        }
    }
    let regions = s.rest_regions();
    for _ in 0..5 {
        let lows = regions.each_ref().map(|r| s.skinned_min_y(&p, r));
        let Some(trunk) = lows[0] else { break };
        for (n, i, target, span, min, max, sign) in [
            ("LeftUpLeg", 2, 0.002, 0.42, -0.08, 0.12, 1.),
            ("RightUpLeg", 3, 0.002, 0.42, -0.08, 0.12, 1.),
            ("LeftArm", 4, 0.003, 0.29, -0.075, 0.09, 1.),
            ("RightArm", 5, 0.003, 0.29, -0.075, 0.09, 1.),
            ("Neck", 1, 0.006, 0.14, -0.04, 0.05, -1.),
        ] {
            if let Some(low) = lows[i] {
                let a = ((low - trunk - target * h) / (span * h)).clamp(min, max);
                let b = &mut p[ix[n]];
                b.rotation = (Quat::from_rotation_x(sign * a) * b.rotation).normalize();
            }
        }
    }
    let mut key = Key::default();
    key.capture(&p, Vec3::ZERO);
    key
}
impl NeutralPose {
    /// Only the late getup base is exposed by the donor layer: S/K mask the
    /// lying/brace/kneel body completely until tick 13. Solve the authored
    /// kneel -> current weapon's calm vectors before IK, not a clip crossfade.
    fn rise_base(&mut self, f: &Fighter, s: &RigSnapshot, ix: &Index, out: &mut [Transform]) {
        let mut p = Stance::at(f, self.ticks);
        if f.def.id == "sachiko" && !f.disarmed {
            p.drop -= 0.045;
        }
        let t = smoothstep(f.sf, 12., 23.) as f32;
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let fist = f.disarmed || f.def.weapon == "fists";
        let (r, l) = if stowed_width(f).is_some() {
            (p.right, p.left)
        } else if fist {
            ([0.35, 0.90, -0.08], [0.42, 1., 0.12])
        } else if matches!(f.def.weapon, "tanto" | "kodachi" | "yumi") {
            ([0.38, 0.82, -0.02], [0.12, 1.12, 0.24])
        } else {
            ([0.38, 0.82, -0.02], [0.10, 1.08, 0.22])
        };
        for i in 0..3 {
            p.right[i] = mix(r[i], p.right[i]);
            p.left[i] = mix(l[i], p.left[i]);
        }
        p.drop = mix(-0.46, p.drop);
        p.lean = mix(26., p.lean);
        p.twist = mix(if fist { -20. } else { -10. }, p.twist);
        p.head = mix(10., p.head);
        p.shift *= t;
        p.tilt *= t;
        p.feet = [mix(-0.4, p.feet[0]), mix(0.22, p.feet[1])];
        p.gaze = 0.;
        let hist = &mut self.recovery;
        let lean = if f.sf < 5. {
            8. + 15. * smoothstep(f.sf, 0., 5.) as f32
        } else if f.sf <= 12. {
            23. + 3. * smoothstep(f.sf, 5., 12.) as f32
        } else {
            p.lean
        };
        hist.velocity +=
            -0.25 * hist.lag - 0.35 * hist.velocity - 0.35 * (lean - hist.lean).clamp(-12., 12.);
        hist.lean = lean;
        hist.lag = (hist.lag + hist.velocity).clamp(-9., 9.);
        p.head = (p.head + hist.lag).clamp(-35., 35.);
        self.retarget(f, s, ix, out, &p, false);
    }
    pub(in crate::controller) fn recovery(
        &mut self,
        f: &Fighter,
        enter: bool,
        prior: Option<&PoseFrame>,
        s: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
    ) -> (Vec3, &'static str) {
        let hip = ix["Hips"];
        let yaw = Quat::from_rotation_y(MODEL_YAW);
        let mirror = f.facing as f32;
        let base_hip = yaw * self.bind_worlds[hip].w_axis.truncate();
        if f.state == State::Getup {
            self.rise_base(f, s, ix, out);
        } else {
            out.copy_from_slice(&s.rest);
        }
        let layer = &mut self.recovery;
        if enter || layer.anchors.is_empty() {
            layer.land.angles.clear();
            layer.lean = 8.;
            layer.velocity = 0.;
            layer.lag = 0.;
            let prev = prior.map_or(&*out, |p| p.bones.as_slice());
            s.compose_worlds(prev, &mut self.worlds);
            let origin = prior.map_or(Vec3::ZERO, |p| {
                Vec3::new(
                    (p.root.position.x - f.x as f32) * mirror,
                    0.,
                    p.root.position.z - f.z as f32,
                )
            });
            layer
                .entry
                .capture(prev, origin + yaw * self.worlds[hip].w_axis.truncate());
            let upright = if f.state == State::Knockdown && prior.is_some() {
                heading(&self.worlds, ix)
            } else {
                Vec3::new(0.45, 0., -0.89)
            };
            let lying = -Vec3::Z;
            let facing = lying.lerp(upright, 0.38).normalize();
            let g = -data::GRAV
                * if f.move_.as_ref().is_some_and(|m| m.floaty) {
                    0.6
                } else {
                    1.
                };
            let v = f.vy - g * 0.5;
            layer.length = f.sf + ((v + (v * v + 2. * g * f.y.max(0.)).sqrt()) / g).max(5.);
            layer.launch = f.vy > 0.095 || f.y > 0.35;
            let bank = layer.bank.get_or_insert_with(|| {
                Binding::from_records(
                    ix,
                    &self.bind_worlds,
                    s.pose_parent_rotation(&s.rest, hip),
                    [record!("7"), record!("366"), record!("350")],
                )
            });
            let loaded = if layer.launch { (0, 0.09) } else { (1, 0.315) };
            let mut donor = s.rest.clone();
            layer.anchors.clear();
            for (id, phase, dir) in [
                (loaded.0, loaded.1, upright),
                (1, 0.545, facing),
                (1, 0.72, lying),
                (2, 0.10, facing),
                (2, 0.40, upright),
            ] {
                donor.copy_from_slice(&s.rest);
                bank.sample(id, phase, 1., &mut donor);
                s.compose_worlds(&donor, &mut self.worlds);
                let across = heading(&self.worlds, ix);
                let turn = dir.x.atan2(dir.z) - across.x.atan2(across.z);
                let parent = s.pose_parent_rotation(&donor, hip);
                donor[hip].rotation =
                    (parent.inverse() * Quat::from_rotation_y(turn) * parent * donor[hip].rotation)
                        .normalize();
                if f.def.id == "shogen" && f.state == State::Knockdown && id != 2 {
                    for (n, w) in [("Neck", 0.75), ("Head", 0.70)] {
                        donor[ix[n]].rotation = donor[ix[n]].rotation.slerp(Quat::IDENTITY, w);
                    }
                }
                let mut k = Key::default();
                k.capture(
                    &donor,
                    Quat::from_rotation_y(0.72) * self.bind_worlds[hip].w_axis.truncate(),
                );
                layer.anchors.push(k);
            }
        }
        if f.state == State::Getup {
            s.compose_worlds(out, &mut self.worlds);
            layer
                .base
                .capture(out, yaw * self.worlds[hip].w_axis.truncate());
        }
        out.copy_from_slice(&s.rest);
        let a = &layer.anchors;
        let (offset, label) = match f.state {
            State::Knockdown => {
                let u = (f.sf / layer.length).clamp(0., 1.) as f32;
                let (p, q, t, label) = if u < 0.26 {
                    (
                        &layer.entry,
                        &a[0],
                        u / 0.26,
                        if layer.launch {
                            "impact:fall-entry-#7"
                        } else {
                            "impact:fall-entry-#366"
                        },
                    )
                } else if u < 0.59 {
                    (
                        &a[0],
                        &a[1],
                        (u - 0.26) / 0.33,
                        if layer.launch {
                            "impact:fall-#7-to-#366"
                        } else {
                            "impact:fall-#366-loaded-to-seat"
                        },
                    )
                } else {
                    (
                        &a[1],
                        &a[2],
                        (u - 0.59) / 0.41,
                        "impact:fall-#366-to-touchdown",
                    )
                };
                let off = p.mix(q, t.clamp(0., 1.), out);
                layer.land.capture(out, off);
                (off, label)
            }
            State::Down => {
                let r = layer.rest.get_or_insert_with(|| {
                    fitted_rest(s, ix, data::standing_height(f.def.id) as f32)
                });
                if f.sf <= 16. {
                    let land = if layer.land.angles.is_empty() {
                        &a[2]
                    } else {
                        &layer.land
                    };
                    (
                        land.mix(r, smoothstep(f.sf, 0., 13.) as f32, out),
                        "impact:down-land-to-supine",
                    )
                } else {
                    (
                        r.mix(&a[3], smoothstep(f.sf, 16., 36.) as f32, out),
                        "impact:down-supine-to-#350",
                    )
                }
            }
            State::Getup => {
                let u = (f.sf / 22.).clamp(0., 1.) as f32;
                if u < 0.55 {
                    (
                        a[3].mix(&a[4], u / 0.55, out),
                        "impact:rise-#350-seat-to-kneel",
                    )
                } else {
                    (
                        a[4].mix(&layer.base, ((u - 0.55) / 0.45).min(1.), out),
                        "impact:rise-#350-to-base",
                    )
                }
            }
            _ => unreachable!(),
        };
        let d = offset - base_hip;
        (Vec3::new(mirror * d.x, 0., d.z), label)
    }
}
