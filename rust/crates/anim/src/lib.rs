//! rokugan-anim — the U3 animation layer (port of js/anim).
//!
//! Parity model: three.js keyframe tracks store `times`/`values` in
//! `Float32Array`s, interpolate in f64 and write results into an f32 result
//! buffer. This crate reproduces that storage and arithmetic exactly, and uses
//! the fdlibm-derived `libm` crate for `sin`/`atan2` (V8's `Math.sin`/
//! `Math.atan2` are fdlibm ports), so sampled poses are bit-identical to the JS
//! oracle (`rust/tools/probe_motion.mjs`).

pub mod native;
pub mod track;
