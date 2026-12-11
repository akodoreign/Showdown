# DECISIONS — Rokugan Showdown → Rust (rust-anything whole-app port)

Source of truth for the port. Numbered in order, never renumbered; a changed
decision gets a new superseding ADR. Format per the rust-anything whole-app skill.

## ADR-001: Native Rust app on a custom wgpu stack
Status: accepted (2026-12-05) — user round 1 Q1
Context: The game is a browser app (index.html + ES modules + Three.js) hosted
today by the WebView2 launcher in `desktop/`. "Whole engine in Rust" means no JS
at runtime. Analyzer fit for `three` is unknown — there is no Rust crate for it;
it is the thing being replaced, not bridged.
Decision: The lifted app is a native desktop application: winit windowing,
custom wgpu renderer, Rust simulation/animation/audio/UI. No WebView, no JS, no
V8 at runtime. The existing `desktop/` launcher keeps hosting the JS game for the
v0.91.x line until cutover (ADR-004).
Consequences: The renderer, skinning, material/lighting pipeline, UI, and audio
graph are all written (or crate-assembled) in Rust. Three.js semantic traps
(sRGB/tone mapping, PBR model, UTF-16 strings, insertion-ordered maps, JS number
formatting) become Rust implementation concerns tracked in rust/research/.

