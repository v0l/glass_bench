use std::sync::Arc;
use std::time::Instant;

use glass_bench_render::showcase::showcase;
use glass_bench_render::{Gpu, Renderer, request_gpu_timestamps};

fn arg(name: &str, default: &str) -> String {
    let a: Vec<String> = std::env::args().collect();
    a.iter()
        .position(|x| x == name)
        .and_then(|i| a.get(i + 1).cloned())
        .unwrap_or_else(|| default.to_string())
}

fn main() {
    let w: f32 = arg("--width", "1920").parse().unwrap();
    let h: f32 = arg("--height", "1080").parse().unwrap();
    let scale: f32 = arg("--scale", "1.0").parse().unwrap();
    let frames: usize = arg("--frames", "300").parse().unwrap();
    request_gpu_timestamps(true);
    let gpu = Arc::new(Gpu::headless().unwrap());
    println!(
        "adapter {} ({:?})",
        gpu.adapter_name(),
        gpu.adapter.get_info().backend
    );
    let mut r = Renderer::new(gpu.clone()).unwrap();
    r.set_pass_profiling(true);
    r.render_scale = scale;
    let mut sums: Vec<(&'static str, f64)> = Vec::new();
    let mut totals = Vec::new();
    for i in 0..frames + 20 {
        let p = showcase(&mut r, w, h);
        let t = Instant::now();
        r.render(&p).unwrap();
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).ok();
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if i < 20 {
            continue;
        }
        totals.push(ms);
        for pt in &r.pass_times {
            match sums.iter_mut().find(|s| s.0 == pt.label) {
                Some(s) => s.1 += pt.ms as f64,
                None => sums.push((pt.label, pt.ms as f64)),
            }
        }
    }
    totals.sort_by(|a, b| a.total_cmp(b));
    println!(
        "{}x{} scale {} frames {} wall p50 {:.3} ms p95 {:.3} ms",
        w,
        h,
        scale,
        frames,
        totals[totals.len() / 2],
        totals[totals.len() * 95 / 100]
    );
    let mut all = 0.0;
    for (n, s) in &sums {
        let ms = s / frames as f64;
        all += ms;
        println!("  {n:<20} {ms:>8.3} ms");
    }
    println!("  {:<20} {all:>8.3} ms", "all passes");
}
