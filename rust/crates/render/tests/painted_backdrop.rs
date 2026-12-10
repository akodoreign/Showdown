use std::path::{Path, PathBuf};

use rokugan_render::backdrop::PaintedBackdrop;

fn stage_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages")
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

#[test]
fn painted_shader_validates_without_opening_a_gpu_adapter() {
    let shader = concat!(
        include_str!("../src/shaders/scene.wgsl"),
        "\n",
        include_str!("../src/shaders/backdrop.wgsl")
    );
    let module = wgpu::naga::front::wgsl::parse_str(shader)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(shader)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::default(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(shader)));
}
