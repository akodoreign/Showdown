//! Test-only straight-alpha dragon sheets. No clocks or persistent actor state.
use super::{BloodScriptPass, Quad};
use crate::dragon::{DragonArt, DragonBreath};
use glam::{Mat4, Vec3};

const SHADER: &str = concat!(
    include_str!("blood_script.wgsl"),
    "\n",
    include_str!("dragon_atlas.wgsl")
);

// Ordered by index(art); these extents are also used for the device-limit check.
const SHEETS: [(&[u8], u32, u32); 2] = [
    (include_bytes!("dragon_cinder.png"), 3072, 1792),
    (include_bytes!("dragon_ink.png"), 3840, 2816),
];

// Columns, tile width/height, mouth x/y in pixels from top-left, pixels/metre, authored reach.
fn layout(art: DragonArt) -> (u32, u32, u32, u32, u32, f32, f32) {
    match art {
        DragonArt::Cinder => (8, 384, 224, 40, 113, 132., 2.45),
        DragonArt::Ink => (6, 640, 176, 36, 88, 96., 6.15),
    }
}

pub(super) fn quad(vp: Mat4, d: DragonBreath) -> Option<Quad> {
    if !d.valid_frame() {
        return None;
    }
    let (cols, w, h, ox, oy, ppm, reach) = layout(d.art);
    let frame = u32::from(d.frame);
    let left = (frame % cols) * w;
    let top = (frame / cols) * h;
    let (hw, hh) = (w as f32 * 0.5, h as f32 * 0.5);
    let sx = d.reach * d.facing / (ppm * reach);
    let center = d.mouth + Vec3::new((hw - ox as f32) * sx, (oy as f32 - hh) / ppm, 0.);
    Some(Quad {
        center: (vp * center.extend(1.)).to_array(),
        right: (vp * (Vec3::X * (hw * sx)).extend(0.)).to_array(),
        up: (vp * (Vec3::Y * (hh / ppm)).extend(0.)).to_array(),
        color: [left as f32, top as f32, w as f32, h as f32],
        shape: 0,
        additive: 0,
    })
}

fn index(art: DragonArt) -> usize {
    match art {
        DragonArt::Cinder => 0,
        DragonArt::Ink => 1,
    }
}

pub(super) struct Atlas {
    pipeline: wgpu::RenderPipeline,
    textures: [wgpu::BindGroup; 2],
    // Draw-order markers in the shared instance buffer, not clocks or owner IDs.
    pub(super) bodies: Vec<(u32, DragonArt)>,
}

impl Atlas {
    pub(super) fn from_env(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        samples: u32,
    ) -> Option<Self> {
        if !["ROKUGAN_DRAGON_VFX", "ROKUGAN_DRAGON_ATLAS"]
            .iter()
            .all(|name| std::env::var(name).as_deref() == Ok("1"))
        {
            return None;
        }
        let limit = device.limits().max_texture_dimension_2d;
        if SHEETS
            .iter()
            .any(|&(_, width, height)| width.max(height) > limit)
        {
            eprintln!("dragon atlas: device cannot fit both sheets (max {limit}); retaining brush bodies");
            return None;
        }
        match Self::preload(device, queue, samples) {
            Ok(atlas) => Some(atlas),
            Err(error) => {
                eprintln!("dragon atlas: {error}; retaining brush bodies");
                None
            }
        }
    }

    fn preload(device: &wgpu::Device, queue: &wgpu::Queue, samples: u32) -> Result<Self, String> {
        // Optional setup must not leave invalid handles or an uncaught setup
        // error in the main renderer. Pop every scope in LIFO order.
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = Self::resources(device, queue, samples);
        let errors = [validation, internal, oom].map(|scope| pollster::block_on(scope.pop()));
        if let Some(error) = errors.into_iter().flatten().next() {
            return Err(error.to_string());
        }
        result
    }

    fn resources(device: &wgpu::Device, queue: &wgpu::Queue, samples: u32) -> Result<Self, String> {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dragon atlas"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = BloodScriptPass::pipeline(device, samples, &shader, "fs_dragon_atlas");
        let layout = pipeline.get_bind_group_layout(0);
        let textures = [
            Self::upload(device, queue, &layout, SHEETS[0])?,
            Self::upload(device, queue, &layout, SHEETS[1])?,
        ];
        Ok(Self {
            pipeline,
            textures,
            bodies: Vec::with_capacity(2),
        })
    }

