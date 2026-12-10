//! CPU geometry and frame contract for the layered Unicorn Steppe pilot.

#[cfg(test)]
mod tests;

use crate::assets::{AssetError, SkinVertex, TextureImage, material_base_color, smooth_normals};
use glam::{Mat4, Vec3};
use rokugan_scene::glb::Glb;
use std::path::Path;

pub const ID: &str = "unicorn_steppe";
pub const CARD_FRAMES: u64 = 12;
pub const DEPART_TICKS: u64 = 84;
const JOINTS: usize = 9;
const BODY: usize = 0;
const HEAD: usize = 1;
const EAR: usize = 2;
const TAIL: usize = 3;
const LEGS: usize = 4;
const FRUIT: usize = 8;
const SCALE: f32 = 0.70;
const CORNER: Vec3 = Vec3::new(-3.55, 0.0, -3.18);
const YAW: f32 = std::f32::consts::PI - 0.12;
const MESH: &str = "art/setpieces/meshes/setpiece_persimmon_horse_00001_.glb";

/// Sampled by the app using only the SetPieces clock. The GPU does not animate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteppeFrame {
    pub horse: HorsePose,
    pub card_frames: [u8; 3],
    pub backdrop_rgb: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HorsePose {
    pub head: f32,
    pub ear: f32,
    pub tail: f32,
    /// Fraction of the exit path elapsed (time, not distance).
    pub departure: f32,
    pub stride: f32,
}

fn pivot(p: Vec3, rotation: Mat4) -> Mat4 {
    Mat4::from_translation(p) * rotation * Mat4::from_translation(-p)
}

pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const HIP: [Vec3; 4] = [
    Vec3::new(0.30, -0.24, -0.14),
    Vec3::new(0.30, -0.24, 0.14),
    Vec3::new(-0.55, -0.17, -0.15),
    Vec3::new(-0.55, -0.17, 0.15),
];

impl HorsePose {
    pub(crate) fn palette(self) -> [Mat4; JOINTS] {
        let t = self.departure;
        let gait = smooth(0.0, 0.18, t);
        let distance = 16.0 * t * t * (2.0 - t);
        let root = Mat4::from_translation(Vec3::new(
            distance / SCALE,
            0.12 * gait * (1.0 - self.stride.cos()),
            0.0,
        ));
        let dip = -0.24 * smooth(-0.1, -1.2, self.head);
        let neck = Mat4::from_translation(Vec3::Y * dip)
            * pivot(
                Vec3::new(0.27, -0.07, 0.0),
                Mat4::from_rotation_z(self.head),
            );
        let mut j = [Mat4::IDENTITY; JOINTS];
        j[BODY] = root;
        j[HEAD] = root * neck;
        j[EAR] = root * neck * pivot(Vec3::new(0.64, 0.74, 0.0), Mat4::from_rotation_x(self.ear));
        j[TAIL] = root
            * pivot(
                Vec3::new(-0.74, 0.14, 0.0),
                Mat4::from_rotation_x(self.tail),
            );
        // Stagger the hind pair, diagonal and leading foreleg for a three-beat gait.
        for (leg, phase) in [2.6, 4.0, 0.0, 2.4].into_iter().enumerate() {
            let swing = (self.stride + phase).sin() * (0.40 * gait);
            j[LEGS + leg] = root * pivot(HIP[leg], Mat4::from_rotation_z(swing));
        }
        // j[FRUIT] deliberately remains identity as the horse leaves.
        j
    }
}

pub(crate) const CARDS: [Card; 3] = [
    Card {
        name: "grass",
        tile: [144, 76],
        rect: [0.665, 0.725, 0.865, 0.885],
        far: false,
    },
    Card {
        name: "hawk",
        tile: [112, 82],
        rect: [0.604, 0.213, 0.709, 0.346],
        far: true,
    },
    Card {
        name: "cloud_camp",
        tile: [144, 90],
        rect: [0.395, 0.172, 0.597, 0.441],
        far: true,
    },
];

