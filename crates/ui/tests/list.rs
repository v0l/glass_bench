use glass_bench_core::Rect;
use glass_bench_core::focus::FocusGrid;
use glass_bench_core::focus::{Align, Key, RowSpec};
use glass_bench_core::input::{Command, Point};
use glass_bench_render::Painter;
use glass_bench_ui::*;

const SIZES: [(f32, f32); 8] = [
    (1280.0, 720.0),
    (1366.0, 768.0),
    (1920.0, 1080.0),
    (2560.0, 1440.0),
    (3840.0, 2160.0),
    (5120.0, 1440.0),
    (1080.0, 1920.0),
    (1280.0, 800.0),
];

const ROWS: usize = 1100;

fn metrics(row_h: f32) -> ListMetrics {
    ListMetrics::new(ROWS, row_h, 2.0, 0)
}

fn theme() -> Theme {
    Theme::cinema()
}

#[test]
fn range_at_the_top_starts_at_zero() {
    let m = metrics(34.0);
    let r = m.visible(0.0, 360.0);
    assert_eq!(r.start, 0);
    assert_eq!(r.end, 10);
}

#[test]
fn range_skips_a_row_scrolled_fully_out() {
    let m = ListMetrics::new(100, 30.0, 10.0, 0);
    assert_eq!(m.visible(29.0, 100.0).start, 0);
    assert_eq!(m.visible(30.0, 100.0).start, 1);
    assert_eq!(m.visible(40.0, 100.0).start, 1);
}

#[test]
fn range_at_the_end_stops_at_count() {
    let m = metrics(34.0);
    let vh = 500.0;
    let r = m.visible(m.max_offset(vh), vh);
    assert_eq!(r.end, ROWS);
    assert!(r.start < ROWS - 10);
}

#[test]
fn range_with_overscan_widens_and_clamps() {
    let m = ListMetrics::new(ROWS, 34.0, 0.0, 3);
    let plain = ListMetrics::new(ROWS, 34.0, 0.0, 0).visible(1000.0, 340.0);
    let wide = m.visible(1000.0, 340.0);
    assert_eq!(wide.start + 3, plain.start);
    assert_eq!(wide.end, plain.end + 3);
    let top = m.visible(0.0, 340.0);
    assert_eq!(top.start, 0);
    let bottom = m.visible(m.max_offset(340.0), 340.0);
    assert_eq!(bottom.end, ROWS);
}

#[test]
fn range_is_empty_for_no_rows_or_no_height() {
    assert!(
        ListMetrics::new(0, 34.0, 0.0, 2)
            .visible(0.0, 400.0)
            .is_empty()
    );
    assert!(metrics(34.0).visible(0.0, 0.0).is_empty());
    assert!(
        ListMetrics::new(10, 0.0, 0.0, 0)
            .visible(0.0, 400.0)
            .is_empty()
    );
}

#[test]
fn range_covers_the_viewport_at_the_eight_sizes_and_both_row_heights() {
    for (w, h) in SIZES {
        let _ = w;
        for row_h in [34.0, 54.0] {
            let m = metrics(row_h);
            let max = m.max_offset(h);
            for offset in [0.0, 1.0, max * 0.37, max * 0.5, max - 0.5, max] {
                let r = m.visible(offset, h);
                let pitch = m.pitch();
                let cap = (h / pitch).ceil() as usize + 2;
                assert!(r.len() <= cap, "{w}x{h} row {row_h}");
                assert!(r.end <= ROWS);
                let first_top = r.start as f32 * pitch;
                let last_bottom = (r.end - 1) as f32 * pitch + row_h;
                assert!(first_top <= offset + 2.001, "{w}x{h} {offset}");
                assert!(last_bottom >= (offset + h).min(m.content_height()) - 2.001);
            }
        }
    }
}

