// Garment templates stay off-scene. Only their materials, UVs and skinned surfaces are worn.
import * as THREE from 'three';
import { mountBreakwaterWrap } from './breakwater-wrap.js';
const ART = 'art/True3d/', identity = new THREE.Matrix4();
let catalog;
function requireFit(ok, reason) { if (!ok) throw new Error('Wardrobe preview: ' + reason); }

export async function loadPreview(fighter, outfit, getScene) {
  catalog ??= fetch(ART+'wardrobe/catalog.json').then(response => {
    if (!response.ok) throw new Error(`Wardrobe catalog returned ${response.status}`);
    return response.json();
  }).then(data => { requireFit(data.version===1, 'unsupported catalog'); return data.fighters; })
    .catch(e=>{ catalog=undefined; throw e; });
  const row = (await catalog)[fighter]?.find(item => item.id===outfit);
  requireFit(row && row.file===`${ART}wardrobe/${fighter}/${outfit}.glb`, 'unknown package '+outfit);
  return {row, fighter, source:await getScene(row.file.slice(ART.length)), mount};
}

function jointMap(donor, rig, scale, indices) {
  const lookup=donor.bones.map((bone,i)=>{
    const j=indices.get(bone.name);
    requireFit(j!==undefined, 'foreign joint '+bone.name);
    const reference=rig.boneInverses[j].elements;
    requireFit(donor.boneInverses[i].elements.every((value,k)=>
      Math.abs(value*(k>=12 && k<=14 ? scale : 1)-reference[k])<2e-5), 'inverse bind '+bone.name);
    return j;
  });
  requireFit(lookup.length===rig.bones.length && new Set(lookup).size===lookup.length, 'incomplete skin');
  return lookup;
}