## ADR-002: Equivalence bar — sim parity + approved-look visuals
Status: accepted (2026-12-05) — user round 1 Q2
Context: GPU output can never be byte-identical across APIs; the match simulation
can be, once the engine is deterministic (ADR-007). The camera framing (VIEW=2.0,
fighters at half size, feet ~82%) and approved art direction are user-locked.
Decision: Per unit, parity = identical simulation state after N frames with a
seeded RNG (float tolerance 1e-9 on record/replay), verified by rust-anything
diff/gate. Visual parity = the approved look preserved (camera framing locked;
per-wave screenshot comparisons against the JS game). Engine upgrades are
authorized mid-port (user 2026-12-05: "don't hesitate to update and upgrade the
engine while you convert it") — improvements land after a unit's parity gate
passes, never as a way to dodge it.
Consequences: Determinism work precedes recording. Visual review is per wave,
not per frame. Upgrades are tracked as their own units/notes in MAP.md.

## ADR-003: Scope — the whole repo, QA tools included
Status: accepted (2026-12-05) — user round 1 Q3 (user chose beyond recommendation)
Context: Analyzer: 104 units — 47 ready, 4 caution, 53 blocked (all
`tools/playtest/*.mjs` QA scripts, blocked on dynamic code: eval / new Function /
computed imports), `vendor/` Three.js 31k lines.
Decision: Port scope = game engine + assets + audio + UI, AND the 53 QA tools
reworked in Rust. Blocked units follow the kit rule: research the blocker first,
then port them together with the piece that uses them (dynamic-code parts become
explicit registries or Rust-side dispatch). `vendor/` (three, jsm loaders/utils)
is REPLACED by Rust crates, not ported unit-by-unit. The 121 hidden test
dependency files stay hidden.
Consequences: QA tooling parity matters for future regression work; the blocked
list is work, not exclusion. Vendor replacement is tracked as research topics,
not units.

## ADR-004: Cutover at the first fully-playable Rust milestone
Status: accepted (2026-12-05) — user round 1 Q4 (user chose beyond recommendation)
Context: Kit default is lift-only-at-zero-fallback; the JS game keeps shipping
(v0.91.2 release untouched) meanwhile.
Decision: The cutover point is the first fully-playable Rust app — every shipped
feature working (roster, outfits, stages, arcade, versus, training, options,
attract tour). At that milestone the Rust app becomes the shipping game; the JS
game remains the parity oracle and reference. The kit lift cleanup (remove
fallbacks/kill switches, flatten crates, app_cases in CI) follows as hardening,
not as the cutover gate. Per-wave checkpoint reports continue (ADR-008).
Consequences: "Fully playable" is the acceptance bar at cutover; partial-feature
Rust builds are dev milestones only. The v0.91.2 GitHub release stays as is;
the next release ships the Rust app.

## ADR-005: Cross-platform from day one
Status: accepted (2026-12-05) — user round 1 Q5 (user chose beyond recommendation)
Context: winit/wgpu are portable; the current release is Windows-only x64 and all
local development/testing happens on Windows 11.
Decision: Windows x64, macOS, and Linux are all targets from day one: portable
code only (no Windows-only assumptions in engine crates; platform layering behind
traits), Windows is the primary dev/test platform. Cross-build verification
(CI matrix or local cross toolchains) lands before cutover; it does not block
engine work.
Consequences: Input mapping, filesystem paths, audio backends, and windowing go
through portable crate APIs. A GitHub Actions matrix (or equivalent) is a
cutover-prep unit in MAP.md.

## ADR-006: Fresh saves; same settings semantics
Status: accepted (2026-12-05) — standing default, stated for the record
Context: Browser settings live in localStorage (`rs_audio`, `rs_settings`,
`rs_diff`, `rs_keys`, `rs_pad`, `rs_padowner`); a native app cannot read them.
Decision: The Rust app starts with fresh saves/settings; the options UI and key
semantics stay identical; on-disk config = JSON under the platform appdata dir
(`%LOCALAPPDATA%\Rokugan Showdown` on Windows), replacing the WebView2 profile
path convention.
Consequences: No save migration tooling. localStorage keys remain authoritative
for the JS game until cutover.

## ADR-007: Determinism first — seeded PRNG is engine unit #0
Status: accepted (2026-12-05) — prerequisite implied by ADR-002 + kit method
Context: rust-anything record/replay requires the original to be reproducible.
The JS engine draws on Math.random at 22+ sites (ai.js 16 incl. per-match AI
style, game.js evade/variant/pushback/quotes/puffs/shake). This was already List
#4 item L4-4 (replay system, user-approved: "sure you got unlimited time").
Decision: Before recording, the JS game gets a seeded PRNG (mulberry32, new
`js/rng.js`) replacing gameplay-affecting Math.random sites; cosmetic sites
(particles/shake/quotes) may stay random or be seeded — recorded cases normalize
cosmetic noise. Behavior distribution is unchanged; replays become possible.
Consequences: L4-4 merges into the port as unit #0 (JS side). The Rust engine is
born deterministic (no Math.random equivalent; explicit seeded Rng handles).

## ADR-008: Checkpoint cadence — report per wave, HANDOFF per session
Status: accepted (2026-12-05) — kit default kept alongside ADR-004
Context: Kit default stops for user go-ahead after each wave; the user set the
cutover milestone (ADR-004) and works autonomously ("im just going to let you
run").
Decision: Report at each wave completion (units done, gate + diff results,
fallback rate, what is left); write `rust/HANDOFF.md` at session end. Plan and
first-unit approval (kit step 1) happened via round-1/round-2 grilling; no
further per-wave approval pauses unless a decision changes.
Consequences: Work continues across waves without blocking; surprises surface at
checkpoints and in HANDOFF.md.

## ADR-009: Prefer upgrade over keep when the conversion offers a choice
Status: accepted (2026-12-05) — user steering: "if given a choice update and
upgrade rather than keep"
Context: The port could drift into pure transliteration. Engine upgrades were
already authorized mid-port (user, 2026-12-05); this sets the standing tie-break.
Decision: Wherever a conversion decision offers a keep-as-is option and an
improve option that does not violate ADR-002 locks (sim-parity gate, camera
framing VIEW=2.0 / feet ~82%, approved art direction) or the ADR-004 cutover bar,
choose the upgrade: better crates, cleaner Rust structure after the gate passes,
renderer/material/lighting quality work, better tooling and tests.
Consequences: The kit's "faithful first, idiomatic after" is not optional polish —
improvement is the expected outcome wherever a real choice exists. A unit is done
when its parity gate passes (kit rule); upgrades land after the gate, never as a
way to dodge it. Player-facing behavior changes beyond quality/visual improvement
still need user sign-off (they would break ADR-002 sim parity by definition).

## ADR-010: U5 player-facing sound upgrades approved (post-gate)
Status: accepted (2026-12-05) — user: "U5 player facing sounds upgrade approved"
Context: rust/research/audio-rust.md flagged player-facing sound decisions that
would change what players hear versus the JS game: routing music through the
compressor bus, normalizing the sfx delay factor (the 0.6 value), and the
compressor knee gap. ADR-009 requires user sign-off for player-facing changes.
Decision: The user approved these upgrades. They are output-only — audio never
feeds simulation state, and the U5 parity gate is behavioral (no sim-state
feedback), so ADR-002 sim parity is unaffected. Recordings and the harness stay
verbatim; the upgrades land only after U5's gate passes.
Consequences: No further sign-off needed for the three items above. Any future
player-facing change that DOES feed back into simulation still requires sign-off.

## ADR-011: No interim Rust release — the next release IS the ADR-004 cutover
Status: accepted (2026-12-08) — user: "make a list check it twice, then work
through whats left on it and get a rust based release out", then chose "Full
ADR-004 cutover only … before any release — multi-session" over a preview
pre-release or a primitive-graphics tech demo.
Context: The sim core (U1+U2) is complete and gated. What remains is the whole
presentation stack: ~8k lines of js/*.js presentation + 6.1k lines of js/anim,
the 1.3 MB humanoid motion bank + local-motions-pack, ten arena GLBs, fifteen
True3D fighter bodies with decals/outfits/hair, audio, UI, modes and packaging.
Decision: No preview or pre-release ships. U3–U8 proceed in order to every-
feature parity (roster, outfits, stages, arcade, versus, training, options,
attract tour, decals); the GitHub release ships only at the ADR-004 bar.
Consequences: Work spans sessions; the checked cutover list lives in MAP.md
("Cutover checklist") and progress in HANDOFF.md. v0.91.2 stays the latest
release until cutover.

## ADR-012: JS frozen; the Rust port is upgrade-first everywhere (supersedes ADR-002 parity bar)

Status: Accepted 2026-12-08 (user: "we have a js release as a zip, its time to
move on to full upgrades"; "Combat and AI are open for upgrades too; retire the
sim parity gates when they block an improvement").
Context: v0.91.2 ships the JS game as a zip. Keeping js/ runnable or bit-exact
parity for U3-U8 costs effort that buys the player nothing.
Decision: js/ is frozen as a design reference only and need not keep working.
U3-U8 drop bit-exact JS gates: build the best Rust-native version (idiomatic
glam/wgpu math, cleaner data models) and verify with Rust tests, golden
replays of the Rust build, and screenshots. Assets may be upgraded (e.g. the
fighter GLBs become 65-bone mixamorig: Mixamo rigs). Combat and AI are open
for upgrades; the U1/U2 sim/AI parity gates stay as regression tests until an
improvement needs them retired, which is then done deliberately and noted in
CHANGELOG-live.md.
Also unlocked (user, same day): camera framing (the VIEW=2.0 / feet ~82% lock),
fighter sizes/standing heights, and the determinism requirement (ADR-007) are
open for upgrades. Determinism is kept wherever it is cheap, because replays,
tests and the attract tour benefit from it, but it no longer blocks a better design.
New scope: a story mode inside the tournament (arcade road) flow, tracked in
MAP.md under U8.
Unchanged: portability (ADR-005) and the ADR-004/011 cutover-release bar.

### Combat scope clarified — 2026-12-11

The user explicitly lifted “leave combat simulation alone.” Improve Rust combat,
input timing, movement and AI alongside presentation. Earlier presentation-only
briefs are not a project-wide freeze. Measure the exchange before and after;
check both player slots and facings, frame boundaries, and seeded bouts for AI.
Keep regressions visible and document intentional changes to reference behavior.
