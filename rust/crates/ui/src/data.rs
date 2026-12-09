//! Real-data wiring for the UI: roster, arenas, outfits. No fake data.
//!
//! Sources of truth (in priority order):
//! * [`crate::data::RosterData`] — fighter ids/names parsed live from
//!   `art/True3d/roster-receipt.json`; display metadata (title/clan/monogram/
//!   color/scale/home arena) ported from the frozen v0.91.2 `js/roster.js` +
//!   boss table; standing heights from `rokugan_sim::data::standing_height`.
//! * [`crate::data::ArenaTable`] — arena ids enumerated live from
//!   `assets/arenas/*.glb`; display names/subtitles/sky tints ported from the
//!   frozen `js/arena.js` and cross-checked against
//!   `rokugan_render::arenas::ARENAS` in tests (drift gate).
//! * [`crate::data::OutfitCatalog`] — parsed live from
//!   `art/True3d/wardrobe/catalog.json`.
//!
//! Bust portraits are discovered on disk (`assets/busts/<id>/<mood>.png`) so a
//! missing mood never crashes a screen; the UI falls back to the clan monogram.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// One fighter row for select/roster screens.
#[derive(Clone, Debug)]
pub struct FighterRow {
    /// Roster id, e.g. `"natsuko"` — the key used by sim/render assets.
    pub id: String,
    /// Display name (`"Hiruma Natsuko"`), from the receipt when present.
    pub name: String,
    /// epithet (`"Scout of the Kaiu Wall"`).
    pub title: &'static str,
    /// Clan or faction label.
    pub clan: &'static str,
    /// Single-kanji clan monogram (fallback art + select badge).
    pub mon: &'static str,
    /// Roster identity color as `#rrggbb` (js/roster.js).
    pub color: &'static str,
    /// Weapon id (yari/katana/…) for the detail pane.
    pub weapon: &'static str,
    /// Home arena id (drift-gated against [`ArenaTable`] in tests).
    pub home: &'static str,
    /// Visual scale factor from js/roster.js (informational; heights come
    /// from the sim's `STANDING_HEIGHT`).
    pub scale: f32,
    /// Indicates an arcade boss; all fighters can be selected.
    pub boss: bool,
    /// Standing height in meters (`rokugan_sim::data::standing_height`).
    pub height_m: f64,
}

impl FighterRow {
    /// Height formatted like the JS detail pane: `1.78 m`.
    #[must_use]
    pub fn height_label(&self) -> String {
        format!("{:.2} m", self.height_m)
    }
}

