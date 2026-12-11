use std::sync::Arc;

use glass_bench_core::focus::{Action, FocusGrid, Key};
use glass_bench_core::input::{Command, Point};
use glass_bench_core::{Color, Rect};
use glass_bench_render::{Gpu, Painter, Renderer};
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

const SIX: [&str; 6] = ["All", "Controls", "Sensors", "Down", "Offline", "Archived"];

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap()
}

fn skin() -> Skin {
    Skin::new(Theme::cinema())
}

fn segs<'a>(labels: &[&'a str]) -> Vec<Segment<'a>> {
    labels.iter().map(|l| Segment::new(l)).collect()
}

fn laid(
    r: &mut Renderer,
    s: &Skin,
    segments: &[Segment],
    w: f32,
    cfg: SegmentedConfig,
) -> SegmentedLayout {
    let m = measure_segments(r, s, segments, &cfg);
    layout_segments(&s.theme.segmented, &m, Rect::new(0.0, 0.0, w, 400.0), &cfg)
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.right() - 0.01
        && b.x < a.right() - 0.01
        && a.y < b.bottom() - 0.01
        && b.y < a.bottom() - 0.01
}

fn assert_disjoint(l: &SegmentedLayout) {
    for i in 0..l.rects.len() {
        for j in i + 1..l.rects.len() {
            assert!(!overlaps(l.rects[i], l.rects[j]), "{i} overlaps {j}");
        }
    }
}

fn scene(r: &mut Renderer, s: &Skin, state: &SegmentedState, segments: &[Segment]) -> Painter {
    let mut p = Painter::new(600.0, 200.0);
    p.fill(
        Rect::new(0.0, 0.0, 600.0, 200.0),
        0.0,
        Color::new(0.3, 0.4, 0.6, 1.0),
    );
    let l = laid(r, s, segments, 560.0, SegmentedConfig::default());
    segmented_control(&mut p, s, segments, &l, state);
    p
}

fn still(
    r: &mut Renderer,
    s: &Skin,
    state: &SegmentedState,
    segments: &[Segment],
) -> (usize, Vec<u8>) {
    let p = scene(r, s, state, segments);
    r.render(&p).unwrap();
    let (w, _, px) = r.read_rgba().unwrap();
    (w as usize, px)
}

fn region_diff(a: &(usize, Vec<u8>), b: &(usize, Vec<u8>), rect: Rect) -> usize {
    let mut n = 0;
    for y in rect.y as usize..rect.bottom() as usize {
        for x in rect.x as usize..rect.right() as usize {
            let i = (y * a.0 + x) * 4;
            if a.1[i..i + 3] != b.1[i..i + 3] {
                n += 1;
            }
        }
    }
    n
}

fn settle(st: &mut SegmentedState) {
    for _ in 0..120 {
        st.step(1.0 / 60.0);
    }
}

fn press(x: f32, y: f32) -> Command {
    Command::Press {
        at: Point { x, y },
        clicks: 1,
    }
}

fn drag(x: f32, y: f32) -> Command {
    Command::Drag(Point { x, y })
}

fn release(x: f32, y: f32) -> Command {
    Command::Release { at: Point { x, y } }
}

fn centre(r: Rect) -> (f32, f32) {
    (r.x + r.w * 0.5, r.y + r.h * 0.5)
}

#[test]
fn right_and_left_move_focus_and_select_picks() {
    let th = Theme::cinema();
    let mut grid = FocusGrid::new(vec![segmented_row(4, false)]);
    let mut st = SegmentedState::new(&th, 4, 0);
    assert_eq!(st.key(&mut grid, 0, Key::Right), None);
    assert_eq!(grid.focus().col, 1);
    assert_eq!(st.key(&mut grid, 0, Key::Right), None);
    assert_eq!(st.key(&mut grid, 0, Key::Left), None);
    assert_eq!(grid.focus().col, 1);
    assert_eq!(st.key(&mut grid, 0, Key::Select), Some(1));
    assert_eq!(st.selected(), 1);
    assert_eq!(st.key(&mut grid, 0, Key::Select), None);
}

