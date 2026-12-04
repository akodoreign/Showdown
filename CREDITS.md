# Credits

Rokugan Showdown is an unofficial, non-commercial fan game. Legend of the Five Rings and its setting
belong to their respective rights holders. This project is not affiliated with or endorsed by them.
Original portraits and other material reused from [Rokugan Traveler](https://github.com/akodoreign/Traveler)
retain their [upstream notices](https://github.com/akodoreign/Traveler/blob/main/NOTICE.md) and
[Apache 2.0 license](LICENSE-Traveler.txt); that license does not cover the setting or other third-party material.

The renderer and GLTF utilities in `vendor/` are from [three.js r160](https://github.com/mrdoob/three.js/tree/r160),
distributed under the [MIT license](vendor/THREE-LICENSE.txt). Individual combat Foley credits and licenses
are listed in [tools/foley/SOURCES.md](tools/foley/SOURCES.md).

The current Windows launcher is written in Rust and uses the installed Microsoft Edge WebView2
Runtime. The portable package includes the WebView2 loader; this game's credits
are under `game/CREDITS.md`. The older `.010` Windows release used Electron and Chromium.

## Real instrument recordings (music)
The arena themes play one-shots cut from Freesound recordings, used through the RPG's instrument library
(`../tools/gen_music.py`, `../_art/sources/real_instruments/`, full list in its CREDITS.md). These require attribution:

- Tsuzumi / otsuzumi / kakko hit: [125-Tsuzumi.wav](https://freesound.org/people/klemmy/sounds/203346/) by klemmy, CC BY 3.0
- Taiko hit (shime-daiko, tsuke board): [123-Taiko-Open.wav](https://freesound.org/people/klemmy/sounds/203344/) by klemmy, CC BY 3.0
- O-daiko hit: [TAIKO DRUM 001.wav](https://freesound.org/people/sandyrb/sounds/82712/) by sandyrb, CC BY 4.0

The taiko and suzu recordings by Anuj_Shrestha1 and DiSK are CC0 (public domain). (The shamisen, koto, kotsuzumi
and clapper recordings are no longer used: removed from the music at the user's request.)

## Voices
Fighter voices are synthesized with Qwen3-TTS (Qwen3-TTS-12Hz-1.7B-VoiceDesign and -Base, Apache 2.0), voices designed
from text descriptions of each character (`tools/gen_voices.py`).

## Depth and pose models
Depth Anything V2 (stage parallax) and ViTPose-Plus (sprite joints), run locally.
