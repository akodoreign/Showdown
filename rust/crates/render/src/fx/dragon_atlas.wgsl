// Appended to blood_script.wgsl: reuse the very same world-plane vertex transform.
@group(0) @binding(0) var sheet: texture_2d<f32>;

fn atlas_tap(p: vec2<i32>, lo: vec2<i32>, hi: vec2<i32>) -> vec4<f32> {
    // sRGB texture loads give linear RGB and straight alpha. Weight by coverage
    // BEFORE interpolation: a transparent black neighbour must not darken the edge.
    let s = textureLoad(sheet, clamp(p, lo, hi), 0);
    // Keep the hot core of Cinder white, but give the translucent flame
    // envelope enough amber contrast to read against sunlit stone.
    if (hi.x - lo.x + 1 == 384) {
        let heat = smoothstep(0.035, 0.25, s.r - s.b);
        let amber = heat * (1.0 - smoothstep(0.48, 0.94, s.b));
        let coverage = s.a * (1.0 + 0.85 * amber * (1.0 - s.a));
        let emission = s.rgb * mix(vec3(1.0), vec3(1.0, 0.32, 0.13), amber);
        return vec4(emission * coverage, coverage);
    }
    return vec4(s.rgb * s.a, s.a);
}

@fragment
fn fs_dragon_atlas(in: BloodScriptVertex) -> @location(0) vec4<f32> {
    // Instance color carries the integer tile rectangle in this material only.
    let rect = vec4<i32>(round(in.color));
    let lo = rect.xy;
    let hi = lo + rect.zw - vec2(1);
    let uv = vec2(in.uv.x, -in.uv.y) * 0.5 + vec2(0.5);
    let px = uv * vec2<f32>(rect.zw) - vec2(0.5);
    let p = lo + vec2<i32>(floor(px));
    let f = fract(px);
    return mix(mix(atlas_tap(p, lo, hi), atlas_tap(p + vec2(1, 0), lo, hi), f.x),
               mix(atlas_tap(p + vec2(0, 1), lo, hi), atlas_tap(p + vec2(1, 1), lo, hi), f.x), f.y);
}
