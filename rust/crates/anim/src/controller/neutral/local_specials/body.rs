//! The stock attack portion of fighter-pose.js:65–137,147–227 and
//! live-fighter.js:90–171. Keep the bind translations and scale, and only
//! rotate the anatomical chains / translate Hips. No equipment or world root.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Saya {
    hilt: Vec3,
    chest_y: f32,
    scale: f32,
    withdrawal: f32,
}

impl Saya {
    pub(super) fn at(
        f: &Fighter,
        bind: &[Mat4],
        ix: &HashMap<String, usize>,
        scale: f32,
    ) -> Option<Self> {
        let (offset, withdrawal) = super::super::local_heavies::saya_fit(f.def.weapon, f.def.id)?;
        Some(Self {
            hilt: bind[*ix.get("Hips")?].w_axis.truncate() + offset * scale,
            chest_y: bind[*ix.get("Spine2")?].w_axis.y,
            scale,
            withdrawal: withdrawal * scale,
        })
    }

    fn hand_at(self, position: Vec3, shift: f32) -> [f32; 3] {
        [
            (position.z + shift * self.scale * 0.73) / (self.scale * 0.86),
            (position.y - self.chest_y) / self.scale + 1.24,
            (position.x / self.scale).clamp(-0.48, 0.48),
        ]
    }

    pub(super) fn resting_hands(self, shift: f32) -> [[f32; 3]; 2] {
        [
            self.hand_at(self.hilt + Vec3::new(-0.03, 0.01, 0.02), shift),
            self.hand_at(self.hilt + Vec3::new(0.02, -0.05, -0.08), shift),
        ]
    }

    pub(super) fn draw(self, p: &mut Key, m: &Move, mf: f64) {
        // animator.js:160–181. Stances and their ripostes both stay sheathed:
        // m.type is still counter even though m.counter is now null.
        if matches!(
            m.mv_type,
            Some("buff" | "heal" | "counter" | "shout" | "teleport" | "pillar")
        ) {
            return;
        }
        let s = m.startup.max(1.);
        let back = ((m.total - mf) / (m.recovery * 0.58).max(1.)).clamp(0., 1.);
        let (u, weight) = if back < 1. {
            (back as f32, 1. - smooth((back - 0.55) / 0.45))
        } else {
            (
                ease(mf / (s * 0.55), 1.6),
                1. - smooth((mf / s - 0.6) / 0.3),
            )
        };
        let axis = Quat::from_rotation_x(-2.10) * -Vec3::Y;
        let target = self.hand_at(self.hilt + axis * (self.withdrawal * 1.08 * u), p.hip[0]);
        p.hands[0] = Vec3::from_array(p.hands[0])
            .lerp(Vec3::from_array(target), weight)
            .to_array();
    }
}

