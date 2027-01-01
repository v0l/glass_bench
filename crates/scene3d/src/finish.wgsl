const PLAIN_FINISH: u32 = 0u;
const SKIN_FINISH: u32 = 1u;
const EYE_FINISH: u32 = 2u;
const HAIR_FINISH: u32 = 3u;
const SKIN_F0: f32 = 0.028;
const HAIR_F0: f32 = 0.0465;
const SHARP_LOBE: f32 = 0.75;
const BROAD_LOBE: f32 = 1.3;
const SHARP_SHARE: f32 = 0.6;
const CUTICLE_SHIFT: f32 = 0.035;
const LEAST_SKIN: f32 = 0.7;
const CORNEA_BULGE: f32 = 0.4;
const STRAND_SHEEN: f32 = 0.2;

@group(2) @binding(6) var detail_tex: texture_2d<f32>;
@group(3) @binding(6) var scattered: texture_2d<f32>;
@group(3) @binding(7) var screen_depth: texture_2d<f32>;

var<private> fringing: bool = false;
var<private> stranded: bool = false;

fn quad_apart(here: bool, px: vec2<f32>) -> bool {
    let share = pooled(quad_spiral(px, 0.0), vec2<f32>(select(0.0, 1.0, here))).x;
    return here || share > 0.0;
}

fn quad_gone(here: bool, px: vec2<f32>) -> bool {
    return !quad_apart(!here, px);
}

fn screen_match(at: vec4<f32>) -> vec3<f32> {
    if fringing || strand_blended() || !(screened() || occlusion_drawn() || PANELS_SHINE) {
        return vec3<f32>(0.0);
    }
    let px = vec2<i32>(at.xy);
    let away = distance_of(at.z);
    let pixel = select(away, frame.up.w, orthographic()) / frame.right.w;
    let across = abs(dpdx(at.z)) + abs(dpdy(at.z));
    let slope = max(distance_of(at.z + across) - away, 0.0);
    let slack = min(slope + pixel, frame.shadow.w * 0.1);
    let last = vec2<i32>(textureDimensions(screen_depth)) - 1;
    var best = vec2<i32>(0);
    let ahead = abs(away - distance_of(textureLoad(screen_depth, px, 0).r));
    var least = ahead / slack;
    if least < 1.0 {
        return vec3<f32>(vec2<f32>(px), 1.0);
    }
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let near = clamp(px + vec2<i32>(x, y), vec2<i32>(0), last);
            let gap = abs(away - distance_of(textureLoad(screen_depth, near, 0).r)) / (slack * 2.0);
            if gap < least {
                least = gap;
                best = near;
            }
        }
    }
    return vec3<f32>(vec2<f32>(best), select(0.0, 1.0, least < 1.0));
}

const SAME_SHEET: f32 = 2.0;
const SLIT_REACH: i32 = 2;

fn covered_beside(at: vec4<f32>, step: vec2<i32>, slope: vec2<f32>, slack: f32) -> bool {
    let px = vec2<i32>(at.xy);
    let last = vec2<i32>(textureDimensions(screen_depth)) - 1;
    for (var i = 1; i <= SLIT_REACH; i++) {
        let near = clamp(px + step * i, vec2<i32>(0), last);
        let expected = distance_of(at.z + dot(slope, vec2<f32>(near - px)));
        if expected - distance_of(textureLoad(screen_depth, near, 0).r) > slack {
            return true;
        }
    }
    return false;
}

fn in_a_slit(at: vec4<f32>) -> bool {
    if any(vec2<i32>(textureDimensions(screen_depth)) != vec2<i32>(frame.viewport.xy)) {
        return false;
    }
    let slope = vec2<f32>(dpdx(at.z), dpdy(at.z));
    let away = distance_of(at.z);
    let pixel = select(away, frame.up.w, orthographic()) / frame.right.w;
    let lean = abs(distance_of(at.z + abs(slope.x) + abs(slope.y)) - away);
    let slack = pixel * SAME_SHEET + lean * f32(SLIT_REACH);
    let x = vec2<i32>(1, 0);
    let y = vec2<i32>(0, 1);
    return (covered_beside(at, x, slope, slack) && covered_beside(at, -x, slope, slack))
        || (covered_beside(at, y, slope, slack) && covered_beside(at, -y, slope, slack));
}

