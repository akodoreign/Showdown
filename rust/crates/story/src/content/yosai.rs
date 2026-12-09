//! Togashi Yosai: Tattooed Monk of the Dragon — the BAD ENDING chapter.
//! Voice: jokes about everything, running tally against the Fortunes ("Fortunes 0, Yosai 41"),
//! warm and silly. SECRET (user): Yosai is the Kami Togashi himself in a monk's skin; the jokes
//! are real and also a disguise. Hints in his run stay small and deniable: his shadow arrives
//! early (P19), nobody can remember his age, the tattoos move when he isn't looking.

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat};

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "yosai",
        title: "Togashi Yosai: Tattooed Monk of the Dragon · BAD ENDING",
        voice: "jokes about everything, keeps a running tally against the Fortunes (\"Fortunes 0, \
                Yosai 41\"), warm and silly. Secret (user): Yosai is the Kami Togashi himself, \
                living among his monks in a mortal guise.",
        prologue: scene(
            "yosai.prologue",
            SceneKind::Prologue,
            Some("dragon_monastery"),
            Some("A mountain path (~25 s); Yosai sits on a rock eating rice, talking to a crow"),
            vec![
                beat(f("yosai"), "The Fortunes told me not to go to Ryoko Owari."),
                Beat::Sfx("crow_caw"),
                beat(f("yosai"), "Exactly. That's why I'm going. Fortunes 0, Yosai 41."),
                Beat::Direction(
                    "He stands. For one frame his shadow is enormous and has wings. Then it's a monk's shadow again.",
                ),
                beat(
                    f("yosai"),
                    "Somebody in that city is collecting faces. I'd like a word.",
                )
                .with_staging("to_himself_no_smile"),
            ],
        ),
        beat1: scene(
            "yosai.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("Under the stands, after the Quarterfinal — Sachiko (eliminated, cheerful anyway) shares sake with him"),
            vec![
                beat(f("sachiko"), "Monk, how old are you?"),
                beat(f("yosai"), "Thirty-one."),
                beat(f("sachiko"), "You said forty yesterday."),
                beat(f("yosai"), "I age when I drink. Pour slower.").with_anim("laugh"),
            ],
        ),
        beat2: scene(
            "yosai.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("Night, after the Semifinal — Yosai alone in front of the patron's box"),
            vec![
                Beat::Direction(
                    "He reaches for a mask; it flinches away from his hand.",
                ),
                beat(f("yosai"), "You know what I am. Good. Then you know I'm coming.")
                    .with_staging("quiet"),
            ],
        ),
        reveal: scene(
            "yosai.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(f("iuchiban"), "You I will not hurry.")
                    .with_staging("stops_applauding_studies_him_for_a_long_time"),
                beat(
                    f("yosai"),
                    "Everyone says that about monks. We're very slow to anger.",
                )
                .with_anim("laugh")
                .with_staging("but_it_s_thin"),
            ],
        ),
        ending_kind: EndingKind::Bad,
        ending: scene(
            "yosai.ending",
            SceneKind::Ending,
            Some("scorpion_rooftops"),
            Some("~60 s; the mist does not flee — it pours into him. No credits."),
            vec![
                // 1. The mist stops, turns, and goes still.
                Beat::Direction(
                    "Iuchiban falls; the mask breaks; the mist rises. It does not flee. It turns to \
                     Yosai and goes still.",
                ),
                beat(
                    f("iuchiban"),
                    "I wondered why your shadow walked ahead of you. A god in a monk's skin.",
                ),
                beat(f("yosai"), "Leave, Bloodspeaker. You don't want this.")
                    .with_staging("no_joke"),
                beat(
                    f("iuchiban"),
                    "I failed with Yamatsu. I will not fail with his master. A body that will not wear out.",
                ),
                // 2. The mist pours in; the tattoos flare, then go dark as red ink spreads.
                Beat::Direction(
                    "The mist pours into Yosai. He fights it: his tattoos flare one by one (dragon, \
                     raven, fire), and one by one they go dark as red ink spreads through them.",
                ),
                beat(f("yosai"), "Tell them... I was taller.")
                    .with_staging("on_one_knee_forcing_the_grin"),
                // 3. Silence. He stands — Blood Script now, and Lord Kamen's manners.
                Beat::Direction(
                    "Silence. He stands up. The tattoos are now red Blood Script kanji. He dusts off \
                     his robe politely, exactly the way Lord Kamen applauded.",
                ),
                beat(f("yosai"), "Tally. Fortunes, 0. Yosai, 41.")
                    .with_staging("Iuchiban's courteous voice, Yosai's face"),
                beat(f("yosai"), "Iuchiban, 1.").with_staging("beat"),
                // 4. Out of the arena; the crowd bows to a holy monk; the crow on the box.
                Beat::Direction(
                    "He walks out of the arena. The crowd bows to a holy monk as he passes. A crow \
                     lands on the empty patron's box and caws once.",
                ),
                Beat::Sfx("crow_caw"),
                // 5-6. Cards. No credits.
                Beat::Card(
                    "In the monasteries of the Togashi, the tattoos of every monk began to bleed.",
                ),
                Beat::Card("BAD ENDING."),
                Beat::Card("Only one other was worthy. She has more faces than he can count."),
            ],
        ),
    }
}