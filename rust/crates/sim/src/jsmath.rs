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

/// ECMAScript `Math.round` (ES-262): nearest integer, ties toward +INF — NOT
/// Rust's `f64::round` (ties away from zero) and NOT `floor(x + 0.5)`.
///
/// Why not `floor(x + 0.5)`: the addend can round UP to the next integer.
/// Measured on V8: `0.49999999999999994 + 0.5 === 1`, so `floor(x+0.5) === 1`
/// but `Math.round(0.49999999999999994) === 0`. The port below compares the
/// EXACT fractional part against 0.5 instead. `x - floor(x)` is exact for every
/// finite x (Sterbenz: for x >= 1, floor(x) is within a factor of 2 of x; for
/// 0 < x < 1, floor(x) === 0), so the comparison never sees a rounding artifact.
/// Verified bit-exact against Node's `Math.round` on 220,035 inputs (adversarial
/// edges + 200k random + near-half sweeps), 0 mismatches.
///
/// Spec steps: NaN/±Inf/±0 pass through (±0 keeps its sign); x > 0 rounds half
/// toward +INF (`frac >= 0.5`); x < 0 is `-roundHalfDown(|x|)` (ties toward zero
/// on the magnitude === toward +INF on x), and `-r` at r === 0 yields `-0`
/// (V8: `Math.round(-0.25) === -0`, `Math.round(-0.5) === -0`).
///
/// Why the sim cares: `WEAPONS.fists.speed === -1` and startNormal computes
/// `Math.round(W.speed / 2)` = `Math.round(-0.5)` = **-0** (fighter.js:258),
/// while Rust's `(-0.5).round()` is -1 — a one-frame startup divergence on
/// every disarmed/fists normal. Gates: tests/round-vectors.jsonl + the fists
/// normals in tests/move-vectors.jsonl (P5).
pub fn js_round(x: f64) -> f64 {
    // NaN / ±Inf pass through unchanged.
    if x.is_nan() || x.is_infinite() {
        return x;
    }
    // ±0 passes through with its sign.
    if x == 0.0 {
        return x;
    }
    if x > 0.0 {
        // Nearest, ties toward +INF.
        let f = x.floor();
        return if x - f >= 0.5 { f + 1.0 } else { f };
    }
    // x < 0: nearest, ties toward +INF == -roundHalfDown(|x|).
    let y = -x;
    let f = y.floor();
    let r = if y - f > 0.5 { f + 1.0 } else { f };
    -r // r === 0.0 -> -0.0, matching V8's signed zero for negative inputs
}