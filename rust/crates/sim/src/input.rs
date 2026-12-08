//! The command reader (js/input.js:178-232) — motions, dash taps and the
//! button-priority intent builder. U1-P6e.
//!
//! `CommandReader` is pure and deterministic: it owns the direction history,
//! the double-tap clocks and nothing else. The rest of js/input.js (the
//! `Input` class — keyboard maps, gamepad polling, rumble, :1-175) is the
//! app-layer input device and lands with U6/b2; only the reader half is
//! sim-facing.
//!
//! Fidelity notes:
//!   - The reader's intent carries `dir` (input.js:197, numpad 1-9); the sim
//!     [`Intent`] (fighter.rs) deliberately has no `dir` field — `update`
//!     never reads it (the P6a-d gates pin that), and the recorded schema
//!     keeps only `{x, up, down}` (record-sim.mjs:148). [`ReaderIntent`]
//!     wraps the two so `step()` can project the trainInput slice
//!     (game.js:165 reads `it.dir ?? 5`) without touching the gated struct.
//!   - `pressed.HK ?? raw.hkPressed` (input.js:217): BOTH JS call sites of
//!     `read` build the pressed map without an HK key (game.js:187, :202),
//!     so `pressed.HK` is always `undefined` there and the `??` always falls
//!     through to `raw.hkPressed`. The port reads `raw.hk_pressed` only.
//!   - JS `!it.depth` (input.js:206, the taunt gate) is falsy for 0, -0 and
//!     NaN alike; the port mirrors that exactly (the `?? 0` at :197 means a
//!     reader intent never carries `None`).

use crate::fighter::Intent;

/// Lenient motion definitions (input.js:181-186) — a diagonal can start or
/// end a quarter circle (1236, 2369), the down-down may be made from the down
/// diagonals, and the dragon punch accepts the 6-2-3 and 6-1-3 slips.
/// Scanned IN ORDER; the first fully-consumed motion wins and clears the
/// history (input.js:228).
const MOTIONS: [(&str, &[&[f64]]); 4] = [
    ("623", &[&[6.0], &[2.0, 1.0], &[3.0, 6.0]]),
    ("236", &[&[2.0, 1.0], &[3.0], &[6.0, 9.0]]),
    ("214", &[&[2.0, 3.0], &[1.0], &[4.0, 7.0]]),
    (
        "22",
        &[
            &[2.0, 1.0, 3.0],
            &[5.0, 4.0, 6.0, 8.0, 7.0, 9.0],
            &[2.0, 1.0, 3.0],
        ],
    ),
];

/// The raw held-pad state `CommandReader::read` consumes (the JS `raw`
/// argument, input.js:190). `Default` is the all-falsy object — the record
/// harness's stub `cur: { 1: {}, 2: {} }` (record-sim.mjs:130) and the
/// `blank()` shape (input.js:176) both read identically to it.
///
/// Fields `read` actually touches: `up/down/left/right` (:192-194),
/// `depth` (:197, `?? 0`), `c/d/hk` (:207, the taunt exclusions),
/// `hk_pressed` (:217). The rest exist for the dummy-intent synthesiser
/// (game.js:199-201, b7) and auditability — `read` never reads them.
#[derive(Clone, Copy, Debug, Default)]
pub struct RawPad {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub d: bool,
    /// Held heavy kick (input.js:207 taunt exclusion).
    pub hk: bool,
    pub evade: bool,
    pub start: bool,
    pub costume: bool,
    pub back: bool,
    /// Heavy-kick PRESS edge (input.js:217 `?? raw.hkPressed` fallback).
    pub hk_pressed: bool,
    /// Sidestep lane; JS `raw.depth ?? 0` — `None` is absent/undefined.
    pub depth: Option<f64>,
}

/// The fresh-press map `read` consumes (game.js:187 builds exactly
/// `{A, B, C, D, evade}`; the dummy synthesiser game.js:202 builds the same
/// five). No HK key ever exists here — see the module note.
#[derive(Clone, Copy, Debug, Default)]
pub struct PressedButtons {
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub d: bool,
    pub evade: bool,
}

