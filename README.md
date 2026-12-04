# Rokugan Showdown

Rokugan Showdown is a standalone, unofficial *Legend of the Five Rings* fighting game set in the world of
[Rokugan Traveler](https://github.com/akodoreign/Traveler). Pick one of 15 fighters and face a friend on
the same keyboard or on controllers, take on the CPU, or learn your moves in the Training Dojo.

## Play

**Windows x64:** download the Windows ZIP from [Releases](https://github.com/akodoreign/Showdown/releases),
extract the **entire** ZIP to one folder, and open **Rokugan Showdown.exe**. The Rust launcher uses the
Microsoft Edge WebView2 Runtime on Windows. The fighters, stages and audio are local; no Python, Node.js or
internet connection is needed to play once the runtime is installed. Open **Play Demo.bat** in the extracted
folder for the offline attract tour. The EXE is unsigned. A SHA-256 checksum is provided alongside the download.

**From source:** download and extract the [game source ZIP](https://github.com/akodoreign/Showdown/archive/refs/heads/main.zip),
or clone this repository. On Windows with Python 3 installed, double-click `Play Showdown.bat`.
On macOS or Linux, run `python3 tools/serve.py` in the extracted folder and open
[the game](http://127.0.0.1:8765/index.html) in a browser with WebGL enabled.
Open [the attract demo](http://127.0.0.1:8765/demo.html) on the same server to watch the CPU tour.
Keep the server running while you play; opening `index.html` directly will not load the fighters.
You do not need Traveler installed.

## Fighters

The roster has fifteen fighters: the nine travelers, Hida Sachiko, and five human bosses. Each has their in-game
weapon, a look based on their dialogue bust, four special moves and one super. All five moves come from their
in-game skills.

| Fighter | Weapon | ↓↘→ S | ↓↙← S | →↓↘ S | ↓↓ S | Super (Rage, C+D) |
|---|---|---|---|---|---|---|
| Hiruma Natsuko | yari | Hiruma Spear Throw | Razor's Edge | Striking as Wind | Troll-Breaker | Veil of Spirits |
| Kakita Rensei | katana | Iaijutsu: Strike | Thrown Tanto | Watchful Falcon | Iaijutsu: Focus | Strike with No Thought |
| Kitsuki Gendo | bō + jitte | Niten Flurry | Interrogate | Thunder and Steel | Deduce | Victory of the River |
| Akodo Shizue | katana | Lion's Charge | The Soul's Roar | Striking as Fire | Command | Akodo's Final Lesson |
| Isawa Haruki | bo | The Fury of Osano-wo | Bo of Water | Tempest of Air | Path to Inner Peace | Void Bolt |
| Shosuro Mitsue | tanto | Shuriken Fan | Metsubishi | Poisoned Edge | Vanish | The Shadow Has No Soul |
| Ide Tamotsu | yumi | Horse-Archer's Shot | Barter Coin | When the Veil Moves | Words of Peace | Song of the Ki-Rin |
| Sayo | katana | The Wind Technique | Bitter Root | Wolf's Bite | Field Dressing | Dashed upon the Stones |
| Togashi Yosai | fists (tattoos) | Dragon's Breath | Raven Tattoo | Fire Fist | Arrowroot | Breath of the Fire Dragon |
| Hida Sachiko | tetsubo | Shards of Earth | Two Pincers, One Mind | Tetsubo Crush | The Mountain Does Not Move | The Mountain Does Not Fall |
| Kakita Yasurugi (boss) | katana | Way of the Crane | Kakita's First Stance | Victory of the Wind | Standing on the Heavens | One Strike Blade |
| Akodo Shogen (boss) | katana | Fury Without End | The Soul's Roar | Striking as Fire | Matsu's Vengeance | Read the Field |
| Togashi Akuro (boss) | fists (tattoos) | Tiger Tattoo | Wasp Tattoo | Void Fist | Crab Tattoo | Kharmic Strike |
| Chihaya the Quick (boss) | kodachi | Gale Rush | Throw Net | Spray Flip | Pirate Charm | Quicker than Rumor |
| Katsuo the White Brother (boss) | nodachi | Blood-ink Brush | Command the Taint | Drain Blood | Fake Charm | Tide of the White Squid |

S is any slash button. A light slash makes a special shorter and quicker; a heavy slash makes it longer, faster or
farther-reaching.

## Samurai Shodown rules

- Heavy slashes are slow but do huge damage, and two normal slashes that meet on the same frame clash.
- Taking damage fills the Rage gauge (怒). A full gauge starts 10 seconds of Rage, with 30% more damage and the
  super on C+D. A super that lands knocks the opponent's weapon away. A disarmed fighter fights bare-handed until
  they walk over the weapon to pick it up.
- **Taunt:** From standing neutral, press **A + B** (light + medium slash) together. Default P1: **J + K**; Xbox: **X + Y**; PlayStation: **□ + △**. Finish the one-second gesture to gain **15 Rage**. A hit or grab interrupts it: no taunt bonus. Holding the buttons does not repeat it, and taunting cannot extend active Rage.
- Hold back to guard, and crouch to guard low attacks. Jump attacks must be guarded standing.
- Every fighter has four grounded kicks: **D** is a quick mid, **↓ + D** is a quick low, **HK** is a slower,
  longer-reaching mid, and **↓ + HK** is a low sweep that knocks down on hit. Both heavy kicks leave time for
  a punish on block or whiff. In the air, either kick button uses the existing jump kick. HK never triggers a special.
- **Grasp and throw:** At close range, press **left or right + C** (heavy slash) to grasp. Once you have the opponent, release C and press it again with **left or right** to choose which way to throw. If you wait too long, the opponent gets free. Natural fist fighters get a longer window to catch an opponent; losing a weapon does not grant that bonus. The catch is not a dice roll.
- **Throw break:** Tap light slash just after an ordinary grasp catches you. Holding the button beforehand does not count. This does not break command grabs.
- **Tracking strike:** Press **toward + Heavy Kick** while standing for a blockable mid that catches a lateral dodge. It has limited reach; a backward roll can still escape. Neutral Heavy Kick and down + Heavy Kick are unchanged.
- **Rising mid:** Release crouch and tap **medium slash** as you stand. Use it after guarding a low; keep holding down for your usual crouching medium instead.
- 66 dashes forward and 44 backsteps.
- Tap **Evade** while holding a depth direction to dodge near or far, or while holding toward/away to roll.
  Neutral Evade dodges near; depth wins if both directions are held. Both moves briefly avoid hits, but their
  startup and recovery are vulnerable, even if you hold back. Holding Evade does not repeat the move.

## Controls

| | Player 1 | Player 2 | Xbox | PlayStation |
|---|---|---|---|---|
| Move | WASD | Arrows | stick / D-pad | stick / D-pad |
| Step far / near | R / F | Num8 / Num5 or O / P | right stick ↑ / ↓ | right stick ↑ / ↓ |
| Evade | I | Num4 | LT | L2 |
| A light slash | J | Num1 / , | X | □ |
| B medium slash | K | Num2 / . | Y | △ |
| C heavy slash | L | Num3 / / | RB | R1 |
| D light kick | ; or U | Num0 / R-Shift | A, LB | ✕, L1 |
| HK heavy kick | H | Num6 | B | ○ |
| Super | L+; | | RT | R2 |
| Pause | Esc | | Menu | Options |

The table shows **Modern**, the default when no controller bindings are saved. In **Controls → Controller layout**,
use the selector or D-pad left/right to switch to **Classic**: B/○ or RB/R1 for heavy slash, left-stick click for heavy kick.
Switching presets never erases your saved bindings; select **Saved custom** to return to them. Existing saved bindings stay active on upgrade.
Directional moves use the same attack as before: down + heavy kick sweeps; toward or away + heavy slash starts a close grasp.
Remap HK separately for either keyboard player or the controller in **Controls**. Controllers are assigned in order of connection;
you can reassign them under **Controls**. Hits make the controller rumble.

## Fighter models

Fights, character select and the [attract demo](demo.html) load the original
`art/True3d/<id>/<id>_base.glb` for every one of the 15 fighters, including Natsuko and Rensei.
The original model files and textures are unchanged. `js/live-skin.js` binds their surfaces to
the fighter-specific 3D joints in `js/showdown-rig.json`; the live animator drives combat poses.
Each fighter's own weapon GLBs are mounted using `weapons/fit.json`, including offhand equipment,
scabbards, Tamotsu's bow and nocked arrow. Yosai and Akuro fight bare-handed.

There are no atlas fighters, alternate combat bodies, replacement clothing meshes or sprite fallbacks.
Original models keep their own appearance throughout the fight; the former clothing-tear and costume
layers are not applied. Missing models, rigs or weapons report a load error instead of substituting art.
Old `?fighters=live` and `?sprites=2d` links use this same True3D renderer.

Test all four kick inputs, hitboxes, guard responses and recovery across the roster without a browser:
`node --test tools/playtest/kick-gameplay.mjs`.

With the source server running, verify the full roster with system Chrome:
`python tools/playtest/true3d_fighters.py http://127.0.0.1:8765`.
This requires the Python `playwright` package; an optional second argument saves match screenshots.

Historical wardrobe references: [Roster](tools/playtest/wardrobe-evidence/lineup-roster.webp) ·
[Field outfits](tools/playtest/wardrobe-evidence/lineup-field.webp) ·
[Special outfits](tools/playtest/wardrobe-evidence/lineup-specials.webp)

## Modes

- **Arcade (Road of Blades):** six fights followed by Togashi Akuro on the Plains of Thunder.
- **Versus (2 players):** two players on one keyboard, or keyboard plus controller.
- **Versus CPU:** one player against a CPU opponent.
- **Training Dojo:** health refills between exchanges and there is no timer.

There are four difficulty levels.

## How the assets were made

| Asset | Pipeline |
|---|---|
| Default fighters | Original `art/True3d/<id>/<id>_base.glb` files, rigged and animated directly in the engine by `js/live-skin.js` and `js/live-fighter.js`. |
| Fighter source art | Hunyuan3D originals and weapon GLBs in `art/True3d/`. Separate outfit references remain authoring-only, not in-game meshes. |
| 10 arenas | SDXL concept dioramas (`tools/gen_arena_refs.py`), cut out of their backgrounds (`tools/key_refs.py`), then turned into textured GLBs by Hunyuan3D 2.0 (`C:\AI\comfy-3d\queue.py`) → `assets/arenas/` |
| Historical fighter sprites | ComfyUI SDXL with IPAdapter PLUS and ControlNet Union OpenPose. `assets/sprites/` remains authoring reference data, not a runtime fighter source. |
| 10 soundtracks | `tools/gen_showdown_music.py`, one original theme per arena with no tune reused. It uses the RPG's instrument library read-only and is checked with the RPG's `music_census.py` layer checker → `assets/music/` |
| Portraits | The RPG's dialogue busts, copied to `assets/busts/` |

To regenerate the historical authoring sprites (not used by the game):

```
python tools/gen_sprites.py baseline <id>
python tools/gen_sprites.py pick <id> <seed>
python tools/gen_sprites.py frames <id>
python tools/gen_sprites.py sync
python tools/gen_sprites.py pack <id>
```

See [credits and licenses](CREDITS.md) for asset attribution and [integration notes](INTEGRATION.md)
for the optional hooks into Traveler.

## Building the Windows download

Follow the [Rust desktop build instructions](desktop/README.md) to set up the Windows toolchain.
The packager reads the committed game files and writes a portable ZIP plus a SHA-256 checksum:

```powershell
python tools\build_windows.py --commit HEAD Rokugan-Showdown.011-Windows-x64.zip
```

## Support

Showdown is free. If you enjoy it and want to support my work, you can [buy me a coffee](https://buymeacoffee.com/akodoreign).
