//! Joint palettes: the per-fighter `&[Mat4]` skinning matrices the GPU
//! consumes, plus a bind-pose palette and a procedural test pose until the
//! anim unit supplies real poses.
//!
//! A palette entry is `bone_world * inverse_bind` in the fighter's model
//! space (glTF skinning, identity bind matrix) — exactly what
//! [`rokugan_scene::rig::Rig::skin_vertex`] evaluates on the CPU. The model
//! to world placement (position, facing mirror) is a separate transform.

use glam::{Mat4, Quat, Vec3};
use rokugan_scene::rig::Rig;

/// Palette capacity of one GPU palette slot. The Mixamo rigs use 65; the
/// slack leaves room for prop / cloth bones without a layout change.
pub const MAX_JOINTS: usize = 128;
/// Bytes per palette entry (column-major `mat4x4<f32>`).
pub const JOINT_BYTES: u64 = 64;
/// Size of one GPU palette slot (a uniform buffer of `MAX_JOINTS` matrices).
pub const PALETTE_SLOT_BYTES: u64 = MAX_JOINTS as u64 * JOINT_BYTES;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteError(pub String);

impl std::fmt::Display for PaletteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PaletteError {}

/// Bytes uploaded for a palette of `joints` matrices (only the used prefix
/// of the slot is written each frame).
pub fn palette_upload_bytes(joints: usize) -> Result<u64, PaletteError> {
    if joints == 0 {
        return Err(PaletteError("empty joint palette".into()));
    }
    if joints > MAX_JOINTS {
        return Err(PaletteError(format!("palette has {joints} joints; the GPU slot holds {MAX_JOINTS}")));
    }
    Ok(joints as u64 * JOINT_BYTES)
}

/// Validate a palette against a mesh's joint count and flatten it to the
/// column-major f32 layout the shader reads.
pub fn pack_palette(palette: &[Mat4], mesh_joints: usize) -> Result<Vec<f32>, PaletteError> {
    palette_upload_bytes(palette.len())?;
    if palette.len() < mesh_joints {
        return Err(PaletteError(format!("palette has {} joints but the mesh skins {mesh_joints}", palette.len())));
    }
    if let Some(i) = palette.iter().position(|m| !m.is_finite()) {
        return Err(PaletteError(format!("palette joint {i} is not finite")));
    }
    let mut out = Vec::with_capacity(palette.len() * 16);
    for m in palette {
        out.extend_from_slice(&m.to_cols_array());
    }
    Ok(out)
}

/// The rig's current pose as a skinning palette (`world * inverse_bind`).
/// For a freshly loaded rig this is the bind pose (≈ identity matrices).
pub fn rig_palette(rig: &Rig) -> Vec<Mat4> {
    rig.bones.iter().map(|b| b.world * b.inverse_bind).collect()
}

/// Forward kinematics over the rig's bones with per-bone local overrides
/// (rotation delta applied after the rest rotation, translation offset added
/// to the rest translation). Returns the skinning palette.
pub fn pose_palette(rig: &Rig, rot: &[Quat], offset: &[Vec3]) -> Vec<Mat4> {
    let n = rig.bones.len();
    let mut world: Vec<Option<Mat4>> = vec![None; n];
    // Bones are few (65); resolve parents first by repeated sweeps.
    let mut left = n;
    while left > 0 {
        let before = left;
        for i in 0..n {
            if world[i].is_some() {
                continue;
            }
            let base = match rig.bones[i].parent {
                Some(p) => match world[p] {
                    Some(w) => w,
                    None => continue,
                },
                None => rig.bones[i].root_base,
            };
            let l = &rig.bones[i].local;
            let r = l.rotation * rot.get(i).copied().unwrap_or(Quat::IDENTITY);
            let t = l.translation + offset.get(i).copied().unwrap_or(Vec3::ZERO);
            world[i] = Some(base * Mat4::from_scale_rotation_translation(l.scale, r, t));
            left -= 1;
        }
        assert!(left < before, "rig parent chain has a cycle");
    }
    world.into_iter().zip(&rig.bones).map(|(w, b)| w.unwrap() * b.inverse_bind).collect()
}

