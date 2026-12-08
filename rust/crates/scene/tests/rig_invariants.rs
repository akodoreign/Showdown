//! U3c Rust-native rig invariants (no JS involved): scale-to-height lands
//! on the target exactly, the bind pose is self-consistent after sizing, the
//! skeleton matches the Mixamo hierarchy, and the synthetic 65-bone fixture's
//! edge cases (Armature root base, children-first joint order, zero weights,
//! a socket node named like a bone) load correctly.

use glam::{Mat4, Vec4};
use rokugan_scene::mixamo::{self, Form};
use rokugan_scene::rig::{default_standing_height, Rig, FALLBACK_STANDING_HEIGHT};
use serde_json::Value;
use std::path::PathBuf;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every rig the vector file points at that is readable right now.
fn rigs() -> Vec<(String, f32, Rig)> {
    let text = std::fs::read_to_string(manifest().join("tests/rig-vectors.jsonl")).expect("rig-vectors.jsonl");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .map(|v| {
            let rel = v["glb"].as_str().unwrap();
            let path = if PathBuf::from(rel).is_absolute() { PathBuf::from(rel) } else { manifest().join("../../..").join(rel) };
            let id = v["id"].as_str().unwrap().to_owned();
            let rig = Rig::load(&path).unwrap_or_else(|e| panic!("{id}: {e}"));
            (id, v["height"].as_f64().unwrap() as f32, rig)
        })
        .collect()
}

fn synthetic() -> Rig {
    Rig::load(manifest().join("tests/synthetic-mixamo65.glb")).expect("synthetic fixture")
}

#[test]
fn size_to_height_hits_the_target() {
    for (id, height, mut rig) in rigs() {
        rig.size_to_height(height);
        let b = rig.bounds();
        assert!((b.height() - height).abs() <= 1e-5 * height, "{id}: measured {} want {height}", b.height());
        // Sizing again to the same height is (nearly) the identity.
        let again = rig.size_to_height(height);
        assert!((again - 1.0).abs() <= 1e-5, "{id}: re-size factor {again}");
        // Retuning to a different height scales the measured height to match.
        rig.size_to_height(1.5);
        assert!((rig.bounds().height() - 1.5).abs() <= 1e-5, "{id}: retuned height");
    }
}

#[test]
fn sized_bind_pose_is_consistent() {
    for (id, height, mut rig) in rigs() {
        rig.size_to_height(height);
        for b in &rig.bones {
            let m = b.world * b.inverse_bind;
            assert!(m.abs_diff_eq(Mat4::IDENTITY, 1e-4), "{id}: {} world*inverse_bind = {m}", b.canonical);
        }
        // At the bind pose, skinning reproduces the bind geometry.
        let n = rig.geometry.positions.len();
        for v in (0..n).step_by((n / 97).max(1)) {
            let (got, want) = (rig.skin_vertex(v), rig.geometry.positions[v]);
            assert!((got - want).abs().max_element() <= 1e-4, "{id}: skinned vertex {v} {got} vs {want}");
        }
        for w in &rig.geometry.weights {
            assert!((w.element_sum() - 1.0).abs() <= 1e-5, "{id}: weight row {w} not unit-sum");
        }
    }
}

#[test]
fn skeletons_follow_the_mixamo_hierarchy() {
    for (id, _, rig) in rigs() {
        let hips = rig.bone_index("Hips").unwrap_or_else(|| panic!("{id}: no Hips"));
        assert_eq!(rig.bones[hips].parent, None, "{id}: Hips is the root");
        for b in &rig.bones {
            let parent = b.parent.map(|p| rig.bones[p].canonical.as_str());
            assert_eq!(parent, mixamo::parent_of(&b.canonical), "{id}: parent of {}", b.canonical);
        }
        assert!(rig.bone("LeftHand").is_some() && rig.bone("RightToeBase").is_some(), "{id}: lookup by canonical name");
        assert!(rig.mixamo_report().is_ok(), "{id}: {:?}", rig.mixamo_report());
    }
}

#[test]
fn synthetic_fixture_edge_cases() {
    let rig = synthetic();
    assert_eq!(rig.mesh_name, "Body_Base");
    assert_eq!(rig.bones.len(), 65, "socket node must not become a bone");
    assert_eq!(rig.mixamo_report().form, Some(Form::Full));
    assert_eq!(rig.bones[0].canonical, "RightToe_End", "joints are listed children-first");
    let hips = rig.bone("Hips").unwrap();
    assert_eq!(hips.name, "mixamorig:Hips", "raw glTF name kept");
    assert!(!hips.root_base.abs_diff_eq(Mat4::IDENTITY, 1e-3), "Armature transform folded into the root base");
    // Hips sits 100 cm up the Z-up Armature: 1 m up in Y-up world space.
    assert!((rig.bone_position(rig.bone_index("Hips").unwrap()).y - 1.0).abs() < 1e-5);
    // Zero weight row (bone 7, first vertex) -> (1,0,0,0); (2,1,0,0) -> (2/3,1/3,0,0).
    assert_eq!(rig.geometry.weights[28], Vec4::X);
    assert!((rig.geometry.weights[1] - Vec4::new(2.0 / 3.0, 1.0 / 3.0, 0.0, 0.0)).abs().max_element() < 1e-6);
    assert!(rig.geometry.normals.is_some(), "normals read");
}

#[test]
fn default_heights() {
    assert_eq!(default_standing_height("natsuko"), Some(1.9050));
    assert_eq!(default_standing_height("nobody"), None);
    assert_eq!(FALLBACK_STANDING_HEIGHT, 1.78);
}

/// Negative check: a mis-parented skeleton is caught by the validator through
/// the rig API, not only in the unit tests.
#[test]
fn reparenting_a_bone_fails_validation() {
    let mut rig = synthetic();
    let arm = rig.bone_index("LeftArm").unwrap();
    rig.bones[arm].parent = rig.bone_index("Spine1");
    let report = rig.mixamo_report();
    assert!(!report.is_ok());
    assert_eq!(report.misparented.len(), 1);
    assert_eq!(report.misparented[0].bone, "LeftArm");
    assert_eq!(report.misparented[0].expected, Some("LeftShoulder"));
    assert_eq!(report.misparented[0].actual.as_deref(), Some("Spine1"));
}
