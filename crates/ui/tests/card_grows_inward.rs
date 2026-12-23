use glass_bench_core::Rect;
use glass_bench_render::Painter;
use glass_bench_ui::*;

#[test]
fn a_focused_card_never_passes_the_view_edge_further_than_it_did_at_rest() {
    let mut skin = Skin::new(Theme::default());
    for pointer in [false, true] {
        skin.pointer = pointer;
        let margin = if pointer {
            skin.theme.card.pointer_ring_grow
        } else {
            0.0
        };
        for x in [
            -40.0, -2.0, 0.0, 2.0, 96.0, 400.0, 794.0, 798.0, 800.0, 860.0,
        ] {
            let rect = Rect::new(x, 100.0, 200.0, 300.0);
            for focus in [0.0, 0.5, 1.0, 1.25] {
                let mut p = Painter::new(1000.0, 600.0);
                let (margin_grown, scale) = skin.card_growth(focus);
                p.push_scale_inward(rect, margin_grown, scale);
                p.ring(rect.inflate(margin), 8.0, 2.0, skin.paper(1.0));
                let r = p.ring_rects()[0];
                let lo = rect.x.min(0.0);
                let hi = rect.right().max(1000.0);
                if focus > 0.0 {
                    assert!(
                        r.x >= lo - 0.01 && r.right() <= hi + 0.01,
                        "pointer {pointer} x {x} focus {focus}: {r:?}"
                    );
                }
                if x == 400.0 {
                    let mid = r.x + r.w * 0.5;
                    assert!((mid - 500.0).abs() < 0.01, "centred: {r:?}");
                }
            }
        }
    }
}

#[test]
fn a_card_wider_than_the_view_grows_about_its_centre() {
    let skin = Skin::new(Theme::default());
    let rect = Rect::new(2.0, 40.0, 115.0, 50.0);
    let mut p = Painter::new(400.0, 200.0);
    p.push_clip(Rect::new(0.0, 0.0, 120.0, 200.0));
    let (margin, scale) = skin.card_growth(1.0);
    p.push_scale_inward(rect, margin, scale);
    p.ring(rect, 8.0, 2.0, skin.paper(1.0));
    let r = p.ring_rects()[0];
    assert!((r.x + r.w * 0.5 - 59.5).abs() < 0.01, "{r:?}");
}
