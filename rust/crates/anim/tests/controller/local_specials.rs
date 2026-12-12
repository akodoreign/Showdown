//! Socketless replays at the skin-palette packet seam. Six marks per case come
//! from the wave-12 cross-engine join, not evenly spaced wall-time samples.
use super::local_heavies::{delta_shape, packet};
use super::*;
use rokugan_sim::fighter::{Intent, NoopHooks};

struct Pad(RawPad);
impl InputSource for Pad {
    fn pressed(&mut self, _: i32, _: &str) -> bool {
        false
    }
    fn cur(&mut self, p: i32) -> RawPad {
        if p == 1 { self.0 } else { RawPad::default() }
    }
}

fn ready(id: &str, sign: f64, gap: f64, c: &mut AnimationController) -> (Match, NullHooks, Pad) {
    ready_with(id, sign, gap, c, |_| {})
}

fn ready_with(
    id: &str,
    sign: f64,
    gap: f64,
    c: &mut AnimationController,
    mut warm_reference: impl FnMut(&Match),
) -> (Match, NullHooks, Pad) {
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
        f.facing = if i == 0 { sign } else { -sign };
        f.x = -f.facing * gap / 2.;
        f.to_neutral();
    }
    let mut pad = Pad(RawPad::default());
    c.reset_playback();
    for _ in 0..15 {
        m.step(&mut pad, &mut h);
        pose(c, &m);
        warm_reference(&m);
    }
    (m, h, pad)
}

fn pose(c: &mut AnimationController, m: &Match) -> PoseFrame {
    let ctx = MatchContext {
        phase: m.phase,
        pf: m.pf,
        fight_frame: m.fight_frame,
        ko_winner: m.ko_winner,
        ko_loser: m.ko_loser,
        hit_role: m.f[0].visual_hit_role,
    };
    c.update_with_hit_height(
        &m.f[0],
        &ctx,
        m.f[1]
            .move_
            .as_ref()
            .is_some_and(|m| m.crouch || m.guard == "low"),
    )
    .unwrap()
}

fn witness() -> impl Iterator<Item = Vec<&'static str>> {
    include_str!("special_witness.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split_whitespace().collect())
}
fn f64s(s: &str) -> f64 {
    s.parse().unwrap()
}
fn trigger(m: &mut Match, h: &mut NullHooks) {
    m.f[1].start_normal("light", 1., &mut NoopHooks);
    let contact = m.f[1].move_.clone().unwrap();
    m.f[1].mf = contact.startup + 1.;
    m.hit(1, 0, &contact, None, h);
    assert_eq!(m.f[0].mf, 3.);
    assert_eq!(m.hitstop, 18.);
    assert!(m.f[0].move_.as_ref().unwrap().counter.is_none());
}

