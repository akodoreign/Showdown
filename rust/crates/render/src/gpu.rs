//! The wgpu renderer: shadow pass, 4x MSAA HDR main pass (sky, arena,
//! skinned fighters), ACES post pass into the swapchain or an offscreen
//! sRGB texture (headless PNG path).

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::arenas::Environment;
use crate::assets::{ArenaAsset, FighterAsset, RigidAsset, SkinSurface, SkinVertex, StaticVertex, TextureImage};
use crate::backdrop::{FarEffectFrame, FarSlot, LayerView, LayeredBackdrop, LayeredUniform, PaintedBackdrop};
use crate::camera::Camera;
use crate::skin::{MAX_JOINTS, PALETTE_SLOT_BYTES, pack_palette};

#[path = "fx/blood_script.rs"]
pub mod blood_script;
use blood_script::{BloodScriptFrame, BloodScriptPass};

use crate::steppe::SteppeFrame;

mod steppe;
mod kaiu;
mod companion;
mod wardrobe;
mod ponytail;
mod wire_overlay;
pub use wire_overlay::WireRect;

/// Renderer error (adapter/device/surface creation, palette validation, readback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderError(pub String);

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RenderError {}

fn rerr(e: impl std::fmt::Display) -> RenderError {
    RenderError(e.to_string())
}

/// Handle to a fighter mesh uploaded with [`Renderer::add_fighter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FighterId(pub usize);

/// Handle to an arena uploaded with [`Renderer::add_arena`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArenaId(pub usize);

/// One fighter to draw this frame.
#[derive(Debug, Clone, Copy)]
pub struct FighterInstance<'a> {
    pub fighter: FighterId,
    /// World-from-model transform (see [`FighterAsset::placement`]).
    pub transform: Mat4,
    /// Skinning matrices (`world * inverse_bind`, model space), one per joint.
    /// Tagged Chihaya draw packets can append three CPU-only holder transforms.
    pub palette: &'a [Mat4],
    /// Linear multiplier on the albedo (1 = authored colours).
    pub tint: Vec3,
    /// Hit flash 0..1 (blend toward warm white).
    pub flash: f32,
    /// Model-space shoulder-fall spring offset; zero for non-wardrobe draws.
    pub wardrobe_offset: Vec3,
}

/// Everything one frame needs.
#[derive(Debug, Clone, Copy)]
pub struct FrameScene<'a> {
    pub camera: Camera,
    pub fighters: &'a [FighterInstance<'a>],
    pub arena: Option<ArenaId>,
    pub environment: Environment,
    /// Seconds, for time-varying effects other than the fight-clock far layer.
    pub time: f32,
    pub far_effects: FarEffectFrame,
    pub blood_script: BloodScriptFrame<'a>,
    pub dragons: [Option<crate::dragon::DragonBreath>; 2],
}

pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const HEADLESS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const SHADOW_SIZE: u32 = 2048;
pub const MSAA_SAMPLES: u32 = 4;

/// Bytes of the per-draw uniform: model, params, joint palette.
pub const DRAW_UNIFORM_BYTES: u64 = 64 + 16 + PALETTE_SLOT_BYTES;

/// The frame uniform shared by every main-pass shader (matches `Frame` in
/// scene.wgsl).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct FrameUniform {
    pub view_proj: [f32; 16],
    pub inv_view_proj: [f32; 16],
    pub light_view_proj: [f32; 16],
    pub camera_pos: [f32; 4],
    pub sky_zenith: [f32; 4],
    pub sky_horizon: [f32; 4],
    pub ground: [f32; 4],
    pub fog: [f32; 4],
    pub key_dir: [f32; 4],
    pub key_color: [f32; 4],
    pub fill_dir: [f32; 4],
    pub fill_color: [f32; 4],
    pub rim_dir: [f32; 4],
    pub rim_color: [f32; 4],
    pub ambient_sky: [f32; 4],
    pub ambient_ground: [f32; 4],
    pub shadow: [f32; 4],
    pub lane: [f32; 4],
    /// Up to [`MAX_CONTACTS`] fighter feet positions (xyz) with a contact
    /// shadow radius (w; 0 = unused).
    pub contacts: [[f32; 4]; MAX_CONTACTS],
    /// Story mist origin in world space; w = 0 when no effect is requested.
    pub blood_mist: [f32; 4],
    /// x = painted stage dim; yzw reserved for uniform alignment.
    pub stage_paint: [f32; 4],
}

/// Fighters that get a contact shadow blob.
pub const MAX_CONTACTS: usize = 4;
/// Contact shadow radius (metres).
pub const CONTACT_RADIUS: f32 = 0.82;

/// js/arena.js clearLane: geometry nearer than this z and above `LANE_Y`
/// is cut away so props never hide the fighters.
pub const LANE_Z: f32 = -1.65 - 0.9;
pub const LANE_Y: f32 = 0.12;

