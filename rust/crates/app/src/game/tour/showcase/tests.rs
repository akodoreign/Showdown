use super::{host::BOUT_TICKS, overlay::Overlay, *};
use crate::{SaveFile, game::GameApp};
use rokugan_input::{InputHub, MenuNav};
use rokugan_ui::{AppFlow, FrameAction, MatchSetup, Mode, Screen};
use std::{
    collections::HashSet,
    fs,
    sync::atomic::{AtomicUsize, Ordering},
};

const SPOTLIGHT_JSON: &str = r#"{"fighter":"mitsue","clips":["stHeavy","crHeavy"],"stage":"scorpion_rooftops","note":"Mitsue tanto read restored"}"#;

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!(
                "tour-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn seeded_showcase_replays_rotates_and_skips() {
    let run = |seed| {
        let mut s = Schedule::new(seed, None);
        (0..100)
            .map(|_| {
                let current = (s.segment, s.demo);
                s.advance();
                current
            })
            .collect::<Vec<_>>()
    };
    let a = run(42);
    assert_eq!(a, run(42));
    assert_ne!(a, run(43));
    let order = [
        Segment::Bout,
        Segment::Gallery,
        Segment::Menus,
        Segment::Story,
        Segment::SetPiece,
    ];
    assert!(
        a.chunks_exact(order.len())
            .all(|loop_| loop_.iter().map(|(seg, _)| *seg).eq(order))
    );
    let bouts: Vec<_> = a.iter().step_by(order.len()).map(|(_, d)| d).collect();
    assert_eq!(
        bouts.iter().map(|d| d.arena).collect::<HashSet<_>>().len(),
        ARENAS.len()
    );
    assert_eq!(
        bouts
            .iter()
            .map(|d| d.fighters)
            .collect::<HashSet<_>>()
            .len(),
        PAIRS.len()
    );
    assert_eq!(
        bouts.iter().map(|d| d.seed).collect::<HashSet<_>>().len(),
        bouts.len()
    );
}

#[test]
fn valid_spotlight_opens_first_with_exact_note_and_clip_ids() {
    let scratch = Scratch::new();
    let file = scratch.0.join("spotlight.json");
    fs::write(&file, SPOTLIGHT_JSON).unwrap();
    let root = crate::app_root().unwrap();
    let mut app = windowless(&["--tour", "--seed", "42"]);
    app.showcase = Some(Showcase::load(&app.cli, &root, &file, app.ui.context()));
    app.start_cli_match();
    let s = app.showcase.as_ref().unwrap();
    assert_eq!(s.schedule.segment, Segment::Spotlight);
    assert_eq!(
        s.schedule.spotlight.as_ref().unwrap().clips,
        ["stHeavy", "crHeavy"]
    );
    let snapshot = s.overlay.snapshot();
    assert_eq!(snapshot.note.as_deref(), Some("Mitsue tanto read restored"));
    assert!(snapshot.detail.contains("stHeavy"));
    let rt = app.runtime.as_ref().unwrap();
    assert_eq!(rt.fighters[0], "mitsue");
    assert_eq!(rt.arena_name.as_deref(), Some("scorpion_rooftops"));
    let seed = s.schedule.demo;
    app.skip_showcase();
    app.sim_tick();
    let s = app.showcase.as_ref().unwrap();
    assert_eq!(s.schedule.segment, Segment::Bout);
    assert_eq!(s.schedule.demo, seed);
    assert_eq!(s.overlay.snapshot().note, None);
}

