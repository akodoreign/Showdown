# Showdown Unreal Remake

Fresh UE5 recreation of Rokugan Showdown — treat as a clean remake, not a port.

## Goal
Recreate all 8 fighters + tournament mode in Unreal Engine 5 with full animation parity to JS reference (v0.91.2). This is NOT the Rust conversion effort; that remains frozen on `Qwen-4-test`. Start fresh here.

## Scope
- **All characters**: Natsuko, Ren, Gendo, Haruki, Shogen, Kenta, Mitsue + bosses
- **Full movesets**: attacks, blocks, dodge, special moves per character
- **Tournament mode**: bracket progression, AI opponents
- **Animation parity**: match JS game's visual quality (camera framing, fighter sizes unlocked via ADR-012)

## Structure
```
unreal/
├── README.md          # This file
├── docs/              # Design documents, briefs for UE team
│   ├── architecture.md
│   └── parity-plan.md
├── Source/            # C++ modules (UE plugin layout)
│   └── Showdown/      # Main game module
│       ├── Private/
│       └── Public/
└── Content/           # Assets imported from original game
    ├── Models/        # GLB → .uasset conversion pipeline
    ├── Animations/    # Retargeted animation clips
    └── Audio/         # Sound effects, music
```

## Next Steps
1. Set up basic UE5 project (.uproject file) with plugin structure
2. Import reference models from `js/` and existing GLB assets
3. Build core gameplay loop (movement → attack → damage → KO)
4. Implement single fighter first for parity testing against JS reference

## Reference Material
- **JS game**: frozen at v0.91.2 release (`js/`) — use for animation comparison only, not direct porting
- **Rust port**: separate effort under `rust/`, do NOT depend on this branch
- **Original artwork**: Traveler repo (akodoreign/Traveler) + outputs/Traveler-outfits-for-Showdown

---
*Branch created: 2026-12-13 | Goal: feature-complete remake, not incremental fix*
