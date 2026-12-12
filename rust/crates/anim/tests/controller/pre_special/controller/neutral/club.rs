//! Sachiko's standing Heavy layers; no air/crouching source changes.
use super::*;
use rokugan_sim::fighter::{Move, State};
type Index = HashMap<String, usize>;

pub(in crate::controller) fn standing_heavy(f: &Fighter) -> Option<&Move> {
    f.move_.as_ref().filter(|m| {
        f.def.id == "sachiko"
            && !f.disarmed
            && f.grounded()
            && f.state == State::Attack
            && m.normal
            && m.name == "heavy"
    })
}

impl NeutralPose {
    pub(in crate::controller) fn heavy_upper(
        &mut self,
        f: &Fighter,
        m: &Move,
        snap: &RigSnapshot,
        ix: &Index,
        strike: (&MotionClip, f32, f64),
        idle: Option<&MotionClip>,
        entry: Option<&PoseFrame>,
        entering: bool,
        out: &mut [Transform],
    ) {
        if entering {
            self.club_entry = entry.map(|frame| frame.bones.clone());
            self.club_return = None;
        }
        let mf = f.mf;
        let returning = mf >= m.total - 10.;
        if returning && self.club_return.is_none() {
            self.club_return = Some(out.to_vec());
        }

        // The legacy animator supplies the lower body before playUpper. Use its
        // club windup/strike keys on the in-place procedural retarget; never
        // copy rotations, translations, travel or floor probes from donor hips.
        let mut p = Stance::at(f, self.ticks);
        let home = [p.shift, p.drop, p.lean, p.feet[0], p.feet[1]];
        let wind = [0., 0., -12., -0.22, 0.25];
        let contact = [0.10, -0.30, 32., -0.36, 0.48];
        let mix = |a: [f32; 5], b: [f32; 5], w: f64| {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * w as f32)
        };
        let snap_tick = (m.startup * 0.3).round().clamp(1., 3.);
        let coil = m.startup - snap_tick;
        let release = m.startup + m.active;
        let ease = |t: f64, exp: f64| 1. - (1. - t.clamp(0., 1.)).powf(exp);
        let values = if mf <= coil {
            let t = (mf / coil.max(1.)).clamp(0., 1.);
            mix(
                home,
                wind,
                smoothstep(t, 0., 1.) + 0.14 * (std::f64::consts::PI * t).sin() * t * t,
            )
        } else if mf <= m.startup + 1. {
            mix(wind, contact, ease((mf - coil) / (snap_tick + 1.), 2.2))
        } else {
            let through = mix(wind, contact, 1.16);
            if mf <= release {
                mix(
                    contact,
                    through,
                    ease((mf - m.startup) / m.active.max(1.), 2.),
                )
            } else {
                let hold = (m.recovery * 0.3).round();
                mix(
                    through,
                    home,
                    smoothstep(mf - release, hold, hold + (m.recovery - hold - 2.).max(3.)),
                )
            }
        };
        [p.shift, p.drop, p.lean, p.feet[0], p.feet[1]] = values;
        self.retarget(f, snap, ix, out, &p, false);
        // JS clubLayer selects the upright carry underlay for the last ten
        // ticks, then playUpper fades the slash over it. Sampling the raw idle
        // upper on top discarded donor pelvis compensation and folded the club
        // toward the camera precisely when the slash should release to carry.
        if let Some(clip) = idle.filter(|_| returning) {
            let age = mf - (m.total - 10.) + 1.;
            let time = (age / 60.) % f64::from(clip.duration).max(1e-6);
            self.sample_club_carry(clip, time, snap, ix, out);
            if let Some(prior) = &self.club_return {
                let weight = (age * 0.20).min(1.);
                for (i, b) in out.iter_mut().enumerate().filter(|(i, _)| snap.upper_mask[*i]) {
                    b.rotation = blend_quat(prior[i].rotation, b.rotation, weight);
                }
            }
        }
        let base = out.to_vec();
        let (clip, seconds, envelope) = strike;
        sample_upper(
            clip,
            f64::from(seconds),
            0.,
            1.,
            None,
            UpperMask::All,
            ix,
            out,
        );
        self.cap_club_lean(snap, ix, out, 12., 18.);
        let enter = self.club_entry.as_deref().filter(|_| mf < 8.);
        for (i, b) in out
            .iter_mut()
            .enumerate()
            .filter(|(i, _)| snap.upper_mask[*i])
        {
            let q = blend_quat(base[i].rotation, b.rotation, envelope);
            b.rotation = enter.map_or(q, |prior| {
                blend_quat(prior[i].rotation, q, smoothstep(mf, 0., 8.))
            });
        }
    }

    pub(super) fn sample_club_carry(
        &mut self,
        clip: &MotionClip,
        time: f64,
        snap: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
    ) {
        // JS bindStandingUpper(stance=true, upright=true): keep the donor
        // bearing on the lumbar boundary without replacing the live pelvis.
        sample_upper(clip, time, 0., 1., None, UpperMask::All, ix, out);
        if let (Some(&hips), Some(&spine), Some(track)) = (
            ix.get("Hips"),
            ix.get("Spine"),
            clip.tracks.iter().find(|t| t.name == "Hips.quaternion"),
        ) {
            let mut q = [0.; 4];
            track.evaluate(time, &mut q);
            out[spine].rotation = (out[hips].rotation.inverse()
                * Quat::from_array(q).normalize()
                * out[spine].rotation)
                .normalize();
        }
        self.cap_club_lean(snap, ix, out, 0., 4.);
    }

    pub(super) fn cap_club_lean(
        &mut self,
        snap: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
        start_deg: f32,
        range_deg: f32,
    ) {
        let [Some(&hip), Some(&spine), Some(&neck)] =
            [ix.get("Hips"), ix.get("Spine"), ix.get("Neck")]
        else {
            return;
        };
        snap.compose_worlds(out, &mut self.worlds);
        let [h, s, n] = [hip, spine, neck].map(|j| self.worlds[j].w_axis.truncate());
        let forward = Quat::from_rotation_y(-MODEL_YAW) * Vec3::X;
        let pitch = (n - h).dot(forward).atan2((n - h).y);
        let start = start_deg.to_radians();
        let range = range_deg.to_radians();
        let d = n - s;
        let x = d.dot(forward);
        let radius = x.hypot(d.y);
        if pitch <= start || d.y <= 0. || radius < 1e-6 {
            return;
        }
        let target = start + range * ((pitch - start) / range).tanh();
        let off = (s - h).dot(forward) * target.cos() - (s - h).y * target.sin();
        let turn = x.atan2(d.y) - target + (off / radius).clamp(-1., 1.).asin();
        let axis = snap.pose_parent_rotation(out, spine).inverse() * forward.cross(Vec3::Y);
        out[spine].rotation = (Quat::from_axis_angle(axis, turn) * out[spine].rotation).normalize();
    }

    pub(in crate::controller) fn curl_club_hands(
        &mut self,
        snap: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
    ) {
        let palm = |side: &str, worlds: &[Mat4]| {
            let hand = *ix.get(&format!("{side}Hand"))?;
            let middle = *ix.get(&format!("{side}HandMiddle1"))?;
            Some(
                worlds[hand]
                    .w_axis
                    .truncate()
                    .lerp(worlds[middle].w_axis.truncate(), 0.72),
            )
        };
        snap.compose_worlds(out, &mut self.worlds);
        let Some((left, right)) = palm("Left", &self.worlds).zip(palm("Right", &self.worlds))
        else {
            return;
        };
        for side in ["Left", "Right"] {
            if side == "Left" && left.distance(right) > 0.41 {
                continue;
            }
            let digit = |d: &str| {
                ix.get(&format!("{side}Hand{d}1"))
                    .map(|&i| snap.rest[i].translation)
            };
            let [Some(middle), Some(thumb), Some(pinky)] =
                [digit("Middle"), digit("Thumb"), digit("Pinky")]
            else {
                continue;
            };
            let palm = middle.normalize_or_zero();
            let mut normal = palm.cross(thumb - pinky).normalize_or_zero();
            if normal.z < 0. {
                normal = -normal;
            }
            for d in ["Index", "Middle", "Ring", "Pinky", "Thumb"] {
                let closing = if d == "Thumb" { palm } else { normal };
                for j in 1..=3 {
                    let (Some(&b), Some(&next)) = (
                        ix.get(&format!("{side}Hand{d}{j}")),
                        ix.get(&format!("{side}Hand{d}{}", j + 1)),
                    ) else {
                        continue;
                    };
                    let Some(axis) = snap.rest[next].translation.cross(closing).try_normalize()
                    else {
                        continue;
                    };
                    let bend = if d == "Thumb" {
                        0.43
                    } else if j == 1 {
                        0.83
                    } else {
                        1.05
                    };
                    out[b].rotation = Quat::from_axis_angle(axis, bend);
                }
            }
        }
    }

    pub(in crate::controller) fn align_club(
        &mut self,
        snap: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
        target: Vec3,
        weight: f32,
    ) {
        let get = |names: [&str; 4]| {
            let [a, e, w, k] = names.map(|n| ix.get(n).copied());
            Some([a?, e?, w?, k?])
        };
        let Some((left, right)) = get(["LeftArm", "LeftForeArm", "LeftHand", "LeftHandMiddle1"])
            .zip(get([
                "RightArm",
                "RightForeArm",
                "RightHand",
                "RightHandMiddle1",
            ]))
        else {
            return;
        };
        snap.compose_worlds(out, &mut self.worlds);
        let pos = |i: usize| self.worlds[i].w_axis.truncate();
        let palm = |[_, _, w, k]: [usize; 4]| pos(w).lerp(pos(k), 0.72);
        let (l, r) = (palm(left), palm(right));
        let center = l.lerp(r, 0.5);
        let Some(dir) = (target - center).try_normalize() else {
            return;
        };
        let offset = dir * (0.5 * l.distance(r).clamp(0.13, 0.22));
        for (arm, delta) in [
            (left, (center - offset - l) * weight),
            (right, (center + offset - r) * weight),
        ] {
            let [a, e, w, _] = arm;
            let [root, elbow, wrist] = [a, e, w].map(pos);
            let [upper_q, fore_q, wrist_q] =
                [a, e, w].map(|j| self.worlds[j].to_scale_rotation_translation().1);
            let upper = elbow - root;
            let fore = wrist - elbow;
            let (bend, end) =
                solve_two_bone(root, wrist + delta, upper.length(), fore.length(), upper);
            let q = aim(upper, bend - root, Quat::IDENTITY);
            set_rotation(snap, out, a, q * upper_q);
            set_rotation(
                snap,
                out,
                e,
                aim(q * fore, end - bend, Quat::IDENTITY) * q * fore_q,
            );
            set_rotation(snap, out, w, wrist_q);
        }
    }
}
