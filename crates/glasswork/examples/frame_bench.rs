#![allow(unsafe_code)]

mod common_scenes {
    include!("common/bench_scenes.rs");
}
mod counting {
    include!("common/counting.rs");
}

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Instant;

use counting::{Counting, Series, allocs};
use glasswork::render::image_out::write_png;
use glasswork::render::request_gpu_timestamps;
use glasswork::{Gpu, Quality, Renderer, Skin, Theme};

#[global_allocator]
static A: Counting = Counting;

#[cfg(unix)]
fn thread_cpu_ms() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    ts.tv_sec as f64 * 1000.0 + ts.tv_nsec as f64 / 1.0e6
}

#[cfg(not(unix))]
fn thread_cpu_ms() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter()
        .position(|x| x == name)
        .and_then(|i| a.get(i + 1).cloned())
}

fn has(name: &str) -> bool {
    std::env::args().any(|x| x == name)
}

fn list(name: &str, default: &[&str]) -> Vec<String> {
    match arg(name) {
        Some(s) => s.split(',').map(|x| x.to_string()).collect(),
        None => default.iter().map(|x| x.to_string()).collect(),
    }
}

fn tier(name: &str) -> Quality {
    match name {
        "low" => Quality::Low,
        "medium" => Quality::Medium,
        _ => Quality::High,
    }
}

struct Row {
    key: String,
    build_cpu: Series,
    render_cpu: Series,
    wall: Series,
    gpu: Series,
    gpu_passes: Vec<(&'static str, f64)>,
    counts: Vec<(&'static str, u64)>,
}

#[allow(clippy::too_many_arguments)]
fn measure(
    r: &mut Renderer,
    assets: &common_scenes::Assets,
    scene: &str,
    size: (u32, u32),
    q: Quality,
    glass: bool,
    frames: usize,
    warm: usize,
) -> Row {
    r.quality = q;
    let mut prof = q.profile();
    prof.blur = prof.blur && glass;
    r.profile_override = Some(prof);
    let skin = Skin::new(Theme::cinema());
    let (w, h) = (size.0 as f32, size.1 as f32);
    let mut row = Row {
        key: format!(
            "{scene} {}x{} {:?} glass={}",
            size.0,
            size.1,
            q,
            if glass { "on" } else { "off" }
        )
        .to_lowercase(),
        build_cpu: Series::default(),
        render_cpu: Series::default(),
        wall: Series::default(),
        gpu: Series::default(),
        gpu_passes: Vec::new(),
        counts: Vec::new(),
    };
    r.set_pass_profiling(false);
    let mut last_stats = r.stats;
    let mut build_allocs = 0;
    let mut render_allocs = 0;
    let mut items = 0;
    let mut cold = r.stats;
    for i in 0..warm + frames {
        let a0 = allocs();
        let c0 = thread_cpu_ms();
        let p = common_scenes::build(scene, r, assets, &skin, w, h, i as u32);
        let c1 = thread_cpu_ms();
        let a1 = allocs();
        let t0 = Instant::now();
        r.render(&p).unwrap();
        let c2 = thread_cpu_ms();
        let a2 = allocs();
        r.gpu.device.poll(wgpu::PollType::wait_indefinitely()).ok();
        let wall = t0.elapsed().as_secs_f64() * 1000.0;
        if i == 0 {
            cold = r.stats;
        }
        if i >= warm {
            row.build_cpu.push(c1 - c0);
            row.render_cpu.push(c2 - c1);
            row.wall.push(wall);
            last_stats = r.stats;
            build_allocs = a1 - a0;
            render_allocs = a2 - a1;
            items = p.item_count();
        }
    }
    r.set_pass_profiling(!has("--no-gpu"));
    if r.pass_profiling() {
        let mut sums: Vec<(&'static str, f64)> = Vec::new();
        for i in 0..warm + frames {
            let p = common_scenes::build(scene, r, assets, &skin, w, h, i as u32);
            r.render(&p).unwrap();
            if i < warm {
                continue;
            }
            let mut total = 0.0;
            for pt in &r.pass_times {
                total += pt.ms as f64;
                match sums.iter_mut().find(|s| s.0 == pt.label) {
                    Some(s) => s.1 += pt.ms as f64,
                    None => sums.push((pt.label, pt.ms as f64)),
                }
            }
            row.gpu.push(total);
        }
        for s in &mut sums {
            s.1 /= frames as f64;
        }
        row.gpu_passes = sums;
    }
    r.set_pass_profiling(false);
    let s = last_stats;
    row.counts = vec![
        ("items", items as u64),
        ("draws", s.draws as u64),
        ("instances", s.quads as u64),
        ("texts", s.texts as u64),
        ("passes", s.passes as u64),
        ("blur_passes", s.blur_passes as u64),
        ("cold_passes", cold.passes as u64),
        ("cold_target_bytes", cold.target_bytes_written),
        ("cold_sampled_bytes", cold.texture_bytes_sampled),
        ("pipeline_sets", s.pipeline_sets as u64),
        ("bind_group_sets", s.bind_group_sets as u64),
        ("bytes_uploaded", s.bytes_uploaded as u64),
        ("buffers_created", s.buffers_created as u64),
        ("bind_groups_created", s.bind_groups_created as u64),
        ("textures_created", s.textures_created as u64),
        ("quad_pixels", s.quad_pixels),
        ("px_fill", (s.kind_mpx[0] * 1.0e6) as u64),
        ("px_shadow", (s.kind_mpx[1] * 1.0e6) as u64),
        ("px_ring", (s.kind_mpx[2] * 1.0e6) as u64),
        ("px_image", (s.kind_mpx[3] * 1.0e6) as u64),
        ("px_shine", (s.kind_mpx[4] * 1.0e6) as u64),
        ("px_radial", (s.kind_mpx[5] * 1.0e6) as u64),
        ("px_line", (s.kind_mpx[6] * 1.0e6) as u64),
        ("overdraw_milli", (s.overdraw * 1000.0).round() as u64),
        ("target_bytes", s.target_bytes_written),
        ("sampled_bytes", s.texture_bytes_sampled),
        ("build_allocs", build_allocs),
        ("render_allocs", render_allocs),
    ];
    row
}

fn report(row: &Row, adapter: &str) -> String {
    let mut out = String::new();
    let cpu = row.build_cpu.pct(0.5) + row.render_cpu.pct(0.5);
    let gpu = row.gpu.pct(0.5);
    let total = cpu + gpu;
    let _ = writeln!(out, "## {} [{}]", row.key, adapter);
    for (label, s) in [
        ("build_cpu_ms", &row.build_cpu),
        ("render_cpu_ms", &row.render_cpu),
        ("wall_ms", &row.wall),
        ("gpu_ms", &row.gpu),
    ] {
        let _ = writeln!(
            out,
            "  {label:<14} p50 {:.3} p95 {:.3} p99 {:.3} max {:.3}",
            s.pct(0.5),
            s.pct(0.95),
            s.pct(0.99),
            s.max()
        );
    }
    let _ = writeln!(
        out,
        "  total_ms {total:.3} fps_equiv {:.0} share_of_2ms {:.0}%",
        1000.0 / total.max(1e-6),
        total / 2.0 * 100.0
    );
    let mut counts = String::new();
    for (k, v) in &row.counts {
        let _ = write!(counts, " {k}={v}");
    }
    let _ = writeln!(out, "  counts{counts}");
    let mut passes = String::new();
    for (k, v) in &row.gpu_passes {
        let _ = write!(passes, " {k}={v:.3}");
    }
    let _ = writeln!(out, "  gpu_passes{passes}");
    out
}

fn baseline_lines(rows: &[Row]) -> String {
    let mut out = String::new();
    for r in rows {
        let _ = write!(out, "{}", r.key);
        for (k, v) in &r.counts {
            let _ = write!(out, " {k}={v}");
        }
        let _ = writeln!(out, " render_cpu_ms={:.4}", r.render_cpu.pct(0.5));
    }
    out
}

fn parse_baseline(text: &str) -> Vec<(String, Vec<(String, f64)>)> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut key = Vec::new();
            let mut vals = Vec::new();
            for tok in l.split_whitespace() {
                match tok.split_once('=') {
                    Some((k, v)) if k != "glass" => vals.push((k.to_string(), v.parse().unwrap())),
                    _ => key.push(tok),
                }
            }
            (key.join(" "), vals)
        })
        .collect()
}

