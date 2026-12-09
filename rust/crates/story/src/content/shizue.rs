//! Akodo Shizue: Tactician of the Lion (docs/story-mode/fighters/shizue.md).
//! Voice: calm, confident, speaks in plans and phases; gracious in defeat and victory.

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat, npc};

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "shizue",
        title: "Akodo Shizue: Tactician of the Lion",
        voice: "calm, confident, speaks in plans and phases; plays go; gracious in defeat and \
                victory (\"Thank you for the lesson\"). The humor: plans that go wrong in very \
                specific ways, and her calm adapting.",
        prologue: scene(
            "shizue.prologue",
            SceneKind::Prologue,
            Some("lion_ford"),
            Some("A go board in a Lion war tent (~25 s)"),
            vec![
                Beat::Direction("Her uncle sets a black stone down."),
                beat(npc("Uncle"), "The boon could buy rice for the whole province. Can you win?"),
                beat(f("shizue"), "I've prepared a plan for every entrant."),
                beat(npc("Uncle"), "And the patron?"),
                beat(f("shizue"), "...I'll prepare one on the way.")
                    .with_staging("a_pause_she_has_no_stone_for_that"),
            ],
        ),
        beat1: scene(
            "shizue.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("Shizue's room at the tournament, after the Quarterfinal"),
            vec![
                Beat::Direction(
                    "Her plans are pinned to a wall, one per entrant. She adds a new sheet: \
                     \"THE PATRON\". Under it she writes what she knows: \"Never eats. Never \
                     sleeps. Collects masks.\" She stares at it.",
                ),
                beat(f("shizue"), "Phase one: understand the enemy."),
                beat(f("shizue"), "Phase one is taking longer than usual.").with_staging("beat"),
            ],
        ),
        beat2: scene(
            "shizue.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("Shizue's room, after the Semifinal — Mitsue (eliminated) left a gift"),
            vec![
                Beat::Direction(
                    "Mitsue (eliminated) leaves a single black go stone on Shizue's pillow with a \
                     note: \"The patron's plan has one weakness. It's not in this city. Stop looking.\"",
                ),
                beat(f("shizue"), "She's helping me.").with_staging("picking_up_the_stone"),
                beat(f("shizue"), "Or she's planning for eight.").with_staging("beat"),
            ],
        ),
        reveal: scene(
            "shizue.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(f("iuchiban"), "Lion Shizue. You've planned for everyone but me."),
                beat(
                    f("shizue"),
                    "I planned to improvise against you. It's the most terrifying plan I've ever made.",
                )
                .with_anim("command"),
            ],
        ),
        ending_kind: EndingKind::Personal,
        ending: scene(
            "shizue.ending",
            SceneKind::Ending,
            Some("lion_ford"),
            Some("~45 s; the empty arena, then the Lion province and a go board"),
            vec![
                Beat::Direction(
                    "The mist flees. Shizue doesn't move for a long moment, and then she bows to \
                     the empty arena.",
                ),
                beat(f("shizue"), "Thank you for the lesson. I'll do better next time. There'll be a next time."),
                Beat::Direction(
                    "The Lion province. Rice carts roll in: the boon. Soldiers cheer. Her uncle sets up the go board.",
                ),
                beat(npc("Uncle"), "So. You won."),
                beat(f("shizue"), "I won the tournament. I didn't win the game."),
                Beat::Direction("She plays a stone in the corner, far from the fighting."),
                beat(f("shizue"), "The patron's weakness is a box. It's in Scorpion hands."),
                beat(f("shizue"), "A Lion general would take it from them by force."),
                beat(npc("Uncle"), "And you?"),
                beat(f("shizue"), "I'm going to write them a polite letter."),
                beat(f("shizue"), "Which is the most terrifying plan I've ever made.")
                    .with_staging("beat"),
            ],
        ),
    }
}