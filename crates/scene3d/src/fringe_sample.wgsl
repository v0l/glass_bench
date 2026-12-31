@group(0) @binding(0) var edges: texture_multisampled_2d<f32>;
@group(0) @binding(1) var weights: texture_multisampled_2d<f32>;

@fragment
fn fringe_sample_fragment(
    @builtin(position) at: vec4<f32>,
    @builtin(sample_index) index: u32,
) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    return gathered_edge(textureLoad(edges, px, index), textureLoad(weights, px, index).r);
}
