//! Fight-phase standing neutral: JS stance vectors and model-space retarget,
//! followed by a rotation-only donor (humanoid-playback.js::playNeutral).
use crate::controller::smoothstep;
use crate::library::MotionClip;
use crate::pose::{MODEL_YAW, PoseFrame, RigSnapshot, blend_quat};
use crate::track::TrackKind;
use glam::{EulerRot, Mat4, Quat, Vec3};
use rokugan_scene::rig::Transform;
use rokugan_sim::{data, fighter::Fighter};
use std::collections::HashMap;

pub(super) fn donor_folder(f: &Fighter) -> Option<&'static str> {
    if f.disarmed {
        return Some("fighting-idle");
    }
    if f.def.id == "tamotsu" {
        return Some("pro-sword-and-shield--sword-and-shield-idle");
    }
    // Sachiko's separate clubLayer also binds this idle as upper-body only.
    match f.def.weapon {
        "fists" => Some("fighting-idle"),
        "katana" => Some("great-sword--great-sword-idle"),
        "nodachi" | "tetsubo" => Some("2hand-idle"),
        "tanto" => Some("knife-idle"),
        "kodachi" => Some("pro-sword-and-shield--sword-and-shield-idle-4"),
        _ => None,
    }
}

pub(super) fn base_key(f: &Fighter) -> &'static str {
    if !f.disarmed && f.def.weapon == "yari" {
        "neutral-base:yari-one-hand"
    } else {
        "neutral-base"
    }
}

mod club;
pub(super) use club::standing_heavy;
mod idle_equipment;
mod fight_motion;
pub(super) use fight_motion::Motion;
mod hit;
mod hit_fit;
mod legacy_hit;
mod recovery;

pub(super) struct NeutralPose {
    step: fight_motion::Stepper,
    yari: fight_motion::YariRock,
    hop: Option<legacy_hit::Binding<1>>,
    recovery: recovery::Layer,
    fitted_hit: Option<MotionClip>,
    hit: hit::HitHistory,
    legacy: legacy_hit::HitLayer,
    bind_worlds: Vec<Mat4>,
    worlds: Vec<Mat4>,
    ticks: u32,
    take: Option<&'static str>,
    age: u32,
    entry: Vec<Transform>,
    has_entry: bool,
    club_entry: Option<Vec<Transform>>,
    club_return: Option<Vec<Transform>>,
}

impl NeutralPose {
    pub fn new(snap: &RigSnapshot) -> Self {
        let mut bind_worlds = vec![Mat4::IDENTITY; snap.bone_count];
        snap.compose_worlds(&snap.rest, &mut bind_worlds);
        Self {
            step: Default::default(),
            yari: Default::default(),
            hop: None,
            recovery: recovery::Layer::default(),
            fitted_hit: None,
            hit: hit::HitHistory::default(),
            legacy: legacy_hit::HitLayer::default(),
            worlds: bind_worlds.clone(),
            bind_worlds,
            ticks: 0,
            take: None,
            age: 0,
            entry: snap.rest.clone(),
            has_entry: false,
            club_entry: None,
            club_return: None,
        }
    }

    pub fn tick(&mut self) {
        self.ticks = self.ticks.saturating_add(1);
    }

    pub fn leave(&mut self) {
        self.take = None;
    }

    pub fn base(
        &self,
        f: &Fighter,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
    ) {
        self.retarget(f, snap, ix, out, &Stance::at(f, self.ticks), true);
    }

