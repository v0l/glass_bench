fn local_row(index: u32, k: u32) -> vec4<f32> {
    return frame.local_light[index * 4u + k];
}

fn local_count() -> u32 {
    return min(u32(frame.local.x), LOCAL_LIGHTS);
}

fn local_weight(index: u32, to: vec3<f32>) -> f32 {
    let head = local_row(index, 0u);
    let cone = local_row(index, 2u);
    let edge = local_row(index, 3u);
    let away = length(to);
    if (head.w <= 0.0 || away >= head.w) {
        return 0.0;
    }
    var weight = pow(max(1.0 - away / head.w, 0.0), 2.0 - clamp(edge.z, 0.0, 1.0));
    if (cone.w >= 0.5) {
        let outer = cone.x;
        let inner = cone.y;
        let along = dot(normalize(to), cone.xyz);
        if (along <= outer) {
            return 0.0;
        }
        if (along < inner) {
            weight *= clamp((along - outer) / max(inner - outer, 1.0e-6), 0.0, 1.0);
        }
    }
    return weight;
}

fn local_lit(index: u32, s: Surface, v: vec3<f32>) -> vec3<f32> {
    let to = local_row(index, 0u).xyz - s.pos;
    let weight = local_weight(index, to);
    if (weight <= 0.0) {
        return vec3<f32>(0.0);
    }
    let light = local_row(index, 1u);
    return brdf(s, v, normalize(to)) * light.xyz * light.w * weight * PI;
}

fn local_skin_all(s: Surface) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < local_count(); i++) {
        sum += local_skin(i, s);
    }
    return sum;
}

fn local_skin(index: u32, s: Surface) -> vec3<f32> {
    let to = local_row(index, 0u).xyz - s.pos;
    let weight = local_weight(index, to);
    if (weight <= 0.0) {
        return vec3<f32>(0.0);
    }
    let light = local_row(index, 1u);
    let facing = max(dot(s.n, normalize(to)), 0.0);
    return light.xyz * light.w * facing * weight;
}

fn local_hair(index: u32, s: Surface, along: vec3<f32>, rough: f32, v: vec3<f32>) -> vec3<f32> {
    let to = local_row(index, 0u).xyz - s.pos;
    let weight = local_weight(index, to);
    if (weight <= 0.0) {
        return vec3<f32>(0.0);
    }
    let light = local_row(index, 1u);
    let l = normalize(to);
    return strand_light(
        s.albedo,
        rough,
        along,
        v,
        l,
        dot(s.n, l),
        weight,
    ) * light.xyz * light.w * PI;
}