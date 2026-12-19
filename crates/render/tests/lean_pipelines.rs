use std::sync::Arc;

use glass_bench_render::image_out::diff;
use glass_bench_render::showcase::{checker_texture, showcase};
use glass_bench_render::{Color, Gpu, Painter, Rect, Renderer};

const TOLERANCE: u8 = 2;
const BAD_FRACTION: f64 = 0.0005;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn both_ways(r: &mut Renderer, p: &Painter) -> (Vec<u8>, Vec<u8>) {
    r.lean_pipelines = true;
    r.render(p).unwrap();
    let lean = r.read_rgba().unwrap().2;
    r.lean_pipelines = false;
    r.render(p).unwrap();
    let full = r.read_rgba().unwrap().2;
    r.lean_pipelines = true;
    (lean, full)
}

fn home_like(r: &mut Renderer, w: f32, h: f32, shift: f32) -> Painter {
    let art = r.create_texture(64, 64, &checker_texture(64, 64));
    let ink = Color::hex(0x0b1016);
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, ink);
    p.push_clip(Rect::new(0.0, 0.0, w, h));
    p.image(
        art,
        Rect::new(-30.3, -14.7, w + 61.0, h + 29.0),
        0.0,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
    );
    p.pop_clip();
    p.gradient(
        Rect::new(0.0, 0.0, w * 0.6, h),
        0.0,
        ink.alpha(0.88),
        ink.alpha(0.0),
        0.0,
    );
    p.gradient(
        Rect::new(0.0, h * 0.4, w, h * 0.6),
        0.0,
        ink.alpha(0.0),
        ink.alpha(0.7),
        90.0,
    );
    p.fill(
        Rect::new(40.3 + shift, 50.6, 200.5, 90.2),
        0.0,
        Color::hex(0x3b82f6).alpha(0.8),
    );
    p.push_clip(Rect::new(300.5, 60.25, 150.0, 100.0));
    p.image(
        art,
        Rect::new(280.0, 40.0, 300.0, 200.0),
        0.0,
        Rect::new(0.1, 0.1, 0.8, 0.8),
        Color::WHITE.alpha(0.9),
    );
    p.pop_clip();
    p
}

#[test]
fn lean_and_full_pipelines_draw_the_same_picture() {
    let mut r = renderer();
    for scale in [1.0, 0.5] {
        r.render_scale = scale;
        for shift in [0.0, 0.37] {
            let p = home_like(&mut r, 640.0, 360.0, shift);
            let (lean, full) = both_ways(&mut r, &p);
            let d = diff(&lean, &full, TOLERANCE);
            assert!(
                d.bad_fraction <= BAD_FRACTION,
                "scale {scale} shift {shift}: {d:?}"
            );
        }
        let p = showcase(&mut r, 640.0, 360.0);
        let (lean, full) = both_ways(&mut r, &p);
        let d = diff(&lean, &full, TOLERANCE);
        assert!(d.bad_fraction <= BAD_FRACTION, "showcase at {scale}: {d:?}");
    }
}

#[test]
fn a_full_screen_backdrop_is_drawn_unblended_so_what_it_hides_costs_nothing() {
    let mut r = renderer();
    let p = home_like(&mut r, 640.0, 360.0, 0.0);
    r.render(&p).unwrap();
    assert_eq!(r.stats.hidden_quads, 1, "the base fill");
    assert_eq!(r.stats.opaque_quads, 1, "the backdrop image");
    assert_eq!(
        r.stats.lean_quads, 4,
        "two scrims, a chip and a clipped image"
    );
}

#[test]
fn a_quad_under_a_later_solid_cover_is_skipped_but_not_when_glass_samples_it() {
    let mut r = renderer();
    let full = Rect::new(0.0, 0.0, 320.0, 180.0);
    let mut p = Painter::new(320.0, 180.0);
    p.fill(
        Rect::new(20.0, 20.0, 80.0, 80.0),
        12.0,
        Color::hex(0xff0000),
    );
    p.fill(full, 0.0, Color::hex(0x101820));
    p.fill(
        Rect::new(40.0, 40.0, 80.0, 80.0),
        12.0,
        Color::hex(0x00ff00),
    );
    r.render(&p).unwrap();
    assert_eq!(r.stats.hidden_quads, 1);
    assert_eq!(r.stats.quads, 2);

    let mut g = Painter::new(320.0, 180.0);
    g.fill(
        Rect::new(20.0, 20.0, 80.0, 80.0),
        12.0,
        Color::hex(0xff0000),
    );
    g.snapshot_backdrop();
    g.fill(full, 0.0, Color::hex(0x101820));
    g.blurred_backdrop(Rect::new(10.0, 10.0, 200.0, 120.0), 8.0, 1.0);
    r.render(&g).unwrap();
    assert_eq!(r.stats.hidden_quads, 0, "the snapshot needs the red card");
}

type PaintCase = (&'static str, Box<dyn Fn(&mut Painter)>, usize);

#[test]
fn only_solid_square_quads_on_the_pixel_grid_skip_blending() {
    let mut r = renderer();
    let clear = r.create_texture(2, 2, &[255, 255, 255, 128].repeat(4));
    let full = Rect::new(0.0, 0.0, 320.0, 180.0);
    let uv = Rect::new(0.0, 0.0, 1.0, 1.0);
    let cases: [PaintCase; 6] = [
        (
            "solid",
            Box::new(move |p| p.fill(full, 0.0, Color::BLACK)),
            1,
        ),
        (
            "see through",
            Box::new(move |p| p.fill(full, 0.0, Color::BLACK.alpha(0.5))),
            0,
        ),
        (
            "rounded",
            Box::new(move |p| p.fill(full, 8.0, Color::BLACK)),
            0,
        ),
        (
            "off the grid",
            Box::new(|p| p.fill(Rect::new(10.5, 10.0, 50.0, 50.0), 0.0, Color::BLACK)),
            0,
        ),
        (
            "texture with alpha",
            Box::new(move |p| p.image(clear, full, 0.0, uv, Color::WHITE)),
            0,
        ),
        (
            "fading gradient",
            Box::new(move |p| p.gradient(full, 0.0, Color::BLACK, Color::BLACK.alpha(0.0), 90.0)),
            0,
        ),
    ];
    for (name, paint, opaque) in cases {
        let mut p = Painter::new(320.0, 180.0);
        paint(&mut p);
        r.render(&p).unwrap();
        assert_eq!(r.stats.opaque_quads, opaque, "{name}");
    }
}