pub(crate) struct Card {
    name: &'static str,
    tile: [u32; 2],
    /// Left/top/right/bottom, matching the top-down painted art UV domain.
    rect: [f32; 4],
    far: bool,
}

impl Card {
    pub(crate) fn clip_transform(&self, [hx, hy, middle, far]: [f32; 4], center: f32) -> Mat4 {
        let [l, t, r, b] = self.rect;
        let scroll = if self.far { far } else { middle };
        Mat4::from_scale_rotation_translation(
            Vec3::new((r - l) / hx, -(b - t) / hy, 1.0),
            glam::Quat::IDENTITY,
            Vec3::new((l - 0.5 - scroll) / hx, (1.0 - center - t) / hy, 0.0),
        )
    }

    /// Inset half a texel and sample LOD 0 so bilinear filtering can't read
    /// the neighboring animation frame even under minification.
    pub(crate) fn tile_uv(&self, frame: u8) -> [f32; 4] {
        let i = u32::from(frame) % CARD_FRAMES as u32;
        let [w, h] = self.tile.map(|n| n as f32);
        [
            ((i % 4) as f32 + 0.5 / w) / 4.0,
            ((i / 4) as f32 + 0.5 / h) / 3.0,
            (1.0 - 1.0 / w) / 4.0,
            (1.0 - 1.0 / h) / 3.0,
        ]
    }

    fn load(&self, root: &Path) -> Result<TextureImage, AssetError> {
        let path = root.join(format!(
            "art/setpieces/prepared/steppe_{}_card.webp",
            self.name
        ));
        let err = |e: &dyn std::fmt::Display| AssetError(format!("{}: {e}", path.display()));
        let mut reader = image::ImageReader::with_format(
            std::io::BufReader::new(std::fs::File::open(&path).map_err(|e| err(&e))?),
            image::ImageFormat::WebP,
        );
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(self.tile[0] * 4);
        limits.max_image_height = Some(self.tile[1] * 3);
        reader.limits(limits);
        let img = reader.decode().map_err(|e| err(&e))?.into_rgba8();
        let (width, height) = img.dimensions();
        if [width, height] != [self.tile[0] * 4, self.tile[1] * 3] {
            return Err(err(&"wrong Steppe atlas dimensions"));
        }
        Ok(TextureImage {
            width,
            height,
            rgba: img.into_raw(),
        })
    }
}

pub(crate) struct SteppeAssets {
    pub horse: HorseMesh,
    pub cards: [TextureImage; 3],
}

impl SteppeAssets {
    pub fn load(root: &Path) -> Result<Self, AssetError> {
        let [grass, hawk, cloud] = CARDS.each_ref().map(|c| c.load(root));
        Ok(Self {
            horse: HorseMesh::load(root)?,
            cards: [grass?, hawk?, cloud?],
        })
    }
}

pub(crate) struct HorseMesh {
    pub vertices: Vec<SkinVertex>,
    pub indices: Vec<u32>,
    pub fruit_indices: u32,
    pub base_color: TextureImage,
    pub model: Mat4,
}

// The pinned mesh has a separate 124-vertex fruit entirely within this
// measured bind box; the GLB has no named fruit node. A mixed triangle or
// missing fruit is an asset error, not a reason to drag it with the horse.
fn is_fruit(p: Vec3) -> bool {
    (0.716..=0.834).contains(&p.x)
        && (-0.915..=-0.788).contains(&p.y)
        && (-0.075..=0.042).contains(&p.z)
}

