//! The motion library: `js/anim/local-motions-pack/manifest.json` plus the
//! per-fighter `showdown.native-motion.v1` records, loaded lazily and kept in
//! a small LRU.
//!
//! Design reference: js/anim/local-motions.js (`localMotions`,
//! `motionAvailable`, `nativeRecord`). Differences, by design (ADR-012):
//! * records are parsed once into a lean [`MotionClip`] (f32 tracks, the
//!   in-place pelvis channel, per-foot contact flags) and the raw JSON is
//!   dropped, so a resident clip costs ~200 KB instead of a serde `Value`;
//! * the cache hands out `Arc<MotionClip>`; a controller keeps the clips it
//!   uses alive even after the LRU drops them, so eviction never stalls a
//!   playing fighter;
//! * the JS refuses a record whose `targetSha256` differs from the roster
//!   receipt. The 65-joint Mixamo rig upgrade changed every body hash while
//!   keeping the joint frames (identity rests, same leg lengths), so the gate
//!   here is [`TargetCheck`]: the current or the previous receipt hash, and
//!   callers can additionally check rig compatibility through
//!   [`crate::native::rig_scale`].

use crate::native::{MotionError, NativeRecord};
use crate::track::{Track, TrackKind};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Who a clip may be cast on (`entry.casting`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Casting {
    Generic,
    Male,
    Female,
}

/// The gameplay timing a manifest entry carries for a move
/// (`entry.gameplay`): clip seconds of the strike's start, contact event,
/// optional second contact and end of the follow-through.
#[derive(Clone, Debug, PartialEq)]
pub struct Gameplay {
    pub fighter: Option<String>,
    pub weapon: Option<String>,
    pub move_name: String,
    pub normal: bool,
    pub start: f32,
    pub event: f32,
    pub second_event: Option<f32>,
    pub end: f32,
    pub startup_only: bool,
    pub lead_in: Option<String>,
    /// `gameplay.leadStart` — clip seconds into the lead-in where the prelude
    /// sample starts (humanoid-playback.js:990).
    pub lead_start: f32,
    /// `gameplay.leadEnd`.
    pub lead_end: f32,
}

/// One manifest row.
#[derive(Clone, Debug)]
pub struct ManifestEntry {
    pub id: u64,
    pub name: String,
    pub group: String,
    pub folder: String,
    pub duration: f64,
    pub role: Option<String>,
    pub aliases: Vec<String>,
    pub casting: Casting,
    pub preview_actors: Vec<String>,
    /// `"body"` / `"ledge-fall"` — the clip rests on more than the feet.
    pub support: Option<String>,
    pub gameplay: Option<Gameplay>,
}

/// The parsed manifest.
#[derive(Clone, Debug, Default)]
pub struct Manifest {
    pub entries: Vec<ManifestEntry>,
}

/// Body casting of the 15 roster fighters (js/anim/local-motions.js
/// `actorCasting`).
pub const ACTOR_CASTING: [(&str, Casting); 15] = [
    ("natsuko", Casting::Female),
    ("rensei", Casting::Male),
    ("gendo", Casting::Male),
    ("shizue", Casting::Female),
    ("haruki", Casting::Male),
    ("mitsue", Casting::Female),
    ("tamotsu", Casting::Male),
    ("sayo", Casting::Female),
    ("yosai", Casting::Male),
    ("sachiko", Casting::Female),
    ("yasurugi", Casting::Male),
    ("shogen", Casting::Male),
    ("akuro", Casting::Male),
    ("chihaya", Casting::Female),
    ("katsuo", Casting::Male),
];

pub fn actor_casting(fighter: &str) -> Option<Casting> {
    ACTOR_CASTING.iter().find(|(id, _)| *id == fighter).map(|(_, c)| *c)
}

fn merr<T>(m: impl Into<String>) -> Result<T, MotionError> {
    Err(MotionError(m.into()))
}

fn f32_of(v: &Value) -> Option<f32> {
    v.as_f64().map(|x| x as f32)
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest, MotionError> {
        let raw: Value = serde_json::from_str(text).map_err(|e| MotionError(format!("manifest: {e}")))?;
        let Some(rows) = raw.as_array() else { return merr("manifest: not an array") };
        let mut entries = Vec::with_capacity(rows.len());
        for r in rows {
            let s = |k: &str| r[k].as_str().map(str::to_owned);
            let folder = s("folder").ok_or_else(|| MotionError("manifest row without folder".into()))?;
            let casting = match r["casting"].as_str() {
                Some("generic") | None => Casting::Generic,
                Some("male") => Casting::Male,
                Some("female") => Casting::Female,
                Some(other) => return merr(format!("{folder}: unknown casting {other}")),
            };
            let strings = |k: &str| -> Vec<String> {
                r[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default()
            };
            let gameplay = match &r["gameplay"] {
                Value::Object(g) => {
                    let num = |k: &str| g.get(k).and_then(f32_of);
                    let (Some(start), Some(event), Some(end)) = (num("start"), num("event"), num("end")) else {
                        return merr(format!("{folder}: gameplay timing incomplete"));
                    };
                    if !(start <= event && event <= end) {
                        return merr(format!("{folder}: gameplay timing out of order"));
                    }
                    Some(Gameplay {
                        fighter: g.get("fighter").and_then(|v| v.as_str()).map(str::to_owned),
                        weapon: g.get("weapon").and_then(|v| v.as_str()).map(str::to_owned),
                        move_name: g.get("move").and_then(|v| v.as_str()).unwrap_or_default().to_owned(),
                        normal: g.get("normal").and_then(|v| v.as_bool()).unwrap_or(false),
                        start,
                        event,
                        second_event: num("secondEvent"),
                        end,
                        startup_only: g.get("startupOnly").and_then(|v| v.as_bool()).unwrap_or(false),
                        lead_in: g.get("leadIn").and_then(|v| v.as_str()).map(str::to_owned),
                        lead_start: num("leadStart").unwrap_or(0.0),
                        lead_end: num("leadEnd").unwrap_or(1.0),
                    })
                }
                _ => None,
            };
            entries.push(ManifestEntry {
                id: r["id"].as_u64().unwrap_or(0),
                name: s("name").unwrap_or_default(),
                group: s("group").unwrap_or_default(),
                duration: r["duration"].as_f64().unwrap_or(0.0),
                role: s("role"),
                aliases: strings("aliases"),
                casting,
                preview_actors: strings("previewActors"),
                support: s("support"),
                gameplay,
                folder,
            });
        }
        Ok(Manifest { entries })
    }

    pub fn entry(&self, folder: &str) -> Option<&ManifestEntry> {
        self.entries.iter().find(|e| e.folder == folder)
    }

    /// The first entry with `role`.
    pub fn by_role(&self, role: &str) -> Option<&ManifestEntry> {
        self.entries.iter().find(|e| e.role.as_deref() == Some(role))
    }

    /// `motionAvailable(entry, fighter)`: the fighter is in the roster, the
    /// record was baked for it, and the casting allows it.
    pub fn available(&self, folder: &str, fighter: &str) -> bool {
        let Some(e) = self.entry(folder) else { return false };
        let Some(cast) = actor_casting(fighter) else { return false };
        e.preview_actors.iter().any(|a| a == fighter) && (e.casting == Casting::Generic || e.casting == cast)
    }

    /// The gameplay-timed entry for a move, matched the way
    /// humanoid-playback.js:704-710 does it: `gameplay.fighter === id` OR
    /// `gameplay.weapon === weapon`; JS iterates all rows and `movePoses.set`
    /// overwrites, so the LAST matching row wins (the pack currently carries at
    /// most one row per (fighter|weapon, move)).
    pub fn gameplay_for(&self, move_name: &str, fighter: &str, weapon: &str) -> Option<&ManifestEntry> {
        self.entries.iter().filter(|e| {
            e.gameplay.as_ref().is_some_and(|g| {
                g.move_name == move_name && (g.fighter.as_deref() == Some(fighter) || g.weapon.as_deref() == Some(weapon))
            })
        }).last()
    }

    /// The gameplay-timed entry for a move restricted to one exact folder's
    /// manifest row (used by the round-pose lookups).
    pub fn role_entry(&self, role: &str) -> Option<&ManifestEntry> {
        self.by_role(role)
    }
}

/// Per-foot data a record carries (`record.feet.Left/Right`), per record frame.
#[derive(Clone, Debug, Default)]
pub struct FootTrack {
    pub contact: Vec<bool>,
    pub elevated_support: Vec<bool>,
}

/// A parsed, rig-independent native clip for one fighter.
#[derive(Clone, Debug)]
pub struct MotionClip {
    pub folder: String,
    pub fighter: String,
    pub name: String,
    pub duration: f32,
    pub source_sha256: String,
    pub target_sha256: String,
    /// `bindLegLength`: shin + foot bind translation lengths of the source rig.
    pub bind_leg_length: f32,
    /// Rotation and position tracks, named `"<CanonicalBone>.<property>"`.
    /// `Hips.position` keeps the record's raw (travelling) values.
    pub tracks: Vec<Track>,
    /// `Hips.position` with the horizontal root travel consumed (the
    /// `travel: false` binding of native-motion.js), in source units. `None`
    /// when the record has no pelvis channel.
    pub hips_in_place: Option<Track>,
    /// Per record frame pelvis travel `[x, y, z]` (source units).
    pub root_travel: Vec<[f32; 3]>,
    /// Record frame times (seconds).
    pub times: Vec<f32>,
    /// `[Left, Right]`.
    pub feet: [FootTrack; 2],
}

impl MotionClip {
    pub fn from_record(rec: &NativeRecord, folder: &str, fighter: &str) -> Result<MotionClip, MotionError> {
        let times: Vec<f32> = rec.raw["times"]
            .as_array()
            .map(|a| a.iter().filter_map(f32_of).collect())
            .unwrap_or_default();
        let root_travel: Vec<[f32; 3]> = rec.root_travel.iter().map(|r| [r[0] as f32, r[1] as f32, r[2] as f32]).collect();
        let foot = |side: &str| -> FootTrack {
            let flags = |k: &str| -> Vec<bool> {
                rec.raw["feet"][side][k]
                    .as_array()
                    .map(|a| a.iter().map(|x| x.as_f64().is_some_and(|v| v != 0.0) || x.as_bool() == Some(true)).collect())
                    .unwrap_or_default()
            };
            FootTrack { contact: flags("contact"), elevated_support: flags("elevatedSupport") }
        };
        let hips_in_place = rec.tracks.iter().find(|t| t.name == "Hips.position").map(|t| {
            let mut t = t.clone();
            // native-motion.js consumes travel per KEY index; the pack bakes
            // one key per record frame. If that ever stops holding, interpolate.
            let per_key = t.times.len() == root_travel.len();
            for i in 0..t.times.len() {
                let tr = if per_key { root_travel[i] } else { interp_rows(&times, &root_travel, t.times[i]) };
                t.values[i * 3] -= tr[0];
                t.values[i * 3 + 2] -= tr[2];
            }
            t
        });
        for t in &rec.tracks {
            let ok = match t.kind {
                TrackKind::Quaternion => t.name.ends_with(".quaternion"),
                TrackKind::Vector => t.name.ends_with(".position") || t.name.ends_with(".scale"),
            };
            if !ok {
                return merr(format!("{folder}/{fighter}: track {} has the wrong type", t.name));
            }
        }
        Ok(MotionClip {
            folder: folder.to_owned(),
            fighter: fighter.to_owned(),
            name: rec.name.clone(),
            duration: rec.duration as f32,
            source_sha256: rec.raw["source"]["sha256"].as_str().unwrap_or_default().into(),
            target_sha256: rec.target_sha256.clone(),
            bind_leg_length: rec.bind_leg_length as f32,
            tracks: rec.tracks.clone(),
            hips_in_place,
            root_travel,
            times,
            feet: [foot("Left"), foot("Right")],
        })
    }

    /// Record frame nearest to clip time `t` (feet flags are per frame).
    pub fn frame_at(&self, t: f32) -> usize {
        let n = self.times.len().max(1);
        if self.duration <= 0.0 {
            return 0;
        }
        ((t / self.duration).clamp(0.0, 1.0) * (n - 1) as f32).round() as usize
    }

    /// Whether either foot is planted at clip time `t` (and no elevated
    /// support — standing on something other than the floor).
    pub fn foot_contact(&self, t: f32) -> bool {
        let i = self.frame_at(t);
        let raised = self.feet.iter().any(|f| f.elevated_support.get(i).copied().unwrap_or(false));
        !raised && self.feet.iter().any(|f| f.contact.get(i).copied().unwrap_or(false))
    }

    /// Horizontal pelvis travel over the whole clip (source units) — the
    /// stride of a locomotion cycle.
    pub fn travel_distance(&self) -> f32 {
        match (self.root_travel.first(), self.root_travel.last()) {
            (Some(a), Some(b)) => ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt(),
            _ => 0.0,
        }
    }

    /// Bone names this clip animates (deduplicated, in track order).
    pub fn bones(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for t in &self.tracks {
            let b = t.name.split_once('.').map_or(t.name.as_str(), |(b, _)| b);
            if !out.contains(&b) {
                out.push(b);
            }
        }
        out
    }
}

fn interp_rows(times: &[f32], rows: &[[f32; 3]], t: f32) -> [f32; 3] {
    if rows.is_empty() {
        return [0.0; 3];
    }
    if times.len() != rows.len() || t <= times[0] {
        return rows[0];
    }
    let i = times.partition_point(|&x| x <= t);
    if i >= rows.len() {
        return rows[rows.len() - 1];
    }
    let (t0, t1) = (times[i - 1], times[i]);
    let w = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
    let (a, b) = (rows[i - 1], rows[i]);
    [a[0] + (b[0] - a[0]) * w, a[1] + (b[1] - a[1]) * w, a[2] + (b[2] - a[2]) * w]
}

/// Result of checking a record's `targetSha256` against the roster receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetCheck {
    /// Baked for the current body.
    Current,
    /// Baked for the receipt's `previous_glb_sha256` (the pre-Mixamo-upgrade
    /// body, which shares joint frames and leg lengths with the current one).
    Previous,
    /// Baked for some other body.
    Stale,
    /// The fighter is not in the receipt.
    Unknown,
}

/// The roster receipt hashes (art/True3d/roster-receipt.json).
#[derive(Clone, Debug, Default)]
pub struct RosterReceipt {
    /// id -> (glb_sha256, previous_glb_sha256)
    pub hashes: HashMap<String, (String, Option<String>)>,
}

impl RosterReceipt {
    pub fn load(path: impl AsRef<Path>) -> Result<RosterReceipt, MotionError> {
        let text = std::fs::read_to_string(path.as_ref()).map_err(|e| MotionError(format!("{}: {e}", path.as_ref().display())))?;
        let raw: Value = serde_json::from_str(&text).map_err(|e| MotionError(e.to_string()))?;
        let mut hashes = HashMap::new();
        for f in raw["fighters"].as_array().into_iter().flatten() {
            if let (Some(id), Some(h)) = (f["id"].as_str(), f["glb_sha256"].as_str()) {
                hashes.insert(id.to_owned(), (h.to_owned(), f["previous_glb_sha256"].as_str().map(str::to_owned)));
            }
        }
        Ok(RosterReceipt { hashes })
    }

    pub fn check(&self, fighter: &str, target_sha256: &str) -> TargetCheck {
        match self.hashes.get(fighter) {
            None => TargetCheck::Unknown,
            Some((cur, _)) if cur == target_sha256 => TargetCheck::Current,
            Some((_, Some(prev))) if prev == target_sha256 => TargetCheck::Previous,
            Some(_) => TargetCheck::Stale,
        }
    }
}

/// Lazy, LRU-bounded access to the pack.
pub struct MotionLibrary {
    root: PathBuf,
    manifest: Arc<Manifest>,
    capacity: usize,
    clock: u64,
    cache: HashMap<(String, String), (Arc<MotionClip>, u64)>,
    /// Number of records parsed from disk (cache misses), for tests/telemetry.
    pub loads: u64,
}

/// js/anim/local-motions.js keeps 32 records; a full match needs ~25 clips
/// per fighter, so the default holds two fighters' working sets.
pub const DEFAULT_CAPACITY: usize = 64;

impl MotionLibrary {
    /// Open a pack directory (the one holding `manifest.json`).
    pub fn open(root: impl Into<PathBuf>) -> Result<MotionLibrary, MotionError> {
        let root = root.into();
        let path = root.join("manifest.json");
        let text = std::fs::read_to_string(&path).map_err(|e| MotionError(format!("{}: {e}", path.display())))?;
        Ok(MotionLibrary {
            root,
            manifest: Arc::new(Manifest::parse(&text)?),
            capacity: DEFAULT_CAPACITY,
            clock: 0,
            cache: HashMap::new(),
            loads: 0,
        })
    }

    /// No records: still allows rig-bound procedural reactions without any pack on disk.
    pub fn empty() -> Self {
        Self {root: PathBuf::new(), manifest: Arc::default(), capacity: DEFAULT_CAPACITY, clock: 0, cache: HashMap::new(), loads: 0}
    }

    pub fn with_capacity(mut self, capacity: usize) -> MotionLibrary {
        self.capacity = capacity.max(1);
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest(&self) -> &Arc<Manifest> {
        &self.manifest
    }

    pub fn cached(&self) -> usize {
        self.cache.len()
    }

    /// The record file for `folder` / `fighter`.
    pub fn record_path(&self, folder: &str, fighter: &str) -> PathBuf {
        self.root.join(folder).join(format!("{fighter}.json"))
    }

    /// The clip `folder` baked for `fighter`, from the cache or disk.
    pub fn clip(&mut self, folder: &str, fighter: &str) -> Result<Arc<MotionClip>, MotionError> {
        if !self.manifest.available(folder, fighter) {
            return merr(format!("{folder}: not available for {fighter}"));
        }
        self.clock += 1;
        let key = (folder.to_owned(), fighter.to_owned());
        if let Some((clip, used)) = self.cache.get_mut(&key) {
            *used = self.clock;
            return Ok(clip.clone());
        }
        let path = self.record_path(folder, fighter);
        let text = std::fs::read_to_string(&path).map_err(|e| MotionError(format!("{}: {e}", path.display())))?;
        let rec = NativeRecord::parse(&text).map_err(|e| MotionError(format!("{}: {e}", path.display())))?;
        let clip = Arc::new(MotionClip::from_record(&rec, folder, fighter)?);
        self.loads += 1;
        self.cache.insert(key, (clip.clone(), self.clock));
        while self.cache.len() > self.capacity {
            let oldest = self.cache.iter().min_by_key(|(_, (_, used))| *used).map(|(k, _)| k.clone());
            match oldest {
                Some(k) => {
                    self.cache.remove(&k);
                }
                None => break,
            }
        }
        Ok(clip)
    }
}
