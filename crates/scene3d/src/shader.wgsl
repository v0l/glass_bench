struct Draw {
    model: mat4x4<f32>,
    normal: mat4x4<f32>,
    tint: vec4<f32>,
    surface: vec4<f32>,
    params: vec4<f32>,
    colour: vec4<f32>,
    emission: vec4<f32>,
    coat: vec4<f32>,
    alpha: vec4<f32>,
    extra_maps: vec4<f32>,
    uv_transform: vec4<f32>,
    custom: vec4<f32>,
    finish: vec4<f32>,
    detail: vec4<f32>,
}

struct MaterialPoint {
    position: vec3<f32>,
    uv: vec2<f32>,
    params: vec4<f32>,
    colour: vec3<f32>,
    normal: vec3<f32>,
    roughness: f32,
    metallic: f32,
    emission: vec3<f32>,
    occlusion: f32,
    opacity: f32,
    cavity: f32,
}

fn global(index: u32) -> vec4<f32> {
    return frame.globals[index];
}

@group(1) @binding(0) var<uniform> draws: array<Draw, DRAWS_A_PAGE>;
var<private> draw: Draw;

@group(2) @binding(0) var tex: texture_2d<f32>;
@group(2) @binding(1) var samp: sampler;
@group(2) @binding(2) var normal_tex: texture_2d<f32>;
@group(2) @binding(3) var metal_rough_tex: texture_2d<f32>;
@group(2) @binding(4) var occlusion_tex: texture_2d<f32>;
@group(2) @binding(5) var emission_tex: texture_2d<f32>;
@group(3) @binding(0) var reflections: texture_cube<f32>;
@group(3) @binding(1) var table: texture_2d<f32>;
@group(3) @binding(2) var shadow_map: texture_depth_2d_array;
@group(3) @binding(3) var shadow_sampler: sampler_comparison;
@group(3) @binding(8) var shadow_depth: texture_2d_array<f32>;
@group(3) @binding(11) var sky_depth: texture_2d_array<f32>;
@group(3) @binding(4) var screen_occlusion: texture_2d<f32>;
@group(3) @binding(5) var smooth_sampler: sampler;

fn clipped(pos: vec3<f32>) -> bool {
    return frame.viewport.z > 0.5 && dot(pos, frame.clip.xyz) > frame.clip.w;
}

struct SurfaceIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) tangent: vec4<f32>,
    @location(5) place: u32,
}

struct SurfaceOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
    @location(1) nor: vec3<f32>,
    @location(2) col: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) bary: vec3<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) @interpolate(perspective, centroid) atlas_uv: vec2<f32>,
    @location(7) @interpolate(flat) place: u32,
}

const SHADED: u32 = 0u;
const WIREFRAME: u32 = 1u;
const TRIANGLES: u32 = 2u;
const NORMALS: u32 = 3u;
const FACETS: u32 = 4u;
const DEPTH: u32 = 5u;
const UV: u32 = 6u;
const GROUPS: u32 = 7u;
const BATCHES: u32 = 8u;
const BACKFACES: u32 = 9u;
const OVERDRAW: u32 = 10u;

@vertex
fn surface_vertex(v: SurfaceIn, @builtin(vertex_index) index: u32) -> SurfaceOut {
    return placed_vertex(v, index);
}

fn placed_vertex(v: SurfaceIn, index: u32) -> SurfaceOut {
    draw = draws[v.place % DRAWS_A_PAGE];
    let world = draw.model * vec4<f32>(v.position, 1.0);
    var out: SurfaceOut;
    out.clip = frame.view_proj * world;
    out.pos = world.xyz / world.w;
    out.nor = (draw.normal * vec4<f32>(v.normal, 0.0)).xyz;
    out.col = v.colour;
    out.uv = v.uv;
    out.atlas_uv = v.uv;
    out.tangent = vec4<f32>((draw.model * vec4<f32>(v.tangent.xyz, 0.0)).xyz, v.tangent.w);
    out.place = v.place;
    let corner = index % 3u;
    out.bary = vec3<f32>(f32(corner == 0u), f32(corner == 1u), f32(corner == 2u));
    return out;
}

