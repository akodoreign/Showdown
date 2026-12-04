import * as T from 'three';

// Open ink contours; no filled plates, skin weights, collision or combat flags.
export function mountKatsuoInk(model, fighter, height) {
  if(fighter.def.id!=='katsuo')return null;
  const ink=new T.MeshBasicMaterial({color:0x341b43,transparent:true,opacity:.21,depthWrite:false,toneMapped:false});
  const strokes=[];
  model.updateWorldMatrix(true,true);
  function stroke(joint,name,points){
    const bone=model.getObjectByName(joint),center=model.worldToLocal(bone.getWorldPosition(new T.Vector3()));
    const coords=points.map(p=>bone.worldToLocal(model.localToWorld(new T.Vector3(...p).multiplyScalar(height).add(center))));
    const curve=new T.CatmullRomCurve3(coords,false,'centripetal');
    const mesh=new T.Mesh(new T.TubeGeometry(curve,24,height*.0024,5,false),ink);
    mesh.name=name;mesh.renderOrder=2;bone.add(mesh);strokes.push(mesh);
  }
  // Each open shoulder crest follows its arm; a separate split breast line follows the ribcage.
  for(const [side,s] of [['Left',1],['Right',-1]]){
    const reflect=points=>points.map(([x,y,z])=>[s*x,y,z]);
    stroke(side+'Arm','Aura_InkShoulder_'+side[0],reflect([[-.035,.052,.038],[.012,.059,.062],[.057,.027,.048],[.064,-.016,.000],[.057,-.027,-.040],[.026,.011,-.064]]));
    stroke('Spine2','Aura_InkBreast_'+side[0],reflect([[.117,.023,.021],[.095,.007,.067],[.060,-.016,.092],[.012,-.028,.102]]));
  }
  return {update(){const move=fighter.state==='attack'&&fighter.move;
    const envelope=move?.special?T.MathUtils.smoothstep(Math.min(fighter.mf/5,(move.total-fighter.mf)/7),0,1):0;
    ink.opacity=.21+.54*envelope; ink.color.setRGB(.034+.105*envelope,.011+.016*envelope,.055+.105*envelope);
  },dispose(){for(const mesh of strokes){mesh.removeFromParent();mesh.geometry.dispose();}ink.dispose();}};
}
