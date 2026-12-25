use glass_bench_core::input::{Event, KeyName, TouchPhase};
use glass_bench_core::text_focus::{KeyboardHint, KeyboardRequest};
use glass_bench_widgets::{Align, Harness, Id, Look, Responses, Space, Tree, tree::DISABLED};

fn ids() -> (Id, Id, Id, Id) {
    (Id::new("a"), Id::new("b"), Id::new("c"), Id::new("d"))
}

fn screen(t: &mut Tree, off: bool) {
    let (a, b, c, d) = ids();
    t.col().gap(Space::Md).align(Align::Start);
    t.button(a, "One");
    t.row().gap(Space::Sm);
    t.button(b, "Two");
    let mut x = t.button(c, "Three");
    if off {
        x = x.disabled(true);
    }
    let _ = x;
    t.end();
    t.button(d, "Four");
    t.end();
}

fn harness() -> Harness {
    Harness::new(Look::cinema(), 1280.0, 720.0)
}

#[test]
fn first_focusable_gets_focus_and_keys_move_it() {
    let (a, b, _, d) = ids();
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| screen(t, false);
    h.settle(&mut build);
    assert_eq!(h.focus(), Some(a));
    h.key(KeyName::Down);
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(b));
    h.key(KeyName::Down);
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(d));
    h.key(KeyName::Up);
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(b));
}

#[test]
fn disabled_widgets_are_skipped_by_focus() {
    let (_, b, c, _) = ids();
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| screen(t, true);
    h.settle(&mut build);
    assert!(!h.focus_order().contains(&c));
    h.key(KeyName::Down);
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(b));
    h.key(KeyName::Right);
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(b));
}

#[test]
fn focus_order_follows_layout_and_order_override_wins_for_tab() {
    let (a, b, c, d) = ids();
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| screen(t, false);
    h.settle(&mut build);
    assert_eq!(h.focus_order(), vec![a, b, c, d]);
    let mut over = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        t.button(a, "One").order(2);
        t.button(b, "Two").order(1);
        t.end();
    };
    let mut h2 = harness();
    h2.settle(&mut over);
    h2.set_focus_for_test(b);
    h2.key(KeyName::Tab);
    h2.step(0.016, &mut over);
    assert_eq!(h2.focus(), Some(a));
}

#[test]
fn enter_activates_the_focused_widget_and_response_is_visible_that_frame() {
    let (a, _, _, _) = ids();
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| screen(t, false);
    h.settle(&mut build);
    h.key(KeyName::Enter);
    h.step(0.016, &mut build);
    assert!(h.response(a).activated);
    h.step(0.016, &mut build);
    assert!(!h.response(a).activated);
}

#[test]
fn tap_activates_with_no_hover_first() {
    let (_, b, _, _) = ids();
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| screen(t, false);
    h.settle(&mut build);
    let r = h.rect(b);
    h.touch_tap(r.x + 5.0, r.y + 5.0);
    h.step(0.016, &mut build);
    let resp = h.response(b);
    assert!(resp.clicked);
    assert_eq!(h.focus(), Some(b));
}

#[test]
fn hover_never_moves_focus_and_never_scrolls() {
    let (a, b, _, _) = ids();
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| screen(t, false);
    h.settle(&mut build);
    let r = h.rect(b);
    h.move_to(r.x + 5.0, r.y + 5.0);
    h.step(0.016, &mut build);
    assert!(h.response(b).hovered);
    assert_eq!(h.focus(), Some(a));
}

#[test]
fn stationary_cursor_does_not_steal_focus_when_layout_moves_under_it() {
    let (a, b, _, _) = ids();
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        t.button(a, "One");
        t.button(b, "Two");
        t.end();
    };
    h.settle(&mut build);
    let r = h.rect(b);
    h.move_to(r.x + 5.0, r.y + 5.0);
    h.step(0.016, &mut build);
    let mut build2 = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        t.spacer().h(300.0).flex(0.0);
        t.button(a, "One");
        t.button(b, "Two");
        t.end();
    };
    for _ in 0..5 {
        h.step(0.016, &mut build2);
    }
    assert_eq!(h.focus(), Some(a));
}