/// Presentation metadata ported from frozen `js/roster.js` (9 travelers +
/// `Hida Sachiko`) and the boss table (`boss_meta.json`, itself extracted from
/// js). Keyed by roster id. The id *list* is never trusted from here alone —
/// [`RosterData::load`] intersects with the receipt and the sim ROSTER.
const DISPLAY_META: &[(&str, Meta)] = &[
    (
        "natsuko",
        Meta {
            title: "Scout of the Kaiu Wall",
            clan: "Crab",
            mon: "蟹",
            color: "#c0272d",
            weapon: "yari",
            home: "kaiu_wall",
            scale: 0.95,
            boss: false,
        },
    ),
    (
        "rensei",
        Meta {
            title: "Duelist of the Kakita Academy",
            clan: "Crane",
            mon: "鶴",
            color: "#7fb4dc",
            weapon: "katana",
            home: "kakita_garden",
            scale: 0.97,
            boss: false,
        },
    ),
    (
        "shizue",
        Meta {
            title: "Tactician of the Lion",
            clan: "Lion",
            mon: "獅",
            color: "#e8b416",
            weapon: "katana",
            home: "lion_ford",
            scale: 1.02,
            boss: false,
        },
    ),
    (
        "haruki",
        Meta {
            title: "Shugenja of the Phoenix",
            clan: "Phoenix",
            mon: "鳳",
            color: "#e8781e",
            weapon: "bo",
            home: "phoenix_temple",
            scale: 0.98,
            boss: false,
        },
    ),
    (
        "mitsue",
        Meta {
            title: "Shinobi of Many Faces",
            clan: "Scorpion",
            mon: "蠍",
            color: "#b81f26",
            weapon: "tanto",
            home: "scorpion_rooftops",
            scale: 0.96,
            boss: false,
        },
    ),
    (
        "tamotsu",
        Meta {
            title: "Emissary of the Unicorn",
            clan: "Unicorn",
            mon: "麒",
            color: "#7e43b8",
            weapon: "yumi",
            home: "unicorn_steppe",
            scale: 1.0,
            boss: false,
        },
    ),
    (
        "sayo",
        Meta {
            title: "Wave-Woman Herbalist",
            clan: "Ronin",
            mon: "浪",
            color: "#9ac23a",
            weapon: "katana",
            home: "river_bridge",
            scale: 0.9,
            boss: false,
        },
    ),
    (
        "yosai",
        Meta {
            title: "Tattooed Monk of the Dragon",
            clan: "Dragon",
            mon: "刺",
            color: "#1f5fb0",
            weapon: "fists",
            home: "dragon_monastery",
            scale: 1.04,
            boss: false,
        },
    ),
    (
        "sachiko",
        Meta {
            title: "Veteran of the Wall",
            clan: "Crab",
            mon: "蟹",
            color: "#2142a8",
            weapon: "tetsubo",
            home: "kaiu_wall",
            scale: 1.0,
            boss: false,
        },
    ),
    // ---- bosses (js roster bosses / boss_meta.json) ----
    (
        "chihaya",
        Meta {
            title: "Pirate of the White Squid",
            clan: "Pirate",
            mon: "速",
            color: "#c22b2b",
            weapon: "kodachi",
            home: "squid_shrine",
            scale: 0.92,
            boss: true,
        },
    ),
    (
        "katsuo",
        Meta {
            title: "Maho-tsukai of the Squid Shrine",
            clan: "Pirate",
            mon: "血",
            color: "#e8e4da",
            weapon: "nodachi",
            home: "squid_shrine",
            scale: 1.06,
            boss: true,
        },
    ),
    (
        "akuro",
        Meta {
            title: "The Tattooed Traitor",
            clan: "Dragon",
            mon: "刺",
            color: "#1e3d28",
            weapon: "fists",
            home: "plains_of_thunder",
            scale: 1.05,
            boss: true,
        },
    ),
    (
        "gendo",
        Meta {
            title: "Magistrate of the Dragon",
            clan: "Dragon",
            mon: "龍",
            color: "#3f8f5a",
            weapon: "bo",
            home: "dragon_monastery",
            scale: 1.0,
            boss: false,
        },
    ),
    (
        "yasurugi",
        Meta {
            title: "The Silent Blade",
            clan: "Crane",
            mon: "鶴",
            color: "#6f7f96",
            weapon: "katana",
            home: "kakita_garden",
            scale: 1.0,
            boss: true,
        },
    ),
    (
        "shogen",
        Meta {
            title: "Old Lion of Kaze-no-Tani",
            clan: "Lion",
            mon: "獅",
            color: "#8f1f1a",
            weapon: "katana",
            home: "lion_ford",
            scale: 1.0,
            boss: true,
        },
    ),
];

#[derive(Clone, Copy)]
struct Meta {
    title: &'static str,
    clan: &'static str,
    mon: &'static str,
    color: &'static str,
    weapon: &'static str,
    home: &'static str,
    scale: f32,
    boss: bool,
}

fn meta_for(id: &str) -> Option<Meta> {
    DISPLAY_META.iter().find(|(k, _)| *k == id).map(|(_, m)| *m)
}

/// The roster as the UI sees it: receipt order, sim-verified ids, display meta.
#[derive(Clone, Debug)]
pub struct RosterData {
    /// Fighters in `roster-receipt.json` order (the canonical select order).
    pub fighters: Vec<FighterRow>,
}

/// Minimal shape of `art/True3d/roster-receipt.json`.
#[derive(Deserialize)]
struct Receipt {
    fighters: Vec<ReceiptFighter>,
}

#[derive(Deserialize)]
struct ReceiptFighter {
    id: String,
    #[serde(default)]
    name: Option<String>,
}

