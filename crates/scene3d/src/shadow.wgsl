const SHADOW_TAPS: u32 = 16u;
const BLOCKER_TAPS: u32 = 12u;
const NEAR_SHARE: u32 = 4u;
const THICKNESS_TAPS: u32 = 4u;
const SKY_TAPS: u32 = 6u;
const WIDEST_PENUMBRA: f32 = 2.0;
const QUAD_BLOCKER_TAPS: u32 = 8u;
const QUAD_SHADOW_TAPS: u32 = 8u;

struct Spiral {
    first: u32,
    stride: u32,
    turn: f32,
    corner: vec2<f32>,
}

fn own_spiral(noise: f32) -> Spiral {
    return Spiral(0u, 1u, noise * TAU, vec2<f32>(0.5));
}

fn quad_spiral(px: vec2<f32>, shift: f32) -> Spiral {
    let at = vec2<u32>(px);
    let corner = at % 2u;
    let noise = gradient_noise(vec2<f32>(at / 2u) + shift);
    return Spiral(corner.x + corner.y * 2u, 4u, noise * TAU, vec2<f32>(corner));
}

fn spiral_tap(s: Spiral, i: u32, taps: u32) -> vec2<f32> {
    return vogel(i * s.stride + s.first, taps * s.stride, s.turn);
}

fn pooled(s: Spiral, mine: vec2<f32>) -> vec2<f32> {
    if s.stride == 1u {
        return mine;
    }
    let row = mine + dpdxFine(mine) * (0.5 - s.corner.x);
    return max(row + dpdyFine(row) * (0.5 - s.corner.y), vec2<f32>(0.0));
}

fn quad_shadowed(pos: vec3<f32>, ng: vec3<f32>, px: vec2<f32>) -> vec2<f32> {
    var open = vec2<f32>(1.0);
    if frame.shadow.x > 0.5 {
        let cascade = cascade_at(pos, floor(px * 0.5));
        let towards = select(ng, -ng, dot(ng, frame.key.xyz) < 0.0);
        let spiral = quad_spiral(px, 0.0);
        if frame.shadow.y > 0.5 {
            open.x = contact_hardened(pos, towards, cascade, spiral, QUAD_BLOCKER_TAPS, QUAD_SHADOW_TAPS);
        } else {
            open.x = evenly_softened(pos, towards, cascade, spiral, QUAD_SHADOW_TAPS);
        }
    }
    let layer = u32(frame.fill_radiance.w);
    if layer > 0u {
        let towards = select(ng, -ng, dot(ng, frame.fill.xyz) < 0.0);
        let spiral = quad_spiral(px, 17.0);
        open.y = contact_hardened(pos, towards, layer - 1u, spiral, QUAD_BLOCKER_TAPS, QUAD_SHADOW_TAPS);
    }
    return min(open, vec2<f32>(1.0));
}

fn cascade_at(pos: vec3<f32>, px: vec2<f32>) -> u32 {
    let count = u32(frame.shadow.x);
    let away = dot(pos - frame.eye.xyz, frame.forward.xyz) * (1.0 + CASCADE_BLEND * gradient_noise(px));
    var cascade = 0u;
    while cascade + 1u < count && away > frame.cascades[cascade].x {
        cascade++;
    }
    return cascade;
}

fn shadowed(pos: vec3<f32>, ng: vec3<f32>, px: vec2<f32>) -> f32 {
    let count = u32(frame.shadow.x);
    if count == 0u {
        return 1.0;
    }
    let noise = gradient_noise(px);
    let cascade = cascade_at(pos, px);
    if frame.shadow.y > 0.5 {
        return contact_hardened(pos, ng, cascade, own_spiral(noise), BLOCKER_TAPS, SHADOW_TAPS);
    }
    return evenly_softened(pos, ng, cascade, own_spiral(noise), SHADOW_TAPS);
}

fn evenly_softened(pos: vec3<f32>, ng: vec3<f32>, cascade: u32, spiral: Spiral, taps: u32) -> f32 {
    let settings = frame.cascades[cascade];
    let c = dot(ng, frame.key.xyz);
    let moved = pos + ng * settings.y * (sqrt(max(1.0 - c * c, 0.0)) + 0.25);
    let at = frame.light_proj[cascade] * vec4<f32>(moved, 1.0);
    let uv = at.xy * vec2<f32>(0.5, -0.5) + 0.5;
    var sum = 0.0;
    for (var i = 0u; i < taps; i++) {
        let tap = uv + spiral_tap(spiral, i, taps) * settings.z;
        sum += textureSampleCompareLevel(shadow_map, shadow_sampler, tap, cascade, at.z);
    }
    return pooled(spiral, vec2<f32>(sum)).x / f32(taps);
}

