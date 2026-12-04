// Original True3D fighter surfaces, skinned in 3D with socket-mounted weapons.
import * as THREE from 'three';
import { GLTFLoader } from '../vendor/jsm/loaders/GLTFLoader.js';
import { tamotsuScimitarPose } from './anim/tamotsu-scimitar.js';
import { drawingYumi, fitYumiDraw, mountTamotsuEquipment } from './tamotsu-visual.js';
import { LiveSkin } from './live-skin.js';
import { loadHeadFit, applyHeadFit } from './portrait-headwear.js';
import { mountMitsueFlow } from './mitsue-hair-flow.js';
import { mountChihayaPonytail } from './chihaya-ponytail.js';
import { loadPortraitHair, mountPortraitHair, loadSignatureBand } from './portrait-hair.js';
import { loadHairDecal, mountHairDecal } from './decal-v2-hair.js';
import { loadCharacterDecal, mountCharacterDecal } from './decal-v2-character.js';
import { createOutfitDecalCache, loadOutfitDecal, mountOutfitDecal } from './decal-v2-outfits.js';
import { createAccessoryDecalCache, mountAccessoryDecals } from './decal-v2-accessories.js';
import { createWeaponDecalAdapter, disposeWeaponDecals, loadWeaponDecals, selectWeaponDecals } from './decal-v2-weapons.js';
import { enableFighterNoon } from './fighter-noon.js';
import { bindAxillaryFolds } from './axillary-fold.js';
import { mountKatsuoInk } from './katsuo-ink-aura.js';
import { combatScale, standingHeight } from './body-scale.js';
import { samplePose, retarget, weaponRotation, solveArm } from './fighter-pose.js';
import { combatPlayback, loadMotionLibrary } from './anim/humanoid-playback.js';
import { gendoBoGrip } from './anim/gendo-bo-grip.js';
import { loadEmoteTakes, emotePlayback } from './anim/taunt-emotes.js';
import { yosaiHandFit } from './anim/yosai-hand-fit.js';
import { graspPose } from './anim/grasp-pose.js';
import { harukiBoPose } from './anim/haruki-bo.js';
import { natsukoFlourish } from './anim/natsuko-flourish.js';
import { natsukoYariPose } from './anim/natsuko-yari.js';
import { renseiBladeClearance } from './anim/rensei-blade-grip.js';
import { scimitarFreeArm, stowedArm } from './anim/stowed-arm.js';
import { renseiKatanaGrip } from './anim/rensei-katana-grip.js';
import { Animator } from './anim/animator.js';
import { WeaponGuard, MeshGuard } from './anim/weapon-guard.js';

const ART = 'art/True3d/';
const loader = new GLTFLoader();
let manifests;
let installed = new Set();
export const hasFighterModel = id => installed.has(id);
export const liveMode = true;

async function readJSON(path) {
  const result = await fetch(path);
  if (!result.ok) throw new Error(`${path} returned ${result.status}`);
  return result.json();
}

function indices() {
  manifests ??= Promise.all([
    readJSON(ART+'roster-receipt.json'),
    readJSON('js/showdown-rig.json'),
  ]).then(([roster,rig])=>{
    installed = new Set(roster.fighters.map(fighter => fighter.id));
    return {fighters:roster.fighters,rig};
  })
    .catch(error=>{ manifests=null; throw error; });
  return manifests;
}

// A fitted default is equipped through the roster entry. Character select uses the RPG bust.
export const loadWardrobe = () => indices();
// Listing looks is independent of loading fighter manifests and garment geometry.
let catalogRequest, catalogLooks = new Map();
export function loadOutfitCatalog() {
  return catalogRequest ??= readJSON(ART+'wardrobe/catalog.json').then(data => {
    if (data.version !== 1 || !data.fighters) throw new Error('Unsupported wardrobe catalog');
    catalogLooks = new Map(Object.entries(data.fighters).map(([id, rows]) => [id,
      rows.map(({id:costume, name, item_reference}) => ({costume, name, item_reference}))]));
  }).catch(error => { catalogRequest = undefined; throw error; });
}
export const outfitsFor = id => catalogLooks.get(id) ?? [];
export const selectOutfit = (id, costume) => outfitsFor(id).some(o => o.costume === costume) ? costume : 'default';

function disposeSources(scenes) {
  const geometries=new Set(), materials=new Set(), textures=new Set(), images=new Set();
  for (const scene of scenes) scene.traverse(object=>{
    if (!object.isMesh) return;
    geometries.add(object.geometry);
    for (const m of Array.isArray(object.material)?object.material:[object.material]) materials.add(m);
  });
  for (const m of materials) {
    for (const value of Object.values(m)) if (value?.isTexture) textures.add(value);
    m.dispose();
  }
  for (const g of geometries) g.dispose();
  for (const t of textures) { images.add(t.source?.data); t.dispose(); }
  for (const image of images) image?.close?.();
}

