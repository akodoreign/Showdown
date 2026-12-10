//! Sayo: Wave-Woman Herbalist, ronin (docs/story-mode/fighters/sayo.md).
//! Voice: blunt, earthy, practical; "borrows" things indefinitely; says the quiet part out loud.

use crate::bracket::{self, BracketRun, MeanwhileStage};
use crate::content::{EndingKind, scene};
use crate::model::{Beat, Scene, SceneKind, beat, f, npc};
use crate::talks;

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "sayo",
        title: "Sayo: Wave-Woman Herbalist (ronin)",
        voice: "blunt, earthy, practical; \"borrows\" things indefinitely; unimpressed by samurai \
                manners; cares about the poor and the village people the clans forget. The humor: \
                she says the quiet part out loud.",
        prologue: scene(
            "sayo.prologue",
            SceneKind::Prologue,
            Some("river_bridge"),
            Some("A fishing village outside the city (~25 s); an old woman hands Sayo soup"),
            vec![
                beat(
                    npc("Old woman"),
                    "My grandson Kenta went to work at that tournament. As an attendant. They gave him a mask.",
                ),
                beat(f("sayo"), "When did he come back?"),
                beat(npc("Old woman"), "He didn't."),
                beat(f("sayo"), "I'll go ask. Politely."),
                beat(f("sayo"), "I'll borrow your knife.").with_staging("beat_finishing_the_soup_standing"),
                beat(npc("Old woman"), "You still have my last knife."),
                beat(f("sayo"), "I'll borrow your other knife."),
            ],
        ),
        beat1: scene(
            "sayo.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("Among the masked attendants, after the Quarterfinal"),
            vec![
                Beat::Direction(
                    "Sayo watches the masked attendants move. They all walk the same way, at the same speed.",
                ),
                beat(f("sayo"), "Nobody walks the same as anybody."),
                beat(f("sayo"), "Unless somebody's walking them.").with_staging("beat"),
            ],
        ),
        beat2: scene(
            "sayo.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("After the Semifinal — she pulls the hood off one attendant"),
            vec![
                Beat::Direction(
                    "She pulls the hood off one attendant: lacquer face, and under it, faintly, \
                     the face of the old woman's grandson, asleep. It slips away from her and keeps walking.",
                ),
                beat(f("sayo"), "Hold on, Kenta. Your big sister's coming.").with_staging("quiet_for_once"),
            ],
        ),
        reveal: scene(
            "sayo.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(f("iuchiban"), "Ronin. You have no clan to mourn you."),
                beat(f("sayo"), "I've got a village. They make better soup."),
            ],
        ),
        ending_kind: EndingKind::Personal,
        ending: ending(bracket::run_for("sayo").is_some_and(dock_tag_applies)),
    }
}

fn dock_tag_applies(run: &BracketRun) -> bool {
    // Rensei is the only Crane fighter in the story brackets. This is based on the
    // scheduled scenes, not whether the player skips a dialogue page.
    run.player_path().iter().any(|(id, _)| *id == "rensei")
        || run
            .meanwhile(MeanwhileStage::Qf234)
            .iter()
            .chain(run.meanwhile(MeanwhileStage::Sf2))
            .any(|bout| {
                // The app's montage prints the opening two cutaway lines and the winner's quote.
                bout.winner == "rensei"
                    || bout.talk.and_then(talks::by_id).is_some_and(|talk| {
                        talk.cutaway_lines()
                            .into_iter()
                            .take(2)
                            .any(|line| line.speaker.fighter_id() == Some("rensei"))
                    })
            })
}

fn ending(include_dock_tag: bool) -> Scene {
    let mut beats = vec![
        Beat::Direction(
            "The mist flees. Every attendant drops in place, and then, slowly, the hooded \
             figures sit up, waking, human again, rubbing their faces. The grandson is among them.",
        ),
        beat(npc("Kenta"), "Sayo-nee? Why are you holding a sword?"),
        beat(f("sayo"), "I borrowed it."),
        Beat::Direction(
            "She claims the boon. The officials hesitate (a ronin, winning?). She takes the prize purse anyway.",
        ),
        beat(f("sayo"), "I'm borrowing this."),
        beat(npc("Official"), "For how long?"),
        beat(f("sayo"), "For as long as the village needs a new boat."),
    ];
    if include_dock_tag {
        beats.extend([
            Beat::Direction(
                "The village, a month later: a new boat, painted with a wave. \
                 On the dock, Sayo runs a thumb along the borrowed blade.",
            ),
            beat(
                f("sayo"),
                "The Kakita teach one strike. Papa never learned the ronin's: strike first.",
            )
            .with_staging("to_no_one"),
            beat(f("sayo"), "I did.").with_staging("beat"),
            Beat::Direction("Sayo eats soup on the dock."),
        ]);
    } else {
        beats.push(Beat::Direction(
            "The village, a month later: a new boat, painted with a wave. Sayo eats soup on the dock.",
        ));
    }
    beats.extend([
        beat(
            f("sayo"),
            "The man in the mask got away. A Scorpion's got a box for him.",
        )
        .with_staging("to_the_old_woman"),
        beat(f("sayo"), "Don't worry. I'll go borrow it if she loses it.").with_staging("beat"),
    ]);
    scene(
        "sayo.ending",
        SceneKind::Ending,
        Some("river_bridge"),
        Some("~45 s; the attendants wake human, then a new boat a month later"),
        beats,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_tag_requires_a_crane_opponent_or_rensei_on_screen() {
        let mut run = *bracket::run_for("sayo").unwrap();
        // Rensei still loses QF2, but without P2 only the winner is shown.
        run.qf234[0].talk = None;
        let untagged = ending(dock_tag_applies(&run));
        assert_eq!(untagged.beats.len(), 10);
        assert!(untagged.beats.ends_with(&[
            Beat::Direction(
                "The village, a month later: a new boat, painted with a wave. Sayo eats soup on the dock.",
            ),
            beat(f("sayo"), "The man in the mask got away. A Scorpion's got a box for him.")
                .with_staging("to_the_old_woman"),
            beat(f("sayo"), "Don't worry. I'll go borrow it if she loses it.").with_staging("beat"),
        ]));

        std::mem::swap(&mut run.qf1_opponent, &mut run.qf234[0].loser);
        assert!(dock_tag_applies(&run), "fighting Rensei also qualifies");
    }
}