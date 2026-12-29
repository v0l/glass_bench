fn lava_hash(p: vec3<f32>) -> f32 {
    let q = vec3<u32>(vec3<i32>(p));
    var h = (q.x * 73856093u) ^ (q.y * 19349663u) ^ (q.z * 83492791u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32((h ^ (h >> 16u)) & 65535u) / 65535.0;
}

fn lava_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let x = vec2<f32>(0.0, 1.0);
    let low = mix(mix(lava_hash(i), lava_hash(i + x.yxx), s.x), mix(lava_hash(i + x.xyx), lava_hash(i + x.yyx), s.x), s.y);
    let high = mix(mix(lava_hash(i + x.xxy), lava_hash(i + x.yxy), s.x), mix(lava_hash(i + x.xyy), lava_hash(i + x.yyy), s.x), s.y);
    return mix(low, high, s.z);
}

fn material(p: MaterialPoint) -> MaterialPoint {
    let time = global(0u).x;
    var sum = 0.0;
    var weight = 0.5;
    var at = p.position * 2.4 + vec3<f32>(0.0, 0.0, -time * 0.18);
    for (var i = 0; i < 4; i++) {
        sum += abs(lava_noise(at) * 2.0 - 1.0) * weight;
        at = at * 2.03 + 7.1;
        weight *= 0.5;
    }
    let heat = pow(1.0 - smoothstep(0.02, 0.34, sum), 2.0);
    var out = p;
    out.colour = mix(vec3<f32>(0.05, 0.04, 0.04), vec3<f32>(0.16, 0.12, 0.11), sum);
    out.emission = mix(vec3<f32>(1.6, 0.12, 0.0), vec3<f32>(6.0, 2.4, 0.4), heat) * heat;
    return out;
}
