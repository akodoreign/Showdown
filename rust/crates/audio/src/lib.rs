//! `rokugan-audio` — the kira-based audio engine for the Rust port (U5).
//!
//! # Architecture (js/audio.js → kira 0.12)
//!
//! ```text
//! main track [compressor: -14 dB / 4:1 / 3 ms / 180 ms — ADR-010 puts music on this bus]
//! ├── sfx    (Fixed dB from settings)   one-shot effects, StaticSoundData takes
//! ├── voice  (Fixed dB)                 fighter barks, one per fighter, panned by x
//! ├── ui     (Fixed dB)                 menu sounds (new bus; JS folded these into sfx)
//! └── music  (Fixed dB)                 stingers + announcements (never ducked)
//!     └── bgm  (DuckModulator dB)       arena BGM, StreamingSoundData, crossfaded
//! ```
//!
//! The compressor threshold/ratio/attack/release mirror js/audio.js exactly.
//! kira's compressor has **no knee parameter** — the ADR-010 "knee gap" is
//! resolved by tuning around it (threshold -14 dB, ratio 4:1, plus per-cue
//! gains); this approximation is recorded here and in the unit report.
//!
//! # js/audio.js behaviour preserved
//!
//! - Volumes music 0.55 / sfx 0.8 / voice 0.9 (+ new ui bus), JSON-persisted
//!   (ADR-006 replaces `rs_audio` localStorage).
//! - One voice per fighter; a busy fighter skips new lines except `ko`/`super`
//!   which cut the current one off (50 ms overlap tolerance, js:145).
//! - The rensei ja-win quirk: an explicit win index only plays quote 1,
//!   remapped to take 0 (js:149-152).
//! - Voice chance gate `Math.random() > chance → skip` (js:139).
//! - Pitch jitter ±4% except FIXED_PITCH families; FALLBACKS chain when a
//!   family has no loaded takes; missing files never fatal (`.filter(Boolean)`
//!   semantics — a missing *scripted* intro/win take stays silent instead of
//!   borrowing its neighbour, js:127).
//! - Music deduped by key (js `dataset.key`), looping.
//! - Duck: dip → hold → 0.6 s linear walk-back, restartable
//!   ([`crate::envelope`]).
//!
//! # ADR-010 upgrades (approved, output-only)
//!
//! - Music runs through the compressor bus (JS bypassed it with an `<audio>`
//!   element).
//! - Delay normalisation: `delay_frames / 60` seconds exactly — JS's stray
//!   `* 0.6` factor is dropped (game.js pass-through sites kept their gains).
//! - Crossfaded arena music (JS hard-cut) and adopted stingers/menu sounds.
//! - Spatial pan by fighter x instead of JS's fixed ±0.25 voice offsets.
//! - Take selection never repeats the previous take immediately (JS could).
//!
//! # Degradation
//!
//! No audio device (CI, headless): [`AudioEngine::new`] catches the backend
//! error and the engine keeps running silent — all state, bookkeeping and
//! voice durations still work; only output is skipped. Tests build engines
//! with [`AudioEngine::headless`] or attach a `MockBackend` graph via
//! [`AudioEngine::attach_manager`].
//!
//! Determinism: every random draw (take choice, pitch jitter, voice chance)
//! uses the cosmetic [`rokugan_sim::rng::Rng`] seeded at construction — audio
//! never feeds sim state, so this keeps runs reproducible without touching
//! ADR-007's match determinism.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kira::backend::Backend;
use kira::effect::compressor::CompressorBuilder;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::sound::{EndPosition, FromFileError, Region};
use kira::track::{MainTrackBuilder, TrackBuilder, TrackHandle};
use kira::{
    AudioManager, AudioManagerSettings, Decibels, Easing, Panning, PlaybackRate, StartTime, Tween,
    Value,
};
use rokugan_sim::matchsim::EmitPayload;
use rokugan_sim::rng::Rng;

pub mod assets;
pub mod envelope;
pub mod event;
pub mod hooks;
pub mod settings;

pub use assets::{AssetRoot, VoiceLang, MUSIC_INTERLUDE, MUSIC_TITLE};
pub use envelope::{DuckShared, DUCK_RECOVER_SECS};
pub use event::{
    Announcer, Bus, Cue, GuardKind, HitWeight, Material, MenuSound, PanSource, Side, Sfx,
    SfxCue, SoundEvent, Stinger, VoiceCue, VoiceLine,
};
pub use settings::AudioSettings;

/// js had no crossfade (hard cut); the port crossfades arena tracks.
pub const CROSSFADE_SECS: f64 = 1.0;
/// First track of a session starts with a short ramp (click guard).
pub const FIRST_FADE_SECS: f64 = 0.08;
/// js/audio.js:145 — a line still playing within 50 ms of its end may be
/// overlapped; beyond that the new line waits (except ko/super interrupts).
const VOICE_OVERLAP_TOL: Duration = Duration::from_millis(50);
/// Stage half-width used to normalise fighter x into pan space (sim data).
const STAGE_HALF: f32 = rokugan_sim::data::STAGE_HALF as f32;