// Convert the animator's model-space IK rotations to local rotations on the GLB hierarchy.
// Only the hips translate. Every limb keeps the lengths and offsets of this fighter's bind pose.
function animateBase(fighter, model, root, view) {
  const mapping = {pelvis:'Hips', spine:'Spine', chest:'Spine2', neck:'Neck', head:'Head'};
  for (const [suffix, side] of [['L','Left'], ['R','Right']]) {
    if (model.getObjectByName(side + 'Shoulder')?.isBone) mapping['clavicle' + suffix] = side + 'Shoulder';
    for (const [key, joint] of Object.entries({
      upperArm:'Arm', forearm:'ForeArm', hand:'Hand', grip:'HandMiddle2',
      thigh:'UpLeg', shin:'Leg', foot:'Foot',
    })) mapping[key + suffix] = side + joint;
  }
  const rest = {}, driven = [];
  if (fighter.def.id === 'tamotsu') rest.minElbowAngle = 48;
  model.updateMatrixWorld(true);
  for (const [key, name] of Object.entries(mapping)) {
    const bone = model.getObjectByName(name);
    rest[key] = model.worldToLocal(bone.getWorldPosition(new THREE.Vector3()));
    rest[key].y -= view.floor;
    if (!key.startsWith('grip')) driven.push({key, bone});
  }
  // Use the equipped weapon stance when this rig has an active weapon attachment.
  const stow = view.saya ? nativeSayaFit(view.bindScale,fighter.def.id) : null;
  const animator = new Animator(fighter, {height:view.height, chestY:rest.chest.y, equippedWeapon:view.equippedWeapon ?? 'fists',
    ...(stow && {sheathed:true, hilt:stow.position.clone().add(model.getObjectByName('Hips').position).toArray(),
      // The procedural crouch solves against the floor-relative chest. Keep the fitted draw path separate.
      crouchHilt:stow.position.clone().add(rest.pelvis).toArray(),
      drawDir:new THREE.Vector3(0,-1,0).applyQuaternion(stow.quaternion).toArray(), blade:stow.withdrawal*view.bindScale})});
  // Staff and spear guards keep their own grip spacing throughout the idle cycle.
  const polearm=['bo','yari'].includes(fighter.def.weapon);
  // The local clip pack can be absent. Keep the fallback guard weapon-specific.
  // Tamotsu holds a one-handed blade guard between shots.
  animator.neutralWeapon=fighter.def.id==='tamotsu'?'kodachi':fighter.def.weapon;
  const parentRotation = new THREE.Quaternion();
  const modelRotation = new THREE.Quaternion();
  const at = new THREE.Vector3();
  const fingers = [];
  for (const side of ['Left', 'Right']) {
    const digitBase = digit => model.getObjectByName(side+'Hand'+digit+'1').position;
    const palm = digitBase('Middle').clone().normalize();
    const across = digitBase('Thumb').clone().sub(digitBase('Pinky')).normalize();
    const palmNormal = palm.clone().cross(across).normalize();
    if (palmNormal.z < 0) palmNormal.negate();
    for (const digit of ['Index','Middle','Ring','Pinky','Thumb']) {
      for (let joint = 1; joint <= 3; joint++) {
        const bone = model.getObjectByName(side + 'Hand' + digit + joint);
        const next = model.getObjectByName(side+'Hand'+digit+(joint+1));
        if (!bone || !next) continue;
        const axis = next.position.clone().normalize().cross(digit === 'Thumb' ? palm : palmNormal).normalize();
        fingers.push({bone, axis, curl:digit === 'Thumb' ? .43 : joint === 1 ? .95 : 1.12});
      }
    }
  }
  let grip = 0, gripTick = -1;
  const leftFoot = model.getObjectByName('LeftFoot');
  const rightFoot = model.getObjectByName('RightFoot');
  const hips = model.getObjectByName('Hips');
  const update = () => {
    const bowShot = view.tamotsuKit && drawingYumi(fighter);
    if (view.tamotsuKit) animator.equippedWeapon = bowShot ? 'yumi' : 'kodachi';
    const p = animator.sample(view.bank, view.classes);
    if (bowShot) fitYumiDraw(p,fighter);
    const poleGrip=polearm && fighter.state==='idle' && !fighter.disarmed;
    const anchors=poleGrip?{support_grip:[0,fighter.weapon.grip,0]}:{};
    const pose = retarget(rest, view.height, p, animator.weapon,anchors,!!fighter.def.offhand);
    // Solve in model coordinates before applying facing, which can reflect the actor.
    for (const {key, bone} of driven) {
      if (bone === hips) {
        bone.position.copy(pose.bones.pelvis.pos);
        bone.position.y += view.floor;
      }
      parentRotation.identity();
      for (let parent = bone.parent; parent && parent !== model; parent = parent.parent)
        parentRotation.premultiply(parent.quaternion);
      bone.quaternion.copy(parentRotation.invert()).multiply(pose.bones[key].quaternion);
    }
    const fist = animator.weapon === 'fists';
    const closed = fist && ['idle','walk','crouch','dash','attack','blockstun'].includes(fighter.state);
    if (animator.t !== gripTick) {
      grip += ((closed ? 1 : 0) - grip) * .45;
      gripTick = animator.t;
    }
    for (const {bone, axis, curl} of fingers) bone.quaternion.setFromAxisAngle(axis,grip * curl);
    const fall = THREE.MathUtils.degToRad(p.fall);
    const lie = THREE.MathUtils.smoothstep(-p.fall, 0, 84);
    model.quaternion.setFromAxisAngle(Y, THREE.MathUtils.lerp(1.02, Math.PI / 2, lie) + THREE.MathUtils.degToRad(animator.spin))
      .multiply(modelRotation.setFromAxisAngle(X_AXIS, Math.min(0, fall)))
      .multiply(modelRotation.setFromAxisAngle(Y, LIE_ROLL * lie));
    // Rotate about floor-space origin even though the GLB origin is near its hips.
    model.position.set(0, -view.floor, 0).applyQuaternion(model.quaternion);
    model.position.z *= 1 - lie;
    model.position.x *= 1 - lie;
    root.scale.x = fighter.facing;
    root.rotation.z = -Math.max(0, fall) * fighter.facing;
    root.position.set(fighter.x + fighter.facing * p.px, fighter.y + p.py, fighter.z ?? 0);
    const snap = THREE.MathUtils.smoothstep(Math.abs(p.fall), 25, 70);
    if (snap && fighter.y <= .05) {
      root.updateMatrixWorld(true);
      let low = Infinity;
      for (const [key, radius] of GROUND_RADIUS) {
        if (!mapping[key]) continue;
        const bone = model.getObjectByName(mapping[key]);
        low = Math.min(low, bone.getWorldPosition(at).y - radius * view.height / 1.78);
      }
      root.position.y -= low * snap;
    }
    if (fighter.grounded && !snap) {
      const left = leftFoot.getWorldPosition(at).y - rest.footL.y;
      const right = rightFoot.getWorldPosition(at).y - rest.footR.y;
      root.position.y -= Math.min(left, right);
    }
    root.visible = !fighter.hidden;
  };
  update.bladeDraw = () => {
    if (animator.draw != null) return animator.draw;
    const move=fighter.move;
    if (fighter.state!=='attack' || !move || !animator.drawn(move)) return 0;
    // The directional cuts need the visible edge clear before their loaded pose.
    const drawEnd=move.name==='trackingStrike'?Math.round(move.startup*.45):
          move.name==='risingMid'?Math.round(move.startup*.40):move.startup*.8;
        return THREE.MathUtils.smoothstep(Math.min(fighter.mf/Math.max(1,drawEnd),
      (move.total-fighter.mf)/Math.max(1,move.recovery*.58)),0,1);
  };
  return update;
}

