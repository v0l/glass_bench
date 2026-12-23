use glass_bench_core::settings::{Category, Row, SettingsModel};
use glass_bench_ui::Glyph;
use glass_bench_widgets::settings::{Page, SettingsScreen, category_id, row_id};
use glass_bench_widgets::{DrawOp, Harness, Look, Query, Responses, SettingsChange, Tree};

fn model() -> SettingsModel {
    SettingsModel::new(vec![
        Category::new(
            "video",
            "Video",
            vec![
                Row::toggle("hdr", "HDR", true),
                Row::choice("mode", "Mode", &["Auto", "4K"], 0),
            ],
        )
        .icon("video")
        .summary("Auto"),
        Category::new("audio", "Audio", vec![Row::toggle("night", "Night", false)])
            .icon("audio")
            .summary("Stereo"),
    ])
}

struct Rig {
    s: SettingsScreen,
    h: Harness,
}

fn rig(w: f32, h: f32) -> Rig {
    let mut s = SettingsScreen::new(model());
    s.set_columns(true);
    let mut r = Rig {
        s,
        h: Harness::new(Look::cinema().with_glass_rows(), w, h),
    };
    r.frames(4);
    r
}

impl Rig {
    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            let list = self.s.list_id();
            let s = &mut self.s;
            let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
                s.apply(r);
                let rows = s.row_count();
                let win = q.window(list, rows, s.pitch());
                s.build(t, win);
            };
            self.h.step(1.0 / 60.0, &mut build);
        }
    }
}

#[test]
fn a_long_category_label_stays_on_one_line_in_the_column() {
    let mut s = SettingsScreen::new(SettingsModel::new(vec![
        Category::new(
            "a",
            "A category with a label far too long to fit the column",
            vec![Row::toggle("x", "X", true)],
        )
        .icon("video")
        .summary("On"),
    ]));
    s.set_columns(true);
    let mut h = Harness::new(Look::cinema().with_glass_rows(), 1280.0, 720.0);
    for _ in 0..4 {
        let list = s.list_id();
        let sc = &mut s;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            sc.apply(r);
            let rows = sc.row_count();
            let win = q.window(list, rows, sc.pitch());
            sc.build(t, win);
        };
        h.step(1.0 / 60.0, &mut build);
    }
    let row = h.rect(category_id(0));
    let lines: Vec<f32> =
        h.ui.tree
            .nodes
            .iter()
            .filter(|n| {
                n.kind == glass_bench_widgets::Kind::Label
                    && n.rect.x < row.right()
                    && n.rect.right() <= row.right() + 1.0
                    && n.rect.y >= row.y
                    && n.rect.y < row.y + row.h
            })
            .map(|n| n.rect.h)
            .collect();
    assert!(lines.iter().all(|h| *h < 41.0), "{lines:?}");
}

#[test]
fn a_category_label_of_eighteen_letters_fits_the_column_at_a_1280_wide_screen() {
    let mut s = SettingsScreen::new(SettingsModel::new(vec![
        Category::new("a", "Remote and network", vec![Row::toggle("x", "X", true)])
            .icon("remote")
            .summary("On"),
    ]));
    s.set_columns(true);
    let mut h = Harness::new(Look::cinema().with_glass_rows(), 1088.0, 570.0);
    for _ in 0..4 {
        let list = s.list_id();
        let sc = &mut s;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            sc.apply(r);
            let rows = sc.row_count();
            let win = q.window(list, rows, sc.pitch());
            sc.build(t, win);
        };
        h.step(1.0 / 60.0, &mut build);
    }
    let row = h.rect(category_id(0));
    let label =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| {
                n.kind == glass_bench_widgets::Kind::Label
                    && n.rect.y >= row.y
                    && n.rect.y < row.y + row.h
                    && n.rect.w > 100.0
            })
            .expect("label");
    assert!(label.rect.w >= 215.0, "{:?}", label.rect);
}

fn column_of(w: f32, h: f32, label: &str) -> (f32, f32, f32) {
    let mut s = SettingsScreen::new(SettingsModel::new(vec![
        Category::new("a", label, vec![Row::toggle("x", "X", true)])
            .icon("remote")
            .summary("On"),
        Category::new("b", "Short", vec![Row::toggle("y", "Y", true)]).summary("On"),
    ]));
    s.set_columns(true);
    let mut r = Rig {
        s,
        h: Harness::new(Look::cinema().with_glass_rows(), w, h),
    };
    r.frames(4);
    let row = r.h.rect(category_id(0));
    let shown =
        r.h.ui
            .tree
            .nodes
            .iter()
            .find(|n| {
                n.kind == glass_bench_widgets::Kind::Label
                    && n.rect.y >= row.y
                    && n.rect.y < row.y + row.h
                    && n.rect.x > row.x + 30.0
            })
            .expect("label")
            .rect
            .w;
    let size = r.h.ui.metrics().text(glass_bench_widgets::Role::Button).0;
    let natural = label.chars().count() as f32 * size * r.h.meas.advance;
    let rows = r.h.rect(row_id("a/x"));
    (shown, natural, rows.w)
}

const LONGEST: &str = "Remote control and network devices";

