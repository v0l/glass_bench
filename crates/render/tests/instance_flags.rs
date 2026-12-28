use glass_bench_render::Gpu;

#[test]
fn android_instance_never_embeds_wgsl_source_language_in_spirv() {
    let desc = Gpu::instance_descriptor_for(true);
    assert!(!desc.flags.contains(wgpu::InstanceFlags::DEBUG));
}

#[cfg(target_os = "linux")]
#[test]
fn gl_is_compiled_in_for_machines_with_no_vulkan_driver() {
    assert!(wgpu::Instance::enabled_backend_features().contains(wgpu::Backends::GL));
}

#[test]
fn desktop_instance_keeps_the_build_default_flags() {
    let desc = Gpu::instance_descriptor_for(false);
    assert_eq!(
        desc.flags,
        wgpu::InstanceDescriptor::new_without_display_handle().flags
    );
}
