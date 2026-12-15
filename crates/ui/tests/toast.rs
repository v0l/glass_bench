use glass_bench_core::Rect;
use glass_bench_core::input::{Command, Point};
use glass_bench_render::Painter;
use glass_bench_ui::*;

fn theme(reduced: bool) -> Theme {
    let mut t = Theme::cinema();
    t.reduced_motion = reduced;
    t
}

fn stack(reduced: bool, cfg: ToastConfig) -> ToastStack {
    ToastStack::new(&theme(reduced), cfg)
}

fn lay(st: &ToastStack, th: &Theme, cfg: &ToastConfig) -> (Vec<ToastView>, ToastLayout) {
    let views = st.views();
    let m: Vec<(f32, f32)> = views.iter().map(|_| (120.0, 40.0)).collect();
    let l = layout_toasts(th, cfg, &views, &m, Rect::new(0.0, 0.0, 800.0, 600.0));
    (views, l)
}

fn run(st: &mut ToastStack, secs: f32) {
    let mut t = 0.0;
    while t < secs {
        st.step(1.0 / 60.0);
        t += 1.0 / 60.0;
    }
}

fn release(at: Point) -> Command {
    Command::Release { at }
}

#[test]
fn caps_visible_and_queues_the_rest() {
    let cfg = ToastConfig::default();
    let mut st = stack(true, cfg);
    for i in 0..5 {
        st.push(ToastSpec::new(format!("m{i}")));
    }
    let th = theme(true);
    assert_eq!(st.active(), 3);
    assert_eq!(st.queued(), 2);
    let (_, l) = lay(&st, &th, &cfg);
    assert_eq!(l.items.len(), 3);
}

#[test]
fn rects_stack_upward_without_overlap() {
    let cfg = ToastConfig::default();
    let th = theme(true);
    let mut st = stack(true, cfg);
    for i in 0..3 {
        st.push(ToastSpec::new(format!("m{i}")));
    }
    st.step(0.016);
    let (_, l) = lay(&st, &th, &cfg);
    let mut ys: Vec<f32> = l.items.iter().map(|i| i.rect.y).collect();
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for w in ys.windows(2) {
        assert!(w[1] - w[0] >= l.height + cfg.gap - 0.01);
    }
}

#[test]
fn expiry_promotes_queued_toast() {
    let cfg = ToastConfig {
        max_visible: 1,
        duration: 1.0,
        ..Default::default()
    };
    let mut st = stack(true, cfg);
    let a = st.push(ToastSpec::new("a"));
    let b = st.push(ToastSpec::new("b"));
    run(&mut st, 0.9);
    assert_eq!(st.views().len(), 1);
    assert_eq!(st.views()[0].id, a);
    run(&mut st, 0.3);
    assert!(st.take_events().contains(&ToastEvent::Expired(a)));
    assert_eq!(st.views().len(), 1);
    assert_eq!(st.views()[0].id, b);
    run(&mut st, 1.2);
    assert!(st.is_empty());
}

#[test]
fn reduced_motion_snaps_but_spring_animates() {
    let cfg = ToastConfig::default();
    let mut snap = stack(true, cfg);
    let mut live = stack(false, cfg);
    snap.push(ToastSpec::new("a"));
    live.push(ToastSpec::new("a"));
    assert_eq!(snap.views()[0].alpha, 1.0);
    assert!(live.views()[0].alpha < 1.0);
    snap.push(ToastSpec::new("b"));
    live.push(ToastSpec::new("b"));
    snap.step(0.001);
    live.step(0.001);
    assert!(snap.is_settled());
    assert!(!live.is_settled());
    run(&mut live, 3.0);
    assert!(live.is_settled());
}

#[test]
fn dismiss_removes_after_fade() {
    let cfg = ToastConfig::default();
    let mut st = stack(false, cfg);
    let id = st.push(ToastSpec::new("a"));
    run(&mut st, 1.0);
    assert!(st.dismiss(id));
    assert!(!st.dismiss(id));
    assert_eq!(st.active(), 0);
    run(&mut st, 2.0);
    assert!(st.is_empty());
}

#[test]
fn dismiss_cancels_queued() {
    let cfg = ToastConfig {
        max_visible: 1,
        ..Default::default()
    };
    let mut st = stack(true, cfg);
    st.push(ToastSpec::new("a"));
    let b = st.push(ToastSpec::new("b"));
    assert!(st.dismiss(b));
    assert_eq!(st.queued(), 0);
}

#[test]
fn pointer_hits_action_and_body() {
    let cfg = ToastConfig::default();
    let th = theme(true);
    let mut st = stack(true, cfg);
    let a = st.push(ToastSpec::new("Deleted").action("Undo"));
    let b = st.push(ToastSpec::new("Saved"));
    st.step(0.016);
    let (_, l) = lay(&st, &th, &cfg);
    let item = l.items.iter().find(|i| i.id == a).unwrap();
    let act = item.action.unwrap();
    let (x, y) = act.center();
    assert_eq!(
        st.pointer(&l, &release(Point { x, y })),
        Some(ToastEvent::Action(a))
    );
    let body = l.items.iter().find(|i| i.id == b).unwrap().rect;
    let (x, y) = body.center();
    assert_eq!(
        st.pointer(&l, &release(Point { x, y })),
        Some(ToastEvent::Dismissed(b))
    );
    assert_eq!(st.pointer(&l, &release(Point { x: -5.0, y: -5.0 })), None);
    st.step(0.016);
    assert!(st.is_empty());
}

