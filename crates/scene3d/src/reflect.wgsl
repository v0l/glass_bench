const PIXELS_PER_STEP: f32 = 3.0;
const FEWEST_STEPS: f32 = 16.0;
const REFINEMENTS: u32 = 5u;
const ROUGHEST: f32 = 0.75;
const FADE_FROM: f32 = 0.5;
const EDGE: f32 = 0.08;

@group(1) @binding(0) var normal_roughness: texture_2d<f32>;
@group(1) @binding(1) var specular: texture_2d<f32>;
@group(1) @binding(2) var mirrored: texture_2d<f32>;
@group(1) @binding(3) var blurred: texture_2d<f32>;
@group(1) @binding(4) var tile_depths: texture_2d<u32>;
@group(0) @binding(5) var finer_depths: texture_2d<u32>;

fn finite(depth: f32) -> f32 {
    return select(depth, 0.0, depth >= 1.0);
}

@fragment
fn shrink_depth_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<u32> {
    let first = vec2<i32>(at.xy) * SHRINK;
    let last = vec2<i32>(textureDimensions(depth_map)) - 1;
    var range = vec2<f32>(1.0, 0.0);
    for (var y = 0; y < SHRINK; y++) {
        for (var x = 0; x < SHRINK; x++) {
            let depth = textureLoad(depth_map, min(first + vec2<i32>(x, y), last), 0).r;
            range = vec2<f32>(min(range.x, depth), max(range.y, finite(depth)));
        }
    }
    return vec4<u32>(bitcast<vec2<u32>>(range), 0u, 0u);
}

@fragment
fn shrink_tiles_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<u32> {
    let first = vec2<i32>(at.xy) * SHRINK;
    let last = vec2<i32>(textureDimensions(finer_depths)) - 1;
    var range = vec2<f32>(1.0, 0.0);
    for (var y = 0; y < SHRINK; y++) {
        for (var x = 0; x < SHRINK; x++) {
            let finer = bitcast<vec2<f32>>(textureLoad(finer_depths, min(first + vec2<i32>(x, y), last), 0).rg);
            range = vec2<f32>(min(range.x, finer.x), max(range.y, finer.y));
        }
    }
    return vec4<u32>(bitcast<vec2<u32>>(range), 0u, 0u);
}

struct Seen {
    px: vec2<f32>,
    away: f32,
    z: f32,
}

fn seen(p: vec3<f32>) -> Seen {
    let clip = view.view_proj * vec4<f32>(p, 1.0);
    let px = (clip.xy / clip.w * vec2<f32>(0.5, -0.5) + 0.5) * view.size;
    return Seen(px, dot(p - view.eye, view.forward), clip.z / clip.w);
}

fn between(a: Seen, b: Seen, t: f32) -> Seen {
    var away = mix(a.away, b.away, t);
    if view.ortho_distance <= 0.0 {
        away = 1.0 / mix(1.0 / a.away, 1.0 / b.away, t);
    }
    return Seen(mix(a.px, b.px, t), away, mix(a.z, b.z, t));
}

fn step_at(i: f32, steps: f32, jitter: f32) -> f32 {
    return (i + 0.25 + 0.75 * jitter) / steps;
}

fn away_at(a: Seen, b: Seen, t: f32) -> f32 {
    return between(a, b, t).away;
}

fn wholly_behind(a: Seen, b: Seen, range: vec4<f32>, farthest: f32) -> bool {
    let away = vec4<f32>(away_at(a, b, range.x), away_at(a, b, range.y), away_at(a, b, range.z), away_at(a, b, range.w));
    let thickness = max(abs(away.y - away.x), abs(away.w - away.z)) + max(away.y, away.w) * 0.01;
    return min(away.y, away.w) - distance_of(farthest) >= thickness;
}

fn last_step_in_tile(tile: vec2<i32>, start: vec2<f32>, per_px: vec2<f32>, steps: f32, jitter: f32) -> f32 {
    let edge = (vec2<f32>(tile) + step(vec2<f32>(0.0), per_px)) * f32(TILE);
    let leaves = (edge - start) * per_px;
    return floor(min(leaves.x, leaves.y) * steps - 0.26 - 0.75 * jitter);
}

fn first_behind(a: Seen, b: Seen, before: f32, behind: f32) -> f32 {
    var low = before;
    var high = behind;
    for (var i = 0u; i < REFINEMENTS; i++) {
        let middle = (low + high) * 0.5;
        let halfway = between(a, b, middle);
        let front = textureLoad(depth_map, vec2<i32>(halfway.px), 0).r;
        if halfway.z > front && front < 1.0 {
            high = middle;
        } else {
            low = middle;
        }
    }
    return high;
}

fn meets_surface(a: Seen, b: Seen, t: f32, r: vec3<f32>) -> bool {
    let found = between(a, b, t);
    let facing = textureLoad(normal_roughness, vec2<i32>(found.px), 0).xyz;
    if dot(facing, r) > 0.0 {
        return false;
    }
    let marched = b.px - a.px;
    let longest = max(max(abs(marched.x), abs(marched.y)), 1.0);
    let pixel = marched / longest;
    let last = view.size - 1.0;
    let front = view_distance(found.px);
    let nearer = view_distance(clamp(found.px - pixel, vec2<f32>(0.0), last));
    let further = view_distance(clamp(found.px + pixel, vec2<f32>(0.0), last));
    let slope = min(abs(front - nearer), abs(front - further));
    let advance = abs(found.away - away_at(a, b, max(t - 1.0 / longest, 0.0)));
    return found.away - front <= advance + slope;
}

