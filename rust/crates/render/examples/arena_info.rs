//! Print arena placement diagnostics: bounds, detected floor, triangle
//! count, and the surface height under the fight lane.
//!   cargo run --release -p rokugan-render --example arena_info [-- ID...]

use glam::Vec3;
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
        // Highest surface under a few lane points (after placement).
        let mut probes = Vec::new();
        for x in [-3.0f32, -1.5, 0.0, 1.5, 3.0] {
            let mut best: Option<f32> = None;
            for s in &a.submeshes {
                for tri in s.indices.chunks_exact(3) {
                    let p = |i: u32| Vec3::from_array(s.vertices[i as usize].position);
                    let (p0, p1, p2) = (p(tri[0]), p(tri[1]), p(tri[2]));
                    if let Some(y) = hit(p0, p1, p2, x, 0.0) {
                        if y < 3.0 && best.is_none_or(|b| y > b) {
                            best = Some(y);
                        }
                    }
                }
            }
            probes.push(best.map_or("none".to_string(), |y| format!("{y:+.2}")));
        }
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

fn hit(a: Vec3, b: Vec3, c: Vec3, x: f32, z: f32) -> Option<f32> {
    let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
    if d.abs() < 1e-12 {
        return None;
    }
    let l1 = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
    let l2 = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
    let l3 = 1.0 - l1 - l2;
    (l1 >= 0.0 && l2 >= 0.0 && l3 >= 0.0).then(|| l1 * a.y + l2 * b.y + l3 * c.y)
}