// Place the club along the shaft line shared by the palms. The right hand is
// nearer the head of the club in the two-handed motion captures.
function mountTetsubo(model,source,fighter) {
  const club=source.clone(true);
  club.name='Held_Tetsubo';
  model.add(club);
  const palms=['Left','Right'].map(side=>({
    wrist:model.getObjectByName(side+'Hand'), knuckle:model.getObjectByName(side+'HandMiddle1')
  }));
  // The shaft is narrow enough for an opposed thumb and a partial finger curl.
  const grips=['Left','Right'].map(side=>{
    const root=d=>model.getObjectByName(side+'Hand'+d+'1').position;
    const palm=root('Middle').clone().normalize(), across=root('Thumb').clone().sub(root('Pinky')).normalize();
    const normal=palm.clone().cross(across).normalize();
    if(normal.z<0)normal.negate();
    const links=[];
    for(const digit of ['Index','Middle','Ring','Pinky','Thumb'])for(let joint=1;joint<=3;joint++){
      const bone=model.getObjectByName(side+'Hand'+digit+joint);
      const child=model.getObjectByName(side+'Hand'+digit+(joint+1));
      if(!bone || !child)continue;
      const axis=child.position.clone().normalize().cross(digit==='Thumb'?palm:normal).normalize();
      const bend=digit==='Thumb'?.43:joint===1?.83:1.05;
      links.push({bone,rotation:new THREE.Quaternion().setFromAxisAngle(axis,bend)});
    }
    return links;
  });
  const [left,right]=[new THREE.Vector3(),new THREE.Vector3()];
  const at=new THREE.Vector3(),axis=new THREE.Vector3(),up=new THREE.Vector3(0,1,0);
  const wristRotation=new THREE.Quaternion(),modelRotation=new THREE.Quaternion(),localAxis=new THREE.Vector3(0,1,0);
  const arms=['Left','Right'].map(side=>['Arm','ForeArm','Hand'].map(j=>model.getObjectByName(side+j)));
  const pos=bone=>model.worldToLocal(bone.getWorldPosition(new THREE.Vector3()));
  function rotation(bone){
    const result=new THREE.Quaternion();
    for(let node=bone;node && node!==model;node=node.parent)result.premultiply(node.quaternion);
    return result;
  }
  function aimBone(bone,from,to){
    if(from.lengthSq()<1e-10 || to.lengthSq()<1e-10)return;
    const parent=rotation(bone.parent),swing=new THREE.Quaternion().setFromUnitVectors(from.normalize(),to.normalize());
    bone.quaternion.premultiply(parent.clone().invert().multiply(swing).multiply(parent));
    bone.updateWorldMatrix(false,true);
  }
  function placePalm(index,current,goal){
    const [upper,lower,wrist]=arms[index],a=pos(upper),b=pos(lower),c=pos(wrist),wristRot=rotation(wrist);
    const target=c.clone().add(goal).sub(current),forward=target.sub(a);
    const long=a.distanceTo(b),short=b.distanceTo(c),distance=THREE.MathUtils.clamp(forward.length(),Math.abs(long-short)+.001,long+short-.001);
    forward.normalize();
    const pole=b.clone().sub(a);pole.addScaledVector(forward,-pole.dot(forward)).normalize();
    const along=(long*long-short*short+distance*distance)/(2*distance);
    const elbow=a.clone().addScaledVector(forward,along).addScaledVector(pole,Math.sqrt(Math.max(0,long*long-along*along)));
    const end=a.clone().addScaledVector(forward,distance);
    aimBone(upper,b.clone().sub(a),elbow.sub(a));
    const pivot=pos(lower);
    aimBone(lower,pos(wrist).sub(pivot),end.sub(pivot));
    wrist.quaternion.copy(rotation(lower).invert().multiply(wristRot));
    wrist.updateWorldMatrix(false,true);
  }
  function readPalms(){
    palms.forEach(({wrist,knuckle},i)=>{
      const palm=i?right:left;
      wrist.getWorldPosition(palm).lerp(knuckle.getWorldPosition(at),.72);
      model.worldToLocal(palm);
    });
  }
  function alignSwing(){
    const move=fighter.move,frame=fighter.mf;
    if(fighter.state!=='attack' || !['light','medium','heavy','shards','pincers'].includes(move?.name))return;
    const impact=move.startup+(move.normal || move.name==='pincers'?1:0);
    let weight=THREE.MathUtils.smoothstep(frame,impact*.15,impact)*
      (1-THREE.MathUtils.smoothstep(frame,impact+move.active-1,move.total-1));
    if(move.name==='pincers'){
      const pulse=event=>1-THREE.MathUtils.smoothstep(Math.abs(frame-event),0,5);
      weight=Math.max(pulse(impact),pulse(impact+move.hitInterval));
    }
    if(weight<=0)return;
    const rw=model.localToWorld(right.clone()),lw=model.localToWorld(left.clone());
    const opponent=fighter.game.f.find(f=>f!==fighter);
    if(!opponent)return;
    const chest=fighter.game.sprites?.[opponent.side-1]?.model.getObjectByName('Spine2');
    const inReach=Math.abs(opponent.x-fighter.x)<(move.reach?.[1]??1.6)+.45 &&
      Math.abs(opponent.z-fighter.z)<.50;
    const target=inReach && chest?chest.getWorldPosition(new THREE.Vector3()):
      new THREE.Vector3(fighter.x+fighter.facing*1.2,fighter.y+1.2,fighter.z);
    const center=rw.clone().lerp(lw,.5),gap=THREE.MathUtils.clamp(rw.distanceTo(lw),.13,.22);
    const dir=target.sub(center).normalize();
    if(move.name==='shards'){
      center.y=Math.min(center.y,fighter.y+.94);
      const dy=THREE.MathUtils.clamp((fighter.y+.009-center.y)/(1.19+gap*.5),-.98,-.1);
      dir.set(fighter.facing*Math.sqrt(1-dy*dy),dy,0);
    }
    const rightGoal=model.worldToLocal(center.clone().addScaledVector(dir,gap*.5));
    const leftGoal=model.worldToLocal(center.addScaledVector(dir,-gap*.5));
    placePalm(0,left,left.clone().lerp(leftGoal,weight));
    placePalm(1,right,right.clone().lerp(rightGoal,weight));
    readPalms();
  }
  // Cache the actual weapon surface once. A stud, rim or end cap can touch
  // the floor before the center of the tip reaches it.
  club.updateWorldMatrix(true,true);
  const surface=[],seen=new Set();
  club.traverse(mesh=>{
    if(!mesh.isMesh)return;
    const xyz=mesh.geometry.attributes.position;
    const toClub=club.matrixWorld.clone().invert().multiply(mesh.matrixWorld);
    for(let i=0;i<xyz.count;i++){
      at.fromBufferAttribute(xyz,i).applyMatrix4(toClub);
      const key=[at.x,at.y,at.z].map(v=>Math.round(v*10000)).join(',');
      if(!seen.has(key)){seen.add(key);surface.push(at.x,at.y,at.z);}
    }
  });
  function seatClub(){
    axis.subVectors(right,left).normalize();
    club.quaternion.setFromUnitVectors(up,axis);
    club.position.copy(right).addScaledVector(axis,-.15);
    club.updateMatrixWorld(true);
  }
  return (aim=true)=>{
    club.visible=!fighter.disarmed && fighter.def.weapon==='tetsubo';
    if(!club.visible)return;
    model.updateWorldMatrix(true,true);
    readPalms();
    if(aim)alignSwing();
    // Heavy's handoff pose: lift the grip after contact, without moving the spine.
    if(aim && fighter.state==='attack' && fighter.move?.name==='heavy'){
      const frame=fighter.mf, m=fighter.move;
      const weight=THREE.MathUtils.smoothstep(frame,m.startup+m.active+3,m.total-12)*
        (1-THREE.MathUtils.smoothstep(frame,m.total-7,m.total-1));
      if(weight>0){
        const chest=model.getObjectByName('Spine2').getWorldPosition(new THREE.Vector3());
        const dir=new THREE.Vector3(fighter.facing*.62,.785,0).normalize();
        const center=chest.clone();center.x+=fighter.facing*.34;center.y+=.04;
        const goal=(d)=>model.worldToLocal(center.clone().addScaledVector(dir,d));
        placePalm(0,left,left.clone().lerp(goal(-.095),weight));
        placePalm(1,right,right.clone().lerp(goal(.095),weight));
        readPalms();
      }
    }
    palms[1].wrist.getWorldQuaternion(wristRotation);
    model.getWorldQuaternion(modelRotation);
    wristRotation.premultiply(modelRotation.invert());
    axis.subVectors(right,left);
    const gap=axis.length();
    if(gap>.045 && gap<.49){
      axis.multiplyScalar(1/gap);
      localAxis.copy(axis).applyQuaternion(modelRotation.copy(wristRotation).invert());
    } else axis.copy(localAxis).applyQuaternion(wristRotation);
    for(let i=0;i<grips.length;i++){
      if(i===0 && gap>.41)continue;
      for(const {bone,rotation} of grips[i])bone.quaternion.copy(rotation);
    }
    club.quaternion.setFromUnitVectors(up,axis);
    club.position.copy(right).addScaledVector(axis,-.15);
    club.updateMatrixWorld(true);
    const move=fighter.move;
    if(aim && fighter.state==='attack' && move?.name==='shards' && Math.abs(fighter.mf-move.startup)<=7){
      const m=club.matrixWorld.elements;
      let bottom=Infinity;
      for(let k=0;k<surface.length;k+=3)bottom=Math.min(bottom,m[1]*surface[k]+m[5]*surface[k+1]+m[9]*surface[k+2]+m[13]);
      const floor=fighter.y+Math.max(0,move.startup-fighter.mf)*.028,contact=fighter.mf===move.startup;
      const dy=THREE.MathUtils.clamp(contact?floor-bottom:Math.max(0,floor-bottom),-.08,.12);
      if(Math.abs(dy)>.0005){
        const raise=p=>{const goal=model.localToWorld(p.clone());goal.y+=dy;return model.worldToLocal(goal);};
        placePalm(0,left,raise(left));placePalm(1,right,raise(right));
        readPalms();seatClub();
      }
    }
  };
}

// Mount the fighter's existing blade on the native right-hand rig.
function mountNativeBlade(model, source, fighter, scale, name, sheath, drawAmount) {
  const hand = model.getObjectByName('RightHand');
  const digit = name => model.getObjectByName('RightHand'+name+'1').position;
  const sword = source.clone(true);
  const grip = digit('Thumb').clone().sub(digit('Pinky')).normalize();
  sword.name = name;
  sword.position.copy(digit('Middle')).multiplyScalar(.83);
  sword.quaternion.setFromUnitVectors(new THREE.Vector3(0,1,0),grip);
  sword.scale.setScalar(scale);
  hand.add(sword);
  // These fitted hands are open in bind pose. Wrap their fingers around the existing grip.
  const wrapsBlade=['yasurugi','katsuo','sayo','chihaya','shizue','mitsue','shogen','rensei','tamotsu'].includes(fighter.def.id);
  const gripFingers=[];
  if (wrapsBlade) {
    const palm=digit('Middle').clone().normalize();
    const normal=palm.clone().cross(grip).normalize();
    if (normal.z<0) normal.negate();
    for (const d of ['Thumb','Index','Middle','Ring','Pinky']) {
      for (let i=1;i<=3;i++) {
        const bone=model.getObjectByName('RightHand'+d+i), next=model.getObjectByName('RightHand'+d+(i+1));
        const axis=next.position.clone().normalize().cross(d==='Thumb'?palm:normal).normalize();
        gripFingers.push({bone,axis,angle:d==='Thumb'?.36:i===1?.94:1.02});
      }
    }
  }
  const wrap = amount => {
    for (const {bone,axis,angle} of gripFingers) bone.quaternion.setFromAxisAngle(axis,angle*amount);
  };
  if (!sheath) return () => {
    sword.visible = !fighter.disarmed;
    if (sword.visible) wrap(1);
  };
  const hips=model.getObjectByName('Hips'), saya=sheath.clone(true);
  const fit=nativeSayaFit(scale,fighter.def.id);
  saya.name='Hip_Saya'; saya.position.copy(fit.position); saya.quaternion.copy(fit.quaternion);
  saya.scale.setScalar(scale); hips.add(saya);
  const clearFreeArm = fighter.def.id==='rensei' && name==='Held_Katana' ? renseiBladeClearance(model,fighter,saya) : null;
  const rightGrip = clearFreeArm ? renseiKatanaGrip(sword,gripFingers) : null;
  const held=sword.position.clone(), heldQ=sword.quaternion.clone();
  const seat=new THREE.Matrix4(), local=new THREE.Matrix4(), position=new THREE.Vector3();
  const rotation=new THREE.Quaternion(), relativeScale=new THREE.Vector3();
  const sync = () => {
    rightGrip?.restore();
    clearFreeArm?.();
    sword.visible=!fighter.disarmed;
    if (!sword.visible) return;
    const draw=drawAmount();
    wrap(THREE.MathUtils.smoothstep(draw,.55,1));
    if (draw>=.999) { sword.position.copy(held); sword.quaternion.copy(heldQ); rightGrip?.apply(1); return; }
    // The authored blade and saya share the transform at their seated origin.
    hand.updateWorldMatrix(true,false); saya.updateWorldMatrix(true,false);
    seat.makeTranslation(0,-draw*fit.withdrawal,0);
    local.copy(hand.matrixWorld).invert().multiply(saya.matrixWorld).multiply(seat);
    local.decompose(position,rotation,relativeScale);
    const clear=THREE.MathUtils.smoothstep(draw,.55,1);
    sword.position.copy(position).lerp(held,clear);
    sword.quaternion.copy(rotation).slerp(heldQ,clear);
    rightGrip?.apply(clear);
  };
  if(rightGrip)sync.restoreGrip=rightGrip.restore;
  return sync;
}