fn v4(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

impl FrameUniform {
    pub fn new(camera: &Camera, aspect: f32, env: &Environment, light_view_proj: Mat4, time: f32, lane_cut: bool) -> FrameUniform {
        let vp = camera.view_proj(aspect);
        FrameUniform {
            view_proj: vp.to_cols_array(),
            inv_view_proj: vp.inverse().to_cols_array(),
            light_view_proj: light_view_proj.to_cols_array(),
            camera_pos: v4(camera.eye, time),
            sky_zenith: v4(env.sky_zenith, 0.0),
            sky_horizon: v4(env.sky_horizon, 0.0),
            ground: v4(env.ground, 0.0),
            fog: v4(env.fog, env.fog_start),
            key_dir: v4(env.key_dir.normalize(), env.fog_density),
            key_color: v4(env.key_color, env.fighter_light),
            fill_dir: v4(env.fill_dir.normalize(), 0.0),
            fill_color: v4(env.fill_color, env.arena_lit),
            rim_dir: v4(env.rim_dir.normalize(), 0.0),
            rim_color: v4(env.rim_color, env.exposure),
            ambient_sky: v4(env.ambient_sky, 0.0),
            ambient_ground: v4(env.ambient_ground, 0.0),
            shadow: [1.0 / SHADOW_SIZE as f32, 0.85, 1.0, 0.0],
            lane: [LANE_Z, LANE_Y, if lane_cut { 1.0 } else { 0.0 }, 0.0],
            contacts: [[0.0; 4]; MAX_CONTACTS],
            blood_mist: [0.0; 4],
            stage_paint: [env.paint_dim, 0.0, 0.0, 0.0],
        }
    }
}

/// Orthographic key-light camera fitted around the fighters' feet (world
/// positions) so their shadows land on the floor at full map resolution.
/// The centre snaps to shadow texels to keep edges from crawling.
pub fn fit_shadow(key_dir: Vec3, feet: &[Vec3]) -> Mat4 {
    let key = key_dir.try_normalize().unwrap_or(Vec3::Y);
    let center = if feet.is_empty() { Vec3::ZERO } else { feet.iter().copied().sum::<Vec3>() / feet.len() as f32 } + Vec3::Y;
    let radius = feet.iter().map(|p| (*p + Vec3::Y - center).length()).fold(0.0f32, f32::max) + 2.2;
    let up = if key.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let mut view = glam::camera::rh::view::look_at_mat4(center + key * 40.0, center, up);
    // Texel snap in light space.
    let texel = 2.0 * radius / SHADOW_SIZE as f32;
    let c = view.transform_point3(center);
    let snapped = Vec3::new((c.x / texel).round() * texel, (c.y / texel).round() * texel, c.z);
    view = Mat4::from_translation(snapped - c) * view;
    let proj = glam::camera::rh::proj::directx::orthographic(-radius, radius, -radius, radius, 1.0, 90.0);
    proj * view
}

/// Bytes per padded row for a texture-to-buffer copy (256-aligned).
pub fn padded_row_bytes(width: u32) -> u32 {
    (width * 4).div_ceil(256) * 256
}

/// Per-draw uniform payload (model, params, used palette prefix).
pub fn draw_uniform_bytes(model: Mat4, tint: Vec3, flash: f32, palette: &[Mat4], mesh_joints: usize) -> Result<Vec<u8>, RenderError> {
    let joints = pack_palette(palette, mesh_joints).map_err(rerr)?;
    let mut f = Vec::with_capacity(20 + joints.len());
    f.extend_from_slice(&model.to_cols_array());
    f.extend_from_slice(&[tint.x, tint.y, tint.z, flash]);
    f.extend_from_slice(&joints);
    Ok(bytemuck::cast_slice(&f).to_vec())
}

struct GpuFighter {
    submeshes: Vec<GpuSubmesh>,
    falls: Vec<Option<wardrobe::Source>>,
    ponytail: Option<ponytail::Source>,
    joints: usize,
    feet_y: Option<f32>,
}

struct GpuSubmesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    material: wgpu::BindGroup,
    companion: Option<wgpu::BindGroup>,
}

struct GpuArena {
    submeshes: Vec<GpuSubmesh>,
    draw: wgpu::BindGroup,
    trim_kakita_riser: bool,
    painted: Option<GpuBackdrop>,
    steppe: Option<steppe::GpuSteppe>,
    hand: Option<kaiu::Hand>,
}

struct GpuBackdrop {
    bind: wgpu::BindGroup,
    // Only the layered path needs a live screen crop/scroll uniform.
    layered_view: Option<(LayerView, FarSlot, wgpu::Buffer)>,
}

struct DrawSlot {
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    fall: Option<wardrobe::MorphedDraw>,
    ponytail: Option<ponytail::Draw>,
}

struct Targets {
    width: u32,
    height: u32,
    hdr_msaa: Option<wgpu::TextureView>,
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    post_bind: wgpu::BindGroup,
    /// Headless only: the sRGB output texture.
    output: Option<wgpu::Texture>,
}

struct SurfaceState {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

/// The renderer. Create with [`Renderer::new`] (window) or
/// [`Renderer::headless`] (offscreen, PNG readback).
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: wgpu::AdapterInfo,
    surface: Option<SurfaceState>,
    output_format: wgpu::TextureFormat,
    samples: u32,
    targets: Targets,

    frame_buf: wgpu::Buffer,
    shadow_frame_buf: wgpu::Buffer,
    post_buf: wgpu::Buffer,
    frame_bind: wgpu::BindGroup,
    shadow_frame_bind: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,

    material_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    post_layout: wgpu::BindGroupLayout,
    material_sampler: wgpu::Sampler,
    painted_layout: wgpu::BindGroupLayout,
    painted_sampler: wgpu::Sampler,

    sky_pipeline: wgpu::RenderPipeline,
    painted_pipeline: wgpu::RenderPipeline,
    layered_pipeline: wgpu::RenderPipeline,
    steppe_pipelines: steppe::Pipelines,
    arena_pipeline: wgpu::RenderPipeline,
    blood_script: BloodScriptPass,
    fighter_pipeline: wgpu::RenderPipeline,
    mirrored_pipeline: wgpu::RenderPipeline,
    wardrobe_pipeline: wgpu::RenderPipeline,
    companion_layout: wgpu::BindGroupLayout,
    companion_pipeline: wgpu::RenderPipeline,
    mirrored_companion_pipeline: wgpu::RenderPipeline,
    unit_data: std::sync::OnceLock<wgpu::TextureView>,
    shadow_pipeline: wgpu::RenderPipeline,
    post_pipeline: wgpu::RenderPipeline,
    wire_overlay_pipeline: Option<wgpu::RenderPipeline>,

    fighters: Vec<GpuFighter>,
    arenas: Vec<GpuArena>,
    slots: Vec<DrawSlot>,
    /// Cut away near props (js clearLane). On by default.
    pub lane_cut: bool,
    /// Vignette strength 0..1.
    pub vignette: f32,
    /// Fighter shadow map on/off.
    pub shadows: bool,
    /// Debug view (untonemapped): 0 = normal, 1 = arena shows the shadow
    /// term, 2 = light-space uv/depth, 3 = shadow-map depth under the arena.
    pub debug_view: u32,
}

fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())
}

async fn device_for(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), RenderError> {
    let software = surface.is_none() && std::env::var_os("ROKUGAN_SOFTWARE_ONLY").is_some();
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: software,
            ..Default::default()
        })
        .await
        .map_err(|e| RenderError(format!("no GPU adapter: {e}")))?;
    if software && adapter.get_info().device_type != wgpu::DeviceType::Cpu {
        return Err(RenderError("headless QA requires a CPU adapter; refusing hardware".into()));
    }
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor { label: Some("rokugan-render"), ..Default::default() })
        .await
        .map_err(|e| RenderError(format!("request_device: {e}")))?;
    Ok((adapter, device, queue))
}

fn pick_samples(adapter: &wgpu::Adapter) -> u32 {
    let ok = |f| adapter.get_texture_format_features(f).flags.sample_count_supported(MSAA_SAMPLES);
    if ok(HDR_FORMAT) && ok(DEPTH_FORMAT) { MSAA_SAMPLES } else { 1 }
}

