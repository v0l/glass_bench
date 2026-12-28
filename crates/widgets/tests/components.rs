use glass_bench_core::Color;
use glass_bench_core::input::{Button, Event, KeyName, Point, TouchPhase};
use glass_bench_core::nav::NavStack;
use glass_bench_ui::parts::PartStyle;
use glass_bench_ui::{ChartData, ChartKind, chart_layout};
#[cfg(feature = "qr")]
use glass_bench_ui::{QrModules, qr_size};
use glass_bench_widgets::components::{
    CoverCard, Hero, MediaCard, NavItem, StatPanel, StatRow, Tag,
};
use glass_bench_widgets::effects::Cmd;
use glass_bench_widgets::{
    Align, DrawOp, FixedMeasure, Harness, Id, Look, Metrics, Piece, Query, Responses, Run, Space,
    Tiles, Tree, Ui,
};

const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const BLUE: Color = Color::new(0.0, 0.0, 1.0, 1.0);
const GREY: Color = Color::new(0.5, 0.5, 0.5, 1.0);

fn look() -> Look {
    let mut theme = glass_bench_ui::Theme::cinema();
    let text = |size: f32| PartStyle {
        size: Some(size),
        leading: Some(1.5),
        ..PartStyle::default()
    };
    let sized = |w: f32, h: f32| PartStyle {
        width: Some(w),
        height: Some(h),
        ..PartStyle::default()
    };
    for (name, style) in [
        (
            "nav_item",
            PartStyle {
                pad: Some([8.0, 10.0, 8.0, 10.0]),
                gap: Some([0.0, 12.0]),
                color: Some(GREY),
                hit: Some(44.0),
                ..PartStyle::default()
            },
        ),
        (
            "nav_item:selected",
            PartStyle {
                fill: Some(BLUE),
                bar: Some(RED),
                bar_width: Some(3.0),
                color: Some(RED),
                ..PartStyle::default()
            },
        ),
        (
            "nav_item:hover",
            PartStyle {
                color: Some(BLUE),
                ..PartStyle::default()
            },
        ),
        ("nav_icon", sized(20.0, 20.0)),
        ("nav_text", text(16.0)),
        ("tab_strip", sized(200.0, 38.0)),
        ("tab_text", text(16.0)),
        (
            "tab_row",
            PartStyle {
                gap: Some([0.0, 24.0]),
                ..PartStyle::default()
            },
        ),
        (
            "search",
            PartStyle {
                line: Some(GREY),
                line_width: Some(1.0),
                pad: Some([8.0, 12.0, 8.0, 12.0]),
                ..PartStyle::default()
            },
        ),
        (
            "search:focus",
            PartStyle {
                line: Some(RED),
                ..PartStyle::default()
            },
        ),
        ("search_field", text(16.0)),
        (
            "search_icon",
            PartStyle {
                hit: Some(44.0),
                ..sized(16.0, 16.0)
            },
        ),
        (
            "hero_body",
            PartStyle {
                pad: Some([0.0, 28.0, 24.0, 28.0]),
                ..PartStyle::default()
            },
        ),
        ("hero_flag_text", text(14.0)),
        ("hero_meta_text", text(16.0)),
        ("hero_button_text", text(16.0)),
        (
            "hero_title",
            PartStyle {
                lines: Some(3),
                max_ch: Some(20.0),
                ..text(26.0)
            },
        ),
        (
            "stat_panel_short",
            PartStyle {
                max_height: Some(60.0),
                clip: Some(true),
                ..PartStyle::default()
            },
        ),
        ("stat_who", text(16.0)),
        ("stat_value", text(16.0)),
        ("stat_label", text(15.0)),
        ("stat_total_text", text(34.0)),
        ("stat_unit", text(16.0)),
        (
            "card_tags",
            PartStyle {
                pad: Some([10.0; 4]),
                ..PartStyle::default()
            },
        ),
        ("card_placeholder", sized(60.0, 20.0)),
        ("tag_text", text(13.0)),
        ("tag_dot", sized(7.0, 7.0)),
        (
            "card_title",
            PartStyle {
                lines: Some(2),
                ..text(19.0)
            },
        ),
        (
            "rich_body",
            PartStyle {
                lines: Some(4),
                ..text(16.0)
            },
        ),
        (
            "rich_link",
            PartStyle {
                color: Some(BLUE),
                weight: Some(700),
                ..PartStyle::default()
            },
        ),
        ("card_by", text(14.0)),
        (
            "flow_body",
            PartStyle {
                lines: Some(8),
                ..text(16.0)
            },
        ),
        (
            "flow_padded",
            PartStyle {
                pad: Some([8.0, 16.0, 4.0, 16.0]),
                ..text(16.0)
            },
        ),
        (
            "flow_face",
            PartStyle {
                margin: Some([0.0, 8.0, 0.0, 0.0]),
                ..sized(24.0, 24.0)
            },
        ),
        ("cover_title", text(16.0)),
        ("cover_note", text(14.0)),
        ("section_title_text", text(22.0)),
        ("qr", sized(200.0, 200.0)),
        (
            "chart",
            PartStyle {
                height: Some(200.0),
                ..PartStyle::default()
            },
        ),
        (
            "drop",
            PartStyle {
                width: Some(200.0),
                height: Some(100.0),
                line: Some(GREY),
                line_width: Some(2.0),
                line_dash: Some([6.0, 4.0]),
                ..PartStyle::default()
            },
        ),
    ] {
        theme.parts.set(name, style);
    }
    Look::from_theme(theme)
}