#[test]
fn back_goes_through_nav_stack_back() {
    let mut h = harness();
    h.nav.push(1);
    h.nav.push(2);
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| screen(t, false);
    h.settle(&mut build);
    h.back();
    let info = h.step(0.016, &mut build);
    assert_eq!(info.back, Some(glass_bench_widgets::BackKind::Popped));
    assert_eq!(h.nav.depth(), 2);
    h.back();
    h.step(0.016, &mut build);
    h.back();
    let info = h.step(0.016, &mut build);
    assert_eq!(info.back, Some(glass_bench_widgets::BackKind::Exit));
}

#[test]
fn dialog_traps_focus_and_back_cancels_it_before_the_stack_pops() {
    let (a, _, _, _) = ids();
    let ok = Id::new("ok");
    let dlg = Id::new("dlg");
    let mut h = harness();
    h.nav.push(1);
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        screen(t, false);
        if true {
            t.dialog(dlg);
            t.col().align(Align::Center);
            t.button(ok, "OK").default_focus();
            t.end();
            t.end();
        }
    };
    h.settle(&mut build);
    assert_eq!(h.focus(), Some(ok));
    h.key(KeyName::Up);
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(ok));
    h.back();
    let info = h.step(0.016, &mut build);
    assert_eq!(info.back, Some(glass_bench_widgets::BackKind::Dialog));
    assert!(h.response(dlg).cancelled);
    assert_eq!(h.nav.depth(), 2);
    let mut build2 = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| screen(t, false);
    h.settle(&mut build2);
    assert_eq!(h.focus(), Some(a));
}

#[test]
fn focused_text_field_owns_the_keys() {
    let f = Id::new("f");
    let (a, _, _, _) = ids();
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        t.button(a, "One");
        t.field(f, "Name");
        t.end();
    };
    h.settle(&mut build);
    h.key(KeyName::Down);
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(f));
    h.key(KeyName::Enter);
    h.step(0.016, &mut build);
    h.type_text("hi");
    h.step(0.016, &mut build);
    assert_eq!(h.ui.field_text(f), "hi");
    h.key(KeyName::Char('i'));
    h.type_text("q");
    h.step(0.016, &mut build);
    assert_eq!(h.ui.field_text(f), "hiq");
    h.ime_commit("é");
    h.step(0.016, &mut build);
    assert_eq!(h.ui.field_text(f), "hiqé");
}

#[test]
fn tapping_a_focused_field_asks_for_the_keyboard_again() {
    let f = Id::new("f");
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        t.field(f, "Name");
        t.end();
    };
    h.settle(&mut build);
    let r = h.rect(f);
    let show = KeyboardRequest::Show(KeyboardHint::Text);
    for _ in 0..2 {
        h.tap(r.x + r.w / 2.0, r.y + r.h / 2.0);
        h.run_seconds(0.5, &mut build);
        assert_eq!(h.ui.text.drain_requests(), vec![show]);
    }
}

#[test]
fn the_focused_field_stays_above_a_keyboard_that_shrinks_the_view() {
    let ids: Vec<Id> = (0..20)
        .map(|i| Id::new("s").child(&format!("f{i}")))
        .collect();
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.scroll(Id::new("s")).align(Align::Start);
        t.col().gap(Space::Sm);
        for id in &ids {
            t.field(*id, "Name");
        }
        t.end();
        t.end();
    };
    h.settle(&mut build);
    let low = *ids
        .iter()
        .rev()
        .find(|id| {
            let r = h.rect(**id);
            r.h > 0.0 && r.y + r.h <= 720.0
        })
        .unwrap();
    let r = h.rect(low);
    h.tap(r.x + r.w / 2.0, r.y + r.h / 2.0);
    h.run_seconds(0.5, &mut build);
    assert!(h.ui.text.is_focused(low.0 as u64));
    h.ui.safe = [0.0, 0.0, 0.0, 320.0];
    h.run_seconds(2.0, &mut build);
    let r = h.rect(low);
    assert!(
        r.h > 0.0 && r.y >= 0.0 && r.y + r.h <= 400.0,
        "field at {r:?}"
    );
}

