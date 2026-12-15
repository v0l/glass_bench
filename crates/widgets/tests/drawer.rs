use glass_bench_core::input::KeyName;
use glass_bench_render::Quality;
use glass_bench_widgets::{
    Align, BackKind, Cmd, DrawOp, Drawer, DrawerSpec, Harness, Id, Look, Query, Responses, Space,
    Tree, drawer_width,
};

const ROW: f32 = 56.0;

struct Rig {
    h: Harness,
    d: Drawer,
    scrim: bool,
    count: usize,
}

impl Rig {
    fn new(w: f32, hh: f32) -> Rig {
        Rig {
            h: Harness::new(Look::cinema(), w, hh),
            d: Drawer::new(Id::new("drawer")),
            scrim: true,
            count: 40,
        }
    }

    fn frame(&mut self) {
        let theme = self.h.ui.look.theme;
        let (count, scrim) = (self.count, self.scrim);
        let d = &mut self.d;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            d.apply(r, &theme);
            t.col().gap(Space::Md).align(Align::Start);
            t.button(Id::new("a"), "A");
            t.button(Id::new("b"), "B");
            t.end();
            let mut spec = DrawerSpec::new("Queue", count, ROW)
                .sub_line("Up next")
                .meter(0.4)
                .row_gap(6.0);
            if !scrim {
                spec = spec.no_scrim();
            }
            d.build(t, q, &theme, &spec, &mut |t, i| {
                t.list_row(Id::new("item").index(i as u32)).h(50.0);
                t.label("Item").flex(1.0);
                t.end();
            });
        };
        self.h.step(1.0 / 60.0, &mut build);
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame();
        }
    }

    fn open(&mut self) {
        let theme = self.h.ui.look.theme;
        self.d.open(&theme);
        self.frames(40);
    }

    fn panel(&self) -> glass_bench_core::Rect {
        self.h.rect(self.d.panel_id())
    }
}

#[test]
fn drawer_is_a_full_height_left_column_at_every_width() {
    for (w, hh) in [
        (360.0, 640.0),
        (412.0, 900.0),
        (1280.0, 720.0),
        (1920.0, 1080.0),
    ] {
        let mut r = Rig::new(w, hh);
        r.open();
        let p = r.panel();
        let want = drawer_width(&r.h.ui.look.theme, w);
        assert!(p.x.abs() < 0.5, "{w} x {}", p.x);
        assert!(p.y.abs() < 0.5 && (p.h - hh).abs() < 0.5, "{w} {p:?}");
        assert!((p.w - want).abs() < 0.5, "{w} {p:?}");
        assert!(p.w <= w);
        let first = r.h.rect(Id::new("item").index(0));
        assert!(
            first.x >= p.x && first.right() <= p.right(),
            "{w} {first:?}"
        );
        assert!(first.h >= glass_bench_core::scale::MIN_TOUCH_DP);
    }
}

#[test]
fn drawer_width_comes_from_theme_tokens() {
    let th = Look::cinema().theme;
    assert_eq!(drawer_width(&th, 360.0), th.panel.drawer_min_w);
    assert_eq!(drawer_width(&th, 1920.0), th.panel.drawer_max_w);
}

#[test]
fn drawer_glides_in_and_out_and_removes_itself_when_closed() {
    let mut r = Rig::new(1280.0, 720.0);
    let theme = r.h.ui.look.theme;
    r.frames(2);
    assert!(!r.d.visible());
    r.d.open(&theme);
    r.frames(4);
    let early = r.panel();
    assert!(early.right() > 0.0 && early.x < 0.0, "{early:?}");
    r.frames(40);
    assert!(r.panel().x.abs() < 0.5);
    r.d.close(&theme);
    r.frames(4);
    assert!(r.panel().x < -0.5);
    r.frames(40);
    assert!(!r.d.visible());
    assert!(r.h.ui.tree.find(r.d.panel_id()).is_none());
}

#[test]
fn reduced_motion_opens_without_a_glide() {
    let mut r = Rig::new(1280.0, 720.0);
    r.h.ui.look.theme.reduced_motion = true;
    let theme = r.h.ui.look.theme;
    r.d.open(&theme);
    r.frames(2);
    assert!(r.panel().x.abs() < 0.5);
}

#[test]
fn focus_is_trapped_in_the_drawer_and_returns_on_close() {
    let mut r = Rig::new(800.0, 600.0);
    r.frames(4);
    r.h.key(KeyName::Down);
    r.frame();
    assert_eq!(r.h.focus(), Some(Id::new("b")));
    r.open();
    let inside = |f: Option<Id>| f.is_some_and(|f| f.0 != Id::new("a").0 && f.0 != Id::new("b").0);
    assert!(inside(r.h.focus()), "{:?}", r.h.focus());
    for k in [
        KeyName::Up,
        KeyName::Down,
        KeyName::Tab,
        KeyName::Home,
        KeyName::End,
        KeyName::Left,
        KeyName::Right,
    ] {
        r.h.key(k);
        r.frame();
        assert!(inside(r.h.focus()), "{k:?} escaped to {:?}", r.h.focus());
    }
    let theme = r.h.ui.look.theme;
    r.d.close(&theme);
    r.frames(40);
    assert_eq!(r.h.focus(), Some(Id::new("b")));
}