#[test]
fn special_packets_match_move_clocks_and_frozen_shape_slots() {
    let mut failures = Vec::new();
    let mut counts = [0; 4];
    let mut wall_held = 0;
    let mut confirmed_red = 0;
    let mut frozen = [0; 2];
    let mut rigs = std::collections::HashMap::new();
    for x in witness() {
        let (id, side, cue, family, folder) = (x[0], x[1], x[2], x[3], x[7]);
        let riposte = family == "counter";
        let is_super = family == "super";
        let def = data::fighter_def(id);
        let sp = if is_super {
            &def.super_move
        } else {
            def.specials
                .iter()
                .find(|s| s.id == cue.trim_end_matches("-counter"))
                .unwrap()
        };
        let rig = rigs.entry(id).or_insert_with(|| load_rig(id));
        let mut c = AnimationController::new(id, open_lib()).unwrap();
        c.bind(rig).unwrap();
        let close = riposte || matches!(sp.mv_type, "grab" | "shout");
        let (mut m, mut h, mut pad) = ready(
            id,
            if side == "left" { -1. } else { 1. },
            if close { 1.65 } else { 4.4 },
            &mut c,
        );
        m.f[0].start_special(sp, if is_super { 2. } else { 1. }, is_super, &mut NoopHooks);
        if riposte {
            for _ in 0..=(sp.startup as usize) {
                m.step(&mut pad, &mut h);
                pose(&mut c, &m);
            }
            assert!(m.f[0].countering);
            trigger(&mut m, &mut h);
        }
        let marks: Vec<_> = x[14..20]
            .iter()
            .map(|s| s.split(':').map(f64s).collect::<Vec<_>>())
            .collect();
        let (event, start, at, second, at2, end) = (
            f64s(x[8]),
            f64s(x[9]),
            f64s(x[10]),
            f64s(x[11]),
            f64s(x[12]),
            f64s(x[13]),
        );
        let mut points = Vec::new();
        let mut wall = 0;
        let mut sim = 0xcbf2_9ce4_8422_2325u64;
        let mut gap_count = 0;
        let mut clock_ok = true;
        let mut previous: Option<(f64, f64, f64, f32, String, PoseFrame)> = None;
        while m.f[0].state == State::Attack && m.f[0].move_.as_ref().unwrap().name == sp.id {
            assert!(wall < 450, "{id}/{side}/{cue} did not exit");
            let f = &m.f[0];
            for v in [
                m.pf, f.sf, f.mf, f.facing, m.freeze, m.hitstop, m.slow, f.hp, f.x, f.y, f.z,
            ] {
                sim = (sim ^ v.to_bits()).wrapping_mul(0x0100_0000_01b3);
            }
            // Real sim controls: release at S is not an active melee frame,
            // and a rising attack launches at S+1 without an anim root kick.
            let mv = f.move_.as_ref().unwrap();
            match cue {
                "shuriken" if f.mf == mv.startup - 1. => assert!(m.projectiles.is_empty()),
                "shuriken" if f.mf == mv.startup => {
                    assert!(
                        m.projectiles
                            .iter()
                            .any(|p| p.owner == 0 && p.kind == "shuriken")
                    );
                    assert!(!f.is_active());
                    assert!(!f.disarmed);
                }
                "pincers" if f.mf == mv.startup => assert!(!f.is_active()),
                "pincers" if f.mf == mv.startup + 1. => assert!(f.is_active()),
                "voidfist" if f.mf == mv.startup + 1. => assert!(f.vy > 0.),
                _ => (),
            }
            let body = pose(&mut c, &m);
            if wall == 0 {
                assert_eq!(pose(&mut c, &m).bones, body.bones);
            }
            let s = c.selection();
            assert!(body.is_finite());
            if !s.gap {
                assert_eq!(body.root.position.x, f.x as f32);
                assert_eq!(body.root.position.z, f.z as f32);
                assert_eq!(body.root.facing, f.facing as f32);
            }
            if !f.grounded() && !s.gap {
                assert_eq!(
                    body.root.position.y,
                    f.y as f32 - c.snapshot().unwrap().floor
                );
            }
            gap_count += usize::from(s.gap);
            let (key, time) = if folder == "-" {
                (format!("attack:{cue}"), f.mf / 60.)
            } else {
                let pair = |a, b, u| a + (b - a) * u;
                let t = if f.mf <= event {
                    pair(start, at, f.mf / event)
                } else if second > event && f.mf <= second {
                    pair(at, at2, (f.mf - event) / (second - event))
                } else if second > event {
                    pair(
                        at2,
                        end,
                        (f.mf - second) / (f.move_.as_ref().unwrap().total - second),
                    )
                } else {
                    pair(
                        at,
                        end,
                        (f.mf - event) / (f.move_.as_ref().unwrap().total - event),
                    )
                };
                (format!("mapped:{folder}"), t)
            };
            clock_ok &= s.folder == folder
                && s.source == key
                && (f64::from(s.clip_time) - time).abs() <= 2e-6;
            if let Some((pf, sf, mf, time, src, last)) = previous.as_ref() {
                if *mf == f.mf {
                    assert_eq!(s.clip_time, *time, "held mf: {id}/{side}/{cue}");
                }
                if (*pf, *sf, *mf) == (m.pf, f.sf, f.mf) {
                    assert_eq!(s.source, *src);
                    assert_eq!(body.bones, last.bones);
                    frozen[usize::from(is_super)] += 1;
                }
            }
            if let Some(mark) = marks.get(points.len())
                && mark.as_slice() == [f.mf, f.sf, f.facing]
            {
                points.push(packet(rig, &body));
            }
            previous = Some((m.pf, f.sf, f.mf, s.clip_time, s.source.clone(), body));
            wall += 1;
            m.step(&mut pad, &mut h);
        }
        assert_eq!(
            wall,
            x[4].parse::<usize>().unwrap(),
            "wall count {id}/{side}/{cue}"
        );
        assert_eq!(
            sim,
            u64::from_str_radix(x[20], 16).unwrap(),
            "sim trace {id}/{side}/{cue}"
        );
        assert_eq!(points.len(), 6, "matched clocks {id}/{side}/{cue}");
        let shape = points[1..]
            .iter()
            .map(|p| delta_shape(&points[0], p))
            .fold(0., f32::max);
        let js = x[6].parse::<f32>().unwrap();
        let ratio = shape / js;
        let ok = gap_count == 0 && clock_ok && shape > 0.001 && (0.15..=4.0).contains(&ratio);
        if ok {
            counts[if folder != "-" {
                3
            } else if riposte {
                2
            } else {
                usize::from(is_super)
            }] += 1;
        } else {
            failures.push(format!(
                "{id}/{side}/{cue}: gap={gap_count}, move clock={clock_ok}, native/JS={ratio:.5}"
            ));
        }
        wall_held += gap_count;
        if gap_count == wall {
            confirmed_red += x[5].parse::<usize>().unwrap();
        }
        eprintln!(
            "special-packet {id} {side} {cue} {family} {folder} {wall} {gap_count} {shape:.7} {js:.7} {ratio:.7} {clock_ok}"
        );
    }
    eprintln!(
        "special-totals {counts:?}; held={wall_held}; confirmed all-held={confirmed_red}; frozen={frozen:?}"
    );
    assert!(frozen.into_iter().all(|n| n > 0));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(counts, [108, 30, 8, 12]);
    assert_eq!(wall_held, 0);
}