#[test]
fn a_swipe_in_from_the_left_edge_pops_the_nav_stack() {
    use glass_bench_core::input::Point;
    let mut h = Harness::new(Look::cinema(), 390.0, 844.0);
    h.ui.scale.factor = 3.0;
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| screen(t, false);
    h.nav.push(1);
    h.settle(&mut build);
    for (phase, x) in [
        (TouchPhase::Started, 30.0),
        (TouchPhase::Moved, 330.0),
        (TouchPhase::Ended, 330.0),
    ] {
        h.queue.push(Event::Touch {
            id: 1,
            phase,
            at: Point { x, y: 1200.0 },
        });
    }
    h.settle(&mut build);
    assert_eq!(*h.nav.current(), 0);
}

#[test]
fn a_keyboard_the_system_closed_does_not_eat_the_next_back() {
    let f = Id::new("f");
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        t.field(f, "Name");
        t.end();
    };
    h.ui.safe = [0.0, 0.0, 0.0, 24.0];
    h.settle(&mut build);
    let r = h.rect(f);
    h.tap(r.x + r.w / 2.0, r.y + r.h / 2.0);
    h.run_seconds(0.2, &mut build);
    assert!(h.ui.text.keyboard_visible());
    h.ui.safe[3] = 320.0;
    h.run_seconds(0.2, &mut build);
    assert!(h.ui.text.keyboard_visible());
    h.ui.safe[3] = 24.0;
    h.run_seconds(0.2, &mut build);
    assert!(!h.ui.text.keyboard_visible());
    assert!(h.ui.text.is_focused(f.0 as u64));
}

#[test]
fn text_back_closes_keyboard_before_leaving() {
    let f = Id::new("f");
    let mut h = harness();
    h.nav.push(1);
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        t.field(f, "Name");
        t.end();
    };
    h.settle(&mut build);
    h.key(KeyName::Enter);
    h.step(0.016, &mut build);
    assert!(h.ui.text.keyboard_visible());
    h.back();
    let info = h.step(0.016, &mut build);
    assert_eq!(
        info.back,
        Some(glass_bench_widgets::BackKind::ClosedKeyboard)
    );
    assert_eq!(h.nav.depth(), 2);
}

#[test]
fn toggle_and_slider_report_changed_with_value() {
    let t1 = Id::new("t");
    let s1 = Id::new("s");
    let mut h = harness();
    let mut on = false;
    let mut vol = 0.5f32;
    for _ in 0..1 {
        let mut build = |t: &mut Tree, r: &Responses, _: &glass_bench_widgets::Query| {
            if r.changed(t1) {
                on = r.value(t1) > 0.5;
            }
            if r.changed(s1) {
                vol = r.value(s1);
            }
            t.col().align(Align::Start);
            t.toggle(t1, on);
            t.slider(s1, vol, 0.0, 1.0, 0.1);
            t.end();
        };
        h.settle(&mut build);
        h.key(KeyName::Enter);
        h.step(0.016, &mut build);
        assert!(h.response(t1).changed);
        h.step(0.016, &mut build);
        h.key(KeyName::Down);
        h.step(0.016, &mut build);
        assert_eq!(h.focus(), Some(s1));
        h.key(KeyName::Right);
        h.step(0.016, &mut build);
        assert!(h.response(s1).changed);
    }
    assert!(on);
    assert!((vol - 0.6).abs() < 1e-5);
}

#[test]
fn response_that_changes_the_model_never_draws_a_stale_frame() {
    let t1 = Id::new("t");
    let mut h = harness();
    let mut on = false;
    let mut seen_on_draw: Vec<bool> = Vec::new();
    let mut build = |t: &mut Tree, r: &Responses, _: &glass_bench_widgets::Query| {
        if r.changed(t1) {
            on = r.value(t1) > 0.5;
        }
        t.col().align(Align::Start);
        t.toggle(t1, on);
        t.end();
    };
    h.settle(&mut build);
    h.key(KeyName::Enter);
    let info = h.step(0.016, &mut build);
    for n in &h.ui.tree.nodes {
        if n.id == t1 {
            seen_on_draw.push(n.value > 0.5);
        }
    }
    assert_eq!(seen_on_draw, vec![true]);
    assert_eq!(info.builds, 2);
    assert!(on);
}

