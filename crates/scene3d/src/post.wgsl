struct Post {
    background: vec4<f32>,
    glow: vec4<f32>,
}

const KNEE: f32 = 0.5;
const DITHER: f32 = 0.8;

@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var samples: texture_multisampled_2d<f32>;
@group(0) @binding(2) var image: texture_2d<f32>;
@group(0) @binding(3) var image_sampler: sampler;
@group(0) @binding(4) var glow_map: texture_2d<f32>;

fn untouched() -> bool {
    return post.background.w > 0.5;
}

fn peak(c: vec3<f32>) -> f32 {
    return max(c.r, max(c.g, c.b));
}

fn scene_background() -> vec3<f32> {
    if untouched() {
        return post.background.rgb;
    }
    return neutral_inverse(to_linear(post.background.rgb));
}

@fragment
fn resolve_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let behind = scene_background();
    let count = textureNumSamples(samples);
    var sum = vec3<f32>(0.0);
    var covered = 0.0;
    var total = 0.0;
    for (var i = 0u; i < count; i++) {
        let s = textureLoad(samples, vec2<i32>(at.xy), i);
        covered += s.a / f32(count);
        let c = s.rgb + behind * (1.0 - s.a);
        let weight = select(1.0 / (1.0 + peak(max(c, vec3<f32>(0.0)))), 1.0, untouched());
        sum += c * weight;
        total += weight;
    }
    return vec4<f32>(sum / total, covered);
}

fn texel() -> vec2<f32> {
    return 1.0 / vec2<f32>(textureDimensions(image));
}

fn box(uv: vec2<f32>) -> vec3<f32> {
    let t = texel();
    return 0.25 * (textureSampleLevel(image, image_sampler, uv + t * vec2<f32>(-1.0, -1.0), 0.0).rgb
        + textureSampleLevel(image, image_sampler, uv + t * vec2<f32>(1.0, -1.0), 0.0).rgb
        + textureSampleLevel(image, image_sampler, uv + t * vec2<f32>(-1.0, 1.0), 0.0).rgb
        + textureSampleLevel(image, image_sampler, uv + t * vec2<f32>(1.0, 1.0), 0.0).rgb);
}

fn corner(i: u32) -> vec2<f32> {
    return vec2<f32>(select(-1.0, 1.0, (i & 1u) == 1u), select(-1.0, 1.0, (i & 2u) == 2u));
}

fn target_uv(at: vec4<f32>) -> vec2<f32> {
    return at.xy / max(floor(vec2<f32>(textureDimensions(image)) * 0.5), vec2<f32>(1.0));
}

fn bright(c: vec3<f32>) -> vec3<f32> {
    let threshold = max(1.0, peak(scene_background()) + KNEE * 0.5 + 0.01);
    let p = peak(c);
    let soft = clamp(p - threshold + KNEE * 0.5, 0.0, KNEE);
    let kept = max(p - threshold, soft * soft / (2.0 * KNEE));
    return c * select(max(kept, 0.0), 0.0, p <= threshold - KNEE * 0.5) / max(p, 1.0e-4);
}

@fragment
fn extract_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = target_uv(at);
    let middle = bright(box(uv));
    var weight = 0.5 / (1.0 + peak(middle));
    var sum = middle * weight;
    var total = weight;
    for (var i = 0u; i < 4u; i++) {
        let c = bright(box(uv + corner(i) * texel()));
        weight = 0.125 / (1.0 + peak(c));
        sum += c * weight;
        total += weight;
    }
    return vec4<f32>(sum / total, 1.0);
}

@fragment
fn shrink_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = target_uv(at);
    var sum = box(uv) * 0.5;
    for (var i = 0u; i < 4u; i++) {
        sum += box(uv + corner(i) * texel()) * 0.125;
    }
    return vec4<f32>(sum, 1.0);
}

struct Wide {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn wide_vertex(@builtin(vertex_index) index: u32) -> Wide {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return Wide(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

@fragment
fn spread_fragment(in: Wide) -> @location(0) vec4<f32> {
    let t = texel();
    var sum = vec3<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let weight = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
            sum += textureSampleLevel(image, image_sampler, in.uv + t * vec2<f32>(f32(x), f32(y)), 0.0).rgb * weight;
        }
    }
    return vec4<f32>(sum, 1.0);
}

@fragment
fn combine_fragment(in: Wide) -> @location(0) vec4<f32> {
    let scene = textureLoad(image, vec2<i32>(in.clip.xy), 0);
    let glow = textureSampleLevel(glow_map, image_sampler, in.uv, 0.0).rgb * post.glow.x;
    return vec4<f32>(scene.rgb + glow, scene.a);
}

@fragment
fn copy_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(textureLoad(image, vec2<i32>(at.xy), 0).rgb, 1.0);
}

@fragment
fn tone_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let scene = textureLoad(image, vec2<i32>(at.xy), 0);
    let noise = (gradient_noise(at.xy) - 0.5) * DITHER / 255.0;
    let unreachable = post.background.rgb - to_srgb(neutral(scene_background()));
    let shown = to_srgb(neutral(scene.rgb)) + unreachable * (1.0 - scene.a);
    return vec4<f32>(shown + noise, 1.0);
}