#[test]
fn content_height_and_max_offset() {
    let m = ListMetrics::new(3, 30.0, 10.0, 0);
    assert_eq!(m.content_height(), 110.0);
    assert_eq!(m.max_offset(50.0), 60.0);
    assert_eq!(m.max_offset(500.0), 0.0);
}

#[test]
fn hit_test_returns_the_row_under_a_point() {
    let m = ListMetrics::new(ROWS, 34.0, 2.0, 0);
    let area = Rect::new(100.0, 50.0, 600.0, 400.0);
    let offset = 360.0;
    assert_eq!(m.hit(area, offset, 150.0, 50.0), Some(10));
    assert_eq!(m.hit(area, offset, 150.0, 50.0 + 33.0), Some(10));
    assert_eq!(m.hit(area, offset, 150.0, 50.0 + 36.5), Some(11));
    assert_eq!(m.hit(area, offset, 150.0, 50.0 + 35.0), None);
}

#[test]
fn hit_test_rejects_points_outside_and_past_the_end() {
    let m = ListMetrics::new(3, 34.0, 0.0, 0);
    let area = Rect::new(0.0, 0.0, 300.0, 400.0);
    assert_eq!(m.hit(area, 0.0, -1.0, 10.0), None);
    assert_eq!(m.hit(area, 0.0, 10.0, 401.0), None);
    assert_eq!(m.hit(area, 0.0, 10.0, 200.0), None);
    assert_eq!(m.hit(area, 0.0, 10.0, 100.0), Some(2));
}

#[test]
fn hit_test_agrees_with_row_rect() {
    let m = ListMetrics::new(ROWS, 34.0, 2.0, 0);
    let area = Rect::new(10.0, 20.0, 500.0, 300.0);
    let offset = 1234.5;
    for i in m.visible(offset, area.h) {
        let r = m.row_rect(area, i, offset);
        let (cx, cy) = r.center();
        if area.contains(cx, cy) {
            assert_eq!(m.hit(area, offset, cx, cy), Some(i));
        }
    }
}

#[test]
fn column_rects_fill_the_row() {
    let row = Rect::new(0.0, 0.0, 1000.0, 34.0);
    let cols = [
        ColumnWidth::Fixed(100.0),
        ColumnWidth::Flex(1.0),
        ColumnWidth::Flex(3.0),
    ];
    let rects = column_rects(row, &cols, 20.0, 10.0);
    assert_eq!(rects.len(), 3);
    assert_eq!(rects[0].x, 20.0);
    assert_eq!(rects[0].w, 100.0);
    assert!((rects[2].right() - 980.0).abs() < 0.01);
    assert!((rects[2].w - 3.0 * rects[1].w).abs() < 0.01);
    assert!((rects[1].x - (rects[0].right() + 10.0)).abs() < 0.01);
    assert_eq!(hit_column(&rects, rects[1].x + 1.0), Some(1));
    assert_eq!(hit_column(&rects, 5.0), None);
}

#[test]
fn column_rects_survive_a_row_narrower_than_its_fixed_columns() {
    let row = Rect::new(0.0, 0.0, 100.0, 34.0);
    let cols = [ColumnWidth::Fixed(200.0), ColumnWidth::Flex(1.0)];
    for r in column_rects(row, &cols, 8.0, 8.0) {
        assert!(r.w >= 0.0);
    }
}

#[test]
fn wheel_scroll_moves_and_clamps() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(1000.0, 300.0);
    let area = Rect::new(0.0, 0.0, 400.0, 300.0);
    let cmd = Command::Scroll {
        at: Point { x: 10.0, y: 10.0 },
        dx: 0.0,
        dy: 120.0,
        touch: false,
    };
    assert!(s.apply(&cmd, area));
    assert_eq!(s.offset(), 120.0);
    let up = Command::Scroll {
        at: Point { x: 10.0, y: 10.0 },
        dx: 0.0,
        dy: -500.0,
        touch: false,
    };
    s.apply(&up, area);
    assert_eq!(s.offset(), 0.0);
    let down = Command::Scroll {
        at: Point { x: 10.0, y: 10.0 },
        dx: 0.0,
        dy: 9000.0,
        touch: true,
    };
    s.apply(&down, area);
    assert_eq!(s.offset(), 700.0);
}

