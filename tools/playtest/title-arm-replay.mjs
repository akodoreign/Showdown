// Drive the same Showcase used by main.toTitle(): default idle, two different
// real fighters facing inward, and the menu camera (no Match or VS substitute).
import assert from 'node:assert/strict';
import * as T from 'three';
import {Showcase} from '../../js/showcase.js';
import {BY_ID} from '../../js/roster.js';

export async function titleReplay(def,probeFor,leftFree,controls){
  const scene=new T.Scene(),camera=new T.PerspectiveCamera(36,16/9,.1,900),show=new Showcase(scene,camera),rows=[];
  const matrix=(o)=>controls.update(JSON.stringify(o.matrixWorld.elements.map(x=>Math.round(x*1e7))));
  // Both 150-frame breath and 330-frame sway return after 1,650 updates.
  try{for(const slot of [0,1]){
    const rival=BY_ID.yosai; // Both actors display; his intentional guard is a control.
    for(const mode of ['title','select','vs','ending']){
      show.start(mode);
      const solo=mode==='ending',actor=solo?0:slot;
      const opts=mode==='vs'?{state:'intro'}:solo?{state:slot?'intro':'win'}:{};
      if(solo){show.clear(1);await show.set(0,def,opts);}
      else await Promise.all([show.set(actor,def,opts),show.set(1-actor,rival,opts)]);
      for(let i=0;i<4;i++)await new Promise(setImmediate);
      assert.ok(show.has(0));assert.equal(show.has(1),!solo);
      const {lf,f}=show.slots[actor],foe=show.slots[1-actor]?.lf.model.getObjectByName('Body_Base');
      const mesh=lf.model.getObjectByName('Body_Base'),bones=mesh.skeleton.bones;
      const limb=leftFree?/^Left(Arm|ForeArm|Hand)/:/^Right(Arm|ForeArm|Hand)/;
      const keep=bones.filter(b=>mode!=='title'||!limb.test(b.name));
      const anchor=lf.model.getObjectByName('Hip_Saya'),gear=[];lf.model.traverse(o=>{if(/^(Held_|Hip_Saya|Back_Quiver)/.test(o.name))gear.push(o);});
      const probe=mode==='title'?probeFor(mesh,leftFree?/^Left(ForeArm|Hand)/:/^Right(ForeArm|Hand)/):null;
      const ticks=mode==='title'?1650:110;let max=0,bad=0,mm=Infinity,samples=0;
      for(let i=0;i<ticks;i++){
        show.update(1/60,(i+1)/60);assert.equal(f.facing,actor?-1:1);assert.equal(f.state,opts.state??'idle');
        scene.updateMatrixWorld(true);camera.updateMatrixWorld(true);
        if(mode==='title'){
          assert.ok(show.slots.every(s=>s.lf.root.visible));
          for(const [j,s] of show.slots.entries()){
            const p=s.lf.model.getObjectByName('Spine1').getWorldPosition(new T.Vector3()).project(camera);
            assert.ok((j?p.x:-p.x)>.25&&Math.abs(p.x)<1&&Math.abs(p.y)<1,'not on opposite sides of the menu');
          }
          const {crossings,gap}=probe();max=Math.max(max,crossings);bad+=Number(crossings>0);mm=Math.min(mm,gap*1000);samples++;
        }
        for(const b of keep)matrix(b);if(foe)for(const b of foe.skeleton.bones)matrix(b);
        for(const g of gear){if(anchor&&mode==='title'&&g!==anchor){
          assert.ok(g.matrixWorld.elements.every((v,k)=>Math.abs(v-anchor.matrixWorld.elements[k])<1e-6),'title blade not seated');
        }else matrix(g);controls.update(String(g.visible));}
      }
      if(mode==='title')rows.push({face:f.facing,phase:mode,ticks,samples,max,bad,mm});
    }
  }}finally{show.stop();show.disposeCache();}
  return rows;
}
