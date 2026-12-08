//! U3c sanity gate — the Rust rig vs three's GLTFLoader + live-fighter
//! `sizeBindPose`, within tolerance (ADR-012: three is a design reference,
//! not a bit-exact oracle).
//!
//! Replays rust/tools/probe_rig.mjs: each vector names the GLB it was made
//! from (repo-relative or absolute) plus its byte length and FNV-1a hash, so
//! the gate loads the same file and a stale vector is reported as such rather
//! than as a rig bug. Regenerate after the art changes:
//!   node rust/tools/probe_rig.mjs [glbDir] > rust/crates/scene/tests/rig-vectors.jsonl

use glam::Vec3;
use rokugan_scene::mixamo::{self, Form};
use rokugan_scene::rig::{default_standing_height, Rig};
use serde_json::Value;
use std::path::PathBuf;

/// World positions, bounds, inverse-bind elements (metres / unitless).
const TOL: f32 = 1e-5;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repo() -> PathBuf {
    manifest().join("../../..")
}

fn vectors() -> Vec<Value> {
    let text = std::fs::read_to_string(manifest().join("tests/rig-vectors.jsonl")).expect("rig-vectors.jsonl");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<Value>(l).expect("vector json"))
        .collect()
}

fn fnv(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c9dc5u32, |h, &b| (h ^ b as u32).wrapping_mul(16777619))
}

/// `PropertyBinding.sanitizeNodeName`: whitespace -> `_`, drop `[].:/`.
fn sanitize(name: &str) -> String {
    name.chars()
        .filter_map(|c| match c {
            c if c.is_whitespace() => Some('_'),
            '[' | ']' | '.' | ':' | '/' => None,
            c => Some(c),
        })
        .collect()
}

fn vec3(v: &Value) -> Vec3 {
    let a = v.as_array().expect("vec3 array");
    Vec3::new(a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32, a[2].as_f64().unwrap() as f32)
}

fn close3(got: Vec3, want: Vec3, what: &str) {
    assert!((got - want).abs().max_element() <= TOL, "{what}: got {got} want {want} (|d|={})", (got - want).abs().max_element());
}

/// Load the vector's GLB, checking it is the file the vector was made from.
fn load(v: &Value) -> Rig {
    let id = v["id"].as_str().unwrap();
    let rel = v["glb"].as_str().unwrap();
    let path = if PathBuf::from(rel).is_absolute() { PathBuf::from(rel) } else { repo().join(rel) };
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|e| panic!("{id}: {} unreadable ({e}) — regenerate rig-vectors.jsonl with rust/tools/probe_rig.mjs", path.display()));
    assert!(
        bytes.len() as u64 == v["glbBytes"].as_u64().unwrap() && fnv(&bytes) as u64 == v["glbFnv"].as_u64().unwrap(),
        "{id}: {} changed since the vectors were recorded — regenerate with rust/tools/probe_rig.mjs",
        path.display()
    );
    Rig::from_glb(&rokugan_scene::glb::Glb::parse(&bytes).expect("glb")).unwrap_or_else(|e| panic!("{id}: {e}"))
}