#[test]
fn scroll_outside_the_area_is_not_consumed() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(1000.0, 300.0);
    let area = Rect::new(0.0, 0.0, 400.0, 300.0);
    let cmd = Command::Scroll {
        at: Point { x: 900.0, y: 10.0 },
        dx: 0.0,
        dy: 50.0,
        touch: false,
    };
    assert!(!s.apply(&cmd, area));
    assert_eq!(s.offset(), 0.0);
    assert!(!s.apply(&Command::Back, area));
}

fn run(s: &mut ScrollState, seconds: f32, dt: f32) {
    let n = (seconds / dt).round() as usize;
    for _ in 0..n {
        s.step(dt);
    }
}

#[test]
fn fling_decays_and_stops_without_reaching_the_end() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(100000.0, 300.0);
    s.fling(2000.0);
    run(&mut s, 0.5, 1.0 / 60.0);
    let mid = s.offset();
    assert!(mid > 500.0);
    assert!(s.velocity() < 2000.0 && s.velocity() > 0.0);
    run(&mut s, 10.0, 1.0 / 60.0);
    let end = s.offset();
    assert!(end > mid);
    assert_eq!(s.velocity(), 0.0);
    assert!(!s.is_moving());
    run(&mut s, 1.0, 1.0 / 60.0);
    assert_eq!(s.offset(), end);
}

#[test]
fn fling_stops_at_the_ends() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(1000.0, 300.0);
    s.fling(50000.0);
    run(&mut s, 2.0, 1.0 / 60.0);
    assert_eq!(s.offset(), 700.0);
    assert_eq!(s.velocity(), 0.0);
    s.fling(-50000.0);
    run(&mut s, 2.0, 1.0 / 60.0);
    assert_eq!(s.offset(), 0.0);
    assert_eq!(s.velocity(), 0.0);
}

#[test]
fn fling_distance_does_not_depend_on_frame_rate() {
    let mut a = ScrollState::new(&theme());
    let mut b = ScrollState::new(&theme());
    a.set_extent(1e6, 300.0);
    b.set_extent(1e6, 300.0);
    a.fling(1500.0);
    b.fling(1500.0);
    run(&mut a, 1.0, 1.0 / 60.0);
    run(&mut b, 1.0, 1.0 / 144.0);
    assert!(
        (a.offset() - b.offset()).abs() < 2.0,
        "{} {}",
        a.offset(),
        b.offset()
    );
}

#[test]
fn reduced_motion_fling_does_not_coast_and_scroll_to_snaps() {
    let mut s = ScrollState::new(&theme().with_reduced_motion(true));
    s.set_extent(10000.0, 300.0);
    s.fling(3000.0);
    s.step(1.0 / 60.0);
    assert_eq!(s.offset(), 0.0);
    assert_eq!(s.velocity(), 0.0);
    s.scroll_to(500.0);
    assert_eq!(s.offset(), 500.0);
    assert!(!s.is_moving());
}

#[test]
fn scroll_to_glides_to_the_target_with_motion_on() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(10000.0, 300.0);
    s.scroll_to(500.0);
    assert_eq!(s.offset(), 0.0);
    assert!(s.is_moving());
    s.step(1.0 / 60.0);
    assert!(s.offset() > 0.0 && s.offset() < 500.0);
    run(&mut s, 3.0, 1.0 / 60.0);
    assert_eq!(s.offset(), 500.0);
    assert!(!s.is_moving());
}

#[test]
fn drag_cancels_a_glide() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(10000.0, 300.0);
    s.scroll_to(900.0);
    s.step(0.05);
    s.scroll_by(10.0);
    let at = s.offset();
    run(&mut s, 1.0, 1.0 / 60.0);
    assert_eq!(s.offset(), at);
}