struct Page {
    ui: Ui,
    nav: NavStack<()>,
}

impl Page {
    fn new(w: f32, h: f32) -> Page {
        let scale = glass_bench_core::Scale {
            factor: 1.0,
            width_dp: w,
            height_dp: h,
        };
        let mut ui = Ui::new(look(), scale);
        ui.inspect = true;
        Page {
            ui,
            nav: NavStack::new(()),
        }
    }

    fn frame(&mut self, events: &[Event], build: &dyn Fn(&mut Tree)) {
        let mut meas = FixedMeasure::default();
        let mut run = |t: &mut Tree, _: &Responses, _: &Query| {
            t.col().align(Align::Start);
            build(t);
            t.end();
        };
        self.ui
            .frame(&mut self.nav, events, 1.0 / 60.0, &mut meas, &mut run);
        self.ui.paint_ops();
    }

    fn rect(&self, name: &str) -> glass_bench_core::Rect {
        let found = self.ui.named_parts().find(|s| s.name == name);
        found.unwrap_or_else(|| panic!("no {name}")).node.rect
    }

    fn ink(&self, name: &str) -> Color {
        self.ui.named_parts().find(|s| s.name == name).unwrap().ink
    }
}

fn nav(selected: usize) -> Vec<NavItem<'static>> {
    ["One", "Two", "Three"]
        .into_iter()
        .enumerate()
        .map(|(i, label)| NavItem {
            id: Id::new("nav").index(i as u32),
            label,
            icon: "mark",
            selected: i == selected,
        })
        .collect()
}

#[test]
fn a_nav_item_hands_its_selected_and_hovered_colour_to_its_icon_and_text() {
    let mut p = Page::new(300.0, 300.0);
    let build = |t: &mut Tree| t.nav_list("side", &nav(1));
    p.frame(&[], &build);
    assert_eq!(p.ink("side.item.1.text"), RED);
    assert_eq!(p.ink("side.item.1.icon"), RED);
    assert_eq!(p.ink("side.item.0.text"), GREY);
    let icon = p.rect("side.item.0.icon");
    let text = p.rect("side.item.0.text");
    assert_eq!((icon.x, icon.w), (10.0, 20.0));
    assert_eq!(text.x, icon.right() + 12.0);
    let (x, y) = p.rect("side.item.0").center();
    p.frame(&[Event::PointerMoved(Point { x, y })], &build);
    p.frame(&[], &build);
    assert_eq!(p.ink("side.item.0.icon"), BLUE);
    let bar = p.rect("side.item.1");
    let clips = p.ui.ops.iter().filter(
        |op| matches!(op, DrawOp::PushClip(r) if r.x == bar.x && r.y == bar.y && r.w == 3.0),
    );
    assert_eq!(clips.count(), 1);
}

#[test]
fn a_tab_strip_wider_than_its_room_keeps_tab_widths_and_reports_the_overflow() {
    let mut p = Page::new(300.0, 300.0);
    let tabs: Vec<NavItem> = (0..9)
        .map(|i| NavItem {
            id: Id::new("tab").index(i),
            label: "A longer tab",
            icon: "",
            selected: i == 0,
        })
        .collect();
    let scroll = Id::new("tabs");
    p.frame(&[], &|t| t.tab_strip(scroll, &tabs));
    let (first, second) = (p.rect("tabs.0"), p.rect("tabs.1"));
    assert_eq!(second.x, first.right() + 24.0);
    assert_eq!(p.rect("tabs").w, 200.0);
    assert!(p.rect("tabs.8").right() > 200.0);
    let node = p.ui.tree.nodes[p.ui.tree.find(scroll).unwrap() as usize];
    assert!(node.aux.0 > node.aux.1);
}

#[test]
fn a_search_box_lights_its_own_line_while_its_field_has_focus() {
    let mut p = Page::new(400.0, 200.0);
    let (field, go) = (Id::new("field"), Id::new("go"));
    let build = |t: &mut Tree| {
        t.row().w(300.0);
        t.search_box(field, go, "Find", "lens");
        t.end();
    };
    let line = |p: &Page| {
        p.ui.ops
            .iter()
            .find_map(|op| match op {
                DrawOp::Fx(Cmd::Ring { color, .. }) => Some(*color),
                _ => None,
            })
            .unwrap()
    };
    p.frame(&[], &build);
    assert_eq!(line(&p), GREY);
    let (x, y) = p.rect("bar.search.input").center();
    for e in [
        Event::PointerMoved(Point { x, y }),
        Event::PointerButton {
            button: Button::Left,
            down: true,
        },
        Event::PointerButton {
            button: Button::Left,
            down: false,
        },
    ] {
        p.frame(&[e], &build);
    }
    assert_eq!(p.ui.focus(), Some(field));
    assert_eq!(line(&p), RED);
}

