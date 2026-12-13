# Showdown Remake — Architecture

UE5.5+ C++ project, single runtime module `Showdown` (prefix `SD`). Design principle: **C++ for the stable simulation core, Blueprints/content for everything variable** (characters, moves, FX, audio). Engine tools do the heavy lifting for presentation.

## Module Map
```
Source/Showdown/
├── Public/Private
│   ├── Showdown.cpp            # Module startup (primary game module)
│   ├── SDFighterCharacter.*    # Fighter pawn: state machine, health, input
│   ├── SDCombatComponent.*     # Hit resolution: traces, damage, cooldowns
│   ├── SDFighterAnimInstance.* # Shared AnimBP base: speed/direction/state
│   └── SDShowdownGameMode.*    # Spawns fighters; match rules later (P5)
```

## Gameplay Framework
- **`ASDFighterCharacter`** — `ACharacter` subclass. Owns:
  - `ESDCombatState` machine: Idle / Move / Attack / Block / Dodge / HitReaction / KO. Transitions broadcast delegates + `BlueprintImplementableEvent`s so content reacts without C++ changes.
  - Health + `TakeDamage` override; recovery timers per state (tuning properties, EditDefaultsOnly).
  - Input: scaffold uses raw key binds (J/K/L/Shift); **P3 migrates to Enhanced Input** (actions + IMC assets, gamepad support) — the engine-standard path.
  - Stock `ACharacter` movement until P2/P3 tuning (fighting-game feel work: air control, dash speeds via `UCharacterMovementComponent` overrides in a BP subclass).
- **`USDCombatComponent`** — spawnable component on each fighter. Scaffold: forward line trace → `FPointDamageEvent` → target `TakeDamage`, with cooldowns and an `OnAttackHit` multicast (the seam for Niagara hit sparks + hit-stop in P3). P5 replaces single traces with montage-driven hitbox windows (socket/shape traces timed to animation).
- **`USDFighterAnimInstance`** — base AnimBP parent exposing Speed / Direction / CombatState. Character BPs subclass it; locomotion blend spaces and per-move layers built in Animation Editor.
- **`ASDShowdownGameMode`** — minimal now (DefaultPawn = fighter). P5 grows: rounds, timer, win conditions, tournament bracket state.

## Deferred Decisions (documented, not decided yet)
- **GAS or custom**: scaffold is GAS-free custom state machine. Re-evaluate only if specials/combo system outgrows it (P4 checkpoint).
- **Networking**: standalone-first (same-keyboard/local as the original). RPC-ready seams (`TakeDamage` via server path) but no online play in scope until P6+.
- **Animation pipeline**: authored fully in Unreal — Animation Editor keyframing, Control Rig for procedural assist (spine twist, aim offset), IK Rig + IK Retargeter across fighter skeletons, Motion Warping for attack adjust/space conversion. No external mocap or clip import; free Fab plugins allowed if they demonstrably help.

## Asset Strategy (Unreal-first)
| Need | Tool / Source |
|---|---|
| Placeholder fighters | UE5 mannequin Manny/Quincy (P2 blockout) |
| Hero fighters | MetaHuman base + custom clothing/props, or stylized sculpt if MetaHuman look doesn't fit — decided per-fighter in P4 |
| Animation | Animation Editor + Control Rig, authored in-engine (ground rule #4) |
| Stages | Quixel Megascans / Fab assets; custom set pieces only if engine content can't fill the gap |
| Lighting | Lumen + SkyLight + exponential height fog |
| VFX | Niagara (hit sparks, dust, super flashes) — engine template emitters retuned, no legacy FX porting |
| Audio | MetaSounds for adaptive layers; SFX authored/licensed fresh, not extracted from JS build |

## Config Notes
- `DefaultGame.ini` keeps map + game-mode overrides commented until P1/P2 artifacts exist (avoids referencing missing assets on first load).
- `unreal/.gitignore` excludes engine-generated dirs only; **`Content/` is tracked** — all `.uasset`/`.umap` are source of truth in git.

## Verification Status
Scaffold code follows current UE5.x API (verified against 5.5–5.7 docs: `EKeys` in InputCore, `LaunchCharacter(FVector,bool,bool)`, `FPointDamageEvent(float,FHitResult,FVector,TSubclassOf<UDamageType>)`). **Not yet compiled** — first compile is P1 task; minor API drift expected and to be fixed then.