function nativeSayaFit(scale,id) {
  if (id==='mitsue') return {
    position:new THREE.Vector3(.225,.035,.074).multiplyScalar(scale),
    quaternion:new THREE.Quaternion().setFromAxisAngle(X_AXIS,-2.10),
    withdrawal:.326, // .377 m tip to .063 m mouth, plus clearance.
  };
  if (id==='chihaya') return {
    position:new THREE.Vector3(.193,.045,.077).multiplyScalar(scale),
    quaternion:new THREE.Quaternion().setFromAxisAngle(X_AXIS,-2.10),
    withdrawal:.495, // .569 m tip to .091 m mouth, plus clearance.
  };
  // Locate the authored saya slightly outside the new left hip, not at the old mesh's belt.
  return {position:(id==='sayo' ? new THREE.Vector3(.181,.045,.100) : new THREE.Vector3(.205,.018,.027)).multiplyScalar(scale),
    quaternion:new THREE.Quaternion().setFromAxisAngle(X_AXIS,-2.10),withdrawal:.849};
}

// Yosai's approved portrait adjustment is a render layer, not a new bind pose.
function yosaiIdlePose(fighter, model, scale, play) {
  const joints = [['Neck',.006,-.5], ['Head',.014,-1.5]].map(([name, distance, degrees]) => ({
    bone:model.getObjectByName(name), distance:distance*scale, pitch:THREE.MathUtils.degToRad(degrees),
    position:new THREE.Vector3(), rotation:new THREE.Quaternion(),
  }));
  const parentSpace = new THREE.Quaternion(), tilt = new THREE.Quaternion(), axis = new THREE.Vector3();
  let posed = false;
  return () => {
    // Restore before playback samples prior poses, so even startup is unchanged.
    if (posed) for (const {bone, position, rotation} of joints) {
      bone.position.copy(position);
      bone.quaternion.copy(rotation);
    }
    play();
    posed = fighter.game?.phase === 'fight' && fighter.state === 'idle' && fighter.grounded && !fighter.hidden;
    if (!posed) return;
    for (const {bone, distance, pitch, position, rotation} of joints) {
      position.copy(bone.position);
      rotation.copy(bone.quaternion);
      parentSpace.identity();
      for (let parent = bone.parent; parent && parent !== model; parent = parent.parent)
        parentSpace.premultiply(parent.quaternion);
      parentSpace.invert();
      // Model axes (+Z forward, +X pitch); the facing reflection is outside the model.
      bone.position.add(axis.set(0,0,distance).applyQuaternion(parentSpace));
      bone.quaternion.premultiply(tilt.setFromAxisAngle(axis.copy(X_AXIS).applyQuaternion(parentSpace),pitch));
    }
  };
}

// These authored GLBs use a palm-centered origin and +Y toward the tip.
function mountNativePalmProp(model, source, side, name, scale) {
  const hand = model.getObjectByName(side+'Hand');
  const digit = name => hand.getObjectByName(side+'Hand'+name+'1').position;
  const prop = source.clone(true);
  prop.name = name;
  prop.position.copy(digit('Middle')).multiplyScalar(.83);
  const across = digit('Thumb').clone().sub(digit('Pinky')).normalize();
  prop.quaternion.setFromUnitVectors(Y, across);
  prop.scale.setScalar(scale);
  hand.add(prop);
  return prop;
}

// Only the bo participates in the existing single-primary drop/pickup flow.
function mountGendoEquipment(visual, scene, [bo, jitte], scale) {
  const {model, f} = visual;
  const staff = mountNativePalmProp(model, bo, 'Right', 'Held_Bo', scale);
  const truncheon = mountNativePalmProp(model, jitte, 'Left', 'Held_Jitte', scale);
  const grip = gendoBoGrip(staff);
  let installed = false;
  visual.syncEquipment = () => {
    staff.visible = truncheon.visible = !f.disarmed;
    if (f.disarmed) grip.restore(); // Release on an equipment-only sync, too.
    if (installed) return;
    // Playback and its equipment hooks are assembled after mounting. On the first
    // sync, surround the finished update so native transitions never sample our pose.
    const nativeUpdate = visual.update;
    visual.update = () => { grip.restore(); nativeUpdate(); grip.apply(); };
    installed = true;
    grip.apply();
  };
  visual.dropped = () => dropNativeWeapon(scene, staff);
}

function dropNativeWeapon(scene, held) {
  const prop = held.clone(true);
  prop.name = held.name.replace('Held_', 'Dropped_');
  prop.visible = true;
  prop.position.set(0, 0, 0);
  prop.quaternion.copy(weaponDropTilt);
  const bounds = new THREE.Box3().setFromObject(prop, true);
  prop.position.x = -(bounds.min.x + bounds.max.x) / 2;
  // Match.render settles native drop holders at .11 m. Seat only the visible mesh.
  prop.position.y = -.11 - bounds.min.y;
  const holder = new THREE.Group();
  holder.add(prop);
  holder.userData.liveWeapon = true;
  scene.add(holder);
  return holder;
}

