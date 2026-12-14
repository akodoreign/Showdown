//! Authored middle mask over a far plate; both move rigidly with independent follow factors.
use super::{Calibration, PaintedBackdrop, RenderError, TextureImage, load_image};
use image::ImageFormat;
use std::path::Path;

pub enum StageBackdrop {
    Layered(LayeredBackdrop),
    Depth {
        art: PaintedBackdrop,
        layer_error: RenderError,
    },
}

impl StageBackdrop {
    /// Resolve only painted modes. On total failure the caller keeps its diorama.
    /// No still or depth map is opened when the two layers are usable.
    pub fn load(dir: &Path, id: &str) -> Result<Self, RenderError> {
        let calibration = Calibration::load(dir, id)?;
        match LayeredBackdrop::load(dir, id, &calibration) {
            Ok(art) => Ok(Self::Layered(art)),
            Err(layer_error) => {
                match PaintedBackdrop::from_calibration(dir, id, calibration.slopes) {
                    Ok(art) => Ok(Self::Depth { art, layer_error }),
                    Err(depth_error) => Err(RenderError(format!(
                        "layers: {layer_error}; calibrated depth: {depth_error}"
                    ))),
                }
            }
        }
    }
}

pub struct LayeredBackdrop {
    pub(crate) middle: TextureImage,
    pub(crate) far: TextureImage,
    pub(crate) slopes: [f32; 2],
    pub(crate) center: f32,
    pub(crate) floor: f32,
    pub(crate) project_floor: bool,
    pub(crate) preserve_night: bool,
    pub(crate) far_slot: FarSlot,
    pub(crate) view: LayerView,
}

/// Stable selectors for the far-color hook in layered.wgsl.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FarSlot {
    Plain = 0,
    Tomb = 1,
    Kaiu = 2,
}

/// The layered bind-group payload, matching `LayeredFrame` in layered.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct LayeredUniform {
    pub view: [f32; 4],
    pub style: [f32; 4],
    pub slopes: [f32; 4],
    pub bounds: [f32; 4],
    pub effect: super::far_effects::FarEffectUniform,
}

#[derive(Clone, Copy)]
pub(crate) struct LayerView {
    art_aspect: f32,
    middle_follow: f32,
    far_follow: f32,
}

impl LayerView {
    pub(crate) fn for_camera(self, aspect: f32, eye_x: f32) -> [f32; 4] {
        let half_y = 0.43_f32.min(0.37 * self.art_aspect / aspect);
        let half_x = half_y * aspect / self.art_aspect;
        let available = (0.495 - half_x) / self.middle_follow;
        let scroll = (eye_x * half_y / (4.094 * self.art_aspect)).clamp(-available, available);
        [
            half_x,
            half_y,
            scroll * self.middle_follow,
            scroll * self.far_follow,
        ]
    }
}

