fn material(p: MaterialPoint) -> MaterialPoint {
    let rows = p.uv.y * 12.0;
    let cell = vec2<f32>(p.uv.x * 20.0 + 0.5 * floor(rows) + global(0u).x * 0.1, rows);
    let from_middle = (fract(cell) - 0.5) * vec2<f32>(max(sin(p.uv.y * PI), 0.25), 1.0);
    var out = p;
    out.opacity = step(0.33, length(from_middle));
    return out;
}
