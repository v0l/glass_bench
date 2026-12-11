use glass_bench::core::nav::NavStack;
use glass_bench::render::{Painter, Renderer};
use glass_bench::widgets::{Align, Id, Look, Query, Responses, Role, Space, Surface, Tree, Ui};
use glass_bench::{Rect, Scale};

pub const WIDGET_SIZES: [(&str, f32, f32); 4] = [
    ("1280x720", 1280.0, 720.0),
    ("1920x1080", 1920.0, 1080.0),
    ("390x844", 390.0, 844.0),
    ("412x900", 412.0, 900.0),
];

pub fn looks() -> [(&'static str, Look); 3] {
    [
        ("cinema", Look::cinema()),
        ("flat", Look::flat()),
        ("neon", Look::neon()),
    ]
}

pub fn settings_screen(t: &mut Tree, narrow: bool, with_dialog: bool) {
    let title = Id::new("title");
    t.col().gap(Space::Md).pad(Space::Lg).align(Align::Stretch);
    t.label("Settings").role(Role::Title).id(title);
    t.panel().gap(Space::Sm);
    let row = |t: &mut Tree, id: Id| {
        if narrow {
            t.col()
                .id(id)
                .focusable()
                .surface(Surface::Row)
                .pad(Space::Sm)
                .gap(Space::Xs);
        } else {
            t.list_row(id);
        }
    };
    row(t, Id::new("row-autoplay"));
    t.label("Autoplay").flex(if narrow { 0.0 } else { 1.0 });
    t.toggle(Id::new("autoplay"), true)
        .align_self(Align::Start, Align::Center);
    t.end();
    row(t, Id::new("row-quality"));
    t.label("Quality").flex(if narrow { 0.0 } else { 1.0 });
    t.segmented(
        Id::new("quality"),
        if narrow {
            "Lo\nMid\nHi"
        } else {
            "Low\nMedium\nHigh"
        },
        1,
    )
    .align_self(Align::Start, Align::Center);
    t.end();
    row(t, Id::new("row-volume"));
    t.label("Volume").flex(if narrow { 0.0 } else { 1.0 });
    t.slider(Id::new("volume"), 0.6, 0.0, 1.0, 0.1)
        .w(if narrow { 300.0 } else { 320.0 });
    t.end();
    t.end();
    t.grid(if narrow { 2 } else { 4 }).gap(Space::Md);
    for i in 0..8u32 {
        t.card(Id::new("card").index(i)).h(96.0).gap(Space::Xs);
        t.label("Card").role(Role::Title);
        t.label("Subtitle").role(Role::Hint).dim();
        t.end();
    }
    t.end();
    t.end();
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

pub fn widgets_scene(r: &mut Renderer, look: Look, w: f32, h: f32, dialog: bool) -> Painter {
    let sc = if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    };
    let mut ui = Ui::new(look, sc);
    let mut nav = NavStack::new(0u32);
    let narrow = sc.width_dp < 700.0;
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| settings_screen(t, narrow, dialog);
    for _ in 0..3 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut build);
    }
    let mut p = Painter::new(w, h);
    let th = ui.look.theme;
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    p.gradient(
        Rect::new(0.0, 0.0, w, h),
        0.0,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    p.snapshot_backdrop();
    ui.paint(&mut p);
    let _ = Surface::Panel;
    p
}
