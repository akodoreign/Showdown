//! The low Blood Script projectile in the HDR scene. No simulation or wall clock.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

use super::{DEPTH_FORMAT, HDR_FORMAT};
use crate::camera::Camera;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BloodScriptHead {
    pub position: Vec3,
    pub direction: f32,
    pub size: f32,
    pub color: u32,
    pub pulse: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BloodScriptMote {
    pub position: Vec3,
    pub size: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BloodScriptFrame<'a> {
    pub heads: &'a [BloodScriptHead],
    pub motes: &'a [BloodScriptMote],
}

impl BloodScriptFrame<'_> {
    pub(super) fn is_empty(&self) -> bool {
        self.heads.is_empty() && self.motes.is_empty()
    }
}

const SHADER: &str = include_str!("blood_script.wgsl");

#[cfg(feature = "dragon-atlas")]
#[path = "dragon_atlas.rs"]
mod dragon_atlas;

#[repr(u32)]
#[derive(Clone, Copy)]
enum Shape {
    Soft,
    Core,
    Streak,
    Glyph,
    Brush,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Quad {
    center: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    color: [f32; 4],
    shape: u32,
    additive: u32,
}

struct Billboards {
    vp: Mat4,
    right: Vec3,
    up: Vec3,
}

impl Billboards {
    fn new(camera: &Camera, aspect: f32) -> Self {
        let view = camera.view().transpose();
        Self {
            vp: camera.view_proj(aspect),
            right: view.x_axis.truncate(),
            up: view.y_axis.truncate(),
        }
    }

    fn color(rgba: (u32, f32)) -> [f32; 4] {
        let channel = |shift: u32| {
            let s = ((rgba.0 >> shift) & 255) as f32 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        [channel(16), channel(8), channel(0), rgba.1]
    }

    fn push(
        &self,
        out: &mut Vec<Quad>,
        position: Vec3,
        size: Vec2,
        rgba: (u32, f32),
        style: (Shape, bool),
    ) {
        // The JS streak is an XY plane; its halo, core and motes face the camera.
        let (x, y) = match style.0 {
            Shape::Streak => (Vec3::X, Vec3::Y),
            _ => (self.right, self.up),
        };
        out.push(Quad {
            center: (self.vp * position.extend(1.0)).to_array(),
            right: (self.vp * (x * (size.x * 0.5)).extend(0.0)).to_array(),
            up: (self.vp * (y * (size.y * 0.5)).extend(0.0)).to_array(),
            color: Self::color(rgba),
            shape: style.0 as u32,
            additive: u32::from(style.1),
        });
    }

    fn brush(&self, out: &mut Vec<Quad>, b: crate::dragon::Brush) {
        let delta = b.b - b.a;
        let axis = delta.normalize_or_zero();
        if axis == Vec3::ZERO {
            return;
        }
        let normal = Vec3::new(-axis.y, axis.x, 0.);
        let half = b.width * 0.5;
        // Overlap adjacent edges a little so a curved stroke does not split at its joints.
        out.push(Quad {
            center: (self.vp * ((b.a + b.b) * 0.5).extend(1.)).to_array(),
            right: (self.vp * (delta * 0.5 + axis * (half * 0.24)).extend(0.)).to_array(),
            up: (self.vp * (normal * half).extend(0.)).to_array(),
            color: Self::color((b.rgb, b.alpha)),
            shape: Shape::Brush as u32,
            additive: 0,
        });
    }

    fn fill(&self, out: &mut Vec<Quad>, frame: BloodScriptFrame<'_>) {
        out.clear();
        for m in frame.motes {
            self.push(
                out,
                m.position,
                Vec2::splat(m.size),
                (0x9a0a10, m.alpha * 0.22),
                (Shape::Soft, true),
            );
        }
        for h in frame.heads {
            let tail = Vec3::NEG_X * h.direction;
            let len = 1.2 + h.size * 1.6; // v0.91.2 js/fx.js:289-299
            self.push(
                out,
                h.position + tail * (len * 0.42),
                Vec2::new(len, (h.size * 0.7).max(0.18)),
                (h.color, 0.24),
                (Shape::Streak, true),
            );
            // Native story spec: a line of red kanji. Keep 血 upright in both directions.
            for (distance, opacity) in [(0.28, 0.57), (0.60, 0.40), (0.92, 0.25)] {
                self.push(
                    out,
                    h.position + tail * (len * distance),
                    Vec2::splat(h.size * 0.91),
                    (h.color, opacity),
                    (Shape::Glyph, false),
                );
            }
            // Browser blood analogue: dark round body, coloured aura and small hot core.
            self.push(
                out,
                h.position,
                Vec2::splat(h.size * 0.8),
                (0x5a0008, 0.72),
                (Shape::Core, false),
            );
            self.push(
                out,
                h.position,
                Vec2::splat(h.size * 2.4),
                (0xc0101a, 0.52),
                (Shape::Soft, false),
            );
            self.push(
                out,
                h.position,
                Vec2::splat(h.size * 0.96),
                (0xc0101a, 0.29),
                (Shape::Soft, true),
            );
            self.push(
                out,
                h.position,
                Vec2::splat((h.size * 2.0).clamp(0.6, 1.2) * h.pulse),
                (h.color, 0.28),
                (Shape::Soft, false),
            );
        }
    }
}

pub(super) struct BloodScriptPass {
    #[cfg(feature = "dragon-atlas")]
    atlas: Option<dragon_atlas::Atlas>,
    pipeline: wgpu::RenderPipeline,
    buffer: Option<wgpu::Buffer>,
    quads: Vec<Quad>,
}

impl BloodScriptPass {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue, samples: u32) -> Self {
        #[cfg(not(feature = "dragon-atlas"))]
        let _ = queue;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blood script"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        Self {
            #[cfg(feature = "dragon-atlas")]
            atlas: dragon_atlas::Atlas::from_env(device, queue, samples),
            pipeline: Self::pipeline(device, samples, &shader, "fs_blood_script"),
            buffer: None,
            quads: Vec::new(),
        }
    }

