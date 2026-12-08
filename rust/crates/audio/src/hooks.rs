//! The [`MatchHooks`] → audio adapter: drops a [`crate::AudioEngine`] into a
//! match so the sim's sound hooks drive it directly.
//!
//! Only the audio-shaped hooks do anything; the HUD hooks (`stamp`, `popup`,
//! `flash`, `cut_in`, `wipe`, `victory_off`, `announce` except "Time!") are
//! no-ops here because they belong to U7's combined sink — the sim already
//! raises their audible counterparts through `sfx`/`voice`/`duck`/`emit`
//! (game.js:495 'ko' rides `sfx('ko')` + `duck`, :503 'Time!' is mapped to
//! the adopted gong in [`AudioEngine::on_announce`]).

use rokugan_sim::matchsim::{EmitPayload, MatchHooks};

use crate::AudioEngine;

/// Audio-only [`MatchHooks`] implementation wrapping an engine.
pub struct AudioMatchHooks<'a, B: kira::backend::Backend> {
    /// The engine every audio hook delegates to.
    pub engine: &'a mut AudioEngine<B>,
}

impl<'a, B: kira::backend::Backend> AudioMatchHooks<'a, B> {
    /// Wrap an engine.
    pub fn new(engine: &'a mut AudioEngine<B>) -> Self {
        Self { engine }
    }
}

impl<B: kira::backend::Backend> MatchHooks for AudioMatchHooks<'_, B> {
    fn voice(&mut self, id: &str, line: &str, side: i32, chance: f64, index: Option<f64>) -> Option<f64> {
        self.engine.voice(id, line, side, chance, index)
    }

    fn sfx(&mut self, name: &str) {
        self.engine.on_sim_sfx(name);
    }

    fn stamp(&mut self, _big: &str, _small: &str) {}

    fn victory_off(&mut self) {}

    fn emit(&mut self, payload: EmitPayload) {
        self.engine.on_emit(&payload);
    }

    fn popup(&mut self, _side: i32, _text: &str, _color: u32) {}

    fn announce(&mut self, text: &str, kind: &str) {
        self.engine.on_announce(text, kind);
    }

    fn flash(&mut self, _amount: f64) {}

    fn duck(&mut self, level: f64, sec: f64) {
        self.engine.duck(level, sec);
    }

    fn cut_in(&mut self, _fighter_id: &str, _move_name: &str) {}

    fn victory(&mut self, _fighter_id: &str, _quote: Option<&str>, perfect: bool) {
        self.engine.on_victory(perfect);
    }

    fn wipe(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssetRoot, AudioSettings};

    /// The adapter must satisfy the full trait surface and route every audio
    /// hook without panicking (headless engine — no device needed).
    #[test]
    fn adapter_routes_all_hooks() {
        let mut engine = AudioEngine::headless(AudioSettings::default(), AssetRoot::discover());
        {
            let mut hooks = AudioMatchHooks::new(&mut engine);
            // Direct hook calls (the shapes matchsim.rs exercises).
            let _ = hooks.voice("haruki", "intro", 1, 1.0, Some(0.0));
            hooks.sfx("taiko");
            hooks.sfx("no_such_sound"); // counted, not fatal
            hooks.emit(EmitPayload::Ko { winner: "a".into(), loser: "b".into(), is_super: true });
            hooks.duck(0.25, 2.4);
            hooks.announce("Time!", "ko");
            hooks.victory("haruki", Some("quote"), true);
            // HUD no-ops compile + run.
            hooks.stamp("一本", "1");
            hooks.victory_off();
            hooks.popup(1, "COUNTER", 0xffffff);
            hooks.flash(0.9);
            hooks.cut_in("haruki", "issen");
            hooks.wipe();
        }
        let stats = engine.stats();
        assert_eq!(stats.unknown_sim_sfx, 1);
    }
}