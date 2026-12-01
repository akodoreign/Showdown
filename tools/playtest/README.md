Headless playtests with system Chrome (`npm i playwright-core` in any folder, then run with NODE_PATH or copy there).
- `node soak.js`  — every fighter vs the next, CPU vs CPU at Master, frames stepped synchronously; reports errors,
  hits, supers and which specials were used. Needs the game served on http://127.0.0.1:8765.
- `node shot.js <url> <prefix> '<steps json>'` — screenshots + key presses + page evals.
- `node atlas-fighters.js <game-url> [screenshot-directory]` picks Hida on select, loads her into a match,
  compares lighting pixels inside and outside both fighters, and checks landed/blocked strikes and the covered base layer.
- `node atlas-tour.js <game-url>` follows `demo.html?quick` through the first select, CPU bout, results and
  dojo. It checks that the fighters chosen by the tour are the ones actually rendered.
- `node atlas-grounding.js <game-url>` checks jumps and aerial strikes on both facings, including the
  landing pose, hitstop and immediate ground attack, then checks floor contact during knockdown and recovery.
- `node --test locomotion.mjs` checks dash braking and backstep landing on both facings without a browser.
- `node --test rush-motion.mjs` checks two-hit and flurry rushes, late contact, and repeated renders during hitstop.
- `node --test counter-motion.mjs` checks counter stance entry, expiry, and reversal recovery.
- `node --test weapon-motion.mjs` checks grounded hand and weapon strikes against the actual fighter atlases.
- `node --test roster-motion.mjs` checks idle timing, standing and low guard contact, and move pose
  coverage across every playable 3D atlas, plus the select-only Rensei idle pose.
- `node --test knockdown-motion.mjs` checks grounded and aerial falls, KO, and the complete wake-up timing.

`node wardrobe.js <output-dir> <game-url> [actor[:costume] ...]` clicks a real outfit menu and runs the fitted looks in armed matches. Each card shows intact/torn/shredded/wraps in idle, walk, heavy and rear kick; the bottom row adds guard, rear crouch, airborne side and overhead windup. Three large hits, block/light/duplicate rejection, carry across round one, and the round-two deadline are checked. The Mitsue/Miko focused checks also exercise KO, rematch reset and an isolated opaque-wrap material pass. `visibleOpaqueWrapPixels` counts visible wrap-material pixels in each 225×256 cell, in row-major order; it is **not** a cloth collision test. The Mitsue reference-heavy images are separate, controlled posed comparisons of the installed actor; they are not substituted for the real fight cards.

Pass `--arena-bout` instead of outfit filters to capture Mitsue versus Miko, both players together with the normal arena camera and HUD at each stage. These four screenshots follow actual in-range heavy inputs; this mode does not overwrite the roster report.

`python review_wardrobe.py <output-dir> [--source <original mitsue-tailored-v41 directory>] [--previous-miko <earlier live Miko card>]` checks all 41 rows and the recorded body/scale/rig/pose/garment/fabric/runtime SHA-256s against the working tree. It generates roster, field and special lineups, matched-pose Mitsue comparisons and silhouette spans, and optionally a before/after of Miko's rear kick. Use an HTTP server serving this same checkout.
- `node desktop.js "<extracted Rokugan Showdown.exe>" <commit SHA>` launches the Rust/WebView2 game with temporary
  profiles and checks the offline default sprites, live wardrobe match and demo. See `desktop/README.md`.
