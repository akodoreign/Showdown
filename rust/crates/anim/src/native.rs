//! `showdown.native-motion.v1` records (js/anim/local-motions-pack/<clip>/<fighter>.json)
//! and `bindNativeMotion` (js/anim/native-motion.js:7-45).

use crate::track::{Track, TrackKind};
use rokugan_scene::mixamo::{canonical_name, is_bone};
use serde_json::Value;
use std::collections::HashSet;

pub const FORMAT: &str = "showdown.native-motion.v1";

/// One per-fighter baked clip record.
#[derive(Clone, Debug)]
pub struct NativeRecord {
    pub target_sha256: String,
    pub bind_leg_length: f64,
    /// `clip.name`.
    pub name: String,
    /// `clip.duration` (a JS double — not stored in a typed array).
    pub duration: f64,
    pub tracks: Vec<Track>,
    /// Per-frame pelvis offset `[x, y, z]` (JS doubles).
    pub root_travel: Vec<[f64; 3]>,
    /// The raw record, for the side-car data later units read (`feet`, ...).
    pub raw: Value,
}

#[derive(Debug)]
pub struct MotionError(pub String);
impl std::fmt::Display for MotionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for MotionError {}

fn err<T>(m: impl Into<String>) -> Result<T, MotionError> {
    Err(MotionError(m.into()))
}

fn f32_array(v: &Value, what: &str) -> Result<Vec<f32>, MotionError> {
    let Some(a) = v.as_array() else { return err(format!("{what}: not an array")) };
    // convertArray(..., Float32Array): ToNumber (correctly rounded f64, which
    // serde_json's float_roundtrip parse matches) then ToFloat32 (RNE).
    a.iter()
        .map(|x| x.as_f64().map(|d| d as f32).ok_or_else(|| MotionError(format!("{what}: non-number"))))
        .collect()
}

impl NativeRecord {
    pub fn parse(text: &str) -> Result<NativeRecord, MotionError> {
        let raw: Value = serde_json::from_str(text).map_err(|e| MotionError(e.to_string()))?;
        if raw["format"].as_str() != Some(FORMAT) {
            return err("Unsupported native motion format");
        }
        let clip = &raw["clip"];
        // AnimationClip.parse: frameTime = 1 / (json.fps || 1); the pack
        // carries no fps, so track.scale(1) leaves the times untouched.
        if !(clip["fps"].is_null()) {
            return err("clip.fps is set — AnimationClip.parse would rescale times");
        }
        let mut tracks = Vec::new();
        let mut seen = HashSet::new();
        for t in clip["tracks"].as_array().ok_or_else(|| MotionError("clip.tracks".into()))? {
            let name = t["name"].as_str().ok_or_else(|| MotionError("track.name".into()))?;
            let kind = match t["type"].as_str() {
                Some("quaternion") => TrackKind::Quaternion,
                Some("vector") => TrackKind::Vector,
                other => return err(format!("{name}: unsupported track type {other:?}")),
            };
            // Rig::bones, controller masks and the in-place pelvis all use bare
            // addresses. Normalize only the parsed binding, never `raw` or hashes.
            let (raw_bone, prop) = name.split_once('.').ok_or_else(|| MotionError(format!("invalid track name {name}")))?;
            let bone = canonical_name(raw_bone);
            if !is_bone(bone) || !matches!((kind, prop), (TrackKind::Quaternion, "quaternion") | (TrackKind::Vector, "position" | "scale")) {
                return err(format!("invalid native track target or type: {name}"));
            }
            if !seen.insert((bone, prop)) {
                return err(format!("duplicate native track {bone}.{prop} (from {name})"));
            }
            if !t["interpolation"].is_null() {
                return err(format!("{name}: non-default interpolation"));
            }
            let times = f32_array(&t["times"], name)?;
            let values = f32_array(&t["values"], name)?;
            if times.is_empty() || values.len() != times.len() * kind.stride() {
                return err(format!("{name}: {} times / {} values", times.len(), values.len()));
            }
            tracks.push(Track { name: format!("{bone}.{prop}"), kind, times, values });
        }
        let duration = clip["duration"].as_f64().ok_or_else(|| MotionError("clip.duration".into()))?;
        if duration < 0.0 {
            return err("negative clip.duration (resetDuration) is not used by the pack");
        }
        let root_travel = raw["rootTravel"]
            .as_array()
            .ok_or_else(|| MotionError("rootTravel".into()))?
            .iter()
            .map(|r| {
                let a = r.as_array().filter(|a| a.len() == 3).ok_or_else(|| MotionError("rootTravel row".into()))?;
                let g = |i: usize| a[i].as_f64().ok_or_else(|| MotionError("rootTravel value".into()));
                Ok([g(0)?, g(1)?, g(2)?])
            })
            .collect::<Result<Vec<_>, MotionError>>()?;
        Ok(NativeRecord {
            target_sha256: raw["targetSha256"].as_str().unwrap_or_default().to_string(),
            bind_leg_length: raw["bindLegLength"].as_f64().ok_or_else(|| MotionError("bindLegLength".into()))?,
            name: clip["name"].as_str().unwrap_or_default().to_string(),
            duration,
            tracks,
            root_travel,
            raw,
        })
    }
}

