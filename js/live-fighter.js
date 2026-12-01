// Live fighter meshes, independently fitted gear, and equipment breakaway.
import * as THREE from 'three';
import { GLTFLoader } from '../vendor/jsm/loaders/GLTFLoader.js';
import { FighterSprite, loadSheet } from './sprites.js';
import { LiveSkin } from './live-skin.js';
import { combatScale } from './body-scale.js';
import { samplePose, retarget, weaponRotation, solveArm } from './fighter-pose.js';
import { Animator } from './anim/animator.js';
import { WeaponGuard, MeshGuard } from './anim/weapon-guard.js';
import { accessories, mountPattern, dressStage } from './tailoring.js';

const ART = 'art/True3d/';
const loader = new GLTFLoader();
let manifests, wardrobe = [];
const options = new URLSearchParams(location.search);
export const liveMode = options.get('fighters') === 'live' && !options.has('sprites');

async function readJSON(path) {
  const result = await fetch(path);
  if (!result.ok) throw new Error(`${path} returned ${result.status}`);
  return result.json();
}

function indices() {
  manifests ??= Promise.all([
    readJSON(ART+'clothing-roster.json'),
    readJSON(ART+'special-outfits-roster.json'),
    readJSON('js/showdown-rig.json'),
    readJSON(ART+'tailoring/catalog.json'),
  ]).then(([clothing,special,rig,patterns])=>{
      wardrobe = [...special.costumes,...patterns.filter(row=>row.costume==='field')];
      return {clothing:clothing.fighters,rig,patterns};
    }).catch(error=>{ manifests=null; throw error; });
  return manifests;
}

export const loadWardrobe = () => liveMode ? indices().catch(()=>null) : null;
export const outfitsFor = actor => wardrobe.filter(x=>x.actor===actor);
export function selectOutfit(actor, value) {
  if (!value || value==='default') return 'default';
  return outfitsFor(actor).find(row=>row.costume===value || row.item_reference===value)?.costume ?? 'default';
}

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

export function createFighterVisual(fighter, scene, view) {
  return view.sheet ? new FighterSprite(fighter, scene, view.sheet) : new LiveFighter(fighter, scene, view);
}

export async function loadFighters(defs, onProgress, preview = false) {
  const requests=new Map(), owned=new Set();
  const sheets=new Map();
  let loaded=0;
  const getScene=path=>{
    if (!requests.has(path)) requests.set(path,loader.loadAsync(ART+path).then(({scene})=>{
      owned.add(scene);
      onProgress?.(++loaded);
      return scene;
    }));
    return requests.get(path);
  };
  let index;
  if (liveMode) {
    try { index=await indices(); }
    catch (error) { console.warn('Live fighter index unavailable',error); }
  }
  const views=await Promise.all(defs.map(async def=>{
    if (index) try {
      const key=def.id;
      const costume=outfitsFor(key).find(row=>row.costume===def.costume);
      const standard=index.clothing.find(row=>row.id===key);
      const loadOutfit=costume?.outfit ?? standard.file;
      const info=costume?.fit_receipt ?? standard.fit;
      const pattern=index.patterns.find(p=>p.actor===key && p.costume===(costume?.costume ?? 'default'));
      const bareAccessories=key==='mitsue' && !costume;
      const [body,outfit,fit,equipment,cloth]=await Promise.all([
        getScene(`${key}/combat-body.glb`),bareAccessories?null:getScene(loadOutfit),bareAccessories?{parts:{}}:readJSON(ART+info),
        readJSON(ART+`${key}/weapons/fit.json`),getScene(pattern.pattern),
      ]);
      const gear=await Promise.all(equipment.assets.map(async item=>({...item,source:await getScene(`${key}/weapons/${item.file}`)})));
      return {body,outfit:outfit?accessories(outfit,fit,costume?.costume==='field'):new THREE.Group(),cloth,fit,gear,
        rig:index.rig.figures[key],bank:index.rig.poses,classes:index.rig.classes};
    } catch (error) { console.warn('Using sprite fallback for '+def.id,error); }
    if (!sheets.has(def.id)) sheets.set(def.id,loadSheet(def.id,preview));
    const sheet=await sheets.get(def.id);
    onProgress?.(++loaded);
    return {sheet};
  }));
  let disposed=false;
  return {views,dispose() {
    if (disposed) return;
    disposed=true;
    for (const sheet of new Set(views.map(v=>v.sheet))) sheet?.dispose();
    Promise.allSettled(requests.values()).then(()=>disposeSources(owned));
  }};
}

