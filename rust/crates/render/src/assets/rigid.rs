//! Rigid glTF accessories in authored model coordinates. Use the same skin
//! vertex format so they share fighter depth, mirroring, lighting and shadows.
use std::collections::BTreeMap;

use super::*;
use crate::ponytail::VertexMode;

type RigidBatch = (Vec<SkinVertex>, Vec<u32>, Vec<VertexMode>);

#[derive(Debug, Clone)]
pub struct RigidAsset {
    pub(super) parts: Vec<SkinPart>,
}

impl RigidAsset {
    pub(crate) fn surfaces(&self) -> impl Iterator<Item = SkinSurface<'_>> {
        self.parts.iter().map(|p| SkinSurface {
            vertices: &p.vertices,
            indices: &p.indices,
            base_color: &p.base_color,
            companion: p.companion.as_ref(),
            fall: &[],
            ponytail: &[],
            garment: false,
        })
    }

    /// Authored, node-transformed bounds for seating the dropped mesh on its side.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.bounds_with_transform(Mat4::IDENTITY)
    }

    /// Bounds of the actual vertices after applying a per-prop grip correction.
    pub fn bounds_with_transform(&self, transform: Mat4) -> (Vec3, Vec3) {
        self.parts.iter().flat_map(|p| &p.vertices).fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), v| {
                let p = transform.transform_point3(Vec3::from_array(v.position));
                (lo.min(p), hi.max(p))
            },
        )
    }

    pub fn load(path: &Path) -> Result<Self, AssetError> {
        Self::load_stock(path, false)
    }

    pub(super) fn load_stock(path: &Path, chihaya_portrait: bool) -> Result<Self, AssetError> {
        let glb = Glb::load(path)?;
        let mut batches = BTreeMap::<(Option<usize>, bool), RigidBatch>::new();
        let mut stack: Vec<_> = glb
            .scene_nodes(glb.scene())?
            .into_iter()
            .map(|i| (i, Mat4::IDENTITY))
            .collect();
        let mut seen = vec![false; glb.node_count()];
        while let Some((i, parent)) = stack.pop() {
            let node = glb.node(i)?;
            if std::mem::replace(&mut seen[i], true) || node.skin.is_some() {
                return aerr("rigid accessory has a reused node or skin");
            }
            let local = node.matrix.map_or_else(
                || {
                    Mat4::from_scale_rotation_translation(
                        Vec3::from_array(node.scale),
                        Quat::from_array(node.rotation),
                        Vec3::from_array(node.translation),
                    )
                },
                |m| Mat4::from_cols_array(&m),
            );
            let world = parent * local;
            let determinant = world.determinant();
            if !world.is_finite() || determinant.abs() < 1e-10 {
                return aerr("invalid rigid accessory transform");
            }
            stack.extend(node.children.iter().map(|&child| (child, world)));
            let Some(mesh) = node.mesh else { continue };
            // The tagged authored pieces are directly in holder bind space.
            let flow = chihaya_portrait && world == Mat4::IDENTITY
                && glb.json["nodes"][i]["extras"]["chihayaFlow"].as_bool() == Some(true);
            let mesh = glb.mesh(mesh)?;
            let primitives = mesh["primitives"]
                .as_array()
                .ok_or_else(|| AssetError("missing rigid primitives".into()))?;
            for p in primitives {
                if p["mode"].as_u64().unwrap_or(4) != 4 {
                    return aerr("rigid accessory uses non-triangle geometry");
                }
                let attr = |key| idx(&p["attributes"], key);
                let pos = attr("POSITION")
                    .ok_or_else(|| AssetError("rigid accessory has no POSITION".into()))?;
                let points = |a| -> Result<Vec<Vec3>, AssetError> {
                    Ok(glb
                        .read_f32(a)?
                        .chunks_exact(3)
                        .map(Vec3::from_slice)
                        .collect())
                };
                let positions: Vec<_> = points(pos)?
                    .into_iter()
                    .map(|v| world.transform_point3(v))
                    .collect();
                let mut indices = match idx(p, "indices") {
                    Some(k) => glb.read_u32(k)?,
                    None => (0..positions.len() as u32).collect(),
                };
                if indices.is_empty()
                    || indices.len() % 3 != 0
                    || indices.iter().any(|&j| j as usize >= positions.len())
                {
                    return aerr("invalid rigid accessory triangle indices");
                }
                if determinant < 0.0 {
                    for tri in indices.chunks_exact_mut(3) {
                        tri.swap(1, 2);
                    }
                }
                let normals = if let Some(k) = attr("NORMAL") {
                    let nmat = world.inverse().transpose();
                    points(k)?
                        .into_iter()
                        .map(|v| nmat.transform_vector3(v).normalize_or(Vec3::Y))
                        .collect()
                } else {
                    smooth_normals(&positions, &indices)
                };
                let uv = match attr("TEXCOORD_0") {
                    Some(k) => glb
                        .read_f32(k)?
                        .chunks_exact(2)
                        .map(Vec2::from_slice)
                        .collect::<Vec<_>>(),
                    None => vec![Vec2::ZERO; positions.len()],
                };
                if normals.len() != positions.len() || uv.len() != positions.len() {
                    return aerr("rigid accessory vertex attributes differ in size");
                }
                let (v, ix, modes) = batches.entry((idx(p, "material"), attr("NORMAL").is_none())).or_default();
                if flow {
                    modes.extend(positions.iter().enumerate().map(|(i, p)| VertexMode::new(v.len() + i, p.y)));
                }
                ix.extend(indices.into_iter().map(|j| j + v.len() as u32));
                v.extend(
                    positions
                        .into_iter()
                        .zip(normals)
                        .zip(uv)
                        .map(|((p, n), uv)| SkinVertex {
                            position: p.to_array(),
                            normal: n.to_array(),
                            uv: uv.to_array(),
                            joints: [0; 4],
                            weights: [1.0, 0.0, 0.0, 0.0],
                        }),
                );
            }
        }
        if batches.is_empty() {
            return aerr("rigid accessory has no triangle meshes");
        }
        let parts = batches
            .into_iter()
            .map(|((m, flat), (vertices, indices, ponytail))| {
                Ok(SkinPart {
                    vertices,
                    indices,
                    base_color: material_base_color(&glb, m, path.parent())?,
                    companion: Some(CompanionMaterial::load(&glb, m, path.parent(), flat)?),
                    fall: Vec::new(),
                    ponytail,
                })
            })
            .collect::<Result<_, AssetError>>()?;
        Ok(Self { parts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_yari_keeps_textured_primitives_and_grip_origin() {
        let root = repo_root().unwrap();
        let asset =
            RigidAsset::load(&root.join("art/True3d/natsuko/weapons/natsuko_yari.glb")).unwrap();
        assert_eq!(asset.parts.len(), 4);
        assert_eq!(
            asset
                .parts
                .iter()
                .map(|p| p.indices.len() / 3)
                .sum::<usize>(),
            4104
        );
        for part in &asset.parts {
            assert_eq!(
                (part.base_color.width, part.base_color.height),
                (2048, 2048)
            );
            assert!(
                part.vertices
                    .iter()
                    .all(|v| v.weights == [1.0, 0.0, 0.0, 0.0])
            );
        }
        let (min, max) = asset
            .parts
            .iter()
            .flat_map(|p| &p.vertices)
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v.position[1]), hi.max(v.position[1]))
            });
        assert!((min + 0.86).abs() < 1e-5 && (max - 1.24).abs() < 1e-5);
    }
}
