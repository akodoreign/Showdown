//! A guarded melee feint across lanes: distinguish the last live tick from recovery.
use rokugan_sim::fighter::NoopHooks;
use rokugan_sim::input::{InputSource, RawPad};
use rokugan_sim::matchsim::{EmitPayload, Match, MatchHooks, MatchOpts};

struct Headless;
impl InputSource for Headless {
    fn cur(&mut self, _: i32) -> RawPad {
        RawPad::default()
    }
    fn pressed(&mut self, _: i32, _: &str) -> bool {
        false
    }
}
impl MatchHooks for Headless {
    fn voice(&mut self, _: &str, _: &str, _: i32, _: f64, _: Option<f64>) -> Option<f64> {
        None
    }
    fn sfx(&mut self, _: &str) {}
    fn stamp(&mut self, _: &str, _: &str) {}
    fn victory_off(&mut self) {}
    fn emit(&mut self, _: EmitPayload) {}
    fn popup(&mut self, _: i32, _: &str, _: u32) {}
    fn announce(&mut self, _: &str, _: &str) {}
    fn flash(&mut self, _: f64) {}
    fn duck(&mut self, _: f64, _: f64) {}
    fn cut_in(&mut self, _: &str, _: &str) {}
    fn victory(&mut self, _: &str, _: Option<&str>, _: bool) {}
    fn wipe(&mut self) {}
}

// Naturally occurring opening; require an actual damaging melee hit before
// the same whiff recovers, not a button press or a hit much later in the bout.
#[test]
fn sachiko_punishes_a_guarded_whiff_in_seeded_cpu_play() {
    use rokugan_sim::fighter::State;
    let mut opts = MatchOpts::new("sachiko", "yosai", 7);
    opts.cpu1 = true;
    opts.cpu2 = true;
    let mut m = Match::new(&mut Headless, opts);
    let mut guarded = None;
    for _ in 0..4000 {
        if m.phase == "ko" {
            break;
        }
        let op = &m.f[1];
        let swing = op
            .move_
            .as_ref()
            .filter(|s| op.state == State::Attack && s.normal);
        if m.phase == "fight"
            && op.is_active()
            && op.hit_count == 0.0
            && swing.is_some()
            && m.projectiles.is_empty()
            && m.ai[0].as_ref().unwrap().view().guard_t > 0.0
        {
            guarded = Some(op.move_serial);
        }
        let recovery = swing.is_some_and(|s| op.mf > s.startup + s.active)
            && op.hit_count == 0.0
            && guarded == Some(op.move_serial);
        let hp = op.hp;
        m.step(&mut Headless, &mut Headless);
        if recovery
            && m.f[1].hp < hp
            && m.f[1].state == State::Hitstun
            && m.f[0].state == State::Attack
            && m.f[0].hit_count > 0.0
            && m.f[0].move_.as_ref().is_some_and(|s| s.normal)
        {
            return;
        }
    }
    panic!("no damaging normal during an opponent's guarded whiff recovery");
}

#[test]
fn realigns_after_a_guarded_heavy_misses_across_lanes() {
    check_lane_response(false);
}

#[test]
fn still_guards_when_a_projectile_covers_the_whiff() {
    check_lane_response(true);
}

fn check_lane_response(incoming: bool) {
    for cpu in 0..2 {
        let mut guarded = 0;
        let mut realigned = 0;
        let op = 1 - cpu;
        for seed in 1..=8 {
            let mut opts = MatchOpts::new("natsuko", "natsuko", seed);
            opts.cpu1 = cpu == 0;
            opts.cpu2 = cpu == 1;
            let mut m = Match::new(&mut Headless, opts);
            m.phase = "fight";
            for f in &mut m.f {
                f.to_neutral();
            }
            m.f[0].x = -0.5;
            m.f[1].x = 0.5;
            m.f[0].z = -0.5;
            m.f[1].z = 0.5;
            m.f[op].start_normal("heavy", 1.0, &mut NoopHooks);
            let swing = m.f[op].move_.as_ref().unwrap();
            m.f[op].mf = swing.startup + swing.active - 1.0;
            m.step(&mut Headless, &mut Headless);
            assert!(m.f[op].is_active(), "last active tick");
            if m.ai[cpu].as_ref().unwrap().view().guard_t == 0.0 {
                continue;
            }
            guarded += 1;
            m.step(&mut Headless, &mut Headless);
            assert_eq!(m.f[cpu].intent.x, -1.0, "keep guard on the last live read");
            assert!(!m.f[op].is_active());
            assert_eq!(m.f[op].hit_count, 0.0);
            if incoming {
                // A spear already in flight along the defender's lane.
                let spear = m.f[op].def.specials[0].proj.as_ref().unwrap();
                m.spawn_projectile(op, spear, 1.0, false, false, &mut Headless);
                let p = &mut m.projectiles[0];
                p.z = m.f[cpu].z;
                p.x = m.f[cpu].x - 2.0 * p.vx.signum();
            }
            let before = (m.f[op].z - m.f[cpu].z).abs();
            m.step(&mut Headless, &mut Headless);
            if incoming {
                assert!(m.ai[cpu].as_ref().unwrap().view().guard_t > 0.0);
                assert_eq!(m.f[cpu].intent.x, -1.0);
            }
            if (m.f[op].z - m.f[cpu].z).abs() < before {
                realigned += 1;
            }
        }
        assert!(guarded > 0, "slot {cpu}: seed set never elected to guard");
        assert_eq!(
            realigned,
            if incoming { 0 } else { guarded },
            "slot {cpu}: wrong recovery response"
        );
    }
}
