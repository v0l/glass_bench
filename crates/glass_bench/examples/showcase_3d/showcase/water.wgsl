fn material(p: MaterialPoint) -> MaterialPoint {
    let time = global(0u).x;
    let distance_fade = 1.0 / (1.0 + dot(p.position.xy, p.position.xy) * 0.04);
    var slope = vec2<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        let angle = f32(i) * 1.9 + 0.4;
        let direction = vec2<f32>(cos(angle), sin(angle));
        let frequency = 2.2 + f32(i) * 1.7;
        slope += direction * cos(dot(p.position.xy, direction) * frequency + time * (0.8 + f32(i) * 0.25)) * 0.022;
    }
    var out = p;
    out.normal = normalize(vec3<f32>(slope * distance_fade, 1.0));
    return out;
}
