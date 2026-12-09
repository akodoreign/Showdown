//! Wgpu 31 adapter for the mesh-only output produced by `Ui`.
use egui::{
    TextureId, TexturesDelta,
    epaint::{ClippedPrimitive, ImageData, Primitive},
};
use std::{collections::HashMap, ops::Range};
use wgpu as g;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [u8; 4],
}
struct Texture {
    image: g::Texture,
    bind: g::BindGroup,
    options: egui::TextureOptions,
}
struct Draw {
    texture: TextureId,
    indices: Range<u32>,
    scissor: [u32; 4],
}
struct Buffer {
    gpu: g::Buffer,
    capacity: u64,
    usage: g::BufferUsages,
}
impl Buffer {
    fn new(device: &g::Device, usage: g::BufferUsages, capacity: u64) -> Self {
        let gpu = device.create_buffer(&g::BufferDescriptor {
            label: Some("Showdown UI mesh"),
            size: capacity,
            usage: usage | g::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            gpu,
            capacity,
            usage,
        }
    }
    fn write(&mut self, device: &g::Device, queue: &g::Queue, bytes: &[u8]) {
        if bytes.len() as u64 > self.capacity {
            *self = Self::new(device, self.usage, (bytes.len() as u64).next_power_of_two());
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.gpu, 0, bytes);
        }
    }
}
/// Single-sample post-tonemap overlay. Paint once per encoder submission.
/// Callbacks and custom user textures are not part of this mesh-only contract.
pub struct Painter {
    pipeline: g::RenderPipeline,
    layout: g::BindGroupLayout,
    textures: HashMap<TextureId, Texture>,
    vertex: Buffer,
    index: Buffer,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    draws: Vec<Draw>,
}
impl Painter {
    /// Use the format of the host's final color view, not the HDR/MSAA scene target.
    pub fn new(device: &g::Device, format: g::TextureFormat) -> Self {
        let shader = device.create_shader_module(g::ShaderModuleDescriptor {
            label: Some("Showdown UI"),
            source: g::ShaderSource::Wgsl(include_str!("overlay.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&g::RenderPipelineDescriptor {
            label: Some("Showdown UI"),
            layout: None,
            vertex: g::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(g::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: g::VertexStepMode::Vertex,
                    attributes: &g::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Unorm8x4],
                })],
            },
            primitive: g::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(g::FragmentState {
                module: &shader,
                entry_point: Some(
                    if matches!(
                        format,
                        g::TextureFormat::Rgba8UnormSrgb | g::TextureFormat::Bgra8UnormSrgb
                    ) {
                        "fs_linear"
                    } else {
                        "fs_gamma"
                    },
                ),
                compilation_options: Default::default(),
                targets: &[Some(g::ColorTargetState {
                    format,
                    blend: Some(g::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: g::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let layout = pipeline.get_bind_group_layout(0);
        Self {
            pipeline,
            layout,
            textures: HashMap::new(),
            vertex: Buffer::new(device, g::BufferUsages::VERTEX, 4096),
            index: Buffer::new(device, g::BufferUsages::INDEX, 4096),
            vertices: Vec::new(),
            indices: Vec::new(),
            draws: Vec::new(),
        }
    }
    fn bind(
        device: &g::Device,
        layout: &g::BindGroupLayout,
        image: &g::Texture,
        opts: egui::TextureOptions,
    ) -> g::BindGroup {
        let filter = |f| match f {
            egui::TextureFilter::Nearest => g::FilterMode::Nearest,
            egui::TextureFilter::Linear => g::FilterMode::Linear,
        };
        let address = match opts.wrap_mode {
            egui::TextureWrapMode::ClampToEdge => g::AddressMode::ClampToEdge,
            egui::TextureWrapMode::Repeat => g::AddressMode::Repeat,
            egui::TextureWrapMode::MirroredRepeat => g::AddressMode::MirrorRepeat,
        };
        let sampler = device.create_sampler(&g::SamplerDescriptor {
            mag_filter: filter(opts.magnification),
            min_filter: filter(opts.minification),
            address_mode_u: address,
            address_mode_v: address,
            ..Default::default()
        });
        let view = image.create_view(&Default::default());
        device.create_bind_group(&g::BindGroupDescriptor {
            label: Some("Showdown UI texture"),
            layout,
            entries: &[
                g::BindGroupEntry {
                    binding: 0,
                    resource: g::BindingResource::TextureView(&view),
                },
                g::BindGroupEntry {
                    binding: 1,
                    resource: g::BindingResource::Sampler(&sampler),
                },
            ],
        })
    }
    /// Apply incremental atlas uploads, paint onto the loaded color target,
    /// then release retired egui textures. Size is physical pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        device: &g::Device,
        queue: &g::Queue,
        encoder: &mut g::CommandEncoder,
        target: &g::TextureView,
        size: [u32; 2],
        ppp: f32,
        primitives: &[ClippedPrimitive],
        delta: &mut TexturesDelta,
    ) {
        self.update_textures(device, queue, delta);
        self.vertices.clear();
        self.indices.clear();
        self.draws.clear();
        if size[0] > 0 && size[1] > 0 && ppp.is_finite() && ppp > 0. {
            let [w, h] = size.map(|n| n as f32);
            for item in primitives {
                let Primitive::Mesh(mesh) = &item.primitive else {
                    continue;
                };
                if mesh.indices.is_empty() || !self.textures.contains_key(&mesh.texture_id) {
                    continue;
                }
                let r = item.clip_rect;
                let [x, y, x2, y2] = [
                    (r.min.x * ppp).round().clamp(0., w),
                    (r.min.y * ppp).round().clamp(0., h),
                    (r.max.x * ppp).round().clamp(0., w),
                    (r.max.y * ppp).round().clamp(0., h),
                ]
                .map(|x| x as u32);
                if x >= x2 || y >= y2 {
                    continue;
                }
                let base = self.vertices.len() as u32;
                let start = self.indices.len() as u32;
                self.vertices.extend(mesh.vertices.iter().map(|v| Vertex {
                    pos: [v.pos.x * ppp * 2. / w - 1., 1. - v.pos.y * ppp * 2. / h],
                    uv: [v.uv.x, v.uv.y],
                    color: v.color.to_array(),
                }));
                self.indices.extend(mesh.indices.iter().map(|i| i + base));
                self.draws.push(Draw {
                    texture: mesh.texture_id,
                    indices: start..self.indices.len() as u32,
                    scissor: [x, y, x2 - x, y2 - y],
                });
            }
        }
        if !self.draws.is_empty() {
            self.vertex
                .write(device, queue, bytemuck::cast_slice(&self.vertices));
            self.index
                .write(device, queue, bytemuck::cast_slice(&self.indices));
            let mut pass = encoder.begin_render_pass(&g::RenderPassDescriptor {
                label: Some("Showdown UI"),
                color_attachments: &[Some(g::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: g::Operations {
                        load: g::LoadOp::Load,
                        store: g::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.vertex.gpu.slice(..));
            pass.set_index_buffer(self.index.gpu.slice(..), g::IndexFormat::Uint32);
            for call in &self.draws {
                let [x, y, w, h] = call.scissor;
                pass.set_scissor_rect(x, y, w, h);
                pass.set_bind_group(0, &self.textures[&call.texture].bind, &[]);
                pass.draw_indexed(call.indices.clone(), 0, 0..1);
            }
        }
        for id in delta.free.drain() {
            self.textures.remove(&id);
        }
    }
    fn update_textures(&mut self, device: &g::Device, queue: &g::Queue, delta: &mut TexturesDelta) {
        for (id, upload) in delta
            .set
            .drain()
            .flat_map(|(id, uploads)| uploads.into_iter().map(move |upload| (id, upload)))
        {
            let ImageData::Color(pixels) = upload.image;
            let [w, h] = pixels.resolution().map(|n| n as u32);
            let size = g::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            };
            if upload.pos.is_none() {
                let image = device.create_texture(&g::TextureDescriptor {
                    label: Some("Showdown UI atlas"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: g::TextureDimension::D2,
                    format: g::TextureFormat::Rgba8Unorm,
                    usage: g::TextureUsages::COPY_DST | g::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let bind = Self::bind(device, &self.layout, &image, upload.options);
                self.textures.insert(
                    id,
                    Texture {
                        image,
                        bind,
                        options: upload.options,
                    },
                );
            }
            let Some(tex) = self.textures.get_mut(&id) else {
                continue;
            };
            if tex.options != upload.options {
                tex.bind = Self::bind(device, &self.layout, &tex.image, upload.options);
                tex.options = upload.options;
            }
            let [x, y] = upload.pos.unwrap_or([0, 0]);
            queue.write_texture(
                g::TexelCopyTextureInfo {
                    texture: &tex.image,
                    mip_level: 0,
                    origin: g::Origin3d {
                        x: x as u32,
                        y: y as u32,
                        z: 0,
                    },
                    aspect: g::TextureAspect::All,
                },
                bytemuck::cast_slice(pixels.pixels()),
                g::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * w),
                    rows_per_image: Some(h),
                },
                size,
            );
        }
    }
}
