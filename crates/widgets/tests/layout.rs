use glass_bench_core::Rect;
use glass_bench_render::Quality;
use glass_bench_widgets::layout::Offsets;
use glass_bench_widgets::{Align, FixedMeasure, Id, Layout, Look, Metrics, Space, Surface, Tree};

fn run(build: impl FnOnce(&mut Tree), w: f32, h: f32) -> (Tree, Metrics) {
    let m = Metrics::of(&Look::cinema().theme);
    let mut t = Tree::new();
    t.begin(w, h, [0.0; 4]);
    build(&mut t);
    t.finish();
    let mut meas = FixedMeasure::default();
    {
        let mut l = Layout {
            tree: &mut t,
            m: &m,
            meas: &mut meas,
            offsets: &(),
        };
        l.run();
    }
    (t, m)
}

fn rect_of(t: &Tree, id: Id) -> Rect {
    t.nodes[t.find(id).unwrap() as usize].rect
}

#[test]
fn column_stacks_children_with_gap() {
    let a = Id::new("a");
    let b = Id::new("b");
    let (t, m) = run(
        |t| {
            t.col().gap(Space::Md).align(Align::Start);
            t.custom(a, 100.0, 40.0);
            t.custom(b, 100.0, 60.0);
            t.end();
        },
        400.0,
        400.0,
    );
    assert_eq!(rect_of(&t, a), Rect::new(0.0, 0.0, 100.0, 40.0));
    assert_eq!(rect_of(&t, b), Rect::new(0.0, 40.0 + m.md, 100.0, 60.0));
}

#[test]
fn row_flex_shares_leftover_by_weight() {
    let a = Id::new("a");
    let b = Id::new("b");
    let c = Id::new("c");
    let (t, _) = run(
        |t| {
            t.row();
            t.custom(a, 100.0, 20.0);
            t.custom(b, 0.0, 20.0).flex(1.0).w(-1.0);
            t.custom(c, 0.0, 20.0).flex(3.0).w(-1.0);
            t.end();
        },
        500.0,
        100.0,
    );
    assert_eq!(rect_of(&t, a).w, 100.0);
    assert_eq!(rect_of(&t, b).w, 100.0);
    assert_eq!(rect_of(&t, c).w, 300.0);
    assert_eq!(rect_of(&t, c).x, 200.0);
}

#[test]
fn sized_children_that_shrink_give_up_width_in_proportion_to_it() {
    let bar = [
        (24.0, true, false),
        (48.7, false, false),
        (100.0, true, true),
        (76.5, false, false),
        (24.0, true, false),
        (100.0, true, false),
        (28.0, true, false),
        (26.0, true, false),
    ];
    for room in [390.0, 600.0] {
        let (t, _) = run(
            |t| {
                t.row();
                for (i, (w, shrinks, grows)) in bar.into_iter().enumerate() {
                    let mut b = t.custom(Id::new("bar").index(i as u32), 0.0, 20.0).w(w);
                    if shrinks {
                        b = b.shrinks();
                    }
                    if grows {
                        b.flex(1.0);
                    }
                }
                t.end();
            },
            room,
            100.0,
        );
        let fixed = 48.7 + 76.5;
        let soft: f32 = 24.0 + 100.0 + 24.0 + 100.0 + 28.0 + 26.0;
        let spare = room - fixed - soft;
        let mut x = 0.0;
        for (i, (w, shrinks, grows)) in bar.into_iter().enumerate() {
            let want = match (shrinks, grows) {
                (false, _) => w,
                (true, true) if spare > 0.0 => w + spare,
                (true, _) if spare > 0.0 => w,
                _ => w * (room - fixed) / soft,
            };
            let got = rect_of(&t, Id::new("bar").index(i as u32));
            assert!((got.w - want).abs() < 0.01, "{room} {i}: {} {want}", got.w);
            assert!((got.x - x).abs() < 0.01, "{room} {i}: x {} {x}", got.x);
            x += want;
        }
    }
}

#[test]
fn spacer_pushes_siblings_to_the_end() {
    let a = Id::new("a");
    let b = Id::new("b");
    let (t, _) = run(
        |t| {
            t.row();
            t.custom(a, 50.0, 20.0);
            t.spacer();
            t.custom(b, 50.0, 20.0);
            t.end();
        },
        400.0,
        100.0,
    );
    assert_eq!(rect_of(&t, a).x, 0.0);
    assert_eq!(rect_of(&t, b).x, 350.0);
}

#[test]
fn padding_insets_children() {
    let a = Id::new("a");
    let (t, m) = run(
        |t| {
            t.col().pad(Space::Lg).align(Align::Start);
            t.custom(a, 10.0, 10.0);
            t.end();
        },
        400.0,
        400.0,
    );
    assert_eq!(rect_of(&t, a).x, m.lg);
    assert_eq!(rect_of(&t, a).y, m.lg);
}

