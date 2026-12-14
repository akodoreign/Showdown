# Showdown Remake — Phase Plan

Full-remake roadmap. Ground rules (README): inspiration only, no copying, Unreal assets/tools first, animation authored in-engine. Each phase ends with a **verified** milestone (compile/editor run/playtest evidence), committed on `feature/unreal-remake`. No pushes to main until the end.

## P1 — Engine Setup & First Compile  ✅ DONE (2026-12-13, UE 5.9)
- [x] Install UE 5.5+ → user installed **UE 5.9** at `C:\Users\akodo\Epic Games\UE_5.9`
- [x] Generate Visual Studio project files from `Showdown.uproject` (UBT via engine-bundled .NET 10)
- [x] Compile Development Editor target — **Succeeded** (84 s, MSVC 14.44 + Win SDK 10.0.26100)
- [x] API-drift fixes applied: `.uproject` module `Type` field required in 5.9; UHT no-shadow rule (`Instigator` → `DamageInstigator`); public `TakeDamage`/`GetCombatState`; `RAD_TO_DEG` → `FMath::RadiansToDegrees`
- [x] Testbed map + game mode wired: headless commandlet created `Content/Maps/SD_Testbed.umap` (BasicShapes floor + spawned `ASDFighterCharacter`, both verified serialized in the .umap); `DefaultGame.ini` sets it as default map + `SDShowdownGameMode`
- [ ] Interactive PIE walk check — do when opening the editor (or fold into P2 movement testing)
**Acceptance:** ✅ compiles clean; fighter pawn spawns from the C++ class in a saved map. Remaining: live PIE movement feel.

### P1 environment notes (for future sessions)
- Build via engine-bundled .NET: `DOTNET_ROOT=<UE>/Engine/Binaries/ThirdParty/DotNet/10.0/win-x64`, run `dotnet.exe <UE>/Engine/Binaries/DotNET/UnrealBuildTool/UnrealBuildTool.dll <args> -waitmutex`.
- UBT holds one engine-wide mutex: queue behind other projects' builds, never kill them.
- Headless editor scripting in 5.9: `EditorLevelLibrary` is deprecated — use `LevelEditorSubsystem` (`new_level("/Game/Maps/X")` needs the full content path) + `EditorActorSubsystem.spawn_actor_from_class`. Run with `UnrealEditor-Cmd.exe <uproject> -run=pythonscript -script=<file> -unattended -nosplash`.

### Asset sources on this machine (2026-12-13)
- **Lyra Starter Game** (Epic, free; UE 5.9): `C:\Users\akodo\OneDrive\Documents\Lyra Starter Game-93faede1` (`Lyra.uproject`, C++ source). **LyraEditor compiled OK 2026-12-13** (UBA, ~28.5 min) — project openable headlessly as reference/future migration source. Asset migration from it deliberately deprioritized: Enhanced TP pack already provides verified Manny/Quinn in-project (single source of truth per asset); migrate from Lyra only for assets unique to it (e.g. specific motion-warping setups).
- **Lyra Animation Sequences Only** (user-purchased): `C:\Users\akodo\AppData\Local\com.epicgames.eglv2\FabLibrary\Lyra Animation Sequences Only-ada3c1dd` — 576 FBX files under `lyra/Lyra/{Bench,crouch,Dash,death,Emotes,HitReactions,...}`. User-approved exception to ground rule #4.
- **Enhanced Third Person Template** (fallback Manny source, self-contained .uasset tree incl. SKM_Manny/ABP_Manny): `...\FabLibrary\Enhanced Third Person Template-90517cb6`.
- **Umanets "Lyra" character pack** (`Documents\Lyra-d13fd13e` = `FabLibrary\Lyra-d13fd13e`): native UE `.uasset` set — custom female SkelMesh (`MHC_Lyra_CombinedSkelMesh`), outfit materials/textures (top/bottom sets), hair Groom + binding. `Manifest.json` targets `/Game/EditableCharacters/Lyra/`; drop-copy into our Content at that path, then load-verify headless. User-purchased; becomes the real fighter body candidate for P4 (Manny stays as fallback).
  - **VERIFIED 2026-12-13: 29/29 assets load under UE 5.9** after enabling `MetaHumanCharacter` + `ChaosOutfitAsset*` plugins in `Showdown.uproject`. It is a MetaHuman Character export (MHC = MetaHuman Character; skeleton token `metahuman_base_skel`, full MH bone set with face/twist/corrective bones). Drop-copied to `unreal/Content/EditableCharacters/Lyra/` (2.1 GB, committed).

