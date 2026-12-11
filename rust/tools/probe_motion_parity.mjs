// CPU-only frozen production Match/live-fighter trace. Run in a separate Node process per archive.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { appendFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { gzipSync } from 'node:zlib';

const [rootArg, output, revision, filter = ''] = process.argv.slice(2);
assert(rootArg && output && /^[a-f0-9]{40}$/.test(revision), 'usage: node probe_motion_parity.mjs ARCHIVE_ROOT OUTPUT_DIR COMMIT [fighter[/route]|mount|gallery-inventory|gallery/fighter[/clip-id]]');
const gallery=filter.startsWith('gallery');
const [galleryMode,galleryFighter,galleryClip]=filter.split('/');
const galleryIndex=[];
let selectedGallery=[];
const root = pathToFileURL(resolve(rootArg) + '/');
const three = new URL('vendor/three.module.js', root).href;
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
const adapterSha=hash(readFileSync(new URL(import.meta.url)));
const pins = new Map(), missing = new Set(), recordUrls = new WeakMap(), trackIssues = new WeakMap(), bindingIssues = new Map();
let active;
const emitSample = (provider, source, seconds, detail = null) => active?.push({ provider, source, seconds, detail });
globalThis.__showdownMotionParity = {
  base: f => emitSample('procedural', f.move?.name ?? f.state, (f.state === 'attack' ? f.mf : f.sf)/60),
  legacy: (entry, t) => emitSample('legacy-bank', entry.id, t),
  local: (record, clip, t) => emitSample('local-motion-pack', recordUrls.get(record) ?? record.clip.name, t,
    { targetSha256:record.targetSha256, tracks:clip.tracks.length }),
  binding: (record, model, track, name, bone) => {
    const source=recordUrls.get(record)??record.clip.name;
    let names=trackIssues.get(model);
    if(!names){names=new Map();model.traverse(n=>names.set(n.name,(names.get(n.name)??0)+1));trackIssues.set(model,names);}
    if(bone?.isBone && names.get(name)===1)return;
    const issue={source,track:track.name,target:name,matches:names.get(name)??0,joint:!!bone?.isBone};
    bindingIssues.set(JSON.stringify(issue),issue);
  },
  emote: (take,t,local) => emitSample(local?'local-emote':'legacy-emote',local?take.folder:take.id,t),
  layer: name => emitSample('procedural-layer', name, null),
  gallery: entries => { selectedGallery=entries.map(({id,folder,name,duration})=>({id,folder,name,duration})); },
};
function inject(source, before, statement) {
  assert(source.includes(before) && source.split(before).length === 2, `instrumentation anchor missing/ambiguous: ${before}`);
  return source.replace(before, before + statement);
}
const edits = {
  'js/live-fighter.js': [["const p = animator.sample(view.bank, view.classes);", "\n    globalThis.__showdownMotionParity.base(fighter);" ]],
  'js/anim/native-motion.js': [
    ['const t=THREE.MathUtils.clamp(seconds,0,clip.duration);', '\n      globalThis.__showdownMotionParity.local(record,clip,t);'],
    ['const bone=model.getObjectByName(name);', '\n    globalThis.__showdownMotionParity.binding(record,model,track,name,bone);'],
  ],
  'js/anim/taunt-emotes.js': [['const time=(clip.duration-span)*.28+span*Math.min(1,age/ticks);', '\n    globalThis.__showdownMotionParity.emote(take,time,view.emoteTakes?.has(take.id));']],
  'js/anim/motion-browser.js': [['player=new HumanoidPlayback(match.sprites[0]);filter();', '\n    globalThis.__showdownMotionParity.gallery(entries);']],
  'js/anim/humanoid-playback.js': [
    ['sample(time, travel = true, stabilize = true) {', '\n    globalThis.__showdownMotionParity.legacy(this.entry,time);'],
    ['if(gait.advance()) {', "globalThis.__showdownMotionParity.layer('WalkingFeet');"],
  ],
};
registerHooks({
  resolve: (s,c,next) => s === 'three' ? {url:three,shortCircuit:true} : next(s,c),
  load(url,ctx,next) {
    const result = next(url,ctx);
    if (!url.startsWith(root.href) || result.source == null) return result;
    const rel = decodeURIComponent(url.slice(root.href.length));
    pins.set(rel, hash(result.source));
    if (!edits[rel]) return result;
    let source = result.source.toString();
    for (const [anchor, statement] of edits[rel]) source = inject(source, anchor, statement);
    return {...result, source};
  },
});
const RequestBase = globalThis.Request, fetchBlob = globalThis.fetch;
Object.defineProperty(globalThis, 'localStorage', {value:{getItem:()=>null,setItem(){}}, configurable:true});
Object.assign(globalThis, {
  self:globalThis, location:{href:new URL('index.html',root).href, search:''}, addEventListener(){},
  Request:class extends RequestBase {constructor(url,opts){super(typeof url === 'string' ? new URL(url,root) : url,opts);}},
  ProgressEvent:class {}, createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async req=>{
    const url = new URL(req?.url ?? req,root);
    if (url.protocol === 'blob:') return fetchBlob(req);
    assert(url.href.startsWith(root.href), `non-archive fetch: ${url}`);
    const rel=decodeURIComponent(url.href.slice(root.href.length));
    try {
      const bytes=readFileSync(url); pins.set(rel,hash(bytes));
      const response=new Response(bytes);
      if (/local-motions-pack\/.*\.json$/.test(rel)) response.json=async()=>{
        const parsed=JSON.parse(bytes); recordUrls.set(parsed,rel); return parsed;
      };
      return response;
    } catch (e) {
      if (e.code!=='ENOENT') throw e;
      missing.add(rel); return new Response(null,{status:404});
    }
  },
});
const load = p => import(new URL(p,root));
const T=await import(three);
const {ROSTER}=await load('js/roster.js');
const {NORMALS}=await load('js/fighter.js');
const {Match}=await load('js/game.js');
const {loadFighters}=await load('js/live-fighter.js');
const motionBrowser=gallery?await load('js/anim/motion-browser.js'):null;
const receipt=JSON.parse(readFileSync(new URL('art/True3d/roster-receipt.json',root)));
const status=[];
const selected = ROSTER.filter(r=>gallery?(!galleryFighter || r.id===galleryFighter):(!filter || filter==='mount' || r.id===filter.split('/')[0]));
assert(selected.length,'empty roster selection');
mkdirSync(output,{recursive:true});
assert.equal(readdirSync(output).length,0,'use a fresh output directory');
const vectorSha256={};
const digest = (name, value) => { vectorSha256[name]=value.digest('hex'); };
function writeMember(file, hasher, rows) {
  const bytes=gzipSync(rows.join('\n')+'\n',{level:1});
  appendFileSync(file,bytes);
  hasher.update(bytes);
}
const json = (name, data) => writeFileSync(resolve(output,name),JSON.stringify(data,null,2)+'\n');
const sha = name=>hash(readFileSync(new URL(name,root)));
const rigFile = id=>`rig-${id}.json`;
const noop=()=>{};
const noops=overrides=>new Proxy(overrides,{get:(o,k)=>k in o ? o[k] : noop});
const packFor=async def=>{
  const row=receipt.fighters.find(x=>x.id===def.id);
  assert(row, 'missing roster receipt');
  const source='art/True3d/'+row.file;
  const bodySha=sha(source);
  assert.equal(bodySha,row.glb_sha256,`${def.id} GLB disagrees with archive roster receipt`);
  const pack=await loadFighters([def]);
  return {pack, bodySha, source};
};
function match(def, slot, pack, seed) {
  // Self matchup. A single loaded body is shared as in a production mirror match;
  // createFighterVisual constructs independent bones for each actor.
  const input={cur:[{}, {}, {}], prev:[{}, {}, {}], rumble:noop, pressed(p,k){return !!this.cur[p][k]&&!this.prev[p][k];}};
  const events=[];
  const m=new Match({p1:def,p2:def,seed,timer:0,rounds:1},{
    scene:new T.Scene(),camera:new T.PerspectiveCamera(33,16/9),
    visuals:{views:[pack.views[0],pack.views[0]],dispose:noop},input,
    audio:noops({voice:()=>0}),hud:noops({cutFighter:null,cutIn(id){this.cutFighter={id};}}),
    fx:noops({norm:{emit:noop},projectileMesh:()=>new T.Group(),dropWeapon:()=>new T.Group()}),
    events:(type,data)=>events.push({type,...data}),
  });
  const samples=[[],[]];
  m.sprites.forEach((s,i)=>{
    const update=s.update;
    s.update=function(...args){active=samples[i]; try { return update.apply(this,args); } finally {active=undefined;}};
  });
  return {m,input,events,samples,subject:m.f[slot-1],opponent:m.f[2-slot],sprite:m.sprites[slot-1]};
}
const skin = model => {
  const mesh=model.getObjectByName('Body_Base');
  assert(mesh?.isSkinnedMesh && mesh.skeleton.bones.length && mesh.geometry.attributes.skinWeight, 'missing skinned Body_Base');
  return mesh.skeleton;
};
const trs = n => [...n.position.toArray(),...n.quaternion.toArray(),...n.scale.toArray()];
function rig(def, view, bodySha, source) {
  const sk=skin(view.body), names=sk.bones.map(b=>b.name);
  const bound=new Set(sk.bones);
  const nodes=[];
  const add=(n)=>{
    if (nodes.includes(n)) return;
    if (n!==view.body && n.parent) add(n.parent);
    nodes.push(n);
  };
  for (const b of sk.bones) add(b);
  const rows=nodes.map(n=>({name:n.name,parent:n===view.body?null:nodes.indexOf(n.parent),joint:bound.has(n),rest:trs(n),
    inverseBind:bound.has(n)?sk.boneInverses[sk.bones.indexOf(n)].toArray():null}));
  const issues=[];
  for (const name of new Set(names)) {
    let n=0; view.body.traverse(b=>{if(b.name===name)n++;});
    if (!name || n!==1) issues.push({name, matches:n});
  }
  return {fighter:def.id,bodySha,source,bindScale:view.bindScale,bindSha:hash(JSON.stringify(rows)),nodes:rows,issues,
    jointOrder:sk.bones.map(n=>nodes.indexOf(n))};
}
function posedNodes(sprite, view, schema) {
  const liveBones=skin(sprite.model).bones;
  assert.equal(liveBones.length,schema.jointOrder.length);
  const map=new Map([[view.body,sprite.model]]);
  const original=skin(view.body).bones;
  for(let i=0;i<original.length;i++){
    let b=original[i], live=liveBones[i];
    while (!map.has(b)) {
      assert(live && live.name===b.name, `live clone parent mismatch ${b.name}`);
      map.set(b,live); b=b.parent; live=live.parent;
    }
    assert.equal(map.get(b),live,`ambiguous live clone ancestry: ${b.name}`);
  }
  const nodes=[];
  const add=n=>{ if(nodes.includes(n))return; if(n!==view.body)add(n.parent); nodes.push(n); };
  for(const n of original)add(n);
  assert.equal(nodes.length,schema.nodes.length);
  return nodes.map(n=>map.get(n));
}
const key = (f,dir=5,button,extra={})=>({
  ...(dir<4?{down:true}:dir>6?{up:true}:{}),
  ...([1,4,7].includes(dir)?{[f.facing>0?'left':'right']:true}:[3,6,9].includes(dir)?{[f.facing>0?'right':'left']:true}:{}),
  ...(button?{[button==='HK'?'hkPressed':button]:true}:{}),...extra,
});
const wait = () => new Promise(setImmediate);
const settle = async () => { for(let i=0;i<4;i++)await wait(); };
const motions={236:[2,3,6],214:[2,1,4],623:[6,2,3],22:[2,5,2]};
const states = (...names)=>({seq:names});
const neutralAfter = name=>({move:name,seq:['attack','idle']});
function buildPlans(def){
  const plans=[];
  const add=(id,end,cb,check,setup={})=>plans.push({id,end,cb,check,setup});
  const one=(d,b,extra)=>(t,f)=>t===14?key(f,d,b,extra):{};
  add('intro-idle',132,()=>({}),states('intro','idle'),{intro:true});
  add('intro-idle-alternate',132,()=>({}),states('intro','idle'),{intro:true,seed:8});
  add('walk-forward',78,(t,f)=>t>=14&&t<56?key(f,6):{},states('idle','walk','idle'));
  add('walk-back',78,(t,f)=>t>=14&&t<56?key(f,4):{},states('idle','walk','idle'));
  for(const depth of [-1,1]) add(`walk-depth-${depth}`,78,t=>t>=14&&t<56?{depth}:{},states('idle','walk','idle'));
  add('dash',65,(t,f)=>[14,19].includes(t)?key(f,6):{},states('idle','dash','idle'));
  add('backstep',65,(t,f)=>[14,19].includes(t)?key(f,4):{},states('idle','backstep','idle'));
  add('jump-land',75,one(8),states('idle','jump','idle'));
  add('crouch-idle',66,(t,f)=>t>=14&&t<42?key(f,2):{},states('idle','crouch','idle'));
  add('crossover',90,(t,f)=>t===14?key(f,9):{}, {turn:true,seq:['jump','idle']},{gap:.7});
  add('taunt',90,one(5,'A',{B:true}),states('idle','taunt','idle'));
  for(const d of [-1,1]){
    add(`dodge-${d}`,68,one(5,null,{evade:true,depth:d}),states('idle','dodge','idle'));
    add(`roll-${d}`,68,one(d<0?4:6,null,{evade:true}),states('idle','roll','idle'));
  }
  const normals={light:[5,'A'],medium:[5,'B'],heavy:[5,'C'],kick:[5,'D'],heavyKick:[5,'HK'],trackingStrike:[6,'HK'],sweep:[2,'HK'],crLight:[2,'A'],crMedium:[2,'B'],crHeavy:[2,'C'],crKick:[2,'D'],jLight:[8,'A'],jHeavy:[8,'C'],jKick:[8,'D'],risingMid:[2,'B']};
  assert.deepEqual(Object.keys(normals).sort(),Object.keys(NORMALS).filter(n=>n!=='throw').sort());
  for(const [n,[d,b]] of Object.entries(normals)) {
    add(n,90,(t,f)=>n==='risingMid'?(t>=9&&t<14?key(f,2):t===14?key(f,5,b):{}) : d===8?(t===14?key(f,8):t===20?key(f,5,b):{}):one(d,b)(t,f),neutralAfter(n),{gap:4.4});
  }
  for (const sp of def.specials) for (const btn of sp.btn==='S'?['A','B','C']:['D']) {
    const dirs=motions[sp.input];
    add(`special-${sp.id}-${btn}`,180,(t,f)=>dirs&&t>=14&&t<17?key(f,dirs[t-14],t===16?btn:null):{},neutralAfter(sp.id),{gap:1.3});
  }
  if(def.super)add(`super-${def.super.id}`,650,one(5,'C',{D:true}),neutralAfter(def.super.id),{gap:1.3,rage:true,stopAfterRecovery:true});
  add('attack-hitstun-idle',84,(t,f,o)=>t===11?key(f,5,'C'):t===14?key(o,5,'A'): {},states('attack','hitstun','idle'),{gap:.64,opponentAt:14});
  add('block-idle',82,(t,f,o)=>t===14?key(o,5,'A'):t>=14&&t<34?key(f,4):{},states('blockstun','idle'),{gap:.56,opponentAt:14});
  add('knockdown-getup',145,(t,f,o)=>t===14?key(o,2,'HK'):{},states('knockdown','down','getup','idle'),{gap:.64,opponentAt:14});
  add('ko',400,(t,f,o)=>t===14?key(o,5,'A'):{},states('knockdown','ko'),{gap:.64,hp:1,opponentAt:14});
  add('ko-victory',400,one(5,'A'),states('attack','win'),{gap:.64,opponentHp:1});
  for (const d of [-1,1]) for(const victim of [false,true]) {
    const name=`throw-${d}-${victim?'victim':'attacker'}`;
    add(name,145,(t,f,o)=>[14,26].includes(t)?key(victim?o:f,t===14?6:d<0?4:6,'C'):{},
      victim?states('grasped','knockdown','getup','idle'):{move:'throw',seq:['attack','graspHold','attack','idle']},
      {gap:.7,opponentAt:victim?[14,26]:[]});
  }
  return plans;
}
function rawState(f){return {state:f.state,sf:f.sf,mf:f.mf,move:f.move?.name??null,facing:f.facing,xyz:[f.x,f.y,f.z],hp:f.hp,emoteCue:f.emoteCue??null};}
function checkCoverage(statesSeen, movesSeen, faces, check){
  let i=0; for(const s of statesSeen) if(s===check.seq[i])i++;
  const absent=[];
  if(i!==check.seq.length)absent.push(`missing transition ${check.seq.slice(i).join(' -> ')}`);
  if(check.move&&!movesSeen.has(check.move))absent.push('did not enter '+check.move);
  if(check.turn&&faces.size!==2)absent.push('did not cross facing');
  return absent;
}
const formatter={hz:60,worldMatrix:'column-major (Three Matrix4.elements; column vectors, T at 12..14)',worldUnit:'metre', axes:'+X arena right, +Y up, +Z depth; facing reflection on root X', local:'[tx,ty,tz,qx,qy,qz,qw,sx,sy,sz] in node parent frame',plane:'js-match-final-cpu', nodes:'rig nodes parent-first, includes nonjoint intermediates. root is separate before node 0',admittedTick:'count of Match.step calls that reach pf++, including intro and KO; zero on initial pose'};
const caseMeta=[];
class Element {
  constructor(tag){this.tag=tag;this.children=[];this.style={};this.isConnected=true;this.value='';}
  append(...children){this.children.push(...children);}
  replaceChildren(...children){this.children=children;}
  setAttribute(){} addEventListener(){} remove(){this.isConnected=false;} click(){this.onclick?.();}
}
async function galleryCapture(def,pack,schema) {
  const original=document.createElement;
  const file=resolve(output,`${def.id}.jsonl.gz`);
  const hasher=createHash('sha256');
  if(galleryMode!=='gallery-inventory')writeFileSync(file,Buffer.alloc(0));
  for(const facing of galleryMode==='gallery-inventory'?[1]:[1,-1]) {
    const {m,subject,opponent,sprite}=match(def,1,pack,12345);
    try {
      await settle();
      subject.x=-2.2*facing;opponent.x=-subject.x;
      for(let t=0;t<100;t++)m.step();
      assert.equal(subject.facing,facing);
      const nodes=posedNodes(sprite,pack.views[0],schema), panel=new Element('panel');
      const app={match:m,camera:m.camera,ui:{overlay:()=>panel},paused:{el:new Element('pause')}};
      document.createElement=tag=>new Element(tag);
      globalThis.Option=class {constructor(label,value){this.label=label;this.value=value;}};
      selectedGallery=[];
      motionBrowser.openMotionBrowser(app);
      await settle();
      const select=panel.children[0].children.find(c=>c.tag==='select');
      assert.equal(selectedGallery.length,select.children.length,'gallery count disagrees with DOM');
      assert(selectedGallery.length>0,'no gallery entries');
      assert.equal(new Set(selectedGallery.map(x=>x.id)).size,selectedGallery.length,'ambiguous gallery ID');
      if(facing===1)galleryIndex.push({fighter:def.id,entries:selectedGallery});
      if(galleryMode!=='gallery-inventory'){
        const entries=selectedGallery.filter(e=>!galleryClip||String(e.id)===galleryClip||e.folder===galleryClip);
        assert(entries.length,'unknown gallery entry');
        for(const entry of entries){
          const scenario_id=`${def.id}/gallery-${entry.id}/f${facing}`;
          const rows=[];
          try {
            let sample=[];
            active=sample;select.value=String(entry.id);select.onchange();await settle();active=undefined;
            if(!sample.length){caseMeta.push({scenario_id,actor_slot:1,status:'unsupported',absent:['gallery selected but no source sampled'],entry,frames:0});continue;}
            const n=Math.max(1,Math.ceil(entry.duration*60-1e-9));
            const posed=[sprite.root,...nodes];
            for(let t=0;t<n;t++){
              if(t){sample=[];active=sample;try{app.paused.nav({});}finally{active=undefined;}}
              const witness=sample[0];
              assert(sample.length===1 && witness.provider===(entry.folder?'local-motion-pack':'legacy-bank') &&
                (entry.folder ? witness.source===`js/anim/local-motions-pack/${entry.folder}/${def.id}.json` : witness.source===entry.id) &&
                Math.abs(witness.seconds-t/60)<1e-7,`wrong clip/clock ${scenario_id} tick ${t}: ${JSON.stringify(sample)}`);
              const rotations=posed.map(n=>{
                const q=n.quaternion;
                assert(Math.abs(q.lengthSq()-1)<2e-4,`${scenario_id} tick ${t} invalid xyzw ${n.name}`);
                return q.toArray().map(x=>Math.round(x*1e6)/1e6);
              });
              rows.push(JSON.stringify({scenario_id,actor_slot:1,wall_tick:t,sim_tick:0,phase:'audition',pf:m.pf,...rawState(subject),source:sample,rotations}));
            }
            writeMember(file,hasher,rows);
            caseMeta.push({scenario_id,actor_slot:1,entry,status:'observed',frames:n,facings:[facing]});
          }catch(e){caseMeta.push({scenario_id,actor_slot:1,status:'error',reason:e.stack,entry});}
          finally{active=undefined;}
        }
      }
      app.paused.nav({back:true});
    }finally{document.createElement=original;m.dispose();}
  }
  if(galleryMode!=='gallery-inventory')digest(`${def.id}.jsonl.gz`,hasher);
}
for(const def of selected){
  let asset;
  try {
    asset=await packFor(def);
    const {pack,bodySha,source}=asset;
    const schema=rig(def,pack.views[0],bodySha,source);
    // Mount preflight must use the production Match with both sides. Do not
    // emit bind-only substitutes when animateBase cannot instantiate.
    const warm=match(def,1,pack,12345);
    try { await settle(); warm.m.step(); posedNodes(warm.sprite,pack.views[0],schema); }
    finally{warm.m.dispose();}
    status.push({fighter:def.id,status:'mounted',source,bodySha,bindSha:schema.bindSha,bones:schema.jointOrder.length,issues:schema.issues});
    json(rigFile(def.id),schema);
    if(filter==='mount')continue;
    if(gallery){
      try{await galleryCapture(def,pack,schema);}
      catch(error){galleryIndex.push({fighter:def.id,error:error.stack});console.error(def.id,error.message);}
      console.log(def.id,caseMeta.filter(c=>c.scenario_id.startsWith(def.id+'/')).length,'audition cases');
      continue;
    }
    const file=resolve(output,`${def.id}.jsonl.gz`);
    const hasher=createHash('sha256');
    writeFileSync(file,Buffer.alloc(0));
    for(const plan of buildPlans(def).filter(x=>!filter.includes('/')||filter.split('/')[1]===x.id)) for(const actor_slot of [1,2]){
      const scenario_id=`${def.id}/${plan.id}/p${actor_slot}`;
      const seed=plan.setup.seed??12345;
      const {m,input,events,samples,subject,opponent,sprite}=match(def,actor_slot,pack,seed);
      try{
        await settle();
        // All defaults except these declared replay preconditions. No pose or state injection.
        const face=actor_slot===1?1:-1;
        if(plan.setup.gap){subject.x=-face*plan.setup.gap/2; opponent.x=-subject.x;}
        if(plan.setup.hp)subject.hp=plan.setup.hp;
        if(plan.setup.opponentHp)opponent.hp=plan.setup.opponentHp;
        if(plan.setup.rage){subject.rage=100;subject.rageT=600;}
        const start=plan.setup.intro?0:100;
        for(let t=0;t<start;t++)m.step();
        // Rage lasts into the neutral starting tick (not replayed via fake damage).
        const nodes=posedNodes(sprite,pack.views[0],schema);
        const rows=[], seen=[], moves=new Set(), faces=new Set();
        let admitted=start;
        for(let t=0;t<=plan.end;t++){
          const raw=plan.cb(t,subject,opponent);
          const other=Array.isArray(plan.setup.opponentAt)?plan.setup.opponentAt.includes(t):plan.setup.opponentAt===t;
          const inputs=other?[{},raw]:[raw,{}];
          input.prev=input.cur;input.cur=[{},inputs[actor_slot-1],inputs[2-actor_slot]];
          const isHeld=m.freeze>0 || m.hitstop>0 || (m.slow>0&&(m.slow-1)%3!==0);
          const eventStart=events.length;
          samples[0].length=samples[1].length=0;
          m.step(); if(!isHeld)admitted++;
          sprite.root.updateMatrixWorld(true);
          if(seen.at(-1)!==subject.state)seen.push(subject.state);
          if(subject.move)moves.add(subject.move.name);
          faces.add(subject.facing);
          const meta={scenario_id,actor_slot,wall_tick:t+start+1,sim_tick:admitted,phase:m.phase,pf:m.pf,...rawState(subject),
            opponent:rawState(opponent),input:input.cur.slice(1),source:samples[actor_slot-1].slice(),events:events.slice(eventStart)};
          const packed=[sprite.root,...nodes].map(n=>[...trs(n),...n.matrixWorld.toArray()]);
          assert(packed.every(row=>row.every(Number.isFinite)),`${scenario_id} tick ${t} nonfinite TRS`);
          rows.push(JSON.stringify({...meta,nodes:packed}));
          if(plan.setup.stopAfterRecovery && moves.has(plan.check.move) && subject.state==='idle' && subject.sf>=18)break;
        }
        const absent=checkCoverage(seen,moves,faces,plan.check);
        writeMember(file,hasher,rows);
        caseMeta.push({scenario_id,actor_slot,seed,setup:plan.setup,warmup:start,frames:rows.length,status:absent.length?'unsupported':'observed',absent,states:seen,moves:[...moves],facings:[...faces]});
      }catch(e){caseMeta.push({scenario_id,actor_slot,status:'error',reason:e.stack});}
      finally{m.dispose();}
    }
    digest(`${def.id}.jsonl.gz`,hasher);
    console.log(def.id,caseMeta.filter(c=>c.scenario_id.startsWith(def.id+'/')).length,'scenarios');
  }catch(e){status.push({fighter:def.id,status:'missing-rig-or-load-error',source:asset?.source,bodySha:asset?.bodySha,
    runtimeBoneNames:asset?.pack.views[0]?.body?.getObjectByName('Body_Base')?.skeleton?.bones.map(n=>n.name),reason:e.stack});console.error(def.id,e.message);}
  finally{asset?.pack.dispose();}
  json('motions-index.json',index());
}
function index(){return {schema:1,revision,adapterSha,vectorSha256,format:gallery?{...formatter,
  plane:'js-training-motion-browser-cpu',admittedTick:'zero during pause; wall_tick relative to selected clip',
  rotationEncoding:'local node xyzw, decimal quantized to 1e-6; sign retained', worldMatrix:null, worldUnit:null}:formatter,
  roster:ROSTER.map(x=>x.id),status,cases:caseMeta,galleryIndex,bindingIssues:[...bindingIssues.values()],missing:[...missing].sort(),pins:Object.fromEntries([...pins].sort())};}
json('motions-index.json',index());
if(status.some(s=>s.status!=='mounted') || caseMeta.some(c=>c.status!=='observed') || galleryIndex.some(c=>c.error) || bindingIssues.size)process.exitCode=2;
else if(filter!=='mount' && galleryMode!=='gallery-inventory' && !caseMeta.length)process.exitCode=2;