#[test]
fn center_aligns_in_stack() {
    let a = Id::new("a");
    let (t, _) = run(
        |t| {
            t.stack();
            t.custom(a, 100.0, 50.0).center();
            t.end();
        },
        400.0,
        200.0,
    );
    assert_eq!(rect_of(&t, a), Rect::new(150.0, 75.0, 100.0, 50.0));
}

#[test]
fn min_and_max_constrain_size() {
    let a = Id::new("a");
    let b = Id::new("b");
    let (t, _) = run(
        |t| {
            t.col().align(Align::Start);
            t.custom(a, 0.0, 10.0).w(-1.0).min_w(80.0);
            t.custom(b, 500.0, 10.0).max_w(120.0);
            t.end();
        },
        400.0,
        200.0,
    );
    assert_eq!(rect_of(&t, a).w, 80.0);
    assert_eq!(rect_of(&t, b).w, 120.0);
}

#[test]
fn grid_places_equal_columns_and_wraps_rows() {
    let ids: Vec<Id> = (0..5).map(|i| Id::new("c").index(i)).collect();
    let (t, m) = run(
        |t| {
            t.grid(2).gap(Space::Sm);
            for id in &ids {
                t.custom(*id, 0.0, 30.0).w(-1.0);
            }
            t.end();
        },
        210.0,
        400.0,
    );
    let cw = (210.0 - m.sm) / 2.0;
    assert_eq!(rect_of(&t, ids[0]), Rect::new(0.0, 0.0, cw, 30.0));
    assert_eq!(rect_of(&t, ids[1]).x, cw + m.sm);
    assert_eq!(rect_of(&t, ids[2]).y, 30.0 + m.sm);
    assert_eq!(rect_of(&t, ids[4]).y, 2.0 * (30.0 + m.sm));
}

#[test]
fn wrap_breaks_lines_by_available_width() {
    let ids: Vec<Id> = (0..4).map(|i| Id::new("w").index(i)).collect();
    let (t, m) = run(
        |t| {
            t.wrap().gap(Space::Sm);
            for id in &ids {
                t.custom(*id, 100.0, 20.0);
            }
            t.end();
        },
        250.0,
        400.0,
    );
    assert_eq!(rect_of(&t, ids[0]).y, 0.0);
    assert_eq!(rect_of(&t, ids[1]).y, 0.0);
    assert_eq!(rect_of(&t, ids[2]).y, 20.0 + m.sm);
    assert_eq!(rect_of(&t, ids[3]).x, 100.0 + m.sm);
}

#[test]
fn wrapped_buttons_come_back_as_rects_that_stay_inside_the_width() {
    use glass_bench_widgets::layout::wrap_buttons;
    let theme = Look::cinema().theme;
    let m = Metrics::of(&theme);
    let mut meas = FixedMeasure::default();
    let labels = ["Play", "Mark watched", "Favourite", "Fix match"];
    let wide = wrap_buttons(&theme, &labels, 10_000.0, &mut meas);
    assert_eq!(wide.len(), 4);
    assert!(wide.iter().all(|r| r.y == 0.0 && r.h == m.button_h));
    assert_eq!(wide[1].x, wide[0].w + m.sm);
    let narrow_w = wide[2].x + wide[2].w - 1.0;
    let narrow = wrap_buttons(&theme, &labels, narrow_w, &mut meas);
    assert!(narrow.iter().all(|r| r.x + r.w <= narrow_w));
    assert_eq!(narrow[2].y, m.button_h + m.sm);
    assert_eq!(narrow[2].x, 0.0);
}

#[test]
fn card_sizes_from_its_content_in_two_passes() {
    let card = Id::new("card");
    let (t, m) = run(
        |t| {
            t.col().align(Align::Start);
            t.col().id(card).pad(Space::Md).align(Align::Start);
            t.label("Hello");
            t.label("A longer second line");
            t.end();
            t.end();
        },
        800.0,
        600.0,
    );
    let r = rect_of(&t, card);
    let (size, _) = m.text(glass_bench_widgets::Role::Body);
    let w = "A longer second line".chars().count() as f32 * size * 0.5;
    assert_eq!(r.w, w + m.md * 2.0);
    assert_eq!(r.h, size * 1.25 * 2.0 + m.md * 2.0);
}

#[test]
fn wrapped_text_grows_taller_when_narrow() {
    let l = Id::new("l");
    let wide = run(
        |t| {
            t.col().align(Align::Start);
            t.label("one two three four five six seven eight").id(l);
            t.end();
        },
        2000.0,
        600.0,
    )
    .0;
    let narrow = run(
        |t| {
            t.col().align(Align::Start).w(120.0);
            t.label("one two three four five six seven eight").id(l);
            t.end();
        },
        2000.0,
        600.0,
    )
    .0;
    assert!(rect_of(&narrow, l).h > rect_of(&wide, l).h * 2.0);
}

