#![cfg(feature = "qr")]

use glass_bench_render::Painter;
use glass_bench_ui::{QUIET_MODULES, QrModules, paint_qr, qr_size};

fn decode(qr: &QrModules, scale: usize) -> Vec<String> {
    let (w, h, px) = qr.luma(scale);
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| px[y * w + x]);
    img.detect_grids()
        .into_iter()
        .map(|g| g.decode().expect("decodes").1)
        .collect()
}

#[test]
fn modules_decode_back_to_the_exact_text() {
    for text in [
        "bitcoin:bc1qyvvskf9ym8hdtt7944rkwjy6czw92fcyq8qlg3",
        "https://example.org/repo",
        "a",
    ] {
        let qr = QrModules::new(text).expect("fits");
        assert_eq!(decode(&qr, 6), vec![text.to_string()], "{text}");
    }
}

#[test]
fn text_too_long_for_a_code_is_refused() {
    assert!(QrModules::new(&"x".repeat(4000)).is_none());
}

#[test]
fn painted_code_uses_whole_device_pixel_cells_inside_the_asked_square() {
    let qr = QrModules::new("https://example.org/repo").unwrap();
    for k in [0.5_f32, 1.0, 1.5, 2.0, 3.0] {
        for side in [120.0, 233.0, 390.0, 700.0, 1400.0] {
            let mut p = Painter::new(2000.0, 2000.0);
            let r = paint_qr(&mut p, &qr, (10.0, 20.0), side, k);
            let cell = qr.fit(side, k);
            assert!(r.w <= side.max(cell * qr.side_with_quiet_zone() as f32) + 0.001);
            assert_eq!(r.w, r.h);
            assert_eq!(r.w, qr_size(&qr, side, k));
            assert!(((cell * k) - (cell * k).round()).abs() < 1e-4, "{k} {side}");
            assert_eq!(r.w, cell * (qr.width() + QUIET_MODULES * 2) as f32);
        }
    }
}

#[test]
fn a_code_never_draws_smaller_than_one_device_pixel_per_module() {
    let qr = QrModules::new("https://example.org/repo").unwrap();
    assert!(qr.fit(1.0, 2.0) >= 0.5);
}
