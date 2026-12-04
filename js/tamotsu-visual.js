// Tamotsu's two loadouts are presentation only; Fighter still owns the yumi rules.
import * as T from 'three';

const v = (x=0,y=0,z=0) => new T.Vector3(x,y,z);
const up = v(0,1,0), zAxis = v(0,0,1);
const rawGrip = v(.58011088,.59870151,.02270549);
const rawAxis = v(-.53553582,-.84343346,.04267781).normalize();
const stringEnds = [v(-.1013819934,-.648,0),v(-.1013819934,1.323,0)];
const nock = v(0,-.14,0), tip = v(0,.769,0);
const flightQ = new T.Quaternion().setFromAxisAngle(zAxis,-Math.PI/2);
export const drawingYumi = f => !f.disarmed && !f.hidden && f.state==='attack' && f.move?.def?.id==='horsearcher';

// Fit the procedural kyudo draw to these palms. An installed native shot
// still takes precedence in combatPlayback; this also works without that pack.
export function fitYumiDraw(p,f) {
  const frame=f.mf, m=f.move;
  const pull=T.MathUtils.smoothstep(frame,m.startup*.28,m.startup-1)*
    (1-T.MathUtils.smoothstep(frame,m.startup+3,m.total-1));
  p.wh[0]+=.30*pull; p.wh[2]-=.22*pull; // Left bow hand extends.
  p.oh[0]-=.45*pull; p.oh[2]+=.18*pull; // Right nock hand comes back.
}

// The native shot's two hands agree with each other, but their draw plane is
// oblique to the arena. Turn the actual upper body into the lane during the
// draw; never rotate the arrow away from the hands to correct its heading.
function orientShot(visual,lh,lp,rh,rp,scale) {
  const {model,root,f}=visual;
  const spine=['Spine','Spine1','Spine2'].map(name=>model.getObjectByName(name));
  const saved=spine.map(b=>b.quaternion.clone()), left=v(),right=v(),side=v(),axis=v();
  const parentQ=new T.Quaternion(),turn=new T.Quaternion();
  let applied=false,lastMove=null,releaseYaw=null;
  function restore() {
    if(applied)spine.forEach((b,i)=>b.quaternion.copy(saved[i]));
    applied=false;
  }
  function apply() {
    const m=f.move,frame=f.mf;
    if(lastMove!==m){lastMove=m;releaseYaw=null;}
    // Work inside the fighter's facing reflection, not in camera coordinates.
    root.worldToLocal(lh.localToWorld(left.copy(lp)));
    root.worldToLocal(rh.localToWorld(right.copy(rp)));
    axis.subVectors(left,right); axis.y=0;
    side.crossVectors(axis,up).normalize();
    axis.addScaledVector(side,.016*scale); // Same arrow pass as the mounted wood.
    const yaw=Math.atan2(axis.z,axis.x);
    if(frame<m.startup || releaseYaw===null)releaseYaw=yaw;
    const weight=T.MathUtils.smoothstep(frame,0,m.startup-2)*
      (1-T.MathUtils.smoothstep(frame,m.startup+2,m.total-1));
    if(!weight)return;
    spine.forEach((b,i)=>{
      saved[i].copy(b.quaternion);parentQ.identity();
      for(let n=b.parent;n&&n!==root;n=n.parent)parentQ.premultiply(n.quaternion);
      const localUp=axis.copy(up).applyQuaternion(parentQ.invert());
      b.quaternion.premultiply(turn.setFromAxisAngle(localUp,releaseYaw*weight/spine.length));
    });
    applied=true;
  }
  return {apply,restore};
}

function normalizedBlade(source) {
  // The approved file was not exported at a hand pivot. Keep its bytes untouched.
  const root = new T.Group(), art = source.clone(true);
  art.quaternion.setFromUnitVectors(rawAxis,up);
  const displayScale = .34 * 1.5;
  art.scale.setScalar(displayScale);
  art.position.copy(rawGrip).multiplyScalar(-displayScale).applyQuaternion(art.quaternion);
  root.add(art);
  return root;
}

