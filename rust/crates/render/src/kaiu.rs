//! Plate-space mounting for the authored, rigid climbing GLB. The camera
//! tracks the painted middle layer rather than moving the hand on the fight floor.
use glam::{Mat4, Vec3};

pub const MESH: &str = "art/setpieces/meshes/setpiece_oni_hand_climb_00001_.glb";
pub const LENGTH: u16 = 36 + 18 + 90 + 48;
// Both gaps stay at y=421 on the 1971x798 authored middle mask.
pub(crate) const LEDGE: f32 = 1.0 - 421.0 / 798.0;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandFrame {
    pub age: u16,
    pub right: bool,
}
impl HandFrame {
    pub(crate) fn anchor(self) -> f32 {
        if self.right { 0.615 } else { 0.390 }
    }
    /// Local lift, curl and dust age (negative outside the contact puff).
    pub(crate) fn pose(self) -> [f32; 3] {
        let t = f32::from(self.age);
        let sink = ((t - 144.0) / 48.0).clamp(0.0, 1.0);
        let rise = 1.0 - (1.0 - (t / 36.0).min(1.0)).powi(2);
        let ease = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let curl = ease((t - 36.0) / 18.0) * (1.0 - ease((t - 144.0) / 18.0));
        [
            rise - sink * sink,
            curl,
            if (54..84).contains(&self.age) {
                (t - 54.0) / 30.0
            } else {
                -1.0
            },
        ]
    }
    pub(crate) fn projection(self, [hx, hy, middle, _]: [f32; 4], center: f32) -> Mat4 {
        Mat4::from_translation(Vec3::new(
            (self.anchor() - 0.5 - middle) / hx,
            (LEDGE - center) / hy,
            0.5,
        )) * Mat4::from_scale(Vec3::new(0.046 / hx, (0.046 * 1971.0 / 798.0) / hy, 0.12))
    }
}
/// A mount with the iron cuff pointing away and below the ledge. Rows are
/// horizontal / up / toward the near face, in source glTF coordinates.
pub(crate) fn mount() -> Mat4 {
    let front = Vec3::new(0.0, -1.0, 2.4).normalize();
    let right = Vec3::X;
    let up = front.cross(right);
    Mat4::from_cols(
        right.extend(0.),
        up.extend(0.),
        front.extend(0.),
        glam::Vec4::W,
    )
    .transpose()
}
// Bend the proximal wrist down the hidden far face. Distal fingers are
// unchanged here; the vertex shader opens them for the reach.
pub(crate) fn mounted(m: Mat4, p: Vec3) -> Vec3 {
    let mut q = m.transform_point3(p);
    q.y -= 2.0 * (p.y - 0.04).max(0.0);
    q.z -= (p.y - 0.15).max(0.0);
    q
}
#[cfg(test)]
#[test]
fn contact_beats_and_cuff_clearance() {
    let f = |age| HandFrame { age, right: false }.pose();
    assert_eq!(f(0), [0., 0., -1.]);
    assert_eq!(f(36), [1., 0., -1.]);
    assert_eq!(f(54), [1., 1., 0.]);
    assert_eq!(f(143), [1., 1., -1.]);
    assert!(f(168)[0] < 1. && f(168)[1] == 0.);
    assert_eq!(f(LENGTH), [0., 0., -1.]);
    let mesh = crate::assets::RigidAsset::load(&crate::repo_root().unwrap().join(MESH)).unwrap();
    let m = mount();
    let mut cuff = 0;
    for s in mesh.surfaces() {
        for v in s.vertices {
            let p = Vec3::from_array(v.position);
            if p.y > 0.48 {
                cuff += 1;
                let q = mounted(m, p);
                assert!(q.y < 0.03 && q.z + 0.26 < 0.34);
            }
        }
    }
    assert!(cuff > 100);
}