impl RosterData {
    /// Load from a repo root (the directory containing `art/` and `assets/`).
    ///
    /// # Errors
    /// Propagates IO/JSON errors; also errors when the receipt is missing or
    /// disagrees with `rokugan_sim::data::ROSTER` (drift gate — a roster that
    /// the sim cannot fight must not reach the select screen).
    pub fn load(repo_root: &Path) -> Result<Self, DataError> {
        let receipt_path = repo_root
            .join("art")
            .join("True3d")
            .join("roster-receipt.json");
        let text = std::fs::read_to_string(&receipt_path)
            .map_err(|e| DataError(format!("{}: {e}", receipt_path.display())))?;
        let receipt: Receipt =
            serde_json::from_str(&text).map_err(|e| DataError(format!("receipt JSON: {e}")))?;

        let mut fighters = Vec::with_capacity(receipt.fighters.len());
        for rf in receipt.fighters {
            // Drift gate 1: the sim must know this fighter (name/height/stats).
            let def = rokugan_sim::data::ROSTER
                .iter()
                .find(|f| f.id == rf.id)
                .ok_or_else(|| DataError(format!("unknown fighter {}", rf.id)))?;
            if fighters.iter().any(|f: &FighterRow| f.id == rf.id) {
                return Err(DataError(format!("duplicate fighter {}", rf.id)));
            }
            // Drift gate 2: display metadata must exist for every id.
            let m = meta_for(&rf.id)
                .ok_or_else(|| DataError(format!("no js display meta for '{}'", rf.id)))?;
            fighters.push(FighterRow {
                id: def.id.to_owned(),
                name: rf.name.unwrap_or_else(|| def.name.to_owned()),
                title: m.title,
                clan: m.clan,
                mon: m.mon,
                color: m.color,
                weapon: m.weapon,
                home: m.home,
                scale: m.scale,
                boss: m.boss,
                height_m: rokugan_sim::data::standing_height(&rf.id),
            });
        }
        if fighters.len() != rokugan_sim::data::ROSTER.len() {
            return Err(DataError(
                "receipt does not cover the simulation roster".into(),
            ));
        }
        Ok(Self { fighters })
    }

    /// Fighter row by id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&FighterRow> {
        self.fighters.iter().find(|f| f.id == id)
    }

    /// Index of an id (for cursor state).
    #[must_use]
    pub fn index_of(&self, id: &str) -> usize {
        self.fighters.iter().position(|f| f.id == id).unwrap_or(0)
    }
}

/// One arena row for the stage-select grid.
#[derive(Clone, Debug)]
pub struct ArenaRow {
    /// Arena id = GLB stem (e.g. `"kaiu_wall"`), matching render's `ARENAS`.
    pub id: String,
    /// Display name from js/arena.js (`"The Kaiu Wall"`).
    pub name: &'static str,
    /// One-line subtitle from js/arena.js.
    pub sub: &'static str,
    /// Sky gradient top/bottom as `#rrggbb` (js/arena.js), for card art.
    pub sky: (&'static str, &'static str),
}

/// Display metadata ported from frozen `js/arena.js`. Ids are enumerated live
/// from `assets/arenas/*.glb`; the table only supplies names/tints and is
/// drift-gated in tests against both the GLB list and render's `ARENAS`.
const ARENA_META: &[(
    &str,
    &'static str,
    &'static str,
    (&'static str, &'static str),
)] = &[
    (
        "kaiu_wall",
        "The Kaiu Wall",
        "Crab battlements at dusk",
        ("#2a1f3a", "#c4643a"),
    ),
    (
        "kakita_garden",
        "Kakita Dueling Garden",
        "Crane sand and sakura",
        ("#7ab0e0", "#ffe3ec"),
    ),
    (
        "dragon_monastery",
        "Mountain Monastery",
        "Dragon terrace above the clouds",
        ("#3a6a9a", "#d8e8f0"),
    ),
    (
        "lion_ford",
        "The Ford Camp",
        "Lion war camp on the river",
        ("#5a8ac8", "#f8d890"),
    ),
    (
        "phoenix_temple",
        "Temple of the Sacred Flame",
        "Phoenix courtyard",
        ("#3a1020", "#ff7a30"),
    ),
    (
        "scorpion_rooftops",
        "Rooftops of Ryoko Owari",
        "Scorpion city by lantern light",
        ("#0a0a1e", "#3a1a3a"),
    ),
    (
        "unicorn_steppe",
        "Steppe Camp",
        "Unicorn horse lines",
        ("#4a8ad0", "#f0e8c0"),
    ),
    (
        "river_bridge",
        "Herb-Village Bridge",
        "A wave-woman's river",
        ("#2a4a3a", "#a8d0a0"),
    ),
    (
        "squid_shrine",
        "The White Squid Shrine",
        "Pirate cove islet",
        ("#1a3a5a", "#8ac0d8"),
    ),
    (
        "plains_of_thunder",
        "Plains of Thunder",
        "Tainted ruins where the roads end",
        ("#120a1a", "#4a2a5a"),
    ),
];

