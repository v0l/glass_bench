#![allow(unsafe_code)]

use glass_bench_widgets::{Align, Harness, Id, Look, Query, Responses, Space, Tree};

#[allow(dead_code)]
mod counting {
    include!("../../glass_bench/examples/common/counting.rs");
}
use counting::{Counting, allocs};

#[global_allocator]
static A: Counting = Counting;

fn settings(t: &mut Tree) {
    t.col().gap(Space::Md).pad(Space::Lg).align(Align::Start);
    t.label("Settings").role(glass_bench_widgets::Role::Title);
    t.col()
        .gap(Space::Sm)
        .surface(glass_bench_widgets::Surface::Panel);
    for i in 0..3u32 {
        t.row().gap(Space::Md).align(Align::Center);
        t.label("Row label");
        t.spacer();
        match i {
            0 => {
                t.toggle(Id::new("toggle"), true);
            }
            1 => {
                t.segmented(Id::new("seg"), "Low\nMedium\nHigh", 1);
            }
            _ => {
                t.slider(Id::new("vol"), 0.4, 0.0, 1.0, 0.1).w(300.0);
            }
        }
        t.end();
    }
    t.end();
    t.grid(4).gap(Space::Md);
    for i in 0..8u32 {
        t.button(Id::new("card").index(i), "Card");
    }
    t.end();
    t.end();
}

fn run_frames(
    h: &mut Harness,
    _name: &str,
    build: &mut dyn FnMut(&mut Tree, &Responses, &Query),
) -> Vec<u64> {
    let mut per = Vec::new();
    for _ in 0..12 {
        let before = allocs();
        h.step(1.0 / 60.0, build);
        h.ui.paint_ops();
        per.push(allocs() - before);
    }
    per
}

#[test]
fn steady_state_frames_allocate_nothing() {
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| settings(t);
    let a = run_frames(&mut h, "settings", &mut build);
    assert!(
        a[3..].iter().all(|n| *n == 0),
        "settings sketch allocs {a:?}"
    );

    let list = Id::new("list");
    let mut h2 = Harness::new(Look::cinema(), 1280.0, 720.0);
    let mut build2 = |t: &mut Tree, _: &Responses, q: &Query| {
        let (lo, hi) = q.window(list, 2000, 56.0);
        t.vlist(list, 2000, 56.0, (lo, hi));
        for _ in lo..hi {
            t.button(Id::NONE, "Row");
        }
        t.end();
    };
    let b = run_frames(&mut h2, "list", &mut build2);
    assert!(b[3..].iter().all(|n| *n == 0), "2000 row list allocs {b:?}");

    let mut h3 = Harness::new(Look::cinema(), 1280.0, 720.0);
    let mut build3 = |t: &mut Tree, _: &Responses, q: &Query| {
        let (lo, hi) = q.window(list, 2000, 56.0);
        t.stack();
        t.vlist(list, 2000, 56.0, (lo, hi));
        for _ in lo..hi {
            t.button(Id::NONE, "Row");
        }
        t.end();
        t.scroll_indicator(Id::new("bar"), list, false);
        t.scroll_indicator(Id::new("hbar"), list, true);
        t.end();
    };
    let c = run_frames(&mut h3, "indicator", &mut build3);
    assert!(c[3..].iter().all(|n| *n == 0), "indicator allocs {c:?}");
    h3.wheel(5.0);
    let d = run_frames(&mut h3, "indicator_moving", &mut build3);
    assert!(
        d[6..].iter().all(|n| *n == 0),
        "moving indicator allocs {d:?}"
    );
}

#[test]
fn an_end_anchored_list_allocates_nothing_in_steady_state() {
    let list = Id::new("list");
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    h.ui.set_end_anchor(list, true);
    let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
        let (lo, hi) = q.window(list, 2000, 56.0);
        t.vlist(list, 2000, 56.0, (lo, hi));
        for _ in lo..hi {
            t.button(Id::NONE, "Row");
        }
        t.end();
    };
    let a = run_frames(&mut h, "end_anchor", &mut build);
    assert!(a[3..].iter().all(|n| *n == 0), "idle allocs {a:?}");
    h.ui.focus_row(list, 1999, 56.0);
    let b = run_frames(&mut h, "end_anchor_moving", &mut build);
    assert!(b[6..].iter().all(|n| *n == 0), "moving allocs {b:?}");
}

