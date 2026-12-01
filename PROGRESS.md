# Rokugan Showdown — progress log

Standalone Samurai-Shodown-style fighter. The RPG code is read-only; this folder never edits it.

## Notes (user requests)
- **Controller support early**: Xbox / PS5 (DualSense) pads via the browser Gamepad API "standard" mapping, with
  per-pad player assignment, button prompts and a remap screen. Built into `js/input.js` from the start.
- **Fighters drawn by ComfyUI** (port 8188, SDXL anime models) with the consistency tool: IPAdapter PLUS locked to one
  canonical full-body baseline per fighter (itself made from the dialogue bust), plus ControlNet Union (OpenPose)
  driven by poses from `tools/rig2d.py`. HD-2D sprites on 3D Hunyuan arenas, like Traveler itself.
- 5 moves per fighter (4 specials on 236/214/623/22 + super C+D), all from the fighter's in-game skills.
- One soundtrack per arena, no tune reused; built with `tools/gen_showdown_music.py` (imports the RPG's
  `tools/gen_music.py` read-only) and checked with `tools/music_census.py`.
- Leave integration hooks (`window.RokuganShowdown`, postMessage, URL params) for a later hand-integration into the RPG.
- Wake check every 5 hours continues the goal (session cron).
- The GPU is ours: queue freely, but run Hunyuan (8189) and SDXL (8188) one after the other, not at once.

## Steps
- [x] Roster research: 8 travelers + Togashi Yosai, Hida Sachiko, bosses Yasurugi / Shogen / Akuro / Chihaya / Katsuo
- [x] Busts copied to `assets/busts/<id>/`
- [x] Moves from in-game school skills, 5 per fighter — `js/roster.js`
- [x] 10 arenas: SDXL concepts → Hunyuan3D GLBs in `assets/arenas/` (yaw per arena in `js/arena.js`)
- [x] Engine: input (keyboard + Xbox/PS pads, rumble), fighter, game, sprites, arena, fx, ai, audio, ui, main
- [x] Integration API + INTEGRATION.md; README.md
- [x] 10 arena soundtracks (`assets/music/*.ogg`), census clean (0 foreign notes)
- [x] CPU-vs-CPU soak test of all 15 fighters: no errors (scratchpad pw/soak.js)
- [ ] Sprites (in progress, ~40 s / image on the GPU):
      baselines picked (all 15): natsuko 44, yosai 11, rensei 22, gendo 11, shizue 11, haruki 11, mitsue 22,
        tamotsu 22, sayo 33, sachiko 11, yasurugi 11, shogen 33, akuro 33, chihaya 33, katsuo 11
      frames queued for all 15 (check: `python tools/frames_status.py`)
      Loop: `python tools/gen_sprites.py sync` → review `art/sprites/<id>/baseline_*.png` → `pick` → `frames` → `pack`
      (`frames` and `baseline` only queue what is missing; never poll the API per job — it starves ComfyUI)
      Scale QA: `tools/qa_frames.py` measures each frame's body (weapons opened away) against its rig pose.
        Frames off by >22% from the fighter's median, or cropped, are redrawn with a new seed at the queue front
        (`gen_sprites.py reroll`); `pack` then rescales every frame to rig size and seats the feet on the floor line
        (Rensei / Mitsue / Tamotsu are drawn ~1.65x consistently, which the pack normalises).
      Unattended finish: `python tools/finish_sprites.py` (wait for all frames → 2 QA redraw passes → pack all),
        log in `tools/_cache/finish.log`
      All 15 packed (2026-11-29). Prompt fixes after review: Sachiko ("lacquered" gave latex blobs → lamellar,
        new baseline 55, full redraw), Yosai (prompt now matches his lean baseline, no more brute frames),
        Tamotsu ("quiver on back" gave back views → quiver at hip), negative prompt adds back view / chibi.
- [x] Playtest: all 10 arenas screenshotted with CPU matches; soak test of all 15 fighters, 0 errors.
      Arena fix: the dioramas had props in the fighting line, so `js/arena.js` discards arena geometry nearer the
      camera than the lane (z > -0.9) and above the floor, and picks the floor from flat upward-facing hits only.
      Missing boss bust moods fall back to neutral (`js/ui.js`).
- [x] Final check of Tamotsu's redrawn frames (all front-facing after two redraw rounds)

## SS3-quality pass (goal: "refine to Samurai Shodown 3 quality, backdrops, music and quality")
- [x] Sachiko's tetsubo: every baseline had been drawn without it. The club guide is now a thick tapered studded
      outline (`rig2d.draw_weapon`), weapon ControlNet stronger for clubs (`WEAPON_CN`), club first in her prompt;
      new baseline 303 holds it. Full redraw queued.
- [x] Sayo's hat: prompt names the light tan straw colour; full redraw queued (fixed seed).
- [ ] Painted 2.5D stages (`tools/gen_backdrops.py`, `js/backdrop.js`): one wide SDXL painting per arena framed from
      the fight camera's reference position, a perspective depth guide that fixes the horizon and foot line, then
      Depth Anything V2 calibrated to the floor plane. The shader re-projects the painting per pixel for the live
      camera, so the ground stays under the fighters and far scenery scrolls slower (layered-stage parallax).
      `?stage=3d` keeps the Hunyuan3D dioramas.
