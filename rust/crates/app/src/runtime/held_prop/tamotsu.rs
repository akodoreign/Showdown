//! Actor-bound Tamotsu overhead. Both routes are in-place, before mount and reflection.
use super::{
    heavy_mounts::{self as fit, Arm, Pose},
    *,
};
use rokugan_anim::library::{MotionClip, MotionLibrary, RosterReceipt, TargetCheck};
use rokugan_anim::pose::blend_quat;
use rokugan_anim::track::TrackKind;
use rokugan_sim::fighter::Move;
use std::sync::Arc;

pub(super) const FOLDER: &str = "one-hand-sword-combo";

struct Take {
    clip: Arc<MotionClip>,
    rotations: Vec<(usize, usize)>,
    hips: usize,
    scale: f32,
}
impl Take {
    fn bind(clip: Arc<MotionClip>, receipt: &RosterReceipt, a: &FighterAsset) -> Option<Self> {
        // The current Mixamo-named body and the previous actor bake share the
        // rig basis; RosterReceipt only allows this declared same-actor pair.
        if a.id != "tamotsu"
            || clip.fighter != a.id
            || clip.folder != FOLDER
            || clip.name != "One Hand Sword Combo"
            || clip.duration < 3.78
            || !matches!(
                receipt.check(&a.id, &clip.target_sha256),
                TargetCheck::Current | TargetCheck::Previous
            )
        {
            return None;
        }
        let scale = ["LeftLeg", "LeftFoot"]
            .into_iter()
            .map(|n| a.rig.bone(n).map(|b| b.local.translation.length()))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .sum::<f32>()
            / clip.bind_leg_length;
        if !scale.is_finite() || scale <= 0. {
            return None;
        }
        let hips = a.rig.bone_index("Hips")?;
        clip.hips_in_place.as_ref()?;
        let mut rotations = Vec::new();
        for (i, t) in clip.tracks.iter().enumerate() {
            let (name, prop) = t.name.split_once('.')?;
            let joint = a.rig.bone_index(name)?;
            if prop == "quaternion" && matches!(t.kind, TrackKind::Quaternion) {
                if t.values.chunks_exact(4).any(|q| {
                    !q.iter().all(|v| v.is_finite()) || q.iter().map(|v| v * v).sum::<f32>() < 1e-8
                }) {
                    return None;
                }
                rotations.push((joint, i));
            } else if t.name != "Hips.position" {
                return None;
            }
        }
        if !rotations.iter().any(|(joint, _)| *joint == hips) {
            return None;
        }
        Some(Self {
            clip,
            rotations,
            hips,
            scale,
        })
    }

    fn height(&self, seconds: f64) -> f32 {
        let mut v = [0.; 3];
        self.clip
            .hips_in_place
            .as_ref()
            .unwrap()
            .evaluate(seconds, &mut v);
        v[1] * self.scale
    }
}

struct Latch {
    serial: u64,
    ready: bool,
    ankle: Option<[Vec3; 2]>,
    entry_y: Option<f32>,
}
#[derive(Default)]
pub(super) struct Scimitar {
    roster: RosterReceipt,
    take: Option<Take>,
    latch: Option<Latch>,
    attempted: bool,
    #[cfg(test)]
    pub(super) sampled: Option<(f64, f32, f32)>,
}
impl Scimitar {
    pub(super) fn new(root: &Path) -> Self {
        let roster =
            RosterReceipt::load(root.join("art/True3d/roster-receipt.json")).unwrap_or_default();
        Self {
            roster,
            ..Self::default()
        }
    }

    pub(super) fn prepare(&mut self, library: &mut MotionLibrary, a: &FighterAsset) {
        self.attempted = true;
        if self.take.is_none() {
            self.take = library
                .clip(FOLDER, &a.id)
                .ok()
                .and_then(|clip| Take::bind(clip, &self.roster, a));
        }
    }

