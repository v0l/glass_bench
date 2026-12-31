struct AreaLight {
    centre: vec3<f32>,
    across: vec3<f32>,
    up: vec3<f32>,
    normal: vec3<f32>,
    half_size: vec2<f32>,
    radiance: vec3<f32>,
    layer: u32,
    near: f32,
    far: f32,
    low: vec2<f32>,
    span: vec2<f32>,
}

fn area_light(index: u32) -> AreaLight {
    let row = i32(index);
    let centre = textureLoad(area_lights, vec2<i32>(0, row), 0);
    let across = textureLoad(area_lights, vec2<i32>(1, row), 0);
    let up = textureLoad(area_lights, vec2<i32>(2, row), 0);
    let window = textureLoad(area_lights, vec2<i32>(4, row), 0);
    var out: AreaLight;
    out.centre = centre.xyz;
    out.half_size = vec2<f32>(length(across.xyz), length(up.xyz));
    out.across = across.xyz / out.half_size.x;
    out.up = up.xyz / out.half_size.y;
    out.normal = cross(out.up, out.across);
    out.radiance = textureLoad(area_lights, vec2<i32>(3, row), 0).rgb;
    out.layer = u32(up.w);
    out.near = centre.w;
    out.far = across.w;
    out.low = window.xy;
    out.span = window.zw;
    return out;
}
