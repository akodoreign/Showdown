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
fn dragon_vfx_preview_reads_the_submitted_head_in_both_facings() {
    let def = fighter_def("yosai");
    let mut rt = stage(&crate::app_root().unwrap(), def, None).unwrap();
    rt.rid = [Some(FighterId(0)), Some(FighterId(1))]; // CPU draw IDs only
    rt.dragon_fx.enabled = true;
    for (sp, is_super) in [(&def.specials[0], false), (&def.super_move, true)] {
        for face in [Facing::Left, Facing::Right] {
            let mut held_or_active = false;
            strip(&mut rt, def, face, &Cue::Special(sp, is_super), 9, |rt, _, t, cam| {
                let (draws, _) = rt.render_instances();
                let packet = rt.scene(cam, &draws, t).dragons[0].unwrap();
                let asset = rt.assets[0].as_ref().unwrap();
                let j = asset.rig.bone_index("Head").unwrap();
                let d = &draws[0];
                let head = (d.transform * d.palette[j] * asset.rig.bones[j].inverse_bind.inverse()).w_axis.truncate();
                assert!(packet.mouth.abs_diff_eq(head + Vec3::new(0.12 * packet.facing, 0.035, 0.035), 1e-5));
                assert_eq!(packet.facing, face.sign() as f32);
                let far_x = packet.mouth.x + packet.reach * packet.facing;
                assert!((far_x - (rt.m.f[0].x as f32 + packet.facing * sp.range.unwrap() as f32)).abs() < 1e-4);
                held_or_active |= packet.frame > packet.startup && packet.frame <= packet.startup + packet.active;
                Ok(())
            }).unwrap();
            assert!(held_or_active);
        }
    }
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
fn yari_render_instances_follow_preview_socket_in_both_facings() {
    let d = fighter_def("natsuko");
    let mut rt = stage(&crate::app_root().unwrap(), d, None).unwrap();
    rt.rid = [Some(FighterId(0)), Some(FighterId(1))];
    let asset = rt.assets[0].as_ref().unwrap();
    let socket = asset.rig.bone_index("RightHand").unwrap();
    let expected_local = Vec3::new(-0.02332, -0.11555, 0.03289) * asset.bind_scale();
    let bind = asset.rig.bones[socket].inverse_bind.inverse();
    let scale = asset.bind_scale();
    rt.held_props[0] = Some(HeldProp::yari(asset, FighterId(2), socket));
    // Use the same narrow collection path as fight and PNG capture; substitute
    // GPU handles only, so the body placement and real posed sockets are live.
    for face in [Facing::Right, Facing::Left] {
        strip(&mut rt, d, face, &Cue::State("idle"), 3, |rt, _, _, _| {
            let (draws, bodies) = rt.render_instances();
            assert_eq!(bodies, 2);
            assert_eq!(draws.len(), 3, "ready Natsuko must emit a held yari draw");
            let body = &draws[0];
            let yari = &draws[2];
            assert_eq!(yari.fighter, FighterId(2));
            assert_eq!(yari.palette, [Mat4::IDENTITY]);
            let palm = (body.transform * body.palette[socket] * bind).transform_point3(expected_local);
            assert!(yari.transform.transform_point3(Vec3::ZERO).abs_diff_eq(palm, 2e-5));
            let axis = body.transform.inverse().transform_vector3(yari.transform.transform_vector3(Vec3::Y));
            let expected = Vec3::new(0.50, 0., 0.89).normalize() * 0.82f32.cos() + Vec3::Y * 0.82f32.sin();
            assert!(axis.normalize().dot(expected) > 0.999, "carry axis {axis:?}, expected {expected:?}");
            assert!((axis.length() - scale).abs() < 1e-4);
            assert_eq!(yari.transform.determinant().is_sign_negative(), face == Facing::Left);
            Ok(())
        })
        .unwrap();
    }
    rt.m.f[0].disarmed = true;
    assert_eq!(rt.render_instances().0.len(), 2, "do not draw an already-disarmed yari");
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

#[test]
fn hit_and_block_aliases_match_the_frozen_js_donor_catalog() {
    // Frozen parity NAMING.md (roles/IDs/folders), joined to JS replay.js
    // contacts and game.js::hit. Hits pin the frozen shared donor catalog.
    // Blocks are procedural fight composites at JS guard heights now: every
    // fighter reports its own fight:block-high / fight:block-low stance with
    // no manifest take behind it (block-gait parity wave). hit-air has no JS
    // hitstun donor: it goes through the airborne knockdown / ImpactRecovery
    // path.
    let oracle = [
        ("hit-heavy", Some(10_024), "big-side-hit"),
        ("hit-low", Some(10_021), "kick-to-the-groin"),
        ("hit-light", Some(10_005), "reaction"),
        ("block-high", None, "fight:block-high"),
        ("block-low", None, "fight:block-low"),
    ];
    let lib = lib();
    let manifest = lib.manifest();
    let root = crate::app_root().unwrap();
    let mut errors = Vec::new();
    for d in &ROSTER {
        let mut rt = stage(&root, d, None).unwrap();
        let catalog = Catalog::new(d, manifest);
        for (alias, id, folder) in oracle {
            let (key, cue) = catalog.resolve(alias).unwrap();
            assert_eq!(key, alias);
            assert!(matches!(cue, Cue::State(state) if *state == alias));
            for face in [Facing::Left, Facing::Right] {
                let mut samples = 0;
                let mut mismatch = None;
                strip(&mut rt, d, face, cue, 6, |rt, _, _, _| {
                    let pose = rt.poses[0].as_ref().unwrap();
                    let selection = rt.ctrls[0].as_ref().unwrap().selection();
                    let got_id = manifest.entry(&pose.clip).map(|entry| entry.id);
                    if selection.gap || pose.clip != folder || got_id != id {
                        mismatch.get_or_insert_with(|| {
                            format!(
                                "{}/{}/{alias}: expected {folder} {id:?}, got {} {got_id:?}, gap={}",
                                d.id,
                                face.label(),
                                pose.clip,
                                selection.gap
                            )
                        });
                    }
                    samples += 1;
                    Ok(())
                })
                .unwrap();
                assert_eq!(samples, 6);
                errors.extend(mismatch);
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn live_tick_uses_latest_hitstun_role_in_both_fighter_slots() {
    use rokugan_sim::{fighter::Move, matchsim::ProjArg};

    let mut rt = stage(&crate::app_root().unwrap(), fighter_def("natsuko"), None).unwrap();
    rt.m.phase = "fight";
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    for def in 0..2 {
        let att = 1 - def;
        for f in &mut rt.m.f {
            f.to_neutral();
        }
        for (dmg, heavy_flag, guard, projectile, want) in [
            (200., false, "mid", false, "big-side-hit"), // damage >120 alone
            (20., false, "mid", false, "reaction"),      // replaces side during hitstun
            (20., true, "low", false, "kick-to-the-groin"), // low takes precedence
            (20., true, "mid", true, "reaction"),        // heavy projectile is not side
        ] {
            let mut mv = Move::blank("light");
            mv.dmg = dmg;
            mv.heavy = heavy_flag;
            mv.guard = guard;
            mv.stop = 8.;
            rt.m.f[att].mf += 1.; // next contact, not same-frame duplicate
            rt.m.f[def].hp = rt.m.f[def].max_hp;
            let proj = projectile.then(|| ProjArg::Bare {
                x: rt.m.f[att].x,
                vx: 0.,
            });
            rt.m.hit(att, def, &mv, proj, &mut hooks);
            assert!(rt.m.hitstop > 1.);
            let frozen_ticks = rt.m.hitstop as usize;
            for tick in 0..=frozen_ticks {
                rt.tick(&mut NullInput, &mut hooks);
                let expected_sf = if tick == frozen_ticks { 1. } else { 0. };
                assert_eq!(
                    (rt.m.f[def].state, rt.m.f[def].sf),
                    (State::Hitstun, expected_sf)
                );
                let pose = rt.poses[def].as_ref().unwrap();
                assert_eq!(
                    pose.clip, want,
                    "defender slot {def}, dmg {dmg}, guard {guard}, projectile {projectile}"
                );
            }
        }
    }
}
