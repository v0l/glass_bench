use glass_bench_ui::look::Look;
use glass_bench_ui::{Icon, Theme};
use glass_bench_widgets::{DrawOp, Harness, Id, Ui};

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];
const MARKS: [Icon; 3] = [Icon::Signal, Icon::Grid, Icon::Film];

fn theme() -> Theme {
    let mut t = Theme::cinema();
    t.header_bar.height = Some(56.0);
    t.header_bar.pad = Some(16.0);
    t.header_bar.gap = Some(12.0);
    t.header_bar.rule_width = Some(1.0);
    t.header_bar.rule_alpha = Some(0.2);
    t.segmented.mark_size = 20.0;
    t.segmented.mark_gap = 2.0;
    t.segmented.float_inset = 8.0;
    t.segmented.height = 44.0;
    t
}

fn built(w: f32, h: f32, marks: &[Icon]) -> Ui {
    let mut hn = Harness::new(Look::from_theme(theme()), w, h);
    hn.settle(&mut |t, _, _| {
        t.col().align_self(
            glass_bench_widgets::Align::Stretch,
            glass_bench_widgets::Align::Stretch,
        );
        t.header_bar(Id::new("head"));
        t.button(Id::new("lead"), "").size(44.0, 44.0);
        t.spacer();
        t.button(Id::new("trail"), "").size(44.0, 44.0);
        t.end();
        t.spacer();
        t.floating_bar();
        let b = t.segmented(Id::new("nav"), "One\nTwo\nThree", 0).expand();
        if !marks.is_empty() {
            b.marks(marks);
        }
        t.end();
        t.end();
    });
    hn.ui.paint_ops();
    hn.ui
}

#[test]
fn a_header_bar_takes_its_height_pad_and_rule_from_the_theme() {
    for (w, h) in SIZES {
        let ui = built(w, h, &MARKS);
        let bar = ui.responses.get(Id::new("head")).rect;
        assert_eq!((bar.y, bar.w, bar.h), (0.0, w, 56.0));
        assert_eq!(ui.responses.get(Id::new("lead")).rect.x, 16.0);
        assert_eq!(ui.responses.get(Id::new("trail")).rect.right(), w - 16.0);
        assert!(ui.ops.iter().any(|o| matches!(
            o,
            DrawOp::Rect { rect, .. } if rect.y == 55.0 && rect.h == 1.0 && rect.w == w
        )));
    }
}

#[test]
fn a_header_child_with_a_max_width_stops_there_and_the_spacers_share_the_rest() {
    for (w, h) in SIZES {
        let mut hn = Harness::new(Look::from_theme(theme()), w, h);
        hn.settle(&mut |t, _, _| {
            t.header_bar(Id::new("head"));
            t.spacer();
            t.button(Id::new("centre"), "").flex(100.0).max_w(460.0);
            t.spacer();
            t.end();
        });
        let c = hn.ui.responses.get(Id::new("centre")).rect;
        assert!(c.w <= 460.5 && c.w > 200.0, "{c:?}");
        assert!((c.x + c.w * 0.5 - w * 0.5).abs() < 0.5, "{c:?}");
    }
}

#[test]
fn a_marked_bar_is_taller_floats_inside_the_inset_and_draws_each_mark() {
    for (w, h) in SIZES {
        let ui = built(w, h, &MARKS);
        let nav = ui.responses.get(Id::new("nav")).rect;
        let plain = built(w, h, &[]).responses.get(Id::new("nav")).rect;
        assert_eq!(nav.h, plain.h + 22.0);
        assert_eq!((nav.x, nav.right(), nav.bottom()), (8.0, w - 8.0, h - 8.0));
        let drawn: Vec<Icon> = ui
            .ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Icon { rect, icon, .. } => {
                    assert!(rect.y >= nav.y && rect.bottom() <= nav.bottom());
                    Some(*icon)
                }
                _ => None,
            })
            .collect();
        assert_eq!(drawn, MARKS);
    }
}
