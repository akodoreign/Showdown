// Tomb of Iuchiban: the trap gauntlet (docs/stages/tomb_of_iuchiban.md).
// The stage's signature background animation, like the Kaiu Wall's siege (js/kaiu-siege.js): add the result of
// tomb_gauntlet() to the FAR layer colour. It shows through the 18 pillar gaps cut in the middle layer
// (tools/stage_layers.py, profile "tomb_of_iuchiban"), so every trap anchor sits inside one of those openings.
//
//   far_rgb += tomb_gauntlet(far_uv, time, wake);
//
// far_uv: 0..1 across the far plate (x right, y down), the same UV the far texture is sampled with.
// time:   game time in seconds; pause it during super freezes and KO slow-motion, like the siege.
// wake:   0..1. Versus: 0. Story-mode Iuchiban fight: the tomb_wake value (0 calm, 0.4 phase 2, 1 phase 3).
// Deterministic: everything is a pure function of (uv, time, wake).

const N_TRAPS: u32 = 36u;
const TRAP_BLADE: f32 = 0.0;     // wall blade snaps out sideways and back
const TRAP_PENDULUM: f32 = 1.0;  // blade swings under a ceiling anchor
const TRAP_DARTS: f32 = 2.0;     // a short volley of darts across the gap
const TRAP_FIRE: f32 = 3.0;      // fire vent jet from the floor
const TRAP_SPIKES: f32 = 4.0;    // row of spikes pops up from a grate
const TRAP_CRUSH: f32 = 5.0;     // block drops, dust burst

// (x, y, type, half-width of the gap) in far-plate UV. Two anchors per gap: upper (pendulums, blades, darts)
// and lower (fire, spikes, crush). Gaps from the stage_layers profile (480 x 194 view): openings x0..x1, rows 57..97.
var<private> TRAPS: array<vec4<f32>, 36> = array<vec4<f32>, 36>(
    vec4<f32>(0.0844, 0.340, 1.0, 0.0094), vec4<f32>(0.0844, 0.480, 3.0, 0.0094),   // 36-45
    vec4<f32>(0.1188, 0.360, 0.0, 0.0104), vec4<f32>(0.1188, 0.485, 4.0, 0.0104),   // 51-62
    vec4<f32>(0.1479, 0.330, 2.0, 0.0063), vec4<f32>(0.1479, 0.480, 5.0, 0.0063),   // 67-74
    vec4<f32>(0.1927, 0.345, 1.0, 0.0146), vec4<f32>(0.1927, 0.480, 3.0, 0.0146),   // 84-99
    vec4<f32>(0.2385, 0.365, 0.0, 0.0104), vec4<f32>(0.2385, 0.485, 4.0, 0.0104),   // 109-120
    vec4<f32>(0.2781, 0.330, 2.0, 0.0063), vec4<f32>(0.2781, 0.480, 3.0, 0.0063),   // 130-137
    vec4<f32>(0.3177, 0.345, 1.0, 0.0073), vec4<f32>(0.3177, 0.485, 5.0, 0.0073),   // 148-156
    vec4<f32>(0.3479, 0.360, 0.0, 0.0052), vec4<f32>(0.3479, 0.485, 4.0, 0.0052),   // 163-169
    vec4<f32>(0.3823, 0.330, 2.0, 0.0063), vec4<f32>(0.3823, 0.480, 3.0, 0.0063),   // 180-187
    vec4<f32>(0.4167, 0.350, 0.0, 0.0031), vec4<f32>(0.4167, 0.485, 4.0, 0.0031),   // 198-201
    vec4<f32>(0.5740, 0.345, 1.0, 0.0104), vec4<f32>(0.5740, 0.480, 3.0, 0.0104),   // 270-281
    vec4<f32>(0.6146, 0.360, 0.0, 0.0083), vec4<f32>(0.6146, 0.485, 5.0, 0.0083),   // 290-299
    vec4<f32>(0.6552, 0.330, 2.0, 0.0052), vec4<f32>(0.6552, 0.480, 4.0, 0.0052),   // 311-317
    vec4<f32>(0.6802, 0.345, 0.0, 0.0052), vec4<f32>(0.6802, 0.485, 3.0, 0.0052),   // 324-330
    vec4<f32>(0.7177, 0.340, 1.0, 0.0052), vec4<f32>(0.7177, 0.480, 4.0, 0.0052),   // 342-348
    vec4<f32>(0.7469, 0.360, 2.0, 0.0063), vec4<f32>(0.7469, 0.485, 5.0, 0.0063),   // 355-362
    vec4<f32>(0.7906, 0.345, 0.0, 0.0156), vec4<f32>(0.7906, 0.480, 3.0, 0.0156),   // 371-387
    vec4<f32>(0.8396, 0.340, 1.0, 0.0146), vec4<f32>(0.8396, 0.485, 4.0, 0.0146),   // 395-410
);

