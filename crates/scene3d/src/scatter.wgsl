@group(1) @binding(1) var skin_light: texture_2d<f32>;
@group(1) @binding(2) var skin_sampler: sampler;
@group(1) @binding(3) var<uniform> kernel: array<vec4<f32>, MOST_TAPS>;

fn spread_along(at: vec2<f32>, direction: vec2<f32>) -> vec4<f32> {
    let px = vec2<i32>(at);
    let here = textureLoad(skin_light, px, 0);
    if here.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    let away = distance_at(px);
    let reach = here.a * pixels_per_unit(away);
    var sum = here.rgb * kernel[0].rgb;
    let taps = u32(frame.effects.w);
    for (var i = 1u; i < taps; i++) {
        let to = at + direction * kernel[i].w * reach;
        let texel = textureSampleLevel(skin_light, skin_sampler, to / frame.viewport.xy, 0.0);
        let share = texel.a / here.a;
        let gap = abs(distance_at(vec2<i32>(to)) - away) / here.a;
        let follow = clamp(gap, 0.0, 1.0);
        let near = select(here.rgb, texel.rgb / max(share, 1.0e-3), share > 0.05);
        sum += mix(near, here.rgb, follow) * kernel[i].rgb;
    }
    return vec4<f32>(sum, here.a);
}

@fragment
fn across_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return spread_along(at.xy, vec2<f32>(1.0, 0.0));
}

@fragment
fn down_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return spread_along(at.xy, vec2<f32>(0.0, 1.0));
}
