// Fit weights in mesh space, with the same body measurements shared by every outfit.
import * as THREE from 'three';
import { mergeGeometries } from '../vendor/jsm/utils/BufferGeometryUtils.js';
import { weld, neighbours, smoothWeights, PointGrid, weldedNormals } from './fit/mesh-graph.js';

const clamp = THREE.MathUtils.clamp;
const smooth = (x, a, b) => THREE.MathUtils.smoothstep(x,a,b);
const bodyNames = ['pelvis','spine','chest','neck','head',
  'upperArmR','forearmR','handR','gripR','upperArmL','forearmL','handL','gripL',
  'thighR','shinR','footR','thighL','shinL','footL'];
// Cloth bones driven from the legs every frame: skirt panels (front / back, per side and centre) swing from the hips
// with the leg that pushes them, their hems hang back toward the vertical below the knee, and the armour skirt plates
// hinge from their top edge.
const clothNames = ['skirtFR','skirtFL','skirtBR','skirtBL','skirtFC','skirtBC','hemFR','hemFL','hemBR','hemBL','hemFC','hemBC','kusaFR','kusaFL','kusaBR','kusaBL'];
// Body skinning repair (arm surfaces found from the arm joints, smoothed weights, fused rest-pose contacts cut). The
// rest shape of the body and the whole head/neck are untouched; false restores the old per-vertex body weights.
const BODY_REWEIGHT = true;
const _qa = new THREE.Quaternion(), _qb = new THREE.Quaternion(), _va = new THREE.Vector3();
const AX = new THREE.Vector3(1,0,0), AZ = new THREE.Vector3(0,0,1);

const segment = (a,b) => {
  const d = b.clone().sub(a);
  const inv = 1 / d.lengthSq();
  return (x,y,z) => ((x-a.x)*d.x+(y-a.y)*d.y+(z-a.z)*d.z)*inv;
};

export class LiveSkin {
  constructor(rig, model, ribbon=null) {
    this.model = model;
    this.height = rig.height;
    this.rest = Object.fromEntries(Object.entries(rig.joints).map(([name, xyz])=>[name,new THREE.Vector3(...xyz)]));
    this.bones = {};
    this.indices = {};
    this.sections = new Map();
    this.names=[...bodyNames];
    if (ribbon) this.measureRibbon(ribbon);
    for (const name of clothNames) {
      const s=name.slice(-1), hip=s==='C' ? this.rest.thighR.clone().lerp(this.rest.thighL,.5) : this.rest['thigh'+s].clone();
      if (name.startsWith('hem')) {
        hip.y=(this.rest.shinR.y+this.rest.shinL.y)/2;
        hip.z+=(name[3]==='F'?.075:-.075)*this.height;
      }
      this.rest[name]=hip;
      this.names.push(name);
    }
    this.bends=[];
    for (const side of ['R','L']) {
      for (const [label,parent,child] of [['shoulder','chest','upperArm'+side],['elbow','upperArm'+side,'forearm'+side],['hip','pelvis','thigh'+side],['knee','thigh'+side,'shin'+side]]) {
        const name=label+'Bend'+side;
        this.rest[name]=this.rest[child].clone();
        this.names.push(name);this.bends.push({name,parent,child});
      }
    }
    for (const [index,name] of this.names.entries()) {
      const bone = new THREE.Bone();
      bone.name=name;
      bone.position.copy(this.rest[name]);
      model.add(bone);
      this.bones[name]=bone;
      this.indices[name]=index;
    }
    model.updateMatrixWorld(true);
    this.skeleton = new THREE.Skeleton(Object.values(this.bones));
    const j = this.rest;
    this.fore = {};
    this.upper = {};
    this.finger = {};
    for (const s of ['R','L']) {
      this.upper[s]=segment(j['upperArm'+s],j['forearm'+s]);
      this.fore[s]=segment(j['forearm'+s],j['hand'+s]);
      this.finger[s]=segment(j['hand'+s],j['grip'+s]);
    }
  }

  measureRibbon(ribbon) {
    ribbon.updateWorldMatrix(true,false);
    const coordinates=ribbon.geometry.getAttribute('position'), samples=[];
    for (let i=0;i<coordinates.count;i++) samples.push(new THREE.Vector3().fromBufferAttribute(coordinates,i).applyMatrix4(ribbon.matrixWorld));
    samples.sort((a,b)=>b.y-a.y);
    for (const [i,ratio] of [0,.33,.67].entries()) {
      const start=Math.round(ratio*(samples.length-18));
      const point=samples.slice(start,start+18).reduce((sum,v)=>sum.add(v),new THREE.Vector3()).multiplyScalar(1/18);
      const name='ribbon'+i;
      this.rest[name]=point;
      this.names.push(name);
    }
  }

