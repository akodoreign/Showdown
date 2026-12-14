//! Optional record-specific standing-hit fits. Only the private upper binding is edited.
use super::*;
const YAS: &str = "2a8d062e2fd43479be4e323cc14c479076e9fe8faa84b1858ae5139aa3d48faf";
const SAC: &str = "7f400f77004f00d67c438f8382f0d032bca1740107c5103afbac4a29f21bfeb4";
const YAS_STOCK: &str = "bd06f261d0b8ed6e152b095c182746e5c3c1967ed6e9e7579cb3c11aa0c015b1";
const SAC_STOCK: &str = "1ab1efbde89d54eeaf14cdf26633ff7f3ac4e638b6b3ad6197d33a7ae3288704";
const SIDE: &str = "3c38ea8cd7fa86da73e8ad1ce44ebc2c0d3fa63d92ce5b5d26e3014003d69fff";
const LOW: &str = "65ea0ab6fc176916d0069a0dd6025adb735cfd199bb06676c8e250ec7a139882";
const STAND: &str = "bb674177547496adb16d587d95a730c6b872e5be6237f1cef55598a8b49ef4b3";
fn reaction(c: &MotionClip) -> bool {
    matches!(
        c.source_sha256.as_str(),
        STAND
            | SIDE
            | LOW
    )
}
// Keep the historical acceptance predicates independent of the stock rebakes.
fn stock_reaction(c: &MotionClip, actor: &str) -> bool {
    c.fighter == actor && matches!(
        (actor, c.target_sha256.as_str()),
        ("yasurugi", YAS_STOCK) | ("sachiko", SAC_STOCK)
    ) && matches!(
        (c.folder.as_str(), c.name.as_str(), c.source_sha256.as_str()),
        ("reaction", "Reaction", STAND)
            | ("big-side-hit", "Big Side Hit", SIDE)
            | ("kick-to-the-groin", "Kick To The Groin", LOW)
    )
}

fn share([a, b, c]: [Quat; 3], amount: f32) -> [Quat; 3] {
    let chest = (a * b * c).normalize();
    let q = Quat::IDENTITY.slerp(chest, 1. / 3.);
    let a = a.slerp(q, amount);
    let b = b.slerp(q, amount);
    [a, b, ((a * b).inverse() * chest).normalize()]
}
fn fit_keys<const N: usize>(
    c: &mut MotionClip,
    names: [&str; N],
    fit: impl Fn(f32, [Quat; N]) -> [Quat; N],
) {
    let ix = names.map(|n| {
        c.tracks
            .iter()
            .position(|t| t.name.strip_suffix(".quaternion") == Some(n))
    });
    if ix.contains(&None) {
        return;
    }
    let ix = ix.map(Option::unwrap);
    if !ix
        .iter()
        .all(|&i| c.tracks[i].times == c.tracks[ix[0]].times)
    {
        return;
    }
    for j in 0..c.tracks[ix[0]].times.len() {
        let q = ix.map(|i| Quat::from_slice(&c.tracks[i].values[4 * j..4 * j + 4]).normalize());
        let fitted = fit(c.tracks[ix[0]].times[j], q);
        for (i, q) in ix.into_iter().zip(fitted) {
            c.tracks[i].values[4 * j..4 * j + 4].copy_from_slice(&q.to_array());
        }
    }
}
impl NeutralPose {
    pub(in crate::controller) fn hit_overlay(
        &mut self,
        f: &Fighter,
        snap: &RigSnapshot,
        ix: &HashMap<String, usize>,
        raw: &MotionClip,
        t: f32,
        w: f64,
        out: &mut [Transform],
    ) {
        let fitted = if raw.target_sha256 == YAS && reaction(raw)
            || (f.def.id == "yasurugi" && stock_reaction(raw, f.def.id))
        {
            if self
                .fitted_hit
                .as_ref()
                .is_none_or(|c| {
                    c.folder != raw.folder || c.source_sha256 != raw.source_sha256
                        || c.target_sha256 != raw.target_sha256
                })
            {
                let mut c = raw.clone();
                fit_keys(&mut c, ["Spine", "Spine1", "Spine2"], |_, q| share(q, 0.78));
                if c.source_sha256 == STAND {
                    fit_keys(&mut c, ["Neck", "Head"], |t, [n, h]| {
                        let w = smoothstep(t as f64, 0.06, 0.25)
                            * (1. - smoothstep(t as f64, 0.32, 0.55));
                        let full = Quat::from_rotation_z(36f32.to_radians())
                            * Quat::from_rotation_x(-29f32.to_radians());
                        let fitted = Quat::IDENTITY.slerp(full, w as f32) * n;
                        [fitted, h.slerp(fitted.inverse() * n * h, 0.73)]
                    });
                }
                self.fitted_hit = Some(c);
            }
            self.fitted_hit.as_ref().unwrap()
        } else {
            raw
        };
        if f.def.id != "sachiko" {
            guard(fitted, t, w, ix, out);
            return;
        }
        // JS trims a complete upper sample first, then blends this tick's base and redistributes the rib bend.
        let base = out.to_vec();
        guard(fitted, t, 1., ix, out);
        snap.compose_worlds(out, &mut self.worlds);
        let pos = |name: &str| self.worlds[ix[name]].w_axis.truncate();
        let h = pos("Hips");
        let s = pos("Spine");
        let n = pos("Neck");
        let forward = yaw(-MODEL_YAW.to_degrees()) * Vec3::X;
        let pitch = (n - h).dot(forward).atan2((n - h).y);
        let start = 12f32.to_radians();
        let range = 18f32.to_radians();
        let d = n - s;
        let x = d.dot(forward);
        let radius = x.hypot(d.y);
        if pitch > start && d.y > 0. && radius > 1e-6 {
            let target = start + range * ((pitch - start) / range).tanh();
            let off = (s - h).dot(forward) * target.cos() - (s - h).y * target.sin();
            let turn = x.atan2(d.y) - target + (off / radius).clamp(-1., 1.).asin();
            let i = ix["Spine"];
            let axis = snap.pose_parent_rotation(out, i).inverse() * forward.cross(Vec3::Y);
            out[i].rotation = (Quat::from_axis_angle(axis, turn) * out[i].rotation).normalize();
        }
        for track in &fitted.tracks {
            if let Some(n) = track
                .name
                .strip_suffix(".quaternion")
                .filter(|n| crate::native::is_upper_body(n))
                && let Some(&i) = ix.get(n)
            {
                out[i].rotation = blend_quat(base[i].rotation, out[i].rotation, w);
            }
        }
        if fitted.target_sha256 == SAC && reaction(fitted) || stock_reaction(fitted, f.def.id) {
            let joints = [ix["Spine"], ix["Spine1"], ix["Spine2"]];
            let q = share(joints.map(|i| out[i].rotation), 0.55 * w as f32);
            for (i, q) in joints.into_iter().zip(q) {
                out[i].rotation = q;
            }
        }
    }
}

#[cfg(test)]
mod tests;
