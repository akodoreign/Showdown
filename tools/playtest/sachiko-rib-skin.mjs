// Socketless installed Hida Sachiko test. HIDA_RIB_OUT (optional external directory) retains traces and raw posed geometry.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {freemem} from 'node:os';
import {join,resolve,relative,isAbsolute,sep} from 'node:path';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
const sha=v=>createHash('sha256').update(v).digest('hex'),pins={};
registerHooks({resolve(s,c,next){return s==='three'?{url:three,shortCircuit:true}:next(s,c);},load(u,c,next){const r=next(u,c);if(u.startsWith(repo.href+'js/')&&r.source!=null)pins[u.slice(repo.href.length)]=sha(r.source);if(process.env.HIDA_RIB_STOCK==='1'&&u===repo.href+'js/anim/humanoid-playback.js')return {...r,source:String(r.source).replace("if(f.state==='hitstun')motion.fitRecoil?.(weight);",'')};return r;}});
const T=await import(three),nativeFetch=fetch,Req=Request;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){assert.ok(freemem()>8.4*2**30,'RAM floor');const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return nativeFetch(req);assert.ok(u.href.startsWith(repo.href));try{const b=readFileSync(u);pins[u.href.slice(repo.href.length)]=sha(b);return new Response(b);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const v=()=>new T.Vector3(), noop=new Proxy({},{get:()=>()=>0}),q=(a,p)=>a[Math.floor((a.length-1)*p)],out=process.env.HIDA_RIB_OUT;
if(out){const rel=relative(fileURLToPath(repo),resolve(out));assert.ok(isAbsolute(rel)||rel.startsWith('..'+sep),'Evidence must be outside checkout');}
const defs=[BY_ID.sachiko,BY_ID.yasurugi],visuals=await loadFighters(defs),rows=[];
function surface(mesh){const g=mesh.geometry,pos=g.attributes.position,h=g.boundingBox.max.y-g.boundingBox.min.y,lo=g.boundingBox.min.y;
 const center=mesh.skeleton.bones.find(b=>b.name==='Hips').position.x/h; const base=[],posed=[],allow=[],ids=[],edges=[],seen=new Set(),central=[],landmarks=[];for(let i=0;i<pos.count;i++){const p=v().fromBufferAttribute(pos,i);base[i]=p;const y=(p.y-lo)/h;central[i]=y>.55&&y<.73&&Math.abs(p.x-center*h)<.092*h;allow[i]=y>.435&&y<.82&&Math.abs(p.x-center*h)<.146*h;if(allow[i]){ids.push(i);posed[i]=v();}}
 for(let j=0;j<g.index.count;j+=3)for(let k=0;k<3;k++){const i=g.index.getX(j+k),n=g.index.getX(j+(k+1)%3);if(!allow[i]||!allow[n])continue;const a=Math.min(i,n),b=Math.max(i,n),key=a*pos.count+b;if(seen.has(key))continue;seen.add(key);const d=base[a].distanceTo(base[b]);if(d>.0005*h)edges.push([a,b,d]);}
 for(const x of [-.056,0,.056])for(const sign of [-1,1]){const pair=[];for(const y of [.568,.690]){const near=ids.filter(i=>Math.abs(base[i].x/h-center-x)<.017&&Math.abs((base[i].y-lo)/h-y)<.008);assert.ok(near.length);pair.push(near.sort((a,b)=>sign*(base[b].z-base[a].z))[0]);}landmarks.push(pair);}
 return ()=>{for(const i of ids)mesh.getVertexPosition(i,posed[i]).applyMatrix4(mesh.matrixWorld);const ratios=[],vertical=[],collar=[];let worst=0,witness;for(const [a,b,d] of edges){const dist=posed[a].distanceTo(posed[b]),r=dist/d;if(!central[a]||!central[b]){collar.push(r);continue;}ratios.push(r);if(Math.abs(base[a].y-base[b].y)>.7*d)vertical.push(r);if(dist-d>worst){worst=dist-d;witness=[a,b,d,dist];}}
 ratios.sort((a,b)=>a-b);vertical.sort((a,b)=>a-b);collar.sort((a,b)=>a-b);return {edges:ratios.length,collar99:q(collar,.99),collarMax:collar.at(-1),span:landmarks.map(([a,b])=>posed[a].distanceTo(posed[b])/base[a].distanceTo(base[b])),p01:q(ratios,.01),p95:q(ratios,.95),p99:q(ratios,.99),vertical99:q(vertical,.99),worst,witness};};}
for (const face of [1,-1]) {
  const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
  const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},rounds:1,timer:0},
    {visuals,input,scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:noop,hud:noop,fx:noop});
  try {
    for(let i=0;i<12;i++)await new Promise(setImmediate);
    m.phase='fight';m.pf=100;m.f.forEach(f=>f.toNeutral());
    const [a,b]=m.f,vis=m.sprites[0],model=vis.model,mesh=model.getObjectByName('Body_Base');
    const bones=mesh.skeleton.bones,metric=surface(mesh),other=m.sprites[1].model.getObjectByName('Body_Base');
    const gear=['Held_Tetsubo'].map(n=>model.getObjectByName(n));
    const localHash=group=>sha(JSON.stringify(group.map(b=>b.matrix.toArray())));
    const worldHash=group=>sha(JSON.stringify(group.map(b=>b.matrixWorld.toArray())));
    const place=d=>{a.x=-face*d;b.x=face*d;a.facing=face;b.facing=-face;};place(.39);m.render();
    const snapshots=new Set();
    function tick(label,k1={},k2={}) {
      input.prev=input.cur;input.cur={1:k1,2:k2};m.step();vis.root.updateMatrixWorld(true);
      m.sprites[1].root.updateMatrixWorld(true);
      const probe=metric();
      rows.push({face,label,state:a.state,sf:a.sf,mf:a.mf,pf:m.pf,role:a.visualHitRole,move:a.move?.name,otherHP:b.hp,other:b.move?.name,probe,
        quat:['Spine','Spine1','Spine2'].map(n=>model.getObjectByName(n).quaternion.toArray()),
        wrists:['Left','Right'].map(side=>model.getObjectByName(side+'Hand').getWorldPosition(v()).toArray()),
        joints:worldHash(bones),otherJoints:worldHash(other.skeleton.bones),otherCore:worldHash(other.skeleton.bones.filter(b=>!/Arm|Hand|Shoulder/.test(b.name))),
        limbLocal:localHash(bones.filter(b=>/Arm|Hand/.test(b.name))),
        feet:worldHash(bones.filter(b=>/UpLeg|Leg|Foot|Toe|Hips/.test(b.name))),
        grip:['Left','Right'].map(s=>{const hand=model.getObjectByName(s+'Hand'),middle=model.getObjectByName(s+'HandMiddle1');return gear[0].worldToLocal(hand.getWorldPosition(v()).lerp(middle.getWorldPosition(v()),.72)).toArray();}), gear:gear.map(o=>o.matrixWorld.toArray()),visible:gear.map(o=>o.visible),
        combat:sha(JSON.stringify([m.hitstop,m.pf,...m.f.map(f=>[f.state,f.sf,f.mf,f.hp,f.stun,f.x,f.y,f.z,f.facing,f.hurtbox(),f.isActive()?f.hitbox():null])]))});
      if(out && !snapshots.has(label+'-'+a.sf) && (label==='idle'?a.sf===23:['low','side','standing'].includes(label)&&a.state==='hitstun'&&[0,2,4,6,8,10,12].includes(a.sf))) {
        snapshots.add(label+'-'+a.sf);
        // World-relative coordinates at one common scale, not a reconstructed pose.
        const vertices=new Float32Array(3*mesh.geometry.attributes.position.count),at=v();
        for(let i=0;i<vertices.length/3;i++){mesh.getVertexPosition(i,at).applyMatrix4(mesh.matrixWorld);at.x-=a.x;at.z-=a.z;at.toArray(vertices,3*i);}
        writeFileSync(join(out,`${label}-${face}-${a.sf}.f32`),Buffer.from(vertices.buffer));
      }
    }
    for(let i=0;i<24;i++)tick('idle');
    for(const [label,keys] of [['standing',{B:true}],['side',{C:true}],['low',{down:true,B:true}]]) {
      place(.39);tick(label,{},keys);for(let i=0;i<75;i++)tick(label);
    }
    place(.39);tick('guard',face>0?{left:true}:{right:true},{B:true}); for(let i=0;i<66;i++)tick('guard',face>0?{left:true}:{right:true});
    place(2.2);
    for(const [label,keys] of [['crouch',{down:true}],['walk',{[face>0?'right':'left']:true}],['own-heavy',{C:true}],['kick',{D:true}]]) {
      const hold=label==='crouch'||label==='walk';tick(label,keys);for(let i=0;i<(hold?8:60);i++)tick(label,hold?keys:{});
    }
    place(.39);tick('heavy-hit',{C:true});for(let k=0;k<75;k++)tick('heavy-hit');
  } finally {m.dispose();}
}
visuals.dispose();
if(out)writeFileSync(join(out,'trace.json'),JSON.stringify({pins,rows}));
const roleByLabel={standing:'standing-reaction',side:'side-reaction',low:'low-reaction'};
const roles=Object.keys(roleByLabel),max=(a,f)=>Math.max(...a.map(f)),dist=(p,q)=>Math.hypot(...p.map((v,i)=>v-q[i]));
const slim=r=>({fixed:[r.feet,r.otherJoints,r.limbLocal,r.combat,...r.visible],j:r.joints,g:r.gear[0],p:r.grip,w:r.wrists});
if(process.env.HIDA_RIB_CHILD==='1'){
 assert.equal(process.env.HIDA_RIB_STOCK,'1');console.log(JSON.stringify(rows.map(slim)));
} else {
 assert.equal(pins['art/True3d/sachiko/sachiko_base.glb'],'7f400f77004f00d67c438f8382f0d032bca1740107c5103afbac4a29f21bfeb4');
 assert.equal(pins['js/anim/local-motions-pack/great-sword--great-sword-slash/sachiko.json'],'93a50aa30de2782e56d323d60ce03df1dc636f34e945257f7cf863bbb55f889d');
 for(const face of [1,-1]){
   const faceRows=rows.filter(r=>r.face===face);
   assert.ok(faceRows.some(r=>r.label==='guard'&&r.state==='blockstun'));
   for(const label of ['own-heavy','heavy-hit']){
     const heavy=faceRows.filter(r=>r.label===label);assert.ok(heavy.some(r=>r.move==='heavy'&&r.mf===42));
     assert.equal(heavy.some(r=>r.otherHP<heavy[0].otherHP),label==='heavy-hit','Heavy contact vs whiff');
   }
   for(const label of roles){
     const all=faceRows.filter(r=>r.label===label&&r.state==='hitstun');
     assert.ok(all.some(r=>r.sf===0)&&all.some(r=>r.sf>=12)&&all.every(r=>r.role===roleByLabel[label]));
     const scored=all.filter(r=>r.sf>=2&&r.sf<=12);
     const flank=max(scored,r=>r.probe.span[0]),front=max(scored,r=>r.probe.span[3]),edge=max(scored,r=>r.probe.p99);
     console.log(`${face} ${label}: back/flank ${flank.toFixed(3)}x, central front ${front.toFixed(3)}x, central p99 edge ${edge.toFixed(3)}x`);
     assert.ok(flank<1.45,'Sachiko: extended posterior flank from waist to lower ribs in grounded hitstun');
     assert.ok(scored.every(r=>r.probe.span.every(x=>x>.89&&x<1.45)),'other sampled waist spans');
     assert.ok(edge<(label==='standing'?4.2:3.5),'central edge stretch');
   }
 }
 const child=spawnSync(process.execPath,[fileURLToPath(import.meta.url)],{encoding:'utf8',maxBuffer:8*2**20,env:{...process.env,HIDA_RIB_CHILD:'1',HIDA_RIB_STOCK:'1',HIDA_RIB_OUT:''}});
 assert.equal(child.status,0,child.stderr);const control=JSON.parse(child.stdout);assert.equal(control.length,rows.length);
 let hand=0,grip=0,gearRotation=0;
 rows.forEach((r,i)=>{const s=control[i],d=slim(r);assert.deepEqual(d.fixed,s.fixed,'combat, feet and hips, cast opponent, arm/finger locals, equipment visibility');
   if(r.state!=='hitstun'||r.sf===0){assert.equal(d.j,s.j,'unaffected whole-body pose');assert.ok(d.g.every((v,k)=>Math.abs(v-s.g[k])<1e-6),'unaffected equipped transform');if(['idle','own-heavy','heavy-hit','guard'].includes(r.label))assert.deepEqual(d.g,s.g,'approved pose and mount');}
   for(let k=0;k<2;k++){hand=Math.max(hand,dist(d.w[k],s.w[k]));grip=Math.max(grip,dist(d.p[k],s.p[k]));}
   gearRotation=Math.max(gearRotation,...d.g.slice(0,12).map((x,k)=>Math.abs(x-s.g[k])));
 });
 assert.ok(grip<1e-6 && gearRotation<1e-6 && hand<.31);console.log(`${rows.length} steps, max wrist displacement ${hand.toFixed(4)} m; max club-local palm delta ${grip.toExponential(2)} m; max club basis delta ${gearRotation.toExponential(2)}`);
}