#[test]
fn set_extent_clamps_the_offset() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(10000.0, 300.0);
    s.scroll_by(5000.0);
    s.set_extent(1000.0, 300.0);
    assert_eq!(s.offset(), 700.0);
    s.set_extent(100.0, 300.0);
    assert_eq!(s.offset(), 0.0);
}

fn grid(rows: usize, cols: usize) -> FocusGrid {
    FocusGrid::new((0..rows).map(|_| RowSpec::strip(cols)).collect()).aligned(Align::Column)
}

#[test]
fn focus_follow_keeps_the_row_inside_the_viewport() {
    let m = metrics(34.0);
    let vh = 340.0;
    let mut s = ScrollState::new(&theme().with_reduced_motion(true));
    s.set_extent(m.content_height(), vh);
    let mut g = grid(ROWS, 4);
    for _ in 0..400 {
        g.press(Key::Down);
        s.follow_focus(&m, &g, vh, 0.0);
        let row = g.focus().row;
        let top = row as f32 * m.pitch() - s.offset();
        assert!(
            top >= 0.0 && top + 34.0 <= vh + 0.001,
            "row {row} top {top}"
        );
    }
    for _ in 0..400 {
        g.press(Key::Up);
        s.follow_focus(&m, &g, vh, 0.0);
        let row = g.focus().row;
        let top = row as f32 * m.pitch() - s.offset();
        assert!(top >= 0.0 && top + 34.0 <= vh + 0.001);
    }
    assert_eq!(s.offset(), 0.0);
}

#[test]
fn focus_follow_keeps_the_remembered_column() {
    let m = metrics(34.0);
    let vh = 340.0;
    let mut s = ScrollState::new(&theme().with_reduced_motion(true));
    s.set_extent(m.content_height(), vh);
    let mut g = grid(ROWS, 4);
    g.press(Key::Right);
    g.press(Key::Right);
    for _ in 0..50 {
        g.press(Key::Down);
        s.follow_focus(&m, &g, vh, 0.0);
    }
    assert_eq!(g.focus().col, 2);
    assert_eq!(g.focus().row, 50);
    assert!(s.offset() > 0.0);
}

#[test]
fn focus_follow_jump_to_last_reaches_the_end() {
    let m = metrics(34.0);
    let vh = 340.0;
    let mut s = ScrollState::new(&theme().with_reduced_motion(true));
    s.set_extent(m.content_height(), vh);
    let mut g = grid(ROWS, 3);
    g.jump(glass_bench_core::focus::Jump::Last);
    s.follow_focus(&m, &g, vh, 8.0);
    assert_eq!(s.offset(), m.max_offset(vh));
}

#[test]
fn focus_follow_glide_target_is_the_revealed_row() {
    let m = metrics(34.0);
    let vh = 340.0;
    let mut s = ScrollState::new(&theme());
    s.set_extent(m.content_height(), vh);
    let mut g = grid(ROWS, 2);
    for _ in 0..30 {
        g.press(Key::Down);
    }
    s.follow_focus(&m, &g, vh, 0.0);
    assert!(s.is_moving());
    run(&mut s, 3.0, 1.0 / 60.0);
    let top = 30.0 * m.pitch() - s.offset();
    assert!(top >= 0.0 && top + 34.0 <= vh + 0.001);
}

#[test]
fn scroll_bar_fades_after_activity_and_wakes_on_scroll() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(5000.0, 300.0);
    assert_eq!(s.bar_alpha(), 0.0);
    s.scroll_by(10.0);
    assert_eq!(s.bar_alpha(), 1.0);
    s.step(0.5);
    assert_eq!(s.bar_alpha(), 1.0);
    let t = theme().list;
    s.step(t.bar_hold - 0.5 + t.bar_fade * 0.5);
    let mid = s.bar_alpha();
    assert!(mid > 0.0 && mid < 1.0);
    s.step(t.bar_fade);
    assert_eq!(s.bar_alpha(), 0.0);
    s.scroll_by(10.0);
    assert_eq!(s.bar_alpha(), 1.0);
}

