import { Quaternion } from 'three';

// These four upper-body overlays retarget onto Yasurugi's staggered sagittal
// spine pivots. Opposite local bends nearly cancel at the chest, yet pull
// adjacent rings of abdominal skin apart. Keep the original chest rotation
// and some segment-specific bend; don't move the hips or change the skin.
const target = '2a8d062e2fd43479be4e323cc14c479076e9fe8faa84b1858ae5139aa3d48faf';
const sources = new Set([
  '34a3f0c4d4a4ee55f87020bad88a369ad5c974c2c3a29b4e26a19ae5c45dbae4', // Great Sword Idle
  'bb674177547496adb16d587d95a730c6b872e5be6237f1cef55598a8b49ef4b3', // Reaction
  '3c38ea8cd7fa86da73e8ad1ce44ebc2c0d3fa63d92ce5b5d26e3014003d69fff', // Big Side Hit
  '65ea0ab6fc176916d0069a0dd6025adb735cfd199bb06676c8e250ec7a139882', // Kick To The Groin
]);

// Call once per freshly parsed upper-body binding, not on the cached record or
// a full-body motion-browser clip. The normal interpolants do all playback.
export function fitYasurugiRibTracks(clip, record) {
  if (record.targetSha256 !== target || !sources.has(record.source?.sha256)) return false;
  const tracks = ['Spine', 'Spine1', 'Spine2'].map(n => clip.tracks.find(t => t.name === n + '.quaternion'));
  if (tracks.some(t => !t || t.getValueSize() !== 4)) return false;
  const [a, b, c] = tracks, times = a.times;
  if ([b, c].some(t => t.times.length !== times.length || !times.every((x, i) => x === t.times[i]))) return false;
  const qa = new Quaternion(), qb = new Quaternion(), qc = new Quaternion();
  const chest = new Quaternion(), share = new Quaternion();
  for (let i = 0; i < times.length; i++) {
    const off = 4 * i;
    qa.fromArray(a.values, off).normalize(); qb.fromArray(b.values, off).normalize(); qc.fromArray(c.values, off).normalize();
    chest.copy(qa).multiply(qb).multiply(qc).normalize();
    share.identity().slerp(chest, 1 / 3);
    // Fitted on the front abdomen-to-rib span; full equalization compresses it.
    qa.slerp(share, .78); qb.slerp(share, .78);
    qc.copy(qa).multiply(qb).invert().multiply(chest).normalize();
    qa.toArray(a.values, off); qb.toArray(b.values, off); qc.toArray(c.values, off);
  }
  return true;
}
