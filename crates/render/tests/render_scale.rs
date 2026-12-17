use std::sync::Arc;

use glass_bench_render::showcase::showcase;
use glass_bench_render::{Gpu, Renderer};

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn shot(r: &mut Renderer, scale: f32) -> (u32, u32, Vec<u8>) {
    r.render_scale = scale;
    let p = showcase(r, 640.0, 360.0);
    r.render(&p).unwrap();
    r.read_rgba().unwrap()
}

struct Idle(bool);

impl glass_bench_render::VideoLayer for Idle {
    fn draw(&self, _pass: &mut wgpu::RenderPass<'_>, _width: f32, _height: f32) {}
    fn active(&self) -> bool {
        self.0
    }
}

#[test]
fn an_attached_video_layer_with_no_picture_keeps_the_render_scale() {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    r.set_video(Some(Arc::new(Idle(false))));
    let (w, h, _) = shot(&mut r, 0.5);
    assert_eq!((w, h), (320, 180));
    assert_eq!(r.target_size(640.0, 360.0), (320, 180));
    r.set_video(Some(Arc::new(Idle(true))));
    let (w, h, _) = shot(&mut r, 0.5);
    assert_eq!((w, h), (640, 360));
    assert_eq!(r.target_size(640.0, 360.0), (640, 360));
}

#[test]
fn full_scale_is_unchanged_by_the_scale_setting() {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let (_, _, a) = shot(&mut r, 1.0);
    r.render_scale = 1.0;
    let (_, _, b) = shot(&mut r, 1.0);
    assert_eq!(fnv(&a), fnv(&b));
}

#[test]
fn half_scale_renders_a_half_size_target_that_matches_the_full_render_when_shrunk() {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let (fw, fh, full) = shot(&mut r, 1.0);
    let (hw, hh, half) = shot(&mut r, 0.5);
    assert_eq!((fw, fh), (640, 360));
    assert_eq!((hw, hh), (320, 180));
    let mut sum = 0.0f64;
    let mut n = 0.0f64;
    for y in 0..hh {
        for x in 0..hw {
            for c in 0..3 {
                let mut acc = 0.0f64;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let i = (((y * 2 + dy) * fw + x * 2 + dx) * 4 + c) as usize;
                        acc += full[i] as f64;
                    }
                }
                let j = ((y * hw + x) * 4 + c) as usize;
                sum += (acc / 4.0 - half[j] as f64).abs();
                n += 1.0;
            }
        }
    }
    let mae = sum / n;
    eprintln!("half scale mean abs error against a 2x2 box shrink of the full render: {mae:.2}");
    assert!(mae < 3.0, "{mae}");
    if let Ok(dir) = std::env::var("GB_SCALE_STILLS") {
        let dir = std::path::Path::new(&dir);
        std::fs::create_dir_all(dir).unwrap();
        glass_bench_render::image_out::write_png(&dir.join("full.png"), fw, fh, &full).unwrap();
        glass_bench_render::image_out::write_png(&dir.join("half.png"), hw, hh, &half).unwrap();
    }
}
