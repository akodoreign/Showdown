// Rokugan Showdown main pass: sky, arena, skinned fighters.
// Linear HDR output (Rgba16Float, 4x MSAA); tonemapped in post.wgsl.

struct Frame {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,      // w: time (s)
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    ground: vec4<f32>,
    fog: vec4<f32>,             // w: fog start (m)
    key_dir: vec4<f32>,         // w: fog density (1/m)
    key_color: vec4<f32>,       // w: fighter light multiplier
    fill_dir: vec4<f32>,
    fill_color: vec4<f32>,      // w: arena direct-light strength
    rim_dir: vec4<f32>,
    rim_color: vec4<f32>,       // w: exposure (used in post)
    ambient_sky: vec4<f32>,
    ambient_ground: vec4<f32>,
    shadow: vec4<f32>,          // x: texel size, y: strength, z: enabled
    lane: vec4<f32>,            // x: lane z, y: lane y, z: enabled, w: debug view (1 = shadow term)
    contacts: array<vec4<f32>, 4>, // fighter feet xyz, w: radius (0 = unused)
    blood_mist: vec4<f32>,      // story boss feet xyz, w: enabled
    stage_paint: vec4<f32>,    // x: arena dim mix, unused yzw
};

struct Draw {
    model: mat4x4<f32>,
    params: vec4<f32>,          // xyz: tint, w: hit flash
    joints: array<mat4x4<f32>, 128>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(1) @binding(0) var base_color: texture_2d<f32>;
@group(1) @binding(1) var base_sampler: sampler;
@group(2) @binding(0) var<uniform> draw: Draw;

fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let y = dir.y;
    // Fit the gradient to the part of the dome visible in the wide fight shot.
    let up = 1.0 - exp(-max(y, 0.0) * 5.2);
    var c = mix(frame.sky_horizon.rgb * 0.57, frame.sky_zenith.rgb * 0.64, up);
    // Broad, off-axis atmospheric glow (not a drawn sun disk). Its bearing
    // follows the key side, with the warm scattering closer to the horizon.
    let glow_dir = normalize(vec3<f32>(frame.key_dir.x * 0.67, 0.19, -1.0));
    let sun = max(dot(dir, glow_dir), 0.0);
    let daylight = smoothstep(0.06, 0.28, dot(frame.sky_horizon.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)));
    c += frame.key_color.rgb * (pow(sun, 65.0) * 0.15 + pow(sun, 13.0) * 0.055) * mix(0.16, 1.0, daylight);
    c = mix(c, frame.fog.rgb * 0.62, exp(-abs(y) * 18.0) * 0.35);
    // Below the horizon: the distant ground, fading through the haze.
    let below = clamp(-y * 5.0, 0.0, 1.0);
    return mix(c, frame.ground.rgb, below);
}

// Integrate only along the visible ray segment. Foreground geometry occludes
// the mist; there is no overlay, sorting dependency, or shadow caster.
fn apply_blood_mist(c: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    if (frame.blood_mist.w < 0.5) { return c; }
    let scale = vec3<f32>(0.87, 1.13, 0.57);
    let center = frame.blood_mist.xyz + vec3<f32>(0.0, 0.91, 0.0);
    let eye = (frame.camera_pos.xyz - center) / scale;
    let ray = (world - frame.camera_pos.xyz) / scale;
    let len = max(length(ray), 1e-4);
    let dir = ray / len;
    let b = dot(eye, dir);
    let h = b * b - dot(eye, eye) + 1.0;
    if (h <= 0.0) { return c; }
    let r = sqrt(h);
    let lo = max(0.0, -b - r);
    let hi = min(len, -b + r);
    if (hi <= lo) { return c; }
    let time = frame.camera_pos.w;
    var density = 0.0;
    for (var i = 0u; i < 6u; i++) {
        let p = eye + mix(lo, hi, (f32(i) + 0.5) / 6.0) * dir;
        let wave = sin(p.x * 7.8 + p.y * 11.1 - p.z * 9.2 - time * 2.25
            + sin(p.z * 9.1 + p.y * 4.6 + time * 0.81) * 1.45);
        let envelope = max(0.0, 1.0 - dot(p, p));
        let floor = smoothstep(-0.80, -0.70, p.y);
        let veil = 1.0 - smoothstep(0.32, 0.92, p.y) * 0.83;
        density += envelope * floor * veil * (0.22 + 0.78 * smoothstep(-0.09, 0.95, wave));
    }
    let amount = 1.0 - exp(-density * (hi - lo) * 0.28);
    return mix(c, vec3<f32>(0.53, 0.021, 0.055), amount);
}

