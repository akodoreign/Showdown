// Post: exposure, ACES filmic tonemap (Hill fit), vignette, dither.
// Output target is an sRGB format, so the hardware encodes; `params.y`
// requests a manual encode for non-sRGB swapchains.

struct Post {
    params: vec4<f32>,   // x: exposure, y: manual sRGB encode, z: vignette, w: raw (debug views)
};

@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var<uniform> post: Post;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_post(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: Out;
    o.pos = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(uv.x, 1.0 - uv.y);
    return o;
}

// Stephen Hill's ACES fit (sRGB -> AP1 -> RRT+ODT -> sRGB).
fn rrt_odt(v: vec3<f32>) -> vec3<f32> {
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return a / b;
}

fn aces(c: vec3<f32>) -> vec3<f32> {
    let input = mat3x3<f32>(
        vec3<f32>(0.59719, 0.07600, 0.02840),
        vec3<f32>(0.35458, 0.90834, 0.13383),
        vec3<f32>(0.04823, 0.01566, 0.83777),
    );
    let output = mat3x3<f32>(
        vec3<f32>(1.60475, -0.10208, -0.00327),
        vec3<f32>(-0.53108, 1.10813, -0.07276),
        vec3<f32>(-0.07367, -0.00605, 1.07602),
    );
    return clamp(output * rrt_odt(input * c), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_post(in: Out) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.pos.xy);
    let hdr_c = textureLoad(hdr, px, 0).rgb;
    if (post.params.w > 0.5) {
        return vec4<f32>(select(hdr_c, to_srgb(hdr_c), post.params.y > 0.5), 1.0);
    }
    // ACES darkens mid-tones; the 1.6 pre-gain keeps albedo-lit surfaces
    // near their authored brightness.
    var c = aces(hdr_c * post.params.x * 1.6);
    let d = in.uv - vec2<f32>(0.5);
    c *= 1.0 - post.params.z * smoothstep(0.35, 0.95, length(d * vec2<f32>(1.0, 0.8)) * 1.25);
    if (post.params.y > 0.5) {
        c = to_srgb(c);
    }
    // Triangular-ish dither against gradient banding in the sky.
    let n = fract(sin(dot(in.pos.xy, vec2<f32>(12.9898, 78.233))) * 43758.5453) - 0.5;
    c += vec3<f32>(n / 255.0);
    return vec4<f32>(c, 1.0);
}