  bind(source, receipt = null, mapMaterials = m=>m) {
    source.updateMatrixWorld(true);
    if (receipt) this.hingeWaistPlates(source,receipt);
    const batches = new Map();
    const fitParts=[];
    source.traverse(object => {
      if (!object.isMesh) return;
      const spec = receipt?.parts[object.name];
      const section = spec?.section ?? 'body';
      const material = mapMaterials(object.material, spec);
      const label = section + material.uuid;
      const authored=!receipt && object.userData.showdownBody===1;
      const geometry = object.geometry.clone().applyMatrix4(authored ? object.bindMatrix : object.matrixWorld);
      if (authored) {
        this.importBodyWeights(object,geometry);
        if (object.userData.fitSurface!==false) fitParts.push(geometry);
      } else {
        this.skinGeometry(geometry,object.name,spec);
      }
      if (!batches.has(label)) batches.set(label,{ section, material, geometries:[] });
      batches.get(label).geometries.push(geometry);
    });
    if (fitParts.length) this.cacheAuthoredBody(fitParts);
    for (const {section,material,geometries} of batches.values()) {
      for (const g of geometries) this.supportBends(g);
      let group = this.sections.get(section);
      if (!group) {
        group = new THREE.Group();
        group.name = section;
        this.sections.set(section,group);
        this.model.add(group);
      }
      // Merge surfaces with the same material inside a section, preserving every triangle.
      const merged = geometries.length>1 ? mergeGeometries(geometries) : null;
      if (merged) for (const g of geometries) g.dispose();
      for (const geometry of merged ? [merged] : geometries) {
        const mesh = new THREE.SkinnedMesh(geometry,material);
        mesh.frustumCulled = false;
        group.add(mesh);
        mesh.bind(this.skeleton,new THREE.Matrix4());
      }
    }
  }

  supportBends(geometry) {
    // Two nearly opposed rotations averaged by linear skinning collapse a bent joint.
    // Give their common weight to the halfway rotation, reusing a slot (still four weights).
    const ix=geometry.getAttribute('skinIndex'), wt=geometry.getAttribute('skinWeight');
    const pairs=this.bends.map(({name,parent,child})=>[this.indices[parent],this.indices[child],this.indices[name]]);
    for (let i=0;i<ix.count;i++) {
      const start=i*4;
      for (const [a,b,h] of pairs) {
        let pa=-1,pb=-1;
        for (let k=start;k<start+4;k++) {
          if (wt.array[k]<=0) continue;
          if (ix.array[k]===a) pa=k;
          if (ix.array[k]===b) pb=k;
        }
        if (pa<0 || pb<0) continue;
        const [small,large]=wt.array[pa]<wt.array[pb]?[pa,pb]:[pb,pa];
        wt.array[large]-=wt.array[small];
        wt.array[small]*=2; ix.array[small]=h;
      }
    }
  }

  driveBends() {
    for (const {name,parent,child} of this.bends) {
      const helper=this.bones[name], a=this.bones[parent], b=this.bones[child];
      helper.position.copy(this.rest[child]).sub(this.rest[parent]).applyQuaternion(a.quaternion).add(a.position).lerp(b.position,.5);
      helper.quaternion.copy(a.quaternion).slerp(b.quaternion,.5);
    }
  }

  importBodyWeights(source,geometry) {
    const slots=source.skeleton.bones.map(b=>this.indices[b.name]);
    if (slots.some(b=>b===undefined)) throw Error('Unknown combat-body joint on '+source.name);
    const sourceSlots=geometry.getAttribute('skinIndex');
    const indices=new Uint16Array(sourceSlots.count*4);
    for (let i=0;i<sourceSlots.count;i++) for (let k=0;k<4;k++) {
      indices[i*4+k]=slots[sourceSlots.getComponent(i,k)];
    }
    geometry.setAttribute('skinIndex',new THREE.Uint16BufferAttribute(indices,4));
  }

  cacheAuthoredBody(parts) {
    // The equipment fitter samples all skin/wrap seams in the same authored bind space,
    // not the last material that happened to be traversed. Loose locks aren't body clearance.
    const count=parts.reduce((sum,g)=>sum+g.getAttribute('position').count,0), B=this.names.length;
    const pos=new Float32Array(count*3), normal=new Float32Array(count*3), rows=new Float32Array(count*B);
    const limb=new Uint8Array(count), along=new Float32Array(count).fill(-1), I=this.indices;
    let start=0;
    for (const g of parts) {
      const p=g.getAttribute('position'), n=g.getAttribute('normal'), ixs=g.getAttribute('skinIndex'), wts=g.getAttribute('skinWeight');
      pos.set(p.array,start*3); normal.set(n.array,start*3);
      for (let i=0;i<p.count;i++) {
        const idx=start+i, off=idx*B;
        for (let k=0;k<4;k++) rows[off+ixs.getComponent(i,k)]+=wts.getComponent(i,k);
        for (const [s,arm,leg] of [['R',1,3],['L',2,4]]) {
          if (rows[off+I['upperArm'+s]]+rows[off+I['forearm'+s]]+rows[off+I['hand'+s]]+rows[off+I['grip'+s]]>.5) {
            limb[idx]=arm;
            const a=this.rest['upperArm'+s], b=this.rest['grip'+s];
            along[idx]=((p.getX(i)-a.x)*(b.x-a.x)+(p.getY(i)-a.y)*(b.y-a.y)+(p.getZ(i)-a.z)*(b.z-a.z))/a.distanceToSquared(b);
          } else if (rows[off+I['thigh'+s]]+rows[off+I['shin'+s]]+rows[off+I['foot'+s]]>.5) limb[idx]=leg;
        }
        if (rows[off+I.head]>.5) limb[idx]=5;
      }
      start+=p.count;
    }
    this.bodyFit={pos,normal,rows,limb,along,grid:new PointGrid(pos,.03)};
  }

