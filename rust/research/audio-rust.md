# audio-rust.md — WebAudio graph → Rust audio (unit U5)

Status: RESEARCH COMPLETE 2026-12-05. Every repo fact below was measured this session against the
working tree (branch `Qwen-4-test`) with targeted grep/sed/python/ffprobe; no game code modified.
External facts cite primary sources only (docs.rs pages, crate READMEs/changelogs on GitHub,
crates.io API). Scope: U5 (audio graph) — `js/audio.js` + its call sites → a Rust audio module in
the native winit+wgpu app (ADR-001), cross-platform from day one (ADR-005), Windows primary dev.
Prereq: read this file before porting any U5 unit (MAP.md kit rule).

Decision in one line: **use `kira` 0.12 (cpal backend, symphonia decoding — both already in its
default features) with three mixer sub-tracks (sfx / voice / music) under a main track carrying a
compressor effect, `StaticSoundData` for the fully-loaded SFX+voice libraries, `StreamingSoundData`
with a whole-file `loop_region` for BGM, and `Tween`s replacing the JS `setInterval` duck poller —
`rodio` is the fallback but is mid-engine-rewrite, and the `paw` crate named in the task brief does
not exist as an audio crate anymore.**

---

## 1. Current graph (measured)

### 1.1 Topology — two systems, not one

The JS "WebAudio graph" is actually **two playback systems** side by side
(`js/audio.js`, 200 lines):

1. **WebAudio graph** (SFX + voices), created lazily on first user gesture
   (`js/audio.js:67-77` unlock listeners; `init()` at `:88-104`):

   ```
   AudioBufferSourceNode ──► GainNode(gain) ──► [StereoPanner(pan)] ──► bus
   buses:
     master   (GainNode, gain = sfxVol, default 0.8)   ──► comp ──► destination
     voiceBus (GainNode, gain = voiceVol, default 0.9) ──► comp
   comp = DynamicsCompressorNode:
     threshold -14 dB, knee 10, ratio 4, attack 0.003 s, release 0.18 s   (js/audio.js:92-93)
   ```

   Per-voice chain is built in `play()` (`js/audio.js:116-123`): buffer source → gain → optional
   `StereoPanner` → bus, with `playbackRate` set on the source. SFX never pass a pan (center);
   **only voices are panned**, ±0.25 by fighter side (`js/audio.js:155`). There is no 3D
   spatialization anywhere — the `SpatialPlayer`/listener machinery would be overkill; a stereo
   `Panning` value covers the game's only positional need.

2. **BGM is NOT in the WebAudio graph.** `playMusic()` uses a plain `new window.Audio()` HTML
   media element (`js/audio.js:167-174`): `src = assets/music/<key>.ogg`, `loop = true`,
   `volume = musicVol` (default 0.55), deduped by `dataset.key`. Consequences: music bypasses the
   bus compressor entirely, and ducking manipulates `element.volume` directly.

### 1.2 Sound selection tables (pure functions, no audio state)

- `SWINGS` / `IMPACTS` / `RELEASES` / `FALLBACKS` / `FIXED_PITCH` tables (`js/audio.js:3-19`).
- `attackMaterial(fighter, move, projectile)` (`:21-35`), `swingSound` (`:37-40`),
  `impactSound` (`:42-47`), `guardSound` (`:49-54`), `releaseSound` (`:56`). These are pure
  name-choosers imported by `js/game.js:11` and `js/fighter.js:4`; port them verbatim as free
  functions in the sim/audio crate — they have no I/O.
- `FIXED_PITCH = {fight, ko, taiko, select, fighterSelect, superFlash, songCast}` skips pitch
  jitter (`js/audio.js:19`, used at `:197`).

### 1.3 Loading

- **Unlock gate**: browser autoplay policy drives `enable()`/`effectsReady` (`js/audio.js:80-87`,
  `:101`); the attract tour awaits both (`js/tour.js:157-158`). A native app has no autoplay
  policy — the unlock listeners disappear, but an "assets ready" gate stays (see §2).
- **SFX**: fully loaded at init. `loadSfx()` (`js/audio.js:108-115`) fetches
  `assets/sfx/sfx.json` (manifest: name → take count), then `decodeAudioData`s **every take into
  memory** (`bufs[name] = [AudioBuffer,…]`). `fighterSelect` is preloaded separately first
  (`lockInReady`, `:97-100`) and `sfx()` retries it if it lands late (`:193`).
- **Voices**: lazy per fighter per language. `loadVoices(id)` (`js/audio.js:125-138`) fetches
  `assets/voice/<lang>/<id>/voice.json` then decodes each `<line>_<k>.ogg`. Called for both
  fighters at match load (`js/main.js:237`). `voiceLang === 'off'` skips entirely (`:127`).
  Language switch reloads (`setVoiceLang`, `:159-163`).
- **Music**: streamed by the OS media element; never decoded into the WebAudio graph.

### 1.4 Playback behaviors the port must reproduce

- `sfx(name, delayFrames = 0, gain = 1)` (`js/audio.js:189-199`):
  - take = random from the name's takes, with `FALLBACKS` chain if the name has none;
  - **pitch jitter**: `rate = 1 + (Math.random() - 0.5) * 0.08` (±4 %) unless `FIXED_PITCH`;
  - **scheduled start**: `time = ctx.currentTime + delayFrames / 60 * 0.6` (`:196`). Note the
    `0.6` factor — a frame-delay is scheduled at 60 % of real-time seconds. Present since the
    initial commit (git `760b2a1`). Only one caller passes a non-zero delay:
    `js/game.js:401` `sfx('break', 3, .57)`. Parity quirk → open question Q1.
- `voice(id, line, side, chance = 1, index)` (`js/audio.js:139-158`):
  - `chance` gate via `Math.random()` (`:140`);
  - **one voice per fighter at a time**: a new line is skipped while the previous is still
    playing (`now < prev.end - 0.05`), **except** `ko`/`super` which hard-stop the previous
    (`:145-146`);
  - scripted `index` picks a specific take (used for intro/win quotes, `js/game.js:48,525`);
    rensei-ja `win` has a translation-index quirk (`js/audio.js:149-152`);
  - panned ±0.25 by side (`:155`);
  - **returns the clip duration** (`:157`) — consumed by `speakIntro` to time the intro phase
    (`js/game.js:45-49`, used at `:68`, `:101`). The Rust API must return duration, not `()`.
