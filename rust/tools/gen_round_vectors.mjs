// gen_round_vectors.mjs — U1-P5 gate vectors for jsmath::js_round (V8 Math.round).
//
//   node rust/tools/gen_round_vectors.mjs        (run from the repo root)
//
// Writes rust/crates/sim/tests/round-vectors.jsonl:
//   {"id":"r<i>","x":<num|str>,"v":<num|str>}
// x/v are numbers via String() (shortest round-trip; Rust's str::parse::<f64>
// reads them back bit-exact) or the strings "NaN"/"Inf"/"-Inf"/"-0" for values
// JSON would flatten. tests/round_parity.rs compares jsmath::js_round(x) to v
// by to_bits() (NaN by is_nan()).
//
// Why this gate exists: V8's Math.round is NEAREST-with-ties-toward-+INF, and
// it is NOT floor(x + 0.5) — the addend can round UP. Measured on V8:
//   0.49999999999999994 + 0.5 === 1   =>  floor(x+0.5) === 1
//   Math.round(0.49999999999999994) === 0
// The port compares the EXACT fractional part instead (Sterbenz-exact). These
// vectors pin it, including the signed-zero results the sim depends on:
// WEAPONS.fists.speed === -1 makes startNormal compute Math.round(-0.5) === -0.
//
// Deterministic: random inputs come from a fixed-seed Lehmer generator, so
// regenerating yields a byte-identical file. Rerun after any change to js_round.

const enc = (x) => {
  if (Number.isNaN(x)) return '"NaN"';
  if (x === Infinity) return '"Inf"';
  if (x === -Infinity) return '"-Inf"';
  if (Object.is(x, -0)) return '"-0"';
  return String(x);
};

// Adversarial edges: the x+0.5 artifact class, exact ties (both signs), signed
// zeros, subnormals, MIN/MAX_VALUE, MAX_SAFE_INTEGER and the integers just past
// 2^52/2^53 where floor/frac behave differently, plus NaN/±Inf pass-throughs.
const edges = [
  0.5, -0.5, 1.5, -1.5, 2.5, -2.5, 3.5, -3.5, 0.25, -0.25, 0.75, -0.75,
  0.49999999999999994, -0.49999999999999994,
  0.4999999999999998, 0.5000000000000001, -0.5000000000000001,
  1.0000000000000002, -1.0000000000000002,
  2.4999999999999996, 2.5000000000000004, -2.4999999999999996,
  0.30000000000000004, 0.1 + 0.2, -(0.1 + 0.2),
  0, -0, 1, -1, 2, -2,
  Number.MAX_SAFE_INTEGER, -Number.MAX_SAFE_INTEGER,
  4503599627370496, 4503599627370497, -4503599627370496,
  9007199254740992, 9007199254740994, -9007199254740992,
  Number.MAX_VALUE, -Number.MAX_VALUE, 1.7976931348623157e308,
  Number.MIN_VALUE, -Number.MIN_VALUE, 5e-324, -5e-324, 1e-320, -1e-320,
  Number.EPSILON, -Number.EPSILON,
  NaN, Infinity, -Infinity,
];

// Deterministic Lehmer RNG (seed * 48271 mod 2^31-1 stays exact in f64).
let seed = 20261205;
const rnd = () => { seed = (seed * 48271) % 2147483647; return seed / 2147483647; };
const rand = (lo, hi) => lo + (hi - lo) * rnd();

const lines = [];
let i = 0;
const push = (x) => {
  lines.push(`{"id":"r${i}","x":${enc(x)},"v":${enc(Math.round(x))}}`);
  i++;
};

edges.forEach(push);

// Near-half sweep: integers -1000..1000 with deltas that land exactly on / just
// off the .5 boundary, both signs. This is the family that separates the
// exact-frac port from floor(x+0.5) (where x+0.5 can round up to the next int).
const deltas = [0.5, 0.49999999999999994, 0.5000000000000001, 0.4999999999999999];
for (let k = -1000; k <= 1000; k++) {
  for (const d of deltas) {
    push(k + d);
    push(-(k + d));
  }
}

// Seeded random fuzz: half log-uniform over [1e-20, 1e20] (hammer the frac
// compare across exponents), half uniform over a wide integer-ish range.
const RANDOM = 4000;
for (let j = 0; j < RANDOM; j++) {
  if (j % 2 === 0) {
    const mag = Math.pow(10, rand(-20, 20));
    push((rnd() - 0.5) * 2 * mag);
  } else {
    push((rnd() - 0.5) * 20000);
  }
}

const target = new URL('../crates/sim/tests/round-vectors.jsonl', import.meta.url);
const { writeFileSync } = await import('node:fs');
writeFileSync(target, lines.join('\n') + '\n');
const nearHalf = 2001 * deltas.length * 2;
console.log(
  `gen_round_vectors: wrote ${lines.length} vectors ` +
  `(${edges.length} edges + ${nearHalf} near-half + ${RANDOM} random)`,
);