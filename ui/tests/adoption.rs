use glass_bench_core::Rect;
use glass_bench_core::router::{Hits, Target};
use glass_bench_core::scroll::{Axis, FocusVia};
use glass_bench_render::Painter;
use glass_bench_ui::*;

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, _size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * 10.0
    }
}

#[test]
fn a_toast_stack_is_measured_and_drawn_without_a_renderer() {
    let skin = Skin::new(Theme::cinema());
    let cfg = ToastConfig::default();
    let mut st = ToastStack::new(&skin.theme, cfg);
    st.say("Saved");
    st.push(ToastSpec::new("Upload failed").action("Retry"));
    for _ in 0..120 {
        st.step(1.0 / 60.0);
    }
    let views = st.views();
    let m = measure_toasts_with(&mut Fake, &skin, &views);
    assert_eq!(m.len(), 2);
    assert!(m[1].1 > 0.0);
    let l = layout_toasts(
        &skin.theme,
        &cfg,
        &views,
        &m,
        Rect::new(0.0, 0.0, 800.0, 600.0),
    );
    let mut p = Painter::new(800.0, 600.0);
    toast_stack(&mut p, &skin, &views, &l);
    assert!(p.text_runs().iter().any(|t| t == "Saved"));
}

#[test]
fn an_empty_state_fits_its_area_and_centres_on_request() {
    let skin = Skin::new(Theme::cinema());
    let area = Rect::new(20.0, 40.0, 300.0, 400.0);
    let mut p = Painter::new(400.0, 500.0);
    let top = message_in(
        &mut p,
        &skin,
        area,
        "Nothing here yet",
        "Add a source",
        false,
    );
    assert_eq!(top.y, area.y);
    let mid = message_in(
        &mut p,
        &skin,
        area,
        "Nothing here yet",
        "Add a source",
        true,
    );
    assert!(mid.y > area.y && mid.bottom() <= area.bottom());
    assert!(mid.w <= area.w);
}

#[test]
fn a_skeleton_column_fills_the_height_with_whole_rows() {
    let skin = Skin::new(Theme::cinema());
    let mut p = Painter::new(400.0, 500.0);
    let n = skeleton_column(
        &mut p,
        &skin,
        Rect::new(0.0, 0.0, 300.0, 330.0),
        50.0,
        10.0,
        0.2,
    );
    assert_eq!(n, 5);
}

#[test]
fn a_text_input_registers_a_field_target_for_the_router() {
    let th = Theme::cinema();
    let l = text_input_layout(&th, Rect::new(10.0, 10.0, 300.0, 48.0));
    let mut hits = Hits::default();
    register_text_input(&mut hits, &l);
    assert_eq!(hits.at(20.0, 30.0), Some(Target::Field));
}

#[test]
fn the_list_follows_focus_through_the_shared_scroll_owner() {
    let th = Theme::cinema();
    let m = ListMetrics::new(500, 40.0, 2.0, 0);
    let mut c = ScrollController::new(&th, Axis::Vertical);
    c.set_extent(m.content_height(), 400.0);
    c.follow_row(m.row_top(100), m.row_h(), FocusVia::Key);
    for _ in 0..600 {
        c.step(1.0 / 60.0);
    }
    let off = c.scroller().offset();
    assert!(m.row_top(100) >= off && m.row_top(100) + 40.0 <= off + 400.0);
    let r = m.visible(off, 400.0);
    assert!(r.contains(&100));
}
