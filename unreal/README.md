# Showdown Unreal Remake

Full UE5 **remake** of Rokugan Showdown. The existing game is **inspiration only** — we study what it does (roster concepts, move design, pacing, feel) and rebuild everything natively in Unreal Engine. Nothing is copied from the old codebase, no assets are imported from it, and all animation is authored inside Unreal.

## Ground Rules
1. **Full remake** — complete experience: full roster, full movesets, tournament mode, CPU AI, training. Goal is a feature-complete game, not incremental fixes.
2. **Inspiration, never copying** — no code ports, no asset extraction, no rig/animation imports from the JS or Rust efforts. Mechanics are re-derived and rebuilt with Unreal-native systems.
3. **Unreal assets & tools first** — engine content wherever possible: UE5 mannequins (Manny/Quincy), Quixel/Megascans via Fab, Lumen lighting, Niagara VFX, MetaHuman for character bases, Control Rig / IK Rig / Motion Warping for animation work.
4. **Animation authored in Unreal** — all fighter animation created with engine tools (Animation Editor, Control Rig, Sequencer). No external mocap sources or clip packs from the old project. Free plugins (e.g. from Fab) are allowed when they help.

## Scope
- **Fighters**: full roster reimagined from the original's concepts — each fighter gets an Unreal-native build and a distinct weapon/fighting identity.
- **Movesets**: attacks, blocks, dodges, special moves and supers per fighter; custom state machine first (GAS only if genuinely needed).
- **Modes**: local vs friend, vs CPU, tournament bracket, training dojo.
- **Stages**: Quixel/Fab-built arenas with varied lighting (Lumen + SkyLight).
- **Quality bar**: 2026 fighting-game feel — responsive controls, hit-stop, dynamic camera, Niagara polish.

## Structure
```
unreal/
├── README.md              # This file — goals & ground rules
├── Showdown.uproject      # UE5 project (EngineAssociation 5.5)
├── docs/
│   ├── architecture.md    # Module map & gameplay framework design
│   └── remake-plan.md     # Phase plan P1–P6 with acceptance criteria
├── Config/                # Engine / Game / Input ini
├── Source/
│   └── Showdown/          # Runtime C++ module (SD* classes)
│       ├── Public/
│       └── Private/
└── Content/               # All UE-native assets: Maps/, Characters/, Stages/, Animation/, FX/, Audio/
```

## Status — P0 scaffold complete (2026-12-19)
- Project skeleton: `.uproject`, Game/Editor targets, `Showdown` module, config inis, Unreal-aware `.gitignore`.
- Core C++ framework drafted (pending first compile to verify API):
  - `ASDFighterCharacter` — combat state machine (Idle/Move/Attack/Block/Dodge/HitReaction/KO), health, damage handling, placeholder key binds.
  - `USDCombatComponent` — trace-based hit resolution, cooldowns, `OnAttackHit` seam for FX/hit-stop.
  - `USDFighterAnimInstance` — shared AnimBP base (speed/direction/state).
  - `ASDShowdownGameMode` — spawns fighters; grows rounds/tournament in P5.
- **Next (P1)**: install UE 5.5+, generate project files, compile, fix API drift, verify a fighter spawns and moves in PIE. See `docs/remake-plan.md`.

## Reference Material
- Existing game (`js/`, root `docs/screenshots/`): design inspiration only — observe feel, don't lift code or assets.
- Traveler repo (akodoreign/Traveler): character concept inspiration; READ-ONLY.
- Rust port (`rust/`) and JS v0.91.2: frozen reference efforts on other branches — not dependencies here.

---
*Branch `feature/unreal-remake` | started 2026-12-13 | full-remake ground rules set 2026-12-19*
