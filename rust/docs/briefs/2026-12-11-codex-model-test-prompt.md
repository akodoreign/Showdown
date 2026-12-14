# Prompt for ChatGPT / Codex: rebuild the whole cast, awesome quality (full run)

Run this in Codex (Astra 6.3) **in Persist mode**: it's a long, multi-hour job that should keep going until it's done.
Paste everything below the line. It's written to stand alone. (It can also go to a Hermes "astra" delegate.)

---

**Use Persist mode for this task.** It's long: keep working through it until every deliverable is done and verified,
then stop for review. Don't stop after the first character.

You're rebuilding **every character model** for Rokugan Showdown, a 3D fighting game set in Rokugan (Legend of the
Five Rings: feudal-Japan fantasy). This is a quality test: **the goal is awesome**, not merely working. Use your own
judgement and any tool or resource on this machine. Plan, build, check your own work visually and numerically, and keep
iterating until it genuinely looks great. If something can't be made great, say so plainly with evidence.

## Do the whole cast in one run

Build **all characters together, in one run** (the user has found that doing them one at a time makes the style
drift). Set the shared foundations first (anatomy bases, proportions, material library, texel density, lighting for
reviews, clan palettes and crests), then build every character on them, then review the cast **side by side** for
consistency before you finish.

The cast:
- **Fighters (15):** Hiruma Natsuko, Kakita Rensei, Kitsuki Gendo, Akodo Shizue, Isawa Haruki, Shosuro Mitsue, Ide
  Tamotsu, Sayo, Togashi Yosai, Hida Sachiko, and the five bosses Kakita Yasurugi, Akodo Shogen, Togashi Akuro, Chihaya
  the Quick, Katsuo the White Brother. Roster data: `js/roster.js` (names, titles, clans, weapons, moves).
- **Iuchiban's true form** (the story's final boss; see `rust/docs/story-mode/02-iuchiban.md`).
- **Story NPCs:** the Crab commander, Shosuro Norie, the old woman and her grandson Kenta, tournament officials, and
  the masked attendant (Jama Suru) (`rust/docs/story-mode/fighters/*.md`).

For each character deliver, as separate assets on one shared skeleton:
1. **Body** (anatomy, skin) and **head** (face, ears, neck seam).
2. **Outfit(s)** (clothing and armour; a default plus the wardrobe set).
3. **Hair** (with secondary motion where it should move).
4. **Weapon(s)**: rigid props with correct grips.

Then wire them all into the game, replacing the current models, and show them working.

## Where the work lives

**Everything goes in the Showdown repo** (`C:\Users\akodo\OneDrive\Documents\GitHub\Showdown`). The Traveler repo
(`c:/Users/akodo/.copilot/repos/copilot-worktrees/Traveler/akodoreign-laughing-chainsaw`) is **read-only reference**:
read its busts, clothing data and notes, but don't change anything there. Keep the results **easy to back-port to
Traveler later**: separate body/head/outfit/hair/weapon files in standard formats (GLB, plus the source .blend and
textures), the source prompts, seeds and reference images saved alongside, and a short `BACKPORT.md` per character
noting what differs from Traveler's rig and how to fit the assets there.

## Look and identity

- **Faces: use each character's dialogue bust as inspiration** (Traveler: `_tools/rpgcobo-tool/project/resource/bust`).
  Capture who they are, not a copy of the 2D art. **Heads face forward and look straight ahead** (no built-in tilt;
  expressions and tilts belong in animation). Characters without a bust: design from their story and roster notes.
- **Clothing: model it on what's available to each character in Traveler first.** Find their outfits and equipment in
  the Traveler repo (data under `_tools/rpgcobo-tool/project/data/`, e.g. armor/item/player tables, and the regenerated
  sources and notes under `_art/sources/human3d/`, especially `HANDOFF.md`). **Only once a character's Traveler options
  are used up** may you invent outfits for them, and invented outfits must fit the time period and their clan (e.g.
  Crab: heavy, practical, blue-grey and dark tones, crab crest; Crane: elegant, pale blue and white; Lion: gold and
  brown, martial; Scorpion: red and black, masks; Unicorn: purple, gaijin-influenced riding gear; Phoenix: orange and
  red, priestly; Dragon: green and gold, monastic; ronin: worn, mismatched, practical).