/// The reader's return value: the sim intent plus the numpad `dir`
/// (input.js:195 `5 + x + y*3`) that only the trainInput projection reads
/// (game.js:165). `intent` is Copy; the wrapper is Copy too.
#[derive(Clone, Copy, Debug)]
pub struct ReaderIntent {
    pub intent: Intent,
    /// Numpad direction relative to facing — always a whole number 1-9
    /// (x and y are integers; facing is ±1).
    pub dir: f64,
}

/// The pad state the match reads each frame (game.js:183 `this.input`).
/// The record harness stub is constant-false / empty-pad (record-sim.mjs:130);
/// the scripted probes and the U6 native input implement this per frame.
pub trait InputSource {
    /// `inp.pressed(p, btn)` — the fresh-press edge for player `p` (1 or 2)
    /// and button name ('A'/'B'/'C'/'D'/'evade').
    fn pressed(&mut self, player: i32, btn: &str) -> bool;
    /// `inp.cur[p]` — the held pad state for player `p`.
    fn cur(&mut self, player: i32) -> RawPad;
}

/// `CommandReader` (input.js:187-232) — per-player direction history,
/// double-tap dash clocks and the motion matcher. Constructed per side
/// (game.js:30) and REPLACED on grasp break (game.js:315, [`crate::matchsim`]).
#[derive(Clone, Debug)]
pub struct CommandReader {
    /// Direction changes as `(dir, frame)` pairs, OLDEST first (input.js:196
    /// pushes; :196 shifts the oldest past 32).
    hist: Vec<(f64, f64)>,
    /// Reader-local frame counter (:191 — ++ before every read).
    frame: f64,
    /// Last recorded direction (:188 — starts at neutral 5).
    last_dir: f64,
    /// Double-tap clocks for forward/back (:188 — start at -99 so the first
    /// tap never dashes: frame - (-99) >= 14 for any realistic frame).
    tap6: f64,
    tap4: f64,
    /// Last non-... horizontal component seen (:188/:204) — the dash gate
    /// requires a CHANGE of sign, so 6-6 does not re-tap.
    prev_dir_x: f64,
}

impl CommandReader {
    /// The constructor (input.js:188).
    pub fn new() -> CommandReader {
        CommandReader {
            hist: Vec::new(),
            frame: 0.0,
            last_dir: 5.0,
            tap6: -99.0,
            tap4: -99.0,
            prev_dir_x: 0.0,
        }
    }