#[test]
fn per_toast_duration_overrides_default() {
    let cfg = ToastConfig::default();
    let mut st = stack(true, cfg);
    st.push(ToastSpec::new("quick").duration(0.5));
    run(&mut st, 0.7);
    assert!(st.is_empty());
}

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, _size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * 9.0
    }
}

const LONG: &str = "Playback failed because the server could not start the stream for this title, try again in a moment";

#[test]
fn a_long_toast_wraps_inside_the_stack_rect_and_never_leaves_it() {
    let skin = Skin::new(Theme::cinema());
    for (w, h) in [(1280.0, 720.0), (390.0, 844.0)] {
        let cfg = ToastConfig {
            max_lines: 3,
            ..Default::default()
        };
        let mut st = ToastStack::new(&skin.theme, cfg);
        st.say(LONG);
        st.say("short");
        st.push(ToastSpec::new(LONG).action("Retry"));
        for _ in 0..200 {
            st.step(0.016);
        }
        let views = st.views();
        let m = measure_toasts_with(&mut Fake, &skin, &views);
        let bounds = Rect::new(0.0, 0.0, w, h);
        let l = layout_toasts(&skin.theme, &cfg, &views, &m, bounds);
        assert!(l.items.iter().any(|i| i.lines > 1), "wraps at {w}");
        for i in &l.items {
            assert!(i.rect.x >= 0.0 && i.rect.right() <= w + 0.01);
            assert!(i.rect.y >= 0.0 && i.rect.bottom() <= h);
            assert!(i.lines <= 3);
        }
        let mut ys: Vec<&ToastItem> = l.items.iter().collect();
        ys.sort_by(|a, b| a.rect.y.partial_cmp(&b.rect.y).unwrap());
        for p in ys.windows(2) {
            assert!(
                p[0].rect.bottom() <= p[1].rect.y + 0.01,
                "no overlap at {w}"
            );
        }
        let mut p = Painter::new(w, h);
        toast_stack(&mut p, &skin, &views, &l);
        for (text, x, y, bw, bh) in p.text_boxes() {
            let inside = l.items.iter().any(|i| {
                x >= i.rect.x - 0.01
                    && x + bw <= i.rect.right() + 4.01
                    && y >= i.rect.y - 0.01
                    && y + bh <= i.rect.bottom() + 0.5
            });
            assert!(inside, "{text} leaves the stack at {w}");
        }
    }
}

#[test]
fn painted_lines_equal_broken_lines_for_awkward_text() {
    let skin = Skin::new(Theme::cinema());
    let cjk = "再生に失敗しました。サーバーがこのタイトルのストリームを開始できませんでした。しばらくしてからもう一度お試しください";
    let nospace = "x".repeat(150);
    let words = "internationalization incomprehensibilities a b supercalifragilisticexpialidocious_and_more tail";
    for text in [cjk, nospace.as_str(), words] {
        for (w, h) in [(1280.0, 720.0), (390.0, 844.0)] {
            let cfg = ToastConfig {
                max_lines: 4,
                ..Default::default()
            };
            let mut st = ToastStack::new(&skin.theme, cfg);
            st.push(ToastSpec::new(text).action("Retry"));
            for _ in 0..200 {
                st.step(0.016);
            }
            let views = st.views();
            let m = measure_toasts_with(&mut Fake, &skin, &views);
            let bounds = Rect::new(0.0, 0.0, w, h);
            let l = glass_bench_ui::toast::layout_toasts_broken(
                &mut Fake, &skin, &cfg, &views, &m, bounds,
            );
            let item = &l.items[0];
            assert_eq!(item.lines, item.broken.len());
            assert!(item.lines > 1 && item.lines <= 4);
            let mut p = Painter::new(w, h);
            toast_stack(&mut p, &skin, &views, &l);
            let boxes = p.text_boxes();
            let painted = boxes.iter().filter(|b| b.0 != "Retry").count();
            assert_eq!(painted, item.lines, "{text} at {w}");
            assert!(item.rect.x >= 0.0 && item.rect.right() <= w + 0.01);
            assert!(item.rect.y >= 0.0 && item.rect.bottom() <= h);
            for (t, x, y, bw, bh) in boxes {
                assert!(x >= item.rect.x - 0.01, "{t}");
                assert!(x + bw <= item.rect.right() + 4.01, "{t}");
                assert!(
                    y >= item.rect.y - 0.01 && y + bh <= item.rect.bottom() + 0.5,
                    "{t}"
                );
            }
        }
    }
}

#[test]
fn single_line_is_the_default_and_keeps_the_old_height() {
    let skin = Skin::new(Theme::cinema());
    let cfg = ToastConfig::default();
    let mut st = ToastStack::new(&skin.theme, cfg);
    st.say(LONG);
    let views = st.views();
    let m = measure_toasts_with(&mut Fake, &skin, &views);
    let l = layout_toasts(
        &skin.theme,
        &cfg,
        &views,
        &m,
        Rect::new(0.0, 0.0, 390.0, 844.0),
    );
    assert_eq!(l.items[0].lines, 1);
    assert_eq!(l.items[0].rect.h, toast_height(&skin.theme));
}
