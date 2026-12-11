# Fight presentation parity: previews first, then fixes

From Claude Code, 2026-12-10, after the user watched a native fight (Natsuko vs Mitsue). Their verdict: fighters
"just standing in place but moving all around the screen, no outfits or weapons, no function to keep them facing each
other", and hits that land with no movement. **The bar (user): at least the JS game's quality, including all
animations; upgrades are the aim.**

## Why it happened

The port has been verified by tests and one end-of-match smoke PNG. Tests prove systems work; they cannot show that
a fight *looks* right. The JS game got its look by building against **live previews of every animation** (user), plus
a browser playtest suite (`tools/playtest/`: `true3d_fighters.py` checks both facings, animated vertices and weapon
attachment for all 15 fighters; `shot.js` takes scripted screenshots; motion tests cover locomotion, rushes, counters,
weapon strikes, knockdown and wake-up, and roster-wide move-pose coverage). The Rust port needs the same eyes.

## 1. Previews (build these first)

**a. JS reference gallery (sol).** Serve the JS game (`tools/serve.py`, port 8765) and drive it headless
(`tools/playtest/shot.js` / playwright with system Chrome, as the existing playtests do). For every fighter capture, on
both facings: idle, walk forward/back, dash, backstep, crouch, jump, each normal (light/heavy, standing/crouching/air),
each special, the super, block (high/low), hit reactions (light/heavy/air), knockdown + wake-up, throw (both sides),
intro, win pose, KO. Save short frame strips (6–12 frames per clip) under `rust/docs/parity/js/<fighter>/<clip>.png`
plus an index. This is the answer key.

**b. Rust preview mode (astra).** A CLI mode in the app, like `--preview <fighter> <clip> --facing left|right
--frames N --png-dir DIR`, that stages one fighter (and an opponent dummy for hits/throws) on a plain or painted stage
and renders the same clips as frame strips with the fight camera. Plus `--preview-all` for the full roster x clip grid.
Same names and framing as the JS gallery so they line up side by side.

**c. Side-by-side sheets + checklist (sol).** A script that pairs `js/<fighter>/<clip>.png` with the Rust strip into
one comparison sheet per fighter, and generates `rust/docs/parity/CHECKLIST.md`: every JS clip, where it plays,
status (missing / wrong / ok / better). Review the sheets with vision_analyze; the checklist drives the delegate queue.

## 2. Foundations to fix, in order (each verified against the sheets)

1. **Facing.** Fighters must always square up side-on and turn around when they cross over (with a short turn
   animation like JS). Now: `render/src/assets.rs` `STANDING_MODEL_YAW = 1.02` (from js/live-fighter.js
   `lerp(1.02, PI/2, lie)`) plus the facing<0 x-mirror leaves both turned three-quarters toward the camera on the
   Mixamo rigs. Find the yaw that squares them up (check JS's on-screen result, not just its constant), and confirm the
   motion root yaw doesn't double-turn.
2. **Locomotion.** No sliding: walk forward/back, dash, backstep and jump play cycles matched to actual movement speed
   (foot plant), as JS does (`tools/playtest/locomotion.mjs`, `back-walk-native.mjs`).
3. **Attacks and reactions.** Every normal, special and super plays its full clip through startup, active and
   recovery, with real limb travel; every hit plays a visible reaction on the defender (light/heavy/air), and blocks
   a block pose. Map the move phases to clips per JS (`rush-motion.mjs`, `counter-motion.mjs`, `roster-motion.mjs`).
4. **Weapons.** Attach each fighter's weapon to the hand (and sheath/back when idle where JS does), including disarm
   (`weapon-motion.mjs`, `true3d_fighters.py`).
5. **Outfits by default.** The wardrobe exists (7462007): equip each fighter's default outfit in fights and story.
6. **Knockdown and wake-up** timing and floor contact (`knockdown-motion.mjs`).
7. **CPU rhythm:** the AI shouldn't stand idle for long; compare approach/attack frequency with the JS AI (`soak.js`).

Smaller items from the same recording: the K.O. banner's dark band greys the fighter behind it; Mitsue renders flat
white (texture fallback?); bodies interpenetrate at close range (pushboxes); hide the cursor in fights.

## 4. Menus and UI parity (user: "the whole menu was great looking in the JS version; this one is a brown screen with buttons")

Same method: the JS screens are the answer key. Add to the JS gallery (1a) a capture of every screen in its normal and
hover/selected states: title/attract, main menu, mode select, **character select** (portraits, clan mon, the animated
3D fighter preview, names and titles), stage select (painted thumbnails), VS screen, loading, HUD (bars, rage, timer,
combo counter, round and K.O. banners), pause, options, wardrobe, training overlay, results and win quote, story scene
presenter. Then match them in egui (`crates/ui`):
- **Look:** the JS CSS (`css/`, `index.html`) is the spec: colours, fonts (the bundled Shippori font), panels, borders,
  spacing, transitions. Port its styles into a real theme: textured or painted panels and backgrounds (the painted
  stages blurred or darkened behind menus work well), not flat fills.
- **Life:** the animated fighter on character select (render the idle via the same preview path as 1b), hover and
  select animations, screen transitions, menu sounds (`assets/sfx`).
- Each screen goes on the checklist (`CHECKLIST.md`, a "UI" section) with its JS vs Rust sheet; vision-review before
  committing. Upgrades welcome after parity.

## 3. Process (until the fight matches JS)

- Pause new story/stage features; the fight presentation is the priority.
- Every fight-presentation change ships with its comparison sheet; vision-review it before committing.
- Upgrades over JS are welcome *after* parity on that clip (better blending, more frames, root motion polish).

## Who does what (user, 2026-12-10)

Qwen's own tokens are unlimited (local), so **Qwen runs the preview-and-compare loop continuously itself**: render
Rust previews, refresh the JS-vs-Rust sheets, vision-review them, update CHECKLIST.md, and turn each gap into a precise
brief for sol/astra. After every delegate fix, re-render and compare again before committing. Delegates build; Qwen
watches, compares and steers.