export function createFighterVisual(fighter, scene, view) {
  if (view.bindPose) {
    const model = view.body.clone(true);
    const skeletons = [];
    let releaseWardrobe, releaseHair, releaseHairDecal, releaseCharacterDecal, outfitDecal, releaseAccessoryDecals;
    const correctiveUpdates = [];
    model.traverse(mesh => {
      if (!mesh.isSkinnedMesh) return;
      const source = mesh.skeleton;
      const bones = source.bones.map(bone => model.getObjectByName(bone.name));
      const skeleton = new THREE.Skeleton(bones, source.boneInverses);
      mesh.bind(skeleton, mesh.bindMatrix);
      const updateFold = bindAxillaryFolds(mesh);
      if (updateFold) correctiveUpdates.push(updateFold);
      skeletons.push(skeleton);
      mesh.frustumCulled = false;
    });
    // Natsuko's stock right-arm guard and her outfit's paired plates occupy the same socket.
    const outfitHasPairedGuards = view.armorBone === 'RightArm' &&
      ['shoulder_guard_left','shoulder_guard_right'].every(slot => view.wardrobe?.row?.slots.includes(slot));
    if (view.rigidArmor && !outfitHasPairedGuards) {
      const socket = model.getObjectByName(view.armorBone);
      if (!socket?.isBone) throw new Error('Missing armor attachment bone ' + view.armorBone);
      const armor = view.rigidArmor.clone(true);
      armor.position.multiplyScalar(view.bindScale);
      armor.scale.multiplyScalar(view.bindScale);
      socket.add(armor);
    }
    const root = new THREE.Group();

    root.add(model);
    scene.add(root);
    const shadow = makeShadow(scene);
    const inkAura = mountKatsuoInk(model,fighter,view.height);
    const visual = {
      f: fighter, root, model,
      update: animateBase(fighter, model, root, view),
      dispose() {
        releaseAccessoryDecals?.();
        outfitDecal?.dispose();
        releaseCharacterDecal?.();
        releaseHairDecal?.();
        releaseHair?.();
        releaseWardrobe?.();
        inkAura?.dispose();
        scene.remove(root,shadow);
        shadow.geometry.dispose(); shadow.material.dispose();
        for (const skeleton of skeletons) skeleton.dispose();
      },
    };
    if(view.tamotsuKit)mountTamotsuEquipment(visual,scene,view,mountNativeBlade,dropNativeWeapon);
    if(view.gendoGear)mountGendoEquipment(visual,scene,view.gendoGear,view.bindScale);
    let staff;
    if(view.harukiBo) {
      staff = mountNativePalmProp(model, view.harukiBo, 'Right', 'Held_Bo', view.bindScale);
      visual.syncEquipment = () => { staff.visible = !fighter.disarmed; };
    }
    if(view.tetsubo)visual.syncEquipment=mountTetsubo(model,view.tetsubo,fighter);
    let yari;
    if(view.yari) {
      yari=view.yari.clone(true);
      yari.name='Held_Yari';
      yari.scale.setScalar(view.bindScale);
      model.add(yari);
    }
    if(view.katana)visual.syncEquipment=mountNativeBlade(model,view.katana,fighter,view.bindScale,'Held_Katana',view.saya,visual.update.bladeDraw);
    if(view.tanto)visual.syncEquipment=mountNativeBlade(model,view.tanto,fighter,view.bindScale,'Held_Tanto',view.saya,visual.update.bladeDraw);
    if(view.shuriken)visual.projectile=kind=>{
      if(kind!=='shuriken')return null;
      const prop=view.shuriken.clone(true);
      prop.name='Thrown_Mitsue_Shuriken';
      prop.scale.multiplyScalar(view.bindScale);
      return prop;
    };
    if(view.kodachi)visual.syncEquipment=mountNativeBlade(model,view.kodachi,fighter,view.bindScale,'Held_Kodachi',view.saya,visual.update.bladeDraw);
    if(view.nodachi)visual.syncEquipment=mountNativeBlade(model,view.nodachi,fighter,view.bindScale,'Held_Nodachi');
    if (!visual.dropped && view.equippedWeapon) {
      const kind = view.equippedWeapon;
      const held = model.getObjectByName('Held_' + kind[0].toUpperCase() + kind.slice(1));
      if (held) visual.dropped = () => dropNativeWeapon(scene, held);
    }
    // Combat playback wraps the equipment callback; retain the native pre-sample restore.
    const restoreRightGrip=visual.syncEquipment?.restoreGrip;
    const combat = combatPlayback(visual, view.motions, visual.update);
    // The spear's stock one-hand carry also poses its *free* arm. Layer that arm
    // after seating the shaft. All other emotes feed the normal equipment solvers.
    const playback = yari ? combat : emotePlayback(visual, view, combat);
    const palmPrimary=view.katana || view.kodachi || view.tanto || view.nodachi || view.gendoGear || view.tamotsuKit;
    const play = palmPrimary ? tamotsuScimitarPose(visual,playback,!!view.tamotsuKit) : staff ? harukiBoPose(model,staff,fighter,playback) :
      yari ? natsukoYariPose(model,yari,fighter,playback) :
      fighter.def.id === 'yosai' ? yosaiIdlePose(fighter, model, view.bindScale, playback) : playback;
    const freeArm=view.tamotsuKit ? scimitarFreeArm(model,fighter,view.height) :
      view.saya && stowedArm(model,fighter,view.height,visual.update.bladeDraw);
    const updatePose=yari ? natsukoFlourish(model,yari,fighter,emotePlayback(visual,view,play)) : play;
    const grasp=graspPose(visual,view);
    const handFit=yosaiHandFit(visual);
    visual.update = () => {
      grasp.restore();
      handFit?.restore();
      restoreRightGrip?.();
      freeArm?.restore();
      updatePose();
      freeArm?.apply();
      handFit?.apply();
      for (const update of correctiveUpdates) update();
      visual.syncEquipment?.();
      grasp.apply();
      if(grasp.active)for(const update of correctiveUpdates)update();
      shadow.position.set(fighter.x,.021,fighter.z ?? 0);
      shadow.scale.setScalar(1 / (1 + Math.max(0,fighter.y) * .3));
      shadow.visible = root.visible;
      releaseWardrobe?.update?.(fighter);
      inkAura?.update();
    };
    if (view.wardrobe) {
      try { releaseWardrobe=view.wardrobe.mount(model.getObjectByName('Body_Base'),view.wardrobe,view.bindScale); }
      catch (error) { visual.dispose(); throw error; }
    }
    releaseHair=mountPortraitHair(model.getObjectByName('Body_Base'),view.portraitHair,view.bindScale,view.signatureBand,model.getObjectByName('Wardrobe'),view.headFit);
    releaseHairDecal=mountHairDecal(model.getObjectByName('PortraitHair'),view.hairDecal);
    applyHeadFit(model.getObjectByName('PortraitHair'),model.getObjectByName('Wardrobe'),view.headFit,view.bindScale);
    releaseCharacterDecal=mountCharacterDecal(model,view.characterDecal,view.bindScale);
    const worn=model.getObjectByName('Wardrobe');
    outfitDecal=mountOutfitDecal(worn,view.outfitDecal,view.bindScale);
    if(fighter.def.id==='mitsue')mountMitsueFlow(visual,view.bindScale);
    if(fighter.def.id==='chihaya')mountChihayaPonytail(visual,view.bindScale);
    enableFighterNoon(root);
    if(view.accessoryDecals?.length)releaseAccessoryDecals=mountAccessoryDecals(worn,view.accessoryDecals,view.bindScale,view.wardrobe.source);
    visual.update();
    return visual;
  }
  const visual = new LiveFighter(fighter, scene, view);
  enableFighterNoon(visual.root);
  return visual;
}

// Scale the bind geometry and skeleton together so motion solvers, equipment
// sockets and sampled soles all use the same arena units.
function sizeBindPose(body, height) {
  const mesh = body.getObjectByName('Body_Base');
  const geometry = mesh.geometry;
  geometry.boundingBox = new THREE.Box3().setFromBufferAttribute(geometry.attributes.position);
  const factor = height / (geometry.boundingBox.max.y - geometry.boundingBox.min.y);
  geometry.scale(factor, factor, factor);
  // Relative morph coordinates are authored in the GLB's original units.
  for (const offsets of geometry.morphAttributes.position ?? []) {
    for (let i = 0; i < offsets.count; i++) {
      offsets.setXYZ(i, offsets.getX(i) * factor, offsets.getY(i) * factor, offsets.getZ(i) * factor);
    }
    offsets.needsUpdate = true;
  }
  geometry.boundingBox.setFromBufferAttribute(geometry.attributes.position);
  for (const bone of mesh.skeleton.bones) bone.position.multiplyScalar(factor);
  body.updateMatrixWorld(true);
  mesh.skeleton.calculateInverses();
  return factor;
}

function nativeDecalChoices(def, side, query) {
  const common=def.decals ?? query.get(`p${side}Decal`) ?? query.get('decal') ?? 'auto';
  const pick=(key,param,automatic)=>{
    if(common==='off'||common===false)return 'off';
    if(common!=='auto'&&common!=='default')return common;
    return def[key] ?? query.get(param) ?? automatic;
  };
  return {
    hair:pick('hairDecal','hairDecal','auto'),
    character:pick('characterDecal','characterDecal','off'),
    outfit:pick('outfitDecal','outfitDecal','auto'),
    accessory:pick('accessoryDecals','accessoryDecal','auto'),
    weapon:pick('weaponDecals','weaponDecal','default'),
  };
}

