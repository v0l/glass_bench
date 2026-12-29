fn stage(uv: vec2<f32>, px: vec2<f32>) -> vec4<f32> {
    let from_middle = uv - 0.5;
    let spread = from_middle * dot(from_middle, from_middle) * 0.012;
    let split = vec3<f32>(colour_at(uv - spread).r, colour_at(uv).g, colour_at(uv + spread).b);
    let shade = 1.0 - 0.75 * smoothstep(0.12, 0.62, dot(from_middle, from_middle));
    let seed = dot(floor(px), vec2<f32>(12.9898, 78.233)) + params[0].x;
    let grain = (fract(sin(seed) * 43758.5453) - 0.5) * 0.035;
    return vec4<f32>(split * shade + grain, 1.0);
}
