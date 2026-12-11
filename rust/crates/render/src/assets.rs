//! CPU-side asset loading for the renderer: fighter GLBs (skinned mesh +
//! baseColor texture via `rokugan_scene`), arena GLBs (static mesh + texture,
//! placed on the stage like js/arena.js) and embedded image decoding.
//!
//! Everything here is GPU-free so it is unit tested; [`crate::gpu`] uploads
//! the results.

use std::path::{Path, PathBuf};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3};
use rokugan_scene::glb::Glb;
use rokugan_scene::rig::{FALLBACK_STANDING_HEIGHT, Rig, default_standing_height};
use serde_json::Value;

use crate::arenas::ArenaDef;

/// Error for asset loading (I/O, glTF structure, image decoding).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetError(pub String);

impl std::fmt::Display for AssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AssetError {}

fn aerr<T>(msg: impl Into<String>) -> Result<T, AssetError> {
    Err(AssetError(msg.into()))
}

impl From<rokugan_scene::glb::GlbError> for AssetError {
    fn from(e: rokugan_scene::glb::GlbError) -> Self {
        AssetError(format!("glb: {}", e.0))
    }
}

/// The repository root (the directory holding `assets/` and `art/`):
/// `$ROKUGAN_ROOT` if set, else three levels above this crate's manifest,
/// else the nearest ancestor of the working directory that has
/// `assets/arenas`. `None` when the assets are not checked out.
pub fn repo_root() -> Option<PathBuf> {
    let ok = |p: &Path| p.join("assets").join("arenas").is_dir();
    if let Some(r) = std::env::var_os("ROKUGAN_ROOT").map(PathBuf::from) {
        if ok(&r) {
            return Some(r);
        }
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    if let Some(r) = manifest.ancestors().nth(3) {
        if ok(r) {
            return Some(r.to_path_buf());
        }
    }
    let cwd = std::env::current_dir().ok()?;
    cwd.ancestors().find(|p| ok(p)).map(Path::to_path_buf)
}

/// `art/True3d/<id>/<id>_base.glb` under the repo root.
pub fn fighter_path(root: &Path, id: &str) -> PathBuf {
    root.join("art").join("True3d").join(id).join(format!("{id}_base.glb"))
}

/// `assets/arenas/<id>.glb` under the repo root.
pub fn arena_path(root: &Path, id: &str) -> PathBuf {
    root.join("assets").join("arenas").join(format!("{id}.glb"))
}

/// A decoded RGBA8 image (sRGB-encoded colour), rows top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl TextureImage {
    pub fn solid(rgba: [u8; 4]) -> TextureImage {
        TextureImage { width: 1, height: 1, rgba: rgba.to_vec() }
    }

    /// Number of mip levels for a full chain.
    pub fn mip_count(&self) -> u32 {
        32 - self.width.max(self.height).max(1).leading_zeros()
    }

    /// Full mip chain (level 0 first), box-filtered in linear light so the
    /// sRGB texture does not darken as it minifies.
    pub fn mip_chain(&self) -> Vec<TextureImage> {
        self.filtered_mips(true)
    }

    pub(crate) fn filtered_mips(&self, srgb: bool) -> Vec<TextureImage> {
        let mut out = vec![self.clone()];
        let to_lin: Vec<f32> = (0..256).map(|i| { let c = i as f32 / 255.; if srgb { crate::arenas::srgb_to_linear(c) } else { c } }).collect();
        while out.last().is_some_and(|m| m.width > 1 || m.height > 1) {
            let src = out.last().unwrap();
            let (w, h) = ((src.width / 2).max(1), (src.height / 2).max(1));
            let mut rgba = vec![0u8; (w * h * 4) as usize];
            for y in 0..h {
                for x in 0..w {
                    let mut acc = [0f32; 4];
                    let mut n = 0.0;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (2 * x + dx).min(src.width - 1);
                        let sy = (2 * y + dy).min(src.height - 1);
                        let i = ((sy * src.width + sx) * 4) as usize;
                        for c in 0..3 {
                            acc[c] += to_lin[src.rgba[i + c] as usize];
                        }
                        acc[3] += src.rgba[i + 3] as f32 / 255.0;
                        n += 1.0;
                    }
                    let o = ((y * w + x) * 4) as usize;
                    for c in 0..3 {
                        let value = acc[c] / n;
                        rgba[o + c] = ((if srgb { linear_to_srgb(value) } else { value }) * 255.0 + 0.5) as u8;
                    }
                    rgba[o + 3] = (acc[3] / n * 255.0 + 0.5) as u8;
                }
            }
            out.push(TextureImage { width: w, height: h, rgba });
        }
        out
    }
}

pub fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn idx(v: &Value, key: &str) -> Option<usize> {
    v.get(key).and_then(Value::as_u64).map(|x| x as usize)
}

fn list<'a>(glb: &'a Glb, key: &str) -> &'a [Value] {
    glb.json.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

