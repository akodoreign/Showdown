// Local choreography in Showdown hand-goal coordinates (forward, height, lateral).
// Progress comes from the simulation so contact can coincide with the first active frame.
import { clone, lerp, set, smooth } from './pose-math.js';

const strikes = {
  leftJab: [
    {oh:[.25,1.50,.19], twist:14},
    {oh:[.85,1.51,.07], twist:-22, lean:8, hx:.08},
  ],
  rightJab: [
    {wh:[.16,1.44,-.21], twist:-11},
    {wh:[.87,1.53,-.05], twist:30, lean:9, hx:.09},
  ],
  leftHook: [
    {oh:[.16,1.40,.43], twist:25, hy:-.16},
    {oh:[.51,1.54,-.23], twist:-37, lean:9, hx:.07},
  ],
  rightUppercut: [
    {wh:[.12,1.05,-.22], twist:-20, hy:-.27, lean:12},
    {wh:[.44,1.76,-.03], twist:29, hy:-.04, hx:.09},
  ],
};

export function unarmedStrike(home, move, frame) {
  const name = {light:'leftJab',medium:'rightJab',heavy:'leftHook',crHeavy:'rightUppercut'}[move.name];
  if (!name) return null;
  // Both feet retain the incoming guard's stance through the strike and its recovery.
  const [load, hit] = strikes[name].map(edit => set(clone(home), edit));
  if (move.crouch) {
    load.hy = Math.min(home.hy-.04, load.hy);
    hit.hy = Math.min(-.08, home.hy+.15);
  }
  const contact = move.startup + 1, coil = Math.max(1, Math.floor(contact * .51));
  if (frame < coil) return lerp(home, load, smooth(frame / coil));
  if (frame <= contact) return lerp(load, hit, smooth((frame - coil) / (contact - coil)));
  return lerp(hit, home, smooth((frame - contact) / Math.max(1, move.total - contact)));
}
