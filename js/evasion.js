// Simulation ticks at 60 Hz. sf=0 is the press tick; intervals are [start, end).
// At sf=frames the fighter may act again. Distance is in stage meters.
export const EVADE = Object.freeze({
  dodge: Object.freeze({ frames: 18, invulnStart: 1, invulnEnd: 7, travelFrames: 10, distance: .78 }),
  roll:  Object.freeze({ frames: 28, invulnStart: 3, invulnEnd: 11, travelFrames: 17, distance: 1.45 }),
});