/// Decode glTF image `i` (embedded bufferView, or an external file next to
/// `base_dir`). PNG and JPEG only.
pub fn decode_image(glb: &Glb, i: usize, base_dir: Option<&Path>) -> Result<TextureImage, AssetError> {
    let img = list(glb, "images").get(i).ok_or_else(|| AssetError(format!("no image {i}")))?;
    let bytes: Vec<u8> = if let Some(bv) = idx(img, "bufferView") {
        let view = list(glb, "bufferViews").get(bv).ok_or_else(|| AssetError(format!("no bufferView {bv}")))?;
        let off = idx(view, "byteOffset").unwrap_or(0);
        let len = idx(view, "byteLength").ok_or_else(|| AssetError(format!("bufferView {bv}: no byteLength")))?;
        glb.bin.get(off..off + len).ok_or_else(|| AssetError(format!("image {i}: bytes outside BIN")))?.to_vec()
    } else if let Some(uri) = img.get("uri").and_then(Value::as_str) {
        if uri.starts_with("data:") {
            return aerr(format!("image {i}: data URIs are not supported"));
        }
        let dir = base_dir.ok_or_else(|| AssetError(format!("image {i}: external uri without a base dir")))?;
        std::fs::read(dir.join(uri)).map_err(|e| AssetError(format!("image {uri}: {e}")))?
    } else {
        return aerr(format!("image {i}: neither bufferView nor uri"));
    };
    let dynimg = image::load_from_memory(&bytes).map_err(|e| AssetError(format!("image {i}: {e}")))?;
    let rgba = dynimg.to_rgba8();
    Ok(TextureImage { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() })
}

/// The baseColor of material `m` as an image: the baseColorTexture times
/// baseColorFactor, or a 1x1 of the factor when untextured.
pub fn material_base_color(glb: &Glb, m: Option<usize>, base_dir: Option<&Path>) -> Result<TextureImage, AssetError> {
    let mat = m.and_then(|m| list(glb, "materials").get(m));
    let pbr = mat.and_then(|m| m.get("pbrMetallicRoughness"));
    let mut factor = [1f32; 4];
    if let Some(f) = pbr.and_then(|p| p.get("baseColorFactor")).and_then(Value::as_array) {
        for (k, v) in f.iter().take(4).enumerate() {
            factor[k] = v.as_f64().unwrap_or(1.0) as f32;
        }
    }
    let tex = pbr.and_then(|p| p.get("baseColorTexture")).and_then(|t| idx(t, "index"));
    let source = tex.and_then(|t| list(glb, "textures").get(t)).and_then(|t| idx(t, "source"));
    let mut img = match source {
        Some(s) => decode_image(glb, s, base_dir)?,
        None => {
            let px = factor.map(|c| (linear_to_srgb(c) * 255.0 + 0.5) as u8);
            return Ok(TextureImage::solid([px[0], px[1], px[2], (factor[3] * 255.0 + 0.5) as u8]));
        }
    };
    if factor != [1.0; 4] {
        for px in img.rgba.chunks_exact_mut(4) {
            for c in 0..3 {
                let lin = crate::arenas::srgb_to_linear(px[c] as f32 / 255.0) * factor[c];
                px[c] = (linear_to_srgb(lin) * 255.0 + 0.5) as u8;
            }
            px[3] = (px[3] as f32 * factor[3]).round().clamp(0.0, 255.0) as u8;
        }
    }
    Ok(img)
}

/// Area-weighted smooth vertex normals for an indexed triangle list.
pub fn smooth_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; positions.len()];
    for t in indices.chunks_exact(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let fn_ = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        n[a] += fn_;
        n[b] += fn_;
        n[c] += fn_;
    }
    n.into_iter().map(|v| v.try_normalize().unwrap_or(Vec3::Y)).collect()
}

/// GPU vertex of a skinned fighter (56 bytes, interleaved).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SkinVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

/// GPU vertex of static geometry (32 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct StaticVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

mod companion;
pub(crate) use companion::CompanionMaterial;
mod rigid;
#[cfg(test)]
mod companion_tests;
pub use rigid::RigidAsset;
mod stock;
mod wardrobe;
mod wardrobe_fall;

#[derive(Debug, Clone)]
struct SkinPart {
    vertices: Vec<SkinVertex>,
    indices: Vec<u32>,
    base_color: TextureImage,
    companion: Option<CompanionMaterial>,
    fall: Vec<crate::garment::GarmentFallVertex>,
    ponytail: Vec<crate::ponytail::VertexMode>,
}

pub struct SkinSurface<'a> {
    pub vertices: &'a [SkinVertex],
    pub indices: &'a [u32],
    pub base_color: &'a TextureImage,
    pub(crate) companion: Option<&'a CompanionMaterial>,
    pub garment: bool,
    /// Sparse relative position modes; empty for Stock and skin-only batches.
    pub fall: &'a [crate::garment::GarmentFallVertex],
    pub(crate) ponytail: &'a [crate::ponytail::VertexMode],
}