/// The five mixer sub-tracks under the compressor.
pub struct BusHandles {
    pub sfx: TrackHandle,
    pub voice: TrackHandle,
    pub ui: TrackHandle,
    pub music: TrackHandle,
    /// Arena BGM — the only ducked path (child of `music`).
    pub bgm: TrackHandle,
}

/// Decoded voice takes for one fighter (current language).
struct FighterVoices {
    /// Manifest line name → takes. `positional` lines (`intro`, `win`) keep
    /// their slot holes so a missing scripted take stays silent (js:127);
    /// other lines drop missing files like JS `.filter(Boolean)`.
    lines: BTreeMap<String, LineTakes>,
}

struct LineTakes {
    takes: Vec<Option<StaticSoundData>>,
}

/// Summary counters for the app / reports.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineStats {
    pub sfx_families: usize,
    pub sfx_takes: usize,
    pub voice_fighters_cached: usize,
    pub music_key: Option<String>,
    /// Sounds dropped (limit reached, missing asset, zero gain).
    pub dropped_sounds: u64,
    /// `sfx(name)` hook calls with a name outside [`Sfx`].
    pub unknown_sim_sfx: u64,
}

/// The audio engine. Generic over the kira backend so tests can attach a
/// [`kira::backend::mock::MockBackend`]; production uses
/// [`AudioEngine::new`] (cpal, auto-degrades when no device exists).
pub struct AudioEngine<B: Backend> {
    root: Option<AssetRoot>,
    settings: AudioSettings,
    rng: Rng,
    sfx_lib: BTreeMap<Sfx, Vec<StaticSoundData>>,
    last_take: BTreeMap<Sfx, usize>,
    voices: BTreeMap<String, FighterVoices>,
    voice_handles: BTreeMap<String, StaticSoundHandle>,
    last_voice_end: BTreeMap<String, Instant>,
    asset_errors: Vec<assets::AssetError>,
    #[allow(dead_code)] // kept for future pause/resume + diagnostics
    manager: Option<AudioManager<B>>,
    buses: Option<BusHandles>,
    duck_state: Arc<DuckShared>,
    music_key: Option<String>,
    music_current: Option<StreamingSoundHandle<FromFileError>>,
    /// Old streams mid-fade-out, dropped (they are already stopping) once
    /// past their deadline — lazy reaping needs no timer thread.
    music_pending: Vec<(StreamingSoundHandle<FromFileError>, Instant)>,
    fighter_x: [f32; 2],
    positions_known: bool,
    pan_width: f32,
    dropped_sounds: u64,
    unknown_sim_sfx: u64,
    degraded: Option<String>,
}

impl<B: Backend> AudioEngine<B> {
    /// Build an engine with assets loaded and **no** audio device; attach a
    /// manager later with [`AudioEngine::attach_manager`] or stay silent.
    pub fn silent(settings: AudioSettings, root: Option<AssetRoot>) -> Self {
        let mut eng = Self::new_with_seed(settings, root, default_seed());
        eng.load_sfx_library();
        eng
    }

    /// Attach a live (or mock) kira manager and build the bus graph on it.
    ///
    /// # Errors
    /// Stringly-typed resource-limit failures; in practice capacity 128 sub
    /// tracks never runs out for five buses.
    pub fn attach_manager(&mut self, mut manager: AudioManager<B>) -> Result<(), String> {
        let duck_id = manager
            .add_modulator(envelope::DuckModulatorBuilder::new(Arc::clone(&self.duck_state)))
            .map_err(|e| e.to_string())?;
        let sfx = manager
            .add_sub_track(bus_track(self.settings.bus_db(Bus::Sfx), 24))
            .map_err(|e| e.to_string())?;
        let voice = manager
            .add_sub_track(bus_track(self.settings.bus_db(Bus::Voice), 16))
            .map_err(|e| e.to_string())?;
        let ui = manager
            .add_sub_track(bus_track(self.settings.bus_db(Bus::Ui), 8))
            .map_err(|e| e.to_string())?;
        let mut music = manager
            .add_sub_track(bus_track(self.settings.bus_db(Bus::Music), 4))
            .map_err(|e| e.to_string())?;
        // BGM hangs under `music` so it inherits the music-slider volume, and
        // the duck modulator only scales this subtree (stingers stay loud).
        let bgm = music
            .add_sub_track(
                TrackBuilder::new()
                    .volume(envelope::duck_value(duck_id))
                    .sound_capacity(4)
                    .persist_until_sounds_finish(true),
            )
            .map_err(|e| e.to_string())?;
        self.manager = Some(manager);
        self.buses = Some(BusHandles { sfx, voice, ui, music, bgm });
        self.degraded = None;
        Ok(())
    }

