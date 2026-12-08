//! Dependency-light binary glTF 2.0 (`.glb`) reader.
//!
//! Covers what the fighter rigs (and Mixamo exports in general) use: the GLB
//! container, the JSON document, and tightly packed accessors in the BIN
//! chunk. Anything outside that subset is rejected with a clear error rather
//! than misread: sparse accessors, interleaved buffer views (byteStride larger
//! than the element), external/data-URI buffers.
//!
//! Why not the `gltf` crate: the subset here is ~200 lines over the
//! `serde_json` dependency the workspace already has, while `gltf` pulls in
//! `gltf-json`, `serde_derive`, `base64`, and image decoding features we would
//! then have to disable. Textures are U4's concern; if U4 needs full glTF
//! (images, materials, extensions) it can adopt `gltf` there.

use serde_json::Value;
use std::fmt;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlbError(pub String);

impl fmt::Display for GlbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GlbError {}

pub type Result<T> = std::result::Result<T, GlbError>;

fn err<T>(msg: impl Into<String>) -> Result<T> {
    Err(GlbError(msg.into()))
}

const MAGIC: u32 = 0x4654_6C67; // "glTF"
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;

/// Component types (glTF `accessor.componentType`).
pub const BYTE: u64 = 5120;
pub const UNSIGNED_BYTE: u64 = 5121;
pub const SHORT: u64 = 5122;
pub const UNSIGNED_SHORT: u64 = 5123;
pub const UNSIGNED_INT: u64 = 5125;
pub const FLOAT: u64 = 5126;

/// One glTF node's definition (TRS only; `matrix` nodes are decomposed by
/// the caller if ever needed and are reported via [`NodeDef::matrix`]).
#[derive(Debug, Clone, PartialEq)]
pub struct NodeDef {
    pub name: Option<String>,
    pub children: Vec<usize>,
    pub mesh: Option<usize>,
    pub skin: Option<usize>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub matrix: Option<[f32; 16]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkinDef {
    pub name: Option<String>,
    pub joints: Vec<usize>,
    pub inverse_bind_matrices: Option<usize>,
}

/// A parsed `.glb`: the JSON document plus the BIN chunk.
#[derive(Debug, Clone)]
pub struct Glb {
    pub json: Value,
    pub bin: Vec<u8>,
}

fn u32_at(b: &[u8], off: usize) -> Result<u32> {
    b.get(off..off + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| GlbError(format!("truncated GLB at byte {off}")))
}

fn opt_usize(v: &Value, key: &str) -> Option<usize> {
    v.get(key).and_then(Value::as_u64).map(|x| x as usize)
}

fn f32_array<const N: usize>(v: &Value, key: &str, default: [f32; N]) -> Result<[f32; N]> {
    let Some(a) = v.get(key) else { return Ok(default) };
    let a = a.as_array().ok_or_else(|| GlbError(format!("{key} is not an array")))?;
    if a.len() != N {
        return err(format!("{key} has {} values, want {N}", a.len()));
    }
    let mut out = default;
    for (o, x) in out.iter_mut().zip(a) {
        *o = x.as_f64().ok_or_else(|| GlbError(format!("{key} holds a non-number")))? as f32;
    }
    Ok(out)
}

impl Glb {
    pub fn load(path: impl AsRef<Path>) -> Result<Glb> {
        let path = path.as_ref();
        let bytes = std::fs::read(path).map_err(|e| GlbError(format!("{}: {e}", path.display())))?;
        Glb::parse(&bytes)
    }

    pub fn parse(bytes: &[u8]) -> Result<Glb> {
        if u32_at(bytes, 0)? != MAGIC {
            return err("not a GLB (bad magic)");
        }
        let version = u32_at(bytes, 4)?;
        if version != 2 {
            return err(format!("unsupported GLB version {version}"));
        }
        let length = u32_at(bytes, 8)? as usize;
        if length > bytes.len() {
            return err(format!("GLB header length {length} exceeds file size {}", bytes.len()));
        }
        let (mut json, mut bin) = (None, None);
        let mut off = 12;
        while off + 8 <= length {
            let len = u32_at(bytes, off)? as usize;
            let kind = u32_at(bytes, off + 4)?;
            let data = bytes.get(off + 8..off + 8 + len).ok_or_else(|| GlbError("truncated GLB chunk".into()))?;
            match kind {
                CHUNK_JSON if json.is_none() => {
                    json = Some(serde_json::from_slice::<Value>(data).map_err(|e| GlbError(format!("GLB JSON: {e}")))?)
                }
                CHUNK_BIN if bin.is_none() => bin = Some(data.to_vec()),
                _ => {} // unknown chunks must be ignored per spec
            }
            off += 8 + len;
        }
        let json = json.ok_or_else(|| GlbError("GLB has no JSON chunk".into()))?;
        Ok(Glb { json, bin: bin.unwrap_or_default() })
    }

