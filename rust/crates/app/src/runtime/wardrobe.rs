//! Match and menu share the same catalog resolution and stock fallback.
use std::path::Path;

use rokugan_render::assets::{AssetError, FighterAsset};
use rokugan_ui::data::{OutfitCatalog, OutfitRow};

pub(crate) fn find<'a>(
    catalog: &'a OutfitCatalog,
    fighter: &str,
    id: &str,
) -> Option<&'a OutfitRow> {
    (catalog.version == 1)
        .then(|| catalog.outfits_for(fighter).iter().find(|r| r.id == id))
        .flatten()
}

pub(crate) fn load(
    root: &Path,
    fighter: &str,
    row: Option<&OutfitRow>,
) -> Result<FighterAsset, AssetError> {
    let mut asset = FighterAsset::load_id(root, fighter)?;
    if let Some(row) = row {
        if let Err(err) = equip(root, &mut asset, row) {
            eprintln!(
                "app: wardrobe {fighter}/{} unavailable ({err}); using Stock",
                row.id
            );
        }
    }
    Ok(asset)
}

fn equip(root: &Path, asset: &mut FighterAsset, row: &OutfitRow) -> Result<(), AssetError> {
    let safe_id = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    };
    if !safe_id(&asset.id)
        || !safe_id(&row.id)
        || row.file != format!("art/True3d/wardrobe/{}/{}.glb", asset.id, row.id)
        || row.slots.len() != row.primitives.len()
        || row.slots.iter().any(|s| !row.primitives.contains_key(s))
    {
        return Err(AssetError("invalid wardrobe catalog row".into()));
    }
    asset.equip_outfit(&row.id, &root.join(&row.file), &row.primitives)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{Counts, HudState, TickHooks};
    use crate::runtime::{MatchRuntime, NullInput, StageMode, StartParams};
    use rokugan_sim::matchsim::Training;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn wardrobe_mounts_every_registered_package_on_the_stock_rig() {
        let root = root();
        let catalog = OutfitCatalog::load(&root).unwrap();
        let mut count = 0;
        for (id, rows) in &catalog.fighters {
            let stock = FighterAsset::load_id(&root, id).unwrap();
            let mut dressed = stock.clone();
            for row in rows {
                equip(&root, &mut dressed, row)
                    .unwrap_or_else(|err| panic!("{id}/{}: {err}", row.id));
                assert_eq!(dressed.outfit_id(), Some(row.id.as_str()));
                assert_eq!(dressed.rig, stock.rig);
                assert_eq!(dressed.vertices, stock.vertices);
                let colors = dressed.surfaces().filter(|s| s.garment).count();
                assert!(colors > 1, "missing material batches for {}", row.id);
                for part in dressed.surfaces().filter(|s| s.garment) {
                    assert!(!part.indices.is_empty() && !part.base_color.rgba.is_empty());
                    assert!(part.vertices.iter().all(|v| {
                        v.joints
                            .iter()
                            .all(|&j| usize::from(j) < stock.joint_count())
                    }));
                }
                count += 1;
            }
        }
        assert_eq!(count, 60);
    }

    #[test]
    fn dressed_sockets_suppress_only_replaced_stock_layers() {
        let root = root();
        let catalog = OutfitCatalog::load(&root).unwrap();
        let count = |id: &str, outfit: Option<&str>, socket: &str| {
            let a = load(&root, id, outfit.and_then(|name| find(&catalog, id, name))).unwrap();
            let joint = a.rig.bone_index(socket).unwrap() as u16;
            a.surfaces()
                .skip(1)
                .filter(|s| !s.garment && s.vertices[0].joints[0] == joint)
                .count()
        };
        let stock = count("natsuko", None, "RightArm");
        assert_eq!(stock, 1, "one stock right guard material batch");
        assert_eq!(count("natsuko", Some("01-indigo-lamellar"), "RightArm"), 0);
        assert_eq!(
            count("natsuko", Some("03-breakwater-watch"), "RightArm"),
            stock
        );
        for (id, pick) in [
            ("shizue", "01-gold-lamellar"),
            ("sachiko", "01-wall-lamellar"),
        ] {
            let dressed = count(id, Some(pick), "Head");
            assert!(dressed > 0, "{id}: keep portrait hair");
            assert!(
                dressed < count(id, None, "Head"),
                "{id}: no second full band"
            );
        }
        assert_eq!(
            count("akuro", Some("02-showdown-default"), "Head"),
            count("akuro", None, "Head")
        );
        assert!(count("akuro", None, "Head") > 0);
    }

    #[test]
    fn wardrobe_secondary_motion_matches_the_frozen_js_catalog() {
        use glam::Vec3;
        use rokugan_render::garment::apply_fall;

        // Measured by mounting all 60 packages in v0.91.2 (not inferred
        // from the words cape, robe or skirt in the catalog). Count non-pinned
        // vertices and sum per-vertex travel for one impulse in the JS modes.
        let dynamic = [
            ("akuro", "04-new-ash-vigil", 1_632, 34.618_402),
            ("haruki", "02-rain-shrine", 454, 1.379_963),
            ("haruki", "03-sun-gate-rite", 3_168, 53.162_169),
            ("katsuo", "04-new-bell-procession", 1_581, 28.757_057),
            ("mitsue", "04-rooftop-courier", 348, 0.886_722),
            ("natsuko", "03-breakwater-watch", 3_549, 80.728_539),
            ("rensei", "02-moonlit-audience", 2_864, 35.568_797),
            ("rensei", "03-frost-pass", 1_896, 10.401_341),
            ("sayo", "03-mountain-rain", 4_123, 95.395_444),
            ("shogen", "04-new-winter-watch", 1_259, 13.555_405),
            ("tamotsu", "02-caravan-rider", 1_296, 16.564_766),
            ("yosai", "04-mountain-ablution", 1_245, 14.704_028),
        ];
        let root = root();
        let catalog = OutfitCatalog::load(&root).unwrap();
        let mut seen = 0;
        let mut moving = 0;
        for (id, rows) in &catalog.fighters {
            let mut asset = FighterAsset::load_id(&root, id).unwrap();
            assert!(asset.wardrobe_neck().is_none());
            for row in rows {
                equip(&root, &mut asset, row).unwrap();
                let want = dynamic
                    .iter()
                    .find(|&&(f, o, _, _)| (f, o) == (id, &row.id));
                let has_motion = asset.wardrobe_neck().is_some();
                assert_eq!(has_motion, want.is_some(), "{id}/{}", row.id);
                let mut affected = 0;
                let mut travel = 0.0;
                for surface in asset.surfaces().filter(|s| !s.fall.is_empty()) {
                    affected += surface.fall.len();
                    let mut out = surface.vertices.to_vec();
                    apply_fall(
                        surface.vertices,
                        surface.fall,
                        Vec3::new(0.36, 0.48, -0.64),
                        &mut out,
                    );
                    travel += surface
                        .vertices
                        .iter()
                        .zip(out)
                        .map(|(a, b)| {
                            f64::from(
                                Vec3::from_array(a.position).distance(Vec3::from_array(b.position)),
                            )
                        })
                        .sum::<f64>();
                }
                let (count, expected) = want.map_or((0, 0.0), |&(_, _, n, d)| (n, d));
                eprintln!(
                    "{id}/{} {affected} morphable vertices; combined travel {travel:.6} (JS: {expected:.6})",
                    row.id
                );
                assert_eq!(affected, count, "{id}/{}", row.id);
                // Small mixed tolerance for f32 mesh transforms and JS vs Rust sums.
                assert!(
                    (travel - expected).abs() <= 1e-6 * expected + 2e-5,
                    "{id}/{}: {travel} vs JS {expected}",
                    row.id
                );
                seen += 1;
                moving += usize::from(has_motion);
            }
        }
        assert_eq!((seen, moving), (60, dynamic.len()));
    }

    #[test]
    fn wardrobe_unknown_foreign_missing_and_incompatible_packages_use_stock() {
        let root = root();
        let catalog = OutfitCatalog::load(&root).unwrap();
        assert!(find(&catalog, "natsuko", "01-pine-black-haori").is_none());
        assert!(find(&catalog, "gendo", "unknown").is_none());
        let mut missing = catalog.outfits_for("gendo")[0].clone();
        missing.id = "missing".into();
        missing.file = "art/True3d/wardrobe/gendo/missing.glb".into();
        let expected = load(&root, "gendo", None).unwrap();
        let assert_stock = |stock: &FighterAsset| {
            assert_eq!(stock.outfit_id(), None);
            assert_eq!(stock.surfaces().count(), expected.surfaces().count());
            assert!(
                stock.surfaces().count() > 1,
                "Stock keeps Gendo's portrait hair"
            );
            for (a, b) in stock.surfaces().zip(expected.surfaces()) {
                assert!(!a.garment && a.fall.is_empty());
                assert_eq!(a.vertices, b.vertices);
                assert_eq!(a.indices, b.indices);
                assert_eq!(a.base_color, b.base_color);
            }
        };
        let mut stock = load(&root, "gendo", Some(&missing)).unwrap();
        assert_stock(&stock);
        let natsuko = &catalog.outfits_for("natsuko")[0];
        assert_stock(&load(&root, "gendo", Some(natsuko)).unwrap());
        assert!(
            stock
                .equip_outfit(&natsuko.id, &root.join(&natsuko.file), &natsuko.primitives)
                .is_err()
        );
        assert_stock(&stock);
    }

    #[test]
    fn wardrobe_match_morphs_are_isolated_from_body_skin_and_simulation() {
        use glam::Vec3;
        use rokugan_render::{garment::apply_fall, gpu::FighterId};

        let root = root();
        let catalog = OutfitCatalog::load(&root).unwrap();
        let mut hud = HudState::default();
        let mut counts = Counts::default();
        let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let mut start = |picks| {
            MatchRuntime::start_equipped(
                StartParams {
                    root: &root,
                    motion_root: &crate::motion_root(&root),
                    fighters: ["natsuko".into(), "natsuko".into()],
                    arena: None,
                    stage_mode: StageMode::default(),
                    seed: 29,
                    difficulty: 2.0,
                    cpu: [false, false],
                    training: Training::Off,
                    renderer: None,
                    aspect: 16.0 / 9.0,
                },
                &mut hooks,
                None,
                None,
                Some((&catalog, picks)),
            )
            .unwrap()
        };
        let picks = std::array::from_fn(|_| Some("03-breakwater-watch".to_owned()));
        let mut dressed = start(&picks);
        let mut stock = start(&[None, None]);
        // CPU scene packet only; the handles are never sent to a Renderer.
        dressed.rid = [Some(FighterId(0)); 2];
        stock.rid = [Some(FighterId(1)); 2];
        for _ in 0..16 {
            dressed.tick(&mut NullInput, &mut hooks);
            stock.tick(&mut NullInput, &mut hooks);
        }
        // Translate the two actors differently on a controlled phase tick.
        for rt in [&mut dressed, &mut stock] {
            rt.m.f[0].x += 0.075;
            rt.m.f[1].z += 0.10;
            rt.m.pf += 1.0;
            rt.update_anim();
        }
        let actual = dressed.instances();
        let control = stock.instances();
        assert_eq!(actual.len(), 2);
        assert_eq!(control.len(), 2);
        let offsets = [actual[0].wardrobe_offset, actual[1].wardrobe_offset];
        assert_ne!(offsets[0], offsets[1]);
        for i in 0..2 {
            let (a, b) = (actual[i], control[i]);
            assert_eq!(a.transform, b.transform);
            assert_eq!(a.palette, b.palette);
            assert_eq!(b.wardrobe_offset, Vec3::ZERO);
            assert!(a.wardrobe_offset.length() > 0.01);
            assert_eq!(a.transform.determinant().is_sign_negative(), i == 1);
            let a_asset = dressed.assets[i].as_ref().unwrap();
            let b_asset = stock.assets[i].as_ref().unwrap();
            assert_eq!(a_asset.vertices, b_asset.vertices);
            assert_eq!(a_asset.indices, b_asset.indices);
            let mut moved = 0;
            for part in a_asset.surfaces() {
                let mut morphed = part.vertices.to_vec();
                apply_fall(part.vertices, part.fall, a.wardrobe_offset, &mut morphed);
                for (old, new) in part.vertices.iter().zip(&morphed) {
                    assert_eq!(
                        (old.joints, old.weights, old.normal, old.uv),
                        (new.joints, new.weights, new.normal, new.uv)
                    );
                    if old.position != new.position {
                        assert!(part.garment);
                        moved += 1;
                    }
                }
                apply_fall(part.vertices, part.fall, Vec3::ZERO, &mut morphed);
                assert_eq!(morphed, part.vertices);
            }
            assert!(moved > 100);
        }
        let tick = dressed.m.pf;
        for rt in [&mut dressed, &mut stock] {
            rt.m.hitstop = 2.0;
            rt.tick(&mut NullInput, &mut hooks);
            assert_eq!(rt.m.pf, tick);
        }
        for (i, inst) in dressed.instances().iter().enumerate() {
            assert_eq!(inst.wardrobe_offset, offsets[i]);
        }
        assert_eq!(
            (dressed.m.rng.seed(), dressed.m.rng.calls),
            (stock.m.rng.seed(), stock.m.rng.calls)
        );
    }

    #[test]
    fn wardrobe_mirror_loads_independent_looks_without_changing_seeded_ticks() {
        let root = root();
        let catalog = OutfitCatalog::load(&root).unwrap();
        let mut hud = HudState::default();
        let mut counts = Counts::default();
        let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let mut start = |picks| {
            MatchRuntime::start_equipped(
                StartParams {
                    root: &root,
                    motion_root: &crate::motion_root(&root),
                    fighters: ["gendo".into(), "gendo".into()],
                    arena: None,
                    stage_mode: StageMode::default(),
                    seed: 29,
                    difficulty: 2.0,
                    cpu: [true, true],
                    training: Training::Off,
                    renderer: None,
                    aspect: 16.0 / 9.0,
                },
                &mut hooks,
                None,
                None,
                Some((&catalog, picks)),
            )
            .unwrap()
        };
        let picks = [
            Some("01-pine-black-haori".into()),
            Some("02-ink-magistrate".into()),
        ];
        let mut dressed = start(&picks);
        let mut stock = start(&[None, None]);
        for (side, pick) in picks.iter().enumerate() {
            let actual = dressed.assets[side].as_ref().unwrap();
            assert_eq!(actual.outfit_id(), pick.as_deref());
            assert!(actual.surfaces().any(|s| s.garment));
            let plain = stock.assets[side].as_ref().unwrap();
            assert_eq!(plain.outfit_id(), None);
            assert!(!plain.surfaces().any(|s| s.garment));
        }
        assert_ne!(
            dressed.assets[0]
                .as_ref()
                .unwrap()
                .surfaces()
                .find(|s| s.garment)
                .unwrap()
                .vertices,
            dressed.assets[1]
                .as_ref()
                .unwrap()
                .surfaces()
                .find(|s| s.garment)
                .unwrap()
                .vertices
        );
        for _ in 0..600 {
            dressed.tick(&mut NullInput, &mut hooks);
            stock.tick(&mut NullInput, &mut hooks);
            assert_eq!(
                (
                    dressed.m.rng.seed(),
                    dressed.m.rng.calls,
                    dressed.m.phase,
                    dressed.m.clock,
                    dressed.m.winner
                ),
                (
                    stock.m.rng.seed(),
                    stock.m.rng.calls,
                    stock.m.phase,
                    stock.m.clock,
                    stock.m.winner
                )
            );
            for side in 0..2 {
                let a = &dressed.m.f[side];
                let b = &stock.m.f[side];
                assert_eq!(
                    (a.hp, a.rage, a.state, a.sf, a.x, a.y, a.z),
                    (b.hp, b.rage, b.state, b.sf, b.x, b.y, b.z)
                );
            }
        }
        assert!(stock.m.rng.calls > 0);
    }
}