#[test]
fn a_hero_pins_its_words_to_the_bottom_edges_and_caps_its_height() {
    let mut p = Page::new(1000.0, 900.0);
    let meta = vec!["Someone".to_string(), "9 here".to_string()];
    p.frame(&[], &|t| {
        t.col().w(800.0);
        t.hero(&Hero {
            id: Id::new("hero"),
            action: Id::new("go"),
            picture: None,
            flag: "Now",
            title: "A title that is long enough to need more than one line of room",
            title_size: 26.0,
            meta: &meta,
            button: Some("Open"),
            roomy: true,
            ratio: 16.0 / 9.0,
            max_height: 400.0,
            fill: false,
        });
        t.end();
    });
    let hero = p.rect("hero");
    let button = p.rect("hero.action");
    assert_eq!((hero.w, hero.h), (800.0, 400.0));
    assert_eq!(hero.right() - button.right(), 28.0);
    assert_eq!(hero.bottom() - button.bottom(), 24.0);
    assert_eq!(p.rect("hero.meta.0").bottom(), button.bottom());
    assert!(p.rect("hero.title").h > 26.0 * 1.5);
    assert!(p.rect("hero.title").x == hero.x + 28.0);
}

#[test]
fn a_stat_panel_over_its_height_is_clipped_to_its_own_box() {
    let mut p = Page::new(400.0, 400.0);
    let rows: Vec<StatRow> = (0..8)
        .map(|i| StatRow {
            label: format!("Person {i}"),
            value: "10".into(),
            note: String::new(),
        })
        .collect();
    p.frame(&[], &|t| {
        t.col().w(300.0);
        t.stat_panel(&StatPanel {
            id: Id::new("panel"),
            label: "Total",
            total: "80",
            unit: "u",
            rows: &rows,
            fill: false,
        });
        t.end();
    });
    let panel = p.rect("stats");
    assert_eq!(panel.h, 60.0);
    assert!(p.rect("stats.row.7").y > panel.bottom());
    let clipped = |op: &DrawOp| matches!(op, DrawOp::PushClip(r) if *r == panel);
    assert!(p.ui.ops.iter().any(clipped));
}

#[test]
fn cards_share_a_row_start_and_only_the_window_is_built() {
    let mut p = Page::new(700.0, 500.0);
    let tag = Tag {
        part: "tag",
        icon: None,
        text: "On",
    };
    let window = Tiles {
        first: 2,
        end: 4,
        before: 300.0,
        after: 600.0,
    };
    p.frame(&[], &|t| {
        t.col().w(620.0);
        t.tiles(Id::new("grid"), "cards", 10, 268.0, window);
        for i in window.first..window.end {
            t.media_card(&MediaCard {
                id: Id::new("card").index(i as u32),
                name: &format!("card.{i}"),
                picture: None,
                placeholder: "mark",
                left: Some(tag),
                right: None,
                title: if i == 2 {
                    "Short"
                } else {
                    "Much longer than one line of this card can ever hold"
                },
                by: "Someone",
                note: None,
            });
        }
        t.end();
        t.end();
    });
    let (a, b) = (p.rect("card.2"), p.rect("card.3"));
    assert_eq!((a.y, b.y), (300.0, 300.0));
    assert!(b.h > a.h);
    let media = p.rect("card.2.thumb");
    assert!((media.w / media.h - 16.0 / 9.0).abs() < 0.01);
    let left = p.rect("card.2.left");
    assert_eq!((left.x - media.x, left.y - media.y), (10.0, 10.0));
    assert_eq!(p.rect("card.2.placeholder").h, 20.0);
}

#[test]
fn a_cover_card_without_an_id_takes_no_focus() {
    let mut p = Page::new(300.0, 500.0);
    let card = |id| CoverCard {
        id,
        name: "cover.0",
        cover: "plain",
        picture: None,
        badge: Some(Tag {
            part: "tag",
            icon: None,
            text: "2",
        }),
        title: "Name",
        note: "Note",
    };
    p.frame(&[], &|t| {
        t.col().w(150.0);
        t.section_title("title", "Group");
        t.cover_card(&card(None));
        t.end();
    });
    assert!(p.ui.tree.nodes.iter().all(|n| !n.focusable()));
    assert_eq!(p.rect("cover.0.cover").h, 200.0);
    assert!(p.rect("title").bottom() <= p.rect("cover.0").y);
}

