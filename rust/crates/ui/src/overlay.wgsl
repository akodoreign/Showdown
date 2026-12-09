struct Output {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
}
@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;
@vertex fn vs(@location(0) pos: vec2f, @location(1) uv: vec2f, @location(2) color: vec4f) -> Output {
    return Output(vec4f(pos, 0.0, 1.0), uv, color);
}
@fragment fn fs_gamma(input: Output) -> @location(0) vec4f {
    return input.color * textureSample(atlas, filtering, input.uv);
}
@fragment fn fs_linear(input: Output) -> @location(0) vec4f {
    let c = input.color * textureSample(atlas, filtering, input.uv);
    let rgb = select(pow((c.rgb + 0.055) / 1.055, vec3f(2.4)), c.rgb / 12.92, c.rgb <= vec3f(0.04045));
    return vec4f(rgb, c.a);
}
