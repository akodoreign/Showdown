//! Extra bindings only for authored stock companion draws. The base atlas can
//! still be shared across primitives; these scalars and maps belong to a material.
use super::*;
use crate::assets::CompanionMaterial;

pub(super) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let data_texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("companion material inputs"),
        entries: &[
            entry(
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            entry(1, data_texture),
            entry(2, data_texture),
        ],
    })
}

impl Renderer {
    pub(super) fn upload_companion(&self, label: &str, m: &CompanionMaterial) -> wgpu::BindGroup {
        let data_view = |image: &TextureImage| self.image_view(label, image, false);
        // Absent MR contributes unit G/B; absent normal has zero XY scale.
        let unit = self
            .unit_data
            .get_or_init(|| data_view(&TextureImage::solid([255; 4])));
        let normal = m.normal.as_ref().map(data_view);
        let mr = m.metallic_roughness.as_ref().map(data_view);
        let buffer = self.buffer(
            label,
            bytemuck::bytes_of(&m.params),
            wgpu::BufferUsages::UNIFORM,
        );
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.companion_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(normal.as_ref().unwrap_or(unit)),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(mr.as_ref().unwrap_or(unit)),
                },
            ],
        })
    }
}