#[test]
fn safe_area_insets_the_root() {
    let a = Id::new("a");
    let m = Metrics::of(&Look::cinema().theme);
    let mut t = Tree::new();
    t.begin(400.0, 300.0, [10.0, 20.0, 30.0, 40.0]);
    t.custom(a, 10.0, 10.0)
        .align_self(Align::Start, Align::Start);
    t.finish();
    let mut meas = FixedMeasure::default();
    Layout {
        tree: &mut t,
        m: &m,
        meas: &mut meas,
        offsets: &(),
    }
    .run();
    assert_eq!(rect_of(&t, a).x, 10.0);
    assert_eq!(rect_of(&t, a).y, 20.0);
    assert_eq!(t.nodes[0].rect, Rect::new(10.0, 20.0, 360.0, 240.0));
}

struct Fixed(f32);
impl Offsets for Fixed {
    fn offset(&self, _: Id) -> f32 {
        self.0
    }
}

#[test]
fn scroll_offsets_children_and_reports_content_height() {
    let s = Id::new("s");
    let a = Id::new("a");
    let m = Metrics::of(&Look::cinema().theme);
    let mut t = Tree::new();
    t.begin(300.0, 200.0, [0.0; 4]);
    t.scroll(s);
    t.col().align(Align::Start);
    t.custom(a, 100.0, 500.0);
    t.end();
    t.end();
    t.finish();
    let mut meas = FixedMeasure::default();
    Layout {
        tree: &mut t,
        m: &m,
        meas: &mut meas,
        offsets: &Fixed(120.0),
    }
    .run();
    let sn = t.nodes[t.find(s).unwrap() as usize];
    assert_eq!(sn.aux, (500.0, 200.0));
    assert_eq!(rect_of(&t, a).y, -120.0);
}

#[test]
fn an_app_driven_scroll_offset_shifts_the_content_and_wins_over_the_scroller() {
    let s = Id::new("s");
    let a = Id::new("a");
    let m = Metrics::of(&Look::cinema().theme);
    let mut t = Tree::new();
    t.begin(300.0, 200.0, [0.0; 4]);
    t.scroll(s).scroll_offset(75.0);
    t.col().align(Align::Start);
    t.custom(a, 100.0, 500.0);
    t.end();
    t.end();
    t.finish();
    let mut meas = FixedMeasure::default();
    Layout {
        tree: &mut t,
        m: &m,
        meas: &mut meas,
        offsets: &Fixed(120.0),
    }
    .run();
    assert_eq!(rect_of(&t, a).y, -75.0);
    let sn = t.nodes[t.find(s).unwrap() as usize];
    assert_eq!(sn.aux, (500.0, 200.0));
}

#[test]
fn a_negative_app_scroll_offset_is_clamped_to_the_top() {
    let s = Id::new("s");
    let a = Id::new("a");
    let m = Metrics::of(&Look::cinema().theme);
    let mut t = Tree::new();
    t.begin(300.0, 200.0, [0.0; 4]);
    t.scroll(s).scroll_offset(-40.0);
    t.col().align(Align::Start);
    t.custom(a, 100.0, 500.0);
    t.end();
    t.end();
    t.finish();
    let mut meas = FixedMeasure::default();
    Layout {
        tree: &mut t,
        m: &m,
        meas: &mut meas,
        offsets: &(),
    }
    .run();
    assert_eq!(rect_of(&t, a).y, 0.0);
}

#[test]
fn layout_is_the_same_under_two_looks() {
    let ids: Vec<Id> = (0..3).map(|i| Id::new("c").index(i)).collect();
    let go = |look: Look| {
        let m = Metrics::of(&look.theme);
        let mut t = Tree::new();
        t.begin(600.0, 400.0, [0.0; 4]);
        t.col().gap(Space::Sm);
        for id in &ids {
            t.button(*id, "Play").surface(Surface::Pill);
        }
        t.end();
        t.finish();
        let mut meas = FixedMeasure::default();
        Layout {
            tree: &mut t,
            m: &m,
            meas: &mut meas,
            offsets: &(),
        }
        .run();
        ids.iter().map(|i| rect_of(&t, *i)).collect::<Vec<_>>()
    };
    let a = go(Look::cinema());
    let b = go(Look::cinema().with_quality(Quality::Low));
    assert_eq!(a, b);
}

#[test]
fn duplicate_keys_are_reported_and_named() {
    let mut t = Tree::new();
    t.strict = false;
    t.begin(100.0, 100.0, [0.0; 4]);
    t.custom(Id::new("same"), 10.0, 10.0);
    t.custom(Id::new("same"), 10.0, 10.0);
    t.finish();
    assert_eq!(t.collisions.len(), 1);
    let c = t.collisions[0];
    assert_ne!(c.first, c.second);
    assert_eq!(c.id, Id::new("same"));
}

#[test]
#[should_panic(expected = "duplicate widget id")]
fn duplicate_keys_panic_in_strict_mode() {
    let mut t = Tree::new();
    t.strict = true;
    t.begin(100.0, 100.0, [0.0; 4]);
    t.custom(Id::new("same"), 10.0, 10.0);
    t.custom(Id::new("same"), 10.0, 10.0);
}
