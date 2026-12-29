use glass_bench::core::nav::NavStack;
use glass_bench::core::settings::{Category, Row, SettingsModel};
use glass_bench::render::{Painter, Renderer};
use glass_bench::ui::{
    ChartAxisStyle, ChartData, ChartSeries, ChartTipStyle, Glyph, Theme, backdrop_gradient, glyph,
    parts::PartStyle,
};
use glass_bench::widgets::components::{
    CoverCard, Hero, MediaCard, NavItem, StatPanel, StatRow, Tag,
};
use glass_bench::widgets::settings::PITCH_DP;
use glass_bench::widgets::{
    Align, Drawer, DrawerSpec, Id, Look, Media, NoMedia, Query, Responses, Role, Run,
    SettingsScreen, Space, Tree, Ui, replay_ops_with,
};
use glass_bench::{Color, Rect, Scale};

pub const WIDGET_SIZES: [(&str, f32, f32); 4] = [
    ("1280x720", 1280.0, 720.0),
    ("1920x1080", 1920.0, 1080.0),
    ("390x844", 390.0, 844.0),
    ("412x900", 412.0, 900.0),
];

pub fn looks() -> [(&'static str, Look); 4] {
    [
        ("cinema", Look::cinema()),
        ("cinema-glass", Look::cinema().with_glass_rows()),
        ("flat", Look::flat()),
        ("neon", Look::neon()),
    ]
}

pub fn model() -> SettingsModel {
    SettingsModel::new(vec![
        Category::new(
            "display",
            "Display",
            vec![
                Row::toggle("hdr", "HDR", true),
                Row::choice("mode", "Mode", &["Auto", "4K", "1080p"], 0),
                Row::number("bright", "Brightness", 60.0, 0.0, 100.0, 10.0),
                Row::text("name", "Device name", "Living room"),
                Row::action("reset", "Reset display"),
            ],
        ),
        Category::new(
            "audio",
            "Audio",
            vec![Row::choice("out", "Output", &["Speakers", "HDMI"], 0)],
        ),
    ])
}

pub fn settings_screen(t: &mut Tree, narrow: bool, with_dialog: bool) {
    let mut s = SettingsScreen::new(model());
    s.fill = false;
    s.open("display");
    let count = s.row_count();
    t.col().align(Align::Stretch);
    s.build(t, (0, count));
    cards(t, narrow);
    t.end();
    overlays(t, narrow, with_dialog);
}

fn cards(t: &mut Tree, narrow: bool) {
    t.col().gap(Space::Md).pad(Space::Md).align(Align::Stretch);
    t.grid(if narrow { 2 } else { 4 }).gap(Space::Md);
    for i in 0..8u32 {
        t.card(Id::new("card").index(i)).h(96.0).gap(Space::Xs);
        t.label("Card").role(Role::Title);
        t.label("Subtitle").role(Role::Hint).dim();
        t.end();
    }
    t.end();
    t.end();
}

fn overlays(t: &mut Tree, narrow: bool, with_dialog: bool) {
    if with_dialog {
        t.dialog(Id::new("dlg"));
        t.panel()
            .gap(Space::Md)
            .w(if narrow { 300.0 } else { 520.0 });
        t.label("Reset settings?").role(Role::Title);
        t.label("This restores every option to its default.")
            .role(Role::Body);
        if narrow {
            t.col().gap(Space::Sm);
        } else {
            t.row().gap(Space::Sm);
            t.spacer();
        }
        t.button(Id::new("cancel"), "Cancel");
        t.button(Id::new("ok"), "Reset").default_focus();
        t.end();
        t.end();
        t.end();
    }
    t.toast(Id::new("toast"))
        .align_self(Align::Center, Align::End)
        .pad(Space::Md);
    t.label("Saved");
    t.end();
}

pub fn paint_over_backdrop(ui: &mut Ui, w: f32, h: f32) -> Painter {
    paint_media_over_backdrop(ui, w, h, &mut NoMedia)
}

fn paint_media_over_backdrop(ui: &mut Ui, w: f32, h: f32, media: &mut dyn Media) -> Painter {
    let mut p = Painter::new(w, h);
    let th = ui.look.theme;
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    p.snapshot_backdrop();
    ui.paint_ops();
    replay_ops_with(&ui.ops, &ui.ops_text, &mut p, ui.scale.factor, media);
    p
}

struct Icons;

impl Media for Icons {
    fn picture(&mut self, p: &mut Painter, source: &str, rect: Rect, radius: f32, back: Color) {
        NoMedia.picture(p, source, rect, radius, back);
    }

    fn svg(&mut self, p: &mut Painter, name: &str, rect: Rect, _: f32, color: Color) {
        let which = match name {
            "search" => Glyph::Broadcast,
            "settings" => Glyph::Gear,
            _ => Glyph::Wedge,
        };
        let side = rect.w.min(rect.h);
        let (x, y) = rect.center();
        let square = Rect::new(x - side * 0.5, y - side * 0.5, side, side);
        glyph(p, square, which, color);
    }
}

macro_rules! style {
    ($($f:ident: $v:expr),*) => {
        PartStyle { $($f: Some($v),)* ..PartStyle::default() }
    };
}

fn set(theme: &mut Theme, name: &str, style: PartStyle) {
    theme.parts.set(name, style);
}

fn component_parts(theme: &mut Theme) {
    let base = *theme;
    set(
        theme,
        "app_bar",
        style!(pad: [8.0, 16.0, 8.0, 16.0], gap: [12.0, 12.0], fill: base.ink.alpha(0.7)),
    );
    set(
        theme,
        "icon_button",
        style!(width: 28.0, height: 28.0, hit: 44.0),
    );
    set(theme, "icon_button_icon", style!(width: 20.0, height: 20.0));
    set(
        theme,
        "search",
        style!(pad: [8.0, 12.0, 8.0, 12.0], gap: [8.0, 8.0], line: base.paper.alpha(0.4), line_width: 1.0, radius: 8.0),
    );
    set(theme, "search:focus", style!(line: base.accent));
    set(theme, "search_field", style!(size: 16.0));
    set(
        theme,
        "search_icon",
        style!(width: 20.0, height: 20.0, hit: 44.0),
    );
    set(
        theme,
        "nav_list",
        style!(width: 200.0, pad: [8.0, 8.0, 8.0, 8.0], gap: [4.0, 4.0]),
    );
    set(
        theme,
        "nav_item",
        style!(pad: [12.0, 12.0, 12.0, 12.0], gap: [12.0, 12.0], radius: 8.0, hit: 44.0),
    );
    set(
        theme,
        "nav_item:selected",
        style!(fill: base.paper.alpha(0.1), bar: base.accent, bar_width: 3.0),
    );
    set(theme, "nav_icon", style!(width: 20.0, height: 20.0));
    set(theme, "nav_text", style!(size: 16.0));
    set(theme, "tab_strip", style!(height: 44.0));
    set(
        theme,
        "tab_rule",
        style!(height: 1.0, fill: base.paper.alpha(0.3)),
    );
    set(theme, "tab_row", style!(gap: [8.0, 8.0]));
    set(
        theme,
        "tab",
        style!(pad: [10.0, 12.0, 10.0, 12.0], hit: 44.0),
    );
    set(
        theme,
        "tab:selected",
        style!(line: base.accent, line_edges: [0.0, 0.0, 2.0, 0.0]),
    );
    set(theme, "tab_text", style!(size: 16.0));
    set(theme, "hero", style!(radius: 12.0));
    set(
        theme,
        "hero_picture",
        style!(fill: base.ink.alpha(0.7), radius: 12.0),
    );
    set(
        theme,
        "hero_body",
        style!(pad: [24.0, 24.0, 24.0, 24.0], gap: [16.0, 16.0]),
    );
    set(
        theme,
        "hero_body_small",
        style!(pad: [12.0, 12.0, 12.0, 12.0], gap: [12.0, 12.0]),
    );
    set(theme, "hero_flag", style!(gap: [6.0, 6.0]));
    set(
        theme,
        "hero_dot",
        style!(width: 8.0, height: 8.0, radius: 4.0, fill: base.accent),
    );
    set(theme, "hero_flag_text", style!(size: 14.0));
    set(
        theme,
        "hero_title",
        style!(size: 24.0, lines: 2, weight: 700),
    );
    set(theme, "hero_meta", style!(gap: [12.0, 12.0]));
    set(theme, "hero_meta_text", style!(size: 14.0));
    set(
        theme,
        "hero_button",
        style!(pad: [12.0, 16.0, 12.0, 16.0], radius: 8.0, fill: base.accent, color: base.ink, hit: 44.0),
    );
    set(theme, "hero_button_text", style!(size: 16.0));
    set(theme, "section_title", style!(pad: [8.0, 0.0, 8.0, 0.0]));
    set(theme, "section_title_text", style!(size: 20.0, weight: 700));
    set(theme, "card", style!(gap: [8.0, 8.0], radius: 10.0));
    set(
        theme,
        "card_picture",
        style!(fill: base.paper.alpha(0.1), radius: 10.0),
    );
    set(theme, "card_placeholder", style!(width: 40.0));
    set(theme, "card_tags", style!(pad: [8.0, 8.0, 8.0, 8.0]));
    set(
        theme,
        "tag",
        style!(pad: [3.0, 8.0, 3.0, 8.0], gap: [6.0, 6.0], radius: 6.0, fill: base.ink),
    );
    set(
        theme,
        "tag_dot",
        style!(width: 8.0, height: 8.0, radius: 4.0, fill: base.accent),
    );
    set(theme, "tag_icon", style!(width: 14.0, height: 14.0));
    set(theme, "tag_text", style!(size: 13.0));
    set(theme, "card_title", style!(size: 16.0, lines: 2));
    set(theme, "card_by", style!(size: 13.0));
    set(
        theme,
        "card_note",
        style!(size: 13.0, margin: [0.0, 0.0, 0.0, 8.0]),
    );
    set(theme, "rich_body", style!(size: 16.0, lines: 4));
    set(
        theme,
        "rich_link",
        style!(color: base.accent_text(), weight: 700),
    );
    set(
        theme,
        "person_row",
        style!(pad: [10.0, 10.0, 10.0, 10.0], gap: [10.0, 10.0], radius: 8.0, fill: base.paper.alpha(0.1), hit: 44.0),
    );
    set(
        theme,
        "person_picture",
        style!(width: 32.0, height: 32.0, radius: 16.0, fill: base.ink),
    );
    set(theme, "person_text", style!(size: 16.0));
    set(
        theme,
        "person_dot",
        style!(width: 8.0, height: 8.0, radius: 4.0, fill: base.accent),
    );
    set(
        theme,
        "stat_panel_short",
        style!(pad: [16.0, 16.0, 16.0, 16.0], gap: [8.0, 8.0], radius: 10.0, fill: base.paper.alpha(0.1)),
    );
    set(theme, "stat_total", style!(gap: [6.0, 6.0]));
    set(theme, "stat_label", style!(size: 14.0));
    set(theme, "stat_total_text", style!(size: 30.0, weight: 700));
    set(theme, "stat_unit", style!(size: 14.0));
    set(
        theme,
        "stat_row",
        style!(pad: [6.0, 0.0, 6.0, 0.0], line: base.paper.alpha(0.3), line_edges: [0.0, 0.0, 1.0, 0.0]),
    );
    set(theme, "stat_row_last", style!(pad: [6.0, 0.0, 6.0, 0.0]));
    set(theme, "stat_line", style!(gap: [12.0, 12.0]));
    set(theme, "stat_who", style!(size: 15.0));
    set(theme, "stat_value", style!(size: 15.0));
    set(theme, "stat_note", style!(size: 13.0));
    set(theme, "cover_card", style!(gap: [6.0, 6.0], width: 150.0));
    set(
        theme,
        "plain_cover",
        style!(fill: base.paper.alpha(0.1), radius: 8.0),
    );
    set(theme, "cover_tags", style!(pad: [6.0, 6.0, 6.0, 6.0]));
    set(theme, "cover_title", style!(size: 15.0));
    set(theme, "cover_note", style!(size: 13.0));
    set(theme, "code", style!(width: 200.0, height: 200.0));
    set(theme, "plot", style!(height: 200.0));
    set(
        theme,
        "drop",
        style!(height: 120.0, pad: [16.0, 16.0, 16.0, 16.0], radius: 12.0, line: base.paper.alpha(0.5), line_width: 2.0, line_dash: [6.0, 4.0]),
    );
}

fn page_parts(theme: &mut Theme) {
    let base = *theme;
    set(
        theme,
        "seek",
        style!(height: 4.0, hit: 44.0, fill: base.paper.alpha(0.2)),
    );
    set(theme, "seek_done", style!(fill: base.accent));
}

pub fn components_scene(r: &mut Renderer, look: Look, w: f32, h: f32) -> Painter {
    let sc = if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    };
    let mut look = look;
    component_parts(&mut look.theme);
    let mut ui = Ui::new(look, sc);
    let mut nav = NavStack::new(0u32);
    let narrow = sc.width_dp < 700.0;
    let items: Vec<NavItem> = ["Home", "Library", "Settings"]
        .into_iter()
        .enumerate()
        .map(|(i, label)| NavItem {
            id: Id::new("nav").index(i as u32),
            label,
            icon: "play",
            selected: i == 0,
        })
        .collect();
    let meta = ["An app".to_string(), "12 items".to_string()];
    let rows = [("First", "40"), ("Second", "2")].map(|(label, value)| StatRow {
        label: label.into(),
        value: value.into(),
        note: String::new(),
    });
    let tag = |text| Tag {
        part: "tag",
        icon: None,
        text,
    };
    let grid = Id::new("cards");
    let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
        t.col().align(Align::Stretch);
        t.app_bar();
        t.icon_button(
            "icon_button",
            Id::new("settings"),
            "bar.settings",
            "settings",
        );
        t.search_box(Id::new("search"), Id::new("go"), "Search", "search");
        t.end();
        if narrow {
            t.tab_strip(Id::new("tabs"), &items);
        }
        t.row().flex(1.0).align(Align::Stretch);
        if !narrow {
            t.nav_list("side", &items);
        }
        t.scroll(Id::new("page")).flex(1.0);
        t.col().gap(Space::Md).pad(Space::Md).align(Align::Stretch);
        t.col().part("drop").align(Align::Center);
        t.label("Drop a file here");
        t.end();
        t.chart(
            "plot",
            Id::new("plot"),
            &ChartData::new(&[12.0, 30.0, 22.0], &["One", "Two", "Three"]),
        );
        let theme = look.theme;
        let stack = [
            ChartSeries {
                name: "Read",
                values: &[12.0, 30.0, 22.0],
                color: theme.accent,
            },
            ChartSeries {
                name: "Write",
                values: &[5.0, 8.0, 0.0],
                color: theme.paper,
            },
        ];
        t.chart(
            "plot",
            Id::new("stack"),
            &ChartData::stacked(&stack, &["One", "Two", "Three"])
                .with_axis(ChartAxisStyle {
                    line: theme.paper,
                    base: theme.paper.alpha(0.2),
                    text_size: 14.0,
                    label_h: 20.0,
                    width: 32.0,
                    footer: 30.0,
                    tick_len: 6.0,
                    text_gap: 2.0,
                    line_w: 1.0,
                    bar_gap_ratio: 0.2,
                    ticks: 5,
                })
                .with_tip(ChartTipStyle {
                    fill: theme.ink,
                    border: theme.paper.alpha(0.2),
                    text: theme.paper,
                    cursor: theme.paper.alpha(0.06),
                    text_size: 14.0,
                    line_h: 20.0,
                    radius: 12.0,
                    pad: (16.0, 8.0),
                    gap: 4.0,
                    offset: 10.0,
                }),
        );
        t.qr("code", "https://example.org/repo")
            .align_self(Align::Start, Align::Start);
        t.hero(&Hero {
            id: Id::new("hero"),
            action: Id::new("open"),
            picture: None,
            flag: "New",
            title: "Components drawn from theme parts",
            title_size: 24.0,
            meta: &meta,
            button: Some("Open"),
            roomy: !narrow,
            ratio: if narrow { 4.0 / 3.0 } else { 3.0 },
            max_height: 320.0,
            fill: false,
        });
        t.section_title("recent", "Recent");
        let window = q.tile_window(grid, 6);
        t.tiles(grid, "card_grid", 6, 160.0, window).gap(Space::Md);
        for i in window.first..window.end {
            t.media_card(&MediaCard {
                id: Id::new("media").index(i as u32),
                name: &format!("card.{i}"),
                picture: None,
                placeholder: "play",
                left: Some(tag("HD")),
                right: None,
                title: "A card title",
                by: "Someone",
                note: Some("today"),
            });
        }
        t.end();
        t.rich(
            "rich_body",
            &[
                Run {
                    text: "One paragraph can hold ",
                    part: None,
                    id: None,
                },
                Run {
                    text: "a link",
                    part: Some("rich_link"),
                    id: Some(Id::new("link")),
                },
                Run {
                    text: " that wraps with the words around it.",
                    part: None,
                    id: None,
                },
            ],
        );
        t.person_row(Id::new("person"), "person", None, "Someone");
        t.stat_panel(&StatPanel {
            id: Id::new("stats"),
            label: "Total",
            total: "42",
            unit: "items",
            rows: &rows,
            fill: false,
        });
        t.wrap().gap(Space::Md);
        t.cover_card(&CoverCard {
            id: Some(Id::new("cover")),
            name: "cover",
            cover: "plain_cover",
            picture: None,
            badge: Some(tag("3")),
            title: "A cover",
            note: "Three parts",
        });
        t.end();
        t.end();
        t.end();
        t.end();
        t.end();
    };
    for _ in 0..3 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut build);
    }
    paint_media_over_backdrop(&mut ui, w, h, &mut Icons)
}