fn buried(pos: vec3<f32>, ng: vec3<f32>, px: vec2<f32>) -> f32 {
    if frame.shadow.x < 0.5 {
        return 0.0;
    }
    let cascade = cascade_at(pos, px);
    let texel = 1.0 / f32(textureDimensions(shadow_map).x);
    let s = shade_at(pos, ng, cascade);
    let turn = gradient_noise(px) * TAU;
    var sum = 0.0;
    for (var i = 0u; i < THICKNESS_TAPS; i++) {
        let at = s.at.xy + vogel(i, THICKNESS_TAPS, turn) * texel * 2.0;
        sum += max(s.at.z - map_depth(at, cascade), 0.0) * s.range;
    }
    return sum / f32(THICKNESS_TAPS);
}

fn fill_shadowed(pos: vec3<f32>, ng: vec3<f32>, px: vec2<f32>) -> f32 {
    let layer = u32(frame.fill_radiance.w);
    if layer == 0u || dot(ng, frame.fill.xyz) <= 0.0 {
        return 1.0;
    }
    return contact_hardened(pos, ng, layer - 1u, own_spiral(gradient_noise(px + 17.0)), BLOCKER_TAPS, SHADOW_TAPS);
}

struct Shade {
    cascade: u32,
    at: vec3<f32>,
    per_world: f32,
    range: f32,
    slope: vec2<f32>,
}

fn shade_at(pos: vec3<f32>, ng: vec3<f32>, cascade: u32) -> Shade {
    let m = frame.light_proj[cascade];
    let x = vec3<f32>(m[0].x, m[1].x, m[2].x);
    let y = vec3<f32>(m[0].y, m[1].y, m[2].y);
    let z = vec3<f32>(m[0].z, m[1].z, m[2].z);
    let deep = length(z);
    let wide = length(x);
    let at = m * vec4<f32>(pos, 1.0);
    let lean = -max(-dot(ng, z) / deep, 0.3);
    var out: Shade;
    out.cascade = cascade;
    out.at = vec3<f32>(at.xy * vec2<f32>(0.5, -0.5) + 0.5, at.z);
    out.per_world = wide * 0.5;
    out.range = 1.0 / deep;
    out.slope = -vec2<f32>(dot(ng, x), -dot(ng, y)) / (wide * lean) * deep / out.per_world;
    return out;
}

fn sky_patches() -> u32 {
    if !SKY_SHADOWED {
        return 0u;
    }
    return u32(frame.sky.w);
}

fn occlusion_drawn() -> bool {
    return frame.effects.x > 0.5 || sky_patches() > 0u;
}

fn sky_glimpsed(pos: vec3<f32>, ng: vec3<f32>, spiral: Spiral) -> f32 {
    let patches = sky_patches();
    let size = vec2<f32>(textureDimensions(sky_depth));
    var seen = 0.0;
    var whole = 0.0;
    for (var i = 0u; i < patches; i++) {
        let layer = u32(frame.ground.w) + i;
        let settings = frame.cascades[layer];
        let m = frame.light_proj[layer];
        let light = max(-dot(ng, normalize(vec3<f32>(m[0].z, m[1].z, m[2].z))), 0.0) * settings.x;
        if light <= 0.0 {
            continue;
        }
        let s = shade_at(pos, ng, layer);
        let offset = spiral_tap(spiral, i % SKY_TAPS, SKY_TAPS) * 1.5 / size.x;
        let lifted = s.at.z - 1.5 / (size.x * s.per_world * s.range) + dot(s.slope, offset);
        whole += light;
        seen += select(light, 0.0, sky_map_depth(s.at.xy + offset, i, size) < lifted);
    }
    return select(1.0, pooled(spiral, vec2<f32>(seen / max(whole, 1.0e-6))).x, whole > 0.0);
}

