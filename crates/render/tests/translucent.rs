use std::sync::Arc;

use glass_bench_render::{Color, Gpu, Painter, Rect, Renderer};

const W: u32 = 200;
const H: u32 = 120;

fn renderer(translucent: bool) -> Renderer {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    r.set_translucent(translucent);
    r
}

fn painter() -> Painter {
    Painter::new(W as f32, H as f32)
}

fn screen() -> Rect {
    Rect::new(0.0, 0.0, W as f32, H as f32)
}

fn pixel(r: &mut Renderer, p: &Painter, x: u32, y: u32) -> [u8; 4] {
    r.render(p).unwrap();
    let (w, h, rgba) = r.read_rgba().unwrap();
    let at = ((y * h / H) * w + x * w / W) as usize * 4;
    rgba[at..at + 4].try_into().unwrap()
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2)
}

fn rounded_card() -> Painter {
    let mut p = painter();
    p.fill(screen(), 40.0, Color::new(0.0, 1.0, 0.0, 1.0));
    p
}

fn half_red() -> Painter {
    let mut p = painter();
    p.fill(screen(), 0.0, Color::new(1.0, 0.0, 0.0, 0.5));
    p
}

#[test]
fn an_opaque_renderer_shows_black_where_nothing_is_painted() {
    let mut r = renderer(false);
    assert_eq!(pixel(&mut r, &painter(), 10, 10), [0, 0, 0, 255]);
    assert_eq!(pixel(&mut r, &rounded_card(), 1, 1), [0, 0, 0, 255]);
    assert_eq!(pixel(&mut r, &half_red(), 100, 60)[3], 255);
}

#[test]
fn a_translucent_renderer_leaves_the_unpainted_and_the_round_corners_clear() {
    for (msaa, scale) in [(None, 1.0), (Some(4), 1.0), (None, 0.5)] {
        let mut r = renderer(true);
        r.msaa_override = msaa;
        r.render_scale = scale;
        assert_eq!(pixel(&mut r, &painter(), 10, 10), [0, 0, 0, 0]);
        assert_eq!(pixel(&mut r, &rounded_card(), 2, 2), [0, 0, 0, 0]);
        let middle = pixel(&mut r, &rounded_card(), 100, 60);
        assert!(
            near(middle, [0, 255, 0, 255]),
            "{msaa:?} {scale} {middle:?}"
        );
    }
}

#[test]
fn translucent_colour_comes_out_premultiplied() {
    let got = pixel(&mut renderer(true), &half_red(), 100, 60);
    assert!(near(got, [128, 0, 0, 128]), "{got:?}");
}

#[test]
fn glass_over_a_translucent_backdrop_keeps_its_colour() {
    let mut p = half_red();
    p.snapshot_backdrop();
    p.blurred_backdrop(Rect::new(50.0, 30.0, 100.0, 60.0), 0.0, 1.0);
    let got = pixel(&mut renderer(true), &p, 100, 60);
    assert!(got[3] > 160, "the glass was not drawn: {got:?}");
    assert!(got[0].abs_diff(got[3]) <= 3, "the glass darkened: {got:?}");
}

#[test]
fn the_frame_key_changes_with_translucency() {
    let p = half_red();
    assert_ne!(renderer(false).frame_key(&p), renderer(true).frame_key(&p));
}