#[test]
fn strip_stops_at_the_ends_and_wrap_loops() {
    let th = Theme::cinema();
    let mut strip = FocusGrid::new(vec![segmented_row(3, false)]);
    let mut st = SegmentedState::new(&th, 3, 0);
    st.key(&mut strip, 0, Key::Left);
    assert_eq!(strip.focus().col, 0);
    assert_eq!(strip.press(Key::Left), Action::Blocked(Key::Left));
    let mut ring = FocusGrid::new(vec![segmented_row(3, true)]);
    st.key(&mut ring, 0, Key::Left);
    assert_eq!(ring.focus().col, 2);
    st.key(&mut ring, 0, Key::Right);
    assert_eq!(ring.focus().col, 0);
}

#[test]
fn keys_for_another_row_are_ignored() {
    let th = Theme::cinema();
    let mut grid = FocusGrid::new(vec![segmented_row(3, false), segmented_row(3, false)]);
    let mut st = SegmentedState::new(&th, 3, 0);
    assert_eq!(st.key(&mut grid, 1, Key::Right), None);
    assert_eq!(grid.focus().col, 0);
}

#[test]
fn pointer_release_over_a_segment_selects_it() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX[..4]);
    let l = laid(&mut r, &s, &g, 800.0, SegmentedConfig::default());
    let mut st = SegmentedState::new(&s.theme, 4, 0);
    let (x, y) = centre(l.rects[2]);
    assert_eq!(st.pointer(&l, &press(x, y)), None);
    assert_eq!(st.pressed(), Some(2));
    assert_eq!(st.pointer(&l, &release(x, y)), Some(2));
    assert_eq!(st.selected(), 2);
    assert_eq!(st.pressed(), None);
}

#[test]
fn dragging_across_segments_follows_the_pointer_and_selects_where_released() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX[..4]);
    let l = laid(&mut r, &s, &g, 800.0, SegmentedConfig::default());
    let mut st = SegmentedState::new(&s.theme, 4, 0);
    let (x1, y) = centre(l.rects[1]);
    let (x3, _) = centre(l.rects[3]);
    st.pointer(&l, &press(x1, y));
    assert_eq!(st.pressed(), Some(1));
    st.pointer(&l, &drag(x3, y));
    assert_eq!(st.pressed(), Some(3));
    assert_eq!(st.pointer(&l, &release(x3, y)), Some(3));
    assert_eq!(st.selected(), 3);
}

#[test]
fn releasing_outside_the_control_selects_nothing() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX[..4]);
    let l = laid(&mut r, &s, &g, 800.0, SegmentedConfig::default());
    let mut st = SegmentedState::new(&s.theme, 4, 1);
    let (x, y) = centre(l.rects[3]);
    st.pointer(&l, &press(x, y));
    st.pointer(&l, &drag(x, y + 300.0));
    assert_eq!(st.pressed(), None);
    assert_eq!(st.pointer(&l, &release(x, y + 300.0)), None);
    assert_eq!(st.selected(), 1);
}

#[test]
fn a_hit_in_the_gap_goes_to_the_nearest_segment() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX[..3]);
    let l = laid(&mut r, &s, &g, 800.0, SegmentedConfig::default());
    let gap_x = l.rects[0].right() + 0.5;
    let y = l.rects[0].y + 5.0;
    assert!(l.hit(0.0, gap_x, y).is_some());
    assert_eq!(l.hit(0.0, -50.0, y), None);
}

#[test]
fn selected_and_focused_look_different() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX[..3]);
    let l = laid(&mut r, &s, &g, 560.0, SegmentedConfig::default());
    let mut sel = SegmentedState::new(&s.theme, 3, 1);
    settle(&mut sel);
    let mut foc = SegmentedState::new(&s.theme, 3, 0);
    foc.sync_focus(Some(1));
    settle(&mut foc);
    let mut none = SegmentedState::new(&s.theme, 3, 0);
    settle(&mut none);
    let base = still(&mut r, &s, &none, &g);
    let selected = still(&mut r, &s, &sel, &g);
    let focused = still(&mut r, &s, &foc, &g);
    let cell = l.rects[1].inflate(2.0);
    let other = l.rects[2];
    assert!(region_diff(&base, &selected, cell) > 200);
    assert!(region_diff(&base, &focused, cell) > 200);
    assert!(region_diff(&selected, &focused, cell) > 200);
    assert_eq!(region_diff(&base, &selected, other), 0);
}

