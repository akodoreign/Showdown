//! World-space diagnostic rectangles composited after the scene's post pass.
use crate::arenas::srgb_to_linear;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};

/// An XY wire rectangle at a fixed world Z, with an untonemapped sRGB color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireRect {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub z: f32,
    pub srgb: [u8; 3],
    pub alpha: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct WireVertex {
    clip: [f32; 4],
    color: [f32; 4],
}

/// Four independent line segments per rectangle. Keep homogeneous clip
/// coordinates so the GPU clips against the same frustum as the scene.
pub(super) fn vertices(rects: &[WireRect], view_proj: Mat4, manual_srgb: bool) -> Vec<WireVertex> {
    let mut out = Vec::with_capacity(rects.len() * 8);
    for rect in rects {
        let [x0, y0] = rect.min;
        let [x1, y1] = rect.max;
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
            .map(|[x, y]| (view_proj * Vec4::new(x, y, rect.z, 1.0)).to_array());
        let [r, g, b] = rect.srgb.map(|v| {
            let v = f32::from(v) / 255.0;
            if manual_srgb { v } else { srgb_to_linear(v) }
        });
        let color = [r, g, b, rect.alpha];
        out.extend([0, 1, 1, 2, 2, 3, 3, 0].map(|i| WireVertex {
            clip: corners[i],
            color,
        }));
    }
    out
}

const SHADER: &str = r#"
struct WireOut {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_wire(@location(0) position: vec4<f32>, @location(1) color: vec4<f32>) -> WireOut {
    return WireOut(position, color);
}

@fragment
fn fs_wire(in: WireOut) -> @location(0) vec4<f32> {
    return in.color;
}
"#;

pub(super) fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("scene wire shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("scene wire overlay"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_wire"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<WireVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_wire"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_draw_list_contains_four_projected_edges_per_box() {
        let hurt = WireRect {
            min: [-1.0, 0.0],
            max: [1.0, 2.0],
            z: 0.25,
            srgb: [0x39, 0xd7, 0xff],
            alpha: 0.95,
        };
        let hit = WireRect {
            z: 0.75,
            srgb: [0xff, 0x33, 0x55],
            ..hurt
        };
        let vp = Mat4::from_scale(glam::Vec3::new(0.5, 0.25, 1.0));
        assert!(vertices(&[], vp, true).is_empty());
        let draw = vertices(&[hurt, hit], vp, true);
        assert_eq!(draw.len(), 16);
        for ((rect, verts), z) in [hurt, hit]
            .iter()
            .zip(draw.chunks_exact(8))
            .zip([0.25, 0.75])
        {
            let [a, b, c, d] = [
                [-0.5, 0.0, z, 1.0],
                [0.5, 0.0, z, 1.0],
                [0.5, 0.5, z, 1.0],
                [-0.5, 0.5, z, 1.0],
            ];
            assert_eq!(
                verts.iter().map(|v| v.clip).collect::<Vec<_>>(),
                [a, b, b, c, c, d, d, a]
            );
            let [r, g, b] = rect.srgb.map(|c| f32::from(c) / 255.0);
            assert!(verts.iter().all(|v| v.color == [r, g, b, 0.95]));
        }
    }

    #[test]
    fn wire_draw_list_uses_linear_rgb_for_an_srgb_target() {
        let rect = WireRect {
            min: [0.0; 2],
            max: [1.0; 2],
            z: 0.5,
            srgb: [0, 128, 255],
            alpha: 0.95,
        };
        let draw = vertices(&[rect], Mat4::IDENTITY, false);
        let [r, g, b, a] = draw[0].color;
        assert_eq!([r, b, a], [0.0, 1.0, 0.95]);
        assert!((g - 0.215_860_5).abs() < 1e-6);
    }

    #[test]
    fn wire_shader_validates_without_a_device() {
        use wgpu::naga::{ShaderStage, front::wgsl::parse_str, valid};
        let module = parse_str(SHADER).unwrap();
        valid::Validator::new(
            valid::ValidationFlags::all(),
            valid::Capabilities::default(),
        )
        .validate(&module)
        .unwrap();
        for (name, stage) in [
            ("vs_wire", ShaderStage::Vertex),
            ("fs_wire", ShaderStage::Fragment),
        ] {
            assert!(
                module
                    .entry_points
                    .iter()
                    .any(|ep| ep.name == name && ep.stage == stage)
            );
        }
    }
}
