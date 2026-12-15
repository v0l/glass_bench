use glass_bench_paint::Quality;
use glass_bench_render::image_out::write_png;
use glass_bench_soft::Soft;
use uefi_demo::dashboard::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let w: usize = args.next().and_then(|v| v.parse().ok()).unwrap_or(1280);
    let h: usize = args.next().and_then(|v| v.parse().ok()).unwrap_or(800);
    let out = args.next().unwrap_or("still.png".into());
    let route = args.next().unwrap_or("direct".into());
    let mut soft = Soft::new(w, h, Quality::Low, uefi_demo::fonts());
    let mut d = Dashboard::new(w as f32, h as f32);
    d.info = format!("{w}x{h} {route}");
    let mut p = d.frame(&[], 1.0 / 60.0, &mut soft);
    for _ in 0..8 {
        p = d.frame(&[], 1.0 / 60.0, &mut soft);
    }
    soft.render(&p);
    let runs = 30;
    let t = std::time::Instant::now();
    for _ in 0..runs {
        soft.render(&p);
    }
    let ms = t.elapsed().as_secs_f64() * 1000.0 / runs as f64;
    let mut out_px = vec![0u32; w * h];
    let t = std::time::Instant::now();
    soft.invalidate();
    soft.present(&mut out_px, w, glass_bench_soft::PixelFormat::Bgr);
    let pack_ms = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!(
        "host {w}x{h}: render {ms:.2} ms per frame, full pack {pack_ms:.2} ms, {} quads {} texts",
        soft.stats.quads, soft.stats.texts
    );
    write_png(std::path::Path::new(&out), w as u32, h as u32, soft.rgba()).unwrap();
    for (name, id) in [
        ("pause", PAUSE),
        ("reset", RESET),
        ("quit", QUIT),
        ("name", NAME),
        ("rate", RATE),
        ("line", LINE),
    ] {
        let (x, y) = d.control_center(id);
        println!("{name} {x:.0} {y:.0} {:?}", d.ui.responses.get(id).rect);
    }
}
