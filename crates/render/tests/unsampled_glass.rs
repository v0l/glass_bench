use std::sync::Arc;

use glass_bench_render::{Color, Gpu, Painter, Rect, Renderer};

fn scene(snapshot: bool, glass: bool) -> Painter {
    let mut p = Painter::new(64.0, 64.0);
    p.fill(
        Rect::new(0.0, 0.0, 64.0, 64.0),
        0.0,
        Color::new(0.2, 0.3, 0.6, 1.0),
    );
    if snapshot {
        p.snapshot_backdrop();
    }
    if glass {
        p.blurred_backdrop(Rect::new(8.0, 8.0, 48.0, 48.0), 4.0, 1.0);
    }
    p
}

fn pixels(r: &mut Renderer, p: &Painter) -> Vec<u8> {
    r.render(p).unwrap();
    r.read_rgba().unwrap().2
}

#[test]
fn glass_without_a_snapshot_leaves_what_is_under_it() {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let plain = pixels(&mut r, &scene(false, false));
    assert_eq!(pixels(&mut r, &scene(false, true)), plain);
    pixels(&mut r, &scene(true, true));
    assert_eq!(pixels(&mut r, &scene(false, true)), plain);
}