#[test]
fn back_closes_the_drawer_before_the_stack_pops() {
    let mut r = Rig::new(800.0, 600.0);
    r.h.nav.push(1);
    r.open();
    r.h.back();
    r.frame();
    assert_eq!(r.h.last.back, Some(BackKind::Dialog));
    r.frame();
    assert!(!r.d.is_open());
    assert_eq!(r.h.nav.depth(), 2);
    r.frames(40);
    r.h.back();
    r.frame();
    assert_eq!(r.h.last.back, Some(BackKind::Popped));
}

#[test]
fn key_navigation_reaches_the_last_row_and_enter_activates_it() {
    let mut r = Rig::new(800.0, 600.0);
    r.open();
    for _ in 0..39 {
        r.h.key(KeyName::Down);
        r.frames(3);
    }
    r.frames(60);
    let last = Id::new("item").index(39);
    let at = (0..40u32).find(|i| r.h.focus() == Some(Id::new("item").index(*i)));
    assert_eq!(at, Some(39));
    r.h.key(KeyName::Enter);
    r.frame();
    assert!(r.h.response(last).activated);
    r.h.key(KeyName::Up);
    r.frames(10);
    assert_eq!(r.h.focus(), Some(Id::new("item").index(38)));
}

#[test]
fn pointer_and_touch_taps_on_a_row_reach_it_and_a_scrim_tap_closes() {
    let mut r = Rig::new(800.0, 600.0);
    r.open();
    let row = r.h.rect(Id::new("item").index(1));
    r.h.tap(row.x + 4.0, row.y + 4.0);
    r.frame();
    assert!(r.h.response(Id::new("item").index(1)).clicked);
    let row = r.h.rect(Id::new("item").index(2));
    r.h.touch_tap(row.x + 4.0, row.y + 4.0);
    r.frame();
    assert!(r.h.response(Id::new("item").index(2)).clicked);
    let theme = r.h.ui.look.theme;
    let w = drawer_width(&theme, 800.0);
    r.h.tap(w + 40.0, 300.0);
    r.frame();
    r.frame();
    assert!(!r.d.is_open());
    assert!(!r.h.response(Id::new("a")).clicked);
}

#[test]
fn wheel_scrolls_the_body_and_end_anchor_lets_the_last_row_rest_at_the_bottom() {
    let mut r = Rig::new(800.0, 600.0);
    r.h.ui.set_end_anchor(r.d.list_id(), true);
    r.open();
    r.h.move_to(100.0, 300.0);
    r.frame();
    r.h.wheel(100000.0);
    r.frames(180);
    let last = r.h.rect(Id::new("item").index(39));
    assert!(last.bottom() <= 600.0 + 0.5, "{last:?}");
    assert!(last.bottom() > 300.0);
    assert!(r.h.ui.offset(r.d.list_id()) > 0.0);
}

#[test]
fn no_scrim_draws_no_full_screen_veil_and_low_quality_has_no_blur() {
    let veil = |h: &Harness| {
        h.ui.ops
            .iter()
            .filter(
                |o| matches!(o, DrawOp::Rect { rect, .. } if rect.w >= 800.0 && rect.h >= 600.0),
            )
            .count()
    };
    let blur = |h: &Harness| {
        h.ui.ops
            .iter()
            .filter(|o| matches!(o, DrawOp::Fx(Cmd::Blur { .. })))
            .count()
    };
    let mut with = Rig::new(800.0, 600.0);
    with.open();
    with.h.ui.paint_ops();
    assert_eq!(veil(&with.h), 1);
    assert!(blur(&with.h) > 0);
    let mut without = Rig::new(800.0, 600.0);
    without.scrim = false;
    without.open();
    without.h.ui.paint_ops();
    assert_eq!(veil(&without.h), 0);
    let mut low = Rig::new(800.0, 600.0);
    low.h.ui.look = Look::cinema().with_quality(Quality::Low);
    low.open();
    low.h.ui.paint_ops();
    assert_eq!(blur(&low.h), 0);
}

#[test]
fn header_shows_title_sub_line_and_meter() {
    let mut r = Rig::new(800.0, 600.0);
    r.open();
    r.h.ui.paint_ops();
    let text = &r.h.ui.ops_text;
    assert!(text.contains("Queue") && text.contains("Up next"));
    let progress =
        r.h.ui
            .tree
            .nodes
            .iter()
            .filter(|n| n.kind == glass_bench_widgets::Kind::Progress)
            .count();
    assert_eq!(progress, 1);
}
