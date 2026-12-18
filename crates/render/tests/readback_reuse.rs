use std::sync::Arc;
use std::time::Instant;

use glass_bench_render::showcase::showcase;
use glass_bench_render::{Gpu, Renderer};

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

#[test]
fn rendering_into_a_caller_buffer_matches_read_rgba_and_unpads_odd_widths() {
    let mut r = renderer();
    let p = showcase(&mut r, 301.0, 97.0);
    r.render(&p).unwrap();
    let (w, h, expected) = r.read_rgba().unwrap();
    assert_eq!(expected.len(), (w * h * 4) as usize);
    let mut out = Vec::new();
    let (w2, h2) = r.render_rgba_into(&p, &mut out).unwrap();
    assert_eq!((w, h), (w2, h2));
    assert_eq!(out, expected);
}

#[test]
fn a_frame_loop_reuses_the_readback_buffer_and_the_callers_pixels() {
    let mut r = renderer();
    let p = showcase(&mut r, 320.0, 180.0);
    let mut out = Vec::new();
    r.render_rgba_into(&p, &mut out).unwrap();
    let creations = r.readback_buffer_creations();
    let ptr = out.as_ptr();
    let cap = out.capacity();
    let start = Instant::now();
    let frames = 30;
    for _ in 0..frames {
        r.render_rgba_into(&p, &mut out).unwrap();
    }
    eprintln!(
        "{frames} frames, {:.2} ms each",
        start.elapsed().as_secs_f64() * 1000.0 / frames as f64
    );
    assert_eq!(r.readback_buffer_creations(), creations);
    assert_eq!(out.as_ptr(), ptr);
    assert_eq!(out.capacity(), cap);
}

#[test]
fn resizing_makes_one_new_readback_buffer_then_reuses_it() {
    let mut r = renderer();
    let mut out = Vec::new();
    let a = showcase(&mut r, 320.0, 180.0);
    r.render_rgba_into(&a, &mut out).unwrap();
    let before = r.readback_buffer_creations();
    let b = showcase(&mut r, 400.0, 200.0);
    r.render_rgba_into(&b, &mut out).unwrap();
    r.render_rgba_into(&b, &mut out).unwrap();
    assert_eq!(r.readback_buffer_creations(), before + 1);
}