    fn retarget(
        &self,
        f: &Fighter,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
        p: &Stance,
        idle: bool,
    ) {
        let at = |i: usize| self.bind_worlds[i].w_axis.truncate();
        out.copy_from_slice(&snap.rest);
        let hips = ix["Hips"];
        let hip_shift = p.scale * Vec3::new(0., p.drop * 0.79, p.shift * 0.73);
        out[hips].translation += snap.pose_parent_rotation(out, hips).inverse() * hip_shift;
        set_rotation(snap, out, hips, Quat::IDENTITY); // calm idle's pelvis pitch is zero

        // Paired sole goals are in model space, not the arena lane. Solve the
        // knee/ankle without changing bind lengths; place foot yaw independently.
        for (side, sign, stride) in [("Left", 1., p.feet[0]), ("Right", -1., p.feet[1])] {
            let (Some(&r), Some(&k), Some(&a)) = (
                ix.get(&format!("{side}UpLeg")),
                ix.get(&format!("{side}Leg")),
                ix.get(&format!("{side}Foot")),
            ) else {
                continue;
            };
            let root = at(r) + hip_shift;
            let lift = p.lift[usize::from(sign < 0.)];
            let goal = at(a)
                + p.offsets[usize::from(sign < 0.)]
                + p.scale * Vec3::new(sign * 0.027, (lift - 0.05).max(0.) * 0.86, stride * 0.72);
            let (knee, ankle) = solve_two_bone(
                root,
                goal,
                at(r).distance(at(k)),
                at(k).distance(at(a)),
                Vec3::new(sign * 0.04, 0.05, 1.),
            );
            let thigh = aim(at(k) - at(r), knee - root, Quat::IDENTITY);
            let shin = aim(at(a) - at(k), ankle - knee, thigh);
            set_rotation(snap, out, r, thigh);
            set_rotation(snap, out, k, shin);
            set_rotation(
                snap,
                out,
                a,
                if lift > 0.12 {
                    rotation(-18., -sign * 8., 0.)
                } else {
                    yaw(-sign * 8.)
                },
            );
        }

        let chest = rotation(0.76 * p.lean, -0.77 * p.twist, -p.tilt);
        let turn = chest.angle_between(Quat::IDENTITY);
        let head = chest.slerp(
            yaw(-10.),
            (16f32.to_radians() / turn.max(1e-4)).min(0.7) * p.gaze,
        ) * rotation(0.43 * p.head, -p.head_yaw * 0.61, 0.);
        for (n, q) in [
            ("Spine", Quat::IDENTITY.slerp(chest, 0.55)),
            ("Spine2", chest),
            ("Neck", head),
            ("Head", head),
        ] {
            if let Some(&i) = ix.get(n) {
                set_rotation(snap, out, i, q);
            }
        }
        let Some(&chest_bone) = ix.get("Spine2") else {
            return;
        };
        let torso = |i| at(hips) + hip_shift + chest * (at(i) - at(hips));
        for (arm, sign, goal) in [
            (
                [
                    "LeftShoulder",
                    "LeftArm",
                    "LeftForeArm",
                    "LeftHand",
                    "LeftHandMiddle2",
                ],
                1.,
                p.left,
            ),
            (
                [
                    "RightShoulder",
                    "RightArm",
                    "RightForeArm",
                    "RightHand",
                    "RightHandMiddle2",
                ],
                -1.,
                p.right,
            ),
        ] {
            let [collar, upper, fore, hand, grip] = arm.map(|name| ix.get(name).copied());
            let (Some(upper), Some(fore), Some(hand), Some(grip)) = (upper, fore, hand, grip)
            else {
                continue;
            };
            let u = at(fore) - at(upper);
            let l = at(hand) - at(fore);
            if idle && base_key(f) == "neutral-base:yari-one-hand" {
                // natsuko-yari.js: relaxed primary beside the right hip and
                // independent free arm. Neither wrist is aimed at the other.
                let pitch = 0.82 - 0.865 * self.yari.rock;
                let lift = pitch.sin().max(0.0);
                let (upper_ray, fore_ray) = if sign < 0. {
                    (
                        Vec3::new(-0.32, -0.94, -0.22),
                        Vec3::new(-0.21, -0.96 + 0.18 * lift, 0.14 + 0.44 * lift),
                    )
                } else {
                    (Vec3::new(0.27, -0.98, -0.06), Vec3::new(0.20, -0.96, 0.26))
                };
                let upper_q = aim(u, upper_ray, Quat::IDENTITY);
                let fore_q = aim(l, fore_ray, upper_q);
                set_rotation(snap, out, upper, upper_q);
                set_rotation(snap, out, fore, fore_q);
                if sign < 0. {
                    let shaft =
                        Vec3::new(0.50, 0., 0.89).normalize() * pitch.cos() + Vec3::Y * pitch.sin();
                    let barrel = Vec3::new(0.8234, -0.5281, 0.2075).normalize();
                    let grip_frame = frame(barrel, at(grip) - at(hand));
                    set_rotation(
                        snap,
                        out,
                        hand,
                        frame(-shaft, fore_ray) * grip_frame.inverse(),
                    );
                } else {
                    out[hand].rotation = Quat::IDENTITY;
                }
                continue;
            }
            let target = Vec3::new(
                goal[2] * p.scale,
                torso(chest_bone).y + (goal[1] - 1.24) * p.scale,
                goal[0] * p.scale * 0.86,
            );
            let shoulder = if let Some(collar) = collar {
                let pivot = torso(collar);
                let shoulder = torso(upper);
                let width = at(upper).distance(at(collar));
                let raised = shoulder
                    + chest
                        * Vec3::new(
                            0.,
                            width
                                * 0.18
                                * smoothstep(
                                    f64::from((target.y - shoulder.y) / p.scale + 0.09),
                                    0.,
                                    0.43,
                                ) as f32,
                            width
                                * 0.105
                                * smoothstep(
                                    f64::from((target.z - shoulder.z) / p.scale - 0.15),
                                    0.,
                                    0.40,
                                ) as f32,
                        );
                let q = aim(at(upper) - at(collar), raised - pivot, chest);
                let q = chest.slerp(
                    q,
                    (20f32.to_radians() / chest.angle_between(q).max(1e-4)).min(1.),
                );
                set_rotation(snap, out, collar, q);
                pivot + q * (at(upper) - at(collar))
            } else {
                torso(upper)
            };
            let palm = at(grip) - at(hand);
            let wrist_goal =
                target - (target - shoulder).normalize_or_zero() * palm.length() * 0.84;
            let (elbow, wrist) = solve_two_bone(
                shoulder,
                wrist_goal,
                u.length(),
                l.length(),
                chest * Vec3::new(sign * 0.58, -0.43, -0.37),
            );
            let q = aim(u, elbow - shoulder, chest);
            let e = aim(l, wrist - elbow, q);
            let h = aim(palm, target - wrist, e);
            set_rotation(snap, out, upper, q);
            set_rotation(snap, out, fore, e);
            set_rotation(snap, out, hand, h);
        }
        if idle && base_key(f) == "neutral-base:yari-one-hand" {
            curl_yari(ix, &snap.rest, out);
        }
    }

