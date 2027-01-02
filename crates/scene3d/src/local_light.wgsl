struct LocalLight {
    towards: vec3<f32>,
    radiance: vec3<f32>,
}

fn local_count() -> u32 {
    return u32(frame.areas.z);
}

fn local_row(index: u32, k: u32) -> vec4<f32> {
    return textureLoad(area_lights, vec2<u32>(k, u32(frame.areas.x) + index), 0);
}

fn local_open(index: u32, pos: vec3<f32>, ng: vec3<f32>) -> f32 {
    let edge = local_row(index, 3u);
    if edge.z < 0.5 {
        return 1.0;
    }
    let centre = local_row(index, 0u).xyz;
    let toward = local_row(index, 2u).xyz;
    let window = local_row(index, 4u);
    let across = local_row(index, 5u);
    let up = local_row(index, 6u).xyz;
    let near = edge.w;
    let far = across.w;
    let away = dot(pos - centre, toward);
    if away <= near {
        return 1.0;
    }
    let texel = window.zw / vec2<f32>(textureDimensions(shadow_map));
    let moved = pos + ng * away * max(texel.x, texel.y) * 2.0 - centre;
    let depth = dot(moved, toward);
    let slope = vec2<f32>(dot(moved, across.xyz), dot(moved, up)) / depth;
    let layer = u32(edge.z) - 1u;
    var open = 0.0;
    for (var i = 0u; i < 9u; i++) {
        let step = vec2<f32>(f32(i % 3u), f32(i / 3u)) - 1.0;
        let uv = (slope + step * texel - window.xy) / window.zw;
        let at = vec2<f32>(uv.x, 1.0 - uv.y);
        if any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(1.0)) {
            open += 1.0;
            continue;
        }
        let shown = near * far / (far - map_depth(at, layer) * (far - near));
        open += select(0.0, 1.0, depth <= shown + depth * max(texel.x, texel.y));
    }
    return open / 9.0;
}

fn local_light(index: u32, pos: vec3<f32>, ng: vec3<f32>) -> LocalLight {
    var light = LocalLight(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0));
    if (draw.lamps[(index / 32u) % 4u] & (1u << (index % 32u))) == 0u {
        return light;
    }
    let head = local_row(index, 0u);
    let to = head.xyz - pos;
    let away = length(to);
    if away <= 0.0 || away >= head.w {
        return light;
    }
    let colour = local_row(index, 1u);
    let cone = local_row(index, 2u);
    var weight = pow(1.0 - away / head.w, 2.0 - colour.w);
    light.towards = to / away;
    if any(cone.xyz != vec3<f32>(0.0)) {
        let edge = local_row(index, 3u);
        let along = dot(-light.towards, cone.xyz);
        weight *= clamp((along - edge.x) / max(edge.y - edge.x, 1.0e-6), 0.0, 1.0);
    }
    if weight > 0.0 {
        weight *= local_open(index, pos, ng);
    }
    light.radiance = colour.rgb * weight;
    return light;
}

fn local_lit(s: Surface, v: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < local_count(); i++) {
        let light = local_light(i, s.pos, s.ng);
        let facing = dot(s.n, light.towards);
        if facing > 0.0 && any(light.radiance > vec3<f32>(0.0)) {
            sum += brdf(s, v, light.towards) * light.radiance * PI * facing;
        }
    }
    return sum;
}

fn local_skin(s: Surface) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < local_count(); i++) {
        let light = local_light(i, s.pos, s.ng);
        sum += light.radiance * max(dot(s.n, light.towards), 0.0);
    }
    return sum;
}

fn local_skin_gloss(s: Surface, v: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < local_count(); i++) {
        let light = local_light(i, s.pos, s.ng);
        if any(light.radiance > vec3<f32>(0.0)) {
            sum += skin_lobes(s, v, light.towards) * light.radiance * PI;
        }
    }
    return sum;
}

fn local_hair(s: Surface, along: vec3<f32>, rough: f32, v: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < local_count(); i++) {
        let light = local_light(i, s.pos, s.ng);
        if any(light.radiance > vec3<f32>(0.0)) {
            let front = dot(s.n, light.towards);
            sum += strand_light(s.albedo, rough, along, v, light.towards, front, 1.0) * light.radiance * PI;
        }
    }
    return sum;
}
