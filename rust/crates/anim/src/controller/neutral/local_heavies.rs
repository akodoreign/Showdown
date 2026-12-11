//! Frozen JS crHeavy/jHeavy body keys. Timing is from the move, not a donor
//! or render clock. All goals are attacker-local; mounts are owned by the app.
use super::*;
use glam::Vec2;
use rokugan_sim::fighter::{Move, State};

// Share the original posture keys and timing with the light-family routes.
#[path = "local_posture.rs"]
mod local_posture;
pub(in crate::controller) use local_posture::{LocalPosture, PosturePlayback};

type Index = HashMap<String, usize>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::controller) enum LocalHeavy {
    Crouch,
    Air,
}

impl LocalHeavy {
    pub(in crate::controller) fn select(f: &Fighter) -> Option<Self> {
        let m = f
            .move_
            .as_ref()
            .filter(|m| f.state == State::Attack && m.normal)?;
        match m.name {
            "crHeavy" if m.crouch && f.grounded() => Some(Self::Crouch),
            // Keep the tagged source through recovery if the last air tick lands.
            "jHeavy" if m.air => Some(Self::Air),
            _ => None,
        }
    }

    pub(in crate::controller) fn key(self) -> &'static str {
        match self {
            Self::Crouch => "attack:crHeavy",
            Self::Air => "attack:jHeavy",
        }
    }
}

// The subset of showdown-rig.json used by these four keys. Hands are
// [forward, height, anatomical X]; feet are [left, right]. The armed classes
// share these keys except for the blade1 offhand. weapon is [wa, wy] in degrees.
#[derive(Clone, Copy)]
struct Key {
    shift: f32,
    drop: f32,
    lean: f32,
    twist: f32,
    tilt: f32,
    head: f32,
    feet: Vec2,
    lift: Vec2,
    wh: Vec3,
    oh: Vec3,
    weapon: Vec2,
}

const CROUCH: Key = Key {
    shift: 0.,
    drop: -0.40,
    lean: 16.,
    twist: -10.,
    tilt: 0.,
    head: 0.,
    feet: Vec2::new(-0.28, 0.30),
    lift: Vec2::splat(0.05),
    wh: Vec3::new(0.38, 0.82, -0.02),
    oh: Vec3::new(0.10, 1.08, 0.22),
    weapon: Vec2::new(65., 0.),
};
const CR_HEAVY: Key = Key {
    drop: -0.45,
    lean: 25.,
    twist: -15.,
    feet: Vec2::new(-0.30, 0.45),
    wh: Vec3::new(0.62, 0.42, 0.02),
    weapon: Vec2::new(100., -20.),
    ..CROUCH
};
const JUMP: Key = Key {
    drop: -0.06,
    lean: 5.,
    twist: -15.,
    feet: Vec2::new(-0.12, 0.22),
    lift: Vec2::new(0.45, 0.50),
    wh: Vec3::new(0.30, 1.25, -0.02),
    weapon: Vec2::new(30., 0.),
    ..CROUCH
};
const J_ATTACK: Key = Key {
    lean: 20.,
    wh: Vec3::new(0.55, 0.85, 0.),
    weapon: Vec2::new(145., 0.),
    ..JUMP
};
const FIST_CROUCH: Key = Key {
    twist: -20.,
    wh: Vec3::new(0.35, 0.90, -0.08),
    oh: Vec3::new(0.42, 1.00, 0.12),
    ..CROUCH
};
const FIST_JUMP: Key = Key {
    drop: 0.,
    lean: 8.,
    twist: -20.,
    wh: Vec3::new(0.32, 1.25, -0.10),
    oh: Vec3::new(0.42, 1.35, 0.12),
    ..JUMP
};
const FIST_J_ATTACK: Key = Key {
    drop: -0.10,
    lean: 22.,
    wh: Vec3::new(0.65, 0.95, 0.),
    oh: Vec3::new(0.62, 1., 0.12),
    ..FIST_JUMP
};
const CLUB_CR_HEAVY: Key = Key {
    drop: -0.42,
    lean: 26.,
    twist: 20.,
    wh: Vec3::new(0.56, 0.58, 0.10),
    weapon: Vec2::new(118., -40.),
    feet: Vec2::new(-0.36, 0.50),
    ..CR_HEAVY
};

