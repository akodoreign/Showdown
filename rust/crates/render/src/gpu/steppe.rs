use super::{
    DEPTH_FORMAT, DrawSlot, GpuSubmesh, HDR_FORMAT, RenderError, Renderer, draw_uniform_bytes,
};
use crate::steppe::{CARDS, SteppeAssets, SteppeFrame};
use glam::{Mat4, Vec3, Vec4};

pub(super) fn shader_source() -> String {
    format!(
        "{}\n{}\n{}",
        crate::backdrop::SCENE_SHADER,
        include_str!("../shaders/steppe.wgsl"),
        include_str!("../shaders/kaiu_hand.wgsl")
    )
}

pub(super) struct Pipelines {
    tint: wgpu::RenderPipeline,
    card: wgpu::RenderPipeline,
    horse: wgpu::RenderPipeline,
    pub(super) hand: wgpu::RenderPipeline,
}

impl Pipelines {
    pub(super) fn new(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        skin_layout: wgpu::VertexBufferLayout<'_>,
        ms: wgpu::MultisampleState,
    ) -> Self {
        use wgpu::{BlendComponent, BlendFactor, BlendOperation, BlendState, CompareFunction};
        let make =
            |label, vs, fs, buffers: &[Option<wgpu::VertexBufferLayout>], blend, depth_write| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(layout),
                    vertex: wgpu::VertexState {
                        module: shader,
                        entry_point: Some(vs),
                        compilation_options: Default::default(),
                        buffers,
                    },
                    primitive: Default::default(),
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(depth_write),
                        depth_compare: Some(if depth_write {
                            CompareFunction::GreaterEqual
                        } else {
                            CompareFunction::Always
                        }),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: ms,
                    fragment: Some(wgpu::FragmentState {
                        module: shader,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: HDR_FORMAT,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
        let multiply = BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::Src,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        };
        Self {
            tint: make(
                "Steppe daylight",
                "vs_sky",
                "fs_steppe_tint",
                &[],
                Some(multiply),
                false,
            ),
            card: make(
                "Steppe card",
                "vs_steppe_card",
                "fs_steppe_card",
                &[],
                Some(BlendState::ALPHA_BLENDING),
                false,
            ),
            hand: make(
                "Kaiu parapet",
                "vs_kaiu_hand",
                "fs_kaiu_hand",
                &[Some(skin_layout.clone())],
                None,
                false,
            ),
            horse: make(
                "Persimmon",
                "vs_fighter",
                "fs_steppe_horse",
                &[Some(skin_layout)],
                None,
                true,
            ),
        }
    }
}

pub(super) struct GpuSteppe {
    horse: GpuSubmesh,
    horse_draw: DrawSlot,
    model: Mat4,
    fruit_indices: u32,
    center: f32,
    cards: [(wgpu::BindGroup, DrawSlot); 3],
    tint_draw: DrawSlot,
}

impl GpuSteppe {
    pub(super) fn new(renderer: &Renderer, assets: &SteppeAssets, center: f32) -> Self {
        let mesh = &assets.horse;
        let label = "Persimmon";
        let horse = GpuSubmesh {
            vertices: renderer.buffer(
                label,
                bytemuck::cast_slice(&mesh.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: renderer.buffer(
                label,
                bytemuck::cast_slice(&mesh.indices),
                wgpu::BufferUsages::INDEX,
            ),
            index_count: mesh.indices.len() as u32,
            material: renderer.upload_texture(label, &mesh.base_color),
            companion: None,
        };
        Self {
            horse,
            horse_draw: renderer.draw_slot(),
            model: mesh.model,
            fruit_indices: mesh.fruit_indices,
            center,
            cards: assets.cards.each_ref().map(|img| {
                (
                    renderer.upload_texture("Steppe card atlas", img),
                    renderer.draw_slot(),
                )
            }),
            tint_draw: renderer.draw_slot(),
        }
    }

    pub(super) fn draw(
        &self,
        queue: &wgpu::Queue,
        pipe: &Pipelines,
        pass: &mut wgpu::RenderPass<'_>,
        frame: &SteppeFrame,
        crop: [f32; 4],
    ) -> Result<(), RenderError> {
        let upload = |slot: &DrawSlot, model, tint, palette: &[Mat4]| {
            let bytes = draw_uniform_bytes(model, tint, 0.0, palette, palette.len())?;
            queue.write_buffer(&slot.buffer, 0, &bytes);
            Ok::<_, RenderError>(())
        };
        if frame.backdrop_rgb != Vec3::ONE {
            upload(
                &self.tint_draw,
                Mat4::IDENTITY,
                frame.backdrop_rgb,
                &[Mat4::IDENTITY],
            )?;
            pass.set_pipeline(&pipe.tint);
            pass.set_bind_group(1, &self.cards[0].0, &[]);
            pass.set_bind_group(2, &self.tint_draw.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(&pipe.card);
        for (i, ((material, slot), card)) in self.cards.iter().zip(&CARDS).enumerate() {
            let tile = Mat4::from_cols(
                Vec4::from_array(card.tile_uv(frame.card_frames[i])),
                Vec4::Y,
                Vec4::Z,
                Vec4::W,
            );
            upload(
                slot,
                card.clip_transform(crop, self.center),
                frame.backdrop_rgb,
                &[tile],
            )?;
            pass.set_bind_group(1, material, &[]);
            pass.set_bind_group(2, &slot.bind, &[]);
            pass.draw(0..6, 0..1);
        }
        upload(
            &self.horse_draw,
            self.model,
            Vec3::ONE,
            &frame.horse.palette(),
        )?;
        let g = &self.horse;
        pass.set_pipeline(&pipe.horse);
        pass.set_bind_group(1, &g.material, &[]);
        pass.set_bind_group(2, &self.horse_draw.bind, &[]);
        pass.set_vertex_buffer(0, g.vertices.slice(..));
        pass.set_index_buffer(g.indices.slice(..), wgpu::IndexFormat::Uint32);
        let end = if frame.horse.departure >= 1.0 {
            self.fruit_indices
        } else {
            g.index_count
        };
        pass.draw_indexed(0..end, 0, 0..1);
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn steppe_pipelines_validate_the_combined_wgsl_without_an_adapter() {
    use wgpu::naga::{ShaderStage, front::wgsl::parse_str, valid};
    let src = shader_source();
    let module = parse_str(&src).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
    for (name, stage) in [
        ("vs_sky", ShaderStage::Vertex),
        ("fs_steppe_tint", ShaderStage::Fragment),
        ("vs_steppe_card", ShaderStage::Vertex),
        ("fs_steppe_card", ShaderStage::Fragment),
        ("vs_fighter", ShaderStage::Vertex),
        ("fs_steppe_horse", ShaderStage::Fragment),
    ] {
        assert!(
            module
                .entry_points
                .iter()
                .any(|ep| ep.name == name && ep.stage == stage),
            "{name}"
        );
    }
    valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::default(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
}
