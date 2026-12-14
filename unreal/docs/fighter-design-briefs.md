# Fighter Design Briefs — P4 v1

Date: 2026-12-13 · Status: draft for user review · Source concepts: frozen `js/roster.js` (v0.91.2, design-inspiration only per ground rule #2)

> **Ground rules:** the old game informs archetypes, weapon roles, move *types* and pacing only. No code, assets, names or frame data are copied into this project — identities below are **proposals** (marked WIP) awaiting the user's naming/setting decisions (see Open Questions).

## 1. Roster concept map (old archetype → new working identity)

| # | Old concept (reference only) | Weapon class | Roster role | New working identity (WIP proposal) |
|---|---|---|---|---|
| 1 | Scout of the Wall — spear, throwable weapon + counter + anti-air leap | Yari (long poke) | Mid-range zoner/poker | **"The Sentinel"** — wall-guard scout; signature: thrown spear that returns |
| 2 | Academy Duelist — katana, iai rush with focus stacks | Katana | Rushdown/burst | **"The Heir"** — academy duelist; signature: sheathed-stance iai charge consuming Focus stacks |
| 3 | Magistrate — bo + jitte, buffs/flurry/shout | Bo (medium) | All-round tactician | **"The Inquisitor"** — law-mage magistrate; signature: Deduce buff → flurry payoff |
| 4 | Lion Tactician — katana, command buff + armored charge + roar | Katana | Charge/pressure | **"The Marshal"** — banner field officer; armor-through-attacks charge |
| 5 | Phoenix Shugenja — bo, elemental projectiles + heal | Bo + magic | Zoner/healer hybrid | **"The Adept"** — elementalist temple mage; fire/wave/air kit + chip-heal |
| 6 | Shinobi — tanto, shuriken fan, blind powder, poison lunge, teleport | Kodachi-tier dagger | Trickster/mixup | **"The Masque"** — faceless agent; blinding powder + behind-teleport |
| 7 | Unicorn Emissary — yumi arrows, coin stun, peace debuff, support super | Yumi (ranged) | Ranged harasser/support | **"The Envoy"** — steppe horse-lord; arrow pressure + bribery stun |
| 8 | Wave-Woman Herbalist — katana rush, poison lob, field heal, counter | Katana (improvised) | Attrition/counter | **"The Rootwasher"** — riverside herbalist-ronin; poison pouches + self-remedy |
| 9 | Tattooed Monk — fists, breath beam (self-dmg), uppercut, raven palm | Fists (close) | Brawler/risk-reward | **"The Inksworn"** — monastery monk; breathing techniques that cost health |
| 10 | Wall Veteran — tetsubo, armor buff, quake slam, guard-break rising | Tetsubo (heavy) | Heavy grappler-ish tank | **"The Bulwark"** — wall veteran; slow, armored, guard-breaking |
| 11–15 | Bosses: silent iai master / old-lion flurry+roar / tattooed traitor (buff-copying) / quick pirate (flurry+net pull) / blood-maho nodachi (drain grab, taint pillars) | — | Arc bosses | Re-made later as story-mode cast (P5/P6); archetype note: the traitor's "copy a stance buff" is a great late-game twist |

**Production reuse insight:** katana covers 5+ roster slots → build ONE master katana mesh/material/anim set first and recolor per fighter. Fists unlock only after the unarmed strike-animation authoring task (which the P3 plan already needs). Every unique weapon (yari, bo, yumi, tetsubo, nodachi, kodachi, tanto) is a separate prop + move-set cost — schedule spread across P4/P5.

## 2. First three builds — detailed briefs

Plan item: "First 3 fighters fully built: mesh, materials, in-engine authored moveset animation." Proposed trio = **Sentinel (spear), Heir (katana iai), Inksworn (fists)** — deliberately spans mid/long/close range and the three hardest mechanics (projectile-with-return, stack-resource rush, self-damage brawler).

### 2.1 "The Sentinel" — spear scout (mid-range poker)
- **Concept source:** Crab scout archetype — throwable spear, evade-counter with spin payoff, anti-air leap, close-range grab.
- **Identity proposal (WIP):** wall-garrison scout; practical lamellar over travel robes, map-case charm, wind-tangled ponytail + headband; palette: deep indigo/steel with crimson lace accent. Build: lean, ~0.95 scale. MetaHuman base candidate: existing purchased Lyra MetaHuman (`/Game/EditableCharacters/Lyra`) re-dressed — cheapest path to a finished look.
- **Role/difficulty:** mid-range poke + whiff punish; moderate execution (spearthrow spacing). New-player friendly because reach does the work.
- **Move kit sketch (types; exact frames live in P5 DataAssets):**
  - *Spear Throw* (projectile, returning): mid speed, recall on timeout — the signature; missed throws leave her briefly committed (recovery window = counterplay).
  - *Razor's Edge* (counter/evade): short invuln window → auto spin-slash punish.
  - *Striking Leap* (rising anti-air): 2-hit, brief invuln start.
  - *Troll-Breaker* (grab): close-range command grab, big reward low reward-vs-block.
  - *Super — Twin Whirl* (rush): multi-hit advancing spin with i-frames.
- **UE production plan:** unique spear prop + throw/recall Niagara trail; authored anims: thrust/poke family (3 speeds), throw+recall, evade-spin, leap, grab, super rush (~10–12 clips via Control Rig from Lyra locomotion/reaction bases where legally clean — ground rule #4: author in-engine). Staging: `SplashPose_*` victory + `MF_Emote_FingerGuns` taunt candidate. Intro uses existing `Poses/QuinnIntro_*` pattern equivalent.
- **Risks:** returning-projectile logic (new projectile framework dependency — P5 move system), recall visual clarity at speed.

### 2.2 "The Heir" — iai katana duelist (rushdown/burst)
- **Concept source:** Crane duelists — sheathed stance, Focus-stack buff consumed by a through-dash iai strike, thrown dagger poke, rising slash, one-cut super.
- **Identity proposal (WIP):** academy prodigy; high-collared pale duelist garb, fan charm at the hip, long tied hair; palette: ice blue/white with a single crimson hilt wrap. Slender build ~0.97. Second MetaHuman candidate or custom sculpt pass after Sentinel proves the pipeline.
- **Role/difficulty:** reward-heavy rushdown; higher execution (stack management + dash spacing). The "ace" character.
- **Move kit sketch:** *Focus* (buff, stackable ×3) → *Iai Strike* (rush, distance scales with stacks, passes through) as the core loop; *Thrown Tassel/Tanto* (fast low-damage poke); *Falcon Rise* (anti-air); Super = screen-crossing one-cut with long recovery on whiff.
- **UE production plan:** master katana set (shared!) — sheathed/unsheathed states drive idle variance; iai dash needs Motion-Warped foot planting (engine tool ✓); slash VFX = the Frank-style spark family extended into arc trails. Authored anims: 3-slash family, sheath-iaijutsu draw, throw, rise, super (~10 clips + weapon socket work).
- **Risks:** katana mesh quality bar is high (hero prop); stack UI needs HUD hooks (P6 dependency — brief HUD placeholder for now).

### 2.3 "The Inksworn" — ink-tattooed monk (close-range risk/reward brawler)
- **Concept source:** Dragon tattooed monks — fire-breath beam with self-damage cost, prayer heal-with-regen, uppercut launcher, spirit-bird palm projectile; boss variant copies stance buffs (save for the boss re-make).
- **Identity proposal (WIP):** bald monastery fighter, living-ink tattoos that glow when breathing techniques fire; open-chest robe, wrapped hands; palette: temple blue ink-glow on weathered skin. Broad build ~1.05. Strong MetaHuman+decal candidate (tattoo emission = material work, no sculpt needed).
- **Role/difficulty:** close-range pressure with HP-as-mana tension; medium execution. Teaches the risk/reward identity of the whole roster.
- **Move kit sketch:** *Breath Technique* (sustained beam cone, tick damage, costs own health — Niagara + trace framework), *Arrowroot Calm* (slow heal+regen chanter), *Fire Fist Rise* (2-hit invuln uppercut), *Ink Raven* (slow homing-ish palm projectile), Super = full-screen dragon breath with i-frames.
- **UE production plan:** **first fighter to force the unarmed strike-animation authoring pipeline** (punch/uppercut/palm/clay-control rig session) — unlocks every future bare-hand character; tattoo emission material + beam FX are the showcase VFX; breath = Niagara cone + pawn-channel component.
- **Risks:** self-damage needs the health framework to expose a "cost" path distinct from TakeDamage (small P5 DataAsset field); beam tracing perf is trivial at this scale.

## 3. Suggested production order
1. **Inksworn** — forces the strike-auth pipeline that P3 already owes; unarmed = fewest props; validates MetaHuman+decal material path.
2. **Sentinel** — first weapon prop (spear) + projectile framework prototype; Lyra MetaHuman re-dress proves bought-content reuse.
3. **Heir** — master katana set pays forward to 5+ roster slots; iai/Motion-Warping pushes animation tooling confidence.

## 4. Decisions (2026-12-14)

Clarifying questions were put to the user and timed out; standing rule applied — recommended options assumed, weighted toward high quality:

1. **Art target (assumed ✓):** MetaHuman-first for P4 speed — Lyra base already in-project (`/Game/EditableCharacters/Lyra`); stylize selectively later.
2. **First-3 order (assumed ✓):** Inksworn → Sentinel → Heir, as proposed in §3.
3. **Setting/IP (assumed per recorded plan decision):** identities are re-made (working names above are WIP proposals). If the user prefers keeping the original clan framework/names from `js/roster.js`, only this section changes — archetypes, kits and production order are unaffected. Flagged for confirmation at next contact; does not block P4 build work.
   **→ RESOLVED 2026-12-15 by user:** original names/themes retained ("names, sex, role, class, height, clan and build should be retained information; how you build them based on that is up to you"). The no-copy rule covers **assets only**. Authoritative identity table now lives in `fighter-identities.md`; working identities in §1–§2 above are historical. Engine side: `FSDFighterIdentity` on `ASDFighterCharacter` (supersedes FighterTag); first record filled for Togashi Yosai.