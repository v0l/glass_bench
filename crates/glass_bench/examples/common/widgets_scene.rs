use glass_bench::core::nav::NavStack;
use glass_bench::core::settings::{Category, Row, SettingsModel};
use glass_bench::render::{Painter, Renderer};
use glass_bench::ui::{
    ChartAxisStyle, ChartData, ChartSeries, ChartTipStyle, Glyph, Theme, backdrop_gradient, glyph,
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

const PARTS: &str = r##"
[parts]
app_bar = { pad = [8, 16], gap = 12, fill = "ink 0.7" }
icon_button = { width = 28, height = 28, hit = 44 }
icon_button_icon = { width = 20, height = 20 }
search = { pad = [8, 12], gap = 8, line = "paper 0.4", line_width = 1, radius = 8 }
"search:focus" = { line = "accent" }
search_field = { size = 16 }
search_icon = { width = 20, height = 20, hit = 44 }
nav_list = { width = 200, pad = 8, gap = 4 }
nav_item = { pad = [12, 12], gap = 12, radius = 8, hit = 44 }
"nav_item:selected" = { fill = "paper 0.1", bar = "accent", bar_width = 3 }
nav_icon = { width = 20, height = 20 }
nav_text = { size = 16 }
tab_strip = { height = 44 }
tab_rule = { height = 1, fill = "paper 0.3" }
tab_row = { gap = 8 }
tab = { pad = [10, 12], hit = 44 }
"tab:selected" = { line = "accent", line_edges = [0, 0, 2, 0] }
tab_text = { size = 16 }
hero = { radius = 12 }
hero_picture = { fill = "ink 0.7", radius = 12 }
hero_body = { pad = 24, gap = 16 }
hero_body_small = { pad = 12, gap = 12 }
hero_flag = { gap = 6 }
hero_dot = { width = 8, height = 8, radius = 4, fill = "accent" }
hero_flag_text = { size = 14 }
hero_title = { size = 24, lines = 2, weight = 700 }
hero_meta = { gap = 12 }
hero_meta_text = { size = 14 }
hero_button = { pad = [12, 16], radius = 8, fill = "accent", color = "ink", hit = 44 }
hero_button_text = { size = 16 }
section_title = { pad = [8, 0] }
section_title_text = { size = 20, weight = 700 }
card = { gap = 8, radius = 10 }
card_picture = { fill = "paper 0.1", radius = 10 }
card_placeholder = { width = 40 }
card_tags = { pad = 8 }
tag = { pad = [3, 8], gap = 6, radius = 6, fill = "ink" }
tag_dot = { width = 8, height = 8, radius = 4, fill = "accent" }
tag_icon = { width = 14, height = 14 }
tag_text = { size = 13 }
card_title = { size = 16, lines = 2 }
card_by = { size = 13 }
card_note = { size = 13, margin = [0, 0, 0, 8] }
rich_body = { size = 16, lines = 4 }
rich_link = { color = "accent_text", weight = 700 }
person_row = { pad = 10, gap = 10, radius = 8, fill = "paper 0.1", hit = 44 }
person_picture = { width = 32, height = 32, radius = 16, fill = "ink" }
person_text = { size = 16 }
person_dot = { width = 8, height = 8, radius = 4, fill = "accent" }
stat_panel_short = { pad = 16, gap = 8, radius = 10, fill = "paper 0.1" }
stat_total = { gap = 6 }
stat_label = { size = 14 }
stat_total_text = { size = 30, weight = 700 }
stat_unit = { size = 14 }
stat_row = { pad = [6, 0], line = "paper 0.3", line_edges = [0, 0, 1, 0] }
stat_row_last = { pad = [6, 0] }
stat_line = { gap = 12 }
stat_who = { size = 15 }
stat_value = { size = 15 }
stat_note = { size = 13 }
cover_card = { gap = 6, width = 150 }
plain_cover = { fill = "paper 0.1", radius = 8 }
cover_tags = { pad = 6 }
cover_title = { size = 15 }
cover_note = { size = 13 }
code = { width = 200, height = 200 }
plot = { height = 200 }
drop = { height = 120, pad = 16, radius = 12, line = "paper 0.5", line_width = 2, line_dash = [6, 4] }
"##;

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

pub fn components_scene(r: &mut Renderer, look: Look, w: f32, h: f32) -> Painter {
    let sc = if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    };
    let mut look = look;
    look.theme = Theme::from_toml(look.theme, PARTS).expect("gallery parts");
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
    const PAGES: &str = r##"
[parts]
seek = { height = 4, hit = 44, fill = "paper 0.2" }
seek_done = { fill = "accent" }
"##;
    let sc = if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    };
    let mut look = look;
    look.theme = Theme::from_toml(look.theme, PAGES).expect("gallery parts");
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
