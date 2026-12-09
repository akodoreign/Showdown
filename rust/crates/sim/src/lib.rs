//! rokugan-sim — the deterministic match simulation, ported from js/ (ADR-001/007).
//!
//! Unit U0: the seeded PRNG. `rng` mirrors js/rng.js exactly — mulberry32,
//! u32 state, identical operation order — so JS and Rust produce
//! bit-identical streams for the same seed and call order.
//! Parity gate: tests/rng_parity.rs against recorded vectors
//! (regenerate with: node rust/tools/gen_rng_vectors.mjs from the repo root).
//!
//! Unit U1: the deterministic match simulation. `model` + `data` carry the
//! roster/weapon/normal/evade tables (data.rs is generated — see
//! rust/tools/gen_roster.mjs); the Fighter/Match/AI state machines follow.

pub mod ai;
pub mod data;
pub mod fighter;
pub mod input;
pub mod iuchiban;
pub mod jsmath;
pub mod matchsim;
pub mod model;
pub mod rng;
pub mod sound;