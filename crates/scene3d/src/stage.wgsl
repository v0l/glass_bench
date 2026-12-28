struct View {
    view_proj: mat4x4<f32>,
    eye: vec3<f32>,
    ortho_distance: f32,
    right: vec3<f32>,
    focal: f32,
    up: vec3<f32>,
    near: f32,
    forward: vec3<f32>,
    far: f32,
    size: vec2<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var input: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;
@group(0) @binding(3) var depth_map: texture_depth_2d;
@group(0) @binding(4) var<uniform> params: array<vec4<f32>, PARAM_COUNT>;

fn colour_at(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(input, input_sampler, uv, 0.0);
}

fn has_surface(px: vec2<f32>) -> bool {
    return textureLoad(depth_map, vec2<i32>(px), 0) < 1.0;
}

fn view_distance(px: vec2<f32>) -> f32 {
    let z = textureLoad(depth_map, vec2<i32>(px), 0);
    if view.ortho_distance > 0.0 {
        return view.near + z * (view.far - view.near);
    }
    return view.far * view.near / max(view.far - z * (view.far - view.near), 1.0e-12);
}

fn world_position(px: vec2<f32>) -> vec3<f32> {
    let d = view_distance(px);
    let across = select(d, view.ortho_distance, view.ortho_distance > 0.0) / view.focal;
    let from_centre = (px - view.size * 0.5) * across;
    return view.eye + view.forward * d + view.right * from_centre.x - view.up * from_centre.y;
}

@fragment
fn stage_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return stage(at.xy / view.size, at.xy);
}
