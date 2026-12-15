use glass_bench_core::Color;
use glass_bench_widgets::{Align, DrawOp, Harness, Look, Query, Responses, Tree};

fn run(build: &mut dyn FnMut(&mut Tree, &Responses, &Query)) -> Harness {
    let mut h = Harness::new(Look::cinema(), 600.0, 300.0);
    h.settle(build);
    h.ui.paint_ops();
    h
}

fn rects(h: &Harness) -> Vec<(f32, f32, Color)> {
    h.ui.ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Fx(glass_bench_widgets::effects::Cmd::Fill { rect, color, .. }) => {
                Some((rect.w, rect.h, *color))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_progress_fill_is_clearly_brighter_than_its_track() {
    let h = run(&mut |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start);
        t.progress(0.5).w(400.0);
        t.end();
    });
    let r = rects(&h);
    assert!(r.len() >= 2, "{r:?}");
    let track = r.iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    let fill = r.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    assert!((fill.0 - track.0 * 0.5).abs() < 1.0);
    assert!(fill.2.a > track.2.a + 0.3, "{fill:?} {track:?}");
}

#[test]
fn a_scaled_tile_sizes_its_mark_and_corner_from_its_height() {
    let size_of = |h: f32, scaled: bool| {
        let hn = run(&mut |t: &mut Tree, _: &Responses, _: &Query| {
            t.col().align(Align::Start);
            let b = t.tile("BBC").w(h).h(h);
            if scaled {
                b.scaled();
            }
            t.end();
        });
        let radius = hn
            .ui
            .ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Rect { radius, .. } => Some(*radius),
                _ => None,
            })
            .unwrap();
        let text = hn
            .ui
            .ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Text { style, .. } => Some(style.size),
                _ => None,
            })
            .unwrap();
        (radius, text)
    };
    let (r_small, t_small) = size_of(64.0, true);
    let (r_big, t_big) = size_of(260.0, true);
    assert!(r_big > r_small * 3.0);
    assert!(t_big > t_small * 3.0);
    let (r_plain_small, t_plain_small) = size_of(64.0, false);
    let (r_plain_big, t_plain_big) = size_of(260.0, false);
    assert_eq!(r_plain_small, r_plain_big);
    assert_eq!(t_plain_small, t_plain_big);
}
