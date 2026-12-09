//! Shosuro Mitsue: Shinobi of Many Faces — the TRUE ENDING chapter.
//! The emotional key of story mode (MAP-u8-story.md: Many Faces / Iron Box / heartless-Iuchiban
//! spine). Voice: dry, teasing, never gives a straight answer; the jokes hide that she does not
//! know who she is underneath. The one run that is played straight at the end.
//!
//! Traveler tie-ins (verified against docs/story/02-travelers.md + 03-crossroads-and-finale.md
//! + 05-chapter-outlines.md, Scorpion Ch4 "The Eve"): the Iron Box holds Iuchiban's stolen heart;
//! Shosuro Norie orders its destruction in Tamori's Furnace; Mitsue carries it. Her ending card
//! hands off to Traveler's crossroads ("The Iron Box goes north").

use crate::content::{EndingKind, scene};
use crate::model::{Beat, SceneKind, f, beat, npc};
use crate::wan;

pub fn chapter() -> crate::content::Chapter {
    crate::content::Chapter {
        fighter: "mitsue",
        title: "Shosuro Mitsue: Shinobi of Many Faces · TRUE ENDING",
        voice: "dry, teasing, never gives a straight answer; the jokes hide that she does not \
                know who she is underneath. The one run that is played straight at the end.",
        prologue: scene(
            "mitsue.prologue",
            SceneKind::Prologue,
            Some("scorpion_rooftops"),
            Some("A teahouse room at night (~35 s); Shosuro Norie sits in shadow, Mitsue kneels"),
            vec![
                beat(
                    npc("Norie"),
                    "The patron of this tournament has bought every old lacquer box in Ryoko Owari.",
                ),
                beat(npc("Norie"), "He is looking for ours."),
                beat(f("mitsue"), "Then I'll hide it somewhere better.")
                    .with_staging("touches_the_Iron_Box_under_her_robe"),
                beat(npc("Norie"), "No. You'll carry it into the arena. Let him smell it."),
                beat(f("mitsue"), "You want me to be the bait."),
                beat(npc("Norie"), "I want you to be the trap. There's a difference. The trap survives."),
                beat(f("mitsue"), "Which face should I wear?")
                    .with_staging("puts_on_the_tournament_mask"),
                beat(npc("Norie"), "The one he'll underestimate."),
                Beat::Direction(
                    "Mitsue lifts the mask a second time: a different face is under it. Cut to the bracket.",
                ),
            ],
        ),
        beat1: scene(
            "mitsue.beat1",
            SceneKind::Beat1,
            Some("scorpion_rooftops"),
            Some("Corridor under the stands, after the Quarterfinal — Rensei's mask goes in the box"),
            vec![
                Beat::Direction(
                    "Mitsue watches the attendant drop Rensei's mask into the patron's box.",
                ),
                Beat::Sfx("iron_box_heartbeat"),
                Beat::Direction(
                    "The Iron Box under her robe gives one heartbeat: a pulse of red on the screen edge.",
                ),
                Beat::Direction(
                    "Every mask in the patron's box turns, very slightly, toward her.",
                ),
                beat(f("mitsue"), "...Hello, Lord Kamen.").with_staging("to_herself"),
            ],
        ),
        beat2: scene(
            "mitsue.beat2",
            SceneKind::Beat2,
            Some("scorpion_rooftops"),
            Some("A rooftop at night, after the Semifinal — Mitsue alone"),
            vec![
                Beat::Direction(
                    "She takes off her mask; under it, another; under that, another. She stops at the fourth.",
                ),
                beat(f("mitsue"), "If he takes me, which one does he get?"),
                Beat::Direction(
                    "She smiles for the first time without performing it.",
                ),
                beat(f("mitsue"), "Oh. That's the trick.").with_staging("first_real_smile"),
            ],
        ),
        reveal: scene(
            "mitsue.reveal",
            SceneKind::Reveal,
            Some("scorpion_rooftops"),
            Some("The arena at dusk (wrap with iuchiban::reveal_shared_beats)"),
            vec![
                beat(
                    f("iuchiban"),
                    "Shosuro. I've waited three hundred years to be handed my heart by a Scorpion.",
                ),
                beat(
                    f("mitsue"),
                    "I'm not handing you anything. You'll have to take it. Everyone else in this city does.",
                ),
            ],
        ),
        ending_kind: EndingKind::True,
        ending: scene(
            "mitsue.ending",
            SceneKind::Ending,
            Some(crate::content::BOSS_STAGE),
            Some("~90 s — the longest scene in the game; the Tomb/hall of mirrors, then the arena at dawn, then the road north"),
            vec![
                // 1. Iuchiban falls; the mist turns to her instead of fleeing.
                Beat::Direction(
                    "Iuchiban falls. The mask breaks, the mist rises, and instead of fleeing, it turns to her.",
                ),
                beat(f("iuchiban"), "A thousand faces and no one home. You will do."),
                // 2. She lets it in. White flash.
                Beat::Direction("The mist pours into Mitsue. She does not resist. White flash."),
                // Optional [WAN] lore panel BEFORE cutting in-engine (spec note).
                Beat::WanClip { clip: wan::HALL_OF_MIRRORS },
                // 3. Inside: the stylized hall of mirrors, in-engine.
                Beat::Direction(
                    "Inside — a stylized hall of mirrors: dozens of Mitsues, each in a different \
                     disguise, each idling with a different personality. The mist moves between them.",
                ),
                beat(f("iuchiban"), "Which one is you?"),
                beat(f("mitsue"), "Not me.").with_staging("as_a_geisha_Mitsue"),
                beat(f("mitsue"), "Wrong again.").with_staging("as_a_merchant_Mitsue"),
                beat(f("mitsue"), "Statistically, you should have blocked.")
                    .with_anim("study")
                    .with_staging("in_a_magistrate's_robe_Gendo's_pose"),
                beat(npc("All of the Mitsues"), "Which face did you lose to? Pick one."),
                // 4. The chase stops at the door: the real Mitsue, unmasked, Iron Box open.
                Beat::Direction(
                    "The mist rushes from face to face, faster, then stops. At the end of the hall \
                     there is a door, and the real Mitsue stands outside it, unmasked for the first \
                     time in the game, holding the Iron Box open. Inside, his heart beats.",
                ),
                beat(f("mitsue"), "The one who holds a khadi's heart commands him."),
                beat(f("mitsue"), "You wanted to be whole. Go home.").with_staging("beat"),
                // 5. The command takes; the latch catches with a sheath sound.
                Beat::Direction(
                    "The command takes. The heart pulls. The mist is dragged out of the hall, out \
                     of her, and into the Box. She shuts the lid.",
                ),
                Beat::Sfx("sheath_click"),
                Beat::Direction("The latch catches with the sound of a sword being sheathed."),
                // 6. Arena, dawn. Norie. Her last word.
                Beat::Direction(
                    "Arena, dawn. Mitsue on her knees, the Box closed in her arms, faintly beating. \
                     Norie steps out of the crowd.",
                ),
                beat(npc("Norie"), "Tamori's Furnace. Now. Before he remembers how to whisper."),
                beat(f("mitsue"), "Can I take this face off first? I've been wearing it all day."),
                beat(npc("Norie"), "...Which one?").with_staging("beat_almost_a_smile"),
                // Mitsue's last word (spec-supported): the real laugh.
                beat(f("mitsue"), "I'll pick one on the way.")
                    .with_anim("laugh")
                    .with_staging("the_real_laugh"),
                // 7. Road north + card + credits.
                Beat::Direction(
                    "Final shot: Mitsue on the road north toward Dragon lands, the Box on her back.",
                ),
                Beat::Card("The Iron Box goes north. Continue in Traveler."),
                Beat::Direction("Credits roll."),
            ],
        ),
    }
}