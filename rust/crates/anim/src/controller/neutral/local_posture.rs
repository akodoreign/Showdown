//! Local crouch and flight, and the five light-family normal routes.
//! These share the wave-9 pose units, body IK and attack clock. No opponent,
//! equipment transforms, or world travel enter the solve.
use super::*;
use crate::controller::blend_transform;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::controller) enum LocalPosture {
    Crouch,
    Air,
    CrouchLight,
    CrouchMedium,
    JumpLight,
    JumpKick,
    RisingMid,
}

impl LocalPosture {
    pub(in crate::controller) fn select(f: &Fighter) -> Option<Self> {
        match f.state {
            State::Crouch if f.grounded() => Some(Self::Crouch),
            State::Jump => Some(Self::Air),
            State::Attack => {
                let m = f.move_.as_ref().filter(|m| m.normal)?;
                match m.name {
                    "crLight" if m.crouch && f.grounded() => Some(Self::CrouchLight),
                    "crMedium" if m.crouch && f.grounded() => Some(Self::CrouchMedium),
                    "jLight" if m.air => Some(Self::JumpLight),
                    "jKick" if m.air && m.kick => Some(Self::JumpKick),
                    "risingMid" if f.grounded() => Some(Self::RisingMid),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(in crate::controller) fn key(self) -> &'static str {
        match self {
            Self::Crouch => "stance:crouch",
            Self::Air => "stance:air",
            Self::CrouchLight => "attack:crLight",
            Self::CrouchMedium => "attack:crMedium",
            Self::JumpLight => "attack:jLight",
            Self::JumpKick => "attack:jKick",
            Self::RisingMid => "attack:risingMid",
        }
    }

    fn stance(self) -> bool {
        matches!(self, Self::Crouch | Self::Air)
    }

    pub(in crate::controller) fn clock(self, f: &Fighter) -> f64 {
        if self.stance() { f.sf } else { f.mf }
    }
}

#[derive(Default)]
pub(in crate::controller) struct PosturePlayback {
    entry: Vec<Transform>,
    age: u8,
    clock: f64,
    breath_tick: u32,
    kick_guard: Vec<Quat>,
    kick: Option<legacy_hit::Binding<1>>,
}

// Frozen showdown-rig.json `cr_light` (pole/fist otherwise override these
// channels); neither name is in unarmed-strikes.js's jab/hook table.
const CR_LIGHT: Key = Key {
    lean: 22.,
    twist: -15.,
    wh: Vec3::new(0.60, 0.62, 0.02),
    weapon: Vec2::new(100., 0.),
    ..CROUCH
};
const FIST_CR_LIGHT: Key = Key {
    lean: 18.,
    wh: Vec3::new(0.32, 1.25, -0.10),
    oh: Vec3::new(0.68, 0.80, 0.08),
    ..FIST_CROUCH
};
const KICK: Key = Key {
    drop: -0.02,
    lean: -10.,
    feet: Vec2::new(-0.20, 0.62),
    lift: Vec2::new(0.05, 0.66),
    wh: Vec3::new(0.12, 1.20, -0.10),
    weapon: Vec2::new(25., 0.),
    ..JUMP
};
const FIST_KICK: Key = Key {
    lean: -12.,
    twist: -20.,
    feet: Vec2::new(-0.22, 0.68),
    lift: Vec2::new(0.05, 0.75),
    wh: FIST_JUMP.wh,
    oh: FIST_JUMP.oh,
    ..KICK
};

const GRAB_LOAD: Key = Key {
    drop: -0.06,
    lean: 10.,
    feet: Vec2::new(-0.22, 0.32),
    wh: Vec3::new(0.10, 1.05, -0.20),
    oh: Vec3::new(0.58, 1.25, 0.10),
    ..CROUCH
};
const GRAB_HIT: Key = Key {
    lean: -15.,
    twist: -60.,
    feet: Vec2::new(-0.22, 0.22),
    oh: Vec3::new(-0.30, 1.40, 0.15),
    ..GRAB_LOAD
};

fn disarmed_fallback(home: Key, m: &Move, mf: f64) -> Key {
    // fighter.js::pickFrame and Animator::attackPose: disarmed is not the
    // same as a stock fist kit; these routes use the barehand grab keys.
    let target = if mf <= m.startup { GRAB_LOAD } else { GRAB_HIT };
    home.mix(target, ease_out(mf / m.startup.max(3.), 2.))
}

// Animator.breathe (.6 for crouch, not for crouching attack homes).
fn crouch_breath(mut p: Key, f: &Fighter, ticks: u32) -> Key {
    let b = 0.6
        * match f.def.id {
            "yosai" => 0.7,
            "yasurugi" => 0.6,
            "sachiko" => 1.4,
            "akuro" => 1.35,
            "shogen" => 1.2,
            "katsuo" => 0.8,
            _ => 1.,
        };
    let s = f.side as f32 * 1.7;
    let ph = ticks as f32 * std::f32::consts::TAU / 150. + s;
    let sway = (ticks as f32 * std::f32::consts::TAU / 330. + s).sin();
    let inhale = 0.5 - 0.5 * ph.cos();
    p.drop -= 0.018 * inhale * b;
    p.lean += (1.6 * inhale - 0.8) * b;
    p.shift += 0.018 * sway * b;
    p.twist += 2.2 * sway * b;
    p.tilt += 1.2 * sway * b;
    p.head -= 1.8 * (ph - 0.7).sin() * b;
    p.wh.y += 0.012 * (ph - 0.4).sin() * b;
    p.oh.y += 0.010 * (ph - 0.55).sin() * b;
    p.weapon.x += 2.2 * (ph - 0.9).sin() * b;
    p
}

// universal-strikes.js::directionalBody: the weighted load, rising contact,
// continued rise until last active, and return to the actor's own calm pose.
fn rising_mid(home: Key, m: &Move, mf: f64, weapon: &str) -> (Key, f32) {
    let first = m.startup + 1.;
    let last = m.startup + m.active;
    let coil = (m.startup * 0.4).round().max(1.);
    let u = smooth((mf - coil) / (first - coil).max(1.));
    let v = smooth((mf - first) / (last - first).max(1.));
    let w = smooth(mf / coil) * (1. - smooth((mf - last) / (m.total - 1. - last).max(1.)));
    let mut shape = Key {
        drop: -0.39 + 0.31 * u + 0.035 * v,
        shift: -0.025 + 0.14 * u,
        lean: 16. - 19. * u,
        twist: 20. - 39. * u - 5. * v,
        wh: Vec3::new(
            0.26 + 0.29 * u,
            0.83 + 0.58 * u + 0.09 * v,
            -0.25 + 0.21 * u,
        ),
        oh: Vec3::new(0.25, 1.30 + 0.10 * u, 0.25),
        feet: Vec2::new(0.24, -0.23),
        lift: Vec2::splat(0.05),
        head: -5.,
        ..home
    };
    if weapon == "fists" {
        shape.wh = Vec3::new(
            0.24 + 0.47 * u,
            0.83 + 0.60 * u + 0.08 * v,
            -0.24 + 0.32 * u,
        );
        shape.oh = Vec3::new(0.20, 1.30 + 0.08 * u, 0.25);
    } else if weapon == "tetsubo" {
        let (sy, cy) = (0.18 + 0.35 * u + 0.14 * v).sin_cos();
        let (sp, cp) = (-0.39 + 0.87 * u + 0.15 * v).sin_cos();
        let center = Vec3::new(0.32 + 0.09 * u, 0.83 + 0.49 * u + 0.08 * v, -0.03);
        let hand = |t| (center + t * Vec3::new(cy * cp, sp, sy * cp)) / Vec3::new(0.86, 1., 1.);
        shape.wh = hand(0.105);
        shape.oh = hand(-0.105);
    }
    (home.mix(shape, w), w)
}

impl NeutralPose {
    pub(in crate::controller) fn local_posture(
        &mut self,
        mode: LocalPosture,
        f: &Fighter,
        source_changed: bool,
        previous: Option<&PoseFrame>,
        snap: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
    ) {
        let clock = mode.clock(f);
        let entering = source_changed || clock < self.posture.clock;
        if entering {
            self.posture.entry.clear();
            if let Some(p) = previous {
                self.posture.entry.extend_from_slice(&p.bones);
            }
            self.posture.kick_guard.clear();
            self.posture.age = 1;
            self.posture.breath_tick = self.ticks;
        } else if clock != self.posture.clock {
            self.posture.age = self.posture.age.saturating_add(1);
            self.posture.breath_tick = self.posture.breath_tick.saturating_add(1);
        }
        self.posture.clock = clock;
        let fade = smooth(f64::from(self.posture.age) / if mode.stance() { 6. } else { 2. });
        let weapon = if f.disarmed {
            "fists"
        } else if f.def.id == "tamotsu" {
            "kodachi"
        } else {
            f.def.weapon
        };
        let fists = weapon == "fists";
        let stance = Stance::at(f, self.posture.breath_tick);
        let scale = stance.scale;
        let calm = Key {
            shift: stance.shift,
            drop: stance.drop,
            lean: stance.lean,
            twist: stance.twist,
            tilt: stance.tilt,
            head: stance.head,
            feet: stance.feet.into(),
            lift: stance.lift.into(),
            wh: stance.right.into(),
            oh: stance.left.into(),
            ..JUMP
        };
        let (crouch, jump) = if fists {
            (FIST_CROUCH, FIST_JUMP)
        } else {
            (CROUCH.over_blade1(weapon), JUMP.over_blade1(weapon))
        };
        // Body hand goals only. The app still owns the displayed prop and its
        // sockets. Match the frozen body hilt here (not the native mount fit).
        let saya = if f.def.id == "tamotsu" {
            None
        } else if f.def.id == "rensei" && !f.disarmed {
            Some((Vec3::new(0.205, 0.018, 0.027), 0.849))
        } else {
            saya_fit(weapon, f.def.id)
        };
        let hand_at = |offset: Vec3, shift: f32, floor_adjust: f32| {
            let hip = self.bind_worlds[ix["Hips"]].w_axis.truncate();
            let chest = self.bind_worlds[ix["Spine2"]].w_axis.truncate();
            Vec3::new(
                (hip.z + offset.z + shift * scale * 0.73) / (scale * 0.86),
                (hip.y + offset.y - chest.y + floor_adjust) / scale + 1.24,
                ((hip.x + offset.x) / scale).clamp(-0.48, 0.48),
            )
        };
        // live-fighter.js:112–116: the stance crouch hilt adds the floor-
        // relative rest pelvis, but draw and non-crouch keys use Hips.position.
        // The difference is zero on floor-origin rigs, not on hip-origin rigs.
        let floor_adjust = if mode == LocalPosture::Crouch {
            0.
        } else {
            snap.floor
        };
        let hilt = saya.map(|(pos, _)| {
            (
                hand_at(pos * scale + Vec3::new(-0.03, 0.01, 0.02), 0., floor_adjust),
                hand_at(
                    pos * scale + Vec3::new(0.02, -0.05, -0.08),
                    0.,
                    floor_adjust,
                ),
            )
        });
        let stance_key = |bank: Key, weight| {
            // Animator::stance applies sheathed rest, fitted hands and fighter
            // flavour as successive sparse edits, not one combined edit.
            let stowed = hilt.map(|_| (Vec3::new(-0.04, 0.99, 0.15), Vec3::new(0.03, 0.96, 0.19)));
            let mut p = bank.mix(weapon_stance(bank, weapon, stowed), weight);
            if let Some((wh, oh)) = hilt {
                p.wh = p.wh.lerp(wh, weight);
                p.oh = p.oh.lerp(oh, weight);
            }
            p.mix(flavour(p, f), weight)
        };
        let crouch_base = || stance_key(crouch, 0.4);
        let air_base = || air_home(jump, calm, f, scale, fists);
        let mut riser = 0.;
        let mut p = match mode {
            LocalPosture::Crouch => crouch_breath(crouch_base(), f, self.posture.breath_tick),
            LocalPosture::Air => air_home(stance_key(jump, 0.5), calm, f, scale, fists),
            LocalPosture::CrouchLight | LocalPosture::CrouchMedium => {
                let m = f.move_.as_ref().unwrap();
                let home = crouch_base();
                let hit = if fists {
                    FIST_CR_LIGHT
                } else if matches!(weapon, "yari" | "bo") {
                    Key {
                        wh: Vec3::new(0.55, 0.70, 0.),
                        weapon: Vec2::new(92., 0.),
                        ..CR_LIGHT
                    }
                } else {
                    CR_LIGHT.over_blade1(weapon)
                };
                if f.disarmed {
                    disarmed_fallback(home, m, clock)
                } else {
                    let load = if mode == LocalPosture::CrouchLight {
                        home.mix(hit, -0.3)
                    } else {
                        Key {
                            lean: crouch.lean - 6.,
                            wh: crouch.wh + Vec3::new(-0.08, 0.04, 0.),
                            ..crouch
                        }
                    };
                    strike(home, load, hit, m, clock)
                }
            }
            LocalPosture::JumpLight | LocalPosture::JumpKick => {
                let m = f.move_.as_ref().unwrap();
                let home = air_base();
                if mode == LocalPosture::JumpKick {
                    let hit = if fists {
                        FIST_KICK
                    } else {
                        KICK.over_blade1(weapon)
                    };
                    strike(home, home.mix(hit, -0.3), hit, m, clock)
                } else {
                    let hit = if fists {
                        FIST_J_ATTACK
                    } else {
                        J_ATTACK.over_blade1(weapon)
                    };
                    if f.disarmed {
                        disarmed_fallback(home, m, clock)
                    } else {
                        strike(home, jump, hit, m, clock)
                    }
                }
            }
            LocalPosture::RisingMid => {
                let (key, weight) = rising_mid(calm, f.move_.as_ref().unwrap(), clock, weapon);
                riser = weight;
                key
            }
        };
        if let Some((pos, withdrawal)) =
            saya.filter(|_| !mode.stance() && mode != LocalPosture::JumpKick)
        {
            // Animator::attack/sayaLine. This drives only the skeleton's hand.
            let m = f.move_.as_ref().unwrap();
            let s = m.startup.max(1.);
            let back = ((m.total - clock) / (m.recovery * 0.58).max(1.)).clamp(0., 1.);
            let (u, weight) = if back < 1. {
                (back as f32, 1. - smooth((back - 0.55) / 0.45))
            } else {
                (
                    ease_out(clock / (s * 0.55), 1.6),
                    1. - smooth((clock / s - 0.6) / 0.3),
                )
            };
            let axis = Quat::from_rotation_x(-2.10) * -Vec3::Y;
            p.wh = p.wh.lerp(
                hand_at(
                    (pos + axis * (withdrawal * 1.08 * u)) * scale,
                    p.shift,
                    snap.floor,
                ),
                weight,
            );
        }
        let mut body = p.stance(scale);
        if riser != 0. {
            body.offsets = [
                Vec3::X * 0.03 * scale * riser,
                Vec3::NEG_X * 0.03 * scale * riser,
            ];
            body.head_yaw += (2. - body.head_yaw) * riser;
        }
        self.retarget(f, snap, ix, out, &body, false);
        if fists {
            for name in ["LeftHand", "RightHand"] {
                if let Some(&i) = ix.get(name) {
                    let q = out[i].rotation;
                    let t =
                        (38f32.to_radians() / q.angle_between(Quat::IDENTITY).max(1e-4)).min(1.);
                    out[i].rotation = Quat::IDENTITY.slerp(q, t);
                }
            }
            // animateBase's .45-per-tick fist envelope: crouch keeps the
            // closed guard, while ordinary flight progressively opens it.
            let open = 0.55_f32.powi(i32::from(self.posture.age));
            let grip = if mode == LocalPosture::Air {
                open
            } else {
                1. - open
            };
            curl_hands(ix, &snap.rest, out, [grip; 2]);
        } else {
            let primary = match f
                .move_
                .as_ref()
                .filter(|_| !mode.stance() && mode != LocalPosture::JumpKick)
            {
                Some(m) if saya.is_some() => {
                    let draw_end = if mode == LocalPosture::RisingMid {
                        (m.startup * 0.4).round()
                    } else {
                        m.startup * 0.8
                    };
                    let drawn = smooth(
                        (f.mf / draw_end.max(1.))
                            .min((m.total - f.mf) / (m.recovery * 0.58).max(1.)),
                    );
                    smooth((f64::from(drawn) - 0.55) / 0.45)
                }
                _ if saya.is_some() => 0.,
                _ => 1.,
            };
            let support = if matches!(f.def.id, "gendo" | "katsuo" | "sachiko") {
                1.
            } else {
                0.20
            };
            curl_hands(ix, &snap.rest, out, [primary, support]);
        }
        if fade < 1. {
            for (to, from) in out.iter_mut().zip(&self.posture.entry) {
                *to = blend_transform(from, to, fade.into());
            }
        }
        if mode == LocalPosture::JumpKick {
            self.air_kick(f, snap, ix, out);
        }
    }

    fn air_kick(&mut self, f: &Fighter, snap: &RigSnapshot, ix: &Index, out: &mut [Transform]) {
        // humanoid-playback.js:605,790–835. Use the same #422 sample phase
        // and envelope, but retain the actor's entry guard and sim-owned Y.
        let m = f.move_.as_ref().unwrap();
        let contact = m.startup + 1.;
        let phase = if f.mf <= contact {
            0.541 * f.mf / contact
        } else {
            0.541 + (1. - 0.541) * (f.mf - contact) / (m.total - contact).max(1.)
        }
        .clamp(0., 1.);
        let weight = smooth((f.mf / 3.).min((m.total - f.mf) / 5.));
        if self.posture.kick_guard.is_empty() {
            self.posture
                .kick_guard
                .extend(out.iter().map(|b| b.rotation));
        }
        if weight == 0. {
            return;
        }
        let base = out.to_vec();
        let bank = self.posture.kick.get_or_insert_with(|| {
            legacy_hit::Binding::from_records(
                ix,
                &self.bind_worlds,
                snap.pose_parent_rotation(&snap.rest, ix["Hips"]),
                [(
                    include_bytes!(concat!(env!("OUT_DIR"), "/hit-422.bin")),
                    include!(concat!(env!("OUT_DIR"), "/hit-422-duration.rs")),
                )],
            )
        });
        bank.sample(0, phase, weight, out);
        let return_to_guard = smoothstep(phase, 0.64, 1.) as f32;
        for (name, &i) in ix {
            if ["Hips", "Spine", "Neck", "Head", "Shoulder", "Arm", "Hand"]
                .iter()
                .any(|s| name.contains(s))
            {
                out[i].rotation =
                    self.posture.kick_guard[i].slerp(base[i].rotation, return_to_guard);
            }
        }
        let balance = (std::f64::consts::PI * phase).sin().powi(2) as f32;
        for (name, q) in [
            ("Spine", Quat::from_rotation_x(-0.10 * balance)),
            ("Spine1", Quat::from_rotation_z(-0.075 * balance)),
        ] {
            if let Some(&i) = ix.get(name) {
                out[i].rotation = (out[i].rotation * q).normalize();
            }
        }
    }
}