const CHECK_SCENES: [&str; 7] = common_scenes::SCENES;

#[inline(never)]
fn cpu_frame(
    r: &mut Renderer,
    assets: &common_scenes::Assets,
    scene: &str,
    skin: &Skin,
    w: f32,
    h: f32,
    i: u32,
) {
    let p = common_scenes::build(scene, r, assets, skin, w, h, i);
    r.render(&p).unwrap();
}

fn main() {
    if let Some(dir) = arg("--stills") {
        stills(&dir);
        return;
    }
    if has("--cpu-only") {
        cpu_only();
        return;
    }
    fn_main();
}

fn make_gpu() -> Gpu {
    if has("--cpu-only") || has("--noop") {
        Gpu::noop().unwrap()
    } else {
        Gpu::headless().unwrap()
    }
}

fn stills(dir: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let last: u32 = arg("--frames").map_or(30, |v| v.parse().unwrap());
    let skin = Skin::new(Theme::cinema());
    let gpu = Arc::new(Gpu::software().unwrap());
    for scene in list("--scenes", &["anim_cards"]) {
        for size in list("--sizes", &["1280x720", "1920x1080", "390x844", "412x900"]) {
            let (w, h) = size.split_once('x').unwrap();
            let (w, h): (f32, f32) = (w.parse().unwrap(), h.parse().unwrap());
            let mut r = Renderer::new(gpu.clone()).unwrap();
            let assets = common_scenes::Assets::new(&mut r);
            for i in 0..last {
                cpu_frame(&mut r, &assets, &scene, &skin, w, h, i);
            }
            for name in ["moving", "rest"] {
                let p = common_scenes::build(&scene, &mut r, &assets, &skin, w, h, last);
                r.render(&p).unwrap();
                let (pw, ph, px) = r.read_rgba().unwrap();
                let path = format!("{dir}/{scene}_{size}_{name}.png");
                write_png(std::path::Path::new(&path), pw, ph, &px).unwrap();
                println!("{path} text settling {}", r.text_settling());
            }
        }
    }
}

