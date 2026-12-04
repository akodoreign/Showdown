import * as THREE from 'three';
import { fitFallNeck, fitKOEntry } from './ko-body-fit.js';
import { GRAV } from '../fighter.js';

const supportCache=new WeakMap();
const smooth=THREE.MathUtils.smoothstep;
const clamp=THREE.MathUtils.clamp;
const v3=()=>new THREE.Vector3();
const rot=(x,y,z)=>new THREE.Quaternion().setFromEuler(new THREE.Euler(x,y,z,'YXZ'));
const neutralRotation=new THREE.Quaternion();
const groundedStates=new Set(['down','ko','getup']);

function mixPose(first,second,weight) {
  return {angles:first.angles.map((q,i)=>q.clone().slerp(second.angles[i],weight)),
    offset:first.offset.clone().lerp(second.offset,weight)};
}

export function supportSurface(mesh) {
  const cached=supportCache.get(mesh.geometry);
  if(cached)return cached;
  const {position,skinWeight,skinIndex}=mesh.geometry.attributes;
  const rays=[];
  for(const x of [-1,0,1])for(const y of [-1,0,1])for(const z of [-1,0,1])
    if(x||y||z)rays.push([x,y,z]);
  const bins=new Map(),stride=Math.max(1,Math.floor(position.count/65000));
  for(let i=0;i<position.count;i+=stride){
    let best=0;
    for(let n=1;n<4;n++)if(skinWeight.getComponent(i,n)>skinWeight.getComponent(i,best))best=n;
    const joint=skinIndex.getComponent(i,best);
    if(!bins.has(joint)) bins.set(joint,rays.map(()=>[-Infinity,0]));
    const bucket=bins.get(joint),x=position.getX(i),y=position.getY(i),z=position.getZ(i);
    for(let r=0;r<rays.length;r++){
      const ray=rays[r],dot=x*ray[0]+y*ray[1]+z*ray[2];
      if(dot>bucket[r][0]){bucket[r][0]=dot;bucket[r][1]=i;}
    }
  }
  const regions={Trunk:[],Head:[],LeftFoot:[],RightFoot:[],LeftArm:[],RightArm:[]};
  const floor=mesh.geometry.boundingBox.min.y, height=mesh.geometry.boundingBox.max.y-floor;
  for(const [joint,bin] of bins){
    const name=mesh.skeleton.bones[joint].name;
    const region=/^Hips$|Spine/.test(name)?'Trunk':/Head/.test(name)?'Head':
      /Foot|Toe/.test(name)?(name.startsWith('Left')?'LeftFoot':'RightFoot'):
      /ForeArm|Hand/.test(name)?(name.startsWith('Left')?'LeftArm':'RightArm'):null;
    for(const i of new Set(bin.map(pair=>pair[1]))){
      if(region && !region.endsWith('Foot'))regions[region].push(i);
      if(/Leg|Foot|Toe/.test(name)&&position.getY(i)<floor+.08*height)
        regions[(name.startsWith('Left')?'Left':'Right')+'Foot'].push(i);
    }
  }
  const indices=[...new Set([...bins.values()].flat().map(pair=>pair[1]))];
  const surface={regions,indices};
  supportCache.set(mesh.geometry,surface);
  return surface;
}

export function lowestSurface(mesh,indices,at) {
  let y=Infinity;
  for(const i of indices){
    mesh.getVertexPosition(i,at);
    y=Math.min(y,at.applyMatrix4(mesh.matrixWorld).y);
  }
  return y;
}

export class ImpactRecovery {
  constructor(player,bank,entries) {
    this.player=player;
    this.bank=bank;
    this.entries=entries;
    this.hips=player.bones.indexOf(player.hips);
    this.clips=new Map();
    this.mesh=player.visual.model.getObjectByName('Body_Base');
    this.state='';
    this.surface();
  }