#[test]
fn the_longest_category_label_is_never_cut_in_the_two_pane_layout() {
    for (w, h) in [(1088.0, 570.0), (1728.0, 882.0), (1300.0, 700.0)] {
        let (shown, natural, rows_w) = column_of(w, h, LONGEST);
        assert!(
            shown + 0.5 >= natural,
            "{w}: shown {shown} natural {natural}"
        );
        assert!(rows_w >= 280.0, "{w}: rows column {rows_w}");
    }
}

#[test]
fn a_label_wider_than_the_share_leaves_the_rows_their_minimum() {
    let (_, _, rows_w) = column_of(1088.0, 570.0, &"W".repeat(120));
    assert!(rows_w >= 280.0, "{rows_w}");
}

fn glyph_of(key: &str) -> Option<Glyph> {
    (key == "video").then_some(Glyph::Screen)
}

#[test]
fn a_category_tile_draws_the_apps_glyph_and_falls_back_to_the_letter() {
    for (w, h, columns) in [(1920.0, 1080.0, true), (412.0, 900.0, false)] {
        let mut r = rig(w, h);
        r.s.set_columns(columns);
        r.s.set_glyphs(glyph_of);
        r.frames(4);
        r.h.ui.paint_ops();
        let drawn: Vec<Glyph> =
            r.h.ui
                .ops
                .iter()
                .filter_map(|o| match o {
                    DrawOp::Glyph { glyph, .. } => Some(*glyph),
                    _ => None,
                })
                .collect();
        assert_eq!(drawn, [Glyph::Screen], "{w}x{h}");
        let texts: Vec<&str> =
            r.h.ui
                .ops
                .iter()
                .filter_map(|o| match o {
                    DrawOp::Text { s, .. } => {
                        Some(&r.h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize])
                    }
                    _ => None,
                })
                .collect();
        assert!(!texts.contains(&"V"), "{texts:?}");
        assert!(texts.contains(&"A"), "{texts:?}");
    }
}

#[test]
fn a_tinted_category_draws_its_tile_in_that_colour() {
    let mut s = SettingsScreen::new(SettingsModel::new(vec![
        Category::new("a", "A", vec![Row::toggle("x", "X", true)])
            .icon("video")
            .tint(0x3d7bb5),
    ]));
    s.set_columns(true);
    let mut h = Harness::new(Look::cinema().with_glass_rows(), 1280.0, 720.0);
    for _ in 0..4 {
        let list = s.list_id();
        let sc = &mut s;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            sc.apply(r);
            let rows = sc.row_count();
            let win = q.window(list, rows, sc.pitch());
            sc.build(t, win);
        };
        h.step(1.0 / 60.0, &mut build);
    }
    h.ui.paint_ops();
    let want = glass_bench_core::Color::hex(0x3d7bb5);
    assert!(
        h.ui.ops
            .iter()
            .any(|o| matches!(o, DrawOp::Rect { color, .. } if *color == want))
    );
}

#[test]
fn wide_screens_show_the_category_column_beside_the_first_page() {
    let r = rig(1280.0, 720.0);
    assert_eq!(r.s.page, Page::Categories);
    assert_eq!(r.s.title(), "Video");
    let cat = r.h.rect(category_id(0));
    let row = r.h.rect(row_id("video/hdr"));
    assert!(cat.right() < row.x, "{cat:?} {row:?}");
    assert!(cat.w > 150.0 && cat.w < 440.0);
    assert!(r.h.rect(category_id(1)).y > cat.y);
}

#[test]
fn tapping_a_category_in_the_column_switches_the_page() {
    let mut r = rig(1280.0, 720.0);
    let c = r.h.rect(category_id(1));
    r.h.touch_tap(c.x + 4.0, c.y + 4.0);
    r.frames(3);
    assert_eq!(r.s.page, Page::Path("audio".into()));
    assert_eq!(r.s.active_category(), 1);
    assert!(r.s.events.contains(&SettingsChange::Opened("audio".into())));
    assert!(r.h.rect(row_id("audio/night")).w > 0.0);
}

#[test]
fn the_column_stays_off_unless_the_app_asks_for_it() {
    let mut s = SettingsScreen::new(model());
    s.set_columns(false);
    s.open("video");
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    for _ in 0..4 {
        let list = s.list_id();
        let sc = &mut s;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            sc.apply(r);
            let rows = sc.row_count();
            let win = q.window(list, rows, sc.pitch());
            sc.build(t, win);
        };
        h.step(1.0 / 60.0, &mut build);
    }
    assert_eq!(h.rect(category_id(0)).w, 0.0);
}

#[test]
fn the_active_category_row_holds_the_focus_fill_and_ink_text() {
    let mut r = rig(1280.0, 720.0);
    r.frames(30);
    r.h.ui.paint_ops();
    let ink = r.h.ui.look.theme.ink;
    let dark =
        |c: glass_bench_core::Color| (c.r - ink.r).abs() < 0.05 && (c.g - ink.g).abs() < 0.05;
    let video =
        r.h.ui
            .ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Text { style, s, .. } => Some((style.color, *s)),
                _ => None,
            })
            .filter(|(_, s)| &r.h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize] == "Video")
            .map(|(c, _)| c)
            .next()
            .expect("Video label");
    assert!(dark(video), "{video:?}");
    let audio =
        r.h.ui
            .ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Text { style, s, .. } => Some((style.color, *s)),
                _ => None,
            })
            .filter(|(_, s)| &r.h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize] == "Audio")
            .map(|(c, _)| c)
            .next()
            .expect("Audio label");
    assert!(!dark(audio), "{audio:?}");
}
