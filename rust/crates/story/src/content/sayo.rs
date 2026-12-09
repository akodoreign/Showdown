//! Sayo: Wave-Woman Herbalist, ronin (docs/story-mode/fighters/sayo.md).
//! Voice: blunt, earthy, practical; "borrows" things indefinitely; says the quiet part out loud.

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat, npc};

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
        ending: scene(
            "sayo.ending",
            SceneKind::Ending,
            Some("river_bridge"),
            Some("~45 s; the attendants wake human, then a new boat a month later"),
            vec![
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
                Beat::Direction(
                    "The village, a month later: a new boat, painted with a wave. Sayo eats soup on the dock.",
                ),
                beat(
                    f("sayo"),
                    "The man in the mask got away. A Scorpion's got a box for him.",
                )
                .with_staging("to_the_old_woman"),
                beat(f("sayo"), "Don't worry. I'll go borrow it if she loses it.")
                    .with_staging("beat"),
            ],
        ),
    }
}