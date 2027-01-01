struct Frame {
    view_proj: mat4x4<f32>,
    light_proj: array<mat4x4<f32>, MOST_SHADOWS>,
    cascades: array<vec4<f32>, MOST_SHADOWS>,
    eye: vec4<f32>,
    key: vec4<f32>,
    fill: vec4<f32>,
    key_radiance: vec4<f32>,
    fill_radiance: vec4<f32>,
    sky: vec4<f32>,
    ground: vec4<f32>,
    cap: vec4<f32>,
    clip: vec4<f32>,
    viewport: vec4<f32>,
    forward: vec4<f32>,
    debug: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    env: vec4<f32>,
    shadow: vec4<f32>,
    effects: vec4<f32>,
    irradiance: array<vec4<f32>, 9>,
    globals: array<vec4<f32>, 4>,
    strands: vec4<f32>,
    areas: vec4<f32>,
    fog_colour: vec4<f32>,
    fog_shape: vec4<f32>,
    local: vec4<f32>,
    local_light: array<vec4<f32>, LOCAL_LIGHTS * 4>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

fn orthographic() -> bool {
    return frame.up.w > 0.0;
}

fn fog_left(pos: vec3<f32>) -> f32 {
    if frame.fog_shape.x <= 0.0 {
        return 1.0;
    }
    let away = pos - frame.eye.xyz;
    var reach = length(away);
    var origin = frame.eye.xyz;
    var d = away / max(reach, 1.0e-12);
    if orthographic() {
        d = frame.forward.xyz;
        reach = dot(away, d);
        origin = pos - d * reach;
    }
    return fog_clear(frame.fog_shape, to_z_up(origin, frame.forward.w).z, to_z_up(d, frame.forward.w).z, reach);
}

fn fogged(colour: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
    if frame.fog_shape.x <= 0.0 {
        return colour;
    }
    return mix(frame.fog_colour.rgb, colour, fog_left(pos));
}

fn shared_out(taps: u32) -> u32 {
    return select(taps, (taps + 1u) / 2u, frame.viewport.w > 1.5);
}

fn distance_of(z: f32) -> f32 {
    let near = frame.debug.y;
    let far = frame.debug.z;
    if orthographic() {
        return near + z * (far - near);
    }
    return far * near / max(far - z * (far - near), 1.0e-12);
}
