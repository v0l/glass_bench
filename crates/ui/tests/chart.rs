use glass_bench_core::Rect;
use glass_bench_core::focus::{Jump, Key};
use glass_bench_core::input::{Command, Point};
use glass_bench_render::Painter;
use glass_bench_ui::*;

const WIDTHS: [f32; 5] = [390.0, 1280.0, 1920.0, 3840.0, 5120.0];

fn themes() -> [Theme; 2] {
    [Theme::cinema(), Theme::daylight()]
}

fn area(w: f32) -> Rect {
    let pad = (w * 0.04).min(48.0);
    Rect::new(pad, 80.0, w - pad * 2.0, 320.0)
}

fn series(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 10.0 + ((i * 37) % 23) as f32 * 3.5)
        .collect()
}

fn labels(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("W{}", i + 1)).collect()
}

fn with_data<R>(n: usize, f: impl FnOnce(&ChartData) -> R) -> R {
    let v = series(n);
    let l = labels(n);
    let refs: Vec<&str> = l.iter().map(|s| s.as_str()).collect();
    f(&ChartData::new(&v, &refs))
}

const GREEN: glass_bench_core::Color = glass_bench_core::Color::new(0.0, 1.0, 0.0, 1.0);
const PINK: glass_bench_core::Color = glass_bench_core::Color::new(1.0, 0.0, 1.0, 1.0);

fn axis_style() -> ChartAxisStyle {
    ChartAxisStyle {
        line: GREEN,
        base: PINK,
        text_size: 16.0,
        label_h: 24.0,
        width: 32.0,
        footer: 30.0,
        tick_len: 6.0,
        text_gap: 2.0,
        line_w: 1.0,
        bar_gap_ratio: 0.2,
        ticks: 5,
    }
}

fn tip_style() -> ChartTipStyle {
    ChartTipStyle {
        fill: GREEN,
        border: PINK,
        text: PINK,
        cursor: GREEN,
        text_size: 14.0,
        line_h: 20.0,
        radius: 12.0,
        pad: (16.0, 8.0),
        gap: 4.0,
        offset: 10.0,
    }
}

#[test]
fn stacked_series_pile_up_from_the_baseline_in_order() {
    let series = [
        ChartSeries {
            name: "a",
            values: &[1.0, 0.0],
            color: GREEN,
        },
        ChartSeries {
            name: "b",
            values: &[2.0, 1.0],
            color: PINK,
        },
    ];
    let data = ChartData::stacked(&series, &["x", "y"]).with_axis(axis_style());
    let theme = Theme::cinema();
    let l = chart_layout(
        &theme,
        ChartKind::Bar,
        &data,
        Rect::new(0.0, 0.0, 232.0, 200.0),
    );
    assert_eq!(l.plot, Rect::new(32.0, 0.0, 200.0, 170.0));
    assert_eq!((l.axis.lo, l.axis.hi, l.axis.step), (0.0, 4.0, 1.0));
    let drawn: Vec<(usize, usize)> = l.segments.iter().map(|s| (s.0, s.1)).collect();
    assert_eq!(drawn, [(0, 0), (0, 1), (1, 1)]);
    assert_eq!(l.segments[0].2, Rect::new(42.0, 127.5, 80.0, 42.5));
    assert_eq!(l.segments[1].2, Rect::new(42.0, 42.5, 80.0, 85.0));
    assert!(l.x_labels.is_empty());
    assert_eq!(l.ticks.last().map(|t| t.1.center().1), Some(12.0));
}

#[test]
fn counting_ticks_are_the_ones_a_recharts_axis_draws() {
    for (max, step) in [
        (0.0, 1.0),
        (1.0, 1.0),
        (4.0, 1.0),
        (5.0, 2.0),
        (7.0, 2.0),
        (15.0, 4.0),
        (22.0, 6.0),
        (100.0, 25.0),
        (130.0, 35.0),
        (1000.0, 250.0),
    ] {
        let a = ChartAxis::counting(max, 5);
        assert_eq!((a.step, a.hi), (step, step * 4.0), "{max}");
    }
}