export function mountTamotsuEquipment(visual,scene,view,mountBlade,dropBlade) {
  const {model,f} = visual, {tamotsuKit:[scimitar,yumi,arrowArt,quiverArt],bindScale:scale} = view;
  const joint = n => model.getObjectByName(n);
  const lh = joint('LeftHand'), rh = joint('RightHand');
  const palm = hand => joint(hand.name+'Middle1').position.clone().multiplyScalar(.76);
  const lp = palm(lh), rp = palm(rh);
  const aim=orientShot(visual,lh,lp,rh,rp,scale);
  const syncBlade = mountBlade(model,normalizedBlade(scimitar),f,scale,'Held_Scimitar');
  const sword = joint('Held_Scimitar');
  const bow = yumi.clone(true), arrow = arrowArt.clone(true), quiver = quiverArt.clone(true);
  bow.name='Ranged_Yumi'; bow.position.copy(lp); bow.scale.setScalar(scale); lh.add(bow);
  quiver.name='Back_Quiver'; quiver.position.set(.09,-.04,-.155).multiplyScalar(scale);
  quiver.scale.setScalar(scale); quiver.rotateZ(-.45); joint('Spine2').add(quiver);
  // One rigid length for draw AND flight. The live full draw spans 1.14 m;
  // the original .909 m nock-to-tip profile must clear the bow's arrow pass.
  const arrowScale=1.4*scale;
  arrow.name='Nocked_Arrow'; arrow.scale.setScalar(arrowScale); model.add(arrow);
  const restStrings=['lower_string','upper_string'].map(n=>bow.getObjectByName(n));
  const geo=new T.CylinderGeometry(.00145*scale,.00145*scale,1,8), mat=new T.MeshBasicMaterial({color:0xece3d1});
  const strings=stringEnds.map(()=>{const mesh=new T.Mesh(geo,mat);model.add(mesh);return mesh;});
  const basis=new T.Matrix4(), parentQ=new T.Quaternion();
  const flights=new Set();
  const flightCenter=v(-.30*arrowScale,0,0), restNock=nock.clone().multiplyScalar(arrowScale).applyQuaternion(flightQ).add(flightCenter);
  let lastDraw=null;

  function syncFlights() {
    for (const flight of flights) {
      const {holder,art,launch,draw}=flight, age=f.game.pf-launch;
      if (!holder.parent) { flights.delete(flight); continue; }
      if (age>=4) { art.position.copy(flightCenter);art.quaternion.copy(flightQ);flights.delete(flight);continue; }
      if (!flight.offset) {
        const seed=holder.worldToLocal(draw.tail), axis=holder.worldToLocal(draw.point).sub(seed).normalize();
        flight.direction=new T.Quaternion().setFromUnitVectors(up,axis);
        flight.offset=seed.sub(restNock);
      }
      // Match both ends of the drawn arrow on release. Only its mesh blends;
      // the stock projectile and its hitbox never leave their simulation path.
      const t=T.MathUtils.smoothstep(age,0,4);
      art.quaternion.slerpQuaternions(flight.direction,flightQ,t);
      art.position.copy(restNock).addScaledVector(flight.offset,1-t)
        .sub(nock.clone().multiplyScalar(arrowScale).applyQuaternion(art.quaternion));
    }
  }

  visual.syncEquipment=()=>{
    aim.restore(); // Idempotent even for equipment-only syncs at a frozen tick.
    syncFlights();
    bow.visible=drawingYumi(f);
    if (bow.visible) sword.visible=false;
    else syncBlade(); // Never overwrite the string hand's draw with the sword curl.
    const drawing=bow.visible && f.mf<f.move.startup;
    arrow.visible=drawing;
    for (const mesh of strings) mesh.visible=drawing;
    for (const mesh of restStrings) mesh.visible=!drawing;
    if (!bow.visible) { lastDraw=null; return; }

    aim.apply();
    const left=model.worldToLocal(lh.localToWorld(lp.clone())), right=model.worldToLocal(rh.localToWorld(rp.clone()));
    const axis=left.clone().sub(right); axis.y=0;
    if (axis.lengthSq()<1e-6) axis.set(0,0,1);
    axis.normalize();
    const side=axis.clone().cross(up).normalize();
    parentQ.identity();
    for(let b=lh;b && b!==model;b=b.parent) parentQ.premultiply(b.quaternion);
    // Build the longbow basis in model space, inside the facing reflection.
    bow.quaternion.setFromRotationMatrix(basis.makeBasis(axis,up,side)).premultiply(parentQ.invert());
    if (!drawing) return;
    const shaft=left.clone().addScaledVector(up,.071*scale).addScaledVector(side,.016*scale).sub(right);
    const length=shaft.length();
    arrow.quaternion.setFromUnitVectors(up,length>1e-6?shaft.divideScalar(length):axis);
    arrow.position.copy(right).sub(nock.clone().multiplyScalar(arrow.scale.x).applyQuaternion(arrow.quaternion));
    lastDraw={tail:model.localToWorld(right.clone()),point:arrow.localToWorld(tip.clone())};
    stringEnds.forEach((anchor,i)=>{
      const delta=model.worldToLocal(bow.localToWorld(anchor.clone())).sub(right), s=strings[i];
      s.position.copy(right).addScaledVector(delta,.5); s.scale.y=delta.length();
      s.quaternion.setFromUnitVectors(up,delta.normalize());
    });
  };

  // Restore before the next native sample captures its previous pose.
  visual.syncEquipment.restoreGrip=aim.restore;

  visual.projectile=kind=>{
    if (kind!=='arrow') return null;
    const holder=new T.Group(), art=arrowArt.clone(true);
    holder.name='Released_Tamotsu_Arrow'; art.name='Flight_Arrow_Visual'; art.scale.setScalar(arrowScale);
    art.quaternion.copy(flightQ); art.position.copy(flightCenter);
    holder.add(art); scene.add(holder);
    if (lastDraw) flights.add({holder,art,launch:f.game.pf,draw:lastDraw});
    lastDraw=null;
    return holder;
  };
  visual.dropped=()=>{
    const holder=dropBlade(scene,sword);
    holder.name='Dropped_Tamotsu_Scimitar';
    return holder;
  };
  const dispose=visual.dispose.bind(visual);
  visual.dispose=()=>{flights.clear();geo.dispose();mat.dispose();dispose();};
}
