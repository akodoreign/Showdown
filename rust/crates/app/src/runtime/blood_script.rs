//! Fixed-tick presentation snapshot of the sim-owned Blood Script shot.

use glam::Vec3;
use rokugan_render::{
    assets::LaneSupport,
    gpu::blood_script::{BloodScriptFrame, BloodScriptHead, BloodScriptMote},
};
use rokugan_sim::matchsim::Match;

const TRAIL_TICKS: u64 = 21; // JS blood particles last 0.35 s.

struct Trail {
    birth: u64,
    origin: Vec3,
    velocity: Vec3,
    size: f32,
}

pub(super) struct BloodScript {
    ticks: u64,
    seed: u32,
    round: f64,
    heads: Vec<BloodScriptHead>,
    trail: Vec<Trail>,
    motes: Vec<BloodScriptMote>,
}

impl BloodScript {
    pub(super) fn new(seed: u32) -> Self {
        Self {
            ticks: 0,
            seed,
            round: 0.0,
            heads: Vec::new(),
            trail: Vec::new(),
            motes: Vec::new(),
        }
    }

    /// Called only for ticks whose entry counters did not request a hold.
    pub(super) fn advance(&mut self, m: &Match, floor: Option<&LaneSupport>) {
        self.ticks += 1;
        if self.round != m.round {
            self.round = m.round;
            self.trail.clear();
        }
        self.heads.clear();
        self.trail.retain(|p| self.ticks - p.birth < TRAIL_TICKS);
        for (i, p) in m
            .projectiles
            .iter()
            .filter(|p| p.kind == "blood_script" && !p.dead)
            .enumerate()
        {
            let (x, z) = (p.x as f32, p.z as f32);
            let floor_y = floor.and_then(|f| f.at(x, z)).unwrap_or(0.0);
            // js/game.js v0.91.2:549: visual +Z bias, never a combat coordinate.
            let position = Vec3::new(x, floor_y + p.y as f32, z + 0.3);
            let vx = p.vx as f32;
            let size = p.size as f32;
            self.heads.push(BloodScriptHead {
                position,
                direction: vx.signum(),
                size,
                color: p.color,
                pulse: 1.0 + 0.15 * (self.ticks as f32 / (60.0 * 0.045)).sin(),
            });
            // JS v0.91.2 fx.js:316, with local seeded jitter instead of Math.random.
            let key = self.seed ^ (self.ticks as u32).wrapping_mul(0x9e37_79b9) ^ (i as u32);
            self.trail.push(Trail {
                birth: self.ticks,
                origin: position + Vec3::new(-vx.signum() * 0.2, (unit(key) - 0.5) * 0.3, 0.0),
                velocity: Vec3::new(-vx * 8.0, unit(key ^ 0x82d9_1eab) * 1.5, 0.0),
                size: size * 0.9,
            });
        }
        self.motes.clear();
        self.motes.extend(self.trail.iter().map(|p| {
            let age = (self.ticks - p.birth) as f32;
            let fade = 1.0 - age / TRAIL_TICKS as f32;
            BloodScriptMote {
                position: p.origin + p.velocity * (age / 60.0),
                size: p.size * (1.0 + 0.6 * (1.0 - fade)),
                alpha: (1.6 * fade).min(1.0),
            }
        }));
    }

    pub(super) fn frame(&self) -> BloodScriptFrame<'_> {
        BloodScriptFrame {
            heads: &self.heads,
            motes: &self.motes,
        }
    }
}