  // Armour skirt plates hang from the waist: each front/back, left/right group hinges at the top of its first row.
  hingeWaistPlates(source,receipt) {
    const tops={};
    const box=new THREE.Box3();
    source.traverse(object=>{
      const section=receipt.parts[object.name]?.section ?? '';
      if (!object.isMesh || !section.includes('_waist_plate_')) return;
      box.setFromObject(object);
      const key=(section.includes('_rear_')?'B':'F')+(box.min.x+box.max.x<2*this.rest.pelvis.x?'R':'L');
      const t=tops[key] ??= {x:0,z:0,n:0,y:-1e9};
      t.x+=(box.min.x+box.max.x)/2; t.z+=section.includes('_rear_')?box.min.z:box.max.z; t.n++;
      t.y=Math.max(t.y,box.max.y);
    });
    if (!Object.keys(tops).length) return;
    for (const [key,t] of Object.entries(tops)) {
      const name='kusa'+key, x=t.x/t.n, z=t.z/t.n;
      // hinge on the waist line, set in a little from the plate face
      this.rest[name].set(x,t.y,z+(key[0]==='F'?-.035:.035)*this.height);
      this.bones[name].position.copy(this.rest[name]);
    }
    this.model.updateMatrixWorld(true);
    this.skeleton.calculateInverses();
  }

  skinGeometry(geometry,name,spec) {
    const v = geometry.getAttribute('position');
    const B = this.names.length;
    const rows = new Float32Array(v.count*B);
    const j = this.rest, h=this.height;
    const section=spec?.section ?? '';
    const region=spec?.region ?? '';
    const sideName=section.match(/^(left|right)_/);
    const explicit=sideName ? (sideName[1]==='left'?'R':'L') : null;
    const arm = region==='sleeves' || region==='arm_armor' || region==='forearms' ||
      region==='armor' && (section.includes('guard'));
    const legOnly = ['footwear','leggings'].includes(region) || section.endsWith('hakama_leg');
    const lower = region==='hakama' || region==='overrobe' || region==='lower_robe' || region==='front_apron' ||
      section==='lower_robe' || section==='short_over_skirt' || region==='apron';
    const waistTies = region==='ties' && !section.startsWith('miko_chest_red_cord_');
    const rigid = spec?.material==='plate';
    let rigidBone = null;
    if (region==='headpiece' || region==='hat') rigidBone='head';
    else if (region==='stage_prop' && section!=='kagura_silk_ribbon') rigidBone='handR';
    else if (section.includes('_waist_plate_')) {
      geometry.computeBoundingBox();
      const b=geometry.boundingBox;
      rigidBone='kusa'+(section.includes('_rear_')?'B':'F')+(b.min.x+b.max.x<2*j.pelvis.x?'R':'L');
    }
    else if (region==='tail' || region==='satchel' || region==='waist_armor' || region==='obi') rigidBone='pelvis';
    else if (rigid && explicit && (arm || section.includes('arm_plate'))) rigidBone=(section.includes('upper_arm')?'upperArm':'forearm')+explicit;
    else if (rigid && (section.startsWith('chest_plate') || section.startsWith('back_plate'))) rigidBone='chest';
    // the body's arms are found from the surface around the arm joints, not from a fixed distance to the spine
    const armOf = spec || !BODY_REWEIGHT ? null : this.classifyArms(geometry);
    for (let i=0;i<v.count;i++) {
      const x=v.getX(i), y=v.getY(i), z=v.getZ(i);
      const side=explicit ?? (x<j.pelvis.x?'R':'L');
      let values;
      if (rigidBone) values=[[rigidBone,1]];
      else if (section==='kagura_silk_ribbon' && this.rest.ribbon0) {
        const first=smooth(y,this.rest.ribbon1.y,this.rest.ribbon0.y);
        const last=1-smooth(y,this.rest.ribbon2.y,this.rest.ribbon1.y);
        values=[['ribbon0',first],['ribbon1',1-first-last],['ribbon2',last]];
      }
      else if (arm) values=this.armWeights(x,y,z,side,section.includes('forearm'));
      else if (legOnly) values=this.legWeights(x,y,side,false);
      else if (lower) values=this.skirtWeights(x,y,z);
      else if (waistTies) values=[['pelvis',.9],['thigh'+side,.1]];
      else if (armOf && armOf.side[i]) values=this.armWeights(x,y,z,armOf.side[i]===1?'R':'L',false);
      else if (!spec && !armOf && this.biceps(x,y,z,side)) values=this.armWeights(x,y,z,side,false);
      else if (!spec && y<j.pelvis.y+.028*h) values=this.legWeights(x,y,side,false);
      else values=this.torsoWeights(x,y,side,!!spec);
      for (const [bone,w] of values) if (w>0) rows[i*B+this.indices[bone]]+=w;
    }
    if (!spec && BODY_REWEIGHT) this.fitBody(geometry,rows,armOf);
    else if (!spec) this.bodyFit=null;
    else if (!rigidBone && section!=='kagura_silk_ribbon' && !waistTies) {
      const kind = arm ? 'arm' : legOnly ? 'leg' : lower ? 'lower' : 'torso';
      this.fitGarment(geometry,rows,kind,explicit);
    }
    this.writeWeights(geometry,rows);
    geometry.userData.liveBone=rigidBone;
  }

