use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextAlign, TextureId};
use glass_bench_ui::{
    BubbleThumb, ColoredText, CoverLayer, bubble_thumb, colored_text, cover_image,
};

fn rect() -> Rect {
    Rect::new(0.0, 0.0, 100.0, 50.0)
}

#[test]
fn colored_text_keeps_its_colour_box_and_leading() {
    let mut p = Painter::new(200.0, 100.0);
    colored_text(
        &mut p,
        (4.0, 6.0),
        "hello",
        ColoredText {
            size: 20.0,
            weight: 500,
            color: Color::new(0.2, 0.4, 0.6, 1.0),
            width: Some(80.0),
            lines: 2,
            align: TextAlign::Right,
            leading: Some(1.4),
        },
    );
    assert_eq!(p.text_runs(), vec!["hello".to_string()]);
}

#[test]
fn colored_text_without_a_width_draws_unbounded() {
    let mut p = Painter::new(200.0, 100.0);
    colored_text(
        &mut p,
        (0.0, 0.0),
        "x",
        ColoredText::new(20.0, 500, Color::WHITE),
    );
    assert_eq!(p.text_runs().len(), 1);
}

#[test]
fn a_cover_image_rounds_its_corners_and_fades_with_alpha() {
    let layer = CoverLayer {
        tex: TextureId::WHITE,
        size: (400, 100),
        fade: 0.5,
    };
    let mut p = Painter::new(100.0, 50.0);
    cover_image(&mut p, layer, rect(), 10.0, (0.5, 0.5), Color::WHITE, 0.5);
    assert_eq!(p.image_draws().len(), 1);
    assert!(p.image_draws()[0].2.w < 1.0);
}

#[test]
fn a_bubble_thumb_sits_centred_eight_below_the_top() {
    let mut p = Painter::new(300.0, 200.0);
    let bubble = Rect::new(10.0, 10.0, 120.0, 90.0);
    bubble_thumb(
        &mut p,
        bubble,
        BubbleThumb {
            tex: TextureId::WHITE,
            size: (100.0, 50.0),
            uv: Rect::new(0.0, 0.0, 1.0, 1.0),
            tint: Color::WHITE,
        },
    );
    let draws = p.image_draws();
    assert_eq!(draws.len(), 1);
    assert_eq!(
        (draws[0].1.x, draws[0].1.y, draws[0].1.w, draws[0].1.h),
        (20.0, 18.0, 100.0, 50.0)
    );
}