/// Which local transform a channel drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    Position,
    Quaternion,
    Scale,
}

/// One bound channel: `bone[property]` <- `track`.
#[derive(Clone, Debug)]
pub struct Channel {
    pub bone: String,
    pub property: Property,
    pub track: Track,
}

/// `bindNativeMotion(model, record, { travel, upperBody })`'s product. The
/// rig scale is an input here — it is `(|LeftLeg.position| +
/// |LeftFoot.position|) / record.bindLegLength` on the LOADED, roster-scaled
/// model (native-motion.js:9-10), which belongs to the renderer's rig (U4).
#[derive(Clone, Debug)]
pub struct BoundClip {
    pub name: String,
    pub duration: f64,
    pub scale: f64,
    pub channels: Vec<Channel>,
}

/// `/^(Spine|Neck|Head|(Left|Right)(Shoulder|Arm|ForeArm|Hand))/` (native-motion.js:22).
pub fn is_upper_body(track_name: &str) -> bool {
    if ["Spine", "Neck", "Head"].iter().any(|p| track_name.starts_with(p)) {
        return true;
    }
    for side in ["Left", "Right"] {
        if let Some(rest) = track_name.strip_prefix(side) {
            if ["Shoulder", "Arm", "ForeArm", "Hand"].iter().any(|p| rest.starts_with(p)) {
                return true;
            }
        }
    }
    false
}

/// The rig scale (native-motion.js:9-11) from the two bind translations.
pub fn rig_scale(left_leg_pos: [f64; 3], left_foot_pos: [f64; 3], bind_leg_length: f64) -> Result<f64, MotionError> {
    let len = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let scale = (len(left_leg_pos) + len(left_foot_pos)) / bind_leg_length;
    if !(scale > 0.0 && scale.is_finite()) {
        return err("Invalid bind rig scale");
    }
    Ok(scale)
}

/// `bindNativeMotion` minus the rig lookups: consume root travel, scale
/// `Hips.position`, filter to the upper body. The yasurugi rib/neck fits
/// (native-motion.js:13-14, upperBody only) land with the per-fighter fits
/// (U3e); `upper_body` panics for a yasurugi record until then.
pub fn bind(record: &NativeRecord, scale: f64, travel: bool, upper_body: bool, fighter: &str) -> Result<BoundClip, MotionError> {
    if upper_body && fighter == "yasurugi" {
        unimplemented!("yasurugi rib/neck upper-body fits land with U3e");
    }
    let mut tracks = record.tracks.clone();
    let Some(hips) = tracks.iter_mut().find(|t| t.name == "Hips.position") else {
        return err("no Hips.position track");
    };
    for i in 0..hips.times.len() {
        for axis in 0..3 {
            let consume = if !travel && axis != 1 { record.root_travel[i][axis] } else { 0.0 };
            let v = &mut hips.values[i * 3 + axis];
            *v = ((*v as f64 - consume) * scale) as f32;
        }
    }
    if upper_body {
        tracks.retain(|t| is_upper_body(&t.name));
    }
    let channels = tracks
        .into_iter()
        .map(|track| {
            let (bone, prop) = track.name.split_once('.').ok_or_else(|| MotionError(format!("track name {}", track.name)))?;
            let property = match prop {
                "quaternion" => Property::Quaternion,
                "position" => Property::Position,
                "scale" => Property::Scale,
                _ => return err(format!("Missing native animation target {}", track.name)),
            };
            Ok(Channel { bone: bone.to_string(), property, track })
        })
        .collect::<Result<Vec<_>, MotionError>>()?;
    Ok(BoundClip { name: record.name.clone(), duration: record.duration, scale, channels })
}

impl BoundClip {
    /// `sample(seconds)` (native-motion.js:35-39): clamp to `[0, duration]`
    /// (`Math.max(0, Math.min(duration, s))`), evaluate every channel.
    /// Returns one value slice per channel, in channel order.
    pub fn sample(&self, seconds: f64) -> Vec<Vec<f32>> {
        let t = 0.0_f64.max(self.duration.min(seconds));
        self.channels
            .iter()
            .map(|c| {
                let mut out = vec![0.0f32; c.track.stride()];
                c.track.evaluate(t, &mut out);
                out
            })
            .collect()
    }
}
