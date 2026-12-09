//! Hida Sachiko: Veteran of the Wall (docs/story-mode/fighters/sachiko.md).
//! Voice: LOUD, warm, laughs at everything; underneath, a veteran who has buried a lot of
//! friends and protects the young ones.

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat, npc};

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "sachiko",
        title: "Hida Sachiko: Veteran of the Wall",
        voice: "LOUD, warm, laughs at everything, treats every fight as a friendly brawl and \
                every evening as a party; underneath, a veteran who has buried a lot of friends \
                and protects the young ones.",
        prologue: scene(
            "sachiko.prologue",
            SceneKind::Prologue,
            Some("kaiu_wall"),
            Some("A Crab barracks (~25 s); she reads the poster aloud, badly"),
            vec![
                beat(f("sachiko"), "\"One boon. Any boon.\" Any boon! You know what that means?"),
                beat(npc("Young Crab soldier"), "New stones for the Wall?"),
                beat(
                    f("sachiko"),
                    "New stones for the Wall. AND a sake cellar. AND new stones for the sake cellar.",
                ),
                Beat::Direction(
                    "She sees Natsuko's name on the entrant list. Her grin fades for one second.",
                ),
                beat(f("sachiko"), "...And someone to keep an eye on the little scout.")
                    .with_staging("quiet"),
            ],
        ),
        beat1: scene(
            "sachiko.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("Under the stands, after the Quarterfinal — sharing sake with eliminated Yosai"),
            vec![
                Beat::Direction(
                    "Sachiko and Yosai (eliminated, unbothered) are drinking. Yosai says \"winner \
                     buys\" and she realises she's paying for the whole tournament's sake. She \
                     pays. She laughs. Then she notices the attendant who takes the masks has no \
                     shadow at all.",
                ),
                beat(f("sachiko"), "Monk. That fellow's got no shadow."),
                beat(f("yosai"), "No. He doesn't.").with_staging("suddenly_sober"),
            ],
        ),
        beat2: scene(
            "sachiko.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("Her door at the tournament grounds, after the Semifinal"),
            vec![
                Beat::Direction(
                    "Sachiko finds Natsuko's map of the arena pinned to her door with a note: \
                     \"Cellar. Masks. Our people.\" She breaks her sake cup in one hand without \
                     noticing.",
                ),
                beat(f("sachiko"), "Right. No more friendly brawls."),
            ],
        ),
        reveal: scene(
            "sachiko.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(f("iuchiban"), "Crab Sachiko. You'd make a sturdy body. Short-lived, but sturdy."),
                beat(f("sachiko"), "I've been short-lived for thirty-five years! On the Wall, that's ancient. Come and get it!")
                    .with_anim("roar"),
            ],
        ),
        ending_kind: EndingKind::Personal,
        ending: scene(
            "sachiko.ending",
            SceneKind::Ending,
            Some("kaiu_wall"),
            Some("~45 s; the boon lands on the Wall a week later"),
            vec![
                Beat::Direction(
                    "The mist flees. Sachiko swings at the crack in the floor with the tetsubo \
                     anyway. Floor: destroyed. Mist: gone.",
                ),
                beat(f("sachiko"), "Did I get him?"),
                beat(f("natsuko"), "No.").with_staging("arriving"),
                beat(f("sachiko"), "Did I get the floor?"),
                beat(f("natsuko"), "Very much."),
                Beat::Direction(
                    "She claims her boon from the empty patron's seat, speaking to nobody: \
                     \"Stones for the Wall. Also the cellar.\" Nobody objects. She takes both.",
                ),
                Beat::Direction(
                    "The Kaiu Wall, a week later: a new stretch of wall, and in it, a door, and \
                     behind it, a sake cellar. The young soldiers cheer.",
                ),
                Beat::Direction(
                    "Last shot: Sachiko raises a cup to a quiet figure passing on the road with a \
                     box on her back (Mitsue, not named).",
                ),
                beat(f("sachiko"), "Whatever's in that box, Scorpion, take it far away!"),
                Beat::Direction("Mitsue raises a hand without turning."),
            ],
        ),
    }
}