export async function loadFighters(defs, onProgress) {
  const requests=new Map(), owned=new Set();
  const decalCache={textures:new Map()}, characterCache={textures:new Map()}, decalTextures=new Set();
  const outfitCache=createOutfitDecalCache(), accessoryCache=createAccessoryDecalCache();
  const weaponTextures=new Map(), weaponAdapters=[];
  const query=new URLSearchParams(globalThis.location?.search);
  const disposeDecals=()=>{
    for(const a of weaponAdapters.splice(0))a.dispose();
    disposeWeaponDecals(weaponTextures);
    accessoryCache.dispose();outfitCache.dispose();
    for(const tex of decalTextures){tex.dispose();tex.image.close();}
    decalTextures.clear();
  };
  let loaded=0;
  const getScene=path=>{
    if (!requests.has(path)) requests.set(path,loader.loadAsync(ART+path).then(({scene})=>{
      owned.add(scene);
      onProgress?.(++loaded);
      return scene;
    }));
    return requests.get(path);
  };
  const index=await indices();
  const bindScales=new Map();
  const pending=defs.map(async (def, side)=>{
    const key=def.id;
    const source=index.fighters.find(row=>row.id===key);
    if (source?.bindPose) {
      const wearsKatana = def.weapon==='katana' && ['shizue','yasurugi','sayo','shogen','rensei'].includes(key);
      const d=nativeDecalChoices(def,side+1,query), weaponPaths=[];
      const prop=(enabled,id)=>{
        if(!enabled)return null;
        const path=`${key}/weapons/${key}_${id}.glb`;
        weaponPaths.push(path);return path;
      };
      const nativePaths={
        tetsubo:prop(key==='sachiko'&&def.weapon==='tetsubo','tetsubo'),
        katana:prop(wearsKatana,'katana'),
        tanto:prop(key==='mitsue'&&def.weapon==='tanto','tanto'),
        saya:prop(wearsKatana||(key==='chihaya'&&def.weapon==='kodachi')||(key==='mitsue'&&def.weapon==='tanto'),'saya'),
        nodachi:prop(key==='katsuo'&&def.weapon==='nodachi','nodachi'),
        kodachi:prop(key==='chihaya'&&def.weapon==='kodachi','kodachi'),
        shuriken:prop(key==='mitsue'&&def.weapon==='tanto','shuriken'),
        harukiBo:prop(key==='haruki'&&def.weapon==='bo','bo'),
        yari:prop(key==='natsuko'&&def.weapon==='yari','yari'),
        gendoGear:key==='gendo'&&def.weapon==='bo'&&def.offhand==='jitte'?['bo','jitte'].map(id=>prop(true,id)):null,
        tamotsuKit:key==='tamotsu'&&def.weapon==='yumi'?['scimitar','yumi','arrow','quiver'].map(id=>prop(true,id)):null,
      };
      const weaponChoice=d.weapon==='default'||d.weapon==='auto'
        ? weaponPaths.flatMap(path=>selectWeaponDecals(path,'default'))[0]?.id ?? 'off' : d.weapon;
      const [body, motions, emoteTakes, rigidArmor, nativeSources] = await Promise.all([
        getScene(source.file), loadMotionLibrary(), loadEmoteTakes(key), source.armor ? getScene(source.armor.file) : null,
        Promise.all(weaponPaths.map(async path=>[path,await getScene(path)])).then(rows=>new Map(rows)),
      ]);
      const weaponLooks=await loadWeaponDecals(weaponTextures,{weaponDecals:weaponChoice},weaponPaths);
      const adapter=createWeaponDecalAdapter(weaponLooks);
      weaponAdapters.push(adapter);
      const decorated=path=>adapter.sourceFor(path,nativeSources.get(path))??null;
      const weapons=Object.fromEntries(Object.entries(nativePaths).map(([slot,path])=>[
        slot,Array.isArray(path)?path.map(decorated):decorated(path),
      ]));
      const {tamotsuKit,yari,gendoGear,harukiBo,kodachi,nodachi,tetsubo,katana,tanto}=weapons;
      if (!bindScales.has(body)) bindScales.set(body, sizeBindPose(body, standingHeight[key]));
      const geometry = body.getObjectByName('Body_Base').geometry;
      const bounds = geometry.boundingBox;
      const costume=selectOutfit(key,def.costume);
      const wardrobe=costume==='default' ? null : await (await import('./wardrobe-preview.js')).loadPreview(key,costume,getScene);
      const portraitHair=await loadPortraitHair(source,getScene,wardrobe);
      const headFit=await loadHeadFit(source,wardrobe,portraitHair);
      const signatureBand=await loadSignatureBand(source,wardrobe,getScene);
      const [hairDecal,characterDecal,outfitDecal]=await Promise.all([
        loadHairDecal(decalCache,{decals:d.hair},source,wardrobe,portraitHair,decalTextures),
        loadCharacterDecal(characterCache,{characterDecal:d.character},source,wardrobe,decalTextures),
        loadOutfitDecal(outfitCache,{...def,outfitDecal:d.outfit},wardrobe),
      ]);
      // One automatic wardrobe accent. Exact options never silently enable unrelated marks.
      const accessories=await accessoryCache.load({accessoryDecals:d.accessory},wardrobe);
      const accessoryDecals=d.accessory==='auto'?(outfitDecal?[]:accessories.slice(0,1)):accessories;
      return {signatureBand, headFit, portraitHair, hairDecal, characterDecal, outfitDecal, accessoryDecals, wardrobe, body, motions, emoteTakes, rigidArmor, ...weapons, equippedWeapon:tamotsuKit?'scimitar':yari?'yari':(gendoGear || harukiBo)?'bo':kodachi?'kodachi':nodachi?'nodachi':tetsubo?'tetsubo':katana?'katana':tanto?'tanto':undefined,bindScale:bindScales.get(body), armorBone:source.armor?.bone, bank:index.rig.poses, classes:index.rig.classes, bindPose:true, floor:bounds.min.y, height:bounds.max.y-bounds.min.y, source:ART+source.file};
    }
    if (key==='shizue') throw new Error('Missing verified native model for shizue');
    if (key==='sayo') throw new Error('Missing verified native model for sayo');
    if (key==='mitsue') throw new Error('Missing verified native model for mitsue');
    if (key==='shogen') throw new Error('Missing verified native model for shogen');
    const rig=index.rig.figures[key];
    if (!source || !rig) throw new Error(`Missing True3D model or rig for ${key}`);
    const [body,equipment]=await Promise.all([
      getScene(source.file),readJSON(ART+`${key}/weapons/fit.json`),
    ]);
    if (def.weapon!=='fists' && !equipment.assets.some(item=>item.role==='primary' && item.kind===def.weapon))
      throw new Error(`Missing ${def.weapon} weapon for ${key}`);
    const gear=await Promise.all(equipment.assets.map(async item=>({...item,source:await getScene(`${key}/weapons/${item.file}`)})));
    return {body,gear,source:ART+source.file,rig,bank:index.rig.poses,classes:index.rig.classes};
  });
  let views;
  try {
    views=await Promise.all(pending);
  } catch (error) {
    // Other model requests may still be in flight when one fighter fails.
    await Promise.allSettled(pending);
    await Promise.allSettled(requests.values());
    disposeSources(owned);
    disposeDecals();
    throw error;
  }
  let disposed=false;
  return {views,dispose() {
    if (disposed) return;
    disposed=true;
    disposeSources(owned);
    disposeDecals();
  }};
}

const Z = new THREE.Vector3(0,0,1);
const X_AXIS = new THREE.Vector3(1,0,0);
const LIE_ROLL = THREE.MathUtils.degToRad(-35);
const FIGHTER_VISUAL_SCALE = 3;
const _q = new THREE.Quaternion(), _q2 = new THREE.Quaternion(), _q3 = new THREE.Quaternion();
const _v = new THREE.Vector3(), _v2 = new THREE.Vector3();
const Y = new THREE.Vector3(0,1,0);
const weaponDropTilt = new THREE.Quaternion().setFromAxisAngle(Z,Math.PI/2);
// Body parts that carry a lying fighter (forearms and hands may rest slightly into the floor instead of propping it up).
const GROUND_RADIUS = [['pelvis',.12],['spine',.12],['chest',.13],['head',.11],['upperArmR',.06],['upperArmL',.06],
  ['thighR',.08],['thighL',.08],['shinR',.06],['shinL',.06],['footR',.05],['footL',.05]];
const palette = [null, [0.55,0.08],[-0.31,0.12],[0.17,-0.06]];
let shadowTexture;

function neutralFill(material,strength) {
  if (!material.emissive || !material.map) return;
  material.emissiveMap=material.map;
  material.emissive.setRGB(strength,strength,strength);
}

function makeShadow(scene) {
  if (!shadowTexture) {
    const canvas=document.createElement('canvas');
    canvas.width=canvas.height=64;
    const ctx=canvas.getContext('2d');
    const gradient=ctx.createRadialGradient(32,32,0,32,32,32);
    gradient.addColorStop(0,'rgba(0,0,0,0.56)');
    gradient.addColorStop(1,'rgba(0,0,0,0)');
    ctx.fillStyle=gradient;
    ctx.fillRect(0,0,64,64);
    shadowTexture=new THREE.CanvasTexture(canvas);
  }
  const plane=new THREE.Mesh(new THREE.PlaneGeometry(1.28,.59),new THREE.MeshBasicMaterial({
    map:shadowTexture,transparent:true,depthWrite:false,
  }));
  plane.rotation.x=-Math.PI/2;
  plane.position.y=.021;
  scene.add(plane);
  return plane;
}

