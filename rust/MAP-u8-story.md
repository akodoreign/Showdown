# U8 story mode — direction filed from Claude Code (user-approved)

**Update (Claude Code, with the user):** the full story-mode spec is now in `docs/story-mode/` (start at
`00-overview.md`). It supersedes the suggestions below where they differ: 8-fighter halving bracket,
3 matches per run, bosses excluded, 10 personal endings incl. Mitsue's true ending and Yosai's bad ending.

Status: notes for when U8 starts. Not yet implemented. User has the final word on all suggestions.

## Firm user decisions

1. Story mode crosses over with Traveler. Pull story pieces from the Traveler repo at
   `c:/Users/akodo/.copilot/repos/copilot-worktrees/Traveler/akodoreign-laughing-chainsaw`:
   - `docs/story/00-synthesis.md`, `01-world-and-timeline.md`, `02-travelers.md`,
     `03-crossroads-and-finale.md`, `05-chapter-outlines.md` (+ `storyboards/`, `sidestories/` as needed)
   - `docs/research/blood-and-iron.md`, `city-of-masks.md` for Iuchiban and Shosuro lore
2. New NON-PLAYABLE final boss: **Iuchiban the Heartless**. During the fight he morphs into other
   fighters (their roster movesets and models). The Shosuro have a direct tie to him.

## Story hooks (verify against the Traveler docs when U8 starts)

- "Heartless" is literal: Iuchiban's heart is sealed in the Iron Box, which Shosuro Mitsue carries for
  her sensei Shosuro Norie, who orders it destroyed in Tamori's Furnace in Dragon lands. A heartless
  Iuchiban hunting his own heart is the tournament's spine.
- Mitsue's wound: trained to become other people, unsure who is left underneath (Talent "Many Faces").
  Iuchiban stealing everyone's faces is her dark mirror; the masks/stolen-faces motif runs through
  Traveler (City of Masks, the Kamen mask market). Make her chapter the emotional key; she may get the
  last word.
- Shape: each traveler's chapter = short story beat, then matches, with cross-over moments where paths
  meet (Traveler's "crossroads" structure). A recurring masked stranger appears through the tournament
  and is revealed as Iuchiban.

## Boss design suggestions

- Morph = swap active fighter data (moveset, hitboxes, model) at phase thresholds or on a timer, with a
  telegraph (mask crack, blood-red flash, ~30 frames) so it reads as fair. Keep it deterministic: drive
  from sim state, never RNG outside the seeded sim.
- Shared health bar across forms; final "true form" phase mixing stolen moves.
- Copy the player's own fighter at least once (mirror-match beat).
- Non-playable: keep out of select/arcade data, flag boss-only.

## Cutscenes

- Main story beats staged in-engine with the existing rigged fighters + rokugan-scene (matches the game,
  no extra VRAM; user's preferred style for exposition).
- Stylized flashbacks / lore panels (Iuchiban history, the Iron Box): short image-to-video clips from
  local Wan 2.2 in ComfyUI, animated FROM existing game/Traveler art so the style stays consistent.
- GPU sharing: you and Wan cannot share the GPU. Write all shot lists and prompts first, then the user
  (or Claude Code) renders the clips in one batch while the agent session is idle, then wire them in.
  Claude Code is preparing the Wan setup.

## Open questions to ask the user before building

- Story-mode length/pacing: how many chapters, matches per chapter, beat length?
- Save format for story progress (ADR-006 said fresh saves; now that it's a full mode, needs a decision).
- Arcade ladder = one 8-fighter ladder per traveler? Does the story replace or wrap the arcade road?
- Voice work: assets/voice exists from the JS game — reuse, re-record, or leave silent with subtitles?
