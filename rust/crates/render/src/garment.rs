//! Secondary presentation state for one equipped shoulder fall.
use glam::{Mat4, Vec3};

use crate::assets::SkinVertex;

#[derive(Clone, Copy, Debug)]
pub struct GarmentFallVertex {
    pub(crate) index: usize,
    pub(crate) modes: [Vec3; 5],
}

#[derive(Clone, Debug, Default)]
pub struct FallState {
    offset: Vec3,
    speed: Vec3,
    last: Option<(f64, bool, Vec3)>,
}

impl FallState {
    pub fn offset(&self) -> Vec3 {
        self.offset
    }

    /// Match `fitFall`'s phase-frame spring, including hitstop, facing flips
    /// and the suppression of impulses from phase reseats and teleports.
    pub fn update(&mut self, tick: f64, mirrored: bool, model: Mat4, neck: Vec3, height: f32) {
        let now = model.transform_point3(neck);
        if let Some((frame, face, last)) = self.last {
            if tick == frame && mirrored == face {
                return;
            }
            let delta = model.inverse().transform_vector3(now - last) / height;
            if mirrored != face || tick < frame || delta.length_squared() > 0.18 * 0.18 {
                self.offset = Vec3::ZERO;
                self.speed = Vec3::ZERO;
            } else {
                self.speed = self.speed * 0.77 - self.offset * 0.15 - delta * 5.8;
                self.offset = (self.offset + self.speed).clamp_length_max(1.0);
            }
        }
        self.last = Some((tick, mirrored, now));
    }
}

fn influences(offset: Vec3) -> [f32; 5] {
    [
        offset.x.max(0.0),
        (-offset.x).max(0.0),
        offset.z.max(0.0),
        (-offset.z).max(0.0),
        offset.y.abs(),
    ]
}

/// Update only morphable positions on a copy of a skinned material batch.
/// The neutral source is immutable; the renderer uses this result in both
/// main and shadow passes. Normals are not morphed in the reference either.
pub fn apply_fall(
    base: &[SkinVertex],
    fall: &[GarmentFallVertex],
    offset: Vec3,
    out: &mut [SkinVertex],
) {
    let w = influences(offset);
    for v in fall {
        let p = v
            .modes
            .iter()
            .zip(w)
            .fold(Vec3::from_array(base[v.index].position), |p, (d, w)| {
                p + *d * w
            });
        out[v.index].position = p.to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neck_impulses_match_the_frozen_js_shoulders() {
        // Actual v0.91.2 Breakwater morph influences sampled from the native JS
        // visual, with a known actor translation, duplicate tick and reset.
        let mat = Mat4::from_rotation_y(1.02);
        let mut fall = FallState::default();
        let cases = [
            (150., 0.0, 0.0, [0., 0., 0., 0., 0.]),
            (151., 0.028, 0.0, [0., 0.044_616_602, 0., 0.072_641_65, 0.]),
            (152., 0.028, 0.04, [0.031_494_886, 0., 0., 0.181_417_48, 0.]),
            (152., 0.09, 0.07, [0.031_494_886, 0., 0., 0.181_417_48, 0.]),
            (153., 0.028, 0.04, [0.085_376_5, 0., 0., 0.237_962_25, 0.]),
            (154., 0.52, 0.04, [0., 0., 0., 0., 0.]),
            (155., 0.52, 0.04, [0., 0., 0., 0., 0.]),
            (1., 0.52, 0.04, [0., 0., 0., 0., 0.]),
        ];
        let neck =
            mat.inverse()
                .transform_point3(Vec3::new(0.038_509_7, 1.539_479_5, 0.027_877_875));
        for (tick, x, z, want) in cases {
            fall.update(
                tick,
                false,
                Mat4::from_translation(Vec3::new(x, 0.0, z)) * mat,
                neck,
                1.905,
            );
            let got = influences(fall.offset());
            assert!(
                got.iter().zip(want).all(|(a, b)| (a - b).abs() < 2e-6),
                "tick {tick}: {got:?} != {want:?}"
            );
        }
    }

    #[test]
    fn facing_vertical_lift_and_clamp_are_deterministic() {
        let mut right = FallState::default();
        let mut left = FallState::default();
        for (tick, p) in [
            (0., Vec3::ZERO),
            (1., Vec3::new(0.14, 0.07, 0.02)),
            (2., Vec3::new(0.28, 0.14, 0.04)),
        ] {
            right.update(tick, false, Mat4::from_translation(p), Vec3::ZERO, 1.0);
            let reflection = Vec3::new(-1.0, 1.0, 1.0);
            left.update(
                tick,
                true,
                Mat4::from_translation(p * reflection) * Mat4::from_scale(reflection),
                Vec3::ZERO,
                1.0,
            );
            assert_eq!(right.offset(), left.offset());
        }
        assert!((right.offset().length() - 1.0).abs() < 1e-6);
        assert!(influences(right.offset())[4] > 0.0);
        // The JS reset on a flip still applies if the phase frame is held.
        right.update(2., true, Mat4::IDENTITY, Vec3::ZERO, 1.0);
        assert_eq!(right.offset(), Vec3::ZERO);
        right.update(
            3.,
            true,
            Mat4::from_translation(Vec3::Y * 0.05),
            Vec3::ZERO,
            1.0,
        );
        assert!(right.offset().y < 0.0);
        right.update(2., true, Mat4::IDENTITY, Vec3::ZERO, 1.0);
        assert_eq!(right.offset(), Vec3::ZERO);
    }
}
