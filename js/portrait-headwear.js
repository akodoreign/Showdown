// Sidecars change actor-owned copies only. A recipe must match its outfit and every stored
// primitive's source slot, unscaled positions and topology before any geometry gets touched.
const supported = new Set(['hood','rain_cowl','red-headband','headband','head_scarf','forehead-band','formal-eboshi','ear-cap','straw-kasa','straw-jingasa','woven-straw-hat','hair_ribbon','court_ribbon','ponytail-tie','ponytail_tie','hairpin']);
const signatures=new WeakMap();
async function signature(g){
  if(signatures.has(g))return signatures.get(g);
  const p=g.attributes.position,n=p.count,i=g.index,bytes=new ArrayBuffer(n*12+(i?.count??n)*4),xyz=new Float32Array(bytes,0,n*3),ind=new Uint32Array(bytes,n*12);
  for(let j=0;j<n;j++){xyz[3*j]=p.getX(j);xyz[3*j+1]=p.getY(j);xyz[3*j+2]=p.getZ(j);}for(let j=0;j<ind.length;j++)ind[j]=i?i.getX(j):j;
  const promise=crypto.subtle.digest('SHA-256',bytes).then(b=>Array.from(new Uint8Array(b),v=>v.toString(16).padStart(2,'0')).join(''));signatures.set(g,promise);return promise;
}
function originalSlot(mesh,wardrobe){for(let o=mesh;o;o=o.parent){if(wardrobe){const slot=o.name.split('__')[0];if(wardrobe.row.slots.includes(slot))return slot;}else if(o.userData.donorNode || o.userData.portraitSlot)return o.userData.donorNode || o.userData.name || o.name;}return null;}
export async function loadHeadFit(row,wardrobe,hair){
  if(!hair||!wardrobe||!wardrobe.row.slots.some(s=>supported.has(s)))return null;
  const outfit=wardrobe.row.id,file=`art/True3d/hair/${row.id}/${outfit}.headfit.json`;
  try{const response=await fetch(file);if(!response.ok)return null;const r=await response.json();if(r.bodySHA256!==row.glb_sha256||r.wardrobeSHA256!==wardrobe.row.sha256||r.outfit!==outfit||r.fighter!==row.id)return null;
    const sources=[];for(const [domain,scene] of [['hair',hair],['wear',wardrobe.source]])scene.traverse(m=>{if(!m.isMesh)return;const slot=originalSlot(m,domain==='wear'&&wardrobe);if(domain==='hair'||r.ops.some(o=>o.domain===domain&&o.slot===slot))sources.push({domain,slot,m});});
    await Promise.all(sources.map(async s=>{s.sha=await signature(s.m.geometry);}));
    if(JSON.stringify(sources.filter(s=>s.domain==='hair').map(s=>s.slot+':'+s.sha).sort())!==JSON.stringify(r.hairGuards.map(([a,b])=>a+':'+b).sort()))throw Error('hair signature changed');
    const ops=r.ops.map(o=>{const matches=sources.filter(s=>s.domain===o.domain&&s.slot===o.slot&&s.sha===o.sha);if(matches.length!==1)throw Error(`ambiguous or changed ${o.slot}`);const bytes=o.hidden?null:Uint8Array.from(atob(o.delta),v=>v.charCodeAt(0));if(bytes?.length!==undefined&&bytes.length!==matches[0].m.geometry.attributes.position.count*6)throw Error('invalid delta');return {...o,name:matches[0].m.name,delta:bytes&&new Int16Array(bytes.buffer)};});return {outfit,ops};
  }catch(e){console.warn('Headwear fit skipped: '+file,e);return null;}
}
export function applyHeadFit(hair,wardrobe,fit,scale){
  if(!fit||!wardrobe||!hair)return;const targets=fit.ops.map(o=>o.domain==='hair'?hair.getObjectByName(o.name):wardrobe.children.find(m=>m.userData.wardrobeSlot===o.slot&&m.userData.sourceMesh===o.name));if(targets.some(t=>!t))return;
  fit.ops.forEach((o,i)=>{const m=targets[i];if(o.hidden){m.visible=false;return;}const g=m.geometry,p=g.attributes.position,s=o.unit*(o.domain==='wear'?scale:1);for(let j=0;j<p.count;j++)p.setXYZ(j,p.getX(j)+s*o.delta[3*j],p.getY(j)+s*o.delta[3*j+1],p.getZ(j)+s*o.delta[3*j+2]);p.needsUpdate=true;if(o.underlap?.length)g.setIndex([...g.index.array,...o.underlap]);g.computeVertexNormals();g.computeBoundingBox();g.computeBoundingSphere();});hair.userData.headFit=fit.outfit;hair.userData.appliedCount=fit.ops.length;
}
