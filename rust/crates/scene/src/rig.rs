//! The skinned fighter rig: bones addressed by canonical Mixamo name, parent
//! indices, local TRS, world matrices and inverse binds, the skinned body
//! geometry, and the "scale rig to standing height" step.
//!
//! Design reference: three's `GLTFLoader` scene graph plus live-fighter's
//! `sizeBindPose` (js/live-fighter.js:685-703). This is a clean f32/glam data
//! model, not a bit-exact port (ADR-012); `tests/rig_parity.rs` checks it
//! against the loader running in Node within a small tolerance.
//!
//! Differences from the JS, by design:
//! * The skeleton is flat (`Vec<Bone>` in skin-joint order with parent
//!   indices) instead of an Object3D tree; non-bone ancestors of a root bone
//!   (e.g. a Mixamo `Armature` node) are folded into that bone's
//!   [`Bone::root_base`].
//! * Skin weights are normalised to unit sum on load (three's
//!   `normalizeSkinWeights`, all-zero rows become `(1,0,0,0)`).
//! * The skinned mesh node's own transform is not stored: three binds glTF
//!   skins with an identity bind matrix in attached mode, so a skinned
//!   vertex's world position is `Σ wᵢ · worldᵢ · inverse_bindᵢ · p`
//!   regardless of the mesh node ([`Rig::skin_vertex`]).
//! * The target standing height is a per-fighter input
//!   ([`Rig::size_to_height`]); [`default_standing_height`] only supplies the
//!   v0.91 values as defaults.
//! * Morph targets and multi-primitive meshes are rejected at load (the
//!   fighter bodies have neither).

use crate::glb::{Glb, GlbError, NodeDef, Result};
use crate::mixamo;
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use std::path::Path;

/// Standing height (arena metres, sole to crown in bind pose) used when a
/// fighter has no tuned value of its own (js/body-scale.js `?? 1.78`).
pub const FALLBACK_STANDING_HEIGHT: f32 = 1.78;

/// v0.91.2 standing heights (js/body-scale.js). Defaults only: callers pass
/// whatever height they want to [`Rig::size_to_height`].
pub const DEFAULT_STANDING_HEIGHTS: [(&str, f32); 15] = [
    ("yosai", 1.9558),
    ("natsuko", 1.9050),
    ("sachiko", 1.8542),
    ("akuro", 1.8034),
    ("tamotsu", 1.8288),
    ("shogen", 1.8034),
    ("katsuo", 1.8034),
    ("yasurugi", 1.8034),
    ("rensei", 1.7272),
    ("haruki", 1.6764),
    ("gendo", 1.8034),
    ("shizue", 1.6510),
    ("mitsue", 1.6510),
    ("chihaya", 1.7018),
    ("sayo", 1.6256),
];

/// The default standing height for a fighter id, if it has one.
pub fn default_standing_height(id: &str) -> Option<f32> {
    DEFAULT_STANDING_HEIGHTS.iter().find(|(k, _)| *k == id).map(|(_, h)| *h)
}

/// Local translation / rotation / scale of a bone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self { translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE }
    }
}

impl Transform {
    pub fn to_mat4(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }

    fn from_node(n: &NodeDef) -> Transform {
        match n.matrix {
            Some(m) => {
                let (scale, rotation, translation) = Mat4::from_cols_array(&m).to_scale_rotation_translation();
                Transform { translation, rotation, scale }
            }
            None => Transform {
                translation: Vec3::from_array(n.translation),
                rotation: Quat::from_array(n.rotation),
                scale: Vec3::from_array(n.scale),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    /// The glTF node name as authored (e.g. `mixamorig:Hips`).
    pub name: String,
    /// The canonical Mixamo name (e.g. `Hips`).
    pub canonical: String,
    /// Index of the parent bone, `None` for a skeleton root.
    pub parent: Option<usize>,
    pub local: Transform,
    /// World matrix, valid after [`Rig::update_world`].
    pub world: Mat4,
    pub inverse_bind: Mat4,
    /// For a root bone: the world matrix of its non-bone ancestors (identity
    /// when it sits at the scene root). Unused when `parent` is `Some`.
    pub root_base: Mat4,
}

/// The skinned body geometry (one triangle-list primitive).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SkinnedGeometry {
    pub positions: Vec<Vec3>,
    pub normals: Option<Vec<Vec3>>,
    pub uvs: Option<Vec<Vec2>>,
    /// Bone indices into [`Rig::bones`].
    pub joints: Vec<[u16; 4]>,
    /// Unit-sum skin weights.
    pub weights: Vec<Vec4>,
    /// Triangle indices (generated `0..n` for non-indexed primitives).
    pub indices: Vec<u32>,
}

/// Axis-aligned bounds of the bind-pose geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    pub fn of(points: &[Vec3]) -> Bounds {
        let mut b = Bounds { min: Vec3::INFINITY, max: Vec3::NEG_INFINITY };
        for p in points {
            b.min = b.min.min(*p);
            b.max = b.max.max(*p);
        }
        b
    }

