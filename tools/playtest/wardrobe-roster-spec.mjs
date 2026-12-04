// Shared canonical scope for the socketless Match gate and served-byte gate.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {freemem,homedir} from 'node:os';
import path from 'node:path';
export const root=new URL('../../',import.meta.url), catalogPath='art/True3d/wardrobe/catalog.json';
export const indexPath=process.env.WARDROBE_TEST_INDEX || path.join(homedir(),'Documents/Codex/2026-12-01/c-users-akodo-onedrive-documents-github/outputs/Traveler-outfits-for-Showdown/Wardrobe-index.json');
export const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
export function ram(){assert(freemem()>8.3*2**30,'Stopping before 8 GiB RAM floor');}
export function scope(bytes){
  const indexBytes=readFileSync(indexPath), index=JSON.parse(indexBytes), catalog=JSON.parse(bytes);
  assert.equal(index.fighter_count,15);assert.equal(index.outfit_count,60);assert.equal(index.fighters.length,15);
  const registered=new Map(index.fighters.map(f=>[f.id,f.outfits]));assert.equal(registered.size,15);
  for(const [f,ids] of registered){assert.match(f,/^[a-z][a-z0-9_-]*$/);assert.equal(ids.length,4);assert.equal(new Set(ids).size,4);for(const id of ids)assert.match(id,/^[a-z0-9][a-z0-9_-]*$/);}
  const only=process.env.WARDROBE_TEST_FIGHTER;if(only)assert(registered.has(only),'Unknown WARDROBE_TEST_FIGHTER: '+only);
  const fighters=only?[only]:Array.from(registered.keys());assert.equal(catalog.version,1);
  const actual=Object.keys(catalog.fighters);assert(actual.every(f=>registered.has(f)),'Noncanonical catalog fighter');
  const missing=fighters.flatMap(f=>registered.get(f).filter(id=>!catalog.fighters[f]?.some(r=>r.id===id)).map(id=>f+'/'+id));
  assert(!missing.length,`Missing ${missing.length} canonical rows: ${missing.join(', ')}`);
  for(const f of fighters){const rows=catalog.fighters[f];assert.deepEqual(rows.map(r=>r.id).sort(),registered.get(f).slice().sort(),f+' canonical IDs');
    for(const r of rows){assert.equal(r.file,`art/True3d/wardrobe/${f}/${r.id}.glb`);assert.match(r.sha256,/^[0-9a-f]{64}$/);assert(r.name?.trim());
      assert.equal(new Set(r.slots).size,r.slots.length);assert.deepEqual(Object.keys(r.primitives).sort(),r.slots.slice().sort());
      for(const n of Object.values(r.primitives))assert(Number.isSafeInteger(n)&&n>0);
      assert(r.slots.some(s=>/(torso|top|kimono|haori|robe|cuirass|jacket|tunic)/i.test(s)),f+'/'+r.id+' missing main upper garment');
      assert(r.slots.some(s=>/(lower|hakama|skirt|trousers|pants|loincloth)/i.test(s)),f+'/'+r.id+' missing main lower garment');
    }
  }
  return {catalog, fighters, canonical:[...registered.keys()], catalogSha:sha(bytes),indexSha:sha(indexBytes),mode:only?'fighter':'full'};
}