fn wire(b: vec3<f32>) -> f32 {
    let dx = dpdx(b);
    let dy = dpdy(b);
    let pixels = b / max(sqrt(dx * dx + dy * dy), vec3<f32>(1.0e-8));
    let near = min(min(pixels.x, pixels.y), pixels.z);
    return 1.0 - smoothstep(0.0, frame.debug.w, near);
}

fn facing(n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    return select(n, -n, dot(n, v) < 0.0);
}

fn turned_with(n: vec3<f32>, smooth_normal: vec3<f32>, ng: vec3<f32>) -> vec3<f32> {
    return select(n, -n, dot(smooth_normal, ng) < 0.0);
}

fn turned(toward: vec3<f32>) -> vec3<f32> {
    let d = to_z_up(toward, frame.forward.w);
    let c = cos(frame.env.x);
    let s = sin(frame.env.x);
    return vec3<f32>(c * d.x + s * d.y, c * d.y - s * d.x, d.z);
}

fn irradiance(n: vec3<f32>) -> vec3<f32> {
    if frame.env.w < 0.5 {
        return mix(frame.ground.rgb, frame.sky.rgb, clamp(to_z_up(n, frame.forward.w).z * 0.5 + 0.5, 0.0, 1.0)) * PI;
    }
    let d = turned(n);
    let sh = frame.irradiance;
    let sum = sh[0].rgb + sh[1].rgb * d.y + sh[2].rgb * d.z + sh[3].rgb * d.x
        + sh[4].rgb * d.x * d.y + sh[5].rgb * d.y * d.z + sh[6].rgb * (3.0 * d.z * d.z - 1.0)
        + sh[7].rgb * d.x * d.z + sh[8].rgb * (d.x * d.x - d.y * d.y);
    return max(sum, vec3<f32>(0.0)) * frame.env.y;
}

fn reflected_light(d: vec3<f32>, alpha: f32) -> vec3<f32> {
    let roughness = sqrt(alpha);
    if frame.env.w < 0.5 {
        let spread = max(alpha, 0.02);
        return mix(frame.ground.rgb, frame.sky.rgb, smoothstep(-spread, spread, to_z_up(d, frame.forward.w).z));
    }
    let level = roughness * SMOOTHEST_LEVEL;
    return textureSampleLevel(reflections, smooth_sampler, turned(d), level).rgb * frame.env.y;
}

fn split_sum(nv: f32, alpha: f32) -> vec2<f32> {
    return textureSampleLevel(table, smooth_sampler, vec2<f32>(nv, sqrt(alpha)), 0.0).rg;
}

fn grazing_occlusion(nv: f32, ao: f32, alpha: f32) -> f32 {
    return clamp(pow(nv + ao, exp2(-16.0 * alpha - 1.0)) - 1.0 + ao, 0.0, 1.0);
}

fn mirror_weight(s: Surface, nv: f32) -> vec3<f32> {
    let ab = split_sum(nv, s.alpha);
    return s.f0 * ab.x + select(ab.y, 0.0, max(s.f0.r, max(s.f0.g, s.f0.b)) <= 0.0);
}

fn ambient(s: Surface, v: vec3<f32>, ao: f32) -> vec3<f32> {
    let nv = clamp(dot(s.n, v), 1.0e-3, 1.0);
    let single = mirror_weight(s, nv);
    let kd = s.diffuse * (1.0 - s.transmission) * (vec3<f32>(1.0) - single);
    let mirror = reflected_light(reflect(-v, s.n), s.alpha) * grazing_occlusion(nv, ao, s.alpha);
    let base = s.albedo * kd * irradiance(s.n) / PI * ao + single * (1.0 - s.transmission) * mirror;
    if s.coat <= 0.0 {
        return base;
    }
    let bv = clamp(dot(s.nb, v), 1.0e-3, 1.0);
    let coat_ab = split_sum(bv, s.coat_alpha);
    let coat = reflected_light(reflect(-v, s.nb), s.coat_alpha) * grazing_occlusion(bv, ao, s.coat_alpha);
    return base * (1.0 - s.coat * coat_fresnel(bv)) + s.coat * (0.04 * coat_ab.x + coat_ab.y) * coat;
}