impl Key {
    fn mix(self, b: Self, w: f32) -> Self {
        let lerp = |a, b| a + (b - a) * w;
        Self {
            shift: lerp(self.shift, b.shift),
            drop: lerp(self.drop, b.drop),
            lean: lerp(self.lean, b.lean),
            twist: lerp(self.twist, b.twist),
            tilt: lerp(self.tilt, b.tilt),
            head: lerp(self.head, b.head),
            feet: self.feet.lerp(b.feet, w),
            lift: self.lift.lerp(b.lift, w),
            wh: self.wh.lerp(b.wh, w),
            oh: self.oh.lerp(b.oh, w),
            weapon: self.weapon.lerp(b.weapon, w),
        }
    }

    fn stance(self, scale: f32) -> Stance {
        Stance {
            offsets: [Vec3::ZERO; 2],
            lift: self
                .lift
                .clamp(Vec2::splat(0.05), Vec2::splat(0.95))
                .to_array(),
            head_yaw: 12.,
            gaze: 1.,
            px: 0.,
            scale,
            drop: self.drop.clamp(-0.62, 0.30),
            lean: self.lean,
            twist: self.twist,
            tilt: self.tilt,
            shift: self.shift,
            head: self.head,
            feet: self.feet.to_array(),
            right: self.wh.to_array(),
            left: self.oh.to_array(),
        }
    }

    fn over_blade1(mut self, weapon: &str) -> Self {
        if matches!(weapon, "kodachi" | "tanto") {
            self.oh = Vec3::new(0.12, 1.12, 0.24);
        }
        self
    }

    fn shaft(self) -> Vec3 {
        // fighter-pose.js::weaponRotation, then fromAuthor swaps X and Z.
        let d = yaw(self.weapon.y) * Quat::from_rotation_z(-self.weapon.x.to_radians()) * Vec3::Y;
        Vec3::new(d.z, d.y, d.x)
    }
}

fn smooth(t: f64) -> f32 {
    smoothstep(t, 0., 1.) as f32
}
fn ease_out(t: f64, exp: f64) -> f32 {
    (1. - (1. - t.clamp(0., 1.)).powf(exp)) as f32
}

// animator.js::attackPose. These are ordinary normals, NOT m.heavy: use
// the small coil, 10% follow-through and 20%-of-recovery hold.
fn strike(home: Key, load: Key, hit: Key, m: &Move, mf: f64) -> Key {
    let s = m.startup;
    let a = m.active.max(1.);
    let snap = (s * 0.3).round().clamp(1., 3.);
    let coil = s - snap;
    let through = load.mix(hit, 1.10);
    if mf <= coil {
        let u = (mf / coil.max(1.)).clamp(0., 1.);
        home.mix(
            load,
            smooth(u) + (0.07 * (std::f64::consts::PI * u).sin() * u * u) as f32,
        )
    } else if mf <= s + 1. {
        load.mix(hit, ease_out((mf - coil) / (snap + 1.), 2.2))
    } else if mf <= s + a {
        hit.mix(through, ease_out((mf - s) / a, 2.))
    } else {
        let hold = (m.recovery * 0.2).round();
        through.mix(
            home,
            smooth((mf - s - a - hold) / (m.recovery - hold - 2.).max(3.)),
        )
    }
}

fn uppercut(home: Key, m: &Move, mf: f64) -> Key {
    // unarmed-strikes.js::rightUppercut. Feet and the free hand retain home.
    let load = Key {
        wh: Vec3::new(0.12, 1.05, -0.22),
        twist: -20.,
        drop: (home.drop - 0.04).min(-0.27),
        lean: 12.,
        ..home
    };
    let hit = Key {
        wh: Vec3::new(0.44, 1.76, -0.03),
        twist: 29.,
        drop: (home.drop + 0.15).min(-0.08),
        shift: 0.09,
        ..home
    };
    let contact = m.startup + 1.;
    let coil = (contact * 0.51).floor().max(1.);
    if mf < coil {
        home.mix(load, smooth(mf / coil))
    } else if mf <= contact {
        load.mix(hit, smooth((mf - coil) / (contact - coil).max(1.)))
    } else {
        hit.mix(home, smooth((mf - contact) / (m.total - contact).max(1.)))
    }
}

