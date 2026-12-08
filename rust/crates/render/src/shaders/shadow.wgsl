// Directional shadow map: depth-only render of the skinned fighters from
// the key light (standard Z, compare LessEqual).

struct ShadowFrame {
    light_view_proj: mat4x4<f32>,
};

struct Draw {
    model: mat4x4<f32>,
    params: vec4<f32>,
    joints: array<mat4x4<f32>, 128>,
};

@group(0) @binding(0) var<uniform> frame: ShadowFrame;
@group(1) @binding(0) var<uniform> draw: Draw;

struct SkinIn {
    @location(0) position: vec3<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

@vertex
fn vs_shadow(v: SkinIn) -> @builtin(position) vec4<f32> {
    let ws = v.weights / max(v.weights.x + v.weights.y + v.weights.z + v.weights.w, 1e-6);
    let s = draw.joints[v.joints.x] * ws.x + draw.joints[v.joints.y] * ws.y
          + draw.joints[v.joints.z] * ws.z + draw.joints[v.joints.w] * ws.w;
    return frame.light_view_proj * (draw.model * (s * vec4<f32>(v.position, 1.0)));
}
