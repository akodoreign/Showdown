//! Equipped neutral is a display layer, not an attack/fall or held-gap source.
use rokugan_anim::{
    controller::{AnimationController, MatchContext},
    library::MotionLibrary,
};
use rokugan_scene::rig::Rig;
use rokugan_sim::{
    data,
    fighter::{Fighter, Move, State},
};
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn pack() -> MotionLibrary {
    MotionLibrary::open(repo().join("js/anim/local-motions-pack")).unwrap()
}
fn rig(id: &str) -> Rig {
    let mut rig = Rig::load(&repo().join(format!("art/True3d/{id}/{id}_base.glb"))).unwrap();
    rig.size_to_height(data::standing_height(id) as f32);
    rig.update_world();
    rig
}
fn controller(id: &str, rig: &Rig, lib: MotionLibrary) -> AnimationController {
    let mut ctrl = AnimationController::new(id, lib).unwrap();
    ctrl.bind(rig).unwrap();
    ctrl
}
fn context(pf: u32, phase: &'static str) -> MatchContext<'static> {
    MatchContext {
        phase,
        pf: f64::from(pf),
        ..MatchContext::default()
    }
}

#[test]
fn equipped_idle_donor_changes_only_upper_channels() {
    // Empty manifest is the real missing-pack route, not a mocked sampler.
    let dir = std::env::temp_dir().join(format!("showdown-neutral-empty-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), "[]").unwrap();
    let empty = MotionLibrary::open(&dir).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    let id = "chihaya";
    let rig = rig(id);
    let mut composed = controller(id, &rig, pack());
    let mut base = controller(id, &rig, empty);
    let mut f = Fighter::new(data::fighter_def(id), 1);
    f.state = State::Idle;
    let ix = |n: &str| rig.bone_index(n).unwrap();
    let lower = [
        "Hips",
        "LeftUpLeg",
        "LeftLeg",
        "LeftFoot",
        "LeftToeBase",
        "RightUpLeg",
        "RightLeg",
        "RightFoot",
        "RightToeBase",
    ];
    for pf in 1..=185 {
        f.sf = f64::from(pf);
        let ctx = context(pf, "fight");
        let got = composed.update(&f, &ctx).unwrap();
        let procedural = base.update(&f, &ctx).unwrap();
        for name in lower
            .into_iter()
            .chain(["LeftHandThumb1", "LeftHandThumb2", "LeftHandThumb3"])
        {
            assert_eq!(
                got.bones[ix(name)],
                procedural.bones[ix(name)],
                "base-owned {name} at {pf}"
            );
        }
        assert_eq!(got.root, procedural.root);
        assert!(
            !base.selection().gap,
            "base stays available without pack content"
        );
        assert_eq!(
            composed.selection().folder,
            "pro-sword-and-shield--sword-and-shield-idle-4"
        );
        if pf == 45 {
            let point = |name: &str| {
                let i = ix(name);
                (got.skinning[i] * rig.bones[i].inverse_bind.inverse())
                    .w_axis
                    .truncate()
            };
            let lean =
                (glam::Quat::from_rotation_y(got.root.yaw) * (point("Neck") - point("Hips"))).x;
            assert!(
                (0.05..0.18).contains(&lean),
                "Chihaya's standing-back fit must not leave a collapsed torso: {lean}"
            );
            for n in ["RightForeArm", "LeftForeArm"] {
                assert!(
                    got.bones[ix(n)]
                        .rotation
                        .dot(procedural.bones[ix(n)].rotation)
                        .abs()
                        < 0.999,
                    "donor must animate {n}"
                );
            }
            assert_eq!(
                got.bones,
                composed.update(&f, &ctx).unwrap().bones,
                "same tick is idempotent"
            );
        }
    }
}

#[test]
fn natsuko_equipped_idle_selects_one_hand_yari_carry() {
    let id = "natsuko";
    let mut rig = rig(id);
    let mut ctrl = controller(id, &rig, pack());
    let mut f = Fighter::new(data::fighter_def(id), 1);
    f.state = State::Idle;
    for pf in 1..=30 {
        f.sf = f64::from(pf);
        let frame = ctrl.update(&f, &context(pf, "fight")).unwrap();
        assert_eq!(ctrl.selection().source, "neutral-base:yari-one-hand");
        assert_eq!(frame.clip, "-");
        assert!(!ctrl.selection().gap);
        frame.apply(&mut rig);
    }
    let point = |n: &str| rig.bone(n).unwrap().world.w_axis.truncate();
    let hips = point("Hips");
    assert!(point("RightHand").x < hips.x && point("LeftHand").x > hips.x);
    for side in ["Left", "Right"] {
        let upper = point(&format!("{side}ForeArm")) - point(&format!("{side}Arm"));
        assert!(
            upper.normalize().y < -0.8,
            "{side} elbow should hang below its own shoulder"
        );
    }
    f.disarmed = true;
    ctrl.update(&f, &context(31, "fight")).unwrap();
    assert_eq!(ctrl.selection().folder, "fighting-idle");
}

#[test]
fn equipped_idle_does_not_feed_legacy_clip_history() {
    // A fight-phase idle is visible equipped neutral. The same idle in a KO
    // context without participants is the legacy path, with identical sim state.
    for id in ["natsuko", "rensei", "katsuo"] {
        let rig = rig(id);
        let mut equipped = controller(id, &rig, pack());
        let mut legacy = controller(id, &rig, pack());
        let mut f = Fighter::new(data::fighter_def(id), 1);
        let mut kick = Move::blank("kick");
        kick.normal = true;
        kick.startup = 8.;
        kick.active = 5.;
        kick.recovery = 14.;
        kick.total = 27.;
        // Walk alone captures arena plants from the displayed pose. This test's
        // root is stationary, so each version must retain its own idle ankles.
        let feet = |p: &rokugan_anim::pose::PoseFrame| ["LeftFoot", "RightFoot"].map(|name| {
            let i = rig.bone_index(name).unwrap();
            (p.skinning[i] * rig.bones[i].world).w_axis.truncate().with_y(0.)
        });
        let mut last_plants = None;
        let mut pf = 0;
        for (state, length) in [
            (State::Idle, 4),
            (State::Attack, 27),
            (State::Idle, 45),
            (State::Grasped, 12), // Still-gapped legacy selection: hold the raw history.
            (State::Idle, 24),
            (State::Jump, 12), // Authored air base intentionally eases out of displayed idle.
            (State::Idle, 24),
            // These are display-independent legacy selections. ImpactRecovery instead
            // intentionally captures the displayed idle and its shoulder heading;
            // its source-dependent handoff has a separate controller regression.
            (State::Walk, 20),
            (State::Backstep, 12),
        ] {
            f.state = state;
            f.y = if state == State::Jump { 0.6 } else { 0.0 };
            f.move_ = (state == State::Attack).then(|| kick.clone());
            f.intent.x = -1.; // also exercise the old nodachi guard history
            for sf in 1..=length {
                pf += 1;
                // Retain identical legacy history across two neutral source changes.
                f.disarmed = id == "rensei" && state == State::Idle && (10..16).contains(&sf);
                f.sf = f64::from(sf);
                f.mf = if state == State::Attack { f.sf } else { 0. };
                let got = equipped.update(&f, &context(pf, "fight")).unwrap();
                let expected = legacy
                    .update(
                        &f,
                        &context(pf, if state == State::Idle { "ko" } else { "fight" }),
                    )
                    .unwrap();
                if state == State::Idle {
                    last_plants = Some([feet(&got), feet(&expected)]);
                } else if state == State::Walk {
                    for (here, prior) in [feet(&got), feet(&expected)].into_iter().zip(last_plants.unwrap()) {
                        for (a, b) in here.into_iter().zip(prior) {
                            assert!(a.distance(b) < 0.012, "{id}/rail/{sf}: {}", a.distance(b));
                        }
                    }
                } else {
                    assert_eq!(
                        equipped.selection(),
                        legacy.selection(),
                        "{id}/{state:?}/{sf}"
                    );
                    assert_eq!(got.root, expected.root, "{id}/{state:?}/{sf}");
                    if state == State::Jump && sf < 6 {
                        assert_eq!(equipped.selection().source, "stance:air");
                        continue; // Only the new source's entry depends on displayed idle.
                    }
                    assert_eq!(got.bones, expected.bones, "{id}/{state:?}/{sf}");
                    assert_eq!(got.skinning, expected.skinning, "{id}/{state:?}/{sf}");
                }
            }
        }
    }
}
