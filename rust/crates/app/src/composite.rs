//! App-side presentation composite.
//!
//! `rokugan-render` presents inside [`Renderer::render`] and keeps its
//! device/queue/surface private, so there is no seam to draw the egui overlay
//! through it. The U8 workaround (sanctioned by the task brief): render 3D
//! into a **headless** renderer, read the pixels back, upload them onto this
//! composite's own surface texture, blit fullscreen, and let
//! [`rokugan_ui::Painter`] draw the UI on top in the same command encoder
//! before presenting.
//!
//! Honest cost: one GPU→CPU→GPU round trip per frame (~3.5 MB at 720p). The
//! seam we would rather render expose: a `pub fn device()/queue()` pair or a
//! post-pass hook — then the readback and this blit disappear entirely.

use std::sync::Arc;

use rokugan_render::TextureImage;
use rokugan_ui::{Painter, egui};
use winit::window::Window;

const BLIT_WGSL: &str = r#"
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_smp: sampler;

struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    let ps = array<vec2f, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
    let p = ps[vi];
    var o: VOut;
    o.pos = vec4f(p, 0.0, 1.0);
    // Readback row 0 is the top of the image; NDC +y is up.
    o.uv = vec2f(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return o;
}

@fragment
fn fs(i: VOut) -> @location(0) vec4f {
    return textureSample(src_tex, src_smp, i.uv);
}
"#;

/// Window surface + blit pipeline + egui painter, all on one device.
pub struct Composite {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    vsync: bool,
    mailbox_ok: bool,
    sampler: wgpu::Sampler,
    bind_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    src: Option<(wgpu::Texture, wgpu::TextureView, wgpu::BindGroup)>,
    painter: Option<Painter>,
}

impl Composite {
    /// Create the surface/device on `window`. Mirrors the render crate's own
    /// windowed setup (sRGB-preferred format, frame latency 2).
    pub fn new(window: &Arc<Window>, vsync: bool) -> Result<Self, String> {
        let size = window.inner_size();
        let (w, h) = (size.width.max(1), size.height.max(1));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone()).map_err(|e| format!("create_surface: {e}"))?;
        let adapter = pollster::block_on(
            instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            }),
        )
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        let (device, queue) = pollster::block_on(
            adapter.request_device(&wgpu::DeviceDescriptor { label: Some("rokugan-app"), ..Default::default() }),
        )
        .map_err(|e| format!("request_device: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        // sRGB-preferred so the sRGB-encoded readback bytes round-trip exactly
        // (sample-decode on the way in, present-encode on the way out).
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.remove_srgb_suffix() != *f)
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| "surface reports no formats".to_string())?;
        let mailbox_ok = caps.present_modes.contains(&wgpu::PresentMode::Mailbox);
        let present_mode = if vsync {
            wgpu::PresentMode::Fifo
        } else if mailbox_ok {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Immediate
        };
        let mut config = surface
            .get_default_config(&adapter, w, h)
            .ok_or_else(|| "surface not supported by adapter".to_string())?;
        config.format = format;
        config.present_mode = present_mode;
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("composite-blit"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite-src"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("composite-blit"),
            source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("composite-blit"),
            bind_group_layouts: &[Some(&bind_layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("composite-blit"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Ok(Self {
            surface,
            config,
            device,
            queue,
            format,
            vsync,
            mailbox_ok,
            sampler,
            bind_layout,
            pipeline,
            src: None,
            painter: None,
        })
    }

    /// Keep the swapchain in step with the window.
    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == (self.config.width, self.config.height) {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }

    /// Flip vsync at runtime (Options screen → video settings).
    pub fn set_vsync(&mut self, vsync: bool) {
        if self.vsync == vsync {
            return;
        }
        self.vsync = vsync;
        self.config.present_mode = if vsync {
            wgpu::PresentMode::Fifo
        } else if self.mailbox_ok {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Immediate
        };
        self.surface.configure(&self.device, &self.config);
    }

    /// Present one frame: optional 3D readback blit, then the egui overlay in
    /// the same encoder. `ui` is `(tessellated primitives, pixels_per_point)`;
    /// `delta` is the frame's [`egui::TexturesDelta`] (applied by the painter).
    pub fn frame(
        &mut self,
        img: Option<&TextureImage>,
        ui: Option<(&[egui::epaint::ClippedPrimitive], f32)>,
        delta: &mut egui::epaint::textures::TexturesDelta,
    ) -> Result<(), String> {
        let surface_texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) => t,
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                // Draw this one; reconfigure before the next (render gpu.rs idiom).
                self.surface.configure(&self.device, &self.config);
                t
            },
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return Ok(()),
            wgpu::CurrentSurfaceTexture::Validation => return Err("surface validation error".to_string()),
        };
        if let Some(img) = img {
            self.blit(img)?;
        }
        let view = surface_texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("composite") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.05, g: 0.04, b: 0.06, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if img.is_some() {
                if let Some((_, _, bind)) = &self.src {
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, bind, &[]);
                    pass.draw(0..3, 0..1);
                }
            }
        }
        if let Some((prims, ppp)) = ui {
            let painter = self.painter.get_or_insert_with(|| Painter::new(&self.device, self.format));
            painter.paint(
                &self.device,
                &self.queue,
                &mut enc,
                &view,
                [self.config.width, self.config.height],
                ppp,
                prims,
                delta,
            );
            // The Painter drains `set` but never consumes `free`; clear those
            // bookkeeping entries here so a retained delta can't trip epaint's
            // unapplied-delta Drop assertion.
            delta.free.clear();
        }
        self.queue.submit(std::iter::once(enc.finish()));
        self.queue.present(surface_texture);
        Ok(())
    }

    /// Upload readback bytes into the source texture (recreated on size change;
    /// its sRGB-ness matches the surface target so bytes pass through 1:1).
    fn blit(&mut self, img: &TextureImage) -> Result<(), String> {
        let (w, h) = (img.width.max(1), img.height.max(1));
        if img.rgba.len() != (w as usize) * (h as usize) * 4 {
            return Err(format!("readback size mismatch: {} bytes for {}x{}", img.rgba.len(), w, h));
        }
        let stale = self.src.as_ref().map(|(t, _, _)| (t.width(), t.height())) != Some((w, h));
        if stale {
            let srgb = self.format.remove_srgb_suffix() != self.format;
            let format = if srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            };
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("composite-src"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("composite-src"),
                layout: &self.bind_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            self.src = Some((texture, view, bind));
        }
        let Some((tex, _, _)) = self.src.as_ref() else { return Err("src texture missing".to_string()) };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &img.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        Ok(())
    }
}
