// Haruki's mounted bo: both hands on the finite bindings. This layer reads
// the fight clock; it never drives a hitbox, root, special, or pickup.
import {MathUtils, Matrix4, Quaternion, Vector3} from 'three';

const V = (x=0,y=0,z=0) => new Vector3(x,y,z), Q = () => new Quaternion();
const up = V(0,1,0), smooth = MathUtils.smoothstep;
const guardStates = new Set(['intro','idle','walk','crouch','blockstun']);
const normals = new Set(['light','medium','heavy','crLight','crMedium','crHeavy']);
const digits = ['Thumb','Index','Middle','Ring','Pinky'];
// Wrist-local shaft lines fitted to Haruki's weighted palm and digit vertices.
// Each digit has its own proximal, medial, distal curl and knuckle splay (rad).
const fits = [
  {side:'Right', center:[-.027117,-.092249,.022275], shaft:[-.981359,.158894,.108110],
   wrap:[[.463,.799,.599,-.113],[.581,.990,.710,.116],[1.246,1.271,.991,-.010],
         [1.315,1.017,.737,.148],[.703,1.311,1.031,-.037]]},
  {side:'Left', center:[.032326,-.108586,.016907], shaft:[-.716469,-.592288,-.368600],
   wrap:[[.347,.220,.020,-.437],[.548,1.167,.887,.252],[.402,1.652,1.372,.238],
         [.200,1.073,.793,.437],[.410,1.360,1.080,.249]]}
];
// Model-space rear binding, shaft (x,y relative to forward z), wrist roll
// and elbow swivel at the three keys. Front binding stays .27 prop metres up.
const guard=[-.060,-.288,.32, .35,1.19, -2.799,-.434,2.150,1.328];
const load =[-.060,-.140,.15, .35,1.31, -2.387,-.544,1.377,.847];
const drive=[-.115,-.300,.33, .56,.61, -3.121,-.724,2.018,1.075];

