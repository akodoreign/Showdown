import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {titleOutfit, demoOutfit} from '../../js/showcase-outfits.js';

const fighters = JSON.parse(readFileSync(new URL('../../art/True3d/wardrobe/catalog.json', import.meta.url))).fighters;
const looks = rows => rows.map(({id: costume}) => ({costume}));

test('title prefers Outfit 1 for every fighter, even if catalog order changes', () => {
  assert.equal(Object.keys(fighters).length, 15);
  for (const rows of Object.values(fighters)) {
    assert.equal(titleOutfit(looks([...rows].reverse())), rows.find(r => r.id.startsWith('01-')).id);
  }
  assert.equal(titleOutfit([]), 'default');
});

test('demo draws from all installed named outfits, with no Stock unless none exist', () => {
  for (const rows of Object.values(fighters)) {
    assert.equal(rows.length, 4);
    for (const [i, row] of rows.entries()) assert.equal(demoOutfit(looks(rows), () => (i + .5) / rows.length), row.id);
  }
  assert.equal(demoOutfit([]), 'default');
});