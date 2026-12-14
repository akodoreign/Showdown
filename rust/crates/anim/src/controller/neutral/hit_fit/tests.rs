use super::*;
use crate::{library::MotionLibrary, native::NativeRecord};
use rokugan_scene::rig::Rig;
use std::path::Path;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
}

// One unmodified key per selected channel from each receipted stock bake. The
// record still uses writer labels; never substitute old body hashes or keys.
fn clips() -> Vec<MotionClip> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(include_str!("stock_keys.json")).unwrap();
    rows.iter().map(|v| {
        let record = NativeRecord::parse(&v["record"].to_string()).unwrap();
        MotionClip::from_record(&record, v["folder"].as_str().unwrap(), v["fighter"].as_str().unwrap()).unwrap()
    }).collect()
}

struct Witness {
    snap: RigSnapshot,
    ix: HashMap<String, usize>,
    fighter: Fighter,
}

impl Witness {
    fn new(id: &str) -> Self {
        let mut r = Rig::load(&root().join(format!("art/True3d/{id}/{id}_base.glb"))).unwrap();
        r.size_to_height(data::standing_height(id) as f32);
        r.update_world();
        let ix = r.bones.iter().enumerate().map(|(i,b)| (b.canonical.clone(), i)).collect();
        Self { snap: RigSnapshot::new(&r).unwrap(), ix, fighter: Fighter::new(data::fighter_def(id), 1) }
    }
    fn sample(&self, n: &mut NeutralPose, c: &MotionClip, weight: f64) -> Vec<Transform> {
        let mut out = self.snap.rest.clone();
        n.hit_overlay(&self.fighter, &self.snap, &self.ix, c, c.times[0], weight, &mut out);
        out
    }
    fn once(&self, c: &MotionClip, weight: f64) -> Vec<Transform> {
        self.sample(&mut NeutralPose::new(&self.snap), c, weight)
    }
}

#[test]
fn stock_reactions_change_only_the_authored_joints() {
    let clips = clips();
    assert_eq!(clips.len(), 6);
    for id in ["yasurugi", "sachiko"] {
        let w = Witness::new(id);
        for folder in ["reaction", "big-side-hit", "kick-to-the-groin"] {
            let clip = clips.iter().find(|c| c.folder == folder && c.fighter == id).unwrap();
            let mut unapproved = clip.clone();
            unapproved.folder = "other-take".into();
            // Yasurugi preserves the keyed chest (before the blend); Sachiko
            // preserves the already trimmed and blended chest at either weight.
            for weight in if id == "yasurugi" { &[1.0][..] } else { &[0.5, 1.0][..] } {
                let a = w.once(&unapproved, *weight);
                let b = w.once(clip, *weight);
                let rot = |p: &[Transform], n: &str| p[w.ix[n]].rotation;
                let chest = |p: &[Transform]| rot(p,"Spine") * rot(p,"Spine1") * rot(p,"Spine2");
                assert!(chest(&a).dot(chest(&b)).abs() > 0.99999, "{id}/{folder}");
                // Independent historical artist-fit vs stock FK witness at source key 16.
                let expected = match (id, folder, *weight == 1.) {
                    ("yasurugi", "reaction", true) => 28.15191_f32,
                    ("yasurugi", "big-side-hit", true) => 27.32805_f32,
                    ("yasurugi", "kick-to-the-groin", true) => 26.20668_f32,
                    ("sachiko", "reaction", false) => 9.33824_f32,
                    ("sachiko", "reaction", true) => 37.34904_f32,
                    ("sachiko", "big-side-hit", false) => 7.06885_f32,
                    ("sachiko", "big-side-hit", true) => 28.55217_f32,
                    ("sachiko", "kick-to-the-groin", false) => 8.31218_f32,
                    ("sachiko", "kick-to-the-groin", true) => 33.25678_f32,
                    _ => unreachable!(),
                };
                let dot = rot(&a,"Spine").dot(rot(&b,"Spine")).abs().min(1.);
                let delta = (2. * dot.acos()).to_degrees();
                assert!((delta-expected).abs() < 0.03, "{id}/{folder}/{weight}: {delta}");
                let neck_fit = id == "yasurugi" && folder == "reaction";
                for (name, &i) in &w.ix {
                    assert_eq!(a[i].translation, b[i].translation);
                    assert_eq!(a[i].scale, b[i].scale);
                    match name.as_str() {
                        "Spine" | "Spine1" | "Spine2" => (),
                        "Neck" | "Head" if neck_fit => assert!(a[i].rotation.dot(b[i].rotation).abs() < 0.99999),
                        _ => assert_eq!(a[i].rotation, b[i].rotation, "{id}/{folder}/{name}"),
                    }
                }
            }
        }
    }
}

#[test]
fn stock_allowlist_rejects_crossed_or_unknown_metadata() {
    let clips = clips();
    for clip in &clips {
        let other_body = clips.iter().find(|c| c.fighter != clip.fighter).unwrap();
        let other_take = clips.iter().find(|c| c.folder != clip.folder).unwrap();
        let actor = clip.fighter.as_str();
        assert!(stock_reaction(clip, actor));
        assert!(!stock_reaction(clip, &other_body.fighter));
        for field in ["actor", "target", "source", "folder", "title"] {
            let mut wrong = clip.clone();
            match field {
                "actor" => wrong.fighter = other_body.fighter.clone(),
                "target" => wrong.target_sha256 = other_body.target_sha256.clone(),
                "source" => wrong.source_sha256 = other_take.source_sha256.clone(),
                "folder" => wrong.folder = other_take.folder.clone(),
                "title" => wrong.name = other_take.name.clone(),
                _ => unreachable!(),
            }
            assert!(!stock_reaction(&wrong, actor), "{actor}/{field}");
        }
    }
}

#[test]
fn same_folder_cache_never_substitutes_a_different_body_generation() {
    let clips = clips();
    let fresh = clips.iter().find(|c| c.fighter == "yasurugi" && c.folder == "reaction").unwrap();
    let mut pack = MotionLibrary::open(root().join("js/anim/local-motions-pack")).unwrap();
    let old = pack.clip(&fresh.folder, &fresh.fighter).unwrap();
    let w = Witness::new("yasurugi");
    let mut reused = NeutralPose::new(&w.snap);
    for c in [&*old, fresh, &*old] {
        assert_eq!(w.sample(&mut reused, c, 1.), w.once(c, 1.));
        let cached = reused.fitted_hit.as_ref().unwrap();
        assert_eq!(cached.target_sha256, c.target_sha256);
        assert_eq!(cached.tracks.len(), c.tracks.len());
    }
}
