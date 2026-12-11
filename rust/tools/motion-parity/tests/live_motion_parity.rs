//! Frozen JS live-fighter oracle comparator (distinct from motion-bank interpolation parity).
#[path = "live_motion_parity/compare.rs"]
mod compare;
use compare::*;
use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use std::{
    env,
    fs::File,
    io::{BufRead, BufReader, Cursor},
    path::PathBuf,
};

fn pose(t: [f64; 3], q: DQuat, s: [f64; 3]) -> Trs {
    let q = q.to_array();
    [t[0], t[1], t[2], q[0], q[1], q[2], q[3], s[0], s[1], s[2]]
}
fn neutral() -> Trs {
    pose([0.; 3], DQuat::IDENTITY, [1.; 3])
}
fn rig_fixture() -> Rig {
    let n = |name: &str, parent, joint, rest| Node {
        name: name.into(),
        parent,
        joint,
        rest,
    };
    Rig {
        nodes: vec![
            n("mixamorig:Hips", None, true, neutral()),
            n(
                "unanimated spacer",
                Some(0),
                false,
                pose([0., 0.5, 0.], DQuat::from_rotation_y(0.3), [1.; 3]),
            ),
            n(
                "mixamorig:Spine",
                Some(1),
                true,
                pose([0., 0.5, 0.], DQuat::IDENTITY, [1.; 3]),
            ),
        ],
        bind: "a".repeat(64),
        plane: "fixture".into(),
        basis: DQuat::IDENTITY,
        metres: 1.,
        row_major: false,
    }
}
fn fixture_frame(r: &Rig, tick: u64) -> Frame {
    let place = pose([2., 0., 3.], DQuat::from_rotation_y(0.7), [-1., 1., 1.]);
    let local = std::iter::once(place)
        .chain(r.nodes.iter().map(|n| n.rest))
        .collect::<Vec<_>>();
    Frame {
        scenario: "fixture/transition/p2".into(),
        slot: 2,
        facing: -1,
        wall: tick,
        sim: tick.saturating_sub(1),
        sf: tick as f64,
        mf: 0.,
        state: "idle".into(),
        mv: None,
        source: json!([{"source":"idle","provider":"fixture"}]),
        world: r.fk(&local).unwrap(),
        local,
    }
}
fn frame_json(f: &Frame, row_major: bool) -> Value {
    let nodes = f
        .local
        .iter()
        .zip(&f.world)
        .map(|(p, w)| {
            p.iter()
                .copied()
                .chain(if row_major { w.transpose() } else { *w }.to_cols_array())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    json!({"scenario_id":f.scenario,"actor_slot":f.slot,"facing":f.facing,"wall_tick":f.wall,"sim_tick":f.sim,
        "state":f.state,"sf":f.sf,"mf":f.mf,"move":f.mv,"source":f.source,"nodes":nodes})
}
fn options(layout: &str, units: &str, plane: &str) -> Value {
    json!({"hz":60,"worldMatrix":layout,"worldUnit":units,"axes":"+X arena right, +Y up, +Z depth","plane":plane})
}
fn doc(r: &Rig) -> Value {
    let nodes = r
        .nodes
        .iter()
        .map(|n| json!({"name":n.name,"parent":n.parent,"joint":n.joint,"rest":n.rest}))
        .collect::<Vec<_>>();
    json!({"bindSha":r.bind,"issues":[],"nodes":nodes})
}

#[test]
fn quaternion_sign_does_not_change_rotation() {
    let q = [0.0, 0.6, 0.0, 0.8];
    assert!(angle(q, q.map(|v| -v)).unwrap() < 1e-13);
    assert!(angle([0.; 4], q).is_err());
}
#[test]
fn projection_through_unanimated_intermediate_and_mirror() {
    let rig = rig_fixture();
    let f = fixture_frame(&rig, 1);
    // Unit parent X is mirrored, while the 0.5 + 0.5 m spacer chain is not.
    assert!((f.world[3].w_axis.truncate() - DVec3::new(2., 1., 3.)).length() < 1e-12);
    assert!(f.world[3].determinant() < 0.);
    let mut bad = f.clone();
    bad.world[3] = f.world[1] * matrix(f.local[3]);
    let e = rig.verify(&bad).unwrap_err();
    assert!(e.contains("Spine") && e.contains("FK/world/layout"), "{e}");
}
#[test]
fn row_major_centimetres_are_read_as_metres() {
    let metres = rig_fixture();
    let f = fixture_frame(&metres, 1);
    let mut cm = metres.clone();
    for n in &mut cm.nodes {
        for x in &mut n.rest[..3] {
            *x *= 100.;
        }
    }
    let cm = Rig::parse(&doc(&cm), &options("row-major", "centimetre", "fixture")).unwrap();
    let mut converted = f.clone();
    for p in &mut converted.local {
        for x in &mut p[..3] {
            *x *= 100.;
        }
    }
    converted.world = cm.fk(&converted.local).unwrap();
    let row = frame_json(&converted, true);
    let parsed = Frame::parse(&row, &cm).unwrap();
    assert_eq!(
        Compare::new(&metres, &cm, Mode::Exact)
            .unwrap()
            .frame(&f, &parsed),
        Ok(2)
    );
    let bad = Frame::parse(&frame_json(&converted, false), &cm).unwrap();
    assert!(cm.verify(&bad).unwrap_err().contains("layout"));
}
#[test]
fn different_bind_roll_and_stage_basis_compare_shared_delta() {
    let a = rig_fixture();
    let mut b = a.clone();
    b.bind = "b".repeat(64);
    b.nodes[1].rest = pose([0., 0.71, 0.], DQuat::from_rotation_x(-0.76), [1.; 3]);
    b.nodes[2].rest = pose([0., 0.62, 0.], DQuat::from_rotation_z(0.93), [1.; 3]);
    let mut metadata = options("column-major", "metre", "different plane");
    metadata["axesToCommon"] =
        json!(DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2).to_array());
    let b = Rig::parse(&doc(&b), &metadata).unwrap();
    let sample = |r: &Rig, physical: DQuat| {
        let mut f = fixture_frame(r, 8);
        let from = |p: Trs| DQuat::from_array(p[3..7].try_into().unwrap());
        let world = r.basis * from(f.local[1]) * from(f.local[2]) * from(f.local[3]);
        let local = from(f.local[3]) * world.conjugate() * physical * world;
        f.local[3][3..7].copy_from_slice(&local.to_array());
        f.world = r.fk(&f.local).unwrap();
        f
    };
    let target = DQuat::from_rotation_x(0.4);
    let x = sample(&a, target);
    let y = sample(&b, target);
    assert!(Compare::new(&a, &b, Mode::Exact).is_err());
    let gate = Compare::new(&a, &b, Mode::RestAxis).unwrap();
    assert_eq!(gate.frame(&x, &y), Ok(2));
    let wrong_axis = sample(&b, DQuat::from_rotation_z(0.4));
    assert!(gate.frame(&x, &wrong_axis).unwrap_err().contains("Spine"));
}
#[test]
fn missing_and_ambiguous_channels_are_errors() {
    let a = rig_fixture();
    let mut b = a.clone();
    b.nodes[2].name = "Head".into();
    let err = Compare::new(&a, &b, Mode::Exact).err().unwrap();
    assert!(err.contains("Spine") && err.contains("Head"), "{err}");
    b.nodes[2].name = "mixamorig1Hips".into();
    let err = Compare::new(&a, &b, Mode::Exact).err().unwrap();
    assert!(err.contains("ambiguous channel Hips"), "{err}");
}
#[test]
fn first_diverging_frame_and_bone_in_perturbed_fixture() {
    let r = rig_fixture();
    let a = (11..=14).map(|t| fixture_frame(&r, t)).collect::<Vec<_>>();
    let mut b = a.clone();
    b[0].local[3][3..7].iter_mut().for_each(|v| *v = -*v);
    b[1].local[3][3..7].copy_from_slice(&DQuat::from_rotation_x(0.075).to_array());
    b[1].world = r.fk(&b[1].local).unwrap();
    b[2].local[1][3..7].copy_from_slice(&DQuat::from_rotation_x(0.5).to_array());
    b[2].world = r.fk(&b[2].local).unwrap();
    let stream = |v: &[Frame]| {
        Cursor::new(
            v.iter()
                .map(|f| frame_json(f, false).to_string())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    };
    let gate = Compare::new(&r, &r, Mode::Exact).unwrap();
    assert_eq!(gate.lines(stream(&a), stream(&a)), Ok((4, 8)));
    assert!(
        gate.lines(stream(&a), stream(&a[..3]))
            .unwrap_err()
            .contains("frame count")
    );
    assert!(
        gate.lines(stream(&[]), stream(&[]))
            .unwrap_err()
            .contains("empty")
    );
    let err = gate.lines(stream(&a), stream(&b)).unwrap_err();
    assert!(
        err.contains("wall=12 sim=11")
            && err.contains("mixamorig:Spine")
            && err.contains("rotation_rad=0.07500000"),
        "{err}"
    );
    println!("expected perturbation: {err}");
}
fn env_path(k: &str) -> PathBuf {
    env::var_os(k)
        .map(PathBuf::from)
        .unwrap_or_else(|| panic!("set {k}"))
}
fn read_json(k: &str) -> Value {
    serde_json::from_reader(File::open(env_path(k)).unwrap()).unwrap()
}
#[test]
#[ignore = "requires exported trace; use MOTION_JS_FORMAT, MOTION_JS_BIND and MOTION_JS_JSONL"]
fn validate_live_js_vectors() {
    let r = Rig::parse(
        &read_json("MOTION_JS_BIND"),
        &read_json("MOTION_JS_FORMAT")["format"],
    )
    .unwrap();
    let input = BufReader::new(File::open(env_path("MOTION_JS_JSONL")).unwrap());
    let compare = Compare::new(&r, &r, Mode::Exact).unwrap();
    // This is a schema/FK self-check, not cross-engine parity.
    let mut count = 0;
    let mut bones = 0;
    for l in input.lines() {
        let f = Frame::line(&l.unwrap(), &r).unwrap();
        bones += compare.frame(&f, &f).unwrap();
        count += 1;
    }
    assert!(count > 0);
    println!("validating JS capture only: {count} rows, {bones} joint frames");
}
#[test]
#[ignore = "requires two independent matched trace files; fails on first real divergence"]
fn compare_external_traces() {
    let a = Rig::parse(
        &read_json("MOTION_JS_BIND"),
        &read_json("MOTION_JS_FORMAT")["format"],
    )
    .unwrap();
    let b = Rig::parse(
        &read_json("MOTION_NATIVE_BIND"),
        &read_json("MOTION_NATIVE_FORMAT")["format"],
    )
    .unwrap();
    let mode = if env::var("MOTION_PARITY_REST_AXIS").as_deref() == Ok("1") {
        Mode::RestAxis
    } else {
        Mode::Exact
    };
    let read = |k| BufReader::new(File::open(env_path(k)).unwrap());
    let gate = Compare::new(&a, &b, mode).unwrap_or_else(|e| panic!("rig parity blocked: {e}"));
    let (n, b) = gate
        .lines(read("MOTION_JS_JSONL"), read("MOTION_NATIVE_JSONL"))
        .unwrap_or_else(|e| panic!("parity divergence: {e}"));
    println!("{mode:?}: {n} rows, {b} joint comparisons");
}

#[path = "live_motion_parity/native.rs"]
mod native;
#[path = "live_motion_parity/replay.rs"]
mod replay;
