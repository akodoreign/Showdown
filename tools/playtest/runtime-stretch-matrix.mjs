// Socketless installed-body audit. STRETCH_OUT must be external. Optional actor and route filters.
// A numeric screen, not a visual approval. Match fixtures enter specials via Fighter.startSpecial;
// reaction fixtures inject contact at Match.hit, then run the normal Match.step/render sequence.
import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {createHash} from 'node:crypto';
import {mkdirSync,readFileSync,writeFileSync,renameSync,existsSync} from 'node:fs';
import {freemem} from 'node:os';
import {join,resolve,relative,sep,isAbsolute} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href,file=fileURLToPath(import.meta.url);
const out=resolve(process.env.STRETCH_OUT||'.'),rel=relative(fileURLToPath(repo),out);assert.ok(process.env.STRETCH_OUT&&(isAbsolute(rel)||rel.startsWith('..'+sep)));mkdirSync(out,{recursive:true});
const sha=x=>createHash('sha256').update(x).digest('hex'),pins={},pack=process.env.STRETCH_PUBLIC?'public':'installed';
if(process.argv[2])assert.match(process.argv[2],/^[a-z]+$/);
const put=(name,data)=>{const dest=join(out,name);writeFileSync(dest+'.tmp',JSON.stringify(data));renameSync(dest+'.tmp',dest);};
let minFree=Infinity;function ram(){minFree=Math.min(minFree,freemem()/2**30);assert.ok(minFree>8.4,`RAM reserve: ${minFree} GiB`);}
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);},load(u,c,n){const m=n(u,c);if(u.startsWith(repo.href+'js/')&&m.source!=null)pins[u.slice(repo.href.length)]=sha(m.source);return m;}});
const {ROSTER}=await import('../../js/roster.js'),{NORMALS}=await import('../../js/fighter.js');
function cases(d){const rows=[];const add=(group,name,variant='',kit='stock')=>{for(const face of [1,-1])rows.push({key:[d.id,pack,kit,group,name,variant||'base',face].join('/'),group,name,variant,kit,face});};
 for(const kit of d.weapon==='fists'?['stock']:['stock','disarmed']){
 const a=(g,n,v)=>add(g,n,v,kit);
 for(const name of Object.keys(NORMALS)){a('normal',name);if(name==='jLight')a('normal',name,'B');
   if(name!=='throw')for(const mode of ['hit','block'])a('normal',name,mode);}
 if(kit==='stock'&&d.weapon!=='fists'){a('equipment','dropPickup');a('reaction','clash');}
 a('reaction','stunned');
 for(const s of d.specials)for(const strength of s.btn==='S'?[0,1,2]:[1]){a('special',s.id,String(strength));if(['grab','projectile','rising','leap','rush','breath','shout','pillar'].includes(s.type))a('special',s.id,strength+':near');if(s.type==='counter')a('counter',s.id,String(strength));}
 if(d.super){a('super',d.super.id,'2');a('super',d.super.id,'2:near');}
 for(const n of ['idle','crouch','dash','backstep','jump:0','jump:1','jump:-1','dodge:1','dodge:-1','roll:1','roll:-1','taunt'])a('motion',n);
 for(const x of [-1,0,1])for(const z of [-1,0,1])if(x||z)a('walk',String(x),String(z));
 for(const n of ['standing','side','low','guard','lowGuard','guardBreak','knockdown','airKnock','launch','groundKO','launchKO','airKO','timeout'])a('reaction',n);
 for(const role of ['catcher','caught'])for(const n of ['hold','break','toss:1','toss:-1'])a('grasp',role,n);
 const count=JSON.parse(readFileSync(new URL(`assets/voice/en/${d.id}/voice.json`,repo))).intro;
 for(let i=0;i<count;i++)a('cue','intro',String(i));for(let i=0;i<d.quotes.length;i++)a('cue','win',String(i));a('cue','roundWin','0');
 }
 for(const [n,variants] of Object.entries({title:['idle'],select:['idle','win'],vs:['intro'],ending:['intro','win']}))for(const v of variants)add('menu',n,v);
 return rows;
}
const all=ROSTER.flatMap(cases);assert.equal(new Set(all.map(c=>c.key)).size,all.length);
if(!process.env.STRETCH_CHILD){
 put(pack+'-inventory.json',{roster:ROSTER.map(x=>x.id),keys:all.map(x=>x.key),omissions:['Stock body only; no wardrobe, GPU or texture acceptance.','Match move rows use move-entry fixtures, not every input/cancel, hit, guard or whiff timeline.','Mirror opponent; matchup-specific aiming and all transition histories not exhaustively enumerated.','Landing/get-up are phase witnesses in knockdown rows. Distinct skeletal cues, not audio language files.','Screen measures fixed bind-pair spans; a low number is not a full surface or silhouette clearance.','Select uses static busts in current UI. Select 3D poses, ending slot 2, boss in title slot 1, and non-boss boss-intro fixtures are diagnostic, not live UI claims. Title uses a mirror fixture for the two slots; bounded windows, not every menu phase.','Equipment, stun and clash enter at the Match operation seam. Near special rows record damage/block outcomes; not each special hit, cancel, projectile recapture, counter, or focus-stack timing. Audio handoff times are fixtures. No general triangle/wardrobe or UI acceptance.']});
 const requested=ROSTER.filter(d=>!process.argv[2]||d.id===process.argv[2]);assert.ok(requested.length,'unknown actor');let errors=0;for(const d of requested){ram();const child=spawnSync(process.execPath,[file,d.id,...process.argv.slice(3)],{stdio:'inherit',env:{...process.env,STRETCH_CHILD:'1'}});if(child.status!==0){errors++;if(freemem()/2**30<8.5)break;}}process.exitCode=Number(errors>0);
}else{
const actor=process.argv[2],def=ROSTER.find(d=>d.id===actor);assert.ok(def);ram();
const T=await import(three),Req=Request,origFetch=fetch,noop=new Proxy({projectileMesh:()=>new T.Group(),dropWeapon:()=>new T.Group()},{get:(o,k)=>o[k]??(()=>0)});
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return origFetch(req);assert.ok(u.href.startsWith(repo.href));if(pack==='public'&&u.href.includes('/local-motions-pack/'))return new Response(null,{status:404});try{ram();const b=readFileSync(u);pins[u.href.slice(repo.href.length)]=sha(b);return new Response(b);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{loadFighters}=await import('../../js/live-fighter.js'),{Showcase}=await import('../../js/showcase.js');
const hydrate=async()=>{for(let i=0;i<6;i++)await new Promise(setImmediate);};
const assets=await loadFighters([def]),view=assets.views[0];assert.ok(view.bindPose);const hsh=sha(readFileSync(file)),v=()=>new T.Vector3();
function stations(mesh){const {geometry:g}=mesh,p=g.attributes.position,bind=Array.from({length:p.count},(_,i)=>v().fromBufferAttribute(p,i)),h=g.boundingBox.max.y-g.boundingBox.min.y,base=g.boundingBox.min.y,x0=mesh.skeleton.bones.find(x=>x.name==='Hips').position.x;
 const bands={};for(const [region,lo,hi,dx] of [['waist',.565,.69,.045],['neck',.811,.884,.027]]){bands[region]=[];
 for(const x of [-dx,0,dx])for(const dir of [-1,1]){const pair=[lo,hi].map(level=>{let near=[];for(let tol of [1,1.5,2,3]){near=bind.map((p,i)=>[p,i]).filter(([p])=>Math.abs((p.y-base)/h-level)<.012*tol&&Math.abs((p.x-x0)/h-x)<.014*tol);if(near.length)break;}assert.ok(near.length,'no bind pair '+[region,x,level]);near.sort(([a],[b])=>dir*(b.z-a.z));return near[0][1];});bands[region].push([...pair,bind[pair[0]].distanceTo(bind[pair[1]])]);}}
 return bands;}
const bands=stations(view.body.getObjectByName('Body_Base'));let book={actor,pack,harness:hsh,pins:{},bands,rows:{}};const bookname=`${pack}-${actor}.json`,oldpath=join(out,bookname);
if(existsSync(oldpath)){const old=JSON.parse(readFileSync(oldpath));if(old.harness===hsh&&Object.entries(old.pins).every(([k,h])=>{try{return sha(readFileSync(new URL(k,repo)))===h;}catch{return false;}}))book=old;}
const keys=cases(def).filter(c=>!process.argv[3]||c.key.includes(process.argv[3]));assert.ok(keys.length);const p1=v(),p2=v();
function collect(row,f,s,pf){s.root.updateMatrixWorld(true);const mesh=s.model.getObjectByName('Body_Base'),state=f.state+(f.move?':'+f.move.name:''),part=row.states[state]??={n:0,waist:0,neck:0};part.n++;for(const [region,pairs] of Object.entries(bands))for(let i=0;i<pairs.length;i++){const [a,b,d]=pairs[i];mesh.getVertexPosition(a,p1).applyMatrix4(mesh.matrixWorld);mesh.getVertexPosition(b,p2).applyMatrix4(mesh.matrixWorld);const ratio=p1.distanceTo(p2)/d;assert.ok(Number.isFinite(ratio));if(ratio>part[region]){part[region]=ratio;part[region+'At']=[pf,f.sf,f.mf,i,f.facing];}}}
async function run(c){ram();let seed=7561;Math.random=()=>((seed=(Math.imul(1664525,seed)+1013904223)>>>0)/2**32);const {face,group:g,name:n,variant:w}=c,scene=new T.Scene(),camera=new T.PerspectiveCamera(36,16/9,.1,900),row={states:{},status:'screened'};
 if(g==='menu'){const show=new Showcase(scene,camera),slot=face>0?0:1;try{show.start(n);for(const i of n==='ending'?[slot]:[0,1])await show.set(i,def,{state:w,views:view});await hydrate();const {lf,f}=show.slots[slot];for(let i=0;i<160;i++){show.update(1/60,(i+1)/60);if((i&31)===0)ram();if(i%3===0)collect(row,f,lf,i);}assert.equal(f.facing,face);return row;}finally{show.stop();show.disposeCache();}}
 const input={cur:{1:{},2:{}},prev:{},pressed(i,b){return !!this.cur[i][b]&&!this.prev[i]?.[b];},rumble(){}};
 const m=new Match({p1:def,p2:def,timer:99,rounds:2,cpu:{}},{input,scene,camera,fx:noop,hud:noop,audio:noop,visuals:{views:[view,view],dispose(){}}});try{await hydrate();const [f,b]=m.f,s=m.sprites[0];m.phase='fight';m.pf=100;for(const q of m.f){q.emoteCue=null;q.toNeutral();}f.disarmed=c.kit==='disarmed';f.facing=face;b.facing=-face;f.x=-face*2;b.x=face*2;m.render();
 let wallTick=0;const tick=(a={},b={})=>{if((wallTick++&15)===0)ram();input.prev=input.cur;input.cur={1:a,2:b};m.step();};for(let i=0;i<16;i++)tick();const forward=face>0?'right':'left',back=face>0?'left':'right';let ticks=80,raw={},expected,hold=0,done=null;const near=['hit','block'].includes(w)||w.endsWith(':near');if(near){b.x=face*6.15;f.x=b.x-face*.58;m.render();}const victimHP=b.hp;let blocked=false,picked=false; 
 if(g==='normal'||g==='special'||g==='super'||g==='counter'){if(g==='normal'){if(NORMALS[n].air){tick({up:true});for(let i=0;i<3;i++)tick();}f.startNormal(n,w==='B'?1.25:1);}else f.startSpecial(g==='super'?def.super:def.specials.find(x=>x.id===n),parseInt(w),g==='super');if(g==='counter'){while(!f.countering)tick();m.counterStrike(f,b);}ticks=f.move.total+12+(m.freeze||0);expected='attack:'+n;}
 if(g==='walk'){raw={...(+n?{[+n>0?forward:back]:true}:{}),depth:+w};hold=62;ticks=76;expected='walk';}
 if(g==='motion'){const [name,dir]=n.split(':');const x=+dir||0;expected=name;if(name==='taunt'){raw={A:true,B:true};hold=1;}else if(name==='crouch'){raw={down:true};hold=42;}else if(name==='jump'){raw={up:true,...(x?{[x>0?forward:back]:true}:{})};hold=1;}else if(['dodge','roll'].includes(name)){raw=name==='roll'?{evade:true,[x>0?forward:back]:true}:{evade:true,depth:x};hold=1;}else if(['dash','backstep'].includes(name)){raw={[name==='dash'?forward:back]:true};tick(raw);tick();hold=1;}}
 if(g==='equipment'){ticks=200;m.disarm(f);assert.ok(f.disarmed&&f.weaponDrop);expected='walk';}
 if(g==='reaction'){if(n==='clash'){f.startNormal('light');b.startNormal('light');m.clash();expected='blockstun';}else if(n==='stunned'){m.shout(b,{range:7,stun:32});expected='stunned';}else if(n==='timeout'){f.hp--;m.timeUp();expected='idle';ticks=96;}else{const ko=n.endsWith('KO'),air=['airKO','airKnock'].includes(n),launch=['launchKO','launch'].includes(n);if(air){tick({up:true});tick();}if(ko)f.hp=1;const mv=({low:'crLight',side:'heavy',knockdown:'sweep',lowGuard:'crLight'})[n]||'medium';b.startNormal(mv);if(['guard','lowGuard','guardBreak'].includes(n)){f.intent={x:-1,down:n==='lowGuard'};if(f.intent.down)f.state='crouch';}m.hit(b,f,{...b.move,launch,guardBreak:n==='guardBreak'});assert.equal(ko,m.phase==='ko');if(ko)assert.equal(f.visualGroundKO,n==='groundKO');if(['low','side','standing'].includes(n))assert.equal(f.visualHitRole,({low:'low-reaction',side:'side-reaction',standing:'standing-reaction'})[n]);expected=ko?'ko':n==='guardBreak'?'stunned':['guard','lowGuard'].includes(n)?'blockstun':['launch','knockdown','airKnock'].includes(n)?'getup':'hitstun';ticks=ko?300:110;if(ko)done=()=>m.pf>=94;}}
 if(g==='cue'){if(n==='intro'){m.phase='intro';m.pf=0;m.replyFrame=95;m.fightFrame=135;f.state='intro';f.sf=0;expected='intro';ticks=98;}else{m.phase='ko';m.koWinner=f;m.koLoser=b;m.pf=145;f.state='win';f.sf=31;expected='win';ticks=n==='win'?132:74;}f.emoteCue={kind:n,index:+w,startFrame:f.sf};}
 if(g==='grasp'){const [at,de]=n==='catcher'?[f,b]:[b,f];at.x=-at.facing*.35;de.x=at.facing*.35;at.startNormal('throw');m.catchGrasp(at,de);assert.ok(m.grasp);expected=n==='catcher'?'graspHold:throw':'grasped';ticks=84;}
 m.render();collect(row,f,s,m.pf);let last='';for(let i=0;i<ticks;i++){let a=i<hold?raw:{},two=w==='block'?{[forward]:true,down:NORMALS[n]?.guard==='low'}:{};if(g==='equipment'&&i>=32&&f.disarmed)a={[back]:true};if(g==='grasp'&&i===7&&w!=='hold'){const catcher=n==='catcher',cmd=w==='break'?{A:true}:{C:true,[w==='toss:1'?(catcher?forward:back):(catcher?back:forward)]:true};if((w==='break')!==catcher)a=cmd;else two=cmd;}tick(a,two);blocked ||= b.state==='blockstun';picked ||=g==='equipment'&&!f.disarmed;const mark=[m.pf,f.state,f.sf,f.mf].join(':');if(mark!==last){collect(row,f,s,m.pf);last=mark;}if(done?.())break;}row.outcome={opponentDamage:victimHP-b.hp,blocked};if((w==='hit'&&b.hp>=victimHP)||(w==='block'&&!blocked)||(g==='equipment'&&!picked)){row.status='unwitnessed';row.reason=`${n} ${w||g} outcome not witnessed`;}
 if(!row.states[expected]){row.status='unwitnessed';row.reason='missing '+expected;}return row;}finally{m.dispose();}}
let count=0;for(const c of keys){if(book.rows[c.key]?.status==='screened')continue;try{book.rows[c.key]=await run(c);}catch(e){if(String(e).includes('RAM reserve'))throw e;book.rows[c.key]={status:'error',reason:String(e.stack)};}book.pins={...book.pins,...pins};book.minFreeGiB=minFree;if(++count%10===0){put(bookname,book);console.log(actor,count,c.key);}}put(bookname,book);assets.dispose();console.log(actor,'recorded keys',Object.keys(book.rows).length,'not screened',Object.values(book.rows).filter(r=>r.status!=='screened').length);
}
