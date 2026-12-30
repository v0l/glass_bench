struct Face {
    face: f32,
    roughness: f32,
    size: f32,
    source_size: f32,
}

const FILTER_SAMPLES: u32 = 96u;
const TABLE_SAMPLES: u32 = 128u;
const PROJECT_GRID: i32 = 4;
const HALF_MAX: f32 = 60000.0;

@group(0) @binding(0) var<uniform> face: Face;
@group(0) @binding(1) var sky_map: texture_2d<f32>;
@group(0) @binding(2) var cube: texture_cube<f32>;
@group(0) @binding(3) var cube_sampler: sampler;

fn mirrored_bits(i: u32) -> u32 {
    var v = (i << 16u) | (i >> 16u);
    v = ((v & 0x55555555u) << 1u) | ((v >> 1u) & 0x55555555u);
    v = ((v & 0x33333333u) << 2u) | ((v >> 2u) & 0x33333333u);
    v = ((v & 0x0f0f0f0fu) << 4u) | ((v >> 4u) & 0x0f0f0f0fu);
    return ((v & 0x00ff00ffu) << 8u) | ((v >> 8u) & 0x00ff00ffu);
}

fn hammersley(i: u32, count: u32) -> vec2<f32> {
    return vec2<f32>((f32(i) + 0.5) / f32(count), f32(mirrored_bits(i)) * 2.3283064365386963e-10);
}

fn face_direction(px: vec2<f32>) -> vec3<f32> {
    let p = px / face.size * 2.0 - 1.0;
    switch u32(face.face) {
        case 0u: { return normalize(vec3<f32>(1.0, -p.y, -p.x)); }
        case 1u: { return normalize(vec3<f32>(-1.0, -p.y, p.x)); }
        case 2u: { return normalize(vec3<f32>(p.x, 1.0, p.y)); }
        case 3u: { return normalize(vec3<f32>(p.x, -1.0, -p.y)); }
        case 4u: { return normalize(vec3<f32>(p.x, -p.y, 1.0)); }
        default: { return normalize(vec3<f32>(-p.x, -p.y, -1.0)); }
    }
}

@fragment
fn project_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < PROJECT_GRID; y++) {
        for (var x = 0; x < PROJECT_GRID; x++) {
            let offset = (vec2<f32>(f32(x), f32(y)) + 0.5) / f32(PROJECT_GRID);
            sum += equirect(sky_map, face_direction(floor(at.xy) + offset));
        }
    }
    let mean = sum / f32(PROJECT_GRID * PROJECT_GRID);
    return vec4<f32>(min(mean, vec3<f32>(HALF_MAX)), 1.0);
}

@fragment
fn reduce_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSampleLevel(cube, cube_sampler, face_direction(at.xy), 0.0).rgb, 1.0);
}

@fragment
fn filter_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let n = face_direction(at.xy);
    if face.roughness <= 0.0 {
        return vec4<f32>(textureSampleLevel(cube, cube_sampler, n, 0.0).rgb, 1.0);
    }
    let alpha = face.roughness * face.roughness;
    let turn = basis(n);
    let texel = 4.0 * PI / (6.0 * face.source_size * face.source_size);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0u; i < FILTER_SAMPLES; i++) {
        let h = ggx_local(hammersley(i, FILTER_SAMPLES), alpha);
        let l = vec3<f32>(2.0 * h.z * h.xy, 2.0 * h.z * h.z - 1.0);
        if l.z <= 0.0 {
            continue;
        }
        let pdf = ggx_distribution(alpha, h.z) * 0.25;
        let lod = max(0.5 * log2(1.0 / (f32(FILTER_SAMPLES) * pdf * texel)) + 1.0, 0.0);
        sum += textureSampleLevel(cube, cube_sampler, turn * l, lod).rgb * l.z;
        total += l.z;
    }
    return vec4<f32>(sum / max(total, 1.0e-6), 1.0);
}

@fragment
fn table_fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let nv = max(at.x / TABLE_SIZE, 1.0e-3);
    let roughness = max(at.y / TABLE_SIZE, 0.02);
    let alpha = roughness * roughness;
    let v = vec3<f32>(sqrt(1.0 - nv * nv), 0.0, nv);
    var sum = vec2<f32>(0.0);
    for (var i = 0u; i < TABLE_SAMPLES; i++) {
        let h = ggx_local(hammersley(i, TABLE_SAMPLES), alpha);
        let vh = max(dot(v, h), 0.0);
        let l = 2.0 * vh * h - v;
        if l.z <= 0.0 {
            continue;
        }
        let g = smith(alpha, nv) * smith(alpha, l.z) * vh / max(h.z * nv, 1.0e-6);
        let f = pow(1.0 - vh, 5.0);
        sum += vec2<f32>((1.0 - f) * g, f * g);
    }
    return vec4<f32>(sum / f32(TABLE_SAMPLES), 0.0, 1.0);
}
