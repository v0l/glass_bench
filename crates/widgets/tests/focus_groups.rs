use glass_bench_core::input::KeyName;
use glass_bench_widgets::{Harness, Id, Look, Query, Responses, Tree};

const A1: Id = Id::new("a1");
const A2: Id = Id::new("a2");
const A3: Id = Id::new("a3");
const B1: Id = Id::new("b1");
const B2: Id = Id::new("b2");

fn two_panes(grouped: bool) -> impl FnMut(&mut Tree, &Responses, &Query) {
    move |t: &mut Tree, _: &Responses, _: &Query| {
        t.row().gap(glass_bench_widgets::Space::Md);
        let left = t.col().gap(glass_bench_widgets::Space::Sm);
        if grouped {
            left.focus_group();
        }
        t.button(A1, "A1");
        t.button(A2, "A2");
        t.button(A3, "A3");
        t.end();
        let right = t.col().gap(glass_bench_widgets::Space::Sm);
        if grouped {
            right.focus_group();
        }
        t.button(B1, "B1");
        t.button(B2, "B2");
        t.end();
        t.end();
    }
}

fn rig(grouped: bool) -> Harness {
    let mut h = Harness::new(Look::cinema(), 600.0, 400.0);
    let mut build = two_panes(grouped);
    for _ in 0..4 {
        h.step(1.0 / 60.0, &mut build);
    }
    h
}

fn press(h: &mut Harness, grouped: bool, key: KeyName, n: usize) {
    let mut build = two_panes(grouped);
    for _ in 0..n {
        h.key(key);
        for _ in 0..3 {
            h.step(1.0 / 60.0, &mut build);
        }
    }
}

#[test]
fn down_stays_inside_the_group_that_has_focus() {
    let mut h = rig(true);
    h.set_focus_for_test(A1);
    press(&mut h, true, KeyName::Down, 6);
    assert_eq!(h.ui.focus(), Some(A3));
}

#[test]
fn up_stays_inside_the_group_that_has_focus() {
    let mut h = rig(true);
    h.set_focus_for_test(B2);
    press(&mut h, true, KeyName::Up, 6);
    assert_eq!(h.ui.focus(), Some(B1));
}

#[test]
fn right_at_the_edge_of_a_group_hops_to_the_next_group_and_left_hops_back() {
    let mut h = rig(true);
    h.set_focus_for_test(A2);
    press(&mut h, true, KeyName::Right, 1);
    assert_eq!(
        h.ui.focus(),
        Some(B2),
        "right lands on the cell level with the one we left"
    );
    press(&mut h, true, KeyName::Up, 1);
    assert_eq!(h.ui.focus(), Some(B1));
    press(&mut h, true, KeyName::Left, 1);
    assert_eq!(
        h.ui.focus(),
        Some(A2),
        "left returns to the cell the left group had focus on"
    );
    h.set_focus_for_test(A3);
    press(&mut h, true, KeyName::Right, 1);
    assert_eq!(
        h.ui.focus(),
        Some(B1),
        "a group that was visited before gives back the cell that had focus in it"
    );
}

#[test]
fn a_hop_with_nothing_beyond_stays_put() {
    let mut h = rig(true);
    h.set_focus_for_test(B1);
    press(&mut h, true, KeyName::Right, 2);
    assert_eq!(h.ui.focus(), Some(B1));
    h.set_focus_for_test(A1);
    press(&mut h, true, KeyName::Left, 2);
    assert_eq!(h.ui.focus(), Some(A1));
}

#[test]
fn tab_walks_one_group_then_the_next() {
    let mut h = rig(true);
    h.set_focus_for_test(A1);
    let mut build = two_panes(true);
    let mut seen = vec![h.ui.focus()];
    for _ in 0..4 {
        h.key(KeyName::Tab);
        for _ in 0..3 {
            h.step(1.0 / 60.0, &mut build);
        }
        seen.push(h.ui.focus());
    }
    assert_eq!(seen, vec![Some(A1), Some(A2), Some(A3), Some(B1), Some(B2)]);
}

#[test]
fn without_groups_the_old_whole_screen_navigation_is_unchanged() {
    let mut h = rig(false);
    h.set_focus_for_test(A1);
    press(&mut h, false, KeyName::Right, 1);
    assert_eq!(
        h.ui.focus(),
        Some(B1),
        "right still crosses the row with no groups"
    );
}
