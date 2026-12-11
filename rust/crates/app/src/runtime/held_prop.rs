use super::*;
use glam::Quat;
use rokugan_render::assets::RigidAsset;

pub(super) struct HeldProp {
    handle: FighterId,
    socket: usize,
    bind_from_prop: Mat4,
}

const YARI: &str = "art/True3d/natsuko/weapons/natsuko_yari.glb";
const YARI_GRIP: Vec3 = Vec3::new(-0.02332, -0.11555, 0.03289);
const YARI_BARREL: Vec3 = Vec3::new(0.8234, -0.5281, 0.2075);
const RIGID_PALETTE: &[Mat4] = &[Mat4::IDENTITY];

/// One held accessory, anchored in the posed wrist rather than in sim/camera space.
impl HeldProp {
    pub(super) fn load(
        root: &Path,
        asset: &FighterAsset,
        renderer: &mut Renderer,
        cache: Option<&mut RenderCache>,
    ) -> Result<Self, String> {
        let Some(socket) = asset.rig.bone_index("RightHand") else {
            return Err("yari body has no RightHand socket".into());
        };
        let add = |r: &mut Renderer| {
            let model = RigidAsset::load(&root.join(YARI)).map_err(|e| e.to_string())?;
            Ok::<_, String>(r.add_rigid_accessory("Natsuko held yari", &model))
        };
        let handle = if let Some(cache) = cache {
            if let Some(id) = cache.held_props.get(YARI) {
                *id
            } else {
                let id = add(renderer)?;
                cache.held_props.insert(YARI, id);
                id
            }
        } else {
            add(renderer)?
        };
        Ok(Self::yari(asset, handle, socket))
    }

    pub(super) fn yari(asset: &FighterAsset, handle: FighterId, socket: usize) -> Self {
        // fit.json marks the shaft grip at local origin and the tip at +Y.
        // natsuko-yari.js fits the wrist grip plus the neutral carry offset;
        // the authored neutral wrist aligns its positive barrel toward the butt.
        let scale = asset.bind_scale();
        let hand_from_prop = Mat4::from_scale_rotation_translation(
            Vec3::splat(scale),
            Quat::from_rotation_arc(Vec3::Y, -YARI_BARREL.normalize()),
            YARI_GRIP * scale,
        );
        Self {
            handle,
            socket,
            bind_from_prop: asset.rig.bones[socket].inverse_bind.inverse() * hand_from_prop,
        }
    }

    pub(super) fn instance<'a>(&self, body: &FighterInstance<'a>) -> Option<FighterInstance<'a>> {
        Some(FighterInstance {
            fighter: self.handle,
            transform: body.transform * *body.palette.get(self.socket)? * self.bind_from_prop,
            palette: RIGID_PALETTE,
            tint: body.tint,
            flash: 0.0,
            wardrobe_offset: Vec3::ZERO,
        })
    }
}

impl MatchRuntime {
    pub(super) fn held_prop<'a>(
        &self,
        i: usize,
        body: &FighterInstance<'a>,
    ) -> Option<FighterInstance<'a>> {
        let prop = self.held_props[i].as_ref()?;
        let f = &self.m.f[i];
        if f.def.id != "natsuko"
            || f.def.weapon != "yari"
            || f.disarmed
            || f.hidden
            || self
                .m
                .projectiles
                .iter()
                .any(|p| p.owner == i && p.kind == "spear" && !p.dead)
        {
            return None;
        }
        prop.instance(body)
    }
}
