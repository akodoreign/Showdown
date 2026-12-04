import { Quaternion } from 'three';

const target = '7f400f77004f00d67c438f8382f0d032bca1740107c5103afbac4a29f21bfeb4';
const reactions = new Set([
  'bb674177547496adb16d587d95a730c6b872e5be6237f1cef55598a8b49ef4b3', // standing
  '3c38ea8cd7fa86da73e8ad1ce44ebc2c0d3fa63d92ce5b5d26e3014003d69fff', // side
  '65ea0ab6fc176916d0069a0dd6025adb735cfd199bb06676c8e250ec7a139882', // low
]);

// The native recoil doubles back at Sachiko's offset waist pivots. Fitting the
// source keys alone changes the subsequent pitch trim and two-palm club mount.
// Instead redistribute the bend of the *already blended* native reaction. Keep
// the composed chest rotation (and thus hand spacing, grip and club heading).
export function sachikoRibFit(record, bones) {
  if (record.targetSha256 !== target || !reactions.has(record.source?.sha256)) return;
  const [lower, middle, upper] = ['Spine', 'Spine1', 'Spine2'].map(n => bones.get(n));
  if (!upper || !middle || !lower || upper.parent !== middle || middle.parent !== lower) return;
  const chest = new Quaternion(), share = new Quaternion();
  return weight => {
    if (!(weight > 0)) return;
    chest.copy(lower.quaternion).multiply(middle.quaternion).multiply(upper.quaternion).normalize();
    share.identity().slerp(chest, 1 / 3);
    const amount = .55 * weight;
    lower.quaternion.slerp(share, amount);
    middle.quaternion.slerp(share, amount);
    upper.quaternion.copy(lower.quaternion).multiply(middle.quaternion).invert().multiply(chest).normalize();
  };
}
