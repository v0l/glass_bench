@group(0) @binding(0) var<uniform> present: vec4<u32>;
@group(0) @binding(1) var<storage, read> accum: array<vec4<f32>>;

@fragment
fn present_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let sum = accum[u32(at.y) * present.x + u32(at.x)];
    let mean = sum.rgb / max(sum.w, 1.0);
    if present.y == 1u {
        return vec4<f32>(to_srgb(mean), 1.0);
    }
    return vec4<f32>(mean, 1.0);
}
