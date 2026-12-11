//! Sparse Chihaya position/normal deformation in the existing rigid batches.
use super::*;
use crate::ponytail::{Deform, VertexMode};

pub(super) struct Part {
    pub(super) rest: Vec<SkinVertex>,
    pub(super) modes: Vec<VertexMode>,
}

pub(super) struct Source {
    pub(super) head: usize,
    pub(super) parts: Vec<Option<Part>>,
}

struct MorphedPart {
    vertices: Vec<SkinVertex>,
    buffer: wgpu::Buffer,
}

pub(super) struct Draw {
    fighter: FighterId,
    last: Option<(Mat4, [Mat4; 3])>,
    parts: Vec<Option<MorphedPart>>,
}

impl DrawSlot {
    pub(super) fn prepare_ponytail(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        g: &GpuFighter,
        f: &FighterInstance<'_>,
    ) {
        let (Some(source), Some(tail)) = (&g.ponytail, f.palette.get(g.joints..)) else {
            self.ponytail = None;
            return;
        };
        let Ok(frame) = <[Mat4; 3]>::try_from(tail) else {
            self.ponytail = None;
            return;
        };
        if self
            .ponytail
            .as_ref()
            .is_some_and(|draw| draw.fighter != f.fighter)
        {
            self.ponytail = None;
        }
        let head = f.palette[source.head];
        let draw = self.ponytail.get_or_insert_with(|| Draw {
            fighter: f.fighter,
            last: None,
            parts: source
                .parts
                .iter()
                .map(|part| {
                    part.as_ref().map(|p| MorphedPart {
                        vertices: p.rest.clone(),
                        buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Chihaya portrait flow"),
                            contents: bytemuck::cast_slice(&p.rest),
                            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        }),
                    })
                })
                .collect(),
        });
        if draw.last == Some((head, frame)) {
            return;
        }
        draw.last = Some((head, frame));
        let deform = Deform::from_packet(head, frame);
        for (part, out) in source.parts.iter().zip(&mut draw.parts) {
            if let (Some(part), Some(out)) = (part, out) {
                deform.write(&part.rest, &part.modes, &mut out.vertices);
                // The tagged cards occupy a contiguous run in each pinned batch.
                // Never rewrite the surrounding crown/temple/tie vertices.
                let start = part.modes[0].index;
                let end = part.modes.last().unwrap().index;
                let offset = (start * std::mem::size_of::<SkinVertex>()) as u64;
                queue.write_buffer(
                    &out.buffer,
                    offset,
                    bytemuck::cast_slice(&out.vertices[start..=end]),
                );
            }
        }
    }

    pub(super) fn fighter_vertices<'a>(
        &'a self,
        part: usize,
        mesh: &'a GpuSubmesh,
        frame: &FighterInstance<'_>,
    ) -> &'a wgpu::Buffer {
        if let Some(draw) = &self.ponytail
            && let Some(morphed) = &draw.parts[part]
        {
            return &morphed.buffer;
        }
        self.skin_vertices(part, mesh, frame)
    }
}
