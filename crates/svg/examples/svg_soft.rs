use glass_bench_paint::{Color, Painter, Quality, Rect};
use glass_bench_soft::{Fonts, Soft};
use glass_bench_svg::{SvgCache, SvgColor, SvgFit, SvgImage, SvgPaint};

const HEART: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M12 21C5 15 2 11.5 2 8.2 2 5.4 4.2 3.5 6.7 3.5c1.9 0 3.7 1 5.3 3 1.6-2 3.4-3 5.3-3C19.8 3.5 22 5.4 22 8.2 22 11.5 19 15 12 21z"/></svg>"##;

fn main() {
    let svg = SvgImage::parse(HEART.as_bytes(), SvgColor::Mono).unwrap();
    let mut soft = Soft::new(96, 96, Quality::High, Fonts::new());
    let mut cache = SvgCache::new(1 << 20);
    let mut p = Painter::new(96.0, 96.0);
    p.svg(
        &mut soft,
        &mut cache,
        &svg,
        Rect::new(8.0, 8.0, 80.0, 80.0),
        SvgFit::Contain,
        Color::hex(0xff3366),
    )
    .unwrap();
    soft.render(&p);
    let lit = soft
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] > 128)
        .count();
    println!(
        "{} texture bytes cached, {lit} lit pixels",
        cache.stats().bytes
    );
    cache.release(&mut soft);
}
