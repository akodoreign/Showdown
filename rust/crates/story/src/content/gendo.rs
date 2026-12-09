//! Kitsuki Gendo: Magistrate of the Dragon (docs/story-mode/fighters/gendo.md).
//! Voice: pedantic, statistical, deadpan; always writing "the report"; fair, and secretly kind.

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat, npc};

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "gendo",
        title: "Kitsuki Gendo: Magistrate of the Dragon",
        voice: "pedantic, statistical, deadpan; always writing \"the report\"; fair, and secretly \
                kind. The joke is that he is usually right and nobody enjoys it.",
        prologue: scene(
            "gendo.prologue",
            SceneKind::Prologue,
            Some("dragon_monastery"),
            Some("A magistrate's office stacked with scrolls (~25 s); red string on the wall"),
            vec![
                Beat::Direction(
                    "Gendo pins a tournament poster to a wall covered in red string.",
                ),
                beat(f("gendo"), "Forty-one entrants \"withdrawn\" in three years. Zero complaints filed."),
                beat(f("gendo"), "That's statistically impossible."),
                beat(npc("Clerk"), "Maybe they were embarrassed to lose?"),
                beat(
                    f("gendo"),
                    "Forty-one people are never all embarrassed. I'm entering undercover.",
                ),
                beat(npc("Clerk"), "As what?"),
                beat(f("gendo"), "A humble wanderer.")
                    .with_staging("in_his_full_magistrate_robes"),
            ],
        ),
        beat1: scene(
            "gendo.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("At the patron's box, after the Quarterfinal (Natsuko's P6 line echoing)"),
            vec![
                Beat::Direction(
                    "Gendo counts the masks in the patron's box. He writes the number down. He \
                     counts again. The number is higher.",
                ),
                beat(f("gendo"), "Either the box is lying or I am. And I don't lie. It's in my report."),
            ],
        ),
        beat2: scene(
            "gendo.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("The arena steps, after the Semifinal — Yosai (eliminated) is eating rice"),
            vec![
                Beat::Direction(
                    "Yosai (eliminated) is eating rice on the arena steps. Gendo stands over him, notebook out.",
                ),
                beat(f("gendo"), "I've deduced you."),
                beat(f("yosai"), "Oh?").with_staging("smile_fixed"),
                beat(f("gendo"), "...No. I haven't. That's never happened before.")
                    .with_staging("long_pause"),
                beat(f("yosai"), "Write that in the report. It's my favourite line."),
            ],
        ),
        reveal: scene(
            "gendo.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(f("iuchiban"), "Dragon Gendo. You counted my masks."),
                beat(
                    f("gendo"),
                    "Forty-one, plus this year's. I'm arresting you for all of them.",
                )
                .with_anim("point"),
            ],
        ),
        ending_kind: EndingKind::Personal,
        ending: scene(
            "gendo.ending",
            SceneKind::Ending,
            Some("dragon_monastery"),
            Some("~45 s; the crack, the magistrates' court, then his red-string wall"),
            vec![
                Beat::Direction("The mist flees. Gendo kneels at the crack and writes, quickly."),
                Beat::Direction(
                    "The magistrates' court. He reads his report aloud. It's very long. A clerk is asleep.",
                ),
                beat(npc("Judge"), "So the suspect is... a red mist."),
                beat(f("gendo"), "Yes."),
                beat(npc("Judge"), "Which fled."),
                beat(f("gendo"), "Into a crack in the floor."),
                beat(npc("Judge"), "And how do you propose we arrest a red mist?"),
                beat(f("gendo"), "With a box, Your Honour. A specific box. A Scorpion has it."),
                beat(f("gendo"), "She told me not to deduce anything about it aloud."),
                beat(f("gendo"), "So I'm saying it quietly.").with_staging("beat"),
                Beat::Direction(
                    "The court files the case under \"unsolved\". Gendo files it under \"solved, pending box\".",
                ),
                Beat::Direction(
                    "Last shot: he adds one new name to the red-string wall, then hesitates and \
                     writes beside it:",
                ),
                Beat::Card("Togashi Yosai: cannot deduce. Shadow early. Watch."),
            ],
        ),
    }
}