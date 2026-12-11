// Included with scene.wgsl to share its live camera, lighting and shadows.
@group(1) @binding(2) var painted_depth: texture_2d<f32>;
struct PaintedFrame {
    slopes: vec4<f32>, // top, bottom, tan(half horizontal FOV), unused
    floor_bounds: vec4<f32>, // min X, max X, min Z, max Z of the diorama floor
    apron: vec4<f32>, // metres skipped, band depth, unused, unused
};
@group(1) @binding(3) var<uniform> painted_frame: PaintedFrame;

// Reference camera in gen_backdrops.py / v0.91.2. The art has a top-left origin.
const PAINT_EYE = vec3<f32>(0.0, 1.7, 9.0);
const FAR_DIST = 15.0 + (400.0 - 15.0) * 0.12;

fn painted_uv(world: vec3<f32>) -> vec2<f32> {
    let d = max(0.05, PAINT_EYE.z - world.z);
    return vec2<f32>(0.5 + world.x / (2.0 * d * painted_frame.slopes.z),
        (painted_frame.slopes.x - (world.y - PAINT_EYE.y) / d) / (painted_frame.slopes.x - painted_frame.slopes.y));
}

fn painted_distance(uv: vec2<f32>) -> f32 {
    let d = 2.0 / max(textureSampleLevel(painted_depth, base_sampler, uv, 0.0).r, 0.005);
    // Compress the far depth range so soft 8-bit depth is not exaggerated.
    return min(d, 15.0) + max(d - 15.0, 0.0) * 0.12;
}

fn paint_mirror(x: f32) -> f32 {
    return 1.0 - abs(1.0 - 2.0 * fract(x * 0.5));
}

fn paint_ray_uv(eye: vec3<f32>, direction: vec3<f32>, d: f32) -> vec2<f32> {
    return painted_uv(eye + direction * ((PAINT_EYE.z - d - eye.z) / direction.z));
}

fn paint_scenery(eye: vec3<f32>, direction: vec3<f32>) -> vec3<f32> {
    let start = 1.0 / max(2.0, PAINT_EYE.z - eye.z + 0.05);
    let end = 1.0 / (FAR_DIST + 1.0);
    var front = start;
    var uv = paint_ray_uv(eye, direction, 1.0 / end);
    // March inverse depth near-to-far, then refine the first intersection.
    for (var i = 0u; i <= 24u; i++) {
        var back = mix(start, end, f32(i) / 24.0);
        let d = 1.0 / back;
        let candidate = paint_ray_uv(eye, direction, d);
        if (d >= painted_distance(candidate)) {
            uv = candidate;
            for (var j = 0u; j < 5u; j++) {
                let mid = (front + back) * 0.5;
                let mid_uv = paint_ray_uv(eye, direction, 1.0 / mid);
                if (1.0 / mid >= painted_distance(mid_uv)) {
                    uv = mid_uv;
                    back = mid;
                } else {
                    front = mid;
                }
            }
            break;
        }
        front = back;
    }
    let u = paint_mirror(uv.x);
    // Never mirror the ceiling into the scene. Fade the stretched top edge.
    let c = textureSampleLevel(base_color, base_sampler, vec2<f32>(u, uv.y), 0.0).rgb;
    return mix(c, frame.sky_zenith.rgb, smoothstep(0.0, 0.22, -uv.y));
}

fn paint_floor(ground: vec3<f32>) -> vec3<f32> {
    let edge = PAINT_EYE.y / -painted_frame.slopes.y;
    let over = max(0.0, edge - (PAINT_EYE.z - ground.z));
    var uv = painted_uv(ground);
    var dark = 0.60; // keep the native pilot look for the default apron
    if (over > 0.0) {
        // Fold only the stone apron when the camera sees in front of the painting.
        let band = painted_frame.apron.y;
        let skip = painted_frame.apron.x;
        let back = band * paint_mirror(over / band);
        var z = PAINT_EYE.z - edge - back;
        if (skip > 0.0) {
            // JS Dragon Monastery: ease past the ledge and sample 2 cm inside the band.
            z = PAINT_EYE.z - edge - skip * smoothstep(0.0, 0.8, over) - back - 0.02;
            dark = 0.42;
        }
        uv = painted_uv(vec3<f32>(ground.x, 0.0, z));
        uv.x = 0.5 + ground.x / (2.0 * edge * painted_frame.slopes.z);
    }
    var sample_uv = vec2<f32>(paint_mirror(uv.x), uv.y);
    if (over > 0.0 && painted_frame.apron.x > 0.0) {
        sample_uv = clamp(sample_uv, vec2<f32>(0.0008), vec2<f32>(0.9992));
    }
    let c = textureSampleLevel(base_color, base_sampler, sample_uv, 0.0).rgb;
    let up = vec3<f32>(0.0, 1.0, 0.0);
    return c * mix(1.0, dark, smoothstep(0.0, 9.0, over))
        * mix(0.42, 1.0, shadow_at(ground, up)) * contact_shadow(ground);
}

struct PaintedOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// JS backdrop.js flash: mix the plate toward a dark red silhouette.
// Preserve the exact ordinary-fight color and do not touch depth or lights.
fn apply_arena_dim(c: vec3<f32>, lightness: f32, blue: f32) -> vec3<f32> {
    if (frame.stage_paint.x == 0.0) { return c; }
    return mix(c, lightness * vec3<f32>(0.25, 0.05, blue), frame.stage_paint.x);
}

@fragment
fn fs_painted(in: SkyOut) -> PaintedOut {
    let eye = frame.camera_pos.xyz;
    let p = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let direction = normalize(p.xyz / p.w - eye);
    // Only the analytic Y=0 floor can occlude 3D. Its depth and shadowing
    // use the live camera/world; sampled painting depth is scenery only.
    var out: PaintedOut;
    out.depth = 0.0;
    if (eye.y > 0.0 && direction.y < -0.0001) {
        let ground = eye + direction * (-eye.y / direction.y);
        let margins = painted_frame.floor_bounds;
        let floor_weight = smoothstep(margins.z, margins.z + 3.0, ground.z);
        if (floor_weight > 0.0) {
            if (ground.x >= margins.x && ground.x <= margins.y && ground.z <= margins.w) {
                let clip = frame.view_proj * vec4<f32>(ground, 1.0);
                out.depth = clamp(clip.z / clip.w, 0.0, 1.0);
            }
            let floor = apply_blood_mist(paint_floor(ground), ground);
            var color = floor;
            if (floor_weight < 1.0 && direction.z < -0.001) {
                color = mix(paint_scenery(eye, direction), floor, floor_weight);
            }
            let lightness = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
            out.color = vec4<f32>(apply_arena_dim(color, lightness, 0.04), 1.0);
            return out;
        }
    }
    var c = sky_color(direction);
    if (direction.z < -0.001) {
        c = apply_blood_mist(paint_scenery(eye, direction), eye + direction * 60.0);
        let lightness = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
        c = apply_arena_dim(c, lightness, 0.04);
    }
    out.color = vec4<f32>(c, 1.0);
    return out;
}