    fn new_with_seed(settings: AudioSettings, root: Option<AssetRoot>, seed: u32) -> Self {
        Self {
            root,
            settings: settings.clamped(),
            rng: Rng::new(seed),
            sfx_lib: BTreeMap::new(),
            last_take: BTreeMap::new(),
            voices: BTreeMap::new(),
            voice_handles: BTreeMap::new(),
            last_voice_end: BTreeMap::new(),
            asset_errors: Vec::new(),
            manager: None,
            buses: None,
            duck_state: DuckShared::new(),
            music_key: None,
            music_current: None,
            music_pending: Vec::new(),
            fighter_x: [-2.0, 2.0],
            positions_known: false,
            pan_width: 1.0,
            dropped_sounds: 0,
            unknown_sim_sfx: 0,
            degraded: Some("no audio device attached".into()),
        }
    }

    // ---------------------------------------------------------------- assets

    fn load_sfx_library(&mut self) {
        let Some(root) = self.root.clone() else { return };
        let manifest = match root.load_sfx_manifest() {
            Ok(m) => m,
            Err(e) => {
                self.asset_errors.push(e);
                return;
            }
        };
        for (name, n) in &manifest {
            let Some(sfx) = Sfx::from_name(name) else { continue };
            let takes = decode_takes(|k| root.sfx_take(name, k), *n, &mut self.asset_errors);
            if !takes.is_empty() {
                self.sfx_lib.insert(sfx, takes);
            }
        }
        // Adopted extras (on disk since the first commit, never in sfx.json).
        for &(sfx, n) in Sfx::EXTRA {
            let takes = decode_takes(
                |k| root.sfx_take(sfx.name(), k),
                n,
                &mut self.asset_errors,
            );
            if !takes.is_empty() {
                self.sfx_lib.insert(sfx, takes);
            }
        }
    }

    /// Decode one fighter's voice manifest for the current language (js
    /// `loadVoices`). Cached per fighter; cheap no-op once loaded. Missing
    /// files are reported, never fatal.
    pub fn load_voices(&mut self, fighter: &str) {
        if self.settings.voice_lang == VoiceLang::Off || self.voices.contains_key(fighter) {
            return;
        }
        let Some(root) = self.root.clone() else { return };
        let manifest = match root.load_voice_manifest(self.settings.voice_lang, fighter) {
            Ok(m) => m,
            Err(e) => {
                self.asset_errors.push(e);
                // Cache the empty result so a broken fighter isn't re-read.
                self.voices.insert(fighter.to_string(), FighterVoices { lines: BTreeMap::new() });
                return;
            }
        };
        let mut lines = BTreeMap::new();
        for (line, n) in &manifest {
            let positional = line == "intro" || line == "win";
            let mut takes = Vec::with_capacity(*n as usize);
            for k in 0..*n {
                let path = root.voice_take(self.settings.voice_lang, fighter, line, k);
                match path.as_ref().map(|p| StaticSoundData::from_file(p)) {
                    Some(Ok(d)) => takes.push(Some(d)),
                    Some(Err(e)) => {
                        if let Some(p) = &path {
                            self.asset_errors.push(assets::AssetError::Decode(p.clone(), e.to_string()));
                        }
                        // Positional lines keep the hole; others skip it below.
                        takes.push(None);
                    }
                    None => takes.push(None), // Off lang / no dir: hole or filtered out
                }
            }
            lines.insert(
                line.clone(),
                LineTakes {
                    takes: if positional {
                        takes
                    } else {
                        // Non-positional lines drop missing files (js .filter(Boolean)).
                        takes.into_iter().flatten().map(Some).collect()
                    },
                },
            );
        }
        self.voices.insert(fighter.to_string(), FighterVoices { lines });
    }

    // ---------------------------------------------------------------- events

    /// Play a semantic event (the crate's core entry point).
    pub fn play_event(&mut self, ev: &SoundEvent) {
        match ev.cue() {
            Cue::Sfx(c) => self.play_sfx(&c),
            Cue::Layered(cs) => {
                for c in &cs {
                    self.play_sfx(c);
                }
            }
            Cue::Voice(v) => {
                let _ = self.voice_cue(&v);
            }
            Cue::Stinger(s) => {
                // Stingers ride the `music` bus (not the ducked bgm subtree).
                let c = SfxCue::new(s.sfx()).bus(Bus::Music).pan(PanSource::Center);
                self.play_sfx(&c);
            }
        }
    }

    /// Classify + play a sim `MatchHooks::sfx(name)` call.
    pub fn on_sim_sfx(&mut self, name: &str) {
        match SoundEvent::from_sim_sfx(name) {
            Some(ev) => self.play_event(&ev),
            None => self.unknown_sim_sfx += 1,
        }
    }

    /// Play the extra sounds a sim `emit(...)` payload raises (super-F KO →
    /// super stinger; [`SoundEvent::from_emit`]).
    pub fn on_emit(&mut self, payload: &EmitPayload) {
        for ev in SoundEvent::from_emit(payload) {
            self.play_event(&ev);
        }
    }

