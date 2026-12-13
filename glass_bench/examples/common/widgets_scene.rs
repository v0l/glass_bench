use glass_bench::core::nav::NavStack;
use glass_bench::core::settings::{Category, Row, SettingsModel};
use glass_bench::render::{Painter, Renderer};
use glass_bench::ui::backdrop_gradient;
use glass_bench::widgets::settings::PITCH_DP;
use glass_bench::widgets::{
    Align, Drawer, DrawerSpec, Id, Look, Query, Responses, Role, SettingsScreen, Space, Tree, Ui,
};
use glass_bench::{Rect, Scale};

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
            t.label("3:20").role(Role::Hint).dim();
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
