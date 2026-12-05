// gen_rng_vectors.mjs — records the JS original's rng streams so the Rust
// port (rust/crates/sim) can be diffed against them (rust-anything parity
// pattern, unit scale). Run from the repo root:  node rust/tools/gen_rng_vectors.mjs
// Regenerate after ANY change to js/rng.js; the Rust gate must then pass.
import { writeFileSync } from 'node:fs';
import { Rng, nextSeed } from '../../js/rng.js';

const SEEDS = [1234, 5678, 0, 42, 0xFFFFFFFF];
const N = 1000;
const out = { mulberry32: {}, int6: {}, nextSeed: {} };
for (const s of SEEDS) {
  const r = new Rng(s);
  out.mulberry32[String(s)] = Array.from({ length: N }, () => r.next());
  const r2 = new Rng(s);
  out.int6[String(s)] = Array.from({ length: N }, () => r2.int(6));
}
let cur = 1234;
out.nextSeed['1234'] = Array.from({ length: 100 }, () => (cur = nextSeed(cur)));
const dest = new URL('../crates/sim/tests/rng-vectors.json', import.meta.url);
writeFileSync(dest, JSON.stringify(out));
console.log(`vectors written: seeds=[${SEEDS.join(',')}] N=${N} -> ${dest.pathname}`);