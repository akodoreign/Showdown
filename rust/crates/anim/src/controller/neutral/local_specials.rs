//! Stock special, super and riposte body playback. Frozen JS pose vectors
//! are resolved once into authored keys; only the fighter's move clock can
//! advance the envelope. Equipment and combat events stay with the sim/app.
use super::*;
use crate::controller::blend_transform;
use rokugan_sim::fighter::{Move, State};

mod body;
mod keys;

#[derive(Clone, Copy)]
struct Key {
    hip: [f32; 3],        // forward shift, drop, pitch
    torso: [f32; 3],      // lean, twist, tilt
    head: [f32; 2],       // pitch, yaw
    feet: [[f32; 3]; 2],  // anatomical L/R: forward, height, lateral
    hands: [[f32; 3]; 2], // main/free: forward, height, lateral
}

impl Key {
    fn mix(self, b: Self, weight: f32) -> Self {
        fn mix<const N: usize>(a: [f32; N], b: [f32; N], w: f32) -> [f32; N] {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * w)
        }
        Self {
            hip: mix(self.hip, b.hip, weight),
            torso: mix(self.torso, b.torso, weight),
            head: mix(self.head, b.head, weight),
            feet: std::array::from_fn(|i| mix(self.feet[i], b.feet[i], weight)),
            hands: std::array::from_fn(|i| mix(self.hands[i], b.hands[i], weight)),
        }
    }
}

struct Home {
    calm: [Key; 2],
    jump: Key,
    breath: f32,
}

#[derive(Clone, Copy)]
pub(in crate::controller) struct Route {
    pub source: &'static str,
    pub overlay: Option<&'static str>,
    wind: Key,
    strike: Key,
}

impl Route {
    pub fn select(f: &Fighter) -> Option<Self> {
        // This table is the stock roster contract, not a fallback for normals,
        // stolen specials, disarmed poses, or future unrelated gameplay rows.
        let m = f.move_.as_ref().filter(|m| {
            f.state == State::Attack
                && m.special
                && !m.normal
                && !f.disarmed
                && m.def.is_some()
                && m.borrowed_weapon.is_none()
        })?;
        let riposte = m.mv_type == Some("counter") && m.counter.is_none();
        keys::route(f.def.id, m.name, riposte)
    }

    fn bow(self) -> bool {
        self.source == "attack:horsearcher"
    }

