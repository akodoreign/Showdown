//! End-to-end CPU receipts from the shipping CLI; never request PNGs.
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Output(PathBuf);
impl Output {
    fn run(label: &str, fighter: &str, seed: &str) -> Self {
        let out = Self(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target")
                .join(format!("weapon-capture-{}-{label}", std::process::id())),
        );
        let result = Command::new(env!("CARGO_BIN_EXE_rokugan-app"))
            .env(
                "ROKUGAN_ROOT",
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."),
            )
            .args([
                "--weapon-capture",
                fighter,
                "--facing",
                "both",
                "--seed",
                seed,
                "--receipt-dir",
            ])
            .arg(&out.0)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "weapon capture CLI: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        out
    }
    fn read(&self, fighter: &str, face: &str, clip: &str) -> Vec<u8> {
        let dir = self.0.join(fighter).join(face).join(clip);
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            1,
            "CPU mode must write only strip.json"
        );
        fs::read(dir.join("strip.json")).unwrap()
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn strip(bytes: &[u8], id: &str, face: &str) -> Vec<Value> {
    let doc: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(doc["fighter"], id);
    assert_eq!(doc["initial_facing"], face);
    let frames = doc["frames"].as_array().unwrap();
    assert_eq!(frames.len(), 6);
    assert!(
        frames
            .windows(2)
            .all(|p| p[0]["tick"].as_u64() < p[1]["tick"].as_u64())
    );
    for f in frames {
        assert_eq!(f["facing"], if face == "left" { -1.0 } else { 1.0 });
        assert!(f["source"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(f["file"].is_null());
        assert_eq!(f["saya_transform"].as_array().unwrap().len(), 16);
        assert_eq!(f["blade_transform"].as_array().unwrap().len(), 16);
    }
    frames.clone()
}

#[test]
fn weapon_draw_and_resheath_sample_live_heavy_mount() {
    let id = "rensei";
    let out = Output::run("draw", id, "7");
    for face in ["left", "right"] {
        let f = strip(&out.read(id, face, "weapon-draw-resheath"), id, face);
        for (n, beat) in [
            "seated-before",
            "draw",
            "drawn",
            "recovery",
            "resheath",
            "seated-after",
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(f[n]["beat"], beat);
            assert_eq!(f[n]["disarmed"], false);
            assert!(f[n]["drop"].is_null());
        }
        for i in [0, 5] {
            assert_eq!(f[i]["state"], "idle");
            assert_eq!(f[i]["draw_amount"], 0.0);
            let blade = f[i]["blade_transform"].as_array().unwrap();
            let saya = f[i]["saya_transform"].as_array().unwrap();
            assert!(
                blade
                    .iter()
                    .zip(saya)
                    .all(|(a, b)| (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() <= 1e-5)
            );
        }
        for i in 1..5 {
            assert_eq!(f[i]["state"], "attack");
            assert_eq!(f[i]["move"], "heavy");
            assert!(f[i]["move_frame"].is_number());
            assert_ne!(f[i]["blade_transform"], f[i]["saya_transform"]);
        }
        for i in [1, 4] {
            let a = f[i]["draw_amount"].as_f64().unwrap();
            assert!(0.0 < a && a < 1.0);
        }
        assert_eq!(f[2]["draw_amount"], 1.0);
    }
}

#[test]
fn weapon_drop_and_pickup_use_one_seeded_sim_record() {
    let id = "mitsue";
    let a = Output::run("drop-a", id, "7");
    let b = Output::run("drop-b", id, "7");
    let other_seed = Output::run("drop-different-seed", id, "19");
    for face in ["left", "right"] {
        for clip in ["weapon-draw-resheath", "weapon-drop-pickup"] {
            assert_eq!(
                a.read(id, face, clip),
                b.read(id, face, clip),
                "{face}/{clip}"
            );
        }
        let clip = "weapon-drop-pickup";
        let f = strip(&a.read(id, face, clip), id, face);
        let g = strip(&other_seed.read(id, face, clip), id, face);
        for (n, beat) in [
            "armed-before",
            "drop",
            "arc-apex",
            "landed",
            "approach",
            "pickup",
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(f[n]["beat"], beat);
        }
        assert_eq!(f[1]["opponent_move"], "kharmic");
        assert_eq!(f[1]["opponent_super"], true);
        assert!(f[1]["hp"].as_f64().unwrap() < f[0]["hp"].as_f64().unwrap());
        let record = &f[1]["drop"];
        assert!(record["id"].is_u64());
        assert_eq!(record["owner"], 0);
        assert_ne!(
            record["x"], g[1]["drop"]["x"],
            "the sim seed must move the landing target"
        );
        for (i, age) in [(1, 1), (2, 15), (3, 30), (4, 30)] {
            // The record identity and landing target stay fixed; its JS-style
            // render-sync clock advances independently of hitstop.
            for field in ["id", "owner", "x", "z"] {
                assert_eq!(f[i]["drop"][field], record[field]);
            }
            let sim_t = f[i]["drop"]["sim_t"].as_f64().unwrap();
            assert!((sim_t - f64::from(age) / 30.0).abs() < 1e-12);
            assert_eq!(f[i]["weapon_drop"], record["id"]);
            assert_eq!(f[i]["disarmed"], true);
            assert_eq!(f[i]["drop_visual_tick"], age);
            assert_eq!(f[i]["blade_source"], "sim-drop");
        }
        assert_ne!(f[2]["blade_transform"], f[3]["blade_transform"]);
        assert_eq!(f[3]["blade_transform"], f[4]["blade_transform"]);
        for i in [0, 5] {
            assert_eq!(f[i]["disarmed"], false);
            assert!(f[i]["weapon_drop"].is_null());
            assert!(f[i]["drop"].is_null());
            assert_eq!(f[i]["blade_source"], "hip-saya");
        }
        let dx = f[5]["world"][0].as_f64().unwrap() - record["x"].as_f64().unwrap();
        let dz = f[5]["world"][2].as_f64().unwrap() - record["z"].as_f64().unwrap();
        assert!(dx.hypot(dz) < 0.5);
    }
}
