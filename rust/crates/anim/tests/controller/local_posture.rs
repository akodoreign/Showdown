//! Wave 10: replay the census whiff strip at the real CPU PoseFrame seam.
use super::{
    local_heavies::{delta_shape, packet},
    *,
};
use rokugan_sim::fighter::{Intent, NoopHooks};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Default)]
struct Pad(RawPad);
impl InputSource for Pad {
    fn pressed(&mut self, _: i32, _: &str) -> bool {
        false
    }
    fn cur(&mut self, side: i32) -> RawPad {
        if side == 1 {
            self.0.clone()
        } else {
            RawPad::default()
        }
    }
}

fn ready(id: &str, facing: f64, c: &mut AnimationController) -> (Match, NullHooks, Pad) {
    let actor = data::ROSTER.iter().position(|d| d.id == id).unwrap();
    let dummy = data::ROSTER.get(actor ^ 1).unwrap_or(&data::ROSTER[0]).id;
    let mut h = NullHooks;
    let mut m = Match::new(
        &mut h,
        MatchOpts {
            cpu1: false,
            cpu2: false,
            ..MatchOpts::new(id, dummy, 0x8765)
        },
    );
    m.phase = "fight";
    for (i, f) in m.f.iter_mut().enumerate() {
        f.facing = if i == 0 { facing } else { -facing };
        f.x = -f.facing * 2.2;
        f.to_neutral();
    }
    c.reset_playback();
    let mut pad = Pad::default();
    for _ in 0..15 {
        m.step(&mut pad, &mut h);
        c.update(&m.f[0], &ctx("fight", m.pf, HitRole::Standing))
            .unwrap();
    }
    (m, h, pad)
}

fn air_entry(c: &mut AnimationController, m: &mut Match, h: &mut NullHooks, pad: &mut Pad) {
    pad.0.up = true;
    for _ in 0..8 {
        m.step(pad, h);
        pad.0.up = false;
        c.update(&m.f[0], &ctx("fight", m.pf, HitRole::Standing))
            .unwrap();
    }
    assert_eq!(m.f[0].state, State::Jump);
}

