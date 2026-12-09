//! Raycast probe: answer "what does the camera see at pixel (x, y)?" for QA.
//! Builds the same camera as `showcase`/`app::render_png`, then intersects the
//! placed arena triangles with the unprojected ray and prints every hit with
//! world position, normal, UV, sampled texture colour and lane-cut status.
//!   cargo run --release -p rokugan-render --example probe -- --arena kakita_garden --px 500,735 --px 512,740

use glam::{Vec2, Vec3, Vec4};
use rokugan_render::assets::{ArenaAsset, FighterAsset};
use rokugan_render::camera::{FightCamera, FighterFrame, Framing};
use rokugan_render::gpu::{LANE_Y, LANE_Z};
use rokugan_render::{arena_def, repo_root};

fn main() {
    if let Err(e) = run() {
        eprintln!("probe: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut fighter_ids = vec!["natsuko".to_string(), "sayo".to_string()];
    let mut arena_id = "kakita_garden".to_string();
    let mut px: Vec<(u32, u32)> = Vec::new();
    let (mut w, mut h) = (1600u32, 900u32);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--fighters" => fighter_ids = val()?.split(',').map(str::to_string).collect(),
            "--arena" => arena_id = val()?,
            "--size" => {
                let v = val()?;
                let (a, b) = v.split_once('x').ok_or("--size wants WxH")?;
                (w, h) = (a.parse()?, b.parse()?);
            }
            "--px" => {
                let v = val()?;
                let (a, b) = v.split_once(',').ok_or("--px wants X,Y")?;
                px.push((a.parse()?, b.parse()?));
            }
            other => return Err(format!("unknown argument {other:?}").into()),
        }
    }
    let root = repo_root().ok_or("repo root not found")?;
    let def = arena_def(&arena_id).ok_or_else(|| format!("unknown arena {arena_id}"))?;
    let asset = ArenaAsset::load_id(&root, def)?;
    let heights: Vec<f32> = fighter_ids.iter().map(|id| FighterAsset::load_id(&root, id).map(|f| f.height).unwrap_or(1.8)).collect();
    let n = fighter_ids.len();
    let positions: Vec<Vec3> = (0..n)
        .map(|i| {
            let x = if n == 1 { 0.0 } else { -1.5 + 3.0 * i as f32 / (n - 1) as f32 };
            Vec3::new(x, asset.lane_support(x, 0.0).unwrap_or(0.0), 0.0)
        })
        .collect();
    let frames: Vec<FighterFrame> = positions.iter().zip(&heights).map(|(p, ht)| FighterFrame { position: *p, height: *ht }).collect();
    let half = asset.max.x.min(-asset.min.x).max(4.0);
    let framing = Framing { scenery_half_width: half, ..Framing::default() };
    let cam = FightCamera::new(framing, &frames, w as f32 / h as f32).camera();
    let aspect = w as f32 / h as f32;
    let inv_vp = cam.view_proj(aspect).inverse();
    eprintln!("arena {arena_id}: floor {:?} tris {}", asset.floor, asset.triangle_count());
    eprintln!("camera eye {} target {}", cam.eye, cam.target);

    // Collect triangles once.
    let mut tris: Vec<([Vec3; 3], [Vec3; 3], [Vec2; 3], usize)> = Vec::new();
    for (si, s) in asset.submeshes.iter().enumerate() {
        for tri in s.indices.chunks_exact(3) {
            let p = |i: u32| Vec3::from_array(s.vertices[i as usize].position);
            let nrm = |i: u32| Vec3::from_array(s.vertices[i as usize].normal);
            let uv = |i: u32| Vec2::from_array(s.vertices[i as usize].uv);
            tris.push(([p(tri[0]), p(tri[1]), p(tri[2])], [nrm(tri[0]), nrm(tri[1]), nrm(tri[2])], [uv(tri[0]), uv(tri[1]), uv(tri[2])], si));
        }
    }

    for &(x, y) in &px {
        let ndc = Vec2::new(x as f32 / w as f32 * 2.0 - 1.0, 1.0 - y as f32 / h as f32 * 2.0);
        // Unproject at two depths; the difference is the ray direction (the
        // line through the eye and the unprojected point).
        let q = |t: f32| {
            let c = inv_vp * Vec4::new(ndc.x, ndc.y, t, 1.0);
            c.truncate() / c.w
        };
        let (a, b) = (q(0.5), q(0.4));
        let dir = (b - a).normalize();
        let origin = cam.eye;
        println!("\n== pixel ({x},{y})  ndc ({:.3},{:.3})  ray dir ({:.3},{:.3},{:.3})", ndc.x, ndc.y, dir.x, dir.y, dir.z);
        let mut hits: Vec<(f32, usize)> = Vec::new();
        for (ti, (p, _, _, _)) in tris.iter().enumerate() {
            if let Some(t) = ray_tri(origin, dir, p) {
                hits.push((t, ti));
            }
        }
        hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (rank, (t, ti)) in hits.iter().enumerate().take(6) {
            let (p, n, uv, si) = &tris[*ti];
            let wpos = origin + dir * *t;
            let bary = barycentric(p, wpos);
            let nrm = n[0] * bary.x + n[1] * bary.y + n[2] * bary.z;
            let uvs = uv[0] * bary.x + uv[1] * bary.y + uv[2] * bary.z;
            let img = &asset.submeshes[*si].base_color;
            let tx = ((uvs.x * img.width as f32) as i32).rem_euclid(img.width as i32) as u32;
            let ty = ((uvs.y * img.height as f32) as i32).rem_euclid(img.height as i32) as u32;
            let o = (ty * img.width + tx) as usize * 4;
            let face = (p[1] - p[0]).cross(p[2] - p[0]);
            let riser = arena_id == "kakita_garden" && (wpos.z + 0.49).abs() < 0.10
                && wpos.y > -0.195 && face.y.abs() < 0.35 * face.length();
            let cut = std::env::var_os("ROKUGAN_NO_LANE_CUT").is_none()
                && (riser || (wpos.z > LANE_Z && wpos.y > LANE_Y));
            println!(
                "  hit#{rank} t={t:.2} w=({:+.2},{:+.2},{:+.2}) submesh {si} texel ({tx},{ty}) rgb {}{} n=({:.2},{:.2},{:.2}) uv=({:.3},{:.3})",
                wpos.x, wpos.y, wpos.z,
                if o + 2 < img.rgba.len() { format!("{:?}", &img.rgba[o..o + 3]) } else { "?".into() },
                if cut { "  [LANE-CUT DISCARDED]" } else { "" },
                nrm.x, nrm.y, nrm.z, uvs.x, uvs.y
            );
        }
        if hits.is_empty() {
            println!("  (no arena hit — sky / virtual ground)");
        }
    }
    Ok(())
}

fn ray_tri(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<f32> {
    let e1 = t[1] - t[0];
    let e2 = t[2] - t[0];
    let h = d.cross(e2);
    let a = e1.dot(h);
    if a.abs() < 1e-12 {
        return None;
    }
    let f = 1.0 / a;
    let s = o - t[0];
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = f * d.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let dist = f * e2.dot(q);
    (dist > 1e-4).then_some(dist)
}

fn barycentric(t: &[Vec3; 3], p: Vec3) -> Vec3 {
    // Solve via areas (robust enough for reporting).
    let total = ((t[1] - t[0]).cross(t[2] - t[0])).length();
    if total < 1e-12 {
        return Vec3::splat(1.0 / 3.0);
    }
    let a = ((t[1] - p).cross(t[2] - p)).length() / total;
    let b = ((t[2] - p).cross(t[0] - p)).length() / total;
    Vec3::new(a, b, 1.0 - a - b)
}