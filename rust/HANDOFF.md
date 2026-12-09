# Rust port — handoff

Updated 2026-12-08 04:35, branch `Qwen-4-test`, HEAD `accd9ab` (U3b).

**Release plan (ADR-011):** no interim release. The next GitHub release is the
ADR-004 cutover. The checked list is in MAP.md ("Cutover checklist").

## State

The **simulation core is complete**: U1 (Match/Fighter/input/training/dummy) and
U2 (the CPU opponent, `crates/sim/src/ai.rs`). A CPU-vs-CPU match runs headless
from constructor to match end, bit-exact against the JS game.

- `cargo test --workspace` (run from `rust/`, cargo at `~/.cargo/bin`): 113/113, 0 warnings.
- Strongest gate: `ai_soak_matches_oracle`: 30 full CPU-vs-CPU matches,
  194k frames, hashed every frame, checked every 50 frames.

## Workflow per unit

1. Node probe `rust/tools/probe_*.mjs` runs the real `js/` code and writes JSONL vectors to `crates/sim/tests/`.
2. Port the code, then write a parity gate in `crates/sim/tests/*_parity.rs`.
3. Write a scratch Python re-derivation (`verify_*.py`, not committed) plus a negative control.
4. Append a `CHANGELOG-live.md` entry. The file must stay pure CRLF, so append in Python with byte asserts.
5. Commit with explicit paths. Never stage `rust/target/`, because there is no .gitignore.


## State (2026-12-09 ~06:30)

`cargo test --workspace`: 265 passed / 0 failed / 2 ignored (GPU-only) / 0 warnings.
All pushed on `Qwen-4-test`; HEAD `57d5ded`.

Landed this session: U2 AI (`6021482`), U3b tracks (`accd9ab`), Mixamo 65-bone rigs
(`6ead15e`), U3c scene crate (`369c9d1`), ADR-012 + addendum (`a9dc5b1`, `b905259`),
U3 anim runtime + U4 renderer + U5 audio + U6 input (`8c2b3e7`, `a4ab74e`),
Tomb of Iuchiban stage (`497855b`), U4 polish wave (`7ec69d8`), U7 UI (`850e8a1`),
U8 stubs (`57d5ded`).

In flight (two agents): crates/app = game loop + modes (playable exe, ADR-004 bar);
crates/story = story mode per rust/docs/story-mode/ + rust/MAP-u8-story.md
(Traveler crossover, Iuchiban the Heartless boss).

Remaining after U8: cutover prep (settings/saves polish, Windows x64 packaging,
CI matrix Win/macOS/Linux, QA tools per ADR-003), then the GitHub release with a
binary asset. JS v0.91.2 stays as-is; js/ is reference only (ADR-012).

Known open items:
- Audio has had no ears pass (structural checks only) — needs listening on the dev box.
- Renderer: grounding verified at showcase positions only; lane probes still find gaps
  away from spawns on some dioramas; shrine interior reads as a blank plane in one shot.
- Wardrobe picks emit outfit IDs but do not equip/preview meshes (U8/app owns equipping).
- 23 orphan .ogg files in assets/sfx unreferenced by sfx.json — content question.
- Motion-pack clips still name old body sha256; roster-receipt keeps previous_glb_sha256
  for compatibility.

## Workflow (unchanged)

Per unit: implement -> `cargo test --workspace` from rust/ (log to file, check EXIT +
warning count) -> append CHANGELOG-live.md through Python with CRLF-purity asserts
(currently 70 CRLF lines) -> commit explicit paths (never `git add -A`; rust/target is
gitignored now) -> push with GIT_TERMINAL_PROMPT=0. Subagents never commit; the parent
reviews and commits. Do not pin subagents to Opus (`option: deep`) — the user is out of
Anthropic tokens; default route only.