impl LayeredBackdrop {
    fn load(dir: &Path, id: &str, cal: &Calibration) -> Result<Self, RenderError> {
        let err = |s: &str| RenderError(format!("{id} layers: {s}"));
        let value = |name: &str| {
            cal.layers[name]
                .as_f64()
                .map(|n| n as f32)
                .filter(|n| (0.0..=1.0).contains(n))
                .ok_or_else(|| err(&format!("invalid {name}")))
        };
        let center = value("center")?;
        let floor = value("floor")?;
        let middle_follow = value("middleFollow")?;
        let far_follow = value("farFollow")?;
        if middle_follow <= 0.0 || far_follow > middle_follow || floor <= 0.004 || floor >= center {
            return Err(err("invalid follow factors or floor band"));
        }
        let project_floor = cal
            .layers
            .get("projectFloor")
            .map(|p| p.as_bool().ok_or_else(|| err("invalid projectFloor")))
            .transpose()?
            .unwrap_or(true);
        let plate = |suffix| -> Result<TextureImage, RenderError> {
            let img = load_image(dir, id, suffix, ImageFormat::WebP)?.into_rgba8();
            Ok(TextureImage {
                width: img.width(),
                height: img.height(),
                rgba: img.into_raw(),
            })
        };
        let middle = plate("_middle.webp")?;
        let far = plate("_far.webp")?;
        if middle.width < 2
            || middle.height < 2
            || (middle.width, middle.height) != (far.width, far.height)
        {
            return Err(err("middle/far dimension mismatch"));
        }
        let mut alpha = middle.rgba[3..].iter().step_by(4);
        if !alpha.clone().any(|&a| a < 255) || !alpha.any(|&a| a > 0) {
            return Err(err("middle alpha mask does not expose both plates"));
        }
        let view = LayerView {
            art_aspect: middle.width as f32 / middle.height as f32,
            middle_follow,
            far_follow,
        };
        let far_slot = match id {
            "tomb_of_iuchiban" => FarSlot::Tomb,
            "kaiu_wall" => FarSlot::Kaiu,
            _ => FarSlot::Plain,
        };
        Ok(Self {
            middle,
            far,
            slopes: cal.slopes,
            center,
            floor,
            project_floor,
            view,
            far_slot,
            preserve_night: matches!(id, "kaiu_wall" | "scorpion_rooftops"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_follow_uses_js_overscan_at_any_aspect() {
        let view = LayerView {
            art_aspect: 2.5,
            middle_follow: 0.45,
            far_follow: 0.12,
        };
        for aspect in [0.6, 16.0 / 9.0, 4.0] {
            let [hx, hy, m, f] = view.for_camera(aspect, 2.0);
            assert!((hx / hy - aspect / 2.5).abs() < 1e-6);
            assert!(hy <= 0.43 && hx <= 0.370001);
            assert!((m - 2.0 * hy * 0.45 / (4.094 * 2.5)).abs() < 1e-6);
            assert!((f / m - 0.12 / 0.45).abs() < 1e-6);
            assert_eq!(view.for_camera(aspect, 0.0), [hx, hy, 0.0, 0.0]);
            for sign in [-1.0, 1.0] {
                let [_, _, m, f] = view.for_camera(aspect, sign * 1e5);
                assert!((hx + m * sign - 0.495).abs() < 1e-6 && f.abs() < m.abs());
            }
        }
    }

    #[test]
    #[ignore = "requires exclusive GPU adapter; compare follow factors at rest and in pan"]
    fn layered_gpu_witness_independent_middle_and_far_follow() {
        use crate::{ArenaAsset, Camera, Environment, FrameScene, Renderer};
        use glam::Vec3;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages");
        let StageBackdrop::Layered(mut art) = StageBackdrop::load(&dir, "kakita_garden").unwrap()
        else {
            panic!("layers missing")
        };
        let bounds = ArenaAsset {
            id: "layer-test".into(),
            min: Vec3::new(-14., 0., -7.),
            max: Vec3::new(14., 12., 8.),
            floor: Some(0.),
            submeshes: vec![],
        };
        let mut renderer = Renderer::headless(320, 180).unwrap();
        let original = renderer.add_layered_arena(&bounds, &art);
        let view = art.view;
        art.view.far_follow = 0.0;
        let fixed_far = renderer.add_layered_arena(&bounds, &art);
        art.view = view;
        art.view.middle_follow *= 0.5;
        let slower_middle = renderer.add_layered_arena(&bounds, &art);
        let mut render = |x, arena| {
            let camera = Camera {
                eye: Vec3::new(x, 1.7, 9.),
                target: Vec3::new(x, 1.7, 8.),
                ..Camera::default()
            };
            renderer
                .render(&FrameScene {
                    camera,
                    fighters: &[],
                    arena: Some(arena),
                    environment: Environment::neutral(),
                    time: 0.,
                    far_effects: Default::default(),
                    dragons: [None; 2], blood_script: Default::default(),
                })
                .unwrap();
            renderer.read_pixels().unwrap().rgba
        };
        for x in [0.0, 2.0] {
            let reference = render(x, original);
            for (label, handle) in [("far", fixed_far), ("middle", slower_middle)] {
                let other = render(x, handle);
                let delta: u64 = reference[..320 * 90 * 4]
                    .iter()
                    .zip(other)
                    .map(|(a, b)| a.abs_diff(b) as u64)
                    .sum();
                if x == 0.0 {
                    assert_eq!(delta, 0, "{label} at rest");
                } else {
                    assert!(
                        delta > 320 * 90,
                        "{label} changed only {delta} bytes of intensity under pan"
                    );
                }
            }
        }
    }

    #[test]
    fn catalog_and_tomb_have_valid_layer_pairs_and_floor_policy() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages");
        for id in crate::arenas::ARENAS
            .iter()
            .map(|d| d.id)
            .chain(["tomb_of_iuchiban"])
        {
            let StageBackdrop::Layered(a) = StageBackdrop::load(&dir, id).unwrap() else {
                panic!("{id}: depth fallback")
            };
            assert_eq!(
                a.project_floor,
                !matches!(id, "kaiu_wall" | "scorpion_rooftops")
            );
            assert_eq!(a.far_slot, match id {
                "tomb_of_iuchiban" => FarSlot::Tomb,
                "kaiu_wall" => FarSlot::Kaiu,
                _ => FarSlot::Plain,
            });
            assert!(a.middle.width >= 1024 && a.middle.height >= 512, "{id}");
            assert!(a.view.far_follow < a.view.middle_follow);
            // A valid alpha channel alone does not prove the game crop contains
            // an opening. Probe both surfaces in screen space at rest and in pan.
            for eye in [0.0, 2.0] {
                let [hx, hy, scroll, _] = a.view.for_camera(16.0 / 9.0, eye);
                let mut visible = [false; 2];
                for row in 0..90 {
                    for col in 0..160 {
                        let u = 0.5 + ((col as f32 + 0.5) / 80.0 - 1.0) * hx + scroll;
                        let v = 1.0 - a.center + ((row as f32 + 0.5) / 45.0 - 1.0) * hy;
                        let x = (u * a.middle.width as f32) as usize;
                        let y = (v * a.middle.height as f32) as usize;
                        let alpha = a.middle.rgba[4 * (y * a.middle.width as usize + x) + 3];
                        visible[0] |= alpha < 16;
                        visible[1] |= alpha > 239;
                    }
                }
                assert_eq!(visible, [true, true], "{id} x={eye}: crop lost one plate");
            }
        }
    }
}