#[test]
fn special_donors_do_not_replace_procedural_hips_or_legs() {
    let mut total = 0;
    let mut failures = Vec::new();
    for x in witness().filter(|x| x[7] != "-") {
        let (id, side, cue) = (x[0], x[1], x[2]);
        let rig = load_rig(id);
        let mut full = AnimationController::new(id, open_lib()).unwrap();
        let mut base = AnimationController::new(id, MotionLibrary::empty()).unwrap();
        full.bind(&rig).unwrap();
        base.bind(&rig).unwrap();
        // Identical history for the controlled A/B. Starting without an entry
        // also makes this test independent of the neutral take's availability.
        let mut f = make_fighter(id, 1);
        f.facing = if side == "left" { -1. } else { 1. };
        let sp = f.def.specials.iter().find(|s| s.id == cue).unwrap();
        f.start_special(sp, 1., false, &mut NoopHooks);
        let mut same_lower = true;
        let mut upper_changed = false;
        for mf in 0..f.move_.as_ref().unwrap().total as i32 {
            f.sf = f64::from(mf);
            f.mf = f.sf;
            let cx = ctx("fight", f.sf, HitRole::Standing);
            let a = full.update(&f, &cx).unwrap();
            let b = base.update(&f, &cx).unwrap();
            let upper = &full.snapshot().unwrap().upper_mask;
            for (i, is_upper) in upper.iter().enumerate() {
                let same = a.bones[i] == b.bones[i];
                if *is_upper {
                    upper_changed |= !same;
                } else {
                    same_lower &= same;
                }
            }
        }
        if !same_lower || !upper_changed || base.selection().gap {
            failures.push(format!(
                "{id}/{side}/{cue}: lower={same_lower}, upper={upper_changed}, fallback gap={}",
                base.selection().gap
            ));
        }
        total += 1;
    }
    assert_eq!(total, 12);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn special_counter_payload_invalidates_same_tick_and_slow_admissions_advance() {
    let mut c = bind("natsuko");
    let (mut m, mut h, mut pad) = ready("natsuko", 1., 1.65, &mut c);
    let sp = m.f[0]
        .def
        .specials
        .iter()
        .find(|s| s.id == "razor")
        .unwrap();
    m.f[0].start_special(sp, 1., false, &mut NoopHooks);
    pose(&mut c, &m);
    for _ in 0..3 {
        m.step(&mut pad, &mut h);
        pose(&mut c, &m);
    }
    assert_eq!(m.f[0].mf, 3.);
    assert!(m.f[0].countering);
    let clocks = (m.pf, m.f[0].sf, m.f[0].mf, m.f[0].move_serial);
    let parry = pose(&mut c, &m);
    trigger(&mut m, &mut h);
    assert_eq!((m.pf, m.f[0].sf, m.f[0].mf, m.f[0].move_serial), clocks);
    let riposte = pose(&mut c, &m);
    assert_eq!(c.selection().source, "attack:razor-counter");
    assert_ne!(parry.bones, riposte.bones);
    // mf=3 is the riposte strike key. Against a fresh no-history sample, a
    // mistaken fade reset would leak the previous parry pose into this key.
    let mut no_history = bind("natsuko");
    assert_eq!(pose(&mut no_history, &m).bones, riposte.bones);
    for _ in 0..18 {
        m.step(&mut pad, &mut h);
        assert_eq!(pose(&mut c, &m).bones, riposte.bones);
    }
    // Exercise the real slow gate with a surviving attacker. Do not fake mf by
    // stepping the renderer's clock or assume all slow>0 ticks are held.
    m.slow = 12.;
    let mut advanced = 0;
    let mut held = 0;
    for _ in 0..12 {
        let mf = m.f[0].mf;
        let before = pose(&mut c, &m).bones;
        m.step(&mut pad, &mut h);
        let after = pose(&mut c, &m).bones;
        assert!((c.selection().clip_time - m.f[0].mf as f32 / 60.).abs() <= 2e-6);
        if mf == m.f[0].mf {
            held += 1;
            assert_eq!(before, after);
        } else {
            advanced += 1;
        }
    }
    assert_eq!((advanced, held), (4, 8));
}

// Run the independently frozen controller on the very same match snapshot. Its
// resolver, sampler, skinning implementation and motion parser predate specials.
fn pre_special_pose(c: &mut controller::AnimationController, m: &Match) -> pose::PoseFrame {
    let ctx = controller::MatchContext {
        phase: m.phase,
        pf: m.pf,
        fight_frame: m.fight_frame,
        ko_winner: m.ko_winner,
        ko_loser: m.ko_loser,
        hit_role: m.f[0].visual_hit_role,
    };
    c.update_with_hit_height(
        &m.f[0],
        &ctx,
        m.f[1]
            .move_
            .as_ref()
            .is_some_and(|m| m.crouch || m.guard == "low"),
    )
    .unwrap()
}

#[test]
fn special_sampler_isolated_from_non_special_packets() {
    let mut packets = 0;
    for def in &data::ROSTER {
        let rig = load_rig(def.id);
        let mut c = AnimationController::new(def.id, open_lib()).unwrap();
        c.bind(&rig).unwrap();
        let mut reference = controller::AnimationController::new(
            def.id,
            library::MotionLibrary::open(pack_root()).unwrap(),
        )
        .unwrap();
        reference.bind(&rig).unwrap();
        for side in [-1., 1.] {
            for route in [
                "idle",
                "walk",
                "dash",
                "backstep",
                "crouch",
                "jump",
                "taunt",
                "light",
                "medium",
                "heavy",
                "crLight",
                "crMedium",
                "crHeavy",
                "risingMid",
                "kick",
                "crKick",
                "heavyKick",
                "sweep",
                "jLight",
                "jHeavy",
                "jKick",
            ] {
                reference.reset_playback();
                let (mut m, mut h, mut pad) = ready_with(def.id, side, 4.4, &mut c, |m| {
                    pre_special_pose(&mut reference, m);
                });
                let [f, d] = &mut m.f;
                match route {
                    "idle" => (),
                    "walk" => {
                        pad.0.left = side < 0.;
                        pad.0.right = side > 0.;
                        f.update(
                            &Intent {
                                x: side,
                                ..Intent::neutral()
                            },
                            d,
                            &mut NoopHooks,
                        );
                    }
                    "dash" | "backstep" => {
                        f.update(
                            &Intent {
                                dash: if route == "dash" { 1. } else { -1. },
                                ..Intent::neutral()
                            },
                            d,
                            &mut NoopHooks,
                        );
                    }
                    "crouch" => {
                        pad.0.down = true;
                        f.update(
                            &Intent {
                                down: true,
                                ..Intent::neutral()
                            },
                            d,
                            &mut NoopHooks,
                        );
                    }
                    "jump" => {
                        f.update(
                            &Intent {
                                up: true,
                                ..Intent::neutral()
                            },
                            d,
                            &mut NoopHooks,
                        );
                    }
                    "taunt" => {
                        f.update(
                            &Intent {
                                taunt: true,
                                ..Intent::neutral()
                            },
                            d,
                            &mut NoopHooks,
                        );
                    }
                    _ => {
                        if data::normal(route).air {
                            f.y = 0.95;
                            f.vy = 0.1;
                            f.state = State::Jump;
                        }
                        f.start_normal(route, 1., &mut NoopHooks);
                    }
                }
                let state = m.f[0].state;
                for tick in 0..50 {
                    if m.f[0].state != state {
                        break;
                    }
                    let frame = pose(&mut c, &m);
                    let expected = pre_special_pose(&mut reference, &m);
                    let (s, r) = (c.selection(), reference.selection());
                    let id = def.id;
                    assert_eq!(s.gap, r.gap, "{id}/{side}/{route}/{tick}: gap");
                    if !s.gap {
                        packets += 1;
                        assert_eq!(
                            (&s.source, &s.folder, s.clip_time.to_bits()),
                            (&r.source, &r.folder, r.clip_time.to_bits()),
                            "{id}/{side}/{route}/{tick}: selection"
                        );
                        assert!(frame.is_finite(), "{id}/{side}/{route}/{tick}: non-finite");
                        assert_eq!(
                            frame.root.position.to_array().map(f32::to_bits),
                            expected.root.position.to_array().map(f32::to_bits),
                            "{id}/{side}/{route}/{tick}: root position"
                        );
                        assert_eq!(frame.root.facing.to_bits(), expected.root.facing.to_bits(),
                            "{id}/{side}/{route}/{tick}: facing");
                        assert_eq!(frame.root.yaw.to_bits(), expected.root.yaw.to_bits(),
                            "{id}/{side}/{route}/{tick}: yaw");
                        assert_eq!(frame.skinning.len(), expected.skinning.len(),
                            "{id}/{side}/{route}/{tick}: palette size");
                        for (bone, (a, b)) in frame.skinning.iter().zip(&expected.skinning).enumerate() {
                            assert_eq!(a.to_cols_array().map(f32::to_bits),
                                b.to_cols_array().map(f32::to_bits),
                                "{id}/{side}/{route}/{tick}: skinning[{bone}]");
                        }
                    }
                    m.step(&mut pad, &mut h);
                }
            }
        }
    }
    assert_eq!(packets, 18_440, "non-special packet count");
}