- `duck(level = 0.35, sec = 1.2)` (`js/audio.js:176-188`): music volume snaps to
  `full * level`, holds for `sec`, then linearly ramps back over **0.6 s**, polled by a 50 ms
  `setInterval`. Music-only — SFX/voice are never ducked. Callers: KO `duck(0.25, 2.4)`
  (`js/game.js:495`), super flash `duck(0.35, 1.1)` (`js/game.js:546`).
- `playMusic(key)` (`js/audio.js:167-174`): no-op if same key; else swap `src`, `loop = true`,
  `volume = musicVol`.
- `setVolumes(m, s, v)` (`:165`) writes the three gains live; `save()` persists
  `localStorage['rs_audio'] = {m, s, v, lang}` (`:164`; loaded at `:62-65`). Defaults:
  music 0.55 / sfx 0.8 / voice 0.9 / lang `ja`. There is no separate mute — volume 0 is mute.
  Per ADR-006 the native app uses fresh saves: JSON under `%LOCALAPPDATA%\Rokugan Showdown`.

### 1.5 The 4 `Math.random` cosmetic-variation sites (all in `js/audio.js`)

| # | line | site | effect |
|---|------|------|--------|
| 1 | `:140` | `voice()` chance gate | whether a voiced line plays at all |
| 2 | `:153` | `voice()` take pick | which recording of a line plays |
| 3 | `:197` | `sfx()` rate jitter | ±4 % pitch variation per hit |
| 4 | `:198` | `sfx()` take pick | which recording of an SFX plays |