#[test]
fn pointer_focus_ring_differs_from_the_selected_look() {
    let mut r = renderer();
    let s = skin().with_pointer(true);
    let g = segs(&SIX[..3]);
    let l = laid(&mut r, &s, &g, 560.0, SegmentedConfig::default());
    let mut sel = SegmentedState::new(&s.theme, 3, 1);
    settle(&mut sel);
    let mut foc = SegmentedState::new(&s.theme, 3, 0);
    foc.sync_focus(Some(1));
    settle(&mut foc);
    let a = still(&mut r, &s, &sel, &g);
    let b = still(&mut r, &s, &foc, &g);
    assert!(region_diff(&a, &b, l.rects[1].inflate(4.0)) > 200);
}

#[test]
fn equal_mode_gives_every_segment_the_widest_width() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&["A", "Controls", "Mid"]);
    let cfg = SegmentedConfig {
        width: SegmentWidth::Equal,
        ..Default::default()
    };
    let l = laid(&mut r, &s, &g, 1000.0, cfg);
    assert!(l.rects.iter().all(|c| (c.w - l.rects[0].w).abs() < 0.01));
    let content = laid(&mut r, &s, &g, 1000.0, SegmentedConfig::default());
    assert!(content.rects[0].w < content.rects[1].w);
    assert!(l.rects[0].w >= content.rects[1].w - 0.01);
}

#[test]
fn content_mode_widths_follow_the_labels() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&["I", "Wide label here"]);
    let l = laid(&mut r, &s, &g, 1000.0, SegmentedConfig::default());
    assert!(l.rects[1].w > l.rects[0].w + 40.0);
    assert_eq!(l.rows, 1);
}

#[test]
fn six_options_at_390_wrap_to_more_rows_inside_the_width() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX);
    for width in [SegmentWidth::Content, SegmentWidth::Equal] {
        let cfg = SegmentedConfig {
            width,
            overflow: Overflow::Wrap,
            ..Default::default()
        };
        let l = laid(&mut r, &s, &g, 390.0, cfg);
        assert!(l.rows >= 2, "{width:?}");
        assert!(!l.is_scrollable());
        assert!(l.track.right() <= 390.01);
        for c in &l.rects {
            assert!(c.x >= -0.01 && c.right() <= 390.01, "{width:?} {c:?}");
        }
        assert_disjoint(&l);
    }
}

#[test]
fn six_options_at_390_scroll_keeps_one_row_and_the_selected_segment_visible() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX);
    let cfg = SegmentedConfig {
        overflow: Overflow::Scroll,
        ..Default::default()
    };
    let l = laid(&mut r, &s, &g, 390.0, cfg);
    assert_eq!(l.rows, 1);
    assert!(l.is_scrollable());
    assert!(l.track.right() <= 390.01);
    assert_disjoint(&l);
    for sel in 0..6 {
        let mut st = SegmentedState::new(&s.theme, 6, 0);
        st.set_selected(sel);
        st.fit(&l);
        settle(&mut st);
        st.fit(&l);
        let c = l.rects[sel].translate(-st.offset(), 0.0);
        assert!(c.x >= l.viewport.x - 0.5, "{sel} {c:?}");
        assert!(c.right() <= l.viewport.right() + 0.5, "{sel} {c:?}");
    }
}

#[test]
fn focus_moving_scrolls_the_focused_segment_into_view() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX);
    let cfg = SegmentedConfig {
        overflow: Overflow::Scroll,
        ..Default::default()
    };
    let l = laid(&mut r, &s, &g, 390.0, cfg);
    let mut st = SegmentedState::new(&s.theme, 6, 0);
    let mut grid = FocusGrid::new(vec![segmented_row(6, false)]);
    for _ in 0..5 {
        st.key(&mut grid, 0, Key::Right);
    }
    st.fit(&l);
    settle(&mut st);
    let c = l.rects[5].translate(-st.offset(), 0.0);
    assert!(c.right() <= l.viewport.right() + 0.5);
    assert!(st.offset() > 0.0);
}

#[test]
fn scrolled_pointer_hits_use_the_offset() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX);
    let cfg = SegmentedConfig {
        overflow: Overflow::Scroll,
        ..Default::default()
    };
    let l = laid(&mut r, &s, &g, 390.0, cfg);
    let mut st = SegmentedState::new(&s.theme, 6, 5);
    st.fit(&l);
    settle(&mut st);
    let (x, y) = centre(l.rects[5].translate(-st.offset(), 0.0));
    assert_eq!(l.hit(st.offset(), x, y), Some(5));
}