fn cpu_only() {
    let scene = arg("--scenes").unwrap();
    let size = arg("--sizes").unwrap();
    let (sw, sh) = size.split_once('x').unwrap();
    let q = tier(&arg("--tiers").unwrap());
    let n: u32 = arg("--frames").unwrap().parse().unwrap();
    let gpu = Arc::new(make_gpu());
    let mut r = Renderer::new(gpu).unwrap();
    let assets = common_scenes::Assets::new(&mut r);
    r.quality = q;
    let mut prof = q.profile();
    prof.blur = prof.blur && arg("--glass").is_none_or(|g| g == "on");
    r.profile_override = Some(prof);
    let skin = Skin::new(Theme::cinema());
    let (w, h): (f32, f32) = (sw.parse().unwrap(), sh.parse().unwrap());
    for i in 0..n {
        cpu_frame(&mut r, &assets, &scene, &skin, w, h, i);
    }
}

fn fn_main() {
    let check = has("--check");
    let write_baseline = arg("--write-baseline");
    request_gpu_timestamps(true);
    let gpu = Arc::new(make_gpu());
    let info = gpu.adapter.get_info();
    let adapter = format!("{} {:?}", info.name, info.backend);
    println!("adapter {adapter}");
    let mut r = Renderer::new(gpu).unwrap();
    let assets = common_scenes::Assets::new(&mut r);

    let (scenes, sizes, tiers, glasses, frames, warm): (
        Vec<String>,
        Vec<String>,
        Vec<String>,
        Vec<String>,
        usize,
        usize,
    ) = if check || write_baseline.is_some() {
        (
            CHECK_SCENES.iter().map(|s| s.to_string()).collect(),
            vec!["1280x720".into()],
            vec!["low".into(), "high".into()],
            vec!["on".into(), "off".into()],
            arg("--frames").map_or(30, |v| v.parse().unwrap()),
            5,
        )
    } else {
        (
            list("--scenes", &CHECK_SCENES),
            list("--sizes", &["1280x720", "1920x1080", "3840x2160"]),
            list("--tiers", &["low", "medium", "high"]),
            list("--glass", &["on", "off"]),
            arg("--frames").map_or(120, |v| v.parse().unwrap()),
            arg("--warm").map_or(10, |v| v.parse().unwrap()),
        )
    };

    let mut rows = Vec::new();
    for scene in &scenes {
        for size in &sizes {
            let (sw, sh) = size.split_once('x').unwrap();
            let size = (sw.parse().unwrap(), sh.parse().unwrap());
            for t in &tiers {
                for g in &glasses {
                    let row = measure(
                        &mut r,
                        &assets,
                        scene,
                        size,
                        tier(t),
                        g == "on",
                        frames,
                        warm,
                    );
                    if !check && write_baseline.is_none() {
                        print!("{}", report(&row, &adapter));
                    }
                    rows.push(row);
                }
            }
        }
    }

    if let Some(path) = write_baseline {
        std::fs::write(&path, baseline_lines(&rows)).unwrap();
        println!("wrote {path}");
        return;
    }
    if check {
        let path = arg("--baseline").unwrap_or("scripts/frame-baseline.txt".into());
        let spread: f64 = arg("--spread").map_or(0.0, |v| v.parse().unwrap());
        let base = parse_baseline(&std::fs::read_to_string(&path).expect("baseline file"));
        let mut failed = 0;
        for row in &rows {
            let Some((_, vals)) = base.iter().find(|(k, _)| *k == row.key) else {
                println!("FAIL {} missing from baseline", row.key);
                failed += 1;
                continue;
            };
            for (k, now) in &row.counts {
                let Some((_, was)) = vals.iter().find(|(n, _)| n == k) else {
                    continue;
                };
                if *now as f64 > *was {
                    println!("FAIL {} {k} {now} > baseline {was}", row.key);
                    failed += 1;
                }
            }
            if let Some((_, was)) = vals.iter().find(|(n, _)| n == "render_cpu_ms") {
                let now = row.render_cpu.pct(0.5);
                if spread > 0.0 && now > was * (1.0 + spread) {
                    println!(
                        "FAIL {} render_cpu_ms {now:.4} > baseline {was:.4} + {:.0}%",
                        row.key,
                        spread * 100.0
                    );
                    failed += 1;
                }
            }
        }
        if failed > 0 {
            println!("{failed} regressions");
            std::process::exit(1);
        }
        println!("frame check ok: {} configs", rows.len());
    }
}
