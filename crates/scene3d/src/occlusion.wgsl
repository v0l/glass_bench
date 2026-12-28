const SLICES: u32 = 3u;
const STEPS: u32 = 6u;
const WIDEST: f32 = 0.25;

@group(1) @binding(0) var depth_map: texture_depth_2d;
@group(1) @binding(1) var raw_occlusion: texture_2d<f32>;

fn distance_at(px: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth_map));
    let z = textureLoad(depth_map, clamp(px, vec2<i32>(0), size - 1), 0);
    let near = frame.debug.y;
    let far = frame.debug.z;
    if orthographic() {
        return near + z * (far - near);
    }
    return far * near / max(far - z * (far - near), 1.0e-12);
}

fn covered(px: vec2<i32>) -> bool {
    return textureLoad(depth_map, px, 0) < 1.0;
}

fn view_position(px: vec2<i32>) -> vec3<f32> {
    let d = distance_at(px);
    let across = select(d, frame.up.w, orthographic()) / frame.right.w;
    let from_centre = vec2<f32>(px) + 0.5 - frame.viewport.xy * 0.5;
    return vec3<f32>(from_centre.x * across, -from_centre.y * across, d);
}

fn nearer(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    return select(b, a, abs(a.z) < abs(b.z));
}

fn view_normal(px: vec2<i32>, p: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let x = vec2<i32>(1, 0);
    let y = vec2<i32>(0, 1);
    let dx = nearer(view_position(px + x) - p, p - view_position(px - x));
    let dy = nearer(view_position(px + y) - p, p - view_position(px - y));
    let n = normalize(cross(dx, dy));
    return select(n, -n, dot(n, v) < 0.0);
}

fn arc(horizon: f32, n: f32, cos_n: f32) -> f32 {
    return (cos_n + 2.0 * horizon * sin(n) - cos(2.0 * horizon - n)) * 0.25;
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
    let radius = frame.shadow.w;
    let per_unit = frame.right.w / select(p.z, frame.up.w, orthographic());
    let reach = min(radius * per_unit, frame.viewport.y * WIDEST);
    if reach < 1.5 {
        return vec4<f32>(1.0);
    }
    let noise = gradient_noise(at.xy);
    let offset = fract(noise * 7.0 + 0.5);
    var visible = 0.0;
    for (var slice = 0u; slice < SLICES; slice++) {
        let phi = PI * (f32(slice) + noise) / f32(SLICES);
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
    return vec4<f32>(vec3<f32>(clamp(visible / f32(SLICES), 0.0, 1.0)), 1.0);
}

@fragment
fn smooth_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    if !covered(px) {
        return vec4<f32>(1.0);
    }
    let size = vec2<i32>(frame.viewport.xy);
    let here = distance_at(px);
    let slope = vec2<f32>(
        nearer(vec3<f32>(0.0, 0.0, distance_at(px + vec2<i32>(1, 0)) - here), vec3<f32>(0.0, 0.0, here - distance_at(px - vec2<i32>(1, 0)))).z,
        nearer(vec3<f32>(0.0, 0.0, distance_at(px + vec2<i32>(0, 1)) - here), vec3<f32>(0.0, 0.0, here - distance_at(px - vec2<i32>(0, 1)))).z,
    );
    let tolerance = frame.shadow.w * 0.1;
    var sum = 0.0;
    var total = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let q = px + vec2<i32>(x, y);
            if any(q < vec2<i32>(0)) || any(q >= size) {
                continue;
            }
            let expected = here + dot(slope, vec2<f32>(f32(x), f32(y)));
            let weight = max(1.0 - abs(distance_at(q) - expected) / tolerance, 0.0) + 1.0e-4;
            sum += textureLoad(raw_occlusion, q, 0).r * weight;
            total += weight;
        }
    }
    return vec4<f32>(vec3<f32>(sum / total), 1.0);
}