- [x] Music rearranged as a traditional ensemble: taiko section (o-daiko, shime, kakko, hyoshigi intro, atarigane
      crashes) instead of a drum kit, koto bass instead of electric bass, shamisen ostinato instead of rhythm
      guitar, longer hall reverb and air under every stage. Same melodies, still one per arena; census clean.
- [x] Presentation: closer fight camera, sprites packed at 768 px, stage sinks to a dark red silhouette during
      supers and the KO slow-motion, red brush band behind the KO call, lacquer-and-gold HUD frames.

## Known notes
- 'down' frames are not generated: the engine tips the 'hit' frame over (OpenPose lying poses fail in SDXL).
- Style-transfer IPAdapter keeps palette/identity but drops some armor detail (Natsuko's lamellar).

## Puppet animation (user: "stop generating frames, animate from the base image with python, 10x the in-betweens")
Generated frames drifted in colour and broke (extra heads, blobs), so every frame is now the fighter's baseline
image itself, re-posed by `tools/puppet.py`. ComfyUI no longer draws sprite frames.
- Joints: `tools/detect_pose.py` (ViTPose-Plus, comfy-3d venv) -> `art/sprites/<id>/joints.json`.
- Bind: baseline normalised to the rig's height and foot anchor (mirrored if it faces left). The weapon (a long
  thin part starting at a wrist) and both arms are cut out as layers; the body behind them is inpainted. Body
  (torso, head, legs, robes) is warped by linear blend skinning; arms and weapon are drawn in front of or behind it
  by the pose's depth.
- Pose: each rig pose is applied as a turn relative to the rig's idle, so idle is exactly the baseline; arms and
  the weapon blend toward the rig's absolute angle on big moves so strikes reach. Grounded poses keep the feet on
  the floor line.
- Frames per fighter (~530): every key, a 24-frame breathing loop (`idle~NN`), a 40-frame walk loop (`walk~NN`),
  and 10 in-betweens for every transition (`A>B~k`: idle->wind-up->strike->idle for every move, plus crouch, jump,
  block, hit, victory). 8,099 frames for the roster.
- Pack: frames cropped and shelf-packed into 4096 WebP atlases (`assets/sprites/<id>/atlas_N.webp` + meta.json).
- Engine (`js/sprites.js`): atlas frames are cropped texture views; `resolve()` plays the loops, times attack
  in-betweens to the move's startup / strike / recovery frames, and blends any other key change over 0.12 s.
- Rerun: `python tools/puppet.py render <id>` then `pack <id>` (one process per fighter; all 15 in parallel:
  `ls art/sprites | xargs -P15 -I{} sh -c 'python tools/puppet.py render {} && python tools/puppet.py pack {}'`).

## Sound pass (user: "work on soundtracks and sound effects", "voices", "lots of guitar rock", "real instruments")
- [x] Arena themes: hot arcade rock (drum kit, distorted rhythm guitar, electric bass, lead guitar doubling the B and
      final A sections) layered with the RPG's REAL recordings: shamisen (riffs, ostinato, biwa parts), koto (arps,
      leads), o-daiko / taiko / kotsuzumi hits on top of the kit and in the breakdowns, clappers on the intros.
      Credits in CREDITS.md (three CC BY recordings).
