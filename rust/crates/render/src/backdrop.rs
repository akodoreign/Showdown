//! Native painted stages: authored layers first, calibrated inverse depth as fallback.

use std::{fs, path::Path};

use image::{GrayImage, ImageFormat};

use crate::{assets::TextureImage, gpu::RenderError};

/// Frozen JS `arena.js` flash easing, evaluated once per 60 Hz presentation
/// tick from the POST-step counters (including held ticks). No draw-side clock.
#[derive(Debug, Default)]
pub struct ArenaDim(f64);

impl ArenaDim {
    pub fn advance(&mut self, frozen: bool, ko_slow: bool) {
        let target = if frozen { 0.75 } else if ko_slow { 0.55 } else { 0.0 };
        self.0 += (target - self.0) * (10.0 / 60.0);
    }

    pub fn factor(&self) -> f32 {
        self.0 as f32
    }
}

pub struct PaintedBackdrop {
    pub(crate) paint: TextureImage,
    pub(crate) depth: GrayImage,
    // Portrait bounds are vertical ray slopes, positive upwards.
    pub(crate) slopes: [f32; 2],
    pub(crate) apron: [f32; 2],
}

// js/backdrop.js APRON: [metres skipped, folded band depth], depth tier only.
const APRON: &[(&str, [f32; 2])] = &[("dragon_monastery", [1.6, 2.4])];

fn apron_for_stage(id: &str) -> [f32; 2] {
    APRON.iter().find(|(stage, _)| *stage == id).map_or([0.0, 2.6], |&(_, apron)| apron)
}

mod far_effects;
pub(crate) mod smoothing;
mod layered;
pub use far_effects::FarEffectFrame;
pub use layered::{LayeredBackdrop, StageBackdrop};
pub(crate) use layered::{FarSlot, LayerView, LayeredUniform};

/// The exact shader module passed to wgpu; validated offline by the render tests.
pub const SCENE_SHADER: &str = concat!(include_str!("shaders/scene.wgsl"), "\n",
    include_str!("shaders/companion.wgsl"), "\n",
    include_str!("shaders/backdrop.wgsl"), "\n", include_str!("shaders/layered.wgsl"), "\n",
    include_str!("../../../../assets/stages/tomb_of_iuchiban_gauntlet.wgsl"), "\n",
    include_str!("shaders/kaiu_siege.wgsl"));

struct Calibration {
    slopes: [f32; 2],
    layers: serde_json::Value,
}

impl Calibration {
    fn load(dir: &Path, id: &str) -> Result<Self, RenderError> {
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
        Ok(Self { slopes: [top, bot], layers: table[id]["layers"].clone() })
    }
}