fn air_home(mut p: Key, calm: Key, f: &Fighter, scale: f32, fists: bool) -> Key {
    if f.grounded() {
        return calm;
    }
    // animator.js::air. vy is already metres/tick, not metres/second.
    let rise = (f.vy / (10.4 / 60.)).clamp(-1.2, 1.);
    let k = smooth(if rise > 0. {
        1. - rise
    } else {
        1. + rise * 0.65
    });
    p.lift = Vec2::new(0.12 + 0.55 * k, 0.14 + 0.60 * k);
    p.feet = Vec2::new(-0.16 + 0.12 * k, 0.14 + 0.12 * k);
    p.drop -= 0.02 + 0.10 * k;
    p.lean += 4. + 12. * k;
    p.head += 4. * k;
    let float = 0.05 * -rise.min(0.) as f32;
    p.wh.y += 0.06 * (1. - k) + float;
    p.oh.y += float;
    if fists {
        let u = smooth((rise + 0.22) / 0.44);
        let y = 1.12 + 0.30 * (1. + rise.min(0.) as f32) + u * (0.40 * rise.max(0.) as f32 - 0.02);
        let z = 0.43 - 0.13 * u;
        let x = 0.25 + 0.17 * u;
        p.wh = p.wh.lerp(Vec3::new(x, y, -z), 0.85);
        p.oh = p.oh.lerp(Vec3::new(x, y, z), 0.85);
    }
    if f.vy <= 0. {
        p = p.mix(calm, 1. - smooth(f.y / (1.05 * f64::from(scale))));
    }
    p
}

// The blade and saya are unchanged. These are the stock local hilt and
// withdrawal stations used by the body sampler (live-fighter.js::nativeSayaFit).
pub(super) fn saya_fit(weapon: &str, id: &str) -> Option<(Vec3, f32)> {
    if !matches!(weapon, "katana" | "kodachi" | "tanto") {
        return None;
    }
    Some(match id {
        "mitsue" => (Vec3::new(0.225, 0.035, 0.074), 0.326),
        "chihaya" => (Vec3::new(0.193, 0.045, 0.077), 0.495),
        "sayo" => (Vec3::new(0.181, 0.045, 0.100), 0.849),
        "rensei" => (Vec3::new(0.186, 0.018, 0.173), 0.849), // native mount fit
        _ => (Vec3::new(0.205, 0.018, 0.027), 0.849),
    })
}

fn crouch_home(bank: Key, f: &Fighter, weapon: &str, hilt: Option<(Vec3, Vec3)>) -> Key {
    // Animator::stance(key('crouch'), .4): sparse weapon edits, then flavour.
    bank.mix(flavour(weapon_stance(bank, weapon, hilt), f), 0.4)
}

fn weapon_stance(bank: Key, weapon: &str, hilt: Option<(Vec3, Vec3)>) -> Key {
    if let Some((wh, oh)) = hilt {
        Key {
            drop: -0.13,
            lean: 12.,
            twist: -12.,
            feet: Vec2::new(-0.34, 0.30),
            wh,
            oh,
            ..bank
        }
    } else {
        match weapon {
            "fists" => Key {
                drop: -0.10,
                lean: 8.,
                wh: Vec3::new(0.24, 1.49, -0.18),
                oh: Vec3::new(0.31, 1.53, 0.16),
                ..bank
            },
            "tetsubo" => Key {
                drop: -0.12,
                lean: 9.,
                twist: -18.,
                feet: Vec2::new(-0.30, 0.30),
                wh: Vec3::new(0.14, 1.36, -0.22),
                weapon: Vec2::new(-34., 0.),
                ..bank
            },
            "nodachi" => Key {
                drop: -0.08,
                lean: 4.,
                twist: -20.,
                feet: Vec2::new(-0.28, 0.26),
                wh: Vec3::new(0.16, 1.36, -0.10),
                weapon: Vec2::new(14., 0.),
                ..bank
            },
            "yari" => Key {
                drop: -0.10,
                lean: 8.,
                feet: Vec2::new(-0.32, 0.30),
                wh: Vec3::new(0.22, 1.03, -0.05),
                ..bank
            },
            "bo" => Key {
                drop: -0.08,
                lean: 7.,
                feet: Vec2::new(-0.28, 0.26),
                ..bank
            },
            "kodachi" => Key {
                drop: -0.12,
                lean: 14.,
                twist: -10.,
                feet: Vec2::new(-0.30, 0.28),
                wh: Vec3::new(0.36, 1.08, -0.06),
                oh: Vec3::new(0.26, 1.22, 0.18),
                weapon: Vec2::new(70., 0.),
                ..bank
            },
            _ => bank,
        }
    }
}

