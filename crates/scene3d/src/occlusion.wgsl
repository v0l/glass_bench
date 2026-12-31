const SLICES: u32 = 3u;
const STEPS: u32 = 6u;
const WIDEST: f32 = 0.25;

const CONTACT_STEPS: u32 = 14u;
const SAME_SURFACE: f32 = 6.0;
const STEEPEST: f32 = 2.0;

@group(1) @binding(1) var raw_occlusion: texture_2d<f32>;
@group(1) @binding(2) var shadow_map: texture_depth_2d_array;
@group(1) @binding(3) var shadow_sampler: sampler_comparison;
@group(1) @binding(4) var shadow_depth: texture_2d_array<f32>;
@group(1) @binding(5) var area_lights: texture_2d<f32>;
@group(1) @binding(6) var sky_depth: texture_2d_array<f32>;

fn nearer(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    return select(b, a, abs(a.z) < abs(b.z));
}

fn torn(a: vec3<f32>, b: vec3<f32>, pixel: f32) -> bool {
    let least = min(abs(a.z), abs(b.z));
    return least > STEEPEST * pixel && abs(a.z - b.z) > least * 0.5;
}

fn view_normal(px: vec2<i32>, p: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let x = vec2<i32>(1, 0);
    let y = vec2<i32>(0, 1);
    let pixel = 1.0 / pixels_per_unit(p.z);
    let right = view_position(px + x) - p;
    let left = p - view_position(px - x);
    let below = view_position(px + y) - p;
    let above = p - view_position(px - y);
    if torn(right, left, pixel) || torn(below, above, pixel) {
        return v;
    }
    let n = normalize(cross(nearer(right, left), nearer(below, above)));
    return select(n, -n, dot(n, v) < 0.0);
}

fn arc(horizon: f32, n: f32, cos_n: f32) -> f32 {
    return (cos_n + 2.0 * horizon * sin(n) - cos(2.0 * horizon - n)) * 0.25;
}

fn turned_to_world(d: vec3<f32>) -> vec3<f32> {
    return frame.right.xyz * d.x + frame.up.xyz * d.y + frame.forward.xyz * d.z;
}

fn placed_in_world(p: vec3<f32>) -> vec3<f32> {
    return frame.eye.xyz + turned_to_world(p);
}

fn touching(p: vec3<f32>, n: vec3<f32>, noise: f32) -> f32 {
    let key = frame.key.xyz;
    let toward = vec3<f32>(dot(key, frame.right.xyz), dot(key, frame.up.xyz), dot(key, frame.forward.xyz));
    let reach = frame.fill.w;
    if reach <= 0.0 || dot(n, toward) <= 0.0 {
        return 1.0;
    }
    let pixel = 1.0 / pixels_per_unit(p.z);
    let start = p + n * (pixel * 1.5 + reach * 0.02);
    for (var i = 0u; i < CONTACT_STEPS; i++) {
        let share = (f32(i) + noise) / f32(CONTACT_STEPS);
        let q = start + toward * reach * share;
        let across = q.xy * pixels_per_unit(q.z) * vec2<f32>(1.0, -1.0);
        let at = across + frame.viewport.xy * 0.5;
        if any(at < vec2<f32>(0.0)) || any(at >= frame.viewport.xy) {
            return 1.0;
        }
        let deeper = q.z - distance_at(vec2<i32>(at));
        if deeper > pixel && deeper < reach * 0.5 {
            return smoothstep(0.5, 1.0, share);
        }
    }
    return 1.0;
}

@fragment
fn occlusion_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    if !covered(px) {
        return vec4<f32>(1.0);
    }
    let p = view_position(px);
    let v = select(normalize(-p), vec3<f32>(0.0, 0.0, -1.0), orthographic());
    let n = view_normal(px, p, v);
    var open = 1.0;
    if frame.effects.x > 0.5 {
        open = visibility(px, p, v, n, gradient_noise(at.xy));
    }
    let pos = placed_in_world(p);
    let ng = turned_to_world(n);
    open = min(open, sky_open(pos, ng, at.xy));
    let key = min(shadowed(pos, ng, at.xy), touching(p, n, gradient_noise(at.xy)));
    let thickness = buried(pos, ng, at.xy);
    return vec4<f32>(open, key, fill_shadowed(pos, ng, at.xy), thickness);
}

