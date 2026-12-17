# Rokugan Showdown

Rokugan Showdown is a standalone, unofficial *Legend of the Five Rings* fighting game set in the world of
[Rokugan Traveler](https://github.com/akodoreign/Traveler). Pick one of 15 fighters and face a friend on
the same keyboard or on controllers, take on the CPU, or learn your moves in the Training Dojo.

![Hiruma Natsuko · Indigo Lamellar vs. Chihaya the Quick · Showdown / Field at Steppe Camp](docs/screenshots/steppe-camp.webp)

*Steppe Camp · Hiruma Natsuko · Indigo Lamellar vs. Chihaya the Quick · Showdown / Field*

[View all 15 fighters and 60 outfits in live matches](#in-game-screenshots)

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

## In-game screenshots

Captured at 1920 × 1080 in the Windows offline release **v0.91.2**. Each frame shows a live match with the original HUD. Select a screenshot to see it at full size.

**The Kaiu Wall** · Akodo Shizue · Gold Lamellar vs. Hida Sachiko · Wall Lamellar

[![Akodo Shizue · Gold Lamellar vs. Hida Sachiko · Wall Lamellar](docs/screenshots/kaiu-wall.webp)](docs/screenshots/kaiu-wall.webp)

**Kakita Dueling Garden** · Kitsuki Gendo · Ink Magistrate vs. Kakita Yasurugi · Showdown / Field

[![Kitsuki Gendo · Ink Magistrate vs. Kakita Yasurugi · Showdown / Field](docs/screenshots/kakita-dueling-garden.webp)](docs/screenshots/kakita-dueling-garden.webp)

**Temple of the Sacred Flame** · Katsuo the White Brother · Bell Procession vs. Isawa Haruki · Rain Shrine

[![Katsuo the White Brother · Bell Procession vs. Isawa Haruki · Rain Shrine](docs/screenshots/temple-of-the-sacred-flame.webp)](docs/screenshots/temple-of-the-sacred-flame.webp)

<details>
<summary>The Kaiu Wall · 3 matches</summary>

Akodo Shizue · Gold Lamellar vs. Hida Sachiko · Wall Lamellar

[![Akodo Shizue · Gold Lamellar vs. Hida Sachiko · Wall Lamellar](docs/screenshots/kaiu-wall.webp)](docs/screenshots/kaiu-wall.webp)

Kitsuki Gendo · Pine Black Haori vs. Isawa Haruki · Cinder-Prayer Robes

[![Kitsuki Gendo · Pine Black Haori vs. Isawa Haruki · Cinder-Prayer Robes](docs/screenshots/10-gendo-vs-haruki.webp)](docs/screenshots/10-gendo-vs-haruki.webp)

Sayo · Mountain Rain vs. Togashi Yosai · Arrowroot Pilgrim

[![Sayo · Mountain Rain vs. Togashi Yosai · Arrowroot Pilgrim](docs/screenshots/20-sayo-vs-yosai.webp)](docs/screenshots/20-sayo-vs-yosai.webp)

</details>

<details>
<summary>Kakita Dueling Garden · 3 matches</summary>

Kitsuki Gendo · Ink Magistrate vs. Kakita Yasurugi · Showdown / Field

[![Kitsuki Gendo · Ink Magistrate vs. Kakita Yasurugi · Showdown / Field](docs/screenshots/kakita-dueling-garden.webp)](docs/screenshots/kakita-dueling-garden.webp)

Kakita Yasurugi · Crane Duelist vs. Akodo Shizue · Garrison Captain

[![Kakita Yasurugi · Crane Duelist vs. Akodo Shizue · Garrison Captain](docs/screenshots/11-yasurugi-vs-shizue.webp)](docs/screenshots/11-yasurugi-vs-shizue.webp)

Hida Sachiko · Wall Repairs vs. Akodo Shogen · Showdown / Field

[![Hida Sachiko · Wall Repairs vs. Akodo Shogen · Showdown / Field](docs/screenshots/21-sachiko-vs-shogen.webp)](docs/screenshots/21-sachiko-vs-shogen.webp)

</details>

<details>
<summary>Mountain Monastery · 3 matches</summary>

Togashi Yosai · Ise Zumi vs. Togashi Akuro · Roadside Ascetic

[![Togashi Yosai · Ise Zumi vs. Togashi Akuro · Roadside Ascetic](docs/screenshots/04-yosai-vs-akuro.webp)](docs/screenshots/04-yosai-vs-akuro.webp)

Shosuro Mitsue · Household Disguise vs. Ide Tamotsu · Caravan Rider

[![Shosuro Mitsue · Household Disguise vs. Ide Tamotsu · Caravan Rider](docs/screenshots/12-mitsue-vs-tamotsu.webp)](docs/screenshots/12-mitsue-vs-tamotsu.webp)

Togashi Akuro · Showdown / Field vs. Katsuo the White Brother · Showdown / Field

[![Togashi Akuro · Showdown / Field vs. Katsuo the White Brother · Showdown / Field](docs/screenshots/22-akuro-vs-katsuo.webp)](docs/screenshots/22-akuro-vs-katsuo.webp)

</details>

<details>
<summary>The Ford Camp · 3 matches</summary>

Kakita Rensei · Snow-Diamond Kimono vs. Akodo Shogen · Lion Veteran

[![Kakita Rensei · Snow-Diamond Kimono vs. Akodo Shogen · Lion Veteran](docs/screenshots/05-rensei-vs-shogen.webp)](docs/screenshots/05-rensei-vs-shogen.webp)

Sayo · Young Sayo vs. Togashi Yosai · High House Vigil

[![Sayo · Young Sayo vs. Togashi Yosai · High House Vigil](docs/screenshots/13-sayo-vs-yosai.webp)](docs/screenshots/13-sayo-vs-yosai.webp)

Hiruma Natsuko · Ember Drill vs. Kakita Rensei · Stillwater Dojo

[![Hiruma Natsuko · Ember Drill vs. Kakita Rensei · Stillwater Dojo](docs/screenshots/23-natsuko-vs-rensei.webp)](docs/screenshots/23-natsuko-vs-rensei.webp)

</details>

<details>
<summary>Temple of the Sacred Flame · 3 matches</summary>

Katsuo the White Brother · Bell Procession vs. Isawa Haruki · Rain Shrine

[![Katsuo the White Brother · Bell Procession vs. Isawa Haruki · Rain Shrine](docs/screenshots/temple-of-the-sacred-flame.webp)](docs/screenshots/temple-of-the-sacred-flame.webp)

Hida Sachiko · Fortress Drill vs. Kakita Yasurugi · Showdown / Default

[![Hida Sachiko · Fortress Drill vs. Kakita Yasurugi · Showdown / Default](docs/screenshots/14-sachiko-vs-yasurugi.webp)](docs/screenshots/14-sachiko-vs-yasurugi.webp)

Kitsuki Gendo · Lantern Archive vs. Akodo Shizue · Dust Ring

[![Kitsuki Gendo · Lantern Archive vs. Akodo Shizue · Dust Ring](docs/screenshots/24-gendo-vs-shizue.webp)](docs/screenshots/24-gendo-vs-shizue.webp)

</details>

<details>
<summary>Rooftops of Ryoko Owari · 3 matches</summary>

Shosuro Mitsue · Scorpion Agent vs. Ide Tamotsu · Unicorn Emissary

[![Shosuro Mitsue · Scorpion Agent vs. Ide Tamotsu · Unicorn Emissary](docs/screenshots/06-mitsue-vs-tamotsu.webp)](docs/screenshots/06-mitsue-vs-tamotsu.webp)

Akodo Shogen · Showdown / Default vs. Chihaya the Quick · Showdown / Default

[![Akodo Shogen · Showdown / Default vs. Chihaya the Quick · Showdown / Default](docs/screenshots/15-shogen-vs-chihaya.webp)](docs/screenshots/15-shogen-vs-chihaya.webp)

Isawa Haruki · Windward Retreat vs. Shosuro Mitsue · Rooftop Courier

[![Isawa Haruki · Windward Retreat vs. Shosuro Mitsue · Rooftop Courier](docs/screenshots/25-haruki-vs-mitsue.webp)](docs/screenshots/25-haruki-vs-mitsue.webp)

</details>

<details>
<summary>Steppe Camp · 3 matches</summary>

Hiruma Natsuko · Indigo Lamellar vs. Chihaya the Quick · Showdown / Field

[![Hiruma Natsuko · Indigo Lamellar vs. Chihaya the Quick · Showdown / Field](docs/screenshots/steppe-camp.webp)](docs/screenshots/steppe-camp.webp)

Katsuo the White Brother · Showdown / Default vs. Hiruma Natsuko · Breakwater Watch

[![Katsuo the White Brother · Showdown / Default vs. Hiruma Natsuko · Breakwater Watch](docs/screenshots/16-katsuo-vs-natsuko.webp)](docs/screenshots/16-katsuo-vs-natsuko.webp)

Ide Tamotsu · Winter Crossing vs. Sayo · Apothecary Stall

[![Ide Tamotsu · Winter Crossing vs. Sayo · Apothecary Stall](docs/screenshots/26-tamotsu-vs-sayo.webp)](docs/screenshots/26-tamotsu-vs-sayo.webp)

</details>

<details>
<summary>Herb-Village Bridge · 3 matches</summary>

Sayo · Road Herbalist vs. Hiruma Natsuko · Reedbank Recon

[![Sayo · Road Herbalist vs. Hiruma Natsuko · Reedbank Recon](docs/screenshots/07-sayo-vs-natsuko.webp)](docs/screenshots/07-sayo-vs-natsuko.webp)

Kakita Rensei · Frost Pass vs. Kitsuki Gendo · Mountain Ledger

[![Kakita Rensei · Frost Pass vs. Kitsuki Gendo · Mountain Ledger](docs/screenshots/17-rensei-vs-gendo.webp)](docs/screenshots/17-rensei-vs-gendo.webp)

Togashi Yosai · Mountain Ablution vs. Hida Sachiko · Barracks Off Duty

[![Togashi Yosai · Mountain Ablution vs. Hida Sachiko · Barracks Off Duty](docs/screenshots/27-yosai-vs-sachiko.webp)](docs/screenshots/27-yosai-vs-sachiko.webp)

</details>

<details>
<summary>The White Squid Shrine · 3 matches</summary>

Chihaya the Quick · The Quick / Shadow Kit vs. Kakita Rensei · Moonlit Audience

[![Chihaya the Quick · The Quick / Shadow Kit vs. Kakita Rensei · Moonlit Audience](docs/screenshots/08-chihaya-vs-rensei.webp)](docs/screenshots/08-chihaya-vs-rensei.webp)

Akodo Shizue · Harvest Assembly vs. Isawa Haruki · Sun Gate Rite

[![Akodo Shizue · Harvest Assembly vs. Isawa Haruki · Sun Gate Rite](docs/screenshots/18-shizue-vs-haruki.webp)](docs/screenshots/18-shizue-vs-haruki.webp)

Kakita Yasurugi · Winter Crane Court vs. Akodo Shogen · Winter Watch

[![Kakita Yasurugi · Winter Crane Court vs. Akodo Shogen · Winter Watch](docs/screenshots/28-yasurugi-vs-shogen.webp)](docs/screenshots/28-yasurugi-vs-shogen.webp)

</details>

<details>
<summary>Plains of Thunder · 3 matches</summary>

Togashi Akuro · Showdown / Default vs. Katsuo the White Brother · The White Brother

[![Togashi Akuro · Showdown / Default vs. Katsuo the White Brother · The White Brother](docs/screenshots/09-akuro-vs-katsuo.webp)](docs/screenshots/09-akuro-vs-katsuo.webp)

Shosuro Mitsue · Lantern Festival vs. Ide Tamotsu · Treaty Audience

[![Shosuro Mitsue · Lantern Festival vs. Ide Tamotsu · Treaty Audience](docs/screenshots/19-mitsue-vs-tamotsu.webp)](docs/screenshots/19-mitsue-vs-tamotsu.webp)

Togashi Akuro · Ash Vigil vs. Chihaya the Quick · Harbor Relay

[![Togashi Akuro · Ash Vigil vs. Chihaya the Quick · Harbor Relay](docs/screenshots/29-akuro-vs-chihaya.webp)](docs/screenshots/29-akuro-vs-chihaya.webp)

</details>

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

## Rokugan Showdown combat guide

Inputs use action names: **A** is light slash, **B** is medium slash, **C** is heavy slash, **D** is light kick, and **HK** is heavy kick. See [Controls](#controls) for keyboard bindings and Modern, Classic, and custom controller layouts. **Toward** and **away** are relative to your opponent; **near** and **far** move across the depth of the arena.

### Footwork and defense

- **Walk, dash, or backstep.** Hold near or far to keep sidestepping; combine depth with toward or away to walk diagonally. Double-tap toward to dash or away to backstep. Neither double-tap uses the Evade button.
- **Dodge or roll.** Tap **Evade** with near or far to dodge sideways, or with toward or away to roll. With no direction, you dodge near. If you hold both a depth and a toward/away direction, depth takes priority. Dodges and rolls briefly avoid hits, but you can be hit at the start or during recovery, even if you hold back. Holding Evade does not repeat it.
- **Guard for the attack.** Hold away to block. Hold down and away against lows; stay standing against jump attacks.

### Strikes and counters

- **Slashes.** Heavy slashes hit hard but start slowly and leave you open if you miss. Two normal weapon strikes can clash when both would connect on the same frame. Kicks and bare-handed strikes do not trigger a weapon clash.
- **Kicks.** Standing **D** is a quick mid; **down + D** is a quick low. Neutral **HK** is a slower, longer-reaching mid; **down + HK** is a low sweep that knocks down on hit. Both have enough recovery to punish on block or miss. In the air, either kick button gives you the same jump kick. HK does not trigger specials.
- **Tracking strike.** Press **toward + HK** while standing to catch an opponent's sideways dodge. It's a short-range mid: it can be blocked, and a backward roll can still carry the opponent out of reach.
- **Rising mid.** Release down and tap **B** as you rise from crouch. Try it after blocking a low. Keep holding down if you want your regular crouching medium instead.

### Grasp, throw, and escape

- **Catch first, throw second.** At close range, press **toward or away + C** to grasp. The catch deals no damage. Release **C**, then press it again with toward or away to choose the throw direction; a second press without a direction throws forward. If you wait too long, the opponent gets free unharmed. Fighters who start bare-handed have a longer catch window; getting disarmed doesn't give you that advantage.
- **Break an ordinary grasp.** Tap **A** as soon as you're caught. The break needs a fresh press during the opening window; holding A in advance won't work. This does not break command grabs.

### Rage, taunts, and disarms

- **Rage and supers.** Taking damage builds Rage (怒). A full gauge starts a 10-second Rage window and boosts damage by 30%. Press **C + D** or your mapped **Super** button during Rage to spend it on your fighter's super.
- **Taunt for meter.** From standing neutral, press **A + B** together (default P1: **J + K**; Xbox: **X + Y**; PlayStation: **□ + △**). Finish the one-second gesture to earn **15 Rage**. You can't guard during it; a hit or grasp interrupts the gesture and cancels the bonus. Holding the buttons won't repeat it, and a taunt won't extend active Rage. Intro and victory gestures don't award meter.
- **Recover your weapon.** A landed super disarms a weapon user who survives the hit. Fight bare-handed until you can move close to the dropped weapon while grounded and free to act; pickup is automatic.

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
python tools\build_windows.py --commit HEAD Rokugan-Showdown.91-Windows-x64.zip
```

## Support

Showdown is free. If you enjoy it and want to support my work, you can [buy me a coffee](https://buymeacoffee.com/akodoreign).
