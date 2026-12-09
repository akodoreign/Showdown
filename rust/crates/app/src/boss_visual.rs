//! Story-only render body. The live roster controller still selects and samples
//! its usual motion bank; transfer the sampled joint rotations onto the patron's
//! own proportions. Unmapped casts get presentation-only gesture envelopes.
use glam::{Mat4, Quat, Vec3};
use rokugan_anim::pose::PoseFrame;
use rokugan_render::{assets::FighterAsset, gpu::FighterId, skin::pose_palette};
use rokugan_sim::fighter::{Fighter, State};

pub(crate) struct TrueFormBody {
    pub asset: FighterAsset,
    pub handle: Option<FighterId>,
    pub skinning: Vec<Mat4>,
    pub transform: Mat4,
}

impl TrueFormBody {
    pub fn new(asset: FighterAsset, handle: Option<FighterId>) -> Self {
        Self {
            asset,
            handle,
            skinning: Vec::new(),
            transform: Mat4::IDENTITY,
        }
    }

    pub fn pose(
        &mut self,
        f: &Fighter,
        donor: Option<(&FighterAsset, &PoseFrame)>,
        gap: bool,
        time: f32,
    ) {
        let rig = &self.asset.rig;
        let mut rot = vec![Quat::IDENTITY; rig.bones.len()];
        let mut offset = vec![Vec3::ZERO; rot.len()];
        let sampled = donor.filter(|(_, p)| p.clip != "-" && p.is_finite());
        if let Some((source, p)) = sampled {
            // A source skin matrix's rotation is its model-space deviation from
            // bind. Divide out the parent's deviation and express the result in
            // the target's local axes (no copied translations or bind matrices).
            let deltas: Vec<_> = rig
                .bones
                .iter()
                .map(|b| {
                    source
                        .rig
                        .bone_index(&b.canonical)
                        .and_then(|i| p.skinning.get(i))
                        .map_or(Quat::IDENTITY, |m| {
                            m.to_scale_rotation_translation().1.normalize()
                        })
                })
                .collect();
            for (i, b) in rig.bones.iter().enumerate() {
                let bind = b.world.to_scale_rotation_translation().1;
                let parent = b.parent.map_or(Quat::IDENTITY, |p| deltas[p]);
                rot[i] = (bind.inverse() * parent.inverse() * deltas[i] * bind).normalize();
            }
            if let (Some(i), Some(j)) = (rig.bone_index("Hips"), source.rig.bone_index("Hips")) {
                let hip = source.rig.bone_position(j);
                let displacement = p.skinning[j].transform_point3(hip) - hip;
                offset[i] = rig.bones[i]
                    .root_base
                    .inverse()
                    .transform_vector3(displacement)
                    * (self.asset.height / source.height);
            }
        }
        let mut add = |name, q: Quat| {
            if let Some(i) = rig.bone_index(name) {
                let bind = rig.bones[i].world.to_scale_rotation_translation().1;
                rot[i] = (rot[i] * bind.inverse() * q * bind).normalize();
            }
        };
        let mut yaw = None;
        if sampled.is_none() {
            let breath = (time * 2.5).sin() * 0.05;
            add("LeftArm", Quat::from_rotation_z(-1.14 + breath));
            add("RightArm", Quat::from_rotation_z(1.14 + breath));
            add("LeftForeArm", Quat::from_rotation_y(-0.22));
            add("RightForeArm", Quat::from_rotation_y(0.27));
            add("Spine1", Quat::from_rotation_z(breath * 0.35));
            let stride = if f.state == State::Walk {
                (time * 11.0).sin() * 0.28
            } else {
                0.0
            };
            let crouch = if f.state == State::Crouch { 0.48 } else { 0.10 };
            if matches!(f.state, State::Down | State::Knockdown) && f.grounded() {
                add("Hips", Quat::from_rotation_x(1.38));
                yaw = Some(std::f32::consts::FRAC_PI_2);
            }
            for (thigh, leg, swing) in [
                ("LeftUpLeg", "LeftLeg", stride),
                ("RightUpLeg", "RightLeg", -stride),
            ] {
                add(thigh, Quat::from_rotation_x(-crouch + swing));
                add(leg, Quat::from_rotation_x(crouch * 1.5));
            }
        }
        if (sampled.is_none() || gap)
            && f.state == State::Attack
            && let Some(m) = &f.move_
        {
            let rise = (f.mf / m.startup.max(1.0)).clamp(0.0, 1.0) as f32;
            let fade = (1.0 - (f.mf - m.startup - m.active).max(0.0) / m.recovery.max(1.0))
                .clamp(0.0, 1.0) as f32;
            let e = rise * rise * (3.0 - 2.0 * rise) * fade * fade * (3.0 - 2.0 * fade);
            match m.name {
                "box_of_faces" => {
                    add("LeftArm", Quat::from_rotation_z(1.58 * e));
                    add("RightArm", Quat::from_rotation_z(-1.58 * e));
                    add("Head", Quat::from_rotation_x(-0.27 * e));
                }
                "blood_script" => {
                    add("Spine2", Quat::from_rotation_x(0.36 * e));
                    add(
                        "RightArm",
                        Quat::from_rotation_z(-0.82 * e) * Quat::from_rotation_y(0.93 * e),
                    );
                }
                _ => {
                    add("Spine1", Quat::from_rotation_y(-0.26 * e));
                    add(
                        "RightArm",
                        Quat::from_rotation_z(-0.96 * e) * Quat::from_rotation_y(0.88 * e),
                    );
                    add("RightForeArm", Quat::from_rotation_y(0.39 * e));
                }
            }
        }
        self.skinning = pose_palette(rig, &rot, &offset);
        // Seat the visible pose, not the donor's soles. This can also seat a
        // prone robe. The sim alone supplies the height of a jump/launch.
        let floor = self
            .asset
            .vertices
            .iter()
            .map(|v| self.skin_position(v).y)
            .fold(f32::INFINITY, f32::min);
        let mut position = donor.map_or(Vec3::new(f.x as f32, 0.0, f.z as f32), |(_, p)| {
            p.root.position
        });
        position.y = f.y as f32 - floor;
        self.transform = self.asset.placement_from_anim_root(
            position,
            f.facing as f32,
            yaw.or_else(|| donor.map(|(_, p)| p.root.yaw))
                .unwrap_or(rokugan_render::assets::STANDING_MODEL_YAW),
        );
    }

    pub(crate) fn skin_position(&self, v: &rokugan_render::assets::SkinVertex) -> Vec3 {
        let p = Vec3::from_array(v.position);
        v.joints
            .iter()
            .zip(v.weights)
            .filter(|&(_, w)| w > 0.0)
            .map(|(&j, w)| self.skinning[j as usize].transform_point3(p) * w)
            .sum()
    }
}
