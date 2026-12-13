# Showdown Remake — Phase Plan

Full-remake roadmap. Ground rules (README): inspiration only, no copying, Unreal assets/tools first, animation authored in-engine. Each phase ends with a **verified** milestone (compile/editor run/playtest evidence), committed on `feature/unreal-remake`. No pushes to main until the end.

## P1 — Engine Setup & First Compile  *(current — waiting on UE install)*
- [ ] Install UE 5.5+ (Epic Games Launcher; **user installing** per 2026-12-19 decision)
- [ ] Generate Visual Studio project files from `Showdown.uproject`:
      `"%UE_ROOT%\Engine\Binaries\Win64\UnrealBuildTool.com" -Mode=ProjectFiles -ProjectFiles="C:\Users\akodo\OneDrive\Documents\GitHub\Showdown\unreal\Showdown.uproject" -Game`
- [ ] Compile Development Editor target:
      `"%UE_ROOT%\Engine\Build\BatchFiles\Build.bat" ShowdownEditor Win64 Development -Project="C:\Users\akodo\OneDrive\Documents\GitHub\Showdown\unreal\Showdown.uproject" -WaitMutex`
- [ ] Fix any API drift in scaffold classes (first compile expected to need small fixes)
- [ ] Wire `SDShowdownGameMode` + placeholder map; confirm a fighter pawn spawns and walks (stock movement)
**Acceptance:** editor opens project, module compiles clean, PIE shows capsule walking on a gray platform.

## P2 — Blockout Arena + Placeholder Fighters
- [ ] First real map `SD_Arena`: Quixel/Fab ground + SkyLight + Lumen; stage boundary volumes
- [ ] Fighter Blueprint subclasses of `ASDFighterCharacter` using **Manny/Quincy mannequin** meshes (engine content)
- [ ] AnimBP from `USDFighterAnimInstance`: locomotion blend space (idle/walk/run) authored in Animation Editor with engine starter poses as starting point where licensed, keyframed otherwise
- [ ] Two-player local setup: second player spawn + camera (side-view fighting cam or 3D orbit — decide by playtest feel)
**Acceptance:** two mannequin fighters on a lit stage; P1 vs P2 movement feels responsive; screenshots in commit.

## P3 — Core Combat Loop & Feel
- [ ] Enhanced Input migration: action assets + IMC (keyboard + gamepad), replace raw binds
- [ ] Light/heavy attacks wired to **in-engine authored** attack anims (Animation Editor + Control Rig assist); montage-driven state transitions
- [ ] Dodge with Motion Warping; block damage reduction rules in `TakeDamage` path
- [ ] Hit feedback: Niagara hit spark at `OnAttackHit`, hit-stop (short time-dilation), knockback impulse
- [ ] KO → round end flow; respawn/restart for testing
**Acceptance:** playable fight to KO with visible FX, hit reactions and dodge; recorded playtest clip/GIF in commit.

## P4 — Fighter Pipeline & Roster v1
- [ ] Per-fighter design briefs (inspired by original roster concepts — weapons, ranges, identities; names/designs re-made for this project)
- [ ] Character builds: MetaHuman base or stylized sculpt → IK Rig compatible skeleton shared across roster for retargeting simplicity
- [ ] First 3 fighters fully built: mesh, materials, in-engine authored moveset animation (4 specials + super each is P5 work; base kit now)
**Acceptance:** 3 distinct fighters selectable in a select screen stub; all share retarget-compatible skeleton.

## P5 — Movesets, Tournament & AI
- [ ] Move framework: data-driven move descriptors (DataAssets: startup/active/recovery frames, damage, hitbox shape, pushback) consumed by combat component
- [ ] Remaining roster movesets authored + tuned; supers with Niagara spectacle passes
- [ ] `ASDShowdownGameMode` → rounds, timer, win states; **tournament bracket mode** (UI + progression)
- [ ] CPU opponent: Behavior Tree / EQS-driven AI controller reading the same move framework (difficulty = reaction time + move choice weights)
- [ ] Training dojo stub (infinite health, reset positions)
**Acceptance:** full tournament run vs CPU start-to-finish without developer input; training basics work.

## P6 — Polish & Release Candidate
- [ ] MetaSounds audio: hits, footsteps, stage ambience, adaptive music layers
- [ ] HUD/UI: health bars, round pips, timer, super meters (UMG, engine widgets)
- [ ] Stage variety (2–3 Quixel-built arenas with lighting moods)
- [ ] Camera system polish (dynamic fighting-game framing), settings menu (resolution, controls)
- [ ] Performance pass, packaged Windows build + smoke test
**Acceptance:** packaged EXE runs a full session; 60 FPS on target hardware; playtest sign-off.

## Risks / Open Questions
- **Epic account for engine install** — blocking P1; ask user (launcher GUI vs Epic CLI).
- UE version pin: scaffold targets `5.5`; adjust `.uproject` EngineAssociation after install if a different LTS is chosen.
- MetaHuman licensing fits "Unreal assets" rule; stylized alternatives remain open per P4 briefs.
- Big scope: if roster size threatens timeline, cut boss count before cutting combat feel quality (2026 FG standard).