  // the original body arm test, used when BODY_REWEIGHT is off
  biceps(x,y,z,side) {
    const j=this.rest, h=this.height;
    const shoulder=j['upperArm'+side], e=j['forearm'+side], w=j['hand'+side];
    const y0=clamp(y,Math.min(w.y,shoulder.y),shoulder.y);
    const outer=THREE.MathUtils.mapLinear(y0,w.y,shoulder.y,Math.abs(w.x-j.pelvis.x),Math.abs(shoulder.x-j.pelvis.x));
    return Math.abs(x-j.pelvis.x) > Math.max(0.055*h,outer-.043*h) &&
      y < shoulder.y+.026*h && y > w.y-.097*h && Math.abs(z-e.z)<.105*h;
  }

  writeWeights(geometry,rows) {
    const B=this.names.length, n=rows.length/B;
    const indices = new Uint16Array(n*4);
    const weights = new Float32Array(n*4);
    const top=[];
    for (let i=0;i<n;i++) {
      top.length=0;
      for (let b=0;b<B;b++) { const w=rows[i*B+b]; if (w>.00001) top.push([b,w]); }
      top.sort((a,c)=>c[1]-a[1]);
      const valid=top.slice(0,4);
      if (!valid.length) valid.push([this.indices.pelvis,1]);
      const total=valid.reduce((s,item)=>s+item[1],0) || 1;
      for (let k=0;k<valid.length;k++) {
        indices[i*4+k]=valid[k][0];
        weights[i*4+k]=valid[k][1]/total;
      }
    }
    geometry.setAttribute('skinIndex',new THREE.Uint16BufferAttribute(indices,4));
    geometry.setAttribute('skinWeight',new THREE.Float32BufferAttribute(weights,4));
  }

  // Arm surface of the base body: vertices around the shoulder-elbow-wrist-grip chain, inside the arm's own measured
  // radius and facing away from the chain (so the side of the chest that touches the arm stays on the torso).
  classifyArms(geometry) {
    const pos=geometry.getAttribute('position'), a=pos.array, n=pos.count, h=this.height;
    const welded=weld(pos), normal=weldedNormals(geometry,welded);
    const side=new Uint8Array(n), along=new Float32Array(n).fill(-1), score=new Float32Array(n).fill(1e9);
    const BINS=24;
    const seg=new THREE.Vector3(), q=new THREE.Vector3(), c=new THREE.Vector3(), o=new THREE.Vector3();
    for (const [code,s] of [[1,'R'],[2,'L']]) {
      const chain=['upperArm'+s,'forearm'+s,'hand'+s,'grip'+s].map(k=>this.rest[k]);
      const lengths=chain.slice(1).map((p,k)=>p.distanceTo(chain[k])), total=lengths.reduce((x,y)=>x+y,0);
      const dirs=chain.slice(1).map((p,k)=>p.clone().sub(chain[k]));
      const d=new Float32Array(n), u=new Float32Array(n), r=new Float32Array(n*3);
      const radius=Array.from({length:BINS},()=>[]);
      for (let i=0;i<n;i++) {
        q.set(a[i*3],a[i*3+1],a[i*3+2]);
        let best=1e9, bu=0, run=0;
        for (let k=0;k<3;k++) {
          seg.copy(dirs[k]);
          const t=clamp(o.copy(q).sub(chain[k]).dot(seg)/seg.lengthSq(), k===0?-.3:0, k===2?1.6:1);
          c.copy(chain[k]).addScaledVector(seg,t);
          const dist=c.distanceTo(q);
          if (dist<best) { best=dist; bu=(run+t*lengths[k])/total; r[i*3]=q.x-c.x; r[i*3+1]=q.y-c.y; r[i*3+2]=q.z-c.z; }
          run+=lengths[k];
        }
        d[i]=best; u[i]=bu;
        if (bu<0 || bu>1) continue;
        // arm surface faces away from the chain; its distances form one cluster before the gap to the torso
        const facing=(normal[i*3]*r[i*3]+normal[i*3+1]*r[i*3+1]+normal[i*3+2]*r[i*3+2])/(best||1);
        if (facing>.3) radius[Math.min(BINS-1,Math.floor(bu*BINS))].push(best);
      }
      const R=radius.map(list=>{
        if (list.length<6) return null;
        list.sort((x,y)=>x-y);
        let k=0;
        while (k+1<list.length && list[k+1]-list[k]<.012*h) k++;
        return clamp(list[k],.012*h,.075*h);
      });
      for (let b=0;b<BINS;b++) if (R[b]==null) {
        let k=1;
        while (k<BINS && R[b-k]==null && R[b+k]==null) k++;
        R[b]=R[b-k] ?? R[b+k] ?? .03*h;
      }
      for (let i=0;i<n;i++) {
        if (u[i]<-.02 || u[i]>1.6) continue;
        const rad=R[clamp(Math.floor(u[i]*BINS),0,BINS-1)];
        const facing=(normal[i*3]*r[i*3]+normal[i*3+1]*r[i*3+1]+normal[i*3+2]*r[i*3+2])/(d[i]||1);
        const ratio=d[i]/(rad*(u[i]>.85 ? 1.5 : 1.06)+.004);
        if (ratio<1 && facing>-.15 && ratio<score[i]) { score[i]=ratio; side[i]=code; along[i]=u[i]; }
      }
    }
    return {side,along,welded};
  }