pub fn paged_scene(r: &mut Renderer, look: Look, w: f32, h: f32) -> Painter {
    let sc = if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    };
    let mut look = look;
    page_parts(&mut look.theme);
    let mut ui = Ui::new(look, sc);
    let mut nav = NavStack::new(0u32);
    let (pages, page) = (Id::new("pages"), sc.height_dp * 0.8);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.scroll(pages).expand().paged(page);
        t.col().align(Align::Stretch);
        for i in 0..4u32 {
            t.col().h(page).pad(Space::Md).align(Align::Stretch);
            t.panel().expand();
            t.label("One page per swipe").role(Role::Title);
            t.end();
            t.slider(Id::new("seek").index(i), 0.4, 0.0, 1.0, 0.0)
                .part("seek");
            t.end();
        }
        t.end();
        t.end();
    };
    ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut build);
    ui.page_by(pages, 1);
    for _ in 0..120 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut build);
    }
    paint_over_backdrop(&mut ui, w, h)
}

pub fn browse_scene(r: &mut Renderer, look: Look, w: f32, h: f32) -> Painter {
    let sc = if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    };
    let mut ui = Ui::new(look, sc);
    let mut nav = NavStack::new(0u32);
    let narrow = sc.width_dp < 700.0;
    let list = Id::new("browse-list");
    let chips = [
        "All", "Movies", "Shows", "Live", "Sports", "Kids", "News", "Music",
    ];
    let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
        let (lo, hi) = q.window(list, 2000, 56.0);
        t.col().gap(Space::Md).pad(Space::Md).align(Align::Stretch);
        t.label("Browse").role(Role::Title);
        t.wrap().gap(Space::Sm);
        for (i, c) in chips.iter().enumerate() {
            t.button(Id::new("chip").index(i as u32), c)
                .size(112.0, 44.0);
        }
        t.end();
        t.grid(if narrow { 2 } else { 4 }).gap(Space::Md);
        for i in 0..4u32 {
            t.card(Id::new("tile").index(i)).h(72.0);
            t.label("Tile").role(Role::Title);
            t.end();
        }
        t.end();
        t.stack().flex(1.0);
        t.vlist(list, 2000, 56.0, (lo, hi))
            .row_gap(6.0)
            .pad_xy(Space::Lg, Space::None);
        for i in lo..hi {
            t.list_row(Id::NONE).h(50.0);
            t.label(if i % 2 == 0 { "Even row" } else { "Odd row" })
                .flex(1.0);
            t.label("2000 rows").role(Role::Hint).dim();
            t.end();
        }
        t.end();
        t.scroll_indicator(Id::new("browse-bar"), list, false);
        t.end();
        t.end();
    };
    for _ in 0..3 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut build);
    }
    paint_over_backdrop(&mut ui, w, h)
}