    /// The sim's `victory(fighter, quote, perfect)` hook (stinger + hyoshigi
    /// on a perfect). `quote` is HUD text, not audio.
    pub fn on_victory(&mut self, perfect: bool) {
        for ev in SoundEvent::from_victory(perfect) {
            self.play_event(&ev);
        }
    }

    /// The sim's `announce(text, kind)` hook. Only the "Time!" banner needs
    /// audio (the adopted gong stinger); ko/fight banners already ride their
    /// own sim `sfx` calls, so double-hits are avoided here.
    pub fn on_announce(&mut self, text: &str, kind: &str) {
        if kind == "ko" && text.contains("Time") {
            self.play_event(&SoundEvent::Announcer(Announcer::TimeUp));
        }
    }

    /// Menu / UI sound shortcut.
    pub fn menu(&mut self, m: MenuSound) {
        self.play_event(&SoundEvent::Menu(m));
    }

    // ------------------------------------------------------------------ sfx

    fn play_sfx(&mut self, cue: &SfxCue) {
        if cue.gain <= 0.0 {
            return;
        }
        let take = if cue.fixed_take { Some((cue.sfx, 0)) } else { self.choose_take(cue.sfx) };
        let Some((family, idx)) = take else {
            self.dropped_sounds += 1;
            return;
        };
        // js: rate = 1 + (Math.random() - 0.5) * 0.08 unless FIXED_PITCH.
        let jitter = if cue.fixed_take || cue.sfx.fixed_pitch() {
            1.0
        } else {
            1.0 + (self.rng.next() - 0.5) * 0.08
        };
        let rate = f64::from(cue.rate) * jitter;
        let pan = self.resolve_pan(&cue.pan);
        let Some(data) = self.sfx_lib.get(&family).and_then(|v| v.get(idx)).cloned() else {
            self.dropped_sounds += 1;
            return;
        };
        // Per-sound volume is dB-additive on top of the bus volume.
        let mut data = data.volume(Value::Fixed(settings::linear_to_db(cue.gain)));
        data = data.playback_rate(Value::Fixed(PlaybackRate(rate)));
        data = data.panning(Value::Fixed(Panning(pan)));
        if cue.delay_frames > 0 {
            // ADR-010: exactly frames/60 s — js's stray *0.6 factor dropped.
            data = data.start_time(StartTime::Delayed(Duration::from_secs_f64(
                f64::from(cue.delay_frames) / 60.0,
            )));
        }
        let Some(buses) = self.buses.as_mut() else { return }; // silent mode
        let track = match cue.bus {
            Bus::Music => &mut buses.music,
            Bus::Sfx => &mut buses.sfx,
            Bus::Voice => &mut buses.voice,
            Bus::Ui => &mut buses.ui,
        };
        if track.play(data).is_err() {
            self.dropped_sounds += 1;
        }
    }

    /// Pick a take for `sfx`, walking the js FALLBACKS chain when a family
    /// has no loaded takes. Updates the no-immediate-repeat memory.
    fn choose_take(&mut self, sfx: Sfx) -> Option<(Sfx, usize)> {
        let mut family = sfx;
        loop {
            let n = self.sfx_lib.get(&family).map_or(0, Vec::len);
            if n > 0 {
                let idx = pick_take(&mut self.rng, n, self.last_take.get(&family).copied());
                self.last_take.insert(family, idx);
                return Some((family, idx));
            }
            family = family.fallback()?;
        }
    }

    fn resolve_pan(&self, src: &PanSource) -> f32 {
        let norm = |x: f32| (x / STAGE_HALF).clamp(-1.0, 1.0) * self.pan_width;
        match src {
            PanSource::Center => 0.0,
            // The action point sits between the fighters (sim sfx carry no owner).
            PanSource::Action => {
                if self.positions_known {
                    norm((self.fighter_x[0] + self.fighter_x[1]) * 0.5)
                } else {
                    0.0
                }
            }
            PanSource::Fighter(side) => match side {
                Side::P1 => {
                    if self.positions_known {
                        norm(self.fighter_x[0])
                    } else {
                        -0.25 // js voice fallback before positions exist
                    }
                }
                Side::P2 => {
                    if self.positions_known {
                        norm(self.fighter_x[1])
                    } else {
                        0.25
                    }
                }
                Side::Center => 0.0,
            },
            PanSource::WorldX(x) => norm(*x),
        }
    }

    // ---------------------------------------------------------------- voice

