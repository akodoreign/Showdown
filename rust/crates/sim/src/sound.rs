//! Port of `js/audio.js` swing-sound selection — `attackMaterial` (the
//! no-projectile branch, audio.js:21-35) and `swingSound` (audio.js:37-40).
//!
//! The projectile branch of `attackMaterial` and the impact/guard/release
//! tables fire from Match's hit resolution (P7) — not ported here. These two
//! functions are read by `runMove`'s swing sfx (fighter.js:376-379).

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
    if m.kick || m.guard == "throw" || name_has_kick || f.disarmed || f.def.weapon == "fists" {
        return "body";
    }
    match f.def.weapon {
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