use std::path::{Path, PathBuf};

const HANDLE_TYPES: [&str; 3] = ["texture_", "sampler", "sampler_comparison"];

fn shader_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            shader_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "wgsl") {
            out.push(path);
        }
    }
}

fn functions_taking_a_handle(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find("fn ") {
        let starts_a_word = at == 0 || !rest.as_bytes()[at - 1].is_ascii_alphanumeric();
        let after = &rest[at + 3..];
        let Some(open) = after.find('(') else { break };
        let Some(close) = after[open..].find(')') else {
            break;
        };
        let name = after[..open].trim();
        let params = &after[open + 1..open + close];
        rest = &after[open + close..];
        if !starts_a_word || name.is_empty() || name.contains(char::is_whitespace) {
            continue;
        }
        for param in params.split(',') {
            let Some((_, ty)) = param.split_once(':') else {
                continue;
            };
            let ty = ty.trim();
            if HANDLE_TYPES
                .iter()
                .any(|h| ty == *h || (h.ends_with('_') && ty.starts_with(h)))
            {
                found.push(format!("{name}({})", param.trim()));
            }
        }
    }
    found
}

#[test]
fn the_scan_finds_a_texture_or_sampler_parameter_and_ignores_plain_ones() {
    let bad = "fn pick(t: texture_2d<f32>, s: sampler, uv: vec2<f32>) -> vec4<f32> { return textureSample(t, s, uv); }";
    assert_eq!(
        functions_taking_a_handle(bad),
        vec!["pick(t: texture_2d<f32>)", "pick(s: sampler)"]
    );
    let good = "fn mix3(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> { return a + b; }\n@fragment fn fs(in: V) -> @location(0) vec4<f32> { return textureSample(y_texture, tex_sampler, in.uv); }";
    assert!(functions_taking_a_handle(good).is_empty());
}

#[test]
fn no_shader_passes_a_texture_or_sampler_into_a_function() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    shader_files(&root, &mut files);
    assert!(files.len() >= 9, "the shaders were not found: {files:?}");
    let mut found = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        for hit in functions_taking_a_handle(&text) {
            found.push(format!(
                "{}: {hit}",
                file.strip_prefix(&root).unwrap().display()
            ));
        }
    }
    assert!(
        found.is_empty(),
        "the Mali Vulkan shader compiler crashes (SIGSEGV in image_addr_is_yuv) on a texture passed as a function argument; read the global binding in the function instead:\n{}",
        found.join("\n")
    );
}