fn lit(s: Surface, v: vec3<f32>, ao: f32, open: vec2<f32>) -> vec3<f32> {
    let key = max(dot(s.n, frame.key.xyz), 0.0);
    let fill = max(dot(s.n, frame.fill.xyz), 0.0);
    var light = ambient(s, v, ao) + s.emission;
    if key > 0.0 {
        light += brdf(s, v, frame.key.xyz) * frame.key_radiance.rgb * PI * key * open.x;
    }
    if fill > 0.0 {
        light += brdf(s, v, frame.fill.xyz) * frame.fill_radiance.rgb * PI * fill * open.y;
    }
    light += area_lit(s, v);
    for (var i = 0u; i < local_count(); i++) {
        light += local_lit(i, s, v);
    }
    return light * frame.key.w;
}

fn mapped_normal(in: SurfaceOut, sample: vec3<f32>) -> vec3<f32> {
    let n = normalize(in.nor);
    if draw.params.w < 0.5 || dot(in.tangent.xyz, in.tangent.xyz) < 1.0e-12 {
        return n;
    }
    let t = normalize(in.tangent.xyz - n * dot(n, in.tangent.xyz));
    let b = cross(n, t) * in.tangent.w;
    let m = sample * 2.0 - 1.0;
    let scale = draw.emission.w;
    return normalize(t * m.x * scale + b * m.y * scale + n * m.z);
}

fn material_at(in: SurfaceOut) -> MaterialPoint {
    draw = draws[in.place % DRAWS_A_PAGE];
    let uv = select(in.uv, in.atlas_uv, draw.coat.w > 0.5) * draw.uv_transform.xy + draw.uv_transform.zw;
    let texel = sampled(tex, uv);
    let bump = sampled(normal_tex, uv).rgb;
    let metal_rough = sampled(metal_rough_tex, uv).rgb;
    let ao_sample = sampled(occlusion_tex, uv).r;
    let emission_sample = sampled(emission_tex, uv).rgb;
    var p: MaterialPoint;
    p.position = in.pos;
    p.uv = uv;
    p.params = draw.custom;
    p.colour = in.col;
    if draw.params.y > 0.5 {
        p.colour = select(to_linear(texel.rgb), texel.rgb, draw.params.y > 1.5)
            * select(vec3<f32>(1.0), in.col, draw.extra_maps.w > 0.5);
    }
    let pores = detail_sample(uv);
    p.normal = detailed_normal(in, mapped_normal(in, bump), pores);
    p.cavity = select(1.0, mix(1.0, pores.a, min(draw.detail.y, 1.0)), draw.detail.y > 0.0);
    p.roughness = draw.surface.x;
    p.metallic = draw.surface.y;
    if draw.coat.z > 0.5 {
        p.roughness *= metal_rough.g;
        p.metallic *= metal_rough.b;
    }
    p.emission = draw.emission.rgb;
    if draw.extra_maps.z > 0.5 {
        p.emission *= select(to_linear(emission_sample), emission_sample, draw.extra_maps.z > 1.5);
    }
    p.occlusion = select(1.0, mix(1.0, ao_sample, draw.extra_maps.y), draw.extra_maps.x > 0.5);
    p.opacity = texel.a * draw.alpha.y;
    p = material(p);
    p.colour = mix(p.colour, draw.tint.rgb, draw.tint.a);
    return p;
}

fn masked_out(p: MaterialPoint) -> bool {
    let slack = select(0.0, AHEAD_SLACK, strand_blended());
    return draw.alpha.x > 1.5 && p.opacity < draw.alpha.z + slack;
}