#[test]
fn scroll_bar_stays_hidden_when_everything_fits() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(200.0, 300.0);
    s.scroll_by(10.0);
    assert_eq!(s.bar_alpha(), 0.0);
}

#[test]
fn thumb_tracks_the_offset_and_keeps_a_minimum_size() {
    let t = theme().list;
    let m = metrics(34.0);
    let area = Rect::new(0.0, 0.0, 400.0, 500.0);
    let top = scroll_thumb(&t, area, &m, 0.0).unwrap();
    let end = scroll_thumb(&t, area, &m, m.max_offset(area.h)).unwrap();
    assert!(top.h >= t.min_thumb);
    assert!(top.y < end.y);
    assert!(end.bottom() <= area.bottom());
    assert!(top.right() <= area.right());
    let few = ListMetrics::new(3, 34.0, 0.0, 0);
    assert!(scroll_thumb(&t, area, &few, 0.0).is_none());
}

fn view<'a>(area: Rect, m: ListMetrics, cols: &'a [ColumnWidth]) -> ListView<'a> {
    ListView {
        area,
        metrics: m,
        columns: cols,
        focus: Some((5, 1.0)),
        selected: Some(7),
        loading: None,
    }
}

#[test]
fn list_view_paints_only_the_visible_rows() {
    for (w, h) in SIZES {
        let skin = Skin::new(theme());
        let cols = [ColumnWidth::Fixed(80.0), ColumnWidth::Flex(1.0)];
        let area = Rect::new(0.0, 0.0, w, h);
        let m = ListMetrics::new(ROWS, 34.0, 2.0, 2);
        let mut s = ScrollState::new(&theme());
        s.set_extent(m.content_height(), h);
        s.scroll_by(5000.0);
        let mut p = Painter::new(w, h);
        let mut seen = Vec::new();
        let range = list_view(&mut p, &skin, &view(area, m, &cols), &s, |_, row| {
            seen.push(row.index);
            assert_eq!(row.cells.len(), 2);
        });
        assert_eq!(seen, range.clone().collect::<Vec<_>>());
        assert_eq!(range, m.visible(s.offset(), h));
        assert!(seen.len() <= (h / 36.0).ceil() as usize + 6);
    }
}

#[test]
fn list_view_marks_focus_and_selection_for_the_caller() {
    let skin = Skin::new(theme());
    let cols = [ColumnWidth::Flex(1.0)];
    let area = Rect::new(0.0, 0.0, 400.0, 400.0);
    let m = ListMetrics::new(40, 34.0, 0.0, 0);
    let mut s = ScrollState::new(&theme());
    s.set_extent(m.content_height(), 400.0);
    let mut p = Painter::new(400.0, 400.0);
    let mut flags = Vec::new();
    list_view(&mut p, &skin, &view(area, m, &cols), &s, |_, row| {
        flags.push((row.index, row.focus, row.selected));
    });
    assert!(flags.contains(&(5, 1.0, false)));
    assert!(flags.contains(&(7, 0.0, true)));
}

#[test]
fn loading_list_draws_skeleton_cells_and_skips_the_row_painter() {
    let skin = Skin::new(theme());
    let cols = [ColumnWidth::Fixed(60.0), ColumnWidth::Flex(1.0)];
    let area = Rect::new(0.0, 0.0, 400.0, 400.0);
    let m = ListMetrics::new(40, 34.0, 0.0, 0);
    let s = ScrollState::new(&theme());
    let mut v = view(area, m, &cols);
    v.loading = Some(0.4);
    let mut p = Painter::new(400.0, 400.0);
    let mut called = 0;
    list_view(&mut p, &skin, &v, &s, |_, _| called += 1);
    assert_eq!(called, 0);
}