// The model is still skinned by the body. Only the named shoulder falls get
// relative, pre-skin bend modes; a Blender cloth modifier is not a glTF feature.
const shoulderFalls = Object.freeze({
  'natsuko/03-breakwater-watch': 'storm_mantle',
  'rensei/02-moonlit-audience': 'shoulder_stole',
  'rensei/03-frost-pass': 'lined_hood',
  'haruki/02-rain-shrine': 'rain_cowl',
  'haruki/03-sun-gate-rite': 'ritual_stole',
  'mitsue/04-rooftop-courier': 'hood',
  'tamotsu/02-caravan-rider': 'shoulder-mantle',
  'sayo/03-mountain-rain': 'rain-cape',
  'yosai/04-mountain-ablution': 'shoulder-towel',
  'shogen/04-new-winter-watch': 'fur-pelerine',
  'akuro/04-new-ash-vigil': 'one-shoulder-mantle',
  'katsuo/04-new-bell-procession': 'mourning-mantle',
});
const fittedSupport = /^(?:torso|top|inner_wrap|sleeve_left|sleeve_right|wrap-underlayer)$/;
const clamp01=x=>Math.max(0,Math.min(1,x));
function fitFall(body,holder,fighter,row) {
  const slot=shoulderFalls[fighter+'/'+row.id];if(!slot)return;
  const isFall=o=>o.userData.wardrobeSlot===slot && o.geometry.userData.nativeRegion==='trunk';
  const panels=holder.children.filter(isFall);if(!panels.length)return;
  const rig=body.skeleton, joint=name=>rig.bones.findIndex(b=>b.name===name);
  const bind=name=>new THREE.Vector3().setFromMatrixPosition(rig.boneInverses[joint(name)].clone().invert());
  const neck=bind('Neck'),left=bind('LeftArm'),right=bind('RightArm');
  body.geometry.computeBoundingBox();const box=body.geometry.boundingBox,h=box.max.y-box.min.y;
  const tol=.006*h,cell=.04*h,unilateral=['one-shoulder-mantle','shoulder-towel'].includes(slot);
  const grid=new Map(),key=(x,y,z)=>`${x},${y},${z}`,voxel=x=>Math.floor(x/cell);
  const surface=[body,...holder.children.filter(o=>fittedSupport.test(o.userData.wardrobeSlot))];
  const low=Math.min(left.y,right.y)-.012*h, high=neck.y+.047*h;
  const loX=unilateral?neck.x+.009*h:right.x-.018*h,hiX=left.x+.018*h;
  const sites=new Map(), points=[], v=new THREE.Vector3();
  // Weld only for the solver domain (UV seams/face and reverse keep original vertices).
  const weld=.00001*h;
  const register=(o,i)=>{v.fromBufferAttribute(o.geometry.attributes.position,i);const k=key(...v.toArray().map(n=>Math.round(n/weld)));let n=sites.get(k);
    if(n===undefined){n=points.length;sites.set(k,n);points.push({v:v.clone(),parent:n,anchor:null,o,i});}return n;};
  function leader(i){while(points[i].parent!==i){i=points[i].parent=points[points[i].parent].parent;}return i;}
  const cuts=panels.map(o=>{const g=o.geometry,p=g.attributes.position,ids=Array.from({length:p.count},(_,i)=>register(o,i));
    const index=g.index;for(let k=0;k<(index?.count??p.count);k+=3){const a=leader(ids[index?index.getX(k):k]);for(let j=1;j<3;j++)points[leader(ids[index?index.getX(k+j):k+j])].parent=a;}return {o,ids};});
  let bottom=Infinity,top=-Infinity;for(const {v:p} of points){bottom=Math.min(bottom,p.y);top=Math.max(top,p.y);}const drop=top-bottom;
  const tmp=new THREE.Vector3();
  // Broad phase in a small bind-space collar box. A pin must be on an actual
  // finite body/bodice/shoulder triangle, not an imaginary horizontal row.
  for(const o of surface){const g=o.geometry,p=g.attributes.position,ix=g.index;
    for(let k=0;k<(ix?.count??p.count);k+=3){const ids=[0,1,2].map(j=>ix?ix.getX(k+j):k+j);
      const ay=p.getY(ids[0]),by=p.getY(ids[1]),cy=p.getY(ids[2]);if(Math.max(ay,by,cy)<low-tol||Math.min(ay,by,cy)>high+tol)continue;
      const tri=new THREE.Triangle(...ids.map(i=>new THREE.Vector3().fromBufferAttribute(p,i))),{a,b,c}=tri;
      const x0=Math.max(loX,Math.min(a.x,b.x,c.x)-tol),x1=Math.min(hiX,Math.max(a.x,b.x,c.x)+tol);
      const z0=Math.max(neck.z-.135*h,Math.min(a.z,b.z,c.z)-tol),z1=Math.min(neck.z+.135*h,Math.max(a.z,b.z,c.z)+tol);
      const candidate={tri,o,ids};
      for(let x=voxel(x0);x<=voxel(x1);x++)for(let y=voxel(Math.max(low,Math.min(ay,by,cy)-tol));y<=voxel(Math.min(high,Math.max(ay,by,cy)+tol));y++)for(let z=voxel(z0);z<=voxel(z1);z++){
        const k=key(x,y,z);if(!grid.has(k))grid.set(k,[]);grid.get(k).push(candidate);}
    }}
  // Reject an apparent seam that separates when either upper arm lifts. Evaluate
  // only transient bind-space coordinates, never pose or rewrite the actor rig.
  const pivots={};for(const side of ['Left','Right'])pivots[side]=[bind(side+'Arm'),bind(side+'Shoulder')];
  const armFor=rig.bones.map(b=>/^(Left|Right)(Shoulder|Arm|ForeArm|Hand)/.exec(b.name));
  const rotated=new WeakMap(),axis=new THREE.Vector3(0,0,1);
  function raised(o,i){let cache=rotated.get(o);if(!cache){cache=new Map();rotated.set(o,cache);}if(cache.has(i))return cache.get(i);
    const {position,skinIndex,skinWeight}=o.geometry.attributes,p=new THREE.Vector3().fromBufferAttribute(position,i),q=new THREE.Vector3(),t=new THREE.Vector3();
    for(let k=0;k<4;k++){const w=skinWeight.getComponent(i,k);if(!w)continue;const arm=armFor[skinIndex.getComponent(i,k)];t.copy(p);
      if(arm){const [a,s]=pivots[arm[1]],sign=arm[1]==='Left'?1:-1;if(arm[2]!=='Shoulder')t.sub(a).applyAxisAngle(axis,sign*1.30).add(a);t.sub(s).applyAxisAngle(axis,sign*.20).add(s);}q.addScaledVector(t,w);}
    cache.set(i,q);return q;}
  const bary=new THREE.Vector3(),sewn=new THREE.Vector3();
  const patches=new Map();for(const [i,q] of points.entries()){const p=q.v;
    if(p.y<Math.max(low,top-drop*.46)||p.y>high||p.x<loX||p.x>hiX||Math.abs(p.z-neck.z)>.135*h)continue;
    let best=tol*tol;for(const t of grid.get(key(voxel(p.x),voxel(p.y),voxel(p.z)))??[]){t.tri.closestPointToPoint(p,tmp);const d=p.distanceToSquared(tmp);if(d<best){t.tri.getBarycoord(tmp,bary);if(!Number.isFinite(bary.x+bary.y+bary.z))continue;
        sewn.set(0,0,0);for(let j=0;j<3;j++)sewn.addScaledVector(raised(t.o,t.ids[j]),bary.getComponent(j));
        if(sewn.distanceTo(raised(q.o,q.i))>tol*1.35)continue;
        best=d;q.anchor=t;q.gap=Math.sqrt(d);q.raisedGap=sewn.distanceTo(raised(q.o,q.i));}}
    if(q.anchor){const r=leader(i);if(!patches.has(r))patches.set(r,[]);patches.get(r).push(q);}}
  const islands=new Set(points.map((_,i)=>leader(i))),anchors=[...patches.values()].flat();
  const badIslands=[...islands].filter(i=>{const a=patches.get(i);return !a||a.length<3||!a.some(q=>q.v.distanceToSquared(a[0].v)>(.012*h)**2);});
  const sideL=anchors.filter(q=>q.v.x>neck.x+.01*h).length,sideR=anchors.filter(q=>q.v.x<neck.x-.01*h).length;
  // These two short wraps are not ponchos. Profile review found a shelf at
  // bind, even though several points touch a shoulder. Re-test the cut itself
  // on every refit; a broad chest gap must not be hidden with a responding hem.
  let shelfGap=0;
  if(slot==='fur-pelerine'||slot==='shoulder-mantle'){
    const pos=body.geometry.attributes.position,stations=[],band=.013*h;
    for(let i=0;i<pos.count;i++){const x=pos.getX(i),y=pos.getY(i);if(Math.abs(x-neck.x)<.075*h&&y>neck.y-.22*h&&y<neck.y)stations.push([x,y,pos.getZ(i)]);}
    for(const {v:p} of points){if(Math.abs(p.x-neck.x)>.055*h||p.y<neck.y-.19*h||p.y>neck.y-.012*h||p.z<=neck.z)continue;
      let z=-Infinity;for(const [x,y,front] of stations)if(Math.abs(p.x-x)<=band && Math.abs(p.y-y)<=band)z=Math.max(z,front);
      if(z>neck.z)shelfGap=Math.max(shelfGap,p.z-z);}
  }
  const heldReason=shelfGap>.06*h?'overprojected front cut at bind':badIslands.length?'unsupported disconnected panel':sideL<3||(!unilateral&&sideR<3)?'missing bearing on occupied shoulder':null;
  const live=[];for(const {o,ids} of cuts){const g=o.geometry,weights=new Float32Array(ids.length),modes=Array.from({length:5},()=>new Float32Array(ids.length*3));
    const reach=Math.min(.18*h,Math.max(.042*h,drop*.46)),amp=Math.min(.026*h,drop*.12);let fixed=0,free=0,held=0;
    for(const [j,i] of ids.entries()){const q=points[i],p=q.v,anchors=patches.get(leader(i));
      // A contact dot is not a sewn support. Never animate a disconnected, floating island.
      if(!anchors||badIslands.includes(leader(i))){held++;continue;}
      let d=Infinity;for(const a of anchors)d=Math.min(d,p.distanceToSquared(a.v));
      const t=clamp01(Math.sqrt(d)/reach), pin=1-t*t*(3-2*t);weights[j]=pin;if(pin===1){fixed++;continue;}if(pin===0)free++;
      const rx=p.x-neck.x,rz=p.z-neck.z,r=Math.hypot(rx,rz)||1,nx=rx/r,nz=rz/r;
      // One-sided support envelope: retain tangential swing, reject inward radial
      // travel toward the trunk. This is NOT moving arm, weapon or self collision.
      const bend=(1-pin)*amp;for(const [k,[x,z]] of [[1,0],[-1,0],[0,1],[0,-1]].entries()){
        const inward=Math.min(0,x*nx+z*nz);modes[k][3*j]=bend*(x-inward*nx);modes[k][3*j+2]=bend*(z-inward*nz);}
      modes[4][3*j]=bend*nx*.55;modes[4][3*j+1]=bend*.45;modes[4][3*j+2]=bend*nz*.55;
    }
    g.setAttribute('Shoulder_Pin',new THREE.BufferAttribute(weights,1));o.userData.shoulderFit={fixed,free,held,heldReason,shelfGap,sideL,sideR,islands:islands.size,badIslands:badIslands.length,
      maxBindGap:anchors.reduce((a,q)=>Math.max(a,q.gap),0),maxRaisedGap:anchors.reduce((a,q)=>Math.max(a,q.raisedGap),0)};
    if(!heldReason && (free||fixed)){g.morphTargetsRelative=true;g.morphAttributes.position=modes.map((a,i)=>{const b=new THREE.BufferAttribute(a,3);b.name='ShoulderFall'+i;return b;});o.updateMorphTargets();live.push(o);}
  }
  if(!live.length)return;
  const bone=rig.bones[joint('Neck')],last=new THREE.Vector3(),now=new THREE.Vector3(),delta=new THREE.Vector3();
  const offset=new THREE.Vector3(),speed=new THREE.Vector3(),inverse=new THREE.Matrix3();let frame,face;
  return f=>{const tick=f.game?.pf??f.sf;if(tick===frame&&face===f.facing)return;
    bone.getWorldPosition(now);body.parent.updateWorldMatrix(true,false);inverse.setFromMatrix4(body.parent.matrixWorld).invert();
    delta.subVectors(now,last).applyMatrix3(inverse).multiplyScalar(1/h);
    if(frame===undefined||face!==f.facing||tick<frame||delta.length()>.18){offset.set(0,0,0);speed.set(0,0,0);}
    else {speed.multiplyScalar(.77).addScaledVector(offset,-.15).addScaledVector(delta,-5.8);offset.add(speed).clampLength(0,1);}
    for(const o of live){const a=o.morphTargetInfluences;a[0]=Math.max(0,offset.x);a[1]=Math.max(0,-offset.x);a[2]=Math.max(0,offset.z);a[3]=Math.max(0,-offset.z);a[4]=Math.abs(offset.y);}
    frame=tick;face=f.facing;last.copy(now);
  };
}

