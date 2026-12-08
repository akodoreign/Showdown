//! Deterministic [`InputSource`] double — tests, replay harnesses and the
//! dummy-intent probes (game.js:199-201). Mirrors the hub's frame model
//! exactly (`prev`/`cur` snapshots, edges = cur && !prev) so anything that
//! passes against a [`ScriptedInput`] also passes against real devices.

use rokugan_sim::input::{InputSource, RawPad};

/// Two-player scripted input. Queue frames with [`set_frame`](Self::set_frame),
/// commit them one per simulated frame with [`commit`](Self::commit).
#[derive(Clone, Debug, Default)]
pub struct ScriptedInput {
    prev: [RawPad; 2],
    cur: [RawPad; 2],
    next: [RawPad; 2],
}

impl ScriptedInput {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue the pad state for `player` (1 or 2) at the NEXT commit. Out-of-
    /// range players are ignored (like js `cur[p]` lookups on blank slots).
    pub fn set_frame(&mut self, player: i32, pad: RawPad) {
        if let Some(pi) = slot(player) {
            self.next[pi] = pad;
        }
    }

    /// prev ← cur, cur ← next (one 60 Hz tick). Call once per frame BEFORE
    /// the sim reads.
    pub fn commit(&mut self) {
        self.prev = self.cur;
        self.cur = self.next;
    }

    /// The committed held state for `player`.
    #[must_use]
    pub fn pad(&self, player: i32) -> RawPad {
        slot(player).map_or(RawPad::default(), |pi| self.cur[pi])
    }
}

fn slot(player: i32) -> Option<usize> {
    match player {
        1 => Some(0),
        2 => Some(1),
        _ => None,
    }
}

impl InputSource for ScriptedInput {
    /// game.js:187 builds exactly `{A, B, C, D, evade}` — other names never
    /// occur; unknown ones read false (and stay false forever).
    fn pressed(&mut self, player: i32, btn: &str) -> bool {
        let Some(pi) = slot(player) else { return false };
        let (c, p) = (&self.cur[pi], &self.prev[pi]);
        match btn {
            "A" => c.a && !p.a,
            "B" => c.b && !p.b,
            "C" => c.c && !p.c,
            "D" => c.d && !p.d,
            "evade" => c.evade && !p.evade,
            _ => false,
        }
    }

    fn cur(&mut self, player: i32) -> RawPad {
        self.pad(player)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_fire_once_per_frame() {
        let mut s = ScriptedInput::new();
        let mut pad = RawPad::default();
        pad.a = true;
        s.set_frame(1, pad);
        s.commit(); // first frame with A held: prev neutral → edge fires
        assert!(s.pressed_dummy("A"));
        s.commit(); // still held, no new edge
        assert!(!s.pressed_dummy("A"));
    }

    // Tiny helper so the test reads like the sim's call pattern.
    impl ScriptedInput {
        fn pressed_dummy(&mut self, btn: &str) -> bool {
            InputSource::pressed(self, 1, btn)
        }
    }

    #[test]
    fn per_player_isolation_and_ranges() {
        let mut s = ScriptedInput::new();
        let mut pad = RawPad::default();
        pad.d = true;
        s.set_frame(2, pad);
        s.commit();
        assert!(InputSource::pressed(&mut s, 2, "D"));
        assert!(!InputSource::pressed(&mut s, 1, "D"));
        // Out-of-range players are inert, never panic.
        assert!(!InputSource::pressed(&mut s, 0, "A"));
        assert!(!InputSource::pressed(&mut s, 3, "A"));
        let blank = s.cur(7);
        assert!(!blank.up && !blank.a && !blank.d && !blank.hk && blank.depth.is_none());
    }

    #[test]
    fn unknown_button_names_read_false() {
        let mut s = ScriptedInput::new();
        let mut pad = RawPad::default();
        pad.hk = true; // held HK exists in RawPad …
        s.set_frame(1, pad);
        s.commit();
        // … but the sim's pressed() vocabulary is only A/B/C/D/evade.
        assert!(!InputSource::pressed(&mut s, 1, "HK"));
        assert!(!InputSource::pressed(&mut s, 1, "start"));
    }
}
