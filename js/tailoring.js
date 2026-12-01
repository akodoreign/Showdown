// The jacket and sleeve share the armhole seam in rest space. _SEW carries
// the same signed arm influence on *both* pattern edges, including turnovers.
import * as THREE from 'three';
import { PointGrid } from './fit/mesh-graph.js';

const retained=new Set(['headpiece','hat','stage_prop','satchel','tail','apron','front_apron','ties',
  'footwear','forearms','waist_armor','arm_armor','armor','hardware','chest_plate','back_plate']);
const fieldTrim=new Set(['forearms','footwear','satchel']);
export const stages=['intact','torn','shredded','wraps'];

export function accessories(source,fit,field) {
  const copy=source.clone(true);
  const remove=[];
  copy.traverse(o=>{
    if (!o.isMesh) return;
    const region=fit.parts[o.name]?.region;
    if (!(field?fieldTrim:retained).has(region)) remove.push(o);
  });
  for (const o of remove) o.removeFromParent();
  return copy;
}

export function mountPattern(skin,source,remap) {
  const pieces=[];
  source.traverse(o=>{
    if (!o.isMesh) return;
    const geometry=o.geometry.clone(), pos=geometry.getAttribute('position'), sew=geometry.getAttribute('_sew');
    if(o.userData.fit) {
      const {fit,cut,stageCounts}=o.userData;
      skin.skinGeometry(geometry,fit.section,fit);
      skin.supportBends?.(geometry);
      const mesh=new THREE.SkinnedMesh(geometry,remap(o.material,{material:'authored'}));
      mesh.name=o.name;mesh.frustumCulled=false;mesh.userData={fit,cut,stageCounts};
      geometry.setDrawRange(0,stageCounts[0]);mesh.visible=stageCounts[0]>0;skin.model.add(mesh);
      mesh.bind(skin.skeleton,new THREE.Matrix4());pieces.push(mesh);
      return;
    }
    const leg=/^[LR]_(?:pleated_leg|coat_)/.test(o.name), hip=o.name==='hip_yoke';
    const indices=new Uint16Array(pos.count*4), weights=new Float32Array(pos.count*4);
    const row=new Float32Array(skin.names.length);
    for (let i=0;i<pos.count;i++) {
      row.fill(0);
      const x=pos.getX(i), y=pos.getY(i), z=pos.getZ(i), s=sew.getX(i);
      const side=s<0?'R':s>0?'L':x<skin.rest.pelvis.x?'R':'L';
      const add=(pairs,t)=>{for (const [bone,w] of pairs) row[skin.indices[bone]]+=w*t;};
      if (leg || hip) {
        add(skin.legWeights(x,y,side,false),1);
      } else {
        add(skin.torsoWeights(x,y,side,true),1-Math.abs(s));
        if (s) add(skin.armWeights(x,y,z,side,false),Math.abs(s));
      }
      const sorted=[];
      for (let k=0;k<row.length;k++) if (row[k]>0) sorted.push(k);
      sorted.sort((a,b)=>row[b]-row[a]);
      const n=Math.min(4,sorted.length);
      let total=0;
      for (let k=0;k<n;k++) total+=row[sorted[k]];
      for (let k=0;k<n;k++) {indices[i*4+k]=sorted[k]; weights[i*4+k]=row[sorted[k]]/total;}
    }
    geometry.deleteAttribute('_sew');
    geometry.setAttribute('skinIndex',new THREE.Uint16BufferAttribute(indices,4));
    geometry.setAttribute('skinWeight',new THREE.Float32BufferAttribute(weights,4));
    skin.supportBends?.(geometry);
    const mesh=new THREE.SkinnedMesh(geometry,remap(o.material,{material:'tailoring'}));
    mesh.name=o.name;mesh.frustumCulled=false;
    mesh.userData.stageCounts=o.userData.stageCounts;
    geometry.setDrawRange(0,mesh.userData.stageCounts[0]);
    mesh.visible=mesh.userData.stageCounts[0]>0;
    skin.model.add(mesh);
    mesh.bind(skin.skeleton,new THREE.Matrix4());
    pieces.push(mesh);
  });
  return [...pieces,...fitLining(skin,pieces)];
}

