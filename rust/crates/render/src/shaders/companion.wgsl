// Stock glTF companions only: base color is sampled in linear light, while
// the tangent normal and packed roughness (G) / metalness (B) are data maps.
struct CompanionParams {
    cutoff: f32, roughness: f32, metallic: f32, normal_scale: f32,
    double_sided: u32, flat: u32, _pad: vec2<u32>,
};
@group(3) @binding(0) var<uniform> companion: CompanionParams;
@group(3) @binding(1) var companion_normal: texture_2d<f32>;
@group(3) @binding(2) var companion_mr: texture_2d<f32>;

// No stock normal-mapped primitive has a TANGENT accessor. Match Three's
// derivative cotangent frame (GL dFdy is up, framebuffer dpdy is down) and
// GLTFLoader's negative normalScale.y for derivative tangents. Using the
// unflipped vertex normal for T/B incorporates Three's double-sided T/B sign.
fn companion_surface_normal(in: SurfOut, front: bool) -> vec3<f32> {
    let dx = dpdx(in.world);
    let dy = -dpdy(in.world);
    let uvx = dpdx(in.uv);
    let uvy = -dpdy(in.uv);
    let vertex_n = normalize(in.normal);
    let n = select(-vertex_n, vertex_n, front);
    let dy_perp = cross(dy, vertex_n);
    let dx_perp = cross(vertex_n, dx);
    let t = dy_perp * uvx.x + dx_perp * uvy.x;
    let b = dy_perp * uvx.y + dx_perp * uvy.y;
    let det = max(dot(t,t), dot(b,b));
    let sample_n = textureSample(companion_normal, base_sampler, in.uv).xyz * 2.0 - 1.0;
    if companion.flat != 0u { return normalize(cross(dx, dy)); }
    if companion.normal_scale == 0.0 || det == 0.0 { return n; }
    return normalize(n * sample_n.z + (t * sample_n.x - b * sample_n.y) * (companion.normal_scale * inverseSqrt(det)));
}

// Direct metallic-roughness BRDF: Lambert diffuse, GGX distribution,
// height-correlated Smith visibility and Schlick Fresnel. At high metalness
// light moves from the broad diffuse term into view-dependent reflections.
fn companion_light(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, diffuse: vec3<f32>, f0: vec3<f32>, a2: f32) -> vec3<f32> {
    let h = normalize(v + l);
    let nv = saturate(dot(n,v));
    let nl = saturate(dot(n,l));
    let nh = saturate(dot(n,h));
    let vh = saturate(dot(v,h));
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / (3.14159265 * d * d);
    let visibility = 0.5 / max(nl * sqrt(nv*nv*(1.0-a2)+a2) + nv * sqrt(nl*nl*(1.0-a2)+a2), 1e-6);
    let fresnel = f0 + (1.0-f0) * pow(1.0-vh, 5.0);
    return nl * (diffuse / 3.14159265 + distribution * visibility * fresnel);
}

@fragment
fn fs_companion(in: SurfOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let base = textureSample(base_color, base_sampler, in.uv);
    let mr = textureSample(companion_mr, base_sampler, in.uv);
    let n = companion_surface_normal(in, front);
    if base.a < companion.cutoff || (!front && companion.double_sided == 0u) { discard; }
    let albedo = base.rgb * draw.params.xyz;
    let metallic = companion.metallic * mr.b;
    let roughness = max(0.0525, companion.roughness * mr.g);
    let a2 = roughness * roughness * roughness * roughness;
    let v = normalize(frame.camera_pos.xyz - in.world);
    let diffuse = albedo * (1.0 - metallic);
    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let hemi = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, n.y * 0.5 + 0.5);
    let key = frame.key_color.rgb * shadow_at(in.world, n) * companion_light(n,v,frame.key_dir.xyz,diffuse,f0,a2);
    let fill = frame.fill_color.rgb * companion_light(n,v,frame.fill_dir.xyz,diffuse,f0,a2);
    let rim = frame.rim_color.rgb * companion_light(n,v,frame.rim_dir.xyz,diffuse,f0,a2);
    let c = (diffuse * hemi * 0.65 + key + fill + rim) * frame.key_color.w;
    return vec4<f32>(apply_fog(mix(c, vec3<f32>(1.0,0.95,0.85), draw.params.w), in.world), 1.0);
}
