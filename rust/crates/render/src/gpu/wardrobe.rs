//! Position-only morph uploads for the affected material batches. Cache per
//! draw slot, not per outfit handle: same-look mirrors can move differently.
use super::*;
use crate::garment::{GarmentFallVertex, apply_fall};

pub(super) struct Source {
    pub(super) vertices: Vec<SkinVertex>,
    pub(super) modes: Vec<GarmentFallVertex>,
}

struct MorphedPart {
    buffer: wgpu::Buffer,
    vertices: Vec<SkinVertex>,
}

pub(super) struct MorphedDraw {
    fighter: FighterId,
    offset: Vec3,
    parts: Vec<Option<MorphedPart>>,
}

impl DrawSlot {
    pub(super) fn prepare_fall(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        g: &GpuFighter,
        f: &FighterInstance<'_>,
    ) {
        if self
            .fall
            .as_ref()
            .is_some_and(|last| last.fighter != f.fighter)
        {
            self.fall = None;
        }
        if f.wardrobe_offset == Vec3::ZERO || !g.falls.iter().any(Option::is_some) {
            return;
        }
        let draw = self.fall.get_or_insert_with(|| MorphedDraw {
            fighter: f.fighter,
            offset: Vec3::ZERO,
            parts: g
                .falls
                .iter()
                .map(|source| {
                    source.as_ref().map(|source| MorphedPart {
                        vertices: source.vertices.clone(),
                        buffer: device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some("wardrobe fall vertices"),
                            size: std::mem::size_of_val(&source.vertices[..]) as u64,
                            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                            mapped_at_creation: false,
                        }),
                    })
                })
                .collect(),
        });
        if draw.offset == f.wardrobe_offset {
            return;
        }
        draw.offset = f.wardrobe_offset;
        for (source, morphed) in g.falls.iter().zip(&mut draw.parts) {
            let (Some(source), Some(morphed)) = (source, morphed) else {
                continue;
            };
            apply_fall(
                &source.vertices,
                &source.modes,
                draw.offset,
                &mut morphed.vertices,
            );
            queue.write_buffer(&morphed.buffer, 0, bytemuck::cast_slice(&morphed.vertices));
        }
    }

    pub(super) fn skin_vertices<'a>(
        &'a self,
        part: usize,
        mesh: &'a GpuSubmesh,
        f: &FighterInstance<'_>,
    ) -> &'a wgpu::Buffer {
        if f.wardrobe_offset != Vec3::ZERO
            && let Some(morphed) = &self.fall
            && let Some(m) = &morphed.parts[part]
        {
            return &m.buffer;
        }
        &mesh.vertices
    }
}
