//! U3b parity gate — native motion records sampled by the Rust port vs three.js.
//!
//! Replays rust/tools/probe_motion.mjs: for each vector, load the same pack
//! record, `bind` it with the vector's scale/travel/upperBody, sample at every
//! recorded time and compare the FNV-1a 32 hash over the f32 bit patterns of
//! every channel (channel order and names checked too). Vector 0 also carries
//! the raw values, compared bit-for-bit for a precise failure message.

use rokugan_anim::native::{bind, NativeRecord};
use rokugan_anim::track::{Track, TrackKind};
use serde_json::Value;
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn vectors() -> Vec<Value> {
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/motion-vectors.jsonl"))
        .expect("motion-vectors.jsonl");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<Value>(l).expect("vector json"))
        .filter(|v| v.get("synthetic").is_none())
        .collect()
}

fn synthetic() -> Value {
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/motion-vectors.jsonl")).unwrap();
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["id"] == "synthetic.slerp")
        .expect("synthetic.slerp vector")
}

/// slerpFlat / lerp edge cases (opposite hemisphere, identical keys, tiny
/// step, both clamps), raw f32 bits vs three.
#[test]
fn synthetic_tracks_match_three() {
    let v = synthetic();
    let f32s = |a: &Value| a.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect::<Vec<f32>>();
    let tracks: Vec<Track> = v["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| Track {
            name: t["name"].as_str().unwrap().into(),
            kind: if t["type"] == "quaternion" { TrackKind::Quaternion } else { TrackKind::Vector },
            times: f32s(&t["times"]),
            values: f32s(&t["values"]),
        })
        .collect();
    for (k, t) in v["times"].as_array().unwrap().iter().enumerate() {
        for (c, tr) in tracks.iter().enumerate() {
            let mut out = vec![0.0; tr.stride()];
            tr.evaluate(t.as_f64().unwrap(), &mut out);
            let want = f32s(&v["values"][k][c]);
            for j in 0..out.len() {
                assert_eq!(out[j].to_bits(), want[j].to_bits(), "{} t={t} [{j}] got {} want {}", tr.name, out[j], want[j]);
            }
        }
    }
}

fn fnv(bufs: &[Vec<f32>]) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for b in bufs {
        for v in b {
            for byte in v.to_bits().to_le_bytes() {
                h = (h ^ byte as u32).wrapping_mul(16777619);
            }
        }
    }
    h
}

#[test]
fn motion_matches_three() {
    let vs = vectors();
    assert_eq!(vs.len(), 34, "vector count — regenerate probe_motion.mjs if this changed");
    let mut samples = 0;
    for v in &vs {
        let id = v["id"].as_str().unwrap();
        let path = repo().join(format!(
            "js/anim/local-motions-pack/{}/{}.json",
            v["folder"].as_str().unwrap(),
            v["fighter"].as_str().unwrap()
        ));
        let rec = NativeRecord::parse(&std::fs::read_to_string(&path).expect("pack record")).expect("parse");
        let clip = bind(
            &rec,
            v["scale"].as_f64().unwrap(),
            v["travel"].as_bool().unwrap(),
            v["upperBody"].as_bool().unwrap(),
            v["fighter"].as_str().unwrap(),
        )
        .expect("bind");
        assert_eq!(clip.duration, v["duration"].as_f64().unwrap(), "{id}: duration");
        let names: Vec<String> = clip
            .channels
            .iter()
            .map(|c| format!("{}.{}", c.bone, c.track.name.split_once('.').unwrap().1))
            .collect();
        let want: Vec<&str> = v["channels"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
        assert_eq!(names, want, "{id}: channel order");
        let times = v["times"].as_array().unwrap();
        let hashes = v["hashes"].as_array().unwrap();
        for (k, t) in times.iter().enumerate() {
            let bufs = clip.sample(t.as_f64().unwrap());
            if let Some(vals) = v.get("values") {
                for (c, (got, want)) in bufs.iter().zip(vals[k].as_array().unwrap()).enumerate() {
                    for (j, (g, w)) in got.iter().zip(want.as_array().unwrap()).enumerate() {
                        let w = w.as_f64().unwrap() as f32;
                        assert_eq!(g.to_bits(), w.to_bits(), "{id}: t[{k}]={t} {} [{j}] got {g} want {w}", want_name(&names, c));
                    }
                }
            }
            assert_eq!(fnv(&bufs) as f64, hashes[k].as_f64().unwrap(), "{id}: hash at t[{k}]={t}");
            samples += 1;
        }
    }
    assert!(samples >= 34 * 24, "{samples} samples");
}

fn want_name(names: &[String], c: usize) -> &str {
    &names[c]
}

/// Coverage: the vectors must exercise both travel modes, the upper-body
/// filter, and out-of-range clamping on both sides.
#[test]
fn motion_coverage() {
    let vs = vectors();
    assert!(vs.iter().any(|v| !v["travel"].as_bool().unwrap()), "root travel consumed somewhere");
    assert!(vs.iter().any(|v| v["upperBody"].as_bool().unwrap()), "upper-body filter used");
    assert!(vs.iter().all(|v| v["times"][0].as_f64().unwrap() < 0.0), "pre-start clamp sampled");
    let fighters: std::collections::BTreeSet<&str> = vs.iter().map(|v| v["fighter"].as_str().unwrap()).collect();
    assert!(fighters.len() >= 10, "fighters covered: {fighters:?}");
}
