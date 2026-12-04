import { MathUtils, Quaternion, Vector3 } from 'three';

// Four equipped native takes stretch the lateral ribs between a stationary pelvis
// and a reaching chest. Heavy is deliberately not in this list. The solver fits
// the support under the authored strike, not the club to a different strike.
const body = '7f400f77004f00d67c438f8382f0d032bca1740107c5103afbac4a29f21bfeb4';
const sources = new Set([
  '4fd16f61ae5c7fadd7aad0f12f4620fd9f88c7d96b74c3be5d66f131d5e16890', // light
  '97b165de455346c69e27188f24a64af65daa0deeb16fa6ca26d905d8f99845d1', // medium
  '486fae7441324f460418f3bd06b1281e60ed74dbaeb69e398d280313c654be5b', // shards
  '90f8d0da57d9ba39bc5adcd7cd14ab1c74038dc59f97d670333d2a6e9eaa452b', // pincers
]);

export function sachikoStrikeSupport(record, bones) {
  if (record.targetSha256 !== body || !sources.has(record.source?.sha256)) return;
  const hip = bones.get('Hips'), root = hip.parent;
  const spine = ['Spine','Spine1','Spine2'].map(n => bones.get(n));
  const legs = ['Left','Right'].map(s => ['UpLeg','Leg','Foot'].map(n => bones.get(s+n)));
  const chains = [spine,...legs];
  if (chains.some(([a,b,c]) => b.parent !== a || c.parent !== b || a.parent !== hip)) return;

  // Solve in model space: world quaternions cannot represent the mirrored facing.
  const vs = [], qs = []; let vi, qi;
  const v = () => vs[vi++] ?? (vs[vi-1] = new Vector3());
  const q = () => qs[qi++] ?? (qs[qi-1] = new Quaternion());
  const point = bone => root.worldToLocal(bone.getWorldPosition(v()));
  const rotation = bone => {
    const result = q().identity();
    for (let b=bone; b && b!==root; b=b.parent) result.premultiply(b.quaternion);
    return result;
  };
  function aim(bone, from, to) {
    if (from.lengthSq()<1e-12 || to.lengthSq()<1e-12) return;
    const p=rotation(bone.parent), turn=q().setFromUnitVectors(from.normalize(),to.normalize());
    bone.quaternion.premultiply(q().copy(p).invert().multiply(turn).multiply(p)).normalize();
    bone.updateWorldMatrix(false,true);
  }
  function reach([a,b,c], goal, polePoint, endRotation) {
    const start=point(a), mid=point(b), end=point(c), axis=v().subVectors(goal,start);
    const l=mid.distanceTo(start), s=end.distanceTo(mid), d=MathUtils.clamp(axis.length(),Math.abs(l-s)+1e-7,l+s-1e-7);
    axis.normalize();
    const along=(l*l-s*s+d*d)/(2*d), pole=v().subVectors(polePoint??mid,start);
    pole.addScaledVector(axis,-pole.dot(axis)).normalize();
    const pivot=v().copy(start).addScaledVector(axis,along).addScaledVector(pole,Math.sqrt(Math.max(0,l*l-along*along)));
    aim(a,mid.sub(start),v().subVectors(pivot,start));
    const liveMid=point(b);
    aim(b,point(c).sub(liveMid),v().subVectors(goal,liveMid));
    c.quaternion.copy(rotation(b).invert().multiply(endRotation)).normalize();
    c.updateWorldMatrix(false,true);
  }
  return (f, weight) => {
    const blend=.82*weight*MathUtils.smoothstep(f.mf,0,Math.min(7,f.move.startup)) *
      (1-MathUtils.smoothstep(f.mf,f.move.total-8,f.move.total));
    if (blend<=0) return;
    vi=qi=0; root.updateWorldMatrix(true,true);
    const [a,b,c]=spine, goals=chains.map(chain=>point(chain[2])), ends=chains.map(chain=>rotation(chain[2]));
    // Transport each original knee bend plane with its ankle ray. Referencing
    // the old knee as a fixed world target can flip it behind the advancing hip.
    const knees=legs.map(([u,k,e])=>{
      const h=point(u), old=point(e).sub(h).normalize(), pole=point(k).sub(h);
      pole.addScaledVector(old,-pole.dot(old)).normalize();
      return {old,pole};
    });
    const shells=chains.map(([a,b,c],i)=>({center:v().subVectors(goals[i],point(a)),radius:b.position.length()+c.position.length()}));
    const net=q().copy(a.quaternion).multiply(b.quaternion).multiply(c.quaternion), share=q().identity().slerp(net,1/3);
    a.quaternion.slerp(share,blend); b.quaternion.slerp(share,blend);
    c.quaternion.copy(a.quaternion).multiply(b.quaternion).invert().multiply(net).normalize();
    const delta=v().subVectors(goals[0],point(c)), ray=v();
    // The shorter jab loads through a rising lead hip rather than a deeper squat.
    // This is a preference inside the contact constraints, not added root travel.
    if (f.move.name==='light') delta.y+=.23*blend;
    // Project the proposed hip shift into the common reachable volume of both
    // planted feet and the original chest. The hips alone travel; all joint lengths stay at bind.
    for (let j=0;j<96;j++) {
      let error=0;
      for (const i of [1,2,0]) {
        const {center,radius}=shells[i], d=ray.subVectors(delta,center).length();
        if (d>radius-1e-7) { error=Math.max(error,d-radius+1e-7); delta.copy(center).addScaledVector(ray,(radius-1e-7)/d); }
      }
      if (error<1e-7) break;
    }
    hip.position.add(delta); hip.updateWorldMatrix(false,true);
    reach(spine,goals[0],null,ends[0]);
    legs.forEach((leg,i)=>{
      const h=point(leg[0]), dir=v().subVectors(goals[i+1],h).normalize(), {old,pole}=knees[i];
      const reference=pole.applyQuaternion(q().setFromUnitVectors(old,dir)).add(h);
      reach(leg,goals[i+1],reference,ends[i+1]);
    });
  };
}
