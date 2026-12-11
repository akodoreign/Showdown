// Far-side light from frozen v0.91.2 js/kaiu-siege.js. UV is bottom-up,
// like the browser far plate. Travel/age samples come from backdrop/far_effects.rs.

fn siege_streak(p: vec2<f32>, start: vec2<f32>, end: vec2<f32>) -> vec2<f32> {
    let segment = end - start;
    let along = clamp(dot(p - start, segment) / max(dot(segment, segment), 1e-6), 0.0, 1.0);
    return vec2<f32>(length(p - start - along * segment), along);
}

fn siege_glow(size: f32, distance: f32) -> f32 {
    return exp(-distance * distance / (size * size));
}

fn siege_ash(p: vec2<f32>, time: f32, scale: f32, speed: f32) -> f32 {
    let falling = p * scale + vec2<f32>(-time * speed * 0.22, time * speed);
    let cell = floor(falling);
    let seed = fract(sin(vec2<f32>(dot(cell, vec2<f32>(31.34, 55.81)), dot(cell, vec2<f32>(41.72, 19.28)))) * 43758.5453);
    var flake = fract(falling) - mix(vec2<f32>(0.14), vec2<f32>(0.86), seed);
    flake.x += 0.07 * sin(time * 0.9 + seed.y * 6.283);
    let radius = mix(0.025, 0.06, seed.x);
    return siege_glow(radius, length(flake * vec2<f32>(1.0, 0.72))) * mix(0.26, 0.85, seed.y);
}

fn kaiu_contact_dust(uv: vec2<f32>) -> vec3<f32> {
    let age = layer_effect_sample(19u);
    if age < 0.0 { return vec3<f32>(0.0); }
    let p = (uv - vec2<f32>(layer_effect_sample(18u), 1.0-421.0/798.0)) * vec2<f32>(2.47,1.0);
    if abs(p.x) > 0.074 || abs(p.y) > 0.045 { return vec3<f32>(0.0); }
    var density = 0.0;
    for(var i=0u; i<5u; i++) {
        let k = f32(i)-2.0;
        let d = p - vec2<f32>(k*(0.009+0.018*age), (0.03-0.004*abs(k))*age-0.008*age*age);
        density += siege_glow(0.004+age*0.008, length(d));
    }
    return vec3<f32>(0.063,0.051,0.038)*min(density,1.0)*(1.0-age);
}

fn kaiu_siege(uv: vec2<f32>, t: f32) -> vec3<f32> {
    let p = uv * vec2<f32>(2.3, 1.0);
    let band = smoothstep(0.456, 0.57, uv.y) * (1.0 - smoothstep(0.68, 0.79, uv.y));
    var light = vec3<f32>(0.0);
    if band > 0.0 {
        let ash = siege_ash(p, t, 48.0, 1.15) * 0.23 + siege_ash(p + vec2<f32>(1.23), t, 72.0, 1.35) * 0.14;
        light = vec3<f32>(0.38, 0.42, 0.46) * band * ash;
    }

    for (var i = 0u; i < 3u; i++) {
        let travel = layer_effect_sample(i);
        if travel >= 1.0 { continue; }
        let n = f32(i);
        let dir = select(1.0, -1.0, i == 1u);
        let angle = travel * 3.14159;
        let x = 0.17 + travel * 1.96;
        let y = 0.55 + sin(angle) * (0.19 + 0.028 * n) - travel * 0.045;
        let head = vec2<f32>(select(x, 2.3 - x, dir < 0.0), y);
        let tail = head - vec2<f32>(dir * 0.22, 0.073 * cos(angle));
        let streak = siege_streak(p, tail, head);
        let envelope = smoothstep(0.0, 0.12, travel) * (1.0 - smoothstep(0.86, 1.0, travel));
        let tail_glow = siege_glow(0.008 + 0.005 * (1.0 - streak.y), streak.x) * streak.y * streak.y;
        let distance = length(p - head);
        let flame = 0.93 + 0.07 * sin(t * 35.0 + n * 9.0);
        light += envelope * flame * (vec3<f32>(0.95, 0.16, 0.025) * (tail_glow * 0.52 + 0.4 * siege_glow(0.040, distance))
                 + vec3<f32>(1.1, 0.69, 0.20) * siege_glow(0.0098, distance));
    }

    for (var i = 0u; i < 13u; i++) {
        let travel = layer_effect_sample(3u + i);
        if travel >= 1.0 { continue; }
        let n = f32(i);
        let angle = travel * 3.14159;
        let tip = vec2<f32>(2.2 - travel * 1.88 + 0.055 * f32(i % 4u), 0.52 + sin(angle) * 0.18 + 0.012 * n);
        let fletching = tip + vec2<f32>(0.065, -cos(angle) * 0.016);
        let streak = siege_streak(p, fletching, tip);
        let envelope = smoothstep(0.0, 0.11, travel) * (1.0 - smoothstep(0.88, 1.0, travel));
        let shaft = siege_glow(0.0016, streak.x) * smoothstep(0.0, 0.25, streak.y);
        light += envelope * vec3<f32>(0.41, 0.19, 0.055) * shaft * 0.7;
        light += envelope * vec3<f32>(0.97, 0.54, 0.20) * siege_glow(0.0025, length(p - tip)) * 0.6;
    }

    for (var i = 0u; i < 2u; i++) {
        let age = layer_effect_sample(16u + i);
        if age >= 1.25 { continue; }
        let n = f32(i);
        let delta = p - vec2<f32>(0.51 + 1.25 * n, 0.57 - 0.025 * n);
        let distance = length(delta);
        let pulse = smoothstep(0.0, 0.065, age) * exp(-age * 3.8);
        let ring = siege_glow(0.008, abs(distance - age * 0.083)) * (1.0 - smoothstep(0.22, 1.0, age));
        let rays = siege_glow(0.005, abs(delta.x)) * siege_glow(0.039, abs(delta.y))
                 + siege_glow(0.041, abs(delta.x)) * siege_glow(0.004, abs(delta.y));
        light += pulse * (vec3<f32>(0.055, 0.85, 0.29) * (0.73 * siege_glow(0.040, distance) + 0.65 * ring)
                 + vec3<f32>(0.68, 1.0, 0.60) * (0.26 * rays + 0.6 * siege_glow(0.009, distance)));
    }
    // The browser relies on local envelopes only. The native HDR far plate
    // additionally limits the combined linear-light lift, including overlaps.
    return min(light * 0.13, vec3<f32>(0.12));
}