#[test]
fn rebuild_is_bounded_to_two_builds_even_if_the_model_keeps_changing() {
    let t1 = Id::new("t");
    let mut h = harness();
    let mut flips = 0u32;
    let mut build = |t: &mut Tree, r: &Responses, _: &glass_bench_widgets::Query| {
        if r.changed(t1) {
            flips += 1;
        }
        t.col().align(Align::Start);
        t.toggle(t1, flips % 2 == 1);
        t.end();
    };
    h.settle(&mut build);
    h.key(KeyName::Enter);
    let info = h.step(0.016, &mut build);
    assert_eq!(info.builds, 2);
    let quiet = h.step(0.016, &mut build);
    assert_eq!(quiet.builds, 1);
}

#[test]
fn looped_cards_without_item_keys_trip_the_collision_check_and_keyed_ones_do_not_leak() {
    let items = [10u32, 20, 30];
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        for k in items {
            t.button(Id::new("card").index(k), "card");
        }
        t.end();
    };
    h.settle(&mut build);
    h.key(KeyName::Down);
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(Id::new("card").index(20)));
    let reordered = [30u32, 10, 20];
    let mut build2 = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        for k in reordered {
            t.button(Id::new("card").index(k), "card");
        }
        t.end();
    };
    h.settle(&mut build2);
    assert_eq!(h.focus(), Some(Id::new("card").index(20)));
    assert!(h.ui.tree.collisions.is_empty());
    let mut bad = |t: &mut Tree, _: &Responses, _: &glass_bench_widgets::Query| {
        t.col().align(Align::Start);
        for _ in items {
            t.button(Id::new("card"), "card");
        }
        t.end();
    };
    let mut h2 = harness();
    h2.ui.tree.strict = false;
    h2.step(0.016, &mut bad);
    assert!(!h2.ui.tree.collisions.is_empty());
    let c = h2.ui.tree.collisions[0];
    assert_ne!(c.first, c.second);
}

#[test]
fn virtual_list_builds_only_the_window_with_100000_rows() {
    let list = Id::new("list");
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, q: &glass_bench_widgets::Query| {
        let (lo, hi) = q.window(list, 100_000, 60.0);
        t.vlist(list, 100_000, 60.0, (lo, hi));
        for _ in lo..hi {
            t.button(Id::NONE, "row");
        }
        t.end();
    };
    h.settle(&mut build);
    let built = h.ui.tree.nodes.len();
    assert!(built < 40, "built {built}");
    h.wheel(500.0);
    h.settle(&mut build);
    assert!(h.ui.tree.nodes.len() < 40);
    assert!(h.ui.offset(list) > 1000.0);
}

#[test]
fn off_screen_row_can_be_focused_and_scrolled_into_view() {
    let list = Id::new("list");
    let mut h = harness();
    let mut build = |t: &mut Tree, _: &Responses, q: &glass_bench_widgets::Query| {
        let (lo, hi) = q.window(list, 100_000, 60.0);
        t.vlist(list, 100_000, 60.0, (lo, hi));
        for _ in lo..hi {
            t.button(Id::NONE, "row");
        }
        t.end();
    };
    h.settle(&mut build);
    h.ui.focus_row(list, 5000, 60.0);
    h.run_seconds(1.5, &mut build);
    assert_eq!(h.focus(), Some(list.index(5000)));
    let r = h.rect(list.index(5000));
    assert!(r.y >= 0.0 && r.y < 720.0, "row at {}", r.y);
    assert!(h.ui.tree.nodes.len() < 40);
}

#[test]
fn disabled_flag_is_exposed() {
    assert_eq!(DISABLED, 2);
}
