//! Bind-space shoulder fall fitting for the registered v0.91.2 garments.
//! No skeletal weights are created or replaced. The five relative modes are
//! position-only and use the same stock skinning after the morph.
use std::collections::{BTreeMap, HashMap};

use glam::{DQuat, DVec3, Vec3};

use super::{FighterAsset, SkinVertex};
use crate::garment::GarmentFallVertex;

pub(super) struct FallSpec {
    pub slot: &'static str,
    unilateral: bool,
    check_shelf: bool,
}

pub(super) fn spec(fighter: &str, outfit: &str) -> Option<FallSpec> {
    let slot = match (fighter, outfit) {
        ("natsuko", "03-breakwater-watch") => "storm_mantle",
        ("rensei", "02-moonlit-audience") => "shoulder_stole",
        ("rensei", "03-frost-pass") => "lined_hood",
        ("haruki", "02-rain-shrine") => "rain_cowl",
        ("haruki", "03-sun-gate-rite") => "ritual_stole",
        ("mitsue", "04-rooftop-courier") => "hood",
        ("tamotsu", "02-caravan-rider") => "shoulder-mantle",
        ("sayo", "03-mountain-rain") => "rain-cape",
        ("yosai", "04-mountain-ablution") => "shoulder-towel",
        ("shogen", "04-new-winter-watch") => "fur-pelerine",
        ("akuro", "04-new-ash-vigil") => "one-shoulder-mantle",
        ("katsuo", "04-new-bell-procession") => "mourning-mantle",
        _ => return None,
    };
    Some(FallSpec {
        slot,
        unilateral: matches!(slot, "one-shoulder-mantle" | "shoulder-towel"),
        check_shelf: matches!(slot, "fur-pelerine" | "shoulder-mantle"),
    })
}

pub(super) fn is_support(slot: &str) -> bool {
    matches!(
        slot,
        "torso" | "top" | "inner_wrap" | "sleeve_left" | "sleeve_right" | "wrap-underlayer"
    )
}

pub(super) struct FitPiece {
    pub order: (usize, usize),
    pub material: usize,
    pub vertex_start: usize,
    pub vertices: Vec<SkinVertex>,
    pub indices: Vec<u32>,
    pub fall: bool,
}

/// The body patch is an input to the reference's bind contact test, not a
/// change to the native rendered body. Fail closed if the authored positions
/// no longer match, rather than transferring offsets by vertex number alone.
pub(super) fn wrap_support(
    asset: &FighterAsset,
    patch: &serde_json::Value,
) -> Option<Vec<SkinVertex>> {
    if patch["version"].as_u64()? != 1
        || patch["vertexCount"].as_u64()? != asset.vertices.len() as u64
    {
        return None;
    }
    let mut body = asset.vertices.clone();
    for row in patch["positions"].as_array()? {
        let [i, x, y, z, dz] = row.as_array()?.as_slice() else {
            return None;
        };
        let v = body.get_mut(i.as_u64()? as usize)?;
        let p = DVec3::new(x.as_f64()?, y.as_f64()?, z.as_f64()?);
        let scale = f64::from(asset.bind_scale);
        let dz = dz.as_f64()?;
        if !(-0.065..=0.0).contains(&dz) || (pos(v) / scale - p).abs().max_element() > 2e-5 {
            return None;
        }
        v.position[2] = (f64::from(v.position[2]) + dz * scale) as f32;
    }
    Some(body)
}

fn pos(v: &SkinVertex) -> DVec3 {
    Vec3::from_array(v.position).as_dvec3()
}

struct ArmProbe {
    // (shoulder lift, optional upper-arm lift) about sized bind pivots.
    shoulder: (DVec3, DQuat),
    arm: Option<(DVec3, DQuat)>,
}

fn raised(v: &SkinVertex, probes: &[Option<ArmProbe>]) -> DVec3 {
    let p = pos(v);
    let mut out = DVec3::ZERO;
    for (j, w) in v.joints.into_iter().zip(v.weights) {
        if w == 0.0 {
            continue;
        }
        let mut q = p;
        if let Some(a) = &probes[j as usize] {
            if let Some((pivot, rot)) = a.arm {
                q = pivot + rot * (q - pivot);
            }
            let (pivot, rot) = a.shoulder;
            q = pivot + rot * (q - pivot);
        }
        out += q * f64::from(w);
    }
    out
}

#[derive(Clone, Copy)]
struct Triangle {
    bind: [DVec3; 3],
    raised: [DVec3; 3],
}

