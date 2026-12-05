// probe_hypot.mjs — U1 gate vectors for jsmath::js_hypot (V8 Math.hypot).
//
//   node rust/tools/probe_hypot.mjs        (run from the repo root)
//
// Writes rust/crates/sim/tests/hypot-vectors.jsonl:
//   {"id":"hyp<i>","a":<num|str>,"b":<num|str>,"v":<num|str>}
// a/b/v are numbers via String() (shortest round-trip, parses back exactly
// with Rust's str::parse::<f64>) or the strings "NaN"/"Inf"/"-Inf"/"-0" for
// values JSON.stringify would flatten. tests/hypot_parity.rs compares
// jsmath::js_hypot(a, b) against v by to_bits().
//
// The formula under test is V8's FastMathHypot length-2 path (src/builtins/
// math.tq): |x|,|y| -> Inf check -> NaN check -> max -> zero check ->
// sqrt((a/max)^2 + (b/max)^2) * max. It is NOT sqrt(x*x+y*y) (~39% of pairs
// differ by 1 ulp) and NOT the correctly-rounded result (~34% differ).
import { writeFileSync } from 'node:fs';

const enc = (x) => {
  if (Number.isNaN(x)) return '"NaN"';
  if (x === Infinity) return '"Inf"';
  if (x === -Infinity) return '"-Inf"';
  if (Object.is(x, -0)) return '"-0"';
  return String(x);
};

// Edge cases: pythagorean pairs, zeros (incl. -0 signs), NaN/Infinity ordering
// (Inf beats NaN in V8), subnormals, overflow, and the three structured pairs
// that exposed the naive-sqrt divergence during the U1-P4 investigation.
const edges = [
  [0.3, 0.4], [0.4, 0.3], [0.5, 0], [0, 0.5],
  [3, 4], [4, 3], [5, 12], [12, 5], [8, 15], [7, 24],
  [1, 1], [1, 0], [0, 1], [0, 0], [-0, -0], [-0, 0], [0, -0],
  [-3, -4], [-3, 4], [3, -4],
  [NaN, 1], [1, NaN], [NaN, NaN],
  [Infinity, NaN], [NaN, Infinity], [Infinity, 1], [-Infinity, 3], [Infinity, Infinity],
  [5e-324, 5e-324], [1e-320, 5e-324], [1.7e308, 1.7e308], [Number.MAX_VALUE, 0],
  [1e200, 1e200], [1e-200, 1e-200],
  [2.332999233544338, 0.6924934399744931], [3.820649032630329, -1.2311596866842172],
  [-2.8688756210584545, -0.5269780152137289], [0.1, 0.2],
];

// Deterministic Lehmer RNG (seed * 48271 mod 2^31-1 stays exact in f64).
let seed = 987654321;
const rnd = () => { seed = (seed * 48271) % 2147483647; return seed / 2147483647; };
const rand = (lo, hi) => lo + (hi - lo) * rnd();

const lines = [];
let i = 0;
const push = (a, b) => {
  lines.push(`{"id":"hyp${i}","a":${enc(a)},"b":${enc(b)},"v":${enc(Math.hypot(a, b))}}`);
  i++;
};
edges.forEach(([a, b]) => push(a, b));
// 3000 random pairs: half in sim range (stage x/z extents), half spanning the
// full exponent range so the a/max normalization path gets hammered.
const RANDOM = 3000;
for (let j = 0; j < RANDOM; j++) {
  if (j % 2 === 0) push(rand(-6.5, 6.5), rand(-2, 2));
  else push(
    rand(-1, 1) * Math.pow(10, rand(-300, 300)),
    rand(-1, 1) * Math.pow(10, rand(-300, 300)),
  );
}

const target = new URL('../crates/sim/tests/hypot-vectors.jsonl', import.meta.url);
writeFileSync(target, lines.join('\n') + '\n');
console.log(`probe_hypot: wrote ${lines.length} vectors (${edges.length} edges + ${RANDOM} random)`);