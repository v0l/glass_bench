const TAPS: u32 = 48u;
const WIDEST: f32 = 0.03;

fn circle(px: vec2<f32>) -> vec2<f32> {
    let focus = params[0].y;
    var away = 1.0e9;
    if has_surface(px) {
        away = view_distance(px);
    }
    let blur = view.focal * params[0].x * 0.5 * abs(away - focus) / (away * focus);
    return vec2<f32>(min(blur, view.size.y * WIDEST), away);
}

fn stage(uv: vec2<f32>, px: vec2<f32>) -> vec4<f32> {
    let own = circle(px);
    let widest = view.size.y * WIDEST;
    let turn = fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715)))) * 6.2831853;
    var sum = textureLoad(input, vec2<i32>(px), 0);
    var total = 1.0;
    for (var i = 0u; i < TAPS; i++) {
        let r = sqrt((f32(i) + 0.5) / f32(TAPS)) * widest;
        let phi = f32(i) * 2.39996323 + turn;
        let at = clamp(px + r * vec2<f32>(cos(phi), sin(phi)), vec2<f32>(0.5), view.size - 0.5);
        var other = circle(at);
        if other.y > own.y {
            other.x = min(other.x, own.x * 2.0);
        }
        let weight = smoothstep(r - 0.75, r + 0.75, other.x);
        sum += mix(sum / total, colour_at(at / view.size), weight);
        total += 1.0;
    }
    return sum / total;
}