    /// `view.floor` in live-fighter: the lowest bind-pose point.
    pub fn floor(&self) -> f32 {
        self.min.y
    }

    /// `view.height` in live-fighter: the bind-pose vertical extent.
    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rig {
    /// Name of the skinned mesh node (`Body_Base` for the fighters).
    pub mesh_name: String,
    pub geometry: SkinnedGeometry,
    /// Bones in skin-joint order (the order `geometry.joints` indexes).
    pub bones: Vec<Bone>,
    /// Parents-first evaluation order over `bones`.
    order: Vec<usize>,
}

fn gerr<T>(msg: impl Into<String>) -> Result<T> {
    Err(GlbError(msg.into()))
}

/// Each glTF node's parent, rejecting dangling children and multi-parent nodes.
fn node_parents(nodes: &[NodeDef]) -> Result<Vec<Option<usize>>> {
    let mut parent = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        for &c in &n.children {
            if c >= nodes.len() {
                return gerr(format!("node {i} has missing child {c}"));
            }
            if parent[c].replace(i).is_some() {
                return gerr(format!("node {c} has two parents"));
            }
        }
    }
    Ok(parent)
}

/// Every glTF node's world matrix via its parent chain (rest pose).
fn node_worlds(nodes: &[NodeDef], parent: &[Option<usize>]) -> Result<Vec<Mat4>> {
    let mut world: Vec<Option<Mat4>> = vec![None; nodes.len()];
    for start in 0..nodes.len() {
        // Walk up to the nearest resolved ancestor, then resolve back down.
        let mut chain = vec![start];
        while let Some(p) = parent[*chain.last().unwrap()] {
            if world[p].is_some() {
                break;
            }
            if chain.len() > nodes.len() {
                return gerr("node hierarchy has a cycle");
            }
            chain.push(p);
        }
        for &i in chain.iter().rev() {
            if world[i].is_none() {
                let local = Transform::from_node(&nodes[i]).to_mat4();
                world[i] = Some(match parent[i] {
                    Some(p) => world[p].expect("parent resolved first") * local,
                    None => local,
                });
            }
        }
    }
    Ok(world.into_iter().map(|w| w.expect("all nodes resolved")).collect())
}

impl Rig {
    pub fn load(path: impl AsRef<Path>) -> Result<Rig> {
        Rig::from_glb(&Glb::load(path)?)
    }

