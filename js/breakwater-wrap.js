// Bind-space visual correction, carried only by the newly tailored Breakwater package.
// The native GLB, cached mesh, skeleton, materials and other actors remain untouched.
export function mountBreakwaterWrap(body, holder, fighter, outfit, scale) {
  if (fighter !== 'natsuko' || outfit !== '03-breakwater-watch') return;
  const patch = holder.children.find(o => o.userData.wardrobeSlot === 'torso' && o.geometry.userData.breakwaterWrap)?.geometry.userData.breakwaterWrap;
  if (!patch) return; // Older, uncompressed outfit bytes need the original body.
  const base = body.geometry, position = base.attributes.position;
  if (patch.version !== 1 || patch.vertexCount !== position.count) throw Error('Breakwater wrap: incompatible body');
  const owned = base.clone();
  try {
    const p = owned.attributes.position, n = owned.attributes.normal;
    for (const [i,x,y,z,dz] of patch.positions) {
      if (!Number.isInteger(i) || i < 0 || i >= p.count || !(dz <= 0 && dz >= -.065) ||
          Math.max(Math.abs(p.getX(i)/scale-x),Math.abs(p.getY(i)/scale-y),Math.abs(p.getZ(i)/scale-z)) > 2e-5) throw Error('Breakwater wrap: bind mismatch');
      p.setZ(i,p.getZ(i)+dz*scale);
    }
    if(n){ for (const [i,x,y,z] of patch.normals) n.setXYZ(i,x,y,z); n.needsUpdate=true; }
    p.needsUpdate = true;
    owned.computeBoundingBox(); owned.computeBoundingSphere();
    body.geometry = owned; // Before skinning; keep existing relative axillary morphs and influences.
  } catch (err) { owned.dispose(); throw err; }
  let active=true;
  return () => { if(!active)return; active=false; if(body.geometry===owned)body.geometry=base; owned.dispose(); };
}