impl Renderer {
    /// A windowed renderer presenting to `window`.
    pub fn new(window: Arc<winit::window::Window>) -> Result<Renderer, RenderError> {
        let size = window.inner_size();
        let instance = instance();
        let surface = instance.create_surface(window).map_err(|e| RenderError(format!("create_surface: {e}")))?;
        let (adapter, device, queue) = pollster::block_on(device_for(&instance, Some(&surface)))?;
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() != *f).or_else(|| caps.formats.first().copied()).ok_or_else(|| RenderError("surface reports no formats".into()))?;
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) { wgpu::PresentMode::Mailbox } else { wgpu::PresentMode::Fifo };
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| RenderError("surface not supported by adapter".into()))?;
        config.format = format;
        config.present_mode = present_mode;
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);
        let mut r = Renderer::build(&adapter, device, queue, format, config.width, config.height, false)?;
        r.surface = Some(SurfaceState { surface, config });
        Ok(r)
    }

    /// An offscreen renderer of `width` x `height` for PNG output and tests.
    pub fn headless(width: u32, height: u32) -> Result<Renderer, RenderError> {
        let instance = if std::env::var_os("ROKUGAN_SOFTWARE_ONLY").is_some() && cfg!(windows) {
            let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
            desc.backends = wgpu::Backends::DX12;
            wgpu::Instance::new(desc)
        } else { instance() };
        let (adapter, device, queue) = pollster::block_on(device_for(&instance, None))?;
        Renderer::build(&adapter, device, queue, HEADLESS_FORMAT, width, height, true)
    }

    /// Adapter name and backend, e.g. "NVIDIA GeForce ... (Vulkan)".
    pub fn adapter_description(&self) -> String {
        format!("{} ({:?})", self.info.name, self.info.backend)
    }

    pub fn msaa_samples(&self) -> u32 {
        self.samples
    }

    pub fn size(&self) -> (u32, u32) {
        (self.targets.width, self.targets.height)
    }

    pub fn aspect(&self) -> f32 {
        self.targets.width as f32 / self.targets.height.max(1) as f32
    }

    fn build(adapter: &wgpu::Adapter, device: wgpu::Device, queue: wgpu::Queue, output_format: wgpu::TextureFormat, width: u32, height: u32, headless: bool) -> Result<Renderer, RenderError> {
        let samples = pick_samples(adapter);
        let info = adapter.get_info();

        let uniform = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                uniform(0, vf),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
            ],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let painted_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("painted backdrop"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                uniform(3, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("draw"), entries: &[uniform(0, vf)] });
        let shadow_frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("shadow-frame"), entries: &[uniform(0, wgpu::ShaderStages::VERTEX)] });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                uniform(1, wgpu::ShaderStages::FRAGMENT),
            ],
        });

        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("frame"), size: std::mem::size_of::<FrameUniform>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let shadow_frame_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("shadow-frame"), size: 64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let post_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("post"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });

        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow-map"),
            size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let shadow_view = shadow_tex.create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            compare: Some(wgpu::CompareFunction::LessEqual),
            anisotropy_clamp: 1,
            border_color: None,
        });
        let painted_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("painted backdrop"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let material_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("material"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            compare: None,
            anisotropy_clamp: 16,
            border_color: None,
        });
        let frame_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&shadow_sampler) },
            ],
        });
        let shadow_frame_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow-frame"),
            layout: &shadow_frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: shadow_frame_buf.as_entire_binding() }],
        });

        let scene_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("scene.wgsl"), source: wgpu::ShaderSource::Wgsl(steppe::shader_source().into()) });
        let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("shadow.wgsl"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/shadow.wgsl").into()) });
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("post.wgsl"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()) });

        let main_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("main"),
            bind_group_layouts: &[Some(&frame_layout), Some(&material_layout), Some(&draw_layout)],
            immediate_size: 0,
        });
        let companion_layout = companion::layout(&device);
        let companion_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("stock companion"),
            bind_group_layouts: &[Some(&frame_layout), Some(&material_layout), Some(&draw_layout), Some(&companion_layout)],
            immediate_size: 0,
        });
        let painted_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("painted backdrop"),
            bind_group_layouts: &[Some(&frame_layout), Some(&painted_layout)],
            immediate_size: 0,
        });
        let sky_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("sky"), bind_group_layouts: &[Some(&frame_layout)], immediate_size: 0 });
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow"),
            bind_group_layouts: &[Some(&shadow_frame_layout), Some(&draw_layout)],
            immediate_size: 0,
        });
        let post_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("post"), bind_group_layouts: &[Some(&post_layout)], immediate_size: 0 });

        let skin_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint16x4, 4 => Float32x4];
        let skin_layout = wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<SkinVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &skin_attrs };
        let shadow_attrs = [skin_attrs[0], skin_attrs[3], skin_attrs[4]];
        let shadow_vlayout = wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<SkinVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &shadow_attrs };
        let static_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
        let static_layout = wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<StaticVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &static_attrs };

        let depth = |write: bool, compare| {
            Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            })
        };
        let ms = wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false };
        let hdr_target = [Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        let make = |label: &str, layout: &wgpu::PipelineLayout, vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>], cull: Option<wgpu::Face>, front_face: wgpu::FrontFace, ds: Option<wgpu::DepthStencilState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState { module: &scene_shader, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                primitive: wgpu::PrimitiveState { cull_mode: cull, front_face, ..Default::default() },
                depth_stencil: ds,
                multisample: ms,
                fragment: Some(wgpu::FragmentState { module: &scene_shader, entry_point: Some(fs), compilation_options: Default::default(), targets: &hdr_target }),
                multiview_mask: None,
                cache: None,
            })
        };
        // Reverse-Z: nearer is greater.
        let sky_pipeline = make("sky", &sky_layout, "vs_sky", "fs_sky", &[], None, wgpu::FrontFace::Ccw, depth(false, wgpu::CompareFunction::Always));
        let layered_pipeline = make("layered backdrop", &painted_pipe_layout, "vs_sky", "fs_layered", &[], None, wgpu::FrontFace::Ccw, depth(true, wgpu::CompareFunction::Always));
        let painted_pipeline = make("painted backdrop", &painted_pipe_layout, "vs_sky", "fs_painted", &[], None, wgpu::FrontFace::Ccw, depth(true, wgpu::CompareFunction::Always));
        let arena_pipeline = make("arena", &main_layout, "vs_arena", "fs_arena", &[Some(static_layout)], None, wgpu::FrontFace::Ccw, depth(true, wgpu::CompareFunction::GreaterEqual));
        let steppe_pipelines = steppe::Pipelines::new(&device, &main_layout, &scene_shader, skin_layout.clone(), ms);
        let fighter_pipeline = make("fighter", &main_layout, "vs_fighter", "fs_fighter", &[Some(skin_layout.clone())], Some(wgpu::Face::Back), wgpu::FrontFace::Ccw, depth(true, wgpu::CompareFunction::GreaterEqual));
        // Facing is a mirror (scale.x = -1, as in js/live-fighter.js), which
        // flips the winding: draw mirrored fighters with clockwise fronts.
        let mirrored_pipeline = make("fighter-mirrored", &main_layout, "vs_fighter", "fs_fighter", &[Some(skin_layout.clone())], Some(wgpu::Face::Back), wgpu::FrontFace::Cw, depth(true, wgpu::CompareFunction::GreaterEqual));
        let stock = |front| make("stock companion", &companion_pipe_layout, "vs_fighter", "fs_companion", &[Some(skin_layout.clone())], None, front, depth(true, wgpu::CompareFunction::GreaterEqual));
        let companion_pipeline = stock(wgpu::FrontFace::Ccw);
        let mirrored_companion_pipeline = stock(wgpu::FrontFace::Cw);
        let wardrobe_pipeline = make("wardrobe", &main_layout, "vs_fighter", "fs_wardrobe", &[Some(skin_layout)], None, wgpu::FrontFace::Ccw, depth(true, wgpu::CompareFunction::GreaterEqual));
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&shadow_layout),
            vertex: wgpu::VertexState { module: &shadow_shader, entry_point: Some("vs_shadow"), compilation_options: Default::default(), buffers: &[Some(shadow_vlayout)] },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: SHADOW_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        let post_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post"),
            layout: Some(&post_pipe_layout),
            vertex: wgpu::VertexState { module: &post_shader, entry_point: Some("vs_post"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &post_shader,
                entry_point: Some("fs_post"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: output_format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let blood_script = BloodScriptPass::new(&device, &queue, samples);
        let targets = make_targets(&device, &post_layout, &post_buf, samples, width, height, headless.then_some(output_format));
        Ok(Renderer {
            device,
            queue,
            info,
            surface: None,
            output_format,
            samples,
            targets,
            frame_buf,
            shadow_frame_buf,
            post_buf,
            frame_bind,
            shadow_frame_bind,
            shadow_view,
            material_layout,
            draw_layout,
            post_layout,
            material_sampler,
            painted_layout,
            painted_sampler,
            sky_pipeline,
            painted_pipeline,
            layered_pipeline,
            steppe_pipelines,
            arena_pipeline,
            blood_script,
            fighter_pipeline,
            mirrored_pipeline,
            wardrobe_pipeline,
            companion_layout,
            companion_pipeline,
            mirrored_companion_pipeline,
            unit_data: Default::default(),
            shadow_pipeline,
            post_pipeline,
            wire_overlay_pipeline: None,
            fighters: Vec::new(),
            arenas: Vec::new(),
            slots: Vec::new(),
            lane_cut: true,
            vignette: 0.35,
            shadows: true,
            debug_view: 0,
        })
    }

    /// Resize the swapchain (windowed) or offscreen output (headless).
    pub fn resize(&mut self, width: u32, height: u32) {
        let (w, h) = (width.max(1), height.max(1));
        if (w, h) == (self.targets.width, self.targets.height) {
            return;
        }
        if let Some(s) = &mut self.surface {
            s.config.width = w;
            s.config.height = h;
            s.surface.configure(&self.device, &s.config);
        }
        let headless = self.targets.output.is_some().then_some(self.output_format);
        self.targets = make_targets(&self.device, &self.post_layout, &self.post_buf, self.samples, w, h, headless);
    }

    fn color_view(&self, label: &str, img: &TextureImage) -> wgpu::TextureView {
        self.image_view(label, img, true)
    }

    fn image_view(&self, label: &str, img: &TextureImage, srgb: bool) -> wgpu::TextureView {
        let chain = img.filtered_mips(srgb);
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: img.width, height: img.height, depth_or_array_layers: 1 },
            mip_level_count: chain.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (level, m) in chain.iter().enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &m.rgba,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(m.width * 4), rows_per_image: Some(m.height) },
                wgpu::Extent3d { width: m.width, height: m.height, depth_or_array_layers: 1 },
            );
        }
        tex.create_view(&Default::default())
    }

    fn upload_texture(&self, label: &str, img: &TextureImage) -> wgpu::BindGroup {
        let view = self.color_view(label, img);
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.material_sampler) },
            ],
        })
    }

    fn buffer(&self, label: &str, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
    }

    fn draw_slot(&self) -> DrawSlot {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("draw"),
            size: DRAW_UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("draw"),
            layout: &self.draw_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        DrawSlot { buffer, bind, fall: None, ponytail: None }
    }

    /// Upload a fighter mesh + texture. The returned id is drawn with any
    /// palette of at least `asset.joint_count()` matrices.
    pub fn add_fighter(&mut self, asset: &FighterAsset) -> Result<FighterId, RenderError> {
        if asset.joint_count() > MAX_JOINTS {
            return Err(RenderError(format!("{} has {} joints (max {MAX_JOINTS})", asset.id, asset.joint_count())));
        }
        let (submeshes, falls) = asset.surfaces().map(|s| {
            let mesh = self.upload_skin_surface(&asset.id, &s);
            let fall = (!s.fall.is_empty()).then(|| wardrobe::Source {
                vertices: s.vertices.to_vec(),
                modes: s.fall.to_vec(),
            });
            (mesh, fall)
        }).unzip();
        let ponytail = asset.ponytail_rig().map(|rig| ponytail::Source {
            head: rig.head,
            parts: asset.surfaces().map(|s| (!s.ponytail.is_empty()).then(|| ponytail::Part {
                rest: s.vertices.to_vec(), modes: s.ponytail.to_vec(),
            })).collect(),
        });
        let f = GpuFighter { submeshes, falls, ponytail, joints: asset.joint_count(), feet_y: Some(asset.feet_y) };
        self.fighters.push(f);
        Ok(FighterId(self.fighters.len() - 1))
    }

    /// Use the fighter depth/shadow passes for a rigid accessory with an
    /// identity palette, but never spawn a second fighter contact blob.
    pub fn add_rigid_accessory(&mut self, label: &str, asset: &RigidAsset) -> FighterId {
        let mut materials = Vec::<(&TextureImage, wgpu::BindGroup)>::new();
        let submeshes: Vec<_> = asset.surfaces().map(|s| {
            // GLBs can reference a shared diffuse atlas from several primitives.
            let material = if let Some((_, bg)) = materials.iter().find(|(img, _)| *img == s.base_color) {
                bg.clone()
            } else {
                let bg = self.upload_texture(label, s.base_color);
                materials.push((s.base_color, bg.clone()));
                bg
            };
            self.upload_skin_geometry(label, &s, material)
        }).collect();
        let falls = (0..submeshes.len()).map(|_| None).collect();
        self.fighters.push(GpuFighter { submeshes, falls, ponytail: None, joints: 1, feet_y: None });
        FighterId(self.fighters.len() - 1)
    }

    fn upload_skin_surface(&self, label: &str, surface: &SkinSurface<'_>) -> GpuSubmesh {
        self.upload_skin_geometry(label, surface, self.upload_texture(label, surface.base_color))
    }

    fn upload_skin_geometry(&self, label: &str, surface: &SkinSurface<'_>, material: wgpu::BindGroup) -> GpuSubmesh {
        GpuSubmesh {
            vertices: self.buffer(label, bytemuck::cast_slice(surface.vertices), wgpu::BufferUsages::VERTEX),
            indices: self.buffer(label, bytemuck::cast_slice(surface.indices), wgpu::BufferUsages::INDEX),
            index_count: surface.indices.len() as u32,
            material,
            companion: surface.companion.map(|m| self.upload_companion(label, m)),
        }
    }

    /// Upload a placed arena.
    pub fn add_arena(&mut self, asset: &ArenaAsset) -> ArenaId {
        let submeshes = asset
            .submeshes
            .iter()
            .map(|s| GpuSubmesh {
                vertices: self.buffer(&asset.id, bytemuck::cast_slice(&s.vertices), wgpu::BufferUsages::VERTEX),
                indices: self.buffer(&asset.id, bytemuck::cast_slice(&s.indices), wgpu::BufferUsages::INDEX),
                index_count: s.indices.len() as u32,
                material: self.upload_texture(&asset.id, &s.base_color),
                companion: None,
            })
            .collect();
        let slot = self.draw_slot();
        let bytes = draw_uniform_bytes(Mat4::IDENTITY, Vec3::ONE, 0.0, &[Mat4::IDENTITY], 1).expect("identity palette");
        self.queue.write_buffer(&slot.buffer, 0, &bytes);
        self.arenas.push(GpuArena {
            submeshes,
            draw: slot.bind,
            trim_kakita_riser: asset.id == "kakita_garden",
            painted: None,
            steppe: None,
            hand: None,
        });
        ArenaId(self.arenas.len() - 1)
    }

    /// Use painted scenery on an uploaded diorama; the diorama remains the
    /// fallback and the geometry shown by the existing shadow debug modes.
    pub fn add_painted_arena(&mut self, diorama: &ArenaAsset, art: &PaintedBackdrop) -> ArenaId {
        let id = self.add_arena(diorama);
        let label = "painted backdrop";
        let color = self.color_view(label, &art.paint);
        let size = wgpu::Extent3d { width: art.depth.width(), height: art.depth.height(), depth_or_array_layers: 1 };
        // Raw R8 is the default; preprocess once on upload only for the opt-in depth tier.
        let smooth = matches!(std::env::var("ROKUGAN_SMOOTH_PAINTED_DEPTH").as_deref(), Ok("1"));
        let (format, depth_bytes) = crate::backdrop::smoothing::depth_upload(&art.depth, smooth);
        let bytes_per_row = size.width * format.block_copy_size(None).unwrap();
        let depth = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label), size, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format, // linear inverse depth, never sRGB
            texture_binding_view_dimension: None,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &depth, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &depth_bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: Some(size.height) },
            size,
        );
        let depth = depth.create_view(&Default::default());
        let bounds = [
            [art.slopes[0], art.slopes[1], 1.32, 0.0],
            [diorama.min.x, diorama.max.x, diorama.min.z, diorama.max.z],
            [art.apron[0], art.apron[1], 0.0, 0.0],
        ];
        let uniform = self.buffer(label, bytemuck::cast_slice(&bounds), wgpu::BufferUsages::UNIFORM);
        let bind = self.backdrop_bind(label, &color, &depth, &uniform);
        self.arenas[id.0].painted = Some(GpuBackdrop { bind, layered_view: None });
        id
    }

    /// Two sRGB plates, no depth texture; only the analytic floor writes depth.
    pub fn add_layered_arena(&mut self, diorama: &ArenaAsset, art: &LayeredBackdrop) -> ArenaId {
        let id = self.add_arena(diorama);
        let label = "layered backdrop";
        let middle = self.color_view(label, &art.middle);
        let far = self.color_view(label, &art.far);
        let params = LayeredUniform {
            view: art.view.for_camera(self.aspect(), 0.0),
            style: [art.center, art.floor, f32::from(art.project_floor), f32::from(art.preserve_night)],
            slopes: [art.slopes[0], art.slopes[1], 1.32, art.far_slot as u8 as f32],
            bounds: [diorama.min.x, diorama.max.x, diorama.min.z, diorama.max.z],
            effect: art.far_slot.uniform(FarEffectFrame::default()),
        };
        let uniform = self.buffer(label, bytemuck::bytes_of(&params), wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let bind = self.backdrop_bind(label, &middle, &far, &uniform);
        self.arenas[id.0].painted = Some(GpuBackdrop { bind, layered_view: Some((art.view, art.far_slot, uniform)) });
        id
    }

    fn backdrop_bind(&self, label: &str, color: &wgpu::TextureView, secondary: &wgpu::TextureView, uniform: &wgpu::Buffer) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label), layout: &self.painted_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(color) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.painted_sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(secondary) },
                wgpu::BindGroupEntry { binding: 3, resource: uniform.as_entire_binding() },
            ],
        })
    }

    pub fn install_kaiu(&mut self, id: ArenaId, root: &std::path::Path, art: &LayeredBackdrop) -> Result<(), RenderError> {
        if art.far_slot != FarSlot::Kaiu || self.arenas.get(id.0).is_none() {
            return Err(RenderError("Kaiu hand requires a layered Kaiu arena".into()));
        }
        let hand = kaiu::Hand::load(self, root, art.center)?;
        self.arenas[id.0].hand = Some(hand);
        Ok(())
    }

    /// Attach the Steppe pilot to the cached layered arena, not to the fighter
    /// list. It never contributes to contacts or the shadow-map pass.
    pub fn install_steppe_pilot(&mut self, id: ArenaId, root: &std::path::Path, art: &LayeredBackdrop) -> Result<(), RenderError> {
        let Some(arena) = self.arenas.get(id.0) else {
            return Err(RenderError(format!("unknown arena {id:?}")));
        };
        if arena.painted.as_ref().is_none_or(|a| a.layered_view.is_none()) {
            return Err(RenderError("Steppe pilot requires a layered arena".into()));
        }
        if arena.steppe.is_none() {
            let assets = crate::steppe::SteppeAssets::load(root).map_err(rerr)?;
            self.arenas[id.0].steppe = Some(steppe::GpuSteppe::new(self, &assets, art.center));
        }
        Ok(())
    }

    fn encode(&mut self, scene: &FrameScene, output: &wgpu::TextureView, manual_srgb: bool, blood_mist: Option<Vec3>, steppe: Option<&SteppeFrame>, wire_rects: &[WireRect]) -> Result<wgpu::CommandEncoder, RenderError> {
        // Validate and upload per-fighter uniforms.
        while self.slots.len() < scene.fighters.len() {
            let s = self.draw_slot();
            self.slots.push(s);
        }
        for (i, f) in scene.fighters.iter().enumerate() {
            let g = self.fighters.get(f.fighter.0).ok_or_else(|| RenderError(format!("unknown fighter {:?}", f.fighter)))?;
            let palette = if g.ponytail.is_some() { f.palette.get(..g.joints).unwrap_or(f.palette) } else { f.palette };
            let bytes = draw_uniform_bytes(f.transform, f.tint, f.flash, palette, g.joints)?;
            self.queue.write_buffer(&self.slots[i].buffer, 0, &bytes);
            self.slots[i].prepare_fall(&self.device, &self.queue, g, f);
            self.slots[i].prepare_ponytail(&self.device, &self.queue, g, f);
        }
        if let Some(a) = scene.arena {
            if a.0 >= self.arenas.len() {
                return Err(RenderError(format!("unknown arena {a:?}")));
            }
        }
        let env = &scene.environment;
        // The draw translation is the model origin (near the hips), not
        // the soles. Use the same model-space datum as FighterAsset::placement.
        let feet: Vec<Vec3> = scene.fighters.iter().filter_map(|f| {
            let feet_y = self.fighters[f.fighter.0].feet_y?;
            Some(f.transform.transform_point3(Vec3::Y * feet_y))
        }).collect();
        let light = fit_shadow(env.key_dir, &feet);
        let mut fu = FrameUniform::new(&scene.camera, self.aspect(), env, light, scene.time, self.lane_cut);
        fu.shadow[2] = if self.shadows { 1.0 } else { 0.0 };
        fu.lane[2] = match scene.arena {
            Some(a) if self.lane_cut && self.arenas[a.0].trim_kakita_riser => 2.0,
            _ => fu.lane[2],
        };
        fu.lane[3] = self.debug_view as f32;
        if let Some(origin) = blood_mist {
            fu.blood_mist = origin.extend(1.0).to_array();
        }
        for (c, p) in fu.contacts.iter_mut().zip(&feet) {
            *c = [p.x, p.y, p.z, CONTACT_RADIUS];
        }
        self.queue.write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&fu));
        self.queue.write_buffer(&self.shadow_frame_buf, 0, bytemuck::cast_slice(&light.to_cols_array()));
        let post = [env.exposure, if manual_srgb { 1.0 } else { 0.0 }, self.vignette, if self.debug_view > 0 { 1.0 } else { 0.0 }];
        self.queue.write_buffer(&self.post_buf, 0, bytemuck::cast_slice(&post));

        let draw_combat_fx = self.debug_view == 0 && (!scene.blood_script.is_empty() || scene.dragons.iter().any(Option::is_some));
        if draw_combat_fx {
            self.blood_script.prepare(&self.device, &self.queue, &scene.camera, self.aspect(), scene.blood_script, scene.dragons);
        }
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.shadow_frame_bind, &[]);
            for (i, f) in scene.fighters.iter().enumerate() {
                let g = &self.fighters[f.fighter.0];
                pass.set_bind_group(1, &self.slots[i].bind, &[]);
                for (part, s) in g.submeshes.iter().enumerate() {
                    pass.set_vertex_buffer(0, self.slots[i].fighter_vertices(part, s, f).slice(..));
                    pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..s.index_count, 0, 0..1);
                }
            }
        }
        {
            let t = &self.targets;
            let (view, resolve) = match &t.hdr_msaa {
                Some(ms) => (ms, Some(&t.hdr)),
                None => (&t.hdr, None),
            };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: if resolve.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let arena = scene.arena.map(|a| &self.arenas[a.0]);
            let painted = arena.and_then(|a| a.painted.as_ref()).filter(|_| self.debug_view == 0);
            pass.set_bind_group(0, &self.frame_bind, &[]);
            let mut steppe_crop = None;
            if let Some(painted) = painted {
                if let Some((view, far_slot, uniform)) = &painted.layered_view {
                    let crop = view.for_camera(self.aspect(), scene.camera.eye.x);
                    steppe_crop = Some(crop);
                    self.queue.write_buffer(uniform, 0, bytemuck::bytes_of(&crop));
                    if *far_slot != FarSlot::Plain {
                        let effect = far_slot.uniform(scene.far_effects);
                        self.queue.write_buffer(uniform, std::mem::offset_of!(LayeredUniform, effect) as u64, bytemuck::bytes_of(&effect));
                    }
                    pass.set_pipeline(&self.layered_pipeline);
                } else {
                    pass.set_pipeline(&self.painted_pipeline);
                }
                pass.set_bind_group(1, &painted.bind, &[]);
                pass.draw(0..3, 0..1);
            } else {
                pass.set_pipeline(&self.sky_pipeline);
                pass.draw(0..3, 0..1);
            }
            if let (Some(hand), Some(f), Some(crop)) = (arena.and_then(|a| a.hand.as_ref()), scene.far_effects.hand, steppe_crop) {
                hand.draw(&self.queue, &self.steppe_pipelines.hand, &mut pass, f, crop)?;
            }
            if let (Some(gpu), Some(frame), Some(crop)) = (arena.and_then(|a| a.steppe.as_ref()), steppe, steppe_crop) {
                gpu.draw(&self.queue, &self.steppe_pipelines, &mut pass, frame, crop)?;
            }
            if let Some(a) = arena.filter(|_| painted.is_none()) {
                pass.set_pipeline(&self.arena_pipeline);
                pass.set_bind_group(2, &a.draw, &[]);
                for s in &a.submeshes {
                    pass.set_bind_group(1, &s.material, &[]);
                    pass.set_vertex_buffer(0, s.vertices.slice(..));
                    pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..s.index_count, 0, 0..1);
                }
            }
            if draw_combat_fx {
                // Arena depth masks the effect; fighters paint over it even at the +Z visual bias.
                self.blood_script.draw(&mut pass);
                pass.set_bind_group(0, &self.frame_bind, &[]);
            }
            for (i, f) in scene.fighters.iter().enumerate() {
                let g = &self.fighters[f.fighter.0];
                let mirror = f.transform.determinant() < 0.0;
                pass.set_bind_group(2, &self.slots[i].bind, &[]);
                for (part, s) in g.submeshes.iter().enumerate() {
                    if let Some(inputs) = &s.companion {
                        pass.set_pipeline(if mirror { &self.mirrored_companion_pipeline } else { &self.companion_pipeline });
                        pass.set_bind_group(3, inputs, &[]);
                    } else if part == 0 {
                        pass.set_pipeline(if mirror { &self.mirrored_pipeline } else { &self.fighter_pipeline });
                    } else {
                        pass.set_pipeline(&self.wardrobe_pipeline);
                    }
                    pass.set_bind_group(1, &s.material, &[]);
                    pass.set_vertex_buffer(0, self.slots[i].fighter_vertices(part, s, f).slice(..));
                    pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..s.index_count, 0, 0..1);
                }
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.post_pipeline);
            pass.set_bind_group(0, &self.targets.post_bind, &[]);
            pass.draw(0..3, 0..1);
            if !wire_rects.is_empty() {
                // Draw after tonemapping, into the same depth-free output pass.
                let vertices = wire_overlay::vertices(wire_rects, scene.camera.view_proj(self.aspect()), manual_srgb);
                let buffer = self.buffer("scene wire vertices", bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX);
                let pipeline = self.wire_overlay_pipeline.get_or_insert_with(|| {
                    wire_overlay::pipeline(&self.device, self.output_format)
                });
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..vertices.len() as u32, 0..1);
            }
        }
        Ok(enc)
    }

    /// Render one frame. Windowed: acquire, draw and present (a frame the
    /// surface cannot provide right now is skipped). Headless: draw into the
    /// offscreen target (read it back with [`Renderer::read_pixels`]).
    pub fn render(&mut self, scene: &FrameScene) -> Result<(), RenderError> {
        self.render_with_blood_mist(scene, None)
    }

    /// Render an optional localized story effect, not a persistent renderer setting.
    pub fn render_with_blood_mist(&mut self, scene: &FrameScene, origin: Option<Vec3>) -> Result<(), RenderError> {
        self.render_with_presentation(scene, origin, None)
    }

    /// Draw optional match-local presentation; none of it persists across frames.
    pub fn render_with_presentation(&mut self, scene: &FrameScene, origin: Option<Vec3>, steppe: Option<&SteppeFrame>) -> Result<(), RenderError> {
        self.render_with_wire_overlay(scene, origin, steppe, &[])
    }

    /// As [`Self::render_with_presentation`], with depth-free, world-space
    /// wire rectangles over the finished scene. An empty slice does no overlay work.
    pub fn render_with_wire_overlay(
        &mut self,
        scene: &FrameScene,
        origin: Option<Vec3>,
        steppe: Option<&SteppeFrame>,
        wire_rects: &[WireRect],
    ) -> Result<(), RenderError> {
        if let Some(out) = &self.targets.output {
            let view = out.create_view(&Default::default());
            let enc = self.encode(scene, &view, false, origin, steppe, wire_rects)?;
            self.queue.submit([enc.finish()]);
            return Ok(());
        }
        let Some(s) = &self.surface else { return Err(RenderError("renderer has no surface".into())) };
        let frame = match s.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) => t,
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                // Draw this one; reconfigure before the next.
                s.surface.configure(&self.device, &s.config);
                t
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                s.surface.configure(&self.device, &s.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return Ok(()),
            wgpu::CurrentSurfaceTexture::Validation => return Err(RenderError("surface validation error".into())),
        };
        let manual = s.config.format.remove_srgb_suffix() == s.config.format;
        let view = frame.texture.create_view(&Default::default());
        let enc = self.encode(scene, &view, manual, origin, steppe, wire_rects)?;
        self.queue.submit([enc.finish()]);
        self.queue.present(frame);
        Ok(())
    }

    /// Read the headless output back as tightly packed sRGB RGBA8 rows.
    pub fn read_pixels(&self) -> Result<TextureImage, RenderError> {
        let out = self.targets.output.as_ref().ok_or_else(|| RenderError("read_pixels needs a headless renderer".into()))?;
        let (w, h) = (self.targets.width, self.targets.height);
        let row = padded_row_bytes(w);
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: row as u64 * h as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback") });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: out, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(rerr)?;
        rx.recv().map_err(rerr)?.map_err(rerr)?;
        let data = slice.get_mapped_range().map_err(rerr)?;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as usize {
            let start = y * row as usize;
            rgba.extend_from_slice(&data[start..start + w as usize * 4]);
        }
        drop(data);
        buf.unmap();
        Ok(TextureImage { width: w, height: h, rgba })
    }

    /// Headless convenience: render `scene` and write a PNG.
    pub fn render_to_png(&mut self, scene: &FrameScene, path: &std::path::Path) -> Result<TextureImage, RenderError> {
        self.render_to_png_with_steppe(scene, path, None)
    }

    pub fn render_to_png_with_steppe(&mut self, scene: &FrameScene, path: &std::path::Path, steppe: Option<&SteppeFrame>) -> Result<TextureImage, RenderError> {
        self.render_with_presentation(scene, None, steppe)?;
        let img = self.read_pixels()?;
        image::save_buffer_with_format(path, &img.rgba, img.width, img.height, image::ColorType::Rgba8, image::ImageFormat::Png).map_err(rerr)?;
        Ok(img)
    }
}

