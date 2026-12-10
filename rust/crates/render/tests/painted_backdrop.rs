use std::fs::File;
use std::path::{Path, PathBuf};

use rokugan_render::backdrop::PaintedBackdrop;

fn stage_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages")
}

/// Scratch stage directory holding a copy of the smallest tracked painted set
/// under a probe id. Every fallback case below mutates only its own copy in
/// the system temp dir, so tracked art is never touched. The `image` crate's
/// webp support is decode-only, hence real WebP bytes instead of synthesis.
fn scratch_set(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rokugan_painted_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for suffix in [".webp", "_depth.png"] {
        std::fs::copy(
            stage_dir().join(format!("tomb_of_iuchiban{suffix}")),
            dir.join(format!("probe_stage{suffix}")),
        )
        .unwrap();
    }
    std::fs::write(
        dir.join("stages.json"),
        r#"{"probe_stage": {"top": 0.6, "bot": -0.5}}"#,
    )
    .unwrap();
    dir
}

#[test]
fn tomb_has_a_calibrated_native_painting_and_depth_map() {
    let art = PaintedBackdrop::load(&stage_dir(), "tomb_of_iuchiban").unwrap();
    let (paint, depth) = art.dimensions();
    assert_eq!(paint, [2688, 1088]);
    assert_eq!(depth, [1344, 544]);
}

#[test]
fn an_unconfigured_stage_does_not_load_a_painted_backdrop() {
    let unavailable = PaintedBackdrop::load(&stage_dir(), "not_an_installed_stage");
    assert!(unavailable.err().unwrap().0.contains("missing calibrated"));
}

/// Fallback tier 1 gate: a painted stage whose depth art is absent must fail
/// loudly at load so the app can draw its diorama instead — never half-load.
#[test]
fn missing_depth_art_fails_load_so_the_diorama_takes_over() {
    let dir = scratch_set("missing_depth");
    std::fs::remove_file(dir.join("probe_stage_depth.png")).unwrap();
    let err = PaintedBackdrop::load(&dir, "probe_stage")
        .err()
        .expect("a painted set without depth must not load");
    assert!(err.0.contains("probe_stage_depth"), "{}", err.0);
}

/// Fallback tier 1 gate, corrupt variant: undecodable depth bytes are rejected
/// at load rather than rendered as garbage parallax.
#[test]
fn corrupt_depth_art_fails_load_so_the_diorama_takes_over() {
    let dir = scratch_set("corrupt_depth");
    std::fs::write(dir.join("probe_stage_depth.png"), b"definitely not a png").unwrap();
    let err = PaintedBackdrop::load(&dir, "probe_stage")
        .err()
        .expect("a corrupt depth map must not load");
    assert!(err.0.contains("probe_stage_depth"), "{}", err.0);
}

/// Fallback tier 1 gate, degenerate variant: a constant depth map carries no
/// parallax information and is rejected before it can freeze the scenery.
#[test]
fn constant_depth_art_fails_load_so_the_diorama_takes_over() {
    let dir = scratch_set("constant_depth");
    // Keep the tracked paint/depth aspect so rejection isolates constancy.
    let flat = image::GrayImage::from_pixel(1344, 544, image::Luma([100]));
    flat.write_to(
        &mut std::io::BufWriter::new(
            File::create(dir.join("probe_stage_depth.png")).unwrap(),
        ),
        image::ImageFormat::Png,
    )
    .unwrap();
    let err = PaintedBackdrop::load(&dir, "probe_stage")
        .err()
        .expect("a constant depth map must not load");
    assert!(err.0.contains("constant depth"), "{}", err.0);
}

#[test]
fn painted_shader_validates_without_opening_a_gpu_adapter() {
    let shader = rokugan_render::backdrop::SCENE_SHADER;
    let module = wgpu::naga::front::wgsl::parse_str(shader)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(shader)));
    use wgpu::naga::{Block, Function, Handle, Statement};
    fn calls(block: &Block, target: Handle<Function>) -> bool {
        block.iter().any(|statement| match statement {
            Statement::Call { function, .. } => *function == target,
            Statement::Block(inner) => calls(inner, target),
            Statement::If { accept, reject, .. } => calls(accept, target) || calls(reject, target),
            Statement::Switch { cases, .. } => cases.iter().any(|case| calls(&case.body, target)),
            _ => false,
        })
    }
    let layered = module.entry_points.iter().find(|entry| entry.name == "fs_layered")
        .expect("layered shader must be present in the validated module");
    let find = |name| module.functions.iter().find(|(_, f)| f.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("{name} must be present in the shipped module"));
    let (far_handle, far) = find("layer_far_color");
    assert!(calls(&layered.function.body, far_handle));
    for name in ["tomb_gauntlet", "kaiu_siege"] {
        assert!(calls(&far.body, find(name).0), "{name} must run through the far-color hook");
    }
    // The depth path uploads three vec4s; the layered frame has a separate layout.
    let (_, painted) = module.types.iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("PaintedFrame"))
        .expect("missing PaintedFrame");
    let wgpu::naga::TypeInner::Struct { members, span } = &painted.inner else {
        panic!("expected PaintedFrame struct");
    };
    assert_eq!(*span, 48);
    let layout: Vec<_> = members.iter().map(|m| (m.name.as_deref().unwrap(), m.offset)).collect();
    assert_eq!(layout, [("slopes", 0), ("floor_bounds", 16), ("apron", 32)]);
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::default(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(shader)));
}