/// The stock body and rig, plus any body-free garment surfaces sharing that rig.
#[derive(Debug, Clone)]
pub struct FighterAsset {
    pub id: String,
    pub rig: Rig,
    pub vertices: Vec<SkinVertex>,
    pub indices: Vec<u32>,
    pub base_color: TextureImage,
    /// Standing height the bind pose was sized to (metres).
    pub height: f32,
    /// Model-space y of the feet after sizing (the mesh origin is the hips
    /// region for the Mixamo bodies, so this is about `-height / 2`).
    pub feet_y: f32,
    bind_scale: f32,
    outfit: Option<String>,
    stock: stock::StockAttachments,
    wardrobe: Vec<SkinPart>,
}

fn skin_vertices(g: &rokugan_scene::rig::SkinnedGeometry) -> Vec<SkinVertex> {
    let fallback;
    let normals = if let Some(normals) = &g.normals {
        normals
    } else {
        fallback = smooth_normals(&g.positions, &g.indices);
        &fallback
    };
    (0..g.positions.len()).map(|i| SkinVertex {
        position: g.positions[i].to_array(),
        normal: normals[i].to_array(),
        uv: g.uvs.as_ref().map_or(Vec2::ZERO, |u| u[i]).to_array(),
        joints: g.joints[i],
        weights: g.weights[i].to_array(),
    }).collect()
}

impl FighterAsset {
    /// Load `art/True3d/<id>/<id>_base.glb` and size it to the roster
    /// standing height.
    pub fn load_id(root: &Path, id: &str) -> Result<FighterAsset, AssetError> {
        let mut asset = FighterAsset::load(&fighter_path(root, id), id)?;
        asset.stock = stock::StockAttachments::load(root, &asset);
        Ok(asset)
    }

    pub fn load(path: &Path, id: &str) -> Result<FighterAsset, AssetError> {
        Self::load_body(path, id, Some(default_standing_height(id).unwrap_or(FALLBACK_STANDING_HEIGHT)))
    }

    /// Dedicated story-only model. Keep its authored scale, separate from roster paths and IDs.
    pub fn load_iuchiban_true_form(root: &Path) -> Result<FighterAsset, AssetError> {
        let path = root.join("art/True3d/bosses/iuchiban/true-form.glb");
        let a = Self::load_body(&path, "boss:iuchiban:true-form", None)?;
        if a.rig.mesh_name != "Body_Base" || !a.rig.mixamo_report().is_ok()
            || !a.height.is_finite() || !(2.0..=2.3).contains(&a.height)
            || a.feet_y.abs() > 0.001 || a.base_color.width < 16
        {
            return aerr("Iuchiban true-form GLB fails the boss body contract");
        }
        Ok(a)
    }

    fn load_body(path: &Path, id: &str, roster_height: Option<f32>) -> Result<FighterAsset, AssetError> {
        let glb = Glb::load(path)?;
        let mut rig = Rig::from_glb(&glb)?;
        let (height, bind_scale) = if let Some(height) = roster_height {
            (height, rig.size_to_height(height))
        } else {
            (rig.bounds().height(), 1.0)
        };
        let vertices = skin_vertices(&rig.geometry);
        let material = skinned_material(&glb, &rig.mesh_name);
        let base_color = material_base_color(&glb, material, path.parent())?;
        let feet_y = rig.bounds().min.y;
        let indices = rig.geometry.indices.clone();
        Ok(FighterAsset { id: id.to_string(), rig, vertices, indices, base_color, height, feet_y,
            bind_scale, outfit: None, stock: stock::StockAttachments::default(), wardrobe: Vec::new() })
    }

    /// Ratio of native GLB bind units to the roster standing height.
    pub fn bind_scale(&self) -> f32 {
        self.bind_scale
    }

    pub fn outfit_id(&self) -> Option<&str> {
        self.outfit.as_deref()
    }

    /// Neck joint and sized bind position, only for a successfully pinned fall.
    pub fn wardrobe_neck(&self) -> Option<(usize, Vec3)> {
        if !self.wardrobe.iter().any(|part| !part.fall.is_empty()) {
            return None;
        }
        let j = self.rig.bone_index("Neck")?;
        Some((j, self.rig.bones[j].inverse_bind.inverse().w_axis.truncate()))
    }

    /// The frozen Head/Spine2/Spine1 binding, only for tagged Chihaya hair.
    pub fn ponytail_rig(&self) -> Option<crate::ponytail::PonytailRig> {
        self.stock.ponytail
    }

