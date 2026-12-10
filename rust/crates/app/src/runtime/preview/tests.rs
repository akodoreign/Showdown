use super::*;
use rokugan_render::{FighterId, assets::STANDING_MODEL_YAW};
use rokugan_sim::{data::fighter_def, fighter::State};
fn request(s: &str) -> Result<Request, String> {
    Request::parse(&s.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).unwrap()
}
fn lib() -> MotionLibrary {
    MotionLibrary::open(crate::motion_root(&crate::app_root().unwrap())).unwrap()
}
#[test]
fn cli_validates_before_rendering() {
    let req = request("--facing left --preview natsuko idle --frames 1 --png-dir custom").unwrap();
    assert_eq!(req.frames, 1);
    assert_eq!(req.facing, [Facing::Left]);
    assert_eq!(req.png_dir, PathBuf::from("custom"));
    assert_eq!(request("--preview-all").unwrap().facing.len(), 2);
    for s in [
        "--preview",
        "--preview natsuko --frames 4",
        "--preview bogus idle",
        "--preview natsuko idle --preview-all",
        "--preview-all --frames 0",
        "--preview-all --frames 10001",
        "--preview-all --facing forward",
        "--preview-all --frames 2 --frames 3",
        "--preview-all --png-dir",
        "--preview-all --smoke-frames 3",
    ] {
        assert!(request(s).is_err(), "{s}");
    }
    let msg = run(&request("--preview natsuko ../unknown").unwrap()).unwrap_err();
    assert!(
        msg.contains("../unknown")
            && msg.contains("valid names:")
            && msg.contains("crHeavy")
            && msg.contains("spearthrow")
            && msg.contains("10001"),
        "{msg}"
    );
}
#[test]
fn paths_count_and_closed_interval() {
    let base = Path::new("out-rust");
    let dir = path_for(base, "natsuko", Facing::Left, "crHeavy");
    let slots = frame_slots(6, 13);
    assert_eq!(slots, [0, 3, 5, 8, 10, 13]);
    let files: Vec<_> = slots
        .iter()
        .enumerate()
        .map(|(i, _)| dir.join(filename(i as u32)))
        .collect();
    assert_eq!(files.len(), 6);
    assert_eq!(files[0], base.join("natsuko/left/crHeavy/frame_0000.png"));
    assert_eq!(files[5], base.join("natsuko/left/crHeavy/frame_0005.png"));
    assert_eq!(frame_slots(1, 30), [0]);
    assert_eq!(frame_slots(6, 1), [0, 0, 0, 1, 1, 1]);
}
#[test]
fn every_manifest_id_resolves_only_for_eligible_actors() {
    let lib = lib();
    for d in &ROSTER {
        let c = Catalog::new(d, lib.manifest());
        for e in &lib.manifest().entries {
            let got = c.resolve(&e.id.to_string());
            if lib.manifest().available(&e.folder, d.id) {
                assert!(matches!(got.unwrap().1,Cue::Take(folder) if folder==&e.folder));
            } else {
                assert!(got.is_err());
            }
        }
    }
}
#[test]
fn attack_strip_reaches_recovery_and_replays_after_another_clip() {
    let d = fighter_def("sachiko");
    let mut rt = stage(&crate::app_root().unwrap(), d, None).unwrap();
    let mut trace = |cue| {
        let mut rows = Vec::new();
        strip(&mut rt, d, Facing::Right, &cue, 6, |rt, _, _, _| {
            let f = &rt.m.f[0];
            let phase = f
                .move_
                .as_ref()
                .map(|m| (f.mf, m.startup, m.active, m.total));
            let p = rt.poses[0].as_ref().unwrap();
            rows.push((phase, p.clip.clone(), p.skinning.clone()));
            Ok(())
        })
        .unwrap();
        rows
    };
    let a = trace(Cue::Normal("heavy"));
    trace(Cue::State("walk-back"));
    assert_eq!(a, trace(Cue::Normal("heavy")));
    assert!(
        a.iter()
            .all(|(_, source, _)| source == "great-sword--great-sword-slash")
    );
    let (start, _, _, _) = a[0].0.unwrap();
    let (end, startup, active, total) = a[5].0.unwrap();
    assert_eq!(start, 0.);
    assert!(end > startup + active && end >= total - 1.);
    assert_ne!(a[0].2, a[2].2);
}