#[test]
fn a_cover_card_without_a_badge_draws_no_cover_tags() {
    let mut p = Page::new(300.0, 500.0);
    let card = CoverCard {
        id: None,
        name: "cover.0",
        cover: "plain",
        picture: None,
        badge: None,
        title: "Name",
        note: "Note",
    };
    p.frame(&[], &|t| {
        t.col().w(150.0);
        t.cover_card(&card);
        t.end();
    });
    assert_eq!(p.rect("cover.0.cover").h, 200.0);
    let parts: Vec<&str> =
        p.ui.tree
            .nodes
            .iter()
            .filter_map(|n| p.ui.tree.part_of(n))
            .collect();
    assert!(!parts.contains(&"cover_tags"));
    assert!(!parts.contains(&"tag_dot"));
    assert!(!parts.contains(&"tag"));
    let names: Vec<&str> = p.ui.named_parts().map(|s| s.name).collect();
    assert!(!names.iter().any(|n| n.contains("badge")));
    assert!(names.contains(&"cover.0.cover"));
}

#[test]
fn a_tag_part_without_a_dot_style_paints_no_dot() {
    let mut p = Page::new(400.0, 200.0);
    p.frame(&[], &|t| {
        for part in ["tag", "tag_ended"] {
            t.tag(
                part,
                Tag {
                    part,
                    icon: None,
                    text: "Ended",
                },
            );
        }
    });
    let dot = |part: &str| {
        let tag = p.rect(part);
        p.rect(&format!("{part}.text")).x - tag.x
    };
    assert_eq!(dot("tag"), 7.0);
    assert_eq!(dot("tag_ended"), 0.0);
}

#[test]
fn a_tap_just_outside_a_small_control_still_reaches_it() {
    let mut p = Page::new(400.0, 200.0);
    let (field, go) = (Id::new("field"), Id::new("go"));
    let build = |t: &mut Tree| {
        t.row().w(300.0).h(60.0).align(Align::Center);
        t.search_box(field, go, "Find", "lens");
        t.end();
    };
    p.frame(&[], &build);
    let icon = p.rect("bar.search.icon");
    let index = p.ui.tree.find(go).unwrap() as usize;
    let area = p.ui.hit_rect(index);
    assert_eq!((icon.w, icon.h), (16.0, 16.0));
    assert!(area.w >= 44.0 && area.h >= 44.0, "{area:?}");
    let y = icon.bottom() + 8.0;
    let mut clicked = false;
    for down in [true, false] {
        let at = Point { x: icon.x + 8.0, y };
        p.frame(
            &[
                Event::PointerMoved(at),
                Event::PointerButton {
                    button: Button::Left,
                    down,
                },
            ],
            &build,
        );
        clicked |= p.ui.responses.clicked(go);
    }
    assert!(clicked || p.ui.focus() == Some(go), "{:?}", p.ui.focus());
}

#[test]
fn a_tap_in_a_box_keeps_it_and_one_beside_two_goes_to_the_nearer() {
    let mut p = Page::new(300.0, 300.0);
    let build = |t: &mut Tree| t.nav_list("side", &nav(0));
    p.frame(&[], &build);
    let (first, second) = (p.rect("side.item.0"), p.rect("side.item.1"));
    assert_eq!(second.y - first.y, first.h);
    let ids = [Id::new("nav").index(0), Id::new("nav").index(1)];
    let area = |p: &Page, id| p.ui.hit_rect(p.ui.tree.find(id).unwrap() as usize);
    let (a, b) = (area(&p, ids[0]), area(&p, ids[1]));
    assert!(
        a.h >= 44.0 && b.h >= 44.0 && a.bottom() > b.y,
        "{a:?} {b:?}"
    );
    for (y, want) in [
        (first.bottom() - 0.5, ids[0]),
        (second.y + 0.5, ids[1]),
        (first.y - 1.0, ids[0]),
    ] {
        let at = Point {
            x: first.x + 4.0,
            y,
        };
        p.frame(&[Event::PointerMoved(at)], &build);
        p.frame(&[], &build);
        assert_eq!(p.ui.hovered(), want, "{y}");
    }
}

fn anchored_menu(t: &mut Tree, anchor_y: Option<f32>, align: Align, open: bool) {
    t.col().align(align).gap(Space::Sm);
    match anchor_y {
        Some(dp) => {
            t.col().h(dp);
            t.end();
        }
        None => {
            t.spacer();
        }
    }
    t.button(Id::new("anchor"), "Menu");
    t.end();
    if open {
        t.menu(Id::new("menu"), Id::new("anchor"));
        t.panel().id(Id::new("panel")).gap(Space::Xs).w(180.0);
        t.label("One");
        t.label("Two");
        t.end();
        t.end();
    }
}

fn text_field_screen(rows: Option<u32>) -> impl FnMut(&mut Tree, &Responses, &Query) {
    let id = Id::new("bio");
    move |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start);
        let f = t.field(id, "Bio").w(300.0);
        if let Some(rows) = rows {
            f.multiline(rows);
        }
        t.end();
    }
}

