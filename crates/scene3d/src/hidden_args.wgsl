@group(0) @binding(0) var<storage, read> samples: array<vec2<u32>>;
@group(0) @binding(1) var<storage, read> asked: array<u32>;
@group(0) @binding(2) var<storage, read_write> draws: array<u32>;

@compute @workgroup_size(64)
fn drop_hidden(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= arrayLength(&asked) {
        return;
    }
    let seen = samples[asked[id.x]];
    if (seen.x | seen.y) == 0u {
        draws[id.x * WORDS + 1u] = 0u;
    }
}
