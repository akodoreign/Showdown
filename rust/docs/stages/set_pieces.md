# Stage set pieces: animated background life

User-approved design (2026-12-10). Every stage gets limited-animation life in its corners and far layers, plus a few
reactions to the fight. For the implementer: build the **Unicorn Steppe pilot first** (all three techniques on one
stage), get the user's sign-off, then roll out the rest. Quality over speed (user preference): match the painted
style, keep it readable.

## Why (genre practice)

- Looping background life: crowds and background characters on short loops (Street Fighter's crowds).
- Reactions to the fight: Street Fighter Alpha's crowds throw money at a round's end; a background character cheers
  or turns away when hurt.
- Time passing across rounds (Street Fighter 6's Genbu Temple).
- Partial cover makes cheap animation read well (KOF XV's crowds behind a fence).
- "Enough flair to be entertaining" without distracting from the fight.

## Rules (all set pieces)

- **Never on the fight lane.** Corners, far layer, middle-layer gaps only. Never occlude a fighter or a projectile.
- **Readability:** dimmer and lower-contrast than the fighters; cap brightness like the Kaiu siege and the tomb gauntlet.
- **Time:** driven by game time; paused during super freeze and KO slow-motion. Deterministic (seeded schedules, no
  wall-clock randomness), so replays and tests match.
- **Fight hooks** (one event bus, shared by all stages): `round_start`, `super_flash`, `big_hit` (a hit at or above some
  damage), `ko`, `round_index` (for time-of-day progression). Each stage subscribes to what it uses.
- **Time of day:** across rounds 1 → 3, the stage light shifts gently (e.g. afternoon → late afternoon → dusk) through
  the arena's key/fog colours and a backdrop tint. Subtle; never a hard cut.
- **Cost:** budget a fixed small number of quads/draws per stage; nothing per-pixel heavy outside the far layer.

## Three techniques

1. **Far-layer shader effects** (like `js/kaiu-siege.js` and `assets/stages/tomb_of_iuchiban_gauntlet.wgsl`): lights,
   particles, silhouettes, flashes. Cheapest; needs the layered-backdrop far layer (painted_backdrops.md gap 1).
2. **Limited-animation cards:** 6–12-frame loops on a quad in a layer, cut from a corner of the stage painting so they
   match it. Make them with the Wan pipeline (`C:\AI\wan-batch`): crop the corner from the stage painting as the start
   frame, prompt only the motion ("banner ripples in wind, loop"), render a short clip, pick a clean loop, export a
   sprite sheet (alpha via a mask of the crop). Same painted look as the stage.
3. **Small 3D corner pieces:** Hunyuan3D meshes (ComfyUI 3D queue) with a simple idle loop or rigid animation, standing
   outside the lane cut. Lit by the arena environment so they sit in the scene.

## Per stage

| Stage | Ambient loop | Reacts to the fight | Technique |
|---|---|---|---|
| Kakita Dueling Garden | Crane courtiers under a pavilion, fans fluttering; koi surfacing in a corner pond | Petal gust on `ko`. Cameo: **Kakita Yasurugi** watching silently, sheathing his blade on `ko` | cards; shader petals |
| Mountain Monastery | Togashi monks running a kata in sync in a far courtyard; clouds drifting below | Great bell struck on `round_start`. A meditating monk's tattoo dragon glows on `super_flash` | cards; shader glow |
| Temple of the Sacred Flame | Shugenja tending the flame; kami wisps drifting | Flame flares on `super_flash`, gutters on the hit before `ko` | shader; cards |
| Plains of Thunder | Jade braziers flickering in tainted ruins | Lightning flashes briefly reveal shambling silhouettes on the horizon (visible only during the flash) | shader |
| Herb-Village Bridge | Turning waterwheel; a fisherman's boat drifting across; villagers washing | Heron spears a fish on `ko`; villagers glance over on `super_flash` | 3D waterwheel; cards |
| Rooftops of Ryoko Owari | **Shadow puppets behind lit shoji windows** (masks: the City of Masks motif); a cat on a far roof | Story mode only: a masked figure (Lord Kamen) watches from a distant roof (foreshadows the reveal) | shader silhouettes; cards |
| Steppe Camp (**pilot**) | A horse herd gallops across the far plain now and then; a hawk circles; banners ripple | Cameo: **Persimmon** (Tamotsu's horse) grazing in a corner, ears flick on `big_hit`, bolts out of frame on `ko` and trots back next round | shader herd; Wan cards (hawk, banners); 3D Persimmon |
| The Kaiu Wall | Siege already plays beyond the wall. Crab sentries on the parapet corners | **Every so often a giant oni hand rises over the parapet edge, grips it, holds, then sinks back down** (user idea). Catapult boulder arcs over on `round_start`; sentries raise tetsubo on `ko` | 3D oni hand; shader boulder; cards |
| The Ford Camp | Lion troops drilling in formation; war drums keeping time | Drums speed up with `round_index`; troops roar on `ko` | cards; audio |
| White Squid Shrine | Pirate junk bobbing at anchor; gulls; surf on rocks | Pirates on deck cheer the winner on `ko`. Cameo: **Chihaya** swinging from the rigging | cards; shader gulls |
| Tomb of Iuchiban | Trap gauntlet (already built) | Add the ghost runners (docs/stages/tomb_of_iuchiban.md), crumbling to dust when a trap fires | shader |

Boss cameos (Yasurugi, Chihaya, Lord Kamen; optionally Shogen at the Ford Camp, Akuro at the Monastery, Katsuo at
the Shrine) are background only, never selectable, and can be story-mode-only where they would spoil a reveal.

## The oni hand (Kaiu Wall), in detail

- **What:** a huge, clawed, grey-green Shadowlands oni hand (tattered nails, a few iron rings or chains), climbing
  from the far side of the wall. From the camera you see **mostly the fingers and claws hooked over the parapet edge**,
  knuckles just above the stone; the back of the hand and the arm stay hidden behind and below the wall (user
  direction, 2026-12-10: a hand seen from above makes no sense). It rises until the fingers clear the top, curls over
  the edge (stone dust puffs, a sentry flinches), grips 1–2 s, then slides back down out of sight. A deeper rise may
  show a little more knuckle, never the whole hand.
- **Where:** at a parapet section well to one side of the fight lane, in the middle-layer band, never over a fighter.
  Pick one of two or three fixed spots per occurrence.
- **When:** rare, so it stays a surprise: about once every 40–70 s of fight time, never twice in a row at the same spot,
  never during `super_flash` or the final round's last seconds. Optionally guaranteed once in round 3.
- **How:** a 3D mesh of the hand and forearm reaching up, palm away from the camera, fingers curled forward
  (Hunyuan3D from an SDXL concept; mesh in `art/setpieces/meshes/`), placed behind the parapet so the wall hides all but the fingers, with a short keyframed
  animation: rise (0.6 s, ease-out), fingers curl (0.3 s), hold, release and sink (0.8 s, ease-in). A simple rig with
  one joint per finger is enough; rigid motion plus a finger curl reads well at this distance. Lit by the arena; dust
  as a small particle burst; a low stone-grind sound and a distant growl, quiet in the mix.
- **Readability:** the hand is big, so keep it darker than the fighters and partly hidden behind the parapet (partial
  cover is what sells it).

## Pilot: Unicorn Steppe

1. **Shader herd:** a band of small galloping horse silhouettes crossing the far plain every 25–40 s, with dust; a
   circling hawk as a tiny far-layer sprite or shader glyph.
2. **Wan cards:** banners on the camp poles rippling (loop), grass waving in one foreground corner.
3. **3D Persimmon:** a Hunyuan3D horse mesh grazing in the near corner outside the lane cut, idle loop (head down, tail
   swish), ear flick on `big_hit`, canters out on `ko`, back for the next round.
4. Wire the shared fight-hook bus and the round-based time of day.
5. Capture before/after renders and a short clip for the user's sign-off.

## Native pilot scope at `unicorn_steppe`

The native pilot uses only the layered art tier. Persimmon is a background-only skinned draw (procedural grazing,
ear flick and a leftward canter after the KO slow-motion hold); the baked persimmon remains at the grazing spot.
Three small alpha cards follow the authored middle/far plate scroll: grass, a masked hawk, and clouds cropped
from the cloud/camp loop. The card pass is behind the fighters and writes no depth. No shader herd or banners
are added in this pilot. The authored backdrop and arena light blend gently across the rounds.

The packaged card atlases are lossless WebP derivatives. Run `py -3.11 art/setpieces/prepared/prepare_steppe.py`
to animate the original PNGs and rebuild the atlases, or `py -3.11 art/setpieces/prepared/bake_steppe_cards.py`
to rebake from the direct MP4s in `assets/cinematics/steppe`. Requires NumPy, OpenCV, Pillow and FFmpeg.
`manifest.json` records the source, loop and atlas hashes. No video decoder or sidecar is used at runtime.

## Generated assets (2026-12-10, Claude Code, GPU window while Basalt was down)

All in `art/setpieces/` (concepts are the SDXL sources; meshes are Hunyuan3D GLBs, ~20k faces, ~2 m: rescale on placement).

| Asset | File | Notes |
|---|---|---|
| Persimmon (Steppe pilot) | `meshes/setpiece_persimmon_horse_00001_.glb` (concept `concepts/persimmon_horse.png`) | Ordinary horse, **no horn** (the user's note: "Unicorn" is only the clan's name). Persimmon-orange coat, Unicorn purple saddle cloth. A small persimmon fruit is baked in at its hooves: keep as a detail or trim |
| Oni hand (Kaiu Wall) | `meshes/setpiece_oni_hand_climb_00001_.glb` (concept `concepts/oni_hand_climb.png`) | **Use this one.** Hand + forearm with iron bracer, fingers curled. Orient so the forearm angles back and down behind the parapet and the claws curl over the near face; only fingers and knuckles show |
| Oni hand (old) | `meshes/setpiece_oni_hand_00001_.glb` | Superseded (hand seen from above, gripping a stone block) |
| Steppe Wan clips | `wan/steppe/clips/steppe_{grass,hawk,banners}_00001_.mp4` (start frames + `shots.json` beside them) | 97 frames, 1280x704, 24 fps. **grass**: best, ready to loop. **hawk**: enters mid-clip, trim to the visible frames or crossfade the loop. **banners**: banners didn't appear (poles too small at this scale); usable as a cloud/camp loop, make real banners as small separate cards |
