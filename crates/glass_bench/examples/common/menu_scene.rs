use glass_bench::core::control::Control;
use glass_bench::core::nav::NavStack;
use glass_bench::render::{Painter, Renderer};
use glass_bench::ui::effects::{Fx, Stack, SurfaceStyle, Tone};
use glass_bench::ui::{Icon, Surface, Theme};
use glass_bench::widgets::{
    Id, Look, MenuMark, MenuRow, Query, Responses, Space, Tree, Ui, replay_ops,
};
use glass_bench::{Color, Rect, Scale};

pub const ROW_DP: f32 = 24.0;

pub fn theme() -> Theme {
    let mut t = Theme::cinema();
    t.name = "compact";
    t.ink = Color::hex(0xfbfbf9);
    t.paper = Color::hex(0x1d1f23);
    t.accent = Color::hex(0x2f6f4e);
    t.spacing.min_target = 16.0;
    t.spacing.button_height = 24.0;
    t.spacing.button_pad = 10.0;
    t.spacing.tab_height = 24.0;
    t.spacing.tab_pad = 12.0;
    t.spacing.pill_gap = 6.0;
    t.spacing.small_radius = 2.0;
    t.type_scale.title = 14.0;
    t.type_scale.hint = 14.0;
    t.type_scale.button = 14.0;
    t.type_scale.tabular = true;
    t.slider.min_height = 16.0;
    t.slider.thumb_d = 12.0;
    t.slider.track_h = 4.0;
    t.slider.track_alpha = 0.18;
    t.slider.fill_alpha = 0.8;
    t.radii.panel = 8.0;
    t.radii.pill = 3.0;
    t.radii.track = 1.0;
    t.radii.thumb = 3.0;
    t.list.row_radius = 3.0;
    t.list.zebra_alpha = 0.0;
    t.focus.pointer_ring_alpha = 0.0;
    t.slider.glow_alpha = 0.0;
    t.slider.thumb_shadow_alpha = 0.0;
    t.card.progress_height = 8.0;
    t.menu.row_h = ROW_DP;
    t.menu.column_w = 18.0;
    t.menu.mark_size = 12.0;
    t.menu.mark_stroke = 1.5;
    t.menu.separator_h = 9.0;
    t.chart.spark_line_w = 1.0;
    t.chart.cell_gap = 2.0;
    t.palette.set("warning", Color::hex(0x9a5b00));
    t.palette.set("critical", Color::hex(0xa8202c));
    t.palette.set("series", Color::hex(0x2b5f9e));
    t
}

pub fn look() -> Look {
    let mut look = Look::from_theme(theme());
    let popup = Stack::new()
        .with(Fx::Shadow {
            tone: Tone::Black,
            a: 0.35,
            blur: 16.0,
            dx: 0.0,
            dy: 6.0,
        })
        .with(Fx::Fill {
            tone: Tone::Ink,
            a: 1.0,
        })
        .with(Fx::Border {
            tone: Tone::Paper,
            w: 1.0,
            a: 0.35,
            grow: 0.0,
        });
    look.set(Surface::Panel, SurfaceStyle::new(popup));
    look
}

fn wave(seed: f32) -> [f32; 32] {
    core::array::from_fn(|i| {
        let x = i as f32 * 0.55 + seed;
        45.0 + 25.0 * x.sin() + 12.0 * (x * 2.3).cos()
    })
}

fn line(t: &mut Tree, mark: MenuMark, name: &str) {
    t.row()
        .h(ROW_DP)
        .pad_xy(Space::Sm, Space::None)
        .gap(Space::Sm);
    t.menu_column(mark);
    t.label(name).w(64.0).align_self(
        glass_bench::widgets::Align::Inherit,
        glass_bench::widgets::Align::Center,
    );
}

fn value(t: &mut Tree, text: &str) {
    t.label(text).w(48.0).dim().align_self(
        glass_bench::widgets::Align::Inherit,
        glass_bench::widgets::Align::Center,
    );
    t.end();
}

fn build(t: &mut Tree, width: f32) {
    use glass_bench::widgets::Align;
    let anchor = Id::new("menu-anchor");
    let id = |n: u32| Id::new("menu-row").index(n);
    t.col().align(Align::Stretch);
    t.row()
        .pad_xy(Space::Sm, Space::None)
        .h(28.0)
        .align(Align::Center);
    t.spacer();
    t.button(anchor, "System");
    t.end();
    t.end();
    t.menu(Id::new("menu"), anchor);
    t.panel()
        .w((width - 24.0).min(320.0))
        .pad(Space::Xs)
        .gap(Space::None)
        .square_top();
    t.menu_title("Output");
    line(t, MenuMark::Icon(Icon::Volume), "Volume");
    t.slider(id(0), 0.45, 0.0, 1.0, 0.05)
        .flex(1.0)
        .align_self(Align::Inherit, Align::Center);
    value(t, "45%");
    t.menu_row(id(1), MenuRow::new("Speakers").mark(MenuMark::Radio(true)));
    t.menu_row(
        id(2),
        MenuRow::new("Headphones").mark(MenuMark::Radio(false)),
    );
    t.separator();
    for (i, (name, text, tone, seed)) in [
        ("Load", "32%", Tone::Accent, 0.0),
        ("Heat", "54 C", Tone::Named("warning"), 2.0),
        ("Traffic", "4.2 MB", Tone::Named("series"), 4.0),
    ]
    .into_iter()
    .enumerate()
    {
        line(t, MenuMark::None, name);
        t.sparkline(&wave(seed), Some((0.0, 100.0)))
            .id(id(20 + i as u32))
            .flex(1.0)
            .h(16.0)
            .tone(tone)
            .align_self(Align::Inherit, Align::Center);
        value(t, text);
    }
    for (i, (name, text, cells, level, tone)) in [
        ("Disk", "78%", 0, 0.78, "series"),
        ("Battery", "14%", 10, 0.14, "critical"),
    ]
    .into_iter()
    .enumerate()
    {
        line(t, MenuMark::None, name);
        t.progress(level)
            .id(id(30 + i as u32))
            .w(120.0)
            .cells(cells)
            .tone(Tone::Named(tone))
            .align_self(Align::Inherit, Align::Center);
        t.spacer();
        value(t, text);
    }
    t.separator();
    t.menu_row(
        id(3),
        MenuRow::new("Show seconds")
            .mark(MenuMark::Check(true))
            .accel("Ctrl+S"),
    );
    t.menu_row(
        id(4),
        MenuRow::new("Night colours").mark(MenuMark::Check(false)),
    );
    t.menu_row(id(5), MenuRow::new("Power").submenu());
    t.menu_row(id(6), MenuRow::new("Hibernate").disabled(true));
    t.menu_row(id(7), MenuRow::new("Lock").accel("Super+L"));
    t.end();
    t.end();
}

pub fn scene(r: &mut Renderer, w: f32, h: f32) -> (Painter, Vec<Control>) {
    let scale = Scale {
        factor: 1.0,
        width_dp: w,
        height_dp: h,
    };
    let mut ui = Ui::new(look(), scale);
    ui.set_pointer_override(Some(true));
    let mut nav = NavStack::new(0u32);
    let mut content = |t: &mut Tree, _: &Responses, _: &Query| build(t, w);
    for _ in 0..3 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut content);
    }
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, Color::hex(0x4a5568));
    p.fill(Rect::new(0.0, 0.0, w, 28.0), 0.0, ui.look.theme.ink);
    ui.paint_ops();
    replay_ops(&ui.ops, &ui.ops_text, &mut p, ui.scale.factor);
    (p, ui.controls())
}