fn replay(route: &'static str, state: State, source: &str, floor: f32) {
    let mut failures = Vec::new();
    for def in &data::ROSTER {
        let id = def.id;
        let rig = load_rig(id);
        let mut c = AnimationController::new(id, open_lib()).unwrap();
        c.bind(&rig).unwrap();
        for facing in [-1., 1.] {
            let (mut m, mut h, mut pad) = ready(id, facing, &mut c);
            if state == State::Attack {
                if data::normal(route).air {
                    air_entry(&mut c, &mut m, &mut h, &mut pad);
                }
                m.f[0].start_normal(route, 1., &mut NoopHooks);
            } else {
                pad.0.down = state == State::Crouch;
                let [f, dummy] = &mut m.f;
                f.update(
                    &Intent {
                        down: pad.0.down,
                        up: state == State::Jump,
                        ..Intent::neutral()
                    },
                    dummy,
                    &mut NoopHooks,
                );
                m.pf += 1.;
            }
            let contact = m.f[0].move_.as_ref().map(|m| m.startup + 1.);
            let mut frames = Vec::new();
            let (mut gaps, mut wrong_source, mut wrong_time) = (0, 0, 0);
            let mut prior = -1.;
            while m.f[0].state == state && frames.len() < 60 {
                let f = &m.f[0];
                let tick = ctx("fight", m.pf, HitRole::Standing);
                let pose = c.update(f, &tick).unwrap();
                let sel = c.selection();
                assert!(pose.is_finite());
                assert_eq!(pose.root.facing, facing as f32);
                assert_eq!(pose.root.position.x, f.x as f32);
                assert_eq!(pose.root.position.z, f.z as f32);
                if !f.grounded() {
                    // One rig constant, never a pose-dependent floor probe in flight.
                    assert_eq!(
                        pose.root.position.y,
                        f.y as f32 - c.snapshot().unwrap().floor
                    );
                }
                let clock = if state == State::Attack { f.mf } else { f.sf };
                gaps += usize::from(sel.gap);
                wrong_source += usize::from(sel.source != source || pose.clip != source);
                wrong_time += usize::from(
                    sel.clip_time <= prior || (sel.clip_time - clock as f32 / 60.).abs() > 1e-6,
                );
                prior = sel.clip_time;
                frames.push(packet(&rig, &pose));
                if frames.len() == 1 || Some(f.mf) == contact {
                    let repeated = c.update(f, &tick).unwrap();
                    assert_eq!(repeated.bones, pose.bones, "{id}/{route}: repeated render");
                    assert_eq!(c.selection().clip_time, prior);
                }
                m.step(&mut pad, &mut h);
            }
            if state == State::Attack {
                assert_ne!(m.f[0].state, State::Attack);
            }
            if state == State::Jump {
                assert!(m.f[0].grounded());
            }
            assert!((6..=60).contains(&frames.len()));
            // Six evenly spaced samples (all case slots align in gallery-slots.csv).
            let shape = (1..6)
                .map(|k| {
                    let t = (k as f64 * (frames.len() - 1) as f64 / 5.).round() as usize;
                    delta_shape(&frames[0], &frames[t])
                })
                .fold(0., f32::max);
            eprintln!(
                "posture {id} {route} {facing:+} {:.8} {} {gaps} {wrong_source} {wrong_time}",
                shape,
                frames.len()
            );
            if gaps != 0 || wrong_source != 0 || wrong_time != 0 || shape < floor {
                failures.push(format!("{id}/{route}/{facing:+}: shape={shape:.8} (min {floor}), gaps={gaps}, wrong_source={wrong_source}, wrong_time={wrong_time}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn crouch_stance_body_packets() {
    replay("crouch", State::Crouch, "stance:crouch", 0.100);
}
#[test]
fn jump_air_base_body_packets() {
    replay("jump", State::Jump, "stance:air", 0.300);
}
#[test]
fn crouch_light_body_packets() {
    replay("crLight", State::Attack, "attack:crLight", 0.130);
}
#[test]
fn crouch_medium_body_packets() {
    replay("crMedium", State::Attack, "attack:crMedium", 0.130);
}
#[test]
fn jump_light_body_packets() {
    replay("jLight", State::Attack, "attack:jLight", 0.180);
}
#[test]
fn jump_kick_body_packets() {
    replay("jKick", State::Attack, "attack:jKick", 0.190);
}
#[test]
fn rising_mid_body_packets() {
    replay("risingMid", State::Attack, "attack:risingMid", 0.140);
}

fn fingerprint(c: &AnimationController, p: &PoseFrame, hash: &mut DefaultHasher) {
    let s = c.selection();
    assert!(!s.gap, "protected source: {s:?}");
    (&s.source, &s.folder, s.clip_time.to_bits(), s.note, &p.clip).hash(hash);
    for bits in p
        .root
        .position
        .to_array()
        .into_iter()
        .chain([p.root.yaw, p.root.facing])
    {
        bits.to_bits().hash(hash);
    }
    for mat in &p.skinning {
        mat.to_cols_array().map(f32::to_bits).hash(hash);
    }
}

#[test]
fn protected_kicks_heavies_and_getup_keep_their_sources() {
    let mut hashes = [DefaultHasher::new(), DefaultHasher::new()];
    for def in &data::ROSTER {
        let id = def.id;
        let mut c = bind(id);
        for facing in [-1., 1.] {
            for route in [
                "kick",
                "crKick",
                "heavyKick",
                "sweep",
                "crHeavy",
                "jHeavy",
                "getup",
            ] {
                let (mut m, mut h, mut pad) = ready(id, facing, &mut c);
                if route == "jHeavy" {
                    air_entry(&mut c, &mut m, &mut h, &mut pad);
                }
                if route == "getup" {
                    m.f[0].state = State::Down;
                    for sf in 0..=36 {
                        m.f[0].sf = sf.into();
                        m.pf += 1.;
                        c.update(&m.f[0], &ctx("fight", m.pf, HitRole::Standing))
                            .unwrap();
                    }
                    m.f[0].state = State::Getup;
                    m.f[0].sf = 0.;
                    m.pf += 1.;
                } else {
                    m.f[0].start_normal(route, 1., &mut NoopHooks);
                }
                let begin = m.f[0].state;
                while m.f[0].state == begin {
                    let p = c
                        .update(&m.f[0], &ctx("fight", m.pf, HitRole::Standing))
                        .unwrap();
                    let s = c.selection();
                    match route {
                        "getup" => assert!(s.source.starts_with("impact:rise-#350")),
                        "crHeavy" | "jHeavy" => assert_eq!(s.source, format!("attack:{route}")),
                        _ => assert_ne!(s.folder, "-", "{route} no longer has its donor"),
                    }
                    fingerprint(&c, &p, &mut hashes[0]);
                    m.step(&mut pad, &mut h);
                }
            }
            for (button, route, mult) in [
                ("A", "jLight", 1.),
                ("B", "jLight", 1.25),
                ("D", "jKick", 1.),
                ("HK", "jKick", 1.),
                ("C", "jHeavy", 1.),
            ] {
                let (mut m, mut h, mut pad) = ready(id, facing, &mut c);
                air_entry(&mut c, &mut m, &mut h, &mut pad);
                let [f, dummy] = &mut m.f;
                f.update(
                    &Intent {
                        btn: Some(button),
                        ..Intent::neutral()
                    },
                    dummy,
                    &mut NoopHooks,
                );
                let mv = f.move_.as_ref().unwrap();
                assert_eq!(mv.name, route);
                assert_eq!(mv.dmg, data::normal(route).dmg * f.weapon().power * mult);
                (button, mv.name, mv.dmg.to_bits()).hash(&mut hashes[1]);
            }
        }
    }
    eprintln!(
        "protected fingerprint {:016x}; air dispatch {:016x}",
        hashes[0].finish(),
        hashes[1].finish()
    );
}