#[test]
fn missing_and_malformed_spotlight_keep_default_order() {
    let scratch = Scratch::new();
    let path = scratch.0.join("spotlight.json");
    let cli = Cli {
        seed: 123,
        ..Cli::default()
    };
    let root = crate::app_root().unwrap();
    let expected = Schedule::new(cli.seed, None).demo;
    let mut documents = vec![None, Some("{".into()), Some("{}".into())];
    documents.extend(
        [
            SPOTLIGHT_JSON.replace("mitsue", "unknown"),
            SPOTLIGHT_JSON.replace("scorpion_rooftops", "unknown"),
            SPOTLIGHT_JSON.replace("stHeavy", "unknown"),
            SPOTLIGHT_JSON.replace(r#""stHeavy","crHeavy""#, ""),
        ]
        .into_iter()
        .map(Some),
    );
    for doc in documents {
        if let Some(doc) = doc {
            fs::write(&path, doc).unwrap();
        }
        let s = Showcase::load(&cli, &root, &path, &egui::Context::default());
        assert_eq!(s.schedule.segment, Segment::Bout);
        assert_eq!(s.schedule.demo, expected);
        assert!(s.schedule.spotlight.is_none());
    }
}

#[test]
fn live_status_survives_failed_build_without_relaunch() {
    let scratch = Scratch::new();
    let path = scratch.0.join("status.json");
    let mut overlay = Overlay::new(&egui::Context::default(), path.clone());
    overlay.update(0, "CPU VS CPU", "one", None);
    let failure = r#"{"schema_version":1,"status":"failed","sha":"0123456789abcdef0123456789abcdef01234567","message":"build failed at 0123456789ab"}"#;
    let identity = overlay.snapshot().build;
    assert!(!identity.is_empty());
    assert_eq!(overlay.snapshot().failure, None);
    fs::write(&path, failure).unwrap();
    overlay.update(60, "CPU VS CPU", "two", None);
    assert_eq!(
        overlay.snapshot().failure.as_deref(),
        Some("build failed at 0123456789ab")
    );
    assert_eq!(overlay.snapshot().build, identity);
    fs::write(&path, r#"{"schema_version":1,"status":"ok","sha":"0123456789abcdef0123456789abcdef01234567","message":""}"#).unwrap();
    overlay.update(120, "MENUS", "", None);
    assert_eq!(overlay.snapshot().failure, None);
    fs::write(&path, failure).unwrap();
    overlay.update(180, "MENUS", "", None);
    assert!(overlay.snapshot().failure.is_some());
    fs::write(
        &path,
        failure.replace("schema_version\":1", "schema_version\":2"),
    )
    .unwrap();
    overlay.update(240, "MENUS", "", None);
    assert_eq!(overlay.snapshot().failure, None);
    fs::write(&path, failure).unwrap();
    overlay.update(300, "MENUS", "", None);
    assert!(overlay.snapshot().failure.is_some());
    fs::remove_file(&path).unwrap();
    overlay.update(360, "MENUS", "", None);
    assert_eq!(overlay.snapshot().failure, None);
}

fn windowless(args: &[&str]) -> GameApp {
    let cli = Cli::parse(args.iter().copied().map(str::to_owned)).unwrap();
    let save = SaveFile::default();
    let hub = InputHub::headless(save.settings.input.clone());
    GameApp::from_session(&cli, crate::app_root().unwrap(), None, save, hub).unwrap()
}

#[test]
fn ordinary_fight_and_hud_bytes_are_unchanged_without_tour() {
    fn replay(status: Option<&Path>, with_overlay: bool) -> (Vec<u8>, Vec<u8>) {
        let cli = Cli {
            no_audio: true,
            tour_status: status.map(Path::to_path_buf),
            ..Cli::default()
        };
        let save = SaveFile::default();
        let hub = InputHub::headless(save.settings.input.clone());
        let mut app =
            GameApp::from_session(&cli, crate::app_root().unwrap(), None, save, hub).unwrap();
        assert!(app.showcase.is_none());
        assert!(!app.showcase_gallery() && !app.showcase_select());
        let ctx = app.ui.context().clone();
        if with_overlay {
            let mut layer = Overlay::new(&ctx, status.unwrap().to_path_buf());
            layer.update(0, "CPU VS CPU", "positive control", None);
        }
        app.apply_ui_action(FrameAction::Start(MatchSetup {
            mode: Mode::VersusCpu,
            fighters: ["natsuko".into(), "haruki".into()],
            outfits: [None, None],
            arena: "kakita_garden".into(),
        }));
        let mut fight = Vec::new();
        for _ in 0..360 {
            app.sim_tick();
            let m = &app.runtime.as_ref().unwrap().m;
            for f in &m.f {
                for n in [f.x, f.y, f.z, f.hp, f.rage, f.mf, f.sf] {
                    fight.extend(n.to_bits().to_le_bytes());
                }
                fight.push(f.state as u8);
            }
        }
        assert_eq!(app.flow.screen, Screen::Match);
        let rt = app.runtime.as_ref().unwrap();
        let flow = AppFlow {
            screen: app.flow.screen,
            nav: MenuNav::default(),
            bout: Some(&rt.m),
            feedback: app
                .hud
                .feedback(app.tick_count, [&rt.fighters[0], &rt.fighters[1]]),
            tour_segment: app.tour.index(),
            arcade_next: false,
            mode: app.flow.mode,
            key_pressed: None,
            settings: Some(&app.save.settings),
        };
        app.ui.set_raw_input(egui::RawInput {
            time: Some(6.),
            ..Default::default()
        });
        app.ui.render(&flow);
        let mut out = app.ui.take_output().unwrap();
        let mut hud = Vec::new();
        for clipped in ctx.tessellate(out.shapes, out.pixels_per_point) {
            let egui::epaint::Primitive::Mesh(mesh) = clipped.primitive else {
                panic!("expected CPU mesh");
            };
            hud.extend(format!("{:?}", mesh.texture_id).bytes());
            for &i in &mesh.indices {
                hud.extend(i.to_le_bytes());
            }
            for p in [clipped.clip_rect.min, clipped.clip_rect.max] {
                hud.extend(p.x.to_le_bytes());
                hud.extend(p.y.to_le_bytes());
            }
            for v in mesh.vertices {
                for f in [v.pos.x, v.pos.y, v.uv.x, v.uv.y] {
                    hud.extend(f.to_le_bytes());
                }
                hud.extend(v.color.to_array());
            }
        }
        // Unordered texture maps are sorted by id; intra-texture deltas and
        // mesh draw order are preserved, including every float bit and texel.
        let mut textures: Vec<_> = out.textures_delta.set.iter().collect();
        textures.sort_by_key(|(id, _)| **id);
        for (id, deltas) in textures {
            for delta in deltas {
                hud.extend(format!("{id:?}{:?}{:?}", delta.pos, delta.options).bytes());
                let egui::ImageData::Color(img) = &delta.image;
                for n in img.resolution() {
                    hud.extend(n.to_le_bytes());
                }
                for p in img.pixels() {
                    hud.extend(p.to_array());
                }
            }
        }
        let mut free: Vec<_> = out.textures_delta.free.iter().copied().collect();
        free.sort_unstable();
        for id in free {
            hud.extend(format!("{id:?}").bytes());
        }
        out.textures_delta.clear();
        assert!(!hud.is_empty());
        (fight, hud)
    }
    let scratch = Scratch::new();
    let status = scratch.0.join("status.json");
    fs::write(&status, r#"{"schema_version":1,"status":"failed","sha":"0123456789abcdef0123456789abcdef01234567","message":"build failed at 0123456789ab"}"#).unwrap();
    let baseline = replay(None, false);
    let disabled = replay(Some(&status), false);
    assert!(baseline.0 == disabled.0, "opt-out fight bytes changed");
    assert!(baseline.1 == disabled.1, "opt-out HUD bytes changed");
    let control = replay(Some(&status), true);
    assert!(
        baseline.0 == control.0,
        "tour layer touched fight simulation"
    );
    assert!(
        baseline.1 != control.1,
        "tour layer did not reach the real HUD output"
    );
}

#[test]
fn windowless_host_walks_real_showcase_paths() {
    use super::host::{MenuShot, SetPiece};
    use rokugan_story::{Beat, iuchiban::ActiveForm};
    let mut app = windowless(&["--tour", "--seed", "7"]);
    let scratch = Scratch::new();
    app.showcase = Some(Showcase::from_parts(
        7,
        None,
        scratch.0.join("missing"),
        app.ui.context(),
    ));
    let segment = |app: &GameApp| app.showcase.as_ref().unwrap().schedule.segment;
    app.start_cli_match();
    assert_eq!(segment(&app), Segment::Bout);
    let rt = app.runtime.as_ref().unwrap();
    assert!(rt.m.opts.cpu1 && rt.m.opts.cpu2 && rt.m.opts.difficulty == 4.);
    assert_eq!((rt.m.opts.rounds, rt.m.clock), (1., 15.));
    let mut reached_ko = false;
    for _ in 0..BOUT_TICKS {
        if segment(&app) != Segment::Bout {
            break;
        }
        reached_ko |= app.runtime.as_ref().unwrap().m.phase == "ko";
        app.sim_tick();
    }
    assert!(reached_ko, "short bout never reached its result phase");
    assert_eq!(segment(&app), Segment::Gallery);
    let mut gallery_actors = HashSet::new();
    let mut clips = HashSet::new();
    while segment(&app) == Segment::Gallery && app.tick_count < 9_000 {
        let s = app.showcase.as_ref().unwrap();
        let snap = s.overlay.snapshot();
        clips.insert(snap.detail);
        let rt = app.runtime.as_ref().unwrap();
        gallery_actors.insert(rt.fighters[0].clone());
        assert_ne!(rt.fighters[0], rt.fighters[1]);
        assert!(!rt.m.opts.cpu1 && !rt.m.opts.cpu2);
        app.sim_tick();
    }
    assert_eq!(gallery_actors.len(), 2);
    assert_eq!(clips.len(), 24);
    assert_eq!(segment(&app), Segment::Menus);
    let mut screens = Vec::new();
    let mut took_idle = false;
    while segment(&app) == Segment::Menus {
        let shot = app.showcase.as_ref().unwrap().menu_shot().unwrap();
        if screens.last() != Some(&shot) {
            screens.push(shot);
        }
        if shot == MenuShot::Select {
            let rt = app.runtime.as_ref().unwrap();
            took_idle |= rt.m.f[0].sf > 30.;
        }
        app.sim_tick();
    }
    assert_eq!(
        screens,
        [
            MenuShot::Title,
            MenuShot::Select,
            MenuShot::Stages,
            MenuShot::Versus
        ]
    );
    assert!(took_idle);
    assert_eq!(segment(&app), Segment::Story);
    let run = app.flow.story.as_ref().unwrap();
    assert_eq!(run.staged_frame().unwrap().scene.stage, Some("kaiu_wall"));
    app.skip_showcase();
    app.sim_tick();
    assert_eq!(segment(&app), Segment::SetPiece);
    assert_eq!(
        app.runtime.as_ref().unwrap().arena_name.as_deref(),
        Some("unicorn_steppe")
    );
    let mut wan = false;
    let mut persimmon = false;
    let mut mirror = false;
    let mut true_form = false;
    let end = app.tick_count + 4_000;
    while segment(&app) == Segment::SetPiece && app.tick_count < end {
        if let Some(run) = &app.flow.story {
            wan |= matches!(run.beat(), Some(Beat::WanClip { .. }));
            persimmon |= matches!(run.beat(), Some(Beat::Line(l)) if l.text.contains("Persimmon"));
        }
        if matches!(
            app.showcase.as_ref().unwrap().set_piece,
            SetPiece::Tomb { .. }
        ) {
            assert_eq!(
                app.runtime.as_ref().unwrap().arena_name.as_deref(),
                Some(rokugan_story::content::BOSS_STAGE)
            );
            let boss = app.boss.as_ref().unwrap();
            mirror |= boss.form() == ActiveForm::Mirror;
            true_form |= boss.form() == ActiveForm::TrueForm;
        }
        app.sim_tick();
    }
    assert!(
        wan && persimmon && mirror && true_form,
        "set piece: wan={wan}, persimmon={persimmon}, mirror={mirror}, true={true_form}"
    );
    assert_eq!(segment(&app), Segment::Bout);
    assert_eq!(app.showcase.as_ref().unwrap().schedule.cycle, 1);
    assert!(app.save.story.dialogue_seen.is_empty());
    assert!(app.save_file.is_none());
}
