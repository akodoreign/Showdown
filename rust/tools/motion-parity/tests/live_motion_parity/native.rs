//! Bounded real native controller witness, independently replaying the JS default
//! intro tape in both slots. This is pre-App post-fit, not a RenderInstance dump.
use super::*;
use rokugan_anim::{
    controller::{AnimationController, MatchContext},
    library::MotionLibrary,
};
use rokugan_scene::rig::{Rig as NativeRig, Transform};
use rokugan_sim::{
    data,
    input::{InputSource, RawPad},
    matchsim::{EmitPayload, Match, MatchHooks, MatchOpts},
};
use std::io::Write;

pub(super) struct NoIo;
impl InputSource for NoIo {
    fn cur(&mut self, _: i32) -> RawPad {
        RawPad::default()
    }
    fn pressed(&mut self, _: i32, _: &str) -> bool {
        false
    }
}
impl MatchHooks for NoIo {
    fn voice(&mut self, _: &str, _: &str, _: i32, _: f64, _: Option<f64>) -> Option<f64> {
        Some(0.)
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
pub(super) fn pack(t: Transform) -> Trs {
    pose(
        t.translation.as_dvec3().to_array(),
        t.rotation.as_dquat(),
        t.scale.as_dvec3().to_array(),
    )
}
pub(super) fn bind_nodes(r: &NativeRig) -> (Vec<Node>, Vec<Option<usize>>) {
    fn add(i: usize, r: &NativeRig, order: &mut Vec<usize>) {
        if order.contains(&i) {
            return;
        }
        if let Some(p) = r.bones[i].parent {
            add(p, r, order);
        }
        order.push(i);
    }
    let mut order = Vec::new();
    for i in 0..r.bones.len() {
        add(i, r, &mut order);
    }
    let mut nodes = vec![Node {
        name: "<controller model yaw>".into(),
        parent: None,
        joint: false,
        rest: neutral(),
    }];
    let mut slots = vec![None];
    let mut index = vec![0; r.bones.len()];
    for i in order {
        let b = &r.bones[i];
        let parent = b.parent.map_or(0, |x| index[x]);
        let parent = if b.parent.is_none() && b.root_base != glam::Mat4::IDENTITY {
            let (s, q, t) = b.root_base.to_scale_rotation_translation();
            let rest = pose(
                t.as_dvec3().to_array(),
                q.as_dquat(),
                s.as_dvec3().to_array(),
            );
            assert!(
                (matrix(rest) - b.root_base.as_dmat4())
                    .to_cols_array()
                    .into_iter()
                    .all(|v| v.abs() < 1e-5),
                "unsupported native root_base shear"
            );
            nodes.push(Node {
                name: format!("<root_base for {}>", b.name),
                parent: Some(0),
                joint: false,
                rest,
            });
            slots.push(None);
            nodes.len() - 1
        } else {
            parent
        };
        index[i] = nodes.len();
        nodes.push(Node {
            name: b.name.clone(),
            parent: Some(parent),
            joint: true,
            rest: pack(b.local),
        });
        slots.push(Some(i));
    }
    (nodes, slots)
}

#[test]
#[ignore = "real bounded negative gate: MOTION_JS_JSONL must contain both Natsuko intro-idle blocks; see handoff"]
fn bounded_native_controller_intro() {
    let j = Rig::parse(
        &read_json("MOTION_JS_BIND"),
        &read_json("MOTION_JS_FORMAT")["format"],
    )
    .unwrap();
    let id = "natsuko";
    let archive = env_path("MOTION_BODY_ARCHIVE");
    let asset = archive.join("art/True3d/natsuko/natsuko_base.glb");
    let mut rig = NativeRig::load(&asset).unwrap();
    rig.size_to_height(data::standing_height(id) as f32);
    rig.update_world();
    let (nodes, bones) = bind_nodes(&rig);
    let r = Rig {
        nodes,
        bind: String::new(),
        plane: "native-controller-poseframe".into(),
        basis: DQuat::IDENTITY,
        metres: 1.,
        row_major: false,
    };
    let gate =
        Compare::new(&j, &r, Mode::RestAxis).unwrap_or_else(|e| panic!("rig parity blocked: {e}"));
    let parse = BufReader::new(File::open(env_path("MOTION_JS_JSONL")).unwrap());
    let mut expected = [Vec::new(), Vec::new()];
    for line in parse.lines() {
        let line = line.unwrap();
        let row: Value = serde_json::from_str(&line).unwrap();
        let f = Frame::parse(&row, &j).unwrap();
        assert_eq!(f.scenario, format!("{id}/intro-idle/p{}", f.slot));
        assert_eq!(row["input"], json!([{}, {}]));
        expected[f.slot as usize - 1].push(f);
    }
    assert!(
        expected.iter().all(|v| v.len() == 133),
        "expected both complete 133-tick tapes"
    );
    let mut opts = MatchOpts::new(id, id, 12345);
    opts.timer = 0.;
    opts.rounds = 1.;
    let mut hooks = NoIo;
    let mut input = NoIo;
    let mut m = Match::new(&mut hooks, opts);
    let lib = || MotionLibrary::open(archive.join("js/anim/local-motions-pack")).unwrap();
    let mut ctrls = [
        AnimationController::new(id, lib()).unwrap(),
        AnimationController::new(id, lib()).unwrap(),
    ];
    for c in &mut ctrls {
        c.bind(&rig).unwrap();
    }
    let mut admitted = 0;
    let mut first = [None, None];
    let mut joined = 0;
    let mut output = [Vec::new(), Vec::new()];
    for wall in 1..=133 {
        if m.freeze <= 0. && m.hitstop <= 0. && (m.slow <= 0. || (m.slow - 1.) % 3. == 0.) {
            admitted += 1;
        }
        m.step(&mut input, &mut hooks);
        for (i, c) in ctrls.iter_mut().enumerate() {
            let f = &m.f[i];
            let ctx = MatchContext {
                phase: m.phase,
                pf: m.pf,
                fight_frame: m.fight_frame,
                ko_winner: m.ko_winner,
                ko_loser: m.ko_loser,
                hit_role: f.visual_hit_role,
            };
            let packet = c.update(&m.f[i], &ctx).unwrap();
            let sel = c.selection();
            let place = pose(
                packet.root.position.as_dvec3().to_array(),
                DQuat::IDENTITY,
                [packet.root.facing as f64, 1., 1.],
            );
            let yaw = pose(
                [0.; 3],
                DQuat::from_rotation_y(packet.root.yaw as f64),
                [1.; 3],
            );
            let mut local = vec![place, yaw];
            for (i, index) in bones.iter().enumerate().skip(1) {
                local.push(index.map_or(r.nodes[i].rest, |j| pack(packet.bones[j])));
            }
            let model = matrix(place) * matrix(yaw);
            let mut world = r.fk(&local).unwrap();
            let mut packet_matrices = 0;
            for (i, index) in bones.iter().enumerate() {
                if let Some(j) = index {
                    world[i + 1] = model
                        * (packet.skinning[*j] * rig.bones[*j].inverse_bind.inverse()).as_dmat4();
                    packet_matrices += 1;
                }
            }
            assert_eq!(packet_matrices, rig.bones.len());
            let actual = Frame {
                scenario: format!("{id}/intro-idle/p{}", i + 1),
                slot: (i + 1) as u64,
                wall,
                sim: admitted,
                facing: f.facing as i64,
                state: f.state.as_str().into(),
                sf: f.sf,
                mf: f.mf,
                mv: f.move_.as_ref().map(|p| p.name.into()),
                source: json!([{"source":sel.source,"provider":sel.folder,"seconds":sel.clip_time,"gap":sel.gap,"note":sel.note}]),
                local,
                world,
            };
            let want = &expected[i][(wall - 1) as usize];
            assert_eq!(
                (
                    want.wall,
                    want.sim,
                    want.sf,
                    want.mf,
                    want.state.as_str(),
                    want.facing
                ),
                (
                    actual.wall,
                    actual.sim,
                    actual.sf,
                    actual.mf,
                    actual.state.as_str(),
                    actual.facing
                ),
                "join {}",
                actual.label()
            );
            joined += 1;
            r.verify(&actual).unwrap();
            if first[i].is_none() {
                first[i] = gate.frame(want, &actual).err();
            }
            output[i].push(frame_json(&actual, false));
        }
    }
    if let Some(dir) = env::var_os("MOTION_NATIVE_OUT").map(PathBuf::from) {
        std::fs::create_dir_all(&dir).unwrap();
        let mut bind = doc(&r);
        bind["bodySource"] = json!(asset);
        bind["expectedOracleBodySha256"] = read_json("MOTION_JS_BIND")["bodySha"].clone();
        for (i, index) in bones.iter().enumerate() {
            if let Some(j) = index {
                bind["nodes"][i]["inverseBind"] = json!(rig.bones[*j].inverse_bind.to_cols_array());
            }
        }
        // Empty hash is a fail-closed placeholder; hash the actual native node
        // table before this capture may be passed to compare_external_traces.
        std::fs::write(
            dir.join("rig.json"),
            serde_json::to_vec_pretty(&bind).unwrap(),
        )
        .unwrap();
        std::fs::write(
            dir.join("format.json"),
            serde_json::to_vec_pretty(&json!({"format":options("column-major","metre",&r.plane)}))
                .unwrap(),
        )
        .unwrap();
        let mut file = File::create(dir.join("intro.jsonl")).unwrap();
        for row in output.into_iter().flatten() {
            writeln!(file, "{row}").unwrap();
        }
    }
    println!(
        "joined {joined} real native frames (pre-app PoseFrame); one first divergence per slot follows"
    );
    for e in first.iter().flatten() {
        println!("{e}");
    }
    assert!(
        first.iter().all(Option::is_none),
        "native rotations diverge; no accepted exceptions"
    );
}
