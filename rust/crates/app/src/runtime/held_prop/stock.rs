//! Additional stock props driven by the final pose, never by a second simulation.
use super::*;
use rokugan_sim::matchsim::Projectile;

pub(super) const SCIMITAR: &str = "art/True3d/tamotsu/weapons/tamotsu_scimitar.glb";
const ARROW_NOCK: Vec3 = Vec3::new(0., -0.14, 0.);

// JS tamotsu-visual.js normalizes the off-pivot scimitar before seating it
// like a blade. Keep the GLB unchanged, including for the dropped copy.
pub(super) fn source_transform(path: &str) -> Mat4 {
    if path != SCIMITAR {
        return Mat4::IDENTITY;
    }
    let raw_grip = Vec3::new(0.580_110_9, 0.598_701_5, 0.022_705_49);
    let raw_axis = Vec3::new(-0.535_535_8, -0.843_433_44, 0.042_677_81).normalize();
    let rotation = Quat::from_rotation_arc(raw_axis, Vec3::Y);
    let scale = 0.34 * 1.5;
    Mat4::from_scale_rotation_translation(
        Vec3::splat(scale),
        rotation,
        rotation * (-raw_grip * scale),
    )
}

#[derive(Clone, Copy)]
pub(super) struct Palm(Socket, Socket);
impl Palm {
    pub(super) fn wrist(self, body: &FighterInstance<'_>) -> Option<Mat4> {
        self.0.at(body)
    }
    pub(super) fn new(a: &FighterAsset, left: bool) -> Option<Self> {
        let (hand, knuckle) = if left {
            ("LeftHand", "LeftHandMiddle1")
        } else {
            ("RightHand", "RightHandMiddle1")
        };
        Some(Self(Socket::new(a, hand)?, Socket::new(a, knuckle)?))
    }

    pub(super) fn at(self, body: &FighterInstance<'_>, u: f32) -> Option<Vec3> {
        Some(
            self.0
                .at(body)?
                .w_axis
                .truncate()
                .lerp(self.1.at(body)?.w_axis.truncate(), u),
        )
    }
}

#[derive(Default)]
pub(super) struct Extras {
    pub(super) offhand: Option<Attachment>,
    pub(super) quiver: Option<Attachment>,
    pub(super) bow: Option<Bow>,
    flight: Option<(FighterId, &'static str)>,
}

pub(super) struct Attachment(FighterId, Socket);
impl Attachment {
    pub(super) fn draw<'a>(&self, body: &FighterInstance<'a>, out: &mut Vec<FighterInstance<'a>>) {
        if let Some(m) = self.1.at(body) {
            out.push(rigid(self.0, body.transform * m, body.tint));
        }
    }
}

impl Extras {
    pub(super) fn load(
        id: &str,
        a: &FighterAsset,
        mut get: impl FnMut(&str) -> Option<FighterId>,
    ) -> Self {
        let mut extra = Self::default();
        let scale = a.bind_scale();
        match id {
            "gendo" => {
                extra.offhand = get("jitte")
                    .zip(palm_grip(a, true, scale).ok())
                    .map(|(handle, socket)| Attachment(handle, socket));
            }
            "mitsue" => extra.flight = get("shuriken").map(|h| (h, "shuriken")),
            "tamotsu" => {
                let yumi = get("yumi");
                let arrow = get("arrow");
                let quiver = get("quiver");
                extra.bow =
                    yumi.zip(Palm::new(a, true).zip(Palm::new(a, false)))
                        .map(|(handle, palms)| Bow {
                            handle,
                            palms,
                            arrow,
                        });
                extra.flight = arrow.map(|h| (h, "arrow"));
                extra.quiver = quiver.zip(Socket::new(a, "Spine2")).map(|(h, mut spine)| {
                    spine.1 *= Mat4::from_scale_rotation_translation(
                        Vec3::splat(scale),
                        Quat::from_rotation_z(-0.45),
                        Vec3::new(0.09, -0.04, -0.155) * scale,
                    );
                    Attachment(h, spine)
                });
            }
            _ => {}
        }
        extra
    }

    pub(super) fn flight<'a>(
        &self,
        p: &Projectile,
        scale: f32,
        out: &mut Vec<FighterInstance<'a>>,
    ) {
        let Some((handle, kind)) = self.flight.filter(|(_, kind)| *kind == p.kind) else {
            return;
        };
        let origin = Vec3::new(p.x as f32, p.y as f32, p.z as f32 + 0.3);
        let facing = if p.vx < 0. { -1. } else { 1. };
        let pose = if kind == "arrow" {
            let scale = scale * 1.4;
            Mat4::from_translation(origin)
                * Mat4::from_scale(Vec3::new(facing, 1., 1.))
                * Mat4::from_scale_rotation_translation(
                    Vec3::splat(scale),
                    Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
                    Vec3::X * (-0.30 * scale),
                )
        } else {
            // Only the drawable spins. No render-frame state or mutable mesh.
            Mat4::from_scale_rotation_translation(
                Vec3::new(facing, 1., 1.) * scale,
                Quat::from_rotation_z((72. - p.life) as f32 * 0.44),
                origin,
            )
        };
        out.push(rigid(handle, pose, Vec3::ONE));
    }
}

pub(super) struct Bow {
    handle: FighterId,
    palms: (Palm, Palm),
    arrow: Option<FighterId>,
}

impl Bow {
    pub(super) fn draw<'a>(
        &self,
        f: &Fighter,
        body: &FighterInstance<'a>,
        scale: f32,
        out: &mut Vec<FighterInstance<'a>>,
    ) -> Option<()> {
        let shot = f
            .move_
            .as_ref()
            .filter(|m| m.def.is_some_and(|d| d.id == "horsearcher"))?;
        if f.state != State::Attack {
            return None;
        }
        let left = self.palms.0.at(body, 0.76)?;
        let right = self.palms.1.at(body, 0.76)?;
        let axis = ((left - right) * Vec3::new(1., 0., 1.)).normalize_or(Vec3::Z);
        let side = axis.cross(Vec3::Y);
        let bow = Mat4::from_cols(
            (axis * scale).extend(0.),
            (Vec3::Y * scale).extend(0.),
            (side * scale).extend(0.),
            left.extend(1.),
        );
        out.push(rigid(self.handle, body.transform * bow, body.tint));
        if f.mf < shot.startup
            && let Some(arrow) = self.arrow
        {
            let pass = left + (Vec3::Y * 0.071 + side * 0.016) * scale;
            let rotation = Quat::from_rotation_arc(Vec3::Y, (pass - right).normalize_or(axis));
            let s = scale * 1.4;
            let nocked = Mat4::from_scale_rotation_translation(
                Vec3::splat(s),
                rotation,
                right - rotation * (ARROW_NOCK * s),
            );
            out.push(rigid(arrow, body.transform * nocked, body.tint));
        }
        Some(())
    }
}
