// Stub for js/live-fighter.js — the Node recording harness's only visual module.
// Mirrors the shape js/game.js consumes: createFighterVisual(f, scene, view) -> sprite.
const meshStub = () => ({ position: { set() {} }, rotation: { z: 0 }, scale: { x: 1, y: 1, z: 1 }, userData: {} });
export function createFighterVisual() {
  return {
    update() {}, finishPortraitHair() {}, wearDamage() {}, dispose() {},
    dropped() { return meshStub(); }, projectile() { return meshStub(); },
  };
}
export const hasFighterModel = () => true;
export const liveMode = true;
export const loadWardrobe = () => Promise.resolve([]);
export const loadOutfitCatalog = () => Promise.resolve([]);
export const outfitsFor = () => [];
export const selectOutfit = (_id, c) => c ?? 'default';
export const loadFighters = () => Promise.resolve([null, { views: [null, null], dispose() {} }]);