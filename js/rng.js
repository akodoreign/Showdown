// js/rng.js — seeded PRNG for deterministic matches (Rust port ADR-007).
// mulberry32: 32-bit state, integer arithmetic only — the Rust port mirrors
// this algorithm exactly, so the same seed + same call order => the same
// sequence in JS and in Rust. Math.random stays for non-simulation entropy.
export function mulberry32(seed) {
  let a = seed >>> 0;
  return function () {
    a = (a + 0x6D2B79F5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// One match = one Rng, shared by Match + both AI instances (single stream:
// call order = execution order, mirroring today's interleaved Math.random).
export class Rng {
  constructor(seed) {
    this.seed = (seed ?? randomSeed()) >>> 0;
    this._next = mulberry32(this.seed);
    this.calls = 0;
  }
  next() { this.calls++; return this._next(); }        // [0,1)
  int(n) { return Math.floor(this.next() * n); }       // 0..n-1
  range(a, b) { return a + this.next() * (b - a); }    // [a,b)
  chance(p) { return this.next() < p; }
  pick(arr) { return arr[this.int(arr.length)]; }
}

// Session entropy for unseeded play — NOT part of the deterministic stream.
export function randomSeed() {
  return (Date.now() ^ (Math.random() * 0x1_0000_0000)) >>> 0;
}

// Advance the session cursor so consecutive matches differ, while a seeded
// session is fully reproducible: seed -> nextSeed(seed) -> nextSeed(...).
export function nextSeed(seed) {
  return (Math.imul(seed >>> 0, 1664525) + 1013904223) >>> 0;
}