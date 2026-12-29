fn stage(uv: vec2<f32>, px: vec2<f32>) -> vec4<f32> {
    let c = colour_at(uv);
    let sky = params[0].rgb;
    if !has_surface(px) {
        return vec4<f32>(mix(c.rgb, sky, 1.0 - c.a), 1.0);
    }
    let p = world_position(px);
    let away = max(distance(p, view.eye) - params[1].x, 0.0);
    let height = exp(-max(p.z, 0.0) * params[1].y);
    let amount = 1.0 - exp(-away * params[0].w * mix(0.35, 1.0, height));
    return vec4<f32>(mix(c.rgb, sky, amount), 1.0);
}
