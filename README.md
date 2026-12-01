# Rokugan Showdown

Rokugan Showdown is a fan-made weapon fighter in the spirit of Samurai Shodown, set in the world of Rokugan
Traveler. It is a standalone game and does not modify the RPG. To hook it into the RPG later, see
[INTEGRATION.md](INTEGRATION.md).

**Play:** double-click `Play Showdown.bat`, which serves this folder on http://localhost:8765 and opens it in your
browser. Any static web server also works.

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

## Live 3D fighters

Matches load the original meshes and textures for the two selected fighters. Bodies and layered outfits keep their
4K textures. Weapons and costume pieces are separate from the body and follow the combat poses.

In character select, click **Outfit** below the fighter portrait or press Q for player one, ] for player two, or
R3 on a controller. Alternate outfits are available to their assigned wearers. Add `?sprites=2d` to the game URL
to use the 2D sprite renderer.

## Modes

- **Arcade (Road of Blades):** six fights followed by Togashi Akuro on the Plains of Thunder.
- **Versus (2 players):** two players on one keyboard, or keyboard plus controller.
- **Versus CPU:** one player against a CPU opponent.
- **Training Dojo:** health refills between exchanges and there is no timer.

There are four difficulty levels.

## How the assets were made

| Asset | Pipeline |
|---|---|
| Live 3D fighters | Hunyuan3D bodies, fitted outfit sections and equipment GLBs in `art/True3d/`. Run `python tools/export_live_rig.py` after changing the base meshes or the authored combat poses. |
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