#[test]
fn settings_screen_with_every_new_kind_allocates_nothing() {
    use glass_bench_core::settings::{Category, Row, Section, SettingsModel};
    let mut s = glass_bench_widgets::SettingsScreen::new(SettingsModel::new(vec![
        Category::sections(
            "sys",
            "System",
            vec![
                Section::new(
                    "About",
                    vec![
                        Row::info("ver", "Version", "1.2").detail("Build 40"),
                        Row::picker("lang", "Language", &["English", "Irish"], 0),
                    ],
                ),
                Section::new(
                    "Update",
                    vec![
                        Row::link("upd", "Updates", vec![]).value("Up to date"),
                        Row::number("vol", "Volume", 5.0, 0.0, 10.0, 1.0).unit("dB"),
                        Row::custom("card", "Card"),
                    ],
                ),
            ],
        )
        .icon("gear")
        .summary("Version"),
    ]));
    s.fill = false;
    s.open("sys");
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        let n = s.row_count();
        s.build_with(t, (0, n), &mut |t, _, id| {
            t.card(id).h(40.0);
            t.label("Mine");
            t.end();
        });
    };
    let a = run_frames(&mut h, "settingsrich", &mut build);
    assert!(a[3..].iter().all(|n| *n == 0), "rich settings allocs {a:?}");
}

#[test]
fn two_pane_settings_allocates_nothing_in_steady_state() {
    use glass_bench_core::settings::{Category, Row, SettingsModel};
    let mut s = glass_bench_widgets::SettingsScreen::new(SettingsModel::new(vec![
        Category::new("a", "A", vec![Row::toggle("x", "X", true)])
            .icon("video")
            .summary("On"),
        Category::new("b", "B", vec![Row::toggle("y", "Y", false)]).icon("audio"),
    ]));
    s.fill = false;
    s.set_columns(true);
    let mut h = Harness::new(Look::cinema().with_glass_rows(), 1280.0, 720.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        let n = s.row_count();
        s.build(t, (0, n));
    };
    let a = run_frames(&mut h, "twopane", &mut build);
    assert!(a[3..].iter().all(|n| *n == 0), "two pane allocs {a:?}");
}

#[test]
fn an_open_drawer_allocates_nothing_in_steady_state() {
    use glass_bench_widgets::{Drawer, DrawerSpec};
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    let mut d = Drawer::new(Id::new("drawer"));
    let theme = h.ui.look.theme;
    d.open(&theme);
    h.ui.set_end_anchor(d.list_id(), true);
    let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
        d.apply(r, &theme);
        let spec = DrawerSpec::new("Queue", 2000, 56.0)
            .sub_line("Up next")
            .meter(0.4)
            .row_gap(6.0);
        d.build(t, q, &theme, &spec, &mut |t, _| {
            t.list_row(Id::NONE).h(50.0);
            t.label("Item").flex(1.0);
            t.end();
        });
    };
    for _ in 0..60 {
        h.step(1.0 / 60.0, &mut build);
    }
    let a = run_frames(&mut h, "drawer", &mut build);
    assert!(a[3..].iter().all(|n| *n == 0), "drawer allocs {a:?}");
    h.wheel(5.0);
    let b = run_frames(&mut h, "drawer_moving", &mut build);
    assert!(b[6..].iter().all(|n| *n == 0), "moving drawer allocs {b:?}");
}

#[test]
fn settings_screen_steady_frames_allocate_nothing() {
    use glass_bench_core::settings::{Category, Row, SettingsModel};
    let mut s = glass_bench_widgets::SettingsScreen::new(SettingsModel::new(vec![Category::new(
        "display",
        "Display",
        vec![
            Row::toggle("hdr", "HDR", true),
            Row::choice("q", "Quality", &["Low", "High"], 1),
            Row::number("vol", "Volume", 3.0, 0.0, 10.0, 1.0),
        ],
    )]));
    s.fill = false;
    s.open("display");
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        let n = s.row_count();
        s.build(t, (0, n));
    };
    let a = run_frames(&mut h, "settingsscreen", &mut build);
    assert!(
        a[3..].iter().all(|n| *n == 0),
        "settings screen allocs {a:?}"
    );
}