    /// js/audio.js `voice(id, line, side, chance, index)` — same signature as
    /// the sim's [`rokugan_sim::matchsim::MatchHooks::voice`]; returns the
    /// line length in seconds (JS `undefined` → `None`, which the sim
    /// coalesces to 0 for intro pacing).
    pub fn voice(
        &mut self,
        id: &str,
        line: &str,
        side: i32,
        chance: f64,
        index: Option<f64>,
    ) -> Option<f64> {
        if self.settings.voice_lang == VoiceLang::Off {
            return None;
        }
        // js:139 — `Math.random() > chance` skips the line.
        if self.rng.next() > chance {
            return None;
        }
        let line_enum = VoiceLine::from_name(line)?;
        self.load_voices(id);
        let set = self.voices.get(id)?.lines.get(line)?;
        let now = Instant::now();
        // js:145 — let the current line finish unless ko/super interrupt.
        if let Some(end) = self.last_voice_end.get(id).copied() {
            let busy = end.saturating_duration_since(now) > VOICE_OVERLAP_TOL;
            if busy && !line_enum.interrupts() {
                return None;
            }
        }
        // js:149-152 — Rensei's only ja win recording translates quote 1.
        let mut idx = index.and_then(|f| if f.is_finite() && f >= 0.0 { Some(f as usize) } else { None });
        if line_enum == VoiceLine::Win && self.settings.voice_lang == VoiceLang::Ja && id == "rensei" {
            match idx {
                Some(1) => idx = Some(0),
                Some(_) => return None,
                None => {}
            }
        }
        let data = match idx {
            // Scripted index: positional — a missing take stays silent.
            Some(i) => set.takes.get(i).and_then(|o| o.as_ref())?.clone(),
            None => {
                if set.takes.is_empty() {
                    return None;
                }
                let i = (self.rng.next() * set.takes.len() as f64) as usize % set.takes.len();
                set.takes[i].clone()?
            }
        };
        // js:146 — ko/super cut the fighter's current line off. The port fades
        // the old bark out over 50 ms instead of a hard stop (click guard).
        if line_enum.interrupts() {
            if let Some(prev) = self.voice_handles.get_mut(id) {
                prev.stop(Tween {
                    start_time: StartTime::Immediate,
                    duration: VOICE_OVERLAP_TOL,
                    easing: Easing::Linear,
                });
            }
        }
        let pan = self.resolve_pan(&PanSource::Fighter(Side::from_sim(side)));
        if let Some(buses) = self.buses.as_mut() {
            // Voices never pitch-jitter (js plays rate 1).
            let played = data.panning(Value::Fixed(Panning(pan)));
            match buses.voice.play(played) {
                Ok(h) => {
                    self.voice_handles.insert(id.to_string(), h);
                }
                Err(_) => self.dropped_sounds += 1,
            }
        }
        let dur = data.duration().as_secs_f64();
        self.last_voice_end.insert(id.to_string(), now + Duration::from_secs_f64(dur));
        Some(dur)
    }

    /// Typed [`VoiceCue`] entry point (delegates to [`AudioEngine::voice`]).
    pub fn voice_cue(&mut self, cue: &VoiceCue) -> Option<f64> {
        let side = match cue.side {
            Side::P1 => 1,
            Side::P2 => 2,
            Side::Center => 0,
        };
        self.voice(
            &cue.fighter,
            &cue.line.name(),
            side,
            f64::from(cue.chance),
            cue.index.map(|i| i as f64),
        )
    }

    /// Switch voice language: fades out current barks, drops the cache so the
    /// new language decodes lazily (js `setVoiceLang` reloaded; lazy is the
    /// same observable behaviour without eager decode spikes).
    pub fn set_voice_lang(&mut self, lang: VoiceLang) {
        if self.settings.voice_lang == lang {
            return;
        }
        for h in self.voice_handles.values_mut() {
            h.stop(Tween {
                start_time: StartTime::Immediate,
                duration: Duration::from_millis(60),
                easing: Easing::Linear,
            });
        }
        self.voice_handles.clear();
        self.voices.clear();
        self.settings.voice_lang = lang;
    }

    // ---------------------------------------------------------------- music

    /// Play (or crossfade to) arena BGM. Deduped by key like js `dataset.key`;
    /// loops the whole file; failure to load leaves the key unset so a later
    /// call can retry.
    pub fn play_music(&mut self, key: &str) {
        if self.music_key.as_deref() == Some(key) {
            return;
        }
        self.reap_music();
        let Some(root) = self.root.clone() else {
            self.music_key = Some(key.to_string());
            return;
        };
        let Some(buses) = self.buses.as_mut() else {
            // Silent mode: track the key (dedup + reports) without decoding.
            self.music_key = Some(key.to_string());
            return;
        };
        let path = root.music(key);
        let data = match StreamingSoundData::from_file(&path) {
            Ok(d) => d,
            Err(e) => {
                self.asset_errors.push(assets::AssetError::Decode(path, e.to_string()));
                return;
            }
        };
        let fade = if self.music_key.is_some() {
            CROSSFADE_SECS
        } else {
            FIRST_FADE_SECS
        };
        let data = data
            .loop_region(Region { start: 0.0.into(), end: EndPosition::EndOfAudio })
            .fade_in_tween(Some(Tween {
                start_time: StartTime::Immediate,
                duration: Duration::from_secs_f64(fade),
                easing: Easing::Linear,
            }));
        // Crossfade out the previous track over the same window (upgrade —
        // js hard-cut). The old handle is reaped lazily once it has finished.
        if let Some(mut old) = self.music_current.take() {
            old.stop(Tween {
                start_time: StartTime::Immediate,
                duration: Duration::from_secs_f64(CROSSFADE_SECS),
                easing: Easing::Linear,
            });
            self.music_pending
                .push((old, Instant::now() + Duration::from_secs_f64(CROSSFADE_SECS + 0.5)));
        }
        match buses.bgm.play(data) {
            Ok(h) => {
                self.music_current = Some(h);
                self.music_key = Some(key.to_string());
            }
            Err(_) => self.dropped_sounds += 1,
        }
    }

