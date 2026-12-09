# Story mode: The Tournament of Masks

Spec for U8 story mode. Written for the implementer (Qwen) to follow. Content decisions marked **(user)** are fixed;
everything else is a proposal you may adjust, noting changes in CHANGELOG-live.md.

Files:
- `00-overview.md` (this file): premise, structure, rules, endings, implementation notes
- `01-bracket-and-match-talks.md`: each fighter's bracket path and all 20 pre-match talks
- `02-iuchiban.md`: the final boss, Iuchiban the Heartless
- `03-lore-reference.md`: L5R canon on Iuchiban (summarised), our deliberate changes, and a lore hook per fighter
- `fighters/<id>.md`: one per playable fighter: prologue, between-round beats, the reveal, the ending

## Premise

A masked patron, **Lord Kamen** ("Lord Mask"), announces a tournament in Ryoko Owari, the City of Lies, with a prize
no one can refuse: one boon from the patron, any boon. Each entrant is given a lacquered tournament mask to wear on the
walk-in and hand over when they lose. The masks are collected in the patron's box at the end of each round.

The patron is **Iuchiban the Heartless** **(user)**, the Bloodspeaker. His heart is sealed in the Iron Box, so the body
he wears is failing. The tournament is a hunt: every collected mask holds the face and fighting style of its loser,
which is how he can **become any fighter** **(user)**, and the finalist is the vessel he means to take.

Traveler tie-ins (verify against the Traveler docs before writing final dialogue):
- The Iron Box holding Iuchiban's heart is carried by **Shosuro Mitsue** for her sensei **Shosuro Norie**
  (`docs/story/03-crossroads-and-finale.md`, `05-chapter-outlines.md` in the Traveler repo). The Shosuro tie **(user)**.
- Masks and stolen faces are the visual motif of the whole Traveler story (City of Masks, the Kamen mask market).
- Mitsue's wound: trained to become other people, not sure who is left underneath (Talent: "Many Faces").

Tone: a fighting-game story. Light and funny between fighters, with personality-driven humor **(user)**, and creepy at
the edges (the faceless entrants, the patron's box, the reveal). The horror stays PG-13 and stylized: masks, red mist,
no gore.

## Scope rules

- **Playable in story mode: the 10 non-boss fighters** **(user)**: Hiruma Natsuko, Kakita Rensei, Kitsuki Gendo, Akodo
  Shizue, Isawa Haruki, Shosuro Mitsue, Ide Tamotsu, Sayo, Togashi Yosai, Hida Sachiko.
- **Bosses are not selectable** in story mode and do not appear in the bracket **(user)**: Kakita Yasurugi, Akodo
  Shogen, Togashi Akuro, Chihaya the Quick, Katsuo the White Brother, and Iuchiban. (The human bosses keep their
  arcade roles. Optional later idea: cameos in the crowd.)
- Iuchiban is **non-playable everywhere**: boss-only data, never in select or arcade lists.

## Structure of one run

1. **Prologue** (in-engine scene, 20–40 s): why this fighter entered.
2. **Three bracket matches**: Quarterfinal, Semifinal, Final, in an 8-fighter single-elimination bracket that halves
   each round **(user)**. Each opens with an **animated match talk** **(user)** between the two fighters (see
   `01-...`), plays the match, then a short win line.
3. **"Meanwhile" cutaways** after each of the player's rounds: the other fighters eliminate each other; each loser's
   mask goes into the patron's box.
4. **Between-round beats** after the Quarterfinal and the Semifinal (10–20 s each): the fighter notices something
   wrong, from their own angle.
5. **The reveal** after the Final: the patron unmasks and challenges the winner.
6. **Iuchiban fight** (see `02-iuchiban.md`).
7. **Ending**, unique per fighter **(user)**.

Lose a match: standard continue screen. Continuing replays the match talk (skippable).

## The bracket screen

An 8-slot single-elimination bracket. Each run's 8 entrants and all results are fixed (table in `01-...`), so the
other fighters always eliminate each other the same way and the player meets the opponents whose talks are written.
The 2 fighters not in that run are shown beside the bracket as "fell in the qualifiers", greyed out.

Foreshadowing: every loser hands their mask to a masked attendant, who drops it into the patron's lacquered box. By
the Final, the box holds more masks than there have been losers.

## Endings

| Who | Ending | Type |
|---|---|---|
| Shosuro Mitsue | Iuchiban tries to take her body; she turns the tables and **seals him in the Iron Box with his heart** | **True ending** (canon, leads into Traveler: the Box goes to Tamori's Furnace) **(user)** |
| Togashi Yosai | Yosai wins, but Yosai is secretly **the Kami Togashi**. Iuchiban deems him worthy and **jumps into his body** | **Bad ending** **(user)** |
| The other 8 | Iuchiban is beaten and flees his stolen body as red mist; each fighter gets a personal, funny ending. A last line hints that only the Box can truly hold him | Personal endings |

Iuchiban deems only two people **worthy** of his jump **(user)**: Togashi Yosai (a god in a monk's skin) and Shosuro
Mitsue (a woman of a thousand faces, which he mistakes for an empty vessel). With everyone else he only flees.

Unlocks (suggested): clearing any 3 runs shows a "The Box" hint on Mitsue's select card. Clearing Yosai's run unlocks
nothing (it is the bad ending). The credits roll only after Mitsue's true ending.

## Staging and cutscenes

- **Match talks, prologues, beats, reveal and endings: in-engine**, with the rigged fighters and `rokugan-scene`.
  Stage directions in these docs name animations from the roster's `anim` ids (`sheathe`, `roar`, `pray`, `throw`,
  `openarms`, `point`, `study`, `command`, `bow`...). Add a small set of talk gestures if missing: `bow`, `shrug`,
  `laugh`, `facepalm`, `drink`, `nod`, `idle_talk`.
- Dialogue boxes: name, portrait, line. Max ~90 characters per line. Every scene is skippable (hold confirm).
- **Wan clips (optional) for flashbacks only**: Iuchiban's history, the Iron Box, the faceless entrants' story.
  Render them from existing art with `C:\AI\wan-batch` (see its README). Marked `[WAN]` in these docs.
- Humor rule: each joke comes from the speaker's personality (see each fighter file's "Voice" line). Fighters stay
  respectful underneath the teasing. Nobody is cruel except Iuchiban.

## Data shape (suggestion)

One RON or TOML file per fighter under the assets folder, loaded by the story-mode state machine:

```
fighter, prologue: Scene, path: [opponent; 4], talks: by pair id, beats: [Scene; 3], reveal: Scene,
iuchiban_forms: [fighter_id], ending: Scene, ending_kind: Personal | True | Bad
Scene = [ Line { speaker, text, anim?, camera?, wait? } | Cut { wan_clip } ]
```

Match talks live in one shared table keyed by the unordered pair, so each talk is written once and used from either
side (`01-...` gives the lines for both orders where they differ).
