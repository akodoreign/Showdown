// Per-move poses for every special and super (keyed by the move id in js/roster.js), so each reads as its own
// silhouette at the fight camera. `base` picks the bank keys (supers default to their own anim instead of the shared
// super_w / super_s), `w` / `s` are sparse edits for the wind-up and the strike.
// Pose fields: hx hip forward, hy hip height (< 0 lower), lean (+ forward), twist (+ toward the opponent), tilt,
// head [pitch, yaw], wh / oh hand goals [forward, up, side (- = right)], wa weapon angle (0 up, 90 forward, 180 down,
// < 0 behind), wy weapon yaw, fl / fr feet [forward, lift].

const lunge = (reach = .82) => ({ hx: .28, hy: -.32, lean: 32, twist: 40, wh: [reach, 1.22, -.04], wa: 92, wy: -45, fl: [-.62], fr: [.74], head: [0, 20] });
const coil = { hy: -.4, lean: 34, twist: -14, fl: [-.55], fr: [.5], head: [14, 6] };
const roar = { hy: -.24, lean: -20, twist: -10, head: [-30, 0], wh: [.3, 1.5, -.46], oh: [.3, 1.5, .46], gripW: 0, wa: 150, fl: [-.42], fr: [.36] };
const rise = { hy: .02, lean: -16, twist: -10, wh: [.32, 1.98, 0], wa: 4, fl: [-.08, .45], fr: [.18, .32], head: [-18, 6] };
const crouchRise = { hy: -.38, lean: 26, wa: 120, fl: [-.4], fr: [.36] };
const whirlW = { hy: -.24, lean: 8, twist: -60, wa: 92, wy: 150, wh: [.1, 1.16, -.3], fl: [-.42], fr: [.34] };
const whirlS = { hx: .16, hy: -.26, lean: 18, twist: 60, wa: 104, wy: -140, wh: [.5, 1.14, .38], fl: [-.48], fr: [.5] };
const flurryW = { hy: -.22, lean: 12, twist: -48, wa: 96, wy: 118, wh: [.06, 1.24, -.3] };
const flurryS = { hx: .2, hy: -.26, lean: 26, twist: 48, wa: 112, wy: -96, wh: [.72, 1.08, .08], fr: [.58], fl: [-.5] };
const kneelPray = { hy: -.42, lean: 14, twist: -6, head: [22, 0], wh: [.27, 1.3, -.04], oh: [.28, 1.32, .03], gripW: 0, wa: 6, fl: [-.34], fr: [.18] };