    pub(super) fn apply(
        &mut self,
        f: &Fighter,
        p: &mut Pose<'_>,
        grip: Socket,
        source: Mat4,
        library: &mut MotionLibrary,
    ) -> bool {
        #[cfg(test)]
        {
            self.sampled = None;
        }
        let Some(m) = fit::variant(f) else {
            if f.state != State::Attack
                && !f.hidden
                && !f.disarmed
                && (self.latch.take().is_some() || !self.attempted)
            {
                self.prepare(library, p.asset);
            }
            return false;
        };
        let serial = f.move_serial;
        if self.latch.as_ref().is_none_or(|l| l.serial != serial) {
            self.latch = Some(Latch {
                serial,
                ready: self.take.is_some(),
                ankle: None,
                entry_y: None,
            });
            // A successful late lookup may fill the map, but the already
            // latched move must stay on its local fit until the next input.
            self.prepare(library, p.asset);
        }
        let latch = self.latch.as_mut().unwrap();
        let take = self.take.as_ref().filter(|_| latch.ready);
        let arm = Arm::new(p, false);
        // Wave 9 selects the kodachi underlay; retain JS's 48° minimum
        // bend there (not as a clamp on the authored clip or the bow special).
        for a in [arm, Arm::new(p, true)] {
            let (upper, lower) = a.lengths(p);
            let min = (upper * upper + lower * lower
                - 2. * upper * lower * 48_f32.to_radians().cos())
            .sqrt();
            let shoulder = p.pos(a.upper);
            let ray = p.pos(a.hand) - shoulder;
            if ray.length_squared() < min * min {
                let hand = p.rot(a.hand);
                a.solve(
                    p,
                    shoulder + ray.normalize_or(Vec3::Z) * min,
                    p.pos(a.fore) - shoulder,
                    0.001,
                );
                p.set_rot(a.hand, hand);
            }
        }
        fallback(p, arm, m, f.mf, take.is_some());
        if let Some(take) = take {
            let (sec, weight) = clock(m, f.mf);
            let tilt = overhead(p, arm, f, take, latch, grip, source, sec, weight);
            #[cfg(not(test))]
            let _ = tilt;
            #[cfg(test)]
            {
                self.sampled = Some((sec, weight, tilt));
            }
        }
        true
    }

    #[cfg(test)]
    pub(super) fn replace_prepared(&mut self, other: Self) {
        self.take = other.take;
    }
}

fn clock(m: &Move, k: f64) -> (f64, f32) {
    let (f, l, e) = (m.startup + 1., m.startup + m.active, m.total - 1.);
    let lerp = |a, b, t| a + (b - a) * t;
    let time = if k <= f {
        lerp(2.64, 3.016667, k / f)
    } else if k <= l {
        lerp(3.016667, 3.10, (k - f) / (l - f).max(1.))
    } else {
        lerp(3.10, 3.78, (k - l) / (e - l).max(1.))
    };
    (
        time,
        fit::ease(k, 0., (0.62 * f).max(2.)) * (1. - fit::ease(k, l + 1., e)),
    )
}

fn fallback(p: &mut Pose<'_>, a: Arm, m: &Move, k: f64, take: bool) {
    const GUARD: [Vec3; 3] = [
        Vec3::new(0.55, -0.57, 0.62),
        Vec3::new(0.76, 0.34, -0.38),
        Vec3::new(0.64, 0.73, 0.24),
    ];
    const LOAD: [Vec3; 3] = [
        Vec3::new(-0.29, 0.48, 0.83),
        Vec3::new(0.20, 0.95, -0.23),
        Vec3::new(-0.70, 0.62, 0.34),
    ];
    const HIT: [Vec3; 3] = [
        Vec3::new(0.86, 0.20, 0.46),
        Vec3::new(0.62, 0.22, -0.75),
        Vec3::new(0.89, 0.43, 0.13),
    ];
    const END: [Vec3; 3] = [
        Vec3::new(0.74, -0.63, 0.23),
        Vec3::new(0.60, 0.76, -0.22),
        Vec3::new(0.89, -0.45, -0.08),
    ];
    let first = m.startup + 1.;
    let last = m.startup + m.active;
    let wind = (m.startup * 0.65).round().max(1.);
    let (from, to, t) = if take {
        (GUARD, GUARD, 0.)
    } else if k <= wind {
        (GUARD, LOAD, fit::ease(k, 0., wind))
    } else if k <= first {
        (LOAD, HIT, fit::ease(k, wind, first))
    } else if k <= last {
        (HIT, END, fit::ease(k, first, last))
    } else {
        (
            END,
            GUARD,
            fit::ease(k, last + 0.1 * m.recovery, m.total - 1.),
        )
    };
    // The fitted fallback keys are in actor (+X forward) rather than model space.
    let model = Quat::from_rotation_y(-p.frame.root.yaw);
    let [upper, mut lower, edge] =
        std::array::from_fn(|i| model * from[i].normalize().lerp(to[i].normalize(), t).normalize());
    let rest = |i: usize| p.asset.rig.bones[i].local.translation;
    let upper_rest = rest(a.fore).normalize();
    let lower_rest = rest(a.hand).normalize();
    let guide = (rest(p.index("RightHandThumb1")) - rest(p.index("RightHandPinky1"))).normalize();
    let (sin, cos) = (lower_rest.angle_between(guide) - 34_f32.to_radians()).sin_cos();
    if lower.dot(edge) > cos {
        lower = (lower - edge * lower.dot(edge)).normalize_or(edge.any_orthonormal_vector()) * sin
            + edge * cos;
    }
    let upper = fit::basis(upper, lower) * fit::basis(upper_rest, lower_rest).inverse();
    let fore = fit::basis(lower, edge) * fit::basis(lower_rest, guide).inverse();
    p.set_rot(a.upper, upper);
    p.set_rot(a.fore, fore);
    p.frame.bones[a.hand].rotation = Quat::from_rotation_arc(guide, fore.inverse() * edge);
}