fn unit(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::super::{MatchRuntime, NullInput, StageMode, StartParams};
    use crate::hooks::{Counts, HudState, TickHooks};
    use rokugan_render::{camera::Camera, gpu::blood_script::BloodScriptFrame};
    use rokugan_sim::{
        fighter::State,
        iuchiban::{Cast, TRUE_FORM},
        matchsim::{MatchHooks, Training},
    };
    use std::path::Path;

    fn encounter(seed: u32, aligned: bool, hooks: &mut impl MatchHooks) -> MatchRuntime {
        // No assets or graphics adapter are needed to exercise the real scene seam.
        let missing = Path::new("__blood_script_cpu_fixture__");
        let mut rt = MatchRuntime::start(
            StartParams {
                root: missing,
                motion_root: missing,
                fighters: ["natsuko".into(), "sachiko".into()],
                arena: None,
                stage_mode: StageMode::default(),
                seed,
                difficulty: 2.0,
                cpu: [false, false],
                training: Training::Off,
                renderer: None,
                aspect: 16.0 / 9.0,
            },
            hooks,
        )
        .unwrap();
        rt.m.phase = "fight";
        for f in &mut rt.m.f {
            f.to_neutral();
        }
        rt.m.f[0].x = if aligned { -1.5 } else { -4.0 };
        rt.m.f[1].x = if aligned { 1.5 } else { 4.5 };
        rt.m.f[0].z = if aligned { 0.0 } else { 1.0 };
        rt.m.f[1].z = -rt.m.f[0].z;
        rt.m.f[1].def = &TRUE_FORM;
        rt
    }

    fn request_cast(rt: &mut MatchRuntime, hooks: &mut impl MatchHooks) {
        // This is the same step_sim wrapper used by BossBout::tick.
        rt.step_sim(hooks, |m, hooks| {
            assert!(m.step_with_iuchiban(&mut NullInput, hooks, Some(Cast::BloodScript)));
        });
    }

    fn sample(rt: &MatchRuntime, time: f32) -> BloodScriptFrame<'_> {
        rt.scene(Camera::default(), &[], time).blood_script
    }

    fn spawn(rt: &mut MatchRuntime, hooks: &mut impl MatchHooks) {
        request_cast(rt, hooks);
        assert!(sample(rt, 0.0).heads.is_empty(), "startup is not a release");
        for _ in 0..19 {
            if !rt.m.projectiles.is_empty() {
                break;
            }
            assert!(sample(rt, 0.0).heads.is_empty());
            rt.tick(&mut NullInput, hooks);
        }
        assert_eq!(rt.m.f[1].mf, 19.0);
        assert_eq!(sample(rt, 0.0).heads.len(), 1);
    }

    #[test]
    fn blood_script_visual_lifecycle_tracks_sim_release_and_expiry() {
        let mut hud = HudState::default();
        let mut counts = Counts::default();
        let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let mut rt = encounter(7, false, &mut hooks);
        let hp = rt.m.f[0].hp;
        spawn(&mut rt, &mut hooks);
        let birth = sample(&rt, 0.0).heads[0];
        assert_eq!(birth.position.y, 0.35);
        assert_eq!(birth.position.z, -0.7); // JS +0.30 draw bias, never hitbox depth.
        assert_eq!(birth.direction, -1.0);
        assert_eq!(rt.m.projectiles[0].life, 65.0);
        for _ in 0..64 {
            let p = &rt.m.projectiles[0];
            assert_eq!(sample(&rt, 0.0).heads[0].position.x, p.x as f32);
            rt.tick(&mut NullInput, &mut hooks);
        }
        assert_eq!(rt.m.projectiles[0].life, 1.0);
        assert!(sample(&rt, 0.0).heads[0].position.x < birth.position.x);
        rt.tick(&mut NullInput, &mut hooks);
        assert!(rt.m.projectiles.is_empty());
        assert!(sample(&rt, 0.0).heads.is_empty());
        assert!(!sample(&rt, 0.0).motes.is_empty());
        for _ in 0..21 {
            rt.tick(&mut NullInput, &mut hooks);
        }
        assert!(sample(&rt, 0.0).motes.is_empty());
        assert_eq!(rt.m.f[0].hp, hp);
    }

    #[test]
    fn blood_script_visual_hold_includes_the_last_countdown_and_full_ko_steps() {
        let mut hud = HudState::default();
        let mut counts = Counts::default();
        let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let mut rt = encounter(7, false, &mut hooks);
        spawn(&mut rt, &mut hooks);
        let before = sample(&rt, 0.0);
        let (heads, motes) = (before.heads.to_vec(), before.motes.to_vec());
        let x = rt.m.projectiles[0].x;
        rt.m.freeze = 2.0;
        rt.m.hitstop = 3.0;
        rt.m.slow = 6.0;
        for tick in 0..11 {
            rt.tick(&mut NullInput, &mut hooks);
            let draw = sample(&rt, tick as f32);
            assert_eq!((draw.heads, draw.motes), (&heads[..], &motes[..]));
        }
        assert!(
            rt.m.projectiles[0].x < x,
            "KO lets some combat ticks through"
        );
        rt.tick(&mut NullInput, &mut hooks);
        let draw = sample(&rt, 0.0);
        assert_eq!(draw.heads[0].position.x, rt.m.projectiles[0].x as f32);
        assert_ne!(draw.heads, &heads[..]);
        assert_ne!(draw.motes, &motes[..]);
    }

    #[test]
    fn blood_script_visual_replay_is_independent_of_render_time() {
        let (mut hud_a, mut hud_b) = (HudState::default(), HudState::default());
        let (mut counts_a, mut counts_b) = (Counts::default(), Counts::default());
        let mut a_hooks =
            TickHooks::<kira::DefaultBackend>::new(None, &mut hud_a, &mut counts_a, 0);
        let mut b_hooks =
            TickHooks::<kira::DefaultBackend>::new(None, &mut hud_b, &mut counts_b, 0);
        let mut a = encounter(7, false, &mut a_hooks);
        let mut b = encounter(7, false, &mut b_hooks);
        spawn(&mut a, &mut a_hooks);
        spawn(&mut b, &mut b_hooks);
        assert!(!sample(&a, 0.0).motes.is_empty());
        for tick in 0..90 {
            assert_eq!(sample(&a, 0.0), sample(&b, tick as f32));
            assert_eq!(sample(&a, 23.0), sample(&a, 7.5));
            a.tick(&mut NullInput, &mut a_hooks);
            b.tick(&mut NullInput, &mut b_hooks);
        }
    }

    #[test]
    fn blood_script_visual_drops_the_head_on_the_hit_tick() {
        let mut hud = HudState::default();
        let mut counts = Counts::default();
        let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let mut rt = encounter(7, true, &mut hooks);
        let hp = rt.m.f[0].hp;
        spawn(&mut rt, &mut hooks);
        for _ in 0..20 {
            if rt.m.f[0].hp < hp {
                break;
            }
            assert_eq!(sample(&rt, 0.0).heads.len(), 1);
            rt.tick(&mut NullInput, &mut hooks);
        }
        assert!(rt.m.f[0].hp < hp);
        assert_eq!(rt.m.f[0].state, State::Hitstun);
        assert_eq!(rt.m.f[0].stun, 20.0);
        assert!(rt.m.hitstop > 0.0);
        assert!(sample(&rt, 0.0).heads.is_empty());
        let motes = sample(&rt, 0.0).motes.to_vec();
        assert!(!motes.is_empty());
        rt.tick(&mut NullInput, &mut hooks);
        assert_eq!(sample(&rt, 0.0).motes, motes);
    }
}
