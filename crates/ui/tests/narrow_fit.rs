#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::Rect;
use glass_bench_core::flow::{FlexStyle, Item as FlexItem, flex};
use glass_bench_core::scale::MIN_TOUCH_DP;
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const WIDTHS: [(f32, f32); 2] = [(390.0, 844.0), (412.0, 900.0)];
const WORDS: [&str; 3] = ["W", "Saved", "Recently added"];
const EPS: f32 = 0.5;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn themes() -> [Theme; 2] {
    [Theme::cinema(), Theme::daylight()]
}

fn label_sets(n: usize) -> Vec<Vec<String>> {
    let mut sets: Vec<Vec<String>> = WORDS
        .iter()
        .flat_map(|w| (1..=3).map(move |k| vec![w.repeat(k); n]))
        .collect();
    sets.push((0..n).map(|i| WORDS[i % WORDS.len()].into()).collect());
    sets
}

fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x - EPS
        && inner.right() <= outer.right() + EPS
        && inner.y >= outer.y - EPS
        && inner.bottom() <= outer.bottom() + EPS
}

fn texts(r: &mut Renderer, p: &Painter) -> Vec<(String, Rect)> {
    p.items
        .iter()
        .filter_map(|i| match i {
            glass_bench_paint::Item::Text(t) => Some(t),
            _ => None,
        })
        .map(|t| {
            let m = r.measure_text(&t.text, &t.style);
            (t.text.clone(), t.measured_rect(&m))
        })
        .collect()
}

fn drawn(
    r: &mut Renderer,
    s: &Skin,
    segs: &[Segment],
    l: &SegmentedLayout,
    st: &SegmentedState,
) -> Vec<(String, Rect)> {
    let (w, h) = (l.track.right(), l.track.bottom());
    let mut p = Painter::new(w.max(1.0), h.max(1.0));
    segmented_control(&mut p, s, segs, l, st);
    texts(r, &p)
}

fn tab_cfg(overflow: Overflow) -> SegmentedConfig {
    SegmentedConfig {
        stacked: true,
        floating: true,
        overflow,
        width: SegmentWidth::Equal,
        ..Default::default()
    }
}

