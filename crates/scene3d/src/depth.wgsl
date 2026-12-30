@group(1) @binding(0) var depth_map: texture_2d<f32>;

fn distance_at(px: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth_map));
    return distance_of(textureLoad(depth_map, clamp(px, vec2<i32>(0), size - 1), 0).r);
}

fn covered(px: vec2<i32>) -> bool {
    return textureLoad(depth_map, px, 0).r < 1.0;
}

fn pixels_per_unit(away: f32) -> f32 {
    return frame.right.w / select(away, frame.up.w, orthographic());
}

fn view_position(px: vec2<i32>) -> vec3<f32> {
    let d = distance_at(px);
    let from_centre = vec2<f32>(px) + 0.5 - frame.viewport.xy * 0.5;
    let across = 1.0 / pixels_per_unit(d);
    return vec3<f32>(from_centre.x * across, -from_centre.y * across, d);
}
