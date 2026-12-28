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
}

@group(1) @binding(0) var<uniform> draw: Draw;
@group(2) @binding(0) var tex: texture_2d<f32>;
@group(2) @binding(1) var samp: sampler;
@group(2) @binding(2) var normal_tex: texture_2d<f32>;
@group(2) @binding(3) var metal_rough_tex: texture_2d<f32>;
@group(2) @binding(4) var occlusion_tex: texture_2d<f32>;
@group(2) @binding(5) var emission_tex: texture_2d<f32>;
@group(3) @binding(0) var reflections: texture_cube<f32>;
@group(3) @binding(1) var table: texture_2d<f32>;
@group(3) @binding(2) var shadow_map: texture_depth_2d;
@group(3) @binding(3) var shadow_sampler: sampler_comparison;
@group(3) @binding(4) var screen_occlusion: texture_2d<f32>;
@group(3) @binding(5) var smooth_sampler: sampler;

const SHADOW_TAPS: u32 = 16u;

fn clipped(pos: vec3<f32>) -> bool {
    return frame.viewport.z > 0.5 && dot(pos, frame.clip.xyz) > frame.clip.w;
}

struct SurfaceIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) tangent: vec4<f32>,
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
    let world = draw.model * vec4<f32>(v.position, 1.0);
    var out: SurfaceOut;
    out.clip = frame.view_proj * world;
    out.pos = world.xyz / world.w;
    out.nor = (draw.normal * vec4<f32>(v.normal, 0.0)).xyz;
    out.col = v.colour;
    out.uv = v.uv;
    out.atlas_uv = v.uv;
    out.tangent = vec4<f32>((draw.model * vec4<f32>(v.tangent.xyz, 0.0)).xyz, v.tangent.w);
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

fn turned(d: vec3<f32>) -> vec3<f32> {
    let c = cos(frame.env.x);
    let s = sin(frame.env.x);
    return vec3<f32>(c * d.x + s * d.y, c * d.y - s * d.x, d.z);
}

