// The plate mount rotates the forearm away from us. Unroll the already hooked
// fingers for the reach, then close around the near lip. Y=0 is the stone top;
// local +Z runs towards the camera. No lane depth, shadows or gameplay bodies.
@vertex
fn vs_kaiu_hand(v: SkinIn) -> SurfOut {
    let rise = draw.params.x;
    let curl = draw.params.y;
    let angle = (-1.35 + 1.17 * curl) * v.weights.x;
    let c = cos(angle); let s = sin(angle);
    let pivot = vec3<f32>(0.0, 0.16, 0.22);
    let p = v.position - pivot;
    // Clear the top first; travel over the lip BEFORE closing the last joints.
    // Reversing these phases makes isolated nail tips pierce the near face.
    let over = smoothstep(0.0, 0.37, curl);
    let clearance = 0.12 * rise * (1.0-curl) * v.weights.y;
    let q = vec3<f32>(p.x, c*p.y-s*p.z, s*p.y+c*p.z) + pivot
            - vec3<f32>(0.0, 0.03 + 1.25*(1.0-rise) - clearance,
                        1.55*(1.0-rise) + 0.78 - 1.04*over);
    let n = v.normal;
    var o: SurfOut;
    o.pos = draw.model * vec4<f32>(q, 1.0);
    o.world = q;
    o.normal = vec3<f32>(n.x,c*n.y-s*n.z,s*n.y+c*n.z);
    o.uv = v.uv;
    return o;
}
@fragment
fn fs_kaiu_hand(in: SurfOut) -> @location(0) vec4<f32> {
    let albedo = textureSample(base_color, base_sampler, in.uv).rgb;
    if in.world.y < 0.0 && in.world.z < 0.34 { discard; }
    let n = normalize(in.normal);
    let key = max(dot(n,frame.key_dir.xyz),0.0);
    let fill = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, n.y*0.5+0.5);
    let matte = albedo * (0.32 + 0.15*fill + 0.25*key*frame.key_color.rgb);
    let ridge = 0.018*key + 0.009*pow(1.0-abs(n.z),2.0);
    let cool = mix(matte, vec3<f32>(0.052,0.071,0.057),0.33) + ridge;
    return vec4<f32>(min(cool,vec3<f32>(0.17,0.19,0.17)),1.0);
}
