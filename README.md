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
- Hold back to guard, and crouch to guard low attacks. Jump attacks must be guarded standing.
- 6+C is a throw. 66 dashes forward and 44 backsteps.

## Controls

| | Player 1 | Player 2 | Xbox | PlayStation |
|---|---|---|---|---|
| Move | WASD | Arrows | stick / D-pad | stick / D-pad |
| A light slash | J | Num1 / , | X | □ |
| B medium slash | K | Num2 / . | Y | △ |
| C heavy slash | L | Num3 / / | B, RB | ○, R1 |
| D kick | ; or U | Num0 / R-Shift | A, LB | ✕, L1 |
| Super | L+; | | RT | R2 |
| Pause | Esc | | Menu | Options |

Controllers are assigned in order of connection. You can reassign them under **Controls**. Hits make the
controller rumble.

## Fighter models

By default, fights, character select and the [attract demo](demo.html) use the same pre-rendered 3D fighters.
Their shading and costumes are baked into the fight frames. Character lighting lifts those frames without
brightening the arena. Heavy hits detach pieces of the outer garment, revealing the matching covered body
underneath. Detached pieces come from the newly torn area of the current pose, and motion trails
retain the outfit damage from the frame they echo. The last stage shows the authored wraps.
Knockdowns now carry the fighters backward into a grounded fall and a kneeling recovery. Walks,
strikes, guards and casts use the existing art and follow combat timing, including hitstop.
Jumps extend on takeoff, tuck at the apex, and bend the knees on landing. The landing pose
also follows an aerial attack and never delays the next input.
Dashes lean into the run and brace at the end; backsteps tuck in the air and bend on
touchdown. Neither animation changes movement distance or recovery timing.
Multi-hit rushes shift weight between swings, show the strike on contact, and settle
after the final swing without adding attack frames.
Counters brace while the window is open. An untriggered stance unwinds, while a
successful counter shows the strike through hitstop and plants before returning to idle.
Hiruma uses her own heavy strike when the spin pose is missing from her partial atlas.
Grounded attacks use the fighter's own poses and different weight shifts for punches,
staff strikes, spear thrusts, club swings, and blade cuts. Tamotsu uses his yumi like
a staff for close-range attacks and draws it upright to shoot.
Idle head and hand movement follows simulation ticks, so it pauses through hitstop.
Blocks show the closed guard on contact. Rush supers use their move-specific
stances when the atlas has them, and keep the fighter's original super poses otherwise.
Knockdowns tuck before impact and settle on the floor. Wake-up rolls into a braced
crouch before standing, without changing recovery or invulnerability.
Ide Tamotsu's Horse-Archer's Shot uses his own upright yumi in a draw, hold and release sequence.
The nocked arrow disappears on the same tick the projectile spawns. After repacking Tamotsu's
original atlas, run `python tools/archery_shot.py` to regenerate the paired archery pages.

Hiruma Natsuko is playable with her corrected face, all combat key poses, both clothing layers and
the full idle and walk cycles. Her recovered atlas contains 201 of 525 frames; missing transition
frames use the nearest available pose. Her select confirmation keeps her face visible without
changing her victory pose in a match. Kakita Rensei has only three recovered poses and is select-preview only.
The attract tour opens with Hida versus Mitsue; if a later bout cannot load, it identifies the failed bout
and continues. It does not substitute a different character. The Windows packager rejects incomplete atlases.

Old links with `?fighters=live` or `?sprites=2d` now use the same fight atlases as the default game.
Mitsue, Tamotsu, and Sachiko's lower garments taper as their legs come together and
keep their original clearance on wide strikes. Sachiko’s ready stance drops the
front hem and covers the rear boot shaft while leaving the sole exposed. Mitsue
has a closer sash and sleeves, with her short ponytail resting over the shirt.
To regenerate a fit from a fresh,
unmodified atlas pack, run
`python -X utf8 tools/fit_atlas_hem.py <output-dir> --actor <id> --bake`.
Install the generated `hem_*.webp` patches, any `hair_*.webp` patches, and
`meta.json` alongside the original pages. The patches keep the original atlas
and covered-body pages and frame coordinates in place.
Landed heavy hits progress
each fighter's clothes from intact to torn, shredded and finally opaque wraps. Damage carries between rounds;
both fighters are down to wraps at the end of round two. A blocked heavy or a light hit does not tear clothing.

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
| Default fighters | `tools/render3d.py` renders the original meshes to the fight atlases in `assets/sprites3d/`. Menus read their idle and victory frames directly. |
| Fighter source art | Hunyuan3D originals, body, outfit and equipment GLBs in `art/True3d/`, retained for authoring. |
| 10 arenas | SDXL concept dioramas (`tools/gen_arena_refs.py`), cut out of their backgrounds (`tools/key_refs.py`), then turned into textured GLBs by Hunyuan3D 2.0 (`C:\AI\comfy-3d\queue.py`) → `assets/arenas/` |
| Fighter sprites | ComfyUI SDXL with IPAdapter PLUS locked to one baseline per fighter (made from their bust), plus ControlNet Union OpenPose and a weapon line from `tools/rig2d.py`. BiRefNet cuts each frame out of its background. Built with `tools/gen_sprites.py` → `assets/sprites/` |
| 10 soundtracks | `tools/gen_showdown_music.py`, one original theme per arena with no tune reused. It uses the RPG's instrument library read-only and is checked with the RPG's `music_census.py` layer checker → `assets/music/` |
| Portraits | The RPG's dialogue busts, copied to `assets/busts/` |

To regenerate the sprites:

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