fn flavour(p: Key, f: &Fighter) -> Key {
    if !f.disarmed || f.def.weapon == "fists" {
        match f.def.id {
            "yosai" => Key {
                drop: -0.14,
                lean: 4.,
                twist: -26.,
                wh: Vec3::new(0.12, 1.08, -0.12),
                oh: Vec3::new(0.36, 1.30, 0.12),
                ..p
            },
            "akuro" => Key {
                drop: -0.08,
                lean: 14.,
                twist: -24.,
                wh: Vec3::new(0.36, 1.30, -0.10),
                oh: Vec3::new(0.48, 1.42, 0.10),
                ..p
            },
            "shogen" => Key {
                drop: -0.08,
                lean: 8.,
                ..p
            },
            "gendo" => Key {
                wh: Vec3::new(0.26, 1.04, -0.10),
                oh: Vec3::new(0.38, 1.16, 0.20),
                weapon: Vec2::new(96., 0.),
                ..p
            },
            "natsuko" => Key { lean: 10., ..p },
            "sayo" => Key {
                drop: -0.16,
                lean: 15.,
                ..p
            },
            "mitsue" => Key {
                drop: -0.20,
                lean: 22.,
                ..p
            },
            "chihaya" => Key {
                drop: -0.14,
                lean: 12.,
                twist: -6.,
                ..p
            },
            _ => p,
        }
    } else {
        p
    }
}