    // Both materials have identical clip geometry, depth, MSAA and HDR blend state.
    fn pipeline(
        device: &wgpu::Device,
        samples: u32,
        shader: &wgpu::ShaderModule,
        fragment: &str,
    ) -> wgpu::RenderPipeline {
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Uint32, 5 => Uint32
        ];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fragment),
            layout: None,
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_blood_script"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Quad>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &Camera,
        aspect: f32,
        frame: BloodScriptFrame<'_>,
        dragons: [Option<crate::dragon::DragonBreath>; 2],
    ) {
        let geometry = Billboards::new(camera, aspect);
        geometry.fill(&mut self.quads, frame);
        #[cfg(feature = "dragon-atlas")]
        if let Some(atlas) = &mut self.atlas {
            atlas.bodies.clear();
        }
        for dragon in dragons.into_iter().flatten() {
            #[cfg(feature = "dragon-atlas")]
            if let Some(atlas) = &mut self.atlas {
                if let Some(body) = dragon_atlas::quad(geometry.vp, dragon) {
                    atlas.bodies.push((self.quads.len() as u32, dragon.art));
                    self.quads.push(body);
                    dragon.paint_impact(|b| geometry.brush(&mut self.quads, b));
                }
                continue;
            }
            dragon.paint(|b| geometry.brush(&mut self.quads, b));
        }
        if self.quads.is_empty() {
            return;
        }
        let bytes = bytemuck::cast_slice(&self.quads);
        if self
            .buffer
            .as_ref()
            .is_none_or(|b| b.size() < bytes.len() as u64)
        {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("blood script instances"),
                size: bytes.len().next_power_of_two() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        queue.write_buffer(self.buffer.as_ref().unwrap(), 0, bytes);
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(buffer) = self.buffer.as_ref().filter(|_| !self.quads.is_empty()) {
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            let end = self.quads.len() as u32;
            #[cfg(feature = "dragon-atlas")]
            if let Some(atlas) = &self.atlas {
                atlas.draw(pass, &self.pipeline, end);
                return;
            }
            pass.draw(0..6, 0..end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blood_script_shader_validates_without_an_adapter() {
        let shader = wgpu::naga::front::wgsl::parse_str(SHADER).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::default(),
        )
        .validate(&shader)
        .unwrap();
        assert_eq!(shader.entry_points.len(), 2);
    }

    #[test]
    fn blood_script_tail_swaps_sides_but_kanji_stays_upright() {
        let camera = Camera::default();
        let geometry = Billboards::new(&camera, 16.0 / 9.0);
        let mut head = BloodScriptHead {
            position: Vec3::new(0.0, 0.35, 0.3),
            direction: 1.0,
            size: 0.26,
            color: 0xfa3453,
            pulse: 1.0,
        };
        let mut rightward = Vec::new();
        geometry.fill(
            &mut rightward,
            BloodScriptFrame {
                heads: &[head],
                motes: &[],
            },
        );
        head.direction = -1.0;
        let mut leftward = Vec::new();
        geometry.fill(
            &mut leftward,
            BloodScriptFrame {
                heads: &[head],
                motes: &[],
            },
        );
        assert_eq!(rightward.len(), 8);
        assert_eq!(leftward.len(), 8);
        let center_x = rightward[4].center[0];
        for i in 0..4 {
            assert!(rightward[i].center[0] < center_x && leftward[i].center[0] > center_x);
            assert_eq!(rightward[i].right, leftward[i].right);
        }
        assert_eq!(rightward[1].shape, Shape::Glyph as u32);
        assert_eq!(rightward[3].shape, Shape::Glyph as u32);
        assert!(rightward[1].right[0] > 0.0);
        assert!(rightward[1].up[1] > 0.0);
        geometry.fill(&mut leftward, Default::default());
        assert!(leftward.is_empty());
    }
}