const Z = new THREE.Vector3(0,0,1);
const X_AXIS = new THREE.Vector3(1,0,0);
const LIE_ROLL = THREE.MathUtils.degToRad(-35);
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
    const ribbon=assets.outfit.getObjectByName('kagura_silk_ribbon');
    this.skin=new LiveSkin(assets.rig,this.model,ribbon);
    this.materials=new Map();
    const remap=(m,spec)=>{
      const colorway=!!spec && spec.material!=='leather';
      const key=m.uuid+(colorway?'costume':'body');
      if (this.materials.has(key)) return this.materials.get(key).mat;
      const mat=m.clone();
      mat.roughness=Math.max(.32,mat.roughness ?? .7);
      // The base body GLBs leave metallicFactor unset (glTF default 1), which rendered skin as dark tinted metal;
      // skin is dielectric, with a fill that brings the face back to the original texture (measured vs the raw GLB).
      if (!spec) mat.metalness=0;
      if (spec) neutralFill(mat,colorway ? .38 : .47);
      if (colorway) this.tintPalette(mat);
      if (spec?.material==='tailoring') {
        mat.emissive.copy(mat.color).multiplyScalar(.48);
        mat.bumpMap=mat.map;mat.bumpScale=.0006;
      }
      this.materials.set(key,{mat,emissive:mat.emissive?.clone()});
      return mat;
    };
    this.skin.bind(assets.body,null,remap);
    this.skin.bind(assets.outfit,assets.fit,remap);
    this.pattern=mountPattern(this.skin,assets.cloth,remap);
    this.garmentStage=0;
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
    this.stageProps=[];
    const parts=assets.fit.sections ?? assets.fit.breakaway_sections;
    for (const [section,node] of this.skin.sections) {
      if (parts?.[section]?.children.some(name=>assets.fit.parts[name]?.region==='stage_prop')) this.stageProps.push(node);
    }
    this.breakable=[...this.skin.sections.entries()].filter(([name])=>
      name.includes('_waist_plate_') || name.includes('_upper_arm_plate_') ||
      name.endsWith('_forearm_plate') || name.startsWith('chest_plate_'));
    this.debris=[];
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

  wearDamage(n=this.garmentStage+1) {
    if (n>this.garmentStage) dressStage(this,Math.min(3,n));
  }

  mount(item) {
    if (!item) return null;
    const object=item.source.clone(true);
    object.traverse(o=>{ if (o.isMesh) neutralFill(o.material,.32); });
    this.model.add(object);
    return object;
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
    const drawing=this.primaryMesh.visible && f.state==='attack' && f.move?.def?.proj?.kind==='arrow' && f.mf<=f.move.startup;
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
    const nativeProps=this.stageProps.length && (f.state==='intro' || f.state==='win');
    const armed=!!this.primary && !f.disarmed && !nativeProps;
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
    this.root.scale.set(f.facing*scale,scale,scale);
    this.root.rotation.z=p.fall<0 ? 0 : -fall*f.facing;
    this.root.position.set(f.x+f.facing*p.px*scale,f.y+p.py*scale,f.side===1 ? .032 : -.032);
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
    this.skin.waveRibbon(time,nativeProps?1:.6);
    this.ready=true;
    this.root.visible=!f.hidden && !(f.state==='getup' && f.invuln>0 && Math.floor(time*24)%2);
    this.shadow.position.x=f.x;
    const s=Math.max(.35,1-f.y*.34);
    this.shadow.scale.set(s,s,1);
    const flash=f.flash>0;
    const rage=f.raging ? .17+.07*Math.sin(time*18) : 0;
    for (const {mat,emissive} of this.materials.values()) {
      if (emissive) mat.emissive.copy(emissive).addScalar(flash ? .48 : 0);
      if (emissive && rage>0) mat.emissive.r+=rage;
    }
    for (const prop of this.stageProps) prop.visible=!!nativeProps;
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
    this.animateDebris();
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
    const swing=attack && (f.move.normal ? !/kick|throw/i.test(f.move.name) :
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
    root.scale.setScalar(combatScale(this.f.def.id));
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
    holder.scale.setScalar(combatScale(this.f.def.id));
    this.scene.add(holder);
    holder.userData.liveWeapon=true;
    return holder;
  }

  burst(amount) {
    if (amount<12) return;
    const sections=this.breakable.filter(([,g])=>g.visible);
    const limit=Math.min(2,sections.length);
    this.root.updateMatrixWorld(true);
    for (let k=0;k<limit;k++) {
      const [name,body]=sections[Math.floor((k+.45)*sections.length/limit)];
      body.visible=false;
      for (const object of body.children) {
        const idx=object.geometry.getAttribute('skinIndex').getX(0);
        const bone=this.skin.skeleton.bones[idx];
        const bones=this.skin.skeleton.boneInverses[idx];
        const from=bone.matrixWorld.clone().multiply(bones);
        const mesh=new THREE.Mesh(object.geometry,object.material);
        mesh.name='loose:'+name;
        from.decompose(mesh.position,mesh.quaternion,mesh.scale);
        this.scene.add(mesh);
        this.debris.push({mesh,t:0,dx:-this.f.facing*(.035+k*.03),dy:.083+k*.019});
      }
    }
  }

  animateDebris() {
    this.debris=this.debris.filter(debris=>{
      debris.mesh.position.x+=debris.dx;
      debris.mesh.position.y+=debris.dy;
      debris.mesh.position.z+=.011;
      debris.mesh.rotateY(.16);
      debris.dy-=.005;
      if (++debris.t<42) return true;
      this.scene.remove(debris.mesh);
      return false;
    });
  }

  dispose() {
    this.scene.remove(this.root,this.shadow,...this.debris.map(d=>d.mesh));
    this.shadow.geometry.dispose();
    this.shadow.material.dispose();
    this.skin.dispose();
    for (const mesh of this.pattern) mesh.geometry.dispose();
    if (this.flexString) {
      this.flexString[0].geometry.dispose();
      this.flexString[0].material.dispose();
    }
    for (const {mat} of this.materials.values()) mat.dispose();
  }
}