fn open_in_slits(screen: vec3<f32>, pos: vec3<f32>, ng: vec3<f32>, at: vec4<f32>) -> vec3<f32> {
    if !in_a_slit(at) {
        return screen;
    }
    let lamps = vec2<f32>(shadowed(pos, ng, at.xy), fill_shadowed(pos, ng, at.xy));
    return min(screen, vec3<f32>(sky_open(pos, ng, at.xy), lamps));
}

fn screened() -> bool {
    return frame.shadow.z > 0.5;
}

fn finish_kind() -> u32 {
    return u32(draw.finish.x);
}

const LEAST_GRADIENT: f32 = 1.0e-6;

fn sampled(map: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    if max(dot(dx, dx), dot(dy, dy)) < LEAST_GRADIENT * LEAST_GRADIENT {
        return textureSampleLevel(map, samp, uv, 0.0);
    }
    return textureSampleGrad(map, samp, uv, dx, dy);
}

fn detail_sample(uv: vec2<f32>) -> vec4<f32> {
    return sampled(detail_tex, uv * draw.detail.x);
}

fn detailed_normal(in: SurfaceOut, n: vec3<f32>, texel: vec4<f32>) -> vec3<f32> {
    if draw.detail.y <= 0.0 || dot(in.tangent.xyz, in.tangent.xyz) < 1.0e-12 {
        return n;
    }
    let t = normalize(in.tangent.xyz - n * dot(n, in.tangent.xyz));
    let b = cross(n, t) * in.tangent.w;
    let m = texel.xyz * 2.0 - 1.0;
    return normalize(t * m.x * draw.detail.y + b * m.y * draw.detail.y + n * max(m.z, 0.1));
}

fn through_skin(thickness: f32) -> vec3<f32> {
    let d = -thickness * thickness;
    return vec3<f32>(0.233, 0.455, 0.649) * exp(d / 0.0064)
        + vec3<f32>(0.1, 0.336, 0.344) * exp(d / 0.0484)
        + vec3<f32>(0.118, 0.198, 0.0) * exp(d / 0.187)
        + vec3<f32>(0.113, 0.007, 0.007) * exp(d / 0.567)
        + vec3<f32>(0.358, 0.004, 0.0) * exp(d / 1.99)
        + vec3<f32>(0.078, 0.0, 0.0) * exp(d / 7.41);
}

fn transmitted(s: Surface, px: vec2<f32>) -> vec3<f32> {
    let scatter = draw.finish.y;
    let behind = clamp(0.3 - dot(s.n, frame.key.xyz), 0.0, 1.0);
    if !screened() || scatter <= 0.0 || behind <= 0.0 {
        return vec3<f32>(0.0);
    }
    let thickness = textureLoad(screen_occlusion, vec2<i32>(px), 0).a + scatter * LEAST_SKIN;
    return through_skin(thickness / scatter * 2.0) * behind * frame.key_radiance.rgb;
}

fn bounced(ao: f32, albedo: vec3<f32>) -> vec3<f32> {
    let a = 2.0404 * albedo - 0.3324;
    let b = -4.7951 * albedo + 0.6417;
    let c = 2.7552 * albedo + 0.6903;
    return max(vec3<f32>(ao), ((ao * a + b) * ao + c) * ao);
}

fn skin_light(s: Surface, ao: f32, open: vec2<f32>, px: vec2<f32>) -> vec3<f32> {
    return irradiance(s.n) / PI * bounced(ao, s.albedo)
        + frame.key_radiance.rgb * max(dot(s.n, frame.key.xyz), 0.0) * open.x
        + frame.fill_radiance.rgb * max(dot(s.n, frame.fill.xyz), 0.0) * open.y
        + area_skin_light(s)
        + local_skin_all(s)
        + transmitted(s, px);
}

fn spread_skin_light(px: vec2<i32>) -> vec4<f32> {
    if frame.effects.w < 0.5 {
        return vec4<f32>(0.0);
    }
    let here = textureLoad(scattered, px, 0);
    if here.a > 0.0 {
        return vec4<f32>(here.rgb, 1.0);
    }
    var sum = vec3<f32>(0.0);
    var count = 0.0;
    let last = vec2<i32>(textureDimensions(scattered)) - 1;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let near = textureLoad(scattered, clamp(px + vec2<i32>(x, y), vec2<i32>(0), last), 0);
            if near.a > 0.0 {
                sum += near.rgb;
                count += 1.0;
            }
        }
    }
    return vec4<f32>(sum / max(count, 1.0), min(count, 1.0));
}

