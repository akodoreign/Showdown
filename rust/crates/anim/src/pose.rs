//! Pose output types and rig-snapshot evaluation for the animation runtime.
//!
//! [`PoseFrame`] is what [`crate::controller::AnimationController`] hands the
//! renderer (U4): one local TRS per rig bone, in `Rig::bones` order, plus the
//! per-bone skinning matrices (`world · inverse_bind`, the three.js
//! `skeleton.boneMatrix` rows) and the root placement the renderer composes.
//!
//! Coordinate policy (mirrors js/anim/local-motions.js `nativePose` and
//! js/live-fighter.js): bone transforms live in *fighter space* — the arena
//! frame with the fighter at the origin, **not** mirrored and **not** rotated.
//! The renderer places the result with a root node carrying
//! `position = RootPlacement::position`, `scale.x = facing` (the JS mirror,
//! `root.scale.set(f.facing, 1, 1)`) and `rotation.y = yaw` (the presentation
//! yaw `nativePose` bakes in, 1.02 rad; live-fighter.js eases it toward π/2 for
//! lying states). Grounding offsets are pure Y translations, which commute with
//! the mirror and the yaw rotation, so seating computed here stays exact under
//! the renderer's root transform.

use crate::native::{MotionError, rig_scale};
use glam::{Mat4, Quat, Vec3, Vec4};
use rokugan_scene::rig::{Rig, Transform};

/// The presentation yaw `nativePose` sets on the model node under the root
/// (js/anim/local-motions.js:104, `model.rotation.set(0, 1.02, 0)`).
pub const MODEL_YAW: f32 = 1.02;

/// Where and how the renderer hangs [`PoseFrame`] in the arena.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RootPlacement {
    /// Arena position of the fighter's feet-centre (sim `x`, grounded `y`, `z`).
    pub position: Vec3,
    /// Sim facing: the renderer mirrors X with it (`scale.x = facing`).
    pub facing: f32,
    /// Yaw about +Y applied under the root mirror; defaults to [`MODEL_YAW`].
    pub yaw: f32,
}

/// One controller output frame: full-body local pose ready for skinning.
#[derive(Clone, Debug)]
pub struct PoseFrame {
    /// Local TRS per rig bone, parallel to `Rig::bones` (65 entries on the
    /// fighter bodies). Bones a clip does not animate keep their bind rest.
    pub bones: Vec<Transform>,
    /// `world · inverse_bind` per bone in fighter space — exactly the matrices
    /// three.js feeds the GPU skeleton. The renderer multiplies by its root
    /// world matrix (position/mirror/yaw) before use, like the JS does.
    pub skinning: Vec<Mat4>,
    /// Root placement for the renderer (see the module docs).
    pub root: RootPlacement,
    /// Manifest folder of the selected clip source; `"-"` when no clip was
    /// available (rest pose / documented gap hold).
    pub clip: String,
}

impl PoseFrame {
    /// Every component finite. Tests drive this over whole match runs.
    pub fn is_finite(&self) -> bool {
        let ok_t = |v: &Vec3| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
        let ok_q = |q: &Quat| q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite();
        self.bones.iter().all(|b| ok_t(&b.translation) && ok_q(&b.rotation) && ok_t(&b.scale))
            && self.skinning.iter().all(|m| m.to_cols_array().iter().all(|x| x.is_finite()))
            && ok_t(&self.root.position)
    }

    /// Write the local TRS into a live rig and refresh its world matrices.
    /// Convenience for the renderer's single-rig path; `skinning`/`skin_matrices`
    /// agree with what this leaves behind (fighter space, pre-root).
    pub fn apply(&self, rig: &mut Rig) {
        assert_eq!(self.bones.len(), rig.bones.len(), "PoseFrame::apply bone count");
        for (b, t) in rig.bones.iter_mut().zip(&self.bones) {
            b.local = *t;
        }
        rig.update_world();
    }

    /// `world · inverse_bind` per bone from an already-applied rig.
    pub fn skin_matrices(rig: &Rig) -> Vec<Mat4> {
        rig.bones.iter().map(|b| b.world * b.inverse_bind).collect()
    }
}