#[test]
fn counts_changing_do_not_move_other_segments() {
    let mut r = renderer();
    let s = skin();
    let few = [
        Segment::new("All").count(7),
        Segment::new("Controls").count(3),
        Segment::new("Down").count(0),
    ];
    let many = [
        Segment::new("All").count(1234),
        Segment::new("Controls").count(88),
        Segment::new("Down").count(0),
    ];
    let a = laid(&mut r, &s, &few, 1000.0, SegmentedConfig::default());
    let same = [
        Segment::new("All").count(999),
        Segment::new("Controls").count(10),
        Segment::new("Down").count(5),
    ];
    let b = laid(&mut r, &s, &same, 1000.0, SegmentedConfig::default());
    assert_eq!(a.rects, b.rects);
    let c = laid(&mut r, &s, &many, 1000.0, SegmentedConfig::default());
    let glyph = a.measures[0].count / 3.0;
    let shift = c.rects[2].x - a.rects[2].x;
    assert!(shift > 0.0 && shift <= glyph * 2.0 * 2.0 + 0.5, "{shift}");
    assert_eq!(c.rects[0].x, a.rects[0].x);
}

#[test]
fn a_count_reserves_the_same_width_for_every_segment() {
    let mut r = renderer();
    let s = skin();
    let g = [Segment::new("A").count(1), Segment::new("A").count(900)];
    let m = measure_segments(&mut r, &s, &g, &SegmentedConfig::default());
    assert_eq!(m[0].count, m[1].count);
    assert!(m[0].count > 0.0);
}

#[test]
fn counts_render_and_change_pixels_only_inside_their_segment() {
    let mut r = renderer();
    let s = skin();
    let a = [Segment::new("All").count(8), Segment::new("Down").count(2)];
    let b = [Segment::new("All").count(8), Segment::new("Down").count(7)];
    let mut st = SegmentedState::new(&s.theme, 2, 0);
    settle(&mut st);
    let l = laid(&mut r, &s, &a, 560.0, SegmentedConfig::default());
    let pa = still(&mut r, &s, &st, &a);
    let pb = still(&mut r, &s, &st, &b);
    assert_eq!(region_diff(&pa, &pb, l.rects[0]), 0);
    assert!(region_diff(&pa, &pb, l.rects[1]) > 5);
}

#[test]
fn icons_widen_their_segment() {
    let mut r = renderer();
    let s = skin();
    let g = [Segment::new("List"), Segment::new("Grid").icon("#")];
    let l = laid(&mut r, &s, &g, 1000.0, SegmentedConfig::default());
    assert!(l.measures[1].icon > 0.0);
    assert!(l.rects[1].w > l.rects[0].w - 20.0);
    assert!(l.measures[1].inner(&s.theme.segmented) > l.measures[1].label);
}

