//! Runtime channel addresses are canonical; record provenance and samples are not rewritten.
use rokugan_anim::{library::MotionClip, native::{NativeRecord, bind}};
use serde_json::{Value, json};

fn fixture(prefix: &str) -> Value {
    json!({"format":"showdown.native-motion.v1", "targetSha256":"target-unchanged",
        "source":{"sha256":"source-unchanged"}, "bindLegLength":1, "times":[0,1],
        "rootTravel":[[0,0,0],[2,0,3]], "clip":{"duration":1,"tracks":[
            {"name":format!("{prefix}Hips.position"),"type":"vector","times":[0,1],"values":[0,1,0,4,5,6]},
            {"name":format!("{prefix}Hips.quaternion"),"type":"quaternion","times":[0],"values":[0,0,0,1]},
            {"name":format!("{prefix}LeftHandIndex3.quaternion"),"type":"quaternion","times":[0],"values":[0,1,0,0]}
        ]}})
}

#[test]
fn aliases_bind_without_touching_provenance_or_key_order() {
    for prefix in ["", "mixamorig:", "mixamorig12:", "mixamorig", "mixamorig12"] {
        let raw = fixture(prefix);
        let rec = NativeRecord::parse(&raw.to_string()).unwrap();
        assert_eq!(rec.raw, raw);
        let clip = MotionClip::from_record(&rec, "probe", "natsuko").unwrap();
        assert_eq!((&*clip.target_sha256, &*clip.source_sha256), ("target-unchanged", "source-unchanged"));
        assert_eq!(clip.tracks.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["Hips.position", "Hips.quaternion", "LeftHandIndex3.quaternion"], "{prefix}");
        assert_eq!(clip.tracks[0].values, [0.,1.,0.,4.,5.,6.]);
        assert_eq!(clip.hips_in_place.unwrap().values, [0.,1.,0.,2.,5.,3.]);
        let sampling = bind(&rec, 2., false, false, "natsuko").unwrap();
        assert_eq!(sampling.sample(1.)[0], [4.,10.,6.]);
        let upper = bind(&rec, 1., true, true, "natsuko").unwrap();
        assert_eq!(upper.channels.len(), 1);
        assert_eq!(upper.channels[0].bone, "LeftHandIndex3");
        assert_eq!(upper.sample(1.)[0], [0.,1.,0.,0.]);
    }
}

#[test]
fn duplicate_channel_address_is_rejected_in_both_orders() {
    for name in ["Hips.position", "mixamorig8:Hips.position"] {
        for reverse in [false, true] {
            let mut raw = fixture("");
            let tracks = raw["clip"]["tracks"].as_array_mut().unwrap();
            let mut second = tracks[0].clone();
            second["name"] = json!(name);
            tracks.push(second);
            if reverse { tracks.reverse(); }
            let error = NativeRecord::parse(&raw.to_string()).unwrap_err().to_string();
            assert!(error.contains("duplicate") && error.contains("Hips.position"), "{error}");
        }
    }
}

#[test]
fn foreign_or_malformed_addresses_and_wrong_track_kinds_fail_closed() {
    for name in ["Armature:Hips.position", "Mixamorig:Hips.position", "mixamorig:hips.position",
        "mixamorig::Hips.position", "mixamorig:.position", "Hips", ".position", "Hips.position.x",
        "LeftEye.position", "Hips.POSITION", "Hips.quaternion"] {
        let mut raw = fixture("");
        raw["clip"]["tracks"][0]["name"] = json!(name);
        assert!(NativeRecord::parse(&raw.to_string()).unwrap_err().to_string().contains(name), "{name}");
    }
}
