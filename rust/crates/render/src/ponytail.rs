//! Frozen JS Chihaya portrait flow, evaluated on the finished display pose.
use crate::assets::SkinVertex;
use glam::{DQuat, DVec3, Mat3, Mat4, Vec3};

#[cfg(test)]
mod tests;

/// Sized bind matrices used to recover the JS world-space spring drivers.
#[derive(Clone, Copy, Debug)]
pub struct PonytailRig {
    pub(crate) head: usize,
    pub(crate) chest: usize,
    pub(crate) lower: usize,
    pub(crate) head_bind: Mat4,
    pub(crate) chest_bind: Mat4,
    pub(crate) scale: f32,
}

#[derive(Default)]
pub struct PonytailState {
    previous: Option<(f64, DVec3, DVec3)>, // match time, head anchor, chest-relative head +Z
    lag: DVec3,
    velocity: DVec3,
    palette: Vec<Mat4>,
}

impl PonytailState {
    /// `base` is the final rig palette, `model` is the actual draw placement.
    /// Append three CPU-only transforms (chest/lower/lag in sized holder
    /// space). The skeleton prefix stays byte-identical to the posed body.
    pub fn update(&mut self, rig: PonytailRig, time: f64, model: Mat4, base: &[Mat4]) {
        let duplicate = self.previous.is_some_and(|(last, _, _)| time == last);
        let frame = if duplicate {
            let at = self.palette.len() - 3;
            [self.palette[at], self.palette[at + 1], self.palette[at + 2]]
        } else {
            let head = model * base[rig.head] * rig.head_bind;
            let chest = model * base[rig.chest] * rig.chest_bind;
            let holder = model * base[rig.head];
            let chest_q = three_rotation(chest, true);
            let to_chest = chest_q.conjugate();
            let dir = rotate(to_chest, rotate(three_rotation(head, true), DVec3::Z));
            let anchor = head.w_axis.truncate().as_dvec3();
            if let Some((last, p, old_dir)) = self.previous
                && time > last
                && time - last <= 0.125
                && anchor.distance_squared(p) <= 0.36
            {
                let dt = time - last;
                let d = rotate(to_chest, anchor - p);
                self.velocity.x -= (4.6 * (dir.x - old_dir.x) + 1.8 * d.x).clamp(-0.7, 0.7);
                self.velocity.z -= (2.8 * (dir.z - old_dir.z) + 1.8 * d.z).clamp(-0.65, 0.65);
                self.velocity = (self.velocity - 92.0 * dt * self.lag) * (-9.0 * dt).exp();
                self.lag = (self.lag + dt * self.velocity).clamp_length_max(0.032);
            } else {
                self.lag = DVec3::ZERO;
                self.velocity = DVec3::ZERO;
            }
            self.previous = Some((time, anchor, dir));

            // Three's extractRotation(holder), unlike getWorldQuaternion,
            // does not remove the facing reflection before making a quaternion.
            let to_holder = three_rotation(holder, false).conjugate();
            let d = rotate(to_holder, rotate(chest_q, self.lag)).as_vec3() * rig.scale;
            let inv_head = base[rig.head].inverse();
            [
                inv_head * base[rig.chest],
                inv_head * base[rig.lower],
                Mat4::from_translation(d),
            ]
        };
        self.palette.clear();
        self.palette.extend_from_slice(base);
        self.palette.extend_from_slice(&frame);
    }

    /// A caller that hasn't supplied a matching final pose gets stock skinning.
    pub fn draw_palette<'a>(&'a self, base: &'a [Mat4]) -> &'a [Mat4] {
        if self.palette.len() == base.len() + 3 && self.palette[..base.len()] == *base {
            &self.palette
        } else {
            base
        }
    }
}

