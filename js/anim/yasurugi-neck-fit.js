import { Euler, Quaternion, MathUtils } from 'three';

const body = '2a8d062e2fd43479be4e323cc14c479076e9fe8faa84b1858ae5139aa3d48faf';
const standingHit = 'bb674177547496adb16d587d95a730c6b872e5be6237f1cef55598a8b49ef4b3';

// Standing Reaction only. Carry the nape back toward the raised right shoulder
// during the head dip. Leave the donor chin tuck and part of its gaze in place;
// this is a rotation about the existing pivot, not a shorter neck or a shrug.
export function fitYasurugiNeckTracks(clip, record) {
  if (record.targetSha256 !== body || record.source?.sha256 !== standingHit) return false;
  const neck = clip.tracks.find(t => t.name === 'Neck.quaternion');
  const head = clip.tracks.find(t => t.name === 'Head.quaternion');
  if (!neck || !head || neck.times.length !== head.times.length || !neck.times.every((t,i) => t === head.times[i])) return false;
  const full = new Quaternion().setFromEuler(new Euler(MathUtils.degToRad(-29), 0, MathUtils.degToRad(36), 'ZXY'));
  const q = new Quaternion(), n = new Quaternion(), h = new Quaternion(), fitted = new Quaternion(), keepGaze = new Quaternion();
  for (let i = 0; i < neck.times.length; i++) {
    const t = neck.times[i], w = MathUtils.smoothstep(t,.06,.25) * (1-MathUtils.smoothstep(t,.32,.55));
    if (!w) continue;
    const off = 4*i;
    n.fromArray(neck.values,off).normalize(); h.fromArray(head.values,off).normalize();
    fitted.copy(q.identity().slerp(full,w)).multiply(n);
    keepGaze.copy(fitted).invert().multiply(n).multiply(h);
    h.slerp(keepGaze,.73).toArray(head.values,off);
    fitted.toArray(neck.values,off);
  }
  return true;
}
