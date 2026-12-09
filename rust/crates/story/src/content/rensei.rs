//! Kakita Rensei: Duelist of the Kakita Academy (docs/story-mode/fighters/rensei.md).
//! Voice: polite, precise, a little stiff; lives under his father's "adequate"; secretly afraid
//! of his mother; humor from taking everything literally and seriously.

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat, npc};

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "rensei",
        title: "Kakita Rensei: Duelist of the Kakita Academy",
        voice: "polite, precise, a little stiff; lives under his father's \"adequate\"; secretly \
                afraid of his mother; his humor comes from taking everything literally and \
                seriously.",
        prologue: scene(
            "rensei.prologue",
            SceneKind::Prologue,
            Some("kakita_garden"),
            Some("The Kakita Academy dojo (~25 s)"),
            vec![
                Beat::Direction("His father reads the tournament notice without looking up."),
                beat(npc("Father"), "Win it."),
                beat(f("rensei"), "And if I win it, Father, will that be—").with_anim("bow"),
                beat(npc("Father"), "Adequate."),
                beat(
                    f("rensei"),
                    "One day he'll say \"good\". I'll faint. Someone should be ready to catch me.",
                )
                .with_staging("outside_to_himself"),
                Beat::Direction("His mother hands him the hat."),
                beat(npc("Mother"), "If it comes back damaged, so do you."),
            ],
        ),
        beat1: scene(
            "rensei.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("Under the stands, after the Sachiko fight"),
            vec![
                Beat::Direction(
                    "Rensei checks the hat for damage. One feather is bent. He spends the entire \
                     beat fixing it with tweezers while an attendant drops masks into the box \
                     behind him, three at a time — more masks than there were matches.",
                ),
                beat(f("rensei"), "...Someone should count those. Not me. I'm busy.")
                    .with_staging("not_looking_up"),
            ],
        ),
        beat2: scene(
            "rensei.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("After the Semifinal — Mitsue (eliminated) appears behind him, as in their talk"),
            vec![
                beat(f("mitsue"), "Kakita. When you fight the patron, don't look at his face."),
                beat(f("rensei"), "Why not?"),
                beat(f("mitsue"), "Because it'll be yours."),
            ],
        ),
        reveal: scene(
            "rensei.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(f("iuchiban"), "Crane Rensei. Your father will call this adequate."),
                beat(f("rensei"), "Probably. But I'll know better.").with_anim("sheathe"),
            ],
        ),
        ending_kind: EndingKind::Personal,
        ending: scene(
            "rensei.ending",
            SceneKind::Ending,
            Some("kakita_garden"),
            Some("~45 s; the Academy, then a letter to the Crab barracks"),
            vec![
                Beat::Direction(
                    "The mist flees. Rensei sheathes the sword with a perfect click. He stands \
                     still for a long time.",
                ),
                Beat::Direction("The Academy. He presents his father with the tournament victory scroll. Long pause."),
                beat(npc("Father"), "...Good."),
                Beat::Direction("Rensei faints. A student catches him. (\"Someone should be ready to catch me\" pays off.)"),
                Beat::Direction("Later, recovering, his mother inspects the hat. The feather is perfect."),
                beat(npc("Mother"), "Acceptable."),
                beat(f("rensei"), "Now they're both doing it.").with_staging("to_the_ceiling"),
                Beat::Direction(
                    "Last shot: he writes a short letter to the Crab barracks.",
                ),
                Beat::Card(
                    "To Hida Sachiko. The hat thanks you for your restraint. Also, the patron is \
                     not dead. Something will need to put him in a box. — K. Rensei.",
                ),
            ],
        ),
    }
}