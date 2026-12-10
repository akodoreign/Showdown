// Separate four-draw Steppe pilot; never sampled by the far-layer shader.
// The optional daylight multiply is a fifth draw, before all geometry.
@fragment
fn fs_steppe_tint() -> @location(0) vec4<f32> {
    return vec4<f32>(draw.params.rgb, 1.0);
}

struct SteppeCardOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_steppe_card(@builtin(vertex_index) i: u32) -> SteppeCardOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0));
    let local = corners[i];
    let tile = draw.joints[0][0];
    var o: SteppeCardOut;
    o.pos = draw.model * vec4<f32>(local, 0.0, 1.0);
    o.uv = tile.xy + local * tile.zw;
    return o;
}

@fragment
fn fs_steppe_card(in: SteppeCardOut) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(base_color, base_sampler, in.uv, 0.0);
    return vec4<f32>(c.rgb * draw.params.rgb, c.a);
}

@fragment
fn fs_steppe_horse(in: SurfOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let c = textureSample(base_color, base_sampler, in.uv).rgb;
    let n = normalize(select(-in.normal, in.normal, front));
    let key = max(dot(n, frame.key_dir.xyz), 0.0);
    let hemi = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, n.y * 0.5 + 0.5);
    // Soft, capped matte light: no rim, specular, contact or key-shadow read.
    let light = min(vec3<f32>(0.78), 0.51 + hemi * 0.17 + frame.key_color.rgb * key * 0.075);
    let matte = mix(c * light, frame.fog.rgb * 0.22, 0.16);
    return vec4<f32>(min(apply_fog(matte, in.world), vec3<f32>(0.66)), 1.0);
}
