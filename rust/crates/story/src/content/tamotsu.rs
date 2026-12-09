//! Ide Tamotsu: Emissary of the Unicorn (docs/story-mode/fighters/tamotsu.md).
//! Voice: jovial, generous, always trading something; Persimmon has opinions, and Tamotsu
//! prices everything.

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat, npc};

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "tamotsu",
        title: "Ide Tamotsu: Emissary of the Unicorn",
        voice: "jovial, generous, always trading something; talks about his horse Persimmon like \
                a business partner; diplomatic, but cheerfully shameless. The humor: Persimmon \
                has opinions, and Tamotsu prices everything.",
        prologue: scene(
            "tamotsu.prologue",
            SceneKind::Prologue,
            Some("unicorn_steppe"),
            Some("A Unicorn caravan outside Ryoko Owari (~25 s); Tamotsu brushes Persimmon"),
            vec![
                beat(
                    f("tamotsu"),
                    "One boon, Persimmon. Trading rights in the City of Lies. Do you know what that's worth?",
                ),
                Beat::Sfx("persimmon_snorts"),
                beat(f("tamotsu"), "More than apples, yes."),
                beat(f("tamotsu"), "All right, a lot of apples. You'll get a cut.")
                    .with_staging("beat"),
                beat(
                    npc("Caravan master"),
                    "The other entrants are trained duelists, monks, shinobi...",
                ),
                beat(
                    f("tamotsu"),
                    "And I'm a diplomat with a horse. They won't see me coming.",
                )
                .with_anim("openarms"),
            ],
        ),
        beat1: scene(
            "tamotsu.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("Outside the arena gates, after the Quarterfinal — Gendo (eliminated) confiscates crate thirteen"),
            vec![
                Beat::Direction(
                    "Gendo (eliminated) is confiscating the thirteenth crate as \"evidence\". \
                     Persimmon refuses to walk past the patron's box and plants his hooves.",
                ),
                beat(
                    f("tamotsu"),
                    "Persimmon has never refused to walk anywhere. He walked into a volcano once.",
                ),
                beat(f("tamotsu"), "Small volcano.").with_staging("beat"),
            ],
        ),
        beat2: scene(
            "tamotsu.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("After the Semifinal — Tamotsu tries to trade with the masked attendant"),
            vec![
                Beat::Direction(
                    "Tamotsu tries to trade with the masked attendant: a fine saddle for a look \
                     inside the box. The attendant takes the saddle and drops it in the box. It \
                     disappears among the masks.",
                ),
                beat(f("tamotsu"), "That was a terrible trade."),
                beat(
                    f("tamotsu"),
                    "I'm going to win this tournament purely out of spite.",
                )
                .with_staging("beat"),
            ],
        ),
        reveal: scene(
            "tamotsu.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(f("iuchiban"), "Unicorn Tamotsu. What will you trade me for your life?"),
                beat(
                    f("tamotsu"),
                    "My horse says no. And my horse is in charge of negotiations today.",
                ),
            ],
        ),
        ending_kind: EndingKind::Personal,
        ending: scene(
            "tamotsu.ending",
            SceneKind::Ending,
            Some("scorpion_rooftops"),
            Some("~45 s; the broken mask gets eaten, then a market stall"),
            vec![
                Beat::Direction(
                    "The mist flees. Persimmon walks up to the patron's broken mask and eats it.",
                ),
                beat(f("tamotsu"), "Persimmon! That was evidence!"),
                beat(f("tamotsu"), "Gendo is going to fine us.").with_staging("beat"),
                Beat::Direction(
                    "Tamotsu claims the boon: trading rights. And, since nobody objects, the \
                     patron's lacquered box (now empty).",
                ),
                Beat::Direction(
                    "A market stall. Tamotsu tries to sell the fancy box to a passing Scorpion \
                     woman (Mitsue, not named), who has a plain iron box on her back.",
                ),
                beat(
                    f("tamotsu"),
                    "Finest lacquer! Held a dark lord's entire collection! Perfect for storing secrets!",
                ),
                beat(f("mitsue"), "I already have a box."),
                beat(f("tamotsu"), "Is yours better?"),
                beat(f("mitsue"), "Much. Mine holds the dark lord.").with_staging("walking_on"),
                Beat::Direction("Tamotsu and Persimmon look at each other."),
                beat(f("tamotsu"), "...Persimmon, we are not buying that box."),
            ],
        ),
    }
}