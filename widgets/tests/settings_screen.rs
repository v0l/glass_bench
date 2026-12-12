use glass_bench_core::input::KeyName;
use glass_bench_core::settings::{Category, Row, Section, SettingsModel, Value};
use glass_bench_widgets::settings::{
    PITCH_DP, Page, SettingsScreen, category_id, option_id, row_id,
};
use glass_bench_widgets::{Harness, Id, Look, Query, Responses, SettingsChange, Tree};

fn model() -> SettingsModel {
    SettingsModel::new(vec![
        Category::sections(
            "sys",
            "System",
            vec![
                Section::new(
                    "About",
                    vec![
                        Row::info("ver", "Version", "1.2").detail("Build 40"),
                        Row::toggle("night", "Night", false),
                        Row::picker("lang", "Language", &["English", "Irish", "French"], 0),
                    ],
                ),
                Section::new(
                    "Update",
                    vec![
                        Row::link("upd", "Updates", vec![Row::toggle("auto", "Auto", true)])
                            .value("Up to date"),
                        Row::number("vol", "Volume", 5.0, 0.0, 10.0, 1.0).unit("dB"),
                        Row::custom("card", "Card"),
                        Row::action("go", "Check now").value("Run"),
                    ],
                ),
            ],
        )
        .icon("gear")
        .summary("Version and updates"),
        Category::new("net", "Network", vec![Row::toggle("wifi", "Wifi", true)]),
    ])
}

fn card_id() -> Id {
    Id::new("app-card")
}

struct Rig {
    s: SettingsScreen,
    h: Harness,
}

fn rig(w: f32, h: f32) -> Rig {
    let mut s = SettingsScreen::new(model());
    s.open("sys");
    let mut r = Rig {
        s,
        h: Harness::new(Look::cinema(), w, h),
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
                s.build_with(t, win, &mut |t, _, _| {
                    t.card(card_id()).h(40.0);
                    t.label("Mine");
                    t.end();
                });
            };
            self.h.step(1.0 / 60.0, &mut build);
        }
    }

    fn key(&mut self, k: KeyName) {
        self.h.key(k);
        self.frames(2);
    }

    fn events(&mut self) -> Vec<SettingsChange> {
        std::mem::take(&mut self.s.events)
    }
}

#[test]
fn focus_starts_on_the_first_real_row_and_skips_headings_and_info() {
    let r = rig(1280.0, 720.0);
    assert_eq!(r.h.focus(), Some(row_id("sys/night")));
}

#[test]
fn down_and_up_walk_the_real_rows_only() {
    let mut r = rig(1280.0, 720.0);
    let want = ["sys/lang", "sys/upd", "sys/vol"];
    for p in want {
        r.key(KeyName::Down);
        assert_eq!(r.h.focus(), Some(row_id(p)));
    }
    r.key(KeyName::Up);
    r.key(KeyName::Up);
    r.key(KeyName::Up);
    assert_eq!(r.h.focus(), Some(row_id("sys/night")));
    r.key(KeyName::Up);
    assert_eq!(r.h.focus(), Some(row_id("sys/night")));
}

#[test]
fn info_rows_are_not_focusable_and_raise_nothing_on_a_tap() {
    let mut r = rig(1280.0, 720.0);
    let rect = r.h.rect(row_id("sys/ver"));
    r.h.touch_tap(rect.x + 4.0, rect.y + 4.0);
    r.frames(3);
    assert!(r.events().is_empty());
    assert_ne!(r.h.focus(), Some(row_id("sys/ver")));
}

#[test]
fn a_picker_round_trip_opens_a_page_sets_selected_and_pops_back() {
    let mut r = rig(1280.0, 720.0);
    r.key(KeyName::Down);
    assert_eq!(r.h.focus(), Some(row_id("sys/lang")));
    r.key(KeyName::Enter);
    assert_eq!(r.events(), vec![SettingsChange::Opened("sys/lang".into())]);
    assert_eq!(r.s.picker.as_deref(), Some("sys/lang"));
    assert_eq!(r.s.title(), "Language");
    assert_eq!(r.s.row_count(), 3);
    assert_eq!(r.h.focus(), Some(option_id(0)));
    r.key(KeyName::Down);
    r.key(KeyName::Enter);
    assert_eq!(
        r.events(),
        vec![SettingsChange::Changed {
            path: "sys/lang".into(),
            value: Value::Index(1)
        }]
    );
    assert!(r.s.picker.is_none());
    assert_eq!(r.s.page, Page::Path("sys".into()));
    assert_eq!(r.s.model.row("sys/lang").unwrap().summary(), "Irish");
}

#[test]
fn back_leaves_a_picker_then_the_page() {
    let mut r = rig(1280.0, 720.0);
    r.s.picker = Some("sys/lang".into());
    assert!(r.s.back());
    assert!(r.s.picker.is_none());
    assert!(r.s.back());
    assert_eq!(r.s.page, Page::Categories);
    assert!(!r.s.back());
}

#[test]
fn a_tap_on_a_picker_row_opens_it_with_no_hover_first() {
    let mut r = rig(1280.0, 720.0);
    let rect = r.h.rect(row_id("sys/lang"));
    r.h.touch_tap(rect.x + 4.0, rect.y + 4.0);
    r.frames(3);
    assert_eq!(r.s.picker.as_deref(), Some("sys/lang"));
}

