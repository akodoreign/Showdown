use rokugan_sim::{
    fighter::State,
    input::{InputSource, RawPad},
    iuchiban::{Cast, TRUE_FORM},
    matchsim::{EmitPayload, Match, MatchHooks, MatchOpts},
};

#[derive(Default)]
struct Witness {
    hits: Vec<String>,
    sounds: Vec<String>,
}
impl MatchHooks for Witness {
    fn voice(&mut self, _: &str, _: &str, _: i32, _: f64, _: Option<f64>) -> Option<f64> {
        None
    }
    fn sfx(&mut self, name: &str) {
        self.sounds.push(name.into());
    }
    fn stamp(&mut self, _: &str, _: &str) {}
    fn victory_off(&mut self) {}
    fn emit(&mut self, event: EmitPayload) {
        if let EmitPayload::Hit {
            move_name: Some(name),
            ..
        } = event
        {
            self.hits.push(name);
        }
    }
    fn popup(&mut self, _: i32, _: &str, _: u32) {}
    fn announce(&mut self, _: &str, _: &str) {}
    fn flash(&mut self, _: f64) {}
    fn duck(&mut self, _: f64, _: f64) {}
    fn cut_in(&mut self, _: &str, _: &str) {}
    fn victory(&mut self, _: &str, _: Option<&str>, _: bool) {}
    fn wipe(&mut self) {}
}

#[derive(Default)]
struct Pad {
    x: f64,
    up: bool,
    down: bool,
}
impl InputSource for Pad {
    fn pressed(&mut self, _: i32, _: &str) -> bool {
        false
    }
    fn cur(&mut self, player: i32) -> RawPad {
        if player == 1 {
            RawPad {
                left: self.x < 0.0,
                right: self.x > 0.0,
                up: self.up,
                down: self.down,
                ..RawPad::default()
            }
        } else {
            RawPad::default()
        }
    }
}

fn encounter(distance: f64) -> (Match, Witness) {
    let mut hooks = Witness::default();
    let mut m = Match::new(&mut hooks, MatchOpts::new("natsuko", "sachiko", 7));
    m.phase = "fight";
    m.ai = [None, None];
    for f in &mut m.f {
        f.to_neutral();
    }
    m.f[0].x = -distance / 2.0;
    m.f[1].x = distance / 2.0;
    m.f[1].def = &TRUE_FORM;
    (m, hooks)
}

fn step(m: &mut Match, hooks: &mut Witness, pad: &mut Pad, frames: usize) {
    for _ in 0..frames {
        m.step(pad, hooks);
    }
}

#[test]
fn heartless_grasp_steals_rage_only_on_grounded_contact() {
    for (range, down, air, invulnerable, hits) in [
        (0.9, true, false, false, true),
        (2.0, false, false, false, false),
        (0.9, false, true, false, false),
        (0.9, false, false, true, false),
    ] {
        let (mut m, mut hooks) = encounter(range);
        let mut pad = Pad {
            x: if down { -1.0 } else { 0.0 },
            down,
            ..Pad::default()
        };
        m.f[0].rage = 100.0;
        m.f[0].rage_t = 600.0;
        m.f[1].rage = 22.0;
        if air {
            m.f[0].state = State::Jump;
            m.f[0].y = 2.4;
        }
        if invulnerable {
            m.f[0].set_invuln(90.0);
        }
        let hp = m.f[0].hp;
        assert!(m.step_with_iuchiban(&mut pad, &mut hooks, Some(Cast::HeartlessGrasp)));
        assert_eq!(m.f[0].rage, 100.0, "no instant startup drain");
        step(&mut m, &mut hooks, &mut pad, 55);
        assert_eq!(m.f[0].rage, if hits { 0.0 } else { 100.0 });
        if hits {
            assert_eq!(m.f[0].rage_t, 0.0);
            assert!(m.f[1].raging());
            assert_eq!(m.f[1].rage, 100.0);
            assert!(m.f[0].hp < hp);
            assert_eq!(hooks.hits, ["heartless_grasp"]);
        } else {
            assert_eq!(m.f[1].rage, 22.0);
            assert_eq!(m.f[0].hp, hp);
            assert!(hooks.hits.is_empty());
        }
    }
}

#[test]
fn blood_script_travels_at_floor_height_hits_low_and_can_be_jumped() {
    for (down, jump) in [(false, false), (true, false), (false, true)] {
        let (mut m, mut hooks) = encounter(3.0);
        let mut pad = Pad::default();
        let hp = m.f[0].hp;
        assert!(m.step_with_iuchiban(&mut pad, &mut hooks, Some(Cast::BloodScript)));
        assert!(m.projectiles.is_empty());
        while m.projectiles.is_empty() {
            step(&mut m, &mut hooks, &mut pad, 1);
            assert!(m.pf < 40.0);
        }
        let p = &m.projectiles[0];
        assert_eq!(p.kind, "blood_script");
        assert!(p.ground && p.low && (0.0..0.5).contains(&p.y) && p.vx < 0.0);
        let x = p.x;
        step(&mut m, &mut hooks, &mut pad, 1);
        assert!(m.projectiles[0].x < x);
        if jump {
            pad.up = true;
        } else {
            pad.x = -1.0;
            pad.down = down;
        }
        step(&mut m, &mut hooks, &mut pad, 30);
        if jump {
            assert_eq!(m.f[0].hp, hp);
        } else if down {
            assert!(m.f[0].hp > hp - 30.0 && hooks.hits.is_empty());
        } else {
            assert!(m.f[0].hp < hp - 30.0);
            assert_eq!(hooks.hits, ["blood_script"]);
        }
    }
}

