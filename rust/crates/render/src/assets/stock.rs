//! Body and wardrobe are independent of these authored stock companions.
use super::*;
use crate::ponytail::PonytailRig;

#[derive(Debug, Clone, Default)]
pub(super) struct StockAttachments {
    portrait: Vec<SkinPart>,
    pub(super) ponytail: Option<PonytailRig>,
    band: Vec<SkinPart>,
    guard: Vec<SkinPart>,
    pub(super) guard_replaced: bool,
}

impl StockAttachments {
    pub(super) fn load(root: &Path, body: &FighterAsset) -> Self {
        let id = body.id.as_str();
        let wants_portrait = matches!(
            id,
            "akuro"
                | "chihaya"
                | "gendo"
                | "haruki"
                | "katsuo"
                | "mitsue"
                | "natsuko"
                | "rensei"
                | "sachiko"
                | "sayo"
                | "shizue"
                | "shogen"
                | "tamotsu"
                | "yasurugi"
        );
        let mount =
            |present: bool, path: &str, bone: &str, joint_local: bool, chihaya_portrait: bool| {
                if !present {
                    return Vec::new();
                }
                bind(root, body, path, bone, joint_local, chihaya_portrait).unwrap_or_else(|e| {
                    eprintln!("render: {path} unavailable ({e}); skipping this stock attachment");
                    Vec::new()
                })
            };
        // Portrait meshes retain the authored material and the original batches.
        let portrait = mount(
            wants_portrait,
            &format!("hair/{id}/portrait.glb"),
            "Head",
            false,
            id == "chihaya",
        );
        let ponytail = if portrait.iter().any(|p| !p.ponytail.is_empty()) {
            let joint = |name| body.rig.bone_index(name);
            joint("Head")
                .zip(joint("Spine2"))
                .zip(joint("Spine1"))
                .map(|((head, chest), lower)| PonytailRig {
                    head,
                    chest,
                    lower,
                    head_bind: body.rig.bones[head].inverse_bind.inverse(),
                    chest_bind: body.rig.bones[chest].inverse_bind.inverse(),
                    scale: body.bind_scale(),
                })
        } else {
            None
        };
        Self {
            portrait,
            ponytail,
            band: mount(
                matches!(id, "shizue" | "sachiko"),
                &format!("hair/{id}/signature-band.glb"),
                "Head",
                false,
                false,
            ),
            guard: mount(
                id == "natsuko",
                "natsuko/wardrobe/Armor_Shoulder_R.glb",
                "RightArm",
                true,
                false,
            ),
            guard_replaced: false,
        }
    }

    pub(super) fn parts(&self, dressed: bool) -> impl Iterator<Item = &SkinPart> {
        self.portrait
            .iter()
            // JS only mounts the full signature band on Stock. A dressed
            // actor's package owns its headwear instead.
            .chain(self.band.iter().filter(move |_| !dressed))
            .chain(self.guard.iter().filter(|_| !self.guard_replaced))
    }
}

fn bind(
    root: &Path,
    body: &FighterAsset,
    path: &str,
    bone: &str,
    joint_local: bool,
    chihaya_portrait: bool,
) -> Result<Vec<SkinPart>, AssetError> {
    let i = body
        .rig
        .bone_index(bone)
        .ok_or_else(|| AssetError(format!("missing native {bone} socket")))?;
    let size = Mat4::from_scale(Vec3::splat(body.bind_scale()));
    // Hair and bands are in body bind space (Head * inverse_bind * size
    // in JS); the shoulder guard is authored in upper-arm joint space.
    let bind = if joint_local {
        body.rig.bones[i].inverse_bind.inverse() * size
    } else {
        size
    };
    let normal = bind.inverse().transpose();
    let mut model = RigidAsset::load_stock(&root.join("art/True3d").join(path), chihaya_portrait)?;
    for v in model.parts.iter_mut().flat_map(|p| &mut p.vertices) {
        v.position = bind
            .transform_point3(Vec3::from_array(v.position))
            .to_array();
        if joint_local {
            v.normal = normal
                .transform_vector3(Vec3::from_array(v.normal))
                .normalize_or(Vec3::Y)
                .to_array();
        }
        v.joints[0] = i as u16;
    }
    Ok(model.parts)
}
