@group(1) @binding(1) var sky_map: texture_2d<f32>;

@fragment
fn backdrop_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let from_centre = (at.xy - frame.viewport.xy * 0.5) / frame.right.w;
    var d = frame.forward.xyz;
    if !orthographic() {
        d = normalize(frame.forward.xyz + frame.right.xyz * from_centre.x - frame.up.xyz * from_centre.y);
    }
    return vec4<f32>(equirect(sky_map, turned(d)) * frame.env.y * frame.key.w, 1.0);
}