pub fn drawer_scene(r: &mut Renderer, look: Look, w: f32, h: f32) -> Painter {
    let sc = if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    };
    let mut ui = Ui::new(look, sc);
    let mut nav = NavStack::new(0u32);
    let narrow = sc.width_dp < 700.0;
    let theme = ui.look.theme;
    let mut drawer = Drawer::new(Id::new("drawer"));
    drawer.open(&theme);
    ui.set_end_anchor(drawer.list_id(), true);
    let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
        t.col().align(Align::Stretch);
        cards(t, narrow);
        t.end();
        let spec = DrawerSpec::new("Up next", 24, 56.0)
            .sub_line("Playing now")
            .meter(0.62)
            .row_gap(6.0);
        drawer.build(t, q, &theme, &spec, &mut |t, i| {
            t.list_row(Id::new("drawer-item").index(i as u32)).h(50.0);
            t.label(if i % 2 == 0 { "Even row" } else { "Odd row" })
                .flex(1.0);
            t.label("3:20").role(Role::Caption).dim();
            t.end();
        });
    };
    for _ in 0..40 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut build);
    }
    let mut p = Painter::new(w, h);
    let th = ui.look.theme;
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    p.snapshot_backdrop();
    ui.paint(&mut p);
    p
}

pub fn widgets_scene(r: &mut Renderer, look: Look, w: f32, h: f32, dialog: bool) -> Painter {
    let sc = if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    };
    let mut ui = Ui::new(look, sc);
    let mut nav = NavStack::new(0u32);
    let mut screen = SettingsScreen::new(model());
    screen.fill = false;
    screen.set_columns(true);
    screen.open("display");
    let list = screen.list;
    let narrow = sc.width_dp < 700.0;
    let mut build = |t: &mut Tree, resp: &Responses, q: &Query| {
        screen.apply(resp);
        let rows = screen.row_count();
        let win = q.window(list, rows, PITCH_DP);
        t.col().align(Align::Stretch);
        screen.build(t, win);
        cards(t, narrow);
        t.end();
        overlays(t, narrow, dialog);
    };
    for _ in 0..3 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut build);
    }
    paint_over_backdrop(&mut ui, w, h)
}