fn g_hash(n: f32) -> f32 {
    return fract(sin(n * 127.1 + 311.7) * 43758.5453);
}

fn g_glow(size: f32, d: f32) -> f32 {
    return exp(-d * d / (size * size));
}

fn g_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let h = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    return length(p - a - ab * h);
}

// Seconds since anchor i last fired, or a large value. Chains run along the hall: a chain starts at a random
// anchor every `period` seconds, walks 6..12 anchors left or right one step every 0.3 s; single random traps
// fire in between so the hall never goes quiet.
fn g_age(i: u32, t: f32, wake: f32) -> f32 {
    let period = mix(9.0, 4.5, wake);
    let fi = f32(i);
    var best = 1e3;
    for (var back = 0; back < 2; back = back + 1) {          // this chain and the previous one may overlap
        let id = floor(t / period) - f32(back);
        let t0 = id * period + g_hash(id * 3.1) * period * 0.35;
        let start = floor(g_hash(id * 7.7) * f32(N_TRAPS));
        let dir = select(-1.0, 1.0, g_hash(id * 5.3) > 0.5);
        let len = 6.0 + floor(g_hash(id * 9.1) * 7.0);
        let step = (fi - start) * dir;
        let k = (step % f32(N_TRAPS) + f32(N_TRAPS)) % f32(N_TRAPS);
        if (k < len) {
            let age = t - (t0 + k * 0.3);
            if (age >= 0.0 && age < best) { best = age; }
        }
    }
    let lone_period = mix(3.2, 1.6, wake);                    // singles between chains
    let lid = floor(t / lone_period);
    if (floor(g_hash(lid * 2.9) * f32(N_TRAPS)) == fi) {
        let age = t - (lid * lone_period + g_hash(lid * 4.3) * 0.5);
        if (age >= 0.0 && age < best) { best = age; }
    }
    return best;
}

