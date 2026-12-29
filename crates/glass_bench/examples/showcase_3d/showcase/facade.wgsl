fn window_chance(cell: vec3<f32>) -> f32 {
    return fract(sin(dot(cell, vec3<f32>(12.9898, 78.233, 37.719))) * 43758.5453);
}

fn material(p: MaterialPoint) -> MaterialPoint {
    var out = p;
    if abs(p.normal.z) > 0.5 {
        return out;
    }
    let along = select(p.position.x, p.position.y, abs(p.normal.x) > 0.5);
    let grid = vec2<f32>(along * 9.0, p.position.z * 7.0);
    let cell = fract(grid);
    let softness = fwidth(grid) + 0.001;
    let low = smoothstep(vec2<f32>(0.2), vec2<f32>(0.2) + softness, cell);
    let high = 1.0 - smoothstep(vec2<f32>(0.8) - softness, vec2<f32>(0.8), cell);
    let sharp = 1.0 - smoothstep(0.35, 0.9, max(softness.x, softness.y));
    let glass = mix(0.36, low.x * low.y * high.x * high.y, sharp);
    let block = floor(p.position * vec3<f32>(1.0, 1.0, 0.0));
    let chance = window_chance(vec3<f32>(floor(grid), dot(block, vec3<f32>(1.0, 57.0, 0.0))) + round(p.normal));
    let on = mix(0.35, step(0.62, chance), sharp);
    out.colour = mix(p.colour, vec3<f32>(0.05, 0.07, 0.1), glass);
    out.roughness = mix(0.7, 0.12, glass);
    out.emission = vec3<f32>(1.0, 0.62, 0.25) * glass * on * (0.6 + chance) * global(0u).y;
    return out;
}
