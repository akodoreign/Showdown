//! Display-only second pass after *both* current skeletons have been sampled.
use super::*;
use glam::Quat;
use rokugan_anim::controller::{HitRole, smoothstep};
use rokugan_sim::fighter::State;
#[derive(Clone, Copy)]
pub(super) struct HeadHit {
    hp: f64,
    role: HitRole,
    sf: f64,
    ticks: f64,
    side: f32,
    heavy: bool,
}
impl MatchRuntime {
    fn hit_joint(&self, slot: usize, name: &str) -> Option<Mat4> {
        let p = self.poses[slot].as_ref()?;
        let asset = self.assets[slot].as_ref()?;
        let i = asset.rig.bone_index(name)?;
        Some(
            asset.placement_from_anim_root(p.root.position, p.root.facing, p.root.yaw)
                * p.skinning[i]
                * asset.rig.bones[i].inverse_bind.inverse(),
        )
    }
    pub(super) fn apply_head_hits(&mut self) {
        for i in 0..2 {
            let f = &self.m.f[i];
            let role = f.visual_hit_role;
            if f.state != State::Hitstun
                || !f.grounded()
                || f.hp <= 0.
                || role == HitRole::Low
                || (role == HitRole::Standing && f.def.id == "yasurugi")
                || self.m.phase != "fight"
            {
                self.head_hits[i] = None;
                continue;
            }
            if self.head_hits[i].is_none_or(|h| h.hp != f.hp || h.role != role || f.sf < h.sf) {
                // A scripted state with no impact is not a cue. An active normal has its
                // incoming limb on this tick. Do not use a random side for unrelated projectiles.
                if f.flash <= 0. && f.hit_shake <= 0. {
                    continue;
                }
                let other = &self.m.f[1 - i];
                let (Some(chest), Some(hip)) =
                    (self.hit_joint(i, "Spine2"), self.hit_joint(i, "Hips"))
                else {
                    continue;
                };
                let rig = &self.assets[i].as_ref().unwrap().rig;
                let (Some(n), Some(h)) = (rig.bone("Neck"), rig.bone("Hips")) else {
                    continue;
                };
                let point = hip.transform_point3(
                    (h.inverse_bind * n.inverse_bind.inverse())
                        .w_axis
                        .truncate(),
                );
                let mut source = Vec3::new(other.x as f32, point.y, other.z as f32);
                if let Some(m) = other
                    .move_
                    .as_ref()
                    .filter(|m| other.state == State::Attack && m.normal)
                    && (other.z - f.z).abs() < 0.12
                {
                    let pair = if m.kick {
                        ["LeftFoot", "RightFoot"]
                    } else {
                        ["LeftHand", "RightHand"]
                    };
                    if let [Some(l), Some(r)] =
                        pair.map(|n| self.hit_joint(1 - i, n).map(|q| q.w_axis.truncate()))
                    {
                        source.z = if l.distance_squared(point) < r.distance_squared(point) {
                            l.z
                        } else {
                            r.z
                        };
                    }
                }
                let dir = chest
                    .inverse()
                    .transform_vector3(source - point)
                    .normalize_or_zero();
                self.head_hits[i] = Some(HeadHit {
                    hp: f.hp,
                    role,
                    sf: f.sf,
                    ticks: f.stun + f.sf,
                    side: (dir.x * 1.6).clamp(-1., 1.),
                    heavy: role == HitRole::Side || f.hit_shake > 6.,
                });
            }
            let h = self.head_hits[i].as_mut().unwrap();
            h.sf = f.sf;
            let end = (h.ticks - 1.).min(18.);
            if end < 2. || f.sf >= end {
                continue;
            }
            let peak = (end * 0.4).min(3.);
            let w = ((0.4 + 0.6 * smoothstep(f.sf, 0., peak))
                * (1. - smoothstep(f.sf, peak, end))
                * if h.heavy { 1. } else { 0.62 }) as f32;
            let (Some(p), Some(c)) = (&mut self.poses[i], &self.ctrls[i]) else {
                continue;
            };
            let snap = c.snapshot().unwrap();
            let (Some(n), Some(head)) = (snap.bone_index("Neck"), snap.bone_index("Head")) else {
                continue;
            };
            let y = (p.bones[n].rotation * p.bones[head].rotation * Vec3::Z).y;
            let lift = 1. - smoothstep(y as f64, 0.38, 0.73) as f32;
            let delta = Quat::from_rotation_y(-11f32.to_radians() * w * h.side)
                * Quat::from_rotation_x(-8f32.to_radians() * w * lift)
                * Quat::from_rotation_z(5f32.to_radians() * w * h.side);
            p.bones[n].rotation = (delta * p.bones[n].rotation).normalize();
            p.skinning = snap.skin_from(&p.bones);
        }
    }
}