fn visibility(px: vec2<i32>, p: vec3<f32>, v: vec3<f32>, n: vec3<f32>, noise: f32) -> f32 {
    let radius = frame.shadow.w;
    let per_unit = frame.right.w / select(p.z, frame.up.w, orthographic());
    let reach = min(radius * per_unit, frame.viewport.y * WIDEST);
    if reach < 1.5 {
        return 1.0;
    }
    let offset = fract(noise * 7.0 + 0.5);
    var visible = 0.0;
    let slices = shared_out(SLICES);
    for (var slice = 0u; slice < slices; slice++) {
        let phi = PI * (f32(slice) + noise) / f32(slices);
        let screen = vec2<f32>(cos(phi), sin(phi));
        let along = vec3<f32>(screen.x, -screen.y, 0.0);
        let plane = normalize(cross(along, v));
        let projected = n - plane * dot(n, plane);
        let len = max(length(projected), 1.0e-5);
        let tangent = along - v * dot(along, v);
        let cos_n = clamp(dot(projected, v) / len, -1.0, 1.0);
        let angle = select(-1.0, 1.0, dot(tangent, projected) >= 0.0) * acos(cos_n);
        var horizon = array<f32, 2>(cos(angle + PI * 0.5), cos(angle - PI * 0.5));
        for (var side = 0; side < 2; side++) {
            let lowest = horizon[side];
            let toward = screen * select(1.0, -1.0, side == 1);
            for (var step = 0u; step < STEPS; step++) {
                let t = (f32(step) + offset) / f32(STEPS);
                let q = px + vec2<i32>(round(toward * max(t * t * reach, f32(step) + 1.0)));
                if any(q < vec2<i32>(0)) || any(q >= vec2<i32>(frame.viewport.xy)) {
                    break;
                }
                let delta = view_position(q) - p;
                let far = length(delta);
                let weight = clamp(1.0 - far * far / (radius * radius), 0.0, 1.0);
                let cosine = dot(delta / max(far, 1.0e-9), v);
                horizon[side] = max(horizon[side], mix(lowest, cosine, weight));
            }
        }
        let right = acos(clamp(horizon[0], -1.0, 1.0));
        let left = -acos(clamp(horizon[1], -1.0, 1.0));
        visible += len * (arc(right, angle, cos_n) + arc(left, angle, cos_n));
    }
    return clamp(visible / f32(slices), 0.0, 1.0);
}

fn widest_shadow_edge(p: vec3<f32>, px: vec2<f32>) -> vec2<f32> {
    let contact = select(frame.fill.w, 0.0, frame.shadow.x > 0.5);
    let key = select(contact, frame.cascades[cascade_at(placed_in_world(p), px)].y, frame.shadow.x > 0.5);
    let layer = u32(frame.fill_radiance.w);
    let fill = select(key, frame.cascades[max(layer, 1u) - 1u].y, layer > 0u);
    return max(2.0 * WIDEST_PENUMBRA * vec2<f32>(key, fill), vec2<f32>(1.0e-9));
}

fn depth_slope(px: vec2<i32>, here: f32) -> vec2<f32> {
    return vec2<f32>(
        nearer(vec3<f32>(0.0, 0.0, distance_at(px + vec2<i32>(1, 0)) - here), vec3<f32>(0.0, 0.0, here - distance_at(px - vec2<i32>(1, 0)))).z,
        nearer(vec3<f32>(0.0, 0.0, distance_at(px + vec2<i32>(0, 1)) - here), vec3<f32>(0.0, 0.0, here - distance_at(px - vec2<i32>(0, 1)))).z,
    );
}

fn same_surface(px: vec2<i32>, expected: f32) -> f32 {
    let widest = max(frame.shadow.w * 0.1, frame.fill.w * 0.2);
    let tolerance = min(widest, SAME_SURFACE / pixels_per_unit(expected));
    return max(1.0 - abs(distance_at(px) - expected) / tolerance, 0.0) + 1.0e-4;
}

struct Lanes {
    @builtin(position) at: vec4<f32>,
    @location(0) @interpolate(flat) first: u32,
}

@vertex
fn areas_vertex(@builtin(vertex_index) index: u32, @builtin(instance_index) layer: u32) -> Lanes {
    return Lanes(screen_corner(index), layer * AREA_LANES);
}

fn window_noise(px: vec2<i32>) -> f32 {
    return f32((px.x * 7 + px.y * 10) % 25) / 25.0;
}

@fragment
fn areas_fragment(in: Lanes) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.at.xy);
    var open = vec4<f32>(1.0);
    if !covered(px) {
        return open;
    }
    let p = view_position(px);
    let v = select(normalize(-p), vec3<f32>(0.0, 0.0, -1.0), orthographic());
    let pos = placed_in_world(p);
    let ng = turned_to_world(view_normal(px, p, v));
    let turn = window_noise(px) * TAU;
    for (var i = 0u; i < min(AREA_LANES, u32(frame.areas.x) - in.first); i++) {
        let light = area_light(in.first + i);
        open[i] = area_shadow(light, pos, ng, turn);
    }
    return open;
}

@fragment
fn smooth_areas_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    if !covered(px) {
        return vec4<f32>(1.0);
    }
    let here = distance_at(px);
    let slope = depth_slope(px, here);
    let last = vec2<i32>(frame.viewport.xy) - 1;
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 25; i++) {
        let step = vec2<i32>(i % 5, i / 5) - 2;
        let q = clamp(px + step, vec2<i32>(0), last);
        let weight = same_surface(q, here + dot(slope, vec2<f32>(q - px)));
        sum += textureLoad(raw_occlusion, q, 0) * weight;
        total += weight;
    }
    return sum / total;
}

@fragment
fn smooth_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    if !covered(px) {
        return vec4<f32>(1.0);
    }
    let size = vec2<i32>(frame.viewport.xy);
    let here = distance_at(px);
    let slope = depth_slope(px, here);
    let pixels = widest_shadow_edge(view_position(px), at.xy) * pixels_per_unit(here);
    var sum = vec4<f32>(0.0);
    var total = vec4<f32>(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let q = px + vec2<i32>(x, y);
            if any(q < vec2<i32>(0)) || any(q >= size) {
                continue;
            }
            let weight = same_surface(q, here + dot(slope, vec2<f32>(f32(x), f32(y))));
            let within = clamp(pixels - length(vec2<f32>(f32(x), f32(y))), vec2<f32>(0.0), vec2<f32>(1.0));
            let weights = weight * vec4<f32>(1.0, within, 1.0);
            sum += textureLoad(raw_occlusion, q, 0) * weights;
            total += weights;
        }
    }
    return sum / total;
}
