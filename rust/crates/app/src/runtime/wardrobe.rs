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
    fn wardrobe_unknown_foreign_missing_and_incompatible_packages_use_stock() {
        let root = root();
        let catalog = OutfitCatalog::load(&root).unwrap();
        assert!(find(&catalog, "natsuko", "01-pine-black-haori").is_none());
        assert!(find(&catalog, "gendo", "unknown").is_none());
        let mut missing = catalog.outfits_for("gendo")[0].clone();
        missing.id = "missing".into();
        missing.file = "art/True3d/wardrobe/gendo/missing.glb".into();
        let stock = load(&root, "gendo", Some(&missing)).unwrap();
        assert_eq!(stock.outfit_id(), None);
        assert_eq!(stock.surfaces().count(), 1);
        let natsuko = &catalog.outfits_for("natsuko")[0];
        let mut stock = stock;
        assert!(
            stock
                .equip_outfit(&natsuko.id, &root.join(&natsuko.file), &natsuko.primitives)
                .is_err()
        );
        assert_eq!(stock.outfit_id(), None);
        assert_eq!(stock.surfaces().count(), 1);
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
            assert!(actual.surfaces().count() > 1);
            assert_eq!(stock.assets[side].as_ref().unwrap().surfaces().count(), 1);
        }
        assert_ne!(
            dressed.assets[0]
                .as_ref()
                .unwrap()
                .surfaces()
                .nth(1)
                .unwrap()
                .vertices,
            dressed.assets[1]
                .as_ref()
                .unwrap()
                .surfaces()
                .nth(1)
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