// A close-cut lining under the armscye and seat follows the *posed body*,
// not the shell's looser weights. Thus a raised shoulder cannot flash bare
// through the cloth. Its tears are projected from the actual outer pieces.
// No faces on the body are hidden or changed; @base remains the final layer.
function fitLining(skin,pieces) {
  const authored=pieces[0]?.userData.fit;
  const outer=pieces.filter(m=>authored?
    m.userData.cut===0 && /^(jacket|hip_yoke|(?:left|right)_(?:sleeve|leggings))$/.test(m.userData.fit.section):
    /^(crossed_jacket|hip_yoke|[LR]_(?:raglan_sleeve|pleated_leg))$/.test(m.name));
  const pts=[],parts=[],life=[];
  for (const [k,m] of outer.entries()) {
    const g=m.geometry, p=g.attributes.position, ix=g.index.array;
    const stage=new Uint8Array(p.count), cuts=m.userData.stageCounts;
    if(authored){
      for (let s=1;s<=2;s++) {
        const same=pieces.find(other=>other.userData.cut===s && other.userData.fit.section===m.userData.fit.section);
        for(const i of same.geometry.index.array) if(i<p.count)stage[i]=s;
      }
    } else for(let i=ix.length-1;i>=0;i--) stage[ix[i]]=i<cuts[2]?2:i<cuts[1]?1:0;
    for(let i=0;i<p.count;i++){
      pts.push(p.getX(i),p.getY(i),p.getZ(i));parts.push(k);life.push(stage[i]);
    }
  }
  const grid=new PointGrid(pts,.027), h=skin.height, rest=skin.rest;
  const extra=[];
  for(const body of skin.sections.get('body')?.children ?? []) {
    if(body.material.name==='hair')continue;
    const wrap=body.material.name==='wrap';
    const g=body.geometry, {position:p,normal,skinIndex,skinWeight,uv}=g.attributes;
    if(!p || !skinIndex || !skinWeight) continue;
    const map=body.material.map?.image;
    let pixels;
    if(map && uv) {
      const cv=document.createElement('canvas');cv.width=cv.height=128;
      const ctx=cv.getContext('2d',{willReadFrequently:true});ctx.drawImage(map,0,0,128,128);
      pixels=ctx.getImageData(0,0,128,128).data;
    }
    const nearest=new Int32Array(p.count).fill(-1), grouping=outer.map(()=>[[],[],[]]);
    for(let i=0;i<p.count;i++) {
      const x=p.getX(i),y=p.getY(i),z=p.getZ(i);
      if(!wrap && (y<rest.pelvis.y-.151*h || y>rest.neck.y+.003*h)) continue;
      // Hair crossing the collar or back stays outside the garment. Skin,
      // tattoos, and the lighter base wraps retain their original texture below it.
      if(pixels && !wrap) {
        const u=Math.min(127,Math.max(0,Math.floor(uv.getX(i)*128))),v=Math.min(127,Math.max(0,Math.floor(uv.getY(i)*128)));
        const k=(v*128+u)*4;
        if(Math.max(pixels[k],pixels[k+1],pixels[k+2])<66)continue;
      }
      const v=grid.nearest(x,y,z,(wrap ? .13 : .067)*h);
      if(v<0)continue;
      const m=outer[parts[v]];
      if (!wrap && m.name.includes('sleeve')) {
        const side=authored?(m.name.includes('left_')?'R':'L'):m.name[0],along=skin.fore[side](x,y,z);
        const end=m.geometry.boundingBox ?? (m.geometry.computeBoundingBox(),m.geometry.boundingBox);
        if(y<end.min.y+.005*h || along>.85)continue;
      } else if (!wrap && (m.name==='crossed_jacket' || m.userData.fit?.section==='jacket')) {
        const angle=Math.atan2(x-rest.neck.x,z-rest.neck.z);
        if(y>rest.neck.y+.004*h-.044*h*Math.max(0,Math.cos(angle))**3) continue;
      }
      nearest[i]=v;
    }
    const ix=g.index?.array, len=ix?.length ?? p.count;
    for(let k=0;k<len;k+=3) {
      const tri=ix?[ix[k],ix[k+1],ix[k+2]]:[k,k+1,k+2];
      const [a,b,c]=tri.map(i=>nearest[i]);if(a<0 || b<0 || c<0)continue;
      grouping[parts[a]][Math.min(life[a],life[b],life[c])].push(...tri);
    }
    for(const [k,byStage] of grouping.entries()) {
      if(!byStage.some(a=>a.length))continue;
      const idx=[...byStage[2],...byStage[1],...byStage[0]], unique=[...new Set(idx)];
      const dest=new Map(unique.map((n,i)=>[n,i])), geo=new THREE.BufferGeometry();
      const pos=[],norm=[],uvs=[],si=[],sw=[];
      for(const i of unique) {
        const n=normal?new THREE.Vector3().fromBufferAttribute(normal,i):new THREE.Vector3(0,0,1);
        const x=p.getX(i),y=p.getY(i),z=p.getZ(i);
        const allowance=wrap ? .003 : .0018;
        pos.push(x+n.x*allowance,y+n.y*allowance,z+n.z*allowance);
        norm.push(n.x,n.y,n.z); uvs.push((x+z*.5)*7,y*7);
        for(let l=0;l<4;l++){si.push(skinIndex.getComponent(i,l));sw.push(skinWeight.getComponent(i,l));}
      }
      geo.setIndex(idx.map(i=>dest.get(i)));
      geo.setAttribute('position',new THREE.Float32BufferAttribute(pos,3));
      geo.setAttribute('normal',new THREE.Float32BufferAttribute(norm,3));
      geo.setAttribute('uv',new THREE.Float32BufferAttribute(uvs,2));
      geo.setAttribute('skinIndex',new THREE.Uint16BufferAttribute(si,4));
      geo.setAttribute('skinWeight',new THREE.Float32BufferAttribute(sw,4));
      const mesh=new THREE.SkinnedMesh(geo,outer[k].material);mesh.name='lining_'+outer[k].name;
      mesh.frustumCulled=false;mesh.userData.stageCounts=[idx.length,byStage[2].length+byStage[1].length,byStage[2].length];
      skin.model.add(mesh);mesh.bind(skin.skeleton,new THREE.Matrix4());extra.push(mesh);
    }
  }
  return extra;
}

export function dressStage(view,n) {
  view.garmentStage=n;
  for (const mesh of view.pattern) {
    const count=mesh.userData.stageCounts[n] ?? 0;
    mesh.visible=count>0;
    mesh.geometry.setDrawRange(0,count);
  }
  for (const [name,section] of view.skin.sections) {
    if (name==='body' || view.stageProps.includes(section)) continue;
    // Never reattach a plate already broken by the ordinary armor hit effect.
    if (n===3 || (n>=2 && /plate|armor|apron|bonnet|hat|satchel|mantle|headpiece|mask|hood|tail/.test(name))) section.visible=false;
  }
}
