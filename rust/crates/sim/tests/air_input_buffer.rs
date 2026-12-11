//! One air normal per jump, one action per press, including hitstop and landing.
use rokugan_sim::{
    data::GRAV,
    fighter::State,
    input::{InputSource, RawPad},
    matchsim::{EmitPayload, Match, MatchHooks, MatchOpts},
};

struct Silent;
impl MatchHooks for Silent {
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

struct Pad {
    player: i32,
    jump: bool,
    edge: Option<&'static str>,
}
impl InputSource for Pad {
    fn pressed(&mut self, player: i32, btn: &str) -> bool {
        player == self.player && self.edge == Some(btn)
    }
    fn cur(&mut self, player: i32) -> RawPad {
        RawPad {
            up: player == self.player && self.jump,
            ..Default::default()
        }
    }
}

// Enter through a real jump. Stop one physics tick before touchdown, so the
// buffer would still be live when the early landing recovery ends.
fn descending(slot: usize, facing: f64) -> (Match, Pad) {
    let mut opts = MatchOpts::new("natsuko", "sachiko", 17);
    opts.cpu1 = false;
    opts.cpu2 = false;
    let mut m = Match::new(&mut Silent, opts);
    m.phase = "fight";
    m.f[slot].x = -2.0 * facing;
    m.f[1 - slot].x = 2.0 * facing;
    for f in &mut m.f {
        f.to_neutral();
    }
    let mut pad = Pad {
        player: slot as i32 + 1,
        jump: false,
        edge: None,
    };
    m.step(&mut pad, &mut Silent); // update facings after placing fighters
    pad.jump = true;
    m.step(&mut pad, &mut Silent);
    pad.jump = false;
    for _ in 0..60 {
        let f = &m.f[slot];
        assert_eq!(f.state, State::Jump);
        assert_eq!(f.facing, facing);
        if f.y > 0.0 && f.y + f.vy + GRAV <= 0.0 {
            return (m, pad);
        }
        m.step(&mut pad, &mut Silent);
    }
    panic!("jump never approached touchdown");
}

#[test]
fn last_airborne_light_does_not_replay_on_landing() {
    for slot in 0..2 {
        for facing in [-1.0, 1.0] {
            let (mut m, mut pad) = descending(slot, facing);
            pad.edge = Some("A");
            m.step(&mut pad, &mut Silent);
            assert_eq!(m.f[slot].move_.as_ref().unwrap().name, "jLight");
            pad.edge = None;
            for _ in 0..3 {
                m.step(&mut pad, &mut Silent);
            }
            assert_eq!(m.f[slot].state, State::Idle);
            m.step(&mut pad, &mut Silent); // first actionable grounded tick
            assert_eq!(m.f[slot].move_.as_ref().map(|mv| mv.name), None);
            assert_eq!(m.f[slot].move_serial, 1);
        }
    }
}

#[test]
fn fresh_press_either_side_of_landing_recovery_still_starts_one_ground_move() {
    for slot in 0..2 {
        for facing in [-1.0, 1.0] {
            for second_press in [2, 3, 4] {
                let (mut m, mut pad) = descending(slot, facing);
                pad.edge = Some("A");
                m.step(&mut pad, &mut Silent);
                for tick in 1..=4 {
                    pad.edge = (tick == second_press).then_some("D");
                    m.step(&mut pad, &mut Silent);
                    let expected = match tick {
                        1 | 2 => Some("jLight"),
                        3 => None,
                        _ => Some("kick"),
                    };
                    assert_eq!(m.f[slot].move_.as_ref().map(|mv| mv.name), expected);
                }
                assert_eq!(m.f[slot].move_serial, 2);
            }
        }
    }
}

#[test]
fn hitstop_air_press_starts_on_first_thaw_tick() {
    for slot in 0..2 {
        for facing in [-1.0, 1.0] {
            for press_tick in [0, 2] {
                let (mut m, mut pad) = descending(slot, facing);
                m.hitstop = 3.0;
                let y = m.f[slot].y;
                for tick in 0..3 {
                    pad.edge = (tick == press_tick).then_some("A");
                    m.step(&mut pad, &mut Silent);
                    assert_eq!(m.f[slot].y, y);
                    assert_eq!(m.f[slot].move_serial, 0);
                }
                pad.edge = None;
                m.step(&mut pad, &mut Silent);
                assert_eq!(m.f[slot].move_.as_ref().map(|mv| mv.name), Some("jLight"));
                for _ in 0..10 {
                    m.step(&mut pad, &mut Silent);
                }
                assert_eq!(m.f[slot].move_serial, 1);
                assert_eq!(m.f[slot].state, State::Idle);
            }
        }
    }
}