fn skin_alphas(alpha: f32) -> vec2<f32> {
    return vec2<f32>(max(alpha * SHARP_LOBE, 4.0e-4), min(alpha * BROAD_LOBE, 1.0));
}

fn skin_lobes(s: Surface, v: vec3<f32>, l: vec3<f32>) -> f32 {
    let nl = dot(s.n, l);
    if nl <= 0.0 {
        return 0.0;
    }
    let nv = max(dot(s.n, v), 1.0e-3);
    let h = normalize(v + l);
    let nh = max(dot(s.n, h), 0.0);
    let lobes = skin_alphas(s.alpha);
    let d = mix(ggx_distribution(lobes.y, nh), ggx_distribution(lobes.x, nh), SHARP_SHARE);
    let f = fresnel(vec3<f32>(SKIN_F0), dot(v, h)).x;
    return f * d * smith(s.alpha, nv) * smith(s.alpha, nl) / (4.0 * nv);
}

fn lit_skin(surface: Surface, v: vec3<f32>, ao: f32, open: vec2<f32>, at: vec4<f32>, cavity: f32) -> vec3<f32> {
    let px = at.xy;
    let s = surface;
    let skin_f0 = SKIN_F0 * min(draw.surface.z * 2.0, 1.0);
    let spread = spread_skin_light(vec2<i32>(px));
    var light = spread.rgb;
    if spread.a < 0.5 || in_a_slit(at) {
        light = skin_light(s, ao, open, px);
    }
    let nv = clamp(dot(s.n, v), 1.0e-3, 1.0);
    let ab = split_sum(nv, s.alpha);
    let mirror = reflected_light(reflect(-v, s.n), s.alpha) * skin_f0 / SKIN_F0 * (SKIN_F0 * ab.x + ab.y);
    let gloss = mirror * grazing_occlusion(nv, ao, s.alpha)
        + skin_lobes(s, v, frame.key.xyz) * skin_f0 / SKIN_F0 * frame.key_radiance.rgb * PI * open.x
        + skin_lobes(s, v, frame.fill.xyz) * skin_f0 / SKIN_F0 * frame.fill_radiance.rgb * PI * open.y
        + area_skin_gloss(s, v) * skin_f0 / SKIN_F0;
    let kept = 1.0 - skin_f0 / SKIN_F0 * (SKIN_F0 * ab.x + ab.y);
    return (s.albedo * light * kept + gloss * cavity + s.emission) * frame.key.w;
}

fn wet_eye(surface: Surface, v: vec3<f32>) -> Surface {
    var s = surface;
    s.nb = normalize(s.nb - v * CORNEA_BULGE * smoothstep(0.6, 0.95, dot(s.nb, v)));
    s.coat = 1.0;
    s.coat_alpha = max(draw.finish.y * draw.finish.y, 0.25 * frame.key_radiance.w);
    s.f0 = vec3<f32>(0.0);
    return s;
}

fn strand_along(in: SurfaceOut, n: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let raw = in.tangent.xyz - n * dot(n, in.tangent.xyz);
    if dot(raw, raw) < 1.0e-12 {
        return basis(n)[1];
    }
    let t = normalize(raw);
    let b = cross(n, t) * in.tangent.w;
    var run = draw.finish.yz;
    let flow = textureSampleLevel(detail_tex, samp, uv, 0.0);
    let twice = flow.rg * 2.0 - 1.0;
    if flow.a > 0.02 && dot(twice, twice) > 1.0e-3 {
        let angle = 0.5 * atan2(twice.y, twice.x);
        let seen = vec2<f32>(cos(angle), sin(angle));
        run = mix(run, select(seen, -seen, dot(seen, run) < 0.0), flow.a);
    }
    return normalize(t * run.x + b * run.y + n * 1.0e-5);
}

fn bell(width: f32, x: f32) -> f32 {
    return exp(-0.5 * x * x / (width * width)) / (sqrt(TAU) * width);
}

