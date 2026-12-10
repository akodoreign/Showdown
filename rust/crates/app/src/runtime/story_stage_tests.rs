use super::*;
use crate::story::StoryRun;
use rokugan_story::model::Speaker;

#[test]
fn native_speaking_clips_are_cast_and_sampled_on_the_actual_rigs() {
    use glam::Vec3;
    let root = crate::app_root().unwrap();
    for (id, cue, expected) in [
        ("rensei", "bow", "quick-informal-bow"),
        ("rensei", "sheathe", "sheathing-sword"),
        ("gendo", "point", "pointing-forward"),
        (
            "sachiko",
            "roar",
            "downloads--standing-taunt-chest-thump-365d5fda37",
        ),
        ("natsuko", "unknown", "downloads--humanf-talk01-c52ef25486"),
        ("gendo", "pray", "downloads--humanm-talk01-0d9add69c8"),
    ] {
        let mut actor = Actor::load(&root, Speaker::Fighter(id)).unwrap();
        let mut sample = |t| actor.sample(Some(cue), t, Vec3::ZERO, 1.0);
        let a = sample(5);
        let b = sample(27);
        assert_eq!(a.clip.as_deref(), Some(expected));
        assert_eq!(a.palette.len(), b.palette.len());
        assert!(
            a.palette
                .iter()
                .zip(&b.palette)
                .any(|(x, y)| !x.abs_diff_eq(*y, 1e-5))
        );
        assert_eq!(
            a.palette,
            sample(5).palette,
            "a cut back to a tick must not depend on previous renders"
        );
    }
}

#[test]
fn match_arrival_uses_real_walk_records_and_settles_into_opposed_marks() {
    let mut run = StoryRun::new("natsuko").unwrap();
    while !matches!(run.page(), Some(crate::story::Page::Bracket(_))) {
        run.advance();
    }
    run.advance();
    let frame = run.staged_frame().unwrap();
    let mut world = SceneWorld::load(&crate::app_root().unwrap(), &frame.scene).unwrap();
    let opening = world.sample(&frame, 16. / 9.);
    assert_eq!(opening.actors.len(), 2);
    assert_eq!(opening.masks.len(), 2);
    assert!(
        opening
            .masks
            .iter()
            .all(|mask| mask.lift == 0.0 && mask.size > 0.02)
    );
    for (_, actor) in &opening.actors {
        assert_eq!(actor.clip.as_deref(), Some("great-sword--great-sword-walk"));
    }
    for _ in 0..24 {
        run.tick();
    }
    let single = world.sample(&run.staged_frame().unwrap(), 16. / 9.);
    assert_eq!(single.actors.len(), 1);
    assert_eq!(
        single.actors[0].1.clip.as_deref(),
        Some("downloads--humanf-talk01-c52ef25486")
    );
    assert!(single.actors[0].1.transform.w_axis.x > opening.actors[0].1.transform.w_axis.x + 0.25);
    for (i, actor) in world.actors.iter().enumerate() {
        let feet = world.blocking()[i].position;
        let head = opening
            .camera
            .project(feet + Vec3::Y * actor.asset.height, 16. / 9.)
            .unwrap();
        assert!((0.05..0.95).contains(&head.x) && (0.05..0.6).contains(&head.y));
    }
}

#[test]
fn absent_bow_record_uses_speech_and_an_empty_pack_keeps_a_posed_body() {
    use std::fs;
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let root = crate::app_root().unwrap();
    let pack = crate::motion_root(&root);
    let dir = std::env::temp_dir().join(format!("showdown-scene-clip-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let dir = Scratch(dir);
    let talk = "downloads--humanf-talk01-c52ef25486";
    fs::copy(pack.join("manifest.json"), dir.0.join("manifest.json")).unwrap();
    fs::create_dir(dir.0.join(talk)).unwrap();
    let record = dir.0.join(talk).join("mitsue.json");
    fs::copy(pack.join(talk).join("mitsue.json"), &record).unwrap();
    let mut actor = Actor::load(&root, Speaker::Fighter("mitsue")).unwrap();
    for exists in [true, false] {
        if !exists {
            fs::remove_file(&record).unwrap();
        }
        let mut ctrl =
            AnimationController::new("mitsue", MotionLibrary::open(dir.0.clone()).unwrap())
                .unwrap();
        ctrl.bind(&actor.asset.rig).unwrap();
        actor.ctrl = Some(ctrl);
        actor.clips.clear();
        let p = actor.sample(Some("bow"), 18, Vec3::ZERO, 1.0);
        assert_eq!(p.clip.as_deref(), exists.then_some(talk));
        assert_eq!(p.palette.len(), actor.asset.joint_count());
        assert!(p.palette.iter().all(|m| m.is_finite()));
    }
}

#[test]
fn absent_stage_art_selects_vn_without_changing_the_playhead() {
    let run = StoryRun::new("natsuko").unwrap();
    let frame = run.staged_frame().unwrap();
    let missing = crate::app_root().unwrap().join("absent-story-assets");
    let mut player = ScenePlayer::default();
    assert!(
        player
            .present(
                &missing,
                Some(frame.clone()),
                |_, _| -> Result<(), String> { panic!("missing stage reached the draw pass") }
            )
            .is_none()
    );
    assert_eq!(frame.tick, run.staged_frame().unwrap().tick);
    let world = SceneWorld::load(&crate::app_root().unwrap(), &frame.scene).unwrap();
    let poses = world.actors.len();
    assert_eq!(poses, 2);
    assert!(world.actors.iter().any(|a| a.tint != glam::Vec3::ONE));
}