    /// Fade the current track out and forget the key (title → menu etc.).
    pub fn stop_music(&mut self) {
        if let Some(mut old) = self.music_current.take() {
            old.stop(Tween {
                start_time: StartTime::Immediate,
                duration: Duration::from_secs_f64(CROSSFADE_SECS),
                easing: Easing::Linear,
            });
            self.music_pending
                .push((old, Instant::now() + Duration::from_secs_f64(CROSSFADE_SECS + 0.5)));
        }
        self.music_key = None;
    }

    fn reap_music(&mut self) {
        let now = Instant::now();
        self.music_pending.retain(|(_, deadline)| *deadline > now);
    }

    // ----------------------------------------------------------------- duck

    /// js/audio.js `duck(level, sec)`: dip the BGM to `level` × full, hold,
    /// then walk back over 0.6 s (envelope on the audio thread — see
    /// [`crate::envelope`]). Works silent too (state posted, nothing plays).
    pub fn duck(&mut self, level: f64, hold_sec: f64) {
        self.duck_state.request(
            level.clamp(0.0, 1.0) as f32,
            Duration::from_secs_f64(hold_sec.max(0.0)),
        );
    }

    // -------------------------------------------------------------- control

    /// Live volume settings (options menu). Bus volumes are single writes per
    /// channel — no command-channel races; language changes reload voices.
    pub fn apply_settings(&mut self, s: AudioSettings) {
        let lang_changed = s.voice_lang != self.settings.voice_lang;
        self.settings = s.clamped();
        if let Some(buses) = self.buses.as_mut() {
            buses.sfx.set_volume(self.settings.bus_db(Bus::Sfx), Tween::default());
            buses.voice.set_volume(self.settings.bus_db(Bus::Voice), Tween::default());
            buses.ui.set_volume(self.settings.bus_db(Bus::Ui), Tween::default());
            buses.music.set_volume(self.settings.bus_db(Bus::Music), Tween::default());
        }
        if lang_changed {
            let lang = self.settings.voice_lang;
            self.set_voice_lang(lang);
        }
    }

    #[must_use]
    pub fn settings(&self) -> &AudioSettings {
        &self.settings
    }

    /// Fighter world-x for spatial pan (app feeds these each frame from sim
    /// state). Until set, pans fall back to js's ±0.25 voice offsets.
    pub fn set_fighter_positions(&mut self, p1_x: f32, p2_x: f32) {
        self.fighter_x = [p1_x, p2_x];
        self.positions_known = true;
    }

    #[must_use]
    pub fn fighter_positions(&self) -> Option<[f32; 2]> {
        self.positions_known.then_some(self.fighter_x)
    }

    /// Stereo width scale (1.0 = stage edge to edge). Default 1.0.
    pub fn set_pan_width(&mut self, width: f32) {
        self.pan_width = width.clamp(0.0, 1.0);
    }

    #[must_use]
    pub fn degraded(&self) -> Option<&str> {
        self.degraded.as_deref()
    }

    #[must_use]
    pub fn root(&self) -> Option<&AssetRoot> {
        self.root.as_ref()
    }

    #[must_use]
    pub fn asset_errors(&self) -> &[assets::AssetError] {
        &self.asset_errors
    }

    #[must_use]
    pub fn stats(&self) -> EngineStats {
        EngineStats {
            sfx_families: self.sfx_lib.len(),
            sfx_takes: self.sfx_lib.values().map(Vec::len).sum(),
            voice_fighters_cached: self.voices.len(),
            music_key: self.music_key.clone(),
            dropped_sounds: self.dropped_sounds,
            unknown_sim_sfx: self.unknown_sim_sfx,
        }
    }

    /// End the previous bout's voice sequence without discarding decoded takes.
    /// A wall-clock overlap guard from that bout must not suppress the new
    /// bout's intro: its returned duration sets the simulation's fight frame.
    pub fn reset_bout_voices(&mut self) {
        for (_, mut handle) in std::mem::take(&mut self.voice_handles) {
            handle.stop(Tween { duration: VOICE_OVERLAP_TOL, ..Default::default() });
        }
        self.last_voice_end.clear();
    }

    /// Cosmetic RNG seed (take/pitch/voice draws) — for reproducible tests.
    pub fn reseed(&mut self, seed: u32) {
        self.rng = Rng::new(seed);
    }
}

