import * as THREE from 'three';
import { fitYasurugiRibTracks } from './yasurugi-rib-fit.js';
import { fitYasurugiNeckTracks } from './yasurugi-neck-fit.js';

// Showdown scales the bind vertices and all bone translations to the roster
// height when a fighter loads. Bring only lengths into those same arena units.
export function bindNativeMotion(model, record, { travel = true, upperBody = false } = {}) {
  if (record.format !== 'showdown.native-motion.v1') throw new Error('Unsupported native motion format');
  const shin = model.getObjectByName('LeftLeg'), foot = model.getObjectByName('LeftFoot');
  const scale = (shin.position.length() + foot.position.length()) / record.bindLegLength;
  if (!(scale > 0 && Number.isFinite(scale))) throw new Error('Invalid bind rig scale');
  const clip = THREE.AnimationClip.parse(record.clip);
  if (upperBody) fitYasurugiRibTracks(clip, record);
  if (upperBody) fitYasurugiNeckTracks(clip, record);
  const track = clip.tracks.find(t => t.name === 'Hips.position');
  for (let i = 0; i < track.times.length; i++) {
    for (let axis = 0; axis < 3; axis++) {
      const consume = (!travel && axis !== 1) ? record.rootTravel[i][axis] : 0;
      track.values[i * 3 + axis] = (track.values[i * 3 + axis] - consume) * scale;
    }
  }
  if (upperBody) clip.tracks=clip.tracks.filter(track=>/^(Spine|Neck|Head|(Left|Right)(Shoulder|Arm|ForeArm|Hand))/.test(track.name));
  // Match hitstop can render the same time repeatedly after the base pose is updated.
  // Write each sampled local transform on every call, including repeated times.
  const channels=clip.tracks.map(track=>{
    const [name,property]=track.name.split('.');
    const bone=model.getObjectByName(name);
    if(!bone || !['quaternion','position','scale'].includes(property))
      throw new Error('Missing native animation target '+track.name);
    return {target:bone[property],interpolant:track.createInterpolant()};
  });
  let original;
  return {
    clip, scale,
    sample(seconds) {
      if(!original) original=channels.map(({target})=>target.clone());
      const t=THREE.MathUtils.clamp(seconds,0,clip.duration);
      for(const {target,interpolant} of channels)target.fromArray(interpolant.evaluate(t));
      model.updateMatrixWorld(true);
    },
    dispose() {
      if(original) channels.forEach(({target},i)=>target.copy(original[i]));
      original=undefined;
    }
  };
}