fn sky_open(pos: vec3<f32>, ng: vec3<f32>, px: vec2<f32>) -> f32 {
    let patches = sky_patches();
    if patches == 0u {
        return 1.0;
    }
    let size = vec2<f32>(textureDimensions(sky_depth));
    let noise = gradient_noise(px);
    let taps = shared_out(SKY_TAPS);
    var seen = 0.0;
    var whole = 0.0;
    for (var i = 0u; i < patches; i++) {
        let layer = u32(frame.ground.w) + i;
        let settings = frame.cascades[layer];
        let m = frame.light_proj[layer];
        let facing = -dot(ng, normalize(vec3<f32>(m[0].z, m[1].z, m[2].z)));
        if facing <= 0.0 {
            continue;
        }
        let light = facing * settings.x;
        whole += light;
        let s = shade_at(pos, ng, layer);
        let texel = 1.0 / size.x;
        let lifted = s.at.z - texel / s.per_world / s.range * 1.5;
        let turn = fract(noise + f32(i) * 0.618034) * TAU;
        var gap = 0.0;
        var found = 0.0;
        for (var k = 0u; k < SKY_TAPS; k++) {
            let offset = vogel(k, SKY_TAPS, turn) * settings.z;
            let deep = sky_map_depth(s.at.xy + offset, i, size);
            if deep < lifted + dot(s.slope, offset) {
                gap += s.at.z - deep;
                found += 1.0;
            }
        }
        if found < 0.5 {
            seen += light;
            continue;
        }
        let width = clamp(gap / found * s.range * settings.w * s.per_world, texel, settings.z * WIDEST_PENUMBRA);
        var clear = 0.0;
        for (var k = 0u; k < taps; k++) {
            let offset = vogel(k, taps, turn + 1.0) * width;
            let deep = sky_map_depth(s.at.xy + offset, i, size);
            clear += select(1.0, 0.0, deep < lifted + dot(s.slope, offset));
        }
        seen += light * clear / f32(taps);
    }
    return select(1.0, seen / whole, whole > 0.0);
}

fn sky_map_depth(uv: vec2<f32>, layer: u32, size: vec2<f32>) -> f32 {
    let texel = vec2<i32>(floor(uv * size));
    if any(texel < vec2<i32>(0)) || any(texel >= vec2<i32>(size)) {
        return 1.0;
    }
    return textureLoad(sky_depth, texel, layer, 0).r;
}

fn map_depth(uv: vec2<f32>, cascade: u32) -> f32 {
    let size = vec2<f32>(textureDimensions(shadow_map));
    let texel = clamp(vec2<i32>(uv * size), vec2<i32>(0), vec2<i32>(size) - 1);
    return textureLoad(shadow_depth, texel, cascade, 0).r;
}

fn contact_hardened(
    pos: vec3<f32>,
    ng: vec3<f32>,
    cascade: u32,
    spiral: Spiral,
    blocker_taps: u32,
    taps: u32,
) -> f32 {
    let texel = 1.0 / f32(textureDimensions(shadow_map).x);
    let s = shade_at(pos, ng, cascade);
    let lifted = s.at.z - texel / s.per_world / s.range * 1.5;
    let reach = max(frame.cascades[cascade].z, texel * 3.0);
    var mine = vec2<f32>(0.0);
    for (var i = 0u; i < blocker_taps; i++) {
        let offset = spiral_tap(spiral, i, blocker_taps) * reach;
        let depth = map_depth(s.at.xy + offset, cascade);
        if depth < lifted + dot(s.slope, offset) {
            mine += vec2<f32>(s.at.z - depth, 1.0);
        }
    }
    let blockers = pooled(spiral, mine);
    let nearest = texel * 1.5;
    if blockers.y * f32(spiral.stride) < 0.5 {
        return shadow_share(s, lifted, taps / NEAR_SHARE, spiral, nearest);
    }
    let gap = max(blockers.x / blockers.y, 0.0) * s.range;
    let width = clamp(gap * frame.cascades[cascade].w * s.per_world, nearest, reach * WIDEST_PENUMBRA);
    return shadow_share(s, lifted, taps, spiral, width);
}

fn shadow_share(s: Shade, lifted: f32, taps: u32, spiral: Spiral, width: f32) -> f32 {
    var sum = 0.0;
    for (var i = 0u; i < taps; i++) {
        let offset = spiral_tap(spiral, i, taps) * width;
        let level = lifted + dot(s.slope, offset);
        sum += textureSampleCompareLevel(shadow_map, shadow_sampler, s.at.xy + offset, s.cascade, level);
    }
    return pooled(spiral, vec2<f32>(sum)).x / f32(taps);
}
