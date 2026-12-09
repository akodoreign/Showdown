//! Story-only combat definition. Never added to the selectable roster.
use crate::model::{EMPTY_SPECIAL, FighterDef, Proj, Special, Stats};

pub static TRUE_FORM: FighterDef = FighterDef {
    id: "iuchiban",
    name: "Iuchiban the Heartless",
    weapon: "fists",
    stats: Stats {
        hp: 1600.0,
        walk: 3.4,
        power: 1.0,
        defense: 1.0,
    },
    specials: [EMPTY_SPECIAL; 4],
    super_move: BOX_OF_FACES,
    quotes: ["Bodies are cheap."; 3],
};

/// One unbuffered story-AI command. Ordinary AI and players cannot choose these
/// from the roster; the app supplies the run-dependent donor and mask order.
#[derive(Clone, Copy, Debug)]
pub enum Cast {
    Stolen {
        source: &'static FighterDef,
        special: &'static Special,
    },
    HeartlessGrasp,
    BloodScript,
    BoxOfFaces([&'static str; 3]),
}

/// Choose three fighters in elimination order, favoring distinct sounds even
/// when several eliminated fighters use the same weapon material.
pub fn box_mask_sources(eliminated: &[&'static str]) -> [&'static str; 3] {
    use crate::{data::fighter_def, sound::weapon_material};
    let mut masks = ["natsuko", "sachiko", "rensei"];
    let mut count = 0;
    // Append defaults for a custom bracket with fewer than three materials.
    for id in eliminated.iter().copied().chain(masks) {
        let material = weapon_material(fighter_def(id).weapon);
        if !masks[..count]
            .iter()
            .any(|id| weapon_material(fighter_def(id).weapon) == material)
        {
            masks[count] = id;
            count += 1;
            if count == masks.len() {
                break;
            }
        }
    }
    masks
}

pub const GRASP_RANGE: f64 = 1.12;
pub const BOX_RANGE: f64 = 2.25;
pub(crate) const MASK_FRAMES: [f64; 3] = [1.0, 9.0, 17.0];

pub(crate) static HEARTLESS_GRASP: Special = Special {
    id: "heartless_grasp",
    name: "Heartless Grasp",
    mv_type: "grab",
    anim: "grab",
    startup: 18.0,
    recovery: 26.0,
    dmg: Some(65.0),
    range: Some(GRASP_RANGE),
    color: Some(0xfa3453),
    ..EMPTY_SPECIAL
};

pub(crate) static BLOOD_SCRIPT: Special = Special {
    id: "blood_script",
    name: "Blood Script",
    mv_type: "projectile",
    anim: "cast",
    startup: 19.0,
    recovery: 25.0,
    proj: Some(Proj {
        kind: "blood_script",
        speed: [9.0, 10.0, 11.0],
        dmg: 80.0,
        life: 1.1,
        size: 0.26,
        color: 0xfa3453,
        ground: true,
        low: true,
        arc: false,
        count: None,
        spread: None,
        hits: None,
        effect: None,
    }),
    ..EMPTY_SPECIAL
};

const BOX_OF_FACES: Special = Special {
    id: "box_of_faces",
    name: "Box of Faces",
    mv_type: "mask_sequence",
    anim: "cast",
    startup: 24.0,
    active: Some(17.0),
    recovery: 34.0,
    dmg: Some(225.0),
    hits: Some(3.0),
    ..EMPTY_SPECIAL
};
