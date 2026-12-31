@group(0) @binding(0) var edges: texture_2d<f32>;
@group(0) @binding(1) var weights: texture_2d<f32>;

@fragment
fn fringe_pixel_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    return gathered_edge(textureLoad(edges, px, 0), textureLoad(weights, px, 0).r);
}
