//! Port of js/rng.js (mulberry32). Parity rule (ADR-007): same seed + same
//! call order => bit-identical stream in JS and Rust. Every JS operation has
//! an exact Rust counterpart:
//!   `>>> 0` / `>>> k`  ->  u32 / `>> k`
//!   `Math.imul(a, b)`  ->  `a.wrapping_mul(b)`   (low 32 bits, same pattern)
//!   `a + b` then `^`   ->  `wrapping_add` then `^`  (JS float add of int32s
//!                          is exact below 2^53; ToInt32 keeps the low 32 bits)
//!   `/ 4294967296`     ->  `as f64 / 4_294_967_296.0`

#[derive(Clone, Debug)]
pub struct Rng {
    seed: u32,
    state: u32,
    pub calls: u64,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self { seed, state: seed, calls: 0 }
    }

    /// The seed this stream was created with (JS: `this.seed`).
    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// Next uniform in [0, 1) — JS: `next()`.
    pub fn next(&mut self) -> f64 {
        self.calls += 1;
        self.state = self.state.wrapping_add(0x6D2B79F5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4_294_967_296.0
    }

    /// Uniform integer in `0..n` — JS: `int(n)` (Math.floor == trunc for >= 0).
    pub fn int(&mut self, n: u32) -> u32 {
        (self.next() * n as f64) as u32
    }

    /// JS: `chance(p)`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }

    /// Uniform in [a, b) — JS: `range(a, b)`.
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + self.next() * (b - a)
    }
}

/// Session cursor advance — JS: `nextSeed(seed)` (Numerical Recipes LCG step,
/// u32 wrap). Keeps consecutive matches distinct while a seeded session stays
/// exactly reproducible.
pub fn next_seed(seed: u32) -> u32 {
    seed.wrapping_mul(1664525).wrapping_add(1013904223)
}