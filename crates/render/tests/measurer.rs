use std::sync::Arc;

use glass_bench_render::{Gpu, Renderer, TextMeasurer, TextStyle};

fn width_through_the_trait(m: &mut dyn TextMeasurer, text: &str) -> f32 {
    let style = TextStyle::new(24.0, 400, glass_bench_render::Color::WHITE)
        .width(1000.0)
        .lines(1);
    m.measure_text(text, &style).width
}

#[test]
fn the_renderer_measures_text_through_the_exported_measurer_trait() {
    let mut r = Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap();
    let short = width_through_the_trait(&mut r, "ab");
    let long = width_through_the_trait(&mut r, "abcdefgh");
    assert!(short > 0.0);
    assert!(long > short * 2.0);
}