export const MOVES = {
  // Hiruma Natsuko -- yari
  spearthrow: { w: { hy: -.12, lean: -16, twist: -46, wh: [-.24, 1.56, -.16], wa: 84, gripW: 0, oh: [.5, 1.48, .2], fl: [-.48], fr: [.32], head: [0, 22] },
    s: { hx: .18, hy: -.14, lean: 26, twist: 34, wh: [.8, 1.46, 0], wa: 96, gripW: 0, oh: [-.22, 1.1, .26], fl: [-.44, .22], fr: [.58] } },
  razor: { w: { hx: -.16, hy: -.18, lean: -8, twist: -32, wh: [.3, 1.32, -.06], wa: 8, fl: [-.46], fr: [.12] },
    s: { hx: .22, hy: -.24, lean: 24, twist: 30, wh: [.86, 1.2, 0], wa: 92, fl: [-.5], fr: [.62] } },
  yarileap: { w: crouchRise, s: rise },
  trollbreaker: { w: { hx: .1, hy: -.2, lean: 22, twist: -20, oh: [.74, 1.3, .1], gripW: 0, wa: 140 },
    s: { hy: -.02, lean: -26, twist: -44, wh: [.1, 1.72, -.12], oh: [.1, 1.76, .12], gripW: 0, wa: -30, head: [-22, 0], fl: [-.36], fr: [.24] } },
  veil: { base: ['spin_w', 'spin_s'], w: whirlW, s: whirlS },

  // Kakita Rensei -- iai duelist
  focus: { w: { head: [22, 0], hy: -.16 }, s: { hy: -.34, lean: 32, head: [14, 0], fl: [-.48], fr: [.42] } },
  iaistrike: { w: coil, s: lunge(.8) },
  thrown_tanto: { w: { hy: -.14, lean: 6, twist: -36, oh: [-.16, 1.52, .3], head: [0, 20] },
    s: { hx: .1, hy: -.16, lean: 20, twist: 30, oh: [.82, 1.44, .2], fr: [.46] } },
  falcon: { w: crouchRise, s: rise },
  nothought: { w: { ...coil, hy: -.46, lean: 40, head: [22, 0] }, s: { ...lunge(.9), hx: .38, hy: -.4, lean: 36, twist: 52, fr: [.9], fl: [-.74] } },

  // Kitsuki Gendo -- bo + jitte
  deduce: { s: { oh: [.15, 1.62, .06], head: [12, -6], lean: 4, wa: 100, wh: [.24, 1.04, -.12] } },
  niten: { w: { twist: -20, wh: [.56, 1.2, -.1], wa: 96, oh: [.08, 1.18, .26] }, s: { twist: 32, hx: .12, wh: [.1, 1.14, -.26], wa: 60, oh: [.8, 1.32, .1], lean: 20 } },
  interrogate: { s: { oh: [.84, 1.56, .04], lean: 16, head: [-6, 16], wa: 100, wh: [.22, 1.04, -.12], fr: [.4] } },
  thunder: { w: crouchRise, s: rise },
  river: { base: ['flurry_w', 'flurry_s'], w: { ...flurryW, oh: [.2, 1.3, .24] }, s: { ...flurryS, oh: [.76, 1.28, .14] } },

  // Akodo Shizue -- tactician
  command: { s: { oh: [.66, 1.78, .1], head: [-12, 0], lean: -8, hy: -.04, fr: [.32] } },
  lioncharge: { w: { hy: -.28, lean: 22, twist: -20, wh: [0, 1.06, -.16], wa: 92, fl: [-.5], fr: [.3] }, s: { ...lunge(.88), lean: 30 } },
  soulroar: { w: { hy: -.1, lean: 10, head: [10, 0] }, s: roar },
  strikefire: { w: crouchRise, s: rise },
  finallesson: { base: ['heavy_w', 'heavy_s'], w: { hy: 0, lean: -18, twist: -24, wh: [-.06, 1.78, -.05], wa: -92, fl: [-.34], fr: [.22] },
    s: { hx: .28, hy: -.38, lean: 38, twist: 14, wh: [.72, .88, 0], wa: 134, fl: [-.6], fr: [.7] } },

  // Isawa Haruki -- shugenja
  osanowo: { w: { hy: -.16, lean: -8, twist: -30, oh: [.08, 1.32, .12], wa: 18, wh: [.1, 1.1, -.24], head: [-10, 10] },
    s: { hx: .12, hy: -.14, lean: 18, twist: 20, oh: [.78, 1.42, .1], wa: 20, wh: [.06, 1.12, -.26], fr: [.46] } },
  bowater: { w: { wh: [-.04, 1.76, -.06], wa: -70, lean: -16 }, s: { hx: .14, hy: -.3, lean: 32, wh: [.66, .8, 0], wa: 118, fr: [.56] } },
  tempest: { w: { hy: -.3, lean: 10, wa: 90, wy: -90, wh: [.18, 1.5, -.1] }, s: { hy: .02, lean: -10, wa: 90, wy: 90, wh: [.16, 1.9, -.1], head: [-16, 0], fl: [-.1, .3], fr: [.12, .4] } },
  innerpeace: { w: { hy: -.22, head: [12, 0] }, s: kneelPray },
  voidbolt: { base: ['cast_w', 'cast_s'], w: { hy: -.06, lean: -16, oh: [.1, 1.92, .16], wh: [.1, 1.86, -.12], wa: 2, head: [-22, 0] },
    s: { hx: .16, hy: -.2, lean: 24, oh: [.82, 1.46, .12], wh: [.72, 1.42, -.1], wa: 90, fl: [-.5], fr: [.52] } },

  // Shosuro Mitsue -- shinobi
  shuriken: { w: { hy: -.22, lean: 10, twist: -42, oh: [-.06, 1.46, .3], head: [0, 18] }, s: { hy: -.24, lean: 22, twist: 36, oh: [.84, 1.3, .26], fr: [.42] } },
  metsubishi: { w: { oh: [.2, 1.5, .1], head: [6, 0], hy: -.12 }, s: { oh: [.64, 1.52, .1], lean: 12, head: [-6, 0], fr: [.36] } },
  poisonededge: { w: { hy: -.38, lean: 32, twist: -20, wh: [.04, 1.0, -.2], wa: 170, fl: [-.54], fr: [.36] }, s: { ...lunge(.92), wa: 112 } },
  vanish: { w: { hy: -.46, lean: 30, oh: [.26, 1.42, .05], wh: [.2, 1.4, -.05], head: [16, 0] } },
  nosoul: { base: ['flurry_w', 'flurry_s'], w: { ...flurryW, wa: 176, wy: 0, wh: [.1, 1.42, -.2] }, s: { ...flurryS, wa: 140, wy: -30 } },

  // Ide Tamotsu -- archer-diplomat (wh = bow hand)
  bartercoin: { w: { oh: [.0, 1.1, .2], head: [6, 10] }, s: { oh: [.72, 1.52, .1], head: [-6, 12], lean: 8, wh: [.2, 1.0, -.1], wa: 10 } },
  wordspeace: { s: { wh: [.2, 1.56, -.5], oh: [.2, 1.56, .5], head: [-12, 0], hy: 0, lean: -10 } },
  veilmoves: { w: { hx: -.26, hy: -.3, lean: -10, twist: -46, wh: [.3, 1.3, -.06], wa: 6 }, s: { hx: .18, hy: -.2, lean: 18, twist: 28, wh: [.7, 1.2, 0], wa: 70 } },
  kirin: { base: ['openarms_w', 'openarms_s'], w: { ...kneelPray, wa: 10 }, s: { hy: .02, lean: -16, wh: [.1, 1.86, -.36], oh: [.1, 1.86, .36], head: [-26, 0], wa: 0 } },

  // Sayo -- wave-woman herbalist
  windtech: { w: { ...coil, hy: -.3, lean: 26 }, s: lunge(.8) },
  bitterroot: { w: { oh: [-.16, .96, .26], lean: -4, hy: -.14, twist: -20 }, s: { oh: [.56, 1.62, .16], lean: -8, head: [-16, 0], hy: -.04 } },
  fielddressing: { w: { hy: -.2, head: [14, 0] }, s: { hy: -.36, lean: 18, head: [22, 0], oh: [.3, 1.18, .05], wh: [.3, 1.14, -.05], fl: [-.36], fr: [.18] } },
  wolfsbite: { w: { hx: -.12, hy: -.34, lean: 18, twist: -30, fl: [-.5], fr: [.1] }, s: { ...lunge(.76), hy: -.36 } },
  dashed: { base: ['flurry_w', 'flurry_s'], w: flurryW, s: flurryS },

  // Togashi Yosai -- tattooed monk (fists)
  dragonbreath: { w: { hy: -.32, lean: -6, wh: [.1, 1.1, -.1], oh: [.1, 1.1, .1], fl: [-.42], fr: [.42], head: [-6, 0] },
    s: { hy: -.3, lean: 8, wh: [.58, 1.42, -.07], oh: [.58, 1.46, .07], fl: [-.44], fr: [.44], head: [-8, 0] } },
  arrowroot: { s: kneelPray },
  firefist: { w: { hy: -.36, lean: 20, wh: [.1, .95, -.14] }, s: { hy: .06, lean: -12, wh: [.36, 1.98, -.06], twist: 26, fr: [.3, .32], fl: [-.2] } },
  raven: { w: { oh: [-.06, 1.06, .2], twist: -30, hy: -.16 }, s: { hx: .16, hy: -.18, lean: 22, oh: [.88, 1.46, .05], twist: 28, fr: [.5] } },
  tattoodragon: { base: ['breath_w', 'breath_s'], w: { hy: -.42, lean: 6, wh: [.44, 1.42, .05], oh: [.44, 1.44, -.05], head: [16, 0], fl: [-.46], fr: [.42] },
    s: { hy: -.32, lean: 14, wh: [.74, 1.68, -.12], oh: [.74, 1.18, .12], head: [-10, 0], fl: [-.52], fr: [.52] } },

  // Hida Sachiko -- tetsubo veteran
  mountain: { s: { hy: -.04, lean: -6, wh: [.44, 1.16, -.1], oh: [.44, 1.2, 0], wa: 166, head: [-10, 0], fl: [-.32], fr: [.3] } },
  pincers: { base: ['heavy_w', 'heavy_s'] },
  tetsubocrush: { w: crouchRise, s: { ...rise, wh: [.3, 1.92, 0] } },
  notfall: { base: ['slam_w', 'slam_s'], w: { lean: -24, wh: [-.12, 1.82, -.05], wa: -104 } },

  // Kakita Yasurugi -- the silent blade
  wayofcrane: { w: { ...coil, hy: -.3, lean: 26 }, s: { ...lunge(.84), hy: -.24, wh: [.84, 1.3, -.1], wa: 86, twist: 46 } },
  firststance: { w: { hy: -.34, lean: 28, head: [14, 0] }, s: { ...lunge(.82), hy: -.3 } },
  victorywind: { w: crouchRise, s: rise },
  heavens: { w: { wa: -64, wh: [-.04, 1.74, -.06], lean: -14 }, s: { hx: .2, hy: -.28, lean: 30, wh: [.72, 1.0, 0], wa: 120, fr: [.56] } },
  onestrike: { base: ['iai_w', 'iai_s'], w: { ...coil, hy: -.4, lean: 34, head: [24, 0] },
    s: { ...lunge(.92), hx: .42, hy: -.38, wh: [.92, 1.2, -.14], wa: 100, twist: 56, fr: [.92], fl: [-.78], head: [0, 26] } },

  // Akodo Shogen -- the old lion
  furywithoutend: { w: flurryW, s: flurryS },
  soulsroar: { w: { hy: -.12, lean: 12, head: [12, 0] }, s: { ...roar, hy: -.3, head: [-32, 0] } },
  matsuvengeance: { w: { wa: -96, wh: [-.06, 1.82, -.05], lean: -18 }, s: { hx: .3, hy: -.42, lean: 40, wh: [.76, .86, 0], wa: 138, fr: [.72], fl: [-.6] } },
  strikingfire: { w: crouchRise, s: rise },
  readfield: { base: ['flurry_w', 'flurry_s'], w: { ...flurryW, hy: -.28 }, s: { ...flurryS, hy: -.32 } },

  // Togashi Akuro -- the tattooed traitor (fists)
  crabtattoo: { w: { hy: -.1, head: [8, 0] }, s: { hy: -.26, lean: 16, wh: [.46, 1.36, .05], oh: [.46, 1.38, -.05], head: [12, 0], fl: [-.42], fr: [.36] } },
  wasptattoo: { s: { oh: [.62, 1.62, .26], wh: [-.1, 1.0, -.36], twist: -32, head: [-10, 16], hy: -.1 } },
  tigertattoo: { w: { hy: -.46, lean: 40, wh: [.5, 1.0, -.2], oh: [.5, 1.02, .2], head: [-10, 0], fl: [-.5], fr: [.4] },
    s: { hy: -.08, lean: 30, wh: [.82, 1.6, -.15], oh: [.82, 1.62, .15], fl: [-.3, .4], fr: [.3, .3] } },
  voidfist: { w: { hy: -.36, lean: 20, wh: [.1, .95, -.14] }, s: { hy: .06, lean: -12, wh: [.36, 1.98, -.06], twist: 26, fr: [.3, .32], fl: [-.2] } },
  kharmic: { base: ['flurry_w', 'flurry_s'], w: { hy: -.24, lean: 10, twist: -44, wh: [-.1, 1.26, -.26], oh: [.4, 1.4, .14] },
    s: { hx: .22, hy: -.26, lean: 26, twist: 42, wh: [.96, 1.4, 0], oh: [.1, 1.2, .26], fr: [.6], fl: [-.52] } },

  // Chihaya the Quick -- pirate (kodachi)
  galerush: { w: { ...flurryW, wa: 70, wy: 40 }, s: { ...flurryS, wa: 92, wy: -20, oh: [.1, 1.36, .26] } },
  piratecharm: { s: { oh: [0, 1.04, .3], wh: [.3, 1.42, -.1], wa: 18, head: [-6, 16], tilt: 8, hy: -.04 } },
  thrownet: { w: { oh: [-.12, 1.62, .26], wh: [-.1, 1.56, -.2], lean: -10, twist: -30 }, s: { oh: [.72, 1.52, .32], wh: [.7, 1.48, -.3], lean: 18, twist: 10, fr: [.46] } },
  sprayflip: { w: crouchRise },
  quick: { base: ['flurry_w', 'flurry_s'], w: { ...flurryW, wa: 70, wy: 60 }, s: { ...flurryS, wa: 96, wy: -40, hx: .26 } },

  // Katsuo the White Brother -- maho-tsukai (nodachi)
  bloodink: { w: { oh: [.24, 1.46, .1], wh: [.2, 1.0, -.16], wa: 162, head: [6, 0] }, s: { oh: [.82, 1.42, .14], lean: 16, wh: [.2, 1.0, -.16], wa: 160, fr: [.42] } },
  drainblood: { s: { oh: [.78, 1.52, .1], head: [-8, 0], lean: 14, wa: 160, wh: [.2, 1.0, -.16] } },
  fakecharm: { s: { oh: [.36, 1.52, .1], head: [-4, -10], tilt: 10, wa: 160, wh: [.2, 1.0, -.16] } },
  taint: { w: { oh: [.06, 1.9, .16], wh: [.1, 1.86, -.1], wa: 178, lean: -14, head: [-22, 0] }, s: { hy: -.32, lean: 22, wh: [.56, 1.0, 0], oh: [.5, 1.02, .06], wa: 176 } },
  tide: { base: ['heavy_w', 'heavy_s'], w: { wa: -30, wh: [.04, 1.86, -.1], lean: -16, hy: 0 },
    s: { hx: .26, hy: -.36, lean: 36, wa: 130, wh: [.76, .92, 0], fr: [.7], fl: [-.58] } },
};