/// Quaternion blend with three.js `slerpFlat` semantics (see
/// [`crate::track::slerp_flat`]) plus an antipodal guard: shortest arc via a
/// conjugate flip, nlerp fallback on near-parallel inputs, always normalized.
pub fn blend_quat(a: Quat, b: Quat, t: f64) -> Quat {
    let mut b = b;
    if a.dot(b) < 0.0 {
        b = b * -1.0;
    }
    if t <= 0.0 {
        return a.normalize();
    }
    if t >= 1.0 {
        return b.normalize();
    }
    let dot = (a.x as f64 * b.x as f64 + a.y as f64 * b.y as f64 + a.z as f64 * b.z as f64 + a.w as f64 * b.w as f64).clamp(-1.0, 1.0);
    // Near-parallel (or exactly antipodal after the flip cannot happen): lerp
    // and renormalize — the nlerp branch of the task's slerp/nlerp policy.
    if dot.abs() > 0.9995 {
        let q = Quat::from_xyzw(
            a.x + (b.x - a.x) * t as f32,
            a.y + (b.y - a.y) * t as f32,
            a.z + (b.z - a.z) * t as f32,
            a.w + (b.w - a.w) * t as f32,
        );
        return q.normalize();
    }
    let theta = dot.acos();
    let (s0, s1) = (((1.0 - t) * theta).sin() / theta.sin(), (t * theta).sin() / theta.sin());
    Quat::from_xyzw(
        ((a.x as f64) * s0 + (b.x as f64) * s1) as f32,
        ((a.y as f64) * s0 + (b.y as f64) * s1) as f32,
        ((a.z as f64) * s0 + (b.z as f64) * s1) as f32,
        ((a.w as f64) * s0 + (b.w as f64) * s1) as f32,
    )
    .normalize()
}

/// Component-wise TRS blend (lerp translation/scale, [`blend_quat`] rotation).
pub fn blend_transform(a: &Transform, b: &Transform, t: f64) -> Transform {
    Transform {
        translation: a.translation.lerp(b.translation, t as f32),
        rotation: blend_quat(a.rotation, b.rotation, t),
        scale: a.scale.lerp(b.scale, t as f32),
    }
}

/// A read-only copy of everything the controller needs from a [`Rig`]: rest
/// locals, bone hierarchy maths and the geometry subsets used for foot probes.
/// Built once per fighter at [`crate::controller::AnimationController::bind`];
/// pose evaluation never touches the renderer's rig.
pub struct RigSnapshot {
    pub bone_count: usize,
    /// Canonical bone name -> index.
    pub index: Vec<(String, usize)>,
    parent: Vec<Option<usize>>,
    root_base: Vec<Mat4>,
    inverse_bind: Vec<Mat4>,
    /// Bind-pose local transforms (what a clip does not animate keeps).
    pub rest: Vec<Transform>,
    /// Depth order for world composition (parents before children), exactly
    /// the sequence `Rig::update_world` walks.
    order: Vec<usize>,
    /// `bounds().min.y` — the bind-pose floor (geometry space == rig space).
    pub floor: f32,
    /// `|LeftLeg.local.translation| + |LeftFoot.local.translation|` on the
    /// bound (already roster-scaled) rig: the numerator of the JS rig scale.
    leg_len_sum: f64,
    // Geometry subsets for grounding probes.
    positions: Vec<Vec3>,
    joints: Vec<[u16; 4]>,
    weights: Vec<Vec4>,
    /// Sole vertices (native-motion probe rules, see [`RigSnapshot::new`]).
    pub foot_probes: Vec<usize>,
    // Built only when this rig first receives a grounded hit.
    impact_probes: std::sync::OnceLock<Vec<usize>>,
    /// Stride-subsampled whole-body vertex subset standing in for the JS
    /// `supportSurface` set on body-supported clips.
    pub body_probes: Vec<usize>,
    /// Upper-body bone mask for overlay compositing (humanoid-playback.js:843):
    /// canonical names matching `^(Spine|Neck|Head|(Left|Right)(Shoulder|Arm|ForeArm|Hand))`.
    /// Canonical names are unprefixed here, so the JS regex is prefix semantics.
    pub upper_mask: Vec<bool>,
}

