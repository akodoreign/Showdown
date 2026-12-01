Headless playtests with system Chrome (`npm i playwright-core` in any folder, then run with NODE_PATH or copy there).
- `node soak.js`  — every fighter vs the next, CPU vs CPU at Master, frames stepped synchronously; reports errors,
  hits, supers and which specials were used. Needs the game served on http://127.0.0.1:8765.
- `node shot.js <url> <prefix> '<steps json>'` — screenshots + key presses + page evals.