export class LiveFighter {
  constructor(fighter, scene, assets) {
    this.f=fighter;
    this.scene=scene;
    this.assets=assets;
    this.root=new THREE.Group();
    this.root.name=`live:${fighter.def.id}:p${fighter.side}`;
    this.model=new THREE.Group();
    // Bind with identity ancestors before moving the fighter to the arena.
    this.root.add(this.model);
    this.skin=new LiveSkin(assets.rig,this.model);
    this.materials=new Map();
    const remap=m=>{
      const key=m.uuid;
      if (this.materials.has(key)) return this.materials.get(key).mat;
      const mat=m.clone();
      mat.roughness=Math.max(.32,mat.roughness ?? .7);
      // These GLBs leave metallicFactor unset (glTF defaults to metal); skin is dielectric.
      mat.metalness=0;
      this.tintPalette(mat);
      this.materials.set(key,{mat,emissive:mat.emissive?.clone()});
      return mat;
    };
    this.skin.bind(assets.body,null,remap);
    this.items=new Map(assets.gear.map(x=>[x.kind,x]));
    this.primary=assets.gear.find(x=>x.role==='primary');
    this.primaryMesh=this.mount(this.primary);
    if (this.primary?.kind==='yumi') this.setupBow();
    const secondary=assets.gear.find(x=>x.role==='offhand');
    this.secondaryMesh=this.mount(secondary);
    this.sheath=assets.gear.find(x=>x.role==='scabbard');
    this.sheathMesh=this.mount(this.sheath);
    this.carry=assets.gear.find(x=>x.role==='carry');
    this.carryMesh=this.mount(this.carry);
    this.stow=this.sheath ? new THREE.Matrix4().set(...this.sheath.display_transform.flat()) : null;
    this.bladeLength=this.primary ? new THREE.Box3().setFromObject(this.primary.source).max.y : 0;
    this.anim=new Animator(fighter,{height:assets.rig.height,sheathed:!!this.sheath,chestY:this.skin.rest.chest.y,
      hilt:this.stow ? new THREE.Vector3().setFromMatrixPosition(this.stow).toArray() : null,
      drawDir:this.stow ? new THREE.Vector3(0,1,0).transformDirection(this.stow).negate().toArray() : null,
      blade:this.bladeLength});
    this.guard=this.primary ? new WeaponGuard(this.primary,assets.rig.height,fighter.def.build ?? 1) : null;
    this.meshGuard=this.primary ? new MeshGuard(this.primary.source,assets.rig.height,fighter.def.build ?? 1) : null;
    this.sheathGuard=this.sheath ? new MeshGuard(this.sheath.source,assets.rig.height,1,0) : null;
    this.held=new THREE.Vector3();
    this.heldRotation=new THREE.Quaternion();
    this.look=new THREE.Quaternion();
    this.carryPath=this.carry ? new THREE.Matrix4().set(...this.carry.display_transform.flat()) : null;
    this.ready=false;
    this.shadow=makeShadow(scene);
    scene.add(this.root);
    this.update(0);
  }

  tintPalette(mat) {
    const change=palette[this.f.def.palette];
    if (!change) return;
    const color=new THREE.Color().setHSL((change[0]+1)%1,.39,.66);
    mat.color.lerp(color,.35);
  }

  mount(item) {
    if (!item) return null;
    const object=item.source.clone(true);
    object.traverse(o=>{
      if (!o.isMesh) return;
      o.material=Array.isArray(o.material) ? o.material.map(m=>remap(m)) : remap(o.material);
    });
    this.model.add(object);
    return object;
    function remap(source) {
      const material=source.clone();
      neutralFill(material,.32);
      return material;
    }
  }

  setupBow() {
    const arrow=this.items.get('arrow');
    this.nocked=this.mount(arrow);
    this.bowNock=arrow?.anchors_m.nock;
    this.fixedString=['lower_string','upper_string'].map(key=>this.primaryMesh.getObjectByName(key));
    const geo=new THREE.CylinderGeometry(.00175,.00175,1,10);
    const mat=new THREE.MeshBasicMaterial({color:0xece3d1});
    this.flexString=[new THREE.Mesh(geo,mat),new THREE.Mesh(geo,mat)];
    this.model.add(...this.flexString);
  }

  updateBow() {
    if (!this.flexString) return;
    const f=this.f;
    const drawing=this.primaryMesh.visible && f.state==='attack' && f.move?.def?.proj?.kind==='arrow' && f.mf<f.move.startup;
    if (this.nocked) this.nocked.visible=!!drawing;
    for (const segment of this.fixedString) if (segment) segment.visible=!drawing;
    for (const segment of this.flexString) segment.visible=!!drawing;
    if (!drawing) return;
    const [a,b]=['string_lower','string_upper'].map(key=>new THREE.Vector3(...this.primary.anchors_m[key])
      .applyQuaternion(this.primaryMesh.quaternion).add(this.primaryMesh.position));
    const arrowHand=this.skin.bones.gripR.position;
    const mid=a.clone().lerp(b,.344).lerp(arrowHand,.86);
    for (const [i,end] of [a,b].entries()) {
      const delta=end.clone().sub(mid);
      this.flexString[i].position.copy(mid).lerp(end,.5);
      this.flexString[i].scale.y=delta.length();
      this.flexString[i].quaternion.setFromUnitVectors(Y,delta.normalize());
    }
    if (this.nocked && this.bowNock) {
      const target=this.primaryMesh.position.clone().add(new THREE.Vector3(.04,.07,.18));
      this.nocked.quaternion.setFromUnitVectors(Y,target.sub(mid).normalize());
      this.nocked.position.copy(mid).sub(new THREE.Vector3(...this.bowNock).applyQuaternion(this.nocked.quaternion));
    }
  }

  follow(object, matrix, bone) {
    if (!object || !matrix) return;
    const p=new THREE.Vector3().setFromMatrixPosition(matrix);
    object.position.copy(this.skin.transformed(bone,p));
    object.quaternion.setFromRotationMatrix(matrix).premultiply(this.skin.bones[bone].quaternion);
  }

  update(time) {
    const f=this.f;
    const asset=this.assets;
    let p=this.anim ? this.anim.sample(asset.bank,asset.classes) : samplePose(asset.bank,asset.classes,f);
    const attack=f.state==='attack' && f.move;
    if (!attack && !f.disarmed && ['yari','bo'].includes(f.def.weapon) && ['idle','walk','intro'].includes(f.state)) {
      const opponent=f.game.f[f.side===1?1:0];
      const space=THREE.MathUtils.smoothstep(Math.abs(f.x-opponent.x),.62,1.65);
      p={...p,wa:THREE.MathUtils.lerp(13,p.wa,space)};
    }
    const armed=!!this.primary && !f.disarmed;
    const draw=this.drawAmount(attack);
    // place the actor first: falls backward pitch the body about its own hip axis (lands flat on the back),
    // other falls tip it along the lane
    const fall=THREE.MathUtils.degToRad(p.fall);
    // lying: turn to lie along the lane, fall onto the back, roll the chest toward the camera
    const lie=p.fall<0 ? THREE.MathUtils.smoothstep(-p.fall,0,84) : 0;
    this.model.quaternion.setFromAxisAngle(Y,THREE.MathUtils.lerp(1.02,Math.PI/2,lie)+THREE.MathUtils.degToRad(this.anim?.spin ?? 0))
      .multiply(_q.setFromAxisAngle(X_AXIS,p.fall<0 ? fall : 0))
      .multiply(_q.setFromAxisAngle(Y,LIE_ROLL*lie));
    const scale=combatScale(f.def.id);
    this.root.scale.set(f.facing*scale*FIGHTER_VISUAL_SCALE,scale*FIGHTER_VISUAL_SCALE,scale*FIGHTER_VISUAL_SCALE);
    this.root.rotation.z=p.fall<0 ? 0 : -fall*f.facing;
    this.root.position.set(f.x+f.facing*p.px*scale,f.y+p.py*scale,(f.z ?? 0) + (f.side===1 ? .032 : -.032));
    const run=q=>retarget(this.skin.rest,asset.rig.height,q,armed?f.def.weapon:'fists',armed?this.primary.anchors_m:{},!!this.secondaryMesh);
    let pose=run(p);
    this.groundSnap(Math.abs(p.fall),pose);
    if (armed && this.guard && draw>.5) {
      this.root.updateMatrixWorld(true);
      const side=this.primary.socket==='hand_L'?'L':'R';
      ({p,pose}=this.guard.solve(p,run,side,this.model.matrixWorld));
    }
    const roundStart=f.state==='intro' && f.sf<=1;   // a new round starts in its pose, no blend from the last one
    this.skin.apply(pose,this.ready && !roundStart ? .48 : 1);
    this.keepArmsOut(pose);
    this.ready=true;
    this.root.visible=!f.hidden && !(f.state==='getup' && f.invuln>0 && Math.floor(time*24)%2);
    this.shadow.position.x=f.x; this.shadow.position.z=f.z ?? 0;
    const s=Math.max(.35,1-f.y*.34);
    this.shadow.scale.set(s,s,1);
    const flash=f.flash>0;
    const rage=f.raging ? .17+.07*Math.sin(time*18) : 0;
    for (const {mat,emissive} of this.materials.values()) {
      if (emissive) mat.emissive.copy(emissive).addScalar(flash ? .48 : 0);
      if (emissive && rage>0) mat.emissive.r+=rage;
    }
    this.follow(this.sheathMesh,this.stow,'pelvis');
    this.root.updateMatrixWorld(true);
    if (this.sheathMesh) this.sheathGuard.clear(this.sheathMesh,this.skin.bones,this.model.matrixWorld,false);
    this.follow(this.carryMesh,this.carryPath,'chest');
    if (this.primaryMesh) {
      const side=this.primary.socket==='hand_L'?'L':'R';
      this.held.copy(this.skin.bones['grip'+side].position);
      if (roundStart) this.heldRotation.copy(weaponRotation(p));
      this.heldRotation.slerp(weaponRotation(p),.51);
      let free=1;
      if (this.stow) {
        this.follow(this.primaryMesh,this.stow,'pelvis');
        free=this.drawPath(draw);
      } else {
        this.primaryMesh.position.copy(this.held);
        this.primaryMesh.quaternion.copy(this.heldRotation);
      }
      this.primaryMesh.visible=armed && !f.game.projectiles?.some(pr=>pr.owner===f && pr.returnWeapon && !pr.dead);
      if (this.primaryMesh.visible && this.meshGuard.clear(this.primaryMesh,this.skin.bones,this.model.matrixWorld,free>.9)) {
        this.reseatSupport(p);
      }
    }
    if (this.secondaryMesh) {
      this.secondaryMesh.position.copy(this.skin.bones.gripL.position);
      this.secondaryMesh.quaternion.copy(pose.supportQ);
      this.secondaryMesh.visible=armed;
    }
    this.updateBow();
  }

