use super::*;

#[test]
fn companion_gendo_mask_recovers_authored_texels() {
    let asset = FighterAsset::load_id(&repo_root().unwrap(), "gendo").unwrap();
    let mut parts = asset.surfaces();
    assert!(
        parts.next().unwrap().companion.is_none(),
        "body must keep its existing shader"
    );
    for _ in 0..2 {
        let s = parts.next().unwrap();
        let m = s.companion.unwrap();
        let coverage = |cutoff: f32| {
            s.base_color
                .rgba
                .chunks_exact(4)
                .filter(|px| px[3] as f32 / 255. >= cutoff)
                .count()
        };
        assert_eq!((coverage(0.5), coverage(m.params.cutoff)), (137242, 141372));
        assert_eq!(m.params.cutoff, 0.375);
        let normal = m.normal.as_ref().unwrap();
        assert_eq!(
            (normal.width, normal.height, m.params.normal_scale),
            (512, 256, 1.)
        );
        assert!(m.metallic_roughness.is_none());
    }
    assert_eq!(
        parts.next().unwrap().companion.unwrap().params.cutoff,
        0.,
        "opaque fringe has no test"
    );
}

#[test]
fn companion_guard_carries_linear_data_maps() {
    let path = repo_root()
        .unwrap()
        .join("art/True3d/natsuko/wardrobe/Armor_Shoulder_R.glb");
    let glb = Glb::load(&path).unwrap();
    let asset = RigidAsset::load(&path).unwrap();
    let m = asset.surfaces().next().unwrap().companion.unwrap();
    assert!(
        m.normal.as_ref() == Some(&decode_image(&glb, 2, path.parent()).unwrap()),
        "missing/different authored tangent normal"
    );
    assert!(
        m.metallic_roughness.as_ref() == Some(&decode_image(&glb, 1, path.parent()).unwrap()),
        "missing/different authored linear G/B map"
    );
    assert_eq!(
        (
            m.params.cutoff,
            m.params.roughness,
            m.params.metallic,
            m.params.normal_scale
        ),
        (0., 1., 0.47, 0.65)
    );
    let bw = TextureImage {
        width: 2,
        height: 1,
        rgba: vec![0, 0, 0, 255, 255, 255, 255, 255],
    };
    assert_eq!(bw.filtered_mips(false)[1].rgba, [128, 128, 128, 255]);
    assert_eq!(bw.filtered_mips(true)[1].rgba, [188, 188, 188, 255]);
    // An unreferenced WGSL declaration is not a routed map. Check actual
    // fragment-stage resource usage in the composed scene module on the CPU.
    use wgpu::naga::{front::wgsl, valid};
    let module = wgsl::parse_str(crate::backdrop::SCENE_SHADER).unwrap();
    let info = valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::default(),
    )
    .validate(&module)
    .unwrap();
    let ep = module
        .entry_points
        .iter()
        .position(|e| e.name == "fs_companion")
        .unwrap();
    let mut bindings: Vec<_> = module
        .global_variables
        .iter()
        .filter_map(|(h, g)| {
            let b = g.binding.as_ref()?;
            (b.group == 3 && !info.get_entry_point(ep)[h].is_empty()).then_some(b.binding)
        })
        .collect();
    bindings.sort_unstable();
    assert_eq!(bindings, [0, 1, 2]);
}

#[test]
fn companion_jitte_uses_polished_steel_not_cloth() {
    let path = repo_root()
        .unwrap()
        .join("art/True3d/gendo/weapons/gendo_jitte.glb");
    let asset = RigidAsset::load(&path).unwrap();
    let packets: Vec<_> = asset
        .surfaces()
        .map(|s| {
            let m = s.companion.unwrap();
            assert!(m.normal.is_none() && m.metallic_roughness.is_none());
            (m.params.roughness, m.params.metallic)
        })
        .collect();
    assert_eq!(packets, [(0.87, 0.), (0.48, 0.56), (0.28, 0.77)]);
}
