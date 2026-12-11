//! Procedural fight animation. Only Sachiko's club and an active nodachi guard
//! contribute local upper tracks; the stance solver owns both legs throughout.
use super::*;
use rokugan_sim::fighter::State;

type Index = HashMap<String, usize>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::controller) enum Motion {
    High,
    Low,
    Hop,
    Advance,
    Retreat,
    Near,
    Far,
    Dash,
}
impl Motion {
    pub(in crate::controller) fn key(self) -> &'static str {
        match self {
            Self::High => "fight:block-high",
            Self::Low => "fight:block-low",
            Self::Hop => "fight:backhop-468",
            Self::Advance => "fight:walk-forward",
            Self::Retreat => "fight:walk-back",
            Self::Near => "fight:walk-near",
            Self::Far => "fight:walk-far",
            Self::Dash => "fight:dash",
        }
    }
    pub(in crate::controller) fn select(f: &Fighter) -> Option<Self> {
        Some(match f.state {
            State::Blockstun => {
                if f.crouch_guard {
                    Self::Low
                } else {
                    Self::High
                }
            }
            State::Backstep => Self::Hop,
            State::Dash if f.grounded() => Self::Dash,
            State::Walk if f.grounded() => {
                if f.vz.abs() > f.vx.abs() {
                    if f.vz < 0. { Self::Far } else { Self::Near }
                } else if f.intent.x < 0. {
                    Self::Retreat
                } else {
                    Self::Advance
                }
            }
            _ => return None,
        })
    }
}

// polearm-reference.js uses its own distance clock, not the foot phase or sf:
// reversal keeps advancing, a rail stops it, idle blends out the last dip.
#[derive(Default)]
pub(super) struct YariRock {
    pub(super) rock: f32,
    from: f32,
    state: Option<State>,
    start: f64,
    previous: (f64, f64),
    distance: f64,
}
impl NeutralPose {
    pub(in crate::controller) fn sample_yari(&mut self, f: &Fighter, tick: f64) {
        let y = &mut self.yari;
        if f.def.id != "natsuko" || f.disarmed || !matches!(f.state, State::Idle | State::Walk) {
            if y.state.is_some() {
                *y = YariRock::default();
            }
            return;
        }
        if y.state != Some(f.state) || tick < y.start {
            y.from = y.rock;
            y.start = tick;
            y.distance = 0.;
            y.state = Some(f.state);
        } else if f.state == State::Walk {
            y.distance += (f.x - y.previous.0).hypot(f.z - y.previous.1);
        }
        y.previous = (f.x, f.z);
        let desired = if f.state == State::Walk {
            (0.5 - 0.5 * (std::f64::consts::TAU * y.distance / 0.85).cos()) as f32
        } else {
            0.
        };
        y.rock = y.from + (desired - y.from) * smoothstep(tick - y.start + 1., 0., 14.) as f32;
    }
}