  // Iai draw path: while the blade is still in the saya it runs from the hand through the saya mouth (it slides out
  // along the saya line), then turns to the swing once the tip clears. Resheathing runs the same path backward.
  // Returns how free of the saya the blade is (0..1).
  drawPath(draw) {
    if (draw<=0) return 0;
    const mesh=this.primaryMesh;
    if (draw>=.999) { mesh.position.copy(this.held); mesh.quaternion.copy(this.heldRotation); return 1; }   // fully out
    const mouth=_v.copy(mesh.position), sheathed=_q2.copy(mesh.quaternion);
    const take=THREE.MathUtils.smoothstep(draw,0,.2);
    const toMouth=_v2.copy(mouth).sub(this.held), dist=toMouth.length();
    const L=this.bladeLength;
    const along=dist>1e-3 ? _q3.setFromUnitVectors(Y,toMouth.multiplyScalar(1/dist)) : _q3.copy(sheathed);
    const free=THREE.MathUtils.smoothstep(dist,L*.9,L+.25);
    along.slerp(this.heldRotation,free);
    mesh.position.copy(mouth).lerp(this.held,take);
    mesh.quaternion.copy(sheathed).slerp(along,take);
    return free*take;
  }

  // After the rendered weapon was turned clear of the body / floor, put the support hand back on its grip.
  reseatSupport(p) {
    const anchor=this.primary.anchors_m.support_grip;
    if (!anchor || this.secondaryMesh || this.primary.kind==='yumi' || p.gripW<.5) return;
    const b=this.skin.bones, rest=this.skin.rest;
    const goal=new THREE.Vector3(...anchor).applyQuaternion(this.primaryMesh.quaternion).add(this.primaryMesh.position);
    const shoulder=b.upperArmL.position.clone();
    const out=solveArm(rest,b.chest.quaternion,shoulder,'L',goal,true,
      {a:b.pelvis.position.clone(),b:b.neck.position.clone(),r:.125*this.assets.rig.height/1.78});
    for (const [name,bone] of Object.entries(out.bones)) {
      b[name].position.copy(bone.pos);
      b[name].quaternion.copy(bone.quaternion);
    }
    this.skin.driveBends();
  }

  // Bone smoothing moves an elbow in a straight line; when that line would pass through the torso (an arm
  // swinging from a cross-body grip to the other side), the arm takes its target pose this frame instead.
  keepArmsOut(pose) {
    const b=this.skin.bones, r=.1*this.assets.rig.height/1.78;
    const a=b.pelvis.position, n=b.neck.position, d=_v.copy(n).sub(a), len=d.lengthSq();
    let corrected=false;
    for (const side of ['R','L']) {
      const e=b['forearm'+side].position;
      const t=THREE.MathUtils.clamp(_v2.copy(e).sub(a).dot(d)/Math.max(1e-6,len),0,1);
      if (_v2.copy(a).addScaledVector(d,t).distanceTo(e)>=r) continue;
      corrected=true;
      for (const name of ['upperArm','forearm','hand','grip']) {
        b[name+side].position.copy(pose.bones[name+side].pos);
        b[name+side].quaternion.copy(pose.bones[name+side].quaternion);
      }
    }
    if (corrected) this.skin.driveBends();
  }

  // How far the main weapon is out of its saya (1 for weapons that are never sheathed).
  drawAmount(attack) {
    const f=this.f;
    if (!this.stow) return 1;
    let draw=0;
    const swing=attack && (f.move.normal ? !f.move.kick && !/kick|throw/i.test(f.move.name) :
      !['buff','heal','counter','shout','teleport','pillar'].includes(f.move.type));
    if (swing) {
      const elapsed=f.mf/Math.max(1,f.move.startup);
      const left=(f.move.total-f.mf)/Math.max(1,f.move.recovery*.58);
      draw=THREE.MathUtils.smoothstep(Math.min(elapsed,left),0,1);
    }
    if (this.anim?.draw!=null) draw=this.anim.draw;
    return draw;
  }

  // Lying bodies rest on the floor: the lowest body surface of the target pose (joint minus a rough limb radius)
  // is moved to y = 0.
  groundSnap(fall,pose) {
    const w=THREE.MathUtils.smoothstep(fall,25,70);
    if (w<=0 || this.f.y>.05) return;
    this.root.updateMatrixWorld(true);
    const k=this.assets.rig.height*this.root.scale.y/1.78, at=new THREE.Vector3();
    let low=Infinity;
    for (const [name,r] of GROUND_RADIUS) {
      const bone=pose.bones[name];
      if (!bone) continue;
      low=Math.min(low,at.copy(bone.pos).applyMatrix4(this.model.matrixWorld).y-r*k);
    }
    if (Number.isFinite(low)) this.root.position.y-=low*w;
  }

  projectile(kind) {
    const item=this.items.get(kind==='spear'?'yari':kind);
    if (!item) return null;
    const root=new THREE.Group(), prop=item.source.clone(true);
    if (kind!=='shuriken') {
      prop.rotation.z=-Math.PI/2;
      const bounds=new THREE.Box3().setFromObject(prop);
      prop.position.x=-(bounds.min.x+bounds.max.x)/2;
    }
    root.add(prop);
    root.scale.setScalar(combatScale(this.f.def.id)*FIGHTER_VISUAL_SCALE);
    this.scene.add(root);
    return root;
  }

  dropped() {
    if (!this.primary) return null;
    const prop=this.primary.source.clone(true);
    prop.quaternion.copy(weaponDropTilt);
    const bounds=new THREE.Box3().setFromObject(prop);
    prop.position.x=-(bounds.min.x+bounds.max.x)/2;
    const holder=new THREE.Group();
    holder.add(prop);
    holder.scale.setScalar(combatScale(this.f.def.id)*FIGHTER_VISUAL_SCALE);
    this.scene.add(holder);
    holder.userData.liveWeapon=true;
    return holder;
  }

  dispose() {
    this.scene.remove(this.root,this.shadow);
    this.shadow.geometry.dispose();
    this.shadow.material.dispose();
    this.skin.dispose();
    for (const object of [this.primaryMesh,this.secondaryMesh,this.sheathMesh,this.carryMesh,this.nocked])
      object?.traverse(o=>{ if (o.isMesh) for (const m of Array.isArray(o.material)?o.material:[o.material]) m.dispose(); });
    if (this.flexString) {
      this.flexString[0].geometry.dispose();
      this.flexString[0].material.dispose();
    }
    for (const {mat} of this.materials.values()) mat.dispose();
  }
}