    /// Stock body first, then independent stock attachments and any chosen wardrobe.
    pub fn surfaces(&self) -> impl Iterator<Item = SkinSurface<'_>> {
        std::iter::once(SkinSurface {
            vertices: &self.vertices, indices: &self.indices, base_color: &self.base_color, companion: None, garment: false, fall: &[], ponytail: &[],
        }).chain(self.stock.parts(self.outfit.is_some()).map(|part| SkinSurface {
            vertices: &part.vertices, indices: &part.indices, base_color: &part.base_color, companion: part.companion.as_ref(), garment: false, fall: &[], ponytail: &part.ponytail,
        })).chain(self.wardrobe.iter().map(|part| SkinSurface {
            vertices: &part.vertices, indices: &part.indices, base_color: &part.base_color, companion: None, garment: true, fall: &part.fall, ponytail: &[],
        }))
    }

    pub fn joint_count(&self) -> usize {
        self.rig.bones.len()
    }

    /// World-from-model transform, following js/live-fighter.js: feet at
    /// `feet` (world), mirrored by `facing` (+1 = opponent toward +X, -1 =
    /// toward -X; the mirror is `scale.x = facing`), and the body turned by
    /// [`STANDING_MODEL_YAW`] so the bind-facing (+Z) model stands 3/4 open
    /// to the camera while facing the opponent.
    pub fn placement(&self, feet: Vec3, facing: f32) -> Mat4 {
        self.placement_with_yaw(feet, facing, STANDING_MODEL_YAW)
    }

    /// [`FighterAsset::placement`] with an explicit model yaw (radians; JS
    /// lerps it toward pi/2 while lying and adds the animator spin).
    pub fn placement_with_yaw(&self, feet: Vec3, facing: f32, model_yaw: f32) -> Mat4 {
        let mirror = if facing < 0.0 { -1.0 } else { 1.0 };
        Mat4::from_translation(feet)
            * Mat4::from_scale(Vec3::new(mirror, 1.0, 1.0))
            * Mat4::from_rotation_y(model_yaw)
            * Mat4::from_translation(Vec3::new(0.0, -self.feet_y, 0.0))
    }
    /// World-from-model transform for an animation root
    /// (rokugan-anim `PoseFrame::root.position`). Unlike [`Self::placement`],
    /// this applies **no** `-feet_y` correction. The anim controller already
    /// folds the rig's feet offset into its grounding math
    /// (`crates/anim/src/controller.rs`: seated clips use
    /// `root_y = fy - lowest_skinned_y`, everything else `fy - floor`), so
    /// subtracting `feet_y` again lifts the fighter by `-feet_y`. That is
    /// invisible for rigs whose bind origin sits at the feet (akuro,
    /// `feet_y = 0.0`) and about a metre for rigs whose origin sits at the
    /// hips (natsuko, `feet_y = -0.9644`) — the "floating fighters" bug.
    /// Mirroring and yaw match [`Self::placement_with_yaw`].
    pub fn placement_from_anim_root(&self, root: Vec3, facing: f32, model_yaw: f32) -> Mat4 {
        let mirror = if facing < 0.0 { -1.0 } else { 1.0 };
        Mat4::from_translation(root) * Mat4::from_scale(Vec3::new(mirror, 1.0, 1.0)) * Mat4::from_rotation_y(model_yaw)
    }
}

/// js/live-fighter.js standing model yaw (`lerp(1.02, PI/2, lie)` at lie 0).
pub const STANDING_MODEL_YAW: f32 = 1.02;

/// Material of the first primitive of the mesh on the node named `mesh_name`
/// (falls back to the first skinned mesh node).
fn skinned_material(glb: &Glb, mesh_name: &str) -> Option<usize> {
    let nodes = list(glb, "nodes");
    let node = nodes
        .iter()
        .find(|n| n.get("name").and_then(Value::as_str) == Some(mesh_name) && n.get("mesh").is_some())
        .or_else(|| nodes.iter().find(|n| n.get("skin").is_some() && n.get("mesh").is_some()))?;
    let mesh = list(glb, "meshes").get(idx(node, "mesh")?)?;
    let prim = mesh.get("primitives")?.as_array()?.first()?;
    idx(prim, "material")
}

/// One drawable piece of an arena (one glTF primitive).
#[derive(Debug, Clone)]
pub struct ArenaSubmesh {
    /// World-space vertices (placement already applied).
    pub vertices: Vec<StaticVertex>,
    pub indices: Vec<u32>,
    pub base_color: TextureImage,
}

/// Arena placement, ported from js/arena.js: the model's bounding box is
/// centred, scaled so its larger horizontal extent is `2 * PLATFORM`
/// (16 m), yawed by the arena's `yaw_deg`, and dropped so the dominant
/// walkable surface along the fight lane sits at y = 0.
pub const PLATFORM: f32 = 8.0;

#[derive(Debug, Clone)]
pub struct ArenaAsset {
    pub id: String,
    pub submeshes: Vec<ArenaSubmesh>,
    /// World-space bounds after placement.
    pub min: Vec3,
    pub max: Vec3,
    /// Height (in placed-but-not-dropped space) of the floor that was moved
    /// to y = 0; `None` when no upward surface was found on the lane.
    pub floor: Option<f32>,
}

/// CPU index of walkable surface triangles within the match footprint. Keep
/// exact triangle hits at runtime rather than interpolating across gaps/steps.
#[derive(Debug)]
pub struct LaneSupport {
    half_width: f32,
    half_depth: f32,
    strips: Vec<Vec<[Vec3; 3]>>,
}

