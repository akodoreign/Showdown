//! Bit-exact ports of the few JS `Math.*` functions whose results the sim
//! observes. Each cites its V8 implementation and the gate that pins it.
//!
//! Why this module exists: the parity oracle is Node/V8, and V8's `Math.hypot`
//! is NEITHER `sqrt(x*x + y*y)` (differs ~37% of pairs by 1 ulp) NOR the
//! correctly-rounded result (~34% differ). Measured on 3018 pairs: the port
//! below matches Node's `Math.hypot` bit-for-bit on all of them.

/// V8 `Math.hypot(x, y)` — `src/builtins/math.tq`, `FastMathHypot` (length 2):
///
/// ```text
/// a = |x|; b = |y|
/// if a or b is Infinity -> Infinity        (checked BEFORE the NaN test)
/// max = Float64Max(a, b)                   (NaN-propagating)
/// if max is NaN -> NaN
/// if max == 0 -> 0                         (also yields +0 for (-0, -0))
/// sqrt((a/max)*(a/max) + (b/max)*(b/max)) * max
/// ```
///
/// Gate: tests/hypot-vectors.jsonl (3032 vectors incl. NaN/Inf/-0/subnormal/
/// overflow edges) vs tests/hypot_parity.rs.
pub fn js_hypot(x: f64, y: f64) -> f64 {
    let a = x.abs();
    let b = y.abs();
    if a == f64::INFINITY || b == f64::INFINITY {
        return f64::INFINITY;
    }
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    // a, b both finite non-NaN here; `if a > b` picks either on ties (equal).
    let max = if a > b { a } else { b };
    if max == 0.0 {
        return 0.0;
    }
    let na = a / max;
    let nb = b / max;
    (na * na + nb * nb).sqrt() * max
}

// P5 will add `js_round` here: JS `Math.round` is half-toward-+inf
// (round(-0.5) === -0), NOT Rust's half-away-from-zero (round(-0.5) == -1).
// It matters: `fists` has speed -1.0 and startNormal computes
// Math.round(W.speed / 2) = Math.round(-0.5) = -0 (fighter.js:258).