fn g_trap(p: vec2<f32>, a: vec4<f32>, age: f32, wake: f32) -> vec3<f32> {
    let c = a.xy;
    let hw = max(a.w, 0.004);
    let kind = a.z;
    let steel = vec3<f32>(0.75, 0.85, 0.80);
    let fire_col = mix(vec3<f32>(1.0, 0.45, 0.12), vec3<f32>(1.0, 0.12, 0.06), wake);   // red-hot in phase 3
    if (kind == TRAP_BLADE) {
        if (age > 0.35) { return vec3<f32>(0.0); }
        let out = sin(clamp(age / 0.35, 0.0, 1.0) * 3.14159);
        let d = g_segment(p, c - vec2<f32>(hw, 0.0), c + vec2<f32>(-hw + 2.0 * hw * out, 0.0));
        return steel * g_glow(0.0016, d) * 0.9 + vec3<f32>(1.0, 0.95, 0.8) * g_glow(0.003, length(p - (c + vec2<f32>(-hw + 2.0 * hw * out, 0.0)))) * out;
    }
    if (kind == TRAP_PENDULUM) {
        if (age > 2.4) { return vec3<f32>(0.0); }
        let anchor = c - vec2<f32>(0.0, 0.05);
        let ang = 0.9 * exp(-age * 1.1) * sin(age * 6.0);
        let tip = anchor + vec2<f32>(sin(ang), cos(ang)) * 0.065;
        let rod = g_glow(0.0010, g_segment(p, anchor, tip)) * 0.25;
        let blade = g_glow(0.0045, length(p - tip)) * (0.4 + 0.6 * abs(cos(age * 6.0)));
        return steel * (rod + blade) * exp(-age * 0.6);
    }
    if (kind == TRAP_DARTS) {
        if (age > 0.6) { return vec3<f32>(0.0); }
        var col = vec3<f32>(0.0);
        for (var j = 0; j < 4; j = j + 1) {
            let fj = f32(j);
            let tt = age - fj * 0.06;
            if (tt < 0.0 || tt > 0.3) { continue; }
            let x = c.x - hw + (tt / 0.3) * 2.0 * hw;
            let y = c.y - 0.012 + fj * 0.008;
            let d = g_segment(p, vec2<f32>(x - 0.006, y), vec2<f32>(x, y));
            col = col + vec3<f32>(0.9, 0.8, 0.6) * g_glow(0.0012, d);
            col = col + vec3<f32>(0.5, 0.45, 0.4) * g_glow(0.004, length(p - vec2<f32>(c.x + hw, y))) * smoothstep(0.25, 0.3, tt);
        }
        return col;
    }
    if (kind == TRAP_FIRE) {
        if (age > 0.9) { return vec3<f32>(0.0); }
        let env = smoothstep(0.0, 0.08, age) * (1.0 - smoothstep(0.55, 0.9, age));
        let q = p - c;
        let flick = 0.85 + 0.15 * sin(age * 40.0 + q.y * 300.0);
        let jet = g_glow(hw * 0.6 + 0.002, q.x) * smoothstep(-0.10, 0.0, q.y) * (1.0 - smoothstep(0.0, 0.004, q.y));
        let wash = g_glow(0.05, length(q + vec2<f32>(0.0, 0.03))) * 0.15;
        return fire_col * (jet * flick + wash) * env;
    }
    if (kind == TRAP_SPIKES) {
        if (age > 0.8) { return vec3<f32>(0.0); }
        let up = smoothstep(0.0, 0.06, age) * (1.0 - smoothstep(0.45, 0.8, age));
        let q = p - c;
        let teeth = 0.5 + 0.5 * cos(q.x * 900.0);
        let rows = smoothstep(-0.02 * up, 0.0, q.y) * (1.0 - smoothstep(0.0, 0.002, q.y)) * step(abs(q.x), hw);
        return steel * rows * teeth * 0.7 + vec3<f32>(0.9) * g_glow(0.006, length(q)) * smoothstep(0.0, 0.05, age) * exp(-age * 10.0);
    }
    // TRAP_CRUSH
    if (age > 1.2) { return vec3<f32>(0.0); }
    let q = p - c;
    let drop = clamp(age / 0.18, 0.0, 1.0);
    let block_y = -0.06 + 0.055 * drop * drop;
    let edge = g_glow(0.0015, abs(q.y - block_y)) * step(abs(q.x), hw);
    let dust = g_glow(hw + 0.006 + age * 0.02, length(q)) * smoothstep(0.17, 0.2, age) * exp(-(age - 0.18) * 3.0);
    return vec3<f32>(0.45, 0.42, 0.38) * edge * 0.6 + vec3<f32>(0.55, 0.5, 0.45) * dust * 0.5;
}

fn tomb_gauntlet(far_uv: vec2<f32>, time: f32, wake: f32) -> vec3<f32> {
    var col = vec3<f32>(0.0);
    for (var i = 0u; i < N_TRAPS; i = i + 1u) {
        let a = TRAPS[i];
        if (abs(far_uv.x - a.x) > a.w + 0.08) { continue; }   // cheap reject: effects stay near their gap
        let age = g_age(i, time, wake);
        if (age < 3.0) { col = col + g_trap(far_uv, a, age, wake); }
    }
    // Readability cap: the gauntlet must never outshine the fighters (docs: fairness and readability).
    let cap = mix(0.55, 0.8, wake);
    return min(col, vec3<f32>(cap));
}
