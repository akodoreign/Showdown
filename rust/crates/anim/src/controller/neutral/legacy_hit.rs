//! Only the grounded `ImpactRecovery.update` hitstun arm. The role-specific
//! upper donor is sampled later. No knockdown, KO, floor-rest or getup routing.
use super::*;
use glam::Mat3;

const NAMES: [&str; 20] = [
    "Hips",
    "Spine",
    "Spine1",
    "Spine2",
    "Neck",
    "Head",
    "LeftShoulder",
    "LeftArm",
    "LeftForeArm",
    "LeftHand",
    "LeftUpLeg",
    "LeftLeg",
    "LeftFoot",
    "RightShoulder",
    "RightArm",
    "RightForeArm",
    "RightHand",
    "RightUpLeg",
    "RightLeg",
    "RightFoot",
];
const PARENT: [usize; 20] = [
    0, 0, 1, 2, 3, 4, 3, 6, 7, 8, 0, 10, 11, 3, 13, 14, 15, 0, 17, 18,
];
struct Key {
    ms: u32,
    q: [Quat; 20],
}
struct Take {
    keys: Vec<Key>,
    duration: f64,
}
pub(super) struct Binding<const N: usize = 2> {
    joints: [Option<usize>; 20],
    takes: [Take; N],
}

// humanoid-playback.js:38–44,502–554. Decode on the actual fighter's bind
// directions. The bank stores signed directions, not model-space quaternions.
fn basis(x: Vec3, up: Vec3) -> Quat {
    let z = x.cross(up);
    if z.length_squared() < 1e-6 {
        return Quat::IDENTITY;
    }
    let z = z.normalize();
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x).normalize(), z)).normalize()
}
impl Binding {
    fn new(ix: &HashMap<String, usize>, bind: &[Mat4], hip_parent: Quat) -> Self {
        Self::from_records(
            ix,
            bind,
            hip_parent,
            [
                (
                    include_bytes!(concat!(env!("OUT_DIR"), "/hit-174.bin")),
                    include!(concat!(env!("OUT_DIR"), "/hit-174-duration.rs")),
                ),
                (
                    include_bytes!(concat!(env!("OUT_DIR"), "/hit-171.bin")),
                    include!(concat!(env!("OUT_DIR"), "/hit-171-duration.rs")),
                ),
            ],
        )
    }
    fn apply(&self, lower: bool, phase: f64, weight: f32, out: &mut [Transform]) {
        self.sample(usize::from(lower), phase, weight, out);
    }
}
impl<const N: usize> Binding<N> {
    pub(super) fn from_records(
        ix: &HashMap<String, usize>,
        bind: &[Mat4],
        hip_parent: Quat,
        records: [(&[u8], f64); N],
    ) -> Self {
        let joints = NAMES.map(|n| ix.get(n).copied());
        let limb_ends = [
            "LeftArm",
            "LeftForeArm",
            "LeftHand",
            "LeftHandMiddle2",
            "LeftLeg",
            "LeftFoot",
            "LeftToeBase",
            "RightArm",
            "RightForeArm",
            "RightHand",
            "RightHandMiddle2",
            "RightLeg",
            "RightFoot",
            "RightToeBase",
        ];
        let rest: [Vec3; 14] =
            std::array::from_fn(|i| match (joints[6 + i], ix.get(limb_ends[i])) {
                (Some(a), Some(&b)) => {
                    (bind[b].w_axis.truncate() - bind[a].w_axis.truncate()).normalize_or_zero()
                }
                _ => Vec3::ZERO,
            });
        let decode = |rows: &[u8], duration| {
            let keys = rows
                .chunks_exact(59)
                .map(|row| {
                    let dir = |n: usize| {
                        let b = &row[8 + 3 * n..];
                        Vec3::new(b[0] as i8 as f32, b[1] as i8 as f32, b[2] as i8 as f32)
                            .normalize_or_zero()
                    };
                    let pelvis = basis(dir(0), dir(1));
                    let chest = basis(dir(2), dir(1));
                    let head = basis(dir(3), dir(4).cross(dir(3)).normalize_or_zero());
                    let mut absolute = [Quat::IDENTITY; 20];
                    absolute[..6].copy_from_slice(&[
                        pelvis,
                        pelvis.slerp(chest, 0.36),
                        pelvis.slerp(chest, 0.72),
                        chest,
                        chest.slerp(head, 0.52),
                        head,
                    ]);
                    for side in 0..2 {
                        let collar = 6 + side * 7;
                        let start = 5 + side * 6;
                        let ray = rest[side * 7];
                        let reach = chest.inverse() * dir(start);
                        let lift = smoothstep(reach.y as f64, -0.48, 0.92) as f32;
                        let forward = smoothstep(reach.z as f64, 0.10, 0.92) as f32;
                        absolute[collar] = if ray == Vec3::ZERO {
                            chest
                        } else {
                            chest
                                * Quat::from_rotation_arc(
                                    ray,
                                    (ray + Vec3::new(0., 0.42 * lift, 0.19 * forward)).normalize(),
                                )
                        };
                        for n in 1..7 {
                            let i = collar + n;
                            let parent = absolute[PARENT[i]];
                            let direction = dir(start + n - 1);
                            let from = parent * rest[i - 6];
                            absolute[i] = if from.length_squared() > 0.5
                                && direction.length_squared() > 0.5
                            {
                                Quat::from_rotation_arc(from.normalize(), direction) * parent
                            } else {
                                parent
                            };
                        }
                    }
                    let mut q = std::array::from_fn(|i| {
                        (absolute[PARENT[i]].inverse() * absolute[i]).normalize()
                    });
                    // JS samples the bank with model yaw .72, then captures in an
                    // unmirrored world basis. Native retains its MODEL_YAW placement.
                    q[0] = hip_parent.inverse() * Quat::from_rotation_y(0.72 - MODEL_YAW) * pelvis;
                    Key {
                        ms: u32::from_le_bytes(row[..4].try_into().unwrap()),
                        q,
                    }
                })
                .collect();
            Take { keys, duration }
        };
        Self {
            joints,
            takes: records.map(|(rows, duration)| decode(rows, duration)),
        }
    }
    pub(super) fn sample(&self, take: usize, phase: f64, weight: f32, out: &mut [Transform]) {
        let take = &self.takes[take];
        let ms = phase * take.duration * 1000.;
        let a = take
            .keys
            .partition_point(|k| f64::from(k.ms) <= ms)
            .saturating_sub(1);
        let b = (a + 1).min(take.keys.len() - 1);
        let (a, b) = (&take.keys[a], &take.keys[b]);
        let t = if b.ms == a.ms {
            0.
        } else {
            ((ms - f64::from(a.ms)) / f64::from(b.ms - a.ms)).clamp(0., 1.) as f32
        };
        for (n, joint) in self.joints.iter().enumerate() {
            if let Some(i) = *joint {
                out[i].rotation = out[i]
                    .rotation
                    .slerp(a.q[n].slerp(b.q[n], t), weight)
                    .normalize();
            }
        }
    }
}
#[derive(Default)]
pub(super) struct HitLayer {
    binding: Option<Binding>,
    entry: Vec<Quat>,
    offset: Vec3,
    length: f64,
    lower: bool,
}
impl NeutralPose {
    pub(in crate::controller) fn legacy_hit(
        &mut self,
        f: &Fighter,
        low: bool,
        entering: bool,
        prior: Option<&PoseFrame>,
        px: f32,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
    ) -> Vec3 {
        let hip = ix["Hips"];
        let yaw = Quat::from_rotation_y(MODEL_YAW);
        let mirror = f.facing as f32;
        let pose = &mut self.legacy;
        snap.compose_worlds(out, &mut self.worlds);
        let hip_base = yaw * self.worlds[hip].w_axis.truncate();
        // Evolve horizontal Hips offsets, never the donor's root travel. Keeping
        // the procedural local translation and compensating at the display root
        // is equivalent to JS resetting Hips.position and re-placing its root.
        let base_offset = hip_base + Vec3::X * px;
        if entering || pose.entry.is_empty() {
            pose.lower = low;
            pose.length = (f.stun + f.sf).max(5.);
            let prev = prior.map_or(&*out, |p| p.bones.as_slice());
            pose.entry = prev.iter().map(|b| b.rotation).collect();
            pose.offset = if let Some(p) = prior {
                snap.compose_worlds(prev, &mut self.worlds);
                yaw * self.worlds[hip].w_axis.truncate()
                    + Vec3::new(
                        mirror * (p.root.position.x - f.x as f32),
                        0.,
                        p.root.position.z - f.z as f32,
                    )
            } else {
                base_offset
            };
        }
        let binding = pose.binding.get_or_insert_with(|| {
            Binding::new(
                ix,
                &self.bind_worlds,
                snap.pose_parent_rotation(&snap.rest, hip),
            )
        });
        let u = (f.sf / pose.length).clamp(0., 1.);
        let w = (0.32 * (1. - smoothstep(u, 0.58, 1.))) as f32;
        let phase = if pose.lower {
            0.18 + 0.47 * u
        } else {
            0.30 + 0.42 * u
        };
        binding.apply(pose.lower, phase, w, out);
        let t = smoothstep(f.sf, 0., 3.) as f32;
        if t < 1. {
            for (joint, &q) in out.iter_mut().zip(&pose.entry) {
                joint.rotation = q.slerp(joint.rotation, t).normalize();
            }
        }
        let sampled_offset = Quat::from_rotation_y(0.72) * self.bind_worlds[hip].w_axis.truncate();
        let d = pose.offset.lerp(base_offset.lerp(sampled_offset, w), t) - hip_base;
        Vec3::new(d.x * mirror, 0., d.z)
    }
}