    /// Build the rig from the first skinned mesh node of the default scene,
    /// preferring one named `Body_Base`.
    pub fn from_glb(glb: &Glb) -> Result<Rig> {
        let nodes = (0..glb.node_count()).map(|i| glb.node(i)).collect::<Result<Vec<_>>>()?;
        let parents = node_parents(&nodes)?;
        let worlds = node_worlds(&nodes, &parents)?;

        // Scene-order DFS for the skinned mesh node.
        let mut stack: Vec<usize> = glb.scene_nodes(glb.scene())?.into_iter().rev().collect();
        let mut skinned = Vec::new();
        while let Some(i) = stack.pop() {
            let n = nodes.get(i).ok_or_else(|| GlbError(format!("scene references missing node {i}")))?;
            if n.mesh.is_some() && n.skin.is_some() {
                skinned.push(i);
            }
            stack.extend(n.children.iter().rev());
        }
        let mesh_node = skinned
            .iter()
            .copied()
            .find(|&i| nodes[i].name.as_deref() == Some("Body_Base"))
            .or_else(|| skinned.first().copied())
            .ok_or_else(|| GlbError("no skinned mesh in the default scene".into()))?;
        let mesh_def = &nodes[mesh_node];
        let skin = glb.skin(mesh_def.skin.unwrap_or(0))?;

        // Bones in joint order.
        let joint_of = |node: usize| skin.joints.iter().position(|&j| j == node);
        let ibms = match skin.inverse_bind_matrices {
            Some(a) => glb.read_f32(a)?,
            None => Vec::new(),
        };
        if !ibms.is_empty() && ibms.len() != skin.joints.len() * 16 {
            return gerr(format!("skin has {} joints but {} inverse-bind floats", skin.joints.len(), ibms.len()));
        }
        let mut bones = Vec::with_capacity(skin.joints.len());
        for (k, &j) in skin.joints.iter().enumerate() {
            let n = nodes.get(j).ok_or_else(|| GlbError(format!("joint {k} references missing node {j}")))?;
            let name = n.name.clone().unwrap_or_default();
            let parent = parents[j].and_then(joint_of);
            let root_base = match (parent, parents[j]) {
                (None, Some(p)) => worlds[p],
                _ => Mat4::IDENTITY,
            };
            let inverse_bind = if ibms.is_empty() {
                worlds[j].inverse()
            } else {
                Mat4::from_cols_slice(&ibms[k * 16..k * 16 + 16])
            };
            bones.push(Bone {
                canonical: mixamo::canonical_name(&name).to_owned(),
                name,
                parent,
                local: Transform::from_node(n),
                world: worlds[j],
                inverse_bind,
                root_base,
            });
        }
        let mut order: Vec<usize> = Vec::with_capacity(bones.len());
        let depth = |mut i: usize| {
            let mut d = 0;
            while let Some(p) = bones[i].parent {
                i = p;
                d += 1;
            }
            d
        };
        let mut by_depth: Vec<(usize, usize)> = (0..bones.len()).map(|i| (depth(i), i)).collect();
        by_depth.sort();
        order.extend(by_depth.into_iter().map(|(_, i)| i));

        let geometry = Self::read_geometry(glb, mesh_def.mesh.unwrap_or(0), bones.len())?;
        let mut rig = Rig { mesh_name: mesh_def.name.clone().unwrap_or_default(), geometry, bones, order };
        rig.update_world();
        Ok(rig)
    }

    fn read_geometry(glb: &Glb, mesh: usize, bone_count: usize) -> Result<SkinnedGeometry> {
        let m = glb.mesh(mesh)?;
        let prims = m.get("primitives").and_then(|p| p.as_array()).map(Vec::as_slice).unwrap_or(&[]);
        if prims.len() != 1 {
            return gerr(format!("mesh {mesh}: expected one primitive, found {}", prims.len()));
        }
        Self::read_primitive(glb, mesh, &prims[0], bone_count)
    }

    /// Decode one skinned triangle primitive without selecting or changing a rig.
    pub fn read_primitive(glb: &Glb, mesh: usize, p: &serde_json::Value, bone_count: usize) -> Result<SkinnedGeometry> {
        if p.get("mode").and_then(|v| v.as_u64()).unwrap_or(4) != 4 {
            return gerr(format!("mesh {mesh}: only triangle lists are supported"));
        }
        if p.get("targets").is_some() {
            return gerr(format!("mesh {mesh}: morph targets are not supported"));
        }
        let attr = |key: &str| p.get("attributes").and_then(|a| a.get(key)).and_then(|v| v.as_u64()).map(|v| v as usize);
        let need = |key: &str| attr(key).ok_or_else(|| GlbError(format!("mesh {mesh}: missing {key}")));
        let vec3s = |a: usize| -> Result<Vec<Vec3>> {
            if glb.accessor_items(a)? != 3 {
                return gerr(format!("accessor {a}: expected VEC3"));
            }
            Ok(glb.read_f32(a)?.chunks_exact(3).map(|c| Vec3::new(c[0], c[1], c[2])).collect())
        };
        let positions = vec3s(need("POSITION")?)?;
        let n = positions.len();
        let normals = attr("NORMAL").map(vec3s).transpose()?;
        let uvs = match attr("TEXCOORD_0") {
            Some(a) => Some(glb.read_f32(a)?.chunks_exact(2).map(|c| Vec2::new(c[0], c[1])).collect::<Vec<_>>()),
            None => None,
        };
        let joints: Vec<[u16; 4]> = glb
            .read_u32(need("JOINTS_0")?)?
            .chunks_exact(4)
            .map(|c| [c[0] as u16, c[1] as u16, c[2] as u16, c[3] as u16])
            .collect();
        let weights: Vec<Vec4> = glb
            .read_f32(need("WEIGHTS_0")?)?
            .chunks_exact(4)
            .map(|c| {
                let w = Vec4::new(c[0], c[1], c[2], c[3]);
                let sum = w.abs().element_sum();
                if sum > 0.0 && sum.is_finite() { w / sum } else { Vec4::X }
            })
            .collect();
        let indices = match p.get("indices").and_then(|v| v.as_u64()) {
            Some(a) => glb.read_u32(a as usize)?,
            None => (0..n as u32).collect(),
        };
        let lens_ok = joints.len() == n
            && weights.len() == n
            && normals.as_ref().is_none_or(|v| v.len() == n)
            && uvs.as_ref().is_none_or(|v| v.len() == n);
        if !lens_ok {
            return gerr(format!("mesh {mesh}: attribute counts disagree with POSITION ({n})"));
        }
        if let Some(bad) = joints.iter().flatten().find(|&&j| j as usize >= bone_count) {
            return gerr(format!("mesh {mesh}: joint index {bad} >= bone count {bone_count}"));
        }
        if let Some(bad) = indices.iter().find(|&&i| i as usize >= n) {
            return gerr(format!("mesh {mesh}: vertex index {bad} >= vertex count {n}"));
        }
        Ok(SkinnedGeometry { positions, normals, uvs, joints, weights, indices })
    }

