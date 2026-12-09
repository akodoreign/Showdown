//! Port of `js/audio.js` material / sound-name selection.
//!
//! Two halves, split by who calls them:
//!   - `attack_material` (move branch) + `swing_sound` — read by `runMove`'s
//!     swing sfx (fighter.js:376-379), ported with the move layer (P5a).
//!   - `attack_material_projectile` + `impact_sound` + `guard_sound` +
//!     `release_sound` — fire from Match's hit resolution (`hit`/`clash`) and
//!     projectile release (`spawnProjectile`/`updateProjectiles`), ported with
//!     the P7 hit group. All are pure functions of move/projectile/weapon data
//!     (no rng, no state), so they gate directly against audio.js.
//!
//! The four P7 functions take the exact fields JS reads as primitives rather
//! than `&Fighter`/`&Move`: `hit` holds the defender as `&mut Fighter`, and
//! passing `disarmed`/`weapon` by value keeps the call borrow-clean while the
//! output stays bit-identical to the JS (the gate proves it).

use crate::fighter::{Fighter, Move};

/// `attackMaterial(fighter, move)` — move branch only.
///
/// JS `/kick/i.test(move.name)` is a case-insensitive substring search; the
/// normal names are ASCII, so `to_ascii_lowercase().contains("kick")` is exact.
pub fn attack_material(f: &Fighter, m: &Move) -> &'static str {
    if m.breath.is_some() {
        return "element";
    }
    let name_has_kick = m.name.to_ascii_lowercase().contains("kick");
    let weapon = m.borrowed_weapon.unwrap_or(if f.disarmed { "fists" } else { f.def.weapon });
    if m.kick || m.guard == "throw" || name_has_kick { return "body"; }
    weapon_material(weapon)
}

pub(crate) fn weapon_material(weapon: &str) -> &'static str {
    match weapon {
        "fists" => "body",
        "yari" => "spear",
        "tetsubo" => "club",
        "bo" | "yumi" => "wood",
        _ => "edge",
    }
}

/// `swingSound(fighter, move)` (audio.js:37-40).
///
/// `None` where JS returns undefined: SWINGS (audio.js:3) has no 'element'
/// entry, so a breath move yields undefined. runMove's `!m.breath` guard
/// (:376) already excludes breath moves — belt and suspenders.
pub fn swing_sound(f: &Fighter, m: &Move) -> Option<&'static str> {
    let material = attack_material(f, m);
    if material == "edge" && (m.heavy || m.super_move) {
        return Some("bladeHeavy");
    }
    match material {
        "edge" => Some("bladeSwing"),
        "spear" => Some("spearSwing"),
        "wood" => Some("staffSwing"),
        "club" => Some("clubSwing"),
        "body" => Some("unarmedSwing"),
        _ => None,
    }
}

// ---- P7 hit-group material / sound-name helpers (audio.js:4-10, 21-56) ----
//
// IMPACTS (audio.js:4) and RELEASES (audio.js:5-10) as total matches; the
// `None` arm mirrors JS `TABLE[key]` evaluating to undefined.

/// IMPACTS table lookup (audio.js:4).
fn impacts(material: &str) -> Option<&'static str> {
    match material {
        "spear" => Some("spearHit"),
        "wood" => Some("woodHit"),
        "club" => Some("clubHit"),
        "arrow" => Some("arrowHit"),
        "element" => Some("impactDust"),
        _ => None,
    }
}

/// RELEASES table lookup (audio.js:5-10).
fn releases(kind: &str) -> Option<&'static str> {
    match kind {
        "arrow" => Some("bowRelease"),
        "spear" => Some("spearSwing"),
        "tanto" => Some("bladeSwing"),
        "shuriken" => Some("shurikenThrow"),
        "fire" => Some("fireball"),
        "void" => Some("voidRush"),
        "wave" => Some("waterRush"),
        "tide" => Some("waterRush"),
        "blood" | "blood_script" => Some("waterRush"),
        "raven" => Some("wingRush"),
        "coin" => Some("coinFlip"),
        "notes" => Some("songCast"),
        "crescent" => Some("bladeHeavy"),
        "quake" => Some("impactDust"),
        "pouch" => Some("looseThrow"),
        "net" => Some("looseThrow"),
        "powder" => Some("looseThrow"),
        _ => None,
    }
}

/// `attackMaterial(fighter, move, projectile)` — the PROJECTILE branch
/// (audio.js:22-28). A live projectile's material is a pure function of its
/// `kind`; the move branch ([`attack_material`]) only runs when there is no
/// projectile. `hit`/`updateProjectiles` dispatch on projectile presence
/// exactly as the JS `if (projectile)` does.
pub fn attack_material_projectile(kind: &str) -> &'static str {
    match kind {
        "arrow" => "arrow",
        "spear" => "spear",
        "tanto" | "shuriken" | "crescent" => "edge",
        "coin" | "net" | "pouch" | "powder" => "body",
        // fire/void/wave/tide/blood/raven/... and any unmapped kind.
        _ => "element",
    }
}

/// `impactSound(material, heavy, armored)` (audio.js:42-47).
///
/// `None` mirrors JS `IMPACTS[material]` being undefined for an unmapped key;
/// every material `attack_material`/`attack_material_projectile` produces is
/// mapped, so in practice this is always `Some`.
pub fn impact_sound(material: &str, heavy: bool, armored: bool) -> Option<&'static str> {
    if armored && material != "element" {
        return Some("armorHit");
    }
    if material == "edge" {
        return Some(if heavy { "hitHeavy" } else { "hit" });
    }
    if material == "body" {
        return Some(if heavy { "bodyHeavy" } else { "punch" });
    }
    impacts(material)
}

/// `guardSound(material, defender)` (audio.js:49-54). The two defender fields
/// JS reads are passed directly.
pub fn guard_sound(material: &str, disarmed: bool, weapon: &str) -> &'static str {
    if material == "body" || disarmed || weapon == "fists" {
        return "blockSoft";
    }
    if material == "element" {
        return "impactDust";
    }
    if material == "wood" || weapon == "bo" || weapon == "yumi" {
        return "woodGuard";
    }
    "block"
}

/// `releaseSound(kind)` (audio.js:56) — `RELEASES[kind] ?? 'throw'`.
pub fn release_sound(kind: &str) -> &'static str {
    releases(kind).unwrap_or("throw")
}