fn hair_fresnel(c: f32) -> f32 {
    return HAIR_F0 + (1.0 - HAIR_F0) * pow(1.0 - clamp(c, 0.0, 1.0), 5.0);
}

fn strand_light(
    colour: vec3<f32>,
    rough: f32,
    along: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    front: f32,
    shade: f32,
) -> vec3<f32> {
    let vl = dot(v, l);
    let sin_l = clamp(dot(along, l), -1.0, 1.0);
    let sin_v = clamp(dot(along, v), -1.0, 1.0);
    let cos_d = max(cos(0.5 * abs(asin(sin_v) - asin(sin_l))), 1.0e-3);
    let lp = l - sin_l * along;
    let vp = v - sin_v * along;
    let cos_phi = clamp(dot(lp, vp) / sqrt(dot(lp, lp) * dot(vp, vp) + 1.0e-4), -1.0, 1.0);
    let cos_half = sqrt(clamp(0.5 + 0.5 * cos_phi, 0.0, 1.0));
    let bent = 1.19 / cos_d + 0.36 * cos_d;
    let width = max(rough * rough, 0.02);
    let sum = sin_l + sin_v;
    let first = bell(width, sum + 2.0 * CUTICLE_SHIFT) * 0.25 * cos_half
        * hair_fresnel(sqrt(clamp(0.5 + 0.5 * vl, 0.0, 1.0)));
    let a = 1.0 / bent;
    let h = cos_half * (1.0 + a * (0.6 - 0.8 * cos_phi));
    let in_out = 1.0 - hair_fresnel(cos_d * sqrt(clamp(1.0 - h * h, 0.0, 1.0)));
    let dye = max(colour, vec3<f32>(1.0e-3));
    let through = bell(width * 0.5, sum - CUTICLE_SHIFT) * exp(-3.65 * cos_phi - 3.98) * in_out * in_out
        * pow(dye, vec3<f32>(0.5 * sqrt(max(1.0 - h * h * a * a, 0.0)) / cos_d));
    let inside = hair_fresnel(cos_d * 0.5);
    let second = bell(width * 2.0, sum - 4.0 * CUTICLE_SHIFT) * exp(17.0 * cos_phi - 16.78)
        * (1.0 - inside) * (1.0 - inside) * inside * pow(dye, vec3<f32>(0.8 / cos_d));
    let facing_light = normalize(vp + 1.0e-5);
    let wrapped = clamp((dot(facing_light, l) + 1.0) * 0.25, 0.0, 1.0);
    let many = 0.9 * dye * wrapped / PI;
    return (first * smoothstep(-0.4, 0.4, front) + through + second + many) * shade;
}

fn lit_hair(s: Surface, in: SurfaceOut, v: vec3<f32>, ao: f32, open: vec2<f32>, uv: vec2<f32>) -> vec3<f32> {
    let along = strand_along(in, s.n, uv);
    let rough = clamp(sqrt(s.alpha), 0.25, 0.6);
    let across = normalize(v - along * dot(v, along) + s.n * 1.0e-3);
    let round = normalize(mix(across, s.n, 0.5));
    let nv = clamp(dot(across, v), 1.0e-3, 1.0);
    let ab = split_sum(nv, rough * rough);
    let mirror = reflected_light(reflect(-v, across), rough * rough) * (HAIR_F0 * ab.x + ab.y);
    var light = s.albedo * irradiance(round) / PI * bounced(ao, s.albedo)
        + mirror * ao * ao * STRAND_SHEEN
        + s.emission;
    light += strand_light(s.albedo, rough, along, v, frame.key.xyz, dot(s.n, frame.key.xyz), open.x) * frame.key_radiance.rgb * PI;
    light += strand_light(s.albedo, rough, along, v, frame.fill.xyz, dot(s.n, frame.fill.xyz), open.y) * frame.fill_radiance.rgb * PI;
    light += area_hair_light(s, along, rough, v);
    for (var i = 0u; i < local_count(); i++) {
        light += local_hair(i, s, along, rough, v);
    }
    return light * frame.key.w;
}

fn sharpened(opacity: f32) -> f32 {
    return clamp((opacity - draw.alpha.z) / max(fwidth(opacity), 1.0e-3) + 0.5, 0.0, 1.0);
}