/// A procedural fighting-guard test pose at time `t` seconds: bent knees,
/// lowered hips, raised guard arms, a little breathing and sway. It exists to
/// exercise the GPU skinning path (every limb chain moves) until the anim
/// unit drives real clips. Rotation axes are derived from the rig's rest
/// directions, so it works on any of the 65-joint Mixamo bodies.
pub fn test_pose(rig: &Rig, t: f32) -> Vec<Mat4> {
    let n = rig.bones.len();
    let mut rot = vec![Quat::IDENTITY; n];
    let mut off = vec![Vec3::ZERO; n];
    let idx = |name: &str| rig.bone_index(name);
    // Rest direction (model space) from a bone to its child.
    let dir = |bone: &str, child: &str| -> Option<Vec3> {
        let (a, b) = (idx(bone)?, idx(child)?);
        (rig.bone_position(b) - rig.bone_position(a)).try_normalize()
    };
    // Rotate a bone so its segment swings toward `toward` by `angle`.
    let swing = |rot: &mut [Quat], bone: &str, child: &str, toward: Vec3, angle: f32| {
        if let (Some(i), Some(d)) = (idx(bone), dir(bone, child)) {
            if let Some(axis) = d.cross(toward).try_normalize() {
                rot[i] *= Quat::from_axis_angle(axis, angle);
            }
        }
    };
    let breathe = (t * 2.4).sin();
    let sway = (t * 1.3).sin();
    let knee = 0.42 + 0.03 * breathe;

    for side in ["Left", "Right"] {
        let s = if side == "Left" { 1.0 } else { -1.0 };
        let (up, leg, foot) = (format!("{side}UpLeg"), format!("{side}Leg"), format!("{side}Foot"));
        // Thigh forward, shin back, foot level again; a slightly wider stance.
        swing(&mut rot, &up, &leg, Vec3::Z, knee);
        swing(&mut rot, &up, &leg, Vec3::X * s, 0.10);
        swing(&mut rot, &leg, &foot, -Vec3::Z, 2.0 * knee);
        if let Some(i) = idx(&foot) {
            rot[i] *= Quat::from_rotation_x(-knee * 0.9);
        }
        let (arm, fore, hand) = (format!("{side}Arm"), format!("{side}ForeArm"), format!("{side}Hand"));
        // Guard: upper arm forward and in, elbow bent ~100 degrees.
        swing(&mut rot, &arm, &fore, Vec3::Z, 0.55 + 0.03 * breathe);
        swing(&mut rot, &arm, &fore, -Vec3::X * s, 0.15);
        swing(&mut rot, &fore, &hand, Vec3::Z, 1.75);
        swing(&mut rot, &fore, &hand, Vec3::Y, 0.25);
    }
    // Lower the hips by the knee bend so the feet stay near the floor.
    if let (Some(h), Some(l), Some(f)) = (idx("Hips"), idx("LeftLeg"), idx("LeftFoot")) {
        let thigh = rig.bones[l].local.translation.length();
        let shin = rig.bones[f].local.translation.length();
        off[h] = Vec3::new(0.02 * sway, -(thigh + shin) * (1.0 - knee.cos()), 0.0);
        rot[h] *= Quat::from_rotation_y(0.05 * sway);
    }
    for (name, pitch, yaw) in [("Spine", 0.06, 0.04 * sway), ("Spine1", 0.03 * breathe, 0.0), ("Spine2", 0.05, -0.03 * sway), ("Head", 0.12, 0.0)] {
        if let Some(i) = idx(name) {
            rot[i] *= Quat::from_rotation_x(pitch) * Quat::from_rotation_y(yaw);
        }
    }
    pose_palette(rig, &rot, &off)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_sizes() {
        assert_eq!(palette_upload_bytes(65).unwrap(), 4160);
        assert_eq!(palette_upload_bytes(MAX_JOINTS).unwrap(), PALETTE_SLOT_BYTES);
        assert_eq!(PALETTE_SLOT_BYTES, 8192);
        assert!(palette_upload_bytes(0).is_err());
        assert!(palette_upload_bytes(MAX_JOINTS + 1).is_err());
    }

    #[test]
    fn pack_checks_counts_and_layout() {
        let mut pal = vec![Mat4::IDENTITY; 65];
        pal[3] = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0));
        let flat = pack_palette(&pal, 65).unwrap();
        assert_eq!(flat.len(), 65 * 16);
        // Column-major: translation lives in floats 12..15 of the matrix.
        assert_eq!(&flat[3 * 16 + 12..3 * 16 + 15], &[1.0, 2.0, 3.0]);
        assert!(pack_palette(&pal[..64], 65).is_err(), "short palette must be rejected");
        pal[7].x_axis.x = f32::NAN;
        assert!(pack_palette(&pal, 65).is_err(), "NaN palette must be rejected");
    }

    fn fixture_rig() -> Option<Rig> {
        let path = crate::assets::repo_root()?.join("art/True3d/natsuko/natsuko_base.glb");
        Rig::load(path).ok()
    }

    #[test]
    fn bind_and_identity_pose_palettes_are_identity() {
        let Some(mut rig) = fixture_rig() else { return };
        rig.size_to_height(1.9);
        assert_eq!(rig.bones.len(), 65);
        for m in rig_palette(&rig).iter().chain(pose_palette(&rig, &[], &[]).iter()) {
            assert!(m.abs_diff_eq(Mat4::IDENTITY, 1e-4), "bind palette entry {m}");
        }
    }

    #[test]
    fn test_pose_moves_limbs_and_keeps_feet_low() {
        let Some(mut rig) = fixture_rig() else { return };
        rig.size_to_height(1.9);
        let pal = test_pose(&rig, 0.0);
        assert_eq!(pal.len(), 65);
        let hand = rig.bone_index("LeftHand").unwrap();
        let foot = rig.bone_index("LeftFoot").unwrap();
        let moved = |i: usize| (pal[i] * rig.bones[i].world).w_axis.truncate();
        let rest = |i: usize| rig.bone_position(i);
        assert!(moved(hand).distance(rest(hand)) > 0.2, "the guard must lift the hand");
        assert!(moved(hand).z > rest(hand).z, "the guard hand comes forward");
        assert!((moved(foot).y - rest(foot).y).abs() < 0.06, "feet stay near the floor: {}", moved(foot).y - rest(foot).y);
    }
}