- Clan colours and crests correct and readable; materials clearly distinct (lacquer, cloth, leather, iron, silk).
- Style: grounded, painterly, high-detail game art that reads at fighting-game camera distance and holds up in
  close-ups; one consistent style across the whole cast. It should look clearly better than the current models (see
  them in the game for comparison).

## Technical standard (non-negotiable: animations must match)

- Skeleton: the **65-bone `mixamorig:` rig** the game's motion bank is baked for (same bone names and hierarchy as the
  current fighters, e.g. `art/True3d/` and `rust/crates/anim`). T-pose rest, Y-up, metres, roster heights. Up to 4
  normalized skin weights per vertex. Finger bones used for real grips.
- Separate assets bound to the same skeleton; clothing and hair don't clip through the body at the motion bank's
  extremes (crouch, high kick, knockdown, throws).
- Quality floor (from the Traveler regeneration requirements): native **4096x4096** texture sets, at least **50,000
  triangles per head variant and per complete outfit**.
- Weapon grips (`fighting-anim-from-mixamo` skill, section 10): the handle centre is the weapon root, handle axis +Y,
  world scale 1 (never inherits the rig's scale), per-fighter palm frame, real finger curl, support-hand contacts for
  two-handed weapons (yari, bo, tetsubo, great swords), and the bow's string hand.
- After new GLBs are in, **re-bake every fighter's motion clips** (`tools/motion-bake`: the bank is bound to each GLB
  by `targetSha256`) and make sure every existing animation plays on every character.

## Resources on this machine (use any)

- **Hunyuan3D** via ComfyUI (`C:\AI\comfy-3d`, port 8189; queue tool `C:\AI\comfy-3d\queue.py`).
- **SDXL** via ComfyUI (port 8188) for concept and reference images (the anime-leaning checkpoint takes words
  literally: be explicit, and use negatives).
- **Make-It-Animatable v2** auto-rigging to mixamorig (`rust/docs/tools/make-it-animatable.md`).
- **Blender** (headless) and the repo's agent skills in `Showdown/.agents/skills` (rigging, clothing, hair grooming,
  texturing, PBR materials, retopology/UV, texture baking, asset QA), plus the Hermes skills
  `fighting-anim-from-mixamo`, `mixamo-motion-qa`, `blender-character-pipeline`, `hunyuan3d-comfyui`,
  `native-wardrobe-fit-audit`, `wardrobe-seam-landmark-qa`.
- The **Mixamo animation library** (`C:\AI\mixamo-hf`, 2,453 clips) and the game's motion bank
  (`js/anim/local-motions-pack`) to test deformation.
- The game: `rokugan-app.exe --preview <fighter> <clip>` (frame strips), `--tour` (live demo), smoke PNGs.
- Traveler's work: its regenerated anatomy bases, heads, outfits and fitting lessons (neck alignment, skin tone sampled
  from the head, sleeve weight transfer, rigid armour cores with blended borders). Reuse whatever helps.
- Your own abilities: image generation and analysis, code, research.

## Machine rules

32 GB RAM and one 12 GB GPU shared with the local LLM server (Basalt). GPU jobs (Hunyuan3D, SDXL, Make-It-Animatable,
Blender GPU rendering) run **one at a time, with Basalt unloaded** (`C:\AI\wan-batch\batch_while_asleep.py` shows the
pattern: `POST http://127.0.0.1:18140/v1/unload`, run, then `/v1/load`). Never two heavy jobs at once. After a ComfyUI
job, `POST http://127.0.0.1:8188/free` with `{"unload_models":true,"free_memory":true}`. Big intermediate files go under
`C:\AI\fighter-rebuild\`; the finished game assets and their sources (for back-porting) go in the Showdown repo.

## Show your work (required before you call it done)

- Per character: turnaround renders (front, three-quarter, side, back), close-ups of the face, hands on the weapon, and
  outfit details.
- **A cast line-up**: everyone side by side at the same scale and lighting, to prove the style is consistent.
- In-game frame strips per fighter: idle, walk, a light, a heavy, a special, a hit reaction, a knockdown, both facings,
  next to the old model.
- The frame-by-frame motion check (`mixamo-motion-qa`) over every fighter's clips: no clipping, no stretching, no pops.
- A short honest verdict per character and for the cast: what's great, what's weak, what you'd improve.

Put it all in `rust/docs/fighter-rebuild/` (a README plus one folder per character) and **stop for review**. Don't
delete the old models yet: that happens only after the user approves and each new model has passed every check (then
`git rm` the old files, update manifests, the roster receipt and the package allowlist).
