use glass_bench_render::Gpu;

const CHILD: &str = "GLASS_BENCH_SOFTWARE_ICD_CHILD";

fn nvidia_installed() -> bool {
    ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d"]
        .iter()
        .any(|d| {
            std::fs::read_dir(d).is_ok_and(|e| {
                e.flatten()
                    .any(|f| f.file_name().to_string_lossy().contains("nvidia"))
            })
        })
}

#[test]
fn software_gpu_never_loads_nvidia_driver() {
    if std::env::var_os(CHILD).is_some() {
        Gpu::software().expect("software gpu");
        return;
    }
    if !nvidia_installed() {
        eprintln!("skipped: no NVIDIA ICD installed on this machine");
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "software_gpu_never_loads_nvidia_driver",
            "--exact",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .env("LD_DEBUG", "libs")
        .env_remove("VK_ICD_FILENAMES")
        .env_remove("VK_DRIVER_FILES")
        .env_remove("__EGL_VENDOR_LIBRARY_FILENAMES")
        .output()
        .expect("spawn child");
    assert!(out.status.success(), "child failed");
    let trace = String::from_utf8_lossy(&out.stderr);
    let hits: Vec<&str> = trace
        .lines()
        .filter(|l| l.contains("calling init") && l.to_lowercase().contains("nvidia"))
        .collect();
    assert!(hits.is_empty(), "nvidia driver loaded: {hits:?}");
}