// WalkingFeet: retain the support in arena coordinates until touchdown. Plan
// from *measured* X/Z displacement, not requested velocity at a blocked rail.
#[derive(Default)]
pub(super) struct Stepper {
    mode: Option<Motion>,
    face: f32,
    center: Vec3,
    feet: [Vec3; 2],
    swing: usize,
    start: Vec3,
    traveled: f32,
    phase: f32,
}
impl Stepper {
    fn offsets(
        &mut self,
        mode: Motion,
        center: Vec3,
        face: f32,
        h: f32,
        home: [Vec3; 2],
        prior: Option<[Vec3; 2]>,
    ) -> [Vec3; 2] {
        let entering = self.mode != Some(mode) || self.face != face;
        let dx = if self.mode.is_some() && self.face == face {
            center - self.center
        } else {
            Vec3::ZERO
        };
        self.center = center;
        let dist = dx.length();
        let dir = dx.normalize_or_zero();
        let stride = h * match mode {
            Motion::Advance => 0.20,
            _ => 0.105,
        };
        if entering {
            let positions = prior.unwrap_or(home);
            self.feet = positions.map(|v| v.with_y(0.));
            let aim = match mode {
                Motion::Retreat => -Vec3::X * face,
                Motion::Near => Vec3::Z,
                Motion::Far => -Vec3::Z,
                _ => Vec3::X * face,
            };
            self.swing = usize::from((self.feet[1] - self.feet[0]).dot(aim) > 0.);
            self.mode = Some(mode);
            self.face = face;
            self.start = self.feet[self.swing];
            self.traveled = 0.;
            self.phase = 0.;
        }
        let leg = self.swing;
        let support = 1 - leg;
        if dist > 1e-6 {
            self.traveled = (self.traveled + dist).min(stride);
            let u = self.traveled / stride;
            self.phase = (self.phase + dist / (2. * stride)).fract();
            let lead = match mode {
                Motion::Retreat => (home[leg].x - home[support].x) * face < 0.,
                Motion::Near => home[leg].z > home[support].z,
                Motion::Far => home[leg].z < home[support].z,
                _ => false,
            };
            let beats = match mode {
                Motion::Retreat | Motion::Near | Motion::Far => {
                    if lead {
                        2.
                    } else {
                        1.
                    }
                }
                _ => 1.4,
            };
            let mut goal = (home[leg] + dir * (stride * (beats - u))).with_y(0.);
            if mode == Motion::Retreat {
                let x = goal.x * face;
                let sx = self.feet[support].x * face;
                goal.x = face
                    * if lead {
                        x.min(sx - 0.10 * h)
                    } else {
                        x.max(sx + 0.065 * h)
                    };
            }
            let lift = (std::f32::consts::PI * u).sin().powi(2)
                * h
                * if mode == Motion::Retreat {
                    0.032
                } else {
                    0.041
                };
            self.feet[leg] = self
                .start
                .lerp(goal, smoothstep(f64::from(u), 0., 1.) as f32)
                .with_y(lift);
            if u >= 1. {
                self.swing = support;
                self.start = self.feet[support];
                self.traveled = 0.;
            }
        } else if self.feet[leg].y > 0. {
            // Finish the current landing, never start a new stride.
            self.feet[leg].y = (self.feet[leg].y - 0.025 * h).max(0.);
            self.start = self.feet[leg];
            self.traveled = 0.;
        }
        std::array::from_fn(|i| self.feet[i] - home[i].with_y(0.))
    }
}

