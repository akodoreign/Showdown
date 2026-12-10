use super::*;
use rokugan_story::model::{CameraCue, Speaker};

#[test]
fn every_scripted_page_selects_the_right_presenter_and_cast() {
    for chapter in travelers() {
        let mut run = StoryRun::new(chapter.fighter).unwrap();
        while let Some(page) = run.page() {
            let frame = run.staged_frame();
            match (page, run.beat()) {
                (Page::Scene { scene, .. }, Some(Beat::Line(l))) if scene.stage.is_some() => {
                    let frame = frame.expect("line should be staged");
                    if l.speaker != Speaker::Narrator {
                        assert_eq!(frame.scene.actors[frame.speaker.unwrap()], l.speaker);
                    }
                }
                (Page::Scene { scene, .. }, Some(Beat::Direction(_))) if scene.stage.is_some() => {
                    assert!(frame.is_some())
                }
                _ => assert!(
                    frame.is_none(),
                    "cards, cuts, brackets and fights are not actor shots"
                ),
            }
            run.advance();
        }
    }
}

#[test]
fn every_match_talk_compiles_in_either_cast_order() {
    for talk in talks::all() {
        for [left, right] in [talk.pair, [talk.pair[1], talk.pair[0]]] {
            let mut pages = Vec::new();
            sequence(
                &mut pages,
                "Talk",
                Some(content::MATCH_STAGE),
                Some(talk.id),
                &[f(left), f(right)],
                talk.lines.iter().copied().map(Beat::Line).collect(),
                18,
            );
            assert_eq!(pages.len(), talk.lines.len());
            for (i, page) in pages.iter().enumerate() {
                let Page::Scene { scene, ordinal, .. } = page else {
                    panic!("not a scene")
                };
                assert_eq!(scene.actors.as_ref(), &[f(left), f(right)]);
                assert_eq!(scene.beats[*ordinal], Beat::Line(talk.lines[i]));
                assert!(scene.actors.contains(&talk.lines[i].speaker));
            }
        }
    }
}

#[test]
fn quarterfinal_cuts_are_fixed_tick_and_return_to_two_shot() {
    let mut run = StoryRun::new("natsuko").unwrap();
    while !matches!(run.page(), Some(Page::Bracket(_))) {
        run.advance();
    }
    run.advance();
    let first = run.staged_frame().unwrap();
    assert_eq!(first.shot, CameraCue::TwoShot);
    assert_eq!(&*first.scene.actors, &[f("natsuko"), f("mitsue")]);
    for _ in 0..24 {
        assert!(!run.tick());
    }
    assert_eq!(run.staged_frame().unwrap().shot, CameraCue::Single);
    let mut cuts = vec![];
    while let Some(frame) = run.staged_frame() {
        cuts.push(frame.speaker.unwrap());
        while !run.tick() {}
        assert_eq!(
            run.staged_frame().unwrap().shot,
            if cuts.len() < 6 {
                CameraCue::Single
            } else {
                CameraCue::TwoShot
            }
        );
        run.advance();
    }
    assert_eq!(cuts, [0, 1, 0, 1, 0, 1]);
    assert!(run.setup().is_some());
}