    fn list(&self, key: &str) -> &[Value] {
        self.json.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The default scene index (`json.scene || 0`).
    pub fn scene(&self) -> usize {
        opt_usize(&self.json, "scene").unwrap_or(0)
    }

    /// Root node indices of scene `i`.
    pub fn scene_nodes(&self, i: usize) -> Result<Vec<usize>> {
        let s = self.list("scenes").get(i).ok_or_else(|| GlbError(format!("no scene {i}")))?;
        Ok(s.get("nodes")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as usize).collect())
            .unwrap_or_default())
    }

    pub fn node_count(&self) -> usize {
        self.list("nodes").len()
    }

    pub fn node(&self, i: usize) -> Result<NodeDef> {
        let n = self.list("nodes").get(i).ok_or_else(|| GlbError(format!("no node {i}")))?;
        let matrix = match n.get("matrix") {
            Some(_) => Some(f32_array(n, "matrix", [0.0; 16])?),
            None => None,
        };
        Ok(NodeDef {
            name: n.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned),
            children: n
                .get("children")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as usize).collect())
                .unwrap_or_default(),
            mesh: opt_usize(n, "mesh"),
            skin: opt_usize(n, "skin"),
            translation: f32_array(n, "translation", [0.0; 3])?,
            rotation: f32_array(n, "rotation", [0.0, 0.0, 0.0, 1.0])?,
            scale: f32_array(n, "scale", [1.0; 3])?,
            matrix,
        })
    }

    pub fn skin(&self, i: usize) -> Result<SkinDef> {
        let s = self.list("skins").get(i).ok_or_else(|| GlbError(format!("no skin {i}")))?;
        Ok(SkinDef {
            name: s.get("name").and_then(Value::as_str).map(str::to_owned),
            joints: s
                .get("joints")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as usize).collect())
                .unwrap_or_default(),
            inverse_bind_matrices: opt_usize(s, "inverseBindMatrices"),
        })
    }

    /// The JSON of mesh `i`.
    pub fn mesh(&self, i: usize) -> Result<&Value> {
        self.list("meshes").get(i).ok_or_else(|| GlbError(format!("no mesh {i}")))
    }

    /// Raw little-endian bytes of accessor `i` plus (component type, item
    /// size, count). Tightly packed only.
    fn accessor_bytes(&self, i: usize) -> Result<(&[u8], u64, usize, usize)> {
        let a = self.list("accessors").get(i).ok_or_else(|| GlbError(format!("no accessor {i}")))?;
        if a.get("sparse").is_some() {
            return err(format!("accessor {i}: sparse accessors are not supported"));
        }
        let ctype = a.get("componentType").and_then(Value::as_u64).unwrap_or(0);
        let csize = match ctype {
            BYTE | UNSIGNED_BYTE => 1,
            SHORT | UNSIGNED_SHORT => 2,
            UNSIGNED_INT | FLOAT => 4,
            _ => return err(format!("accessor {i}: bad componentType {ctype}")),
        };
        let items = match a.get("type").and_then(Value::as_str).unwrap_or("") {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" | "MAT2" => 4,
            "MAT3" => 9,
            "MAT4" => 16,
            t => return err(format!("accessor {i}: bad type {t:?}")),
        };
        let count = opt_usize(a, "count").ok_or_else(|| GlbError(format!("accessor {i}: no count")))?;
        let bv_index = opt_usize(a, "bufferView").ok_or_else(|| GlbError(format!("accessor {i}: no bufferView")))?;
        let bv = self.list("bufferViews").get(bv_index).ok_or_else(|| GlbError(format!("no bufferView {bv_index}")))?;
        if opt_usize(bv, "buffer").unwrap_or(0) != 0 {
            return err(format!("bufferView {bv_index}: only the GLB BIN buffer is supported"));
        }
        if let Some(stride) = opt_usize(bv, "byteStride") {
            if stride != csize * items {
                return err(format!("accessor {i}: interleaved bufferView (byteStride {stride}) is not supported"));
            }
        }
        let start = opt_usize(bv, "byteOffset").unwrap_or(0) + opt_usize(a, "byteOffset").unwrap_or(0);
        let len = count * items * csize;
        let bytes = self
            .bin
            .get(start..start + len)
            .ok_or_else(|| GlbError(format!("accessor {i}: bytes {start}..{} outside BIN chunk", start + len)))?;
        Ok((bytes, ctype, items, count))
    }

    /// Item size (components per element) of accessor `i`.
    pub fn accessor_items(&self, i: usize) -> Result<usize> {
        Ok(self.accessor_bytes(i)?.2)
    }

    /// Float accessor as f32. Normalized integer accessors are mapped to
    /// [0,1] / [-1,1] per the glTF spec.
    pub fn read_f32(&self, i: usize) -> Result<Vec<f32>> {
        let a = &self.list("accessors")[i];
        let normalized = a.get("normalized").and_then(Value::as_bool).unwrap_or(false);
        let (b, ctype, _, _) = self.accessor_bytes(i)?;
        Ok(match (ctype, normalized) {
            (FLOAT, _) => b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(),
            (UNSIGNED_BYTE, true) => b.iter().map(|&x| x as f32 / 255.0).collect(),
            (UNSIGNED_SHORT, true) => b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as f32 / 65535.0).collect(),
            (BYTE, true) => b.iter().map(|&x| ((x as i8) as f32 / 127.0).max(-1.0)).collect(),
            (SHORT, true) => b
                .chunks_exact(2)
                .map(|c| (i16::from_le_bytes([c[0], c[1]]) as f32 / 32767.0).max(-1.0))
                .collect(),
            _ => return err(format!("accessor {i}: componentType {ctype} (normalized={normalized}) is not a float source")),
        })
    }

    /// Unsigned integer accessor widened to u32 (indices, joints).
    pub fn read_u32(&self, i: usize) -> Result<Vec<u32>> {
        let (b, ctype, _, _) = self.accessor_bytes(i)?;
        Ok(match ctype {
            UNSIGNED_BYTE => b.iter().map(|&x| x as u32).collect(),
            UNSIGNED_SHORT => b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as u32).collect(),
            UNSIGNED_INT => b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(),
            _ => return err(format!("accessor {i}: componentType {ctype} is not an unsigned integer")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
        let mut j = json.as_bytes().to_vec();
        while j.len() % 4 != 0 {
            j.push(b' ');
        }
        let mut b = bin.to_vec();
        while b.len() % 4 != 0 {
            b.push(0);
        }
        let total = 12 + 8 + j.len() + 8 + b.len();
        let mut out = Vec::new();
        for w in [MAGIC, 2, total as u32, j.len() as u32, CHUNK_JSON] {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out.extend_from_slice(&j);
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
        out.extend_from_slice(&b);
        out
    }

    #[test]
    fn reads_accessors_and_defaults() {
        let mut bin = Vec::new();
        for f in [1.5f32, -2.0, 0.25] {
            bin.extend_from_slice(&f.to_le_bytes());
        }
        bin.extend_from_slice(&[7, 0, 9, 0]);
        let json = r#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],
            "nodes":[{"name":"","translation":[1,2,3]}],
            "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":12},{"buffer":0,"byteOffset":12,"byteLength":4}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3"},
                         {"bufferView":1,"componentType":5123,"count":2,"type":"SCALAR"},
                         {"bufferView":0,"componentType":5126,"count":2,"type":"VEC3"}]}"#;
        let g = Glb::parse(&glb(json, &bin)).unwrap();
        assert_eq!(g.read_f32(0).unwrap(), vec![1.5, -2.0, 0.25]);
        assert_eq!(g.read_u32(1).unwrap(), vec![7, 9]);
        assert!(g.read_f32(2).is_err(), "out-of-range accessor must fail");
        let n = g.node(0).unwrap();
        assert_eq!(n.name, None, "empty name is no name");
        assert_eq!(n.rotation, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(n.scale, [1.0; 3]);
        assert_eq!(g.scene_nodes(g.scene()).unwrap(), vec![0]);
    }

    #[test]
    fn rejects_bad_magic() {
        assert!(Glb::parse(b"nope....").is_err());
    }
}