const AHEAD_SLACK: f32 = 0.002;
const FRINGE_SLACK: f32 = 2.0 * AHEAD_SLACK;

fn strand_blended() -> bool {
    return draw.alpha.w > 0.0;
}

fn shadow_threshold(uv: vec2<f32>) -> f32 {
    let step = exp2(ceil(log2(max(max(fwidth(uv.x), fwidth(uv.y)), LEAST_GRADIENT))));
    let cell = vec2<u32>(vec2<i32>(floor(uv / step)));
    return max(f32(pcg(cell.x + pcg(cell.y)) >> 8u) / 16777216.0, FAINTEST);
}

@fragment
fn shadow_fragment(in: SurfaceOut) {
    let p = material_at(in);
    let least = select(draw.alpha.z, shadow_threshold(p.uv), strand_blended());
    if clipped(in.pos) || (draw.alpha.x > 1.5 && p.opacity < least) {
        discard;
    }
}

fn strand_share(p: MaterialPoint, less: f32) -> f32 {
    let cut = sharpened(p.opacity);
    return max(select(cut, p.opacity, strand_blended()) - less, 0.0);
}

fn strand_samples(p: MaterialPoint, less: f32) -> u32 {
    if strand_blended() {
        return select(0u, SCENE_SAMPLES, p.opacity - less >= draw.alpha.w);
    }
    let solid = clamp((p.opacity - less) / STRAND_FULL, 0.0, 1.0);
    return select(0u, u32(floor(solid * f32(SCENE_SAMPLES))), p.opacity - less >= draw.alpha.z);
}

@fragment
fn veil_fragment(in: SurfaceOut) -> @location(0) vec4<f32> {
    let p = material_at(in);
    let solid = !masked_out(p);
    let share = select(strand_share(p, 0.0), 1.0, solid);
    if clipped(in.pos) || share <= 0.0 {
        discard;
    }
    let away = dot(in.pos - frame.eye.xyz, frame.forward.xyz);
    let deep = clamp((away - frame.strands.x) * frame.strands.y, 0.0, 1.0);
    return vec4<f32>(deep * share, select(0.0, 1.0, solid), 0.0, share);
}

fn strand_mask(p: MaterialPoint, less: f32) -> u32 {
    let run = (1u << strand_samples(p, less)) - 1u;
    let cell = vec2<u32>(vec2<i32>(floor(p.uv * vec2<f32>(16.0, 4.0))));
    let turn = pcg(cell.x + pcg(cell.y)) % SCENE_SAMPLES;
    return ((run << turn) | (run >> (SCENE_SAMPLES - turn))) & ((1u << SCENE_SAMPLES) - 1u);
}

const STRAND_FULL: f32 = 204.25 / 255.0;

struct Covered {
    @location(0) colour: vec4<f32>,
    @builtin(sample_mask) samples: u32,
}

@fragment
fn coverage_ahead_fragment(in: SurfaceOut) -> @builtin(sample_mask) u32 {
    let p = material_at(in);
    let samples = strand_mask(p, AHEAD_SLACK);
    if clipped(in.pos) || samples == 0u {
        discard;
    }
    return samples;
}

@fragment
fn coverage_fragment(in: SurfaceOut, @builtin(front_facing) front: bool) -> Covered {
    let p = material_at(in);
    let samples = strand_mask(p, 0.0);
    let gone = clipped(in.pos) || samples == 0u;
    if quad_gone(gone, in.clip.xy) {
        discard;
    }
    stranded = true;
    let shown = shade_fragment(in, front, p);
    if gone {
        discard;
    }
    return Covered(shown, samples);
}

const CUTOUT: f32 = 0.5;

fn cutout() -> f32 {
    return select(CUTOUT, draw.alpha.w, strand_blended());
}
const FAINTEST: f32 = 0.02;
const FRINGE_FALLOFF: f32 = 8.0;
const BRIGHTEST_FRINGE: f32 = 16.0;

@fragment
fn cutout_ahead_fragment(in: SurfaceOut) {
    let p = material_at(in);
    let share = strand_share(p, AHEAD_SLACK);
    if clipped(in.pos) || share < cutout() {
        discard;
    }
}

