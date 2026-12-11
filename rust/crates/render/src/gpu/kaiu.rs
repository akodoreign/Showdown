//! A single textured stage draw. Sort triangles into a few fixed curl poses
//! at load, so the hand needs neither the fight depth buffer nor shadow passes.
use super::{DrawSlot, GpuSubmesh, RenderError, Renderer, draw_uniform_bytes};
use crate::{
    assets::RigidAsset,
    kaiu::{HandFrame, MESH, mount, mounted},
};
use glam::Vec3;
use std::path::Path;

const BINS: u32 = 9;
fn finger_point(q: Vec3, w: f32, curl: f32) -> Vec3 {
    let angle = (-1.35 + 1.17 * curl) * w;
    let pivot = Vec3::new(0., 0.16, 0.22);
    pivot + glam::Quat::from_rotation_x(angle) * (q - pivot)
}
pub(super) struct Hand {
    mesh: GpuSubmesh,
    slot: DrawSlot,
    center: f32,
}
impl Hand {
    pub(super) fn load(r: &Renderer, root: &Path, center: f32) -> Result<Self, RenderError> {
        let asset = RigidAsset::load(&root.join(MESH)).map_err(super::rerr)?;
        let mut parts = asset.surfaces();
        let s = parts
            .next()
            .ok_or_else(|| RenderError("empty Kaiu hand".into()))?;
        if parts.next().is_some() {
            return Err(RenderError("expected one Kaiu hand surface".into()));
        }
        let m = mount();
        let mut vertices = s.vertices.to_vec();
        for v in &mut vertices {
            let p = Vec3::from_array(v.position);
            v.position = mounted(m, p).to_array();
            v.normal = m.transform_vector3(Vec3::from_array(v.normal)).to_array();
            let w = ((0.03 - p.y) / 0.39).clamp(0.0, 1.0);
            v.weights[0] = w * w * (3.0 - 2.0 * w);
            let reach = ((0.20 - p.y) / 0.25).clamp(0., 1.);
            v.weights[1] = reach * reach * (3.0 - 2.0 * reach);
        }
        let mut indices = Vec::with_capacity(s.indices.len() * BINS as usize);
        for bin in 0..BINS {
            let curl = bin as f32 / (BINS - 1) as f32;
            let z: Vec<_> = vertices
                .iter()
                .map(|v| finger_point(Vec3::from_array(v.position), v.weights[0], curl).z)
                .collect();
            let mut tris: Vec<_> = s.indices.chunks_exact(3).collect();
            tris.sort_by_cached_key(|tri| {
                ((z[tri[0] as usize] + z[tri[1] as usize] + z[tri[2] as usize]) * 100000.) as i32
            });
            for tri in tris {
                indices.extend_from_slice(tri);
            }
        }
        let mesh = GpuSubmesh {
            vertices: r.buffer(
                "Kaiu hand",
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: r.buffer(
                "Kaiu hand curl order",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            ),
            index_count: s.indices.len() as u32,
            material: r.upload_texture("Kaiu climb albedo", s.base_color),
            companion: None,
        };
        Ok(Self {
            mesh,
            slot: r.draw_slot(),
            center,
        })
    }
    pub(super) fn draw(
        &self,
        queue: &wgpu::Queue,
        pipeline: &wgpu::RenderPipeline,
        pass: &mut wgpu::RenderPass<'_>,
        frame: HandFrame,
        crop: [f32; 4],
    ) -> Result<(), RenderError> {
        let [rise, curl, _] = frame.pose();
        let bytes = draw_uniform_bytes(
            frame.projection(crop, self.center),
            Vec3::new(rise, curl, 0.),
            0.,
            &[glam::Mat4::IDENTITY],
            1,
        )?;
        queue.write_buffer(&self.slot.buffer, 0, &bytes);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.mesh.material, &[]);
        pass.set_bind_group(2, &self.slot.bind, &[]);
        pass.set_vertex_buffer(0, self.mesh.vertices.slice(..));
        pass.set_index_buffer(self.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        let count = self.mesh.index_count;
        let start = (curl * (BINS - 1) as f32).round() as u32 * count;
        pass.draw_indexed(start..start + count, 0, 0..1);
        Ok(())
    }
}