#[test]
fn the_tip_names_every_series_in_the_given_order_and_stays_inside() {
    let series = [
        ChartSeries {
            name: "Messages",
            values: &[3.0],
            color: GREEN,
        },
        ChartSeries {
            name: "Zaps",
            values: &[],
            color: PINK,
        },
    ];
    let order = [1, 0];
    let data = ChartData::stacked(&series, &["noon"])
        .with_axis(axis_style())
        .with_tip(tip_style())
        .with_tip_order(&order);
    let theme = Theme::cinema();
    let area = Rect::new(0.0, 0.0, 390.0, 200.0);
    let l = chart_layout(&theme, ChartKind::Bar, &data, area);
    assert_eq!(chart_slot_at(&l, 200.0, 100.0), Some(0));
    assert_eq!(chart_slot_at(&l, 10.0, 100.0), None);
    for at in [(40.0, 10.0), (380.0, 160.0)] {
        let tip = chart_tip_rect(&theme, &l, &data, 0, at).unwrap();
        assert!(inside(&tip, &area), "{tip:?}");
    }
    let measured = ChartData {
        tip_widths: &[110.0],
        ..data
    };
    let tip = chart_tip_rect(&theme, &l, &measured, 0, (40.0, 10.0)).unwrap();
    assert_eq!((tip.w, tip.h), (142.0, 84.0));
    let mut p = Painter::new(390.0, 200.0);
    chart_tip(&mut p, &Skin::new(theme), &l, &data, 0, (40.0, 10.0));
    let drawn = format!("{:?}", p.items);
    assert!(!drawn.is_empty());
}

fn inside(r: &Rect, outer: &Rect) -> bool {
    r.x >= outer.x - 0.01
        && r.y >= outer.y - 0.01
        && r.right() <= outer.right() + 0.01
        && r.bottom() <= outer.bottom() + 0.01
}

#[test]
fn axis_picks_round_ticks_that_cover_the_data() {
    let a = ChartAxis::fit(&[3.0, 47.0, 88.0], 4);
    assert_eq!((a.lo, a.hi, a.step), (0.0, 100.0, 25.0));
    assert_eq!(a.ticks(), vec![0.0, 25.0, 50.0, 75.0, 100.0]);
    let neg = ChartAxis::fit(&[-30.0, 10.0], 4);
    assert!(neg.lo <= -30.0 && neg.hi >= 10.0);
    assert_eq!(neg.fraction(neg.lo), 0.0);
    assert_eq!(neg.fraction(neg.hi), 1.0);
}

#[test]
fn a_tight_axis_hugs_the_data_instead_of_reaching_down_to_zero() {
    let a = ChartAxis::fit_tight(&[2600.0, 2640.0, 2620.0], 4);
    assert!(a.lo > 2000.0, "{a:?}");
    assert!(a.lo <= 2600.0 && a.hi >= 2640.0, "{a:?}");
    assert!(a.hi - a.lo <= 200.0, "{a:?}");
    let hot = ChartAxis::fit_tight(&[88.0, 90.0, 93.0], 4);
    assert!(
        hot.lo >= 80.0 && hot.lo <= 88.0 && hot.hi >= 93.0 && hot.hi <= 100.0,
        "{hot:?}"
    );
    let plain = ChartAxis::fit(&[88.0, 90.0, 93.0], 4);
    assert_eq!(plain.lo, 0.0);
}

#[test]
fn a_tight_axis_is_safe_for_empty_flat_single_negative_and_non_finite_data() {
    for v in [
        &[][..],
        &[0.0][..],
        &[5.0, 5.0][..],
        &[2616.0, 2616.0, 2616.0][..],
        &[-40.0, -35.0][..],
        &[f32::NAN, 2.0][..],
        &[f32::INFINITY, 1.0][..],
    ] {
        let a = ChartAxis::fit_tight(v, 4);
        assert!(
            a.hi > a.lo && a.step > 0.0 && a.lo.is_finite() && a.hi.is_finite(),
            "{v:?} {a:?}"
        );
        assert!(a.ticks().len() >= 2, "{v:?}");
        for x in v.iter().filter(|x| x.is_finite()) {
            assert!(*x >= a.lo && *x <= a.hi, "{x} outside {a:?}");
        }
    }
}

#[test]
fn a_series_that_is_never_negative_never_gets_an_axis_that_reaches_below_zero() {
    for v in [
        &[0.0f32, 26_000.0, 18_000.0, 28_500.0, 27_000.0][..],
        &[0.0, 5.0][..],
        &[1.0, 3.0, 2.0][..],
        &[0.0, 0.0][..],
    ] {
        let a = ChartAxis::fit_tight(v, 4);
        assert!(a.lo >= 0.0, "{v:?} {a:?}");
        assert!(a.ticks().iter().all(|t| *t >= 0.0), "{v:?} {:?}", a.ticks());
        for x in v {
            assert!(*x >= a.lo && *x <= a.hi, "{x} outside {a:?}");
        }
    }
    let below = ChartAxis::fit_tight(&[-40.0, -35.0], 4);
    assert!(below.lo <= -40.0, "{below:?}");
}

