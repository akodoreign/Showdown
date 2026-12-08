//! Asset integration tests (task U5): every referenced `.ogg` decodes, and
//! every semantic [`SoundEvent`] maps to assets that exist on disk.
//!
//! These run against the real repo `assets/` tree via [`AssetRoot::discover`]
//! (the test binary's cwd is `crates/audio`, so the walk-up finds the repo).

use std::collections::BTreeSet;

use rokugan_audio::assets::{all_music_keys, AssetRoot, VoiceLang};
use rokugan_audio::event::{SoundEvent, Sfx};
use rokugan_audio::{AudioEngine, AudioSettings};
use kira::sound::static_sound::StaticSoundData;
use kira::sound::streaming::StreamingSoundData;

fn root() -> AssetRoot {
    AssetRoot::discover().expect("assets/ not found walking up from the crate dir")
}

/// Every sfx family named by `sfx.json` + the adopted extras decodes, and
/// every take file exists. Decoding through kira's symphonia path is the
/// real check (container + vorbis payload), same as playback uses.
#[test]
fn every_sfx_take_decodes() {
    let root = root();
    let manifest = root.load_sfx_manifest().expect("sfx.json");
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for (name, n) in &manifest {
        for k in 0..*n {
            let path = root.sfx_take(name, k);
            match StaticSoundData::from_file(&path) {
                Ok(d) => {
                    assert!(d.num_frames() > 0, "{name}_{k}: empty decode");
                    checked += 1;
                }
                Err(e) => failures.push(format!("{}: {e}", path.display())),
            }
        }
    }
    for &(sfx, n) in Sfx::EXTRA {
        for k in 0..n {
            let path = root.sfx_take(sfx.name(), k);
            match StaticSoundData::from_file(&path) {
                Ok(d) => {
                    assert!(d.num_frames() > 0, "{}_{k}: empty decode", sfx.name());
                    checked += 1;
                }
                Err(e) => failures.push(format!("{}: {e}", path.display())),
            }
        }
    }
    assert!(failures.is_empty(), "sfx decode failures:\n{}", failures.join("\n"));
    // Self-consistency: every take named by the manifest (plus the adopted
    // extras) decoded exactly once. The manifest lists 189 takes over 51
    // families at time of writing; assets/sfx also ships 23 orphan files the
    // manifest doesn't name — js/audio.js loads from the manifest too, so
    // orphans are dead weight, not a failure here.
    let expected = manifest.values().sum::<u32>() as usize
        + Sfx::EXTRA.iter().map(|&(_, n)| n as usize).sum::<usize>();
    assert_eq!(checked, expected, "decoded {checked} of {expected} referenced takes");
}

/// Every music key (10 arenas + title + interlude) opens as a stream and
/// reports a sane duration. Streaming decode is header-level here; the full
/// payload check happens on first playback in-game.
#[test]
fn every_music_track_opens() {
    let root = root();
    let keys = all_music_keys();
    assert_eq!(keys.len(), 12, "expected 10 arenas + title + interlude");
    let mut failures = Vec::new();
    for key in &keys {
        let path = root.music(key);
        match StreamingSoundData::from_file(&path) {
            Ok(d) => {
                let secs = d.duration().as_secs_f64();
                assert!(secs > 5.0, "{key}: suspiciously short ({secs:.1}s)");
            }
            Err(e) => failures.push(format!("{}: {e}", path.display())),
        }
    }
    assert!(failures.is_empty(), "music decode failures:\n{}", failures.join("\n"));
}