function mount(body, {row,source,fighter}, scale) {
  requireFit(body?.isSkinnedMesh && Number.isFinite(scale) && scale>0, 'invalid native body');
  requireFit(!source.getObjectByName('Body_Base') && !body.parent.getObjectByName('Wardrobe'), 'duplicate body or wardrobe');
  const rig=body.skeleton, indices=new Map(rig.bones.map((b,i)=>[b.name,i])), remaps=new Map();
  requireFit(indices.size===62, 'unexpected native rig');
  const holder=new THREE.Group(), geometries=[];
  holder.name='Wardrobe';holder.userData.outfit=row.id;
  const counts=new Map(row.slots.map(slot=>[slot,0]));
  let releaseWrap;
  const release=()=>{releaseWrap?.();holder.removeFromParent();for(const g of geometries.splice(0)) g.dispose();};
  try {
    source.updateMatrixWorld(true);
    source.traverse(mesh=>{
      if (!mesh.isMesh) return;
      requireFit(mesh.isSkinnedMesh && mesh.matrixWorld.equals(identity) && mesh.bindMatrix.equals(identity), 'transformed or unskinned '+mesh.name);
      // Single primitive: node itself. Multiple primitives: GLTFLoader creates a parent group.
      // Some accessories are several distinct named mesh nodes (eyeglasses__wire-edge, etc.).
      let slot;
      for(let node=mesh;node && !slot;node=node.parent){const key=node.name.split('__')[0];if(counts.has(key)) slot=key;}
      requireFit(slot, 'unregistered slot '+mesh.name);counts.set(slot,counts.get(slot)+1);
      if (!remaps.has(mesh.skeleton)) remaps.set(mesh.skeleton,jointMap(mesh.skeleton,rig,scale,indices));
      const lookup=remaps.get(mesh.skeleton), geo=mesh.geometry.clone();geometries.push(geo);
      geo.scale(scale,scale,scale);
      const {skinIndex:joints,skinWeight:weights,position,uv}=geo.attributes;
      requireFit(joints && weights && position && joints.count===position.count && weights.count===position.count &&
        joints.itemSize===4 && weights.itemSize===4 && mesh.material && (!mesh.material.map || uv), 'incomplete primitive '+mesh.name);
      for(let i=0;i<joints.count;i++){
        let total=0;
        for(let k=0;k<4;k++){
          const j=lookup[joints.getComponent(i,k)], w=weights.getComponent(i,k);
          requireFit(j!==undefined && Number.isFinite(w) && w>=0, 'invalid influence');
          joints.setComponent(i,k,j);total+=w;
        }
        requireFit(Math.abs(total-1)<1e-3, 'invalid weights');
      }
      const piece=new THREE.SkinnedMesh(geo,mesh.material);
      piece.name='Wear_'+mesh.name;piece.userData={wardrobeSlot:slot,sourceMesh:mesh.name};
      piece.bindMode=body.bindMode;piece.bind(rig,body.bindMatrix);piece.frustumCulled=false;
      holder.add(piece);
    });
    for(const [slot,count] of counts) requireFit(count>0 && count===row.primitives[slot], 'incomplete '+slot);
    body.parent.add(holder);releaseWrap=mountBreakwaterWrap(body,holder,fighter,row.id,scale);release.update=fitFall(body,holder,fighter,row);return release;
  } catch(error){release();throw error;}
}