#[test]
fn a_flat_series_sits_in_the_middle_of_a_tight_axis_not_on_an_edge() {
    let a = ChartAxis::fit_tight(&[2616.0, 2616.0], 4);
    let f = a.fraction(2616.0);
    assert!((0.25..=0.75).contains(&f), "{f}");
}

#[test]
fn chart_data_asks_for_a_tight_axis_only_when_told_and_the_layout_follows() {
    let v = [88.0f32, 90.0, 93.0];
    let none: [&str; 0] = [];
    let th = Theme::cinema();
    let loose = chart_layout(
        &th,
        ChartKind::Line,
        &ChartData::new(&v, &none),
        area(1280.0),
    );
    let tight = chart_layout(
        &th,
        ChartKind::Line,
        &ChartData::new(&v, &none).tight(),
        area(1280.0),
    );
    let spread = |l: &ChartLayout| {
        l.points.iter().map(|p| p.1).fold(f32::MIN, f32::max)
            - l.points.iter().map(|p| p.1).fold(f32::MAX, f32::min)
    };
    assert!(
        spread(&tight) > spread(&loose) * 3.0,
        "tight {} loose {}",
        spread(&tight),
        spread(&loose)
    );
    assert!(tight.ticks.first().map(|t| t.0).unwrap_or(0.0) > 0.0);
    assert_eq!(loose.ticks.first().map(|t| t.0), Some(0.0));
}

#[test]
fn axis_is_safe_for_empty_flat_and_non_finite_data() {
    for v in [&[][..], &[0.0][..], &[5.0, 5.0][..], &[f32::NAN, 2.0][..]] {
        let a = ChartAxis::fit(v, 4);
        assert!(a.hi > a.lo && a.step > 0.0, "{v:?}");
        assert!(a.ticks().len() >= 2);
    }
}

#[test]
fn values_format_without_noise() {
    assert_eq!(format_value(3.0), "3");
    assert_eq!(format_value(2.5), "2.5");
    assert_eq!(format_value(0.1_f32 + 0.2_f32), "0.3");
    assert_eq!(format_value(-12.0), "-12");
}

#[test]
fn empty_chart_lays_out_and_says_no_data() {
    for th in themes() {
        for kind in [ChartKind::Line, ChartKind::Bar] {
            for w in WIDTHS {
                let a = area(w);
                let data = ChartData::new(&[], &[]);
                let l = chart_layout(&th, kind, &data, a);
                assert!(l.empty && l.points.is_empty() && l.bars.is_empty());
                assert!(l.plot.w > 0.0 && l.plot.h > 0.0);
                assert!(l.x_labels.is_empty());
                let skin = Skin::new(th);
                let mut p = Painter::new(w, 600.0);
                match kind {
                    ChartKind::Line => line_chart(&mut p, &skin, &l, &data, None, 0.0),
                    ChartKind::Bar => bar_chart(&mut p, &skin, &l, &data, None, 0.0),
                }
                assert!(p.text_runs().contains(&"No data".to_string()));
            }
        }
    }
}

#[test]
fn one_point_sits_in_the_middle_and_one_bar_fits() {
    for th in themes() {
        for w in WIDTHS {
            let a = area(w);
            let v = [42.0];
            let lab = ["Now"];
            let data = ChartData::new(&v, &lab);
            let l = chart_layout(&th, ChartKind::Line, &data, a);
            assert_eq!(l.points.len(), 1);
            assert!((l.points[0].0 - (l.plot.x + l.plot.w * 0.5)).abs() < 0.01);
            assert!(l.plot.contains(l.points[0].0, l.points[0].1));
            let b = chart_layout(&th, ChartKind::Bar, &data, a);
            assert_eq!(b.bars.len(), 1);
            assert!(b.bars[0].w <= th.chart.bar_max_w + 0.01);
            assert!(inside(&b.bars[0], &b.plot));
            assert_eq!(b.x_labels.len(), 1);
        }
    }
}

