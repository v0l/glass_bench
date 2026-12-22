use std::sync::Arc;

use glass_bench_core::{Color, Rect};
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::{Icon, icon};

const BLOB: &str = "M0 0H10V6H0Z";

fn lit(which: Icon, size: f32, color: Color) -> Vec<[u8; 4]> {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let mut p = Painter::new(size * 2.0, size * 2.0);
    p.fill(
        Rect::new(0.0, 0.0, size * 2.0, size * 2.0),
        0.0,
        Color::BLACK,
    );
    icon(
        &mut p,
        Rect::new(size * 0.5, size * 0.5, size, size),
        which,
        "",
        700,
        color,
    );
    r.render(&p).unwrap();
    let (_, _, px) = r.read_rgba().unwrap();
    px.as_chunks::<4>()
        .0
        .iter()
        .copied()
        .filter(|c| c[0] > 40 || c[1] > 40 || c[2] > 40)
        .collect()
}

#[test]
fn a_custom_icon_draws_tinted_pixels_at_every_size() {
    let which = Icon::custom("test_blob", BLOB, 10.0, 6.0).unwrap();
    for size in [24.0, 48.0, 96.0] {
        let red = lit(which, size, Color::new(1.0, 0.0, 0.0, 1.0));
        assert!(
            red.len() as f32 > size * size * 0.1,
            "{size}: {}",
            red.len()
        );
        assert!(red.iter().all(|c| c[0] > 40 && c[1] < 20 && c[2] < 20));
        let green = lit(which, size, Color::new(0.0, 1.0, 0.0, 1.0));
        assert!(green.iter().all(|c| c[1] > 40 && c[0] < 20 && c[2] < 20));
    }
}

#[test]
fn a_custom_icon_is_found_by_name_and_bad_paths_are_refused() {
    let which = Icon::custom("test_named", BLOB, 10.0, 6.0).unwrap();
    assert_eq!(Icon::named("test_named"), Some(which));
    assert_eq!(Icon::named("test_missing"), None);
    assert!(Icon::custom("test_bad", "M0 0 L x", 10.0, 6.0).is_err());
}