impl RigSnapshot {
    /// Copy the rig into controller-side evaluation data and build the probe
    /// sets with the exact `nativePose` rules (js/anim/local-motions.js:88-99):
    /// every 5th bind vertex at or below `floor + 0.11 · legLength` carrying
    /// more than half its weight on `/Foot|ToeBase/` bones. The JS threshold
    /// is `0.11 · record.bindLegLength · binding.scale`; because the rig scale
    /// is `legLenSum / bindLegLength`, the product cancels and the threshold
    /// depends only on the bound rig — computed once here.
    pub fn new(rig: &Rig) -> Result<RigSnapshot, MotionError> {
        let n = rig.bones.len();
        if n == 0 {
            return Err(MotionError("snapshot: empty rig".into()));
        }
        let leg = |canonical: &str| -> f64 {
            let v = rig.bone(canonical).map(|b| b.local.translation).unwrap_or(Vec3::ZERO);
            (v.x as f64 * v.x as f64 + v.y as f64 * v.y as f64 + v.z as f64 * v.z as f64).sqrt()
        };
        let leg_len_sum = leg("LeftLeg") + leg("LeftFoot");
        // Sanity gate through the parity-checked scale helper (also validates
        // finiteness/positivity), matching native-motion.js:9-11.
        let lp = rig.bone("LeftLeg").map(|b| b.local.translation).unwrap_or(Vec3::ZERO);
        let fp = rig.bone("LeftFoot").map(|b| b.local.translation).unwrap_or(Vec3::ZERO);
        let _ = rig_scale([lp.x as f64, lp.y as f64, lp.z as f64], [fp.x as f64, fp.y as f64, fp.z as f64], 1.0)?;

        // Depth order (stable, parents first) — mirrors Rig's private order.
        let depth = |mut i: usize| {
            let mut d = 0usize;
            while let Some(p) = rig.bones[i].parent {
                i = p;
                d += 1;
            }
            d
        };
        let mut pairs: Vec<(usize, usize)> = (0..n).map(|i| (depth(i), i)).collect();
        pairs.sort();
        let order: Vec<usize> = pairs.into_iter().map(|(_, i)| i).collect();

        let canonical: Vec<(String, usize)> = rig.bones.iter().enumerate().map(|(i, b)| (b.canonical.clone(), i)).collect();
        // Probe thresholds.
        let floor = rig.bounds().min.y;
        let limit = floor + 0.11 * leg_len_sum as f32;
        let is_foot_bone = |i: usize| {
            let name = &rig.bones[i].canonical;
            name.contains("Foot") || name.contains("ToeBase")
        };
        let mut foot_probes = Vec::new();
        let count = rig.geometry.positions.len();
        let mut i = 0usize;
        while i < count {
            let p = rig.geometry.positions[i];
            if p.y <= limit {
                let mut w = 0.0f32;
                for (j, &joint) in rig.geometry.joints[i].iter().enumerate() {
                    if (joint as usize) < n && is_foot_bone(joint as usize) {
                        w += rig.geometry.weights[i][j];
                    }
                }
                if w > 0.5 {
                    foot_probes.push(i);
                }
            }
            i += 5;
        }
        // Body probes: the JS uses impact-recovery's `supportSurface` plus a
        // stride-subsampled union (humanoid-playback.js:577-584). We do not
        // port supportSurface; a uniform ~1/5000 subsample of the whole mesh
        // is the documented approximation (upgrades to exact surfaces later).
        let stride = (count / 5000).max(1);
        let body_probes: Vec<usize> = (0..count).step_by(stride).collect();
        // Upper-body overlay mask, humanoid-playback.js:843 verbatim (prefix
        // semantics on the canonical names).
        let upper_mask = rig.bones.iter().map(|b| crate::native::is_upper_body(&b.canonical)).collect();

        Ok(RigSnapshot {
            bone_count: n,
            index: canonical,
            parent: rig.bones.iter().map(|b| b.parent).collect(),
            root_base: rig.bones.iter().map(|b| b.root_base).collect(),
            inverse_bind: rig.bones.iter().map(|b| b.inverse_bind).collect(),
            rest: rig.bones.iter().map(|b| b.local).collect(),
            order,
            floor,
            leg_len_sum,
            positions: rig.geometry.positions.clone(),
            joints: rig.geometry.joints.clone(),
            weights: rig.geometry.weights.clone(),
            foot_probes,
            impact_probes: std::sync::OnceLock::new(),
            body_probes,
            upper_mask,
        })
    }

    pub fn bone_index(&self, canonical: &str) -> Option<usize> {
        self.index.iter().find(|(n, _)| n == canonical).map(|(_, i)| *i)
    }

    /// `impact-recovery.js::supportSurface`: 26 bind extrema per dominant
    /// skin joint, not the role record's foot flags or a whole-mesh scan/tick.
    pub(crate) fn impact_probes(&self) -> &[usize] {
        self.impact_probes.get_or_init(|| {
            let mut rays = Vec::with_capacity(26);
            for x in -1..=1 { for y in -1..=1 { for z in -1..=1 {
                if (x,y,z) != (0,0,0) { rays.push(Vec3::new(x as f32,y as f32,z as f32)); }
            }}}
            let mut bins = vec![[(-f32::INFINITY,usize::MAX);26];self.bone_count];
            for i in (0..self.positions.len()).step_by((self.positions.len()/65_000).max(1)) {
                let w=self.weights[i]; let mut best=0;
                for j in 1..4 { if w[j]>w[best] { best=j; } }
                let Some(bin)=bins.get_mut(self.joints[i][best] as usize) else { continue; };
                for (v,ray) in bin.iter_mut().zip(&rays) {
                    let dot=self.positions[i].dot(*ray); if dot>v.0 { *v=(dot,i); }
                }
            }
            let mut result:Vec<_>=bins.into_iter().flatten().filter_map(|(_,i)|(i!=usize::MAX).then_some(i)).collect();
            result.sort_unstable(); result.dedup(); result
        })
    }

