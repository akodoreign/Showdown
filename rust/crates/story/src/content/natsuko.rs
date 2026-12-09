//! Hiruma Natsuko: Scout of the Kaiu Wall (docs/story-mode/fighters/natsuko.md).
//! Voice: quiet, exact, speaks in scout reports ("Report: ..."), deadpan funny without trying.

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat, npc};

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "natsuko",
        title: "Hiruma Natsuko: Scout of the Kaiu Wall",
        voice: "quiet, exact, speaks in scout reports (\"Report: ...\"), deadpan funny without \
                trying; respectful to elders.",
        prologue: scene(
            "natsuko.prologue",
            SceneKind::Prologue,
            Some("kaiu_wall"),
            Some("The Kaiu Wall at dawn (~25 s)"),
            vec![
                Beat::Direction("A Crab commander hands Natsuko a list."),
                beat(npc("Commander"), "Three of our people entered Lord Kamen's tournament last year. None came home."),
                beat(f("natsuko"), "Did they lose?"),
                beat(npc("Commander"), "The records say \"withdrawn\"."),
                beat(f("natsuko"), "I'll enter, lose nothing, and find out where they withdrew to.")
                    .with_anim("bow"),
                beat(npc("Commander"), "And if you win?"),
                beat(f("natsuko"), "Then I'll find out faster."),
            ],
        ),
        beat1: scene(
            "natsuko.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("A roof over the arena, after the Quarterfinal"),
            vec![
                Beat::Direction(
                    "Natsuko on a roof, sketching a map of the arena. Below, the attendant \
                     carries the box of masks through a door that isn't on her map.",
                ),
                beat(f("natsuko"), "Report: door not on the map.").with_staging("pencil_scratch"),
                beat(f("natsuko"), "Correction: now it is."),
            ],
        ),
        beat2: scene(
            "natsuko.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("The cellar of masks behind the door that wasn't on her map"),
            vec![
                Beat::Direction(
                    "She slips through the door: a cellar lined with shelves of masks, each \
                     tagged with a name and a year. She finds three Crab names from last year.",
                ),
                beat(f("natsuko"), "Found you.").with_staging("very_quiet_kneeling"),
                beat(f("natsuko"), "Report: I'm going to need to win.").with_staging("beat"),
            ],
        ),
        reveal: scene(
            "natsuko.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(f("iuchiban"), "Crab Natsuko. You visited my cellar."),
                beat(
                    f("natsuko"),
                    "I did. Your filing system is good. Your guests are better. I'm taking them home.",
                ),
            ],
        ),
        ending_kind: EndingKind::Personal,
        ending: scene(
            "natsuko.ending",
            SceneKind::Ending,
            Some("kaiu_wall"),
            Some("~45 s; the mist flees in the Tomb, the cellar and the Wall follow"),
            vec![
                Beat::Direction(
                    "The mist flees through a crack in the floor. Natsuko doesn't chase it: she \
                     drops a pebble down the crack and counts. Too long to count.",
                ),
                beat(f("natsuko"), "Report: very deep."),
                Beat::Direction(
                    "The cellar. She packs the three Crab masks into her satchel carefully, like \
                     sleeping children. The other masks she leaves standing in neat rows, faces \
                     out, \"so they can see the door\".",
                ),
                Beat::Direction("The Kaiu Wall. She hands the commander the masks and a scroll."),
                beat(npc("Commander"), "Your report?"),
                beat(
                    f("natsuko"),
                    "Eleven pages. Summary: enemy fled underground, cause: no box big enough. \
                     Recommendation: a box.",
                ),
                beat(npc("Commander"), "...A box."),
                beat(
                    f("natsuko"),
                    "A very specific box. I saw a Scorpion carrying one. I'm told it's none of my business.",
                ),
                Beat::Direction("Sachiko bursts in behind them with sake."),
                beat(f("sachiko"), "HEARD YOU WON. YOU'RE BUYING.").with_staging("bursting_in_off_camera"),
                beat(f("natsuko"), "Report: I'm buying.").with_staging("without_turning"),
            ],
        ),
    }
}