/// Arena list for stage select: live GLB enumeration + ported display table.
#[derive(Clone, Debug)]
pub struct ArenaTable {
    pub arenas: Vec<ArenaRow>,
}

impl ArenaTable {
    /// Enumerate `assets/arenas/*.glb` (sorted) and join with the display
    /// table. An arena without display metadata is rejected.
    ///
    /// # Errors
    /// IO errors reading `assets/arenas` or missing display metadata.
    pub fn load(repo_root: &Path) -> Result<Self, DataError> {
        let dir = repo_root.join("assets").join("arenas");
        let mut ids: Vec<String> = std::fs::read_dir(&dir)
            .map_err(|e| DataError(format!("{}: {e}", dir.display())))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "glb"))
            .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        ids.sort();
        let arenas = ids
            .into_iter()
            .map(|id| {
                let (_, name, sub, sky) = ARENA_META
                    .iter()
                    .find(|(key, ..)| *key == id)
                    .ok_or_else(|| DataError(format!("missing arena display metadata for {id}")))?;
                Ok(ArenaRow {
                    id,
                    name,
                    sub,
                    sky: *sky,
                })
            })
            .collect::<Result<Vec<_>, DataError>>()?;
        Ok(Self { arenas })
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&ArenaRow> {
        self.arenas.iter().find(|a| a.id == id)
    }
}

/// One wardrobe outfit row (catalog.json).
#[derive(Clone, Debug, Deserialize)]
pub struct OutfitRow {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub file: String,
    /// `"preview"` etc. — shown as a badge; previews may not be equippable
    /// yet (the Rust port has no GLB wardrobe loader).
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub slots: Vec<String>,
}

/// Wardrobe catalog parsed from `art/True3d/wardrobe/catalog.json`.
#[derive(Clone, Debug, Deserialize)]
pub struct OutfitCatalog {
    #[serde(default)]
    pub version: u32,
    /// fighter id -> outfits (catalog order).
    pub fighters: BTreeMap<String, Vec<OutfitRow>>,
}

impl OutfitCatalog {
    /// # Errors
    /// IO/JSON errors.
    pub fn load(repo_root: &Path) -> Result<Self, DataError> {
        let path = repo_root
            .join("art")
            .join("True3d")
            .join("wardrobe")
            .join("catalog.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| DataError(format!("{}: {e}", path.display())))?;
        serde_json::from_str(&text).map_err(|e| DataError(format!("catalog JSON: {e}")))
    }

    /// Outfits for a fighter (empty slice when unknown).
    #[must_use]
    pub fn outfits_for(&self, fighter_id: &str) -> &[OutfitRow] {
        self.fighters.get(fighter_id).map_or(&[], Vec::as_slice)
    }
}

/// Where errors come from while loading UI data.
#[derive(Debug)]
pub struct DataError(pub String);

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ui data: {}", self.0)
    }
}

impl std::error::Error for DataError {}