    fn upload(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        (png, width, height): (&[u8], u32, u32),
    ) -> Result<wgpu::BindGroup, String> {
        let rgba = image::load_from_memory_with_format(png, image::ImageFormat::Png)
            .map_err(|e| format!("cannot decode {width}x{height} sheet: {e}"))?
            .into_rgba8();
        if rgba.dimensions() != (width, height) {
            return Err(format!(
                "expected {width}x{height} sheet, got {:?}",
                rgba.dimensions()
            ));
        }
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dragon atlas"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            tex.as_image_copy(),
            rgba.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            size,
        );
        drop(rgba);
        // Finish each copy before decoding the next sheet or rendering the first
        // frame, so both staging allocations do not have to coexist.
        let submission = queue.submit([]).ok_or("could not submit atlas upload")?;
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(std::time::Duration::from_secs(5)),
            })
            .map_err(|e| format!("atlas upload did not finish: {e}"))?;
        let view = tex.create_view(&Default::default());
        Ok(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dragon atlas"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        }))
    }

    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        brush: &wgpu::RenderPipeline,
        end: u32,
    ) {
        let mut first = 0;
        for &(i, art) in &self.bodies {
            if first < i {
                pass.set_pipeline(brush);
                pass.draw(0..6, first..i);
            }
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.textures[index(art)], &[]);
            pass.draw(0..6, i..i + 1);
            first = i + 1;
        }
        if first < end {
            pass.set_pipeline(brush);
            pass.draw(0..6, first..end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dragon_atlas_wgsl_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(SHADER).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::default(),
        )
        .validate(&module)
        .unwrap();
        assert!(
            module
                .entry_points
                .iter()
                .any(|e| e.name == "fs_dragon_atlas")
        );
    }

    #[test]
    fn dragon_atlas_packet_selects_tile_and_places_mouth_at_either_reach() {
        for (art, (s, a, r), cols, (w, h), (ox, oy), ppm, nominal) in [
            (
                DragonArt::Cinder,
                (12, 30, 20),
                8,
                (384, 224),
                (40., 113.),
                132.,
                2.45,
            ),
            (
                DragonArt::Ink,
                (20, 50, 26),
                6,
                (640, 176),
                (36., 88.),
                96.,
                6.15,
            ),
        ] {
            let mouth = Vec3::new(2.125, 1.545, -0.33);
            let mut d = DragonBreath {
                art,
                mouth,
                facing: 1.,
                reach: nominal,
                frame: 0,
                startup: s,
                active: a,
                recovery: r,
                impact: None,
            };
            for f in 0..s + a + r {
                d.frame = f;
                for facing in [-1., 1.] {
                    d.facing = facing;
                    for reach in [nominal, nominal * 0.67] {
                        d.reach = reach;
                        let q = quad(Mat4::IDENTITY, d).unwrap();
                        assert_eq!(
                            q.color,
                            [
                                (f % cols * w) as f32,
                                (f / cols * h) as f32,
                                w as f32,
                                h as f32
                            ]
                        );
                        let point = |x: f32, y: f32| {
                            let center = glam::Vec4::from_array(q.center);
                            let right = glam::Vec4::from_array(q.right);
                            let up = glam::Vec4::from_array(q.up);
                            (center
                                + right * (2. * x / w as f32 - 1.)
                                + up * (1. - 2. * y / h as f32))
                                .truncate()
                        };
                        assert!(point(ox, oy).abs_diff_eq(mouth, 1e-5));
                        assert!(
                            point(ox + nominal * ppm, oy - ppm)
                                .abs_diff_eq(mouth + Vec3::new(facing * reach, 1., 0.), 1e-5)
                        );
                    }
                }
            }
            d.frame = s + a + r;
            assert!(quad(Mat4::IDENTITY, d).is_none());
            d.frame = s + 1;
            d.active += 1;
            assert!(quad(Mat4::IDENTITY, d).is_none());
        }
    }

    fn cinder_packet(frame: u16) -> DragonBreath {
        DragonBreath {
            art: DragonArt::Cinder,
            mouth: Vec3::ZERO,
            facing: 1.,
            reach: 2.45,
            frame,
            startup: 12,
            active: 30,
            recovery: 20,
            impact: None,
        }
    }

    fn cinder_sheet() -> image::RgbaImage {
        let (png, width, height) = SHEETS[index(DragonArt::Cinder)];
        let image::DynamicImage::ImageRgba8(sheet) =
            image::load_from_memory_with_format(png, image::ImageFormat::Png).unwrap()
        else {
            panic!("expected an authored RGBA8 Cinder sheet");
        };
        assert_eq!((width, height), (3072, 1792));
        assert_eq!(sheet.dimensions(), (width, height));
        sheet
    }

    fn cinder_key(sheet: &image::RgbaImage, frame: u16) -> image::RgbaImage {
        let tile = quad(Mat4::IDENTITY, cinder_packet(frame)).expect("authored Cinder frame");
        // On the atlas path Quad::color carries the texture rectangle, not a tint.
        let [x, y, w, h] = tile.color.map(|v| v as u32);
        image::imageops::crop_imm(sheet, x, y, w, h).to_image()
    }

    #[test]
    fn dragon_atlas_cinder_release_and_smoke_follow_recorded_move_frames() {
        let trace = include_str!("../../../sim/tests/move-vectors.jsonl");
        let mut timing = None;
        let mut active = Vec::new();
        for line in trace.lines() {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            let id = row["id"].as_str().unwrap();
            if id == "mv.sp.yosai.0" {
                timing = Some(
                    ["startup", "active", "recovery", "total"]
                        .map(|key| u16::try_from(row[key].as_u64().unwrap()).unwrap()),
                );
            } else if id.starts_with("exec.sp.yosai.0.f") && row["act"].as_bool() == Some(true) {
                active.push(u16::try_from(row["mf"].as_u64().unwrap()).unwrap());
            }
        }
        let d = cinder_packet(0);
        assert_eq!(timing, Some([d.startup, d.active, d.recovery, 62]));
        assert_eq!(active, (13_u16..=42).collect::<Vec<_>>());

        let sheet = cinder_sheet();
        let rightmost = |tile: &image::RgbaImage| {
            tile.enumerate_pixels()
                .filter_map(|(x, _, p)| (p[3] > 5).then_some(x))
                .max()
        };
        for f in 0..=12 {
            assert!(
                rightmost(&cinder_key(&sheet, f)).is_none_or(|x| x < 146),
                "early plume at {f}"
            );
        }
        let mouth_alpha = |tile: &image::RgbaImage| {
            (39..=40)
                .flat_map(|x| (112..=113).map(move |y| tile.get_pixel(x, y)[3]))
                .max()
                .unwrap()
        };
        assert!(
            mouth_alpha(&cinder_key(&sheet, 12)) > 48,
            "missing mouth charge"
        );
        assert!(
            mouth_alpha(&cinder_key(&sheet, 13)) > 48,
            "detached first release"
        );
        for f in [13, 42] {
            assert!(
                rightmost(&cinder_key(&sheet, f)).is_some_and(|x| x >= 320),
                "short plume at {f}"
            );
        }
        let mut silhouettes = std::collections::HashSet::new();
        for f in active {
            let alpha: Vec<_> = cinder_key(&sheet, f).pixels().map(|p| p[3]).collect();
            assert!(
                silhouettes.insert(alpha),
                "repeated active silhouette at {f}"
            );
        }
        // Shutoff leaves authored exhaust after the last active frame, then fades out.
        let tail = [42, 43, 48, 56, 60, 61].map(|f| {
            cinder_key(&sheet, f)
                .pixels()
                .map(|p| u32::from(p[3]))
                .sum::<u32>()
        });
        assert!(
            tail.windows(2).all(|pair| pair[0] > pair[1]),
            "smoke envelopes: {tail:?}"
        );
        assert_eq!(tail[5], 0);
    }

    #[test]
    fn dragon_atlas_cinder_has_soft_alpha_clear_gutters_and_blank_final_cells() {
        let sheet = cinder_sheet();
        for f in 0..61 {
            let tile = cinder_key(&sheet, f);
            let mut partial = false;
            for (x, y, p) in tile.enumerate_pixels() {
                let alpha = p[3];
                partial |= (1..255).contains(&alpha);
                if x == 0 || x + 1 == tile.width() || y == 0 || y + 1 == tile.height() {
                    assert_eq!(alpha, 0, "opaque gutter at frame {f}, ({x}, {y})");
                }
                if alpha == 0 {
                    assert_eq!(p.0, [0; 4], "hidden RGB at frame {f}, ({x}, {y})");
                }
            }
            assert!(partial, "missing soft alpha at frame {f}");
        }
        assert!(cinder_key(&sheet, 61).as_raw().iter().all(|&v| v == 0));
        for f in 62..64 {
            assert!(
                quad(Mat4::IDENTITY, cinder_packet(f)).is_none(),
                "padding frame {f} is not playable"
            );
            let padding =
                image::imageops::crop_imm(&sheet, u32::from(f % 8) * 384, 7 * 224, 384, 224)
                    .to_image();
            assert!(
                padding.as_raw().iter().all(|&v| v == 0),
                "nonclear padding cell {f}"
            );
        }
    }
}
