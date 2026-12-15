use glass_bench_paint::{Painter, Quality};
use glass_bench_soft::{PixelFormat, Soft};
use uefi_demo::dashboard::Dashboard;

#[inline(never)]
fn stage_build(d: &mut Dashboard, soft: &mut Soft) -> Painter {
    d.frame(&[], 1.0 / 60.0, soft)
}

#[inline(never)]
fn stage_render(soft: &mut Soft, p: &Painter) {
    soft.render(p);
}

#[inline(never)]
fn stage_pack(soft: &mut Soft, scratch: &mut Vec<u32>) -> Option<glass_bench_soft::PixelRect> {
    soft.pack_dirty(PixelFormat::Bgr, scratch)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let w: usize = args.next().and_then(|v| v.parse().ok()).unwrap_or(1280);
    let h: usize = args.next().and_then(|v| v.parse().ok()).unwrap_or(800);
    let frames: usize = args.next().and_then(|v| v.parse().ok()).unwrap_or(10);
    let mut soft = Soft::new(w, h, Quality::Low, uefi_demo::fonts());
    let mut d = Dashboard::new(w as f32, h as f32);
    d.info = format!("{w}x{h} direct");
    let mut scratch = Vec::new();
    let mut dirty_px = 0usize;
    if std::env::var_os("LARGE").is_some() {
        let p = stage_build(&mut d, &mut soft);
        for it in &p.items {
            if let glass_bench_paint::Item::Quad(q, _) = it
                && (q.rect[2] > 12.0 || q.rect[3] > 12.0)
            {
                println!(
                    "large kind {} rect {:?} radius {}",
                    q.misc[2], q.rect, q.misc[0]
                );
            }
        }
    }
    for i in 0..frames + 1 {
        let mut p = stage_build(&mut d, &mut soft);
        if let Some(only) = std::env::var_os("ONLY") {
            let only = only.to_string_lossy().to_string();
            p.items.retain(|it| match it {
                glass_bench_paint::Item::Quad(q, _) => {
                    let small = q.rect[2] <= 12.0 && q.rect[3] <= 12.0;
                    let full = q.rect[2] >= w as f32 && q.rect[3] >= h as f32;
                    match only.as_str() {
                        "small" => small,
                        "full" => full,
                        "mid" => !small && !full,
                        _ => false,
                    }
                }
                glass_bench_paint::Item::Text(_) => only == "text",
                _ => false,
            });
        }
        stage_render(&mut soft, &p);
        let r = stage_pack(&mut soft, &mut scratch);
        if i == 0 {
            let s = soft.stats;
            println!(
                "{w}x{h} items: quads {} (small {} covering {} px) texts {} quad_pixels {} glyphs {} rasterised_cold {} glyph_pixels {}",
                s.quads,
                s.small_quads,
                s.small_quad_pixels,
                s.texts,
                s.quad_pixels,
                s.glyphs,
                s.glyphs_rasterised,
                s.glyph_pixels
            );
        } else if let Some(r) = r {
            dirty_px += (r.w * r.h) as usize;
        }
    }
    println!(
        "steady dirty pixels per frame {} of {}",
        dirty_px / frames.max(1),
        w * h
    );
    let s = soft.stats;
    println!(
        "steady rasterised glyphs per frame {} quad_pixels {}",
        s.glyphs_rasterised, s.quad_pixels
    );
}
