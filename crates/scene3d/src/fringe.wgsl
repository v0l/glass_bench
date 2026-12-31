fn gathered_edge(sum: vec4<f32>, weight: f32) -> vec4<f32> {
    let hidden = 1.0 - sum.a;
    if hidden < 1.0e-4 {
        discard;
    }
    return vec4<f32>(sum.rgb / max(weight, 1.0e-6), 1.0) * hidden;
}