fn open_menu(h: &mut Harness, anchor_y: Option<f32>, align: Align) {
    let mut build =
        move |t: &mut Tree, _: &Responses, _: &Query| anchored_menu(t, anchor_y, align, true);
    h.settle(&mut build);
}

#[test]
fn menu_sits_below_its_anchor_with_right_edges_aligned() {
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    open_menu(&mut h, Some(40.0), Align::End);
    let anchor = h.rect(Id::new("anchor"));
    let panel = h.rect(Id::new("panel"));
    assert!(panel.y >= anchor.bottom(), "{panel:?} {anchor:?}");
    assert!(panel.y - anchor.bottom() < 24.0, "{panel:?} {anchor:?}");
    assert_eq!(panel.right(), anchor.right());
    assert_eq!(panel.w, 180.0);
}

#[test]
fn menu_flips_above_its_anchor_at_the_bottom_edge() {
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    let anchor_y = None;
    open_menu(&mut h, anchor_y, Align::End);
    let anchor = h.rect(Id::new("anchor"));
    let panel = h.rect(Id::new("panel"));
    assert!(panel.bottom() <= anchor.y, "{panel:?} {anchor:?}");
    assert!(anchor.bottom() > 500.0, "{anchor:?}");
}

#[test]
fn menu_stays_inside_the_window_at_phone_size() {
    for align in [Align::Start, Align::End] {
        for anchor_y in [Some(0.0), Some(400.0), None] {
            let mut h = Harness::new(Look::cinema(), 390.0, 844.0);
            open_menu(&mut h, anchor_y, align);
            let panel = h.rect(Id::new("panel"));
            assert!(
                panel.x >= 0.0
                    && panel.right() <= 390.0
                    && panel.y >= 0.0
                    && panel.bottom() <= 844.0,
                "{panel:?} {align:?} {anchor_y:?}"
            );
        }
    }
}

#[test]
fn a_press_outside_the_menu_cancels_it() {
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    let mut build =
        |t: &mut Tree, _: &Responses, _: &Query| anchored_menu(t, Some(40.0), Align::End, true);
    h.settle(&mut build);
    let panel = h.rect(Id::new("panel"));
    h.tap(panel.x + 4.0, panel.y + 4.0);
    h.step(0.016, &mut build);
    assert!(!h.response(Id::new("menu")).cancelled);
    h.tap(panel.x - 20.0, 590.0);
    h.step(0.016, &mut build);
    assert!(h.response(Id::new("menu")).cancelled);
}

#[test]
fn escape_cancels_the_menu() {
    let mut h = Harness::new(Look::cinema(), 800.0, 600.0);
    let mut build =
        |t: &mut Tree, _: &Responses, _: &Query| anchored_menu(t, Some(40.0), Align::End, true);
    h.settle(&mut build);
    h.back();
    h.step(0.016, &mut build);
    assert!(h.response(Id::new("menu")).cancelled);
}

const LEAD: &str = "Links and bold text ";
const TAIL: &str = "wrap in one paragraph";

#[test]
fn two_rich_runs_wrap_as_one_paragraph_like_the_joined_label() {
    let mut p = Page::new(300.0, 300.0);
    let build = |t: &mut Tree| {
        t.col().w(200.0).align(Align::Start);
        t.text("rich_body", &format!("{LEAD}{TAIL}")).named("plain");
        t.rich(
            "rich_body",
            &[
                Run {
                    text: LEAD,
                    part: None,
                    id: None,
                },
                Run {
                    text: TAIL,
                    part: Some("rich_link"),
                    id: None,
                },
            ],
        )
        .named("rich");
        t.end();
    };
    p.frame(&[], &build);
    let plain = p.rect("plain");
    let rich = p.rect("rich");
    assert!(plain.h > 16.0 * 1.5, "{plain:?}");
    assert_eq!(rich.h, plain.h, "{rich:?} {plain:?}");
    assert_eq!(rich.w, plain.w, "{rich:?} {plain:?}");
    let lines =
        p.ui.ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Text { x, y, style, .. } if *y >= rich.y && *y < rich.bottom() => {
                    Some((*x - rich.x, *y - rich.y, style.weight, style.color))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(
        (lines[0].0, lines[0].1, lines[0].2),
        (0.0, 0.0, 400),
        "{lines:?}"
    );
    assert_ne!(lines[0].3, BLUE, "{lines:?}");
    assert_eq!((lines[1].0, lines[1].1, lines[1].2), (160.0, 0.0, 700));
    assert_eq!(lines[1].3, BLUE);
    assert_eq!((lines[2].0, lines[2].1, lines[2].2), (0.0, 24.0, 700));
    assert_eq!(lines[2].3, BLUE);
}

#[test]
fn a_click_on_the_second_line_of_a_link_run_reports_its_id() {
    let mut p = Page::new(300.0, 300.0);
    let link = Id::new("terms");
    let build = |t: &mut Tree| {
        t.col().w(200.0).align(Align::Start);
        t.rich(
            "rich_body",
            &[
                Run {
                    text: LEAD,
                    part: None,
                    id: None,
                },
                Run {
                    text: TAIL,
                    part: Some("rich_link"),
                    id: Some(link),
                },
            ],
        )
        .named("rich");
        t.end();
    };
    p.frame(&[], &build);
    let r = p.rect("rich");
    assert!(r.h > 24.0, "{r:?}");
    let at = Point {
        x: r.x + 30.0,
        y: r.y + r.h - 8.0,
    };
    let mut clicked = false;
    for down in [true, false] {
        p.frame(
            &[
                Event::PointerMoved(at),
                Event::PointerButton {
                    button: Button::Left,
                    down,
                },
            ],
            &build,
        );
        clicked |= p.ui.responses.clicked(link);
    }
    assert!(clicked, "{:?}", p.ui.responses.iter().collect::<Vec<_>>());
}

fn text_run(text: &str) -> Piece<'_> {
    Piece::Text(Run {
        text,
        part: None,
        id: None,
    })
}

