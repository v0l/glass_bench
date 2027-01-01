const PI: f32 = 3.14159265;
const TAU: f32 = 6.2831853;
const NEUTRAL_START: f32 = 0.76;
const NEUTRAL_DESATURATION: f32 = 0.15;
const NEUTRAL_PEAK: f32 = 0.9995;

fn screen_corner(index: u32) -> vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@vertex
fn fullscreen_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return screen_corner(index);
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c < vec3<f32>(0.04045));
}

fn to_srgb(raw: vec3<f32>) -> vec3<f32> {
    let c = clamp(raw, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c < vec3<f32>(0.0031308));
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn neutral(raw: vec3<f32>) -> vec3<f32> {
    let c = max(raw, vec3<f32>(0.0));
    let low = min(c.r, min(c.g, c.b));
    let toe = select(0.04, low - 6.25 * low * low, low < 0.08);
    let shifted = c - toe;
    let peak = max(shifted.r, max(shifted.g, shifted.b));
    if peak < NEUTRAL_START {
        return shifted;
    }
    let d = 1.0 - NEUTRAL_START;
    let squeezed = 1.0 - d * d / (peak + d - NEUTRAL_START);
    let g = 1.0 - 1.0 / (NEUTRAL_DESATURATION * (peak - squeezed) + 1.0);
    return mix(shifted * squeezed / peak, vec3<f32>(squeezed), g);
}

fn neutral_inverse(display: vec3<f32>) -> vec3<f32> {
    var c = clamp(display, vec3<f32>(0.0), vec3<f32>(NEUTRAL_PEAK));
    let peak = max(c.r, max(c.g, c.b));
    if peak > NEUTRAL_START {
        let d = 1.0 - NEUTRAL_START;
        let before = d * d / (1.0 - peak) - d + NEUTRAL_START;
        let k = NEUTRAL_DESATURATION * (before - peak) + 1.0;
        c = max((c + (1.0 / k - 1.0) * peak) * k, vec3<f32>(0.0)) * before / peak;
    }
    let low = min(c.r, min(c.g, c.b));
    return c + select(0.04, sqrt(low / 6.25) - low, low < 0.04);
}

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn gradient_noise(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}

fn vogel(index: u32, count: u32, turn: f32) -> vec2<f32> {
    let r = sqrt((f32(index) + 0.5) / f32(count));
    let phi = f32(index) * 2.39996323 + turn;
    return r * vec2<f32>(cos(phi), sin(phi));
}

fn basis(n: vec3<f32>) -> mat3x3<f32> {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    let t = vec3<f32>(1.0 + s * n.x * n.x * a, s * b, -s * n.x);
    let u = vec3<f32>(b, s + n.y * n.y * a, -n.y);
    return mat3x3<f32>(t, u, n);
}

fn fresnel(f0: vec3<f32>, c: f32) -> vec3<f32> {
    if max(f0.r, max(f0.g, f0.b)) <= 0.0 {
        return vec3<f32>(0.0);
    }
    return f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - clamp(c, 0.0, 1.0), 5.0);
}

fn smith(alpha: f32, c: f32) -> f32 {
    let a2 = alpha * alpha;
    return 2.0 * c / (c + sqrt(a2 + (1.0 - a2) * c * c));
}

struct Surface {
    pos: vec3<f32>,
    n: vec3<f32>,
    ng: vec3<f32>,
    albedo: vec3<f32>,
    f0: vec3<f32>,
    diffuse: f32,
    alpha: f32,
    opacity: f32,
    emission: vec3<f32>,
    nb: vec3<f32>,
    coat: f32,
    coat_alpha: f32,
    transmission: f32,
    ior: f32,
    entering: bool,
}

fn coat_fresnel(c: f32) -> f32 {
    return 0.04 + 0.96 * pow(1.0 - clamp(c, 0.0, 1.0), 5.0);
}

