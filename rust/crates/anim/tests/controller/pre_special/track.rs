//! three r160 keyframe tracks: `KeyframeTrack` storage + `Interpolant.evaluate`
//! (vendor/three.module.js:41738-), `LinearInterpolant` (:42103-42133) and
//! `QuaternionLinearInterpolant` (:42639-42663) over `Quaternion.slerpFlat`
//! (:3228-3305).

/// Track value type (`json.type`; the motion pack uses only these two).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackKind {
    /// `VectorKeyframeTrack` — 3 components, component-wise lerp.
    Vector,
    /// `QuaternionKeyframeTrack` — 4 components, `slerpFlat`.
    Quaternion,
}

impl TrackKind {
    pub fn stride(self) -> usize {
        match self {
            TrackKind::Vector => 3,
            TrackKind::Quaternion => 4,
        }
    }
}

/// One keyframe track. `times`/`values` are f32 exactly like three's
/// `Float32Array` buffers (`convertArray(values, Float32Array)`).
#[derive(Clone, Debug)]
pub struct Track {
    /// `"Bone.property"`, e.g. `"Hips.position"`.
    pub name: String,
    pub kind: TrackKind,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
}

impl Track {
    pub fn stride(&self) -> usize {
        self.kind.stride()
    }

    /// `interpolant.evaluate(t)` into `out` (length = stride). three's cached
    /// linear scan + binary search always lands on the interval
    /// `times[i1-1] <= t < times[i1]`; before the first key it copies key 0,
    /// at/after the last key it copies the last key. NaN `t` falls through
    /// every comparison to the last key (the forward scan's `!(t < t1)`).
    pub fn evaluate(&self, t: f64, out: &mut [f32]) {
        let s = self.stride();
        assert_eq!(out.len(), s, "{}: result buffer size", self.name);
        let pp = &self.times;
        let n = pp.len();
        // three: `if (!(t < t1))` scans forward; NaN and t >= last -> last key.
        if !(t < pp[n - 1] as f64) {
            out.copy_from_slice(&self.values[(n - 1) * s..n * s]);
            return;
        }
        if t < pp[0] as f64 {
            out.copy_from_slice(&self.values[0..s]);
            return;
        }
        // first i1 with t < pp[i1] (exists: t < pp[n-1]); i1 >= 1.
        let (mut lo, mut hi) = (0usize, n - 1);
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if t < pp[mid] as f64 {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        let i1 = lo;
        let (t0, t1) = (pp[i1 - 1] as f64, pp[i1] as f64);
        match self.kind {
            TrackKind::Vector => {
                // LinearInterpolant.interpolate_
                let weight1 = (t - t0) / (t1 - t0);
                let weight0 = 1.0 - weight1;
                let (o0, o1) = ((i1 - 1) * s, i1 * s);
                for i in 0..s {
                    out[i] = (self.values[o0 + i] as f64 * weight0 + self.values[o1 + i] as f64 * weight1) as f32;
                }
            }
            TrackKind::Quaternion => {
                let alpha = (t - t0) / (t1 - t0);
                let q = slerp_flat(&self.values[(i1 - 1) * 4..i1 * 4], &self.values[i1 * 4..(i1 + 1) * 4], alpha);
                for i in 0..4 {
                    out[i] = q[i] as f32;
                }
            }
        }
    }
}

/// `Quaternion.slerpFlat` (three.module.js:3228-3305), f64 arithmetic over
/// f32 inputs. Returns the f64 result the JS writes into the f32 buffer.
pub fn slerp_flat(src0: &[f32], src1: &[f32], t: f64) -> [f64; 4] {
    let (mut x0, mut y0, mut z0, mut w0) = (src0[0] as f64, src0[1] as f64, src0[2] as f64, src0[3] as f64);
    let (x1, y1, z1, w1) = (src1[0] as f64, src1[1] as f64, src1[2] as f64, src1[3] as f64);
    if t == 0.0 {
        return [x0, y0, z0, w0];
    }
    if t == 1.0 {
        return [x1, y1, z1, w1];
    }
    let mut t = t;
    if w0 != w1 || x0 != x1 || y0 != y1 || z0 != z1 {
        let mut s = 1.0 - t;
        let cos = x0 * x1 + y0 * y1 + z0 * z1 + w0 * w1;
        let dir = if cos >= 0.0 { 1.0 } else { -1.0 };
        let sqr_sin = 1.0 - cos * cos;
        // Skip the slerp for tiny steps (Number.EPSILON).
        if sqr_sin > f64::EPSILON {
            let sin = sqr_sin.sqrt();
            let len = libm::atan2(sin, cos * dir);
            s = libm::sin(s * len) / sin;
            t = libm::sin(t * len) / sin;
        }
        let t_dir = t * dir;
        x0 = x0 * s + x1 * t_dir;
        y0 = y0 * s + y1 * t_dir;
        z0 = z0 * s + z1 * t_dir;
        w0 = w0 * s + w1 * t_dir;
        // Normalize in case we just did a lerp.
        if s == 1.0 - t {
            let f = 1.0 / (x0 * x0 + y0 * y0 + z0 * z0 + w0 * w0).sqrt();
            x0 *= f;
            y0 *= f;
            z0 *= f;
            w0 *= f;
        }
    }
    [x0, y0, z0, w0]
}