impl NeutralPose {
    pub(in crate::controller) fn movement(
        &mut self,
        mode: Motion,
        f: &Fighter,
        snap: &RigSnapshot,
        ix: &Index,
        previous: Option<&PoseFrame>,
        out: &mut [Transform],
    ) {
        let mut p = Stance::at(f, self.ticks);
        match mode {
            Motion::High | Motion::Low => {
                // showdown-rig.json block/cblock, Animator.block fists and sheath overrides.
                let low = mode == Motion::Low;
                let fists = f.disarmed || f.def.weapon == "fists";
                p.drop = if low {
                    -0.40
                } else if fists {
                    -0.14
                } else {
                    -0.08
                };
                p.lean = if low { 8. } else { -4. };
                p.shift = if low { 0. } else { -0.05 };
                p.tilt = 0.;
                p.head = 0.;
                p.twist = if low {
                    if fists { -20. } else { -15. }
                } else if fists {
                    13.
                } else {
                    0.
                };
                p.feet = if low {
                    [-0.28, 0.30]
                } else if fists {
                    [-0.22, 0.25]
                } else {
                    [-0.28, 0.15]
                };
                p.right = match (low, fists) {
                    (true, true) => [0.33, 1.02, -0.08],
                    (false, true) => [0.19, 1.58, -0.13],
                    (true, false) => [0.36, 0.86, 0.02],
                    _ => [0.34, 1.20, 0.02],
                };
                p.left = if fists {
                    if low {
                        [0.38, 1.10, 0.10]
                    } else {
                        [0.23, 1.64, 0.10]
                    }
                } else if matches!(f.def.weapon, "kodachi" | "tanto") {
                    [0.12, 1.12, 0.24]
                } else {
                    [0.10, 1.08, 0.22]
                };
                if stowed_width(f).is_some() {
                    p.right = Vec3::from(p.right)
                        .lerp(Vec3::new(0.18, 1.12, 0.02), 0.5)
                        .into();
                    p.left = Vec3::from(p.left)
                        .lerp(Vec3::new(0.14, 1.05, 0.20), 0.5)
                        .into();
                }
                let duration = (f.stun + f.sf).max(4.);
                if f.def.id == "sachiko" && !f.disarmed && !low {
                    p.drop += 0.035;
                }
                let kick = ((1. - smoothstep(f.sf / duration * 2.2, 0., 1.))
                    * (0.4 + 0.6 * ((duration - 6.) / 14.).clamp(0., 1.)))
                    as f32;
                p.lean -= 7. * kick;
                p.shift -= 0.05 * kick;
                p.head -= 5. * kick;
                p.right[0] -= 0.06 * kick;
                p.right[1] += 0.03 * kick;
                self.retarget(f, snap, ix, out, &p, false);
            }
            Motion::Hop => {
                // Animator.air + backward brake. No sampled root translation:
                // #468 supplies the tucked midair shape, the sim owns the arc.
                let calm = p;
                let rise = (f.vy / (10.4 / 60.)).clamp(-1.2, 1.);
                let k = smoothstep(
                    if rise > 0. {
                        1. - rise
                    } else {
                        1. + rise * 0.65
                    },
                    0.,
                    1.,
                ) as f32;
                p.drop = (p.drop - 0.06) * 0.5 - 0.02 - 0.10 * k;
                p.lean = (p.lean + 5.) * 0.5 + 4. + 12. * k;
                p.lift = [0.12 + 0.55 * k, 0.14 + 0.60 * k];
                p.feet = [-0.16 + 0.12 * k, 0.14 + 0.12 * k];
                p.head += 4. * k;
                if f.disarmed || f.def.weapon == "fists" {
                    let up = smoothstep(rise, -0.22, 0.22) as f32;
                    let y = 1.12
                        + 0.30 * (1. + rise.min(0.) as f32)
                        + up * (0.40 * rise.max(0.) as f32 - 0.02);
                    let v = 0.43 - 0.13 * up;
                    for (a, sign) in [(&mut p.right, -1.), (&mut p.left, 1.)] {
                        *a = Vec3::from(*a)
                            .lerp(Vec3::new(0.25 + 0.17 * up, y, sign * v), 0.85)
                            .into();
                    }
                }
                if f.vy <= 0. {
                    p = p.mix(
                        calm,
                        (1. - smoothstep(f.y, 0., 1.05 * f64::from(p.scale))) as f32,
                    );
                }
                let brake = (std::f64::consts::PI * (f.sf / 12.).clamp(0., 1.)).sin() as f32;
                p.lean -= 18. * brake;
                p.shift -= 0.10 * brake;
                p.head -= 8. * brake;
                p.feet[0] -= 0.15 * brake;
                p.feet[1] -= 0.05 * brake;
                p.lift[0] -= 0.20 * brake;
                p.lift[1] -= 0.25 * brake;
                // Animator fades the procedural base for six ticks, before the
                // independently enveloped Back_Jump sample. Do not seat a full
                // two-knee tuck on the very first centimetres of sim lift.
                p = calm.mix(p, smoothstep(f.sf + 1., 0., 6.) as f32);
                self.retarget(f, snap, ix, out, &p, false);
                let bank = self.hop.get_or_insert_with(|| {
                    legacy_hit::Binding::from_records(
                        ix,
                        &self.bind_worlds,
                        snap.pose_parent_rotation(&snap.rest, ix["Hips"]),
                        [(
                            include_bytes!(concat!(env!("OUT_DIR"), "/hit-468.bin")) as &[u8],
                            include!(concat!(env!("OUT_DIR"), "/hit-468-duration.rs")),
                        )],
                    )
                });
                let w = smoothstep(f.sf.min(15. - f.sf), 0., 4.) as f32;
                bank.sample(0, (f.sf / 15.).clamp(0., 1.), w, out);
            }
            Motion::Dash => {
                // Animator.gait(calm(), true): right and left are half a cycle apart.
                // This is not WalkingFeet's walk shuffle (nor a sprint donor).
                let calm = p;
                let center = Vec3::new(f.x as f32, 0., f.z as f32);
                let face = f.facing as f32;
                if self.step.mode != Some(mode) || self.step.face != face {
                    self.step.phase = 0.;
                    self.step.center = previous.map_or(center, |q| q.root.position.with_y(0.));
                }
                let d = center - self.step.center;
                let a = 0.62;
                let lane = MODEL_YAW.sin() * 0.72;
                if d.x.abs() < 0.3 {
                    self.step.phase = (self.step.phase
                        + if d.z.abs() > 1e-6 {
                            d.length()
                        } else {
                            d.x * face
                        } / (4. * a * lane * p.scale))
                        .rem_euclid(1.);
                }
                self.step.mode = Some(mode);
                self.step.face = face;
                self.step.center = center;
                for (i, off) in [(0, 0.5), (1, 0.)] {
                    let u = (self.step.phase + off).fract();
                    if u < 0.5 {
                        p.feet[i] += a * (1. - 4. * u);
                    } else {
                        let s = (u - 0.5) * 2.;
                        p.feet[i] += a * (2. * smoothstep(s.into(), 0., 1.) as f32 - 1.);
                        p.lift[i] += 0.26 * (std::f32::consts::PI * s).sin();
                    }
                }
                let angle = self.step.phase * std::f32::consts::TAU;
                p.drop -= 0.08 + 0.07 * angle.cos().powi(2);
                p.twist += 7. * angle.sin();
                p.tilt += 1.5 * angle.sin();
                p.lean += 14.;
                p.shift += 0.06;
                p.head -= 6.;
                p.right[0] -= 0.04;
                p.right[1] -= 0.06;
                p = calm.mix(p, smoothstep(f.sf + 1., 0., 5.) as f32);
                self.retarget(f, snap, ix, out, &p, false);
                self.correct_stowed_arm(f, snap, ix, out);
            }
            _ => {
                let face = f.facing as f32;
                let mirror = Vec3::new(face, 1., 1.);
                let center = Vec3::new(f.x as f32, 0., f.z as f32);
                let yaw = Quat::from_rotation_y(MODEL_YAW);
                let ankles = [ix["LeftFoot"], ix["RightFoot"]];
                let home = std::array::from_fn(|i| {
                    let sign = if i == 0 { 1. } else { -1. };
                    let local = self.bind_worlds[ankles[i]].w_axis.truncate()
                        + p.scale * Vec3::new(sign * 0.027, 0., p.feet[i] * 0.72);
                    center + mirror * (yaw * local)
                });
                let entering = self.step.mode != Some(mode) || self.step.face != face;
                let prior = if entering {
                    previous.filter(|q| q.root.facing == face).map(|q| {
                        snap.compose_worlds(&q.bones, &mut self.worlds);
                        ankles.map(|i| {
                            q.root.position + mirror * (yaw * self.worlds[i].w_axis.truncate())
                        })
                    })
                } else {
                    None
                };
                let offsets = self
                    .step
                    .offsets(mode, center, face, p.scale * 1.78, home, prior);
                p.offsets = offsets.map(|v| yaw.inverse() * (v * mirror));
                let phase = self.step.phase * std::f32::consts::TAU;
                p.drop -= 0.05 + 0.045 * phase.cos().powi(2);
                p.twist += phase.sin() * 4.;
                p.tilt += phase.sin() * 1.5;
                // Lower the pelvis only as far as necessary to keep both real
                // leg lengths reachable at the planted targets.
                for (i, (hip, knee)) in [("LeftUpLeg", "LeftLeg"), ("RightUpLeg", "RightLeg")]
                    .into_iter()
                    .enumerate()
                {
                    let at = |j: usize| self.bind_worlds[j].w_axis.truncate();
                    let r = at(ix[hip]);
                    let reach =
                        (r.distance(at(ix[knee])) + at(ix[knee]).distance(at(ankles[i]))) * 0.985;
                    let target = yaw.inverse() * (mirror * (home[i] - center)) + p.offsets[i];
                    let horizontal = (r + Vec3::Z * (p.shift * p.scale * 0.73) - target)
                        .with_y(0.)
                        .length_squared();
                    let upper = target.y + (reach * reach - horizontal).max(0.).sqrt();
                    p.drop = p.drop.min((upper - r.y) / (0.79 * p.scale));
                }
                self.retarget(f, snap, ix, out, &p, true);
                self.correct_stowed_arm(f, snap, ix, out);
            }
        }
    }
    pub(in crate::controller) fn leave_gait(&mut self) {
        self.step.mode = None;
    }
}