export function harukiBoPose(model, bo, f, play) {
  const saved=[];
  const watch=b=>{ saved.push({b,base:Q(),last:Q(),from:Q()}); return b; };
  const pt=V(), across=V(), normal=V(), basis=new Matrix4(), inv=new Matrix4();
  const frame=(x,y,out)=>{
    across.copy(y).projectOnPlane(x).normalize(); normal.crossVectors(x,across);
    return out.setFromRotationMatrix(basis.makeBasis(x,across,normal));
  };
  function relative(b,out) {
    out.identity(); for(let n=b;n && n!==model;n=n.parent)out.premultiply(n.quaternion);
    return out;
  }
  function point(b,out){b.updateWorldMatrix(true,false);return out.setFromMatrixPosition(b.matrixWorld).applyMatrix4(inv);}
  const hands=fits.map(({side,center,shaft,wrap},i)=>{
    const bone=name=>model.getObjectByName(side+name), digit=name=>bone('Hand'+name);
    const arm=watch(bone('Arm')), fore=watch(bone('ForeArm')), hand=watch(bone('Hand'));
    const long=digit('Middle1').position.clone().normalize();
    const radial=digit('Index1').position.clone().sub(digit('Pinky1').position).projectOnPlane(long).normalize();
    const close=radial.clone().cross(long); close.multiplyScalar(Math.sign(close.z));
    const curls=[];
    for(const [k,d] of digits.entries()) {
      const toward=k===0?close.clone().multiplyScalar(.55).addScaledVector(radial,-.85).normalize():close;
      for(let j=0;j<3;j++) {
        const hinge=digit(d+(j+2)).position.clone().cross(toward).normalize();
        const q=Q().setFromAxisAngle(hinge,wrap[k][j]);
        if(!j)q.premultiply(Q().setFromAxisAngle(close,wrap[k][3]));
        curls.push([watch(digit(d+(j+1))),q]);
      }
    }
    const upperRay=fore.position.clone().normalize(), lowerRay=hand.position.clone().normalize();
    const barrel=V(...shaft).normalize();
    return {i,arm,fore,hand,long,curls,barrel,grip:V(...center),
      A:fore.position.length(),B:hand.position.length(),
      upperBind:frame(upperRay,lowerRay,Q()).invert(),
      palmBind:frame(barrel,long,Q()).invert(),foreBind:Q().setFromUnitVectors(lowerRay,long)};
  });
  const baseMount=bo.position.clone(), lastMount=V(), fromMount=V();watch(bo);
  const shoulder=V(),rear=V(),axis=V(),wrist=V(),ray=V(),elbow=V(),foreDir=V(),upperDir=V();
  const palm=Q(),lower=Q(),upper=Q(),rot=Q(),parent=Q();
  function setModelRotation(b,q){b.quaternion.copy(relative(b.parent,parent).invert()).multiply(q);}
  function place(h,station,roll,swivel) {
    frame(axis,up,palm).multiply(h.palmBind).premultiply(rot.setFromAxisAngle(axis,roll));
    wrist.copy(station).sub(pt.copy(h.grip).applyQuaternion(palm));
    point(h.arm,shoulder);ray.subVectors(wrist,shoulder);
    const d=MathUtils.clamp(ray.length(),Math.abs(h.A-h.B)+.0001,h.A+h.B-.0001);
    ray.normalize(); wrist.copy(shoulder).addScaledVector(ray,d);
    const along=(d*d+h.A*h.A-h.B*h.B)/(2*d);
    elbow.set(h.i?.6:-.6,-1,-.20).projectOnPlane(ray).normalize().applyAxisAngle(ray,swivel)
      .multiplyScalar(Math.sqrt(Math.max(0,h.A*h.A-along*along))).addScaledVector(ray,along).add(shoulder);
    upperDir.subVectors(elbow,shoulder).normalize();foreDir.subVectors(wrist,elbow).normalize();
    setModelRotation(h.arm,frame(upperDir,foreDir,upper).multiply(h.upperBind));
    // Carry twist on the forearm. Swing the calibrated palm ray onto the
    // forearm ray; the wrist only supplies the remaining bend, not a second roll.
    rot.setFromUnitVectors(pt.copy(h.long).applyQuaternion(palm),foreDir);
    setModelRotation(h.fore,lower.copy(rot).multiply(palm).multiply(h.foreBind));
    setModelRotation(h.hand,palm);
    for(const [bone,q] of h.curls)bone.quaternion.copy(q);
  }
  let held, changed=-Infinity, applied=false;
  const key=new Float64Array(guard.length);
  return ()=>{
    if(applied){for(const {b,base} of saved)b.quaternion.copy(base);bo.position.copy(baseMount);}
    applied=false;play();
    const move=f.state==='attack' && normals.has(f.move?.name)?f.move:null;
    const hold=!f.disarmed && f.grounded && (guardStates.has(f.state) || !!move),tick=f.game.pf??0;
    if(held!==undefined && hold!==held && tick>=changed && f.state!=='intro') {
      changed=tick;for(const s of saved)s.from.copy(s.last);fromMount.copy(lastMount);
    }
    if(tick<changed || f.state==='intro' || f.disarmed)changed=-Infinity;
    held=hold;
    for(const s of saved)s.base.copy(s.b.quaternion);
    if(hold){
      model.updateWorldMatrix(true,false);inv.copy(model.matrixWorld).invert();
      const contact=(move?.startup??0)+1,peak=contact*.36;
      const power=move?(move.name.toLowerCase().includes('light')?.52:move.name.toLowerCase().includes('medium')?.78:1):0;
      const wind=move?power*smooth(f.mf,0,peak)*(1-smooth(f.mf,peak,contact)):0;
      const hit=move?power*smooth(f.mf,peak,contact)*(1-smooth(f.mf,contact+move.active-1,move.total-1)):0;
      for(let i=0;i<key.length;i++)key[i]=guard[i]+wind*(load[i]-guard[i])+hit*(drive[i]-guard[i]);
      point(hands[0].arm,rear).lerp(point(hands[1].arm,pt),.5).add(pt.set(key[0],key[1],key[2]));
      axis.set(key[3],key[4],1).normalize();
      place(hands[0],rear,key[5],key[6]);
      bo.position.copy(hands[0].grip);bo.quaternion.setFromUnitVectors(up,hands[0].barrel);
      // Register the front mark on the actual right-hand mount, not an
      // extrapolated line between the wrists. No change to the dropped asset.
      place(hands[1],point(bo,rear).addScaledVector(axis,.27*bo.scale.y),key[7],key[8]);
    }
    const blend=smooth(tick-changed,0,6);
    if(blend<1){
      for(const s of saved)s.b.quaternion.slerp(s.from,1-blend);
      bo.position.lerp(fromMount,1-blend);
    }
    applied=hold || blend<1;
    for(const s of saved)s.last.copy(s.b.quaternion);lastMount.copy(bo.position);
  };
}