## P2 — Blockout Arena + Placeholder Fighters  *(in progress)*
- [x] First map `SD_Arena` (blockout): floor, 4 boundary walls, sun + SkyAtmosphere + SkyLight + height fog, PP volume, two PlayerStarts facing each other — built headlessly, all elements verified serialized in the .umap; set as default map
- [x] Quixel/Fab surface materials — **deferred**: blockout lighting verified; real surfaces land with stage work in P4/P6
- [ ] Block volumes as stage boundaries (walls are visual blockout for now)
- [x] Fighter subclasses of `ASDFighterCharacter` using **Manny/Quinn mannequin** meshes — implemented as C++ `ASDMannyFighter`/`ASDQuinnFighter` (compile-verified; per-fighter Blueprints return in P4). Source: Enhanced TP pack (`Content/EnhancedThirdPerson`, 131/131 assets load-verified under 5.9)
- [x] **Placeholder fighters placed in `SD_Arena`**: Manny @ PlayerStart 1 (-300,0,90), Quinn @ PlayerStart 2 (+300,0,90), each verified carrying its mesh at spawn; map saved (commit `e04b904`)
- [x] Purchased **MetaHuman "Lyra" character** in-project and load-verified (29/29) — the real fighter body line for P4; hair/outfit wardrobe wrappers functional with `MetaHumanCharacter`+`ChaosOutfitAsset*` plugins enabled
- [ ] AnimBP from `USDFighterAnimInstance`: locomotion blend space (idle/walk/run). Plan: import purchased *Lyra Animation Sequences Only* FBX pack → IK Retargeter onto mannequin skeleton (user-approved ground-rule #4 exception), then author/blend in Animation Editor
- [ ] Two-player local setup: second player spawn + camera (side-view fighting cam or 3D orbit — decide by playtest feel)
**Acceptance:** two mannequin fighters on a lit stage; P1 vs P2 movement feels responsive; screenshots in commit.

## P3 — Core Combat Loop & Feel
- [~] Input: **WASD + mouse-look locomotion, third-person spring-arm camera, and gamepad combat keys shipped** via legacy `BindAxis`/`BindKey` (BaseInput.ini-standard axis names; pawn yaw follows controller so traces aim where you look) — PIE is playable end-to-end. Controls: J light / K heavy / L hold-block / LeftShift dodge / **U or LB projectile special** (first consumer of the P4 projectile framework). Full Enhanced Input data-asset IMC migration remains: 5.9 has no clean native-only binding entry point (engine-source verified), so the path is IA/IMC `.uasset`s via the InputEditor factory route, then code-side consumption
- [ ] Light/heavy attacks wired to **in-engine authored** attack anims (Animation Editor + Control Rig assist); montage-driven state transitions
  - NOTE (2026-12-13): the purchased Lyra pack ships NO unarmed attack clips (only Pistol/Rifle/shotgun melee). Attacks stay functionally correct but unanimated until strikes are authored in-engine per ground rules. `Poses/QuinnIntro_*` + `Emotes/SplashPose_*` available for intro/victory staging.
- [~] Dodge: directional dash now velocity-aware and plays matching `MM_Dash_*` clip through the anim slot (Motion Warping still pending)
- [x] Block damage reduction rules in `TakeDamage` path: `BlockDamageMultiplier` (default 0.25) applied while Blocking; blocked hits take no stagger/reaction state, halve knockback, and skip hit-stop
- [x] Hit reactions: `TakeDamage` derives push direction (point-damage direction, else attacker→victim), maps quadrant × weight to `MM_HitReact_*` clips via `USDCombatComponent` catalog + dynamic montage on `DefaultSlot`
- [x] KO → directional `MM_Death_*` clip + movement disabled + **auto round-reset** (`RespawnDelaySeconds` 3 s: health/state/movement restored, fighter teleports back to its spawn spot — the sparring loop runs indefinitely; score/tournament round management is P5 scope)
- [~] Hit feedback: hit-stop (global time dilation 0.05× for 0.06 s via `UGameplayStatics`, re-entrancy-guarded weak-ptr timer) + knockback impulse (`LaunchCharacter` 220 uu/s, halved through block) implemented; attack **lunge** (light 140 / heavy 240 uu/s follow-through launch on committed swings only) gives readable motion until strike anims are authored; **hit-spark spawn-side wiring done** — soft-loads `/Game/FX/NS_HitSpark` and auto-spawns at the impact point (silent no-op while absent; awaits Frank's FX task), `OnAttackHit(Target, ImpactPoint)` remains the content-side seam
**Acceptance:** playable fight to KO with visible FX, hit reactions and dodge; recorded playtest clip/GIF in commit.

## P4 — Fighter Pipeline & Roster v1
- [~] Per-fighter design briefs — **first draft done**: `unreal/docs/fighter-design-briefs.md` (archetype map for all 15 old-roster concepts → re-made working identities, detailed briefs + production order for the first three: Inksworn/Sentinel/Heir; open questions logged for user on setting/naming/art target)
- [ ] Character builds: MetaHuman base or stylized sculpt → IK Rig compatible skeleton shared across roster for retargeting simplicity
- [ ] First 3 fighters fully built: mesh, materials, in-engine authored moveset animation (4 specials + super each is P5 work; base kit now)
**Acceptance:** 3 distinct fighters selectable in a select screen stub; all share retarget-compatible skeleton.

## P5 — Movesets, Tournament & AI
- [x] Projectile framework groundwork (landed early, P4): `ASDProjectileActor` — descriptor-driven spawn (`FSDProjectileSpawnDesc`: speed/damage/lifetime/max-hits/pierce/arc-gravity/radius), headless-drivable `AdvanceProjectile()` step, overlap hit detection on the Pawn channel with owner ignore-list, KO-target skip, spark FX auto-wire (`/Game/FX/NS_HitSpark`) + looping trail auto-wire (`/Game/FX/NS_Projectile`, Frank `e52b480`; component subobject so effect lifetime rides the projectile). Headless-verified: exact motion math, lifetime expiry, capsule hit + owner-ignore behavior; damage application awaits PIE (auth-game-mode gate). P5 DataAssets populate the descriptor.
- [~] Move framework — **v1 scaffold landed**: `USDMoveDescriptor` DataAsset (name, type Melee/Projectile, damage, per-move cooldown, projectile fields, `CommitClip` hook for authored strike anims) consumed by `USDCombatComponent::PerformMoveByName` with independent per-move cooldowns; headless-probe verified (in-memory descriptor → projectile spawns with exact asset values). **First content assets authored + consumed**: `DA_QuinnLightSwing` / `DA_QuinnThrow` under `/Game/DataMoves/` (disk-verified .uassets); Quinn's `BeginPlay` loads them into `Moves` and his brain executes via `PerformMoveByName` with direct-call fallbacks if an asset goes missing. **Manny parity landed**: per-character move keys (`LightMoveName`/`HeavyMoveName`/`ThrowMoveName`, EditDefaultsOnly+BlueprintReadOnly on `ASDFighterCharacter`) resolved data-first by the J/K/U-LB keybind handlers and Quinn's AI alike, with direct-call fallbacks; `DA_MannyLightSwing` / `DA_MannyHeavySwing` / `DA_MannyThrow` authored (mirror component tunables 8/0.35/140 · 16/0.7/240 · 40/900/1.5/15/60) and probe-verified end-to-end (constructor defaults on both fighters, heavy executes with per-move cooldown gating, throw in flight at asset speed 900). Still open: frame-accurate startup/active/recovery phases, per-move hitbox shapes/pushback, roster-wide move authoring
- [ ] Remaining roster movesets authored + tuned; supers with Niagara spectacle passes. **Inksworn prereq landed**: `ApplyMoveCost` self-cost health path on `ASDFighterCharacter` (no stagger/block/KO flow, floors at 1 HP — never self-KO, respects training floor); probe 15 green headless (exact cost / floor / no-KO state / non-positive ignored / reset restores). **Inksworn v1 placeholder landed**: `ASDInkswornFighter` (Manny rig at broad 1.05 scale, HP 110, faster hands 0.3/0.55 recovery; move keys + BeginPlay loader per Manny/Quinn pattern) with `DA_InkswornLightPalm` / `DA_InkswornFireFistRise` / `DA_InkswornRavenPalm` authored under `/Game/DataMoves/` (7 dmg/.3s/120 lunge · 14/.55/200 · projectile 25 dmg/600 speed/2.0 s/18 r/55 muzzle); probe 16 disk-verified + class spawn green (tag/tuning). Still open: breath-technique bind on `ApplyMoveCost`, unarmed strike-animation authoring pipeline, MetaHuman+ink-tattoo material pass.
- [~] `ASDShowdownGameMode` → rounds, timer, win states: **rules engine landed** — `USDMatchRules` (plain UObject: KO scoring with duplicate guard, 99 s round clock with health-percentage timeout + draw, first-to-N match end freeze, `BeginNextRound`) driven by the mode (`StepRound` per tick, `NotifyFighterKO` forwarded from the fighter's TakeDamage KO branch). Probe-verified headless: rules construct from Python, all flows green (draw / score / guard / match-end / freeze). **Bracket logic landed** — `USDBracket` (plain UObject: power-of-two seeding with bye padding + feeder-gated auto-advance, validated winner submission, champion resolution; fighters carry `FighterTag` identity for future UI/progression wiring). Probe 14 green on real run: seeding / bye cascade / pairing rejection / completion / post-complete lockout all pass. Bracket UI + match-flow progression still open.
- [ ] CPU opponent: Behavior Tree / EQS-driven AI controller reading the same move framework (difficulty = reaction time + move choice weights)
- [~] Training dojo stub: **v1 landed** — `bTrainingMode` on the match rules (BP-writable for UI toggling) suppresses KO scoring and the round clock; damage floors at `TrainingFloorHealth` (default 1) in the fighter TakeDamage path; `ResetToSpawnPoint()` public seam reuses the round-reset (teleport + full-health restore). Probe 12 all-green headless (flag / unscored KOs / disabled clock / clean post-training state / reset teleport+health); the damage-side floor itself awaits PIE verification (auth-gate limitation). Dedicated dojo map art still open.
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