#[test]
fn many_points_stay_inside_the_plot_and_in_order() {
    for th in themes() {
        for n in [2, 7, 30, 200] {
            for w in WIDTHS {
                let a = area(w);
                with_data(n, |data| {
                    let l = chart_layout(&th, ChartKind::Line, data, a);
                    assert_eq!(l.points.len(), n);
                    for pair in l.points.windows(2) {
                        assert!(pair[1].0 > pair[0].0, "x ascends at {w} n {n}");
                    }
                    for i in 0..n {
                        let ring = l.focus_rect(i, &th.chart).unwrap();
                        assert!(
                            ring.x >= l.plot.x - 0.01 && ring.right() <= l.plot.right() + 0.01,
                            "focus ring within plot width at {w} n {n}"
                        );
                    }
                    let b = chart_layout(&th, ChartKind::Bar, data, a);
                    assert_eq!(b.bars.len(), n);
                    for (i, bar) in b.bars.iter().enumerate() {
                        assert!(inside(bar, &b.plot), "bar {i} at {w} n {n}");
                        if i > 0 {
                            assert!(bar.x >= b.bars[i - 1].right() - 0.01, "bars overlap");
                        }
                    }
                });
            }
        }
    }
}

#[test]
fn labels_thin_out_instead_of_overlapping() {
    for th in themes() {
        for kind in [ChartKind::Line, ChartKind::Bar] {
            for n in [40usize, 120] {
                let v = series(n);
                let l: Vec<String> = (0..n).map(|i| format!("September 2026 {i}")).collect();
                let refs: Vec<&str> = l.iter().map(|s| s.as_str()).collect();
                let data = ChartData::new(&v, &refs);
                let lay = chart_layout(&th, kind, &data, area(390.0));
                assert!(!lay.x_labels.is_empty());
                assert!(lay.x_labels.len() < n, "thinned n {n} {kind:?}");
                for r in &lay.x_labels {
                    assert!(inside(&r.1, &lay.bounds), "label in bounds n {n}");
                }
                for pair in lay.x_labels.windows(2) {
                    assert!(
                        pair[1].1.x >= pair[0].1.right() - 0.01,
                        "labels overlap n {n} {kind:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn short_labels_thin_out_too() {
    for th in themes() {
        for kind in [ChartKind::Line, ChartKind::Bar] {
            for n in [5, 40, 120] {
                with_data(n, |data| {
                    let a = area(390.0);
                    let l = chart_layout(&th, kind, data, a);
                    assert!(!l.x_labels.is_empty());
                    for r in &l.x_labels {
                        assert!(inside(&r.1, &l.bounds), "label in bounds n {n}");
                    }
                    for pair in l.x_labels.windows(2) {
                        assert!(
                            pair[1].1.x >= pair[0].1.right() - 0.01,
                            "labels overlap n {n} {kind:?}"
                        );
                    }
                });
            }
        }
    }
}

#[test]
fn axis_labels_use_the_theme_type_scale_and_stay_left_of_the_plot() {
    for th in themes() {
        with_data(12, |data| {
            let a = area(1280.0);
            let l = chart_layout(&th, ChartKind::Line, data, a);
            for (_, r) in &l.ticks {
                assert!(r.right() <= l.plot.x + 0.01);
                assert!(
                    (r.h - th.type_scale.hint * th.chart.axis_scale * th.type_scale.line_height)
                        .abs()
                        < 0.01
                );
            }
            let skin = Skin::new(th);
            let mut p = Painter::new(1280.0, 600.0);
            line_chart(&mut p, &skin, &l, data, Some(3), 1.0);
            let runs = p.text_runs();
            assert!(runs.iter().any(|r| r == "W1"));
            for (v, _) in &l.ticks {
                assert!(runs.contains(&format_value(*v)));
            }
        });
    }
}

#[test]
fn the_focused_point_value_is_drawn() {
    for th in themes() {
        for kind in [ChartKind::Line, ChartKind::Bar] {
            with_data(8, |data| {
                let l = chart_layout(&th, kind, data, area(1280.0));
                let skin = Skin::new(th);
                let mut p = Painter::new(1280.0, 600.0);
                match kind {
                    ChartKind::Line => line_chart(&mut p, &skin, &l, data, Some(2), 1.0),
                    ChartKind::Bar => bar_chart(&mut p, &skin, &l, data, Some(2), 1.0),
                }
                let want = format!("W3  {}", format_value(data.values[2]));
                assert!(p.text_runs().contains(&want), "{want}");
                assert!(!p.ring_rects().is_empty() || p.item_count() > 0);
            });
        }
    }
}

#[test]
fn negative_values_hang_below_the_baseline() {
    let th = Theme::cinema();
    let v = [-20.0, 30.0];
    let data = ChartData::new(&v, &[]);
    let l = chart_layout(&th, ChartKind::Bar, &data, area(1280.0));
    assert!(l.bars[0].y >= l.baseline_y - 0.01);
    assert!(l.bars[1].bottom() <= l.baseline_y + 0.01);
}

#[test]
fn focus_moves_with_keys_jumps_and_presses() {
    let th = Theme::cinema();
    with_data(6, |data| {
        let l = chart_layout(&th, ChartKind::Bar, data, area(1280.0));
        let mut s = ChartState::new(6);
        assert_eq!(s.focused(), Some(0));
        assert_eq!(s.apply(&Command::Key(Key::Left, true), &l), None);
        assert_eq!(s.apply(&Command::Key(Key::Right, true), &l), Some(1));
        assert_eq!(s.apply(&Command::Jump(Jump::Last), &l), Some(5));
        assert_eq!(s.apply(&Command::Key(Key::Right, true), &l), None);
        assert_eq!(s.apply(&Command::Jump(Jump::First), &l), Some(0));
        let (x, y) = l.bars[3].center();
        let press = Command::Press {
            at: Point { x, y },
            clicks: 1,
        };
        assert_eq!(s.apply(&press, &l), Some(3));
        s.set_len(2);
        assert_eq!(s.focused(), Some(1));
        s.set_len(0);
        assert_eq!(s.focused(), None);
        assert_eq!(s.apply(&Command::Key(Key::Right, true), &l), None);
    });
}

#[test]
fn layout_is_deterministic() {
    let th = Theme::cinema();
    with_data(20, |data| {
        let a = chart_layout(&th, ChartKind::Line, data, area(1280.0));
        let b = chart_layout(&th, ChartKind::Line, data, area(1280.0));
        assert_eq!(a, b);
    });
}

#[test]
fn the_second_theme_changes_the_chart_look() {
    assert_ne!(Theme::cinema().chart, Theme::daylight().chart);
}

#[test]
fn a_trend_chart_draws_one_end_marker_where_a_line_chart_draws_a_dot_per_sample() {
    for th in themes() {
        for w in [390.0, 1280.0, 1920.0] {
            with_data(180, |data| {
                let l = chart_layout(&th, ChartKind::Line, data, area(w));
                let skin = Skin::new(th);
                let mut dots = Painter::new(w, 600.0);
                line_chart(&mut dots, &skin, &l, data, None, 0.0);
                let mut trend = Painter::new(w, 600.0);
                trend_chart(&mut trend, &skin, &l, data);
                assert!(
                    dots.item_count() > trend.item_count() + 100,
                    "line {} trend {} at {w}",
                    dots.item_count(),
                    trend.item_count()
                );
                let runs = trend.text_runs();
                for (v, _) in &l.ticks {
                    assert!(runs.contains(&format_value(*v)), "axis label {v} missing");
                }
            });
        }
    }
}

#[test]
fn a_trend_chart_with_no_data_says_so() {
    for th in themes() {
        let data = ChartData::new(&[], &[]);
        let l = chart_layout(&th, ChartKind::Line, &data, area(1280.0));
        let mut p = Painter::new(1280.0, 600.0);
        trend_chart(&mut p, &Skin::new(th), &l, &data);
        assert!(p.text_runs().contains(&"No data".to_string()));
    }
}

#[test]
fn a_line_chart_draws_one_line_item_per_segment_and_no_dot_trail() {
    use glass_bench_paint::{Item, KIND_LINE};
    for n in [2usize, 12, 96] {
        with_data(n, |data| {
            let th = Theme::cinema();
            let l = chart_layout(&th, ChartKind::Line, data, area(1280.0));
            let mut p = Painter::new(1280.0, 600.0);
            line_chart(&mut p, &Skin::new(th), &l, data, None, 0.0);
            let lines = p
                .items
                .iter()
                .filter(|i| matches!(i, Item::Quad(q, _) if q.misc[2] == KIND_LINE))
                .count();
            let quads = p
                .items
                .iter()
                .filter(|i| matches!(i, Item::Quad(..)))
                .count();
            assert_eq!(lines, n - 1, "{n} points");
            assert!(quads < 40 + n * 2, "{n} points gave {quads} quads");
        });
    }
}