#[allow(clippy::too_many_arguments)]
fn overhead(
    p: &mut Pose<'_>,
    arm: Arm,
    f: &Fighter,
    take: &Take,
    latch: &mut Latch,
    grip: Socket,
    source: Mat4,
    time: f64,
    weight: f32,
) -> f32 {
    let air = !f.grounded();
    let legs = [
        ["LeftUpLeg", "LeftLeg", "LeftFoot", "LeftToeBase"],
        ["RightUpLeg", "RightLeg", "RightFoot", "RightToeBase"],
    ]
    .map(|names| names.map(|n| p.index(n)));
    let base = legs.map(|[a, b, c, d]| {
        (
            p.rot(a),
            p.pos(b),
            p.pos(c),
            p.rot(c),
            p.frame.bones[b].rotation,
            p.frame.bones[d].rotation,
        )
    });
    let anchor = *latch.ankle.get_or_insert_with(|| base.map(|b| b.2));
    let seconds = time.clamp(0., f64::from(take.clip.duration));
    let y = take.height(seconds);
    let first_y = *latch.entry_y.get_or_insert(y);
    // Consume source X/Z travel via the native in-place binding, and keep
    // underlay X/Z. Only the relative low/air hip-height delta is displayed.
    p.frame.bones[take.hips].translation.y += 0.65 * (y - first_y) * weight;
    for &(joint, track) in &take.rotations {
        let mut q = [0.; 4];
        take.clip.tracks[track].evaluate(seconds, &mut q);
        let mut q = Quat::from_array(q).normalize();
        if joint == take.hips {
            q = Quat::from_rotation_y(0.55) * q;
        }
        p.frame.bones[joint].rotation = blend_quat(p.frame.bones[joint].rotation, q, weight.into());
    }
    let twist_axis = p.frame.bones[arm.hand].translation.normalize();
    p.frame.bones[arm.hand].rotation *=
        Quat::from_scaled_axis(Vec3::new(0.05, 0.12, 0.08) * weight);
    for (i, [a, b, c, d]) in legs.into_iter().enumerate() {
        let (hip, knee, _, foot, shin, toe) = base[i];
        if air {
            p.set_rot(a, hip);
            p.frame.bones[b].rotation = shin;
        } else {
            let start = p.pos(a);
            let to = anchor[i] - start;
            let axis = to.normalize_or(-Vec3::Y);
            let (thigh, shin) = (
                p.frame.bones[b].translation.length(),
                p.frame.bones[c].translation.length(),
            );
            let (_, along, height) = fit::triangle(thigh, shin, to.length(), 1e-5);
            let pole = knee.lerp(p.pos(b), 0.38 * weight) - start;
            let pole = (pole - axis * axis.dot(pole)).normalize_or(axis.any_orthonormal_vector());
            p.aim(a, b, start + axis * along + pole * height);
            p.aim(b, c, anchor[i]);
        }
        p.set_rot(c, foot);
        p.frame.bones[d].rotation = toe;
    }
    // The frozen procedural air underlay places the model's bind-floor
    // origin at the sim feet (live-fighter.js:174–183). Native's controller
    // returns an unseated hip origin at f.y in air. Carry that *constant*
    // model offset into this presentation packet; the jump arc and all
    // model-space leg rotations still come from the wave-9 underlay.
    if air {
        p.frame.root.position.y -= p.asset.feet_y;
    }
    // Even zero-weight samples bind, follow the entry legs and clear the steel.
    let floor = p.model_floor(f);
    let raw_to_wrist = p.asset.rig.bones[arm.hand].inverse_bind * grip.1 * source;
    let tilt = clear_steel(p, arm, floor, raw_to_wrist);
    let q = p.frame.bones[arm.hand].rotation;
    let sign = if q.w < 0. { -1. } else { 1. };
    let twist = 2. * (sign * Vec3::new(q.x, q.y, q.z).dot(twist_axis)).atan2(sign * q.w);
    let share = Quat::from_axis_angle(twist_axis, 0.70 * twist * weight);
    p.frame.bones[arm.fore].rotation *= share;
    p.frame.bones[arm.hand].rotation = share.inverse() * q;
    tilt
}