fn scene_colour(uv: vec2<f32>, width: f32) -> vec3<f32> {
    let lod = log2(max(width, 1.0));
    let soft = textureSampleLevel(blurred, input_sampler, uv, max(lod - 1.0, 0.0)).rgb;
    return mix(colour_at(uv).rgb, soft, clamp(lod, 0.0, 1.0));
}

@fragment
fn reflect_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    let here = textureLoad(input, px, 0);
    let surface = textureLoad(normal_roughness, px, 0);
    let weight = textureLoad(specular, px, 0).rgb;
    let roughness = surface.w;
    if !has_surface(at.xy) || roughness >= ROUGHEST || luminance(weight) < 1.0e-3 {
        return here;
    }
    let n = normalize(surface.xyz);
    let p = world_position(at.xy);
    var v = normalize(view.eye - p);
    if view.ortho_distance > 0.0 {
        v = -view.forward;
    }
    let r = reflect(-v, n);
    var reach = view.far - view.near;
    let closing = dot(r, view.forward);
    let depth = dot(p - view.eye, view.forward);
    if view.ortho_distance <= 0.0 && closing < 0.0 {
        reach = min(reach, (depth - view.near * 0.5) / -closing);
    }
    let start = seen(p + n * depth * 1.0e-3);
    var end = seen(p + n * depth * 1.0e-3 + r * reach);
    let span = end.px - start.px;
    let limit = select(vec2<f32>(0.0), view.size, span > vec2<f32>(0.0));
    let to_edge = (limit - start.px) / select(span, vec2<f32>(1.0e-6), abs(span) < vec2<f32>(1.0e-6));
    let shorten = clamp(min(select(1.0, to_edge.x, abs(span.x) > 1.0e-3), select(1.0, to_edge.y, abs(span.y) > 1.0e-3)), 0.0, 1.0);
    end = between(start, end, shorten);
    let steps = floor(clamp(distance(end.px, start.px) / PIXELS_PER_STEP, FEWEST_STEPS, max(view.size.x, view.size.y) / PIXELS_PER_STEP));
    let jitter = gradient_noise(at.xy);
    let marched = end.px - start.px;
    let per_px = 1.0 / select(marched, vec2<f32>(1.0e-6), abs(marched) < vec2<f32>(1.0e-6));
    var before = 0.0;
    var hit = -1.0;
    var i = 0.0;
    var inside = vec2<i32>(-1);
    while i < steps {
        let t = step_at(i, steps, jitter);
        let at_px = mix(start.px, end.px, t);
        let z = mix(start.z, end.z, t);
        let tile = vec2<i32>(at_px) / TILE;
        if any(tile != inside) {
            inside = tile;
            let last = clamp(last_step_in_tile(tile, start.px, per_px, steps, jitter), i, steps - 1.0);
            let leaving = step_at(last, steps, jitter);
            let depths = bitcast<vec2<f32>>(textureLoad(tile_depths, tile, 0).rg);
            let ends = vec2<f32>(z, mix(start.z, end.z, leaving));
            var skips = depths.x >= 1.0 || max(ends.x, ends.y) <= depths.x;
            if !skips && min(ends.x, ends.y) > depths.y {
                let ahead = max(leaving - 1.0 / steps, before);
                skips = wholly_behind(start, end, vec4<f32>(before, t, ahead, leaving), depths.y);
            }
            if SKIPS_TILES && skips {
                before = leaving;
                i = last + 1.0;
                continue;
            }
        }
        let front = textureLoad(depth_map, vec2<i32>(at_px), 0).r;
        if z > front && front < 1.0 && distance(at_px, at.xy) > 1.5 {
            let away = between(start, end, t).away;
            let thickness = abs(away - between(start, end, before).away) + away * 0.01;
            if away - distance_of(front) < thickness {
                let refined = first_behind(start, end, before, t);
                if meets_surface(start, end, refined, r) {
                    hit = refined;
                    break;
                }
            }
        }
        before = t;
        i += 1.0;
    }
    if hit < 0.0 {
        return here;
    }
    let found = between(start, end, hit);
    let uv = found.px / view.size;
    let border = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
    let confidence = smoothstep(0.0, EDGE, border) * (1.0 - smoothstep(FADE_FROM, ROUGHEST, roughness));
    let travelled = distance(world_position(found.px), p);
    let scale = view.focal / select(found.away, view.ortho_distance, view.ortho_distance > 0.0);
    let width = 2.0 * travelled * roughness * roughness * scale;
    let gained = weight * scene_colour(uv, width) - textureLoad(mirrored, px, 0).rgb;
    return vec4<f32>(max(here.rgb + gained * confidence, vec3<f32>(0.0)), here.a);
}
