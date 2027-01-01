@group(1) @binding(1) var sky_map: texture_2d<f32>;

struct Sight {
    origin: vec3<f32>,
    d: vec3<f32>,
}

fn sight(at: vec2<f32>) -> Sight {
    let from_centre = (at - frame.viewport.xy * 0.5) / frame.right.w;
    let across = frame.right.xyz * from_centre.x - frame.up.xyz * from_centre.y;
    if orthographic() {
        return Sight(frame.eye.xyz + across * frame.up.w, frame.forward.xyz);
    }
    return Sight(frame.eye.xyz, normalize(frame.forward.xyz + across));
}

fn fog_over_sky(ray: Sight) -> f32 {
    if frame.fog_shape.x <= 0.0 {
        return 0.0;
    }
    let height = to_z_up(ray.origin, frame.forward.w).z;
    return 1.0 - fog_clear(frame.fog_shape, height, to_z_up(ray.d, frame.forward.w).z, ENDLESS);
}

@fragment
fn backdrop_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let ray = sight(at.xy);
    let sky = equirect(sky_map, turned(ray.d)) * frame.env.y * frame.key.w;
    return vec4<f32>(mix(sky, frame.fog_colour.rgb, fog_over_sky(ray)), 1.0);
}

@fragment
fn haze_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let amount = fog_over_sky(sight(at.xy));
    return vec4<f32>(frame.fog_colour.rgb * amount, amount);
}
