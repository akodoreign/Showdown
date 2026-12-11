//! glTF metallic-roughness inputs for stock socket-mounted meshes only.
use super::*;

#[derive(Debug, Clone)]
pub(crate) struct CompanionMaterial {
    pub normal: Option<TextureImage>,
    pub metallic_roughness: Option<TextureImage>,
    pub params: CompanionParams,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct CompanionParams {
    pub cutoff: f32, // Only MASK discards. OPAQUE ignores alpha entirely.
    pub roughness: f32,
    pub metallic: f32,
    pub normal_scale: f32,
    pub double_sided: u32,
    pub flat: u32,
    _pad: [u32; 2],
}

impl CompanionMaterial {
    pub(super) fn load(
        glb: &Glb,
        m: Option<usize>,
        dir: Option<&Path>,
        flat: bool,
    ) -> Result<Self, AssetError> {
        let material = match m {
            Some(i) => list(glb, "materials")
                .get(i)
                .ok_or_else(|| AssetError(format!("no material {i}")))?,
            None => &Value::Null,
        };
        let pbr = &material["pbrMetallicRoughness"];
        let scalar = |v: &Value, default| v.as_f64().unwrap_or(default) as f32;
        let data_map = |info: &Value| -> Result<Option<TextureImage>, AssetError> {
            if info.is_null() {
                return Ok(None);
            }
            if idx(info, "texCoord").unwrap_or(0) != 0 {
                return aerr("companion map requires TEXCOORD_0");
            }
            let source = idx(info, "index")
                .and_then(|i| list(glb, "textures").get(i))
                .and_then(|t| idx(t, "source"))
                .ok_or_else(|| AssetError("missing companion texture source".into()))?;
            decode_image(glb, source, dir).map(Some)
        };
        let normal_info = &material["normalTexture"];
        let normal = data_map(normal_info)?;
        let params = CompanionParams {
            cutoff: match material["alphaMode"].as_str().unwrap_or("OPAQUE") {
                "MASK" => scalar(&material["alphaCutoff"], 0.5),
                "OPAQUE" => 0.,
                mode => return aerr(format!("unsupported stock companion alpha mode {mode}")),
            },
            roughness: scalar(&pbr["roughnessFactor"], 1.),
            metallic: scalar(&pbr["metallicFactor"], 1.),
            normal_scale: if normal.is_some() {
                scalar(&normal_info["scale"], 1.)
            } else {
                0.
            },
            double_sided: material["doubleSided"].as_bool().unwrap_or(false) as u32,
            flat: flat as u32,
            _pad: [0; 2],
        };
        Ok(Self {
            normal,
            metallic_roughness: data_map(&pbr["metallicRoughnessTexture"])?,
            params,
        })
    }
}
