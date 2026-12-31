#![cfg(target_os = "linux")]

use glasswork_render::Gpu;

const CHILD: &str = "GLASSWORK_OLD_GL_CHILD";

#[test]
fn a_gl_context_wgpu_cannot_bind_on_is_refused_with_the_cause() {
    if std::env::var_os(CHILD).is_some() {
        let mut desc = Gpu::instance_descriptor();
        desc.backends = wgpu::Backends::GL;
        let refused = Gpu::with_instance(wgpu::Instance::new(desc), None)
            .err()
            .expect("a GL 3.3 context that claims compute");
        let told = format!("{refused:#}");
        assert!(told.contains("needs OpenGL 4.2 or newer"), "{told}");
        assert!(told.contains("3.3"), "{told}");
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "a_gl_context_wgpu_cannot_bind_on_is_refused_with_the_cause",
            "--exact",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .env("LIBGL_ALWAYS_SOFTWARE", "1")
        .env("MESA_GL_VERSION_OVERRIDE", "3.3")
        .env("MESA_GLSL_VERSION_OVERRIDE", "330")
        .output()
        .expect("spawn child");
    let told = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{told}");
}