  // Body weights are smoothed over the mesh so neighbouring vertices never jump between bones (no needles at the
  // arm and leg seams), then kept as the reference that close garments copy.
  fitBody(geometry,rows,armOf) {
    const B=this.names.length, h=this.height;
    const welded=armOf?.welded ?? weld(geometry.getAttribute('position'));
    // Generated bodies fuse surfaces that touch in the rest pose (fingers to thighs, inner arms to the chest, inner
    // thighs). Those contacts are cut: weights do not flow across them and the fused faces are hidden.
    const a=geometry.getAttribute('position').array, count=a.length/3, crotch=this.rest.pelvis.y-.05*h;
    const part=new Uint8Array(count);
    for (let i=0;i<count;i++) {
      const arm=armOf?.side[i] ?? 0;
      if (arm) part[i]=armOf.along[i]>.3 ? arm : arm+4;          // 1/2 forearm side, 5/6 shoulder side
      else if (a[i*3+1]<crotch) part[i]=a[i*3]<this.rest.pelvis.x ? 3 : 4;
    }
    const apart=(p,q)=>{
      if (p===q) return false;
      if (p===1 || p===2) return q!==p+4;
      if (q===1 || q===2) return p!==q+4;
      return p+q===7 && (p===3 || p===4);
    };
    const wpart=new Uint8Array(welded.count);
    for (let i=0;i<count;i++) wpart[welded.id[i]]=part[i];
    // the head and neck keep their authored weights untouched (face shape is never smoothed)
    const locked=new Uint8Array(welded.count), neckLine=this.rest.neck.y-.03*h;
    for (let i=0;i<count;i++) if (!armOf?.side[i] && a[i*3+1]>neckLine) locked[welded.id[i]]=1;
    const graph=neighbours(geometry,welded);
    // fingertips and other islands cut off from the body go with the arm they touch
    const comp=new Int32Array(welded.count).fill(-1), sizes=[];
    for (let seed=0;seed<welded.count;seed++) {
      if (comp[seed]>=0) continue;
      const c=sizes.length, stack=[seed];
      comp[seed]=c; let size=0;
      while (stack.length) {
        const v=stack.pop(); size++;
        for (let k=graph.start[v];k<graph.start[v+1];k++) {
          const u=graph.list[k];
          if (comp[u]<0 && !apart(wpart[v],wpart[u])) { comp[u]=c; stack.push(u); }
        }
      }
      sizes.push(size);
    }
    const main=sizes.indexOf(Math.max(...sizes)), adopt=new Map();
    for (let v=0;v<welded.count;v++) {
      const c=comp[v];
      if (c===main || sizes[c]>.03*welded.count || wpart[v]===1 || wpart[v]===2) continue;
      for (let k=graph.start[v];k<graph.start[v+1];k++) {
        const q=wpart[graph.list[k]];
        if (q===1 || q===2) adopt.set(c,q);
      }
    }
    for (let i=0;i<count;i++) {
      const s=adopt.get(comp[welded.id[i]]);
      if (!s) continue;
      part[i]=s; wpart[welded.id[i]]=s;
      rows.fill(0,i*B,i*B+B);
      for (const [bone,w] of this.armWeights(a[i*3],a[i*3+1],a[i*3+2],s===1?'R':'L',false)) if (w>0) rows[i*B+this.indices[bone]]+=w;
    }
    smoothWeights(rows,B,welded,graph,4,.5,(p,q)=>!locked[p] && !locked[q] && !apart(wpart[p],wpart[q]));
    if (geometry.index) {
      const ix=geometry.index.array, keep=[];
      for (let t=0;t<ix.length;t+=3) {
        const p0=part[ix[t]], p1=part[ix[t+1]], p2=part[ix[t+2]];
        if (!apart(p0,p1) && !apart(p1,p2) && !apart(p0,p2)) keep.push(ix[t],ix[t+1],ix[t+2]);
      }
      this.hiddenFaces=(ix.length-keep.length)/3;
      geometry.setIndex(keep);
    }
    const pos=geometry.getAttribute('position').array, n=pos.length/3;
    const limb=new Uint8Array(n), I=this.indices;
    for (let i=0;i<n;i++) {
      const o=i*B;
      const armR=rows[o+I.upperArmR]+rows[o+I.forearmR]+rows[o+I.handR]+rows[o+I.gripR];
      const armL=rows[o+I.upperArmL]+rows[o+I.forearmL]+rows[o+I.handL]+rows[o+I.gripL];
      const legR=rows[o+I.thighR]+rows[o+I.shinR]+rows[o+I.footR], legL=rows[o+I.thighL]+rows[o+I.shinL]+rows[o+I.footL];
      // 1/2 arm R/L, 3/4 leg R/L, 5 head, 0 torso
      limb[i]=armR>.5?1:armL>.5?2:legR>.5?3:legL>.5?4:rows[o+I.head]>.5?5:0;
    }
    this.bodyFit={pos:Float32Array.from(pos),rows:Float32Array.from(rows),limb,along:armOf?.along ?? new Float32Array(n).fill(-1),
      grid:new PointGrid(pos,.03),normal:weldedNormals(geometry,welded)};
  }

