//! rokugan-scene — the U3c shared rig foundation.
//!
//! * [`glb`]: a dependency-light binary glTF 2.0 reader (container, JSON,
//!   tightly packed accessors) covering the subset the fighter rigs use.
//! * [`mixamo`]: the canonical 65-bone Mixamo humanoid, prefix normalisation
//!   (`mixamorig:Hips`, `mixamorig1:Hips`, sanitized `mixamorigHips`) and rig
//!   validation (62-bone no-end-bone form and full 65-bone form).
//! * [`rig`]: the skinned fighter rig on `glam` f32 math — bones by canonical
//!   name with parent indices, local TRS, world matrices and inverse binds,
//!   the skinned body geometry, and "scale rig to standing height".
//!
//! Per ADR-012 this crate is upgrade-first: three.js' `GLTFLoader` and
//! js/live-fighter.js `sizeBindPose` are the design reference, checked by a
//! tolerance sanity gate (`rust/tools/probe_rig.mjs` -> `tests/rig_parity.rs`),
//! not reproduced bit-for-bit.

pub mod glb;
pub mod mixamo;
pub mod rig;
