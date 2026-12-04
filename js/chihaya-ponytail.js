import * as THREE from 'three';

// The hair is authored in native bind space. Roots follow Head; the fall follows the
// upper chest and then the lower chest. Only the free ends retain a damped turn impulse.
export function mountChihayaPonytail(visual,scale){
  const body=visual.model.getObjectByName('Body_Base'),holder=visual.model.getObjectByName('PortraitHair');
  if(!holder||!body?.skeleton)return;const rig=body.skeleton,find=name=>rig.bones.findIndex(b=>b.name===name),hi=find('Head'),ci=find('Spine2'),li=find('Spine1');if(Math.min(hi,ci,li)<0)return;
  const head=rig.bones[hi],chest=rig.bones[ci],lower=rig.bones[li],rs=new THREE.Matrix4().makeScale(scale,scale,scale),cw=new THREE.Matrix4(),lw=new THREE.Matrix4(),inv=new THREE.Matrix4(),q=new THREE.Quaternion(),qc=new THREE.Quaternion(),anchor=new THREE.Vector3(),lastAnchor=anchor.clone(),dir=anchor.clone(),lastDir=dir.clone(),lag=anchor.clone(),vel=anchor.clone(),d=anchor.clone(),v=anchor.clone(),c=anchor.clone(),l=anchor.clone(),n=anchor.clone(),nc=new THREE.Matrix3(),nl=new THREE.Matrix3();const parts=[];
  holder.traverse(m=>{if(!m.isMesh||!m.userData.chihayaFlow)return;const g=m.geometry,p=g.attributes.position,norm=g.attributes.normal,rest=p.array.slice(),nr=norm.array.slice(),weights=new Float32Array(p.count*3);for(let i=0;i<p.count;i++){const y=p.getY(i)-.745;weights[3*i]=THREE.MathUtils.smoothstep(.765-y,0,.215);weights[3*i+1]=THREE.MathUtils.smoothstep(.48-y,0,.25);weights[3*i+2]=THREE.MathUtils.smoothstep(.63-y,0,.38);}m.frustumCulled=false;parts.push({m,p,norm,rest,nr,weights});});if(!parts.length)return;
  const state=visual.hairFlowState={lag:0};let last=-Infinity;
  visual.finishPortraitHair=time=>{if(time===last)return;const dt=time-last,reset=dt<=0||dt>.125;last=time;head.updateWorldMatrix(true,false);chest.updateWorldMatrix(true,false);lower.updateWorldMatrix(true,false);holder.updateWorldMatrix(true,false);inv.copy(holder.matrixWorld).invert();cw.copy(inv).multiply(chest.matrixWorld).multiply(rig.boneInverses[ci]).multiply(rs);lw.copy(inv).multiply(lower.matrixWorld).multiply(rig.boneInverses[li]).multiply(rs);nc.getNormalMatrix(cw);nl.getNormalMatrix(lw);
    chest.getWorldQuaternion(qc).invert();dir.set(0,0,1).applyQuaternion(head.getWorldQuaternion(q)).applyQuaternion(qc);head.getWorldPosition(anchor);
    if(reset||anchor.distanceToSquared(lastAnchor)>.36){lag.set(0,0,0);vel.set(0,0,0);}else{d.copy(anchor).sub(lastAnchor).applyQuaternion(qc);vel.x-=THREE.MathUtils.clamp(4.6*(dir.x-lastDir.x)+1.8*d.x,-.7,.7);vel.z-=THREE.MathUtils.clamp(2.8*(dir.z-lastDir.z)+1.8*d.z,-.65,.65);vel.addScaledVector(lag,-92*dt).multiplyScalar(Math.exp(-9*dt));lag.addScaledVector(vel,dt).clampLength(0,.032);}lastAnchor.copy(anchor);lastDir.copy(dir);state.lag=lag.length();
    // Transform chest-space lag into the same native coordinates as the cloned hair mesh.
    d.copy(lag).applyQuaternion(qc.invert());q.setFromRotationMatrix(new THREE.Matrix4().extractRotation(holder.matrixWorld)).invert();d.applyQuaternion(q);
    for(const {p,norm,rest,nr,weights} of parts){for(let i=0,j=0;i<p.count;i++,j+=3){const wc=weights[j],wl=weights[j+1],wt=weights[j+2];v.fromArray(rest,j);c.copy(v).applyMatrix4(cw);l.copy(v).applyMatrix4(lw);v.lerp(c.lerp(l,wl),wc).addScaledVector(d,wt);p.setXYZ(i,v.x,v.y,v.z);n.fromArray(nr,j);c.copy(n).applyMatrix3(nc);l.copy(n).applyMatrix3(nl);n.lerp(c.lerp(l,wl),wc).normalize();norm.setXYZ(i,n.x,n.y,n.z);}p.needsUpdate=true;norm.needsUpdate=true;}
  };
}
