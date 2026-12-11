// JS makeLayeredBackdrop: authoring coordinates use V=0 at the bottom.
// Distinct entry point, same bind layout as calibrated depth: middle is sRGB
// with straight alpha, the secondary texture is sRGB far art (not depth).
struct LayeredFrame {
    view: vec4<f32>, // half extents XY, bounded middle/far U translations
    style: vec4<f32>, // center, floor, projectFloor, preserveNightColors
    slopes: vec4<f32>, // top, bottom, reference half horizontal FOV, FarSlot
    bounds: vec4<f32>, // floor min/max X, min/max Z
    effect: vec4<f32>, // unfrozen seconds, Tomb wake, unused, unused
    samples: array<vec4<f32>, 9>, // CPU schedule, interpretation depends on FarSlot
};
@group(1) @binding(3) var<uniform> layers: LayeredFrame;
@group(1) @binding(2) var far_plate: texture_2d<f32>;

fn layer_tex_uv(uv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(uv.x, 1.0 - uv.y);
}

// Packed scalar schedule samples; CPU and shader agree on slot-specific order.
fn layer_effect_sample(i: u32) -> f32 {
    return layers.samples[i / 4u][i % 4u];
}

// Far-layer extension point: adds color only, before middle alpha and the
// existing floor pass. Tomb anchors use texture UV (Y down); Kaiu uses JS
// authoring UV (Y up). Both follow the same pan as their far plate.
fn layer_far_color(uv: vec2<f32>, middle_alpha: f32) -> vec3<f32> {
    let tex_uv = layer_tex_uv(uv);
    let base = textureSample(far_plate, base_sampler, tex_uv).rgb;
    if middle_alpha >= 1.0 { return base; }
    switch u32(layers.slopes.w) {
        case 1u: { return base + tomb_gauntlet(tex_uv, layers.effect.y); }
        case 2u: { return base + kaiu_siege(uv, layers.effect.x); }
        default: { return base; }
    }
}

@fragment
fn fs_layered(in: SkyOut) -> PaintedOut {
    let uv = vec2<f32>(0.5, layers.style.x) + in.ndc * layers.view.xy;
    let solid = textureSample(base_color, base_sampler, layer_tex_uv(uv + vec2<f32>(layers.view.z, 0.0)));
    let far = layer_far_color(uv + vec2<f32>(layers.view.w, 0.0), solid.a);
    var color = mix(far, solid.rgb, solid.a);
    // Contact dust belongs to the parapet, NOT the slower-moving far plate.
    if u32(layers.slopes.w) == 2u && layer_effect_sample(18u) > 0.0 {
        color += kaiu_contact_dust(uv + vec2<f32>(layers.view.z, 0.0));
    }
    let eye = frame.camera_pos.xyz;
    let p = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let ray = normalize(p.xyz / p.w - eye);
    var world = eye + ray * 60.0;
    var out: PaintedOut;
    out.depth = 0.0;
    var shade = 1.0;
    if (eye.y > 0.0 && ray.y < -0.0001) {
        let g = eye + ray * (-eye.y / ray.y);
        let top = layers.style.y;
        if (uv.y < top && layers.style.z > 0.5) {
            let d = PAINT_EYE.z - g.z;
            let front = PAINT_EYE.y / -layers.slopes.y;
            let over = max(0.0, front - d);
            let sample_d = select(d, front + 2.6 * paint_mirror(over / 2.6), d < front);
            let u = paint_mirror(0.5 + g.x / (2.0 * layers.slopes.z * max(front, d)));
            let v = (-PAINT_EYE.y / sample_d - layers.slopes.y) / (layers.slopes.x - layers.slopes.y);
            let floor_uv = clamp(vec2<f32>(u, min(v * top / 0.435, top - 0.004)), vec2<f32>(0.001), vec2<f32>(0.999));
            let floor = textureSampleLevel(base_color, base_sampler, layer_tex_uv(floor_uv), 0.0).rgb;
            color = mix(color, floor * mix(1.0, 0.82, smoothstep(0.0, 9.0, over)), 1.0 - smoothstep(top * 0.724, top, uv.y));
        }
        // projectFloor controls texture projection only. The native lane
        // receives shadows and writes reverse-Z even on painted stone/roofs.
        let b = layers.bounds;
        if (g.x >= b.x && g.x <= b.y && g.z >= b.z && g.z <= b.w) {
            let clip = frame.view_proj * vec4<f32>(g, 1.0);
            out.depth = clamp(clip.z / clip.w, 0.0, 1.0);
            shade = mix(0.42, 1.0, shadow_at(g, vec3<f32>(0.0, 1.0, 0.0))) * contact_shadow(g);
            world = g;
        }
    }
    let gray = vec3<f32>(dot(color, vec3<f32>(0.2126, 0.7152, 0.0722)));
    if (layers.style.w > 0.5) {
        color = mix(gray, color, 1.03) + 0.003;
    } else {
        color = max((mix(gray, color, 1.12) - 0.5) * 1.06 + 0.5, vec3<f32>(0.0));
    }
    out.color = vec4<f32>(apply_blood_mist(apply_arena_dim(color, gray.x, 0.05) * shade, world), 1.0);
    return out;
}
