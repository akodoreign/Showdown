//! Menu navigation events and hold-to-repeat timing.
//!
//! [`MenuNav`] is the task's event shape (up/down/left/right/confirm/back/pause);
//! the hub builds it from fresh press edges exactly like js/input.js `menu()`
//! (:153-164): confirm = A or C, back = B or the pad Back button, pause = Start.
//! [`MenuRepeater`] adds hold-to-scroll timing (an upgrade over js's raw edges —
//! holding a direction in js only ever moved the cursor once).

/// One frame of menu navigation events for one consumer (merged across both
/// players by the hub, like js `menu()`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuNav {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// A or C fresh press.
    pub confirm: bool,
    /// B or the pad Back button fresh press.
    pub back: bool,
    /// Start fresh press (pause / options).
    pub pause: bool,
}

impl MenuNav {
    /// True when no event fired this frame.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        *self == Self::default()
    }
}

/// One direction's hold-to-repeat state machine. The INITIAL press is an edge
/// event (handled by the caller); this fires only the extra repeat steps while
/// the key/button stays held: first repeat at `held_since + delay_frames`,
/// then every `interval_frames`.
#[derive(Clone, Debug)]
pub struct MenuRepeat {
    delay_frames: u64,
    interval_frames: u64,
    held_since: Option<u64>,
    next_at: u64,
}

impl MenuRepeat {
    #[must_use]
    pub fn new(delay_frames: u32, interval_frames: u32) -> Self {
        Self {
            delay_frames: delay_frames as u64,
            // An interval of 0 would spin every frame; clamp to 1.
            interval_frames: (interval_frames as u64).max(1),
            held_since: None,
            next_at: 0,
        }
    }

    /// Feed this frame's held state; true = a repeat step should fire now.
    pub fn tick(&mut self, held: bool, frame: u64) -> bool {
        if !held {
            self.held_since = None;
            return false;
        }
        match self.held_since {
            None => {
                // Frame of the initial press: no repeat (the edge already moved).
                self.held_since = Some(frame);
                self.next_at = frame + self.delay_frames;
                false
            }
            Some(_) => {
                if frame >= self.next_at {
                    self.next_at = frame + self.interval_frames;
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Reset (e.g. when the hub is re-created mid-menu).
    pub fn reset(&mut self) {
        self.held_since = None;
    }
}

/// The four directions' repeaters, advanced together by the hub each poll.
#[derive(Clone, Debug)]
pub struct MenuRepeater {
    pub up: MenuRepeat,
    pub down: MenuRepeat,
    pub left: MenuRepeat,
    pub right: MenuRepeat,
}

impl MenuRepeater {
    #[must_use]
    pub fn new(delay_frames: u32, interval_frames: u32) -> Self {
        Self {
            up: MenuRepeat::new(delay_frames, interval_frames),
            down: MenuRepeat::new(delay_frames, interval_frames),
            left: MenuRepeat::new(delay_frames, interval_frames),
            right: MenuRepeat::new(delay_frames, interval_frames),
        }
    }

    /// Advance all four with the CLEANED held directions; returns the repeat
    /// events (to OR into [`MenuNav`]).
    #[must_use]
    pub fn tick(
        &mut self,
        up: bool,
        down: bool,
        left: bool,
        right: bool,
        frame: u64,
    ) -> MenuNav {
        MenuNav {
            up: self.up.tick(up, frame),
            down: self.down.tick(down, frame),
            left: self.left.tick(left, frame),
            right: self.right.tick(right, frame),
            confirm: false,
            back: false,
            pause: false,
        }
    }

    pub fn reset(&mut self) {
        self.up.reset();
        self.down.reset();
        self.left.reset();
        self.right.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_timing_exact() {
        // delay 20, interval 4: hold from frame 0.
        let mut r = MenuRepeat::new(20, 4);
        assert!(!r.tick(true, 0), "initial press frame never repeats");
        for f in 1..20 {
            assert!(!r.tick(true, f), "no repeat before delay at {f}");
        }
        assert!(r.tick(true, 20), "first repeat AT held_since + delay");
        assert!(!r.tick(true, 21));
        assert!(!r.tick(true, 23));
        assert!(r.tick(true, 24), "then every interval");
        assert!(r.tick(true, 28));
    }

    #[test]
    fn release_resets_the_delay() {
        let mut r = MenuRepeat::new(20, 4);
        for f in 0..30 {
            r.tick(true, f);
        }
        assert!(!r.tick(false, 30), "release frame never repeats");
        // Re-press restarts the full delay.
        assert!(!r.tick(true, 31));
        for f in 32..51 {
            assert!(!r.tick(true, f));
        }
        assert!(r.tick(true, 51), "delay restarts from the new press");
    }

    #[test]
    fn short_holds_never_repeat() {
        let mut r = MenuRepeat::new(20, 4);
        for f in 0..19 {
            assert!(!r.tick(true, f));
        }
        assert!(!r.tick(false, 19), "released just before the delay");
    }

    #[test]
    fn interval_floor_of_one() {
        let mut r = MenuRepeat::new(0, 0);
        assert!(!r.tick(true, 0)); // delay 0: press frame itself is not a repeat
        assert!(r.tick(true, 1), "interval clamped to 1");
        assert!(r.tick(true, 2));
    }

    #[test]
    fn repeater_advances_all_directions() {
        let mut rep = MenuRepeater::new(1, 1);
        // Frame 0: press frame — no repeats anywhere.
        let nav = rep.tick(true, false, true, false, 0);
        assert!(nav.is_idle());
        // Frame 1+: every held direction repeats each frame.
        let nav = rep.tick(true, false, true, false, 1);
        assert_eq!(
            nav,
            MenuNav { up: true, down: false, left: true, right: false, ..MenuNav::default() }
        );
    }
}
