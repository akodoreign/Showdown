//! A calibrated panoramic painting and its linear inverse-depth image.

use std::{fs, path::Path};

use image::{GrayImage, ImageFormat};

use crate::{assets::TextureImage, gpu::RenderError};

pub struct PaintedBackdrop {
    pub(crate) paint: TextureImage,
    pub(crate) depth: GrayImage,
    // Portrait bounds are vertical ray slopes, positive upwards.
    pub(crate) slopes: [f32; 2],
}

impl PaintedBackdrop {
    /// Load the atomic paint/depth/calibration set; callers retain their diorama on error.
    pub fn load(dir: &Path, id: &str) -> Result<Self, RenderError> {
        let fail = |e: &dyn std::fmt::Display| RenderError(format!("{id} backdrop: {e}"));
        let metadata = dir.join("stages.json");
        let json =
            fs::read(&metadata).map_err(|e| RenderError(format!("{}: {e}", metadata.display())))?;
        let table: serde_json::Value = serde_json::from_slice(&json).map_err(|e| fail(&e))?;
        let slope = |name| {
            table[id][name]
                .as_f64()
                .map(|v| v as f32)
                .filter(|v| v.is_finite())
        };
        let (Some(top), Some(bot)) = (slope("top"), slope("bot")) else {
            return Err(fail(&"missing calibrated top/bottom slopes"));
        };
        if !(0.05..=2.0).contains(&top) || !(-2.0..=-0.05).contains(&bot) {
            return Err(fail(&"invalid calibrated top/bottom slopes"));
        }
        let load = |suffix, format| {
            let path = dir.join(format!("{id}{suffix}"));
            let file_error =
                |e: &dyn std::fmt::Display| RenderError(format!("{}: {e}", path.display()));
            let mut reader = image::ImageReader::open(&path).map_err(|e| file_error(&e))?;
            reader.set_format(format);
            // Limit decoded dimensions before allocation; also within baseline GPU limits.
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            reader.limits(limits);
            reader
                .decode()
                .map_err(|e| RenderError(format!("{}: {e}", path.display())))
        };
        let depth = load("_depth.png", ImageFormat::Png)?.into_luma8();
        let paint = load(".webp", ImageFormat::WebP)?.into_rgba8();
        let (w, h) = paint.dimensions();
        let (dw, dh) = depth.dimensions();
        if dw < 2 || dh < 2 || w * dh != h * dw {
            return Err(fail(&"paint/depth aspect mismatch"));
        }
        let (lo, hi) = depth
            .as_raw()
            .iter()
            .fold((255, 0), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        if lo == hi {
            return Err(fail(&"constant depth image"));
        }
        Ok(Self {
            paint: TextureImage {
                width: w,
                height: h,
                rgba: paint.into_raw(),
            },
            depth,
            slopes: [top, bot],
        })
    }

    pub fn dimensions(&self) -> ([u32; 2], [u32; 2]) {
        (
            [self.paint.width, self.paint.height],
            [self.depth.width(), self.depth.height()],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArenaAsset, Camera, Environment, FrameScene, Renderer};
    use glam::Vec3;

    fn tomb() -> PaintedBackdrop {
        let stages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages");
        PaintedBackdrop::load(&stages, "tomb_of_iuchiban").unwrap()
    }

    #[test]
    fn tomb_depth_has_distinct_pan_response_in_the_scenery() {
        let art = tomb();
        let (w, h) = art.depth.dimensions();
        // Compare the 10th/90th percentile over the upper half only. Stone
        // under the fighters is analytically projected, not scenery parallax.
        let mut scenery = art.depth.as_raw()[..(w * h / 2) as usize].to_vec();
        scenery.sort_unstable();
        let far = scenery[scenery.len() / 10];
        let near = scenery[scenery.len() * 9 / 10];
        // CPU witness for horizontal rays: a 2 m camera translation maps to
        // delta U = 2 / (2 * ref_half_x * ref_depth) on the sampled surface.
        let pan = |sample: u8| {
            let d = 2.0 / (sample as f32 / 255.0).max(0.005);
            let d = d.min(15.0) + (d - 15.0).max(0.0) * 0.12;
            2.0 / (2.0 * 1.32 * d)
        };
        eprintln!(
            "Tomb scenery 2 m pan: near={near} ({:.4} U), far={far} ({:.4} U)",
            pan(near),
            pan(far)
        );
        assert!(pan(near) - pan(far) > 0.01);
    }

    #[test]
    #[ignore = "needs exclusive GPU adapter slot"]
    fn painted_pass_responds_to_depth_when_camera_pans() {
        let mut art = tomb();
        let mut renderer = Renderer::headless(320, 180).unwrap();
        // Only the depth changes between these two arena handles.
        let diorama = ArenaAsset {
            id: "painted-parallax-test".into(),
            min: Vec3::new(-14.0, 0.0, -7.0),
            max: Vec3::new(14.0, 12.0, 8.0),
            floor: Some(0.0),
            submeshes: Vec::new(),
        };
        let original = renderer.add_painted_arena(&diorama, &art);
        for sample in art.depth.as_mut() {
            *sample = 255 - *sample;
        }
        let altered = renderer.add_painted_arena(&diorama, &art);
        let camera = |x| Camera {
            eye: Vec3::new(x, 1.7, 9.0),
            target: Vec3::new(x, 1.7, 8.0),
            ..Camera::default()
        };
        let mut render = |x, arena| {
            renderer
                .render(&FrameScene {
                    camera: camera(x),
                    fighters: &[],
                    arena: Some(arena),
                    environment: Environment::neutral(),
                    time: 0.0,
                })
                .unwrap();
            renderer.read_pixels().unwrap().rgba
        };
        let delta = |x| {
            let a = render(x, original);
            let b = render(x, altered);
            // Average over the top third; exclude the projected floor.
            a[..320 * 60 * 4]
                .iter()
                .zip(b)
                .map(|(a, b)| a.abs_diff(b) as u64)
                .sum::<u64>()
        };
        let mut delta = delta;
        let reference = delta(0.0);
        let translated = delta(2.0);
        assert!(reference < 320 * 60 * 2, "reference difference={reference}");
        assert!(translated > 320 * 60 * 4, "panned difference={translated}");
    }
}
