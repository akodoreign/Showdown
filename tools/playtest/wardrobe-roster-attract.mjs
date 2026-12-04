// Read-only HTTP gate. Never asks the viewer to change bouts or starts a service.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,createReadStream} from 'node:fs';
import {createHash} from 'node:crypto';
import {setTimeout as sleep} from 'node:timers/promises';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
import {root,catalogPath,ram,scope,sha} from './wardrobe-roster-spec.mjs';
assert(!process.env.WARDROBE_TEST_CATALOG,'HTTP gate verifies installed catalog only. Unset WARDROBE_TEST_CATALOG.');
const origin=new URL(process.env.WARDROBE_ATTRACT_ORIGIN||'http://127.0.0.1:8790');
assert(origin.protocol==='http:'&&['localhost','127.0.0.1'].includes(origin.hostname)&&origin.href===origin.origin+'/','Expected loopback HTTP origin');
const output=process.env.WARDROBE_ATTRACT_RECEIPT;
if(output){const rel=path.relative(fileURLToPath(root),path.resolve(output));assert(rel==='..'||rel.startsWith('..'+path.sep)||path.isAbsolute(rel),'Receipt must be outside checkout');}
const local=p=>new URL(p,root),bytes=readFileSync(local(catalogPath)),spec=scope(bytes),wanted=new Map(),observed=new Map(),pins={};
for(const f of spec.fighters)for(const r of spec.catalog.fighters[f])for(const s of [1,2])wanted.set(`${f}/${r.id}/P${s}`,r);
const fetchLocal=async url=>{ram();const r=await fetch(url,{cache:'no-store',redirect:'error',signal:AbortSignal.timeout(20000)});assert.equal(r.status,200,`${url}: HTTP ${r.status}`);return r;};
async function next(ticket){const until=Date.now()+45000;let d;
  do{d=await (await fetchLocal(new URL(`/api/next?ticket=${ticket}&seed=0&mode=showcase`,origin))).json();
    if(d.status==='ready')return d;assert.equal(d.status,'pending');await sleep(1500);
  }while(Date.now()<until);throw Error(`Attract not ready for ticket ${ticket}: ${d.message}`);
}
const first=await next(0),rev=first.revision;assert.match(rev,/^[0-9a-f]{24}$/);
const prefix=`/game/${rev}/`,expected=new Map(),add=(p,h)=>{
  assert(/^(?:art\/True3d\/|js\/|vendor\/|assets\/|index\.html$)/.test(p)&&!p.split('/').some(x=>!x||x==='.'||x==='..')&&!/[\\%?#:]/.test(p),'Invalid game asset '+p);
  if(expected.has(p)&&expected.get(p)&&h)assert.equal(h,expected.get(p),p+' conflicting pin');expected.set(p,h||expected.get(p));
};
for(const p of ['index.html','js/main.js','js/ui.js','js/showcase.js','js/game.js','js/input.js','js/roster.js','js/live-fighter.js','js/wardrobe-preview.js','art/True3d/roster-receipt.json'])add(p);
add(catalogPath,spec.catalogSha);
const natives=JSON.parse(readFileSync(local('art/True3d/roster-receipt.json'))).fighters;
for(const f of spec.fighters){const row=natives.find(r=>r.id===f);assert(row?.bindPose);add('art/True3d/'+row.file,row.glb_sha256);
  for(const r of spec.catalog.fighters[f])add(r.file,r.sha256);
}
if(process.env.WARDROBE_CPU_RECEIPT){const cpu=JSON.parse(readFileSync(process.env.WARDROBE_CPU_RECEIPT));assert.equal(cpu.gate,'cpu-match');assert.equal(cpu.catalogSha,spec.catalogSha,'CPU-tested catalog bytes are not installed');assert.equal(cpu.indexSha,spec.indexSha);
  const covered=new Set(cpu.cases.map(r=>`${r.fighter}/${r.outfit}/P${r.side}`));assert([...wanted.keys()].every(k=>covered.has(k)),'CPU receipt lacks a requested side');
  for(const [p,h] of Object.entries(cpu.pins))if(!p.startsWith('tools/playtest/'))add(p,h);
}
async function digest(stream){const h=createHash('sha256');for await(const b of stream)h.update(b);return h.digest('hex');}
for(const [p,h] of expected){ram();const installed=await digest(createReadStream(local(p)));if(h)assert.equal(installed,h,'Checkout differs from pin: '+p);
  const served=await digest((await fetchLocal(new URL(prefix+p,origin))).body);assert.equal(served,installed,'Served bytes differ: '+p);pins[p]=served;
}
function inspect(ticket,bout){assert.equal(bout.revision,rev,'Revision changed during verification; rerun');
  const u=new URL(bout.url,origin);assert.equal(u.origin,origin.origin);assert.equal(u.pathname,prefix+'index.html');assert.equal(bout.fighters.length,2);assert.equal(bout.outfits.length,2);
  for(const s of [1,2]){const f=bout.fighters[s-1],{id,name}=bout.outfits[s-1];assert(spec.canonical.includes(f));
    assert.deepEqual(u.searchParams.getAll(`p${s}`),[f]);assert.deepEqual(u.searchParams.getAll(`p${s}Outfit`),[id]);
    const options=spec.catalog.fighters[f]??[];if(options.length)assert(options.some(r=>r.id===id&&r.name===name),`Ticket ${ticket} P${s}: unexpected ${f}/${id}`);
    else assert.equal(id,'default');const k=`${f}/${id}/P${s}`;if(wanted.has(k)&&!observed.has(k))observed.set(k,{ticket,side:s,fighter:f,outfit:id,url:bout.url});
  }
}
// More than a full 15-fighter ordered pair deck. Bound the run; missing cases never pass.
let tickets=0;for(;tickets<420&&observed.size<wanted.size;tickets++)inspect(tickets,tickets?await next(tickets):first);
assert.equal(observed.size,wanted.size,'Missing actual Attract sides: '+[...wanted.keys()].filter(k=>!observed.has(k)).join(', '));
inspect(0,await next(0));assert.equal(sha(readFileSync(local(catalogPath))),spec.catalogSha,'Catalog changed during verification');
if(output)writeFileSync(output,JSON.stringify({gate:'http-selection',mode:spec.mode,revision:rev,catalogSha:spec.catalogSha,indexSha:spec.indexSha,tickets,pins,observed:[...observed.values()]},null,2)+'\n');
console.log(`PASS ${spec.mode}: ${Object.keys(pins).length} revision-pinned HTTP hashes; ${observed.size} distinct outfit/side selections in ${tickets} tickets; revision ${rev} (selection, not displayed bouts)`);
