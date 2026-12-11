//! Equipment-only layers over the current fight-idle pose. Model space, before facing.
use super::*;

type Index = HashMap<String, usize>;

const HARUKI_REAR: Vec3 = Vec3::new(-0.027_117, -0.092_249, 0.022_275);
const HARUKI_FRONT: Vec3 = Vec3::new(0.032_326, -0.108_586, 0.016_907);
const HARUKI_REAR_SHAFT: Vec3 = Vec3::new(-0.981_359, 0.158_894, 0.108_110);
const HARUKI_FRONT_SHAFT: Vec3 = Vec3::new(-0.716_469, -0.592_288, -0.368_600);
const HARUKI_WRAP: [[[f32; 4]; 5]; 2] = [
    [
        [0.463, 0.799, 0.599, -0.113],
        [0.581, 0.990, 0.710, 0.116],
        [1.246, 1.271, 0.991, -0.010],
        [1.315, 1.017, 0.737, 0.148],
        [0.703, 1.311, 1.031, -0.037],
    ],
    [
        [0.347, 0.220, 0.020, -0.437],
        [0.548, 1.167, 0.887, 0.252],
        [0.402, 1.652, 1.372, 0.238],
        [0.200, 1.073, 0.793, 0.437],
        [0.410, 1.360, 1.081, 0.249],
    ],
];

struct Hand {
    arm: usize,
    fore: usize,
    wrist: usize,
    long: Vec3,
}

impl Hand {
    fn chain(side: &str, ix: &Index, rest: &[Transform]) -> Option<Self> {
        let bone = |name: &str| ix.get(&format!("{side}{name}")).copied();
        let i = bone("HandMiddle1")?;
        Some(Self {
            arm: bone("Arm")?,
            fore: bone("ForeArm")?,
            wrist: bone("Hand")?,
            long: rest[i].translation.try_normalize()?,
        })
    }
}

impl NeutralPose {
    // haruki-bo.js: guard key only. The right wrist remains the source of the
    // original rigid mount. Aim that fitted socket and place the other hand on
    // the actual +.27 m mark, with authored bind scale, before composing skin.
    pub(in crate::controller) fn haruki_idle_staff(
        &mut self,
        snap: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
        bind_scale: f32,
    ) -> bool {
        let Some(hands) = Hand::chain("Right", ix, &snap.rest)
            .zip(Hand::chain("Left", ix, &snap.rest))
            .map(|(r, l)| [r, l])
        else {
            return false;
        };
        snap.compose_worlds(out, &mut self.worlds);
        let roots = hands
            .each_ref()
            .map(|h| self.worlds[h.arm].w_axis.truncate());
        let axis = Vec3::new(0.60, 1.253, 1.).normalize();
        let mut rear = roots[0].lerp(roots[1], 0.5) + Vec3::new(-0.103, -0.251, 0.320);
        let fit = std::array::from_fn::<_, 2, _>(|i| {
            let h = &hands[i];
            let (grip, shaft, roll, swivel) = if i == 0 {
                (HARUKI_REAR, HARUKI_REAR_SHAFT, -2.981, -0.657)
            } else {
                (HARUKI_FRONT, HARUKI_FRONT_SHAFT, 1.811, 1.145)
            };
            let q = Quat::from_axis_angle(axis, roll)
                * frame(axis, Vec3::Y)
                * frame(shaft.normalize(), h.long).inverse();
            let u = snap.rest[h.fore].translation;
            let l = snap.rest[h.wrist].translation;
            let station = axis * (i as f32 * 0.27 * bind_scale);
            let reach = roots[i] + q * grip - station;
            (q, u, l, grip, swivel, station, reach)
        });
        // Project the shared rear mark inside both reach spheres. A deep or
        // unusual shoulder pose must not pull either wrist beyond its bones.
        for _ in 0..3 {
            for (_, u, l, _, _, _, reach) in fit {
                rear = reach + (rear - reach).clamp_length_max(u.length() + l.length() - 0.008);
            }
        }
        for (i, (h, (q, u, l, grip, swivel, station, _))) in hands.iter().zip(fit).enumerate() {
            let goal = rear + station - q * grip;
            let ray = (goal - roots[i]).normalize_or(Vec3::Z);
            let sign = if i == 0 { -1. } else { 1. };
            let pole = Quat::from_axis_angle(ray, swivel) * Vec3::new(sign * 0.6, -1., -0.20);
            let (elbow, wrist) = solve_two_bone(roots[i], goal, u.length(), l.length(), pole);
            let upper = (elbow - roots[i]).normalize();
            let lower = (wrist - elbow).normalize();
            set_rotation(
                snap,
                out,
                h.arm,
                frame(upper, lower) * frame(u.normalize(), l.normalize()).inverse(),
            );
            set_rotation(
                snap,
                out,
                h.fore,
                Quat::from_rotation_arc(q * h.long, lower)
                    * q
                    * Quat::from_rotation_arc(l.normalize(), h.long),
            );
            set_rotation(snap, out, h.wrist, q);
            wrap_staff(
                if i == 0 { "Right" } else { "Left" },
                h.long,
                ix,
                &snap.rest,
                out,
                &HARUKI_WRAP[i],
            );
        }
        true
    }
}

fn wrap_staff(
    side: &str,
    long: Vec3,
    ix: &Index,
    rest: &[Transform],
    out: &mut [Transform],
    wrap: &[[f32; 4]; 5],
) {
    let digit = |d, j| ix.get(&format!("{side}Hand{d}{j}")).copied();
    let Some((index, pinky)) = digit("Index", 1).zip(digit("Pinky", 1)) else {
        return;
    };
    let radial =
        perpendicular(rest[index].translation - rest[pinky].translation, long).normalize_or_zero();
    let mut closing = radial.cross(long);
    closing *= closing.z.signum();
    for (d, angles) in ["Thumb", "Index", "Middle", "Ring", "Pinky"]
        .into_iter()
        .zip(wrap)
    {
        let dir = if d == "Thumb" {
            (closing * 0.55 - radial * 0.85).normalize_or_zero()
        } else {
            closing
        };
        for j in 1..=3 {
            let Some((b, child)) = digit(d, j).zip(digit(d, j + 1)) else {
                continue;
            };
            if let Some(axis) = rest[child].translation.cross(dir).try_normalize() {
                let bend = Quat::from_axis_angle(axis, angles[j - 1]);
                out[b].rotation = if j == 1 && closing != Vec3::ZERO {
                    Quat::from_axis_angle(closing, angles[3]) * bend
                } else {
                    bend
                };
            }
        }
    }
}