@fragment
fn cutout_fragment(in: SurfaceOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let p = material_at(in);
    let share = strand_share(p, 0.0);
    let gone = clipped(in.pos) || share < cutout();
    if quad_gone(gone, in.clip.xy) {
        discard;
    }
    stranded = true;
    let shown = shade_fragment(in, front, p);
    if gone {
        discard;
    }
    return shown;
}

struct Fringe {
    @location(0) colour: vec4<f32>,
    @location(1) weight: f32,
}

fn nearness(pos: vec3<f32>) -> f32 {
    let away = dot(pos - frame.eye.xyz, frame.forward.xyz);
    return exp2(FRINGE_FALLOFF * (0.5 - clamp((away - frame.strands.x) * frame.strands.y, 0.0, 1.0)));
}

fn dimmed_behind(in: SurfaceOut) -> f32 {
    let behind = distance_of(textureLoad(screen_depth, vec2<i32>(in.clip.xy), 0).r);
    let gap = behind - distance_of(in.clip.z);
    let near = 1.0 - smoothstep(0.5, 1.0, gap / max(frame.shadow.w * 0.1, 1.0e-6));
    if near <= 0.0 || !occlusion_drawn() {
        return 0.0;
    }
    let n = facing(normalize(in.nor), towards_eye(in.pos));
    let screen = textureLoad(screen_occlusion, vec2<i32>(in.clip.xy), 0);
    let sky = luminance(irradiance(n)) / PI * screen.r;
    let lamps = luminance(frame.key_radiance.rgb) * max(dot(n, frame.key.xyz), 0.0) * screen.g
        + luminance(frame.fill_radiance.rgb) * max(dot(n, frame.fill.xyz), 0.0) * screen.b;
    return near * sky / max(sky + lamps, 1.0e-6);
}

fn fringe_of(in: SurfaceOut, front: bool, p: MaterialPoint, solid: f32) -> Fringe {
    var rest = (p.opacity - solid) / max(1.0 - solid, 1.0e-3);
    if !strand_blended() {
        rest = clamp((min(p.opacity / STRAND_FULL, 1.0) - solid) / max(1.0 - solid, 1.0e-3), 0.0, 1.0);
    }
    let gone = clipped(in.pos) || rest < FAINTEST;
    if quad_gone(gone, in.clip.xy) {
        discard;
    }
    fringing = true;
    stranded = true;
    let shown = shade_fragment(in, front, p);
    if gone {
        discard;
    }
    let alpha = 1.0 - (1.0 - clamp(shown.a * rest, 0.0, 1.0)) * (1.0 - clamp(rest, 0.0, 1.0) * dimmed_behind(in));
    let weight = alpha * nearness(in.pos);
    return Fringe(vec4<f32>(min(shown.rgb, vec3<f32>(BRIGHTEST_FRINGE)) * weight, alpha), weight);
}

@fragment
fn fringe_fragment(in: SurfaceOut, @builtin(front_facing) front: bool) -> Fringe {
    let p = material_at(in);
    return fringe_of(in, front, p, f32(strand_samples(p, FRINGE_SLACK)) / f32(SCENE_SAMPLES));
}

@fragment
fn cutout_fringe_fragment(in: SurfaceOut, @builtin(front_facing) front: bool) -> Fringe {
    let p = material_at(in);
    return fringe_of(in, front, p, select(0.0, 1.0, strand_share(p, FRINGE_SLACK) >= cutout()));
}

@fragment
fn scatter_fragment(in: SurfaceOut) -> @location(0) vec4<f32> {
    let p = material_at(in);
    let bend = normal_spread(p.normal);
    let facet = cross(dpdx(in.pos), dpdy(in.pos));
    if clipped(in.pos) || masked_out(p) {
        discard;
    }
    let v = towards_eye(in.pos);
    let s = layered(p, in, v, facing(normalize(facet), v), bend);
    let screen = textureLoad(screen_occlusion, vec2<i32>(in.clip.xy), 0).rgb;
    let ao = select(1.0, screen.r, occlusion_drawn()) * p.occlusion;
    var open = screen.gb;
    if !screened() {
        open = vec2<f32>(shadowed(s.pos, s.ng, in.clip.xy), fill_shadowed(s.pos, s.ng, in.clip.xy));
    }
    place_areas(in.clip.xy, true);
    return vec4<f32>(skin_light(s, ao, open, in.clip.xy), draw.finish.y);
}
