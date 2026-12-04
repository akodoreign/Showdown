// Skin stations from the registered annotation, original 158 px/m arena projection.
// Default is the installed live checkout. Child comparison removes only the neck
// fit in memory, retaining both approved waist fixes. Node 24+, no sockets/WebGL.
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
registerHooks({resolve(s,c,next){return s==='three'?{url:three,shortCircuit:true}:next(s,c);},load(u,c,next){const r=next(u,c);if(u.startsWith(repo.href+'js/')&&r.source!=null)pins[u.slice(repo.href.length)]=sha(r.source);
 if(process.env.YAS_NECK_ISOLATE==='1' && u===repo.href+'js/anim/yasurugi-chest-cap.js')return {...r,source:String(r.source).replace('    limitNeck();','')};
 if(u===repo.href+'js/anim/native-motion.js' && process.env.YAS_NECK_BEFORE==='1')return {...r,source:String(r.source).replace('if (upperBody) fitYasurugiNeckTracks(clip, record);','')};return r;}});
const T=await import(three),nativeFetch=fetch,Req=Request;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){assert.ok(freemem()>8.4*2**30,'RAM floor');const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return nativeFetch(req);assert.ok(u.href.startsWith(repo.href));try{const b=readFileSync(u);pins[u.href.slice(repo.href.length)]=sha(b);return new Response(b);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const v=()=>new T.Vector3(), noop=new Proxy({},{get:()=>()=>0}),q=(a,p)=>a[Math.floor((a.length-1)*p)],out=process.env.YAS_NECK_OUT;
if(out){const rel=relative(fileURLToPath(repo),resolve(out));assert.ok(isAbsolute(rel)||rel.startsWith('..'+sep),'Evidence must be outside checkout');}
const defs=[BY_ID.yasurugi,BY_ID.sachiko],visuals=await loadFighters(defs),rows=[];
// Depth-tested material samples registered to the user's +1 panel, standing sf6.
// At rows 41,44,...77, follow visible tissue adjoining the mark, not red pixels
// in the background. Middle landmarks run from nape to anatomical right shoulder.
const stations=[[[6078,6065,6069],0.080643,0.072554],[[5752,5751,5797],0.313846,0.382351],[[6100,6101,6096],0.214501,0.032019],[[6082,6080,6094],0.216324,0.34971],[[6097,6093,6092],0.095931,0.790874],[[8429,8427,8428],0.073028,0.74599],[[8431,8432,8430],0.402056,0.115868],[[8435,8439,8432],0.217724,0.119962],[[8435,8439,8432],0.660486,0.245794],[[2586,2538,2650],0.311581,0.344863],[[7635,7643,7652],0.352549,0.143953],[[2511,2543,2487],0.230066,0.107525],[[1219,1242,1236],0.234667,0.330547]];
function metrics(mesh,f) {
  const bind=mesh.geometry.attributes.position, idx=mesh.geometry.index, tris=[...new Set(stations.slice(4,11).flatMap(a=>a[0]))];
  function pts(rest){return stations.map(([tri,u,w])=>{const p=v();tri.forEach((id,k)=>{const at=rest?v().fromBufferAttribute(bind,id):mesh.getVertexPosition(id,v()).applyMatrix4(mesh.matrixWorld);p.addScaledVector(at,[u,w,1-u-w][k]);});return p;});}
  const base=pts(true),length=(p,lo,hi,screen)=>{let sum=0;for(let i=lo+1;i<=hi;i++){const d=p[i].clone().sub(p[i-1]);if(screen)d.z=0;sum+=d.length();}return sum;};
  const restLength=length(base,4,9,false),edges=[];for(const k of tris)for(let j=0;j<idx.count;j+=3){const ids=[idx.getX(j),idx.getX(j+1),idx.getX(j+2)];if(!ids.includes(k))continue;for(const n of ids){if(k>=n)continue;if(!edges.some(e=>e[0]===k&&e[1]===n))edges.push([k,n,v().fromBufferAttribute(bind,k).distanceTo(v().fromBufferAttribute(bind,n))]);}}
  return ()=>{const p=pts(false),ratio=edges.map(([a,b,d])=>mesh.getVertexPosition(a,v()).applyMatrix4(mesh.matrixWorld).distanceTo(mesh.getVertexPosition(b,v()).applyMatrix4(mesh.matrixWorld))/d).filter(Number.isFinite).sort((a,b)=>a-b);
    return {core:length(p,4,9,false)/restLength,corePx:158*length(p,4,9,true),allPx:158*length(p,0,12,true),p90:q(ratio,.90),max:ratio.at(-1),points:p.map(o=>[120+(o.x-f.x)*158,314-o.y*158,o.z-f.z])};};
}
for (const face of [1,-1]) {
  const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
  const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},rounds:1,timer:0},
    {visuals,input,scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:noop,hud:noop,fx:noop});
  try {
    for(let i=0;i<5;i++)await new Promise(setImmediate);
    m.phase='fight';m.pf=100;m.f.forEach(f=>f.toNeutral());
    const [a,b]=m.f,vis=m.sprites[0],model=vis.model,mesh=model.getObjectByName('Body_Base');
    const bones=mesh.skeleton.bones,metric=metrics(mesh,a),other=m.sprites[1].model.getObjectByName('Body_Base');
    const gear=['Held_Katana','Hip_Saya'].map(n=>model.getObjectByName(n));
    const localHash=group=>sha(JSON.stringify(group.map(b=>b.matrix.toArray())));
    const worldHash=group=>sha(JSON.stringify(group.map(b=>b.matrixWorld.toArray())));
    const place=d=>{a.x=-face*d;b.x=face*d;a.facing=face;b.facing=-face;};place(.39);m.render();
    const snapshots=new Set();
    function tick(label,k1={},k2={}) {
      input.prev=input.cur;input.cur={1:k1,2:k2};m.step();vis.root.updateMatrixWorld(true);
      m.sprites[1].root.updateMatrixWorld(true);
      const neck=model.getObjectByName('Neck'),head=model.getObjectByName('Head'),chest=model.getObjectByName('Spine2');
      const probe=metric();let isolates;
      if(process.env.YAS_NECK_BEFORE==='1' && label==='standing' && a.state==='hitstun' && a.sf===6){
        const n=neck.quaternion.clone(),h=head.quaternion.clone();isolates={};
        for(const [key,nw,hw] of [['neck',1,0],['head',0,1],['both',1,1]]){
          neck.quaternion.copy(n).slerp(new T.Quaternion(),nw);head.quaternion.copy(h).slerp(new T.Quaternion(),hw);
          vis.root.updateMatrixWorld(true);isolates[key]=metric();
        }
        neck.quaternion.copy(n);head.quaternion.copy(h);vis.root.updateMatrixWorld(true);
      }
      let contour;
      if(label==='standing'&&a.state==='hitstun'&&a.sf===6){
        const A=[],geo=mesh.geometry,id=geo.index,levels=Array.from({length:33},(_,i)=>41.5+i);
        for(let i=0;i<geo.attributes.position.count;i++){const p=mesh.getVertexPosition(i,v()).applyMatrix4(mesh.matrixWorld);A.push([120+face*(p.x-a.x)*158,314-p.y*158]);}
        const left=levels.map(()=>Infinity);
        for(let i=0;i<id.count;i+=3)for(let k=0;k<3;k++){
          let [x,y]=A[id.getX(i+k)],[x2,y2]=A[id.getX(i+(k+1)%3)];if(y>y2){[x,x2]=[x2,x];[y,y2]=[y2,y];}
          if(y2<=levels[0]||y>levels.at(-1)||y===y2)continue;
          for(let a=0;a<levels.length;a++){const h=levels[a];if(h>=y&&h<y2)left[a]=Math.min(left[a],x+(x2-x)*(h-y)/(y2-y));}
        }
        assert.ok(left.every(Number.isFinite));contour=left;
      }
      rows.push({contour,isolates, neck:neck.quaternion.toArray(),head:head.quaternion.toArray(),skull:head.getWorldQuaternion(new T.Quaternion()).toArray(),face,label,state:a.state,sf:a.sf,mf:a.mf,pf:m.pf,role:a.visualHitRole,other:b.move?.name,probe,
        quat:['Spine','Spine1','Spine2'].map(n=>model.getObjectByName(n).quaternion.toArray()),
        wrists:['Left','Right'].map(side=>model.getObjectByName(side+'Hand').getWorldPosition(v()).toArray()),
        joints:worldHash(bones),otherJoints:worldHash(other.skeleton.bones),otherCore:worldHash(other.skeleton.bones.filter(b=>!/Arm|Hand|Shoulder/.test(b.name))),
        protectedWorld:worldHash(bones.filter(b=>!['Neck','Head'].includes(b.name))), shoulders:['RightShoulder','LeftShoulder'].map(n=>model.getObjectByName(n).getWorldPosition(v()).toArray()),
        feet:worldHash(bones.filter(b=>/UpLeg|Leg|Foot|Toe|Hips/.test(b.name))),
        gear:gear.map(o=>o.matrixWorld.toArray()),visible:gear.map(o=>o.visible),
        combat:sha(JSON.stringify([m.hitstop,m.pf,...m.f.map(f=>[f.state,f.sf,f.mf,f.hp,f.stun,f.x,f.y,f.z,f.facing,f.hurtbox(),f.isActive()?f.hitbox():null])]))});
      const shot=label==='standing'&&a.state==='hitstun'?'hit'+a.sf:null;
      if(out && shot && !snapshots.has(shot)) {
        snapshots.add(shot);
        // World-relative coordinates at one common scale, not a reconstructed pose.
        const vertices=new Float32Array(3*mesh.geometry.attributes.position.count),at=v();
        for(let i=0;i<vertices.length/3;i++){mesh.getVertexPosition(i,at).applyMatrix4(mesh.matrixWorld);at.x-=a.x;at.z-=a.z;at.toArray(vertices,3*i);}
        writeFileSync(join(out,`${shot}-${face}.f32`),Buffer.from(vertices.buffer));
      }
    }
    for(let i=0;i<24;i++)tick('idle');
    for(const [label,keys] of [['standing',{B:true}],['side',{C:true}],['low',{down:true,B:true}]]) {
      place(.39);tick(label,{},keys);for(let i=0;i<75;i++)tick(label);
    }
    place(2.2);
    for(const [label,keys] of [['crouch',{down:true}],['walk',{[face>0?'right':'left']:true}],['own-heavy',{C:true}],['kick',{D:true}]]) {
      const hold=label==='crouch'||label==='walk';tick(label,keys);for(let i=0;i<(hold?8:60);i++)tick(label,hold?keys:{});
    }
  } finally {m.dispose();}
}
visuals.dispose();if(out)writeFileSync(join(out,'trace.json'),JSON.stringify({pins,rows}));
const before=process.env.YAS_NECK_BEFORE==='1', child=process.env.YAS_NECK_CHILD==='1';
const norm=r=>({key:[r.face,r.label,r.state,r.sf,r.pf],ctrl:sha(JSON.stringify([r.protectedWorld,r.otherJoints,r.gear,r.visible,r.combat,r.wrists])),joints:r.joints,contour:r.contour,corePx:r.probe.corePx,allPx:r.probe.allPx,skull:r.skull});
assert.equal(pins['art/True3d/yasurugi/yasurugi_base.glb'],'2a8d062e2fd43479be4e323cc14c479076e9fe8faa84b1858ae5139aa3d48faf');
if(child){console.log(JSON.stringify(rows.map(norm)));}else{
  const failures=[];
  for(const face of [1,-1]){
    const rr=rows.filter(r=>r.face===face&&r.label==='standing'&&r.state==='hitstun');
    const r=rr.find(r=>r.sf===6),peak=Math.max(...rr.map(s=>s.probe.corePx));
    assert.ok(r&&new Set(rr.map(r=>r.sf)).size===18,'standing-hit replay coverage');
    console.log(`facing ${face} sf6: marked section ${r.probe.corePx.toFixed(2)} px, full arc ${r.probe.allPx.toFixed(2)} px, surface ratio ${r.probe.core.toFixed(3)}, adjacent edge p90 ${r.probe.p90.toFixed(3)}; whole hit peak ${peak.toFixed(2)} px`);
    if(!(peak<21 && r.probe.allPx<43 && r.probe.p90<1.32 && r.probe.core>.80))failures.push(face);
  }
  assert.deepEqual(failures,[],'marked nape-to-shoulder silhouette stays long');
  // The installed capped assembly must still pass the registered nape gates
  // above. Test the earlier donor edit independently, so its stock red still
  // measures that edit instead of the later Match constraint masking it.
  if(!process.env.YAS_NECK_ISOLATE&&!before){const d=spawnSync(process.execPath,[fileURLToPath(import.meta.url)],{stdio:'inherit',env:{...process.env,YAS_NECK_ISOLATE:'1',YAS_NECK_OUT:''}});assert.equal(d.status,0);process.exit(0);}
  const cmp=spawnSync(process.execPath,[fileURLToPath(import.meta.url)],{encoding:'utf8',maxBuffer:4*1024*1024,env:{...process.env,YAS_NECK_OUT:'',YAS_NECK_BEFORE:'1',YAS_NECK_CHILD:'1'}});
  assert.equal(cmp.status,0,cmp.stderr);const ref=JSON.parse(cmp.stdout);assert.equal(rows.length,ref.length);
  let affected=0,headChange=0;const rot=q=>new T.Quaternion().fromArray(q).normalize();
  for(let i=0;i<rows.length;i++){
    const r=rows[i],live=norm(r),old=ref[i];assert.deepEqual(live.key,old.key);assert.equal(live.ctrl,old.ctrl,'non-neck joint, weapon, opponent or combat changed');
    if(r.state!=='hitstun'||r.label!=='standing'||r.sf<2||r.sf>11){assert.equal(live.joints,old.joints,'unrelated pose changed');continue;}
    if(live.joints!==old.joints)affected++;
    headChange=Math.max(headChange,T.MathUtils.radToDeg(rot(live.skull).angleTo(rot(old.skull))));
    if(r.sf===6){const shifts=old.contour.map((x,j)=>x-live.contour[j]);const peak=Math.max(...shifts),mean=shifts.reduce((a,b)=>a+b,0)/shifts.length;
      console.log(`facing ${r.face}: exterior silhouette moved ${peak.toFixed(2)} px toward the shoulder at peak, mean ${mean.toFixed(2)} px over 33 registered scanlines`);
      assert.ok(peak>6 && mean>2,'visible contour failed to move toward the shoulder');assert.ok(old.corePx>26&&old.allPx>49,'lost registered stock');assert.ok(old.corePx-live.corePx>6&&old.allPx-live.allPx>8);}
  }
  assert.equal(affected,20);assert.ok(headChange<13,'removed the donor head recoil');
  console.log(`${rows.length} matched CPU steps; ${affected} changed standing-hit samples across both facings. Other joint/weapon/combat controls exact; maximum skull reorientation ${headChange.toFixed(2)} degrees.`);
}