  // Close garments copy the weights of the body surface under them, so cloth and skin bend together. Sleeves look
  // only at their own arm, footwear and leggings at their own leg, torso pieces only at the torso (within 6 cm).
  // Loose cloth (skirts, hakama, robes) keeps its leg-following weights. Every garment is then smoothed.
  fitGarment(geometry,rows,kind,explicit) {
    const body=this.bodyFit, B=this.names.length;
    const pos=geometry.getAttribute('position').array, n=pos.length/3;
    if (body && kind!=='lower') {
      const want=explicit==='R'?1:explicit==='L'?2:0, limb=body.limb;
      const accept = kind==='arm' ? (v=>want ? limb[v]===want : limb[v]===1 || limb[v]===2)
        : kind==='leg' ? (v=>want ? limb[v]===want+2 : limb[v]===3 || limb[v]===4)
        : (v=>limb[v]===0 || limb[v]===3 || limb[v]===4);
      const far = kind==='torso' ? .06 : .26, near = kind==='torso' ? .02 : .1;
      const I=this.indices;
      for (let i=0;i<n;i++) {
        const x=pos[i*3], y=pos[i*3+1], z=pos[i*3+2];
        const v=body.grid.nearest(x,y,z,far,accept);
        if (v<0) continue;
        const d=Math.hypot(body.pos[v*3]-x,body.pos[v*3+1]-y,body.pos[v*3+2]-z);
        const t=1-smooth(d,near,far);
        for (let b=0;b<B;b++) rows[i*B+b]=rows[i*B+b]*(1-t)+body.rows[v*B+b]*t;
        if (kind==='torso') {
          // collars sit on the neck: they never take the head's turn, and only a little of the neck's
          const o=i*B, neck=rows[o+I.head]+rows[o+I.neck];
          rows[o+I.head]=0; rows[o+I.neck]=neck*.3; rows[o+I.chest]+=neck*.7;
        }
      }
    }
    const welded=weld(geometry.getAttribute('position'));
    const graph=neighbours(geometry,welded);
    smoothWeights(rows,B,welded,graph,kind==='lower'?3:2,.5);
    if (body) this.clearance(geometry,welded,graph);
  }

  // Rest-pose clearance (after the RPG wardrobe's shape_clearance): cloth that the body surface passes through is
  // lifted to 4 mm outside the skin along the body normal, the lift eased over the neighbouring cloth so no dent or
  // ridge forms. Only garment vertices move; hands and the head are never used as the reference surface.
  clearance(geometry,welded,graph) {
    const body=this.bodyFit, pos=geometry.getAttribute('position'), a=pos.array, n=pos.count;
    const C=.004, MAX=.02;
    const accept=v=>body.limb[v]!==5 && !((body.limb[v]===1 || body.limb[v]===2) && body.along[v]>.85);
    let lift=new Float32Array(welded.count*3), any=false;
    const done=new Uint8Array(welded.count);
    for (let i=0;i<n;i++) {
      const w=welded.id[i];
      if (done[w]) continue;
      done[w]=1;
      const x=a[i*3], y=a[i*3+1], z=a[i*3+2];
      const v=body.grid.nearest(x,y,z,.04,accept);
      if (v<0) continue;
      const nx=body.normal[v*3], ny=body.normal[v*3+1], nz=body.normal[v*3+2];
      const d=(x-body.pos[v*3])*nx+(y-body.pos[v*3+1])*ny+(z-body.pos[v*3+2])*nz;
      if (d>=C) continue;
      const k=Math.min(MAX,C-d);
      lift[w*3]=nx*k; lift[w*3+1]=ny*k; lift[w*3+2]=nz*k; any=true;
    }
    if (!any) return 0;
    // ease: each pass keeps the larger of a vertex's own lift and half its neighbours' mean lift
    for (let it=0;it<3;it++) {
      const next=lift.slice();
      for (let v=0;v<welded.count;v++) {
        const s=graph.start[v], e=graph.start[v+1];
        if (e===s) continue;
        let mx=0,my=0,mz=0;
        for (let k=s;k<e;k++) { const u=graph.list[k]*3; mx+=lift[u]; my+=lift[u+1]; mz+=lift[u+2]; }
        mx*=.5/(e-s); my*=.5/(e-s); mz*=.5/(e-s);
        if (mx*mx+my*my+mz*mz > lift[v*3]**2+lift[v*3+1]**2+lift[v*3+2]**2) { next[v*3]=mx; next[v*3+1]=my; next[v*3+2]=mz; }
      }
      lift=next;
    }
    let moved=0;
    for (let i=0;i<n;i++) {
      const w=welded.id[i]*3;
      if (!lift[w] && !lift[w+1] && !lift[w+2]) continue;
      a[i*3]+=lift[w]; a[i*3+1]+=lift[w+1]; a[i*3+2]+=lift[w+2]; moved++;
    }
    pos.needsUpdate=true;
    this.lifted=(this.lifted ?? 0)+moved;
    return moved;
  }