fn weights(p: Vec3) -> ([u16; 4], [f32; 4]) {
    if is_fruit(p) {
        return ([FRUIT as u16, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
    }
    let head = smooth(0.12, 0.52, p.x) * smooth(-0.20, 0.38, p.y);
    let ear = head * smooth(0.745, 0.855, p.y) * smooth(0.54, 0.64, p.x);
    let tail = smooth(-0.65, -0.95, p.x) * smooth(0.24, -0.28, p.y);
    let fore = p.x > 0.0;
    let leg = LEGS + if fore { 0 } else { 2 };
    let legs = smooth(-0.26, -0.61, p.y)
        * if fore {
            smooth(-0.08, 0.12, p.x)
        } else {
            smooth(-0.25, -0.46, p.x)
        }
        * (1.0 - tail);
    // Adjacent fore/hind regions never overlap with the upper head weights.
    if legs > 0.0 {
        let side = smooth(-0.035, 0.035, p.z);
        (
            [BODY as u16, leg as u16, (leg + 1) as u16, TAIL as u16],
            [(1.0 - tail) - legs, legs * (1.0 - side), legs * side, tail],
        )
    } else {
        (
            [BODY as u16, HEAD as u16, EAR as u16, TAIL as u16],
            [1.0 - head - tail, head - ear, ear, tail],
        )
    }
}

impl HorseMesh {
    fn load(root: &Path) -> Result<Self, AssetError> {
        let path = root.join(MESH);
        let glb = Glb::load(&path)?;
        let err = || {
            AssetError(format!(
                "{}: expected pinned rigid Persimmon mesh layout",
                path.display()
            ))
        };
        let [node] = glb.scene_nodes(glb.scene())?[..] else {
            return Err(err());
        };
        let node = glb.node(node)?;
        if node.matrix.is_some()
            || node.scale != [1.0; 3]
            || node.translation != [0.0; 3]
            || node.rotation != [0.0, 0.0, 0.0, 1.0]
            || !node.children.is_empty()
            || node.skin.is_some()
        {
            return Err(err());
        }
        let mesh = glb.mesh(node.mesh.ok_or_else(err)?)?;
        let [prim] = mesh["primitives"].as_array().ok_or_else(err)?.as_slice() else {
            return Err(err());
        };
        let attr = |v: &serde_json::Value| v.as_u64().map(|n| n as usize).ok_or_else(err);
        if prim["mode"].as_u64().unwrap_or(4) != 4 {
            return Err(err());
        }
        let xyz = glb.read_f32(attr(&prim["attributes"]["POSITION"])?)?;
        let uv = glb.read_f32(attr(&prim["attributes"]["TEXCOORD_0"])?)?;
        let raw = glb.read_u32(attr(&prim["indices"])?)?;
        if xyz.is_empty()
            || raw.is_empty()
            || xyz.len() % 3 != 0
            || xyz.len() / 3 * 2 != uv.len()
            || raw.len() % 3 != 0
            || raw.iter().any(|&i| i as usize >= xyz.len() / 3)
            || xyz.iter().chain(&uv).any(|f| !f.is_finite())
        {
            return Err(err());
        }
        let pos: Vec<_> = xyz.chunks_exact(3).map(Vec3::from_slice).collect();
        let normals = smooth_normals(&pos, &raw);
        let tex = material_base_color(&glb, Some(attr(&prim["material"])?), path.parent())?;
        let floor = pos
            .iter()
            .map(|p| p.y)
            .min_by(f32::total_cmp)
            .ok_or_else(err)?;
        let vertices = pos
            .iter()
            .zip(normals)
            .zip(uv.chunks_exact(2))
            .map(|((&p, n), uv)| {
                let (joints, weights) = weights(p);
                SkinVertex {
                    position: p.to_array(),
                    normal: n.to_array(),
                    uv: [uv[0], uv[1]],
                    joints,
                    weights,
                }
            })
            .collect();
        let mut fruit = Vec::new();
        let mut horse = Vec::new();
        for t in raw.chunks_exact(3) {
            match t.iter().filter(|&&i| is_fruit(pos[i as usize])).count() {
                0 => horse.extend_from_slice(t),
                3 => fruit.extend_from_slice(t),
                _ => return Err(err()),
            }
        }
        let fruit_indices = fruit.len() as u32;
        if fruit_indices == 0 || horse.is_empty() {
            return Err(err());
        }
        fruit.extend(horse);
        let model = Mat4::from_scale_rotation_translation(
            Vec3::splat(SCALE),
            glam::Quat::from_rotation_y(YAW),
            CORNER + Vec3::Y * (0.01 - floor * SCALE),
        );
        Ok(Self {
            vertices,
            indices: fruit,
            fruit_indices,
            base_color: tex,
            model,
        })
    }
}