// vendor/three.module.js: Matrix4.decompose uses a signed X scale, whereas
// Matrix4.extractRotation uses column lengths. Preserve its trace/diagonal
// branches here: the latter can produce a non-unit quaternion on facing -1.
fn three_rotation(m: Mat4, signed_x: bool) -> DQuat {
    let x = m.x_axis.truncate().as_dvec3().normalize()
        * if signed_x && m.determinant() < 0.0 {
            -1.0
        } else {
            1.0
        };
    let y = m.y_axis.truncate().as_dvec3().normalize();
    let z = m.z_axis.truncate().as_dvec3().normalize();
    let trace = x.x + y.y + z.z;
    if trace > 0.0 {
        let s = 0.5 / (trace + 1.0).sqrt();
        DQuat::from_xyzw((y.z - z.y) * s, (z.x - x.z) * s, (x.y - y.x) * s, 0.25 / s)
    } else if x.x > y.y && x.x > z.z {
        let s = 2.0 * (1.0 + x.x - y.y - z.z).sqrt();
        DQuat::from_xyzw(0.25 * s, (y.x + x.y) / s, (z.x + x.z) / s, (y.z - z.y) / s)
    } else if y.y > z.z {
        let s = 2.0 * (1.0 + y.y - x.x - z.z).sqrt();
        DQuat::from_xyzw((y.x + x.y) / s, 0.25 * s, (z.y + y.z) / s, (z.x - x.z) / s)
    } else {
        let s = 2.0 * (1.0 + z.z - x.x - y.y).sqrt();
        DQuat::from_xyzw((z.x + x.z) / s, (z.y + y.z) / s, 0.25 * s, (x.y - y.x) / s)
    }
}

fn rotate(q: DQuat, v: DVec3) -> DVec3 {
    let u = DVec3::new(q.x, q.y, q.z);
    let t = 2.0 * u.cross(v);
    v + q.w * t + u.cross(t)
}

/// Sparse vertex mode in the original rigid material batch.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VertexMode {
    pub(crate) index: usize,
    weights: Vec3,
}

impl VertexMode {
    pub(crate) fn new(index: usize, authored_y: f32) -> Self {
        let y = f64::from(authored_y) - 0.745;
        let smooth = |v: f64, end: f64| {
            let x = (v / end).clamp(0.0, 1.0);
            (x * x * (3.0 - 2.0 * x)) as f32
        };
        Self {
            index,
            weights: Vec3::new(
                smooth(0.765 - y, 0.215),
                smooth(0.48 - y, 0.25),
                smooth(0.63 - y, 0.38),
            ),
        }
    }
}

pub(crate) struct Deform {
    chest: Mat4,
    lower: Mat4,
    lag: Vec3,
    chest_normal: Mat3,
    lower_normal: Mat3,
    pre_skin_normal: Mat3,
}

impl Deform {
    pub(crate) fn from_packet(head: Mat4, [chest, lower, lag]: [Mat4; 3]) -> Self {
        let normal = |m| Mat3::from_mat4(m).inverse().transpose();
        let inv_head = Mat3::from_mat4(head).inverse();
        Self {
            chest,
            lower,
            lag: lag.w_axis.truncate(),
            chest_normal: normal(chest),
            lower_normal: normal(lower),
            // The unchanged stock vertex shader applies Head's linear matrix,
            // while Three applies the holder normal matrix. Compensate here.
            pre_skin_normal: inv_head * inv_head.transpose(),
        }
    }

    pub(crate) fn write(&self, rest: &[SkinVertex], modes: &[VertexMode], out: &mut [SkinVertex]) {
        for &VertexMode { index, weights } in modes {
            let src = rest[index];
            let p = Vec3::from_array(src.position);
            let n = Vec3::from_array(src.normal);
            let c = self.chest.transform_point3(p);
            let l = self.lower.transform_point3(p);
            out[index].position =
                (p.lerp(c.lerp(l, weights.y), weights.x) + self.lag * weights.z).to_array();
            let c = self.chest_normal * n;
            let l = self.lower_normal * n;
            out[index].normal = (self.pre_skin_normal
                * n.lerp(c.lerp(l, weights.y), weights.x).normalize_or_zero())
            .to_array();
        }
    }
}