/// Every voice line/take referenced by every fighter's manifest in both
/// languages decodes (existence + container check; ~590 short files).
#[test]
fn every_voice_take_decodes() {
    let root = root();
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for lang in [VoiceLang::Ja, VoiceLang::En] {
        let fighters = root.voiced_fighters(lang);
        assert!(!fighters.is_empty(), "no voiced fighters for {lang:?}");
        for id in &fighters {
            let manifest = match root.load_voice_manifest(lang, id) {
                Ok(m) => m,
                Err(e) => {
                    failures.push(format!("{id}: {e}"));
                    continue;
                }
            };
            for (line, n) in &manifest {
                for k in 0..*n {
                    let Some(path) = root.voice_take(lang, id, line, k) else { continue };
                    match StaticSoundData::from_file(&path) {
                        Ok(d) => {
                            assert!(d.num_frames() > 0, "{}: empty decode", path.display());
                            checked += 1;
                        }
                        Err(e) => failures.push(format!("{}: {e}", path.display())),
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "voice decode failures:\n{}", failures.join("\n"));
    assert!(checked >= 500, "only {checked} voice takes decoded — expected ~590");
}

/// Task requirement: every [`SoundEvent`] in the catalog maps to sfx assets
/// that exist (family loaded, via fallback chain if needed), and every
/// manifest name round-trips through the [`Sfx`] enum (no orphans either way).
#[test]
fn every_sound_event_maps_to_existing_assets() {
    let root = root();
    // Families with ≥1 file on disk.
    let mut available: BTreeSet<Sfx> = BTreeSet::new();
    for (name, n) in root.load_sfx_manifest().expect("sfx.json") {
        if n > 0 {
            if let Some(s) = Sfx::from_name(&name) {
                available.insert(s);
            }
        }
    }
    for &(s, n) in Sfx::EXTRA {
        if n > 0 {
            available.insert(s);
        }
    }
    // js FALLBACKS chain closure: an event whose direct family is missing may
    // still resolve through fallbacks; verify every fallback target exists.
    fn resolves(s: Sfx, available: &BTreeSet<Sfx>) -> bool {
        let mut cur = s;
        loop {
            if available.contains(&cur) {
                return true;
            }
            match cur.fallback() {
                Some(f) => cur = f,
                None => return false,
            }
        }
    }
    let catalog = SoundEvent::catalog();
    assert!(catalog.len() > 200, "catalog looks truncated: {}", catalog.len()); // measured 270
    let mut unresolved = Vec::new();
    for ev in &catalog {
        for s in ev.sfx_needed() {
            if !resolves(s, &available) {
                unresolved.push(format!("{ev:?} needs {s} (no fallback on disk)"));
            }
        }
    }
    assert!(unresolved.is_empty(), "events without assets:\n{}", unresolved.join("\n"));

    // No orphan manifest names: every key in sfx.json is a known Sfx.
    for name in root.load_sfx_manifest().expect("sfx.json").keys() {
        assert!(Sfx::from_name(name).is_some(), "manifest name '{name}' has no Sfx variant");
    }
    // And every extra family's files are actually on disk (EXTRA take counts
    // verified against the directory, per event.rs).
    for &(s, n) in Sfx::EXTRA {
        for k in 0..n {
            assert!(root.sfx_take(s.name(), k).is_file(), "missing extra {}", s.name());
        }
    }
}

/// The engine loads the full library cleanly and every catalog event plays
/// without panicking in silent mode (headless degradation contract).
#[test]
fn engine_loads_library_and_survives_catalog() {
    let mut eng = AudioEngine::headless(AudioSettings::default(), Some(root()));
    let stats = eng.stats();
    assert!(stats.sfx_families >= 50, "families loaded: {}", stats.sfx_families);
    // 189 manifest takes + 7 extras at time of writing; floor leaves room
    // for asset churn (the exact equality lives in every_sfx_take_decodes).
    assert!(stats.sfx_takes >= 150, "takes loaded: {}", stats.sfx_takes);
    assert!(eng.asset_errors().is_empty(), "load errors: {:?}", eng.asset_errors());
    for ev in SoundEvent::catalog() {
        eng.play_event(&ev);
    }
    // Sim hook names from matchsim.rs call sites all classify.
    for name in ["taiko", "fight", "ko", "superFlash", "clang", "woodGuard", "vanish", "counter", "pickup", "slam", "pillar", "break"] {
        let before = eng.stats().unknown_sim_sfx;
        eng.on_sim_sfx(name);
        assert_eq!(eng.stats().unknown_sim_sfx, before, "'{name}' did not classify");
    }
    // Duck + music state work headless.
    eng.duck(0.25, 2.4);
    eng.play_music("kaiu_wall");
    assert_eq!(eng.stats().music_key.as_deref(), Some("kaiu_wall"));
}