fn apply_fog(c: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let d = world - frame.camera_pos.xyz;
    let dist = length(d);
    let f = 1.0 - exp(-max(dist - frame.fog.w, 0.0) * frame.key_dir.w);
    let haze = mix(frame.fog.rgb * 0.66, sky_color(d / max(dist, 1e-4)), 0.35);
    return apply_blood_mist(mix(c, haze, clamp(f, 0.0, 1.0)), world);
}

fn shadow_at(world: vec3<f32>, n: vec3<f32>) -> f32 {
    if (frame.shadow.z < 0.5) {
        return 1.0;
    }
    // Normal offset against acne on grazing surfaces.
    let p = frame.light_view_proj * vec4<f32>(world + n * 0.02, 1.0);
    let ndc = p.xyz / p.w;
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0 || ndc.z < 0.0) {
        return 1.0;
    }
    let t = frame.shadow.x;
    var lit = 0.0;
    // 5x5 tent-ish PCF (25 hardware-filtered taps).
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let o = vec2<f32>(f32(x), f32(y)) * t * 1.25;
            lit += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + o, ndc.z - 0.0015);
        }
    }
    lit /= 25.0;
    return mix(1.0, lit, frame.shadow.y);
}

// Soft contact shadow (ambient occlusion blob) under each fighter, so they
// stay grounded even when the key-light shadow falls behind them.
fn contact_shadow(world: vec3<f32>) -> f32 {
    var occ = 1.0;
    for (var i = 0; i < 4; i++) {
        let c = frame.contacts[i];
        if (c.w <= 0.0) {
            continue;
        }
        let d = world - c.xyz;
        let r = length(vec2<f32>(d.x, d.z * 1.12)) / c.w;
        let h = 1.0 - smoothstep(0.03, 0.41, abs(d.y));
        let soft = 1.0 - smoothstep(0.0, 1.0, r);
        occ *= 1.0 - 0.76 * h * soft;
    }
    return occ;
}

// ---------------------------------------------------------------- sky

struct SkyOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    let ndc = uv * 2.0 - 1.0;
    var o: SkyOut;
    o.pos = vec4<f32>(ndc, 0.0, 1.0);
    o.ndc = ndc;
    return o;
}

// Matte lighting shared by the arena and the virtual ground: the arena
// textures carry baked light, so live light is normalised around 1.
fn set_light(n: vec3<f32>, sh: f32) -> vec3<f32> {
    let ndl = max(dot(n, frame.key_dir.xyz), 0.0);
    let hemi = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, n.y * 0.5 + 0.5);
    let live = (hemi + frame.key_color.rgb * ndl * sh * 0.45) / (frame.ambient_sky.rgb + frame.key_color.rgb * 0.3 + vec3<f32>(1e-3));
    // Fighter shadows always land, even where arena_lit is low.
    return mix(vec3<f32>(1.0), live, frame.fill_color.w) * mix(0.42, 1.0, sh);
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let p = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let dir = normalize(p.xyz / p.w - frame.camera_pos.xyz);
    // A virtual ground plane just under the stage floor: fills any gap the
    // diorama or the lane cut leaves with lit, fogged, shadow-receiving
    // ground instead of sky (js/arena.js used a distant disc at y = -9).
    let ground_y = -0.04;
    if (dir.y < -1e-4 && frame.camera_pos.y > ground_y) {
        let hit = frame.camera_pos.xyz + dir * ((ground_y - frame.camera_pos.y) / dir.y);
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let c = frame.ground.rgb * set_light(up, shadow_at(hit, up)) * contact_shadow(hit);
        return vec4<f32>(apply_fog(c, hit), 1.0);
    }
    return vec4<f32>(sky_color(dir), 1.0);
}

// ---------------------------------------------------------------- arena

struct StaticIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct SurfOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_arena(v: StaticIn) -> SurfOut {
    let w = draw.model * vec4<f32>(v.position, 1.0);
    var o: SurfOut;
    o.pos = frame.view_proj * w;
    o.world = w.xyz;
    o.normal = normalize((draw.model * vec4<f32>(v.normal, 0.0)).xyz);
    o.uv = v.uv;
    return o;
}

