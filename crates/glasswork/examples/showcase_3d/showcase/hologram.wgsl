fn material(p: MaterialPoint) -> MaterialPoint {
    let time = global(0u).x;
    let scan = 0.5 + 0.5 * sin(p.position.z * 70.0 - time * 5.0);
    let sweep = pow(fract(p.position.z * 0.5 - time * 0.25), 8.0);
    let view = normalize(frame.eye.xyz - p.position);
    let rim = pow(1.0 - abs(dot(p.normal, view)), 2.0);
    var out = p;
    out.emission = p.colour * (0.15 + 0.5 * scan * rim + 1.6 * rim + 2.0 * sweep);
    out.opacity = clamp(0.12 + 0.3 * scan + 0.6 * rim + sweep, 0.0, 1.0);
    out.colour = vec3<f32>(0.0);
    return out;
}
