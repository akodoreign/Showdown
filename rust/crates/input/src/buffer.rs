//! The sub-frame tap latch ("input buffer").
//!
//! Browsers deliver keydown AND keyup as events, but js/input.js sampled
//! `keys.has(code)` once per 60 Hz poll (:51-54) — a tap that began and ended
//! inside one frame left no trace at all. The hub latches every press code for
//! `window_frames` polls so quick taps survive sampling; window 0 reproduces
//! the old sampling behaviour exactly (`frame < t + 0` is never true).

use std::collections::HashMap;

use winit::keyboard::KeyCode;

#[derive(Clone, Debug)]
pub struct TapBuffer {
    window_frames: u64,
    presses: HashMap<KeyCode, u64>,
}

impl TapBuffer {
    /// `window_frames` polls of visibility per press. 0 = js parity (no latch);
    /// the shipped default is 2 (~33 ms grace at 60 Hz).
    #[must_use]
    pub fn new(window_frames: u32) -> Self {
        Self { window_frames: window_frames as u64, presses: HashMap::new() }
    }

    /// Record a non-repeat keydown at `frame`.
    pub fn note_press(&mut self, code: KeyCode, frame: u64) {
        self.presses.insert(code, frame);
    }

    /// Was `code` pressed within the last `window_frames` polls (inclusive of
    /// the press frame)? Held keys don't need this — callers OR it with the
    /// live held state.
    #[must_use]
    pub fn latched(&self, code: KeyCode, frame: u64) -> bool {
        self.window_frames > 0
            && self
                .presses
                .get(&code)
                .is_some_and(|t| frame >= *t && frame < t + self.window_frames)
    }

    /// Any of `codes` latched (the per-action merge in the hub).
    #[must_use]
    pub fn latched_any(&self, codes: &[KeyCode], frame: u64) -> bool {
        codes.iter().copied().any(|c| self.latched(c, frame))
    }

    /// Drop expired entries (bounds memory for long sessions).
    pub fn prune(&mut self, frame: u64) {
        if self.window_frames == 0 {
            self.presses.clear();
            return;
        }
        self.presses.retain(|_, t| frame < *t + self.window_frames);
    }

    /// Test/inspection hook.
    #[must_use]
    pub fn window(&self) -> u32 {
        self.window_frames as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: KeyCode = KeyCode::KeyJ; // P1 attack, arbitrary but concrete
    const B: KeyCode = KeyCode::KeyK;

    #[test]
    fn subframe_tap_survives_the_window() {
        // keydown+keyup between two polls (the js miss): the press was noted,
        // so it reads held for `window` polls after the note frame.
        let mut buf = TapBuffer::new(2);
        buf.note_press(A, 10);
        assert!(buf.latched(A, 10));
        assert!(buf.latched(A, 11));
        assert!(!buf.latched(A, 12), "window of 2 polls: frames 10, 11 only");
    }

    #[test]
    fn window_zero_is_js_parity() {
        let mut buf = TapBuffer::new(0);
        buf.note_press(A, 10);
        assert!(!buf.latched(A, 10)); // never visible — old sampling semantics
    }

    #[test]
    fn repress_extends_window() {
        let mut buf = TapBuffer::new(2);
        buf.note_press(A, 5);
        buf.note_press(A, 8); // a second tap refreshes the stamp
        assert!(buf.latched(A, 9));
        assert!(!buf.latched(A, 10));
    }

    #[test]
    fn latched_any_per_action() {
        let mut buf = TapBuffer::new(2);
        buf.note_press(B, 3);
        assert!(buf.latched_any(&[A, B], 4));
        assert!(!buf.latched_any(&[A], 4));
    }

    #[test]
    fn prune_bounds_memory() {
        let mut buf = TapBuffer::new(2);
        for i in 0..100u64 {
            buf.note_press(KeyCode::KeyZ, i);
            buf.prune(i + 5);
        }
        assert!(buf.presses.len() < 5);
    }

    #[test]
    fn presses_before_now_are_ignored() {
        // A stale frame stamp (clock weirdness) must not latch backwards.
        let mut buf = TapBuffer::new(3);
        buf.note_press(A, 10);
        assert!(!buf.latched(A, 9));
    }
}