fn texts_in(p: &Page, r: glass_bench_core::Rect) -> Vec<(f32, f32)> {
    p.ui.ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Text { x, y, .. } if *y >= r.y && *y < r.bottom() => Some((*x - r.x, *y - r.y)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_picture_flows_in_the_line_and_pushes_the_words_after_it() {
    let mut p = Page::new(300.0, 300.0);
    let tap = Id::new("face");
    let build = |t: &mut Tree| {
        t.col().w(200.0).align(Align::Start);
        t.inline(
            "flow_body",
            &[
                Piece::Picture {
                    part: "flow_face",
                    source: Some("face.png"),
                    id: Some(tap),
                },
                text_run("name and then more words"),
            ],
        )
        .named("flow");
        t.end();
    };
    p.frame(&[], &build);
    let r = p.rect("flow");
    assert_eq!(r.h, 48.0, "{r:?}");
    let face =
        p.ui.ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Picture { rect, .. } => Some(*rect),
                _ => None,
            })
            .expect("a picture");
    assert_eq!(
        (face.x - r.x, face.y - r.y, face.w, face.h),
        (0.0, 0.0, 24.0, 24.0)
    );
    assert_eq!(p.ui.responses.get(tap).rect, face);
    assert_eq!(texts_in(&p, r), vec![(32.0, 0.0), (0.0, 24.0)]);
}

#[test]
fn a_word_longer_than_the_line_breaks_anywhere_from_where_it_starts() {
    let mut p = Page::new(300.0, 300.0);
    let long = "a".repeat(40);
    let build = |t: &mut Tree| {
        t.col().w(200.0).align(Align::Start);
        t.inline("flow_body", &[text_run("go "), text_run(&long)])
            .named("flow");
        t.end();
    };
    p.frame(&[], &build);
    let r = p.rect("flow");
    assert_eq!(r.h, 72.0, "{r:?}");
    assert_eq!(texts_in(&p, r), vec![(0.0, 0.0), (0.0, 24.0), (0.0, 48.0)],);
}

#[test]
fn a_newline_in_flowing_text_is_a_space_and_a_hyphen_is_a_break() {
    let mut p = Page::new(300.0, 300.0);
    let build = |t: &mut Tree| {
        t.col().w(200.0).align(Align::Start);
        t.inline("flow_body", &[text_run("one\ntwo")])
            .named("short");
        t.inline("flow_body", &[text_run("abcdefghijklmnop-abcdefghij")])
            .named("hyphen");
        t.end();
    };
    p.frame(&[], &build);
    let short = p.rect("short");
    assert_eq!((short.w, short.h), (56.0, 24.0));
    let joined: Vec<&str> =
        p.ui.ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Text { s, y, .. } if *y < short.bottom() => {
                    Some(&p.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize])
                }
                _ => None,
            })
            .collect();
    assert_eq!(joined, vec!["one two"]);
    assert_eq!(p.rect("hyphen").h, 48.0);
}

#[test]
fn a_scroll_from_the_end_sits_at_the_bottom_and_stays_there_as_it_grows() {
    let mut p = Page::new(300.0, 300.0);
    let list = Id::new("log");
    let rows = std::cell::Cell::new(2);
    let build = |t: &mut Tree| {
        t.scroll(list).h(100.0).w(200.0).from_end();
        t.col().align(Align::Stretch);
        for i in 0..rows.get() {
            t.panel().h(40.0).named(&format!("row.{i}"));
            t.end();
        }
        t.end();
        t.end();
    };
    p.frame(&[], &build);
    let y = |p: &Page, i: usize| p.rect(&format!("row.{i}")).y;
    assert_eq!(y(&p, 1) - y(&p, 0), 40.0);
    let bottom = y(&p, 1) + 40.0;
    rows.set(5);
    p.frame(&[], &build);
    assert_eq!(y(&p, 4) + 40.0, bottom);
    p.frame(&[], &build);
    assert_eq!(y(&p, 4) + 40.0, bottom);
}

