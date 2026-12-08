//! rokugan-input — U6: the device layer for the Rust port.
//!
//! winit keyboard events + gilrs gamepads → per-player [`PadState`] snapshots
//! that feed `rokugan_sim::input::CommandReader` and the sim's `InputSource`
//! trait, for two local players. This is the port of js/input.js's `Input`
//! class (:33-175); the CommandReader half already lives in crates/sim (U1),
//! and facing-relative directions stay its job (`x = fx * facing`,
//! sim/src/input.rs:149-155) — this crate emits SCREEN-space pads exactly like
//! js, and the integration tests pin the flip end-to-end.
//!
//! What's here beyond a straight port (ADR-012 upgrades; none feed sim state,
//! so determinism is untouched — the sim only ever sees the same RawPad):
//!   - [`socd`] — three SOCD cleaning modes; the default reproduces the js
//!     subtraction/up-priority math bit-for-bit.
//!   - [`buffer`] — sub-frame tap latch (js sampled once per poll and missed
//!     taps that began+ended inside one frame); window 0 = old behaviour.
//!   - [`menu`] — MenuNav events + hold-to-repeat timing.
//!   - [`config`] — serde-serialisable rebindable config replacing the
//!     rs_keys/rs_pad/rs_pad_preset/rs_padowner localStorage keys (ADR-006);
//!     pad ownership keyed by vendor:product identity, not transient index.
//!   - Hotplug assignment + callbacks, dual-rumble via gilrs force feedback.
//!
//! Graceful degradation: `Gilrs` failure or no connected pads leaves a
//! keyboard-only hub; every test runs headless without devices.
//!
//! POLL CONTRACT: call [`hub::InputHub::poll`] exactly once per fixed 60 Hz
//! tick BEFORE `match.step(...)` (js/main.js:77-84 does `input.poll();
//! tick()`). Press edges are stable for the whole tick; sim calls inside
//! `step` read the committed snapshots.

pub mod bindings;
pub mod buffer;
pub mod config;
pub mod hub;
pub mod menu;
pub mod padmap;
pub mod scripted;
pub mod socd;

pub use bindings::{KeyAction, ResolvedKeys};
pub use buffer::TapBuffer;
pub use config::{InputConfig, InputTuning, ResolvedInput};
pub use hub::{apply_pad, Hotplug, InputHub, PadInfo, PadState};
pub use menu::{MenuNav, MenuRepeat, MenuRepeater};
pub use padmap::{PadFamily, PadMap, PadPreset};
pub use scripted::ScriptedInput;
pub use socd::{clean, Directions, SocdMode};

