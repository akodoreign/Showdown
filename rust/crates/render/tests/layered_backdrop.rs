use rokugan_render::backdrop::StageBackdrop;
use std::{
    fs,
    path::{Path, PathBuf},
};

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn broken_layer_pair_tries_calibrated_depth_then_reports_both_failures() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages");
    let fixture = Fixture(
        std::env::temp_dir().join(format!("rokugan-layered-fallback-{}", std::process::id())),
    );
    let dir = &fixture.0;
    fs::create_dir_all(dir).unwrap();
    let id = "kakita_garden";
    let copy = |name: &str| fs::copy(src.join(name), dir.join(name)).unwrap();
    copy("stages.json");
    copy("kakita_garden_middle.webp");
    copy("kakita_garden_far.webp");
    // No paint or depth: success proves the layered path is independent.
    assert!(matches!(
        StageBackdrop::load(dir, id).unwrap(),
        StageBackdrop::Layered(_)
    ));
    copy("kakita_garden_depth.png");
    copy("kakita_garden.webp");
    for suffix in ["middle", "far"] {
        let name = format!("{id}_{suffix}.webp");
        fs::remove_file(dir.join(&name)).unwrap();
        for corrupt in [false, true] {
            if corrupt {
                fs::write(dir.join(&name), b"invalid WEBP").unwrap();
            }
            let StageBackdrop::Depth { layer_error, .. } = StageBackdrop::load(dir, id).unwrap()
            else {
                panic!("used broken layers")
            };
            assert!(layer_error.0.contains(&name), "{layer_error}");
        }
        copy(&name);
    }
    // Opaque still renamed to a middle plate has no holes; fail closed.
    fs::copy(
        src.join("kakita_garden.webp"),
        dir.join("kakita_garden_middle.webp"),
    )
    .unwrap();
    assert!(matches!(
        StageBackdrop::load(dir, id).unwrap(),
        StageBackdrop::Depth { .. }
    ));
    copy("kakita_garden_middle.webp");
    let mut cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(src.join("stages.json")).unwrap()).unwrap();
    cfg[id]["layers"]["middleFollow"] = 0.into();
    fs::write(dir.join("stages.json"), cfg.to_string()).unwrap();
    assert!(matches!(
        StageBackdrop::load(dir, id).unwrap(),
        StageBackdrop::Depth { .. }
    ));
    fs::write(dir.join("kakita_garden_depth.png"), b"invalid PNG").unwrap();
    let error = StageBackdrop::load(dir, id).err().unwrap();
    assert!(
        error.0.contains("follow") && error.0.contains("kakita_garden_depth.png"),
        "{error}"
    );
}