impl NeutralPose {
    pub(super) fn retarget_special(
        &self,
        f: &Fighter,
        p: Key,
        scale: f32,
        bow: bool,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
    ) {
        let at = |i: usize| self.bind_worlds[i].w_axis.truncate();
        let hips = ix["Hips"];
        let bind_hip = at(hips);
        let delta = scale * Vec3::new(0., p.hip[1].clamp(-0.62, 0.30) * 0.79, p.hip[0] * 0.73);
        let hip = bind_hip + delta;
        let pelvis = rotation(p.hip[2], 0., 0.);
        let chest = pelvis * rotation(0.76 * p.torso[0], -0.77 * p.torso[1], -p.torso[2]);
        let turn = chest.angle_between(Quat::IDENTITY);
        let level = if turn > 1e-4 {
            (16f32.to_radians() / turn).min(0.7)
        } else {
            0.
        };
        let head = chest.slerp(yaw(-10.), level)
            * rotation(0.43 * p.head[0].clamp(-35., 35.), -0.61 * p.head[1], 0.);
        let torso = |i| hip + chest * (at(i) - bind_hip);
        out.copy_from_slice(&snap.rest);
        out[hips].translation += snap.pose_parent_rotation(out, hips).inverse() * delta;
        set_rotation(snap, out, hips, pelvis);
        for (name, q) in [
            ("Spine", pelvis.slerp(chest, 0.55)),
            ("Spine2", chest),
            ("Neck", head),
            ("Head", head),
        ] {
            if let Some(&i) = ix.get(name) {
                set_rotation(snap, out, i, q);
            }
        }

        for (side, sign, foot) in [("Left", 1., p.feet[0]), ("Right", -1., p.feet[1])] {
            let [r, k, a] =
                ["UpLeg", "Leg", "Foot"].map(|suffix| ix.get(&format!("{side}{suffix}")).copied());
            let (Some(r), Some(k), Some(a)) = (r, k, a) else {
                continue;
            };
            let lift = foot[1].clamp(0.05, 0.95);
            let root = hip + pelvis * (at(r) - bind_hip);
            let target = at(a)
                + scale * Vec3::new(sign * 0.027 + foot[2], (lift - 0.05) * 0.86, foot[0] * 0.72);
            let (thigh, shin) = (at(k) - at(r), at(a) - at(k));
            let (knee, ankle) = solve_two_bone(
                root,
                target,
                thigh.length(),
                shin.length(),
                Vec3::new(sign * 0.04, 0.05, 1.),
            );
            let q = aim(thigh, knee - root, pelvis);
            set_rotation(snap, out, r, q);
            set_rotation(snap, out, k, aim(shin, ankle - knee, q));
            set_rotation(
                snap,
                out,
                a,
                rotation(if lift > 0.12 { -18. } else { 0. }, -sign * 8., 0.),
            );
        }

        let (Some(&chest_i), Some(&neck_i)) = (ix.get("Spine2"), ix.get("Neck")) else {
            return;
        };
        let neck = torso(neck_i);
        let fists = f.def.weapon == "fists";
        for (main, mut hand) in p.hands.into_iter().enumerate() {
            if bow {
                hand[2] = -hand[2];
            }
            let right = (main == 0) != bow;
            let (side, sign) = if right { ("Right", -1.) } else { ("Left", 1.) };
            let [collar, upper, fore, hand_bone, palm] =
                ["Shoulder", "Arm", "ForeArm", "Hand", "HandMiddle2"]
                    .map(|suffix| ix.get(&format!("{side}{suffix}")).copied());
            let (Some(upper), Some(fore), Some(hand_bone), Some(palm)) =
                (upper, fore, hand_bone, palm)
            else {
                continue;
            };
            let mut lateral = hand[2].clamp(-0.48, 0.48);
            if bow && main == 1 {
                lateral = lateral.min(-0.14);
            }
            let mut goal = Vec3::new(
                lateral * scale,
                torso(chest_i).y + (hand[1] - 1.24) * scale,
                hand[0] * scale * 0.86,
            );
            let mut shoulder = torso(upper);
            let width = at(upper).distance(at(neck_i));
            let lift = smooth(f64::from(((goal.y - shoulder.y) / scale + 0.09) / 0.43));
            let advance = smooth(f64::from(((goal.z - shoulder.z) / scale - 0.15) / 0.40));
            shoulder += chest * Vec3::new(0., width * 0.18 * lift, width * 0.105 * advance);
            if let Some(collar) = collar {
                let pivot = torso(collar);
                let rest = at(upper) - at(collar);
                let q = aim(rest, shoulder - pivot, chest);
                let q = chest.slerp(
                    q,
                    (20f32.to_radians() / chest.angle_between(q).max(1e-4)).min(1.),
                );
                set_rotation(snap, out, collar, q);
                shoulder = pivot + q * rest;
            }
            let (top, low, grip) = (
                at(fore) - at(upper),
                at(hand_bone) - at(fore),
                at(palm) - at(hand_bone),
            );
            let grip_len = grip.length() * 0.84;
            let mut reach = goal - shoulder;
            if f.def.id == "tamotsu" {
                // live-fighter.js:102: protect the close string-hand elbow.
                let (l1, l2) = (top.length(), low.length());
                let min =
                    (l1 * l1 + l2 * l2 - 2. * l1 * l2 * 48f32.to_radians().cos()).sqrt() + grip_len;
                if reach.length_squared() < min * min {
                    let forward = chest * Vec3::Z;
                    let axial = reach.dot(forward);
                    let projected = (min * min - reach.length_squared() + axial * axial)
                        .max(0.)
                        .sqrt();
                    reach += forward * (projected - axial);
                    goal = shoulder + reach;
                }
            }
            let (elbow, wrist) = solve_two_bone(
                shoulder,
                goal - reach.normalize_or_zero() * grip_len,
                top.length(),
                low.length(),
                chest * Vec3::new(sign * 0.58, -0.43, -0.37),
            );
            let elbow = clear_elbow(shoulder, elbow, wrist, hip, neck, 0.125 * scale);
            let arm = aim(top, elbow - shoulder, chest);
            let forearm = aim(low, wrist - elbow, arm);
            let mut wrist_q = if wrist.distance_squared(goal) < 0.00003 {
                forearm
            } else {
                aim(grip, goal - wrist, forearm)
            };
            if fists {
                wrist_q = forearm.slerp(
                    wrist_q,
                    (38f32.to_radians() / forearm.angle_between(wrist_q).max(1e-4)).min(1.),
                );
            }
            set_rotation(snap, out, upper, arm);
            set_rotation(snap, out, fore, forearm);
            set_rotation(snap, out, hand_bone, wrist_q);
        }
        if fists {
            curl_hands(ix, &snap.rest, out, [1., 1.]);
        }
    }
}

fn clear_elbow(
    shoulder: Vec3,
    elbow: Vec3,
    wrist: Vec3,
    hip: Vec3,
    neck: Vec3,
    radius: f32,
) -> Vec3 {
    let segment = neck - hip;
    let distance = |p: Vec3| {
        let t = ((p - hip).dot(segment) / segment.length_squared().max(1e-6)).clamp(0., 1.);
        p.distance(hip + t * segment)
    };
    let mut best = elbow;
    let mut clearance = distance(elbow);
    if clearance >= radius {
        return elbow;
    }
    let Some(axis) = (wrist - shoulder).try_normalize() else {
        return elbow;
    };
    for tenth in 1..=10 {
        for sign in [1., -1.] {
            let swivel = Quat::from_axis_angle(axis, (10. * tenth as f32 * sign).to_radians());
            let e = shoulder + swivel * (elbow - shoulder);
            let dist = distance(e);
            if dist > clearance {
                best = e;
                clearance = dist;
            }
        }
        if clearance >= radius {
            break;
        }
    }
    best
}
