//! materials_parity.rs — U1-P7 gate: the material / sound-name helpers in
//! `sound.rs` that fire from Match's hit resolution and projectile release.
//!
//! Oracle: `node rust/tools/probe_materials.mjs` imports the REAL js/audio.js
//! `attackMaterial` / `impactSound` / `guardSound` / `releaseSound`
//! (audio.js:21-56) and records (inputs, output) vectors. These four helpers
//! are pure — no rng, no state — so the gate is a direct input->output mirror:
//!
//!   - `attack_material_projectile(kind)`  <- audio.js:22-28 (projectile branch)
//!   - `impact_sound(material, heavy, armored)` <- audio.js:42-47 (+ IMPACTS)
//!   - `guard_sound(material, disarmed, weapon)` <- audio.js:49-54
//!   - `release_sound(kind)`               <- audio.js:56 (+ RELEASES ?? 'throw')
//!
//! The vectors are flat `{id, fn, ...inputs, out}` objects; `out == null` pins
//! the JS `IMPACTS[key] === undefined` path for `impact_sound`. The move branch
//! of attackMaterial + swingSound already ship (P5a, gated via runMove) and are
//! not re-gated here.
//!
//! Regenerate after ANY change to js/audio.js.

use rokugan_sim::sound::{attack_material_projectile, guard_sound, impact_sound, release_sound};

// ------------------------------------------------------------- flat JSON read
// The materials vectors are flat objects of scalars (string / bool / null), so
// a compact field parser suffices. Strings still decode \uXXXX + UTF-8 so a
// future CJK-bearing vector would not silently misparse.

#[derive(Debug, Clone)]
enum FJ {
    Str(String),
    Bool(bool),
    Null,
}

fn utf8_width(b0: u8) -> usize {
    if b0 < 0x80 {
        1
    } else if b0 >> 5 == 0b110 {
        2
    } else if b0 >> 4 == 0b1110 {
        3
    } else if b0 >> 3 == 0b11110 {
        4
    } else {
        1
    }
}

fn parse_str(b: &[u8], mut i: usize) -> (String, usize) {
    assert_eq!(b[i], b'"');
    i += 1;
    let mut s = String::new();
    while b[i] != b'"' {
        if b[i] == b'\\' {
            i += 1;
            match b[i] {
                b'n' => s.push('\n'),
                b't' => s.push('\t'),
                b'r' => s.push('\r'),
                b'u' => {
                    let hex = std::str::from_utf8(&b[i + 1..i + 5]).unwrap();
                    let cp = u32::from_str_radix(hex, 16).unwrap();
                    s.push(char::from_u32(cp).unwrap());
                    i += 4;
                }
                other => s.push(other as char),
            }
            i += 1;
        } else {
            let w = utf8_width(b[i]);
            let chunk = std::str::from_utf8(&b[i..i + w]).unwrap_or_else(|e| panic!("bad utf-8: {e}"));
            s.push_str(chunk);
            i += w;
        }
    }
    (s, i + 1)
}

fn parse_fields(line: &str) -> Vec<(String, FJ)> {
    let b = line.as_bytes();
    let mut i = 0;
    let mut fields = Vec::new();
    assert_eq!(b[i], b'{', "expected '{{'");
    i += 1;
    loop {
        while i < b.len() && (b[i] as char).is_ascii_whitespace() {
            i += 1;
        }
        if b[i] == b'}' {
            break;
        }
        if b[i] == b',' {
            i += 1;
            continue;
        }
        assert_eq!(b[i], b'"', "expected key quote at {i}");
        let (k, ni) = parse_str(b, i);
        i = ni;
        while i < b.len() && (b[i] as char).is_ascii_whitespace() {
            i += 1;
        }
        assert_eq!(b[i], b':', "expected ':' after key {k}");
        i += 1;
        while i < b.len() && (b[i] as char).is_ascii_whitespace() {
            i += 1;
        }
        let v = if b[i] == b'"' {
            let (s, ni) = parse_str(b, i);
            i = ni;
            FJ::Str(s)
        } else if b[i..].starts_with(b"true") {
            i += 4;
            FJ::Bool(true)
        } else if b[i..].starts_with(b"false") {
            i += 5; // "false" is 5 bytes (true/null are 4)
            FJ::Bool(false)
        } else if b[i..].starts_with(b"null") {
            i += 4;
            FJ::Null
        } else {
            panic!("bad value at {i}: {:?}", &line[i..(i + 8).min(line.len())]);
        };
        fields.push((k, v));
    }
    fields
}

