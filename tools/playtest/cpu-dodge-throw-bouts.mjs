// Real Match, raw keyboard polling, command readers and fighters; no models, GPU or browser.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { registerHooks } from 'node:module';
import { Input, DEFAULT_KEYS } from '../../js/input.js';
import { ROSTER } from '../../js/roster.js';

registerHooks({resolve(spec,ctx,next) {
  if (spec === './live-fighter.js') return {url:'data:text/javascript,export const createFighterVisual = () => ({})',shortCircuit:true};
  return spec === 'three' ? {url:new URL('../../vendor/three.module.js',import.meta.url).href,shortCircuit:true} : next(spec,ctx);
}});
const { Match } = await import('../../js/game.js');
Object.defineProperty(globalThis, 'localStorage', {value:{getItem:()=>null}});
globalThis.addEventListener = () => {};
const quiet = new Proxy({}, {get:() => () => {}});

// Unscripted normal-difficulty CPU bouts. Seed randomness for reproducibility; never inject intents or actions.
test('CPU opponents sidestep and finish two-input throws in ordinary roster bouts',t=>{
 const mesh=()=>({scale:{x:1},rotation:{z:0},position:{set(){}},userData:{}});
 const fx=new Proxy({norm:{emit(){}},projectileMesh:mesh,dropWeapon:mesh},{get:(obj,k)=>obj[k]??(()=>{})});
 const scored=[];
 for(let i=0;i<ROSTER.length;i++){
  let seed=7301+i*127; const random=t.mock.method(Math,'random',()=>((seed=(Math.imul(seed,1664525)+12345)>>>0)/4294967296));
  const p1=ROSTER[i],p2=ROSTER[(i+7)%ROSTER.length], scores={dodge:0,roll:0,rollAway:0,toss:0};
  const m=new Match({p1,p2,cpu:{1:true,2:true},timer:60,difficulty:2},{input:new Input(),visuals:{views:[{},{}]},audio:quiet,scene:quiet,hud:quiet,fx,events:(name,e)=>{if(name==='hit'&&e.move==='throw'&&e.dmg>0)scores.toss++;}});
  const away=[false,false];m.render=()=>{};for(let j=0;j<3800 && m.phase!=='ko'&&!m.over;j++){
   const prev=m.f.map(f=>f.state), xs=m.f.map(f=>f.x);
   m.step();
   m.f.forEach((f,k)=>{
    if(prev[k]!==f.state && ['dodge','roll'].includes(f.state)) scores[f.state]++;
    if(f.state!=='roll'){away[k]=false;return;}
    // Count once, on actual root travel away from the opponent, not on the AI's input.
    if(prev[k]==='roll' && !away[k] && f.evadeDir===-1 && (f.x-xs[k])*Math.sign(xs[k]-xs[1-k])>0){
     scores.rollAway++;away[k]=true;
    }
   });
  }random.mock.restore();scored.push(scores);
 }
 const result=Object.fromEntries(['dodge','roll','rollAway','toss'].map(key=>[key,{bouts:scored.filter(s=>s[key]>0).length,total:scored.reduce((n,s)=>n+s[key],0)}]));
 t.diagnostic(JSON.stringify(result));assert.ok(result.rollAway.bouts>=3,'actual retreat rolls across matchups');assert.ok(result.dodge.bouts>=8,'sidesteps should be visible across matchups');assert.ok(result.toss.bouts>=11,'completed throws should be visible across matchups');
});