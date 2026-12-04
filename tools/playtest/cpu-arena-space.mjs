// Ordinary stock CPU bouts, original spawn positions: record only actual fight positions, not declared intents.
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {registerHooks} from 'node:module';
import {Input} from '../../js/input.js';
import {ROSTER} from '../../js/roster.js';
import {STAGE_DEPTH,STAGE_HALF} from '../../js/fighter.js';
registerHooks({resolve(spec,ctx,next){if(spec==='./live-fighter.js')return {url:'data:text/javascript,export const createFighterVisual=()=>({})',shortCircuit:true};return spec==='three'?{url:new URL('../../vendor/three.module.js',import.meta.url).href,shortCircuit:true}:next(spec,ctx);}});
const {Match}=await import('../../js/game.js');
Object.defineProperty(globalThis,'localStorage',{value:{getItem:()=>null}});globalThis.addEventListener=()=>{};
const quiet=new Proxy({}, {get:()=>()=>{}});
test('CPU pairs fight across the width and depth instead of only following the opponent’s lane',t=>{
 const bouts=[]; const sides=[new Set(),new Set()];
 for(let i=0;i<ROSTER.length;i++){
  let seed=7301+i*127;const rng=t.mock.method(Math,'random',()=>((seed=(Math.imul(seed,1664525)+12345)>>>0)/4294967296));
  const mesh=()=>({scale:{x:1},rotation:{z:0},position:{set(){}},userData:{}}),fx=new Proxy({norm:quiet,projectileMesh:mesh,dropWeapon:mesh},{get:(o,k)=>o[k]??(()=>{})});
  let hits=0,diagonal=0;const outer=new Set(),cells=new Set();
  const m=new Match({p1:ROSTER[i],p2:ROSTER[(i+7)%ROSTER.length],cpu:{1:true,2:true},timer:60,difficulty:2},{input:new Input(),visuals:{views:[{},{}]},audio:quiet,scene:quiet,hud:quiet,fx,events:(k,e)=>{if(k==='hit'&&e.dmg>0)hits++;}});m.render=()=>{};
  for(let j=0;j<3800&&m.phase!=='ko'&&!m.over;j++){const prev=m.f.map(f=>[f.x,f.z]);m.step();if(m.phase!=='fight')continue;m.f.forEach((f,k)=>{assert.ok(Math.abs(f.x)<=STAGE_HALF+.0001&&Math.abs(f.z)<=STAGE_DEPTH+.0001);if(Math.abs(f.z)>=STAGE_DEPTH*.70){outer.add(Math.sign(f.z));sides[k].add(Math.sign(f.z));}const col=f.x< -STAGE_HALF/3?-1:f.x>STAGE_HALF/3?1:0;const row=f.z< -STAGE_DEPTH/3?-1:f.z>STAGE_DEPTH/3?1:0;cells.add(`${col},${row}`);if(f.state==='walk'&&Math.abs(f.x-prev[k][0])>.012&&Math.abs(f.z-prev[k][1])>.01)diagonal++;});} rng.mock.restore();bouts.push({outer:outer.size,cells:cells.size,hits,diagonal});
 }
 const result={bouts:bouts.length,outer:bouts.filter(b=>b.outer).length,bothDepthBands:bouts.filter(b=>b.outer===2).length,sixFloorZones:bouts.filter(b=>b.cells>=6).length,diagonalBouts:bouts.filter(b=>b.diagonal>=10).length,damageBouts:bouts.filter(b=>b.hits>=4).length,eachCpuVisitsBoth:sides.every(s=>s.size===2)};t.diagnostic(JSON.stringify(result));assert.ok(result.diagonalBouts>=10,'purposeful diagonal footwork across matchups');assert.ok(result.outer>=10&&result.bothDepthBands>=4&&result.eachCpuVisitsBoth,'use the near and far playable bands');assert.ok(result.sixFloorZones>=6,'spread in width as well as depth');assert.ok(result.damageBouts>=13,'both CPUs must still engage rather than endlessly circling');});