#[test]
fn a_padded_part_draws_its_words_inside_the_padding() {
    let mut p = Page::new(300.0, 300.0);
    let build = |t: &mut Tree| {
        t.col().w(200.0).align(Align::Start);
        t.text("flow_padded", "title").named("plain");
        t.inline("flow_padded", &[text_run("title")]).named("flow");
        t.end();
    };
    p.frame(&[], &build);
    for name in ["plain", "flow"] {
        let r = p.rect(name);
        assert_eq!((r.w, r.h), (72.0, 36.0), "{name}");
        assert_eq!(texts_in(&p, r), vec![(16.0, 8.0)], "{name}");
    }
}

fn enter(h: &mut Harness, build: &mut dyn FnMut(&mut Tree, &Responses, &Query)) {
    h.key(KeyName::Enter);
    h.step(1.0 / 60.0, build);
}

#[test]
fn a_multiline_field_takes_enter_as_a_new_line() {
    let id = Id::new("bio");
    let mut h = Harness::new(look(), 500.0, 400.0);
    let mut build = text_field_screen(Some(4));
    h.settle(&mut build);
    enter(&mut h, &mut build);
    h.type_text("a");
    h.step(1.0 / 60.0, &mut build);
    enter(&mut h, &mut build);
    h.type_text("b");
    h.step(1.0 / 60.0, &mut build);
    assert_eq!(h.ui.field_text(id), "a\nb");
    assert!(!h.response(id).activated);
}

#[test]
fn a_multiline_field_is_as_tall_as_its_rows() {
    let look = look();
    let m = Metrics::of(&look.theme);
    let mut h = Harness::new(look, 500.0, 400.0);
    let mut build = text_field_screen(Some(4));
    h.settle(&mut build);
    let line = m.text_body * m.line;
    let want = 4.0 * line + m.md * 2.0;
    let h4 = h.rect(Id::new("bio")).h;
    assert!((h4 - want).abs() < 0.01, "{h4} {want}");
}

#[test]
fn a_one_line_field_still_submits_on_enter() {
    let id = Id::new("bio");
    let mut h = Harness::new(look(), 500.0, 400.0);
    let mut build = text_field_screen(None);
    h.settle(&mut build);
    enter(&mut h, &mut build);
    h.type_text("a");
    h.step(1.0 / 60.0, &mut build);
    enter(&mut h, &mut build);
    assert_eq!(h.ui.field_text(id), "a");
    assert!(h.response(id).activated);
}

#[cfg(feature = "qr")]
#[test]
fn a_qr_part_keeps_its_style_size_and_paints_whole_cell_modules() {
    let mut p = Page::new(400.0, 400.0);
    let text = "https://example.org/repo";
    p.frame(&[], &|t| {
        t.col().align(Align::Start);
        t.qr("qr", text).named("qr");
        t.end();
    });
    let r = p.rect("qr");
    assert_eq!((r.w, r.h), (200.0, 200.0));
    let qr = QrModules::new(text).unwrap();
    let side = qr_size(&qr, 200.0, 1.0);
    let back =
        p.ui.ops
            .iter()
            .find_map(|op| match op {
                DrawOp::Rect { rect, color, .. } if *color == Color::WHITE => Some(*rect),
                _ => None,
            })
            .expect("white quiet zone");
    assert_eq!((back.w, back.h), (side, side));
    assert_eq!(back.x, r.x + (200.0 - side) * 0.5);
    assert_eq!(back.y, r.y + (200.0 - side) * 0.5);
    let dark =
        p.ui.ops
            .iter()
            .filter(|op| matches!(op, DrawOp::Rect { color, .. } if *color == Color::BLACK))
            .count();
    assert_eq!(dark, qr.runs().len());
}

#[test]
fn a_stacked_chart_part_shows_its_tip_under_a_pointer_or_finger_and_drops_it() {
    let style = glass_bench_ui::ChartTipStyle {
        fill: GREY,
        border: GREY,
        text: RED,
        cursor: GREY,
        text_size: 14.0,
        line_h: 20.0,
        radius: 12.0,
        pad: (16.0, 8.0),
        gap: 4.0,
        offset: 10.0,
    };
    let mut p = Page::new(1200.0, 400.0);
    let series = [
        glass_bench_ui::ChartSeries {
            name: "Messages",
            values: &[3.0],
            color: RED,
        },
        glass_bench_ui::ChartSeries {
            name: "Zaps",
            values: &[1.0],
            color: BLUE,
        },
    ];
    let data = ChartData::stacked(&series, &["noon"]).with_tip(style);
    let draw = |t: &mut Tree| {
        t.col().w(1072.0).align(Align::Start);
        t.chart("chart", Id::new("chart"), &data).named("chart");
        t.end();
    };
    let filled = |p: &Page, wanted: Color| {
        p.ui.ops
            .iter()
            .filter(|op| matches!(op, DrawOp::Rect { color, .. } if *color == wanted))
            .count()
    };
    let tipped = |p: &Page| p.ui.ops_text.contains("Messages") && filled(p, GREY) > 0;
    p.frame(&[], &draw);
    assert_eq!((filled(&p, RED), filled(&p, BLUE)), (1, 1));
    assert!(!tipped(&p));
    let r = p.rect("chart");
    let middle = Point {
        x: r.center().0,
        y: r.center().1,
    };
    p.frame(&[Event::PointerMoved(middle)], &draw);
    assert!(tipped(&p));
    p.frame(&[Event::PointerLeft], &draw);
    assert!(!tipped(&p));
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        p.frame(
            &[Event::Touch {
                id: 1,
                phase,
                at: middle,
            }],
            &draw,
        );
    }
    p.frame(&[], &draw);
    assert!(tipped(&p));
}