impl LaneSupport {
    // Metre-wide strips in world X; Z is tested at the actual fighter depth.
    fn strip(&self, x: f32) -> usize {
        ((x + self.half_width) as usize).min(self.strips.len() - 1)
    }

    pub fn at(&self, x: f32, z: f32) -> Option<f32> {
        if x.abs() <= self.half_width && z.abs() <= self.half_depth {
            return self.strips[self.strip(x)].iter().filter_map(|t| support_hit(t, x, z)).max_by(f32::total_cmp);
        }
        None
    }
}

fn support_hit(t: &[Vec3; 3], x: f32, z: f32) -> Option<f32> {
    vertical_hit(t, x, z).filter(|y| (-0.45..=crate::gpu::LANE_Y).contains(y))
}

impl ArenaAsset {
    pub fn load_id(root: &Path, def: &ArenaDef) -> Result<ArenaAsset, AssetError> {
        ArenaAsset::load(&arena_path(root, def.id), def.id, def.yaw_deg)
    }

    pub fn load(path: &Path, id: &str, yaw_deg: f32) -> Result<ArenaAsset, AssetError> {
        let glb = Glb::load(path)?;
        // Collect every mesh primitive in model space (node transforms applied).
        let mut parts: Vec<(Vec<Vec3>, Vec<Vec2>, Option<Vec<Vec3>>, Vec<u32>, Option<usize>)> = Vec::new();
        let mut stack: Vec<(usize, Mat4)> = glb.scene_nodes(glb.scene())?.into_iter().map(|n| (n, Mat4::IDENTITY)).collect();
        while let Some((ni, parent)) = stack.pop() {
            let node = glb.node(ni)?;
            let local = match node.matrix {
                Some(m) => Mat4::from_cols_array(&m),
                None => Mat4::from_scale_rotation_translation(
                    Vec3::from_array(node.scale),
                    Quat::from_array(node.rotation),
                    Vec3::from_array(node.translation),
                ),
            };
            let world = parent * local;
            stack.extend(node.children.iter().map(|&c| (c, world)));
            let Some(mi) = node.mesh else { continue };
            let prims = glb.mesh(mi)?.get("primitives").and_then(Value::as_array).cloned().unwrap_or_default();
            for p in prims {
                if p.get("mode").and_then(Value::as_u64).unwrap_or(4) != 4 {
                    continue;
                }
                let attrs = p.get("attributes").ok_or_else(|| AssetError("primitive without attributes".into()))?;
                let pos_i = idx(attrs, "POSITION").ok_or_else(|| AssetError("primitive without POSITION".into()))?;
                let pos: Vec<Vec3> = glb.read_f32(pos_i)?.chunks_exact(3).map(|c| world.transform_point3(Vec3::new(c[0], c[1], c[2]))).collect();
                let uv: Vec<Vec2> = match idx(attrs, "TEXCOORD_0") {
                    Some(a) => glb.read_f32(a)?.chunks_exact(2).map(|c| Vec2::new(c[0], c[1])).collect(),
                    None => vec![Vec2::ZERO; pos.len()],
                };
                let nrm = match idx(attrs, "NORMAL") {
                    Some(a) => Some(glb.read_f32(a)?.chunks_exact(3).map(|c| world.transform_vector3(Vec3::new(c[0], c[1], c[2])).normalize_or(Vec3::Y)).collect()),
                    None => None,
                };
                let ind = match idx(&p, "indices") {
                    Some(a) => glb.read_u32(a)?,
                    None => (0..pos.len() as u32).collect(),
                };
                if uv.len() != pos.len() {
                    return aerr("TEXCOORD_0 count differs from POSITION");
                }
                parts.push((pos, uv, nrm, ind, idx(&p, "material")));
            }
        }
        if parts.is_empty() {
            return aerr(format!("{}: no triangle meshes", path.display()));
        }
        // Placement: centre, scale to the platform, yaw.
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for (pos, ..) in &parts {
            for p in pos {
                lo = lo.min(*p);
                hi = hi.max(*p);
            }
        }
        let size = hi - lo;
        let k = 2.0 * PLATFORM / size.x.max(size.z).max(1e-6);
        let place = Mat4::from_rotation_y(yaw_deg.to_radians()) * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-(lo + hi) * 0.5);
        let mut placed: Vec<(Vec<Vec3>, Vec<Vec2>, Vec<Vec3>, Vec<u32>, Option<usize>)> = parts
            .into_iter()
            .map(|(pos, uv, nrm, ind, mat)| {
                let pos: Vec<Vec3> = pos.iter().map(|p| place.transform_point3(*p)).collect();
                let nrm = match nrm {
                    Some(n) => n.iter().map(|v| place.transform_vector3(*v).normalize_or(Vec3::Y)).collect(),
                    None => smooth_normals(&pos, &ind),
                };
                (pos, uv, nrm, ind, mat)
            })
            .collect();
        // These dioramas have stepped or uneven foregrounds. Where the broad
        // floor vote finds a different terrace, use a surveyed playable slice
        // (world metres after scaling, before dropping). The camera still
        // looks down the same z=0 fight line.
        let (lane_x, lane_z, surveyed_floor) = match id {
            "kakita_garden" => (0.0, 0.80, Some(-6.62)), // pale forecourt, not the raised terrace
            "lion_ford" => (0.0, 0.28, None), // clear the near platform edge
            "squid_shrine" => (0.0, 0.0, Some(-4.06)), // central basin, not outer shelves
            "scorpion_rooftops" => (0.0, 0.12, Some(-4.29)),
            "phoenix_temple" => (0.0, 0.35, Some(-5.23)),
            "plains_of_thunder" => (0.0, 0.95, None),
            "unicorn_steppe" => (0.65, 0.0, None), // move off the elevated step on the left
            _ => (0.0, 0.0, None),
        };
        let floor = surveyed_floor.or_else(|| {
            lane_floor_at(placed.iter().map(|(p, _, _, i, _)| (p.as_slice(), i.as_slice())), lane_z)
        });
        let drop = floor.unwrap_or(0.0);
        let (mut wmin, mut wmax) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for (pos, ..) in &mut placed {
            for p in pos.iter_mut() {
                *p -= Vec3::new(lane_x, drop, lane_z);
                wmin = wmin.min(*p);
                wmax = wmax.max(*p);
            }
        }
        let mut submeshes = Vec::new();
        for (pos, uv, nrm, indices, mat) in placed {
            let vertices = (0..pos.len())
                .map(|i| StaticVertex { position: pos[i].to_array(), normal: nrm[i].to_array(), uv: uv[i].to_array() })
                .collect();
            submeshes.push(ArenaSubmesh { vertices, indices, base_color: material_base_color(&glb, mat, path.parent())? });
        }
        Ok(ArenaAsset { id: id.to_string(), submeshes, min: wmin, max: wmax, floor })
    }

    fn support_triangles(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.submeshes.iter().flat_map(|s| {
            s.indices.chunks_exact(3).filter_map(move |i| {
                let t = [i[0], i[1], i[2]].map(|i| Vec3::from_array(s.vertices[i as usize].position));
                let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                (n.y >= 0.42).then_some(t)
            })
        })
    }

    /// Visible floor under a point on the cut-away fight lane. Ignore the
    /// undersides of the diorama, steep walls and clipped scenery above it.
    pub fn lane_support(&self, x: f32, z: f32) -> Option<f32> {
        self.support_triangles().filter_map(|t| support_hit(&t, x, z)).max_by(f32::total_cmp)
    }

    /// Prepare repeated support queries without walking the stage mesh on
    /// every draw. The footprint is centred at the world origin.
    pub fn index_lane_support(&self, half_width: f32, half_depth: f32) -> LaneSupport {
        let mut support = LaneSupport {
            half_width,
            half_depth,
            strips: vec![Vec::new(); (2.0 * half_width).ceil() as usize + 1],
        };
        for t in self.support_triangles() {
            // Match vertical_hit's conservative edge tolerance at strip seams.
            let lo = t[0].min(t[1]).min(t[2]) - Vec3::splat(1e-4);
            let hi = t[0].max(t[1]).max(t[2]) + Vec3::splat(1e-4);
            if lo.x > half_width || hi.x < -half_width || lo.z > half_depth || hi.z < -half_depth
                || lo.y > crate::gpu::LANE_Y || hi.y < -0.45
            {
                continue;
            }
            let first = support.strip(lo.x);
            let last = support.strip(hi.x);
            for strip in &mut support.strips[first..=last] {
                strip.push(t);
            }
        }
        support
    }

    pub fn triangle_count(&self) -> usize {
        self.submeshes.iter().map(|s| s.indices.len() / 3).sum()
    }
}

