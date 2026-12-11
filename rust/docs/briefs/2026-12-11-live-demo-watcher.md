# Live demo window with auto-rebuild (dev tool)

From Claude Code, 2026-12-11, at the user's request. During the JS work, a demo window stayed up and cycled through
things to look at; every time a change or fix landed, it shut down and came back up with the new version. The user
and the lead could just glance at it. The Rust port needs the same. Good sol brief (or two: the tour and the watcher).

## 1. `--tour` launch and a showcase cycle (crates/app)

The native attract tour exists (`5e629fb`, `game/tour.rs`) but only starts after the menu idles and only plays
AI-vs-AI bouts. Add:

- **`--tour`** CLI flag: open the window straight into the tour (no menu idle wait), looping forever until closed.
- **A showcase cycle** that rotates through, with a small caption naming each segment:
  1. a short CPU-vs-CPU bout on a painted stage (as now), rotating fighters and stages;
  2. a **move gallery** segment: one fighter, then the next, playing a set of clips side by side with an opponent
     dummy (idle, walk, dash, backstep, a light, a heavy, a special, the super, a block, a hit reaction, knockdown and
     get-up), reusing the `--preview` clip ids;
  3. a **menu** segment: title, character select (animated fighter), stage select, VS screen;
  4. a **story** segment: one match talk or prologue through the in-engine scene player;
  5. a **set-piece** glance: the Unicorn Steppe (Persimmon, Wan cards) and the Tomb gauntlet.
- **Spotlight first:** if `rust/tour-spotlight.json` exists (e.g. `{"fighter":"mitsue","clips":["stHeavy","crHeavy"],
  "stage":"scorpion_rooftops","note":"Mitsue tanto read restored"}`), the tour opens with that segment and its note.
  Whoever lands a visual fix writes the spotlight, so the next relaunch shows exactly what changed.
- **Corner overlay:** build commit (short sha and subject) and the time it was built, so the viewer knows which version
  they're looking at.
- Deterministic (seeded), skippable segments (a key moves to the next), no audio by default (`--no-audio`-style flag
  to enable sound).

## 2. The watcher (rust/tools/live_demo.py)

A small script the user (or the lead) leaves running:

- Polls for change every ~20 s: the git HEAD of the working branch, plus `rust/tour-spotlight.json`.
- On a new commit: `cargo build --release -p rokugan-app` with **low priority and `-j 2`** (the machine is shared with
  the local LLM; RAM is tight, so keep the build light). On success, close the running demo and relaunch
  `rokugan-app.exe --tour`. On failure, **keep the old demo running** and print the error summary (and show it in the
  tour overlay as "build failed at <sha>" if easy).
- Debounce: wait until HEAD has been stable ~60 s before building, so a burst of commits builds once.
- Optional: on each relaunch, save a few screenshots of the spotlight segment into `rust/docs/parity/live/<sha>/`, so
  there's a visual trail the lead can vision-review.
- Windows-friendly (`python rust/tools/live_demo.py`), one window, no console spam; a `--once` flag for testing.

## Acceptance

- `rokugan-app.exe --tour` loops through all five segments with captions and the build overlay.
- With the watcher running, a commit that changes a clip relaunches the demo within a couple of minutes, opening on the
  spotlight.
- A broken build leaves the previous demo up.
- README section in `rust/crates/app/README.md` (or ui/README) with the two commands.

## Integration constraints from the lead (added 2026-12-11, keep below this line's spec intact)

- **File boundaries while wave-10/11 merges are in flight.** Lane A (`--tour`) edits `rust/crates/app/**` ONLY, preferring NEW modules (extend `game/tour.rs`, a `tour` CLI seam); any necessary edit to hot files shared with the landing kit-mount/ponytail patches (`runtime.rs`, `game.rs`, `headless.rs`) must be minimal and declared in the HANDOFF. No edits to `anim/**`, `held_prop/**`, render shaders or sim. Lane B (watcher) owns `rust/tools/live_demo.py` plus its README section ONLY — zero app-crate edits; it codes against the `--tour` CLI contract without needing Lane A merged.
- **Lanes verify CPU-only.** Tour: segment-scheduler determinism (seeded), spotlight parse + missing/malformed fallback, overlay isolation proving ordinary fight/HUD paths stay byte-identical. Watcher: pure functions (commit-detect/debounce decision, fail-keeps-old-demo) exercised via `--once`/dry behavior without launching a window or GPU. Live-window acceptance rides the human-gate session as a documented checklist — lanes never run GPU/window/`--preview`.
- **Standard deliverables:** `patch.diff` + `patch.diff.sha256` + `HANDOFF.md` + `prediction.txt` to the lane scratch dirs (`showdown-tour-showcase/`, `showdown-demo-watcher/`); baseline 519/0/6/0 · 68 at pin `eabac2f` plus the lane's exact stated delta; no commits, pushes, or live-tree edits.
- **Standing rule (permanent, beyond this brief):** whenever a visual fix lands on `Qwen-4-test`, its commit — or an immediate follow-up by the lead — updates `rust/tour-spotlight.json` so the next relaunch opens on what just changed.