- [x] Layer census (`--census --all`, the RPG's music_census.py): half-step rubs in the four In / Hira-scale tracks
      cut from 240-390 s to 58-83 s by voice-leading the ostinato (dodges held chord tones and the melody), per-bar
      reharmonisation (the chord root that rubs least with the bar's melody), pads that drop rubbing tones, riffs that
      stop ringing into the next note, palm-muted guitar in bars that still rub. Scale census: 0 foreign notes, all 10.
- [x] Sound effects (`tools/gen_sfx.py` -> assets/sfx, 4 takes each, random take + pitch drift in game): blade
      whooshes with whistle, cuts (click + slice + squelch + thump + blood droplets), steel blocks and clashes, guard
      break, kiai, super flash, KO (o-daiko + temple bell), fire, earth, smoke, real-library taiko / bell / koto stings.
- [ ] Voices (`tools/gen_voices.py`, Qwen3-TTS in C:\AI\tts\venv, one model on the GPU at a time): a voice designed per
      fighter from their bust, then cloned for every line; Japanese and English sets; title menu "Voices" toggles
      日本語 / English / Off (no subtitles). Lines: attack, heavy, hurt, KO, intro, rage, four special calls, super, win.
- Sound Room: http://127.0.0.1:8765/listen.html (themes one at a time, voices, effects).

## Weapons, drawn swords and audio fixes (user feedback, 2026-11-29)
- Weapons are marked by hand on the normalised baselines (`WEAPON_MARKS` in tools/puppet.py: a polyline + widths);
  inside that band everything thinner than the weapon is weapon (robes and sleeves are wider and stay), holes are
  closed (Shogen's white blade highlight), broad blades (Chihaya, Natsuko's spearhead) take the solid band.
  Mitsue's tanto hilt and Tamotsu's bow limb marked from the user's sketches.
- Sheathed swords (Rensei, Shizue, Sayo, Yasurugi; Mitsue's tanto blade): the sheath stays pinned to the hip and a
  painted katana / tanto is drawn for the moves, along the pose's sword line ("pull the katana out, attack, put it
  back": calm poses sheathed, moves drawn, the in-betweens do the draw and the return).
- Gendo: bo staff with capped ends + jitte (user): roster weapon 'bo' (staff poses, reach), both painted every frame.
- Fighters are normalised by bone length (torso + leg), not nose-to-ankle (Natsuko's crouching art came out huge).
- Music: the clapper "pop pop POP" and the kakko pop removed outright (user); real recordings trimmed to their
  attacks (some hits were 0.4-0.8 s late) and the taiko layer moved onto the kit's own hits, so the rhythm keeps time.
- Voices redone hyped (every reference designed excited / shouting, Yasurugi intense but quiet), Hiruma said
  "Huh-room-ah" in English, Natsuko's voice redesigned (was robotic).

## Cut-out animator, from scratch (user: "throw away and start over ... make them how you wanted to")
`tools/puppet.py` (skinned warping: smeared robes, ghost strokes) is replaced by `tools/cutout.py`: Flash-style rigid
cut-out parts from the baseline art -- head, torso, upper arms, forearms, the skirt (hakama / robe: one bounded
transform about the hips: lean, small turn, gentle squash / widen), legs only where they show (Sachiko, Chihaya,
Yosai), the weapon. Each part is moved whole (cubic resampling), parts overlap at the joints and the torso covers the
waist seam, drawn far-to-near. Weapon marks, draw-and-sheathe katanas and Gendo's bo + jitte carried over. Same frame
names / atlas format (0.75 scale, WebP q92: best quality over size). Rerun:
`ls art/sprites | xargs -P15 -I{} sh -c 'python tools/cutout.py render {} && python tools/cutout.py pack {}'`.

## Battle damage (user: clothes / armor flying off over the two rounds, hurt faces)
- `js/sprites.js` damage shader: torn silhouette edges (noise in frame space, deeper as damage builds), grime, thin
  red cuts; driven by the share of health lost over the whole match (carries from round 1 into round 2).
- Debris: pieces cut from the fighter's own current frame tumble off on heavy hits, a big burst each time damage
  crosses a quarter (armor coming off). The HUD portrait already shows the hurt bust when health is low.

## Cleanup (user request)
Removed what is no longer used: tools/puppet.py (replaced by cutout.py) and its 2.6 GB of frames; the retired
ComfyUI sprite-frame pipeline (finish_sprites.py, frames_status.py, fix_frames.py, qa_frames.py, the frame commands
in gen_sprites.py, art/sprites/*/raw, unpicked baseline candidates); unpicked backdrop paintings; test images and
old logs in tools/_cache; ComfyUI's output folders for those frames, backdrops and arena concepts (picked images are
kept in art/). Sections above that mention those tools describe history.

## 3D fighters (user: Hunyuan3D complete bodies + heads, rendered specifically for this game; underwear + wraps base,
## clothes for each; modern triangle counts) -- IN PROGRESS, running unattended
- References: `tools/gen_refs3d.py` -> art/ref3d/<id>_<layer>_<seed>.png. outfit = full clothing, no weapon, front
  A-pose (IPAdapter on the baseline); base = underwear + chest wraps (IPAdapter on the dialogue bust so the clothes
  don't carry over; seeds 8 / 88). User review: Natsuko outfit_7 good; her first base renders were too red (redone).
- Meshes: `tools/gen_meshes3d.py` (Hunyuan3D on 8189, workflow raised to ~100k triangles, octree 512, 4096 texture)
  -> art/mesh3d/<name>.glb, job ids in art/mesh3d/jobs.json.
- Unattended: `tools/auto3d.py` (log tools/_cache/auto3d.log): waits for the reference jobs, picks outfit_7 + first
  base seed, unloads SDXL, starts the Hunyuan service (C:\AI\comfy-3d\start.ps1), queues outfits then bases, fetches.
- Blender stage WRITTEN (tested on RPG stand-in meshes, not yet on a fighter GLB): `tools/render3d.py` (driver) +
  `tools/blender/fighter3d.py` (Blender 5.3, -b). Per layer: prep (import; Hunyuan GLBs come in Z-up after import,
  height 2 units, facing -Y; normalised to 1.7 m) -> detect (ViTPose in the comfy-3d venv on 4 views, picks the
  front) -> rig (joints raycast through the mesh, symmetrised; scaled so torso + legs = the rig's, like
  cutout.Figure; armature; bone heat on a voxel proxy minus loose islands, data-transferred; skirt blend for robes)
  -> render (rig2d pose per cutout.plan frame: torso from the rig's hip/chest/head rotations, limbs by 2-bone IK with
  the mesh's own lengths, feet levelled, grounded poses on the floor; ortho camera = rig2d.project exactly;
  3 cel bands + inverted-hull outline; EEVEE, RGBA). Work + frames on E:\showdown_work\render3d\<id>_<layer>\, moved
  to art/render3d by finish(). Pack: assets/sprites3d/<id>/ atlas_N.webp + base_N.webp, one shared layout (crops =
  union of both layers), meta.json = cutout.cmd_pack format + layers/basePages. ~70 s per layer for 525 frames.
  Rig near side ('l', toward the camera) drives the mesh's anatomical RIGHT limbs (true, unmirrored render).
  Not done: weapons (no weapon in the outfit meshes), the engine change to read sprites3d / reveal the base layer.
- Review the reference sheet (art/ref3d/_sheet.png) and the first GLBs before the Blender pass.
- Music, later: the real shamisen / koto recordings were taken out (the user: a hollow "pop pop pop" like struck
  pipes, all through the tracks, worst in Hoofbeats from the West). The shamisen ostinato under the melody is gone
  (not replaced); melodies, riffs and koto arps play the modelled instruments again. The synthesized taiko fill
  every fourth bar was removed too. Real taiko hits stay.
- Blender stage done (subagent): tools/blender/fighter3d.py (prep / rig / render) + tools/render3d.py (build / pack /
  sheet). Verified end to end on stand-in RPG meshes (framing matches rig2d exactly, both layers packed to one layout).
  Real fighter meshes still untested. Per fighter: `python tools/render3d.py build <id>` then `pack <id>` ->
  assets/sprites3d/<id>/ (atlas_N = outfit, base_N = underwear + wraps).
- Engine: js/sprites.js loads assets/sprites3d/<id> when present, else the cut-outs (?sprites=2d forces cut-outs);
  torn clothes reveal the 3D base layer (basePages) where it exists, the painted wraps otherwise. Checked in a live
  match with the stand-in pack (then removed it).
- Working files live on E:\showdown_work (tools/workdir.py) and move into art/ when a stage finishes. ComfyUI and the
  Hunyuan service read their models from E: copies (ComfyUI extra_model_paths.yaml section "showdown_e", backup
  .before_showdown; Hunyuan app/extra_model_paths.yaml + models/diffusers junction, original kept as
  diffusers.c_original).

## True3d: the user's own 3D fighters (user: "use these instead. wire them up completely and do smooth animations")
Source (the user's, read-only): `art/True3d/<id>/` = `<id>_base.glb` (body: underwear + wraps), `clothing/
<id>_layered_outfit.glb` + `fit.json` (clothing only, `section_*` pieces, rigid plates on the armored sets, no skin
weights), `weapons/*.glb` + `fit.json` (grip / support / stow anchors, `weapons-roster.json`). Conventions: meters,
+Y up, +Z front, ground Y = 0; clothing left/right = the viewer's, weapon hands / hips anatomical.
These replace the Hunyuan meshes for the game (the old Hunyuan packs were moved out of assets/sprites3d to
E:\showdown_work\old_hunyuan_packs); the Hunyuan tools (gen_refs3d, gen_meshes3d, auto3d*, render3d) stay in
place, the user still works with them. true3d never reads a Hunyuan mesh; its Blender stage reuses the generic
helpers of tools/blender/fighter3d.py (joint lifting, bone heat proxy, fight camera, IK).
- Driver `tools/true3d.py` + Blender stage `tools/blender/true3d.py` (Blender 5.3, -b). Per fighter:
  prep (import body, outfit as one mesh with a per-vertex `part`, weapons kept in their own grip frame; scale =
  1 / roster sprite scale so the engine's own scale gives back the true height: 162-188 cm in the arena; a front
  view) -> detect (ViTPose in the comfy-3d venv, `true3d.py detect`) -> rig (joints lifted through the body;
  21-bone armature; bone heat on a voxel proxy, smoothed) -> clothes bound to the same armature by section:
  * cloth (jacket, obi, boots, leggings): the body's weights at the nearest skin point, limited to the bones that
    section may follow (a jacket never follows a thigh), Laplacian-smoothed over the cloth;
  * sleeves / forearm wraps: along their own arm chain (shoulder / upper arm / forearm / hand), smooth at the elbow;
  * robes, hakama, aprons, short skirts: hips + both thighs by the side the cloth hangs on, deeper = more leg
    (max 85 %): a kick lifts the robe partway, nothing tears down the middle; the hem is clamped at the floor
    (geometry nodes) so a crouch pools it instead of sinking it;
  * robes: the front / back centre panel keeps more hip weight (leg share halved on the centre line), so a kick
    lifts the robe's side instead of pulling a hard wedge;
  * rigid plates (chest / back / upper-arm / forearm / waist), straw hat, pouches: one uniform weight set per piece
    (the mean of what the body gives there), so each plate moves whole with its bone(s); shoulder guards (sode)
    hang 45 % upper arm / 35 % shoulder / 20 % chest, so a raised arm never lifts them into the face;
  * the head is rigid: everything above the chin is 100 % head bone (the neck blends over 5 cm), so the face never
    deforms;
  * skin under clothes is masked in the outfit pass (ray along the skin normal hits cloth within 6 cm; legs inside
    a robe's tube: horizontal rays all round hit the skirt), eroded two rings; on kick / jump frames the shins
    under a robe are shown (the leg comes out under the hem), the kneecap stays hidden.
- Weapons: the user's GLBs. Main weapon in the palm of the weapon hand (rig far hand; the bow in the near hand),
  along the pose's weapon line; the support hand IK'd onto the support grip (fit.json) when the pose holds
  two-handed; sheathed fighters (Rensei, Shizue, Sayo, Yasurugi, Mitsue's tanto) keep the blade at the stow point
  on the hip with the hand on the hilt and draw it smoothly as a move winds up (blend by the same swing / move
  measure the cut-outs used); saya on the hip, Tamotsu's quiver on the back, Gendo's jitte in the off hand along
  the forearm. Thrown props (arrow, shuriken, Rensei's tanto) are the engine's projectiles: hidden.
- Face to camera (user: "what did you do to her face?"): the textures are projected from the front, so a face seen
  near profile smears. The rig's head yaw is replaced: the face sits 15 deg off the camera axis toward the opponent
  (the chest takes 30 % of that turn, the neck half), and the head pitch is clamped to +-20 deg (no clamp when
  knocked down). Chihaya: 2 deg / 3 deg (FACE_OFF / FACE_PITCH in true3d.py): the back of her ponytail carries
  face-coloured texture in the source model and only stays hidden behind her head when she faces the camera.
- Render (EEVEE): the user's own GLB materials and 4K textures, untouched (no toon ramp, no outline), soft key +
  fill + rim suns and a cool ambient like the user's lineup renders; camera = rig2d.project (same framing as the
  cut-outs). Two passes per frame: outfit (body + clothes + weapons) and base (body + weapons, shown where battle
  damage tears the clothes).
- Smooth animation: every frame of cutout.plan (keys, 24-frame idle, 40-frame walk, 10 eased in-betweens per
  transition) is a pose interpolated in rig space and solved in 3-D (2-bone IK with the body's own limb lengths);
  feet planted by a grounding weight that fades in by foot height (no pop when a jump lands).
- Pack: `python tools/true3d.py pack <id>` -> assets/sprites3d/<id>/ (atlas_N outfit, base_N base, shared layout,
  meta.render = "true3d"); js/sprites.js picks it up unchanged.
- Rebuild one fighter: `python tools/true3d.py build <id>` (~1 min prep..rig, ~5 min render for ~525 frames x 2),
  `python tools/true3d.py pack <id>`; checks: `sheet <id> [--keys a,b]`, `seq <id> 'idle>heavy_w'`,
  `compare <id>` (idle next to the user's lineup figure), `face <id>` (face close-ups next to the lineup face). Work in
  E:\showdown_work\true3d\<id>; `python tools/true3d.py finish` moves it to art/true3d (only when no build runs).

## Animation pass (user: "while it fits etc can you work on animations")
Goal: Samurai Shodown III-style motion on the live True3d fighters. The meshes, clothes, weapons, fit and skinning are unchanged.
The pose bank (`js/showdown-rig.json` poses: parameter vectors for hips, lean, twist, hand goals, weapon angle, feet) and the
IK retarget (`js/fighter-pose.js` `retarget`) are the same as before. A new per-fighter layer decides which pose vector to send each frame:
- `js/anim/animator.js` (`Animator`, one per LiveFighter; its clock advances only when the fighter updates, so hitstop and
  KO slow motion freeze or slow it too):
  * attacks: home -> wind-up with backOut overshoot, a 1-3 frame snap to the strike key (ease-out), follow-through
    10-20 % past the strike over the active frames, a hold (20-30 % of recovery), then an eased recovery to guard. Single-key
    moves (light, kick, cr_light) coil backward first. Rush supers saw between the keys, counters settle into the parry, rising moves
    blend into the air pose.
  * guard: weapon stances + per-fighter flavour (`js/anim/stances.js`). Iai fighters (anyone with a saya) wait with the right
    hand on the hilt. Sachiko carries the tetsubo on her shoulder, Katsuo holds the nodachi in hasso, Tamotsu holds the bow low,
    and Gendo tucks the bo with the jitte forward. Breathing (~2.5 s) and weight shift (~5.5 s) are scaled per body.
  * walk / dash: the gait phase follows the fighter's real x travel. Each foot strides around its stance spot, so a foot on the
    ground stays put in world space (lane factor = sin(model yaw 1.02) * 0.72 * height/1.78). Bob, hip twist, and a run lean on dash.
  * jump: tuck by vertical speed (deepest at the apex), legs extend and arms float on the way down. The landing squash lasts 8 frames.
    Backstep is a backward hop.
  * reactions: the hit amount scales with the hitstun length, with a snap in 2 frames and a decay. Every third hit is a body
    blow (folds forward), and the weapon stays in its guard line. The block recoil scales with blockstun. Stunned fighters sway.
    A knockdown flies back onto the back with legs flailing, bounces, and breathes on the floor. The getup is a roll to a kneel,
    then a rise.
  * victory: per-fighter beat lists (`VICTORY` in stances.js). Iai fighters do chiburi + noto, drawing and resheathing the real
    blade through the animator's `draw` hook. The round intro is a bow that rises into guard.
  * crossfade from the last output pose on every state / move change (2 frames into strikes and hits, 5-6 elsewhere) plus a
    head-lag spring on lean changes.
- Hooks in `js/live-fighter.js` (3 lines): construct the Animator, `this.anim.sample()` replaces `samplePose()` (still the
  fallback), and `anim.draw` overrides the sheath draw blend during victories.
- Verification: lab script (scratchpad `pw/lab.js`: freezes the loop, drives states, shoots fixed-camera sequences; `sheet.py`
  builds contact sheets) and soak.js (all 15 matchups err null).
- Round 2: weapon-specific key edits (`KEYS` in stances.js) over the shared bank keys. Tetsubo gets an overhead smash and
  a flat sweep, the tanto a reverse grip, the kodachi fencing stabs, and the yumi kyudo keys with their own timing (`kyudo()`:
  raise 40 %, draw, 3-frame release, hold, lower). The iai hands target the real hilt: the stow matrix origin from
  weapons/fit.json, converted into retarget's hand space (`hiltHands`). Walk half stride is .5 and dash .62 (it was .3 / .42).
  The intro has no crossfade and its first frame snaps (live-fighter `roundStart`). Lying bodies are ground-snapped
  (live-fighter `groundSnap`: the lowest torso / leg surface goes to y = 0, and the forearms don't count). The lying arms
  rest on the chest, and the getup carries the weapon at 35 deg. The 2x clipping check of the super follow-through,
  lying and getup for all 15 found no gross clipping. Soak: 15 / 15 err null.
- Round 3: weapon guard (`js/anim/weapon-guard.js`).
  * `WeaponGuard` is pose-level and runs after the retarget. It samples the weapon line beyond 17 cm of the grip against the
    floor (y >= 2 cm) and against the torso / leg capsules of the wielder (radius scaled by height and build). On a hit it
    searches small wa / wy changes and re-solves, so both hands stay on the weapon. It remembers last frame's fix.
  * `MeshGuard` is the final safety net on the rendered (smoothed) weapon and saya. It rotates the mesh about the grip by the
    smallest clearing angle.
  * Falls with a negative `fall` pitch the model about its own lateral axis (`model.rotation` order YXZ), so bodies land flat
    on the back.
  * The ground snap uses the target pose. Lying weapons are laid sideways (wa 90 / wy 90), and the getup carry is wa 72.
  * Audit tool: scratchpad `pw/audit.js` plays every move of both fighters and logs the worst floor depth and body depth per
    move. The result is clean for 13 armed fighters, except 3-8 cm grazes during the first frames of an iai draw (Shizue
    lioncharge, Yasurugi crHeavy, Chihaya medium / galerush): the body check starts once the blade is half drawn.
- Round 4:
  * Iai draw path. The animator steers the sword hand along the saya axis (the stow matrix's blade direction, reversed)
    for the first 55 % of startup and the end of recovery (`sayaLine`). live-fighter `drawPath()` points a part-drawn blade
    from the hand through the saya mouth until the tip clears, then blends to the swing. Once fully drawn it stays out
    until the resheathe.
  * Support-hand re-seat. `solveArm` is exported from fighter-pose.js, and after a MeshGuard correction on a two-handed
    weapon the left arm is re-solved onto the corrected support grip (`reseatSupport`).
  * Lying. The model turns to face along the lane (yaw 1.02 -> pi/2), pitches onto its back, then rolls -35 deg about its
    long axis so the chest and face read from the 3/4 camera.
  * Specials. `js/anim/moves.js` (MOVES, keyed by move id) gives each special and super its own wind-up / strike pose
    and base keys. Supers use their own anim instead of the shared super_w / super_s. A 2x gallery of the wind-up and strike
    frames was reviewed for all 15 (scratchpad `pw/sp/*`, sheets `g_*.png`, `gS_A.png`, `gS_B.png`).
  * Audit: every move of all 13 armed fighters is clean (0 flags). Soak: 15 / 15 err null.
- Round 5:
  * Hit reactions: the strength comes from the hitstun length (light < 16, medium < 24, heavy). High or low comes from the
    attacker's move at the moment of the hit (guard 'low' or crouch). A counter hit is inferred when the victim was still
    in an attack's startup; on a heavy hit or knockdown it gives a 360 deg spin-out (`anim.spin`, added to the model yaw in
    live-fighter).
  * The weapon guards now include a head ball. Arm IK swivels an elbow out of the torso capsule (fighter-pose
    `clearElbow`). live-fighter `keepArmsOut` lets an arm take its target pose for a frame when bone smoothing would carry
    the elbow through the torso.
  * Rush supers ease off the multi-hit saw onto the finishing strike. The coil uses `coilEase` (ease-in-out plus
    overshoot) instead of an ease-out that jumped on frame 1. The knockdown crossfade is 4 frames and specials 3.
  * Audit 2 (scratchpad `pw/audit2.js`): every move of all 15 fighters, fists included. Per frame it measures the floor,
    the body, the weapon in the head, forearm / hand in the torso or head, and pops (per-frame jump of head / pelvis over
    9 cm, or hands over 32 cm, in body space). Result: no floor, body or head flags. The remaining arm readings are hands
    deliberately at the chest (throws, kicks, crab guard) and marginal ones on Chihaya's small frame. The remaining pops
    (1.0-2.2x the threshold) are the snap frames of heavy strikes and short-startup uppercuts.
  * Shogen checked as player 2. Full strips were reviewed for the Gendo, Akuro and Mitsue flurry supers.
- Still to do: there are no hair or robe bones, so there is no cloth lag beyond what the thigh weights give. The walk cadence
  is fast at the engine's 2.1-3.1 m/s walk speeds, which planted feet require. The pose bank shares most keys across classes
  (club / bow / blade use sword keys), so specials differ mainly by stance. The fixed fall pivot is at the feet.

## Iteration toward awesome (Samurai Shodown III as the bar; fighter files untouched)
Live log with times: CHANGELOG-live.md. All rounds verified with headless screenshots and the 15-fighter soak (err null).
- Hit feel (js/fx.js, js/game.js): `fx.impact` star flash + white/red cut line + spark fan at the point of contact
  (now on the attacker's side of the body); blue guard stars; blood spray that lands and pools on the floor plus a
  fine mist; sweeping slash trails (an arc shader whose head runs ahead and tail fades) replacing the flat ring;
  heavy hits +6 frames of hitstop, counter hits +4; the struck fighter trembles through the hitstop (render-only
  offset); camera push-in on hits; KO = 26-frame freeze, star, longer slow motion and a camera lean-in on the fallen;
  knockdown landings throw dust and thud.
- Bug fixes: particle colours were converted to linear and written raw by the point shader (blood rendered
  brown-black); effect materials took the stage fog (impacts greyed, projectiles nearly invisible on hazy stages);
  low slash trails cut into the floor; timed effect materials were never disposed.
- CPU (js/ai.js, rewritten): tip-range footsies with held stick decisions, sees attacks after a reaction delay per
  difficulty, guards high/low per move, anti-airs, punishes whiffs and blocked heavies, zones on cooldowns, cancels
  connected pokes into specials, throws a turtle, waits out knockdowns for a meaty, spends Rage on openings, rare
  jump-ins. Master CPU: jumps ~6/min -> ~1-2/min, guards ~3x as often, throws used.
- Controls (js/input.js, js/fighter.js, js/game.js): lenient motions (1236 / 2369 quarter circles, 6-2-3 / 6-1-3 DP,
  down-down from diagonals, 24-frame window); a slash that touched (hit or guard) cancels into a special or the
  super; buttons pressed during hitstop / super freeze / KO slow motion are buffered instead of lost; buffer 8 frames.
- Round flow + HUD (js/ui.js, css/style.css, js/main.js): winner's portrait and quote box during the victory pose
  (voice line), Perfect call, Final Round call at 1-1, slanted super cut-in band above a camera that keeps the whole
  fighter in view, KO call lifted off the bodies, red damage bar holds then drains, last-10-seconds clock, the HUD
  writes the DOM only when a value changes; colour swatches in character select.
- Audio (js/audio.js): bus compressor for effects + voices; music ducks under super flashes and KOs.
- Performance: 60 fps steady in a live match (median 16.7 ms, p95 16.8 ms; ~175 draw calls, ~1.06 M triangles).
- Painted stages (js/backdrop.js): the fight camera (VIEW 2.0) sees past the painting's bottom edge, and the edge
  mirroring put upside-down temples / torii under the fighters on every stage. Floor in front of the painting now
  folds the painted front floor band in world metres (columns kept straight) and darkens toward the viewer as a
  stage apron; above the painting the top rows blur into sky. Stair-step tearing came from 8-bit depth maps (far
  scenery on 1-3 levels): depth is re-smoothed at load (edge-preserving blur, half-float texture) and depth beyond
  15 m is folded toward one far layer (DF / KC). All 10 stages checked (scratchpad stages.js).
- Projectiles: halo + motion streak on every projectile (also the user's thrown weapon props, added in game.js, the
  props themselves untouched), normal-blend auras with an additive core so they keep their colour on bright stages,
  wave / tide crest spray and foam lip, quake rocks, powder clouds.
- CPU game plans from the weapon and kit (keepaway / rushdown / power / duelist); supers only on openings with a
  25-40 s cooldown (0-4 per match for both fighters, was 4-10); a CPU behind on life late in the round presses.
- Training Dojo: input history and frame-data overlay (startup / active / recovery, advantage on block and hit,
  damage, combo); URL `training=1`.
- Composition: LENS_SHIFT (js/game.js) = a camera view offset of 19% of the screen height downward, so feet sit at
  ~78-80% of the screen like SS3 while VIEW 2.0 keeps the fighter size; cleared in Match.dispose. Per-stage
  front-floor offset APRON in js/backdrop.js (Mountain Monastery starts its fill behind the painted ledge).
- Menus with the live 3D fighters: js/showcase.js (stand-in game state + LiveFighter, small asset cache, per-screen
  camera FRAME with lens shift) drives the title pair, character-select previews (outfit + colour), the VS intro
  poses (reusing the match's loaded assets when not cached) and Arcade's final-opponent and ending cards
  (App.card / bossIntro / ending in js/main.js). Sky above the paintings: blur that grows with height into the
  average of the top 8%.
- Round flow: hanko round stamp, ink brush wipe between rounds, combo counter, First Strike / Reversal / Counter Hit
  call-outs (js/game.js, js/ui.js). Select screen: fighters placed from the panels' layout (Showcase.setTarget) with a
  portrait key + fill light; stage select hides them.
- demo.html: attract tour driven through the iframe (RokuganShowdown.app + synthetic key events); `?quick` for short
  matches. Checked headless twice through (scratchpad pw/tour.js), no console errors.

## Face and body match (user: "the in-game faces and bodies no longer match their originals")

Compared every fighter with the originals in art/True3d. The comparison harness is in the scratchpad: pw/cmp.js for
the raw GLB and the in-game fighter under the same camera and lights, pw/fmrun.js for head metrics, pw/motion.js
for idle, heavy, hit, and super, and pw/matexp.js for material variants. Running with PRE=1 serves the previous code
for a before/after comparison.

- Geometry was already faithful. In bind pose the in-game body equals the GLB, with silhouette IoU 0.996-1.0. The
  only difference is 0-1,243 fused contact faces that live-skin hides. Heights equal HEIGHTS.md (rig height = mesh
  top, 1.62-1.88 m, no extra scale). Skull vertices are 100% on the head bone and rigid, with 0 mm residual.
- Material: the base GLBs leave glTF metallicFactor unset, so it defaults to 1. Skin rendered as dark tinted metal,
  lit almost only by the 0.47 emissive fill. Faces were 15-28 luma below the original texture (mean RGB difference
  15-28). In js/live-fighter.js the base body now uses metalness 0 and a 0.6 fill. Faces now sit within 0-6 luma of
  the original, and the RGB difference fell to 6-13. Outfits are unchanged. On night stages the skin stays below the
  texture's brightness, so it does not glow.
- Head pose: the head inherited all of the torso's lean, tilt, and twist. In idle the faces looked 3-11 degrees
  down, rolled 3-10 degrees, and turned 57-72 degrees away from the camera. retarget (js/fighter-pose.js) now takes
  back up to 16 degrees (70%) of the torso turn from the head. It holds the head toward the rest-upright direction,
  turned 10 degrees toward the camera. The animator sets p.gaze, which fades this hold out for hitstun, stun,
  knockdown, down, getup, ko, and win. In idle the faces now look -1 to -4 degrees, with a roll of 1-3 degrees,
  turned 46-51 degrees from the camera.
- Lower face: the jaw and chin are skinned between the neck and head bones. Any neck-to-head turn sheared them.
  This measured 1-12 mm p95 before the gaze change and 11-21 mm with the gaze hold and a 50/50 neck. The neck now
  takes the whole head turn (neckQ = headQ), so the bend is at the neck base. Chin and jaw residuals are now
  0-1.5 mm p95 in idle, heavy, hit, and super for all 15.
- Soak: 15/15 with err null.
- Left as is:
  - Player 2 is drawn mirrored (root scale.x = -1). Asymmetric hair, tattoos, and scars appear flipped on the
    right-hand fighter.
  - Chihaya's and some others' original meshes carry texture seams and cracks on the face. These are in the source
    art and match the GLB exactly.
  - For a smoother neck, the head weight ramp in live-skin.js could start below the chin. That would put the neck
    bend in skin that the head does not cover.

## Clothing fit pass (user: "the clothing fits especially"; 2026-11-30)

Scope: garment fit on all 29 fighter/outfit combinations; art/True3d untouched (no corrected mesh copies were needed,
so art/True3d_fit/ was not created). Code: js/live-skin.js and the new js/fit/mesh-graph.js (welded topology,
neighbour lists, weight smoothing, spatial hash, outward normals).

- Body arm surfaces: the old fixed-distance arm test left the upper arms of the broad builds (Sachiko, Shogen, Katsuo
  ...) on the chest bone, so the arm stretched into slabs and needles. Arms are now found from the surface around the
  shoulder-elbow-wrist-grip chain (radius measured per arm segment, normals facing away from the chain), weights are
  smoothed over the welded mesh, and rest-pose contacts that the generator fused (fingertips on the thighs, inner arms
  on the chest, inner thighs) are cut: no weight flows across them and the fused faces are hidden. The rest shape is
  unchanged (bind-pose render identical to the original) and the head and neck keep their authored weights (face
  close-ups identical). `BODY_REWEIGHT` in live-skin.js switches back to the old body weights.
- Close garments copy the weights of the body under them, RPG-style ("transfer sleeve weights from the underlying
  forearm"): sleeves, cuffs and forearm wraps from their own arm, footwear and leggings from their own leg, torso
  cloth from the torso within 6 cm. Collars take the neck only lightly and never the head's turn. All cloth weights
  are smoothed (no tearing seams).
- Rest clearance (after the RPG wardrobe's shape_clearance): garment vertices the skin passes through at load are lifted
  to 4 mm outside it along the body normal, eased over the neighbouring cloth. Plates are never moved.
- Loose cloth anchored at the belt with a gradual falloff (RPG rule): skirts, hakama yokes, robes, over-robes and
  aprons ride front/back panel bones per side plus a centre panel that follows the furthest leg (no V split), driven
  every frame from the thigh swing; below the knee the hems hang back toward the vertical, the back hem following a
  trailing calf. Divided hakama legs (Kabuki) follow their own legs.
- Armour skirt plates stay rigid per plate but hinge at the waist on driven kusazuri bones (front/back x side, hinge
  read from the plates at load) so kicks no longer pass through them; they still break off in burst().
- Harness (scratchpad pw/fit.js + fitlib.js + batch.sh + vis.py): 9 poses (idle, guard, two walk phases, jump, kick,
  heavy, super, knockdown) x 4 views (front, 3/4, side, back), body / garment / assembled / poke-overlay / bone-colour
  modes, and two metrics: covered body vertices outside the nearest garment surface (geometric %), and the red
  poke-overlay pixels that are actually visible (depth-tested).
- Result over all 29 combinations: visible body-through-cloth pixels 567,977 -> 340,332 (-40%); mean geometric pokes
  22.2% -> 19.5% of covered body vertices; rest-pose pokes down on 27 of 29. Biggest gains: Natsuko 22.1k -> 7.7k,
  Miko 22.4k -> 7.8k, Shogen 17.6k -> 5.9k, Rensei 47.0k -> 16.7k, Akuro 31.1k -> 12.1k, Gendo 29.0k -> 13.0k,
  Haruki 29.1k -> 11.9k. Soak 15/15 err null.
- Left: Sayo's puffed top still meets the skin on the upper arms and back (visible 23.7k -> 25.7k, rest pokes down),
  Kabuki 34.7k -> 28.4k (mostly sandal straps and neck), the Mitsue costumes improve only 5-20% (their remaining
  hits are cuffs at the wrist and the collar line, largely metric false positives). Sandal straps, hair over collars
  and skin just above an open collar count as pokes in the metric but are not clipping. Sode (shoulder plates) still
  ride the upper arm fully, so they stand up when an arm is raised overhead.
