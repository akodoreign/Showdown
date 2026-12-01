// Mesh topology helpers for the runtime fit: welded vertex ids, neighbour lists, a spatial hash, weight smoothing.
// Generated meshes split vertices along UV seams, so neighbours are found on welded positions.

// One id per distinct position (0.05 mm grid); returns { id: Int32Array(vertex -> welded id), count }.
export function weld(position) {
  const n = position.count, a = position.array, id = new Int32Array(n), seen = new Map();
  let count = 0;
  for (let i = 0; i < n; i++) {
    const k = Math.round(a[i*3]*2e4) + ',' + Math.round(a[i*3+1]*2e4) + ',' + Math.round(a[i*3+2]*2e4);
    let w = seen.get(k);
    if (w === undefined) { w = count++; seen.set(k, w); }
    id[i] = w;
  }
  return { id, count };
}

// Neighbour lists on welded ids (CSR).
export function neighbours(geometry, welded) {
  const { id, count } = welded;
  const index = geometry.index ? geometry.index.array : null;
  const tris = index ? index.length/3 : geometry.getAttribute('position').count/3;
  const deg = new Int32Array(count+1);
  const edges = [];
  for (let t = 0; t < tris; t++) {
    const v = index ? [index[t*3], index[t*3+1], index[t*3+2]] : [t*3, t*3+1, t*3+2];
    for (let k = 0; k < 3; k++) {
      const a = id[v[k]], b = id[v[(k+1)%3]];
      if (a === b) continue;
      edges.push(a, b);
      deg[a]++; deg[b]++;
    }
  }
  const start = new Int32Array(count+1);
  for (let i = 0; i < count; i++) start[i+1] = start[i] + deg[i];
  const fill = start.slice(0, count), list = new Int32Array(start[count]);
  for (let e = 0; e < edges.length; e += 2) {
    const a = edges[e], b = edges[e+1];
    list[fill[a]++] = b; list[fill[b]++] = a;
  }
  return { start, list, count };
}

// Laplacian smoothing of dense per-vertex weights (rows of `bones` floats) on the welded graph.
// `link(a, b)` (optional, welded ids) says whether two neighbours may share weight.
export function smoothWeights(rows, bones, welded, graph, iterations, amount = .5, link = null) {
  const { id, count } = welded, { start, list } = graph;
  let w = new Float32Array(count*bones), seen = new Uint8Array(count);
  for (let i = 0; i < id.length; i++) {
    if (seen[id[i]]) continue;
    seen[id[i]] = 1;
    w.set(rows.subarray(i*bones, i*bones+bones), id[i]*bones);
  }
  let next = new Float32Array(w.length);
  for (let it = 0; it < iterations; it++) {
    for (let v = 0; v < count; v++) {
      const o = v*bones, s = start[v], e = start[v+1];
      let m = 0;
      for (let j = s; j < e; j++) if (!link || link(v, list[j])) m++;
      if (!m) { for (let b = 0; b < bones; b++) next[o+b] = w[o+b]; continue; }
      const k = amount/m;
      for (let b = 0; b < bones; b++) {
        let sum = 0;
        for (let j = s; j < e; j++) if (!link || link(v, list[j])) sum += w[list[j]*bones+b];
        next[o+b] = w[o+b]*(1-amount) + sum*k;
      }
    }
    [w, next] = [next, w];
  }
  for (let i = 0; i < id.length; i++) rows.set(w.subarray(id[i]*bones, id[i]*bones+bones), i*bones);
}

// Uniform spatial hash over a flat xyz array.
export class PointGrid {
  constructor(points, cell) {
    this.points = points; this.cell = cell; this.map = new Map();
    for (let i = 0; i < points.length/3; i++) {
      const k = this.key(Math.floor(points[i*3]/cell), Math.floor(points[i*3+1]/cell), Math.floor(points[i*3+2]/cell));
      const l = this.map.get(k);
      if (l) l.push(i); else this.map.set(k, [i]);
    }
  }
  key(x, y, z) { return ((x+512)*1024 + (y+512))*1024 + (z+512); }
  // nearest point (index) within radius satisfying accept(i), or -1
  nearest(x, y, z, radius, accept = null) {
    const c = this.cell, p = this.points, X = Math.floor(x/c), Y = Math.floor(y/c), Z = Math.floor(z/c);
    let best = -1, bestD = radius*radius;
    for (let r = 0; r <= Math.ceil(radius/c); r++) {
      // search shells outward; stop once a shell can no longer beat the best distance
      if (best >= 0 && (r-1)*c > Math.sqrt(bestD)) break;
      for (let i = -r; i <= r; i++) for (let j = -r; j <= r; j++) for (let k = -r; k <= r; k++) {
        if (Math.max(Math.abs(i), Math.abs(j), Math.abs(k)) !== r) continue;
        const l = this.map.get(this.key(X+i, Y+j, Z+k));
        if (!l) continue;
        for (const v of l) {
          const dx = p[v*3]-x, dy = p[v*3+1]-y, dz = p[v*3+2]-z, d = dx*dx+dy*dy+dz*dz;
          if (d < bestD && (!accept || accept(v))) { bestD = d; best = v; }
        }
      }
    }
    return best;
  }
}

// Area-weighted vertex normals, shared across welded duplicates.
export function weldedNormals(geometry, welded) {
  const a = geometry.getAttribute('position').array, { id, count } = welded;
  const index = geometry.index ? geometry.index.array : null;
  const tris = index ? index.length/3 : a.length/9, acc = new Float32Array(count*3);
  for (let t = 0; t < tris; t++) {
    const i0 = index ? index[t*3] : t*3, i1 = index ? index[t*3+1] : t*3+1, i2 = index ? index[t*3+2] : t*3+2;
    const ux = a[i1*3]-a[i0*3], uy = a[i1*3+1]-a[i0*3+1], uz = a[i1*3+2]-a[i0*3+2];
    const vx = a[i2*3]-a[i0*3], vy = a[i2*3+1]-a[i0*3+1], vz = a[i2*3+2]-a[i0*3+2];
    const nx = uy*vz-uz*vy, ny = uz*vx-ux*vz, nz = ux*vy-uy*vx;
    for (const v of [i0, i1, i2]) { const w = id[v]*3; acc[w] += nx; acc[w+1] += ny; acc[w+2] += nz; }
  }
  // closed meshes may be wound inward: orient the normals away from the centroid
  let cx = 0, cy = 0, cz = 0;
  for (let i = 0; i < id.length; i++) { cx += a[i*3]; cy += a[i*3+1]; cz += a[i*3+2]; }
  cx /= id.length; cy /= id.length; cz /= id.length;
  let flux = 0;
  for (let i = 0; i < id.length; i++) { const w = id[i]*3; flux += acc[w]*(a[i*3]-cx) + acc[w+1]*(a[i*3+1]-cy) + acc[w+2]*(a[i*3+2]-cz); }
  const sign = flux < 0 ? -1 : 1;
  const out = new Float32Array(id.length*3);
  for (let i = 0; i < id.length; i++) {
    const w = id[i]*3, l = (Math.hypot(acc[w], acc[w+1], acc[w+2]) || 1)*sign;
    out[i*3] = acc[w]/l; out[i*3+1] = acc[w+1]/l; out[i*3+2] = acc[w+2]/l;
  }
  return out;
}
