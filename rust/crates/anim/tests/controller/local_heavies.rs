//! CPU body packets: the wave-8 audit's match fixture and 12-vertex shape metric.
//! At the anim crate boundary, PoseFrame supplies the palette and placement
//! consumed by MatchRuntime::render_instances. Props are not needed for this
//! metric: all later body seating is a rigid translation, which cancels out.
use super::*;
use glam::{Mat4, Vec3};
use rokugan_sim::fighter::NoopHooks;

struct JumpPad(bool);
impl InputSource for JumpPad {
    fn pressed(&mut self, _: i32, _: &str) -> bool {
        false
    }
    fn cur(&mut self, side: i32) -> RawPad {
        RawPad {
            up: side == 1 && self.0,
            ..RawPad::default()
        }
    }
}

pub(super) fn packet(rig: &Rig, frame: &PoseFrame) -> [Vec3; 12] {
    let g = &rig.geometry;
    let place = Mat4::from_translation(frame.root.position)
        * Mat4::from_scale(Vec3::new(frame.root.facing, 1., 1.))
        * Mat4::from_rotation_y(frame.root.yaw);
    std::array::from_fn(|k| {
        let v = k * g.positions.len() / 12;
        let p = (0..4)
            .map(|j| {
                frame.skinning[usize::from(g.joints[v][j])].transform_point3(g.positions[v])
                    * g.weights[v][j]
            })
            .sum();
        place.transform_point3(p)
    })
}

pub(super) fn delta_shape(entry: &[Vec3; 12], now: &[Vec3; 12]) -> f32 {
    (0..12)
        .flat_map(|a| (a + 1..12).map(move |b| (a, b)))
        .map(|(a, b)| (now[a].distance(now[b]) - entry[a].distance(entry[b])).abs())
        .fold(0., f32::max)
}

fn replay(route: &'static str, threshold: f32) {
    let air = route == "jHeavy";
    let mut failures = Vec::new();
    for def in &data::ROSTER {
        let id = def.id;
        let actor = data::ROSTER.iter().position(|d| d.id == id).unwrap();
        let dummy = data::ROSTER.get(actor ^ 1).unwrap_or(&data::ROSTER[0]).id;
        let rig = load_rig(id);
        let mut c = AnimationController::new(id, open_lib()).unwrap();
        c.bind(&rig).unwrap();
        for facing in [-1., 1.] {
            let mut h = NullHooks;
            let opts = MatchOpts {
                cpu1: false,
                cpu2: false,
                ..MatchOpts::new(id, dummy, 0x8765)
            };
            let mut m = Match::new(&mut h, opts);
            m.phase = "fight";
            for (i, f) in m.f.iter_mut().enumerate() {
                f.facing = if i == 0 { facing } else { -facing };
                f.x = -f.facing * 2.2;
                f.to_neutral();
            }
            c.reset_playback();
            let mut pad = JumpPad(false);
            for i in 0..if air { 23 } else { 15 } {
                pad.0 = i == 15;
                m.step(&mut pad, &mut h);
                c.update(&m.f[0], &ctx("fight", m.pf, HitRole::Standing))
                    .unwrap();
            }
            assert_eq!(!m.f[0].grounded(), air);
            m.f[0].start_normal(route, 1., &mut NoopHooks);
            let mov = m.f[0].move_.clone().unwrap();
            // Frozen gallery sample_mf: round(k * last_move_frame / 5).
            let marks =
                std::array::from_fn::<_, 6, _>(|k| (k as f64 * (mov.total - 1.) / 5.).round());
            let mut points = Vec::new();
            let mut prior = -1.;
            let mut advances = true;
            let mut gap_free = true;
            while m.f[0].state == State::Attack {
                let f = &m.f[0];
                let tick = ctx("fight", m.pf, HitRole::Standing);
                let frame = c.update(f, &tick).unwrap();
                let sel = c.selection();
                assert!(frame.is_finite());
                assert_eq!(frame.root.facing, facing as f32);
                assert_eq!(frame.root.position.x, f.x as f32);
                assert_eq!(frame.root.position.z, f.z as f32);
                if !f.grounded() {
                    assert_eq!(frame.root.position.y, f.y as f32);
                }
                advances &=
                    sel.clip_time > prior && (sel.clip_time - f.mf as f32 / 60.).abs() < 1e-6;
                gap_free &= !sel.gap;
                prior = sel.clip_time;
                if marks.contains(&f.mf) {
                    points.push(packet(&rig, &frame));
                }
                if f.mf == mov.startup + 1. {
                    let repeated = c.update(f, &tick).unwrap();
                    assert_eq!(repeated.bones, frame.bones, "same-tick contact changed");
                    assert_eq!(c.selection().clip_time, prior);
                }
                m.step(&mut pad, &mut h);
            }
            assert_eq!(
                points.len(),
                marks.len(),
                "{id} {route} {facing}: gallery mf coverage"
            );
            let shape = points
                .iter()
                .skip(1)
                .map(|p| delta_shape(&points[0], p))
                .fold(0., f32::max);
            eprintln!("local-heavy {id} {route} {facing:+} {shape:.7} {advances} {gap_free}");
            if !advances || !gap_free || shape < threshold {
                failures.push(format!("{id}/{route}/{facing:+}: shape={shape:.7} (min {threshold}), advances={advances}, gap_free={gap_free}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn local_heavy_crouch_body_packets() {
    replay("crHeavy", 0.12);
}

#[test]
fn local_heavy_air_body_packets() {
    replay("jHeavy", 0.14);
}
