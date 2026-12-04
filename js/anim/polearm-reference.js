// Visual state map for a +Y-to-tip polearm. A future naginata supplies its own
// fitted hand sockets and butt length; these pose cues do not change combat.
import {MathUtils} from 'three';
const S=MathUtils.smoothstep;
export function polearmReference(){
  let mode, start=0, from, previous, withdraw=false, travel=0, lastX=0, lastZ=0;
  return function sample(state,move,mf,tick,x=0,z=0){
    const key=state==='attack'?move?.name:state==='blockstun'||state==='crouch'?'guard':state;
    if(!['intro','idle','walk','guard','win','heavy','crHeavy','light','medium'].includes(key)){mode=undefined;return null;}
    // Neutral has one low hand in all three states. Plant and walking rock
    // are independent: stopping returns to the diagonal, not to the floor.
    const neutral=key==='intro'||key==='idle'||key==='walk', end=move?move.startup+move.active:0;
    const back=key==='win'?1:key==='crHeavy'?S(mf,end,end+Math.min(12,move.recovery*.46)):0;
    if(key==='walk' && mode==='walk' && tick>=start)travel+=Math.hypot(x-lastX,z-lastZ);
    else travel=0;
    lastX=x;lastZ=z;
    const rock=key==='walk'?(1-Math.cos(travel*2*Math.PI/.85))*.5:0;
    const desired=[+neutral,+(key==='guard'||!!move),move?S(mf,0,move.startup):0,back,+(key==='intro'),rock];
    if(key!==mode||tick<start){
      withdraw=(key==='idle'||key==='walk') && mode==='heavy';
      from=mode && previous && key!=='intro'?previous.slice():desired.slice();
      start=tick;mode=key;
    }
    const stab=key==='light'||key==='medium';
    const ticks=key==='guard'?5:key==='heavy'||key==='crHeavy'?8:withdraw?21:14;
    const blend=state==='blockstun'?1:stab?S(mf,0,move.startup):S(tick-start+1,0,ticks);
    previous=desired.map((x,i)=>MathUtils.lerp(from[i],x,blend));return previous;
  };
}