fn irradiance(n: vec3<f32>) -> vec3<f32> {
    if frame.env.w < 0.5 {
        return mix(frame.ground.rgb, frame.sky.rgb, clamp(n.z * 0.5 + 0.5, 0.0, 1.0)) * PI;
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
        return mix(frame.ground.rgb, frame.sky.rgb, smoothstep(-spread, spread, d.z));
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

fn shadowed(pos: vec3<f32>, ng: vec3<f32>, px: vec2<f32>) -> f32 {
    if frame.shadow.x < 0.5 {
        return 1.0;
    }
    let c = dot(ng, frame.key.xyz);
    let moved = pos + ng * frame.shadow.y * (sqrt(max(1.0 - c * c, 0.0)) + 0.25);
    let at = frame.light_proj * vec4<f32>(moved, 1.0);
    let uv = at.xy * vec2<f32>(0.5, -0.5) + 0.5;
    let turn = gradient_noise(px) * TAU;
    var sum = 0.0;
    for (var i = 0u; i < SHADOW_TAPS; i++) {
        let tap = uv + vogel(i, SHADOW_TAPS, turn) * frame.shadow.z;
        sum += textureSampleCompareLevel(shadow_map, shadow_sampler, tap, at.z);
    }
    return sum / f32(SHADOW_TAPS);
}

fn ambient(s: Surface, v: vec3<f32>, ao: f32) -> vec3<f32> {
    let nv = clamp(dot(s.n, v), 1.0e-3, 1.0);
    let ab = split_sum(nv, s.alpha);
    let single = s.f0 * ab.x + select(ab.y, 0.0, max(s.f0.r, max(s.f0.g, s.f0.b)) <= 0.0);
    let kd = s.diffuse * (1.0 - s.transmission) * (vec3<f32>(1.0) - fresnel(s.f0, nv));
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

fn lit(s: Surface, v: vec3<f32>, ao: f32, px: vec2<f32>) -> vec3<f32> {
    let key = max(dot(s.n, frame.key.xyz), 0.0);
    let fill = max(dot(s.n, frame.fill.xyz), 0.0);
    var light = ambient(s, v, ao) + s.emission;
    if key > 0.0 {
        light += brdf(s, v, frame.key.xyz) * frame.key_radiance.rgb * PI * key * shadowed(s.pos, s.ng, px);
    }
    if fill > 0.0 {
        light += brdf(s, v, frame.fill.xyz) * frame.fill_radiance.rgb * PI * fill;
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

@fragment
fn surface_fragment(in: SurfaceOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let uv = select(in.uv, in.atlas_uv, draw.coat.w > 0.5) * draw.uv_transform.xy + draw.uv_transform.zw;
    let texel = textureSample(tex, samp, uv);
    let sampled = texel.rgb;
    let bump = textureSample(normal_tex, samp, uv).rgb;
    let metal_rough = textureSample(metal_rough_tex, samp, uv).rgb;
    let ao_sample = textureSample(occlusion_tex, samp, uv).r;
    let emission_sample = textureSample(emission_tex, samp, uv).rgb;
    let occlusion = select(1.0, mix(1.0, ao_sample, draw.extra_maps.y), draw.extra_maps.x > 0.5);
    var emission = draw.emission.rgb;
    if draw.extra_maps.z > 0.5 {
        emission *= select(to_linear(emission_sample), emission_sample, draw.extra_maps.z > 1.5);
    }
    let edge = wire(in.bary);
    let facet = cross(dpdx(in.pos), dpdy(in.pos));
    if clipped(in.pos) {
        discard;
    }
    let mode = u32(frame.debug.x);
    var alpha = draw.params.x;
    let coverage = texel.a * draw.alpha.y;
    if draw.alpha.x > 1.5 {
        if coverage < draw.alpha.z { discard; }
    } else if draw.alpha.x > 0.5 {
        alpha *= coverage;
    }
    var albedo = in.col;
    if draw.params.y > 0.5 {
        albedo = select(to_linear(sampled), sampled, draw.params.y > 1.5);
    }
    albedo = mix(albedo, draw.tint.rgb, draw.tint.a);
    var rough = draw.surface.x;
    var metal = draw.surface.y;
    if draw.coat.z > 0.5 {
        rough *= metal_rough.g;
        metal *= metal_rough.b;
    }
    let shading_normal = mapped_normal(in, bump);
    let bend_x = dpdx(shading_normal);
    let bend_y = dpdy(shading_normal);
    let bend = min(0.5 * (dot(bend_x, bend_x) + dot(bend_y, bend_y)), 0.18);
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
    let v = select(normalize(frame.eye.xyz - in.pos), -frame.forward.xyz, orthographic());
    let ng = facing(normalize(facet), v);
    let px = in.clip.xy;
    var ao = 1.0;
    if frame.effects.x > 0.5 && alpha > 0.999 {
        ao = textureLoad(screen_occlusion, vec2<i32>(px), 0).r;
    }
    var s: Surface;
    s.pos = in.pos;
    s.ng = ng;
    s.emission = vec3<f32>(0.0);
    s.coat = 0.0;
    s.coat_alpha = 1.0;
    s.transmission = 0.0;
    if capped_mode && frame.viewport.z > 0.5 && draw.surface.w > 0.5 && alpha > 0.999 && !front {
        s.n = facing(normalize(frame.clip.xyz), v);
        s.nb = s.n;
        s.ng = s.n;
        s.albedo = to_linear(frame.cap.rgb);
        s.f0 = vec3<f32>(0.0);
        s.diffuse = 1.0;
        s.alpha = 1.0;
        return vec4<f32>(lit(s, v, 1.0, px), 1.0);
    }
    var normal = shading_normal;
    if mode == GROUPS || mode == BATCHES {
        albedo = draw.colour.rgb;
    } else if mode == BACKFACES {
        albedo = select(vec3<f32>(0.85, 0.2, 0.15), vec3<f32>(0.2, 0.4, 0.85), front);
    } else if mode == FACETS {
        normal = facet;
    }
    rough = clamp(rough, 0.02, 1.0);
    metal = clamp(metal, 0.0, 1.0);
    s.n = facing(normalize(normal), v);
    s.nb = facing(normalize(in.nor), v);
    s.albedo = albedo;
    s.f0 = mix(vec3<f32>(0.08 * clamp(draw.surface.z, 0.0, 2.5)), albedo, metal);
    s.diffuse = 1.0 - metal;
    s.alpha = rough * rough;
    s.emission = emission;
    s.coat = clamp(draw.coat.x, 0.0, 1.0);
    s.coat_alpha = max(draw.coat.y * draw.coat.y, 4.0e-4);
    s.alpha = sqrt(min(s.alpha * s.alpha + bend, 1.0));
    s.coat_alpha = sqrt(min(s.coat_alpha * s.coat_alpha + bend, 1.0));
    var colour = lit(s, v, ao * occlusion, px);
    if mode == TRIANGLES {
        colour = mix(colour, vec3<f32>(0.005, 0.006, 0.007), edge * 0.85);
    }
    return vec4<f32>(colour, alpha);
}

fn cut_away(in: SurfaceOut) -> bool {
    let uv = select(in.uv, in.atlas_uv, draw.coat.w > 0.5) * draw.uv_transform.xy + draw.uv_transform.zw;
    let coverage = textureSample(tex, samp, uv).a * draw.alpha.y;
    return clipped(in.pos) || (draw.alpha.x > 1.5 && coverage < draw.alpha.z);
}

@fragment
fn depth_fragment(in: SurfaceOut) {
    if cut_away(in) {
        discard;
    }
}

@vertex
fn shadow_vertex(v: SurfaceIn, @builtin(vertex_index) index: u32) -> SurfaceOut {
    var out = placed_vertex(v, index);
    out.clip = frame.light_proj * vec4<f32>(out.pos, 1.0);
    return out;
}

struct LineIn {
    @location(0) start: vec3<f32>,
    @location(1) end: vec3<f32>,
}

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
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
    return out;
}

@fragment
fn line_fragment(in: LineOut) -> @location(0) vec4<f32> {
    if clipped(in.pos) {
        discard;
    }
    let colour = select(neutral_inverse(to_linear(draw.colour.rgb)), draw.colour.rgb, frame.effects.y > 0.5);
    return vec4<f32>(colour, draw.params.x);
}

