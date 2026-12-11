//! Display fallback for Mitsue's unrouted standing Heavy. The rigid tanto
//! still follows the ordinary saya-to-palm mount and uses the same GLB.
use super::*;

// Frozen JS Match samples, in model axes before facing: wrist minus Hips,
// elbow minus upper-arm pivot, and wrist orientation. Use the late draw
// (mf15) as the first clear handoff: JS mf12 aims nearly down the camera
// ray, while the native mount hands off as soon as its draw reaches one.
// Blend to the reverse-grip finish (JS mf20) by the first active tick.
struct ArmKey {
    wrist: Vec3,
    pole: Vec3,
    rotation: Quat,
}
const LOAD: ArmKey = ArmKey {
    wrist: Vec3::new(0.031, 0.272, 0.389),
    pole: Vec3::new(0.094, -0.182, 0.127),
    rotation: Quat::from_xyzw(-0.4629, -0.0766, 0.5316, 0.7051),
};
const FINISH: ArmKey = ArmKey {
    wrist: Vec3::new(0.060, 0.286, 0.426),
    pole: Vec3::new(0.113, -0.083, 0.195),
    rotation: Quat::from_xyzw(-0.4437, -0.2182, 0.6041, 0.6250),
};

impl MatchRuntime {
    pub(in crate::runtime) fn apply_mitsue_heavy_arm(&mut self) {
        for i in 0..2 {
            let f = &self.m.f[i];
            if f.def.id != "mitsue"
                || f.disarmed
                || f.hidden
                || self.m.phase != "fight"
                || f.state != State::Attack
                || !f.grounded()
                || !self.ctrls[i]
                    .as_ref()
                    .is_some_and(|c| c.selection().note == rokugan_anim::controller::GAP_ATTACK)
                || !matches!(
                    self.held_props[i].as_ref().map(|p| &p.mount),
                    Some(Mount::Blade(_))
                )
            {
                continue;
            }
            let Some(m) = f.move_.as_ref().filter(|m| m.normal && m.name == "heavy") else {
                continue;
            };
            // Keep the seated/linear draw path untouched. Only fit the hand
            // during the transfer to/from the right-palm socket.
            let weight = hand_blend(draw(f));
            if weight == 0. {
                continue;
            }
            let handoff = (m.startup * 0.8).ceil();
            let t = smooth((f.mf - handoff) / (m.startup + 1. - handoff).max(1.)) as f32;
            if let (Some(a), Some(frame)) = (&self.assets[i], &mut self.poses[i]) {
                reach(a, frame, t, weight);
            }
        }
    }
}

fn reach(a: &FighterAsset, p: &mut PoseFrame, t: f32, weight: f32) {
    let [Some(hips), Some(upper), Some(lower), Some(hand)] =
        ["Hips", "RightArm", "RightForeArm", "RightHand"].map(|name| Socket::new(a, name))
    else {
        return;
    };
    let world = |p: &PoseFrame, s: Socket| p.skinning[s.0] * s.1;
    let pos = |p: &PoseFrame, s: Socket| world(p, s).w_axis.truncate();
    let (shoulder, elbow, wrist) = (pos(p, upper), pos(p, lower), pos(p, hand));
    let wrist_rotation = rotation(world(p, hand));
    let goal = wrist.lerp(pos(p, hips) + LOAD.wrist.lerp(FINISH.wrist, t), weight);
    let (long, short) = (shoulder.distance(elbow), elbow.distance(wrist));
    let target = goal - shoulder;
    let Some(axis) = target.try_normalize() else {
        return;
    };
    // Bounded two-link reach on the existing rig; no bone translations, no
    // changes to the rest of the body, and no rigid prop offset from the palm.
    let span = target
        .length()
        .clamp((long - short).abs() + 0.001, long + short - 0.001);
    let along = (long * long + span * span - short * short) / (2. * span);
    let pole = (elbow - shoulder).lerp(LOAD.pole.lerp(FINISH.pole, t), weight);
    let Some(bend) = (pole - axis * pole.dot(axis)).try_normalize() else {
        return;
    };
    let end = shoulder + axis * span;
    let middle = shoulder + axis * along + bend * (long * long - along * along).max(0.).sqrt();
    let swing = |from: Vec3, to: Vec3| Quat::from_rotation_arc(from.normalize(), to.normalize());
    turn(a, p, upper, swing(elbow - shoulder, middle - shoulder));
    let elbow = pos(p, lower);
    turn(a, p, lower, swing(pos(p, hand) - elbow, end - elbow));
    let aim = LOAD
        .rotation
        .normalize()
        .slerp(FINISH.rotation.normalize(), t);
    turn(
        a,
        p,
        hand,
        wrist_rotation.slerp(aim, weight) * rotation(world(p, hand)).inverse(),
    );
}

fn rotation(m: Mat4) -> Quat {
    m.to_scale_rotation_translation().1
}

// Apply a model-space rotation about a bone's pivot to its whole subtree,
// keeping the display TRS and the rendered skinning palette in agreement.
fn turn(a: &FighterAsset, p: &mut PoseFrame, socket: Socket, delta: Quat) {
    let Socket(i, bind) = socket;
    let world = p.skinning[i] * bind;
    let parent = rotation(world) * p.bones[i].rotation.inverse();
    p.bones[i].rotation = (parent.inverse() * delta * parent * p.bones[i].rotation).normalize();
    let at = world.w_axis.truncate();
    let transform = Mat4::from_rotation_translation(delta, at - delta * at);
    for (j, m) in p.skinning.iter_mut().enumerate() {
        let mut bone = Some(j);
        while let Some(k) = bone {
            if k == i {
                *m = transform * *m;
                break;
            }
            bone = a.rig.bones[k].parent;
        }
    }
}
