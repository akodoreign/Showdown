//! SOCD cleaning — Simultaneous Opposing Cardinal Directions.
//!
//! The js baseline (CommandReader inputs, input.js:192-194 + the depth keys):
//! horizontal is a SUBTRACTION (`fx = right - left`, so both-held reads 0) and
//! vertical is UP-PRIORITY (`up ? 1 : down ? -1`). [`SocdMode::JsParity`]
//! reproduces exactly that as cleaned booleans, keeping U1's motion inputs
//! bit-identical for the same physical input. [`SocdMode::Neutral`] and
//! [`SocdMode::LastInputWins`] are the modern fighting-game conventions,
//! opt-in via [`crate::config::InputTuning`].

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocdMode {
    /// js parity: horizontal cancels (subtraction), vertical up-priority.
    #[default]
    JsParity,
    /// Both axes cancel when opposed (the common tournament-legal default).
    Neutral,
    /// The most recently pressed direction wins per axis (needs press ticks).
    LastInputWins,
}

/// Raw direction inputs plus the frame tick of each direction's latest PRESS
/// edge (0 = never pressed yet). [`clean`] consumes this; the hub maintains
/// the ticks from poll-to-poll edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Directions {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub up_at: u64,
    pub down_at: u64,
    pub left_at: u64,
    pub right_at: u64,
}

impl Directions {
    /// Same four booleans with ticks zeroed.
    #[must_use]
    pub fn held_only(&self) -> Self {
        Self {
            up: self.up,
            down: self.down,
            left: self.left,
            right: self.right,
            ..Self::default()
        }
    }
}

/// Clean opposed directions per mode. Single-direction inputs always pass
/// through untouched; ties in LastInputWins (both pressed the same tick) go
/// neutral rather than guessing.
#[must_use]
pub fn clean(d: Directions, mode: SocdMode) -> Directions {
    match mode {
        SocdMode::JsParity => {
            let mut o = d.held_only();
            // js fx = right - left → both held reads 0 on the axis.
            if o.left && o.right {
                o.left = false;
                o.right = false;
            }
            // js y = up ? 1 : down ? -1 → up wins outright.
            if o.up && o.down {
                o.down = false;
            }
            o
        }
        SocdMode::Neutral => {
            let mut o = d.held_only();
            if o.left && o.right {
                o.left = false;
                o.right = false;
            }
            if o.up && o.down {
                o.up = false;
                o.down = false;
            }
            o
        }
        SocdMode::LastInputWins => {
            let mut o = d.held_only();
            if o.left && o.right {
                let (keep, drop) = if d.left_at >= d.right_at {
                    (&mut o.left, &mut o.right)
                } else {
                    (&mut o.right, &mut o.left)
                };
                if d.left_at == d.right_at {
                    *keep = false;
                    *drop = false;
                } else {
                    *drop = false;
                }
            }
            if o.up && o.down {
                let (keep, drop) = if d.up_at >= d.down_at {
                    (&mut o.up, &mut o.down)
                } else {
                    (&mut o.down, &mut o.up)
                };
                if d.up_at == d.down_at {
                    *keep = false;
                    *drop = false;
                } else {
                    *drop = false;
                }
            }
            o
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_parity_matches_js_math() {
        // Horizontal: subtraction. Both held → fx 0 → both cleared.
        let d = Directions { left: true, right: true, ..Default::default() };
        let c = clean(d, SocdMode::JsParity);
        assert!(!c.left && !c.right);
        // Vertical: up priority regardless of down.
        let d = Directions { up: true, down: true, ..Default::default() };
        let c = clean(d, SocdMode::JsParity);
        assert!(c.up && !c.down);
        // Singles pass through.
        let d = Directions { left: true, down: true, ..Default::default() };
        let c = clean(d, SocdMode::JsParity);
        assert!(c.left && c.down && !c.right && !c.up);
        // fx sanity: right-only + facing handled downstream (CommandReader).
    }

    #[test]
    fn neutral_cancels_both_axes() {
        let d = Directions { left: true, right: true, up: true, down: true, ..Default::default() };
        let c = clean(d, SocdMode::Neutral);
        assert!(!c.left && !c.right && !c.up && !c.down);
    }

    #[test]
    fn last_input_wins_by_tick() {
        // Left pressed later → left wins.
        let d = Directions {
            left: true, right: true, left_at: 10, right_at: 4, ..Default::default()
        };
        let c = clean(d, SocdMode::LastInputWins);
        assert!(c.left && !c.right);
        // Right pressed later → right wins.
        let d = Directions { left: true, right: true, left_at: 3, right_at: 9, ..Default::default() };
        let c = clean(d, SocdMode::LastInputWins);
        assert!(!c.left && c.right);
        // Same tick → neutral (no guessing).
        let d = Directions { up: true, down: true, up_at: 5, down_at: 5, ..Default::default() };
        let c = clean(d, SocdMode::LastInputWins);
        assert!(!c.up && !c.down);
    }

    #[test]
    fn singles_never_cleaned() {
        let d = Directions { up: true, ..Directions { down: false, ..Default::default() } };
        for mode in [SocdMode::JsParity, SocdMode::Neutral, SocdMode::LastInputWins] {
            let c = clean(d, mode);
            assert!(c.up && !c.down, "{mode:?}");
        }
    }
}