All four are cosmetic (none feeds sim state). Per ADR-007 the Rust engine is "born deterministic
(no Math.random equivalent; explicit seeded Rng handles)" — so these four draws should come from a
dedicated **cosmetic Rng** seeded per session/match, letting recorded cases normalize audio noise
exactly like the fx/shake sites (MAP.md session log 2026-12-05 05:30: "fx/audio/ui/main/arena
sites are flow/cosmetic/ambient → later units").

### 1.6 Call-site census (the API surface in use)

- `js/main.js`: `new Audio({voiceLang})` from `?voiceLang=` (`:35`); title theme
  `banners_at_dawn` (`:125`); interlude `sakura_interlude` (`:129`); voice-lang cycle in title
  menu (`:153-154`); `loadVoices` for both fighters at match load (`:237`);
  `playMusic(arena.music ?? arena.id)` (`:261`); winner `win` voice (`:313`); `select` sfx on
  screen nav (`:345`); `fight` sfx (`:349`); intro/win voices (`:353,359`).
- `js/game.js`: imports the 4 selectors (`:11`); `taiko` (`:64`); `fight` (`:104`); clash
  `woodGuard`/`clang` (`:329-330`); `break` (`:357`, delayed `:401`); guard sounds (`:365`);
  impact + `armorHit` + `hurt` voice (`:391-393`); `rage` sfx + voice (`:446-447`); `counter`
  (`:458`); `pickup` (`:484`); **`ko` + `duck(0.25,2.4)` + `ko` voice** (`:495-496`); `win`
  voice with quote index (`:525`); **`superFlash` + `duck(0.35,1.1)`** (`:546`);
  `releaseSound` (`:567`); projectile clash (`:590-591`); `pillar` (`:606`); `vanish` (`:620`);
  `slam` (`:631`); weapon-drop sounds (`:678-679`).
- `js/fighter.js`: `slam` (`:129`); `land` (`:253`); `super`/`specialN` voices (`:347`);
  `attack`/`heavy` voices with chance 0.85/0.4 (`:356`); `drawSteel` (`:375`); swing sounds
  (`:377-378`); breath `dragonBreath`/`fireball` (`:380`).
- `js/ui.js`: `select` (`:39,182`); `fighterSelect` lock-in (`:117`); options sliders for the
  three volumes + voice lang (`:227,236-241`).
- `js/tour.js`: awaits `enable()` + `effectsReady` (`:157-158`).
- `js/showcase.js`: runs against a **stub** `{ sfx(){}, voice(){} }` (`:23`) — the showcase path
  must keep working with audio absent/no-op.
- `js/settings.js:2`: comment confirming volumes/lang live under `rs_audio` in audio.js.

### 1.7 Asset inventory (measured 2026-12-05)

**Format: every audio file in `assets/` is Ogg Vorbis** — 813 `.ogg` files total (12 music +
212 sfx + 589 voice); a repo-wide extension scan found zero mp3/wav/flac/m4a. ffprobe confirms:
music/sfx = Vorbis 44.1 kHz **stereo**; voice = Vorbis 24 kHz **mono**. No MP3 decoder is needed
for any shipped asset (symphonia's `mp3` feature stays off).

| group | files | on-disk | duration | decoded (f32, native rate) | load strategy in JS |
|-------|-------|---------|----------|---------------------------|---------------------|
| music `assets/music/` | 12 tracks | 14,914,769 B (0.73–1.53 MB each) | 57.4–83.8 s, avg 68.1 s, 817 s total | **≈288 MB** if all decoded | streamed (HTMLAudio, loop) |
| sfx `assets/sfx/` | 212 `.ogg` + `sfx.json` | 1,935,661 B | 70.8 s total | ≈25 MB (stereo 44.1 k) | fully loaded at init |
| voice `assets/voice/ja/` | 288 `.ogg` (15 fighters) | 4,420,721 B | 421.6 s | ≈40.5 MB (mono 24 k) | lazy per fighter (~2.7 MB decoded/fighter) |
| voice `assets/voice/en/` | 301 `.ogg` (15 fighters) | 4,642,980 B | 449.6 s | ≈43.2 MB (mono 24 k) | lazy per fighter |

- `sfx.json` manifest: **51 names / 189 takes**. 23 `.ogg` files on disk are **not** in the
  manifest and are therefore never loaded by JS (`buff_0-3`, `gong_0`, `heal_0-3`, `menu_0-3`,
  `shout_0-3`, `special_0-3`, `super_0`, `victory_0`) — orphan assets (the `buff`/`heal`/`shout`/
  `special`/`super`/`victory` strings that do appear in `js/fighter.js` are move-kind/animation
  names, not sfx names). `step` and `hyoshigi` are in the manifest but no caller was found
  (dead entries, files present). Rust loader should stay **manifest-driven** like JS (orphans
  ignored) — open question Q5.
- Voice lines per `voice.json` (rensei sample): attack 4, heavy 2, hurt 3, ko 2, intro 2, rage 1,
  special0–3 1 each, super 1, win 1 (en win 2). `js/game.js:44` comment: both languages ship two
  intro lines per fighter **except yasurugi** (the Silent Blade, 1).
- Music keys: `banners_at_dawn` (title), `sakura_interlude` (interlude), + 10 arena tracks mapped
  by the `music` field in `js/arena.js:12-21` (all 10 arena ids also appear as filenames).
- Provenance: SFX rendered by `tools/gen_sfx.py` (numpy foley + percussion → ogg); voices by
  `tools/gen_voices.py` (Qwen3-TTS voice cloning, ja + en). Both are asset generators, not runtime
  code — nothing to port, only the `.ogg` outputs ship.

### 1.8 Timing context

The sim is a 60 Hz fixed-step accumulator (`js/main.js:80-83` `while (this.acc >= 1/60)`;
`js/game.js:75` "main step (60 Hz)"). Audio is **not** sample-locked to sim ticks: SFX are
triggered from sim events and scheduled on the audio clock (`ctx.currentTime + delay`). The only
frame-quantized knob is `delayFrames` (§1.4). This matters for §5: the Rust port needs
low-latency *triggering*, not tick-locking.

---

## 2. Required API surface (what the Rust port must expose)

Derived from §1.6 call sites. Shapes mirror JS so the port diff stays mechanical:

```text
Audio::new(voice_lang_override)            // main.js:35 (?voiceLang=)
  .sfx(name, delay_frames, gain)          // game.js/fighter.js/ui.js/main.js — many sites
  .voice(id, line, side, chance, index) -> Option<f64 /*duration*/>
                                          // duration feeds intro timing (game.js:48→68,101)
  .play_music(key)                        // dedupe by key, loop, musicVol (main.js:125,129,261)
  .duck(level, hold_sec)                  // music-only dip + 0.6 s linear recovery (game.js:495,546)
  .set_volumes(music, sfx, voice)         // live bus gains (ui.js:236-238)
  .set_voice_lang(lang)                   // ja|en|off, reloads voices (ui.js:241, main.js:153)
  .load_voices(fighter_id)                // lazy preload at match load (main.js:237)
  .effects_ready()                        // await-gate replacing tour.js:157-158 unlock awaits
  // pure selectors, no state:
  attack_material / swing_sound / impact_sound / guard_sound / release_sound
```

Behavioral contracts to keep: one-voice-per-fighter with ko/super interrupt (§1.4); `voice()`
returns duration; fallback chain + fixed-pitch set + ±4 % jitter; duck is music-only; showcase
stub keeps working (audio optional/no-op); settings persist to appdata JSON (ADR-006), fresh
starts, same option semantics; the 4 cosmetic draws come from a seeded cosmetic Rng (ADR-007).

No gesture-unlock API is needed natively (no autoplay policy); keep an explicit
`wait_until_ready()` for the tour/loading gate instead.

---

## 3. Crate options (primary sources; versions as of 2026-12-05)

### 3.1 `paw` — does not exist as an audio crate (excluded)

The task brief listed `paw` as a candidate. Verified 2026-12-05: crates.io `paw` is
**"CLI argument parser"** v1.0.0 (published 2019-05-06, last update 2019; its companions
`paw-attributes`/`paw-raw`/`paw-structopt` are all CLI-macro crates from the rust-cli working
group). crates.io searches for `paw audio` / `paw playback`, GitHub repo searches, and the full
RustAudio org repo list return **no audio crate named `paw`**. It is not an option; recorded here
so the brief's candidate list is closed out.

### 3.2 `kira` 0.12.6 — recommended

"Backend-agnostic library to create expressive audio for games… tweens for smoothly adjusting
properties of sounds, a flexible mixer for applying effects to audio, a clock system for precisely
timing audio events, and spatial audio support" (README). MIT OR Apache-2.0
(`crates/kira/Cargo.toml`); 1.27 M downloads; updated 2026-10-28; changelog shows steady releases
through 2026 (0.11.0 Nov 2025 → 0.12.6 Oct 2026). Platform note from the README: "mainly meant
for desktop platforms. Most testing has occurred on Windows, but it has been used successfully on
Mac and Linux" — matches ADR-005 (Windows primary).

Features that map onto the JS graph **1:1** (all verified on docs.rs, 0.12.6):

| JS concept | kira equivalent | source |
|------------|-----------------|--------|
| `DynamicsCompressorNode` bus | `effect::compressor::CompressorBuilder` (threshold dB, ratio, attack/release duration, makeup gain, mix) on the main track | docs.rs `effect/compressor/struct.CompressorBuilder` |
| master / voiceBus gains | mixer sub-tracks: `AudioManager::add_sub_track(TrackBuilder)`, `TrackHandle::set_volume(volume, Tween)` | docs.rs `track/index` |
| `AudioBuffer` + `BufferSource` | `StaticSoundData` (loads whole file; **clone is free** — "Cloning the sound data will not use any extra memory", README) | docs.rs `sound/static_sound/struct.StaticSoundData` |
| HTMLAudio BGM element | `StreamingSoundData::from_file` + `loop_region(0.0..)` (whole-file loop); desktop-only, fine natively | docs.rs `sound/streaming/struct.StreamingSoundData` |
| `duck()` setInterval poller | `TrackHandle::set_volume(Decibels, Tween)` with `Tween { start_time, duration, easing }` — ramp runs on the audio thread, no polling | docs.rs `struct.Tween`, `enum.Easing` (Linear/In/Out/InOutPow) |
| `playbackRate` jitter | `set_playback_rate` / `playback_rate` (changes speed **and** pitch, like WebAudio) | docs.rs `StreamingSoundHandle`/`StaticSoundData` |
| `StereoPanner` voice pan | `Panning` (-1.0 left … 1.0 right; 0.0 center — docs corrected in 0.12.2 changelog) | docs.rs `struct.Panning` |
| `ctx.currentTime + delay` | `start_time(StartTime::{Immediate, Delayed(Duration), ClockTime})` | docs.rs `enum.StartTime` |
| voice interrupt/stop | handles expose `stop()`, `state()`, `position()`, `pause/resume(tween)`, `seek_to/seek_by` | docs.rs `StaticSoundHandle`/`StreamingSoundHandle` |
| 3D audio (unused today) | spatial tracks + `listener` (available if ever needed) | docs.rs `listener/index`, `track/index` |

Backend/decoding: `DefaultBackend` = **cpal 0.18.1**; decoding via **symphonia 0.6** with default
features `mp3, ogg, vorbis, flac, wav, pcm` (docs.rs feature list) — ogg+vorbis covers 100 % of
this repo's assets out of the box. `cpal-realtime` + `cpal-realtime-dbus` are **default features**
(higher-priority audio thread). `AudioManagerSettings` exposes `capacities` (tracks/clocks/
modulators/listeners), `internal_buffer_size` (default **128 samples ≈ 2.9 ms at 44.1 kHz** for
modulator/clock updates — docs.rs `struct.AudioManagerSettings`), and `backend_settings`
(`CpalBackendSettings { device, config: Option<StreamConfig> }` — docs.rs
`backend/cpal/struct.CpalBackendSettings`; the `config` field replaced `buffer_size` in 0.11.0,
changelog). Volume is **decibels** (`Decibels`, `as_amplitude()`, `SILENCE` ≤ -60 dB) — JS linear
gains need a `20·log10(a)` conversion at the options-slider boundary (note: no `from_amplitude`
constructor found on the docs page; conversion is manual).

Pros:
- The tween/mixer/effect/clock model **is** the JS graph, expressed idiomatically — ducking,
  bus compression, scheduled starts, and interrupt handling all become declarative instead of
  hand-rolled polling/timers. This is exactly the "cleaner Rust structure" ADR-009 asks for.
- Active maintenance (release within the last ~6 weeks at research time), dual license, game-focused.
- cpal backend quality on all three ADR-005 targets (see §3.4/cpal below); RT-priority features on by default.
- Static+streaming split matches the measured asset sizes (§1.7): 25 MB SFX loaded, 288 MB music streamed.

Cons / risks:
- 0.x version line with real breaking changes between minors (0.11.0 `buffer_size`→`config`,
  0.12.0 feature-flag reshuffle — changelog). Mitigation: pin `0.12`, upgrade deliberately.
- Compressor has **no `knee` parameter** (JS uses knee 10 — WebAudio's soft knee). Closest
  available; audibility unverified → open question Q3.
- Volume in dB vs JS linear gain: every slider/preset needs conversion; a wrong conversion is
  audible immediately (low risk, high visibility).
- Smaller ecosystem than rodio (1.27 M vs 15.4 M downloads); single-maintainer project
  (tesselode) though with outside contributors in the changelog.
- Streaming sounds are desktop-only (no wasm) — irrelevant for the native app (ADR-001), noted
  for completeness.

### 3.3 `rodio` 0.23.0 — viable fallback, currently risky

"Audio playback library"; playback via cpal, decoding via symphonia (default) or optional
lewton/minimp3/claxon/hound (README). MIT OR Apache-2.0; MSRV 1.87; 15.4 M downloads; 650
dependents; updated 2026-10-11 (0.23.0). API: `Source` trait + `DeviceSinkBuilder::open_default_sink()`
→ `MixerDeviceSink::mixer()`; `Player` (sequential queue: `append`, `set_volume`, `set_speed`,
`try_seek`, `skip_one`) and `mixer::Mixer` for parallel sounds; `SpatialPlayer` for simple
position-based panning; `Decoder::try_from(file)` **streams from disk** (docs.rs crate root,
`struct.Player`, `source/index`).

Pros:
- Most-used Rust playback crate; simple API; streaming decode from any `Read` works for BGM;
  `set_speed` covers pitch jitter; `amplify`/`repeat_infinite`/`take_duration` source filters cover
  gain/loop/trim.
- Optional `realtime`/`realtime-dbus` features forward cpal's RT-priority (Cargo.toml).

Cons:
- **README carries an explicit rewrite warning**: "We are currently rewriting Rodio's core audio
  engine. The current state should be working but under documented. This is expected to take at
  least a month" (tracking issue #901, open, 16 comments as of research). Building U5 on a
  mid-rewrite API means churn during the port — bad fit for a parity-gated unit.
- No mixer-track hierarchy, no tweens, no built-in compressor: ducking, bus gains, and the
  -14 dB/ratio-4 compressor would all be hand-rolled (custom `Source` wrappers + a ramp thread),
  i.e. re-implementing in Rust what kira gives declaratively. ADR-009 prefers the upgrade.
- Pinning symphonia ^0.5 while kira uses 0.6 (crates.io dep lists) — minor, but rodio's dep tree
  is older.

### 3.4 Others seen, rejected

- **`awedio` 0.8.0** (2026-06-12): "low-overhead and adaptable", cpal+symphonia, but samples are
  **i16** ("for simplicity at least for now", README), no tween/mixer-effect layer, no ducking
  primitives; 98 stars. Below the quality bar for ADR-009.
- **`kittyaudio` 0.2.0** (2025-01-29): simplicity-focused, cpal 0.15 + symphonia 0.5; README
  roadmap lists "Audio streaming from disk" as **not implemented** — disqualifying for the 288 MB
  music requirement; 26 stars, 0 dependents.
- **`tinyaudio` 2.0.0**: output-only (no decoding, no mixing, no device selection — README
  "What this crate cannot do"). Not a graph replacement.
- **`phonic` 0.16.0** (2026-03-12): seen in crates.io audio-playback search; not evaluated
  further — kira/rodio cover the requirement with far more ecosystem signal.

### 3.5 Decoding

- **`symphonia` 0.6.1** (2026-08-13, MPL-2.0, 25.1 M downloads): pure-Rust container+codec
  library. README status table: **OGG demuxer = "Great", gapless, default feature; Vorbis codec =
  "Excellent", gapless, default feature**; MP3 = "Excellent" (feature `mp3`, not default). One
  crate covers every format this repo ships (all assets ogg/vorbis, §1.7) and would cover mp3 if
  assets ever change. This is the "does symphonia cover all in one crate" answer: **yes**.
  kira already bundles it (default features include ogg+vorbis), so U5 adds no separate decode
  dependency.
- **`lewton` 0.10.2**: pure-Rust Vorbis decoder, but **last updated 2021-01-20** (dormant ~5
  years). rodio still offers it as an alternative Vorbis backend; prefer symphonia (rodio's own
  README: "Symphonia is recommended for most usage").
- **`ogg` 0.9.2** (2025-01-12): container-level Ogg bitstream decoder only — not a full
  vorbis-decode+play path on its own; no reason to add it under symphonia.
- Licensing note: symphonia is MPL-2.0 (file-level copyleft) vs rodio's optional MIT/Apache
  decoders (rodio README flags this "if you have strict licensing requirements"). For a
  closed-source native game, MPL-2.0 as an unmodified dependency is standard practice; kira and
  rodio both depend on it by default, so this is not a differentiator between the two.

### 3.6 cpal backend quality (what kira/rodio sit on) — `cpal` 0.18.2 (2026-08-16, Apache-2.0, 32.5 M downloads)

Platform table (README): **Windows → WASAPI** default (optional ASIO, JACK); **Linux → ALSA**
default (optional JACK, PipeWire, PulseAudio; rodio's README documents host preference order
PipeWire > PulseAudio > ALSA); **macOS → CoreAudio** default (optional JACK); Android AAudio;
wasm Web Audio/Worklet. MSRV 1.85; WASAPI/ASIO require Windows 10+.

Latency-relevant facts (README, verbatim claims):
- `realtime` feature (Android/Linux/**Windows**): "Raises the audio callback thread to real-time
  or high-priority scheduling for lower latency." (Linux needs CAP_SYS_NICE/rtprio or
  `realtime-dbus`; kira enables both by default.)
- ASIO (Windows, optional feature): "low-latency audio, bypassing the Windows audio stack.
  Requires ASIO drivers and LLVM/Clang" — not worth it for a shared-mode game; noted, not adopted.
- Buffer control: `BufferSize::Fixed(n)`; "Smaller buffers reduce latency but increase CPU load
  and the risk of glitches"; query `device.default_output_config()?.buffer_size()` for ranges.
  A PipeWire-quantum caveat on Linux (~1024 frames default) is documented.
- **No hard millisecond latency numbers are published** for WASAPI shared mode in cpal or kira
  docs — latency is device/driver-dependent. What the docs *do* quantify: kira's
  `internal_buffer_size` default of 128 samples ≈ 3 ms of scheduler granularity at 44.1 kHz.
  See §5 and open question Q4.

---

## 4. Streaming vs loading (decision from measured sizes)

- **BGM → stream.** 12 tracks, 817 s total; fully decoded f32 stereo 44.1 kHz ≈ **288 MB**
  (§1.7). JS already streams via the media element. Rust: one `StreamingSoundData::from_file` per
  track switch, `loop_region(0.0..)` for the whole-file loop JS gets from `a.loop = true`
  (docs.rs `StreamingSoundData::loop_region`, `StreamingSoundHandle::set_loop_region`). kira's
  streaming path is thread-based decode from a `MediaSource` (symphonia) — desktop-only, fine for
  ADR-005 targets. rodio's `Decoder::try_from(File)` would also stream if the fallback is used.
- **SFX → fully loaded.** 189 manifest takes, 70.8 s, ≈ **25 MB** decoded — exactly what JS does
  (`decodeAudioData` all takes at init, §1.3). Rust: `StaticSoundData::from_file` per take at
  startup; clones are free (README), so a `HashMap<String, Vec<StaticSoundData>>` library matches
  `this.bufs` directly. 25 MB resident is acceptable for a native game (and can be trimmed to the
  51 manifest names, dropping the 23 orphans, §1.7).
- **Voices → lazy per fighter per language**, mirroring JS (`loadVoices` at match load,
  `js/main.js:237`): ≈2.7 MB decoded per fighter-language (40.5 MB ja ÷ 15), vs 84 MB if both
  languages loaded eagerly. `StaticSoundData` per take; drop the map on `set_voice_lang` and
  reload (JS parity, `js/audio.js:159-163`).
- Memory ceiling check: SFX 25 MB + 2 fighters' voices ~5.4 MB + streaming music (O(1) tracks)
  ≈ **~31 MB resident** during a match — same order as the JS game's decoded buffers.

---

## 5. Ducking, voice mixing, and timing on Rust

### 5.1 Ducking (BGM dip under supers/KO)

JS pattern (§1.4): snap music to `level`, hold `sec`, linear 0.6 s recovery, 50 ms polling timer,
music-only. Clean Rust equivalent with kira — no timer thread, ramp computed on the audio thread:

```rust
// music track handle; level 0.35 amplitude ≈ -9.1 dB (20·log10), 0.25 ≈ -12.0 dB
music.set_volume(dip_db, Tween::default());                       // snap down
music.set_volume(Decibels::IDENTITY, Tween {                      // hold, then recover
    start_time: StartTime::Delayed(Duration::from_secs_f64(hold_sec)),
    duration:  Duration::from_millis(600),
    easing: Easing::Linear,
    ..Default::default()
});
```

(`Tween { start_time, duration, easing }` and `TrackHandle::set_volume(volume, tween)` verified on
docs.rs; a zero/`default` duration tween is the snap — confirm exact snap semantics at
implementation, Q6.) Two `set_volume` calls with different `start_time`s compose because tweens
are scheduled, not imperative — strictly better than the JS poller, and drift-free.

### 5.2 Voice mixing / priority

JS rule (§1.4): one line per fighter; `ko`/`super` interrupt; others queue-skip while a line
plays (0.05 s tolerance). Rust: keep `HashMap<fighter_id, StaticSoundHandle>`; on a new voice
request, if the stored handle's `state()` is still playing and the line isn't ko/super, skip;
else `stop()` the old handle and play the new one. `voice()` must return the clip's duration
(`StaticSoundData::duration()`, verified on docs.rs) because `speakIntro` times the intro phase
with it (`js/game.js:48,68,101`). Side pan → `Panning(-0.25 | 0.25)` at play time. No ducking of
voices/SFX (JS parity).

SFX have **no priority/voice-limit system in JS** — every trigger plays, and the bus compressor
tames bursts ("a burst of hits, a voice and a super never clip", `js/audio.js:91`). kira needs no
instance cap either (its `Capacities` bound tracks/clocks/modulators/listeners, not sound
instances); the main-track compressor plays the same role.

### 5.3 Sample-accurate timing for a 60 Hz fixed-step sim

- **Tick-locked SFX triggering is NOT required.** JS schedules on the audio clock at trigger time
  (§1.8); the sim never waits on audio and audio never waits on the sim. The Rust port keeps that
  decoupling: sim events → `manager.play(data.start_time(StartTime::Immediate))` (or `Delayed`
  for the `delayFrames` sites).
- **Low-latency trigger on Windows**: kira's default backend is cpal/WASAPI **shared** mode — the
  same OS-mixing path the browser's WebAudio uses, so latency character matches the parity oracle
  (ADR-002). cpal's `realtime` feature (RT/high-priority callback thread, supported on Windows)
  is enabled by kira's default features (`cpal-realtime`, `cpal-realtime-dbus`). ASIO exclusive
  low-latency exists in cpal but requires ASIO drivers + clang and is **not** adopted (shared mode
  is what the JS game effectively gets; exclusive mode would change system behavior).
- **Scheduling precision**: kira's `internal_buffer_size` (default 128 samples ≈ 2.9 ms at
  44.1 kHz) bounds how finely `start_time`/tweens/clocks resolve; its clock system
  (`ClockSpeed::TicksPerSecond(60)`, `StartTime::ClockTime`) *could* lock SFX to a 60 Hz sim clock
  sample-accurately if A/V-sync tuning ever demands it — available, not needed for parity.
- **Published latency numbers**: none. Neither cpal nor kira docs state WASAPI shared-mode
  millisecond latency (device/driver-dependent); the only quantified figure in primary sources is
  kira's ~3 ms internal update granularity (§3.6). Measure on the dev machine during U5 bring-up
  (Q4) rather than trusting a blog number.

### 5.4 Graph assembly sketch (kira)

```
main track ── CompressorBuilder { threshold: -14 dB, ratio: 4,
                                  attack: 3 ms, release: 180 ms }   // knee: N/A (Q3)
  ├── sub-track "sfx"   (volume = sfxVol)   ← StaticSoundData takes, Panning 0, rate jitter
  ├── sub-track "voice" (volume = voiceVol) ← StaticSoundData takes, Panning ±0.25 by side
  └── sub-track "music" (volume = musicVol) ← StreamingSoundData, loop_region(0.0..), duck tweens
```

Deviation decision (ADR-009 tie-break): in JS, music **bypasses** the compressor (HTMLAudio
element, §1.1). Putting the music sub-track under the main track routes BGM through the compressor
— a sound change (arguably an improvement: "quiet takes still carry"). Either is defensible;
faithful = music track outside/parallel to the compressor chain; upgrade = inside. Recommend
**listen-test both, default to faithful** until the user signs off on a player-facing sound
change (ADR-009 consequences: behavior changes beyond quality improvement need sign-off). Q2.

---

## 6. Recommendation

**Adopt `kira` 0.12 (pin `kira = "0.12"`, default features: cpal backend + cpal-realtime +
symphonia ogg/vorbis decoding) for U5.** Weighing per ADR-009 (upgrade over keep):

1. **Fit**: kira's tweens/mixer-tracks/effects/clocks map 1:1 onto the measured JS graph
   (§3.2 table) — bus compressor, three volume buses, music-only ducking, scheduled starts,
   voice interrupt, side panning. rodio would require hand-rolling ducking ramps, bus gains, and
   a compressor DSP on top of a bare `Source`/`Player` model.
2. **Stability**: rodio's README declares an in-progress core-engine rewrite with docs gap
   (issue #901, open) — poor foundation for a parity-gated unit; kira shipped 0.12.6 six weeks
   before research with an active changelog.
3. **Coverage**: symphonia (bundled in kira's defaults) decodes 100 % of assets (all ogg/vorbis,
   §1.7/§3.5); streaming BGM (288 MB decoded avoided) and loaded SFX/voice (≈31 MB resident, §4)
   both first-class.
4. **Cross-platform (ADR-005)**: cpal backend covers WASAPI/CoreAudio/ALSA (+ optional
   PipeWire/Pulse/JACK/ASIO); RT-priority features on by default; Windows is kira's most-tested
   platform, matching the primary dev target.
5. **The `paw` candidate is closed**: no such audio crate exists on crates.io/GitHub as of
   research date (§3.1).

Fallback: if kira's 0.x churn or the missing compressor `knee` proves blocking at implementation
time, `rodio` 0.21+ (post-rewrite-stable or pinned pre-rewrite tag) + hand-rolled ducking is the
escape hatch — but re-check issue #901 status before choosing it.

Parity-gate note (kit rule): U5's gate is **behavioral**, not bit-exact — audio has no sim-state
feedback (record-harness.md §8: audio is presentation-only). The gate should assert: every sfx/
voice/music call site fires the right asset name with the right gain/delay/pan/duration contract,
duck envelopes match (snap/hold/0.6 s linear), one-voice-per-fighter + ko/super interrupt holds,
volume sliders map to the documented dB conversions, and the 4 cosmetic draws are Rng-seeded.

---

## 7. Open questions

- **Q1 — the `0.6` delay factor.** `sfx()` schedules at `currentTime + delayFrames/60*0.6`
  (`js/audio.js:196`, since initial commit). Only `js/game.js:401` (`sfx('break', 3, .57)`) uses
  a non-zero delay → 30 ms vs 50 ms "real" frames. Reproduce the 0.6 factor verbatim (parity) or
  normalize to `delayFrames/60` (quality fix, ADR-009)? It is presentation-only, so either passes
  the sim-parity gate; recommend **reproduce verbatim first, fix after the gate** per kit rule.
- **Q2 — music through the compressor?** JS keeps BGM outside the WebAudio compressor
  (§1.1/§5.4). Faithful = music bypasses; upgrade = music joins the bus. Player-facing sound
  change → user sign-off per ADR-009 consequences. Listen-test both during U5.
- **Q3 — compressor `knee`.** JS uses `knee = 10` (WebAudio soft knee); kira's
  `CompressorBuilder` exposes threshold/ratio/attack/release/makeup/mix but **no knee**
  (docs.rs). Audible difference on hit-bursts unverified — measure by A/B during bring-up; if
  material, options are a custom `Effect` (kira supports custom effects via `EffectBuilder`/
  `Effect` traits, docs.rs `effect/index`) or accept the approximation.
- **Q4 — WASAPI shared-mode latency on the dev machine.** No primary source publishes ms figures
  (§3.6/§5.3). U5 bring-up should measure trigger→speaker latency (click test / loopback) and
  record it; decide whether `internal_buffer_size` or `BufferSize::Fixed` tuning is warranted.
  Exclusive mode/ASIO explicitly **not** adopted (changes system audio behavior; JS oracle is
  shared-mode too).
- **Q5 — orphan/dead SFX assets.** 23 `.ogg` files not in `sfx.json` are never loaded by JS;
  `step`/`hyoshigi` are in the manifest with no callers (§1.7). Keep manifest-driven loading
  (ignore orphans, ship dead entries) or prune assets? Pruning touches the release ZIP boundary
  (MAP.md out-of-scope: v0.91.2 untouched) — likely "ignore in Rust, leave files".
- **Q6 — kira tween snap semantics.** Confirm a `Tween::default()` (zero-duration) `set_volume`
  snaps instantly, and that two scheduled tweens compose as assumed in §5.1 — 10-minute spike at
  U5 start, not a research blocker.
- **Q7 — voice duration contract under interruption.** JS `voice()` returns `buf.duration` even
  when a later ko/super line stops it early; `speakIntro` uses the return to time the intro
  phase. Confirm the Rust port returns the *selected clip's* duration regardless of later
  interruption (parity), not the audible remainder.
- **Q8 — settings migration boundary.** `rs_audio` semantics (m/s/v/lang, defaults 0.55/0.8/0.9/
  ja) map to appdata JSON per ADR-006, but the slider range/step (`0–1`, step `0.05`,
  `js/ui.js:227`) must survive the linear→dB conversion at the UI boundary — assign to U7 (UI)
  with U5 providing the conversion helper.

---

## 8. Sources

Repo (measured 2026-12-05, branch `Qwen-4-test`, read-only):
`js/audio.js` (full file; lines cited inline) · `js/main.js:35,80-83,125,129,153-154,237,261,313,345,349,353,359` ·
`js/game.js:11,44-49,64,68,101,104,329-330,352-357,365,391-393,401,446-447,458,484,495-496,525,546,567,590-591,606,620,631,678-679` ·
`js/fighter.js:4,129,253,347,356,375,377-380` · `js/ui.js:39,117,182,227,236-241` ·
`js/tour.js:157-158` · `js/showcase.js:23` · `js/settings.js:2` · `js/arena.js:12-21` ·
`assets/sfx/sfx.json` · `assets/voice/{ja,en}/*/voice.json` · `assets/music/` (12 files, ffprobe
durations/formats) · `assets/sfx/` + `assets/voice/` (file counts, byte sizes, ffprobe
sample-rate/channel checks) · `tools/gen_sfx.py`, `tools/gen_voices.py` (headers) ·
git history for `js/audio.js:196` (`760b2a1`, `0b27499`) · `rust/MAP.md`, `rust/DECISIONS.md`
(ADR-001/002/005/006/007/009), `rust/research/record-harness.md` §8.

External (primary, retrieved 2026-12-05):
- kira: https://crates.io/api/v1/crates/kira (0.12.6, 2026-10-28, 1,273,324 downloads) ·
  https://github.com/tesselode/kira (`readme.md` — features/platform support/StaticSoundData clone
  cost; `changelog.md` — 0.11.0 config field, 0.12.0 feature flags, 0.12.2 symphonia 0.6 +
  cpal 0.18.1 + panning-docs fix, 0.12.6 streaming-thread fix; `crates/kira/Cargo.toml` —
  MIT OR Apache-2.0, cpal 0.18.1, symphonia 0.6.0, glam 0.34.1) ·
  https://docs.rs/kira/latest/kira/ (crate root: feature list incl. default
  mp3/ogg/vorbis/flac/wav/pcm + cpal-realtime; dev-profile opt-level note) ·
  https://docs.rs/kira/latest/kira/struct.AudioManagerSettings.html (internal_buffer_size 128
  samples ≈ 3 ms; capacities; backend_settings) ·
  https://docs.rs/kira/latest/kira/struct.Capacities.html ·
  https://docs.rs/kira/latest/kira/backend/cpal/struct.CpalBackendSettings.html (device, config) ·
  https://docs.rs/kira/latest/kira/track/index.html (sub-tracks, set_volume(volume, Tween),
  effects, send tracks, spatial tracks) ·
  https://docs.rs/kira/latest/kira/effect/index.html (compressor/delay/distortion/eq/filter/
  panning/reverb/volume; custom Effect traits) ·
  https://docs.rs/kira/latest/kira/effect/compressor/struct.CompressorBuilder.html (threshold/
  ratio/attack_duration/release_duration/makeup_gain/mix — no knee) ·
  https://docs.rs/kira/latest/kira/sound/index.html (Static vs Streaming guidance) ·
  https://docs.rs/kira/latest/kira/sound/static_sound/struct.StaticSoundData.html (from_file/
  from_cursor/from_media_source; start_time/start_position/reverse/duration/num_frames/
  loop_region/volume/panning/playback_rate) ·
  https://docs.rs/kira/latest/kira/sound/static_sound/struct.StaticSoundHandle.html and
  .../sound/streaming/struct.StreamingSoundHandle.html (pause/position/resume/seek_by/seek_to/
  set_loop_region/set_panning/set_playback_rate/set_volume/state/stop) ·
  https://docs.rs/kira/latest/kira/sound/streaming/struct.StreamingSoundData.html
  (from_decoder/from_file/from_cursor/from_media_source, loop_region, slice) ·
  https://docs.rs/kira/latest/kira/sound/streaming/struct.StreamingSoundSettings.html ·
  https://docs.rs/kira/latest/kira/struct.Tween.html (start_time/duration/easing) ·
  https://docs.rs/kira/latest/kira/enum.Easing.html (Linear, In/Out/InOutPow f/i) ·
  https://docs.rs/kira/latest/kira/enum.StartTime.html (Immediate/Delayed/ClockTime) ·
  https://docs.rs/kira/latest/kira/struct.Panning.html (-1.0…1.0, LEFT/CENTER/RIGHT) ·
  https://docs.rs/kira/latest/kira/struct.Decibels.html (as_amplitude, SILENCE, IDENTITY) ·
  https://docs.rs/kira/latest/kira/clock/index.html (ClockSpeed SecondsPerTick/TicksPerSecond/
  TicksPerMinute; start_time scheduling) ·
  https://docs.rs/kira/latest/kira/listener/index.html ·
  https://docs.rs/kira/latest/kira/struct.Value.html (Fixed/FromModulator/FromListenerDistance)
- rodio: https://crates.io/api/v1/crates/rodio + https://crates.io/crates/rodio (0.23.0,
  2026-10-11, 15.36 M downloads, 650 dependents, MSRV 1.87, MIT OR Apache-2.0, deps cpal ^0.18.2
  / symphonia ^0.5.5) · https://github.com/RustAudio/rodio (README: **engine-rewrite warning**,
  cpal playback, symphonia default decoding, lewton/minimp3/claxon/hound alternatives, "Symphonia
  is recommended", Linux host order PipeWire > PulseAudio > ALSA, minimal-build config) ·
  https://github.com/RustAudio/rodio/issues/901 (rewrite tracking, open) ·
  https://docs.rs/rodio/latest/rodio/ (DeviceSinkBuilder/MixerDeviceSink/Player/SpatialPlayer/
  Decoder streaming; `struct.Player`: append/set_volume/set_speed/try_seek/skip_one;
  `source/index`: Amplify/Delay/repeat_infinite/ChannelVolume/BltFilter filters) ·
  https://raw.githubusercontent.com/RustAudio/rodio/master/Cargo.toml (feature graph incl.
  realtime/realtime-dbus/asio passthroughs)
- cpal: https://crates.io/api/v1/crates/cpal (0.18.2, 2026-08-16, 32.5 M downloads) ·
  https://github.com/RustAudio/cpal (README: platform/backend table — Windows WASAPI default +
  ASIO/JACK optional, Linux ALSA + JACK/PipeWire/PulseAudio, macOS CoreAudio; MSRV 1.85 /
  Windows 10; `realtime` feature RT-priority incl. Windows; ASIO "bypassing the Windows audio
  stack", requires drivers + clang; BufferSize::Fixed + "smaller buffers reduce latency but
  increase CPU load and the risk of glitches"; ALSA/PipeWire buffer caveats; RealtimeDenied
  behavior)
- symphonia: https://crates.io/api/v1/crates/symphonia (0.6.1, 2026-08-13, 25.06 M downloads) ·
  https://github.com/pdeljanov/Symphonia (README: pure-Rust; format/codec status table — OGG
  "Great" gapless default, Vorbis "Excellent" gapless default, MP3 "Excellent" non-default;
  status-tier definitions; MPL-2.0 per https://api.github.com/repos/pdeljanov/Symphonia/license)
- lewton: https://crates.io/api/v1/crates/lewton (0.10.2, last updated 2021-01-20 — dormant)
- ogg: https://crates.io/api/v1/crates/ogg (0.9.2, 2025-01-12 — container decoder)
- paw (non-existence): https://crates.io/api/v1/crates/paw (1.0.0, "CLI argument parser",
  2019-05-06) + versions endpoint · crates.io search `q=paw`, `q=paw+playback`,
  `q=audio+playback` (no audio crate named paw) · GitHub repo searches ·
  https://api.github.com/orgs/RustAudio/repos (no paw)
- rejected alternatives: https://github.com/boppofun/awedio (README: i16 samples, cpal+symphonia,
  0.8.0 2026-06-12) · https://github.com/zeozeozeo/kittyaudio + https://crates.io/crates/kittyaudio
  (0.2.0, 2025-01-29; roadmap: disk streaming not implemented; cpal 0.15/symphonia 0.5) ·
  https://crates.io/crates/tinyaudio (output-only, per README "cannot do" list) ·
  https://crates.io/api/v1/crates/phonic (0.16.0, 2026-03-12 — seen, not evaluated)
- WebAudio reference behavior (knee/panner/compressor semantics): MDN is a secondary source and
  was deliberately **not** cited; all JS-side claims come from `js/audio.js` itself.
