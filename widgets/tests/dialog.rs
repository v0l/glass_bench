use glass_bench_core::input::KeyName;
use glass_bench_widgets::{Align, BackKind, Harness, Id, Look, Query, Responses, Space, Tree};

fn page(t: &mut Tree) {
    t.col().gap(Space::Md).align(Align::Start);
    t.button(Id::new("a"), "A");
    t.button(Id::new("b"), "B");
    t.end();
}

fn dialog(t: &mut Tree, dismissable: bool) {
    let mut d = t.dialog(Id::new("dlg"));
    if dismissable {
        d = d.dismissable();
    }
    let _ = d;
    t.panel().gap(Space::Sm).w(300.0).h(160.0);
    t.label("Reset?");
    t.row().gap(Space::Sm);
    t.button(Id::new("cancel"), "Cancel");
    t.button(Id::new("ok"), "OK").default_focus();
    t.end();
    t.end();
    t.end();
}

fn with_dialog(t: &mut Tree, open: bool, dismissable: bool) {
    page(t);
    if open {
        dialog(t, dismissable);
    }
}

#[test]
fn dialog_takes_default_focus_and_traps_every_navigation_key() {
    let mut open = true;
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| with_dialog(t, open, false);
    h.settle(&mut build);
    assert_eq!(h.focus(), Some(Id::new("ok")));
    for k in [
        KeyName::Up,
        KeyName::Down,
        KeyName::Tab,
        KeyName::Home,
        KeyName::End,
    ] {
        h.key(k);
        h.step(0.016, &mut build);
        assert!(
            [Id::new("ok"), Id::new("cancel")].contains(&h.focus().unwrap()),
            "{k:?} left the dialog"
        );
    }
    h.key(KeyName::Left);
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(Id::new("cancel")));
    open = false;
    let _ = open;
}

#[test]
fn back_closes_the_dialog_before_the_stack_pops_and_focus_returns() {
    let mut open = true;
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    h.nav.push(1);
    h.settle(&mut |t: &mut Tree, _: &Responses, _: &Query| with_dialog(t, true, false));
    h.back();
    let info = h.step(0.016, &mut |t: &mut Tree, _: &Responses, _: &Query| {
        with_dialog(t, true, false)
    });
    assert_eq!(info.back, Some(BackKind::Dialog));
    assert!(h.response(Id::new("dlg")).cancelled);
    assert_eq!(h.nav.depth(), 2);
    open = false;
    let mut closed = |t: &mut Tree, _: &Responses, _: &Query| with_dialog(t, open, false);
    h.settle(&mut closed);
    assert_eq!(h.focus(), Some(Id::new("a")));
    h.back();
    let info = h.step(0.016, &mut closed);
    assert_eq!(info.back, Some(BackKind::Popped));
}

#[test]
fn focus_returns_to_the_widget_that_had_it_before_the_dialog() {
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    let mut closed = |t: &mut Tree, _: &Responses, _: &Query| with_dialog(t, false, false);
    h.settle(&mut closed);
    h.key(KeyName::Down);
    h.step(0.016, &mut closed);
    assert_eq!(h.focus(), Some(Id::new("b")));
    let mut open = |t: &mut Tree, _: &Responses, _: &Query| with_dialog(t, true, false);
    h.settle(&mut open);
    assert_eq!(h.focus(), Some(Id::new("ok")));
    h.settle(&mut closed);
    assert_eq!(h.focus(), Some(Id::new("b")));
}

#[test]
fn tap_on_the_scrim_does_not_reach_the_page_and_keeps_a_confirm_dialog_open() {
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| with_dialog(t, true, false);
    h.settle(&mut build);
    let under = h.rect(Id::new("a"));
    h.tap(under.x + 4.0, under.y + 4.0);
    h.step(0.016, &mut build);
    assert!(!h.response(Id::new("a")).clicked);
    assert!(!h.response(Id::new("dlg")).cancelled);
    assert_eq!(h.focus(), Some(Id::new("ok")));
}

#[test]
fn tap_on_the_scrim_cancels_a_dismissable_dialog() {
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| with_dialog(t, true, true);
    h.settle(&mut build);
    let under = h.rect(Id::new("a"));
    h.tap(under.x + 4.0, under.y + 4.0);
    h.step(0.016, &mut build);
    assert!(h.response(Id::new("dlg")).cancelled);
    assert!(!h.response(Id::new("a")).clicked);
}

#[test]
fn tap_inside_the_dialog_panel_does_not_cancel_it() {
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| with_dialog(t, true, true);
    h.settle(&mut build);
    let ok = h.rect(Id::new("ok"));
    h.tap(ok.x + 2.0, ok.y + 2.0);
    h.step(0.016, &mut build);
    assert!(h.response(Id::new("ok")).clicked);
    assert!(!h.response(Id::new("dlg")).cancelled);
}

#[test]
fn dialog_is_centered_and_buttons_stay_inside_the_panel_on_a_phone() {
    let mut h = Harness::new(Look::cinema(), 360.0, 640.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.dialog(Id::new("dlg"));
        t.panel().gap(Space::Sm).w(300.0);
        t.label("Reset?");
        t.col().gap(Space::Sm);
        t.button(Id::new("cancel"), "Cancel");
        t.button(Id::new("ok"), "OK").default_focus();
        t.end();
        t.end();
        t.end();
    };
    h.settle(&mut build);
    for id in ["ok", "cancel"] {
        let r = h.rect(Id::new(id));
        assert!(r.x >= 30.0 && r.right() <= 330.0, "{id} {r:?}");
    }
    let panel = h.ui.tree.nodes[h.ui.tree.find(Id::new("dlg")).unwrap() as usize + 1].rect;
    assert!(((panel.x + panel.w * 0.5) - 180.0).abs() < 0.5);
    assert!(((panel.y + panel.h * 0.5) - 320.0).abs() < 0.5);
}
