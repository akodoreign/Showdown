//! Arena definitions and their lighting environments.
//!
//! The table is the v0.91.2 `ARENAS` list (js/arena.js) carried over as
//! data: id, name, diorama yaw, sky/fog/sun colours and the dark/night
//! flags. [`Environment::for_arena`] turns it into the upgraded key / fill /
//! rim light rig, sky gradient and fog the renderer consumes (ADR-012: the
//! JS lighting is a reference, not a parity target).

use glam::Vec3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArenaDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Diorama yaw in degrees (js/arena.js `holder.rotation.y`).
    pub yaw_deg: f32,
    /// `sky[0]` (zenith) and `sky[1]` (horizon), sRGB hex.
    pub sky: [u32; 2],
    pub fog: u32,
    pub light: u32,
    pub dark: bool,
    pub night: bool,
}

const fn a(id: &'static str, name: &'static str, yaw_deg: f32, sky: [u32; 2], fog: u32, light: u32, dark: bool, night: bool) -> ArenaDef {
    ArenaDef { id, name, yaw_deg, sky, fog, light, dark, night }
}

pub const ARENAS: [ArenaDef; 10] = [
    a("kaiu_wall", "The Kaiu Wall", 90.0, [0x2a1f3a, 0xc4643a], 0x5a3a3a, 0xffc89a, true, false),
    a("kakita_garden", "Kakita Dueling Garden", 0.0, [0x35699c, 0xe2a6ae], 0xbc9da8, 0xfff4ee, false, false),
    a("dragon_monastery", "Mountain Monastery", 0.0, [0x3a6a9a, 0xd8e8f0], 0xc8d8e0, 0xffffff, false, false),
    a("lion_ford", "The Ford Camp", 0.0, [0x5a8ac8, 0xf8d890], 0xe8d8a8, 0xfff0cc, false, false),
    a("phoenix_temple", "Temple of the Sacred Flame", 0.0, [0x3a1020, 0xff7a30], 0x6a2a20, 0xffb070, true, false),
    a("scorpion_rooftops", "Rooftops of Ryoko Owari", 90.0, [0x101b3a, 0x593652], 0x402c4b, 0xff9a7a, false, true),
    a("unicorn_steppe", "Steppe Camp", 0.0, [0x4a8ad0, 0xf0e8c0], 0xd8d0a8, 0xfff8e0, false, false),
    a("river_bridge", "Herb-Village Bridge", 0.0, [0x2a4a3a, 0xa8d0a0], 0x90b090, 0xf0ffe0, false, false),
    a("squid_shrine", "The White Squid Shrine", 0.0, [0x1a3a5a, 0x8ac0d8], 0x6a90a8, 0xe0f0ff, false, false),
    a("plains_of_thunder", "Plains of Thunder", 0.0, [0x182544, 0x5c4777], 0x433b59, 0xc8a0ff, false, true),
];

pub fn arena_def(id: &str) -> Option<&'static ArenaDef> {
    ARENAS.iter().find(|d| d.id == id)
}

/// sRGB-encoded `0xRRGGBB` to linear RGB.
pub fn srgb_hex(hex: u32) -> Vec3 {
    let c = |v: u32| srgb_to_linear(((hex >> v) & 0xff) as f32 / 255.0);
    Vec3::new(c(16), c(8), c(0))
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// Everything lighting- and atmosphere-related for one frame. Colours are
/// linear RGB with intensity folded in; directions point *toward* the light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Environment {
    pub sky_zenith: Vec3,
    pub sky_horizon: Vec3,
    pub ground: Vec3,
    pub fog: Vec3,
    pub key_dir: Vec3,
    pub key_color: Vec3,
    pub fill_dir: Vec3,
    pub fill_color: Vec3,
    pub rim_dir: Vec3,
    pub rim_color: Vec3,
    pub ambient_sky: Vec3,
    pub ambient_ground: Vec3,
    /// Fog starts this far from the camera (metres) ...
    pub fog_start: f32,
    /// ... and thickens with this exponential density (1/m).
    pub fog_density: f32,
    pub exposure: f32,
    /// Multiplier on the direct light fighters receive (keeps them readable
    /// on dark stages — the upgraded successor of the JS "noon" rig).
    pub fighter_light: f32,
    /// Strength of direct lighting on the arena's baked-light textures
    /// (0 = unlit albedo, 1 = fully lit like the fighters).
    pub arena_lit: f32,
    /// Dramatic color mix for the painted plate and floor only (0 = off).
    /// This does not change lights, fog, exposure or fighter shading.
    pub paint_dim: f32,
}

