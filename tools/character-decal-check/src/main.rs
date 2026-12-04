use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};
use url::Url;

const TITLE: &str = "32 distinct original character choices are bound to native body projections";
const ART: &str = "art/True3d/decal-v2/character";

type Failure = (&'static str, String);
type Check<T> = Result<T, Failure>;

fn require(valid: bool, rule: &'static str, item: &str) -> Check<()> {
    if valid {
        Ok(())
    } else {
        Err((rule, item.into()))
    }
}

fn pin(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn digest_matches(bytes: &[u8], expected: &Value) -> bool {
    expected
        .as_str()
        .is_some_and(|s| format!("{:x}", Sha256::digest(bytes)) == s)
}

fn asset(base: &Url, relative: &str, rule: &'static str, item: &str) -> Check<Vec<u8>> {
    let invalid_url = || {
        (
            rule,
            format!("{item}: invalid local file reference {relative:?}"),
        )
    };
    let url = base.join(relative).map_err(|_| invalid_url())?;
    if url.host().is_some()
        || url.path().as_bytes().windows(3).any(|w| {
            w.eq_ignore_ascii_case(b"%2f") || (cfg!(windows) && w.eq_ignore_ascii_case(b"%5c"))
        })
    {
        return Err(invalid_url());
    }
    let path = url.to_file_path().map_err(|_| invalid_url())?;
    let root = base.to_file_path().map_err(|_| invalid_url())?;
    let io_error = |e| (rule, format!("{item}: {relative:?}: {e}"));
    let root = root.canonicalize().map_err(io_error)?;
    let path = path.canonicalize().map_err(io_error)?;
    if !path.starts_with(root) || !path.is_file() {
        return Err(invalid_url());
    }
    fs::read(path).map_err(io_error)
}

fn json(bytes: &[u8]) -> serde_json::Result<Value> {
    serde_json::from_str(&String::from_utf8_lossy(bytes))
}

fn glb_json(glb: &[u8], fighter: &str) -> Check<Value> {
    let n = glb
        .get(12..16)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| ("glb-json", format!("{fighter}: truncated GLB")))? as usize;
    let slice = glb
        .get(20..20_usize.saturating_add(n).min(glb.len()))
        .unwrap_or_default();
    json(slice).map_err(|e| ("glb-json", format!("{fighter}: {e}")))
}

// Manifest values are JSON numbers. Treat missing/non-numeric values as failed numeric checks.
fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

fn indexed<'a>(value: &'a Value, index: &Value) -> Option<&'a Value> {
    let n = index.as_f64()?;
    if n < 0.0 || n.fract() != 0.0 {
        return None;
    }
    value.as_array()?.get(n as usize)
}