    /// Partition the existing impact hull once when fitting a rig's supine pose.
    /// Region order: trunk, head, left/right heel, left/right forearm/hand.
    pub(crate) fn rest_regions(&self) -> [Vec<usize>; 6] {
        let top = self.positions.iter().map(|p| p.y).fold(self.floor, f32::max);
        let mut result: [Vec<usize>; 6] = Default::default();
        for &v in self.impact_probes() {
            let weights = self.weights[v];
            let best = (1..4).fold(0, |a,b| if weights[b]>weights[a] { b } else { a });
            let Some((name, _)) = self.index.get(self.joints[v][best] as usize) else { continue };
            let right = usize::from(!name.starts_with("Left"));
            let region = if name == "Hips" || name.contains("Spine") { 0 }
                else if name.contains("Head") { 1 }
                else if (name.contains("Leg") || name.contains("Foot") || name.contains("Toe")) && self.positions[v].y < self.floor + 0.08*(top-self.floor) { 2+right }
                else if name.contains("ForeArm") || name.contains("Hand") { 4+right }
                else { continue };
            result[region].push(v);
        }
        result
    }

    /// Fighter-space orientation of the parent basis for a driven joint.
    pub(crate) fn pose_parent_rotation(&self, locals: &[Transform], mut i: usize) -> Quat {
        let mut rotation = Quat::IDENTITY;
        while let Some(parent) = self.parent[i] {
            rotation = locals[parent].rotation * rotation;
            i = parent;
        }
        let (_, root, _) = self.root_base[i].to_scale_rotation_translation();
        (root * rotation).normalize()
    }

    /// Compose world matrices from local transforms exactly like
    /// `Rig::update_world`: `world[i] = (parent.world | root_base[i]) · local`.
    pub fn compose_worlds(&self, locals: &[Transform], out: &mut [Mat4]) {
        debug_assert_eq!(locals.len(), self.bone_count);
        for k in 0..self.order.len() {
            let i = self.order[k];
            let base = match self.parent[i] {
                Some(p) => out[p],
                None => self.root_base[i],
            };
            out[i] = base * locals[i].to_mat4();
        }
    }

    /// The rig scale for a clip baked with `bind_leg_length` (native-motion.js:9-10).
    pub fn clip_scale(&self, bind_leg_length: f64) -> f64 {
        self.leg_len_sum / bind_leg_length
    }

    /// Skinning matrices (`world · inverse_bind`, fighter space) for a local pose.
    pub fn skin_from(&self, locals: &[Transform]) -> Vec<Mat4> {
        let mut worlds = vec![Mat4::IDENTITY; self.bone_count];
        self.compose_worlds(locals, &mut worlds);
        worlds.iter().zip(&self.inverse_bind).map(|(w, ib)| *w * *ib).collect()
    }

    /// Lowest skinned Y over `probes` for the given local pose, with the root
    /// placement at the origin (grounding works in pure Y offsets). Returns
    /// `None` when the probe set is empty.
    pub fn skinned_min_y(&self, locals: &[Transform], probes: &[usize]) -> Option<f32> {
        let mut worlds = vec![Mat4::IDENTITY; self.bone_count];
        self.compose_worlds(locals, &mut worlds);
        let mats: Vec<Mat4> = worlds.iter().zip(&self.inverse_bind).map(|(w, ib)| *w * *ib).collect();
        let mut low = f32::INFINITY;
        for &v in probes {
            let p = self.positions[v];
            let js = self.joints[v];
            let ws = self.weights[v];
            let mut acc = Vec3::ZERO;
            for j in 0..4 {
                let w = ws[j];
                if w == 0.0 {
                    continue;
                }
                let m = mats.get(js[j] as usize).copied().unwrap_or(Mat4::IDENTITY);
                acc += m.transform_point3(p) * w;
            }
            low = low.min(acc.y);
        }
        if low.is_finite() {
            Some(low)
        } else {
            None
        }
    }

    /// Skinned Y of a single vertex under a local pose (test/debug helper).
    pub fn skinned_y(&self, locals: &[Transform], v: usize) -> Option<f32> {
        self.skinned_min_y(locals, &[v])
    }
}