fn make_targets(device: &wgpu::Device, post_layout: &wgpu::BindGroupLayout, post_buf: &wgpu::Buffer, samples: u32, width: u32, height: u32, headless: Option<wgpu::TextureFormat>) -> Targets {
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let tex = |label: &str, format, sample_count, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let ra = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let hdr_msaa = (samples > 1).then(|| tex("hdr-msaa", HDR_FORMAT, samples, ra).create_view(&Default::default()));
    let hdr = tex("hdr", HDR_FORMAT, 1, ra | wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
    let depth = tex("depth", DEPTH_FORMAT, samples, ra).create_view(&Default::default());
    let output = headless.map(|f| tex("output", f, 1, ra | wgpu::TextureUsages::COPY_SRC));
    let post_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("post"),
        layout: post_layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hdr) },
            wgpu::BindGroupEntry { binding: 1, resource: post_buf.as_entire_binding() },
        ],
    });
    Targets { width, height, hdr_msaa, hdr, depth, post_bind, output }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_uniform_matches_wgsl_layout() {
        // 3 mat4 + 17 vec4 + 4 contacts, no padding (matches `Frame` in scene.wgsl).
        assert_eq!(std::mem::size_of::<FrameUniform>(), 3 * 64 + 17 * 16 + 4 * 16);
        assert_eq!(DRAW_UNIFORM_BYTES, 8272);
        let mut env = Environment::neutral();
        let upload = |env: &Environment| {
            FrameUniform::new(&Camera::default(), 1.0, env, Mat4::IDENTITY, 0.0, true).stage_paint
        };
        assert_eq!(upload(&env), [0.0; 4]);
        env.paint_dim = 0.55;
        assert_eq!(upload(&env), [0.55, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn arena_dim_is_reachable_from_only_the_painted_fragment_entries() {
        use wgpu::naga::{Statement, front::wgsl::parse_str, valid};
        let shader = parse_str(&steppe::shader_source()).unwrap();
        valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::default())
            .validate(&shader).unwrap();
        let (dim, _) = shader.functions.iter()
            .find(|(_, f)| f.name.as_deref() == Some("apply_arena_dim"))
            .expect("the stage pipeline must provide the KO color mix");
        let frame = shader.global_variables.iter().find(|(_, g)| g.name.as_deref() == Some("frame")).unwrap().1;
        let wgpu::naga::TypeInner::Struct { members, span } = &shader.types[frame.ty].inner else {
            panic!("Frame uniform must be a struct");
        };
        let field = members.iter().find(|m| m.name.as_deref() == Some("stage_paint")).unwrap();
        assert_eq!(field.offset as usize, std::mem::offset_of!(FrameUniform, stage_paint));
        assert_eq!(*span as usize, std::mem::size_of::<FrameUniform>());

        fn calls(block: &wgpu::naga::Block, dim: wgpu::naga::Handle<wgpu::naga::Function>) -> bool {
            block.iter().any(|s| match s {
                Statement::Call { function, .. } => *function == dim,
                Statement::Block(b) => calls(b, dim),
                Statement::If { accept, reject, .. } => calls(accept, dim) || calls(reject, dim),
                Statement::Switch { cases, .. } => cases.iter().any(|c| calls(&c.body, dim)),
                Statement::Loop { body, continuing, .. } => calls(body, dim) || calls(continuing, dim),
                _ => false,
            })
        }
        assert!(shader.functions.iter().all(|(_, f)| !calls(&f.body, dim)));
        for entry in &shader.entry_points {
            assert_eq!(calls(&entry.function.body, dim), matches!(entry.name.as_str(), "fs_painted" | "fs_layered"), "{}", entry.name);
        }
    }

    #[test]
    fn draw_uniform_upload_size_tracks_joint_count() {
        let pal = vec![Mat4::IDENTITY; 65];
        let b = draw_uniform_bytes(Mat4::IDENTITY, Vec3::ONE, 0.0, &pal, 65).unwrap();
        assert_eq!(b.len(), 80 + 65 * 64);
        assert!(b.len() as u64 <= DRAW_UNIFORM_BYTES);
        assert!(draw_uniform_bytes(Mat4::IDENTITY, Vec3::ONE, 0.0, &pal[..10], 65).is_err());
        assert!(draw_uniform_bytes(Mat4::IDENTITY, Vec3::ONE, 0.0, &vec![Mat4::IDENTITY; 129], 65).is_err());
    }

    #[test]
    fn readback_rows_are_256_aligned() {
        assert_eq!(padded_row_bytes(1), 256);
        assert_eq!(padded_row_bytes(64), 256);
        assert_eq!(padded_row_bytes(65), 512);
        assert_eq!(padded_row_bytes(1920), 7680);
    }

    #[test]
    fn shadow_fit_contains_both_fighters() {
        let env = Environment::neutral();
        let feet = [Vec3::new(-2.0, 0.0, 0.0), Vec3::new(2.5, 0.0, 0.3)];
        let m = fit_shadow(env.key_dir, &feet);
        for f in feet {
            for h in [0.0, 1.0, 2.0] {
                let p = m.project_point3(f + Vec3::Y * h);
                assert!(p.x.abs() < 1.0 && p.y.abs() < 1.0, "{p}");
                assert!((0.0..=1.0).contains(&p.z), "{p}");
            }
        }
        // The point nearer the light has the smaller depth (standard Z).
        let c = Vec3::new(0.0, 1.0, 0.0);
        assert!(m.project_point3(c + env.key_dir).z < m.project_point3(c).z);
    }
}

/// GPU smoke tests. They need an adapter, so they are `#[ignore]`d; run with
/// `cargo test -p rokugan-render -- --ignored`.
#[cfg(test)]
mod gpu_tests {
    use super::*;
    use crate::assets::{FighterAsset, repo_root};
    use crate::camera::{FighterFrame, Framing, frame_fighters};
    use crate::skin::test_pose;

    #[test]
    #[ignore = "needs a GPU adapter"]
    fn headless_renders_a_fighter() {
        let Some(root) = repo_root() else { return };
        let mut r = Renderer::headless(320, 180).expect("adapter");
        let asset = FighterAsset::load_id(&root, "natsuko").unwrap();
        let id = r.add_fighter(&asset).unwrap();
        let pal = test_pose(&asset.rig, 0.5);
        let fighters = [FighterInstance { fighter: id, transform: asset.placement(Vec3::ZERO, 1.0), palette: &pal, tint: Vec3::ONE, flash: 0.0, wardrobe_offset: Vec3::ZERO }];
        let frames = [FighterFrame { position: Vec3::ZERO, height: asset.height }];
        let camera = frame_fighters(&Framing::default(), &frames, r.aspect()).camera();
        let scene = FrameScene { camera, fighters: &fighters, arena: None, environment: Environment::neutral(), time: 0.0,
            far_effects: FarEffectFrame::default(), dragons: [None; 2], blood_script: Default::default() };
        r.render(&scene).unwrap();
        let img = r.read_pixels().unwrap();
        assert_eq!(img.rgba.len(), 320 * 180 * 4);
        // The centre column crosses the fighter: it must differ from the sky.
        let px = |x: u32, y: u32| &img.rgba[((y * 320 + x) * 4) as usize..][..3];
        assert_ne!(px(160, 100), px(5, 100));
    }
}