impl NeutralPose {
    /// The late Heavy handoff has a fixed chest-relative target, independent of
    /// the opponent. Never feed these display-only arm rotations back into the
    /// sampled donor history. Earlier alignSwing uses a different, two-actor fit.
    pub(in crate::controller) fn club_finish(
        &mut self,
        f: &Fighter,
        snap: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
    ) {
        let Some(m) = f.move_.as_ref().filter(|m| m.name == "heavy") else {
            return;
        };
        if f.def.id != "sachiko" || f.state != State::Attack || f.disarmed {
            return;
        }
        let w = (smoothstep(f.mf, m.startup + m.active + 3., m.total - 12.)
            * (1. - smoothstep(f.mf, m.total - 7., m.total - 1.))) as f32;
        if w <= 0. {
            return;
        }
        let Some(&chest) = ix.get("Spine2") else {
            return;
        };
        snap.compose_worlds(out, &mut self.worlds);
        let forward = Quat::from_rotation_y(-MODEL_YAW) * Vec3::X;
        let center = self.worlds[chest].w_axis.truncate() + forward * 0.34 + Vec3::Y * 0.04;
        let axis = (forward * 0.62 + Vec3::Y * 0.785).normalize();
        for (names, offset) in [
            (
                ["LeftArm", "LeftForeArm", "LeftHand", "LeftHandMiddle1"],
                -0.095,
            ),
            (
                ["RightArm", "RightForeArm", "RightHand", "RightHandMiddle1"],
                0.095,
            ),
        ] {
            let [Some(a), Some(e), Some(h), Some(k)] = names.map(|n| ix.get(n).copied()) else {
                continue;
            };
            let [root, elbow, wrist, knuckle] =
                [a, e, h, k].map(|i| self.worlds[i].w_axis.truncate());
            let [upper_q, fore_q, wrist_q] =
                [a, e, h].map(|i| self.worlds[i].to_scale_rotation_translation().1);
            let palm = wrist.lerp(knuckle, 0.72);
            let target = wrist + (center + axis * offset - palm) * w;
            let upper = elbow - root;
            let fore = wrist - elbow;
            let (bend, end) = solve_two_bone(root, target, upper.length(), fore.length(), upper);
            let swing = Quat::from_rotation_arc(upper.normalize(), (bend - root).normalize());
            set_rotation(snap, out, a, swing * upper_q);
            let new_fore = swing * fore;
            set_rotation(
                snap,
                out,
                e,
                Quat::from_rotation_arc(new_fore.normalize(), (end - bend).normalize())
                    * swing
                    * fore_q,
            );
            set_rotation(snap, out, h, wrist_q);
        }
    }
}