fn normal_spread(n: vec3<f32>) -> f32 {
    let x = dpdx(n);
    let y = dpdy(n);
    return min(0.5 * (dot(x, x) + dot(y, y)), 0.18);
}

fn towards_eye(pos: vec3<f32>) -> vec3<f32> {
    return select(normalize(frame.eye.xyz - pos), -frame.forward.xyz, orthographic());
}

fn layered(p: MaterialPoint, in: SurfaceOut, v: vec3<f32>, ng: vec3<f32>, bend: f32) -> Surface {
    let rough = clamp(p.roughness, 0.02, 1.0);
    let metal = clamp(p.metallic, 0.0, 1.0);
    let coat_alpha = max(draw.coat.y * draw.coat.y, 4.0e-4);
    var s: Surface;
    s.pos = in.pos;
    s.ng = ng;
    s.n = turned_with(normalize(p.normal), in.nor, ng);
    s.nb = turned_with(normalize(in.nor), in.nor, ng);
    s.albedo = p.colour;
    s.f0 = mix(vec3<f32>(0.08 * clamp(draw.surface.z, 0.0, 2.5)), p.colour, metal);
    s.diffuse = 1.0 - metal;
    s.alpha = sqrt(min(rough * rough * rough * rough + bend, 1.0));
    s.emission = p.emission;
    s.coat = clamp(draw.coat.x, 0.0, 1.0);
    s.coat_alpha = sqrt(min(coat_alpha * coat_alpha + bend, 1.0));
    s.transmission = 0.0;
    return s;
}

@fragment
fn surface_fragment(in: SurfaceOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let p = material_at(in);
    if clipped(in.pos) || masked_out(p) {
        discard;
    }
    return shade_fragment(in, front, p);
}