impl NeutralPose {
    pub(in crate::controller) fn local_heavy(
        &self,
        mode: LocalHeavy,
        f: &Fighter,
        snap: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
    ) {
        let m = f.move_.as_ref().unwrap();
        let weapon = if f.disarmed {
            "fists"
        } else if f.def.id == "tamotsu" {
            "kodachi"
        } else {
            f.def.weapon
        };
        let fists = weapon == "fists";
        let stance = Stance::at(f, self.ticks);
        let scale = stance.scale;
        // Translate from a fitted station relative to the bind hip into the
        // same hand-goal units as the body keys. No prop pose is written here.
        let hand_at = |offset: Vec3, shift: f32| {
            let hip = self.bind_worlds[ix["Hips"]].w_axis.truncate();
            let chest = self.bind_worlds[ix["Spine2"]].w_axis.truncate();
            Vec3::new(
                (hip.z + offset.z + shift * scale * 0.73) / (scale * 0.86),
                (hip.y + offset.y - chest.y) / scale + 1.24,
                ((hip.x + offset.x) / scale).clamp(-0.48, 0.48),
            )
        };
        let saya = if f.def.id == "tamotsu" {
            None
        } else {
            saya_fit(weapon, f.def.id)
        };
        let mut p = match mode {
            LocalHeavy::Crouch => {
                let bank = if fists {
                    FIST_CROUCH
                } else {
                    CROUCH.over_blade1(weapon)
                };
                let hilt = saya.map(|(pos, _)| {
                    (
                        hand_at(pos * scale + Vec3::new(-0.03, 0.01, 0.02), 0.),
                        hand_at(pos * scale + Vec3::new(0.02, -0.05, -0.08), 0.),
                    )
                });
                let home = crouch_home(bank, f, weapon, hilt);
                if fists {
                    uppercut(home, m, f.mf)
                } else {
                    let load = Key {
                        lean: bank.lean - 6.,
                        wh: bank.wh + Vec3::new(-0.08, 0.04, 0.),
                        ..bank
                    };
                    let hit = if weapon == "tetsubo" {
                        CLUB_CR_HEAVY
                    } else {
                        CR_HEAVY.over_blade1(weapon)
                    };
                    strike(home, load, hit, m, f.mf)
                }
            }
            LocalHeavy::Air => {
                let calm = Key {
                    shift: stance.shift,
                    drop: stance.drop,
                    lean: stance.lean,
                    twist: stance.twist,
                    tilt: stance.tilt,
                    head: stance.head,
                    feet: Vec2::from_array(stance.feet),
                    lift: Vec2::from_array(stance.lift),
                    wh: Vec3::from_array(stance.right),
                    oh: Vec3::from_array(stance.left),
                    ..JUMP
                };
                let (load, hit) = if fists {
                    (FIST_JUMP, FIST_J_ATTACK)
                } else {
                    (JUMP.over_blade1(weapon), J_ATTACK.over_blade1(weapon))
                };
                strike(air_home(load, calm, f, scale, fists), load, hit, m, f.mf)
            }
        };
        if let Some((hilt, withdrawal)) = saya {
            // animator.js::attack/sayaLine; app continues to blend the fitted
            // blade between its existing saya and wrist sockets independently.
            let s = m.startup.max(1.);
            let back = ((m.total - f.mf) / (m.recovery * 0.58).max(1.)).clamp(0., 1.);
            let (u, w) = if back < 1. {
                (back as f32, 1. - smooth((back - 0.55) / 0.45))
            } else {
                (
                    ease_out(f.mf / (s * 0.55), 1.6),
                    1. - smooth((f.mf / s - 0.6) / 0.3),
                )
            };
            let outward = Quat::from_rotation_x(-2.10) * -Vec3::Y;
            p.wh = p.wh.lerp(
                hand_at((hilt + outward * (withdrawal * 1.08 * u)) * scale, p.shift),
                w,
            );
        }
        self.retarget(f, snap, ix, out, &p.stance(scale), false);
        if fists {
            // Match the unarmed wrist bend cap instead of cocking it like a grip.
            for name in ["LeftHand", "RightHand"] {
                if let Some(&i) = ix.get(name) {
                    let q = out[i].rotation;
                    let t =
                        (38f32.to_radians() / q.angle_between(Quat::IDENTITY).max(1e-4)).min(1.);
                    out[i].rotation = Quat::IDENTITY.slerp(q, t);
                }
            }
            let curl = if mode == LocalHeavy::Air {
                1. - 0.55f32.powf(f.mf as f32 + 1.)
            } else {
                1.
            };
            curl_hands(ix, &snap.rest, out, [curl; 2]);
        } else {
            // Standard palm mounts use the anatomical wrist from the solve,
            // as in JS. For the club key, express its shaft angle in the
            // primary wrist only; do not derive the other hand from it.
            if weapon == "tetsubo" {
                self.orient_primary(snap, ix, out, p.shaft());
            }
            let support = if matches!(f.def.id, "gendo" | "katsuo" | "sachiko") {
                1.
            } else {
                0.20
            };
            let primary = if saya.is_some() {
                // JS mountNativeBlade curls during extract and opens on the
                // way back. The draw clock/socket remains app-owned.
                let drawn = smooth(
                    (f.mf / (m.startup * 0.8).max(1.))
                        .min((m.total - f.mf) / (m.recovery * 0.58).max(1.)),
                );
                smooth((f64::from(drawn) - 0.55) / 0.45)
            } else {
                1.
            };
            curl_hands(ix, &snap.rest, out, [primary, support]);
        }
    }

    fn orient_primary(
        &self,
        snap: &RigSnapshot,
        ix: &Index,
        out: &mut [Transform],
        direction: Vec3,
    ) {
        let [Some(&i), Some(&thumb), Some(&pinky), Some(&middle)] = [
            "RightHand",
            "RightHandThumb1",
            "RightHandPinky1",
            "RightHandMiddle1",
        ]
        .map(|n| ix.get(n)) else {
            return;
        };
        let pos = |i: usize| self.bind_worlds[i].w_axis.truncate();
        let Some(across) = (pos(thumb) - pos(pinky)).try_normalize() else {
            return;
        };
        let long = pos(middle) - pos(i);
        let current = snap.pose_parent_rotation(out, i) * out[i].rotation;
        let goal = frame(direction, current * long) * frame(across, long).inverse();
        set_rotation(snap, out, i, goal);
    }
}
