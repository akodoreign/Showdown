// Pose-vector helpers for the parameter poses in showdown-rig.json (hips, lean, hand goals, weapon angle, feet).
// Every value is a number or a short number array, so poses blend, extrapolate and add field by field.

export const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
export const smooth = t => { t = clamp(t, 0, 1); return t * t * (3 - 2 * t); };
export const easeOut = (t, k = 2) => 1 - Math.pow(1 - clamp(t, 0, 1), k);
export const easeIn = (t, k = 2) => Math.pow(clamp(t, 0, 1), k);
// eases in and out, overshooting to about 1+o near t=.7, then settles at 1 (no jump on the first frame)
export const coilEase = (t, o = .1) => { t = clamp(t, 0, 1); return smooth(t) + o * Math.sin(Math.PI * t) * t * t; };
// overshoots to 1+o around t=.7 and settles at 1
export const backOut = (t, o = .12) => { t = clamp(t, 0, 1); return easeOut(t, 3) + o * Math.sin(Math.PI * t) * t; };

export function clone(p) {
  const out = {};
  for (const k in p) out[k] = Array.isArray(p[k]) ? p[k].slice() : p[k];
  return out;
}

// Unclamped linear blend: t > 1 extrapolates past b (follow-through), t < 0 backs away from b (anticipation).
export function lerp(a, b, t) {
  const out = {};
  for (const k in a) {
    const x = a[k], y = b[k] ?? x;
    out[k] = Array.isArray(x) ? x.map((v, i) => v + ((y[i] ?? v) - v) * t) : x + (y - x) * t;
  }
  return out;
}

// Adds a sparse delta in place: {lean: 4, wh: [0, .01, 0]}.
export function add(p, d, s = 1) {
  for (const k in d) {
    if (!(k in p)) continue;
    if (Array.isArray(p[k])) d[k].forEach((v, i) => { p[k][i] += v * s; });
    else p[k] += d[k] * s;
  }
  return p;
}

// Overwrites fields with a sparse set, blended by w.
export function set(p, d, w = 1) {
  for (const k in d) {
    if (!(k in p)) continue;
    if (Array.isArray(p[k])) d[k].forEach((v, i) => { if (v != null) p[k][i] += (v - p[k][i]) * w; });
    else p[k] += (d[k] - p[k]) * w;
  }
  return p;
}

// Keeps extrapolated poses inside what the retarget can use sensibly.
export function sane(p) {
  p.gripW = clamp(p.gripW, 0, 1);
  p.fall = clamp(p.fall, -95, 95);
  p.hy = clamp(p.hy, -.62, .3);
  for (const f of [p.fl, p.fr]) f[1] = clamp(f[1], .05, .95);
  p.head[0] = clamp(p.head[0], -35, 35);
  return p;
}