/// Vote across all upward-facing crossings, not just the topmost hit:
/// roofs and overhangs can otherwise hide the playable ground from the probe.
pub fn lane_floor<'a>(meshes: impl Iterator<Item = (&'a [Vec3], &'a [u32])>) -> Option<f32> {
    lane_floor_at(meshes, 0.0)
}

fn lane_floor_at<'a>(meshes: impl Iterator<Item = (&'a [Vec3], &'a [u32])>, lane_z: f32) -> Option<f32> {
    // Only triangles whose xz box touches the lane can be hit.
    let mut tris: Vec<[Vec3; 3]> = Vec::new();
    for (pos, ind) in meshes {
        for t in ind.chunks_exact(3) {
            let (a, b, c) = (pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
            let (x0, x1) = (a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x));
            let (z0, z1) = (a.z.min(b.z).min(c.z), a.z.max(b.z).max(c.z));
            if x1 >= -5.6 && x0 <= 5.6 && z1 >= lane_z - 0.7 && z0 <= lane_z + 0.7
                && (b - a).cross(c - a).normalize_or_zero().y > 0.92
            {
                tris.push([a, b, c]);
            }
        }
    }
    let mut votes: std::collections::BTreeMap<i32, u32> = Default::default();
    for ix in 0..=22 {
        let x = -5.5 + ix as f32 * 0.5;
        for iz in 0..=4 {
            let z = lane_z - 0.6 + iz as f32 * 0.3;
            for t in &tris {
                if let Some(y) = vertical_hit(t, x, z) {
                    *votes.entry((y * 10.0).round() as i32).or_default() += 1;
                }
            }
        }
    }
    // Mode; BTreeMap iterates ascending so `>` keeps the lower on ties.
    let mut mode: Option<(i32, u32)> = None;
    for (&k, &v) in &votes {
        if mode.is_none_or(|(_, mv)| v > mv) {
            mode = Some((k, v));
        }
    }
    mode.map(|(k, _)| k as f32 / 10.0)
}