/// Locate the repo root the same way `rokugan_render::repo_root` does:
/// `ROKUGAN_ROOT` env, else walk up from `CARGO_MANIFEST_DIR`. Used by tests
/// and the offscreen example; the app passes its own root at init.
#[must_use]
pub fn repo_root() -> Option<PathBuf> {
    let ok = |p: &Path| p.join("assets").join("arenas").is_dir();
    if let Some(r) = std::env::var_os("ROKUGAN_ROOT").map(PathBuf::from) {
        if ok(&r) {
            return Some(r);
        }
    }
    let mut cur = Path::new(env!("CARGO_MANIFEST_DIR")).parent();
    while let Some(p) = cur {
        if ok(p) {
            return Some(p.to_path_buf());
        }
        cur = p.parent();
    }
    None
}

/// Available bust moods on disk for a fighter (`assets/busts/<id>/*.png`).
/// Discovery is live so art changes never require a UI rebuild.
#[must_use]
pub fn bust_moods(repo_root: &Path, fighter_id: &str) -> Vec<String> {
    let dir = repo_root.join("assets").join("busts").join(fighter_id);
    let mut moods: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
                .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
                .collect()
        })
        .unwrap_or_default();
    moods.sort();
    moods
}

/// Path of a specific bust mood if it exists.
#[must_use]
pub fn bust_path(repo_root: &Path, fighter_id: &str, mood: &str) -> Option<PathBuf> {
    let p = repo_root
        .join("assets")
        .join("busts")
        .join(fighter_id)
        .join(format!("{mood}.png"));
    p.is_file().then_some(p)
}

/// Path of a stage thumbnail if it exists (`assets/stages/<id>.webp`).
#[must_use]
pub fn stage_thumb_path(repo_root: &Path, arena_id: &str) -> Option<PathBuf> {
    for ext in ["webp", "png"] {
        let p = repo_root
            .join("assets")
            .join("stages")
            .join(format!("{arena_id}.{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        repo_root().expect("repo root discoverable from CARGO_MANIFEST_DIR")
    }

    #[test]
    fn roster_loads_fifteen_and_matches_sim() {
        let r = RosterData::load(&root()).unwrap();
        assert_eq!(r.fighters.len(), 15, "receipt must list 15 fighters");
        // Sim agreement (ids + names) — drift gate.
        for f in &r.fighters {
            let def = rokugan_sim::data::fighter_def(&f.id);
            assert_eq!(def.id, f.id);
            assert!(
                f.height_m > 1.0 && f.height_m < 2.5,
                "height sane for {}",
                f.id
            );
        }
    }

    #[test]
    fn display_meta_covers_every_receipt_id() {
        let r = RosterData::load(&root()).unwrap();
        assert_eq!(DISPLAY_META.len(), 15);
        for f in &r.fighters {
            assert!(meta_for(&f.id).is_some(), "missing meta {}", f.id);
        }
    }

    #[test]
    fn arenas_match_glb_list_and_render_table() {
        let t = ArenaTable::load(&root()).unwrap();
        assert_eq!(t.arenas.len(), 10, "assets/arenas must hold 10 GLBs");
        // Drift gate vs render's arena table (dev-dep).
        for a in &t.arenas {
            let def = rokugan_render::arena_def(&a.id).unwrap();
            assert_eq!(def.id, a.id);
            assert_eq!(a.name, def.name, "display name drift for {}", a.id);
        }
        // Every home arena referenced by roster meta exists.
        let r = RosterData::load(&root()).unwrap();
        for f in &r.fighters {
            assert!(t.get(f.home).is_some(), "home arena {} missing", f.home);
        }
    }

    #[test]
    fn catalog_parses_and_covers_roster() {
        let c = OutfitCatalog::load(&root()).unwrap();
        let r = RosterData::load(&root()).unwrap();
        assert_eq!(c.fighters.len(), 15);
        for f in &r.fighters {
            assert!(!c.outfits_for(&f.id).is_empty(), "no outfits for {}", f.id);
        }
    }

    #[test]
    fn bust_discovery_finds_neutral_everywhere() {
        let r = RosterData::load(&root()).unwrap();
        for f in &r.fighters {
            let moods = bust_moods(&root(), &f.id);
            assert!(
                moods.contains(&"neutral".to_string()),
                "no neutral bust for {}: {moods:?}",
                f.id
            );
        }
    }
}
