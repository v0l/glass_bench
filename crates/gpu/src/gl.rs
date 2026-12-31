#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MisboundGl {
    pub context: String,
}

impl std::fmt::Display for MisboundGl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "drawing with OpenGL needs OpenGL 4.2 or newer here: this context is {:?} and claims compute shaders, so wgpu binds shader resources wrongly (gfx-rs/wgpu issue 11427), use Vulkan instead",
            self.context
        )
    }
}

impl std::error::Error for MisboundGl {}

pub fn check_adapter(adapter: &wgpu::Adapter) -> Result<(), MisboundGl> {
    let info = adapter.get_info();
    let claims_compute = adapter
        .get_downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS);
    if info.backend == wgpu::Backend::Gl && claims_compute && lacks_bindings(&info.driver_info) {
        return Err(MisboundGl {
            context: info.driver_info,
        });
    }
    Ok(())
}

fn lacks_bindings(version: &str) -> bool {
    let number = version.split(' ').next().unwrap_or_default();
    let mut parts = number.split('.').map(str::parse::<u32>);
    match (parts.next(), parts.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) < (4, 2),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::lacks_bindings;

    #[test]
    fn only_desktop_contexts_older_than_4_2_lack_bindings() {
        for old in [
            "3.3.0 NVIDIA 595.112.13",
            "3.3 (Core Profile) Mesa 25.0.7",
            "4.1 Metal - 89",
        ] {
            assert!(lacks_bindings(old), "{old}");
        }
        for fine in [
            "4.2.0",
            "4.6.0 NVIDIA 595.112.13",
            "4.5 (Core Profile) Mesa 25.0.7",
            "OpenGL ES 3.1 Mesa 25.0.7",
            "OpenGL ES 3.2 NVIDIA 595.112.13",
            "WebGL 2.0",
            "",
        ] {
            assert!(!lacks_bindings(fine), "{fine}");
        }
    }
}