#[test]
fn every_floating_tab_lies_inside_the_bar_and_the_bar_inside_a_phone() {
    let mut r = renderer();
    let mut bad = Vec::new();
    for theme in themes() {
        let s = Skin::new(theme);
        let t = theme.segmented;
        for (w, h) in WIDTHS {
            let container = Rect::new(0.0, 0.0, w, h);
            let area_w = w - t.float_inset * 2.0;
            let most = ((area_w - t.track_pad * 2.0 + t.gap) / (MIN_TOUCH_DP + t.gap)) as usize;
            for n in 1..=most {
                for names in label_sets(n) {
                    for (overflow, count) in [
                        (Overflow::Scroll, None),
                        (Overflow::Wrap, None),
                        (Overflow::Scroll, Some(8)),
                    ] {
                        let cfg = tab_cfg(overflow);
                        let segs: Vec<Segment> = names
                            .iter()
                            .map(|l| {
                                let g = Segment::new(l).mark(Icon::Like);
                                count.map_or(g, |c| g.count(c))
                            })
                            .collect();
                        let m = measure_segments(&mut r, &s, &segs, &cfg);
                        let extra = m[0].inner(&t) - m[0].label.max(m[0].mark);
                        let share = (area_w - t.track_pad * 2.0 + t.gap) / n as f32 - t.gap;
                        if share < (extra + t.mark_size + t.track_pad * 2.0).max(MIN_TOUCH_DP) {
                            continue;
                        }
                        let area = Rect::new(0.0, 0.0, area_w, 0.0);
                        let l = layout_segments(&t, &m, area, &cfg);
                        let at = floating_bar(&t, container, l.track);
                        let st = SegmentedState::new(&theme, n, 0);
                        let labels = drawn(&mut r, &s, &segs, &l, &st);
                        let icons = l.rects.iter().map(|c| {
                            Rect::new(c.center().0 - t.mark_size * 0.5, c.y, t.mark_size, c.h)
                        });
                        let ok = inside(at, container)
                            && !l.is_scrollable()
                            && l.rects.iter().all(|c| c.w >= MIN_TOUCH_DP)
                            && labels.len() == n * (1 + usize::from(count.is_some()))
                            && labels
                                .chunks(1 + usize::from(count.is_some()))
                                .zip(&l.rects)
                                .all(|(b, c)| {
                                    b.iter().all(|(_, b)| inside(*b, *c)) && inside(*c, l.track)
                                })
                            && icons
                                .zip(&l.rects)
                                .all(|(i, c)| inside(i, *c) && inside(i, l.track));
                        if !ok {
                            bad.push(format!(
                                "{} {w} {overflow:?} {count:?} {n} {:?}",
                                theme.name, names[0]
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} clipped: {:?}",
        bad.len(),
        &bad[..bad.len().min(8)]
    );
}

#[test]
fn a_short_floating_bar_keeps_whole_labels_on_a_phone() {
    let mut r = renderer();
    for theme in themes() {
        let s = Skin::new(theme);
        let segs = ["Home", "Live", "Saved"].map(|l| Segment::new(l).mark(Icon::Like));
        let cfg = tab_cfg(Overflow::Scroll);
        let m = measure_segments(&mut r, &s, &segs, &cfg);
        let w = 390.0 - theme.segmented.float_inset * 2.0;
        let l = layout_segments(&theme.segmented, &m, Rect::new(0.0, 0.0, w, 0.0), &cfg);
        let st = SegmentedState::new(&theme, 3, 0);
        let got: Vec<String> = drawn(&mut r, &s, &segs, &l, &st)
            .into_iter()
            .map(|t| t.0)
            .collect();
        assert_eq!(got, ["Home", "Live", "Saved"], "{}", theme.name);
    }
}

#[test]
fn a_plain_segment_never_draws_its_label_outside_its_cell_or_the_view() {
    let mut r = renderer();
    let mut bad = Vec::new();
    for theme in themes() {
        let s = Skin::new(theme);
        for (w, _) in WIDTHS {
            for overflow in [Overflow::Wrap, Overflow::Scroll] {
                for width in [SegmentWidth::Equal, SegmentWidth::Content] {
                    let cfg = SegmentedConfig {
                        overflow,
                        width,
                        ..Default::default()
                    };
                    for n in 1..=6 {
                        for names in label_sets(n) {
                            for count in [None, Some(128)] {
                                let segs: Vec<Segment> = names
                                    .iter()
                                    .map(|l| {
                                        let g = Segment::new(l);
                                        count.map_or(g, |c| g.count(c))
                                    })
                                    .collect();
                                let m = measure_segments(&mut r, &s, &segs, &cfg);
                                let area = Rect::new(0.0, 0.0, w, 0.0);
                                let l = layout_segments(&theme.segmented, &m, area, &cfg);
                                for i in 0..n {
                                    let mut st = SegmentedState::new(&theme, n, i);
                                    st.fit(&l);
                                    let mut view = l.rects[i];
                                    view.x -= st.offset();
                                    let boxes = drawn(&mut r, &s, &segs, &l, &st);
                                    let per = 1 + usize::from(count.is_some());
                                    let ok = inside(view, l.track)
                                        && boxes[i * per..(i + 1) * per]
                                            .iter()
                                            .all(|(_, b)| inside(*b, view));
                                    if !ok {
                                        bad.push(format!(
                                            "{} {w} {overflow:?} {width:?} {count:?} {i}/{n} {:?}",
                                            theme.name, names[i]
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} clipped: {:?}",
        bad.len(),
        &bad[..bad.len().min(8)]
    );
}

#[test]
fn header_bar_slots_stay_inside_the_bar() {
    let mut bad = Vec::new();
    for theme in themes() {
        let m = theme.header_bar_metrics();
        for (w, h) in WIDTHS {
            let button = theme.spacing.button_height;
            for leading_w in [0.0, button, button * 3.0, w * 0.5, w] {
                for trailing_w in [0.0, button, button * 3.0, w * 0.5, w] {
                    let slots = HeaderBarSlots {
                        leading_w,
                        trailing_w,
                    };
                    let l = header_bar_layout(&m, Rect::new(0.0, 0.0, w, h), slots);
                    let ok = [l.leading, l.centre, l.trailing]
                        .iter()
                        .all(|r| inside(*r, l.bar));
                    if !ok {
                        bad.push(format!("{} {w} {leading_w} {trailing_w}", theme.name));
                    }
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} clipped: {:?}",
        bad.len(),
        &bad[..bad.len().min(8)]
    );
}

#[test]
fn an_avatar_row_stays_inside_the_screen() {
    for theme in themes() {
        let m = theme.avatar_metrics();
        for (w, _) in WIDTHS {
            for n in 1..=8 {
                let row = Rect::new(0.0, 0.0, w, w);
                let items = vec![FlexItem::auto(0.0, 0.0).grow(1.0); n];
                for cell in flex(row, &FlexStyle::row().gap(theme.spacing.tab_pad), &items) {
                    for ringed in [false, true] {
                        let l = avatar_layout(&m, cell, ringed);
                        assert!(inside(l.outer, row) && inside(l.image, l.outer));
                    }
                }
            }
        }
    }
}