    pub fn overlay(
        &mut self,
        f: &Fighter,
        donor: Option<(&'static str, &MotionClip)>,
        previous: Option<&PoseFrame>,
        new_tick: bool,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
    ) -> f32 {
        let Some((folder, clip)) = donor else {
            self.leave();
            return 0.;
        };
        let entering = self.take != Some(folder);
        if entering {
            self.take = Some(folder);
            self.age = 0;
            self.has_entry = previous.is_some();
            self.entry.copy_from_slice(previous.map_or(&*out, |p| p.bones.as_slice()));
        }
        if new_tick || entering {
            self.age = self.age.saturating_add(1);
        }
        let duration = f64::from(clip.duration).max(1e-6);
        let time = (f64::from(self.age) / 60.) % duration;
        let sac = !f.disarmed && f.def.id == "sachiko";
        let seam = if sac {
            0.
        } else {
            smoothstep(time, duration - 0.18f64.min(duration / 4.), duration)
        };
        let entry = if sac {
            (f64::from(self.age) * 0.20).min(1.)
        } else {
            smoothstep(f64::from(self.age), 0., 10.)
        };
        if sac && folder == "2hand-idle" {
            // JS bindStandingUpper(stance=true, upright=true): carry the
            // donor's facing on the lumbar boundary, not on Hips or the legs.
            // Sampling plain upper keys dropped that turn: both palms followed
            // the take, but the club pointed nearly down the camera ray.
            sample_upper(clip, time, 0., 1., None, UpperMask::All, ix, out);
            if let (Some(&hips), Some(&spine), Some(track)) = (
                ix.get("Hips"), ix.get("Spine"),
                clip.tracks.iter().find(|t| t.name == "Hips.quaternion"),
            ) {
                let mut q = [0.; 4];
                track.evaluate(time, &mut q);
                out[spine].rotation = (out[hips].rotation.inverse()
                    * Quat::from_array(q).normalize() * out[spine].rotation).normalize();
            }
            self.cap_club_lean(snap, ix, out, 0., 4.);
            for (i,b) in out.iter_mut().enumerate().filter(|(i,_)| snap.upper_mask[*i]) {
                b.rotation = blend_quat(self.entry[i].rotation, b.rotation, entry);
            }
            return time as f32;
        }
        let keep_thumb =
            f.def.id == "chihaya" && folder == "pro-sword-and-shield--sword-and-shield-idle-4";
        sample_upper(
            clip,
            time,
            seam,
            entry,
            self.has_entry.then_some(self.entry.as_slice()),
            if keep_thumb {
                UpperMask::KeepThumb
            } else {
                UpperMask::All
            },
            ix,
            out,
        );
        time as f32
    }

    /// stowed-arm.js: release the draw arm from the ribs on the carried side.
    pub fn correct_stowed_arm(
        &mut self,
        f: &Fighter,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
    ) {
        let Some(width) = stowed_width(f) else { return };
        let Some(&center) = ix.get("Spine1") else {
            return;
        };
        let height = data::standing_height(f.def.id) as f32;
        for (bone, child, w) in [
            ("RightArm", "RightForeArm", width),
            ("RightForeArm", "RightHand", width + 0.009),
        ] {
            let (Some(&bone), Some(&child)) = (ix.get(bone), ix.get(child)) else {
                continue;
            };
            snap.compose_worlds(out, &mut self.worlds);
            let position = |i: usize| self.worlds[i].w_axis.truncate();
            let (center, pivot, tip) = (position(center), position(bone), position(child));
            let depth = (tip.z - center.z).abs() / height;
            let target =
                center.x - height * w * (1. - smoothstep(f64::from(depth), 0.095, 0.19) as f32);
            let (dx, drop) = (tip.x - pivot.x, pivot.y - tip.y);
            let radius = dx.hypot(drop);
            if tip.x > target && depth < 0.19 && drop > 0. && radius > 1e-5 {
                let turn = dx.atan2(drop) - ((target - pivot.x) / radius).clamp(-1., 1.).asin();
                let axis = snap.pose_parent_rotation(out, bone).inverse() * -Vec3::Z;
                out[bone].rotation =
                    (Quat::from_axis_angle(axis, turn.min(1.45)) * out[bone].rotation).normalize();
            }
        }
    }
    /// JS standing-back.js applies a socket-aware sagittal and axial fit
    /// after sampling. An extreme local spine key can look upright only
    /// with the donor pelvis underneath; this fit reads the composed pose,
    /// then re-aims the upper chain without moving the base pelvis or legs.
    pub fn correct_standing_back(
        &mut self,
        f: &Fighter,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
    ) {
        if !matches!(f.def.id, "chihaya" | "sachiko") || f.hp <= 0. {
            return;
        }
        let [hip, sp, mid, chest, neck] =
            ["Hips", "Spine", "Spine1", "Spine2", "Neck"].map(|n| ix.get(n).copied());
        let (Some(hip), Some(sp), Some(mid), Some(chest), Some(neck)) = (hip, sp, mid, chest, neck)
        else {
            return;
        };
        let arms = [
            ["LeftShoulder", "LeftArm", "LeftForeArm", "LeftHand"],
            ["RightShoulder", "RightArm", "RightForeArm", "RightHand"],
        ]
        .map(|chain| chain.map(|n| ix.get(n).copied()));
        let [
            [Some(lc), Some(la), Some(le), Some(lw)],
            [Some(rc), Some(ra), Some(re), Some(rw)],
        ] = arms
        else {
            return;
        };
        let arms = [[lc, la, le, lw], [rc, ra, re, rw]];
        snap.compose_worlds(out, &mut self.worlds);
        let pos = |i: usize| self.worlds[i].w_axis.truncate();
        let rot = |i: usize| self.worlds[i].to_scale_rotation_translation().1;
        let origin = pos(hip);
        let avg = (pos(lc) + pos(rc)) * 0.5 - origin;
        // Model-space lane basis. Signed arena facing and draw-root mirror
        // cancel in the JS inverse transform; no change to draw-root yaw.
        let forward = Quat::from_rotation_y(-MODEL_YAW) * Vec3::X;
        let side = forward.cross(Vec3::Y);
        let pitch = |v: Vec3| v.dot(forward).atan2(v.y);
        let bank = avg.dot(side).atan2(avg.y);
        let pelvis = rot(hip);
        let axial_limit = 10f32.to_radians();
        let limited_twist =
            axial_limit * (axial_twist(pelvis.inverse() * rot(chest)) / axial_limit).tanh();
        let frame = |angle: f32| -> Quat {
            let q = Quat::from_axis_angle(side, -angle) * Quat::from_axis_angle(forward, bank);
            q * Quat::from_rotation_y(wrap_angle(
                limited_twist - axial_twist(pelvis.inverse() * q),
            ))
        };
        let target = (2.5 + 2.35 * ((pitch(avg).to_degrees() - 2.5) / 4.).tanh()).to_radians();
        let flex = 0.6f32.to_radians()
            * (0.5
                + 0.5 * ((pitch(pos(chest) - pos(mid)) - pitch(pos(mid) - pos(sp))) / 0.8).tanh());
        let bind = |i: usize| self.bind_worlds[i].w_axis.truncate();
        let ref_ray = (bind(lc) + bind(rc)) * 0.5 - bind(hip);
        let mut a = target;
        for _ in 0..5 {
            a += wrap_angle(target - pitch(frame(a) * ref_ray));
        }
        let sampled_neck = rot(neck);
        let sampled_arms = arms.map(|chain| (chain.map(pos), chain.map(rot)));
        let basis = frame(a);
        out[sp].translation =
            snap.pose_parent_rotation(out, sp).inverse() * (basis * (bind(sp) - bind(hip)));
        for (i, q) in [
            (sp, basis),
            (mid, frame(a + flex * 0.5)),
            (chest, frame(a + flex)),
            (neck, sampled_neck),
        ] {
            set_rotation(snap, out, i, q);
        }
        snap.compose_worlds(out, &mut self.worlds);
        for ([collar, upper, elbow, wrist], (p, q)) in arms.into_iter().zip(sampled_arms) {
            // Refit the shoulder/elbow toward the sampled wrist after the
            // back correction, preserving local lengths and the hand frame.
            let c = self.worlds[collar].w_axis.truncate();
            let (l0, l1, l2) = (
                p[0].distance(p[1]),
                p[1].distance(p[2]),
                p[2].distance(p[3]),
            );
            let d = p[3] - c;
            let Some(axis) = d.try_normalize() else {
                continue;
            };
            if l0 < 1e-5 {
                continue;
            }
            let cap = (l1 + l2 - 0.00005).max(0.);
            let min = ((d.length_squared() + l0 * l0 - cap * cap) / (2. * d.length() * l0))
                .clamp(-1., 1.);
            let mut preferred = (p[1] - c).try_normalize().unwrap_or(axis);
            if preferred.dot(axis) < min {
                let bend = perpendicular(preferred, axis)
                    .try_normalize()
                    .unwrap_or_else(|| axis.any_orthonormal_vector());
                preferred = axis * min + bend * (1. - min * min).sqrt();
            }
            let collar_q = aim(out[upper].translation, preferred, q[0]);
            set_rotation(snap, out, collar, collar_q);
            let shoulder = c + collar_q * out[upper].translation;
            let Some(ray) = (p[3] - shoulder).try_normalize() else {
                continue;
            };
            let old = (p[3] - p[1]).try_normalize().unwrap_or(ray);
            let bend = Quat::from_rotation_arc(old, ray) * perpendicular(p[2] - p[1], old);
            let (e, w) = solve_two_bone(shoulder, p[3], l1, l2, bend);
            let upper_q = aim(out[elbow].translation, e - shoulder, q[1]);
            let elbow_q = aim(out[wrist].translation, w - e, q[2]);
            for (i, r) in [(upper, upper_q), (elbow, elbow_q), (wrist, q[3])] {
                set_rotation(snap, out, i, r);
            }
        }
    }
}

fn wrap_angle(a: f32) -> f32 {
    a.sin().atan2(a.cos())
}
fn axial_twist(q: Quat) -> f32 {
    wrap_angle(2. * q.y.atan2(q.w))
}

pub(super) fn guard(
    clip: &MotionClip,
    time: f32,
    weight: f64,
    ix: &HashMap<String, usize>,
    out: &mut [Transform],
) {
    sample_upper(
        clip,
        f64::from(time),
        0.,
        weight,
        None,
        UpperMask::All,
        ix,
        out,
    );
}

enum UpperMask {
    All,
    KeepThumb,
    ClubArms,
}

/// A full-body sword donor relies on its discarded pelvis. Carry its arm
/// rotations on the fighter's upright club torso; leaving the wrists at the
/// world goals of the folded donor would pull the hands down to the knees.
pub(super) fn club_arms(
    clip: &MotionClip,
    time: f32,
    weight: f64,
    ix: &HashMap<String, usize>,
    out: &mut [Transform],
) {
    sample_upper(
        clip,
        f64::from(time),
        0.,
        weight,
        None,
        UpperMask::ClubArms,
        ix,
        out,
    );
}

fn sample_upper(
    clip: &MotionClip,
    time: f64,
    seam: f64,
    weight: f64,
    entry: Option<&[Transform]>,
    mask: UpperMask,
    ix: &HashMap<String, usize>,
    out: &mut [Transform],
) {
    let mut sample = [0.; 4];
    for track in &clip.tracks {
        let Some(name) = track.name.strip_suffix(".quaternion") else {
            continue;
        };
        let upper = crate::native::is_upper_body(name);
        if !upper
            || !matches!(track.kind, TrackKind::Quaternion)
            || (matches!(mask, UpperMask::ClubArms)
                && !(name.starts_with("Left") || name.starts_with("Right")))
            || (matches!(mask, UpperMask::KeepThumb)
                && matches!(name, "LeftHandThumb1" | "LeftHandThumb2" | "LeftHandThumb3"))
        {
            continue;
        }
        let Some(&i) = ix.get(name) else { continue };
        track.evaluate(time, &mut sample);
        let mut q = Quat::from_array(sample).normalize();
        if seam > 0. {
            track.evaluate(0., &mut sample);
            q = blend_quat(q, Quat::from_array(sample).normalize(), seam);
        }
        out[i].rotation = blend_quat(entry.map_or(out[i].rotation, |e| e[i].rotation), q, weight);
    }
}

fn stowed_width(f: &Fighter) -> Option<f32> {
    if f.disarmed {
        return None;
    }
    match f.def.id {
        "rensei" | "sayo" | "mitsue" | "shizue" => Some(0.145),
        "shogen" => Some(0.214),
        "yasurugi" => Some(0.17),
        "chihaya" => Some(0.154),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Stance {
    offsets: [Vec3; 2], // model-space offsets from arena-space foot plants
    lift: [f32; 2],
    head_yaw: f32,
    gaze: f32,
    px: f32,
    scale: f32,
    drop: f32,
    lean: f32,
    twist: f32,
    tilt: f32,
    shift: f32,
    head: f32,
    feet: [f32; 2],
    right: [f32; 3],
    left: [f32; 3],
}

impl Stance {
    fn at(f: &Fighter, ticks: u32) -> Self {
        // calm keys (showdown-rig.json), STANCE + FLAVOUR (stances.js), and
        // Animator::breathe. Goals are [forward, height, anatomical X].
        let armed = !f.disarmed;
        let weapon = if !armed {
            "fists"
        } else if f.def.id == "tamotsu" {
            "kodachi"
        } else {
            f.def.weapon
        };
        let (mut drop, mut lean, mut twist, feet, mut right, mut left) =
            if stowed_width(f).is_some() {
                (
                    -0.13,
                    12.,
                    -12.,
                    [-0.34, 0.30],
                    [-0.04, 0.99, 0.15],
                    [0.03, 0.96, 0.19],
                )
            } else {
                match weapon {
                    "yari" => (
                        -0.10,
                        8.,
                        -15.,
                        [-0.32, 0.30],
                        [0.22, 1.03, -0.05],
                        [0.10, 1.08, 0.22],
                    ),
                    "bo" => (
                        -0.08,
                        7.,
                        -15.,
                        [-0.28, 0.26],
                        [0.25, 1.05, -0.05],
                        [0.10, 1.08, 0.22],
                    ),
                    "tetsubo" => (
                        -0.12,
                        9.,
                        -18.,
                        [-0.30, 0.30],
                        [0.14, 1.36, -0.22],
                        [0.10, 1.08, 0.22],
                    ),
                    "nodachi" => (
                        -0.08,
                        4.,
                        -20.,
                        [-0.28, 0.26],
                        [0.16, 1.36, -0.10],
                        [0.10, 1.08, 0.22],
                    ),
                    "kodachi" => (
                        -0.12,
                        14.,
                        -10.,
                        [-0.30, 0.28],
                        [0.36, 1.08, -0.06],
                        [0.26, 1.22, 0.18],
                    ),
                    "tanto" => (
                        -0.16,
                        18.,
                        -10.,
                        [-0.32, 0.26],
                        [0.30, 1.08, -0.08],
                        [0.28, 1.20, 0.20],
                    ),
                    _ => (
                        -0.10,
                        8.,
                        -20.,
                        [-0.22, 0.25],
                        [0.24, 1.49, -0.18],
                        [0.31, 1.53, 0.16],
                    ),
                }
            };
        if armed || f.def.weapon == "fists" {
            match f.def.id {
                "natsuko" => lean = 10.,
                "mitsue" => {
                    drop = -0.20;
                    lean = 22.;
                }
                "chihaya" => {
                    drop = -0.14;
                    lean = 12.;
                    twist = -6.;
                }
                "sayo" => {
                    drop = -0.16;
                    lean = 15.;
                }
                "shogen" => {
                    drop = -0.08;
                    lean = 8.;
                }
                "sachiko" => drop += 0.045,
                "gendo" => {
                    right = [0.26, 1.04, -0.10];
                    left = [0.38, 1.16, 0.20];
                }
                "yosai" => {
                    drop = -0.14;
                    lean = 4.;
                    twist = -26.;
                    right = [0.12, 1.08, -0.12];
                    left = [0.36, 1.30, 0.12];
                }
                "akuro" => {
                    drop = -0.08;
                    lean = 14.;
                    twist = -24.;
                    right = [0.36, 1.30, -0.10];
                    left = [0.48, 1.42, 0.10];
                }
                _ => {}
            }
        }
        let b = match f.def.id {
            "yosai" => 0.7,
            "yasurugi" => 0.6,
            "sachiko" => 1.4,
            "akuro" => 1.35,
            "shogen" => 1.2,
            "katsuo" => 0.8,
            _ => 1.,
        };
        let side = f.side as f32 * 1.7;
        let ph = ticks as f32 * std::f32::consts::TAU / 150. + side;
        let sway = (ticks as f32 * std::f32::consts::TAU / 330. + side).sin();
        let breath = 0.5 - 0.5 * ph.cos();
        right[1] += 0.012 * (ph - 0.4).sin() * b;
        left[1] += 0.01 * (ph - 0.55).sin() * b;
        Self {
            offsets: [Vec3::ZERO; 2],
            lift: [0.05; 2],
            head_yaw: 12.,
            gaze: 1.,
            px: 0.,
            scale: data::standing_height(f.def.id) as f32 / 1.78,
            drop: drop - 0.018 * breath * b,
            lean: lean + (1.6 * breath - 0.8) * b,
            twist: twist + 2.2 * sway * b,
            tilt: 1.2 * sway * b,
            shift: 0.018 * sway * b,
            head: if matches!(weapon, "yari" | "bo" | "tetsubo") {
                0.
            } else {
                2.4 * breath
            } - 1.8 * (ph - 0.7).sin() * b,
            feet,
            right,
            left,
        }
    }
}

fn set_rotation(snap: &RigSnapshot, out: &mut [Transform], i: usize, q: Quat) {
    out[i].rotation = (snap.pose_parent_rotation(out, i).inverse() * q).normalize();
}
fn yaw(y: f32) -> Quat {
    Quat::from_rotation_y(y.to_radians())
}
fn rotation(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(
        EulerRot::YXZ,
        y.to_radians(),
        x.to_radians(),
        z.to_radians(),
    )
}
fn perpendicular(v: Vec3, axis: Vec3) -> Vec3 {
    v - axis * v.dot(axis)
}
fn frame(x: Vec3, y: Vec3) -> Quat {
    let y = perpendicular(y, x).normalize_or_zero();
    if y == Vec3::ZERO {
        return Quat::IDENTITY;
    }
    Quat::from_mat3(&glam::Mat3::from_cols(x, y, x.cross(y))).normalize()
}
fn aim(rest: Vec3, target: Vec3, roll: Quat) -> Quat {
    let from = (roll * rest).normalize_or_zero();
    let to = target.normalize_or_zero();
    if from == Vec3::ZERO || to == Vec3::ZERO {
        roll
    } else {
        (Quat::from_rotation_arc(from, to) * roll).normalize()
    }
}
fn solve_two_bone(root: Vec3, goal: Vec3, first: f32, second: f32, pole: Vec3) -> (Vec3, Vec3) {
    if first.min(second) < 0.001 {
        return (root, goal);
    }
    let d = goal - root;
    let span = d
        .length()
        .clamp((first - second).abs() + 0.001, first + second - 0.001);
    let axis = d.try_normalize().unwrap_or(-Vec3::Y);
    let bend = perpendicular(pole, axis)
        .try_normalize()
        .unwrap_or_else(|| axis.any_orthonormal_vector());
    let along = (first * first + span * span - second * second) / (2. * span);
    (
        root + axis * along + bend * (first * first - along * along).max(0.).sqrt(),
        root + axis * span,
    )
}

fn curl_yari(ix: &HashMap<String, usize>, rest: &[Transform], out: &mut [Transform]) {
    // Same wrist-local palm frame as the JS carry: primary wraps, free hand
    // keeps a relaxed partial curl. These are skeletal poses, not prop mounts.
    for (side, amount) in [("Right", 1.), ("Left", 0.20)] {
        let at = |d: &str| {
            ix.get(&format!("{side}Hand{d}1"))
                .map(|i| rest[*i].translation)
        };
        let (Some(m), Some(i), Some(p)) = (at("Middle"), at("Index"), at("Pinky")) else {
            continue;
        };
        let y = m.normalize_or_zero();
        let x = perpendicular(i - p, y).normalize_or_zero();
        let z = x.cross(y);
        let normal = z * z.z.signum();
        for digit in ["Index", "Middle", "Ring", "Pinky", "Thumb"] {
            let thumb = digit == "Thumb";
            let closing = if thumb {
                (normal * 0.6 - x * 0.8).normalize_or_zero()
            } else {
                normal
            };
            let bend = if thumb {
                [0.48, 0.63, 0.42]
            } else {
                [0.85, 1.03, 0.79]
            };
            for (j, a) in bend.into_iter().enumerate() {
                let (Some(&b), Some(&next)) = (
                    ix.get(&format!("{side}Hand{digit}{}", j + 1)),
                    ix.get(&format!("{side}Hand{digit}{}", j + 2)),
                ) else {
                    continue;
                };
                if let Some(axis) = rest[next].translation.cross(closing).try_normalize() {
                    out[b].rotation = Quat::from_axis_angle(axis, a * amount);
                }
            }
        }
    }
}