impl AudioEngine<kira::DefaultBackend> {
    /// Production constructor: loads the sfx library, then opens a cpal
    /// device. **Never fails** — with no audio device (headless CI) the
    /// engine degrades to silent mode and [`AudioEngine::degraded`] explains.
    pub fn new(settings: AudioSettings, root: Option<AssetRoot>) -> Self {
        let mut eng = AudioEngine::silent(settings, root);
        match open_device_manager() {
            Ok(mgr) => {
                if let Err(msg) = eng.attach_manager(mgr) {
                    eng.degraded = Some(msg);
                }
            }
            Err(msg) => eng.degraded = Some(msg),
        }
        eng
    }

    /// Force silent mode without probing for a device (tests, tools).
    pub fn headless(settings: AudioSettings, root: Option<AssetRoot>) -> Self {
        AudioEngine::silent(settings, root)
    }

    /// Device-backed constructor with a deterministic cosmetic RNG.
    pub fn with_seed(settings: AudioSettings, root: Option<AssetRoot>, seed: u32) -> Self {
        let mut eng = AudioEngine::new_with_seed(settings, root, seed);
        match open_device_manager() {
            Ok(mgr) => {
                if let Err(msg) = eng.attach_manager(mgr) {
                    eng.degraded = Some(msg);
                }
            }
            Err(msg) => eng.degraded = Some(msg),
        }
        eng
    }
}

fn default_seed() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u32)
        .unwrap_or(0x5eed)
}

/// js/audio.js compressor: threshold -14 dB, ratio 4, attack 3 ms, release
/// 180 ms. kira has no knee knob (ADR-010 "knee gap" — documented here).
fn compressor_main() -> MainTrackBuilder {
    let comp = CompressorBuilder::new()
        .threshold(-14.0)
        .ratio(4.0)
        .attack_duration(Duration::from_millis(3))
        .release_duration(Duration::from_secs_f64(0.18));
    MainTrackBuilder::new().sound_capacity(8).with_effect(comp)
}

fn open_device_manager() -> Result<AudioManager<kira::DefaultBackend>, String> {
    let mut settings = AudioManagerSettings::<kira::DefaultBackend>::default();
    settings.main_track_builder = compressor_main();
    AudioManager::new(settings).map_err(|e| format!("audio device unavailable: {e}"))
}

fn bus_track(volume: Decibels, sounds: usize) -> TrackBuilder {
    TrackBuilder::new()
        .volume(Value::Fixed(volume))
        .sound_capacity(sounds)
        // Holds the bus for the engine's lifetime even between one-shots.
        .persist_until_sounds_finish(true)
}

fn decode_takes(
    path: impl Fn(u32) -> std::path::PathBuf,
    n: u32,
    errors: &mut Vec<assets::AssetError>,
) -> Vec<StaticSoundData> {
    let mut takes = Vec::new();
    for k in 0..n {
        let p = path(k);
        match StaticSoundData::from_file(&p) {
            Ok(d) => takes.push(d),
            Err(e) => errors.push(assets::AssetError::Decode(p, e.to_string())),
        }
    }
    takes
}

