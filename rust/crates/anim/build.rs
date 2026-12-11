//! Embed the named fight animation records from the existing bundled JS bank.
//! Keep ID/offset/count discovery with the manifest, not in gameplay code.
use std::{env, fs, path::PathBuf};
fn main() {
    let bank = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../../../js/anim");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let manifest = bank.join("humanoid-motions.json");
    let binary = bank.join("humanoid-motions.bin");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rerun-if-changed={}", binary.display());
    let entries: serde_json::Value = serde_json::from_slice(&fs::read(manifest).unwrap()).unwrap();
    let data = fs::read(binary).unwrap();
    for (id, name) in [
        (171, "Hit_Reaction_to_Waist"),
        (174, "Face_Punch_Reaction"),
        (7, "BeHit_FlyUp"),
        (366, "falling_down"),
        (350, "Stand_Up7"),
        (468, "Back_Jump"),
        (422, "Rising_Flying_Kick"),
    ] {
        let entry = entries
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == id)
            .expect("required bundled motion record absent");
        assert_eq!(entry["name"], name);
        let start = entry["offset"].as_u64().unwrap() as usize;
        let count = entry["count"].as_u64().unwrap() as usize;
        assert!(count >= 2);
        let keys = &data[start..start + count * 59];
        let duration = entry["duration"].as_f64().unwrap();
        assert!(duration > 0.);
        fs::write(
            output.join(format!("hit-{id}-duration.rs")),
            format!("{duration:?}_f64"),
        )
        .unwrap();
        fs::write(output.join(format!("hit-{id}.bin")), keys).unwrap();
    }
}
