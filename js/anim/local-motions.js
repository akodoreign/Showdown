const library = new URL('./local-motions-pack/', import.meta.url);
import * as THREE from 'three';
import { supportSurface } from './impact-recovery.js';
import { fitChihayaDefeated } from './chihaya-defeated.js';
import { bindNativeMotion } from './native-motion.js';
let manifest, targets;
const records = new Map();

export function localMotions() {
  if (!manifest) manifest = fetch(new URL('manifest.json', library))
    .then(response => response.ok ? response.json() : [])
    .catch(() => []);
  return manifest;
}

export function motionAvailable(entry, fighter) {
  return Object.hasOwn(actorCasting, fighter) && Array.isArray(entry.previewActors)
    && entry.previewActors.includes(fighter)
    && (entry.casting === 'generic' || entry.casting === actorCasting[fighter]);
}

const actorCasting = Object.freeze({
  natsuko: 'female',
  rensei: 'male',
  gendo: 'male',
  shizue: 'female',
  haruki: 'male',
  mitsue: 'female',
  tamotsu: 'male',
  sayo: 'female',
  yosai: 'male',
  sachiko: 'female',
  yasurugi: 'male',
  shogen: 'male',
  akuro: 'male',
  chihaya: 'female',
  katsuo: 'male',
});

export function legacyMotionAvailable(entry, fighter) {
  if (!Object.hasOwn(actorCasting, fighter)) return false;
  const label = [entry.name, entry.group, entry.pack].join(' ').replaceAll('_', ' ');
  // 'Quad' in the legacy bank is not enough to identify the source rig; hold those previews.
  if (/\b(?:quad|quadruped)\b/i.test(label)) return false;
  const female = /\bfemale\b|humanf@/i.test(label);
  const male = /\bmale\b|humanm@/i.test(label);
  return female === male ? !female : actorCasting[fighter] === (female ? 'female' : 'male');
}

export function nativeRecord(entry, fighter) {
  if (!motionAvailable(entry, fighter)) return Promise.reject(new Error('Local clip unavailable for this fighter'));
  const key = entry.folder + '/' + fighter;
  if (!records.has(key)) {
    if(!targets) targets=fetch(new URL('../../art/True3d/roster-receipt.json',import.meta.url))
      .then(response=>response.json()).then(roster=>new Map(roster.fighters.map(f=>[f.id,f.glb_sha256])))
      .catch(error=>{targets=undefined;throw error;});
    const record=fetch(new URL(key + '.json', library)).then(response=>{
      if (!response.ok) throw new Error('Local animation unavailable for ' + fighter);
      return response.json();
    });
    records.set(key,Promise.all([record,targets]).then(([data,hashes])=>{
      if(data.targetSha256!==hashes.get(fighter))throw new Error('Rebuild local motion for updated fighter '+fighter);
      return data;
    }).catch(error=>{records.delete(key);throw error;}));
  }
  // Browsing several hundred clips must not retain the whole library in memory.
  const current=records.get(key);
  records.delete(key);
  records.set(key,current);
  if(records.size>32) records.delete(records.keys().next().value);
  return current;
}

// Root movement belongs to the match. The model keeps its animation's pelvis offsets.
export function nativePose(visual, record, {travel = false, support} = {}) {
  // Round bindings sample in place; the motion browser explicitly requests
  // travel and must continue to audition the untouched native record.
  if (!travel && visual.f?.def?.id==='chihaya') record=fitChihayaDefeated('chihaya',record);
  const binding = bindNativeMotion(visual.model, record, {travel});
  const mesh = visual.model.getObjectByName('Body_Base');
  const skin = mesh.geometry.attributes.skinWeight;
  const joints = mesh.geometry.attributes.skinIndex;
  const points = mesh.geometry.attributes.position;
  const probes = [];
  const floor = mesh.geometry.boundingBox.min.y;
  const feet = new Set(mesh.skeleton.bones.map((bone,i) => /Foot|ToeBase/.test(bone.name) ? i : -1));
  // Use the soles of the individual bind rig to recover floor contact at each pose.
  for (let i=0; i<points.count; i+=5) {
    if (points.getY(i) > floor + .11*record.bindLegLength*binding.scale) continue;
    let footWeight=0;
    for (let j=0;j<4;j++) if (feet.has(joints.getComponent(i,j))) footWeight+=skin.getComponent(i,j);
    if (footWeight>.5) probes.push(i);
  }
  const wholeBody=support? supportSurface(mesh).indices:null;
  const at=new THREE.Vector3();
  return {
    duration:binding.clip.duration,
    sample(t) {
      const {root, model, f}=visual;
      root.position.set(f.x,f.y,f.z??0);
      root.scale.set(f.facing,1,1);
      root.quaternion.identity();
      model.position.set(0,0,0);
      model.rotation.set(0,1.02,0);
      binding.sample(t);
      root.updateMatrixWorld(true);
      const onBody=support==='body' || (support==='ledge-fall' && t>=5.5 && t<=8);
      const contactPoints=onBody?wholeBody:probes;
      if (contactPoints.length) {
        let low=Infinity;
        for (const i of contactPoints) low=Math.min(low,mesh.getVertexPosition(i,at).applyMatrix4(mesh.matrixWorld).y);
        // Ground only clips whose source has a planted foot at the sampled time.
        const index = THREE.MathUtils.clamp(Math.round(t/binding.clip.duration*(record.times.length-1)),0,record.times.length-1);
        const feet=[record.feet.Left,record.feet.Right];
        const raised=feet.some(foot=>foot.elevatedSupport?.[index]);
        if (onBody || (!raised && feet.some(foot=>foot.contact[index]))) root.position.y += f.y-low;
        else root.position.y -= floor;
      } else root.position.y -= floor;
      root.updateMatrixWorld(true);
    },
    dispose:()=>binding.dispose()
  };
}
