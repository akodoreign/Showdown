use super::*;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .unwrap()
}

fn posed(mesh: &HorseMesh, palette: &[Mat4; JOINTS], v: &SkinVertex) -> Vec3 {
    let p = Vec3::from_array(v.position);
    let local = v
        .joints
        .into_iter()
        .zip(v.weights)
        .fold(Vec3::ZERO, |acc, (j, w)| {
            acc + palette[usize::from(j)].transform_point3(p) * w
        });
    mesh.model.transform_point3(local)
}

#[test]
fn persimmon_geometry_stays_behind_the_lane_cut_for_every_gait_tick() {
    let horse = HorseMesh::load(root()).unwrap();
    assert_eq!(horse.vertices.len(), 15_056);
    assert_eq!(horse.indices.len(), 60_000);
    let mut nearest = f32::NEG_INFINITY;
    let mut lowest = f32::INFINITY;
    let bind = HorsePose {
        head: -1.2,
        ear: 0.0,
        tail: 0.0,
        departure: 0.0,
        stride: 0.0,
    }
    .palette();
    for t in 0..=DEPART_TICKS {
        let departure = t as f32 / DEPART_TICKS as f32;
        for (head, ear, tail) in [(-1.28, -0.38, -0.13), (-0.10, 0.38, 0.26)] {
            let palette = HorsePose {
                head,
                ear,
                tail,
                departure,
                stride: (t % 19) as f32 * std::f32::consts::TAU / 19.0,
            }
            .palette();
            for v in &horse.vertices {
                assert!(v.weights.into_iter().all(|w| w >= 0.0));
                assert!((v.weights.into_iter().sum::<f32>() - 1.0).abs() < 2e-6);
                let p = posed(&horse, &palette, v);
                assert!(p.is_finite());
                nearest = nearest.max(p.z);
                lowest = lowest.min(p.y);
                if is_fruit(Vec3::from_array(v.position)) {
                    assert_eq!(p, posed(&horse, &bind, v), "baked fruit must not canter");
                } else if departure == 1.0 {
                    assert!(p.x < -18.0, "tail of the horse must reach the exit");
                }
            }
        }
    }
    assert!(
        nearest < crate::gpu::LANE_Z - 0.25,
        "nearest stage z {nearest}"
    );
    assert!(lowest > -0.09, "minimum visible y {lowest}");
    eprintln!(
        "Persimmon sweep: max z {nearest:.3} m; minimum y {lowest:.3} m; lane cut z {:.3} m",
        crate::gpu::LANE_Z
    );
}

#[test]
fn ear_delta_moves_the_ears_not_the_hooves_and_grazing_lowers_the_muzzle() {
    let horse = HorseMesh::load(root()).unwrap();
    let rest = HorsePose {
        head: -1.2,
        ear: 0.0,
        tail: 0.0,
        departure: 0.0,
        stride: 0.0,
    };
    let flick = HorsePose { ear: 0.38, ..rest }.palette();
    let upright = HorsePose { head: -0.1, ..rest }.palette();
    let rest = rest.palette();
    let mut max_ear_delta = 0.0_f32;
    let mut muzzle_low = 2.0_f32;
    for v in &horse.vertices {
        let p = Vec3::from_array(v.position);
        let idle = posed(&horse, &rest, v);
        let d = idle.distance(posed(&horse, &flick, v));
        if p.y >= 0.745 && p.x >= 0.54 {
            max_ear_delta = max_ear_delta.max(d);
        } else {
            assert_eq!(d, 0.0);
        }
        if p.x > 0.91 && p.y > 0.2 {
            let raised = posed(&horse, &upright, v);
            assert!(raised.y - idle.y > 0.38);
            muzzle_low = muzzle_low.min(idle.y);
        }
    }
    assert!(
        max_ear_delta > 0.035 && muzzle_low < 0.22,
        "ear sway {max_ear_delta}, muzzle y {muzzle_low}"
    );
}

#[test]
fn steppe_atlases_have_twelve_distinct_feathered_tiles_and_bounded_rects() {
    let assets = SteppeAssets::load(root()).unwrap();
    assert!(assets.horse.fruit_indices > 0);
    for (i, (card, img)) in CARDS.iter().zip(assets.cards).enumerate() {
        let mut unique = std::collections::HashSet::new();
        for frame in 0..CARD_FRAMES as u8 {
            let [x, y, w, h] = card.tile_uv(frame);
            let px = (x * img.width as f32).floor() as usize;
            let py = (y * img.height as f32).floor() as usize;
            assert!(x + w < 1.0 && y + h < 1.0);
            let mut tile = Vec::new();
            let mut visible = 0;
            let [tw, th] = card.tile.map(|n| n as usize);
            for row in 0..th {
                let start = ((py + row) * img.width as usize + px) * 4;
                let pixels = &img.rgba[start..start + tw * 4];
                for (col, c) in pixels.chunks_exact(4).enumerate() {
                    assert!(c[3] <= [126, 190, 89][i]);
                    if row == 0 || row == th - 1 || col == 0 || col == tw - 1 {
                        assert_eq!(c[3], 0);
                    }
                    if c[3] > 0 {
                        visible += 1;
                        tile.extend_from_slice(c);
                    }
                }
            }
            assert!(visible > 40, "empty tile {i}/{frame}");
            assert!(unique.insert(tile), "repeated tile {i}/{frame}");
        }
        let transform = |m, f| card.clip_transform([0.31, 0.43, m, f], 0.48);
        let rest = transform(0.0, 0.0);
        let pan = transform(0.06, 0.02);
        assert!(
            (rest.w_axis.x - pan.w_axis.x - if card.far { 0.02 } else { 0.06 } / 0.31).abs() < 1e-6
        );
        let screen_area = (rest.x_axis.x * rest.y_axis.y / 4.0).abs();
        assert!(screen_area < 0.11);
    }
}