impl Triangle {
    /// Return the closest point on the finite triangle and its barycentrics.
    fn closest(self, p: DVec3) -> Option<(DVec3, DVec3)> {
        let [a, b, c] = self.bind;
        let u = b - a;
        let v = c - a;
        let d = p - a;
        let (uu, vv, uv) = (u.length_squared(), v.length_squared(), u.dot(v));
        let det = uu * vv - uv * uv;
        if det <= 0.0 {
            return None;
        }
        let s = (vv * u.dot(d) - uv * v.dot(d)) / det;
        let t = (uu * v.dot(d) - uv * u.dot(d)) / det;
        let w = DVec3::new(1.0 - s - t, s, t);
        if w.min_element() >= 0.0 {
            return Some((a + u * s + v * t, w));
        }
        [(0, 1), (0, 2), (1, 2)]
            .into_iter()
            .map(|(i, j)| {
                let edge = self.bind[j] - self.bind[i];
                let k = ((p - self.bind[i]).dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
                let mut w = DVec3::ZERO;
                w[i] = 1.0 - k;
                w[j] = k;
                (self.bind[i] + edge * k, w)
            })
            .min_by(|(p1, _), (p2, _)| p.distance_squared(*p1).total_cmp(&p.distance_squared(*p2)))
    }
}

struct Site {
    point: DVec3,
    raised: DVec3,
    parent: usize,
}

fn leader(sites: &mut [Site], mut i: usize) -> usize {
    while sites[i].parent != i {
        let next = sites[sites[i].parent].parent;
        sites[i].parent = next;
        i = next;
    }
    i
}

fn lattice(p: DVec3) -> [i32; 3] {
    p.to_array().map(|x| x as i32)
}

/// `js/wardrobe-preview.js::fitFall`: weld only the solver domain, then pin
/// each island against actual body/bodice triangles that stay near it under
/// the isolated raised-arm probe. Unsewn panels must stay skin-only.
pub(super) fn fit(
    asset: &FighterAsset,
    spec: FallSpec,
    mut pieces: Vec<FitPiece>,
    wrap_body: Option<&[SkinVertex]>,
) -> Option<BTreeMap<usize, Vec<GarmentFallVertex>>> {
    pieces.sort_by_key(|p| p.order);
    let bind = |name| {
        let j = asset.rig.bone_index(name)?;
        Some(
            asset.rig.bones[j]
                .inverse_bind
                .inverse()
                .w_axis
                .truncate()
                .as_dvec3(),
        )
    };
    let (neck, left, right) = (bind("Neck")?, bind("LeftArm")?, bind("RightArm")?);
    let (ls, rs) = (bind("LeftShoulder")?, bind("RightShoulder")?);
    let h = f64::from(asset.rig.bounds().height());
    let (tol, cell, weld) = (0.006 * h, 0.04 * h, 0.00001 * h);
    let low = left.y.min(right.y) - 0.012 * h;
    let high = neck.y + 0.047 * h;
    let lo_x = if spec.unilateral {
        neck.x + 0.009 * h
    } else {
        right.x - 0.018 * h
    };
    let hi_x = left.x + 0.018 * h;
    let probes: Vec<_> = asset
        .rig
        .bones
        .iter()
        .map(|b| {
            let (name, arm, shoulder, sign) = if let Some(n) = b.canonical.strip_prefix("Left") {
                (n, left, ls, 1.0)
            } else if let Some(n) = b.canonical.strip_prefix("Right") {
                (n, right, rs, -1.0)
            } else {
                return None;
            };
            if !(matches!(name, "Shoulder" | "Arm" | "ForeArm") || name.starts_with("Hand")) {
                return None;
            }
            Some(ArmProbe {
                shoulder: (shoulder, DQuat::from_rotation_z(sign * 0.20)),
                arm: (name != "Shoulder").then(|| (arm, DQuat::from_rotation_z(sign * 1.30))),
            })
        })
        .collect();

    let mut sites: Vec<Site> = Vec::new();
    let mut welded = HashMap::new();
    let cuts: Vec<_> = pieces
        .iter()
        .filter(|p| p.fall)
        .map(|p| {
            let ids: Vec<_> = p
                .vertices
                .iter()
                .map(|v| {
                    let point = pos(v);
                    // JS Math.round, including negative half ties.
                    let key = lattice((point / weld + DVec3::splat(0.5)).floor());
                    *welded.entry(key).or_insert_with(|| {
                        let id = sites.len();
                        sites.push(Site {
                            point,
                            raised: raised(v, &probes),
                            parent: id,
                        });
                        id
                    })
                })
                .collect();
            for tri in p.indices.chunks_exact(3) {
                let a = leader(&mut sites, ids[tri[0] as usize]);
                for &v in &tri[1..] {
                    let b = leader(&mut sites, ids[v as usize]);
                    sites[b].parent = a;
                }
            }
            (p, ids)
        })
        .collect();
    let bottom = sites.iter().map(|s| s.point.y).reduce(f64::min)?;
    let top = sites.iter().map(|s| s.point.y).reduce(f64::max)?;
    let drop = top - bottom;
    let voxel = |p: DVec3| lattice((p / cell).floor());

    let body = wrap_body.unwrap_or(&asset.vertices);
    let surface = std::iter::once((body, &asset.indices[..])).chain(
        pieces
            .iter()
            .filter(|p| !p.fall)
            .map(|p| (&p.vertices[..], &p.indices[..])),
    );
    let mut tris = Vec::new();
    let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    let box_min = DVec3::new(lo_x, low, neck.z - 0.135 * h);
    let box_max = DVec3::new(hi_x, high, neck.z + 0.135 * h);
    for (verts, indices) in surface {
        let lifted: Vec<_> = verts.iter().map(|v| raised(v, &probes)).collect();
        for t in indices.chunks_exact(3) {
            let i = [t[0] as usize, t[1] as usize, t[2] as usize];
            let [a, b, c] = i.map(|j| pos(&verts[j]));
            let min = (a.min(b).min(c) - DVec3::splat(tol)).max(box_min);
            let max = (a.max(b).max(c) + DVec3::splat(tol)).min(box_max);
            if min.cmpgt(max).any() {
                continue;
            }
            let k = tris.len();
            tris.push(Triangle {
                bind: [a, b, c],
                raised: i.map(|j| lifted[j]),
            });
            let (l, r) = (voxel(min), voxel(max));
            for x in l[0]..=r[0] {
                for y in l[1]..=r[1] {
                    for z in l[2]..=r[2] {
                        grid.entry([x, y, z]).or_default().push(k);
                    }
                }
            }
        }
    }

    let mut anchors = vec![Vec::<DVec3>::new(); sites.len()];
    let mut sides = [0, 0];
    let min_y = low.max(top - drop * 0.46);
    for i in 0..sites.len() {
        let Site {
            point: p, raised, ..
        } = sites[i];
        if p.y < min_y || p.y > high || p.x < lo_x || p.x > hi_x || (p.z - neck.z).abs() > 0.135 * h
        {
            continue;
        }
        let sewn = grid.get(&voxel(p)).into_iter().flatten().any(|&k| {
            let tri = tris[k];
            let Some((q, w)) = tri.closest(p) else {
                return false;
            };
            p.distance_squared(q) < tol * tol
                && raised.distance(tri.raised[0] * w.x + tri.raised[1] * w.y + tri.raised[2] * w.z)
                    <= tol * 1.35
        });
        if sewn {
            let island = leader(&mut sites, i);
            anchors[island].push(p);
            sides[0] += usize::from(p.x > neck.x + 0.01 * h);
            sides[1] += usize::from(p.x < neck.x - 0.01 * h);
        }
    }
    if sides[0] < 3 || (!spec.unilateral && sides[1] < 3) {
        return None;
    }
    let roots: Vec<_> = (0..sites.len()).map(|i| leader(&mut sites, i)).collect();
    for &i in roots
        .iter()
        .enumerate()
        .filter_map(|(i, r)| (i == *r).then_some(r))
    {
        let a = &anchors[i];
        if a.len() < 3
            || !a
                .iter()
                .any(|p| p.distance_squared(a[0]) > (0.012 * h).powi(2))
        {
            return None;
        }
    }
    if spec.check_shelf {
        let stations: Vec<_> = body
            .iter()
            .map(pos)
            .filter(|p| (p.x - neck.x).abs() < 0.075 * h && p.y > neck.y - 0.22 * h && p.y < neck.y)
            .collect();
        let band = 0.013 * h;
        if sites.iter().map(|s| s.point).any(|p| {
            (p.x - neck.x).abs() <= 0.055 * h
                && p.y >= neck.y - 0.19 * h
                && p.y <= neck.y - 0.012 * h
                && p.z > neck.z
                && stations
                    .iter()
                    .filter(|q| (p.x - q.x).abs() <= band && (p.y - q.y).abs() <= band)
                    .map(|q| q.z)
                    .reduce(f64::max)
                    .is_some_and(|z| z > neck.z && p.z - z > 0.06 * h)
        }) {
            return None;
        }
    }

    let reach = (drop * 0.46).clamp(0.042 * h, 0.18 * h);
    let amp = (0.026 * h).min(drop * 0.12);
    let modes: Vec<_> = sites
        .iter()
        .zip(roots)
        .map(|(s, root)| {
            let d = anchors[root]
                .iter()
                .map(|a| s.point.distance_squared(*a))
                .fold(f64::INFINITY, f64::min);
            let t = (d.sqrt() / reach).clamp(0.0, 1.0);
            let bend = (1.0 - (1.0 - t * t * (3.0 - 2.0 * t))) * amp;
            if bend <= 0.0 {
                return None; // Exact pins have no position write, even during a large impulse.
            }
            let radial =
                DVec3::new(s.point.x - neck.x, 0.0, s.point.z - neck.z).normalize_or_zero();
            let lateral = [DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::NEG_Z];
            let offsets = std::array::from_fn(|i| {
                if let Some(d) = lateral.get(i) {
                    ((*d - d.dot(radial).min(0.0) * radial) * bend).as_vec3()
                } else {
                    ((radial * 0.55 + DVec3::Y * 0.45) * bend).as_vec3()
                }
            });
            Some(offsets)
        })
        .collect();
    let mut by_material: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (piece, ids) in cuts {
        for (i, id) in ids.into_iter().enumerate() {
            if let Some(modes) = modes[id] {
                by_material
                    .entry(piece.material)
                    .or_default()
                    .push(GarmentFallVertex {
                        index: piece.vertex_start + i,
                        modes,
                    });
            }
        }
    }
    Some(by_material)
}
