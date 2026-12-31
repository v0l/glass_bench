use std::sync::Arc;

use glasswork_render::image_out::diff;
use glasswork_render::{Color, Gpu, Painter, Rect, Renderer, TextStyle};

const W: f32 = 480.0;
const H: f32 = 160.0;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn scene(scale: f32) -> Painter {
    let mut p = Painter::new(W, H);
    p.push_scale_about(20.0, 20.0, scale);
    p.text(
        20.0,
        20.0,
        "Harbour Lights 🎬",
        TextStyle::new(20.0, 600, Color::WHITE),
    );
    p.pop_transform();
    p
}

fn draw(r: &mut Renderer, scale: f32) -> Vec<u8> {
    r.render(&scene(scale)).unwrap();
    r.read_rgba().unwrap().2
}

fn fresh(scale: f32) -> Vec<u8> {
    draw(&mut renderer(), scale)
}

fn ink(px: &[u8]) -> (usize, usize, u64) {
    let lit = |i: &usize| px[i * 4] > 40;
    let w = W as usize;
    let xs = (0..px.len() / 4).filter(lit).map(|i| i % w);
    let sum = px.chunks(4).map(|p| p[0] as u64).sum();
    (xs.clone().min().unwrap(), xs.max().unwrap(), sum)
}

#[test]
fn text_that_stops_scaling_settles_to_the_picture_of_text_at_rest() {
    let mut r = renderer();
    for i in 0..8 {
        draw(&mut r, 1.0 + i as f32 * 0.013);
        assert_eq!(r.text_settling(), i >= 2, "frame {i}");
    }
    let end = 1.0 + 7.0 * 0.013;
    assert_eq!(r.frame_key(&scene(end)), None);
    let rest = draw(&mut r, end);
    assert!(!r.text_settling());
    assert!(r.frame_key(&scene(end)).is_some());
    assert_eq!(diff(&rest, &fresh(end), 0).max_channel, 0);
}

#[test]
fn moving_text_keeps_the_place_and_weight_of_exact_text() {
    let mut r = renderer();
    for i in 0..24 {
        let scale = 1.0 + i as f32 * 0.0137;
        let moving = draw(&mut r, scale);
        let exact = fresh(scale);
        let (a, b) = (ink(&moving), ink(&exact));
        assert!(a.0.abs_diff(b.0) <= 1, "{scale}: {a:?} {b:?}");
        assert!(a.1.abs_diff(b.1) <= 1, "{scale}: {a:?} {b:?}");
        let weight = a.2 as f64 / b.2 as f64;
        assert!((weight - 1.0).abs() < 0.04, "{scale}: {weight}");
    }
}

#[test]
fn a_moving_size_on_the_ladder_is_pixel_identical_to_exact_text() {
    let mut r = renderer();
    draw(&mut r, 1.8);
    draw(&mut r, 1.9);
    let moving = draw(&mut r, 2.0);
    assert!(r.text_settling());
    assert_eq!(diff(&moving, &fresh(2.0), 0).max_channel, 0);
}

fn behind_glass(scale: f32) -> Painter {
    let mut p = scene(scale);
    p.snapshot_backdrop();
    p.blurred_backdrop(Rect::new(10.0, 10.0, 300.0, 60.0), 8.0, 1.0);
    p
}

#[test]
fn glass_over_text_that_stopped_scaling_shows_the_text_at_rest() {
    let show = |r: &mut Renderer, scale: f32| {
        r.render(&behind_glass(scale)).unwrap();
        r.read_rgba().unwrap().2
    };
    let mut r = renderer();
    for i in 0..8 {
        show(&mut r, 1.0 + i as f32 * 0.013);
    }
    let end = 1.0 + 7.0 * 0.013;
    let rest = show(&mut r, end);
    let exact = show(&mut renderer(), end);
    assert_eq!(diff(&rest, &exact, 0).max_channel, 0);
}

#[test]
fn a_long_animation_that_outgrows_the_glyph_store_still_draws_and_settles() {
    let small = |scale: f32| {
        let mut p = Painter::new(64.0, 24.0);
        p.push_scale_about(0.0, 0.0, scale);
        p.text(2.0, 2.0, "Orbit", TextStyle::new(14.0, 600, Color::WHITE));
        p.pop_transform();
        p
    };
    let show = |r: &mut Renderer, scale: f32| {
        r.render(&small(scale)).unwrap();
        r.read_rgba().unwrap().2
    };
    let mut r = renderer();
    let mut end = 1.0;
    for i in 0..200 {
        end = 1.0 + i as f32 * 0.01;
        let px = show(&mut r, end);
        assert!(px.chunks(4).any(|p| p[0] > 40), "{end}");
    }
    let rest = show(&mut r, end);
    assert_eq!(diff(&rest, &show(&mut renderer(), end), 0).max_channel, 0);
}

#[test]
fn one_jump_in_scale_is_drawn_exactly() {
    let mut r = renderer();
    draw(&mut r, 1.0);
    let jumped = draw(&mut r, 1.137);
    assert!(!r.text_settling());
    assert_eq!(diff(&jumped, &fresh(1.137), 0).max_channel, 0);
}

#[test]
fn a_new_render_scale_is_not_motion() {
    let mut r = renderer();
    for (i, s) in [1.0, 0.9, 0.8, 0.7].into_iter().enumerate() {
        r.render_scale = s;
        draw(&mut r, 1.0);
        assert!(!r.text_settling(), "{i}");
    }
}