fn get<'a>(fields: &'a [(String, FJ)], key: &str) -> &'a FJ {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .unwrap_or_else(|| panic!("missing field {key}"))
}
fn as_str(fj: &FJ) -> &str {
    match fj {
        FJ::Str(s) => s,
        other => panic!("expected string, got {other:?}"),
    }
}
fn as_bool(fj: &FJ) -> bool {
    match fj {
        FJ::Bool(b) => *b,
        other => panic!("expected bool, got {other:?}"),
    }
}

fn load(name: &str) -> Vec<(String, Vec<(String, FJ)>)> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let text = std::fs::read_to_string(format!("{path}{name}")).unwrap_or_else(|e| panic!("read {name}: {e}"));
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let fields = parse_fields(l);
            let id = match get(&fields, "id") {
                FJ::Str(s) => s.clone(),
                _ => panic!("id must be a string"),
            };
            (id, fields)
        })
        .collect()
}

/// The recorded `out` for a vector id: `None` == the JS returned undefined.
fn out_of<'a>(vectors: &'a [(String, Vec<(String, FJ)>)], id: &str) -> Option<&'a str> {
    let (_, fields) = vectors.iter().find(|(vid, _)| vid == id).unwrap_or_else(|| panic!("no vector {id}"));
    match get(fields, "out") {
        FJ::Null => None,
        FJ::Str(s) => Some(s.as_str()),
        other => panic!("{id}: out must be string or null, got {other:?}"),
    }
}

// ------------------------------------------------------------------- the gate

#[test]
fn materials_match_oracle() {
    let vectors = load("materials-vectors.jsonl");
    let mut n = 0;
    for (id, fields) in &vectors {
        n += 1;
        let fname = as_str(get(fields, "fn"));
        let expected: Option<&str> = match get(fields, "out") {
            FJ::Null => None,
            FJ::Str(s) => Some(s.as_str()),
            other => panic!("{id}: out must be string or null, got {other:?}"),
        };
        let got: Option<&str> = match fname {
            "attackMaterialProj" => Some(attack_material_projectile(as_str(get(fields, "kind")))),
            "impactSound" => impact_sound(
                as_str(get(fields, "material")),
                as_bool(get(fields, "heavy")),
                as_bool(get(fields, "armored")),
            ),
            "guardSound" => Some(guard_sound(
                as_str(get(fields, "material")),
                as_bool(get(fields, "disarmed")),
                as_str(get(fields, "weapon")),
            )),
            "releaseSound" => Some(release_sound(as_str(get(fields, "kind")))),
            other => panic!("{id}: unknown fn {other}"),
        };
        assert_eq!(expected, got, "{id} ({fname}): output mismatch");
    }
    assert_eq!(n, 125, "materials vector count");
}