  armWeights(x,y,z,side,forearm) {
    const upper=this.upper[side](x,y,z);
    const fore=this.fore[side](x,y,z);
    const finger=this.finger[side](x,y,z);
    const chest=forearm?0:1-smooth(upper,-.22,.29);
    const elbow=forearm?1:smooth(upper,.69,1.27);
    const wrist=forearm ? 0 : smooth(fore,.74,1.20);
    const close=smooth(finger,.72,1.65)*wrist;
    return [['chest',chest*(1-elbow)*(1-wrist)],['upperArm'+side,(1-chest)*(1-elbow)*(1-wrist)],
      ['forearm'+side,elbow*(1-wrist)], ['hand'+side,wrist-close],['grip'+side,close]];
  }

  legWeights(x,y,side,cloth) {
    const pelvis=this.rest.pelvis, knee=this.rest['shin'+side], ankle=this.rest['foot'+side], h=this.height;
    const hip=smooth(y,pelvis.y-.075*h,pelvis.y+.038*h);
    const shin=(1-smooth(y,knee.y-.073*h,knee.y+.060*h))*(1-hip)*(cloth ? .62 : 1);
    const foot=cloth ? 0 : (1-smooth(y,ankle.y-.018*h,ankle.y+.043*h))*shin;
    const thigh=1-hip-shin;
    if (!cloth) return [['pelvis',hip],['thigh'+side,thigh],['shin'+side,shin-foot],['foot'+side,foot]];
    const other=side==='R'?'L':'R';
    const follow=.5+.5*smooth(Math.abs(x-pelvis.x),.015*h,.087*h);
    return [['pelvis',hip],['thigh'+side,thigh*follow],['thigh'+other,thigh*(1-follow)],['shin'+side,shin]];
  }

  // Loose cloth below the waist: the waist band stays on the pelvis, the rest rides the front or back panel bones
  // of its side (blended across the centre line), which swing with the legs.
  skirtWeights(x,y,z) {
    const j=this.rest, h=this.height;
    const hip=smooth(y,j.pelvis.y-.075*h,j.pelvis.y+.038*h), rest=1-hip;
    const front=smooth(z-(j.thighR.z+j.thighL.z)/2,-.035*h,.035*h);
    const side=x<j.pelvis.x?'R':'L';
    // the middle of each panel rides a centre bone that follows the leg pushing furthest, so it never opens a V;
    // below the knee the cloth rides the hanging hem bones
    const outer=smooth(Math.abs(x-j.pelvis.x),.035*h,.1*h);
    const knee=(j.shinR.y+j.shinL.y)/2, hem=1-smooth(y,knee-.05*h,knee+.07*h);
    const out=[['pelvis',hip]];
    for (const [panel,pw] of [['F',front],['B',1-front]]) for (const [part,sw] of [[side,outer],['C',1-outer]]) {
      out.push(['skirt'+panel+part,rest*pw*sw*(1-hem)],['hem'+panel+part,rest*pw*sw*hem]);
    }
    return out;
  }

  torsoWeights(x,y,side,cloth) {
    const j=this.rest, h=this.height;
    const neck=smooth(y,j.neck.y-.025*h,j.neck.y+.023*h);
    const head=cloth?0:smooth(y,j.neck.y+.013*h,j.head.y+.006*h);
    const pelvis=1-smooth(y,j.spine.y-.043*h,j.spine.y+.015*h);
    const chest=smooth(y,j.spine.y-.005*h,j.chest.y-.015*h);
    const shoulder=cloth?smooth(Math.abs(x-j.pelvis.x),.066*h,.15*h)*.31:0;
    const neckInfluence = cloth ? .23 : 1;
    return [['head',head],['neck',neck*(1-head)*neckInfluence],['pelvis',pelvis*(1-neck)],
      ['spine',(1-pelvis)*(1-chest)*(1-neck)],['chest',chest*(1-neck*neckInfluence)*(1-shoulder)],
      ['upperArm'+side,chest*shoulder]];
  }