impl Environment {
    /// A neutral daylight studio (no arena).
    pub fn neutral() -> Environment {
        Environment::from_colors(srgb_hex(0x6a8fbf), srgb_hex(0xdfe6ee), srgb_hex(0xc8d0d8), srgb_hex(0xfff4e8), false, false)
    }

    pub fn for_arena(def: &ArenaDef) -> Environment {
        Environment::from_colors(srgb_hex(def.sky[0]), srgb_hex(def.sky[1]), srgb_hex(def.fog), srgb_hex(def.light), def.dark, def.night)
    }

    fn from_colors(zenith: Vec3, horizon: Vec3, fog: Vec3, light: Vec3, dark: bool, night: bool) -> Environment {
        let lum = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        // Normalise a tint to unit luminance so intensity is set separately.
        let tint = |c: Vec3| c / lum(c).max(1e-4);
        let (key_i, amb_i, rim_i) = if night {
            (2.15, 0.45, 2.0)
        } else if dark {
            (2.4, 0.45, 2.0)
        } else {
            (3.0, 0.65, 1.6)
        };
        let key_tint = tint(light).lerp(Vec3::ONE, 0.35);
        let sky_tint = tint(zenith.lerp(horizon, 0.5)).lerp(Vec3::ONE, 0.5);
        // Front-left key from the JS arena: cast shadows fall upstage,
        // leaving the contact shadows to anchor fighters on the near floor.
        Environment {
            sky_zenith: zenith,
            sky_horizon: horizon,
            ground: fog * 0.55,
            fog,
            key_dir: Vec3::new(-6.0, 14.0, 10.0).normalize(),
            key_color: key_tint * key_i,
            fill_dir: Vec3::new(0.7, 0.25, 0.65).normalize(),
            fill_color: sky_tint * (key_i * 0.22),
            rim_dir: Vec3::new(0.55, 0.45, -0.7).normalize(),
            rim_color: tint(light.lerp(horizon, 0.5)).lerp(Vec3::ONE, 0.3) * rim_i,
            ambient_sky: sky_tint * amb_i,
            ambient_ground: tint(fog).lerp(Vec3::ONE, 0.4) * (amb_i * 0.45),
            fog_start: 9.5,
            fog_density: if night { 0.065 } else { 0.075 },
            exposure: if night { 1.25 } else if dark { 1.1 } else { 1.0 },
            fighter_light: if night { 1.35 } else if dark { 1.15 } else { 1.0 },
            arena_lit: 0.65,
            paint_dim: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_the_arena_files() {
        let Some(root) = crate::assets::repo_root() else { return };
        for d in &ARENAS {
            assert!(root.join(format!("assets/arenas/{}.glb", d.id)).is_file(), "{} has no GLB", d.id);
        }
        assert_eq!(arena_def("kakita_garden").unwrap().name, "Kakita Dueling Garden");
        assert!(arena_def("nope").is_none());
    }

    #[test]
    fn srgb_decode() {
        assert_eq!(srgb_hex(0x000000), Vec3::ZERO);
        assert!(srgb_hex(0xffffff).abs_diff_eq(Vec3::ONE, 1e-6));
        // sRGB 0.5 is ~0.214 linear.
        assert!((srgb_hex(0x808080).x - 0.2158).abs() < 1e-3);
    }

    #[test]
    fn key_projects_cast_shadows_upstage() {
        for e in ARENAS.iter().map(Environment::for_arena).chain([Environment::neutral()]) {
            // Ground displacement of a shadow cast by a point one metre above it.
            let shadow = Vec3::Y - e.key_dir / e.key_dir.y;
            assert!(shadow.z < 0.0, "cast shadow points toward the camera: {shadow}");
            assert!(shadow.x > 0.0 && shadow.length() < 1.0, "cast shadow is too raking: {shadow}");
        }
    }

    #[test]
    fn environments_are_finite_and_normalised() {
        for d in &ARENAS {
            let e = Environment::for_arena(d);
            for v in [e.key_dir, e.fill_dir, e.rim_dir] {
                assert!((v.length() - 1.0).abs() < 1e-5);
            }
            assert!(e.key_color.is_finite() && e.key_color.min_element() > 0.0);
            assert!(e.rim_dir.z < 0.0, "rim comes from behind");
        }
    }
}
