// Offline provenance for ai-reengagement-{step,soak}.jsonl. No Node dependency
// in the Rust suite. From this directory: node ai-reengagement-reference.mjs
// step|soak [--baseline]. Output goes to stdout, never to the frozen fixtures.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';

const mode = process.argv[2];
assert.ok(['step', 'soak'].includes(mode));
const baseline = process.argv[3] === '--baseline';
const probe = mode === 'step' ? 'probe_ai' : 'probe_ai_soak';
const tests = new URL('../', import.meta.url);
const tools = new URL('../../../tools/', tests);
const ai = new URL('../../js/ai.js', tools).href;
const rows = readFileSync(new URL(mode === 'step' ? 'ai-vectors.jsonl' : 'ai-soak-vectors.jsonl', tests), 'utf8').trimEnd().split('\n');
let index = 0;

// Lossless sparse edits: [path, first frame, consecutive replacement values].
// Keep every unchanged field on its old oracle, even after the first fork.
function frameEdits(frozen, current) {
  assert.equal(current.length, frozen.length);
  const paths = new Map();
  function compare(a, b, path, frame) {
    if (JSON.stringify(a) === JSON.stringify(b)) return;
    // Compare key order too: if shape or order changes, replace the whole node.
    if (a && b && typeof a === 'object' && typeof b === 'object' &&
        Array.isArray(a) === Array.isArray(b) && JSON.stringify(Object.keys(a)) === JSON.stringify(Object.keys(b))) {
      for (const k of Object.keys(a)) compare(a[k], b[k], [...path, Array.isArray(a) ? +k : k], frame);
      return;
    }
    const key = JSON.stringify(path);
    if (!paths.has(key)) paths.set(key, []);
    const runs = paths.get(key), last = runs.at(-1);
    if (last && last[1] + last[2].length === frame) last[2].push(b);
    else runs.push([path, frame, [b]]);
  }
  current.forEach((x, i) => compare(frozen[i], x, [], i));
  return [...paths.values()].flat();
}

// Only model the approved decision. Use JS move *object identity*, not Rust's
// serial, and leave all other AI, contact, RNG and match logic untouched.
// Refuse to apply the overlay if the frozen guard code has changed.
function insertBefore(source, anchor, insert) {
  assert.equal(source.split(anchor).length, 2, `missing or ambiguous anchor: ${anchor}`);
  return source.replace(anchor, insert + '\n    ' + anchor);
}
registerHooks({ load(url, context, next) {
  const result = next(url, context);
  if (baseline || url !== ai) return result;
  let source = String(result.source);
  source = insertBefore(source, 'this.guardT = om ? Math.max(8, om.total - op.mf + 4) : 20;',
    'this.whiffGuard = om?.normal && !proj ? om : null;');
  source = insertBefore(source, 'if (!om && !proj && this.guardT > 0',
    'if (this.guardT > 0 && om && this.whiffGuard === om && !proj && op.hitCount === 0 && opRecovering) this.guardT = 0;');
  return { ...result, source };
}});

// Consume one case at a time. No Rust output is used to generate expectations.
const emit = process.stdout.write.bind(process.stdout);
process.stdout.write = line => {
  const old = JSON.parse(rows[index++]);
  const now = JSON.parse(line);
  assert.equal(now.id, old.id);
  if (baseline) { assert.deepEqual(now, old); return true; }
  const key = mode === 'step' ? 'frames' : 'checkpoints';
  const { [key]: current, ...meta } = now;
  const { [key]: frozen, ...oldMeta } = old;
  const result = { id: now.id };
  for (const k of mode === 'step' ? ['rngAfter'] : ['frames', 'over', 'wins']) {
    result[k] = meta[k]; delete meta[k]; delete oldMeta[k];
  }
  assert.deepEqual(meta, oldMeta); // seeds, pads, pair, difficulty, entry RNG
  if (mode === 'step') {
    const runs = frameEdits(frozen, current);
    if (runs.length) {
      assert.equal(now.id, 'ai.cpu-cpu.full-a');
      // Check that applying these sparse edits to the frozen frames reproduces
      // *every* independently predicted field, including object key order.
      for (const [path, first, values] of runs) values.forEach((v, j) => {
        const parent = path.slice(0, -1).reduce((obj, k) => obj[k], frozen[first + j]);
        parent[path.at(-1)] = v;
      });
      assert.ok(JSON.stringify(frozen) === JSON.stringify(current), 'lossy step overlay');
      emit(JSON.stringify(result) + '\n');
      for (const [path, first, values] of runs) emit(JSON.stringify({ path, first, values }) + '\n');
    } else assert.deepEqual(now, old);
  } else {
    const first = current.findIndex((x, i) => JSON.stringify(x) !== JSON.stringify(frozen[i]));
    if (first >= 0) emit(JSON.stringify({ ...result, first, suffix: current.slice(first) }) + '\n');
    else assert.deepEqual(now, old);
  }
  return true;
};
await import(new URL(`${probe}.mjs`, tools));
assert.equal(index, rows.length);
