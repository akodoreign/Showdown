//! Attach the catalog's body-free garment primitives to the native body palette.
use std::collections::{BTreeMap, HashMap, HashSet};

use rokugan_scene::mixamo::canonical_name;

use super::{wardrobe_fall, *};

impl FighterAsset {
    /// Attach a complete registered package. Any error leaves the current asset unchanged.
    pub fn equip_outfit(
        &mut self,
        id: &str,
        file: &Path,
        expected: &BTreeMap<String, usize>,
    ) -> Result<(), AssetError> {
        let glb = Glb::load(file)?;
        let mut skins = HashMap::new();
        let mut visited = HashSet::new();
        let mut counts = BTreeMap::new();
        let fall_spec = wardrobe_fall::spec(&self.id, id);
        let mut fit_pieces = Vec::new();
        let mut wrap_body = None;
        // Combine primitives by material to upload each texture only once.
        let mut parts: BTreeMap<usize, SkinPart> = BTreeMap::new();
        let mut stack: Vec<_> = glb
            .scene_nodes(glb.scene())?
            .into_iter()
            .map(|i| (i, true, None))
            .collect();
        while let Some((i, parent_identity, parent_slot)) = stack.pop() {
            if !visited.insert(i) {
                return aerr("duplicate node in wardrobe scene");
            }
            let node = glb.node(i)?;
            let identity = parent_identity
                && match node.matrix {
                    Some(m) => m == Mat4::IDENTITY.to_cols_array(),
                    None => {
                        node.translation == [0.0; 3]
                            && node.rotation == [0.0, 0.0, 0.0, 1.0]
                            && node.scale == [1.0; 3]
                    }
                };
            let name = node.name.as_deref().unwrap_or_default();
            let slot = name
                .split("__")
                .next()
                .and_then(|s| expected.get_key_value(s))
                .map(|(s, _)| s);
            let slot = slot.or(parent_slot);
            stack.extend(node.children.into_iter().map(|j| (j, identity, slot)));
            let Some(mesh) = node.mesh else { continue };
            if !identity || name == "Body_Base" {
                return aerr(format!("transformed mesh or duplicate body: {name}"));
            }
            let slot =
                slot.ok_or_else(|| AssetError(format!("unregistered wardrobe slot: {name}")))?;
            let skin = node
                .skin
                .ok_or_else(|| AssetError(format!("unskinned wardrobe piece: {name}")))?;
            let lookup = match skins.entry(skin) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(self.wardrobe_joint_map(&glb, skin)?)
                }
            };
            let primitives = glb.mesh(mesh)?["primitives"]
                .as_array()
                .ok_or_else(|| AssetError(format!("no primitives for {name}")))?;
            *counts.entry(slot.clone()).or_insert(0) += primitives.len();
            for (primitive, p) in primitives.iter().enumerate() {
                let material = idx(p, "material")
                    .ok_or_else(|| AssetError(format!("no material for {name}")))?;
                let part = match parts.entry(material) {
                    std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::btree_map::Entry::Vacant(e) => e.insert(SkinPart {
                        vertices: Vec::new(),
                        indices: Vec::new(),
                        base_color: wardrobe_color(&glb, material)?,
                        companion: None,
                        fall: Vec::new(),
                        ponytail: Vec::new(),
                    }),
                };
                let mut g = Rig::read_primitive(&glb, mesh, p, lookup.len())?;
                if g.indices.is_empty()
                    || g.indices.len() % 3 != 0
                    || g.positions.iter().any(|p| !p.is_finite())
                    || g.weights.iter().any(|w| w.min_element() < 0.0)
                    || g.uvs
                        .as_ref()
                        .is_some_and(|uvs| uvs.iter().any(|uv| !uv.is_finite()))
                {
                    return aerr(format!("invalid garment primitive: {name}"));
                }
                for position in &mut g.positions {
                    *position *= self.bind_scale;
                }
                for joint in g.joints.iter_mut().flatten() {
                    *joint = lookup[*joint as usize];
                }
                let offset = part.vertices.len();
                part.vertices.extend(skin_vertices(&g));
                if let Some(spec) = &fall_spec {
                    let fall = slot == spec.slot && p["extras"]["nativeRegion"].as_str() == Some("trunk");
                    if fall || wardrobe_fall::is_support(slot) {
                        fit_pieces.push(wardrobe_fall::FitPiece {
                            order: (i, primitive),
                            material,
                            vertex_start: offset,
                            vertices: part.vertices[offset..].to_vec(),
                            indices: g.indices.clone(),
                            fall,
                        });
                    }
                    if spec.slot == "storm_mantle" && slot == "torso"
                        && let Some(patch) = p["extras"].get("breakwaterWrap")
                    {
                        wrap_body = wardrobe_fall::wrap_support(self, patch);
                    }
                }
                part.indices
                    .extend(g.indices.into_iter().map(|i| i + offset as u32));
            }
        }
        if parts.is_empty() || &counts != expected {
            return aerr("wardrobe primitives do not match catalog slots");
        }
        if let Some(spec) = fall_spec
            && let Some(falls) = wardrobe_fall::fit(self, spec, fit_pieces, wrap_body.as_deref())
        {
            for (material, fall) in falls {
                parts.get_mut(&material).expect("fitted batch exists").fall = fall;
            }
        }
        self.wardrobe = parts.into_values().collect();
        // Publish suppression only after the package really mounted. A bad or
        // foreign package must not hide the single Stock right-arm guard.
        self.stock.guard_replaced = ["shoulder_guard_left", "shoulder_guard_right"]
            .into_iter()
            .all(|slot| counts.contains_key(slot));
        self.outfit = Some(id.into());
        Ok(())
    }

    fn wardrobe_joint_map(&self, glb: &Glb, skin: usize) -> Result<Vec<u16>, AssetError> {
        let skin = glb.skin(skin)?;
        let accessor = skin
            .inverse_bind_matrices
            .ok_or_else(|| AssetError("missing garment inverse binds".into()))?;
        let matrices = glb.read_f32(accessor)?;
        if skin.joints.is_empty() || matrices.len() != skin.joints.len() * 16 {
            return aerr("invalid garment inverse-bind count");
        }
        // The wardrobe has 62 joints; native Mixamo bodies add unweighted leaf joints.
        let mut mapped = HashSet::new();
        skin.joints
            .into_iter()
            .zip(matrices.chunks_exact(16))
            .map(|(node, values)| {
                let name = glb.node(node)?.name.unwrap_or_default();
                let j = self
                    .rig
                    .bone_index(canonical_name(&name))
                    .ok_or_else(|| AssetError(format!("foreign garment joint: {name}")))?;
                let mut bind = Mat4::from_cols_slice(values);
                bind.w_axis *=
                    glam::Vec4::new(self.bind_scale, self.bind_scale, self.bind_scale, 1.0);
                if !mapped.insert(j) || !bind.abs_diff_eq(self.rig.bones[j].inverse_bind, 2e-5) {
                    return aerr(format!("incompatible garment inverse bind: {name}"));
                }
                Ok(j as u16)
            })
            .collect()
    }
}

fn wardrobe_color(glb: &Glb, material: usize) -> Result<TextureImage, AssetError> {
    let mat = list(glb, "materials")
        .get(material)
        .ok_or_else(|| AssetError("missing garment material".into()))?;
    let mut color = material_base_color(glb, Some(material), None)?;
    let cutoff = match mat["alphaMode"].as_str().unwrap_or("OPAQUE") {
        "OPAQUE" => 0.0,
        "MASK" => mat["alphaCutoff"].as_f64().unwrap_or(0.5) * 255.0,
        _ => return aerr("wardrobe blend materials are not supported"),
    };
    for p in color.rgba.chunks_exact_mut(4) {
        p[3] = if f64::from(p[3]) >= cutoff { 255 } else { 0 };
    }
    Ok(color)
}
