@group(3) @binding(9) var area_lights: texture_2d<f32>;
@group(3) @binding(10) var screen_areas: texture_2d_array<f32>;

var<private> area_px: vec2<f32>;
var<private> areas_on_screen: bool;

fn area_count() -> u32 {
    if !PANELS_SHINE {
        return 0u;
    }
    return u32(frame.areas.x);
}

fn place_areas(px: vec2<f32>, on_screen: bool) {
    area_px = px;
    areas_on_screen = on_screen && frame.areas.y > 0.5;
}

fn edge_arc(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    let c = clamp(dot(a, b), -0.99999, 0.99999);
    let x = abs(c);
    let near = (0.8543985 + (0.4965155 + 0.0145206 * x) * x) / (3.4175940 + (4.1616724 + x) * x);
    let share = select(0.5 * inverseSqrt(1.0 - x * x) - near, near, c > 0.0);
    return cross(a, b) * share;
}

fn corners_vector(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    let p = normalize(a);
    let q = normalize(b);
    let r = normalize(c);
    let s = normalize(d);
    let sum = edge_arc(p, q) + edge_arc(q, r) + edge_arc(r, s) + edge_arc(s, p);
    return select(-sum, sum, dot(sum, p + q + r + s) > 0.0);
}

fn panel_vector(light: AreaLight, pos: vec3<f32>) -> vec3<f32> {
    let to = light.centre - pos;
    if dot(to, light.normal) >= 0.0 {
        return vec3<f32>(0.0);
    }
    let x = light.across * light.half_size.x;
    let y = light.up * light.half_size.y;
    return corners_vector(to - x - y, to + x - y, to + x + y, to - x + y);
}

fn panel_share(vector: vec3<f32>, n: vec3<f32>) -> f32 {
    let size = length(vector);
    return max((size * size + dot(vector, n)) / (size + 1.0), 0.0);
}

fn panel_gloss(light: AreaLight, pos: vec3<f32>, n: vec3<f32>, v: vec3<f32>, alpha: f32) -> f32 {
    let nv = clamp(dot(n, v), 0.05, 1.0);
    let mirror = reflect(-v, n);
    let axis = normalize(mix(n, mirror, (1.0 - alpha) * (sqrt(1.0 - alpha) + alpha)));
    let sideways = cross(n, axis);
    let side = select(basis(axis)[0], normalize(sideways), dot(sideways, sideways) > 1.0e-8);
    let tilt = cross(axis, side);
    let squash = mat3x3<f32>(side / (2.0 * alpha * nv), tilt / (2.0 * alpha), axis);
    let to = (light.centre - pos) * squash;
    let x = light.across * light.half_size.x * squash;
    let y = light.up * light.half_size.y * squash;
    let vector = corners_vector(to - x - y, to + x - y, to + x + y, to - x + y);
    return panel_share(vector, vec3<f32>(0.0, 0.0, 1.0));
}

fn area_open(index: u32, light: AreaLight, pos: vec3<f32>, ng: vec3<f32>) -> f32 {
    if light.layer == 0u {
        return 1.0;
    }
    if areas_on_screen {
        let lanes = textureLoad(screen_areas, vec2<i32>(area_px), index / AREA_LANES, 0);
        return lanes[index % AREA_LANES];
    }
    return area_shadow(light, pos, ng, gradient_noise(area_px + 5.0 * f32(index)) * TAU);
}

fn area_lit(s: Surface, v: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let nv = clamp(dot(s.n, v), 1.0e-3, 1.0);
    let bv = clamp(dot(s.nb, v), 1.0e-3, 1.0);
    let kept = 1.0 - s.transmission;
    let kd = s.albedo * s.diffuse * kept * (vec3<f32>(1.0) - fresnel(s.f0, nv));
    let gloss = mirror_weight(s, nv) * kept;
    let coat_ab = split_sum(bv, s.coat_alpha);
    let coat = s.coat * (0.04 * coat_ab.x + coat_ab.y);
    for (var i = 0u; i < area_count(); i++) {
        let light = area_light(i);
        let vector = panel_vector(light, s.pos);
        if dot(vector, vector) <= 0.0 {
            continue;
        }
        var here = kd * panel_share(vector, s.n) + gloss * panel_gloss(light, s.pos, s.n, v, s.alpha);
        if s.coat > 0.0 {
            here = here * (1.0 - s.coat * coat_fresnel(bv))
                + coat * panel_gloss(light, s.pos, s.nb, v, s.coat_alpha);
        }
        if max(here.r, max(here.g, here.b)) > 0.0 {
            sum += here * light.radiance * area_open(i, light, s.pos, s.ng);
        }
    }
    return sum;
}

fn area_skin_light(s: Surface) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < area_count(); i++) {
        let light = area_light(i);
        let share = panel_share(panel_vector(light, s.pos), s.n);
        if share > 0.0 {
            sum += light.radiance * share * area_open(i, light, s.pos, s.ng);
        }
    }
    return sum;
}

fn area_skin_gloss(s: Surface, v: vec3<f32>) -> vec3<f32> {
    let lobes = skin_alphas(s.alpha);
    let nv = clamp(dot(s.n, v), 1.0e-3, 1.0);
    let ab = split_sum(nv, s.alpha);
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < area_count(); i++) {
        let light = area_light(i);
        let vector = panel_vector(light, s.pos);
        if dot(vector, vector) > 0.0 {
            let gloss = mix(
                panel_gloss(light, s.pos, s.n, v, lobes.y),
                panel_gloss(light, s.pos, s.n, v, lobes.x),
                SHARP_SHARE,
            );
            sum += gloss * light.radiance * area_open(i, light, s.pos, s.ng);
        }
    }
    return sum * (SKIN_F0 * ab.x + ab.y);
}

const AREA_STRAND_RAYS: u32 = 2u;
const AREA_STRAND_STEPS: u32 = 5u;

fn area_hair_light(s: Surface, along: vec3<f32>, rough: f32, v: vec3<f32>) -> vec3<f32> {
    area_rays = AREA_STRAND_RAYS;
    area_steps = AREA_STRAND_STEPS;
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < area_count(); i++) {
        let light = area_light(i);
        let vector = panel_vector(light, s.pos);
        let size = length(vector);
        if size <= 0.0 {
            continue;
        }
        let l = vector / size;
        let angle = length(light.half_size * vec2<f32>(dot(along, light.across), dot(along, light.up)))
            / length(light.centre - s.pos);
        let wide = sqrt(sqrt(rough * rough * rough * rough + angle * angle / 3.0));
        let open = area_open(i, light, s.pos, facing(s.ng, l));
        sum += strand_light(s.albedo, wide, along, v, l, dot(s.n, l), open) * light.radiance * PI * size;
    }
    return sum;
}