fn validate(root: &Path) -> Check<()> {
    let directory_error = || {
        (
            "manifest-missing",
            "cannot resolve checkout asset directories".into(),
        )
    };
    let checkout = root.canonicalize().map_err(|_| directory_error())?;
    let true3d = root
        .join("art/True3d")
        .canonicalize()
        .map_err(|_| directory_error())?;
    let directory = root
        .join(ART)
        .canonicalize()
        .map_err(|_| directory_error())?;
    if !true3d.starts_with(&checkout) || !directory.starts_with(&true3d) {
        return Err(directory_error());
    }
    // Construct file URLs from lexical paths; canonical paths can use Windows' verbatim prefix.

    let base = Url::from_directory_path(root.join(ART)).map_err(|_| directory_error())?;
    let body_base =
        Url::from_directory_path(root.join("art/True3d")).map_err(|_| directory_error())?;
    let manifest = asset(
        &base,
        "placements.json",
        "manifest-missing",
        "placements.json",
    )?;
    let doc = json(&manifest).map_err(|e| ("manifest-json", e.to_string()))?;
    let actors = doc["actors"]
        .as_object()
        .ok_or_else(|| ("manifest-json", "missing actors object".into()))?;
    let mut ids = HashSet::new();
    for (fighter, actor) in actors {
        require(pin(&actor["body"]), "body-pin", fighter)?;
        let file = actor["file"].as_str().unwrap_or("undefined");
        let body = asset(&body_base, file, "body-digest", fighter)?;
        require(
            digest_matches(&body, &actor["body"]),
            "body-digest",
            fighter,
        )?;
        let gltf = glb_json(&body, fighter)?;
        let node = gltf["nodes"]
            .as_array()
            .and_then(|nodes| nodes.iter().find(|node| node["name"] == "Body_Base"))
            .ok_or_else(|| ("body-skin", format!("{fighter}: missing Body_Base")))?;
        require(number(&node["skin"]) >= 0.0, "body-skin", fighter)?;
        let primitives = indexed(&gltf["meshes"], &node["mesh"])
            .and_then(|mesh| mesh.get("primitives"))
            .ok_or_else(|| {
                (
                    "primitive-material",
                    format!("{fighter}: missing body primitives"),
                )
            })?;
        let options = actor["options"]
            .as_object()
            .ok_or_else(|| ("default", format!("{fighter}: missing options object")))?;
        require(
            actor["default"]
                .as_str()
                .is_some_and(|id| id == "off" || options.contains_key(id)),
            "default",
            fighter,
        )?;
        for (id, option) in options {
            require(
                id.contains(&format!("-{fighter}-")) && ids.insert(id),
                "option-id",
                id,
            )?;
            let atlas = option["atlas"].as_str().unwrap_or("undefined");
            require(
                digest_matches(
                    &asset(&base, atlas, "atlas-digest", id)?,
                    &option["atlasSha256"],
                ),
                "atlas-digest",
                id,
            )?;
            require(
                ["width", "height", "opacity"]
                    .iter()
                    .all(|k| number(&option[k]) > 0.0),
                "dimensions",
                id,
            )?;
            let coverage = number(&option["coverage"]);
            require(coverage > 0.45 && coverage <= 1.0, "coverage", id)?;
            require(
                option["meshes"]
                    .as_array()
                    .is_some_and(|m| m.len() == 1 && m[0] == "Body_Base"),
                "meshes",
                id,
            )?;
            let primitive = indexed(primitives, &option["primitive"]);
            require(
                primitive.is_some_and(|p| match (p.get("material"), option.get("material")) {
                    (Some(a), Some(b)) if a.is_number() && b.is_number() => {
                        a.as_f64() == b.as_f64()
                    }
                    (a, b) => a == b,
                }),
                "primitive-material",
                id,
            )?;
            require(pin(&option["cellSha256"]), "cell-pin", id)?;
            let field = option["field"].as_str().unwrap_or("undefined");
            require(
                digest_matches(
                    &asset(&base, field, "field-digest", id)?,
                    &option["fieldSha256"],
                ),
                "field-digest",
                id,
            )?;
            let eligible = number(&option["eligibleCoverage"]);
            require(
                eligible > 0.0 && eligible <= coverage,
                "eligible-coverage",
                id,
            )?;
            let axes = [&option["right"], &option["down"], &option["front"]];
            require(valid_basis(&axes), "basis", id)?;
        }
    }
    if ids.len() != 32 {
        return Err((
            "option-count",
            format!("expected 32 options, found {}", ids.len()),
        ));
    }
    Ok(())
}

fn valid_basis(axes: &[&Value; 3]) -> bool {
    let [Some(a), Some(b), Some(c)] = axes.map(Value::as_array) else {
        return false;
    };
    let vectors = [a, b, c];
    vectors.iter().enumerate().all(|(i, a)| {
        vectors.iter().enumerate().all(|(j, b)| {
            let dot = a.iter().enumerate().fold(0.0, |sum, (k, v)| {
                sum + number(v) * b.get(k).map_or(f64::NAN, number)
            });
            (dot - f64::from(i == j)).abs() < 1e-9
        })
    })
}

fn main() -> ExitCode {
    let cwd: Check<PathBuf> = env::current_dir().map_err(|e| ("manifest-missing", e.to_string()));
    match cwd.and_then(|root| validate(&root)) {
        Ok(()) => {
            println!("{TITLE}");
            ExitCode::SUCCESS
        }
        Err((rule, detail)) => {
            eprintln!("{rule}: {detail}");
            ExitCode::FAILURE
        }
    }
}

#[test]
fn asset_rejects_outside_paths_and_directories() {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let base = Url::from_directory_path(crate_root.join("src")).unwrap();
    let outside = Url::from_file_path(crate_root.join("Cargo.toml")).unwrap();
    assert!(asset(&base, "main.rs", "test", "inside").is_ok());
    for path in ["../Cargo.toml", outside.as_str(), "."] {
        assert!(asset(&base, path, "test", "outside").is_err());
    }
}

#[test]
fn valid_projection_basis_passes() {
    let v = serde_json::json!([[1, 0, 0], [0, 1, 0], [0, 0, 1]]);
    assert!(valid_basis(&[&v[0], &v[1], &v[2]]));
}