fn shade_fragment(in: SurfaceOut, front: bool, given: MaterialPoint) -> vec4<f32> {
    var p = given;
    let edge = wire(in.bary);
    let facet = cross(dpdx(in.pos), dpdy(in.pos));
    let mode = u32(frame.debug.x);
    var alpha = draw.params.x;
    if draw.alpha.x > 0.5 && draw.alpha.x < 1.5 {
        alpha *= p.opacity;
    }
    let albedo = p.colour;
    let shading_normal = p.normal;
    let bend = normal_spread(shading_normal);
    switch mode {
        case WIREFRAME: {
            if edge < 0.5 {
                discard;
            }
            return vec4<f32>(to_srgb(albedo * 0.6 + vec3<f32>(0.3)), alpha);
        }
        case NORMALS: {
            return vec4<f32>(shading_normal * 0.5 + 0.5, alpha);
        }
        case DEPTH: {
            let depth = dot(in.pos - frame.eye.xyz, frame.forward.xyz);
            let t = clamp((depth - frame.debug.y) / max(frame.debug.z - frame.debug.y, 1.0e-12), 0.0, 1.0);
            return vec4<f32>(vec3<f32>(1.0 - t * 0.85), alpha);
        }
        case UV: {
            let cells = floor(in.uv * 8.0);
            let even = (i32(cells.x) + i32(cells.y)) % 2 == 0;
            let cell = vec3<f32>(fract(in.uv), 0.5) * select(0.55, 1.0, even);
            return vec4<f32>(cell, alpha);
        }
        case OVERDRAW: {
            return vec4<f32>(0.1, 0.05, 0.02, 1.0);
        }
        default: {}
    }
    let capped_mode = mode == SHADED || mode == TRIANGLES || mode == GROUPS || mode == BATCHES;
    let v = towards_eye(in.pos);
    let ng = facing(normalize(facet), v);
    let px = in.clip.xy;
    var ao = 1.0;
    var open = vec2<f32>(1.0);
    let matched = screen_match(in.clip);
    let on_screen = matched.z > 0.5;
    var screen = textureLoad(screen_occlusion, vec2<i32>(select(px, matched.xy, on_screen)), 0).rgb;
    if on_screen && alpha > 0.999 && (screened() || occlusion_drawn()) {
        screen = open_in_slits(screen, in.pos, ng, in.clip);
    }
    let on_sheet = on_screen && alpha > 0.999;
    var sky = 1.0;
    var lamps = vec2<f32>(1.0);
    if stranded {
        if quad_apart(!(on_sheet && occlusion_drawn()), px) {
            sky = sky_glimpsed(in.pos, ng, quad_spiral(px, 0.0));
        }
        if quad_apart(!(on_sheet && screened()), px) {
            lamps = quad_shadowed(in.pos, ng, px);
        }
    } else if !(on_sheet && occlusion_drawn()) {
        sky = sky_glimpsed(in.pos, ng, own_spiral(gradient_noise(px)));
    }
    ao = select(sky, screen.r, occlusion_drawn() && on_sheet);
    if screened() && on_sheet {
        open = screen.gb;
    } else if stranded {
        open = lamps;
    } else if finish_kind() == HAIR_FINISH {
        open = vec2<f32>(
            shadowed(in.pos, facing(ng, frame.key.xyz), px),
            fill_shadowed(in.pos, facing(ng, frame.fill.xyz), px),
        );
    } else {
        open = vec2<f32>(shadowed(in.pos, ng, px), fill_shadowed(in.pos, ng, px));
    }
    place_areas(
        select(px, matched.xy, on_screen),
        PANELS_SHINE && alpha > 0.999 && on_screen && finish_kind() != HAIR_FINISH && !in_a_slit(in.clip),
    );
    if capped_mode && cap_shows(front) && alpha > 0.999 {
        return vec4<f32>(fogged(lit(cut_face(in, v), v, 1.0, open), in.pos), 1.0);
    }
    if mode == GROUPS || mode == BATCHES {
        p.colour = draw.colour.rgb;
    } else if mode == BACKFACES {
        p.colour = select(vec3<f32>(0.85, 0.2, 0.15), vec3<f32>(0.2, 0.4, 0.85), front);
    } else if mode == FACETS {
        p.normal = facet;
    }
    let s = layered(p, in, v, ng, bend);
    var colour = vec3<f32>(0.0);
    switch select(PLAIN_FINISH, finish_kind(), mode == SHADED || mode == TRIANGLES) {
        case SKIN_FINISH: {
            colour = lit_skin(s, v, ao * p.occlusion, open, in.clip, p.cavity);
        }
        case EYE_FINISH: {
            colour = lit(wet_eye(s, v), v, ao * p.occlusion, open);
        }
        case HAIR_FINISH: {
            colour = lit_hair(s, in, v, ao * p.occlusion, open, p.uv);
        }
        default: {
            colour = lit(s, v, ao * p.occlusion, open);
        }
    }
    if mode == TRIANGLES {
        colour = mix(colour, vec3<f32>(0.005, 0.006, 0.007), edge * 0.85);
    }
    return vec4<f32>(fogged(colour, in.pos), alpha);
}

fn cap_shows(front: bool) -> bool {
    return frame.viewport.z > 0.5 && draw.surface.w > 0.5 && !front;
}

fn cut_face(in: SurfaceOut, v: vec3<f32>) -> Surface {
    var s: Surface;
    s.pos = in.pos;
    s.n = facing(normalize(frame.clip.xyz), v);
    s.nb = s.n;
    s.ng = s.n;
    s.albedo = to_linear(frame.cap.rgb);
    s.diffuse = 1.0;
    s.alpha = 1.0;
    s.coat_alpha = 1.0;
    return s;
}

@fragment
fn depth_fragment(in: SurfaceOut) {
    if clipped(in.pos) || masked_out(material_at(in)) {
        discard;
    }
}

struct Buffers {
    @location(0) normal_roughness: vec4<f32>,
    @location(1) specular: vec4<f32>,
    @location(2) mirrored: vec4<f32>,
}

