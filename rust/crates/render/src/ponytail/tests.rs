use super::*;
use crate::assets::{FighterAsset, repo_root};
use rokugan_scene::glb::Glb;
use std::collections::BTreeMap;

#[test]
fn chihaya_ponytail_packet_matches_frozen_vertex_flow_and_leaves_other_parts_exact() {
    // Numeric oracle: execute js/chihaya-ponytail.js against vendored Three,
    // identity inverse binds, yaw 1.02, holder size .91, Head stayed fixed.
    let rig = PonytailRig {
        head: 0,
        chest: 1,
        lower: 2,
        head_bind: Mat4::IDENTITY,
        chest_bind: Mat4::IDENTITY,
        scale: 0.91,
    };
    let lower = Mat4::from_translation(Vec3::new(0.14, 0.02, -0.03)) * Mat4::from_rotation_x(0.33);
    let normal = Vec3::new(0.3, 0.4, 0.5).normalize();
    let rest = [1.15, 0.85, 0.61, 1.54].map(|y| SkinVertex {
        position: (0.91 * Vec3::new(0.03, y, -0.16)).to_array(),
        normal: normal.to_array(),
        uv: [0.25, 0.75],
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    });
    let modes = [1.15, 0.85, 0.61, 1.54].map(|y| VertexMode::new(0, y));
    let modes: Vec<_> = modes
        .into_iter()
        .enumerate()
        .map(|(index, m)| VertexMode { index, ..m })
        .collect();
    let cases = [
        (
            1.0,
            [
                [0.175_651_4, 0.650_910_74, 0.030_586_99],
                [0.169_692_47, 0.650_910_74, 0.033_299_636],
            ],
            [0.143_581_39, 1.152_543_1, -0.006_163_669],
        ),
        (
            -1.0,
            [
                [0.173_432_28, 0.650_910_74, 0.029_345_706],
                [0.174_239_5, 0.650_910_74, 0.035_843_063],
            ],
            [0.146_476_02, 1.152_543_1, -0.004_544_536],
        ),
    ];
    for (facing, tips, mid) in cases {
        let model = Mat4::from_scale(Vec3::new(facing, 1.0, 1.0)) * Mat4::from_rotation_y(1.02);
        let mut state = PonytailState::default();
        for (tick, angle) in [0.0, 0.9, -0.9, -0.9].into_iter().enumerate() {
            let base = [Mat4::IDENTITY, Mat4::from_rotation_y(angle), lower];
            state.update(rig, tick as f64 / 60.0, model, &base);
            if tick < 2 {
                continue;
            }
            let packet = state.draw_palette(&base);
            let mut out = rest;
            Deform::from_packet(packet[0], packet[3..].try_into().unwrap())
                .write(&rest, &modes, &mut out);
            let pos = |i: usize| Vec3::from_array(out[i].position) / rig.scale;
            assert!(
                pos(2).abs_diff_eq(Vec3::from_array(tips[tick - 2]), 2e-6),
                "{facing}, {tick}: {:?}",
                pos(2)
            );
            if tick == 3 {
                assert!(pos(0).abs_diff_eq(Vec3::from_array(mid), 2e-6));
                assert!(
                    Vec3::from_array(out[0].normal)
                        .abs_diff_eq(Vec3::new(-0.143_116_2, 0.536_851_35, 0.831_449_57), 2e-6)
                );
                assert!(
                    Vec3::from_array(out[2].normal)
                        .abs_diff_eq(Vec3::new(0.424_264_07, 0.306_029_38, 0.852_259_34), 2e-6)
                );
                assert_eq!(
                    out[3].position, rest[3].position,
                    "tagged roots stay at Head"
                );
            }
        }
    }

    let root = repo_root().unwrap();
    let asset = FighterAsset::load_id(&root, "chihaya").unwrap();
    let glb = Glb::load(root.join("art/True3d/hair/chihaya/portrait.glb")).unwrap();
    let mut expected = BTreeMap::new();
    let mut donors = Vec::new();
    // Original batches have one primitive per node and reverse scene order.
    for i in glb.scene_nodes(glb.scene()).unwrap().into_iter().rev() {
        let node = glb.node(i).unwrap();
        let mesh = glb.mesh(node.mesh.unwrap()).unwrap();
        let [p] = mesh["primitives"].as_array().unwrap().as_slice() else {
            panic!("portrait topology changed")
        };
        let donor = glb.json["nodes"][i]["extras"]["chihayaFlow"].as_bool() == Some(true);
        if donor {
            donors.push(node.name.unwrap());
        }
        let positions = p["attributes"]["POSITION"].as_u64().unwrap() as usize;
        let count = glb.read_f32(positions).unwrap().len() / 3;
        expected
            .entry(p["material"].as_u64().unwrap())
            .or_insert_with(Vec::new)
            .extend(std::iter::repeat_n(donor, count));
    }
    donors.sort_unstable();
    assert_eq!(
        donors,
        (0..15)
            .map(|i| format!("PonyFall{i:02}"))
            .collect::<Vec<_>>()
    );
    let surfaces: Vec<_> = asset.surfaces().collect();
    assert_eq!(surfaces.len(), expected.len() + 1);
    assert!(surfaces[0].ponytail.is_empty(), "Body_Base must not morph");
    let deform = Deform::from_packet(
        Mat4::IDENTITY,
        [
            Mat4::IDENTITY,
            lower,
            Mat4::from_translation(Vec3::X * 0.03),
        ],
    );
    for (surface, mask) in surfaces[1..].iter().zip(expected.values()) {
        let mut out = surface.vertices.to_vec();
        assert_eq!(out.len(), mask.len());
        assert!(
            surface.ponytail.iter().map(|m| m.index).eq(mask
                .iter()
                .enumerate()
                .filter_map(|(i, yes)| yes.then_some(i)))
        );
        assert!(
            surface
                .ponytail
                .windows(2)
                .all(|pair| pair[1].index == pair[0].index + 1)
        );
        deform.write(surface.vertices, surface.ponytail, &mut out);
        let mut moved = 0;
        for (i, (v, rest)) in out.iter().zip(surface.vertices).enumerate() {
            assert_eq!(
                (v.uv, v.joints, v.weights),
                (rest.uv, rest.joints, rest.weights)
            );
            if !mask[i] {
                assert_eq!(
                    v, rest,
                    "untagged crown, bangs, temples and tie are byte-identical"
                );
            } else if v.position != rest.position {
                moved += 1;
            }
        }
        if mask.iter().any(|&b| b) {
            assert!(moved > 0);
        }
    }
}
