// Tiny native-axis rigs, real Match.render; no assets, GPU, DOM or simulation overrides.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {openSync,readSync,closeSync,readFileSync} from 'node:fs';
import * as T from '../../vendor/three.module.js';
const three=new URL('../../vendor/three.module.js',import.meta.url).href;
registerHooks({resolve:(s,c,next)=>s==='three'?{url:three,shortCircuit:true}:next(s,c)});
const {Match}=await import('../../js/game.js');
const V=()=>new T.Vector3(), Q=()=>new T.Quaternion(), rad=T.MathUtils.degToRad;
test('installed bind rigs agree on anatomical +Z (shoulders, both feet and skull)',()=>{
  const art=new URL('../../art/True3d/',import.meta.url);
  for(const {id,file} of JSON.parse(readFileSync(new URL('roster-receipt.json',art))).fighters){
    // Only the JSON header, not mesh or texture payloads. Compare in bind coordinates.
    const fd=openSync(new URL(file,art),'r');let nodes;
    try{const h=Buffer.alloc(20);readSync(fd,h,0,20,0);const j=Buffer.alloc(h.readUInt32LE(12));
      assert.equal(readSync(fd,j,0,j.length,20),j.length);nodes=JSON.parse(j).nodes;
    }finally{closeSync(fd);}
    const objects=nodes.map(n=>{const o=new T.Object3D();if(n.matrix)o.applyMatrix4(new T.Matrix4().fromArray(n.matrix));
      if(n.translation)o.position.fromArray(n.translation);if(n.rotation)o.quaternion.fromArray(n.rotation);if(n.scale)o.scale.fromArray(n.scale);return o;});
    nodes.forEach((n,i)=>n.children?.forEach(k=>objects[i].add(objects[k])));
    const joint=name=>objects[nodes.findIndex(n=>n.name===name)], pos=n=>joint(n).getWorldPosition(V());
    const left=pos('LeftShoulder').sub(pos('RightShoulder')),up=V().set(0,1,0),anterior=left.cross(up).normalize();
    for(const side of ['Left','Right'])assert.ok(pos(side+'ToeBase').sub(pos(side+'Foot')).dot(anterior)>0,id+' feet');
    const head=joint('Head');head.updateWorldMatrix(true,false);assert.equal(head.parent,joint('Neck'));
    assert.ok(V().set(0,0,1).transformDirection(head.matrixWorld).angleTo(anterior)<rad(4),id+' face');
  }
});
function sprite(id,face){
  const f={def:{id},state:'walk',facing:face,x:-face,y:0,z:0};
  const root=new T.Group(),model=new T.Group();root.add(model);model.rotation.y=Math.PI/2;
  const bone=(name,parent,y)=>{const b=new T.Bone();b.name=name;b.position.y=y;parent.add(b);return b;};
  const hips=bone('Hips',model,.9),chest=bone('Spine2',hips,.5),neck=bone('Neck',chest,.15),head=bone('Head',neck,.12);
  const limbs={};for(const [name,sign] of [['Left',1],['Right',-1]]){
    for(const [kind,y] of [['Hand',-.05],['Foot',-.9]]){const b=bone(name+kind,chest,y);b.position.x=sign*.22;limbs[name+kind]=b;}
  }
  const base=Q();return {f,root,model,chest,neck,head,limbs,base,update(){
    // Intentional partial sampler: it reads the previous base rather than rekeying Neck.
    assert.deepEqual(neck.quaternion.toArray(),base.toArray(),'presentation leaked into next base sample');
    root.position.set(f.x,f.y,f.z);root.scale.x=f.facing;
  }};
}
function fixture(face=1){
  const sprites=[sprite('yasurugi',face),sprite('sachiko',-face)],f=sprites.map(s=>s.f);
  return {sprites,f,phase:'fight',pf:1,freeze:0,time:0,drops:[],camX:0,camDepth:0,camZ:12,
    camera:new T.PerspectiveCamera(),hud:{update(){}},render:Match.prototype.render};
}
function tick(m,n=1){for(let i=0;i<n;i++){m.pf++;m.render();}}
function look(s){s.head.updateWorldMatrix(true,false);return V().set(0,0,1).transformDirection(s.head.matrixWorld);}
for(const face of [1,-1])test(`walk follows a nearer, lower opponent without changing Head or facing (${face})`,()=>{
  const m=fixture(face),[s,d]=m.sprites;d.f.z=.9;d.f.y=-.55;tick(m,30);
  const ray=look(s);assert.ok(ray.z>.10 && ray.y<-.07 && ray.x*face>.85,`walk ray: ${ray.toArray()}`);
  assert.deepEqual(s.head.quaternion.toArray(),[0,0,0,1]);assert.equal(s.root.scale.x,face);assert.equal(s.f.x,-face);
});

