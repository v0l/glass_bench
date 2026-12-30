struct BoxOut {
    @builtin(position) clip: vec4<f32>,
}

@vertex
fn box_vertex(@location(0) position: vec3<f32>) -> BoxOut {
    return BoxOut(frame.view_proj * vec4<f32>(position, 1.0));
}
