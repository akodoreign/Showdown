import { ShaderChunk } from 'three';

// Match the review rig's neutral sky and eight equally spaced high lights (57° elevation).
// Use directions rather than area lamps so both ends of the fighting lane get the same light.
const ring = Array.from({length:8}, (_, i) => {
  const angle=i*Math.PI/4, altitude=57*Math.PI/180;
  return [Math.cos(angle)*Math.cos(altitude), Math.sin(altitude), Math.sin(angle)*Math.cos(altitude)]
    .map(n=>n.toFixed(6)).join(', ');
});
// Retain Three's geometry/normal setup and downstream BRDF, maps, AO and emissive terms.
const geometry = ShaderChunk.lights_fragment_begin.split('IncidentLight directLight;')[0];
const noon = geometry + `
  IncidentLight noonLight;
  noonLight.color = vec3(0.78);
  noonLight.visible = true;
  ${ring.map(dir=>`noonLight.direction = (viewMatrix * vec4(${dir}, 0.0)).xyz;
    RE_Direct(noonLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight);`).join('\n')}
  vec3 irradiance = vec3(0.20 * PI), iblIrradiance = vec3(0.0);
  vec3 radiance = vec3(0.0), clearcoatRadiance = vec3(0.0);
`;

const installed = new WeakSet();
export function enableFighterNoon(root) {
  root.traverse(mesh=>{
    if (!mesh.isMesh) return;
    for (const mat of [].concat(mesh.material)) {
      if (!mat.isMeshStandardMaterial || installed.has(mat)) continue;
      installed.add(mat);
      const compile=mat.onBeforeCompile, draw=mat.onBeforeRender;
      mat.onBeforeCompile=function(shader, renderer) {
        compile.call(this, shader, renderer);
        if (this.defines.FIGHTER_NOON) shader.fragmentShader=shader.fragmentShader.replace('#include <lights_fragment_begin>', noon);
      };
      mat.onBeforeRender=function(renderer, scene, ...rest) {
        draw.call(this, renderer, scene, ...rest);
        const active=!!scene.userData.fighterNoon;
        if (active === !!this.defines.FIGHTER_NOON) return;
        if (active) this.defines.FIGHTER_NOON=1; else delete this.defines.FIGHTER_NOON;
        this.needsUpdate=true;
      };
    }
  });
}