test('only a new simulation tick advances the correction, including hitstop jitter',()=>{
  const m=fixture(),[s,d]=m.sprites;d.f.z=1;tick(m,3);
  const held=s.neck.quaternion.toArray();d.f.hitShake=12;m.hitstop=12;
  for(let i=0;i<12;i++){m.time+=1/60;m.hitstop--;m.render();assert.deepEqual(s.neck.quaternion.toArray(),held);}
  tick(m);assert.notDeepEqual(s.neck.quaternion.toArray(),held);
});

test('slot order cannot change either aim, including a moving, rolled base pose',()=>{
  const m=fixture(),swapped=fixture();swapped.sprites.reverse();swapped.f.reverse();
  for(let i=0;i<15;i++){
    for(const q of [m,swapped])for(const s of q.sprites){
      s.f.z=s.f.facing*.12*Math.sin(i*.2);s.f.y=s.f.facing*.2;
      s.chest.rotation.z=.13*Math.cos(i*.17);s.head.rotation.y=.25;
    }
    tick(m);tick(swapped);
    m.sprites.forEach((s,i)=>assert.deepEqual(s.neck.quaternion.toArray(),swapped.sprites[1-i].neck.quaternion.toArray()));
  }
});

test('eligible attacks track more lightly; authored and paired states are exact stock',()=>{
  const m=fixture(),[s,d]=m.sprites;d.f.z=1;tick(m,50);
  const walk=s.neck.quaternion.angleTo(Q());s.f.state='attack';s.f.move={name:'medium'};tick(m,50);
  const attack=s.neck.quaternion.angleTo(Q());assert.ok(attack>walk*.52 && attack<walk, `attack should follow the opponent without steering as hard as walk: ${attack}/${walk}`);
  for(const state of ['idle','crouch','hitstun','blockstun','stunned','knockdown','down','ko','getup','graspHold','grasped','intro','win']){
    s.f.state=state;tick(m);
    if(state==='idle'){const residual=s.neck.quaternion.angleTo(Q());assert.ok(residual>0&&residual<attack,'ease out instead of snapping at the stop');tick(m,16);}
    assert.deepEqual(s.neck.quaternion.toArray(),s.base.toArray(),state);
    s.f.state='walk';tick(m,3);assert.ok(s.neck.quaternion.angleTo(Q())>.02);
  }
  s.f.state='attack';s.f.def.id='sachiko';
  for(const move of [{name:'heavy'},{name:'throw'},{type:'grab'},{super:true}]){
    s.f.move=move;tick(m);assert.deepEqual(s.neck.quaternion.toArray(),s.base.toArray());
    s.f.move={name:'crHeavy'};tick(m,3);assert.ok(s.neck.quaternion.angleTo(Q())>.02);
  }
  for(const prop of [{grasp:{}},{freeze:2},{phase:'ko'},{phase:'intro'}]){
    Object.assign(m,prop);tick(m);assert.deepEqual(s.neck.quaternion.toArray(),s.base.toArray());
    Object.assign(m,{grasp:null,freeze:0,phase:'fight'});tick(m,4);assert.ok(s.neck.quaternion.angleTo(Q())>.02);
  }
});