// Centroids of the fourteen occupied .2-unit buckets of the pinned mounted
// steel's POSITION stream (tamotsu-sword-clips.js:31–38). Raw GLB coordinates;
// the exact stock mount's source matrix is applied once, below the wrist.
const STEEL: [Vec3; 14] = [
    Vec3::new(0.79182114, 0.89286364, -0.01288526),
    Vec3::new(0.69906332, 0.77094626, -0.01121989),
    Vec3::new(0.57222875, 0.59875223, -0.01050233),
    Vec3::new(0.45586130, 0.39331981, -0.01262123),
    Vec3::new(0.37942028, 0.28885977, -0.01377839),
    Vec3::new(0.26273143, 0.08501246, -0.01481416),
    Vec3::new(0.16594068, -0.08785693, -0.01509419),
    Vec3::new(0.05768022, -0.25644530, -0.01408348),
    Vec3::new(-0.05545041, -0.42171151, -0.01366500),
    Vec3::new(-0.19668447, -0.57014402, -0.01310328),
    Vec3::new(-0.33804315, -0.72109725, -0.01483285),
    Vec3::new(-0.50504669, -0.84955700, -0.01423638),
    Vec3::new(-0.71057030, -0.94535747, -0.01362186),
    Vec3::new(-0.86701231, -0.99123644, -0.01425133),
];
const CAPSULES: [(&str, &str, f32); 10] = [
    ("Hips", "Spine1", 0.225),
    ("Spine1", "Spine2", 0.255),
    ("Spine2", "Neck", 0.19),
    ("Neck", "Head", 0.14),
    ("LeftArm", "LeftForeArm", 0.09),
    ("LeftForeArm", "LeftHand", 0.145),
    ("LeftHand", "LeftHandMiddle2", 0.077),
    ("LeftUpLeg", "LeftLeg", 0.19),
    ("RightUpLeg", "RightLeg", 0.115),
    ("RightLeg", "RightFoot", 0.075),
];
fn clear_steel(p: &mut Pose<'_>, arm: Arm, floor: f32, wrist_mount: Mat4) -> f32 {
    let (shoulder, elbow, wrist, orient) = (
        p.pos(arm.upper),
        p.pos(arm.fore),
        p.pos(arm.hand),
        p.rot(arm.hand),
    );
    let rays = STEEL.map(|point| orient * wrist_mount.transform_point3(point));
    let caps = CAPSULES.map(|(a, b, r)| {
        let o = p.pos(p.index(a));
        let d = p.pos(p.index(b)) - o;
        (o, d, r, 1. / d.length_squared().max(1e-8))
    });
    let mut delta = Vec3::ZERO;
    for _ in 0..6 {
        let mut depth = 0.;
        let mut outward = Vec3::ZERO;
        for &(o, d, r, inv) in &caps {
            for ray in rays {
                let v = ray + wrist + delta - o;
                let sep = v - d * (v.dot(d) * inv).clamp(0., 1.);
                let len = sep.length();
                let inside = r + 0.046 - len;
                if inside > depth && len > 1e-5 {
                    depth = inside;
                    outward = sep / len;
                }
            }
        }
        if depth <= 0.0001 {
            break;
        }
        delta += outward * depth.min(0.09);
    }
    if delta.length_squared() > 1e-8 {
        arm.solve(
            p,
            wrist + delta.clamp_length_max(0.26),
            elbow - shoulder,
            0.001,
        );
        p.set_rot(arm.hand, orient);
    }
    let tip = rays[13];
    let base_y = p.pos(arm.hand).y;
    let horizontal = tip.x.hypot(tip.z);
    if base_y + tip.y < floor + 0.09 && horizontal > 0.001 {
        let tilt = ((floor + 0.09 - base_y) / tip.length())
            .clamp(-1., 1.)
            .asin()
            - tip.y.atan2(horizontal);
        let axis = Vec3::new(-tip.z, 0., tip.x) / horizontal;
        p.set_rot(arm.hand, Quat::from_axis_angle(axis, tilt) * orient);
        return tilt;
    }
    0.
}