fn load_image(dir: &Path, id: &str, suffix: &str, format: ImageFormat) -> Result<image::DynamicImage, RenderError> {
    let path = dir.join(format!("{id}{suffix}"));
    let file_error = |e: &dyn std::fmt::Display| RenderError(format!("{}: {e}", path.display()));
    let mut reader = image::ImageReader::open(&path).map_err(|e| file_error(&e))?;
    reader.set_format(format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    reader.decode().map_err(|e| file_error(&e))
}

impl PaintedBackdrop {
    /// Load calibrated depth explicitly (also the fallback when layer art fails).
    pub fn load(dir: &Path, id: &str) -> Result<Self, RenderError> {
        Self::from_calibration(dir, id, Calibration::load(dir, id)?.slopes)
    }

    fn from_calibration(dir: &Path, id: &str, slopes: [f32; 2]) -> Result<Self, RenderError> {
        let fail = |e: &dyn std::fmt::Display| RenderError(format!("{id} backdrop: {e}"));
        let depth = load_image(dir, id, "_depth.png", ImageFormat::Png)?.into_luma8();
        let paint = load_image(dir, id, ".webp", ImageFormat::WebP)?.into_rgba8();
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
            slopes,
            apron: apron_for_stage(id),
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

    /// Every installed painted stage: the ten catalog arenas plus the Tomb pilot.
    fn all_stages() -> Vec<&'static str> {
        let mut ids: Vec<&'static str> = crate::arenas::ARENAS.iter().map(|d| d.id).collect();
        ids.push("tomb_of_iuchiban");
        ids
    }

    #[test]
    fn only_dragon_monastery_loads_the_js_apron_override() {
        let stages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages");
        for id in all_stages() {
            let art = PaintedBackdrop::load(&stages, id).unwrap();
            let expected = match id {
                "dragon_monastery" => [1.6, 2.4],
                _ => [0.0, 2.6],
            };
            assert_eq!(art.apron, expected, "{id}");
        }
        assert_eq!(apron_for_stage("unlisted_stage"), [0.0, 2.6]);
    }

    /// CPU witness shared by the per-stage tests: over the depth map's upper
    /// half (scenery only — stone under the fighters is analytically projected),
    /// a 2 m camera translation maps to delta U = 2 / (2 * ref_half_x * folded
    /// depth); near and far scenery must differ or the stage has no usable
    /// parallax range.
    fn pan_response(art: &PaintedBackdrop) -> (u8, u8, f32, f32) {
        let (w, h) = art.depth.dimensions();
        let mut scenery = art.depth.as_raw()[..(w * h / 2) as usize].to_vec();
        scenery.sort_unstable();
        let far = scenery[scenery.len() / 10];
        let near = scenery[scenery.len() * 9 / 10];
        let pan = |sample: u8| {
            let d = 2.0 / (sample as f32 / 255.0).max(0.005);
            let d = d.min(15.0) + (d - 15.0).max(0.0) * 0.12;
            2.0 / (2.0 * 1.32 * d)
        };
        (near, far, pan(near), pan(far))
    }

    #[test]
    fn tomb_depth_has_distinct_pan_response_in_the_scenery() {
        let art = tomb();
        let (near, far, near_u, far_u) = pan_response(&art);
        eprintln!(
            "Tomb scenery 2 m pan: near={near} ({near_u:.4} U), far={far} ({far_u:.4} U)"
        );
        assert!(near_u - far_u > 0.01);
    }

    #[test]
    fn every_installed_stage_depth_has_distinct_pan_response() {
        let stages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages");
        let mut failures = Vec::new();
        for id in all_stages() {
            let art = PaintedBackdrop::load(&stages, id).unwrap_or_else(|e| panic!("{id}: {e}"));
            let (near, far, near_u, far_u) = pan_response(&art);
            eprintln!(
                "{id} scenery 2 m pan: near={near} ({near_u:.4} U), far={far} ({far_u:.4} U)"
            );
            // Monotone order is the portability gate. The rich-range gate
            // (0.01 U) is Tomb's pilot contract; a stage whose authored depth
            // art is nearly uniform degrades to near-static parallax and gets
            // documented rather than fabricated — see rust/docs/stages/.
            if near_u - far_u <= 0.0 {
                failures.push(format!("{id}: no monotone pan response (near {near_u:.4} vs far {far_u:.4} U)"));
            } else if near_u - far_u <= 0.01 {
                eprintln!("{id}: WEAK depth range ({:.4} U over 2 m); painted but near-static parallax", near_u - far_u);
            }
        }
        assert!(failures.is_empty(), "depth parallax regressions:\n{}", failures.join("\n"));
    }

    #[test]
    fn every_installed_stage_loads_an_atomic_painted_set() {
        let stages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages");
        for id in all_stages() {
            let art = PaintedBackdrop::load(&stages, id).unwrap_or_else(|e| panic!("{id}: {e}"));
            let (paint, depth) = art.dimensions();
            assert!(paint[0] >= 1024 && paint[1] >= 512, "{id}: painting too small {paint:?}");
            assert_eq!(
                (paint[0] as u64) * (depth[1] as u64),
                (paint[1] as u64) * (depth[0] as u64),
                "{id}: paint/depth aspect mismatch"
            );
            eprintln!("{id}: paint {paint:?}, depth {depth:?}");
        }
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
                    far_effects: FarEffectFrame::default(),
                    dragons: [None; 2], blood_script: Default::default(),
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

    /// Per-stage GPU witness for the catalog arenas: each painted set must move
    /// scenery when the camera pans AND respond to its depth map more after a
    /// pan than at rest (the Tomb pilot's inverted-depth trick, generalized).
    /// Uses each stage's real diorama bounds — the same pairing the app builds.
    #[test]
    #[ignore = "needs exclusive GPU adapter slot"]
    fn painted_catalog_stages_respond_to_depth_and_pan() {
        let Some(root) = crate::assets::repo_root() else {
            panic!("repo root not found (set ROKUGAN_ROOT)");
        };
        let stages = root.join("assets/stages");
        let mut renderer = Renderer::headless(320, 180).unwrap();
        let camera = |x| Camera {
            eye: Vec3::new(x, 1.7, 9.0),
            target: Vec3::new(x, 1.7, 8.0),
            ..Camera::default()
        };
        let render = |renderer: &mut Renderer, x, arena| {
            renderer
                .render(&FrameScene {
                    camera: camera(x),
                    fighters: &[],
                    arena: Some(arena),
                    environment: Environment::neutral(),
                    time: 0.0,
                    far_effects: FarEffectFrame::default(),
                    dragons: [None; 2], blood_script: Default::default(),
                })
                .unwrap();
            renderer.read_pixels().unwrap().rgba
        };
        let delta = |a: &[u8], b: &[u8]| a[..320 * 60 * 4]
            .iter()
            .zip(b)
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum::<u64>();
        for def in crate::arenas::ARENAS.iter() {
            let diorama = ArenaAsset::load_id(&root, def).unwrap_or_else(|e| panic!("{}: {e}", def.id));
            let mut art = PaintedBackdrop::load(&stages, def.id).unwrap_or_else(|e| panic!("{}: {e}", def.id));
            let original = renderer.add_painted_arena(&diorama, &art);
            for sample in art.depth.as_mut() {
                *sample = 255 - *sample;
            }
            let altered = renderer.add_painted_arena(&diorama, &art);
            let reference = delta(&render(&mut renderer, 0.0, original), &render(&mut renderer, 0.0, altered));
            let translated = delta(&render(&mut renderer, 2.0, original), &render(&mut renderer, 2.0, altered));
            eprintln!(
                "{}: depth-inversion delta rest={reference} pan={translated} (bytes over top third)",
                def.id
            );
            assert!(
                translated > reference,
                "{}: panning must amplify the depth response (rest={reference}, pan={translated})",
                def.id
            );
            assert!(
                translated > 320 * 60,
                "{}: painted pass does not visibly respond to depth when panned ({translated})",
                def.id
            );
        }
    }
}
