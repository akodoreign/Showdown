//! rokugan-anim — the U3 animation layer (port of js/anim).
//!
//! Parity model: three.js keyframe tracks store `times`/`values` in
//! `Float32Array`s, interpolate in f64 and write results into an f32 result
//! buffer. This crate reproduces that storage and arithmetic exactly, and uses
//! the fdlibm-derived `libm` crate for `sin`/`atan2` (V8's `Math.sin`/
//! `Math.atan2` are fdlibm ports), so sampled poses are bit-identical to the JS
//! oracle (`rust/tools/probe_motion.mjs`).
//!
//! On top of the parity layer, [`library`] loads the baked motion pack and
//! [`controller`] drives a [`rokugan_scene::rig::Rig`] from `rokugan-sim`
//! fighter state: clip selection per sim state, crossfaded blending, move-frame
//! speed scaling and contact-flag foot grounding. [`pose`] defines the
//! [`pose::PoseFrame`] output the renderer consumes.

pub mod controller;
pub mod library;
pub mod native;
pub mod pose;
pub mod track;