#[test]
fn list_view_with_can_skip_the_row_fill_and_the_bar() {
    let skin = Skin::new(theme());
    let cols = [ColumnWidth::Flex(1.0)];
    let area = Rect::new(0.0, 0.0, 400.0, 400.0);
    let m = ListMetrics::new(400, 34.0, 0.0, 0);
    let s = ScrollState::new(&theme());
    let v = view(area, m, &cols);
    let mut plain = Painter::new(1000.0, 1000.0);
    list_view(&mut plain, &skin, &v, &s, |_, _| {});
    assert!(!plain.panel_rects().is_empty());
    let mut bare = Painter::new(1000.0, 1000.0);
    let opts = ListViewOptions {
        row_fill: false,
        scroll_bar: false,
    };
    let mut v_bare = view(area, m, &cols);
    v_bare.selected = None;
    let range = list_view_with(&mut bare, &skin, &v_bare, &0.0f32, opts, |_, _| {});
    assert_eq!(range, m.visible(0.0, 400.0));
    assert!(bare.panel_rects().is_empty());
}

#[test]
fn tile_cell_fills_the_tile_and_centres_its_label() {
    let skin = Skin::new(theme());
    let mut p = Painter::new(200.0, 200.0);
    tile_cell(
        &mut p,
        &skin,
        Rect::new(10.0, 10.0, 64.0, 64.0),
        skin.paper(0.8),
        "AB",
    );
    assert_eq!(p.text_runs(), vec!["AB".to_string()]);
    assert_eq!(p.panel_rects().len(), 1);
}

#[test]
fn list_view_is_deterministic() {
    let skin = Skin::new(theme()).with_pointer(true);
    let cols = [ColumnWidth::Fixed(80.0), ColumnWidth::Flex(2.0)];
    let area = Rect::new(20.0, 10.0, 600.0, 420.0);
    let m = ListMetrics::new(ROWS, 34.0, 2.0, 1);
    let build = || {
        let mut s = ScrollState::new(&theme());
        s.set_extent(m.content_height(), area.h);
        s.fling(1800.0);
        for _ in 0..30 {
            s.step(1.0 / 60.0);
        }
        let mut p = Painter::new(640.0, 440.0);
        let mut offsets = Vec::new();
        list_view(&mut p, &skin, &view(area, m, &cols), &s, |p, row| {
            offsets.push(row.rect.y.to_bits());
            p.fill(row.cells[0], 4.0, skin.paper(0.5));
        });
        (
            s.offset().to_bits(),
            s.velocity().to_bits(),
            offsets,
            p.ring_rects(),
        )
    };
    assert_eq!(build(), build());
}

#[test]
fn timed_glide_reaches_the_target_after_its_duration_without_overshoot() {
    let mut s = ScrollState::new(&theme());
    s.set_extent(10000.0, 300.0);
    s.scroll_to_with(
        400.0,
        Some(glass_bench_core::scroll::TimedGlide::ease_out(0.13)),
    );
    let mut last = 0.0;
    for _ in 0..13 {
        s.step(0.01);
        assert!(s.offset() >= last && s.offset() <= 400.0);
        last = s.offset();
    }
    s.step(0.001);
    assert_eq!(s.offset(), 400.0);
    assert!(!s.is_moving());
}

#[test]
fn timed_glide_default_applies_to_scroll_to_and_spring_stays_the_default() {
    let timed = glass_bench_core::scroll::TimedGlide::ease_out(0.12);
    let mut t = ScrollState::new(&theme()).with_timed_glide(Some(timed));
    t.set_extent(10000.0, 300.0);
    t.scroll_to(300.0);
    run(&mut t, 0.13, 0.01);
    assert_eq!(t.offset(), 300.0);
    let mut s = ScrollState::new(&theme());
    s.set_extent(10000.0, 300.0);
    s.scroll_to(300.0);
    run(&mut s, 0.13, 0.01);
    assert!(s.offset() < 300.0 && s.is_moving());
}