@fragment
fn buffers_fragment(in: SurfaceOut, @builtin(front_facing) front: bool) -> Buffers {
    let p = material_at(in);
    let bend = normal_spread(p.normal);
    let facet = cross(dpdx(in.pos), dpdy(in.pos));
    if clipped(in.pos) || masked_out(p) {
        discard;
    }
    let v = towards_eye(in.pos);
    if cap_shows(front) {
        return Buffers(vec4<f32>(cut_face(in, v).n, 1.0), vec4<f32>(0.0), vec4<f32>(0.0));
    }
    let s = layered(p, in, v, facing(normalize(facet), v), bend);
    if finish_kind() != PLAIN_FINISH {
        return Buffers(vec4<f32>(s.n, sqrt(s.alpha)), vec4<f32>(0.0), vec4<f32>(0.0));
    }
    let nv = clamp(dot(s.n, v), 1.0e-3, 1.0);
    let under = 1.0 - s.coat * coat_fresnel(max(dot(s.nb, v), 1.0e-3));
    var ao = p.occlusion;
    if occlusion_drawn() {
        ao *= textureLoad(screen_occlusion, vec2<i32>(in.clip.xy), 0).r;
    }
    let weight = mirror_weight(s, nv) * under * grazing_occlusion(nv, ao, s.alpha) * fog_left(in.pos);
    let mirrored = weight * reflected_light(reflect(-v, s.n), s.alpha) * frame.key.w;
    return Buffers(vec4<f32>(s.n, sqrt(s.alpha)), vec4<f32>(weight, 1.0), vec4<f32>(mirrored, 1.0));
}

@vertex
fn shadow_vertex(
    v: SurfaceIn,
    @builtin(vertex_index) index: u32,
    @builtin(instance_index) cascade: u32,
) -> SurfaceOut {
    var out = placed_vertex(v, index);
    out.clip = frame.light_proj[cascade] * vec4<f32>(out.pos, 1.0);
    return out;
}

struct LineIn {
    @location(0) start: vec3<f32>,
    @location(1) end: vec3<f32>,
    @location(2) place: u32,
}

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
    @location(1) @interpolate(flat) place: u32,
}

@vertex
fn line_vertex(@builtin(vertex_index) index: u32, l: LineIn) -> LineOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, -1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, -1.0),
    );
    draw = draws[l.place % DRAWS_A_PAGE];
    let corner = corners[index];
    let a = frame.view_proj * draw.model * vec4<f32>(l.start, 1.0);
    let b = frame.view_proj * draw.model * vec4<f32>(l.end, 1.0);
    let first = corner.x < 0.5;
    let here = select(b, a, first);
    let size = frame.viewport.xy;
    let along = (b.xy / b.w - a.xy / a.w) * size;
    let length_px = length(along);
    let dir = select(vec2<f32>(1.0, 0.0), along / length_px, length_px > 1.0e-6);
    let across = vec2<f32>(-dir.y, dir.x);
    let offset = (across * corner.y + dir * select(0.5, -0.5, first)) * draw.params.z / size;
    var out: LineOut;
    out.clip = here + vec4<f32>(offset * here.w, 0.0, 0.0);
    let world = draw.model * vec4<f32>(select(l.end, l.start, first), 1.0);
    out.pos = world.xyz / world.w;
    out.place = l.place;
    return out;
}

@fragment
fn line_fragment(in: LineOut) -> @location(0) vec4<f32> {
    draw = draws[in.place % DRAWS_A_PAGE];
    if clipped(in.pos) {
        discard;
    }
    let asked = to_linear(draw.colour.rgb);
    let brightest = max(asked.r, max(asked.g, asked.b));
    let calm = select(1.0, min(1.0, NEUTRAL_START / max(brightest, 1.0e-4)), frame.effects.z > 0.5);
    let colour = select(neutral_inverse(asked * calm), draw.colour.rgb, frame.effects.y > 0.5);
    return vec4<f32>(fogged(colour, in.pos), draw.params.x);
}