@fragment
fn fs_arena(in: SurfOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // js/arena.js clearLane: cut away everything between the camera and the
    // back of the stage that rises above the floor.
    // Kakita's terrace riser crosses the cut: trim its remaining vertical
    // strip above the forecourt without cutting the adjacent walkable tops.
    let face = cross(dpdx(in.world), dpdy(in.world));
    let steep = abs(face.y) < 0.35 * length(face);
    let riser = frame.lane.z > 1.5 && abs(in.world.z + 0.49) < 0.10
        && in.world.y > -0.195 && steep;
    if (riser || (frame.lane.z > 0.5 && in.world.z > frame.lane.x && in.world.y > frame.lane.y)) {
        discard;
    }
    let albedo = textureSample(base_color, base_sampler, in.uv).rgb;
    var n = normalize(in.normal);
    if (!front) {
        n = -n;
    }
    let sh = shadow_at(in.world, n);
    if (frame.lane.w > 0.5) {
        // Debug views (untonemapped): 1 shadow term, 2 light-space uv/depth,
        // 3 shadow-map depth under the surface, 4 the shadow map itself.
        let lp = frame.light_view_proj * vec4<f32>(in.world, 1.0);
        let lndc = lp.xyz / lp.w;
        let luv = lndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
        if (frame.lane.w < 1.5) {
            return vec4<f32>(vec3<f32>(sh), 1.0);
        } else if (frame.lane.w < 2.5) {
            return vec4<f32>(clamp(luv, vec2<f32>(0.0), vec2<f32>(1.0)), clamp(lndc.z, 0.0, 1.0), 1.0);
        }
        var texel = vec2<i32>(clamp(luv, vec2<f32>(0.0), vec2<f32>(0.9999)) * f32(textureDimensions(shadow_map).x));
        if (frame.lane.w > 3.5) {
            texel = vec2<i32>(in.pos.xy * 1.6);
        }
        return vec4<f32>(vec3<f32>(textureLoad(shadow_map, texel, 0)), 1.0);
    }
    let light = set_light(n, sh) * contact_shadow(in.world);
    return vec4<f32>(apply_fog(albedo * light, in.world), 1.0);
}

// ---------------------------------------------------------------- fighters

struct SkinIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

fn skin_matrix(j: vec4<u32>, w: vec4<f32>) -> mat4x4<f32> {
    let ws = w / max(w.x + w.y + w.z + w.w, 1e-6);
    return draw.joints[j.x] * ws.x + draw.joints[j.y] * ws.y + draw.joints[j.z] * ws.z + draw.joints[j.w] * ws.w;
}

@vertex
fn vs_fighter(v: SkinIn) -> SurfOut {
    let m = draw.model * skin_matrix(v.joints, v.weights);
    let w = m * vec4<f32>(v.position, 1.0);
    var o: SurfOut;
    o.pos = frame.view_proj * w;
    o.world = w.xyz;
    o.normal = normalize((m * vec4<f32>(v.normal, 0.0)).xyz);
    o.uv = v.uv;
    return o;
}

@fragment
fn fs_fighter(in: SurfOut) -> @location(0) vec4<f32> {
    return shade_fighter(in, textureSample(base_color, base_sampler, in.uv).rgb, normalize(in.normal));
}

@fragment
fn fs_wardrobe(in: SurfOut) -> @location(0) vec4<f32> {
    let color = textureSample(base_color, base_sampler, in.uv);
    if color.a < 0.5 { discard; }
    let n = normalize(in.normal);
    let back = dot(n, frame.camera_pos.xyz - in.world) < 0.0;
    return shade_fighter(in, color.rgb, select(n, -n, back));
}

fn shade_fighter(in: SurfOut, color: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    let albedo = color * draw.params.xyz;
    let v = normalize(frame.camera_pos.xyz - in.world);
    let sh = shadow_at(in.world, n);

    // Stylised key: wrapped Lambert with a soft terminator band (anime-ish
    // two-tone that still reads the sculpt), shadowed.
    let ndl = dot(n, frame.key_dir.xyz);
    let lambert = max(ndl, 0.0);
    let band = smoothstep(-0.04, 0.23, ndl);
    let key = frame.key_color.rgb * band * (0.26 + 0.74 * lambert) * mix(0.20, 1.0, sh);
    let fill = frame.fill_color.rgb * clamp(dot(n, frame.fill_dir.xyz) * 0.5 + 0.5, 0.0, 1.0);
    let hemi = mix(frame.ambient_ground.rgb, frame.ambient_sky.rgb, n.y * 0.5 + 0.5);
    // Fresnel rim from behind: separates the silhouette from any backdrop.
    let fres = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0);
    let rim_side = clamp(dot(n, frame.rim_dir.xyz) * 0.6 + 0.55, 0.0, 1.0);
    let rim = frame.rim_color.rgb * fres * rim_side * 0.45;
    // Broad cloth sheen (roughness ~0.9 in the source material).
    let h = normalize(frame.key_dir.xyz + v);
    let spec = frame.key_color.rgb * pow(max(dot(n, h), 0.0), 18.0) * 0.05 * sh;

    let fl = frame.key_color.w;
    var c = albedo * (key * 0.63 + fill * 0.27 + hemi * 0.65) * fl + (rim + spec) * fl;
    c = mix(c, vec3<f32>(1.0, 0.95, 0.85), draw.params.w);
    return vec4<f32>(apply_fog(c, in.world), 1.0);
}
