fn chroma_bilinear(coord: vec2<f32>) -> vec2<f32> {
    let dims = vec2<f32>(textureDimensions(uv_texture));
    let pos = coord * dims - vec2<f32>(0.5);
    let base = floor(pos);
    let t = pos - base;
    let hi = vec2<i32>(dims) - vec2<i32>(1);
    let p0 = clamp(vec2<i32>(base), vec2<i32>(0), hi);
    let p1 = clamp(vec2<i32>(base) + vec2<i32>(1), vec2<i32>(0), hi);
    let a = textureLoad(uv_texture, vec2<i32>(p0.x, p0.y), 0).rg;
    let b = textureLoad(uv_texture, vec2<i32>(p1.x, p0.y), 0).rg;
    let c = textureLoad(uv_texture, vec2<i32>(p0.x, p1.y), 0).rg;
    let d = textureLoad(uv_texture, vec2<i32>(p1.x, p1.y), 0).rg;
    return mix(mix(a, b, t.x), mix(c, d, t.x), t.y);
}