test('target crosses in depth, passes behind, then is reacquired without a head reversal',()=>{
  const m=fixture(),[s,d]=m.sprites;d.f.z=.9;tick(m,40);const before=look(s);
  d.f.z=-.9;tick(m);assert.ok(look(s).z>0,'do not snap to the opposite lane');tick(m,30);assert.ok(look(s).z<-.13);
  d.f.x=-3;tick(m,40);assert.ok(s.neck.quaternion.angleTo(Q())<.002);assert.ok(look(s).x>.99);
  d.f.x=1;d.f.z=.9;tick(m,40);assert.ok(look(s).distanceTo(before)<.002);
  s.chest.rotation.y=Math.PI;tick(m,40);assert.ok(s.neck.quaternion.angleTo(Q())<.002,'stock back-turned spin');
  s.chest.rotation.y=0;tick(m,40);assert.ok(look(s).distanceTo(before)<.002);
});


for(const face of [1,-1])test(`walking looks toward the opponent; attack banks toward the striking limb without losing aim (${face})`,()=>{
  const m=fixture(face),[s,d]=m.sprites;d.f.z=.9;d.f.y=-.45;tick(m,35);
  const desired=d.neck.getWorldPosition(V()).sub(s.neck.getWorldPosition(V())).normalize();
  assert.ok(look(s).angleTo(desired)<rad(5),'skull still points past a reachable opponent');
  for(const name of ['Left','Right']){
    s.f.state='walk';s.f.move=null;for(const h of Object.values(s.limbs))h.position.z=0;tick(m,20);
    s.f.state='attack';s.f.move={name:'medium',startup:8,active:4,total:26};
    for(let t=0;t<=11;t++){s.f.mf=t;s.limbs[name+'Hand'].position.z=.035*t;tick(m);}
    const tilt=s.neck.quaternion; // native chest-local +X is anatomical left
    const roll=new T.Euler().setFromQuaternion(tilt,'YXZ').z;
    assert.ok(name==='Left'?roll < -rad(1.5):roll>rad(1.5),`${name} strike: ${roll}`);
    assert.ok(look(s).angleTo(desired)<rad(13),'attack lost the eyeline');
    const hold=tilt.clone();m.render();assert.ok(hold.angleTo(s.neck.quaternion)<1e-7);
  }
});
for(const face of [1,-1])test(`standing impact tips the chin up and away, settles before hitstun ends (${face})`,()=>{
  const m=fixture(face),[s]=m.sprites;s.f.def.id='gendo';s.f.state='hitstun';s.f.visualHitRole='side-reaction';
  for(const z of [-.6,.6]){s.f.visualHeadHit={x:s.f.x+face*.20,z:s.f.z+z,heavy:true,ticks:20,kick:false};s.f.sf=0;tick(m);
    const q=s.neck.quaternion.clone();m.render();assert.ok(q.angleTo(s.neck.quaternion)<1e-7);
    s.f.sf=3;tick(m);const ray=look(s);assert.ok(ray.y>.055&&ray.z*z<-.026,`incoming z=${z}: ${ray.toArray()}`);
    s.f.sf=19;tick(m);assert.ok(s.neck.quaternion.angleTo(Q())<1e-7,'head still displaced at recovery');
    s.f.state='blockstun';tick(m);assert.ok(s.neck.quaternion.angleTo(Q())<1e-7);s.f.state='hitstun';
  }
});
test('idle breathing and impact spine bends do not drag the attacking opponent with them',()=>{
  for(const state of ['idle','hitstun']){
    const plain=fixture(),bent=fixture();for(const m of [plain,bent]){
      m.sprites[0].f.state='attack';m.sprites[0].f.move={name:'medium'};
      m.sprites[1].f.state=state;m.sprites[1].f.z=.8;
    }
    bent.sprites[1].chest.rotation.x=.4;
    tick(plain,14);tick(bent,14);
    assert.deepEqual(bent.sprites[0].neck.quaternion.toArray(),plain.sprites[0].neck.quaternion.toArray());
  }
});