    pub fn receipt(self, f: &Fighter) -> Tick {
        Tick {
            source: self.source,
            serial: f.move_serial,
            mf: f.mf.to_bits(),
            // A counter can relocate/turn without advancing pf, sf or mf.
            // Landing can change the air home while mf is clamped.
            spatial: [f.x, f.y, f.z, f.vy, f.facing].map(f64::to_bits),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::controller) struct Tick {
    source: &'static str,
    serial: u64,
    mf: u64,
    spatial: [u64; 5],
}

#[derive(Default)]
pub(in crate::controller) struct Playback {
    context: Option<(&'static str, u64)>,
    clock: Option<(f64, f64)>,
    age: u8,
    breath_tick: u32,
    entry: Vec<Transform>,
}

fn smooth(u: f64) -> f32 {
    smoothstep(u, 0., 1.) as f32
}
fn ease(u: f64, k: f64) -> f32 {
    (1. - (1. - u.clamp(0., 1.)).powf(k)) as f32
}

impl Home {
    // Animator::calm (85–105). phase belongs to fighter updates, not elapsed
    // wall seconds, so even the breathing component holds during flash/stop.
    fn calm(&self, ticks: u32, f: &Fighter, hilt: Option<body::Saya>) -> Key {
        let phase = f64::from(ticks) * std::f64::consts::TAU / 150. + f64::from(f.side) * 1.7;
        let sway = (f64::from(ticks) * std::f64::consts::TAU / 330. + f64::from(f.side) * 1.7).sin()
            as f32;
        let inhale = (0.5 - 0.5 * phase.cos()) as f32;
        let mut p = self.calm[0].mix(self.calm[1], inhale * 0.6);
        if let Some(h) = hilt {
            p.hands = h.resting_hands(p.hip[0]);
        }
        let b = self.breath;
        p.hip[1] -= 0.018 * inhale * b;
        p.torso[0] += (1.6 * inhale - 0.8) * b;
        p.hip[0] += 0.018 * sway * b;
        p.torso[1] += 2.2 * sway * b;
        p.torso[2] += 1.2 * sway * b;
        p.head[0] -= 1.8 * (phase - 0.7).sin() as f32 * b;
        p.hands[0][1] += 0.012 * (phase - 0.4).sin() as f32 * b;
        p.hands[1][1] += 0.010 * (phase - 0.55).sin() as f32 * b;
        p
    }

    // Animator::air (134–156). Sim already owns ascent, descent, and landing.
    fn air(&self, f: &Fighter, calm: Key, scale: f32) -> Key {
        let mut p = self.jump;
        let rise = (f.vy / (10.4 / 60.)).clamp(-1.2, 1.);
        let k = smooth(if rise > 0. {
            1. - rise
        } else {
            1. + rise * 0.65
        });
        p.feet[0][0] = -0.16 + 0.12 * k;
        p.feet[0][1] = 0.12 + 0.55 * k;
        p.feet[1][0] = 0.14 + 0.12 * k;
        p.feet[1][1] = 0.14 + 0.60 * k;
        p.hip[1] -= 0.02 + 0.10 * k;
        p.torso[0] += 4. + 12. * k;
        p.head[0] += 4. * k;
        let float = 0.05 * -rise.min(0.) as f32;
        p.hands[0][1] += 0.06 * (1. - k) + float;
        p.hands[1][1] += float;
        if f.def.weapon == "fists" {
            let u = smooth((rise + 0.22) / 0.44);
            let y =
                1.12 + 0.30 * (1. + rise.min(0.) as f32) + u * (0.40 * rise.max(0.) as f32 - 0.02);
            let z = 0.43 - 0.13 * u;
            let x = 0.25 + 0.17 * u;
            for (hand, target) in p
                .hands
                .iter_mut()
                .zip([Vec3::new(x, y, -z), Vec3::new(x, y, z)])
            {
                *hand = Vec3::from_array(*hand).lerp(target, 0.85).to_array();
            }
        }
        if f.vy <= 0. {
            p.mix(calm, 1. - smooth(f.y / (1.05 * f64::from(scale))))
        } else {
            p
        }
    }
}

// Animator::attackPose (183–239). The snap pose is at S+1 even when the
// simulator emits a projectile/buff at S. The saw does not use hitInterval;
// that field governs combat and the separately mapped pincers donor marker.
fn sample(route: Route, m: &Move, mf: f64, home: Key, grounded: bool) -> Key {
    let Route { wind, strike, .. } = route;
    let (s, a, r) = (m.startup, m.active.max(1.), m.recovery);
    if let Some([_, until]) = m.counter {
        if mf <= until {
            let u = (mf / s.max(3.)).clamp(0., 1.);
            return home.mix(
                wind,
                ease(u, 3.) + (0.1 * (std::f64::consts::PI * u).sin() * u) as f32,
            );
        }
        return wind.mix(home, smooth((mf - until) / (m.total - until).max(4.)));
    }
    if route.bow() {
        return kyudo(home, wind, strike, m, mf);
    }
    let big = m.super_move || m.mv_type != Some("projectile");
    let snap = (s * 0.3).round().clamp(1., 3.);
    let coil = s - snap;
    if mf <= coil {
        let u = (mf / coil.max(1.)).clamp(0., 1.);
        let overshoot = if big { 0.14 } else { 0.07 };
        return home.mix(
            wind,
            smooth(u) + (overshoot * (std::f64::consts::PI * u).sin() * u * u) as f32,
        );
    }
    if mf <= s + 1. {
        return wind.mix(strike, ease((mf - coil) / (snap + 1.), 2.2));
    }
    let ft = if m.super_move {
        0.20
    } else if big {
        0.16
    } else {
        0.10
    };
    let through = wind.mix(strike, 1. + ft);
    if mf <= s + a {
        let pose = strike.mix(through, ease((mf - s) / a, 2.));
        if m.mv_type == Some("rush") && m.hits > 2. {
            let wave = (0.5 - 0.5 * ((mf - s - 1.) * std::f64::consts::PI / 4.).cos()) as f32;
            return pose.mix(wind, wave * 0.75 * (1. - smooth((mf - (s + a - 5.)) / 5.)));
        }
        return pose;
    }
    // Leap uses the normal envelope (including its terminal air hold). Only
    // an airborne rising move returns to jump directly from the strike key.
    if m.rise.is_some() && !grounded {
        return strike.mix(home, smooth((mf - s - a) / 8.));
    }
    let hold = (r * if big { 0.3 } else { 0.2 }).round();
    through.mix(home, smooth((mf - s - a - hold) / (r - hold - 2.).max(3.)))
}

fn kyudo(home: Key, raise: Key, full: Key, m: &Move, mf: f64) -> Key {
    let s = m.startup;
    let r1 = (s * 0.4).round().max(2.);
    if mf <= r1 {
        return home.mix(raise, smooth(mf / r1));
    }
    if mf <= s {
        return raise.mix(full, smooth((mf - r1) / (s - r1).max(1.)));
    }
    let mut release = full;
    release.hands[1] = [-0.3, 1.42, 0.3];
    release.torso[0] = 4.;
    release.head = [-4., 20.];
    let k = mf - s;
    if k <= 3. {
        return full.mix(release, ease(k / 3., 3.));
    }
    let hold = (m.recovery * 0.30).round();
    release.mix(
        home,
        smooth((k - 3. - hold) / (m.active + m.recovery - 3. - hold - 2.).max(3.)),
    )
}

impl NeutralPose {
    pub(in crate::controller) fn local_special(
        &mut self,
        route: Route,
        f: &Fighter,
        previous: Option<&PoseFrame>,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
    ) {
        let m = f.move_.as_ref().unwrap();
        let key = (m.name, f.move_serial);
        let clocks = (f.sf, f.mf);
        if self.special.context != Some(key) {
            self.special.context = Some(key);
            self.special.age = 1;
            self.special.breath_tick = self.ticks;
            self.special.entry.clear();
            if let Some(p) = previous {
                self.special.entry.extend_from_slice(&p.bones);
            }
        } else if self.special.clock != Some(clocks) {
            self.special.age = self.special.age.saturating_add(1);
            self.special.breath_tick = self.special.breath_tick.saturating_add(1);
        }
        self.special.clock = Some(clocks);
        let scale = data::standing_height(f.def.id) as f32 / 1.78;
        let hilt = body::Saya::at(f, &self.bind_worlds, ix, scale);
        let bank = keys::home(f.def.id, route.bow());
        let calm = bank.calm(self.special.breath_tick, f, hilt);
        let grounded = f.grounded();
        let home = if grounded {
            calm
        } else {
            bank.air(f, calm, scale)
        };
        let mut p = sample(route, m, f.mf, home, grounded);
        if let Some(h) = hilt {
            h.draw(&mut p, m, f.mf);
        }
        if route.bow() {
            // tamotsu-visual.js:15–21 fits only the two hand targets.
            let pull = (smoothstep(f.mf, m.startup * 0.28, m.startup - 1.)
                * (1. - smoothstep(f.mf, m.startup + 3., m.total - 1.)))
                as f32;
            p.hands[0][0] += 0.30 * pull;
            p.hands[0][2] -= 0.22 * pull;
            p.hands[1][0] -= 0.45 * pull;
            p.hands[1][2] += 0.18 * pull;
        }
        self.retarget_special(f, p, scale, route.bow(), snap, ix, out);
        let fade = smooth(f64::from(self.special.age) / 3.);
        if fade < 1. {
            for (to, from) in out.iter_mut().zip(&self.special.entry) {
                *to = blend_transform(from, to, f64::from(fade));
            }
        }
    }

    pub(in crate::controller) fn special_overlay(
        &self,
        route: Route,
        clip: &MotionClip,
        t: f32,
        weight: f64,
        lead: Option<&(std::sync::Arc<MotionClip>, f32, f64)>,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
    ) {
        if !route.bow() {
            if weight > 0. {
                sample_upper(
                    clip,
                    f64::from(t),
                    0.,
                    weight,
                    None,
                    UpperMask::All,
                    ix,
                    out,
                );
            }
            return;
        }
        // The bow donor mixes from the last non-shot upper guard (JS 937–938,
        // 983–995), never from a full-body record. The pinned optional lead
        // is absent; if supplied, it is also restricted to the same mask.
        let mut shot = out.to_vec();
        sample_upper(
            clip,
            f64::from(t),
            0.,
            1.,
            None,
            UpperMask::All,
            ix,
            &mut shot,
        );
        if let Some((lead, lt, lw)) = lead {
            sample_upper(
                lead,
                f64::from(*lt),
                0.,
                *lw,
                None,
                UpperMask::All,
                ix,
                &mut shot,
            );
        }
        for (i, to) in out
            .iter_mut()
            .enumerate()
            .filter(|(i, _)| snap.upper_mask[*i])
        {
            let guard = self
                .special
                .entry
                .get(i)
                .map_or(to.rotation, |p| p.rotation);
            to.rotation = blend_quat(guard, shot[i].rotation, weight);
        }
    }
}