  apply(pose, factor) {
    for (const name of bodyNames) {
      const bone=this.bones[name], target=pose.bones[name];
      bone.position.lerp(target.pos,factor);
      bone.quaternion.slerp(target.quaternion,factor);
    }
    this.driveBends();
    this.driveCloth();
  }

  // Swing of each thigh in the pelvis frame: forward pitch and sideways roll, in radians.
  // (bone: 'thigh' or 'shin'; the shin is measured from knee to ankle)
  legSwing(s,bone='thigh') {
    const j=this.rest, pelvisQ=this.bones.pelvis.quaternion;
    const r=bone==='shin' ? _va.copy(j['foot'+s]).sub(j['shin'+s]).normalize() : _va.copy(j['shin'+s]).sub(j['thigh'+s]).normalize();
    const pitch0=Math.atan2(r.z,-r.y), roll0=Math.atan2(r.x,-r.y);
    const d=r.applyQuaternion(this.bones[bone+s].quaternion).applyQuaternion(_qa.copy(pelvisQ).invert());
    return [Math.atan2(d.z,Math.max(-d.y,.05))-pitch0, Math.atan2(d.x,Math.max(-d.y,.05))-roll0];
  }

  driveCloth() {
    const b=this.bones, j=this.rest, pelvis=b.pelvis;
    const swing={R:this.legSwing('R'),L:this.legSwing('L')};
    // a trailing calf sweeps the back hem further than its thigh does
    this.calfBack=Math.min(0,this.legSwing('R','shin')[0],this.legSwing('L','shin')[0]);
    for (const s of ['R','L']) {
      const [pitch,roll]=swing[s], [otherPitch]=swing[s==='R'?'L':'R'];
      // a panel is pushed by its own leg and, less, by the other leg; it never swings into the leg it covers
      const forward=Math.max(0,pitch,otherPitch*.55), back=Math.min(0,pitch,otherPitch*.55);
      const lateral=roll*.8;
      for (const [panel,angle] of [['F',forward],['B',back]]) {
        const q=this.swingQ(lateral,angle);
        const skirt=b['skirt'+panel+s], plate=b['kusa'+panel+s];
        skirt.position.copy(b['thigh'+s].position);
        skirt.quaternion.copy(q);
        this.hang(panel+s,lateral,angle);
        plate.position.copy(j['kusa'+panel+s]).sub(j.pelvis).applyQuaternion(pelvis.quaternion).add(pelvis.position);
        plate.quaternion.copy(q);
      }
    }
    const lateral=(swing.R[1]+swing.L[1])*.5*.8;
    for (const [panel,angle] of [['F',Math.max(0,swing.R[0],swing.L[0])],['B',Math.min(0,swing.R[0],swing.L[0])]]) {
      const bone=b['skirt'+panel+'C'];
      bone.position.copy(b.thighR.position).lerp(b.thighL.position,.5);
      bone.quaternion.copy(this.swingQ(lateral,angle));
      this.hang(panel+'C',lateral,angle);
    }
  }

  // hem of a panel: carried by the panel at knee height, hanging back toward the vertical
  hang(key,lateral,angle) {
    const panel=this.bones['skirt'+key], hem=this.bones['hem'+key];
    hem.position.copy(this.rest['hem'+key]).sub(this.rest['skirt'+key]).applyQuaternion(panel.quaternion).add(panel.position);
    const pitch=key[0]==='B' ? Math.min(angle*.65,this.calfBack*.95) : angle*.3;
    hem.quaternion.copy(this.swingQ(lateral*.6,pitch));
  }

  swingQ(lateral,pitch) {
    return new THREE.Quaternion().copy(this.bones.pelvis.quaternion)
      .multiply(_qa.setFromAxisAngle(AZ,lateral)).multiply(_qb.setFromAxisAngle(AX,-pitch));
  }

  transformed(name, restPoint) {
    const bone=this.bones[name];
    return restPoint.clone().sub(this.rest[name]).applyQuaternion(bone.quaternion).add(bone.position);
  }

  waveRibbon(time,strength) {
    if (!this.bones.ribbon0) return;
    const x=new THREE.Vector3(1,0,0);
    const previous=this.bones.handR;
    let position=this.transformed('handR',this.rest.ribbon0);
    let orientation=previous.quaternion.clone();
    for (let i=0;i<3;i++) {
      const name='ribbon'+i,bone=this.bones[name];
      orientation=orientation.clone().multiply(new THREE.Quaternion().setFromAxisAngle(x,Math.sin(time*4.9-i*.9)*(.07+i*.068)*strength));
      bone.position.copy(position);
      bone.quaternion.copy(orientation);
      if (i<2) position=position.clone().add(this.rest['ribbon'+(i+1)].clone().sub(this.rest[name]).applyQuaternion(orientation));
    }
  }

  dispose() {
    for (const section of this.sections.values()) section.traverse(obj=>obj.geometry?.dispose());
    this.skeleton.dispose();
  }
}