/// Uniform take pick with **no immediate repeat** (task requirement; js could
/// re-roll the same take). `rng.next()` ∈ [0,1).
fn pick_take(rng: &mut Rng, n: usize, last: Option<usize>) -> usize {
    debug_assert!(n > 0);
    if n <= 1 {
        return 0;
    }
    let i = (rng.next() * n as f64).floor() as usize % n;
    if Some(i) == last {
        (i + 1) % n
    } else {
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_take_never_repeats_immediately() {
        let mut rng = Rng::new(7);
        let mut last = None;
        for _ in 0..10_000 {
            let i = pick_take(&mut rng, 4, last);
            assert!(i < 4);
            assert_ne!(Some(i), last, "immediate repeat leaked");
            last = Some(i);
        }
    }

    #[test]
    fn pick_take_single_and_bounds() {
        let mut rng = Rng::new(1);
        assert_eq!(pick_take(&mut rng, 1, Some(0)), 0);
        for _ in 0..100 {
            let i = pick_take(&mut rng, 3, None);
            assert!(i < 3);
        }
    }

    #[test]
    fn pan_normalisation_and_fallbacks() {
        let mut eng = AudioEngine::<kira::DefaultBackend>::headless(AudioSettings::default(), None);
        // Unknown positions → js voice fallbacks.
        assert_eq!(eng.resolve_pan(&PanSource::Fighter(Side::P1)), -0.25);
        assert_eq!(eng.resolve_pan(&PanSource::Fighter(Side::P2)), 0.25);
        assert_eq!(eng.resolve_pan(&PanSource::Center), 0.0);
        assert_eq!(eng.resolve_pan(&PanSource::Action), 0.0);
        // Known positions → x/stage-edge, clamped.
        eng.set_fighter_positions(-6.2, 3.1);
        assert!((eng.resolve_pan(&PanSource::Fighter(Side::P1)) + 1.0).abs() < 1e-6);
        assert!((eng.resolve_pan(&PanSource::Fighter(Side::P2)) - 0.5).abs() < 1e-6);
        // Action = midpoint between fighters ((-6.2 + 3.1)/2 / 6.2 = -0.25).
        assert!((eng.resolve_pan(&PanSource::Action) + 0.25).abs() < 1e-6);
        assert!(eng.resolve_pan(&PanSource::WorldX(99.0)) <= 1.0);
        eng.set_pan_width(0.5);
        assert!((eng.resolve_pan(&PanSource::Fighter(Side::P2)) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn silent_engine_survives_every_event() {
        let root = AssetRoot::discover();
        let mut eng = AudioEngine::<kira::DefaultBackend>::headless(AudioSettings::default(), root);
        for ev in SoundEvent::catalog() {
            eng.play_event(&ev);
        }
        for name in ["taiko", "fight", "ko", "gong", "no_such_sound"] {
            eng.on_sim_sfx(name);
        }
        assert_eq!(eng.stats().unknown_sim_sfx, 1);
        assert!(eng.degraded().is_some());
    }

    #[test]
    fn voice_returns_durations_headless_and_throttles() {
        let Some(root) = AssetRoot::discover() else {
            eprintln!("assets not found — skipping");
            return;
        };
        let fighters = root.voiced_fighters(VoiceLang::Ja);
        assert!(!fighters.is_empty(), "expected voiced fighters");
        let mut eng = AudioEngine::<kira::DefaultBackend>::headless(
            AudioSettings::default(),
            Some(root),
        );
        let id = &fighters[0];
        // chance 1 → always draws; intro lines exist for every fighter.
        let d1 = eng.voice(id, "intro", 1, 1.0, None);
        assert!(d1.is_some() && d1.unwrap() > 0.0, "intro duration for {id}");
        // Immediately after: a non-interrupting line is throttled (js:145).
        assert_eq!(eng.voice(id, "attack", 1, 1.0, None), None);
        // ...but ko interrupts and still plays.
        let dko = eng.voice(id, "ko", 1, 1.0, None);
        assert!(dko.is_some(), "ko must not be throttled");
        // chance 0 → never plays (js Math.random() > 0 almost surely).
        assert_eq!(eng.voice(id, "hurt", 1, 0.0, None), None);
    }

    #[test]
    fn road_bout_reset_rearms_the_same_intro_duration() {
        let mut eng = AudioEngine::<kira::DefaultBackend>::headless(AudioSettings::default(), AssetRoot::discover());
        let first = eng.voice("natsuko", "intro", 1, 1.0, Some(0.0)).unwrap();
        eng.last_voice_end.insert("natsuko".into(), Instant::now() + Duration::from_secs(60));
        assert_eq!(eng.voice("natsuko", "intro", 1, 1.0, Some(0.0)), None);
        eng.reset_bout_voices();
        assert_eq!(eng.voice("natsuko", "intro", 1, 1.0, Some(0.0)), Some(first));
    }

    #[test]
    fn voice_lang_off_is_silent_and_none() {
        let root = AssetRoot::discover();
        let mut eng = AudioEngine::<kira::DefaultBackend>::headless(
            AudioSettings { voice_lang: VoiceLang::Off, ..Default::default() },
            root,
        );
        assert_eq!(eng.voice("haruki", "attack", 1, 1.0, None), None);
    }

    #[test]
    fn music_key_dedup_and_stats() {
        let mut eng = AudioEngine::<kira::DefaultBackend>::headless(AudioSettings::default(), None);
        eng.play_music("kaiu_wall");
        assert_eq!(eng.stats().music_key.as_deref(), Some("kaiu_wall"));
        eng.play_music("kaiu_wall"); // deduped, no state change
        assert_eq!(eng.stats().music_key.as_deref(), Some("kaiu_wall"));
        eng.stop_music();
        assert_eq!(eng.stats().music_key, None);
    }

    #[test]
    fn duck_reaches_shared_state() {
        let mut eng = AudioEngine::<kira::DefaultBackend>::headless(AudioSettings::default(), None);
        eng.duck(0.25, 2.4);
        let (epoch, level, hold) = eng.duck_state.snapshot();
        assert_eq!(epoch, 1);
        assert!((level - 0.25).abs() < 1e-6);
        assert_eq!(hold, Duration::from_secs_f64(2.4));
    }

    #[test]
    fn settings_apply_clamps_and_persists_fields() {
        let mut eng = AudioEngine::<kira::DefaultBackend>::headless(AudioSettings::default(), None);
        eng.apply_settings(AudioSettings {
            music: 5.0,
            sfx: -2.0,
            voice: 0.5,
            ui: 1.0,
            voice_lang: VoiceLang::En,
        });
        assert_eq!(eng.settings().music, 1.0);
        assert_eq!(eng.settings().sfx, 0.0);
        assert_eq!(eng.settings().voice_lang, VoiceLang::En);
    }
}