/// Height where the vertical line through (x, z) crosses triangle `t`.
fn vertical_hit(t: &[Vec3; 3], x: f32, z: f32) -> Option<f32> {
    let (a, b, c) = (t[0], t[1], t[2]);
    let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
    if d.abs() < 1e-12 {
        return None;
    }
    let l1 = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
    let l2 = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
    let l3 = 1.0 - l1 - l2;
    let e = -1e-6;
    (l1 >= e && l2 >= e && l3 >= e).then(|| l1 * a.y + l2 * b.y + l3 * c.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_layouts_are_tight() {
        assert_eq!(std::mem::size_of::<SkinVertex>(), 56);
        assert_eq!(std::mem::size_of::<StaticVertex>(), 32);
    }

    #[test]
    fn mip_chain_reaches_one_pixel_and_keeps_grey() {
        let img = TextureImage { width: 8, height: 4, rgba: [128u8, 128, 128, 255].repeat(32) };
        assert_eq!(img.mip_count(), 4);
        let chain = img.mip_chain();
        assert_eq!(chain.len(), 4);
        assert_eq!((chain[3].width, chain[3].height), (1, 1));
        assert!((chain[3].rgba[0] as i32 - 128).abs() <= 1);
    }

    #[test]
    fn floor_probe_takes_the_mode_of_up_surfaces() {
        // A big floor at y = 0.3 and a small raised block at y = 1.0.
        let quad = |x0: f32, x1: f32, y: f32| {
            let p = vec![Vec3::new(x0, y, -2.0), Vec3::new(x1, y, -2.0), Vec3::new(x1, y, 2.0), Vec3::new(x0, y, 2.0)];
            (p, vec![0u32, 2, 1, 0, 3, 2])
        };
        let (fp, fi) = quad(-8.0, 8.0, 0.3);
        let (bp, bi) = quad(1.0, 2.0, 1.0);
        let f = lane_floor([(fp.as_slice(), fi.as_slice()), (bp.as_slice(), bi.as_slice())].into_iter());
        assert_eq!(f, Some(0.3));
        // No up-facing geometry: no floor.
        let wall = vec![Vec3::new(-8.0, 0.0, 0.0), Vec3::new(8.0, 0.0, 0.0), Vec3::new(0.0, 3.0, 0.0)];
        assert_eq!(lane_floor([(wall.as_slice(), [0u32, 1, 2].as_slice())].into_iter()), None);
    }

    #[test]
    fn floor_probe_sees_under_a_downward_facing_ceiling() {
        let quad = |y| [Vec3::new(-8.0, y, -1.0), Vec3::new(8.0, y, -1.0),
                         Vec3::new(8.0, y, 1.0), Vec3::new(-8.0, y, 1.0)];
        let floor = quad(0.3);
        let ceiling = quad(2.0);
        let up = [0, 2, 1, 0, 3, 2];
        let down = [0, 1, 2, 0, 2, 3];
        assert_eq!(lane_floor([(&floor[..], &up[..]), (&ceiling[..], &down[..])].into_iter()), Some(0.3));
    }

    #[test]
    fn surveyed_lanes_support_the_showcase_pair() {
        let Some(root) = repo_root() else { return };
        for id in ["kakita_garden", "lion_ford", "squid_shrine", "unicorn_steppe"] {
            let asset = ArenaAsset::load_id(&root, crate::arenas::arena_def(id).unwrap()).unwrap();
            for x in [-1.5, 1.5] {
                let y = asset.lane_support(x, 0.0).unwrap_or_else(|| panic!("no support: {id} at {x}"));
                assert!(y.abs() < 0.22, "{id} support at {x}: {y}");
            }
        }
    }

    #[test]
    fn smooth_normals_of_a_flat_quad_point_up() {
        let p = [Vec3::ZERO, Vec3::X, Vec3::new(1.0, 0.0, -1.0), Vec3::new(0.0, 0.0, -1.0)];
        let n = smooth_normals(&p, &[0, 1, 2, 0, 2, 3]);
        assert!(n.iter().all(|v| v.abs_diff_eq(Vec3::Y, 1e-6)));
    }

    #[test]
    fn mitsue_stock_uses_authored_body_and_portrait_materials() {
        let root = repo_root().unwrap();
        let body = FighterAsset::load(&fighter_path(&root, "mitsue"), "mitsue").unwrap();
        let stock = FighterAsset::load_id(&root, "mitsue").unwrap();
        assert_eq!((stock.base_color.width, stock.base_color.height), (1024, 1024));
        assert_eq!(stock.base_color, body.base_color, "keep authored body albedo");
        assert_eq!(stock.vertices, body.vertices, "do not repaint or reshape Stock");
        let head = stock.rig.bone_index("Head").unwrap() as u16;
        let details: Vec<_> = stock.surfaces().skip(1).collect();
        assert_eq!(details.len(), 4, "authored blue-black hair material groups must be rendered");
        for part in details {
            assert!(!part.vertices.is_empty() && !part.indices.is_empty());
            assert!(part.vertices.iter().all(|v| v.joints[0] == head && v.weights[0] == 1.0));
            assert!(part.base_color.width > 1);
            assert!(!part.garment);
        }
        assert_eq!(body.surfaces().count(), 1, "standalone body without portrait input stays usable");
    }

    #[test]
    fn stock_attachments_match_the_frozen_roster() {
        // Frozen JS portrait-hair-index.js and roster-receipt.json; no wardrobe rows.
        let root = repo_root().unwrap();
        for (id, hair, band, guard) in [
            ("rensei", true, false, false),
            ("natsuko", true, false, true),
            ("gendo", true, false, false),
            ("shizue", true, true, false),
            ("haruki", true, false, false),
            ("mitsue", true, false, false),
            ("tamotsu", true, false, false),
            ("sayo", true, false, false),
            ("yosai", false, false, false),
            ("sachiko", true, true, false),
            ("yasurugi", true, false, false),
            ("shogen", true, false, false),
            ("akuro", true, false, false),
            ("chihaya", true, false, false),
            ("katsuo", true, false, false),
        ] {
            let asset = FighterAsset::load_id(&root, id).unwrap();
            assert_eq!(asset.outfit_id(), None, "{id}: no package on Stock");
            assert_eq!(asset.ponytail_rig().is_some(), id == "chihaya", "{id}: portrait flow ownership");
            let mut surfaces = asset.surfaces().skip(1);
            for (present, path, bone, joint_local) in [
                (hair, format!("hair/{id}/portrait.glb"), "Head", false),
                (band, format!("hair/{id}/signature-band.glb"), "Head", false),
                (guard, "natsuko/wardrobe/Armor_Shoulder_R.glb".into(), "RightArm", true),
            ] {
                if !present { continue; }
                let joint = asset.rig.bone_index(bone).unwrap();
                let size = Mat4::from_scale(Vec3::splat(asset.bind_scale()));
                let bind = if joint_local {
                    asset.rig.bones[joint].inverse_bind.inverse() * size
                } else { size };
                let source = RigidAsset::load(&root.join("art/True3d").join(&path)).unwrap();
                for raw in source.surfaces() {
                    let mounted = surfaces.next().unwrap_or_else(|| panic!("{id}: missing {path}"));
                    assert_eq!(mounted.indices, raw.indices, "{id}/{path}");
                    assert_eq!(mounted.base_color, raw.base_color, "{id}/{path}: authored finish");
                    assert_eq!(mounted.vertices.len(), raw.vertices.len());
                    assert!(!mounted.garment && mounted.fall.is_empty());
                    for (m, v) in mounted.vertices.iter().zip(raw.vertices) {
                        assert_eq!(m.joints[0] as usize, joint, "{id}/{path}: {bone}");
                        assert_eq!(m.weights, [1.0, 0.0, 0.0, 0.0]);
                        assert_eq!(m.uv, v.uv);
                        assert!(Vec3::from_array(m.position).abs_diff_eq(
                            bind.transform_point3(Vec3::from_array(v.position)), 1e-6));
                    }
                }
            }
            assert!(surfaces.next().is_none(), "{id}: unexpected Stock layer");
        }
    }

    #[test]
    fn fighter_asset_loads_with_texture() {
        let Some(root) = repo_root() else { return };
        let path = fighter_path(&root, "natsuko");
        if !path.is_file() {
            return;
        }
        let f = FighterAsset::load(&path, "natsuko").unwrap();
        assert_eq!(f.joint_count(), 65);
        assert_eq!(f.vertices.len(), f.rig.geometry.positions.len());
        assert_eq!(f.indices.len() % 3, 0);
        assert_eq!((f.base_color.width, f.base_color.height), (1024, 1024));
        assert!((f.rig.bounds().height() - f.height).abs() < 1e-3);
        // Feet land on the floor through the placement transform.
        let m = f.placement(Vec3::new(2.0, 0.0, 0.0), -1.0);
        assert!(m.determinant() < 0.0, "facing -1 mirrors");
        assert!(m.transform_point3(Vec3::new(0.0, f.feet_y, 0.0)).abs_diff_eq(Vec3::new(2.0, 0.0, 0.0), 1e-4));
    }
}