#[test]
fn a_pointer_click_on_an_option_picks_it() {
    let mut r = rig(1280.0, 720.0);
    r.s.picker = Some("sys/lang".into());
    r.frames(3);
    let rect = r.h.rect(option_id(2));
    r.h.tap(rect.x + 4.0, rect.y + 4.0);
    r.frames(3);
    assert_eq!(r.s.model.row("sys/lang").unwrap().summary(), "French");
}

#[test]
fn set_pushes_a_value_without_a_rebuild_of_the_model() {
    let mut r = rig(1280.0, 720.0);
    let before = r.h.ui.tree.nodes.len();
    assert!(r.s.model.set("sys/upd", Value::Text("Checking".into())));
    assert!(r.s.model.set("sys/ver", Value::Text("1.3".into())));
    assert!(r.s.model.set("sys/vol", Value::Number(8.0)));
    r.frames(2);
    assert_eq!(r.h.ui.tree.nodes.len(), before);
    r.h.ui.paint_ops();
    let text = r.h.ui.ops_text.clone();
    assert!(text.contains("Checking"));
    assert!(text.contains("1.3"));
    assert!(text.contains("8 dB"));
}

#[test]
fn a_live_value_is_drawn_dim_before_a_drawn_chevron_not_a_text_glyph() {
    let mut r = rig(1280.0, 720.0);
    r.h.ui.paint_ops();
    let text = r.h.ui.ops_text.clone();
    assert!(text.contains("Up to date"));
    assert!(!text.contains('>'));
    assert!(!text.contains('\u{203a}'));
    let glyphs =
        r.h.ui
            .tree
            .nodes
            .iter()
            .filter(|n| n.kind == glass_bench_widgets::Kind::Glyph)
            .count();
    assert!(glyphs >= 2);
}

#[test]
fn a_detail_line_is_drawn_under_the_label_in_a_taller_row() {
    let r = rig(1280.0, 720.0);
    assert!(r.s.pitch() > PITCH_DP);
    let rect = r.h.rect(row_id("sys/night"));
    assert!(rect.h > 56.0);
    let mut r = r;
    r.h.ui.paint_ops();
    assert!(r.h.ui.ops_text.contains("Build 40"));
}

#[test]
fn headings_are_drawn_with_their_title() {
    let mut r = rig(1280.0, 720.0);
    r.h.ui.paint_ops();
    assert!(r.h.ui.ops_text.contains("About"));
    assert!(r.h.ui.ops_text.contains("Update"));
}

#[test]
fn the_custom_slot_takes_focus_and_gives_it_back() {
    let mut r = rig(1280.0, 720.0);
    for _ in 0..3 {
        r.key(KeyName::Down);
    }
    r.key(KeyName::Down);
    assert_eq!(r.h.focus(), Some(card_id()));
    r.key(KeyName::Down);
    assert_eq!(r.h.focus(), Some(row_id("sys/go")));
    r.key(KeyName::Up);
    assert_eq!(r.h.focus(), Some(card_id()));
    r.key(KeyName::Up);
    assert_eq!(r.h.focus(), Some(row_id("sys/vol")));
}

#[test]
fn the_category_list_draws_icon_tile_summary_and_chevron() {
    let mut s = SettingsScreen::new(model());
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    for _ in 0..4 {
        let list = s.list;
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
    assert!(h.ui.ops_text.contains("Version and updates"));
    assert!(h.ui.ops_text.contains('G'));
    let r = h.rect(category_id(0));
    h.touch_tap(r.x + 4.0, r.y + 4.0);
    for _ in 0..3 {
        let list = s.list;
        let sc = &mut s;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            sc.apply(r);
            let rows = sc.row_count();
            let win = q.window(list, rows, sc.pitch());
            sc.build(t, win);
        };
        h.step(1.0 / 60.0, &mut build);
    }
    assert_eq!(s.page, Page::Path("sys".into()));
}

#[test]
fn headings_and_info_do_not_overlap_or_clip_at_phone_width() {
    let r = rig(390.0, 844.0);
    let mut prev_bottom = f32::MIN;
    for p in ["sys/ver", "sys/night", "sys/lang"] {
        let rect = r.h.rect(row_id(p));
        assert!(rect.x >= 0.0 && rect.right() <= 390.0, "{p} {rect:?}");
        assert!(rect.y >= prev_bottom - 0.01, "{p} overlaps");
        prev_bottom = rect.bottom();
    }
}

#[test]
fn two_thousand_rows_with_every_kind_build_only_the_window() {
    let mut rows = Vec::new();
    for i in 0..2000 {
        let id = format!("r{i}");
        rows.push(match i % 5 {
            0 => Row::heading(&id, "Head"),
            1 => Row::info(&id, "Info", "v").detail("d"),
            2 => Row::picker(&id, "Pick", &["a", "b"], 0),
            3 => Row::toggle(&id, "T", true),
            _ => Row::custom(&id, "C"),
        });
    }
    let mut s = SettingsScreen::new(SettingsModel::new(vec![Category::new("big", "Big", rows)]));
    s.open("big");
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    let list = s.list;
    let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
        s.apply(r);
        let n = s.row_count();
        let win = q.window(list, n, s.pitch());
        s.build_with(t, win, &mut |t, _, _| {
            t.label("c");
        });
    };
    h.settle(&mut build);
    assert!(h.ui.tree.nodes.len() < 220, "{}", h.ui.tree.nodes.len());
}
