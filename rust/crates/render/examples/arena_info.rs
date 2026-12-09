//! Print arena placement diagnostics: bounds, detected floor, triangle
//! count, and the surface height under the fight lane.
//!   cargo run --release -p rokugan-render --example arena_info [-- ID...]

use rokugan_render::assets::ArenaAsset;
use rokugan_render::{ARENAS, arena_def, repo_root};

fn main() {
    let root = repo_root().expect("repo root");
    let ids: Vec<String> = std::env::args().skip(1).collect();
    let defs: Vec<_> = if ids.is_empty() { ARENAS.iter().collect() } else { ids.iter().map(|i| arena_def(i).expect("arena id")).collect() };
    for def in defs {
        let t = std::time::Instant::now();
        let a = match ArenaAsset::load_id(&root, def) {
            Ok(a) => a,
            Err(e) => {
                println!("{:<18} ERROR {e}", def.id);
                continue;
            }
        };
        let probes = [-3.0, -1.5, 0.0, 1.5, 3.0].map(|x| {
            a.lane_support(x, 0.0).map_or_else(|| "none".to_string(), |y| format!("{y:+.2}"))
        });
        println!(
            "{:<18} tris {:>7} tex {}x{} floor {:?} min {:.2?} max {:.2?} lane y@x=-3..3 [{}] ({:.2}s)",
            def.id,
            a.triangle_count(),
            a.submeshes[0].base_color.width,
            a.submeshes[0].base_color.height,
            a.floor,
            a.min.to_array(),
            a.max.to_array(),
            probes.join(" "),
            t.elapsed().as_secs_f32()
        );
    }
}
