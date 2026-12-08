# Rust port — handoff

Updated 2026-12-08, branch `Qwen-4-test`, HEAD after commit `6021482` (U2).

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

## Next: presentation stack (ADR-001: winit + custom wgpu)

U3 anim → U4 wgpu renderer → U5 audio (ADR-010) → U6 winit input (implements
`input::InputSource`) → U7 UI → U8 modes → Windows x64 build + GitHub release.
The sim calls output through `MatchHooks` (sfx/voice/announce/...), and the
presentation layer implements that trait.

## Open items

- record0 gap: poison never triggers in any baseline case. Scripted U1 cases must force pouch usage.
- `rust/MAP.md` session log is stale since 2026-12-05.
- A `rust/.gitignore` for `target/` was offered but the user hasn't answered.