#[test]
fn no_overlap_and_inside_the_area_at_the_eight_sizes() {
    let mut r = renderer();
    let s = skin();
    let g = [
        Segment::new("All").count(120),
        Segment::new("Controls").count(34),
        Segment::new("Sensors").count(8),
        Segment::new("Down").count(2),
        Segment::new("Offline").count(0),
        Segment::new("Archived").count(1100),
    ];
    for (w, h) in SIZES {
        let area_w = (w * 0.9).min(w - 24.0);
        for overflow in [Overflow::Wrap, Overflow::Scroll] {
            for width in [SegmentWidth::Content, SegmentWidth::Equal] {
                let cfg = SegmentedConfig {
                    width,
                    overflow,
                    ..Default::default()
                };
                let m = measure_segments(&mut r, &s, &g, &cfg);
                let area = Rect::new(12.0, 12.0, area_w, h);
                let l = layout_segments(&s.theme.segmented, &m, area, &cfg);
                assert_disjoint(&l);
                assert!(l.track.right() <= area.right() + 0.01, "{w}x{h}");
                assert!(l.track.bottom() <= h, "{w}x{h}");
                if overflow == Overflow::Wrap {
                    for c in &l.rects {
                        assert!(c.right() <= area.right() + 0.01, "{w}x{h} {c:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn wide_areas_keep_one_row() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX);
    let l = laid(&mut r, &s, &g, 1280.0, SegmentedConfig::default());
    assert_eq!(l.rows, 1);
    assert!(l.rects.windows(2).all(|w| w[0].y == w[1].y));
}

#[test]
fn reduced_motion_snaps_selection_focus_and_scroll() {
    let th = Theme::cinema().with_reduced_motion(true);
    let mut st = SegmentedState::new(&th, 4, 0);
    st.set_selected(2);
    assert_eq!(st.select_amount(2), 1.0);
    assert_eq!(st.select_amount(0), 0.0);
    st.sync_focus(Some(3));
    assert_eq!(st.focus_amount(3), 1.0);
    let normal = Theme::cinema();
    let mut sm = SegmentedState::new(&normal, 4, 0);
    sm.set_selected(2);
    assert!(sm.select_amount(2) < 1.0);
    sm.step(1.0 / 60.0);
    assert!(sm.select_amount(2) > 0.0 && sm.select_amount(2) < 1.0);
    settle(&mut sm);
    assert!((sm.select_amount(2) - 1.0).abs() < 0.01);
    assert!(sm.is_settled());
}

#[test]
fn identical_inputs_give_identical_pixels_and_layout() {
    let mut r = renderer();
    let s = skin();
    let g = [Segment::new("All").count(9), Segment::new("Down").count(1)];
    let mut st = SegmentedState::new(&s.theme, 2, 1);
    st.sync_focus(Some(0));
    settle(&mut st);
    let one = still(&mut r, &s, &st, &g);
    let two = still(&mut r, &s, &st, &g);
    assert_eq!(one, two);
    let a = laid(&mut r, &s, &g, 500.0, SegmentedConfig::default());
    let b = laid(&mut r, &s, &g, 500.0, SegmentedConfig::default());
    assert_eq!(a, b);
}

#[test]
fn both_themes_paint_and_differ() {
    let mut r = renderer();
    let g = segs(&SIX[..3]);
    let mut shots = Vec::new();
    for th in [Theme::cinema(), Theme::daylight()] {
        let s = Skin::new(th);
        let mut st = SegmentedState::new(&th, 3, 1);
        settle(&mut st);
        shots.push(still(&mut r, &s, &st, &g));
    }
    assert_ne!(shots[0], shots[1]);
}

#[test]
fn empty_and_single_segment_lay_out() {
    let mut r = renderer();
    let s = skin();
    let l = laid(&mut r, &s, &[], 400.0, SegmentedConfig::default());
    assert!(l.rects.is_empty());
    let one = segs(&["Only"]);
    let l = laid(&mut r, &s, &one, 400.0, SegmentedConfig::default());
    assert_eq!(l.rects.len(), 1);
    let mut st = SegmentedState::new(&s.theme, 0, 3);
    assert!(!st.set_selected(1));
    assert!(st.is_empty());
}

#[test]
fn no_track_puts_cells_at_the_area_edge_and_paints_no_track() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX);
    let plain = SegmentedConfig {
        track: false,
        ..Default::default()
    };
    let l = laid(&mut r, &s, &g, 900.0, plain);
    assert!(!l.has_track());
    assert_eq!(l.rects[0].x, 0.0);
    assert_eq!(l.rects[0].y, 0.0);
    assert!((l.track.h - s.theme.segmented.height).abs() < 0.01);
    let with = laid(&mut r, &s, &g, 900.0, SegmentedConfig::default());
    assert!(with.has_track());
    let st = SegmentedState::new(&s.theme, g.len(), 0);
    let mut a = Painter::new(900.0, 200.0);
    let mut b = Painter::new(900.0, 200.0);
    segmented_control(&mut a, &s, &g, &l, &st);
    segmented_control(&mut b, &s, &g, &with, &st);
    assert!(a.item_count() < b.item_count());
}

#[test]
fn gap_setting_overrides_the_token_and_cells_stay_disjoint() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX);
    for gap in [0.0, 12.0, 24.0] {
        let cfg = SegmentedConfig {
            track: false,
            gap: Some(gap),
            ..Default::default()
        };
        let l = laid(&mut r, &s, &g, 2000.0, cfg);
        for w in l.rects.windows(2) {
            assert!((w[1].x - w[0].right() - gap).abs() < 0.01);
        }
        assert_disjoint(&l);
    }
}

#[test]
fn no_track_chip_rows_wrap_inside_a_narrow_area() {
    let mut r = renderer();
    let s = skin();
    let g = segs(&SIX);
    let cfg = SegmentedConfig {
        track: false,
        gap: Some(8.0),
        row_gap: Some(8.0),
        ..Default::default()
    };
    let l = laid(&mut r, &s, &g, 390.0, cfg);
    assert!(l.rows > 1);
    for c in &l.rects {
        assert!(c.x >= -0.01 && c.right() <= 390.01);
    }
    assert_disjoint(&l);
}
