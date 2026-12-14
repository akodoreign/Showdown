// Instanced clip-space quads. Opacity profiles follow the JS soft/streak canvas textures.
struct BloodScriptVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) shape: u32,
    @location(3) @interpolate(flat) additive: u32,
}

@vertex
fn vs_blood_script(
    @builtin(vertex_index) i: u32,
    @location(0) center: vec4<f32>, @location(1) right: vec4<f32>, @location(2) up: vec4<f32>,
    @location(3) color: vec4<f32>, @location(4) shape: u32, @location(5) additive: u32,
) -> BloodScriptVertex {
    let corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0),
        vec2(-1.0,  1.0), vec2(1.0, -1.0), vec2( 1.0, 1.0),
    );
    let uv = corners[i];
    return BloodScriptVertex(center + uv.x * right + uv.y * up, uv, color, shape, additive);
}

fn stroke(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let v = b - a;
    return length(p - a - v * clamp(dot(p - a, v) / dot(v, v), 0.0, 1.0));
}

fn blood_glyph(p: vec2<f32>) -> f32 {
    // 血, built from strokes so it does not depend on a platform font or an asset.
    var d = stroke(p, vec2(0.12, 0.77), vec2(-0.28, 0.30));
    d = min(d, stroke(p, vec2(-0.59, 0.28), vec2(0.62, 0.30)));
    d = min(d, stroke(p, vec2(0.62, 0.30), vec2(0.49, -0.58)));
    d = min(d, stroke(p, vec2(-0.59, 0.28), vec2(-0.51, -0.58)));
    d = min(d, stroke(p, vec2(-0.20, 0.28), vec2(-0.16, -0.58)));
    d = min(d, stroke(p, vec2(0.24, 0.30), vec2(0.17, -0.58)));
    d = min(d, stroke(p, vec2(-0.80, -0.62), vec2(0.81, -0.57)));
    return 1.0 - smoothstep(0.045, 0.105, d);
}

@fragment
fn fs_blood_script(in: BloodScriptVertex) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    var mask: f32;
    switch in.shape {
        case 1u: { mask = 1.0 - smoothstep(0.86, 1.0, r); }
        case 2u: { mask = clamp((1.0 - abs(in.uv.x)) / 0.9, 0.0, 1.0) * (1.0 - abs(in.uv.y)); }
        case 3u: { mask = blood_glyph(in.uv); }
        case 4u: { mask = (1.0 - smoothstep(0.60, 1.0, abs(in.uv.y))) * (1.0 - smoothstep(0.88, 1.0, abs(in.uv.x))); }
        default: {
            mask = select(mix(0.7, 0.0, clamp((r - 0.35) / 0.65, 0.0, 1.0)),
                          mix(1.0, 0.7, r / 0.35), r < 0.35);
        }
    }
    let alpha = in.color.a * mask;
    // Premultiplied RGB + zero source alpha adds to the HDR target.
    return vec4(in.color.rgb * alpha, select(alpha, 0.0, in.additive != 0u));
}
