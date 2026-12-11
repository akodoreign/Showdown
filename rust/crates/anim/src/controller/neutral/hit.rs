//! `Animator.hit`: author the weapon-aware pose key *before* solving the shared stance IK.
use super::*;
use crate::controller::HitRole;

#[derive(Default)]
pub(in crate::controller) struct HitHistory {
    count: u32,
    last: Option<Stance>,
    lag: f32,
    velocity: f32,
    gaze: f32,
}
impl Stance {
    pub(super) fn mix(mut self, b: Self, u: f32) -> Self {
        let mix = |x: f32, y: f32| x + (y - x) * u;
        macro_rules! fields {($($f:ident),+) => {$(self.$f=mix(self.$f,b.$f);)+};}
        fields!(lean, twist, drop, shift, head, head_yaw, tilt, px, gaze);
        for i in 0..2 {
            self.feet[i] = mix(self.feet[i], b.feet[i]);
            self.lift[i] = mix(self.lift[i], b.lift[i]);
        }
        for i in 0..3 {
            self.left[i] = mix(self.left[i], b.left[i]);
            self.right[i] = mix(self.right[i], b.right[i]);
        }
        self
    }
}
impl NeutralPose {
    pub(in crate::controller) fn hit_base(
        &mut self,
        f: &Fighter,
        role: HitRole,
        entering: bool,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        out: &mut [Transform],
    ) -> f32 {
        let mut base = Stance::at(f, self.ticks);
        // Sachiko's extra ready height only applies in idle/guard.
        if !f.disarmed && f.def.id == "sachiko" {
            base.drop -= 0.045;
        }
        if entering {
            self.hit.count += 1;
        }
        let h = &mut self.hit;
        let duration = (f.sf + f.stun + if f.sf == 0. { 1. } else { 0. }).max(4.);
        let strength = ((duration - 10.) / 20.).clamp(0., 1.);
        let level = if duration < 16. {
            0
        } else if duration < 24. {
            1
        } else {
            2
        };
        let mut target = base;
        match (role == HitRole::Low, level) {
            (true, 0) => {
                target.drop = -0.16;
                target.lean = 10.;
                target.head = 10.;
                target.head_yaw = 0.;
                target.feet = [-0.26, 0.16];
            }
            (true, 1) => {
                target.drop = -0.14;
                target.lean = 16.;
                target.head = 14.;
                target.head_yaw = 0.;
                target.feet[1] = 0.2;
                target.lift[1] = 0.28;
                target.left = [0.3, 0.92, 0.2];
            }
            (true, _) => {
                target.drop = -0.3;
                target.lean = 26.;
                target.head = 18.;
                target.head_yaw = 0.;
                target.feet = [-0.42, 0.3];
                target.lift[1] = 0.36;
                target.right = [0.2, 1.4, -0.3];
                target.left = [0.25, 1.42, 0.3];
            }
            (false, 0) => {
                target.head = -18.;
                target.head_yaw = 8.;
                target.lean = -6.;
                target.shift = -0.03;
                target.tilt = 3.;
            }
            (false, 1) => {
                if h.count % 3 == 2 {
                    target.shift = -0.08;
                    target.drop = -0.16;
                    target.lean = 24.;
                    target.twist = -8.;
                    target.head = 16.;
                    target.head_yaw = 6.;
                    target.tilt = 0.;
                    target.right = [0.12, 1.02, -0.12];
                    target.left = [0.2, 1., 0.18];
                    target.feet = [-0.3, 0.12];
                } else {
                    target.head = -22.;
                    target.head_yaw = 0.;
                    target.lean = -18.;
                    target.twist = -16.;
                    target.shift = -0.09;
                    target.drop = -0.06;
                    target.feet[1] = 0.1;
                }
                if f.disarmed || f.def.weapon == "fists" {
                    let mut fist = target;
                    fist.right = [0.18, 1.60, -0.32];
                    fist.left = [0.09, 1.27, 0.43];
                    fist.feet[1] = -0.06;
                    fist.lift[1] = 0.26;
                    fist.tilt = -8.;
                    fist.twist = -18.;
                    target = target.mix(fist, 0.8);
                }
            }
            (false, _) => {
                target.lean = -30.;
                target.twist = -26.;
                target.head = -28.;
                target.head_yaw = 0.;
                target.shift = -0.15;
                target.drop = -0.08;
                target.right = [0.05, 1.46, -0.32];
                target.left = [0.1, 1.46, 0.34];
                target.feet[1] = 0.;
                target.lift[1] = 0.22;
            }
        }
        let t = f.sf / duration;
        let peak = 0.9 + 0.35 * strength;
        let k = if t < 0.12 {
            1. - (1. - t / 0.12).powi(3)
        } else {
            1. - 0.7 * smoothstep(t, 0.12, 1.)
        };
        let mut p = base.mix(target, (peak * k) as f32);
        p.px = -((if role == HitRole::Low { 0.04 } else { 0.1 })
            * (0.4 + strength)
            * (1. - smoothstep(t, 0., 1.))) as f32;
        let prev = h.last.unwrap_or(base);
        if entering && f.sf == 0. {
            p = prev.mix(p, 0.5);
        }
        h.velocity +=
            -h.lag * 0.25 - h.velocity * 0.35 - (p.lean - prev.lean).clamp(-12., 12.) * 0.35;
        h.lag = (h.lag + h.velocity).clamp(-9., 9.);
        p.head = (p.head + h.lag).clamp(-35., 35.);
        h.gaze *= 0.8;
        p.gaze = h.gaze;
        h.last = Some(p);
        self.retarget(f, snap, ix, out, &p, false);
        p.px
    }
    pub(in crate::controller) fn remember_calm(&mut self, f: &Fighter) {
        let p = Stance::at(f, self.ticks);
        self.hit.last = Some(p);
        self.hit.gaze += 0.2 * (1. - self.hit.gaze);
        self.hit.velocity = 0.;
        self.hit.lag = 0.;
    }
}