    /// `read(raw, pressed, facing)` (input.js:190-222) — one frame of stick
    /// and buttons in, one intent out. `facing` is the fighter's live facing
    /// (game.js:188); all directions come out facing-RELATIVE (x = fx*facing,
    /// dir = 5 + x + y*3).
    pub fn read(&mut self, raw: &RawPad, pressed: &PressedButtons, facing: f64) -> ReaderIntent {
        // this.frame++;  (:191)
        self.frame += 1.0;
        // const fx = (raw.right ? 1 : 0) - (raw.left ? 1 : 0);  (:192)
        let fx = (raw.right as i32) - (raw.left as i32);
        // const x = fx * facing;  (:193)
        let x = fx as f64 * facing;
        // const y = raw.up ? 1 : raw.down ? -1 : 0;  (:194)
        let y = if raw.up {
            1.0
        } else if raw.down {
            -1.0
        } else {
            0.0
        };
        // const dir = 5 + x + y * 3;  (:195 — numpad, facing-relative)
        let dir = 5.0 + x + y * 3.0;
        // if (dir !== this.lastDir) { push; cap 32 (shift oldest); lastDir = dir }  (:196)
        if dir != self.last_dir {
            self.hist.push((dir, self.frame));
            if self.hist.len() > 32 {
                self.hist.remove(0);
            }
            self.last_dir = dir;
        }
        // const it = { x, evade, depth: raw.depth ?? 0, up: y > 0, down: y < 0,
        //   dir, btn: null, strength: 0, motion: null, dash: 0, superReq: false };  (:197)
        let mut it = Intent {
            x,
            evade: pressed.evade,
            depth: Some(raw.depth.unwrap_or(0.0)),
            up: y > 0.0,
            down: y < 0.0,
            btn: None,
            motion: None,
            strength: 0.0,
            dash: 0.0,
            super_req: false,
            taunt: false,
        };
        // dashes: 6 5 6 / 4 5 4 within 14 frames  (:198-204)
        if x != 0.0 && self.prev_dir_x != x {
            // const k = x > 0 ? 6 : 4;
            let forward = x > 0.0;
            let tap = if forward { self.tap6 } else { self.tap4 };
            // if (this.frame - this.tap[k] < 14 && y === 0) it.dash = x;  (:201)
            if self.frame - tap < 14.0 && y == 0.0 {
                it.dash = x;
            }
            // this.tap[k] = this.frame;  (:202 — the tap clock updates on EVERY
            // sign change, dashed or not)
            if forward {
                self.tap6 = self.frame;
            } else {
                self.tap4 = self.frame;
            }
        }
        // this.prevDirX = x;  (:204)
        self.prev_dir_x = x;
        // Taunt: two fresh attack edges on a neutral stick, no held slash/kick,
        // no depth, no evade (:205-210). `!it.depth` is falsy for 0/-0/NaN.
        if pressed.a
            && pressed.b
            && !raw.left
            && !raw.right
            && y == 0.0
            && it.depth.map_or(true, |d| d == 0.0 || d.is_nan())
            && !raw.c
            && !raw.d
            && !raw.hk
            && !it.evade
        {
            it.taunt = true;
            return ReaderIntent { intent: it, dir };
        }
        // const pr = BUTTONS.filter(b => pressed[b]);  (:211 — BUTTONS = A,B,C,D)
        let pr_count =
            (pressed.a as u32) + (pressed.b as u32) + (pressed.c as u32) + (pressed.d as u32);
        if pr_count > 0 {
            // if ((pressed.C && raw.D) || (pressed.D && raw.C)) it.superReq = true;  (:213)
            if (pressed.c && raw.d) || (pressed.d && raw.c) {
                it.super_req = true;
            }
            // const b = pr.includes('C') ? 'C' : pr.includes('B') ? 'B' : pr.includes('A') ? 'A' : 'D';  (:214)
            let b = if pressed.c {
                "C"
            } else if pressed.b {
                "B"
            } else if pressed.a {
                "A"
            } else {
                "D"
            };
            // it.btn = b; it.strength = { A: 0, B: 1, C: 2, D: 1 }[b];  (:215)
            it.btn = Some(b);
            it.strength = match b {
                "A" => 0.0,
                "B" => 1.0,
                "C" => 2.0,
                _ => 1.0, // "D"
            };
            // it.motion = this.match(24);  (:216 — consumes the history on a hit)
            it.motion = self.match_motion(24.0);
        } else if raw.hk_pressed {
            // A normal only: no slash strength and no consumption of stored
            // motions.  (:217-220 — `pressed.HK ?? raw.hkPressed` collapses to
            // raw.hkPressed; see the module note.)
            it.btn = Some("HK");
        }
        ReaderIntent { intent: it, dir }
    }

    /// `match(win)` (input.js:223-231) — the subsequence scan over the
    /// history entries no older than `win` frames. First motion in MOTIONS
    /// order that completes CLEARS the whole history and returns its name;
    /// a partial match leaves the history untouched.
    fn match_motion(&mut self, win: f64) -> Option<&'static str> {
        // const recent = this.hist.filter(([, f]) => this.frame - f <= win).map(([d]) => d);  (:224)
        let recent: Vec<f64> = self
            .hist
            .iter()
            .filter(|(_, f)| self.frame - f <= win)
            .map(|(d, _)| *d)
            .collect();
        // for (const [name, steps] of MOTIONS) {  (:225)
        for (name, steps) in MOTIONS {
            let mut i = 0;
            // for (const d of recent) if (steps[i].includes(d) && ++i === steps.length) break;  (:227)
            for d in recent.iter() {
                if steps[i].contains(d) {
                    i += 1;
                    if i == steps.len() {
                        break;
                    }
                }
            }
            // if (i === steps.length) { this.hist.length = 0; return name; }  (:228)
            if i == steps.len() {
                self.hist.clear();
                return Some(name);
            }
        }
        // return null;  (:230)
        None
    }
}
