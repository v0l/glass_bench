const AREA_RAYS: u32 = 5u;
const AREA_STEPS: u32 = 10u;

var<private> area_rays: u32 = AREA_RAYS;
var<private> area_steps: u32 = AREA_STEPS;

struct AreaReceiver {
    light: AreaLight,
    slope: vec2<f32>,
    depth: f32,
    normal: vec3<f32>,
    texel: vec2<f32>,
}

fn area_map_at(r: AreaReceiver, slope: vec2<f32>) -> vec2<f32> {
    let uv = (slope - r.light.low) / r.light.span;
    return vec2<f32>(uv.x, 1.0 - uv.y);
}

fn area_map_depth(r: AreaReceiver, slope: vec2<f32>) -> f32 {
    let z = map_depth(area_map_at(r, slope), r.light.layer - 1u);
    return r.light.near * r.light.far / (r.light.far - z * (r.light.far - r.light.near));
}

fn area_level(r: AreaReceiver, offset: vec2<f32>) -> f32 {
    let here = dot(r.normal, vec3<f32>(r.slope, 1.0));
    let there = dot(r.normal, vec3<f32>(r.slope + offset, 1.0));
    let ratio = select(2.0, clamp(here / there, 0.0, 2.0), here * there > 1.0e-6);
    return r.depth * (ratio - max(r.texel.x, r.texel.y));
}

fn area_ray_open(r: AreaReceiver, across: vec2<f32>, jitter: f32) -> bool {
    let room = r.depth - r.light.near;
    for (var i = 0u; i < area_steps; i++) {
        let share = (f32(i) + jitter) / f32(area_steps);
        let next = min((f32(i) + 1.0 + jitter) / f32(area_steps), 1.0);
        let depth = r.depth - room * share * share;
        let reach = room * (next * next - share * share);
        let offset = across * (1.0 / depth - 1.0 / r.depth);
        let shown = area_map_depth(r, r.slope + offset);
        if shown < min(depth, area_level(r, offset)) && shown > depth - reach {
            return false;
        }
    }
    return true;
}

fn area_shadow(light: AreaLight, pos: vec3<f32>, ng: vec3<f32>, turn: f32) -> f32 {
    if light.layer == 0u {
        return 1.0;
    }
    var r: AreaReceiver;
    r.light = light;
    r.texel = light.span / vec2<f32>(textureDimensions(shadow_map));
    let away = dot(pos - light.centre, light.normal);
    if away <= light.near {
        return 1.0;
    }
    let moved = pos + ng * away * max(r.texel.x, r.texel.y) * 1.5 - light.centre;
    r.depth = dot(moved, light.normal);
    r.slope = vec2<f32>(dot(moved, light.across), dot(moved, light.up)) / r.depth;
    r.normal = vec3<f32>(dot(ng, light.across), dot(ng, light.up), dot(ng, light.normal));
    let at = area_map_at(r, r.slope);
    if any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(1.0)) {
        return 1.0;
    }
    let shown = dot(r.normal, vec3<f32>(-r.slope, -1.0)) * r.depth;
    if shown + dot(abs(r.normal.xy), light.half_size) <= 0.0 {
        return 1.0;
    }
    let rays = shared_out(area_rays);
    let start = vec2<f32>(turn / TAU, fract(turn / TAU * 7.0 + 0.5));
    var open = 0.0;
    var above = 0.0;
    for (var i = 0u; i < rays; i++) {
        let spot = fract(start + f32(i) * vec2<f32>(0.75487767, 0.56984029)) * 2.0 - 1.0;
        let across = spot * light.half_size;
        if dot(r.normal, vec3<f32>(across - r.slope * r.depth, -r.depth)) <= 0.0 {
            continue;
        }
        above += 1.0;
        let jitter = fract(start.x * 13.0 + f32(i) * 0.61803399);
        open += select(0.0, 1.0, area_ray_open(r, across, jitter));
    }
    return select(1.0, open / max(above, 1.0), above > 0.0);
}