#[test]
fn materials_coverage() {
    let vectors = load("materials-vectors.jsonl");
    assert_eq!(vectors.len(), 125, "total materials vector count");
    let count_fn = |f: &str| vectors.iter().filter(|(_, fl)| as_str(get(fl, "fn")) == f).count();
    assert_eq!(count_fn("attackMaterialProj"), 19, "projectile-material count");
    assert_eq!(count_fn("impactSound"), 32, "impact count (8 materials x 2 x 2)");
    assert_eq!(count_fn("guardSound"), 56, "guard count (7 x 2 x 4)");
    assert_eq!(count_fn("releaseSound"), 18, "release count (17 + fallback)");

    // attackMaterial projectile branch — every mapping + the element fallback.
    assert_eq!(out_of(&vectors, "matproj.arrow"), Some("arrow"));
    assert_eq!(out_of(&vectors, "matproj.spear"), Some("spear"));
    for k in ["tanto", "shuriken", "crescent"] {
        assert_eq!(out_of(&vectors, &format!("matproj.{k}")), Some("edge"), "{k} -> edge");
    }
    for k in ["coin", "net", "pouch", "powder"] {
        assert_eq!(out_of(&vectors, &format!("matproj.{k}")), Some("body"), "{k} -> body");
    }
    for k in ["fire", "void", "wave", "tide", "blood", "raven", "quake", "notes", "bolt", "xyz"] {
        assert_eq!(out_of(&vectors, &format!("matproj.{k}")), Some("element"), "{k} -> element");
    }

    // impactSound — edge/body heavy+light, IMPACTS table, armorHit, undefined.
    assert_eq!(out_of(&vectors, "imp.edge.false.false"), Some("hit"));
    assert_eq!(out_of(&vectors, "imp.edge.true.false"), Some("hitHeavy"));
    assert_eq!(out_of(&vectors, "imp.body.false.false"), Some("punch"));
    assert_eq!(out_of(&vectors, "imp.body.true.false"), Some("bodyHeavy"));
    assert_eq!(out_of(&vectors, "imp.spear.false.false"), Some("spearHit"));
    assert_eq!(out_of(&vectors, "imp.wood.false.false"), Some("woodHit"));
    assert_eq!(out_of(&vectors, "imp.club.false.false"), Some("clubHit"));
    assert_eq!(out_of(&vectors, "imp.arrow.false.false"), Some("arrowHit"));
    assert_eq!(out_of(&vectors, "imp.element.false.false"), Some("impactDust"));
    assert_eq!(out_of(&vectors, "imp.edge.false.true"), Some("armorHit"));
    assert_eq!(out_of(&vectors, "imp.element.false.true"), Some("impactDust"), "armored+element is NOT armorHit");
    assert_eq!(out_of(&vectors, "imp.unknown.false.false"), None, "unmapped non-armored -> undefined");
    assert_eq!(out_of(&vectors, "imp.unknown.false.true"), Some("armorHit"), "armored overrides unmapped");

    // guardSound — branch order body/disarmed/fists > element > wood/bo/yumi > block.
    assert_eq!(out_of(&vectors, "gdn.body.false.bo"), Some("blockSoft"), "body first");
    assert_eq!(out_of(&vectors, "gdn.edge.true.katana"), Some("blockSoft"), "disarmed");
    assert_eq!(out_of(&vectors, "gdn.edge.false.fists"), Some("blockSoft"), "fists");
    assert_eq!(out_of(&vectors, "gdn.element.false.bo"), Some("impactDust"), "element before weapon");
    assert_eq!(out_of(&vectors, "gdn.wood.false.katana"), Some("woodGuard"));
    assert_eq!(out_of(&vectors, "gdn.spear.false.bo"), Some("woodGuard"));
    assert_eq!(out_of(&vectors, "gdn.spear.false.yumi"), Some("woodGuard"));
    assert_eq!(out_of(&vectors, "gdn.edge.false.katana"), Some("block"));

    // releaseSound — table + 'throw' fallback.
    assert_eq!(out_of(&vectors, "rel.arrow"), Some("bowRelease"));
    assert_eq!(out_of(&vectors, "rel.shuriken"), Some("shurikenThrow"));
    assert_eq!(out_of(&vectors, "rel.fire"), Some("fireball"));
    for k in ["wave", "tide", "blood"] {
        assert_eq!(out_of(&vectors, &format!("rel.{k}")), Some("waterRush"), "{k} -> waterRush");
    }
    assert_eq!(out_of(&vectors, "rel.crescent"), Some("bladeHeavy"));
    for k in ["pouch", "net", "powder"] {
        assert_eq!(out_of(&vectors, &format!("rel.{k}")), Some("looseThrow"), "{k} -> looseThrow");
    }
    assert_eq!(out_of(&vectors, "rel.unknown"), Some("throw"), "fallback");
}

#[test]
fn all_vectors_consumed() {
    let vectors = load("materials-vectors.jsonl");
    assert_eq!(vectors.len(), 125, "total materials vector count");
    let mut ids: Vec<&str> = vectors.iter().map(|(id, _)| id.as_str()).collect();
    let before = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), before, "vector ids must be unique");
}