#[test]
fn vector_set_covers_the_roster() {
    let vs = vectors();
    let roster: Value =
        serde_json::from_str(&std::fs::read_to_string(repo().join("art/True3d/roster-receipt.json")).expect("roster receipt")).unwrap();
    let ids: Vec<&str> = roster["fighters"].as_array().unwrap().iter().map(|f| f["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 15, "roster size");
    let got: Vec<&str> = vs.iter().map(|v| v["id"].as_str().unwrap()).collect();
    let mut want = ids.clone();
    want.push("synthetic-mixamo65");
    assert_eq!(got, want, "vector ids — regenerate probe_rig.mjs if the roster changed");
    for v in &vs[..ids.len()] {
        let id = v["id"].as_str().unwrap();
        assert_eq!(default_standing_height(id), Some(v["height"].as_f64().unwrap() as f32), "{id}: default height vs js/body-scale.js");
    }
}

#[test]
fn rig_matches_three() {
    for v in &vectors() {
        let id = v["id"].as_str().unwrap();
        let mut rig = load(v);
        let bones = v["bones"].as_array().unwrap();
        assert_eq!(rig.bones.len(), bones.len(), "{id}: bone count");
        for (b, w) in rig.bones.iter().zip(bones) {
            assert_eq!(sanitize(&b.name), w["name"].as_str().unwrap(), "{id}: three's bone name");
            assert_eq!(b.canonical, w["canonical"].as_str().unwrap(), "{id}: canonical name");
            let parent = b.parent.map(|p| rig.bones[p].canonical.as_str());
            assert_eq!(parent, w["parent"].as_str(), "{id}: parent of {}", b.canonical);
        }
        let ends = bones.iter().filter(|b| mixamo::END_BONES.contains(&b["canonical"].as_str().unwrap())).count();
        let report = rig.mixamo_report();
        assert!(report.is_ok(), "{id}: mixamo report {report:?}");
        assert_eq!(report.form, Some(if ends == 3 { Form::Full } else { Form::NoEnds }), "{id}: form");

        assert_eq!(rig.geometry.positions.len() as u64, v["vertexCount"].as_u64().unwrap(), "{id}: vertices");
        assert_eq!(rig.geometry.indices.len() as u64, v["indexCount"].as_u64().unwrap(), "{id}: indices");
        let before = rig.bounds();
        close3(before.min, vec3(&v["boundsBefore"]["min"]), &format!("{id}: bounds min before"));
        close3(before.max, vec3(&v["boundsBefore"]["max"]), &format!("{id}: bounds max before"));
        for (i, w) in v["restWorld"].as_array().unwrap().iter().enumerate() {
            close3(rig.bone_position(i), vec3(w), &format!("{id}: rest world of {}", rig.bones[i].canonical));
        }

        let factor = rig.size_to_height(v["height"].as_f64().unwrap() as f32);
        let want = v["factor"].as_f64().unwrap() as f32;
        assert!((factor - want).abs() <= TOL, "{id}: factor {factor} want {want}");
        let after = rig.bounds();
        close3(after.min, vec3(&v["bounds"]["min"]), &format!("{id}: bounds min"));
        close3(after.max, vec3(&v["bounds"]["max"]), &format!("{id}: bounds max"));
        assert!((after.floor() - v["floor"].as_f64().unwrap() as f32).abs() <= TOL, "{id}: view.floor");
        assert!((after.height() - v["viewHeight"].as_f64().unwrap() as f32).abs() <= TOL, "{id}: view.height");
        for (i, w) in v["world"].as_array().unwrap().iter().enumerate() {
            close3(rig.bone_position(i), vec3(w), &format!("{id}: sized world of {}", rig.bones[i].canonical));
        }
        for (i, m) in v["inverseBind"].as_array().unwrap().iter().enumerate() {
            let got = rig.bones[i].inverse_bind.to_cols_array();
            for (k, e) in m.as_array().unwrap().iter().enumerate() {
                // Relative above 1: a 0.01-scaled Armature puts ~100 in these.
                let e = e.as_f64().unwrap() as f32;
                assert!((got[k] - e).abs() <= TOL * e.abs().max(1.0), "{id}: inverse bind of {} [{k}] got {} want {e}", rig.bones[i].canonical, got[k]);
            }
        }
        for s in v["samples"].as_array().unwrap() {
            let i = s["v"].as_u64().unwrap() as usize;
            close3(rig.geometry.positions[i], vec3(&s["p"]), &format!("{id}: vertex {i}"));
            let w = rig.geometry.weights[i].to_array();
            for (k, x) in s["w"].as_array().unwrap().iter().enumerate() {
                assert!((w[k] - x.as_f64().unwrap() as f32).abs() <= 1e-6, "{id}: weight {i}[{k}]");
            }
            let j: Vec<u64> = rig.geometry.joints[i].iter().map(|&x| x as u64).collect();
            let want: Vec<u64> = s["j"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
            assert_eq!(j, want, "{id}: joints {i}");
        }
    }
}