fn ggx_local(u: vec2<f32>, alpha: f32) -> vec3<f32> {
    let z = sqrt((1.0 - u.x) / (1.0 + (alpha * alpha - 1.0) * u.x));
    let r = sqrt(max(0.0, 1.0 - z * z));
    let phi = TAU * u.y;
    return vec3<f32>(r * cos(phi), r * sin(phi), z);
}

fn ggx_distribution(alpha: f32, nh: f32) -> f32 {
    let a2 = alpha * alpha;
    let q = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * q * q);
}

fn brdf(s: Surface, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    let nl = dot(s.n, l);
    let nv = max(dot(s.n, v), 1.0e-4);
    if nl <= 0.0 {
        return vec3<f32>(0.0);
    }
    let h = normalize(v + l);
    let f = fresnel(s.f0, dot(v, h));
    let spec = f * ggx_distribution(s.alpha, max(dot(s.n, h), 0.0)) * smith(s.alpha, nv) * smith(s.alpha, nl)
        / (4.0 * nv * nl);
    let kd = s.diffuse * (1.0 - s.transmission) * (vec3<f32>(1.0) - f);
    let base = s.albedo * kd / PI + spec * (1.0 - s.transmission);
    if s.coat <= 0.0 {
        return base;
    }
    let bl = max(dot(s.nb, l), 0.0);
    let bv = max(dot(s.nb, v), 1.0e-4);
    let coat = s.coat * coat_fresnel(dot(v, h)) * ggx_distribution(s.coat_alpha, max(dot(s.nb, h), 0.0))
        * smith(s.coat_alpha, bv) * smith(s.coat_alpha, bl) / (4.0 * bv * max(bl, 1.0e-4));
    return base * (1.0 - s.coat * coat_fresnel(bv)) + vec3<f32>(coat * select(0.0, 1.0, bl > 0.0));
}

fn to_z_up(d: vec3<f32>, y_up: f32) -> vec3<f32> {
    return select(d, vec3<f32>(d.x, -d.z, d.y), y_up > 0.5);
}

fn from_z_up(d: vec3<f32>, y_up: f32) -> vec3<f32> {
    return select(d, vec3<f32>(d.x, d.z, -d.y), y_up > 0.5);
}

const ENDLESS: f32 = 1.0e30;
const STEEPEST_FOG: f32 = 40.0;

fn fog_clear(shape: vec4<f32>, height: f32, climb: f32, far: f32) -> f32 {
    let begin = shape.y;
    let base = exp(-max(shape.z * (height + climb * begin), -STEEPEST_FOG));
    if far >= ENDLESS {
        let thinning = shape.z * climb;
        if thinning <= 0.0 {
            return 0.0;
        }
        return exp(-shape.x * base / thinning);
    }
    let length = max(far - begin, 0.0);
    let rise = max(shape.z * climb * length, -STEEPEST_FOG);
    var mean = base;
    if abs(rise) > 1.0e-3 {
        mean *= (1.0 - exp(-rise)) / rise;
    }
    return exp(-shape.x * length * mean);
}

fn equirect_texel(map: texture_2d<f32>, x: i32, y: i32, size: vec2<i32>) -> vec3<f32> {
    let wrapped = ((x % size.x) + size.x) % size.x;
    return textureLoad(map, vec2<i32>(wrapped, clamp(y, 0, size.y - 1)), 0).rgb;
}

fn equirect(map: texture_2d<f32>, d: vec3<f32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(map));
    let phi = atan2(d.y, d.x) / TAU;
    let u = (phi - floor(phi)) * f32(size.x) - 0.5;
    let v = clamp(acos(clamp(d.z, -1.0, 1.0)) / PI * f32(size.y) - 0.5, 0.0, f32(size.y - 1));
    let x0 = i32(floor(u));
    let y0 = i32(floor(v));
    let f = vec2<f32>(u - floor(u), v - floor(v));
    let top = mix(equirect_texel(map, x0, y0, size), equirect_texel(map, x0 + 1, y0, size), f.x);
    let bottom = mix(equirect_texel(map, x0, y0 + 1, size), equirect_texel(map, x0 + 1, y0 + 1, size), f.x);
    return mix(top, bottom, f.y);
}