#[test]
fn a_chart_part_keeps_its_style_height_and_paints_the_bar_chart() {
    let mut p = Page::new(1200.0, 400.0);
    let values = [12.0, 30.0, 22.0];
    let labels = ["One", "Two", "Three"];
    let data = ChartData::new(&values, &labels);
    p.frame(&[], &|t| {
        t.col().w(1072.0).align(Align::Start);
        t.chart("chart", Id::new("chart"), &data).named("chart");
        t.end();
    });
    let r = p.rect("chart");
    assert_eq!((r.w, r.h), (1072.0, 200.0));
    let theme = p.ui.look.theme;
    let layout = chart_layout(&theme, ChartKind::Bar, &data, r);
    assert_eq!(layout.bars.len(), 3);
    for bar in layout.bars {
        assert!(
            p.ui.ops
                .iter()
                .any(|op| matches!(op, DrawOp::Rect { rect, .. } if *rect == bar)),
            "{bar:?}"
        );
    }
    let written: Vec<&str> =
        p.ui.ops
            .iter()
            .filter_map(|op| match op {
                DrawOp::Text { s, .. } => Some(&p.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize]),
                _ => None,
            })
            .collect();
    for label in labels {
        assert!(written.contains(&label), "{label} {written:?}");
    }
}

#[test]
fn a_dashed_part_strokes_dashes_that_fit_round_its_box() {
    let mut p = Page::new(400.0, 300.0);
    p.frame(&[], &|t| {
        t.col().part("drop").named("drop");
        t.end();
    });
    let r = p.rect("drop");
    assert_eq!((r.w, r.h), (200.0, 100.0));
    assert!(
        !p.ui
            .ops
            .iter()
            .any(|op| matches!(op, DrawOp::Fx(Cmd::Ring { .. })))
    );
    let lines: Vec<((f32, f32), (f32, f32))> =
        p.ui.ops
            .iter()
            .filter_map(|op| match op {
                DrawOp::Line { a, b, width, color } => {
                    assert_eq!((*width, *color), (2.0, GREY));
                    Some((*a, *b))
                }
                _ => None,
            })
            .collect();
    let inner = r.inflate(-1.0);
    let on_edge = |q: (f32, f32)| {
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        near(q.0, inner.x)
            || near(q.0, inner.right())
            || near(q.1, inner.y)
            || near(q.1, inner.bottom())
    };
    assert!(lines.iter().all(|(a, b)| on_edge(*a) && on_edge(*b)));
    let perimeter = 2.0 * (inner.w + inner.h);
    let dashes = (perimeter / 10.0).round();
    let period = perimeter / dashes;
    assert!(lines.len() >= dashes as usize);
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.01, "{a} {b}");
    near(lines[0].0.0, inner.x + 1.0);
    near(lines[0].1.0, inner.x + period * 0.6 - 1.0);
    near(lines[1].0.0, inner.x + period + 1.0);
}

#[test]
fn a_linked_name_takes_its_own_click_on_a_card() {
    let mut p = Page::new(700.0, 900.0);
    let (card, card_by) = (Id::new("card"), Id::new("card-by"));
    let build = |t: &mut Tree| {
        t.col().w(600.0);
        t.media_card_linked(
            &MediaCard {
                id: card,
                name: "card.0",
                picture: None,
                placeholder: "mark",
                left: None,
                right: None,
                title: "Title",
                by: "Someone",
                note: None,
            },
            card_by,
        );
        t.end();
    };
    p.frame(&[], &build);
    let (x, y) = p.rect("card.0.by.text").center();
    p.frame(&[Event::PointerMoved(Point { x, y })], &build);
    let mut clicked = (false, false);
    for down in [true, false] {
        p.frame(
            &[Event::PointerButton {
                button: Button::Left,
                down,
            }],
            &build,
        );
        clicked.0 |= p.ui.responses.clicked(card_by);
        clicked.1 |= p.ui.responses.clicked(card);
    }
    assert!(clicked.0, "the name is not a link");
    assert!(!clicked.1, "the name also opened its card");
}
