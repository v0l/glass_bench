use std::sync::Arc;

use glass_bench_core::{Color, Rect};
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap()
}

fn spec(text: &str, plate: f32) -> CaptionSpec<'_> {
    CaptionSpec {
        text,
        size: 40.0,
        weight: 600,
        color: Color::WHITE,
        x: 100.0,
        w: 800.0,
        bottom: 900.0,
        lines: 3,
        plate,
    }
}

#[test]
fn a_caption_sits_on_its_bottom_line_with_a_plate_when_asked() {
    let skin = Skin::new(Theme::cinema());
    let mut r = renderer();
    let mut bare = Painter::new(1000.0, 1000.0);
    assert!(caption(&mut r, &mut bare, &skin, &spec("Hello there", 0.0)).is_none());
    let mut plated = Painter::new(1000.0, 1000.0);
    let plate = caption(&mut r, &mut plated, &skin, &spec("Hello there", 0.6)).unwrap();
    assert!(plate.bottom() <= 900.0 + 9.0);
    assert!(plate.x > 100.0 && plate.right() < 900.0);
    assert_eq!(plated.item_count(), bare.item_count() + 1);
    assert_eq!(plated.text_runs(), vec!["Hello there".to_string()]);
}

#[test]
fn an_empty_caption_draws_nothing() {
    let skin = Skin::new(Theme::cinema());
    let mut r = renderer();
    let mut p = Painter::new(1000.0, 1000.0);
    assert!(caption(&mut r, &mut p, &skin, &spec("", 0.6)).is_none());
    assert_eq!(p.item_count(), 0);
}

#[test]
fn a_longer_caption_grows_upward_from_the_same_bottom() {
    let skin = Skin::new(Theme::cinema());
    let mut r = renderer();
    let mut one = Painter::new(1000.0, 1000.0);
    let a = caption(&mut r, &mut one, &skin, &spec("Short", 0.6)).unwrap();
    let mut two = Painter::new(1000.0, 1000.0);
    let long =
        "A much longer line that needs to wrap onto a second row of the caption box ".repeat(2);
    let b = caption(&mut r, &mut two, &skin, &spec(&long, 0.6)).unwrap();
    assert!(b.h > a.h);
    assert!((b.bottom() - a.bottom()).abs() < 0.5);
    let _: Rect = b;
}