  capture() {
    const {visual,bones}=this.player,{model,root,f}=visual;
    root.updateMatrixWorld(true);
    const relative=new THREE.Matrix4().makeScale(f.facing,1,1).multiply(model.matrixWorld);
    const modelRotation=new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().extractRotation(relative));
    const angles=bones.map(b=>b.quaternion.clone());
    angles[this.hips].premultiply(modelRotation);
    const pos=this.player.hips.getWorldPosition(v3());
    return {angles,offset:pos.set((pos.x-f.x)*f.facing,0,pos.z-(f.z??0))};
  }

  clip(id,phase,across) {
    const p=this.player,e=this.entries.get(id);
    if(!this.clips.has(id)) {
      p.select(e,this.bank.data);
      this.clips.set(id,{keys:p.keys,driven:p.driven});
    }
    const {keys,driven}=this.clips.get(id);
    p.entry=e;p.keys=keys;p.driven=driven;p.cursor=0;
    p.sample(e.duration*clamp(phase,0,1),false,false);
    const pose=this.capture();
    const f=p.visual.f;
    if((f.def.id==='chihaya'||f.def.id==='sachiko') && f.game?.koLoser===f && f.hp<=0 && (id===7||id===366))
      fitFallNeck(f.def.id,pose.angles[p.bones.indexOf(p.byName.get('Neck'))],pose.angles[p.bones.indexOf(p.byName.get('Head'))]);
    // Shogen's launch and impact takes both fold the rear neck nearly twice
    // its bind span. Share the recoil with the existing torso motion; retain
    // independent neck and skull movement and the original floor/hand solve.
    // Native ground KO is selected before this sampler; when its record is absent,
    // a grounded lethal hit uses these same two legacy falls and needs the same fit.
    const shogenLaunch = f.def.id === 'shogen' && f.state === 'knockdown' && (id === 7 || id === 366);
    if (shogenLaunch) {
      const neck = pose.angles[p.bones.indexOf(p.byName.get('Neck'))];
      const head = pose.angles[p.bones.indexOf(p.byName.get('Head'))];
      neck.slerp(neutralRotation, .75); head.slerp(neutralRotation, .70);
    }
    if(across){
      const shoulder=p.byName.get('LeftShoulder').getWorldPosition(v3())
        .sub(p.byName.get('RightShoulder').getWorldPosition(v3()));
      shoulder.x*=p.visual.f.facing;
      const yaw=Math.atan2(across.x,across.z)-Math.atan2(shoulder.x,shoulder.z);
      pose.angles[this.hips].premultiply(new THREE.Quaternion().setFromAxisAngle(v3().set(0,1,0),yaw));
    }
    return pose;
  }

  // On Sachiko the native fall ends supported by her shoulders and toes with
  // the pelvis bridged. Keep the fall, then ease onto the existing floor-fit
  // resting pose without turning her feet back toward the attacker.
  settleGround(weight) {
    const p=this.player,f=p.visual.f,pose=this.capture();
    const heading=()=>{
      const feet=p.byName.get('LeftFoot').getWorldPosition(v3()).lerp(p.byName.get('RightFoot').getWorldPosition(v3()),.5);
      const d=p.byName.get('Head').getWorldPosition(v3()).sub(feet);
      return Math.atan2(f.facing*d.x,d.z);
    };
    const toward=heading(),rest=this.supine();
    if(this.restHeading===undefined){this.display(rest);this.restHeading=heading();}
    const angles=rest.angles.slice();
    angles[this.hips]=angles[this.hips].clone().premultiply(rot(0,toward-this.restHeading,0));
    this.display(mixPose(pose,{angles,offset:pose.offset},weight));
  }

  supine() {
    if(this.rest)return this.rest;
    const p=this.player,pose={angles:p.bones.map(()=>new THREE.Quaternion()),offset:v3()};
    const set=(name,x,y,z)=>pose.angles[p.bones.indexOf(p.byName.get(name))].copy(rot(x,y,z));
    const basis=new THREE.Matrix4().makeBasis(v3().set(0,0,-1),v3().set(-1,0,0),v3().set(0,1,0));
    pose.angles[this.hips].setFromRotationMatrix(basis).multiply(rot(0,.10,0));
    set('Spine',.015,0,0);set('Neck',-.045,.08,0);set('Head',-.035,.11,.035);
    for(const [side,sign] of [['Left',1],['Right',-1]]){
      const bend=sign>0?.13:.24;
      set(side+'UpLeg',-bend,sign*.09,sign*.035);set(side+'Leg',2*bend,0,0);
      set(side+'Foot',-.12,sign*.12,0);set(side+'Arm',-.07,sign*.09,sign*.17);
      set(side+'ForeArm',-.12,sign*.08,sign*.035);set(side+'Hand',.09,0,0);
    }
    // Broad shoulders, glutes and head size vary by fighter. Fit the resting
    // angles against the deformed surface relative to the trunk's support plane.
    this.surface();
    for(let iteration=0;iteration<5;iteration++){
      this.display(pose);
      const contact=ids=>{
        const at=v3();let low=Infinity;
        for(const i of ids){this.mesh.getVertexPosition(i,at);low=Math.min(low,at.applyMatrix4(this.mesh.matrixWorld).y);}
        return low;
      };
      const trunk=contact(this.regions.Trunk),h=p.height;
      for(const side of ['Left','Right']){
        const heel=contact(this.regions[side+'Foot'])-trunk;
        const arm=contact(this.regions[side+'Arm'])-trunk;
        const thigh=p.bones.indexOf(p.byName.get(side+'UpLeg')),shoulder=p.bones.indexOf(p.byName.get(side+'Arm'));
        pose.angles[thigh].premultiply(rot(clamp((heel-.002*h)/(.42*h),-.08,.12),0,0));
        pose.angles[shoulder].premultiply(rot(clamp((arm-.003*h)/(.29*h),-.075,.09),0,0));
      }
      const neck=p.bones.indexOf(p.byName.get('Neck')),gap=contact(this.regions.Head)-trunk;
      pose.angles[neck].premultiply(rot(-clamp((gap-.006*h)/(.14*h),-.04,.05),0,0));
    }
    this.rest=pose;
    return pose;
  }

  surface() {
    if(!this.samples){
      const {indices,regions}=supportSurface(this.mesh);
      this.samples=indices;this.regions=regions;
    }
    return this.samples;
  }

  display(pose,clearance=0) {
    const {visual,bones,hips,rest}=this.player,{root,model,f}=visual;
    root.position.set(f.x,f.y,f.z??0);root.quaternion.identity();root.scale.set(f.facing,1,1);
    model.position.set(0,0,0);model.quaternion.identity();hips.position.copy(rest.get('Hips'));
    bones.forEach((b,i)=>b.quaternion.copy(pose.angles[i]));
    root.updateMatrixWorld(true);
    const pos=hips.getWorldPosition(v3()),at=v3();
    const low=lowestSurface(this.mesh,this.surface(),at);
    root.position.x+=f.x+f.facing*pose.offset.x-pos.x;
    root.position.z+=(f.z??0)+pose.offset.z-pos.z;
    root.position.y+=f.y+clearance-low;
    root.updateMatrixWorld(true);
  }

  begin() {
    const f=this.player.visual.f,fall=f.state==='knockdown',hit=f.state==='hitstun';
    if(fall||hit){
      if(this.state!==f.state || f.sf<this.lastTick){
        this.entry=this.capture();
        this.heading=this.player.byName.get('LeftShoulder').getWorldPosition(v3())
          .sub(this.player.byName.get('RightShoulder').getWorldPosition(v3()));
        this.heading.x*=f.facing;this.heading.y=0;this.heading.normalize();
        if(fall){
          const g=-GRAV*(f.move?.floaty ? .6 : 1),v=f.vy-g/2;
          this.airTicks=f.sf+Math.max(5,(v+Math.sqrt(v*v+2*g*Math.max(0,f.y)))/g);
          this.launch=f.vy>.095||f.y>.35;
        }else{
          const other=f.game.f.find(q=>q!==f);
          this.hitClip=other?.move?.crouch || other?.move?.guard==='low'?171:174;
          this.hitLength=Math.max(5,f.stun+f.sf);
        }
      }
    } else if(!groundedStates.has(f.state)){this.entry=undefined;this.land=undefined;}
    this.state=f.state;this.lastTick=f.sf;
  }

  update(base) {
    const f=this.player.visual.f;
    if(f.state==='hitstun'){
      const u=clamp(f.sf/this.hitLength,0,1),recoil=this.clip(this.hitClip,this.hitClip===171?.18+.47*u:.30+.42*u);
      const pose=mixPose(base,recoil,.32*(1-smooth(u,.58,1)));
      this.display(mixPose(this.entry,pose,smooth(f.sf,0,3)));
      return;
    }
    const upright=this.heading??v3().set(.45,0,-.89);
    const lying=v3().set(0,0,-1);
    const facing=lying.clone().lerp(upright,.38).normalize();
    if(f.state==='knockdown'){
      if(f.sf===0 && f.y<=.0001 && (f.def.id==='chihaya'||f.def.id==='sachiko') && f.game?.koLoser===f && f.hp<=0)
        fitKOEntry(this.player,this.entry,base);
      const u=clamp(f.sf/this.airTicks,0,1);
      const loaded=this.launch?this.clip(7,.09,upright):this.clip(366,.315,upright);
      const seated=this.clip(366,.545,facing);
      const impact=this.clip(366,.72,lying);
      let pose;
      if(u<.26)pose=mixPose(this.entry,loaded,u/.26);
      else if(u<.59)pose=mixPose(loaded,seated,(u-.26)/.33);
      else pose=mixPose(seated,impact,(u-.59)/.41);
      this.land=pose;
      this.display(pose);return;
    }
    const resting=this.supine();
    const landing=this.land??this.clip(366,.72,lying);
    if(f.state==='ko'||(f.state==='down'&&(f.hp<=0||f.sf<=16))){
      this.display(mixPose(landing,resting,smooth(f.sf,0,13)));return;
    }
    const seated=this.clip(350,.10,facing);
    if(f.state==='down'){
      this.display(mixPose(resting,seated,smooth(f.sf,16,36)));return;
    }
    const crouch=this.clip(350,.40,upright);
    const u=clamp(f.sf/22,0,1);
    const pose=u<.55?mixPose(seated,crouch,u/.55):mixPose(crouch,base,(u-.55)/.45);
    this.display(pose);
  }

  get active() {
    const state=this.player.visual.f.state;
    return state==='hitstun'||state==='knockdown'||groundedStates.has(state);
  }
}