#[test]
fn box_of_faces_spends_full_rage_and_resolves_three_timed_impacts() {
    let (mut m, mut hooks) = encounter(0.95);
    let mut pad = Pad::default();
    let cast = Cast::BoxOfFaces(["natsuko", "sachiko", "rensei"]);
    m.f[1].rage = 99.0;
    assert!(!m.step_with_iuchiban(&mut pad, &mut hooks, Some(cast)));
    assert_eq!(m.f[1].rage, 99.0);
    m.f[1].rage = 100.0;
    m.f[1].rage_t = 600.0;
    assert!(m.step_with_iuchiban(&mut pad, &mut hooks, Some(cast)));
    assert_eq!((m.f[1].rage, m.f[1].rage_t), (0.0, 0.0));
    assert!(m.freeze > 0.0);
    let mut hits = Vec::new();
    for _ in 0..200 {
        let hp = m.f[0].hp;
        step(&mut m, &mut hooks, &mut pad, 1);
        if m.f[0].hp < hp {
            hits.push(m.f[1].mf);
        }
    }
    assert_eq!(hits.len(), 3, "each mask must do real damage exactly once");
    assert_eq!(hits[1] - hits[0], 8.0);
    assert_eq!(hits[2] - hits[1], 8.0);
    assert_eq!(hooks.hits, ["box_of_faces"; 3]);
    let impacts: Vec<_> = hooks
        .sounds
        .iter()
        .map(String::as_str)
        .filter(|s| ["spearHit", "clubHit", "hitHeavy"].contains(s))
        .collect();
    assert_eq!(impacts, ["spearHit", "clubHit", "hitHeavy"]);
    assert!(matches!(m.f[0].state, State::Idle | State::Getup));
}

#[test]
fn stolen_specials_execute_the_donor_hooks_without_replacing_the_boss() {
    use rokugan_sim::{data::fighter_def, fighter::BuffKind};
    let cases = [
        ("gendo", "deduce"),
        ("mitsue", "vanish"),
        ("natsuko", "spearthrow"),
        ("rensei", "iaistrike"),
    ];
    for (id, move_id) in cases {
        let (mut m, mut hooks) = encounter(2.0);
        let mut pad = Pad::default();
        let source = fighter_def(id);
        let special = source.specials.iter().find(|s| s.id == move_id).unwrap();
        let cast = Cast::Stolen { source, special };
        m.f[1].hp = 410.0;
        m.f[1].rage = 37.0;
        m.hitstop = 2.0;
        assert!(!m.step_with_iuchiban(&mut pad, &mut hooks, Some(cast)));
        assert!(m.f[1].move_.is_none());
        step(&mut m, &mut hooks, &mut pad, 1);
        assert!(m.step_with_iuchiban(&mut pad, &mut hooks, Some(cast)));
        assert!(
            !m.step_with_iuchiban(&mut pad, &mut hooks, Some(cast)),
            "cannot replace startup"
        );
        step(&mut m, &mut hooks, &mut pad, special.startup as usize - 1);
        let boss = &m.f[1];
        assert_eq!((boss.def.id, boss.hp, boss.rage), ("iuchiban", 410.0, 37.0));
        match move_id {
            "deduce" => assert!(boss.buff(BuffKind::Deduce).is_some()),
            "vanish" => assert!(boss.x < m.f[0].x, "teleports through the target"),
            "spearthrow" => {
                assert_eq!(m.projectiles[0].kind, "spear");
                step(&mut m, &mut hooks, &mut pad, 20);
                assert_eq!(hooks.hits, ["spear"]);
            }
            "iaistrike" => {
                assert_eq!(
                    boss.move_.as_ref().unwrap().borrowed_weapon,
                    Some(source.weapon)
                );
                step(&mut m, &mut hooks, &mut pad, 20);
                assert_eq!(hooks.hits, ["iaistrike"]);
                assert!(m.f[1].x < 1.0, "rush travels forward");
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn box_of_faces_does_not_turn_a_missed_pulse_into_a_late_hit() {
    let (mut m, mut hooks) = encounter(0.95);
    let mut pad = Pad::default();
    m.f[1].rage = 100.0;
    m.f[1].rage_t = 600.0;
    m.f[0].z = 1.4;
    let hp = m.f[0].hp;
    assert!(m.step_with_iuchiban(
        &mut pad,
        &mut hooks,
        Some(Cast::BoxOfFaces(["natsuko", "sachiko", "rensei"]))
    ));
    while m.f[1].mf < 25.0 {
        step(&mut m, &mut hooks, &mut pad, 1);
    }
    assert_eq!(m.f[0].hp, hp);
    m.f[0].z = 0.0;
    step(&mut m, &mut hooks, &mut pad, 7);
    assert_eq!(m.f[0].hp, hp, "first mask has no lingering hitbox");
    step(&mut m, &mut hooks, &mut pad, 1);
    assert!(m.f[0].hp < hp);
    assert!(hooks.sounds.iter().any(|s| s == "clubHit"));
    assert!(!hooks.sounds.iter().any(|s| s == "spearHit"));
}
