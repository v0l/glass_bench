struct Source {
    position: vec3<f32>,
    influence_start: u32,
    normal: vec3<f32>,
    influence_count: u32,
    tangent: vec4<f32>,
    delta_start: u32,
    delta_count: u32,
}

struct Influence {
    joint: u32,
    weight: f32,
}

struct Delta {
    position: vec3<f32>,
    morph: u32,
    normal: vec3<f32>,
}

@group(0) @binding(0) var<storage, read> corners: array<vec2<u32>>;
@group(0) @binding(1) var<storage, read> sources: array<Source>;
@group(0) @binding(2) var<storage, read> influences: array<Influence>;
@group(0) @binding(3) var<storage, read> deltas: array<Delta>;
@group(0) @binding(4) var<storage, read> joints: array<mat4x4<f32>>;
@group(0) @binding(5) var<storage, read> weights: array<f32>;
@group(0) @binding(6) var<storage, read_write> vertices: array<f32>;

fn unit(v: vec3<f32>) -> vec3<f32> {
    let squared = dot(v, v);
    if squared <= 0.0 {
        return vec3<f32>(0.0);
    }
    return v / sqrt(squared);
}

@compute @workgroup_size(WORKGROUP)
fn deform(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= arrayLength(&corners) {
        return;
    }
    let corner = corners[id.x];
    let source = sources[corner.x];
    var position = source.position;
    var normal = source.normal;
    for (var i = 0u; i < source.delta_count; i++) {
        let delta = deltas[source.delta_start + i];
        let weight = weights[delta.morph];
        position += delta.position * weight;
        normal += delta.normal * weight;
    }
    var skin = joints[0];
    if source.influence_count > 0u {
        skin = mat4x4<f32>();
        for (var i = 0u; i < source.influence_count; i++) {
            let influence = influences[source.influence_start + i];
            skin += joints[influence.joint + 1u] * influence.weight;
        }
    }
    let linear = mat3x3<f32>(skin[0].xyz, skin[1].xyz, skin[2].xyz);
    let cofactor = mat3x3<f32>(
        cross(linear[1], linear[2]),
        cross(linear[2], linear[0]),
        cross(linear[0], linear[1]),
    );
    let side = select(1.0, -1.0, dot(linear[0], cofactor[0]) < 0.0);
    let placed = (skin * vec4<f32>(position, 1.0)).xyz;
    let facing = unit(cofactor * normal * side);
    let along = unit(linear * source.tangent.xyz);
    let at = corner.y * STRIDE;
    vertices[at] = placed.x;
    vertices[at + 1u] = placed.y;
    vertices[at + 2u] = placed.z;
    vertices[at + NORMAL] = facing.x;
    vertices[at + NORMAL + 1u] = facing.y;
    vertices[at + NORMAL + 2u] = facing.z;
    vertices[at + TANGENT] = along.x;
    vertices[at + TANGENT + 1u] = along.y;
    vertices[at + TANGENT + 2u] = along.z;
    vertices[at + TANGENT + 3u] = source.tangent.w * side;
}
