use std::hint::black_box;
use std::time::Instant;

use glass_bench::render::TextureUpload;
use glass_bench::{Color, Painter, Rect, TextureId};
use glass_bench_svg::{SvgCache, SvgColor, SvgFit, SvgImage, SvgPaint, SvgSlot};

const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M12 21C5 15 2 11.5 2 8.2 2 5.4 4.2 3.5 6.7 3.5c1.9 0 3.7 1 5.3 3 1.6-2 3.4-3 5.3-3C19.8 3.5 22 5.4 22 8.2 22 11.5 19 15 12 21z"/></svg>"##;
const QUADS: usize = 50;

struct Sink(u32);

impl TextureUpload for Sink {
    fn create_texture(&mut self, _: u32, _: u32, _: &[u8]) -> TextureId {
        self.0 += 1;
        TextureId(self.0)
    }
    fn remove_texture(&mut self, _: TextureId) {}
    fn max_texture_side(&self) -> u32 {
        u32::MAX
    }
}

fn cell(i: usize) -> Rect {
    Rect::new((i % 10) as f32 * 30.0, (i / 10) as f32 * 30.0, 24.0, 24.0)
}

#[inline(never)]
fn cpu_frame_svg(up: &mut Sink, cache: &mut SvgCache, svg: &SvgImage) -> usize {
    let mut p = Painter::new(400.0, 200.0);
    cache.begin_frame();
    for i in 0..QUADS {
        p.svg(up, cache, svg, cell(i), SvgFit::Contain, Color::WHITE)
            .unwrap();
    }
    p.item_count()
}

#[inline(never)]
fn cpu_frame_slot(up: &mut Sink, cache: &mut SvgCache, slots: &mut [SvgSlot]) -> usize {
    let mut p = Painter::new(400.0, 200.0);
    cache.begin_frame();
    for (i, slot) in slots.iter_mut().enumerate() {
        p.svg_slot(slot, up, cache, cell(i), SvgFit::Contain, Color::WHITE)
            .unwrap();
    }
    p.item_count()
}

#[inline(never)]
fn cpu_frame_image(tex: TextureId) -> usize {
    let mut p = Painter::new(400.0, 200.0);
    for i in 0..QUADS {
        p.image(
            tex,
            cell(i),
            0.0,
            Rect::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
        );
    }
    p.item_count()
}

fn main() {
    let frames: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(1);
    let svg = SvgImage::parse(ICON.as_bytes(), SvgColor::Mono).unwrap();
    let mut up = Sink(0);
    let mut cache = SvgCache::new(usize::MAX);
    let tex = TextureId(77);
    black_box(cpu_frame_svg(&mut up, &mut cache, &svg));
    let mode = std::env::args().nth(2).unwrap_or_default();
    match mode.as_str() {
        "svg" => {
            for _ in 0..frames {
                black_box(cpu_frame_svg(&mut up, &mut cache, &svg));
            }
        }
        "slot" => {
            let mut slots: Vec<SvgSlot> = (0..QUADS)
                .map(|_| cache.slot(&mut up, &svg, 24, 24).unwrap())
                .collect();
            for _ in 0..frames {
                black_box(cpu_frame_slot(&mut up, &mut cache, &mut slots));
            }
        }
        "image" => {
            for _ in 0..frames {
                black_box(cpu_frame_image(tex));
            }
        }
        _ => {
            for px in [24u32, 48, 96] {
                let runs = 200;
                let t = Instant::now();
                for _ in 0..runs {
                    black_box(svg.rasterise(px, px).unwrap());
                }
                println!(
                    "raster {px}x{px}: {:.1} us",
                    t.elapsed().as_secs_f64() * 1e6 / runs as f64
                );
            }
        }
    }
}
