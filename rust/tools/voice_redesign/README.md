# English voice redesign · offline CPU authoring only

Outputs live only in `%USERPROFILE%/Documents/Showdown-Voice-Redesign`. Open `LISTEN.html`, or play `AUDITION.wav` with its `.vtt`. `MITSUE-ROOFTOP.wav` is an audio-only native-window assembly, not a video. Original bank, mixer, JS, graphics and story content are not modified. Do not copy the working folder to the game or distribute it as a release.

**Sources.** `export/` is a standalone read-only Rust reader of `rokugan-story`, `rokugan-sim` and the actual app's `StoryRun` timeline. Its local shim defines only unused UI setup types. It exports chapter and talk IDs, variants, zero-based line/beat ordinals (not invented runtime asset IDs), actual per-run sequence windows and the showcase. Native roster supplies special names and quotes. `inventory.py` reads the old generator's *text tables only*, plus existing English Ogg headers/granule lengths/hashes; it never passes old audio to synthesis. It refuses a bank/slot/text mismatch. Road of Blades cards reference the indexed quotes. Non-dialogue directions/cards and silence are not narrated. `authored-source-index.json` preserves nonblank doc lines separately, including potentially performable text embedded in a direction; substring matches are not evidence of playback. `ja-retained.json` explicitly maps the untouched Japanese originals. No English dub was written into Japanese slots.

**Voice casting.** `cast.json` sets original descriptions and fixed role seeds, not voice identities, embeddings or recordings. Character notes come from the story scripts, not a bust, celebrity, actor or former model output. VoiceDesign is text-conditioned afresh for every line. It can drift in age, register or identity, especially on shouts. The A/B pair changes both cast and intention. All close-mic originals and alternatives are retained. No reference clip, voice clone or impersonation is used. Generation is CPU/float32, offline, descriptive English; see per-take receipts and `VOICE-RIGHTS.md` outside the repository.

**Rebuild in Git Bash**, from this directory. Requires the existing local TTS venv and pinned VoiceDesign snapshot. Whisper QA uses a local `asr-base-en` directory (downloadable public English base model revision `911407f4214e0e1d82085af863093ec0b66f9cd6`; no user material is transmitted). Commands were exercised on Windows. Unset inherited Python paths to avoid loading cp311 binary modules in the cp312 TTS venv.

```bash
unset PYTHONPATH PYTHONHOME
P=C:/AI/tts/venv/Scripts/python.exe
O=C:/Users/akodo/Documents/Showdown-Voice-Redesign
mkdir -p "$O"
cargo run -q --offline --locked --manifest-path export/Cargo.toml --target-dir "$O/build" > "$O/story-export.json"
"$P" -B inventory.py && "$P" -B supplement.py
"$P" -B generate.py
"$P" -B generate.py --run pickup-01 --queue pickup.json
"$P" -B generate.py --run ensemble-01 --queue "$O/ensemble-queue.json"
"$P" -B generate.py --run scene-01 --queue scene-queue.json
"$P" -B asr.py casting-01 pickup-01 ensemble-01 scene-01
"$P" -B align.py casting-01 pickup-01 ensemble-01 scene-01
"$P" -B review.py && "$P" -B fit.py && "$P" -B roof.py
"$P" -B test_redesign.py
# Full candidate pass; takes hours on CPU. Reserved to one runner at a time:
"$P" -B -u continue_cast.py
```

**Coverage.** `full-queue.json` lists all non-silent authoring slots. `continuation-queue.json` freezes the round-robin remaining/pickup pass on first execution, omitting only new audition reads with matching unprompted ASR, conservative window and peak gate. It never references original audio as a substitute. Every 32 rows the batch runs recognition, alignment and technical review; partial candidates appear sooner in `replacement-01/` with WAV and JSON receipts. Resume with the same command: exact completed request+hash is skipped; changed directions or orphaned WAV cause a stop, never an overwrite. A clean relaunch is reproducible as a recipe, not a promise of bit identity across Torch builds. Full `coverage.json` and `take-QA.json` update at verified checkpoints, not for a still-rendering take. No approval or casting selection is automatic.

**Acceptance.** Sample-accurate dry 24 kHz mono masters. Native 60 Hz = 400 samples/tick. `timing-fits.json` lists context-specific story WAVs padded to the exact native page budget and private Ogg candidates matching original sample counts at original sample rates. No speech is cut or time-compressed to manufacture a pass; overlong versions stay in auditions. `take-QA.json` reports sample clipping, FFmpeg measured integrated LUFS and true peak, energy edges, estimated voiced pitch range and timeline fit. Raw LUFS and true peaks do not certify the game's final mix. Machine-transcribed words and approximate Whisper word boundaries are not a verified phoneme/viseme track, accent approval, emotional review or a visual sync test. For names, preserve original display text; the established Hiruma respelling is `Huh-room-ah`. New DictionB spellings are audition experiments only. Compare punctuation-insensitive ASR, then listen, check contact/consonants against shots, choose cast/delivery, and take pickups before integration. Do not install any of these without explicit selection.
