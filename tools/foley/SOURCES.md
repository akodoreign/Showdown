# Showdown combat Foley

`tools/combat_foley.py` trims these recordings around their transients, filters for scale and material, and layers the results into the game’s effects. Run `python tools/gen_sfx.py` with NumPy, SciPy, soundfile, and FFmpeg to regenerate the Ogg bank. The input files here are the public high-quality audio renditions. The two fighter lock-in hits use the existing recorded taiko library and are mixed by `tools/gen_sfx.py`.

| File | Recording | License |
| --- | --- | --- |
| `blade.mp3` | [Swoosh by PorkMuncher](https://freesound.org/people/PorkMuncher/sounds/263595/) | CC0 |
| `shaft.mp3` | [Short Swooshes2 by CapsLok](https://freesound.org/people/CapsLok/sounds/181906/) | CC0 |
| `steel.mp3` | [Hollow Metal Pipe Hits by Zott820](https://freesound.org/people/Zott820/sounds/271170/) | CC0 |
| `bladeTap.mp3` | [Sword Tap by Foxfire-](https://freesound.org/people/Foxfire-/sounds/844258/) | CC0 |
| `bladeDrop.mp3` | [Metal blade drop by draftcraft](https://freesound.org/people/draftcraft/sounds/434332/) | CC0 |
| `armor.mp3` | [Saddle Leather and Chains by craigsmith](https://freesound.org/people/craigsmith/sounds/481925/) | CC0 |
| `coin.mp3` | [Coin flip by Raventhornn](https://freesound.org/people/Raventhornn/sounds/181189/) | CC0 |
| `wood.mp3` | [Wooden Thud by Breviceps](https://freesound.org/people/Breviceps/sounds/449955/) | CC0 |
| `draw.mp3` | [Sword Draw, Fast by Foxfire-](https://freesound.org/people/Foxfire-/sounds/844256/) | CC0 |
| `cloth.mp3` | [Cotton clothes rustling by khenshom](https://freesound.org/people/khenshom/sounds/481075/) | CC0 |
| `body.mp3` | [Punching Bag by bufoaudio](https://freesound.org/people/bufoaudio/sounds/730483/) | CC0 |
| `slice.mp3` | [Celery snaps by ericnorcross81](https://freesound.org/people/ericnorcross81/sounds/574752/) | CC0 |
| `bow.mp3` | [Bow Release by Ali_6868](https://freesound.org/people/Ali_6868/sounds/384915/) | CC0 |
| `arrow.mp3` | [Arrow Impact 1 by Ali_6868](https://freesound.org/people/Ali_6868/sounds/384914/) | CC0 |
| `ignition.mp3` | [Bonfire Being Lit by samararaine](https://freesound.org/people/samararaine/sounds/186374/) | CC0 |
| `crackle.mp3` | [Fire, Campfire, Bonfire by yaros_nov](https://freesound.org/people/yaros_nov/sounds/434026/) | CC0 |
| `water.mp3` | [Big Water Splash by qubodup](https://freesound.org/people/qubodup/sounds/442773/) | CC0 |
| `wings.mp3` | [Bird Wings Flapping by craigsmith](https://freesound.org/people/craigsmith/sounds/479605/) | CC0 |
| `dust.mp3` | [Flowing Sand by SteveMeli](https://freesound.org/people/SteveMeli/sounds/215006/) | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). The game uses trimmed, filtered segments in a new mix. |