    /// Recompute every bone's world matrix from local TRS, parents first.
    pub fn update_world(&mut self) {
        for k in 0..self.order.len() {
            let i = self.order[k];
            let base = match self.bones[i].parent {
                Some(p) => self.bones[p].world,
                None => self.bones[i].root_base,
            };
            self.bones[i].world = base * self.bones[i].local.to_mat4();
        }
    }

    /// Reset every inverse bind to the inverse of the current world matrix
    /// (three's `Skeleton.calculateInverses`).
    pub fn rebind(&mut self) {
        for b in &mut self.bones {
            b.inverse_bind = b.world.inverse();
        }
    }

    pub fn bone_index(&self, canonical: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.canonical == canonical)
    }

    /// A bone by canonical Mixamo name (`"Hips"`, `"LeftHand"`, ...).
    pub fn bone(&self, canonical: &str) -> Option<&Bone> {
        self.bone_index(canonical).map(|i| &self.bones[i])
    }

    pub fn bone_mut(&mut self, canonical: &str) -> Option<&mut Bone> {
        self.bone_index(canonical).map(move |i| &mut self.bones[i])
    }

    /// Validate the skeleton against the Mixamo humanoid.
    pub fn mixamo_report(&self) -> mixamo::Report {
        mixamo::validate(self.bones.iter().map(|b| (b.canonical.as_str(), b.parent.map(|p| self.bones[p].canonical.as_str()))))
    }

    /// Bind-pose geometry bounds.
    pub fn bounds(&self) -> Bounds {
        Bounds::of(&self.geometry.positions)
    }

    /// World position of a bone's origin.
    pub fn bone_position(&self, i: usize) -> Vec3 {
        self.bones[i].world.w_axis.truncate()
    }

    /// Linear-blend-skinned world position of vertex `v` in the current pose.
    pub fn skin_vertex(&self, v: usize) -> Vec3 {
        let p = self.geometry.positions[v];
        let w = self.geometry.weights[v].to_array();
        let mut out = Vec3::ZERO;
        for (k, &j) in self.geometry.joints[v].iter().enumerate() {
            if w[k] != 0.0 {
                let b = &self.bones[j as usize];
                out += w[k] * (b.world * b.inverse_bind).transform_point3(p);
            }
        }
        out
    }

    /// Scale the bind pose so the body is `height` tall (live-fighter
    /// `sizeBindPose`): factor = height / bind-pose vertical extent; scale the
    /// geometry about its origin and every bone's local translation, then
    /// recompute world matrices and inverse binds. Returns the factor.
    /// Normals are unchanged (uniform scale). Panics on an empty or flat mesh.
    pub fn size_to_height(&mut self, height: f32) -> f32 {
        let extent = self.bounds().height();
        assert!(extent.is_finite() && extent > 0.0, "size_to_height: bind-pose height is {extent}");
        let factor = height / extent;
        for p in &mut self.geometry.positions {
            *p *= factor;
        }
        for b in &mut self.bones {
            b.local.translation *= factor;
        }
        self.update_world();
        self.rebind();
        factor
    }
}