#[test]
fn gallery_camera_matches_js_contact_fixture() {
    let mut rt = bare();
    rt.m.f[0].x = -0.825;
    rt.m.f[1].x = 0.825;
    let camera = GalleryView::new().fight(&rt.m);
    // Stock THREE.PerspectiveCamera + js/game.js setViewOffset, 1280x720.
    for (y, x_ref, y_ref) in [(0., 0.4436021, 0.8296275), (1.8, 0.4432503, 0.6105878)] {
        let p = camera.project(Vec3::new(-0.825, y, 0.), ASPECT).unwrap();
        assert!(
            (p.x - x_ref).abs() < 0.0001 && (p.y - y_ref).abs() < 0.0001,
            "{p:?}"
        );
    }
}

fn bare() -> MatchRuntime {
    let none = Path::new("/no-preview-art");
    MatchRuntime::start(
        StartParams {
            root: none,
            motion_root: none,
            fighters: ["natsuko".into(), "rensei".into()],
            arena: None,
            stage_mode: Default::default(),
            seed: 7,
            difficulty: 0.,
            cpu: [false, false],
            training: Training::Off,
            renderer: None,
            aspect: ASPECT,
        },
        &mut TickHooks::<kira::DefaultBackend>::new(
            None,
            &mut HudState::default(),
            &mut Counts::default(),
            0,
        ),
    )
    .unwrap()
}
#[test]
fn every_gallery_action_has_a_finite_interval_both_facings() {
    let lib = lib();
    let mut rt = bare();
    let mut errors = Vec::new();
    for d in &ROSTER {
        let c = Catalog::new(d, lib.manifest());
        let keys = c
            .grid
            .iter()
            .filter(|(_, c)| !matches!(c, Cue::Take(_)))
            .collect::<Vec<_>>();
        println!(
            "preview-grid {} {}",
            d.id,
            keys.iter()
                .map(|(k, _)| k.as_str())
                .collect::<Vec<_>>()
                .join(",")
        );
        for (key, cue) in keys {
            for face in [Facing::Right, Facing::Left] {
                if let Err(e) = playback::play(&mut rt, d, face, cue, 150, |_, _| Ok(())) {
                    errors.push(format!("{}/{}/{key}: {e}", d.id, face.label()));
                }
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
#[test]
fn dummy_catches_and_releases_subject_in_both_directions() {
    let mut rt = bare();
    for face in [Facing::Left, Facing::Right] {
        for back in [false, true] {
            let mut seen = [false; 3];
            playback::play(
                &mut rt,
                fighter_def("natsuko"),
                face,
                &Cue::State(if back {
                    "throw-victim-back"
                } else {
                    "throw-victim"
                }),
                150,
                |rt, t| {
                    if t == Some(0) {
                        assert_eq!(rt.m.f[1].def.id, "rensei");
                        assert!(rt.m.ai.iter().all(Option::is_none));
                        assert_eq!(rt.m.f[0].facing, face.sign());
                        assert!(rt.m.f[0].facing * (rt.m.f[1].x - rt.m.f[0].x) > 0.);
                        seen[0] = true;
                    }
                    if rt.m.f[0].state == State::Grasped {
                        seen[1] = true;
                    }
                    if rt.m.f[0].state == State::Knockdown {
                        seen[2] = true;
                        assert_eq!(
                            rt.m.f[0].facing,
                            if back { -face.sign() } else { face.sign() }
                        );
                    }
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(seen, [true; 3]);
        }
    }
}
#[test]
fn actual_draw_root_mirrors_yaw_without_double_turn_and_replays() {
    let d = fighter_def("natsuko");
    let mut rt = stage(&crate::app_root().unwrap(), d, None).unwrap();
    rt.rid = [Some(FighterId(0)), Some(FighterId(1))];
    let cue = Cue::Take("great-sword--great-sword-walk".into());
    let mut first = Vec::new();
    for (i, face) in [Facing::Right, Facing::Left, Facing::Right]
        .into_iter()
        .enumerate()
    {
        let mut poses = Vec::new();
        strip(&mut rt, d, face, &cue, 6, |rt, _, _, _| {
            let instances = rt.instances();
            assert_eq!(instances.len(), 2);
            let ray = instances[0].transform.transform_vector3(Vec3::Z);
            assert!((ray.x.atan2(ray.z) - face.sign() as f32 * STANDING_MODEL_YAW).abs() < 1e-5);
            assert!(
                (STANDING_MODEL_YAW - 1.02).abs() < 1e-6,
                "re-evaluate baseline when facing fix lands"
            );
            poses.push(instances[0].palette.to_vec());
            Ok(())
        })
        .unwrap();
        assert_eq!(poses.len(), 6);
        assert_ne!(poses[0], poses[2]);
        if i == 0 {
            first = poses;
        } else {
            assert_eq!(poses, first);
        }
    }
}
