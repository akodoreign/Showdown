//! Isawa Haruki: Shugenja of the Phoenix (docs/story-mode/fighters/haruki.md).
//! Voice: earnest, kind, chatty, over-polite; talks to the kami like coworkers.

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat, npc};

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "haruki",
        title: "Isawa Haruki: Shugenja of the Phoenix",
        voice: "earnest, kind, chatty, over-polite; insists on healing everyone (\"I insist. \
                Professionally.\"); talks to the kami like coworkers. The humor: his relentless \
                good manners in absurd situations.",
        prologue: scene(
            "haruki.prologue",
            SceneKind::Prologue,
            Some("phoenix_temple"),
            Some("A Phoenix shrine (~25 s); a small water kami sulks in a bowl"),
            vec![
                Beat::Direction(
                    "A small water kami (a floating droplet) is sulking in a bowl.",
                ),
                beat(
                    f("haruki"),
                    "The kami of Ryoko Owari have stopped answering prayers. All of them. \
                     That's very rude. Of someone.",
                ),
                beat(npc("Elder"), "Find out who."),
                beat(
                    f("haruki"),
                    "The tournament seems like the place to start. And the prize could build a new shrine!",
                ),
                beat(npc("Elder"), "Haruki. Don't heal the enemy."),
                beat(f("haruki"), "I'll try.").with_staging("beat"),
            ],
        ),
        beat1: scene(
            "haruki.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("The arena's fire kami, after the Quarterfinal"),
            vec![
                Beat::Direction(
                    "Haruki asks the arena's fire kami about the patron's box. The flames lean \
                     away from it, all together.",
                ),
                beat(f("haruki"), "The kami are afraid of a box."),
                beat(f("haruki"), "I've never seen the kami afraid of furniture.")
                    .with_staging("beat"),
            ],
        ),
        beat2: scene(
            "haruki.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("After the Semifinal — Sayo (eliminated) is treating a wounded attendant"),
            vec![
                Beat::Direction(
                    "He finds Sayo (eliminated) treating a wounded attendant with a chewed root. \
                     The attendant's face is blank lacquer under its hood. Haruki and Sayo stare \
                     at each other.",
                ),
                beat(f("sayo"), "It's not alive."),
                beat(f("haruki"), "Then I'll heal it anyway. Just in case it was someone.")
                    .with_anim("pray"),
            ],
        ),
        reveal: scene(
            "haruki.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(f("iuchiban"), "Phoenix Haruki. The kami will not help you here. I asked them not to."),
                beat(
                    f("haruki"),
                    "You asked them? That's not how you ask the kami. I'm going to have to show you.",
                ),
            ],
        ),
        ending_kind: EndingKind::Personal,
        ending: scene(
            "haruki.ending",
            SceneKind::Ending,
            Some("phoenix_temple"),
            Some("~50 s; the freed \"withdrawn\" rise from the masks, then the shrine"),
            vec![
                Beat::Direction("The mist flees. The masks in the box begin to tremble."),
                Beat::Direction(
                    "Haruki kneels at the box and prays, properly and politely, for a long time. \
                     One by one, faint figures rise from the masks: the faces of the \"withdrawn\" \
                     entrants, freed now that their captor has fled.",
                ),
                beat(
                    f("haruki"),
                    "Hello! Welcome back. Please form an orderly line.",
                )
                .with_staging("standing_a_little_overwhelmed"),
                beat(f("haruki"), "Everyone will get a blessing. Yes, you too. Professionally."),
                Beat::Direction("The spirits pass on, bowing to him. The last one, a Crab soldier, salutes."),
                Beat::Direction(
                    "The Phoenix shrine. The water kami in the bowl is happy again and splashes him.",
                ),
                beat(npc("Elder"), "Did you heal the enemy?"),
                beat(f("haruki"), "No. He fled."),
                beat(f("haruki"), "But I'm told he'll be back unless someone puts him in a box.")
                    .with_staging("beat"),
                beat(
                    f("haruki"),
                    "I offered to help. The Scorpion lady said \"absolutely not\". She was very polite about it.",
                ),
            ],
        ),
    }
}